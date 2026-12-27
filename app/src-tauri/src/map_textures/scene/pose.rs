//! Geometry for a still at the start of a game-defined 2.x pose.
//! Coordinates are in the source's y-up space. PNG UVs start at the top.
use super::*;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default)]
struct Transform {
    x: f64,
    y: f64,
    r: f64,
    sx: f64,
    sy: f64,
}
impl Transform {
    fn point(self, x: f64, y: f64) -> [f64; 2] {
        let (s, c) = self.r.sin_cos();
        [
            self.x + c * x * self.sx - s * y * self.sy,
            self.y + s * x * self.sx + c * y * self.sy,
        ]
    }
}
fn n(v: &Value, k: &str, f: f64) -> f64 {
    v[k].as_f64().unwrap_or(f)
}
fn keys(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array()
        .into_iter()
        .flatten()
        .take_while(|t| n(t, "time", 0.) <= 0.0001)
}
fn at(v: &Value) -> &Value {
    keys(v).last().unwrap_or(&Value::Null)
}
fn bones<'a>(j: &'a Value, anim: &Value) -> Option<(Vec<Transform>, HashMap<&'a str, usize>)> {
    let raw = j["bones"].as_array()?;
    if raw.len() > 512 {
        return None;
    }
    let mut table = Vec::<Transform>::new();
    let mut ids = HashMap::new();
    for b in raw {
        let name = b["name"].as_str()?;
        let parent = if let Some(id) = b["parent"].as_str() {
            *table.get(*ids.get(id)?)?
        } else {
            Transform {
                sx: 1.,
                sy: 1.,
                ..Default::default()
            }
        };
        let tr = &anim["bones"][name];
        let move_by = at(&tr["translate"]);
        let [x, y] = parent.point(
            n(b, "x", 0.) + n(move_by, "x", 0.),
            n(b, "y", 0.) + n(move_by, "y", 0.),
        );
        let r = if b["inheritRotation"] == false {
            0.
        } else {
            parent.r
        } + (n(b, "rotation", 0.) + n(at(&tr["rotate"]), "angle", 0.)).to_radians();
        let sc = at(&tr["scale"]);
        let inherit = b["inheritScale"] != false;
        let sx = n(b, "scaleX", 1.) * n(sc, "x", 1.) * if inherit { parent.sx } else { 1. };
        let sy = n(b, "scaleY", 1.) * n(sc, "y", 1.) * if inherit { parent.sy } else { 1. };
        if ![x, y, r, sx, sy]
            .iter()
            .all(|v| v.is_finite() && v.abs() <= 100000.)
        {
            return None;
        }
        if ids.insert(name, table.len()).is_some() {
            return None;
        }
        table.push(Transform { x, y, r, sx, sy });
    }
    Some((table, ids))
}
fn order<'a>(list: &'a [Value], anim: &Value) -> Option<Vec<&'a Value>> {
    if list.len() > 512 {
        return None;
    }
    let Some(offsets) = at(&anim["drawOrder"])["offsets"].as_array() else {
        return Some(list.iter().collect());
    };
    let mut out = vec![None; list.len()];
    let mut moved = vec![false; list.len()];
    for pair in offsets {
        let i = list.iter().position(|s| s["name"] == pair["slot"])?;
        let to = i.checked_add_signed(isize::try_from(pair["offset"].as_i64()?).ok()?)?;
        if moved[i] || out.get_mut(to)?.replace(&list[i]).is_some() {
            return None;
        }
        moved[i] = true;
    }
    let mut rest = list
        .iter()
        .zip(moved)
        .filter_map(|(slot, m)| (!m).then_some(slot));
    out.into_iter().map(|s| s.or_else(|| rest.next())).collect()
}
fn tint(slot: &Value, track: &Value, part: &Value) -> Option<[u8; 4]> {
    let mut c = [255u8; 4];
    let base = at(&track["color"])["color"]
        .as_str()
        .or_else(|| slot["color"].as_str());
    for col in [base, part["color"].as_str()].into_iter().flatten() {
        if !col.is_ascii() || col.len() != 8 {
            return None;
        }
        for (k, ch) in c.iter_mut().enumerate() {
            *ch = ((*ch as u16 * u16::from_str_radix(&col[k * 2..k * 2 + 2], 16).ok()? + 127) / 255)
                as u8;
        }
    }
    Some(c)
}
fn mesh(
    part: &Value,
    bone: Transform,
    table: &[Transform],
    frame: &Value,
) -> Option<(Vec<Vertex>, Vec<usize>)> {
    let tex = part["uvs"].as_array()?;
    let position = part["vertices"].as_array()?;
    let triangles = part["triangles"].as_array()?;
    if !(6..=4096).contains(&tex.len())
        || tex.len() % 2 != 0
        || triangles.len() % 3 != 0
        || triangles.len() > 24576
        || triangles.is_empty()
        || position.len() > 65536
    {
        return None;
    }
    let indices = triangles
        .iter()
        .map(|v| {
            usize::try_from(v.as_u64()?)
                .ok()
                .filter(|i| *i < tex.len() / 2)
        })
        .collect::<Option<Vec<_>>>()?;
    let offset = frame["offset"].as_u64().unwrap_or(0) as usize;
    let deform = |i: usize| {
        i.checked_sub(offset)
            .and_then(|i| frame["vertices"].get(i))
            .and_then(Value::as_f64)
            .unwrap_or(0.)
    };
    let mut vertices = vec![];
    let mut cursor = position.iter();
    let mut delta = 0;
    for uv in tex.chunks_exact(2) {
        let u = uv[0].as_f64()?;
        let v = uv[1].as_f64()?;
        if u.abs() > 2. || v.abs() > 2. {
            return None;
        }
        let p = if part["type"] == "mesh" {
            let p = bone.point(
                cursor.next()?.as_f64()? + deform(delta),
                cursor.next()?.as_f64()? + deform(delta + 1),
            );
            delta += 2;
            p
        } else {
            let count = cursor.next()?.as_u64()?;
            if !(1..=64).contains(&count) {
                return None;
            }
            let mut sum = [0., 0.];
            let mut total = 0.;
            for _ in 0..count {
                let b = table.get(usize::try_from(cursor.next()?.as_u64()?).ok()?)?;
                let xy = b.point(
                    cursor.next()?.as_f64()? + deform(delta),
                    cursor.next()?.as_f64()? + deform(delta + 1),
                );
                delta += 2;
                let weight = cursor.next()?.as_f64()?;
                sum[0] += xy[0] * weight;
                sum[1] += xy[1] * weight;
                total += weight;
            }
            if (total - 1.0f64).abs() > 0.02 {
                return None;
            }
            sum
        };
        vertices.push(Vertex { p, uv: [u, v] });
    }
    if cursor.next().is_some() {
        return None;
    }
    Some((vertices, indices))
}
fn quad(part: &Value, bone: Transform) -> Option<(Vec<Vertex>, Vec<usize>)> {
    let x = n(part, "x", 0.);
    let y = n(part, "y", 0.);
    let w = part["width"].as_f64()? * n(part, "scaleX", 1.);
    let h = part["height"].as_f64()? * n(part, "scaleY", 1.);
    let (s, c) = n(part, "rotation", 0.).to_radians().sin_cos();
    let mut vertices = Vec::new();
    for [u, v] in [[0., 0.], [1., 0.], [1., 1.], [0., 1.]] {
        let (dx, dy) = ((u - 0.5) * w, (0.5 - v) * h);
        vertices.push(Vertex {
            p: bone.point(x + dx * c - dy * s, y + dx * s + dy * c),
            uv: [u, v],
        });
    }
    Some((vertices, vec![0, 1, 2, 2, 3, 0]))
}
pub(super) fn layers(
    j: &Value,
    animation: &str,
    skins: &[String],
    mirror: bool,
) -> Option<Vec<Layer>> {
    let anim = if animation.is_empty() {
        &Value::Null
    } else {
        j["animations"].get(animation)?
    };
    let (table, ids) = bones(j, anim)?;
    let mut out = vec![];
    let mut skin_names: Vec<&str> = skins.iter().map(String::as_str).collect();
    if skin_names.iter().any(|s| !j["skins"][*s].is_object()) {
        return None;
    }
    skin_names.push("default");
    for slot in order(j["slots"].as_array()?, anim)? {
        let id = slot["name"].as_str()?;
        let track = &anim["slots"][id];
        let attach = match at(&track["attachment"]).get("name") {
            Some(a) => a.as_str(),
            None => slot["attachment"].as_str(),
        };
        let Some(attach) = attach else { continue };
        let Some((skin, part)) = skin_names
            .iter()
            .find_map(|&s| j["skins"][s][id].get(attach).map(|p| (s, p)))
        else {
            continue;
        };
        let rgba = tint(slot, track, part)?;
        if rgba[3] == 0 {
            continue;
        }
        let bone = table[*ids.get(slot["bone"].as_str()?)?];
        if bone.sx.abs() < 0.00001 || bone.sy.abs() < 0.00001 {
            continue;
        }
        let (mut vertices, indices) = match part["type"].as_str().unwrap_or("region") {
            "region" => quad(part, bone)?,
            "mesh" | "skinnedmesh" => mesh(part, bone, &table, at(&anim["ffd"][skin][id][attach]))?,
            "boundingbox" => continue,
            _ => return None,
        };
        if mirror {
            for v in &mut vertices {
                v.p[0] = -v.p[0];
            }
        }
        let sprite = part["path"]
            .as_str()
            .or_else(|| part["name"].as_str())
            .unwrap_or(attach)
            .replace('\\', "/");
        if !safe_path(&sprite) {
            return None;
        }
        out.push(Layer {
            sprite,
            vertices,
            indices,
            rgba,
            additive: slot["additive"] == true || slot["blend"] == "additive",
        });
    }
    (!out.is_empty()).then_some(out)
}
