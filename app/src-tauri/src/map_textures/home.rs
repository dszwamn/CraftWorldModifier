//! Static local preview of the normal dwarf base. In items.xml "home"
//! is the main gate AND warehouse. "portal" is a separate level portal.
//! Only the normal skin's setup at t=0 is read. Never interpret file names,
//! events, or scripts supplied by a skeleton or by the WebView.
use super::*;

const ART: &str = "gfx/Spine/buildings/dwarf_base";
const PARTS: [&str; 12] = [
    "box",
    "tool_box_shad",
    "tool_box",
    "chest",
    "ches_shad",
    "bag_shad",
    "bag",
    "back",
    "bottom",
    "bottom_shad",
    "ground",
    "front",
];
const WIDTH: usize = 128;
const HEIGHT: usize = 54;

// The source root is centred horizontally, with y increasing upwards.
// These bounds include the bag at the far left and toolbox at the right.
const SCALE: f64 = WIDTH as f64 / 352.;
#[derive(Clone, Copy, Default)]
struct Pose {
    x: f64,
    y: f64,
    r: f64,
}
fn value(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.)
}
impl Pose {
    fn compose(self, x: f64, y: f64, r: f64) -> Self {
        let (sin, cos) = self.r.sin_cos();
        Self {
            x: self.x + cos * x - sin * y,
            y: self.y + sin * x + cos * y,
            r: self.r + r.to_radians(),
        }
    }
}
struct Layer {
    name: String,
    pose: Pose,
    width: f64,
    height: f64,
    opacity: u8,
}

fn layout(j: &Value) -> Option<Vec<Layer>> {
    let pose = &j["animations"]["main"];
    let skin = &j["skins"]["skin_normal"];
    let mut bones = HashMap::new();
    bones.insert("root", Pose::default());
    for b in j["bones"].as_array()? {
        let name = b["name"].as_str()?;
        if !matches!(name, "gate" | "top" | "box" | "tool_box" | "bag" | "chest") {
            continue;
        }
        let parent = bones.get(b["parent"].as_str()?)?;
        let track = &pose["bones"][name];
        let translation = &track["translate"][0];
        let rotation = &track["rotate"][0];
        let bone = parent.compose(
            value(b, "x") + value(translation, "x"),
            value(b, "y") + value(translation, "y"),
            value(b, "rotation") + value(rotation, "angle"),
        );
        bones.insert(name, bone);
    }
    let mut layers = vec![];
    for slot in j["slots"].as_array()? {
        let id = slot["name"].as_str()?;
        let track = &pose["slots"][id];
        let att = match track["attachment"][0].get("name") {
            Some(v) => v.as_str(),
            None => slot["attachment"].as_str(),
        };
        let Some(att) = att else { continue };
        let part = &skin[id][att];
        let Some(img) = part["name"].as_str().filter(|s| PARTS.contains(s)) else {
            continue;
        };
        let owner = bones.get(slot["bone"].as_str()?)?;
        let pose = owner.compose(value(part, "x"), value(part, "y"), value(part, "rotation"));
        let (width, height) = (part["width"].as_f64()?, part["height"].as_f64()?);
        let rgba = track["color"][0]["color"]
            .as_str()
            .or_else(|| slot["color"].as_str())
            .unwrap_or("ffffffff");
        let opacity = u8::from_str_radix(rgba.get(6..8)?, 16).ok()?;
        if !(1.0..=512.0).contains(&width)
            || !(1.0..=512.0).contains(&height)
            || !(pose.x.abs() <= 192. && pose.y.abs() <= 160. && pose.r.is_finite())
            || opacity == 0
            || layers.len() >= PARTS.len()
        {
            return None;
        }
        layers.push(Layer {
            name: img.to_owned(),
            pose,
            width,
            height,
            opacity,
        });
    }
    // A storage-only image would be misleading. Fail back to the anchor if
    // a skin or animation update changes the anatomy of the gate.
    if layers.len() != PARTS.len() || !PARTS.iter().all(|&s| layers.iter().any(|l| l.name == s)) {
        return None;
    }
    Some(layers)
}

fn draw(out: &mut [u8], layer: &Layer, source: (usize, usize, Tile)) {
    let (w, h, src) = source;
    let p = layer.pose;
    let (sin, cos) = p.r.sin_cos();
    // Supersample the thumbnail in premultiplied alpha to keep thin gold rims.
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let mut sums = [0u32; 4];
            for dy in [0.25, 0.75] {
                for dx in [0.25, 0.75] {
                    let u = (x as f64 + dx - WIDTH as f64 / 2.) / SCALE - p.x;
                    let v = (HEIGHT as f64 - 2. - y as f64 - dy) / SCALE - p.y;
                    let a = (cos * u + sin * v) / layer.width + 0.5;
                    let b = (sin * u - cos * v) / layer.height + 0.5;
                    if !(0.0..1.0).contains(&a) || !(0.0..1.0).contains(&b) {
                        continue;
                    }
                    let i = ((b * h as f64) as usize * w + (a * w as f64) as usize) * 4;
                    let alpha = src[i + 3] as u32;
                    sums[3] += alpha;
                    for c in 0..3 {
                        sums[c] += alpha * src[i + c] as u32;
                    }
                }
            }
            let a = sums[3];
            if a == 0 {
                continue;
            }
            let pixel = [
                (sums[0] / a) as u8,
                (sums[1] / a) as u8,
                (sums[2] / a) as u8,
                ((a * layer.opacity as u32 + 510) / 1020) as u8,
            ];
            let offset = (y * WIDTH + x) * 4;
            over(&mut out[offset..offset + 4], &pixel);
        }
    }
}

fn sources(root: &Path) -> Option<Vec<Stamp>> {
    let mut dir = root.to_owned();
    for element in ART.split('/') {
        dir.push(element);
        if !metadata(&dir)?.is_dir() {
            return None;
        }
    }
    let mut list = vec![stamp(dir.join("dwarf_base.json"), 512 * 1024)?];
    for part in PARTS {
        list.push(stamp(dir.join(format!("{part}.png")), MAX_PNG)?);
    }
    Some(list)
}

pub(super) fn preview(cache: &mut Cache, root: &Path, budget: &mut Budget) -> Option<String> {
    let files = sources(root)?;
    if let Some((previous, src)) = &cache.home {
        if *previous == files {
            return Some(src.clone());
        }
    }
    budget.bytes = budget.bytes.checked_sub(files[0].len)?;
    let data: Value = serde_json::from_slice(&files[0].read()?).ok()?;
    let layers = layout(&data)?;
    let mut pixels = vec![0; 4 * WIDTH * HEIGHT];
    for layer in &layers {
        let file = &files[PARTS.iter().position(|&name| name == layer.name)? + 1];
        budget.bytes = budget.bytes.checked_sub(file.len)?;
        let original = decode_preview(&file.read()?, Frame::Icon, budget)?;
        draw(&mut pixels, layer, original);
    }
    let src = encode(&pixels, WIDTH, HEIGHT)?;
    cache.home = Some((files, src.clone()));
    Some(src)
}
