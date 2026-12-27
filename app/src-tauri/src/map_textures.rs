//! Local, on-demand map and item previews. UI names are lookup keys, never file names.
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::SystemTime,
};

const SIDE: usize = 32;
const MAX_NAMES: usize = 64;
const MAX_XML: usize = 2 << 20;
const MAX_PNG: usize = 4 << 20;
const MAX_PIXELS: usize = 1024 * 1024;
type Tile = Vec<u8>;

mod home;
mod icons;
mod scene;
pub(crate) mod scenery;

// Serialize decodes and share a single catalog across WebView requests.
static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn map_block_tiles(names: Vec<String>) -> serde_json::Value {
    render_local(requested(names), Cache::render).unwrap_or_else(|| json!({"ok":true, "tiles":[]}))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn item_icons(names: Vec<String>) -> serde_json::Value {
    render_local(icons::requested(names), Cache::render_icons)
        .unwrap_or_else(|| json!({"ok":true, "icons":{}}))
}

fn render_local(
    names: Vec<String>,
    render: fn(&mut Cache, &Path, Vec<String>) -> Value,
) -> Option<Value> {
    if names.is_empty() {
        return None;
    }
    let root = crate::find_game_directory()?;
    let mut cache = CACHE.get_or_init(Default::default).lock().ok()?;
    Some(render(&mut cache, &root, names))
}

fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 96
        && s.trim() == s
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_- ".contains(&b))
}

// Reserved preview keys cannot collide with block names or select a path.
// The game's Water layers are independent of the block catalog and item icons.
fn water_stem(key: &str) -> Option<&'static str> {
    Some(match key {
        "@water_lv1" => "lv1",
        "@water_lv2" => "lv2",
        "@water_lv3" => "lv3",
        "@water_lv4" => "lv4",
        "@water_lv5" => "lv5",
        "@water_surface" => "lv5_up",
        "@water_gradient" => "bg_gradient",
        "@water_full" => "bg_full",
        _ => return None,
    })
}

fn requested(names: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    names
        .into_iter()
        .take(MAX_NAMES)
        .filter(|s| {
            (valid_name(s) || water_stem(s).is_some() || scenery::key(s))
                && seen.insert(s.to_ascii_lowercase())
        })
        .collect()
}

#[derive(Clone, Eq, PartialEq, Hash)]
struct Stamp {
    path: PathBuf,
    len: usize,
    modified: Option<SystemTime>,
}

// Check components before descending, including Windows junctions.
fn metadata(path: &Path) -> Option<fs::Metadata> {
    let meta = fs::symlink_metadata(path).ok()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return None;
        }
    }
    (!meta.is_symlink()).then_some(meta)
}

fn stamp(path: PathBuf, limit: usize) -> Option<Stamp> {
    let meta = metadata(&path)?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > limit as u64 {
        return None;
    }
    Some(Stamp {
        path,
        len: meta.len() as usize,
        modified: meta.modified().ok(),
    })
}

impl Stamp {
    fn read(&self) -> Option<Vec<u8>> {
        let mut buf = Vec::with_capacity(self.len);
        fs::File::open(&self.path)
            .ok()?
            .take(self.len as u64 + 1)
            .read_to_end(&mut buf)
            .ok()?;
        (buf.len() == self.len).then_some(buf)
    }
}

fn entries(dir: &Path, max: usize) -> Vec<PathBuf> {
    if !metadata(dir).is_some_and(|m| m.is_dir()) {
        return vec![];
    }
    let mut paths: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .take(max)
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    paths.sort();
    paths
}

fn catalogs(root: &Path) -> Vec<Stamp> {
    let mods = root.join("mods");
    let mut roots = vec![root.to_owned()];
    if metadata(&mods).is_some_and(|m| m.is_dir()) {
        let settings = stamp(mods.join("mods.txt"), 65536)
            .and_then(|f| f.read())
            .and_then(|b| String::from_utf8(b).ok())
            .unwrap_or_default();
        let disabled: HashSet<_> = settings
            .lines()
            .filter_map(|line| {
                let mut parts = line.split(';').skip(1);
                let id = parts.next()?.trim();
                (!parts.next()?.trim().eq_ignore_ascii_case("enabled"))
                    .then(|| id.to_ascii_lowercase())
            })
            .collect();
        for dir in entries(&mods, 128) {
            if let Some(id) = dir.file_name().and_then(|s| s.to_str()) {
                if !disabled.contains(&id.to_ascii_lowercase())
                    && metadata(&dir).is_some_and(|m| m.is_dir())
                {
                    roots.push(dir);
                }
            }
        }
    }
    let mut files = Vec::new();
    let mut remaining = 12 << 20;
    for base in roots {
        for path in entries(&base.join("data"), 1024) {
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let name = name.to_ascii_lowercase();
            if !(name.starts_with("blocks")
                || name.starts_with("craft_resources")
                || (base == root && name.starts_with("spineanimations"))
                || name == "items.xml"
                || name.starts_with("items_"))
                || !name.ends_with(".xml")
            {
                continue;
            }
            if let Some(file) = stamp(path, MAX_XML.min(remaining)) {
                remaining -= file.len;
                files.push(file);
                if files.len() == 128 {
                    return files;
                }
            }
        }
    }
    files
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Frame {
    Image,
    Grounded,
    Icon,
    IconCrop((usize, usize), (usize, usize, usize, usize)),
    Atlas((usize, usize), (usize, usize, usize, usize)),
}

impl Frame {
    // Sheet size and first variant of each element in the game's
    // data/{wall,column,bridge,roof}_atlas.csv files.
    fn atlas(element: &str) -> Option<Self> {
        Some(match element {
            "block" => Self::Atlas((512, 256), (0, 0, 100, 100)),
            "corner_left" => Self::Atlas((512, 256), (0, 100, 100, 100)),
            "corner_right" => Self::Atlas((512, 256), (100, 100, 100, 100)),
            "ceiling" => Self::Atlas((512, 256), (0, 200, 100, 56)),
            "wall_left" => Self::Atlas((512, 256), (200, 100, 50, 100)),
            "wall_right" => Self::Atlas((512, 256), (300, 100, 50, 100)),
            "column_base" => Self::Atlas((128, 512), (0, 400, 100, 100)),
            "column_top" => Self::Atlas((128, 512), (0, 0, 100, 100)),
            "column_tile" => Self::Atlas((128, 512), (0, 100, 100, 100)),
            "column_bottom" => Self::Atlas((128, 512), (0, 300, 100, 100)),
            "bridge_center" => Self::Atlas((256, 256), (0, 0, 100, 100)),
            "bridge_edge" => Self::Atlas((256, 256), (0, 100, 100, 100)),
            "bridge_tile" => Self::Atlas((256, 256), (0, 200, 100, 56)),
            "bridge_column" => Self::Atlas((256, 256), (100, 100, 100, 100)),
            "roof_tile" => Self::Atlas((512, 128), (156, 0, 100, 128)),
            "roof_left" => Self::Atlas((512, 128), (0, 0, 156, 128)),
            "roof_right" => Self::Atlas((512, 128), (356, 0, 156, 128)),
            _ => return None,
        })
    }

    fn rect(self, width: usize, height: usize) -> Option<(usize, usize, usize, usize)> {
        match self {
            Self::Image | Self::Grounded | Self::Icon => Some((0, 0, width, height)),
            Self::IconCrop(sheet, (x, y, w, h))
                if sheet == (width, height)
                    && w > 0
                    && h > 0
                    && x.checked_add(w)? <= width
                    && y.checked_add(h)? <= height =>
            {
                Some((x, y, w, h))
            }
            Self::Atlas(sheet, crop) if sheet == (width, height) => Some(crop),
            _ => None,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
struct Texture {
    base: PathBuf,
    stem: String,
    explicit_png: bool,
    frame: Frame,
}

fn safe_component(s: &str) -> bool {
    if !valid_name(s) {
        return false;
    }
    let upper = s.to_ascii_uppercase();
    !matches!(upper.as_str(), "CON" | "NUL" | "PRN" | "AUX")
        && !(upper.len() == 4
            && (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.as_bytes()[3].is_ascii_digit())
}

fn texture(node: roxmltree::Node<'_, '_>, root: &Path, owner: &Path) -> Option<Texture> {
    let (file, frame) = if let Some(element) = node.attribute("atlas_element") {
        // Wall/column segments inherit the atlas from the enclosing block.
        let path = node
            .attribute("atlas")
            .or_else(|| node.parent()?.parent()?.attribute("atlas"))?;
        let frame = if owner == root
            && path.eq_ignore_ascii_case(
                "gfx/CommonEnd23/spine/environment/maple_tree/maple_tree_prew.png",
            ) {
            // This preview is three 32px pieces with 6px top padding, not the
            // regular column atlas. Do not sample the empty fourth cell.
            let y = match element {
                "column_base" | "column_top" => 6,
                "column_tile" => 38,
                "column_bottom" => 70,
                _ => return None,
            };
            Frame::Atlas((32, 128), (0, y, 32, 32))
        } else {
            Frame::atlas(element)?
        };
        (path, frame)
    } else {
        let source = node
            .attribute("file")
            .filter(|s| !s.is_empty())
            .or_else(|| {
                node.children()
                    .find(|n| n.has_tag_name("file"))?
                    .attribute("path")
            })
            .or_else(|| node.attribute("preview").filter(|s| !s.is_empty()));
        // Some animated scenery only declares a Spine rig. Use the matching
        // static preview shipped by the game, never a whole animation sheet.
        let path = match source {
            Some(path) => path,
            None if owner == root => match (node.attribute("name")?, node.attribute("spine")?) {
                ("growth_wheat", "wheat") => "gfx/level_tiles/map_obj/wheat.png",
                ("blueberries_bush", "blueberries_bush") => {
                    "gfx/CommonEnd23/spine/environment/blueberries_bush/blueberries_bush_01.png"
                }
                (
                    "glowing_growth_green_01"
                    | "glowing_growth_green_02"
                    | "glowing_growth_green_03",
                    "glowing_growth",
                ) => "gfx/GrottoesDLC/item_icons/glowing_growth_green_icon.png",
                (
                    "glowing_growth_blue_01" | "glowing_growth_blue_02" | "glowing_growth_blue_03",
                    "glowing_growth",
                ) => "gfx/GrottoesDLC/item_icons/glowing_growth_blue_icon.png",
                ("glowing_growth_pink_01", "glowing_growth") => {
                    "gfx/GrottoesDLC/item_icons/glowing_growth_pink_icon.png"
                }
                _ => return None,
            },
            None => return None,
        };
        // Flat world props such as the lighthouse chest are scaled to the
        // cell width and sit on its floor. Never stretch them into squares.
        let attrs = node.attribute("properties").unwrap_or_default();
        let has = |key: &str| attrs.split(',').any(|p| p.trim() == key);
        let grounded = node.has_tag_name("block")
            && node.attribute("file") == Some(path)
            && has("draw_align=down")
            && has("scale_xaxis");
        (
            path,
            if grounded {
                Frame::Grounded
            } else {
                Frame::Image
            },
        )
    };
    texture_file(file, frame, root, owner)
}

fn texture_file(file: &str, frame: Frame, root: &Path, owner: &Path) -> Option<Texture> {
    if file.len() > 320 {
        return None;
    }
    let normalized = file.replace('\\', "/");
    let (base, path) = match normalized.strip_prefix("%mod%/") {
        Some(rest) if owner != root => (owner, rest),
        _ => (root, normalized.as_str()),
    };
    let relative = path.strip_prefix("gfx/")?;
    let explicit_png = relative.to_ascii_lowercase().ends_with(".png");
    let stem = if explicit_png {
        &relative[..relative.len() - 4]
    } else {
        relative
    };
    let mut parts = stem.split('/');
    let leaf = parts.next_back()?;
    if parts.clone().count() >= 12 || !parts.all(safe_component) {
        return None;
    }
    if !safe_component(leaf) && !(frame == Frame::Icon && explicit_png && icons::safe_leaf(leaf)) {
        return None;
    }
    Some(Texture {
        base: base.to_owned(),
        stem: stem.to_owned(),
        // A bare inventory file is an exact PNG stem, never a tile sequence.
        explicit_png: explicit_png || frame == Frame::Icon,
        frame,
    })
}

impl Texture {
    fn locate(&self) -> Option<Stamp> {
        let mut dir = self.base.join("gfx");
        let mut parts = self.stem.split('/');
        let stem = parts.next_back()?;
        if !metadata(&dir)?.is_dir() {
            return None;
        }
        for component in parts {
            dir.push(component);
            if !metadata(&dir)?.is_dir() {
                return None;
            }
        }
        // The game uses both bare stems and sequences starting at 0 or 1.
        if self.explicit_png {
            return stamp(dir.join(format!("{stem}.png")), MAX_PNG);
        }
        for suffix in ["", "1", "0", "01", "00"] {
            if let Some(file) = stamp(dir.join(format!("{stem}{suffix}.png")), MAX_PNG) {
                return Some(file);
            }
        }
        None
    }
}

#[derive(Default)]
struct Block {
    base: Option<Texture>,
    children: HashMap<String, Option<Texture>>,
    import: Option<String>,
}

#[derive(Default)]
struct Index {
    scene: scene::Registry,
    blocks: HashMap<String, Option<Block>>,
    short: HashMap<String, Option<Texture>>,
    items: HashMap<String, Option<Texture>>,
    objects: HashMap<String, Option<Texture>>,
    // Only an explicit resource.build link can supply a stand-in for a
    // dynamic block without a static tile. Never join on numeric item IDs.
    previews: HashMap<String, Option<Texture>>,
    count: usize,
}

fn unique(map: &mut HashMap<String, Option<Texture>>, key: String, value: Option<Texture>) {
    map.entry(key)
        .and_modify(|old| {
            if *old != value {
                *old = None;
            }
        })
        .or_insert(value);
}

impl Index {
    fn parse(&mut self, xml: &str, root: &Path, source: &Path) {
        let Some(owner) = source.parent().and_then(Path::parent) else {
            return;
        };
        let item_catalog = icons::is_catalog(source);
        // Some mods use invalid dashed XML comments as section dividers.
        // Remove whole comments, including any commented-out block definitions.
        let mut clean = String::new();
        let mut rest = xml;
        while let Some((before, after)) = rest.split_once("<!--") {
            clean.push_str(before);
            clean.push(' ');
            let Some((_, tail)) = after.split_once("-->") else {
                return;
            };
            rest = tail;
        }
        clean.push_str(rest);
        let options = roxmltree::ParsingOptions {
            allow_dtd: false,
            nodes_limit: 50000,
        };
        let Ok(doc) = roxmltree::Document::parse_with_options(&clean, options) else {
            return;
        };
        if owner == root
            && source
                .file_name()
                .and_then(|v| v.to_str())
                .is_some_and(|s| s.to_ascii_lowercase().starts_with("spineanimations"))
        {
            self.scene.definitions(&doc);
            return;
        }
        if source
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.to_ascii_lowercase().starts_with("items"))
        {
            self.index_objects(&doc, root, owner);
            return;
        }
        for node in doc
            .root_element()
            .children()
            .filter(|n| n.has_tag_name("resource"))
        {
            if item_catalog {
                icons::index_resource(&mut self.items, node, root, owner, source);
            }
            if self.previews.len() >= 16000 {
                // The map preview limit is independent of the inventory index.
                continue;
            }
            let Some(build) = node.attribute("build").filter(|s| valid_name(s)) else {
                continue;
            };
            if let Some(preview) = texture(node, root, owner) {
                unique(
                    &mut self.previews,
                    build.to_ascii_lowercase(),
                    Some(preview),
                );
            }
        }
        for node in doc
            .root_element()
            .children()
            .filter(|n| n.has_tag_name("block"))
        {
            let Some(name) = node.attribute("name").filter(|s| valid_name(s)) else {
                continue;
            };
            if self.count >= 16000 {
                return;
            }
            self.count += 1;
            let mut block = Block {
                base: texture(node, root, owner),
                ..Block::default()
            };
            for group in node.children().filter(|n| n.is_element()) {
                let overlay = group.has_tag_name("childs");
                if overlay {
                    block.import = group
                        .attribute("import_from")
                        .filter(|s| valid_name(s))
                        .map(str::to_ascii_lowercase);
                } else if !matches!(group.tag_name().name(), "wall" | "collumn" | "row") {
                    continue;
                }
                let mut trunk = 0;
                for child in group.children().filter(|n| n.has_tag_name("block")) {
                    let Some(key) = child.attribute("name").filter(|s| valid_name(s)) else {
                        continue;
                    };
                    if self.count >= 16000 {
                        return;
                    }
                    self.count += 1;
                    let layer = texture(child, root, owner);
                    if overlay {
                        unique(&mut self.short, key.to_ascii_lowercase(), layer.clone());
                        unique(&mut block.children, key.to_ascii_lowercase(), layer);
                    } else {
                        // These are standalone pieces, e.g. topwall_mine and
                        // trunkcollumn_ancient_1, not overlays on the parent.
                        let part = if key == "trunk" {
                            let part = format!("trunk{name}_{trunk}");
                            trunk += 1;
                            part
                        } else {
                            format!("{key}{name}")
                        };
                        unique(&mut self.short, part.to_ascii_lowercase(), layer);
                    }
                }
            }
            self.blocks
                .entry(name.to_ascii_lowercase())
                .and_modify(|v| *v = None)
                .or_insert(Some(block));
        }
    }

    fn lookup(&self, name: &str) -> Option<(&Texture, Option<&Texture>)> {
        let key = name.to_ascii_lowercase();
        if let Some(block) = self.blocks.get(&key) {
            let block = block.as_ref()?;
            return Some((
                block
                    .base
                    .as_ref()
                    .or_else(|| self.previews.get(&key)?.as_ref())?,
                None,
            ));
        }
        let mut found = None;
        for (at, _) in key.match_indices('_') {
            let Some(Some(parent)) = self.blocks.get(&key[..at]) else {
                continue;
            };
            let mut block = parent;
            let child = &key[at + 1..];
            // Resolve imports lazily, with local overrides and a cycle bound.
            for _ in 0..8 {
                if let Some(layer) = block.children.get(child) {
                    if found.is_some() {
                        return None;
                    }
                    found = Some((parent.base.as_ref()?, Some(layer.as_ref()?)));
                    break;
                }
                let Some(next) = block
                    .import
                    .as_ref()
                    .and_then(|k| self.blocks.get(k))
                    .and_then(Option::as_ref)
                else {
                    break;
                };
                block = next;
            }
        }
        found.or_else(|| Some((self.short.get(&key)?.as_ref()?, None)))
    }
}

#[derive(Default)]
struct Cache {
    files: Vec<Stamp>,
    index: Index,
    thumbs: HashMap<(Stamp, Frame), Tile>,
    icons: icons::Thumbnails,
    home: Option<(Vec<Stamp>, String)>,
    scenes: scene::Pictures,
}

impl Cache {
    fn refresh_index(&mut self, root: &Path) {
        let files = catalogs(root);
        if files != self.files {
            self.index = Index::default();
            self.thumbs.clear();
            self.icons = icons::Thumbnails::default();
            self.home = None;
            self.scenes = Default::default();
            for file in &files {
                if let Some(data) = file.read() {
                    if let Ok(xml) = std::str::from_utf8(&data) {
                        self.index.parse(xml, root, &file.path);
                    }
                }
            }
            self.files = files;
        }
    }

    fn render(&mut self, root: &Path, names: Vec<String>) -> Value {
        if names.iter().any(|name| water_stem(name).is_none()) {
            self.refresh_index(root);
        }
        let mut budget = Budget {
            bytes: 32 << 20,
            pixels: 16 * MAX_PIXELS,
        };
        let tiles: Vec<_> = names
            .into_iter()
            .filter_map(|name| {
                if scenery::key(&name) {
                    return self.scenic(root, &name, &mut budget);
                }
                let water = water_stem(&name).map(|stem| Texture {
                    base: root.to_owned(),
                    stem: format!("level_tiles/tile/Water/{stem}"),
                    explicit_png: true,
                    frame: Frame::Image,
                });
                let (base, overlay) = match &water {
                    Some(texture) => (texture, None),
                    None => self.index.lookup(&name)?,
                };
                let mut tile = thumbnail(&mut self.thumbs, base, &mut budget).or_else(|| {
                    if overlay.is_some() || water.is_some() {
                        return None;
                    }
                    let fallback = self
                        .index
                        .previews
                        .get(&name.to_ascii_lowercase())?
                        .as_ref()?;
                    if base == fallback {
                        return None;
                    }
                    thumbnail(&mut self.thumbs, fallback, &mut budget)
                })?;
                if let Some(layer) = overlay {
                    over(&mut tile, &thumbnail(&mut self.thumbs, layer, &mut budget)?);
                }
                let src = encode(&tile, SIDE, SIDE)?;
                // Transparent foliage and torches must show the terrain behind
                // them, not their placeholder colors in a solid square.
                let cutout = tile.chunks_exact(4).any(|p| p[3] < 255);
                Some(json!({"name":name, "src":src, "cutout":cutout}))
            })
            .collect();
        json!({"ok":true, "tiles":tiles})
    }
}

struct Budget {
    bytes: usize,
    pixels: usize,
}

fn thumbnail(
    cache: &mut HashMap<(Stamp, Frame), Tile>,
    texture: &Texture,
    budget: &mut Budget,
) -> Option<Tile> {
    let key = (texture.locate()?, texture.frame);
    if let Some(tile) = cache.get(&key) {
        return Some(tile.clone());
    }
    budget.bytes = budget.bytes.checked_sub(key.0.len)?;
    let tile = decode(&key.0.read()?, texture.frame, budget)?;
    if cache.len() >= 256 {
        cache.clear();
    }
    cache.insert(key, tile.clone());
    Some(tile)
}

fn decode(bytes: &[u8], frame: Frame, budget: &mut Budget) -> Option<Tile> {
    decode_preview(bytes, frame, budget).map(|(_, _, tile)| tile)
}

fn decode_preview(bytes: &[u8], frame: Frame, budget: &mut Budget) -> Option<(usize, usize, Tile)> {
    let mut decoder =
        png::Decoder::new_with_limits(Cursor::new(bytes), png::Limits { bytes: 12 << 20 });
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let header = decoder.read_header_info().ok()?;
    let (width, height) = (header.width as usize, header.height as usize);
    if !(1..=2048).contains(&width) || !(1..=2048).contains(&height) || width * height > MAX_PIXELS
    {
        return None;
    }
    let (left, top, w, h) = frame.rect(width, height)?;
    budget.pixels = budget.pixels.checked_sub(width * height)?;
    let mut reader = decoder.read_info().ok()?;
    if reader.info().animation_control.is_some() {
        return None;
    }
    let size = reader.output_buffer_size()?;
    if size > MAX_PIXELS * 4 {
        return None;
    }
    let mut pixels = vec![0; size];
    let out = reader.next_frame(&mut pixels).ok()?;
    reader.finish().ok()?;
    let channels = out.color_type.samples();
    if out.width as usize != width
        || out.height as usize != height
        || out.bit_depth != png::BitDepth::Eight
        || out.color_type == png::ColorType::Indexed
        || size != width * height * channels
    {
        return None;
    }
    // Average premultiplied colors so transparent RGB never creates dark fringes.
    // Narrow strips (water) are expanded, preserving their original alpha.
    let (cols, rows) = if matches!(frame, Frame::Icon | Frame::IconCrop(..)) {
        icons::size(w, h)
    } else if frame == Frame::Grounded && w > h {
        (SIDE, ((SIDE * h + w / 2) / w).clamp(1, SIDE))
    } else {
        (SIDE, SIDE)
    };
    let mut tile = Vec::with_capacity(cols * rows * 4);
    if frame == Frame::Grounded {
        tile.resize((SIDE - rows) * cols * 4, 0);
    }
    for y in 0..rows {
        let y0 = top + y * h / rows;
        let y1 = (top + (y + 1) * h / rows).max(y0 + 1);
        for x in 0..cols {
            let x0 = left + x * w / cols;
            let x1 = (left + (x + 1) * w / cols).max(x0 + 1);
            let mut rgb = [0u32; 3];
            let mut alpha = 0u32;
            for row in y0..y1 {
                for col in x0..x1 {
                    let i = (row * width + col) * channels;
                    let p = &pixels[i..i + channels];
                    let a = if channels == 2 || channels == 4 {
                        p[channels - 1]
                    } else {
                        255
                    } as u32;
                    for c in 0..3 {
                        rgb[c] += p[if channels < 3 { 0 } else { c }] as u32 * a;
                    }
                    alpha += a;
                }
            }
            let count = ((y1 - y0) * (x1 - x0)) as u32;
            tile.extend(rgb.map(|v| ((v + alpha / 2) / alpha.max(1)) as u8));
            tile.push(((alpha + count / 2) / count) as u8);
        }
    }
    tile.chunks_exact(4).any(|p| p[3] != 0).then_some((
        cols,
        if frame == Frame::Grounded { SIDE } else { rows },
        tile,
    ))
}

fn over(base: &mut [u8], layer: &[u8]) {
    for (dst, src) in base.chunks_exact_mut(4).zip(layer.chunks_exact(4)) {
        let a = src[3] as u32;
        let fg = a * 255;
        let bg = dst[3] as u32 * (255 - a);
        let total = fg + bg;
        for c in 0..3 {
            dst[c] = ((src[c] as u32 * fg + dst[c] as u32 * bg + total / 2) / total.max(1)) as u8;
        }
        dst[3] = ((total + 127) / 255) as u8;
    }
}

fn encode(tile: &[u8], width: usize, height: usize) -> Option<String> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(tile).ok()?;
    writer.finish().ok()?;
    Some(format!("data:image/png;base64,{}", STANDARD.encode(bytes)))
}

#[cfg(test)]
mod tests;
