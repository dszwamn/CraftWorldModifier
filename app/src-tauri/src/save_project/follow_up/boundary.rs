//! A spatial index for checking *one* reviewed room operation. The bounding
//! box locates bystanders. Only the exact strokes and explicitly paired
//! records define targets. Never infer ownership or generate edit commands.
use super::{Report, Result, OUTSIDE};
use ctw_structure::{
    grid_edit::{generation::Scope, Filter, Layer, Stroke},
    object_plan::Area,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

/// Show the actual material of every surviving grotto side even when there
/// is no difference row. IDs in the input dictionaries can be unrelated.
pub(super) fn grotto(
    project: &Value,
    frames: [&ctw_structure::save_map::SaveMap; 3],
    names: &[String],
) -> Result<Option<Vec<[u32; 4]>>> {
    let room = &project["plan"]["map"]["picked_room"];
    let Some(raw) = room.get("intersection") else {
        return Ok(None);
    };
    let proof: crate::save_structures::intersection::Evidence =
        serde_json::from_value(raw.clone()).map_err(|_| INVALID)?;
    let first = frames[0];
    let kept = proof
        .retained_sides(
            room["template_key"].as_str().ok_or(INVALID)?,
            first.width,
            first.height,
        )
        .ok_or(INVALID)?;
    let dict = names
        .iter()
        .enumerate()
        .map(|(i, n)| (n.as_str(), i as u32))
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut rows = Vec::with_capacity(kept.len());
    for (pos, side) in kept {
        let mut values = [0u32; 3];
        for (i, m) in frames.iter().enumerate() {
            let &(f, g) = m.tiles.get(pos).ok_or(INVALID)?;
            let id = if side == 0 { f } else { g };
            if id != u16::MAX {
                let name = m.names.get(&id).ok_or(INVALID)?.to_ascii_lowercase();
                values[i] = *dict.get(name.as_str()).ok_or(INVALID)?;
            }
        }
        if values[0] == 0 || values[0] != values[1] {
            return Err("副本改变了应保留的洞穴图层".into());
        }
        rows.push([side as u32, pos as u32, values[0], values[2]]);
    }
    Ok(Some(rows))
}

const INVALID: &str = "结构的来源、图层或对照范围与重算结果不一致";

#[derive(Deserialize)]
struct Selection {
    scope: Scope,
    area: Area,
    front: usize,
    inner: usize,
}

#[derive(Serialize, Debug)]
pub(super) struct Audit {
    label: String,
    template_key: String,
    area: Area,
    // Room targets / same-cell extras / other inside / one-cell perimeter /
    // independent planned edits in the window. Count each changed field once.
    counts: [usize; 5],
    overridden: usize,
    can_delete: bool,
    ownership_confirmed: bool,
}

fn within(a: Area, col: usize, row: usize) -> bool {
    (a.left..=a.right).contains(&col) && (a.top..=a.bottom).contains(&row)
}

fn markers(map: &Value, s: &Selection, width: usize, height: usize) -> Result<Vec<u8>> {
    let mut marks = vec![0u8; width * height];
    let mut sides = [0usize; 2];
    if !map.is_null() {
        let count = map["clear_segments"].as_u64().ok_or(INVALID)? as usize;
        let steps = map["steps"].as_array().ok_or(INVALID)?;
        if !(1..=8192).contains(&count) || count > steps.len() {
            return Err(INVALID.into());
        }
        for data in &steps[..count] {
            let t: Stroke = serde_json::from_value(data.clone()).map_err(|_| INVALID)?;
            let side = match t.layer {
                Layer::Front if s.scope != Scope::Inner => 0,
                Layer::Inner if s.scope != Scope::Front => 1,
                _ => return Err(INVALID.into()),
            };
            if !within(s.area, t.left, t.top)
                || !within(s.area, t.right, t.bottom)
                || t.left > t.right
                || t.top > t.bottom
                || t.target != u16::MAX
                || !matches!(t.filter, Filter::Only(id) if id != u16::MAX)
            {
                return Err(INVALID.into());
            }
            for y in t.top..=t.bottom {
                for x in t.left..=t.right {
                    let mask = &mut marks[y * width + x];
                    if *mask & (1 << side) != 0 {
                        return Err(INVALID.into());
                    }
                    *mask |= 1 << side;
                    sides[side] += 1;
                }
            }
        }
    }
    if sides != [s.front, s.inner] {
        return Err(INVALID.into());
    }
    Ok(marks)
}

fn object_key(v: &Value) -> Result<(&str, i64, i64)> {
    Ok((
        v["id"].as_str().ok_or(INVALID)?,
        v["col"].as_i64().ok_or(INVALID)?,
        v["row"].as_i64().ok_or(INVALID)?,
    ))
}

// Exclude coordinates outside the map before projecting them to an index.
// A negative row or a coordinate just past the right edge can otherwise
// alias an unrelated tile, including one in the target area.
pub(super) fn audit(
    project: &Value,
    verified: Option<&Value>,
    report: &Report,
) -> Result<Option<Audit>> {
    let map = &project["plan"]["map"];
    let paired = project.get("added_room").or_else(|| map.get("picked_room"));
    let Some(room) = paired.or(verified) else {
        if map.get("room_source").is_some() {
            return Err(INVALID.into());
        }
        return Ok(None);
    };
    let source = paired.unwrap_or(&map["room_source"]);
    let s: Selection = serde_json::from_value(room["selection"].clone()).map_err(|_| INVALID)?;
    let a = s.area;
    let (w, h) = (report.width, report.height);
    if paired.is_some() == verified.is_some()
        || paired.is_some()
            && (source["can_delete"] != false || source["ownership_confirmed"] != false)
        || a.left > a.right
        || a.top > a.bottom
        || a.right >= w
        || a.bottom >= h
        || source["scope"] != serde_json::json!(s.scope)
    {
        return Err(INVALID.into());
    }
    let mut marks = markers(map, &s, w, h)?;
    let border = Area {
        left: a.left.saturating_sub(1),
        top: a.top.saturating_sub(1),
        right: (a.right + 1).min(w - 1),
        bottom: (a.bottom + 1).min(h - 1),
    };
    let mut objects = BTreeSet::new();
    let mut counts = [0; 5];
    for o in &report.object_targets {
        let key @ (_, x, y) = object_key(o)?;
        if x < 0 || y < 0 || x >= w as i64 || y >= h as i64 || !objects.insert(key) {
            return Err(INVALID.into());
        }
        let (x, y) = (x as usize, y as usize);
        if paired.is_some() {
            if !within(a, x, y) {
                return Err(INVALID.into());
            }
            marks[y * w + x] |= 4;
            counts[0] += 1;
        } else if within(border, x, y) {
            counts[4] += 1;
        }
    }
    let zone = |x, y| {
        if marks[y * w + x] != 0 {
            1
        } else if within(a, x, y) {
            2
        } else {
            3
        }
    };
    let mut active = 0;
    for &[side, status, pos, before, expected, _] in &report.layers {
        let i = pos as usize;
        let (x, y) = (i % w, i / w);
        if !within(border, x, y) {
            continue;
        }
        if status as usize == OUTSIDE {
            counts[zone(x, y)] += 1;
        } else if side < 2 && marks[i] & (1 << side) != 0 && before != 0 && expected == 0 {
            counts[0] += 1;
            active += 1;
        } else {
            counts[4] += 1;
        }
    }
    if let Some(rows) = report.objects["rows"].as_array() {
        for row in rows {
            let key @ (_, x, y) = object_key(row)?;
            if !objects.contains(&key) && x >= 0 && y >= 0 && within(border, x as usize, y as usize)
            {
                counts[zone(x as usize, y as usize)] += 1;
            }
        }
    }
    let overridden = (s.front + s.inner).checked_sub(active).ok_or(INVALID)?;
    // Only the unbound map editor allows additional edits after its clear group.
    if (overridden != 0 || counts[4] != 0) && paired.is_some()
        || overridden != 0
            && map["steps"].as_array().map(Vec::len)
                == map["clear_segments"].as_u64().map(|n| n as usize)
    {
        return Err(INVALID.into());
    }
    Ok(Some(Audit {
        label: room["label"].as_str().ok_or(INVALID)?.to_owned(),
        template_key: source["template_key"].as_str().ok_or(INVALID)?.to_owned(),
        area: a,
        counts,
        overridden,
        can_delete: false,
        ownership_confirmed: false,
    }))
}

#[cfg(test)]
mod tests;
