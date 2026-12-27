//! Layout-only objects. All images remain in the local game directory.
use super::*;

fn region(name: &str, cx: f64, cy: f64, w: f64, h: f64, color: [u8; 4]) -> Layer {
    let vertices = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]]
        .into_iter()
        .map(|[u, v]| Vertex {
            uv: [u, v],
            p: [cx + w * (u - 0.5), cy + h * (0.5 - v)],
        })
        .collect();
    Layer {
        sprite: name.to_owned(),
        vertices,
        indices: vec![0, 1, 2, 2, 3, 0],
        rgba: color,
        additive: false,
    }
}
pub(super) fn scene(
    root: &Path,
    id: &str,
    parts: u8,
    files: &mut Vec<Stamp>,
) -> Option<(Vec<Layer>, f64, bool)> {
    let white = [255; 4];
    let mut layers = vec![];
    match id {
        "portal" => {
            // Layouts/obj_portal.xml. Positions have already included each
            // group's origin. Use the board's own masonry, not the shop logo.
            for (stem, x, y, w, h) in [
                ("button", 0., 0., 456., 195.),
                ("block3", 140., 260., 172., 140.),
                ("block5", -139., 262., 173., 143.),
                ("block1", 138., 154., 144., 121.),
                ("block2", -140., 135., 144., 145.),
                ("block4", -4., 251., 242., 133.),
            ] {
                if let Some(index) = stem.strip_prefix("block") {
                    let bit = index.parse::<u8>().ok()?.checked_sub(1)?;
                    if parts & (1 << bit) == 0 {
                        continue;
                    }
                }
                layers.push(region(
                    &format!("level_tiles/tile/Portal/portal_{stem}"),
                    x,
                    y,
                    w,
                    h,
                    white,
                ));
            }
            // The 350-unit world item fits the 448-unit layout button.
            Some((layers, 0.9 * 350. / 448., true))
        }
        "tf_level_portal" => Some((
            vec![region(
                "Two_fortressDLC/spine/environment/Portal_elfs_boss/elfs_portal_prew",
                0.,
                0.,
                512.,
                512.,
                white,
            )],
            0.85,
            true,
        )),
        "tf_elf_portal" | "tf_dwarf_portal" => {
            Some((effects(root, id == "tf_elf_portal", files)?, 1., true))
        }
        _ => None,
    }
}

// Static preview for the two effects without any body sprite. Sample the
// colors and sizes of the real emitter. Positions are deterministic so
// reopening the catalog never shuffles particles. No external particle URI
// can be requested by an XML field.
fn effects(root: &Path, red: bool, files: &mut Vec<Stamp>) -> Option<Vec<Layer>> {
    let (file, edge, glow) = if red {
        ("portal_red.xml", "splash", [197, 80, 80, 140])
    } else {
        ("portal_green.xml", "eki", [60, 255, 60, 140])
    };
    let stamp = gfx_resource(root, "particles", file, 256 << 10)?;
    let data = stamp.read()?;
    let doc = roxmltree::Document::parse_with_options(
        std::str::from_utf8(&data).ok()?,
        roxmltree::ParsingOptions {
            allow_dtd: false,
            nodes_limit: 3000,
        },
    )
    .ok()?;
    let system = |key: &str| {
        doc.root_element()
            .children()
            .find(|n| n.has_tag_name("ParticleSystem") && n.attribute("Texture") == Some(key))
    };
    let oval = system("oval")?;
    let mut layers = vec![
        region("particles/_fog", 0., 75., 146., 192., glow),
        region("particles/_oval", 0., 75., 116., 156., tint_at(oval, 0.)?),
    ];
    for (name, stars) in [(edge, false), ("blured_spikey_star", true)] {
        let node = system(name)?;
        let value = |tag: &str| {
            node.children()
                .find(|n| n.has_tag_name(tag))?
                .children()
                .find(|n| n.has_tag_name("Point"))?
                .attribute("y")?
                .parse::<f64>()
                .ok()
                .filter(|x| (0.1..=256.).contains(x))
        };
        let count = (value("Number")?.round() as usize).clamp(4, 32);
        let w = value(if stars { "Size" } else { "SizeX" })?;
        let h = value(if stars { "Size" } else { "SizeY" })?;
        let (sx, sy) = if stars { (43., 66.) } else { (32., 54.) };
        for i in 0..count {
            let angle = (i as f64 + 0.38) * std::f64::consts::TAU / count as f64;
            let age = 0.1 + ((i * 7 + 3) % 17) as f64 * 0.043;
            let radius = if stars {
                0.84 + (i % 5) as f64 * 0.087
            } else {
                1.
            };
            let (x, y) = (sx * radius * angle.cos(), 75. + sy * radius * angle.sin());
            let mut part = region(
                &format!("particles/_{name}"),
                x,
                y,
                w,
                h,
                tint_at(node, age)?,
            );
            part.additive = node.attribute("Intense") == Some("1");
            let (sin, cos) = angle.sin_cos();
            for v in &mut part.vertices {
                let (u, vv) = (v.p[0] - x, v.p[1] - y);
                v.p = [x + u * cos - vv * sin, y + u * sin + vv * cos];
            }
            layers.push(part);
        }
    }
    files.push(stamp);
    Some(layers)
}

fn tint_at(node: roxmltree::Node<'_, '_>, time: f64) -> Option<[u8; 4]> {
    let colors = node.children().find(|n| n.has_tag_name("Colors"))?;
    let mut rgba = [255; 4];
    for (k, channel) in rgba.iter_mut().enumerate() {
        let mut previous = None;
        for point in colors
            .children()
            .filter(|p| p.has_tag_name(if k == 3 { "Alpha" } else { "Color" }))
        {
            let at = point.attribute("Time")?.parse::<f64>().ok()?;
            let v = if k == 3 {
                point.attribute("a")?
            } else {
                point.attribute("color")?.split('|').nth(k)?
            };
            let value = v.parse::<u8>().ok()? as f64;
            if at > time {
                if let Some((t0, v0)) = previous {
                    *channel = (v0 + (value - v0) * (time - t0) / (at - t0)) as u8;
                }
                break;
            }
            *channel = value as u8;
            previous = Some((at, value));
        }
    }
    let visibility = node
        .children()
        .find(|n| n.has_tag_name("Visibility"))?
        .children()
        .find(|n| n.has_tag_name("Point"))?
        .attribute("y")?
        .parse::<f64>()
        .ok()?;
    rgba[3] = (rgba[3] as f64 * (visibility / 100.).clamp(0., 1.)) as u8;
    Some(rgba)
}
