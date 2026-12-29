//! Inventory IDs refer to craft_resources entries, independent of the block index.
use super::*;
use std::collections::VecDeque;

pub(super) const BATCH: usize = 48;
pub(super) const CAPACITY: usize = 128;
const SIDE_LIMIT: usize = 128;
const MAX_URL_BYTES: usize = 96 << 10;

// These are dictionary keys, never file names. Texture paths continue
// through the stricter component and canonical-path checks.
fn item_key(s: &str) -> bool {
    valid_name(s)
        || (!s.is_empty()
            && s.len() <= ctw_game::item_offsets::MAX_ID_BYTES
            && s.chars().any(char::is_alphanumeric)
            && !s.contains("..")
            && s.chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':')))
}

pub(super) fn requested(names: Vec<String>) -> Vec<String> {
    // Preserve differently cased keys even when they share one decoded image.
    let mut seen = HashSet::new();
    names
        .into_iter()
        .take(BATCH)
        .filter(|s| item_key(s) && seen.insert(s.clone()))
        .collect()
}

pub(super) fn is_catalog(path: &Path) -> bool {
    // Match the inventory's base and numbered expansion/Mod tables only.
    let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
        return false;
    };
    let name = name.to_ascii_lowercase();
    name == "craft_resources.xml"
        || name
            .strip_prefix("craft_resources_")
            .and_then(|s| s.strip_suffix(".xml"))
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}

pub(super) fn index_resource(
    items: &mut HashMap<String, Option<Texture>>,
    node: roxmltree::Node<'_, '_>,
    root: &Path,
    owner: &Path,
    source: &Path,
) {
    if items.len() >= 16000 {
        return;
    }
    let Some(id) = node.attribute("name").filter(|s| item_key(s)) else {
        return;
    };
    // A child <file> may be the projectile or particle effect. Only the
    // resource's own file represents the inventory entry, even without build.
    let mut icon = node
        .attribute("file")
        .and_then(|file| texture_file(file, Frame::Icon, root, owner));
    let key = id.to_ascii_lowercase();
    if owner == root
        && (node.attribute("file").unwrap_or("").is_empty()
            || matches!(
                key.as_str(),
                "magic_tree" | "alien_spaceshuttle" | "goblin_airship"
            ))
    {
        if let Some(preview) = installed_preview(root, source, &key, node) {
            icon = Some(preview);
        }
    }
    unique(items, key, icon);
}

// Exact exceptions from the shipped tables. Do not apply these to Mods,
// arbitrary missing paths, or a definition with a different build target.
fn installed_preview(
    root: &Path,
    source: &Path,
    id: &str,
    node: roxmltree::Node<'_, '_>,
) -> Option<Texture> {
    let table = source.file_name()?.to_str()?.to_ascii_lowercase();
    let file = node.attribute("file").unwrap_or("").replace('\\', "/");
    let build = node.attribute("build").unwrap_or("");
    let mut frame = Frame::Icon;
    let path = match (table.as_str(), id, file.as_str()) {
        // The three crystal keys share the same title in craft_resources_16.csv.
        // The numbered variant also has its own exact filename in blocks_16.xml.
        ("craft_resources_16.xml", "primal_red_crystal" | "primal_red_crystal_", "")
            if build.is_empty() && node.attribute("dlc") == Some("primalcraft_dlc") =>
        {
            "gfx/PrimalCraftDLC/item_icons/primal_red_crystal_icon.png"
        }
        ("craft_resources_16.xml", "primal_red_crystal_01", "")
            if build.is_empty() && node.attribute("dlc") == Some("primalcraft_dlc") =>
        {
            "gfx/PrimalCraftDLC/blocks/primal_red_crystal_01.png"
        }
        _ if !build.eq_ignore_ascii_case(id) => return None,
        // Components/Chronicles.xml explicitly distinguishes the shuttle from the spaceship.
        (
            "craft_resources_11.xml",
            "alien_spaceshuttle",
            "gfx/UFO_DLC/spine/environment/space_shuttle/space_shuttle.png",
        ) => "gfx/ui/icons/events/spaceshuttle.png",
        // items_13.xml: airship_goblin. The resource file is a multi-part Spine sheet.
        (
            "craft_resources_13.xml",
            "goblin_airship",
            "gfx/Spine/environment/airship_goblin/airship_tex1.png",
        ) => "gfx/ui/icons/events/airship_goblin.png",
        // Standalone previews next to the rigs named in blocks_4/10.xml.
        (
            "craft_resources_4.xml",
            "magic_tree",
            "gfx/GrottoesDLC/spine/magic_tree/magic_tree копия.png",
        ) => "gfx/GrottoesDLC/spine/magic_tree/magic_tree.png",
        ("craft_resources_10.xml", "blueberries_bush", "") => {
            "gfx/CommonEnd23/spine/environment/blueberries_bush/blueberries_bush_01.png"
        }
        // items_7.xml -> particles/big_plant.xml, the projectile's single glow1 sprite.
        ("craft_resources_7.xml", "big_plant_missile", "") => "gfx/particles/Big_plant_slime.png",
        // spineanimations_16.xml and the corresponding default skin attachments:
        // Liana_tree/s1, Liana_green/01 and primal_shop/Cabine_front.
        ("craft_resources_16.xml", "primal_liana", "") => {
            "gfx/PrimalCraftDLC/spine/environment/Liana_tree/stvol_ground.png"
        }
        ("craft_resources_16.xml", "primal_liana_green", "") => {
            "gfx/PrimalCraftDLC/spine/environment/Liana_green/01.png"
        }
        ("craft_resources_16.xml", "primal_traider", "") => {
            "gfx/PrimalCraftDLC/spine/Characters/Primal Goblin Merchant/Cabine_front.png"
        }
        // Closed door panels from the default skin UVs in sand_*_door.json.
        // Exclude neighbouring open panels, gear, frame and glow regions.
        ("craft_resources_1.xml", "sand_room_door", "") => {
            frame = Frame::IconCrop((440, 200), (105, 9, 94, 191)); // door_top_layer
            "gfx/MonstersDLC/spine/environment/sand_room_door/room_door.png"
        }
        ("craft_resources_1.xml", "sand_rune_door", "") => {
            frame = Frame::IconCrop((512, 512), (0, 70, 254, 442)); // left + right
            "gfx/MonstersDLC/spine/environment/sand_rune_door/sand_rune_door.png"
        }
        _ => return None,
    };
    texture_file(path, frame, root, root)
}

pub(super) fn safe_leaf(stem: &str) -> bool {
    // Explicit DLC PNGs include New_Year's_shelf_icon and vase_f05.png_icon.
    // Apply the same device-name and traversal checks to the remaining stem.
    let base = stem.strip_suffix(".png_icon").unwrap_or(stem);
    stem.len() <= 96 && safe_component(&base.replace('\'', "_"))
}

pub(super) fn size(w: usize, h: usize) -> (usize, usize) {
    let longest = w.max(h).max(SIDE_LIMIT);
    let scale = |n: usize| ((n * SIDE_LIMIT + longest / 2) / longest).max(1);
    (scale(w), scale(h))
}

// Cache only re-encoded PNG data URLs (at most 12 MiB of payload). Recheck
// file metadata before every hit, including after a Mod has replaced a PNG.
#[derive(Default)]
pub(super) struct Thumbnails {
    entries: VecDeque<((Stamp, Frame), String)>,
}

impl Thumbnails {
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(super) fn get(&mut self, texture: &Texture, budget: &mut Budget) -> Option<String> {
        let key = (texture.locate()?, texture.frame);
        if let Some(at) = self.entries.iter().position(|(cached, _)| *cached == key) {
            let hit = self.entries.remove(at)?;
            let url = hit.1.clone();
            self.entries.push_back(hit);
            return Some(url);
        }
        budget.bytes = budget.bytes.checked_sub(key.0.len)?;
        let (width, height, pixels) = decode_preview(&key.0.read()?, texture.frame, budget)?;
        let url = encode(&pixels, width, height)?;
        if url.len() > MAX_URL_BYTES {
            return None;
        }
        if self.entries.len() >= CAPACITY {
            self.entries.pop_front();
        }
        self.entries.push_back((key, url.clone()));
        Some(url)
    }
}

impl Cache {
    pub(super) fn render_icons(&mut self, root: &Path, names: Vec<String>) -> Value {
        self.refresh_index(root);
        let mut result = json!({"ok":true, "icons":{}});
        let mut budget = Budget {
            bytes: 16 << 20,
            pixels: 8 * MAX_PIXELS,
        };
        for name in names.into_iter().take(BATCH) {
            let Some(Some(texture)) = self.index.items.get(&name.to_ascii_lowercase()) else {
                continue;
            };
            if let Some(url) = self.icons.get(texture, &mut budget) {
                result["icons"][name] = Value::String(url);
            }
        }
        result
    }
}
