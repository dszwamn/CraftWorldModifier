//! A deterministic edit of the two material layers in an independent save copy.
//! A stroke names exactly one layer. This format never denotes an object,
//! a room's ownership mask, an inventory ID or a write to the running game.
pub mod generation;
pub mod placement;
pub mod room;
use crate::save_map::{
    decode_copy_environment, decode_environment, decode_located, secondary_grid_checked,
    water_code, Environment, SaveMap, CELL, SECONDARY_VERSION,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const EMPTY: u16 = u16::MAX;
const MAX_STEPS: usize = 128;
// One history entry can contain many exact, disjoint material segments.
// Ordinary strokes keep their original limit and shared visit budget.
const MAX_SEGMENTS: usize = 8192;
const MAX_VISITS: usize = 8_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layer {
    Front,
    Inner,
    Water,
    Explored,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Filter {
    Any,
    Only(u16),
    /// A manual material brush. The mask comes from this save, never the UI.
    SkipFixed(Option<u16>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stroke {
    pub layer: Layer,
    pub left: usize,
    pub top: usize,
    pub right: usize,
    pub bottom: usize,
    pub filter: Filter,
    pub target: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Changes {
    // Sorted by row-major index, exactly once per cell, including both
    // resulting layers. This makes a multi-stroke undo unambiguous.
    pub cells: Vec<(usize, u16, u16)>,
    // Environmental changes are sparse as well. A cell changed in both lists
    // contributes one to total, not two.
    pub terrain: Vec<(usize, u8, u8)>,
    pub total: usize,
    pub water: usize,
    pub explored: usize,
    pub front: usize,
    pub inner: usize,
    pub per_step: Vec<usize>,
    pub missing_ids: Vec<u16>,
}

/// A zero-based span in the flat list of strokes. Only adding material
/// to a blank layer can be coalesced this way. A span conveys no identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FillGroup {
    pub start: usize,
    pub count: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Groups {
    pub clear_segments: usize,
    pub fills: Vec<FillGroup>,
}
impl Groups {
    pub fn clearing(clear_segments: usize) -> Self {
        Self {
            clear_segments,
            fills: Vec::new(),
        }
    }

    fn check(&self, step_count: usize) -> Result<(), &'static str> {
        let mut end = self.clear_segments;
        let mut grouped = end;
        if end > MAX_SEGMENTS || end > step_count {
            return Err("图层清空组最多包含 8192 个连续区段");
        }
        if self.fills.len() > MAX_STEPS {
            return Err("最多允许 128 组放置操作");
        }
        for &FillGroup { start, count } in &self.fills {
            if start < end || count == 0 || count > MAX_SEGMENTS - grouped {
                return Err("图层区段重叠、为空或累计超过 8192 个");
            }
            end = start
                .checked_add(count)
                .filter(|&n| n <= step_count)
                .ok_or("放置区段超出操作记录")?;
            grouped += count;
        }
        let actions =
            step_count - grouped + usize::from(self.clear_segments != 0) + self.fills.len();
        if !(1..=MAX_STEPS).contains(&actions) {
            return Err("请提供 1 至 128 步地图操作");
        }
        Ok(())
    }
}

pub struct Draft {
    pub changes: Changes,
    pub copy: Option<Vec<u8>>,
    pub blocked: Option<&'static str>,
    pub objects: Option<ObjectCheck>,
}

#[derive(Debug, Serialize)]
pub struct ObjectCheck {
    pub records: usize,
    pub rooms: usize,
    pub moving: usize,
    pub off_map: usize,
    /// Sorted, unique cell indices with the number of independent anchors.
    pub fixed: Vec<(usize, usize)>,
    pub touched_cells: usize,
    pub touched_anchors: usize,
    pub verified: bool,
}

impl ObjectCheck {
    fn read(map: &SaveMap, table: &crate::save_objects::Observation, changes: &Changes) -> Self {
        let mut counts = BTreeMap::new();
        let (mut moving, mut off_map) = (0, 0);
        for o in &table.objects {
            if !o.on_map {
                off_map += 1;
            } else if o.moving() {
                moving += 1;
            } else {
                let n = o.row as usize * map.width + o.col as usize;
                *counts.entry(n).or_insert(0usize) += 1;
            }
        }
        let mut touched_cells = 0;
        let mut touched_anchors = 0;
        for (index, _, _) in &changes.cells {
            if let Some(&count) = counts.get(index) {
                touched_cells += 1;
                touched_anchors += count;
            }
        }
        Self {
            records: table.objects.len(),
            rooms: table.rooms.len(),
            moving,
            off_map,
            fixed: counts.into_iter().collect(),
            touched_cells,
            touched_anchors,
            verified: false,
        }
    }
}

/// Make a stroke only for an uninterrupted run of individually verified
/// cells. Join vertically only when both endpoints and the material match.
fn material_runs(
    filling: bool,
    layer: Layer,
    mask: &BTreeMap<usize, u16>,
    width: usize,
    out: &mut Vec<Stroke>,
) -> Result<(), &'static str> {
    let mut cursor = mask.iter().peekable();
    let mut previous = BTreeMap::new();
    let mut current = BTreeMap::<(usize, usize, u16), usize>::new();
    let mut last = None;
    while let Some((&i, &id)) = cursor.next() {
        let top = i / width;
        if last != Some(top) {
            previous = std::mem::take(&mut current);
            if last != top.checked_sub(1) {
                previous.clear();
            }
            last = Some(top);
        }
        let left = i % width;
        let mut end = i;
        while let Some(&(&next, &material)) = cursor.peek() {
            if material != id || next != end + 1 || next / width != top {
                break;
            }
            end = next;
            cursor.next();
        }
        let right = end % width;
        let run = (left, right, id);
        let idx = if let Some(&index) = previous.get(&run) {
            out[index].bottom = top;
            index
        } else {
            if out.len() >= MAX_SEGMENTS {
                return Err("新增图层的独立区段超过 8192 个，请分前景和内层分别预览");
            }
            let index = out.len();
            out.push(Stroke {
                layer,
                left,
                top,
                right,
                bottom: top,
                filter: Filter::Only(if filling { EMPTY } else { id }),
                target: if filling { id } else { EMPTY },
            });
            index
        };
        current.insert(run, idx);
    }
    Ok(())
}

#[cfg(test)]
fn plan(map: &SaveMap, steps: &[Stroke]) -> Result<Changes, &'static str> {
    let n = map.tiles.len();
    plan_layers(
        map,
        &Environment {
            water: vec![0; n],
            explored: vec![0; n],
        },
        steps,
    )
}
pub fn plan_layers(
    map: &SaveMap,
    env: &Environment,
    steps: &[Stroke],
) -> Result<Changes, &'static str> {
    plan_grouped(map, env, steps, 0)
}

pub fn plan_grouped(
    map: &SaveMap,
    env: &Environment,
    steps: &[Stroke],
    clear_segments: usize,
) -> Result<Changes, &'static str> {
    plan_batches(map, env, steps, &Groups::clearing(clear_segments))
}

pub fn plan_batches(
    map: &SaveMap,
    env: &Environment,
    steps: &[Stroke],
    groups: &Groups,
) -> Result<Changes, &'static str> {
    if needs_mask(steps) {
        return Err("避开固定对象必须先读取同一存档的对象表");
    }
    plan_checked(map, env, steps, groups, &placement::FixedCells::default())
}

fn needs_mask(steps: &[Stroke]) -> bool {
    steps
        .iter()
        .any(|s| matches!(s.filter, Filter::SkipFixed(_)))
}

pub fn plan_with_objects(
    map: &SaveMap,
    env: &Environment,
    steps: &[Stroke],
    groups: &Groups,
    table: &crate::save_objects::Observation,
) -> Result<Changes, &'static str> {
    let occupied = placement::FixedCells::read(map, table)?;
    plan_checked(map, env, steps, groups, &occupied)
}

fn plan_checked(
    map: &SaveMap,
    env: &Environment,
    steps: &[Stroke],
    groups: &Groups,
    occupied: &placement::FixedCells,
) -> Result<Changes, &'static str> {
    plan_inspected(map, env, steps, groups, occupied, |_, _| Ok(()))
}

fn plan_inspected(
    map: &SaveMap,
    env: &Environment,
    steps: &[Stroke],
    groups: &Groups,
    occupied: &placement::FixedCells,
    mut before_fill: impl FnMut(&SaveMap, FillGroup) -> Result<(), &'static str>,
) -> Result<Changes, &'static str> {
    if map.width == 0
        || map.height == 0
        || map.width > 1000
        || map.height > 1000
        || map.width * map.height != map.tiles.len()
        || map.tiles.len() > 200_000
        || env.water.len() != map.tiles.len()
        || env.explored.len() != map.tiles.len()
        || env.explored.iter().any(|&v| v > 1)
    {
        return Err("地图尺寸或图层长度不一致");
    }
    groups.check(steps.len())?;
    let clear_segments = groups.clear_segments;
    let mut fills = groups.fills.iter().peekable();
    let mut staged = map.clone();
    let mut result = env.clone();
    if steps
        .iter()
        .any(|s| matches!(s.layer, Layer::Water | Layer::Explored))
        && !env.known_codes()
    {
        return Err("地图存在未验证的水位编码，只能处理材质图层");
    }
    let mut remaining = MAX_VISITS;
    let mut per_step = Vec::with_capacity(steps.len());
    for (idx, s) in steps.iter().enumerate() {
        if fills.peek().is_some_and(|g| g.start + g.count <= idx) {
            fills.next();
        }
        let filling = fills.peek().is_some_and(|g| g.start <= idx);
        if let Some(&&group) = fills.peek().filter(|g| g.start == idx) {
            before_fill(&staged, group)?;
        }
        if filling
            && (!matches!(s.layer, Layer::Front | Layer::Inner)
                || s.target == EMPTY
                || s.filter != Filter::Only(EMPTY))
        {
            return Err("放置组只允许向空白前景或内层添加材质");
        }
        if idx < clear_segments
            && (!matches!(s.layer, Layer::Front | Layer::Inner)
                || s.target != EMPTY
                || !matches!(s.filter,Filter::Only(v) if v!=EMPTY))
        {
            return Err("清空组只接受逐格匹配的前景或内层区段");
        }
        if s.left > s.right || s.top > s.bottom || s.right >= map.width || s.bottom >= map.height {
            return Err("框选范围无效或超出当前地图");
        }
        let known = |id: u16| match s.layer {
            Layer::Front | Layer::Inner => id == EMPTY || map.names.contains_key(&id),
            Layer::Water => water_code(id),
            Layer::Explored => id <= 1,
        };
        let (skip, selected) = match s.filter {
            Filter::Any => (false, None),
            Filter::Only(id) => (false, Some(id)),
            Filter::SkipFixed(id) if matches!(s.layer, Layer::Front | Layer::Inner) => (true, id),
            Filter::SkipFixed(_) => return Err("避开固定对象只用于前景和内层"),
        };
        if !known(s.target) || selected.is_some_and(|id| !known(id)) {
            return Err("所选材质、水位或探索值不属于当前图层");
        }
        let area = (s.right - s.left + 1) * (s.bottom - s.top + 1);
        remaining = remaining
            .checked_sub(area)
            .ok_or("操作总面积过大，请减少步骤")?;
        let mut changed = 0;
        for y in s.top..=s.bottom {
            let offset = y * map.width;
            for (i, tile) in staged
                .tiles
                .iter_mut()
                .enumerate()
                .take(offset + s.right + 1)
                .skip(offset + s.left)
            {
                let old = match s.layer {
                    Layer::Front => tile.0,
                    Layer::Inner => tile.1,
                    Layer::Water => u16::from(result.water[i]),
                    Layer::Explored => u16::from(result.explored[i]),
                };
                if old == s.target
                    || selected.is_some_and(|id| old != id)
                    || (skip && occupied.at(i) > 0)
                {
                    continue;
                }
                if filling && occupied.at(i) > 0 {
                    return Err("放置区段会覆盖固定对象所在格，请重新查找空位");
                }
                match s.layer {
                    Layer::Front => tile.0 = s.target,
                    Layer::Inner => tile.1 = s.target,
                    Layer::Water => result.water[i] = s.target as u8,
                    Layer::Explored => result.explored[i] = s.target as u8,
                }
                changed += 1;
            }
        }
        if filling && changed != area {
            return Err("放置区段重叠，或目标层已有材质");
        }
        if idx < clear_segments && changed != area {
            return Err("清空区段相互重叠，或其中有格子的原材质不匹配");
        }
        per_step.push(changed);
    }
    let mut cells = Vec::new();
    let mut terrain = Vec::new();
    let (mut total, mut water, mut explored) = (0, 0, 0);
    let mut front = 0;
    let mut inner = 0;
    let mut used = BTreeSet::new();
    for (i, (&(a, b), &(x, y))) in map.tiles.iter().zip(&staged.tiles).enumerate() {
        used.insert(x);
        used.insert(y);
        let water_changed = env.water[i] != result.water[i];
        let fog_changed = env.explored[i] != result.explored[i];
        if water_changed || fog_changed {
            terrain.push((i, result.water[i], result.explored[i]));
            water += usize::from(water_changed);
            explored += usize::from(fog_changed);
        }
        total += usize::from(water_changed || fog_changed || (a, b) != (x, y));
        if (a, b) != (x, y) {
            cells.push((i, x, y));
            front += usize::from(a != x);
            inner += usize::from(b != y);
        }
    }
    let missing_ids = map
        .names
        .keys()
        .filter(|id| !used.contains(id))
        .copied()
        .collect();
    Ok(Changes {
        cells,
        terrain,
        total,
        water,
        explored,
        front,
        inner,
        per_step,
        missing_ids,
    })
}

/// The caller owns the input buffer. Nothing here opens the original file.
/// We never resize a record or rewrite the sparse material dictionary.
pub fn prepare(bytes: Vec<u8>, steps: &[Stroke]) -> Result<Draft, &'static str> {
    prepare_grouped(bytes, steps, 0)
}
pub fn prepare_grouped(
    bytes: Vec<u8>,
    steps: &[Stroke],
    clear_segments: usize,
) -> Result<Draft, &'static str> {
    prepare_batches(bytes, steps, &Groups::clearing(clear_segments))
}
pub fn prepare_batches(
    bytes: Vec<u8>,
    steps: &[Stroke],
    groups: &Groups,
) -> Result<Draft, &'static str> {
    prepare_inspected(bytes, steps, groups, |_, _, _| Ok(()))
}

/// Inspect each validated group boundary against the exact material state
/// before that fill. All groups share the original fixed-object table.
pub fn prepare_inspected(
    mut bytes: Vec<u8>,
    steps: &[Stroke],
    groups: &Groups,
    mut before_fill: impl FnMut(
        &SaveMap,
        &crate::save_objects::Observation,
        FillGroup,
    ) -> Result<(), &'static str>,
) -> Result<Draft, &'static str> {
    let (mut map, start) = decode_located(&bytes)?;
    let mut environment = Environment::read_at(&bytes, start, map.tiles.len());
    // Import, redo and export replay every fill against the original table,
    // including fills later undone by another step. No caller-supplied mask.
    // Existing unguarded drafts may be from worlds whose table is unreadable.
    // Retain their original semantics, but never guess a mask for a new brush.
    let table = crate::save_objects::observed_at(&bytes, &map, start).ok();
    let changes = if groups.fills.is_empty() && !needs_mask(steps) {
        plan_batches(&map, &environment, steps, groups)?
    } else {
        let table = table
            .as_ref()
            .ok_or("无法核对固定对象，不能避开对象或放置模板")?;
        let occupied = placement::FixedCells::read(&map, table)?;
        plan_inspected(
            &map,
            &environment,
            steps,
            groups,
            &occupied,
            |grid, group| before_fill(grid, table, group),
        )?
    };
    let mut objects = table.as_ref().map(|t| ObjectCheck::read(&map, t, &changes));
    let secondary = bytes[4..8] == SECONDARY_VERSION.to_le_bytes();
    let blocked = if changes.total == 0 {
        Some("当前草稿与原图一致")
    } else if secondary && !secondary_grid_checked(&bytes, start, map.tiles.len()) {
        Some("第二世界有未识别的图层或环境标记，仅支持草稿")
    } else {
        None
    };
    if blocked.is_some() {
        return Ok(Draft {
            changes,
            blocked,
            copy: None,
            objects,
        });
    }
    // Some records elsewhere in the save use absolute positions. Never
    // shorten the dictionary, even when an entire layer becomes empty.
    let original = bytes.clone();
    for &(index, front, inner) in &changes.cells {
        let (old_front, old_inner) = map.tiles[index];
        let pos = start + index * CELL;
        if old_front != front {
            bytes[pos..pos + 2].copy_from_slice(&front.to_le_bytes());
        }
        if old_inner != inner {
            bytes[pos + 2..pos + 4].copy_from_slice(&inner.to_le_bytes());
        }
        map.tiles[index] = (front, inner);
    }
    for &(i, water, explored) in &changes.terrain {
        let pos = start + i * CELL;
        if environment.water[i] != water {
            bytes[pos + 10] = water;
        }
        if environment.explored[i] != explored {
            bytes[pos + 6] = (bytes[pos + 6] & !2) | if explored == 0 { 2 } else { 0 };
        }
        environment.water[i] = water;
        environment.explored[i] = explored;
    }
    let decoded = if secondary {
        let checked = decode_copy_environment(&original, &bytes)?;
        if changes.missing_ids.is_empty() && decode_environment(&bytes)? != checked {
            return Err("第二世界的独立读取与原档对照不符");
        }
        checked
    } else if changes.missing_ids.is_empty() {
        decode_environment(&bytes)?
    } else {
        decode_copy_environment(&original, &bytes)?
    };
    if let (Some(before), Some(info)) = (&table, &mut objects) {
        if crate::save_objects::observed_at(&bytes, &map, start)? != *before {
            return Err("地图副本中的对象或登记发生了意外变化");
        }
        info.verified = true;
    }
    if decoded != (map, environment) {
        return Err("生成后重新解码的地图与预览不一致");
    }
    // Undo just the two layer words, observed water byte and exploration
    // bit on the cells touched. Unrelated bits and tables must be identical.
    let mut inverse = bytes.clone();
    for &(i, _, _) in &changes.cells {
        let pos = start + i * CELL;
        inverse[pos..pos + 4].copy_from_slice(&original[pos..pos + 4]);
    }
    for &(i, _, _) in &changes.terrain {
        let pos = start + i * CELL;
        inverse[pos + 10] = original[pos + 10];
        inverse[pos + 6] = (inverse[pos + 6] & !2) | (original[pos + 6] & 2);
    }
    if inverse != original {
        return Err("地图副本回退后与原文件不一致");
    }
    Ok(Draft {
        changes,
        copy: Some(bytes),
        blocked: None,
        objects,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save_map::MAGICS;
    use serde_json::json;
    fn layout() -> SaveMap {
        SaveMap {
            width: 3,
            height: 2,
            names: [
                (0, "rock".into()),
                (7, "wall".into()),
                (3901, "dirt_2".into()),
            ]
            .into(),
            tiles: vec![(0, 7), (7, 3901), (0, 0), (EMPTY, 7), (7, 0), (3901, EMPTY)],
        }
    }
    fn brush() -> Stroke {
        Stroke {
            layer: Layer::Front,
            left: 0,
            top: 0,
            right: 2,
            bottom: 1,
            filter: Filter::Only(0),
            target: 7,
        }
    }
    fn fixture(magic: u32, v: u32) -> (Vec<u8>, usize) {
        let map = layout();
        let mut b = magic.to_le_bytes().to_vec();
        b.extend(v.to_le_bytes());
        b.extend([0x6c; 31]);
        b.extend((map.names.len() as u32).to_le_bytes());
        for (id, name) in map.names {
            b.extend((id as u32).to_le_bytes());
            b.extend((name.len() as u32 + 1).to_le_bytes());
            b.extend(name.as_bytes());
            b.push(0);
            let hash = name
                .bytes()
                .fold(5381u32, |h, c| h.wrapping_mul(33).wrapping_add(c as u32));
            b.extend(hash.to_le_bytes());
        }
        b.extend((map.width as u32).to_le_bytes());
        b.extend((map.height as u32).to_le_bytes());
        let start = b.len();
        for (x, y) in map.tiles {
            b.extend(x.to_le_bytes());
            b.extend(y.to_le_bytes());
            b.extend([0xf7; CELL - 4]);
        }
        b.extend([0x6d; 64]);
        (b, start)
    }
    #[test]
    fn both_v1_headers_modify_only_requested_words_and_support_byte_exact_inverse() {
        for magic in MAGICS {
            let (original, start) = fixture(magic, 1);
            let a = brush();
            let b = Stroke {
                layer: Layer::Inner,
                left: 2,
                filter: Filter::Only(EMPTY),
                target: 3901,
                ..a
            };
            let edited = prepare(original.clone(), &[a, b]).unwrap();
            let result = edited.copy.unwrap();
            assert_eq!(edited.changes.per_step, [2, 1]);
            assert_eq!(
                edited.changes.cells,
                [(0, 7, 7), (2, 7, 0), (5, 3901, 3901)]
            );
            let mut expected = original.clone();
            expected[start] = 7;
            expected[start + 2 * CELL] = 7;
            expected[start + 5 * CELL + 2..start + 5 * CELL + 4]
                .copy_from_slice(&3901u16.to_le_bytes());
            assert_eq!(result, expected);
            let c = Stroke {
                right: 0,
                bottom: 0,
                filter: Filter::Only(7),
                target: 0,
                ..a
            };
            let revert = [
                c,
                Stroke {
                    left: 2,
                    right: 2,
                    ..c
                },
                Stroke {
                    target: EMPTY,
                    filter: Filter::Only(3901),
                    ..b
                },
            ];
            assert_eq!(prepare(result, &revert).unwrap().copy.unwrap(), original);
        }
    }
    #[test]
    fn overlapping_edits_count_net_changes_and_keep_same_tile_other_layer() {
        let a = Stroke {
            left: 1,
            right: 1,
            bottom: 0,
            filter: Filter::Any,
            target: 0,
            ..brush()
        };
        let b = Stroke {
            filter: Filter::Only(0),
            target: 7,
            ..a
        };
        let c = Stroke {
            layer: Layer::Inner,
            filter: Filter::Only(3901),
            target: EMPTY,
            ..a
        };
        let changes = plan(&layout(), &[a, b, c]).unwrap();
        assert_eq!(changes.cells, [(1, 7, EMPTY)]);
        assert_eq!((changes.front, changes.inner), (0, 1));
        assert_eq!(changes.per_step, [1, 1, 1]);
        let d = prepare(fixture(MAGICS[1], 1).0, &[a, b]).unwrap();
        assert!(d.changes.cells.is_empty() && d.copy.is_none());
    }
    #[test]
    fn full_clear_preserves_dictionary_and_unknown_secondary_flags_stay_draft_only() {
        let a = brush();
        let b = Stroke {
            target: EMPTY,
            filter: Filter::Any,
            ..a
        };
        let c = Stroke {
            layer: Layer::Inner,
            ..b
        };
        let d = prepare(fixture(MAGICS[0], 1).0, &[b, c]).unwrap();
        assert_eq!(d.changes.missing_ids, [0, 7, 3901]);
        assert_eq!(d.changes.cells.len(), 6);
        assert_eq!(d.changes.per_step, [5, 5]);
        assert!(d.blocked.is_none());
        let copy = d.copy.unwrap();
        let (original, start) = fixture(MAGICS[0], 1);
        assert_eq!(copy.len(), original.len());
        assert_eq!(&copy[..start], &original[..start]);
        assert_eq!(&copy[start + 6 * CELL..], &original[start + 6 * CELL..]);
        assert!(decode_environment(&copy).is_err());
        let (grid, env) = decode_copy_environment(&original, &copy).unwrap();
        assert_eq!(grid.names, layout().names);
        assert_eq!(grid.tiles, [(EMPTY, EMPTY); 6]);
        assert_eq!(env, decode_environment(&original).unwrap().1);
        for i in 0..6 {
            let pos = start + i * CELL;
            assert_eq!(copy[pos + 4..pos + CELL], original[pos + 4..pos + CELL]);
        }
        for magic in MAGICS {
            let original = fixture(magic, 1).0;
            let filled = prepare(
                original.clone(),
                &[Stroke { target: 3901, ..b }, Stroke { target: 3901, ..c }],
            )
            .unwrap();
            assert_eq!(filled.changes.missing_ids, [0, 7]);
            assert_eq!(
                decode_copy_environment(&original, &filled.copy.unwrap())
                    .unwrap()
                    .0
                    .tiles,
                [(3901, 3901); 6]
            );
            let reapplied = prepare(
                original.clone(),
                &[
                    b,
                    c,
                    Stroke {
                        target: 7,
                        left: 1,
                        right: 1,
                        top: 1,
                        bottom: 1,
                        ..c
                    },
                ],
            )
            .unwrap();
            assert_eq!(reapplied.changes.missing_ids, [0, 3901]);
            assert_eq!(
                decode_copy_environment(&original, &reapplied.copy.unwrap())
                    .unwrap()
                    .0
                    .tiles[4],
                (EMPTY, 7)
            );
        }
        let d = prepare(fixture(MAGICS[0], 2).0, &[a]).unwrap();
        assert!(d.blocked.unwrap().contains("第二世界") && d.copy.is_none());
        assert!(prepare(fixture(MAGICS[1], 2).0, &[a]).is_err());
    }
    #[test]
    fn secondary_grid_only_preserves_every_opaque_byte_and_dictionary() {
        let (mut bytes, pos) = fixture(MAGICS[0], SECONDARY_VERSION);
        for i in 0..6 {
            let row = pos + i * CELL;
            bytes[row + 4..row + 6].fill(255);
            bytes[row + 6] = (i % 2) as u8 * 2;
            bytes[row + 10] = [0, 128, 129, 135, 143, 159][i];
        }
        let clear = Stroke {
            filter: Filter::Any,
            target: EMPTY,
            ..brush()
        };
        let all = [
            clear,
            Stroke {
                layer: Layer::Inner,
                ..clear
            },
            Stroke {
                layer: Layer::Water,
                target: 131,
                ..clear
            },
            Stroke {
                layer: Layer::Explored,
                target: 1,
                ..clear
            },
        ];
        let draft = prepare(bytes.clone(), &all).unwrap();
        assert_eq!(draft.changes.missing_ids, [0, 7, 3901]);
        let copy = draft.copy.unwrap();
        let (map, env) = decode_copy_environment(&bytes, &copy).unwrap();
        assert_eq!(map.tiles, vec![(EMPTY, EMPTY); 6]);
        assert_eq!(env.water, vec![131; 6]);
        assert_eq!(env.explored, vec![1; 6]);
        let mut inverse = copy.clone();
        for i in 0..6 {
            let off = pos + i * CELL;
            for j in [0, 1, 2, 3, 6, 10] {
                inverse[off + j] = bytes[off + j];
            }
        }
        assert_eq!(inverse, bytes);
        for at in [4, 5, 6, 10] {
            let mut unknown = bytes.clone();
            unknown[pos + at] = 11;
            assert!(prepare(unknown, &[brush()]).unwrap().copy.is_none());
        }
        for at in [
            0,
            4,
            8,
            pos - 2,
            pos + 4,
            pos + 6,
            pos + 7,
            pos + 9,
            pos + 10,
            pos + 12,
            pos + 21,
            copy.len() - 1,
        ] {
            let mut wrong = copy.clone();
            wrong[at] ^= 64;
            assert!(
                decode_copy_environment(&bytes, &wrong).is_err(),
                "byte {at}"
            );
        }
    }
    #[test]
    fn rejects_unknown_ids_invalid_extent_and_unknown_operation_fields() {
        let a = brush();
        for s in [
            Stroke { target: 1, ..a },
            Stroke {
                filter: Filter::Only(22),
                ..a
            },
            Stroke { right: 3, ..a },
            Stroke {
                bottom: usize::MAX,
                ..a
            },
            Stroke {
                left: 2,
                right: 1,
                ..a
            },
            Stroke {
                top: 1,
                bottom: 0,
                ..a
            },
        ] {
            assert!(plan(&layout(), &[a, s]).is_err());
        }
        assert!(plan(&layout(), &[]).is_err());
        assert!(plan(&layout(), &[a; 129]).is_err());
        let mut map = layout();
        map.width = 1000;
        map.height = 200;
        map.tiles = vec![(0, 7); 200000];
        assert!(plan(
            &map,
            &[Stroke {
                right: 999,
                bottom: 199,
                ..a
            }; 41]
        )
        .is_err());
        let mut raw = json!(a);
        raw["extra"] = json!(true);
        assert!(serde_json::from_value::<Stroke>(raw).is_err());
        let mut raw = json!(a);
        raw.as_object_mut().unwrap().remove("filter");
        assert!(serde_json::from_value::<Stroke>(raw).is_err());
    }

    #[test]
    fn edit_four_layers_in_one_cell_and_preserve_the_other_bits() {
        for magic in MAGICS {
            let (mut original, start) = fixture(magic, 1);
            for i in 0..6 {
                original[start + CELL * i + 10] = if i == 0 { 128 } else { 129 };
                original[start + CELL * i + 6] = 0x77;
            }
            let s = Stroke {
                right: 0,
                bottom: 0,
                filter: Filter::Any,
                ..brush()
            };
            let wet = Stroke {
                layer: Layer::Water,
                filter: Filter::Only(128),
                target: 159,
                ..s
            };
            let fog = Stroke {
                layer: Layer::Explored,
                filter: Filter::Only(0),
                target: 1,
                ..s
            };
            let inner = Stroke {
                layer: Layer::Inner,
                target: 0,
                ..s
            };
            let d = prepare(original.clone(), &[wet, fog, inner, s]).unwrap();
            assert_eq!(d.changes.total, 1);
            assert_eq!(d.changes.terrain, [(0, 159, 1)]);
            assert_eq!(d.changes.per_step, [1, 1, 1, 1]);
            assert_eq!(
                (
                    d.changes.front,
                    d.changes.inner,
                    d.changes.water,
                    d.changes.explored
                ),
                (1, 1, 1, 1)
            );
            let bytes = d.copy.unwrap();
            let mut expected = original.clone();
            expected[start] = 7;
            expected[start + 2] = 0;
            expected[start + 6] = 0x75;
            expected[start + 10] = 159;
            assert_eq!(bytes, expected);
            let undo = [
                Stroke {
                    layer: Layer::Water,
                    target: 128,
                    ..s
                },
                Stroke {
                    layer: Layer::Explored,
                    target: 0,
                    ..s
                },
                Stroke {
                    layer: Layer::Inner,
                    target: 7,
                    ..s
                },
                Stroke { target: 0, ..s },
            ];
            assert_eq!(prepare(bytes, &undo).unwrap().copy, Some(original.clone()));
            let full = Stroke {
                right: 2,
                bottom: 1,
                filter: Filter::Only(129),
                target: 0,
                ..wet
            };
            let d = prepare(original.clone(), &[full]).unwrap();
            assert!(d.changes.cells.is_empty() && d.changes.water == 5 && d.changes.total == 5);
            assert!(d.copy.is_some());
            for invalid in [
                Stroke { target: 32, ..wet },
                Stroke {
                    filter: Filter::Only(255),
                    ..wet
                },
                Stroke { target: 2, ..fog },
            ] {
                assert!(prepare(original.clone(), &[invalid]).is_err());
            }
            original[start + 10] = 0xf0;
            assert!(prepare(original.clone(), &[fog]).is_err());
            assert!(prepare(original, &[s]).unwrap().copy.is_some());
        }
    }
}
