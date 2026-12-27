//! Resolve a local map object through items.xml -> SpineAnimations -> the
//! game-defined resting pose. Runtime thumbnails only. Never load a remote
//! file, execute a game resource, or use user input as a file name.
use super::*;
use std::collections::VecDeque;
mod built;
mod pose;
mod raster;

#[derive(Clone, Debug, PartialEq)]
struct Rig {
    folder: String,
    file: String,
    scale: f64,
    mirror: bool,
}
#[derive(Clone, Debug, PartialEq)]
struct Form {
    rig: String,
    skin: String,
    pose: String,
    down: bool,
}
#[derive(Default)]
pub(super) struct Registry {
    rigs: HashMap<String, Option<Rig>>,
    forms: HashMap<String, Option<Form>>,
    layouts: HashSet<String>,
}
fn unique<T: PartialEq>(dict: &mut HashMap<String, Option<T>>, key: String, item: T) {
    if dict.len() >= 4096 {
        return;
    }
    if let Some(old) = dict.get_mut(&key) {
        if old.as_ref() != Some(&item) {
            *old = None;
        }
    } else {
        dict.insert(key, Some(item));
    }
}
fn safe_path(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 260
        && s.split('/').count() <= 12
        && s.split('/')
            .all(|part| safe_component(part) || part == "shop._bow")
}
impl Registry {
    pub(super) fn modeled(&self, id: &str) -> bool {
        self.forms.contains_key(id) || self.layouts.contains(id)
    }
    pub(super) fn definitions(&mut self, doc: &roxmltree::Document<'_>) {
        for node in doc.descendants().filter(|n| n.is_element()) {
            let (Some(folder), Some(file)) = (node.attribute("path"), node.attribute("json"))
            else {
                continue;
            };
            let folder = folder.replace('\\', "/");
            // The official portal_shard path repeats the directory separator.
            let Some(raw) = folder.strip_prefix("gfx/") else {
                continue;
            };
            if raw.starts_with('/') || raw.ends_with('/') {
                continue;
            }
            let normalized = raw
                .split('/')
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("/");
            let folder = normalized.as_str();
            if !file.strip_suffix(".json").is_some_and(safe_component) || !safe_path(folder) {
                continue;
            }
            let scale = node
                .attribute("scale")
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| (0.01..=10.).contains(v))
                .unwrap_or(1.);
            let info = Rig {
                folder: folder.into(),
                file: file.into(),
                scale,
                mirror: node.attribute("mirror") == Some("true"),
            };
            unique(&mut self.rigs, node.tag_name().name().to_owned(), info);
        }
    }
    pub(super) fn item(&mut self, id: &str, n: roxmltree::Node<'_, '_>, base: bool) {
        if id == "home" {
            return;
        }
        if base
            && match id {
                "portal" => n.attribute("layout") == Some("obj_portal"),
                "tf_level_portal" => n.attribute("layout") == Some("obj_portal_tf"),
                "tf_elf_portal" | "tf_dwarf_portal" => {
                    n.attribute("properties") == Some("magic_portal")
                        && n.attribute("effect")
                            == Some(if id == "tf_elf_portal" {
                                "portal_red.xml"
                            } else {
                                "portal_green.xml"
                            })
                }
                _ => false,
            }
        {
            self.layouts.insert(id.to_owned());
            return;
        }
        // The shop uses a UI layout, not the placeholder gfx/extra/shop.
        let (rig, pose) = match (id, n.attribute("layout")) {
            ("shop", Some("extra_shop")) if base => ("$shop", "main_day"),
            _ => {
                let Some(rig) = n.attribute("spine") else {
                    return;
                };
                let defined = n
                    .attribute("spine_ani")
                    .unwrap_or("")
                    .split(',')
                    .next()
                    .unwrap_or("");
                let pose = match id {
                    "dragon_egg" => "first_stage",
                    "beetle_egg" => "fase_01",
                    "pyramid_spawner" => "main",
                    "biome1_crystal" => "idle_01",
                    "dwarf_kind_portal" => "animation",
                    "melting_plant_01" | "melting_plant_02" | "large_crystal_of_the_main_hall" => {
                        "idle"
                    }
                    _ => defined,
                };
                (rig, pose)
            }
        };
        let skin = if id == "god_altar" {
            "neutral"
        } else {
            n.attribute("spine_skin").unwrap_or_default()
        };
        let form = Form {
            rig: rig.into(),
            skin: skin.into(),
            pose: pose.into(),
            down: n.attribute("align") == Some("down")
                || n.attribute("properties")
                    .is_some_and(|p| p.split(',').any(|v| v.trim() == "draw_align=down"))
                || matches!(
                    id,
                    "lighthouse"
                        | "goblin_camp"
                        | "pandora_chest"
                        | "evil_chest"
                        | "alien_capsule_broken"
                ),
        };
        unique(&mut self.forms, id.to_ascii_lowercase(), form);
    }
}

#[derive(Clone, Copy)]
struct Vertex {
    p: [f64; 2],
    uv: [f64; 2],
}
struct Layer {
    sprite: String,
    vertices: Vec<Vertex>,
    indices: Vec<usize>,
    rgba: [u8; 4],
    additive: bool,
}
#[derive(Clone)]
struct Picture {
    src: String,
    width: f64,
    height: f64,
    anchor_x: f64,
    anchor_y: f64,
    layers: usize,
}
struct Entry {
    key: String,
    files: Vec<Stamp>,
    picture: Picture,
    down: bool,
}
#[derive(Default)]
pub(super) struct Pictures {
    entries: VecDeque<Entry>,
}

fn resource(root: &Path, folder: &str, file: &str, limit: usize) -> Option<Stamp> {
    let (stem, ext) = file.rsplit_once('.')?;
    if !matches!(ext, "json" | "png")
        || (!folder.is_empty() && !safe_path(folder))
        || !safe_path(stem)
    {
        return None;
    }
    // The game resolves the sign from its Chinese language overlay.
    // Only this fixed original asset may use the overlay, never a mod path.
    if folder == "Spine/buildings/Shop" && file == "shop_logo.png" {
        let lang = root.join("lang");
        let zh = lang.join("chinese");
        if metadata(&lang).is_some_and(|m| m.is_dir()) && metadata(&zh).is_some_and(|m| m.is_dir())
        {
            if let Some(f) = gfx_resource(&zh, folder, file, limit) {
                return Some(f);
            }
        }
    }
    gfx_resource(root, folder, file, limit)
}
fn gfx_resource(root: &Path, folder: &str, file: &str, limit: usize) -> Option<Stamp> {
    let mut p = root.join("gfx");
    if !metadata(&p)?.is_dir() {
        return None;
    }
    let path = if folder.is_empty() {
        file.into()
    } else {
        format!("{folder}/{file}")
    };
    let mut parts = path.split('/');
    let leaf = parts.next_back()?;
    for folder in parts {
        p.push(folder);
        if !metadata(&p)?.is_dir() {
            return None;
        }
    }
    stamp(p.join(leaf), limit)
}
fn tower(code: u8) -> Vec<String> {
    let region = if code & 16 != 0 { "winter" } else { "forest" };
    let mut skins = vec![];
    for (bit, part) in [(4, "top"), (2, "middle"), (1, "bottom")] {
        let suffix = if code & bit == 0 { "_ruins" } else { "" };
        skins.push(format!("{region}_{part}{suffix}"));
    }
    skins.push(format!("{region}_basics"));
    skins
}
pub(super) fn style(key: &str) -> Option<u8> {
    let s = key.strip_prefix("@tower_")?;
    let mask = s.parse::<u8>().ok()?;
    (mask < 32 && s == mask.to_string() && (mask & 8 == 0 || mask & 7 == 7)).then_some(mask)
}

pub(super) fn gate(key: &str) -> Option<u8> {
    let s = key.strip_prefix("@gate_")?;
    let mask = s.parse::<u8>().ok()?;
    (mask < 32 && s == mask.to_string()).then_some(mask)
}

pub(super) fn egg(key: &str) -> Option<&'static str> {
    match key {
        "@egg_1" => Some("first_stage"),
        "@egg_2" => Some("second_stage"),
        "@egg_3" => Some("third_stage"),
        _ => None,
    }
}

impl Pictures {
    fn assemble(&self, index: &Registry, root: &Path, key: &str) -> Option<Entry> {
        let state = style(key);
        let pieces = gate(key);
        let id = if egg(key).is_some() {
            "dragon_egg"
        } else if state.is_some() {
            "lighthouse"
        } else if pieces.is_some() {
            "portal"
        } else {
            key.strip_prefix("@object_")?
        };
        if index.layouts.contains(id) {
            let mut sources = vec![];
            let (layers, scale, down) = built::scene(root, id, pieces.unwrap_or(31), &mut sources)?;
            return compose(root, key, layers, "", scale, down, sources);
        }
        let form = index.forms.get(id)?.as_ref()?;
        let shop = Rig {
            folder: "Spine/buildings/Shop".into(),
            file: "shop.json".into(),
            // items.xml size=200, layout_size=291,298. The layout then
            // applies its own 90% scale to the merchant and the building.
            scale: 0.90 * 200. / 298.,
            mirror: false,
        };
        let rig = if form.rig == "$shop" {
            &shop
        } else {
            index.rigs.get(&form.rig)?.as_ref()?
        };
        let file = resource(root, &rig.folder, &rig.file, 2 << 20)?;
        let data = file.read()?;
        let j: Value =
            serde_json::from_slice(data.strip_prefix(&[239, 187, 191]).unwrap_or(&data)).ok()?;
        let mut skins = vec![];
        let mut animation = egg(key).unwrap_or(form.pose.as_str());
        if id == "lighthouse" {
            // The XML's forest_basics skin covers only the foundation.
            // Use a finished but unlit preview for an unbound catalog entry.
            let flags = state.unwrap_or(7);
            skins = tower(flags);
            if flags & 8 != 0 {
                animation = "lighthouse_active";
            }
        } else if id == "dig_machine_crystal" {
            skins.extend(["crystal_auger", "wheels_iron", "base"].map(str::to_owned));
        } else if matches!(id, "portal_shard" | "cave_goblins_camp") {
            skins.push("1".into());
        } else if !form.skin.is_empty() && form.skin != "default" {
            skins.push(form.skin.clone());
        }
        let layers = pose::layers(&j, animation, &skins, rig.mirror)?;
        compose(
            root,
            key,
            layers,
            &rig.folder,
            rig.scale,
            form.down,
            vec![file],
        )
    }
    pub(super) fn render(&mut self, index: &Registry, root: &Path, key: &str) -> Option<Value> {
        if !key.starts_with("@object_")
            && style(key).is_none()
            && gate(key).is_none()
            && egg(key).is_none()
        {
            return None;
        }
        let hit = self.entries.iter().position(|e| e.key == key);
        let found = hit.and_then(|at| self.entries.remove(at)).filter(|e| {
            e.files.iter().all(|v| {
                v.path.starts_with(root)
                    && v.path
                        .ancestors()
                        .skip(1)
                        .take_while(|p| *p != root)
                        .all(|p| metadata(p).is_some_and(|m| m.is_dir()))
                    && stamp(v.path.clone(), MAX_PNG).as_ref() == Some(v)
            })
        });
        let entry = if let Some(ready) = found {
            ready
        } else {
            self.assemble(index, root, key)?
        };
        let p = &entry.picture;
        let result = json!({"name":key,"src":p.src,"cutout":true,"icon":false,
            "model":true,"layers":p.layers,"down":entry.down,
            "size":[p.width,p.height],"pivot":[p.anchor_x,p.anchor_y]});
        if self.entries.len() >= 80 {
            self.entries.pop_front();
        }
        self.entries.push_back(entry);
        Some(result)
    }
}
fn compose(
    root: &Path,
    key: &str,
    layers: Vec<Layer>,
    folder: &str,
    scale: f64,
    down: bool,
    mut files: Vec<Stamp>,
) -> Option<Entry> {
    let mut textures = HashMap::new();
    let mut remaining = 6 * 1024 * 1024;
    let mut bytes = 12usize << 20;
    for layer in &layers {
        if textures.contains_key(&layer.sprite) {
            continue;
        }
        if textures.len() >= 128 {
            return None;
        }
        let file = resource(root, folder, &format!("{}.png", layer.sprite), MAX_PNG)?;
        bytes = bytes.checked_sub(file.len)?;
        let pixels = raster::Sheet::decode(&file, &mut remaining)?;
        textures.insert(layer.sprite.clone(), pixels);
        files.push(file);
    }
    let picture = raster::paint(&layers, &textures, scale)?;
    Some(Entry {
        key: key.into(),
        files,
        picture,
        down,
    })
}
