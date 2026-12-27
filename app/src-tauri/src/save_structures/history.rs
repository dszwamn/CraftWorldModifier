//! Compare only the layers and fixed anchors of a fully matched template.
//! Either observation can supply the outline. Missing registrations in the
//! second file must not make an earlier, now empty room disappear from review.
use super::{generation, in_area, object_value_with, report_with, save_objects, Observation, Result, SaveMap};
#[cfg(test)]
use super::object_value;
use crate::room_history;
use ctw_structure::room_review::{Baseline, Outline, World};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

const LIMIT: usize = 256;
const BAD: &str = "结构的逐层计数、锚点或登记位置不一致";

#[derive(Clone)]
struct Pattern {
    index: usize,
    label: String,
    outline: Outline,
    serials: Vec<u32>,
    key: String,
}

struct Frame {
    world: World,
    objects: Observation,
    patterns: Vec<Pattern>,
    candidates: usize,
    warning: Value,
}

impl Frame {
    fn load(map: SaveMap, table: Observation, levels: &Path) -> Result<Self> {
        Self::load_keyed(map, table, levels).map(|(frame, _)| frame)
    }
    fn load_keyed(map: SaveMap, table: Observation, levels: &Path) -> Result<(Self, Vec<Value>)> {
        let mut patterns = Vec::new();
        let (summary, _) = report_with(&map, &table, Some(levels), None, |index, row, used| {
            let outline = room_history::outline(row).ok_or(BAD)?;
            if table.rooms[index].area != outline.area {
                return Err(BAD.into());
            }
            let serials = used
                .iter()
                .map(|&i| table.objects[i].serial)
                .collect::<Vec<_>>();
            let label = room_history::label(row);
            let key = identity(&map, &outline, &label, table.rooms[index].kind)?;
            patterns.push(Pattern {
                index,
                label,
                outline,
                serials,
                key,
            });
            Ok(())
        })?;
        let keys = summary["rooms"]
            .as_array()
            .ok_or(BAD)?
            .iter()
            .map(|room| room["template_key"].clone())
            .collect();
        Ok((
            Self {
                world: generation::grid_view(map, &table)?,
                objects: table,
                patterns,
                candidates: summary["near"].as_u64().ok_or(BAD)? as usize,
                warning: summary["warning"].clone(),
            },
            keys,
        ))
    }
    fn has_outside(&self) -> bool {
        self.objects.objects.iter().any(|o| !o.on_map)
    }
    fn info(&self) -> Value {
        let names = crate::item_display_names(&crate::read_config());
        let outside: Vec<_> = self
            .objects
            .objects
            .iter()
            .filter(|o| !o.on_map)
            .map(|o| object_value_with(o, &names))
            .collect();
        json!({"registered":self.objects.rooms.len(),"matches":self.patterns.len(),
            "candidates":self.candidates,"warning":self.warning,"outside":outside,
            "moving":self.objects.objects.iter().filter(|o|o.moving()).count()})
    }
}

// Registration order, file-local material numbers and object serials may
// change independently. Pair outlines only when the complete geometry,
// canonical materials and anchor locations occur once in each observation.
fn identity(map: &SaveMap, outline: &Outline, label: &str, kind: u32) -> Result<String> {
    let material = |id: Option<u16>| {
        id.map(|n| map.names.get(&n).map(|s| s.to_ascii_lowercase()).ok_or(BAD))
            .transpose()
    };
    let mut layers = Vec::new();
    for &(index, f, g) in &outline.expected {
        layers.push((index, material(f)?, material(g)?));
    }
    layers.sort_unstable();
    let mut anchors = outline.objects.clone();
    anchors.sort_unstable();
    let bytes = serde_json::to_vec(&(kind, label, outline.area, layers, anchors))
        .map_err(|e| e.to_string())?;
    Ok(crate::save_snapshots::digest(&bytes))
}

fn review_room(
    first: &Frame,
    second: &Frame,
    pattern: &Pattern,
    from_second: bool,
    paired: Option<usize>,
    local_only: bool,
) -> Result<Value> {
    let (reference, other) = if from_second {
        (second, first)
    } else {
        (first, second)
    };
    let baseline = Baseline {
        world: reference.world.clone(),
        outline: pattern.outline.clone(),
        label: pattern.label.clone(),
    };
    let diff = baseline.compare(&other.world)?;
    let area = pattern.outline.area;
    let width = area.right - area.left + 1;
    let height = area.bottom - area.top + 1;
    let mut layers = Vec::new();
    let mut counts = [0usize; 4];
    // One row per expected layer. Never extend to the other side of a
    // shared cell. Non-template changes in and around the room stay separate.
    for &(i, f, g) in &pattern.outline.expected {
        let (col, row) = (area.left + i % width, area.top + i / width);
        let position = row * first.world.width + col;
        let glyph = diff.grid[i / width].as_bytes()[i % width] as char;
        let status = glyph.to_digit(16).ok_or(BAD)? as usize;
        for (side, id) in [f, g].into_iter().enumerate() {
            let code = (status >> (side * 2)) & 3;
            if (code == 0) != id.is_none() {
                return Err(BAD.into());
            }
            counts[code] += 1;
            if code < 2 || layers.len() >= LIMIT {
                continue;
            }
            let label = |w: &World| -> Result<Value> {
                let (a, b) = w.tiles[position];
                let n = if side == 0 { a } else { b };
                if n == u16::MAX {
                    return Ok(Value::Null);
                }
                Ok(json!(w.materials.get(&n).ok_or(BAD)?))
            };
            layers.push(json!([
                col,
                row,
                side,
                label(&first.world)?,
                label(&second.world)?
            ]));
        }
    }
    if counts[1..] != [diff.unchanged, diff.cleared, diff.replaced] {
        return Err(BAD.into());
    }
    let traces = save_objects::trace_room_anchors(
        &other.objects,
        &reference.objects,
        &pattern.serials,
        first.world.width,
        first.world.height,
    )?;
    let mut expected = pattern
        .outline
        .objects
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>();
    let mut records = Vec::new();
    let names = crate::item_display_names(&crate::read_config());
    let mut matched = 0;
    let mut missing = 0;
    let mut multiple = 0;
    for trace in traces {
        let obj = &trace.current;
        if !expected.remove(&obj.anchor().ok_or(BAD)?) {
            return Err(BAD.into());
        }
        match trace.previous.len() {
            0 => missing += 1,
            1 => matched += 1,
            _ => multiple += 1,
        }
        let registrations = |s: &Frame| {
            s.objects
                .rooms
                .iter()
                .enumerate()
                .filter_map(|(i, r)| in_area(obj, r.area).then_some(i))
                .collect::<Vec<_>>()
        };
        let (before, after, co_before, co_after) = if from_second {
            (
                trace.previous,
                vec![obj.serial],
                trace.other_before,
                trace.other_after,
            )
        } else {
            (
                vec![obj.serial],
                trace.previous,
                trace.other_after,
                trace.other_before,
            )
        };
        records.push(
            json!({"id":obj.id,"name":super::title_with(&names, &obj.id),"col":obj.col,"row":obj.row,
            "before":before,"after":after,"other_before":co_before,"other_after":co_after,
            "rooms_before":registrations(first),"rooms_after":registrations(second),
            "other_use":trace.previous_use,"elsewhere":trace.missing_elsewhere,"marker":trace.marker}),
        );
    }
    if !expected.is_empty()
        || [matched, missing, multiple]
            != [
                diff.matched_objects.len(),
                diff.absent_objects.len(),
                diff.duplicate_objects.len(),
            ]
    {
        return Err(BAD.into());
    }
    let (left, right) = if from_second {
        (None, Some(pattern.index))
    } else {
        (Some(pattern.index), paired)
    };
    let (lost, gained) = if from_second {
        (&diff.neighbours.unexpected, &diff.neighbours.missing)
    } else {
        (&diff.neighbours.missing, &diff.neighbours.unexpected)
    };
    let adjacent = diff
        .other
        .iter()
        .map(|(x, y, s, a, b)| {
            let value = |v: &str| if v.is_empty() { Value::Null } else { json!(v) };
            if from_second {
                json!([x, y, s, value(b), value(a)])
            } else {
                json!([x, y, s, value(a), value(b)])
            }
        })
        .collect::<Vec<_>>();
    let total = diff.unchanged + diff.cleared + diff.replaced;
    let far_limit = diff.distant_populated / 1000;
    Ok(
        json!({"label":pattern.label,"before_index":left,"after_index":right,
        "col":area.left,"row":area.top,"width":width,"height":height,
        "cells":pattern.outline.expected.len(),"total":total,"unchanged":diff.unchanged,
        "emptied":if from_second{0}else{diff.cleared},"filled":if from_second{diff.cleared}else{0},
        "replaced":diff.replaced,"layers":layers,"adjacent":adjacent,"adjacent_total":diff.other_count,
        "objects":records,"near_lost":lost.len(),"near_gained":gained.len(),
        "distant":diff.distant_count,"distant_populated":diff.distant_populated,
        "comparable":!local_only&&diff.distant_populated>0&&diff.distant_count<=far_limit}),
    )
}

fn compare(a: &Frame, b: &Frame) -> Result<Value> {
    if (a.world.width, a.world.height) != (b.world.width, b.world.height) {
        return Err("地图尺寸不同，无法核对结构".into());
    }
    let checks = a.patterns.len() + b.patterns.len();
    if checks
        .saturating_mul(a.world.tiles.len() + a.objects.objects.len() + b.objects.objects.len())
        > 16_000_000
    {
        return Err("两份地图的结构过多，请单独选择房间复查".into());
    }
    let keys = |frame: &Frame| {
        let mut result = BTreeMap::<String, Vec<usize>>::new();
        for room in &frame.patterns {
            result.entry(room.key.clone()).or_default().push(room.index);
        }
        result
    };
    let local_only = a.has_outside() || b.has_outside();
    let (left, right) = (keys(a), keys(b));
    let mut used = BTreeSet::new();
    let mut rows = Vec::new();
    for p in &a.patterns {
        let pair = right
            .get(&p.key)
            .filter(|v| v.len() == 1 && left[&p.key].len() == 1)
            .map(|v| v[0]);
        if let Some(index) = pair {
            used.insert(index);
        }
        rows.push(review_room(a, b, p, false, pair, local_only)?);
    }
    for p in &b.patterns {
        if !used.contains(&p.index) {
            rows.push(review_room(a, b, p, true, None, local_only)?);
        }
    }
    Ok(
        json!({"ok":true,"read_only":true,"can_delete":false,"same_world_confirmed":false,
        "ownership_confirmed":false,"local_only":local_only,"width":a.world.width,"height":a.world.height,
        "before":a.info(),"after":b.info(),"rows":rows}),
    )
}

pub(crate) fn compare_files(
    a: &[u8],
    b: &[u8],
    levels: Option<&Path>,
    derived: bool,
) -> Result<Value> {
    let root = levels
        .filter(|p| p.is_dir())
        .ok_or("未找到本机 Levels 目录，无法核对结构模板")?;
    if a.get(4..8) != b.get(4..8) {
        return Err("两个文件的世界编号不同".into());
    }
    let (first, old) = save_objects::decode(a).map_err(|e| format!("原文件 · {e}"))?;
    let (second, new) = match save_objects::decode(b) {
        Ok(data) => data,
        Err(_) if derived => (
            ctw_structure::save_map::decode_copy_environment(a, b)?.0,
            save_objects::decode_derived(a, b)?,
        ),
        Err(e) => return Err(format!("对照文件 · {e}")),
    };
    compare_observations((first, old), (second, new), root)
}

pub(crate) fn compare_observations(
    (first, old): (SaveMap, Observation),
    (second, new): (SaveMap, Observation),
    root: &Path,
) -> Result<Value> {
    if (first.width, first.height) != (second.width, second.height) {
        return Err("地图尺寸不同，无法核对结构".into());
    }
    let previous = Frame::load(first, old, root)?;
    let current = Frame::load(second, new, root)?;
    compare(&previous, &current)
}

pub(crate) mod adjacent;
pub(crate) mod survey;
#[cfg(test)]
mod tests;
