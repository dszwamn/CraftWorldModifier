use super::{material_runs, Baseline, Layer, Result, Stroke, World, EMPTY};
use crate::{
    grid_edit::generation::Scope,
    object_plan::{Anchor, Area},
    save_objects::Room,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Only one reason is counted per requested layer. An intersection takes
/// precedence over an occupied point, even for a matching template anchor.
#[derive(Debug, Serialize)]
pub struct LayerSelection {
    pub scope: Scope,
    pub area: Area,
    pub registration: usize,
    pub front: usize,
    pub inner: usize,
    pub overlap: usize,
    pub occupied: usize,
    pub unselected: usize,
    pub anchors_kept: usize,
    /// Matching sides at points that will lose their last fixed record.
    #[serde(skip)]
    pub released: usize,
    #[serde(skip)]
    pub steps: Vec<Stroke>,
    #[serde(skip)]
    pub cells: Vec<(usize, u16, u16)>,
}

/// Recompute layers on the selected file, never from a supplied bounding box.
/// The requested side on a shared tile is independent of the opposite side.
pub fn select_layers(
    basis: &Baseline,
    rooms: &[Room],
    registration: usize,
    scope: Scope,
) -> Result<LayerSelection> {
    select_picked_layers(basis, rooms, registration, scope, &[])
}

/// A nonempty list can only be used together with a separately verified
/// record-removal plan. An unpicked neighbour protects the entire cell.
pub fn select_picked_layers(
    basis: &Baseline,
    rooms: &[Room],
    registration: usize,
    scope: Scope,
    picked: &[Anchor],
) -> Result<LayerSelection> {
    select(basis, rooms, registration, Some(scope), picked, None)
}

fn check_additions(basis: &Baseline, picked: &[Anchor], earlier: &World) -> Result<usize> {
    let changes = basis.compare_generation(earlier)?;
    if changes.distant_populated == 0 || changes.distant_count > changes.distant_populated / 1000 {
        return Err("远处地图无法确认，不能合并新增记录");
    }
    let added = changes.added_objects.iter().collect::<BTreeSet<_>>();
    let shared = changes.shared_objects.iter().collect::<BTreeSet<_>>();
    if picked
        .iter()
        .any(|o| !added.contains(o) || shared.contains(o))
    {
        return Err("只能逐条选择原位新增且两次均无同格干扰的固定对象");
    }
    Ok(changes.added)
}

/// A fixed object may appear without any terrain change. Verify the same
/// registrations on both sides, but never produce a terrain edit.
pub fn select_added_records(
    basis: &Baseline,
    rooms: &[Room],
    registration: usize,
    picked: &[Anchor],
    earlier: &World,
    previous_rooms: &[Room],
) -> Result<LayerSelection> {
    if picked.is_empty() {
        return Err("请逐条勾选新增对象");
    }
    let added = check_additions(basis, picked, earlier)?;
    let mut selection = select(
        basis,
        rooms,
        registration,
        None,
        picked,
        Some((earlier, previous_rooms)),
    )?;
    selection.unselected = added;
    Ok(selection)
}

/// Narrow a manual draft to empty-to-filled sides seen in two files.
/// A previous registration or fixed object may veto a cell, never add it.
/// The caller must separately verify the actual file records and links.
pub fn select_added_layers(
    basis: &Baseline,
    rooms: &[Room],
    registration: usize,
    scope: Scope,
    picked: &[Anchor],
    earlier: &World,
    previous_rooms: &[Room],
) -> Result<LayerSelection> {
    let added = check_additions(basis, picked, earlier)?;
    if added == 0 {
        return Err("没有从空白变为有材质的匹配层");
    }
    let mut reduced = basis.clone();
    let area = reduced.outline.area;
    let width = area.right - area.left + 1;
    reduced
        .outline
        .expected
        .retain_mut(|(local, front, inner)| {
            let pos = (area.top + *local / width) * earlier.width + area.left + *local % width;
            let old = earlier.tiles[pos];
            if old.0 != EMPTY {
                *front = None;
            }
            if old.1 != EMPTY {
                *inner = None;
            }
            front.is_some() || inner.is_some()
        });
    let selected = select(
        &reduced,
        rooms,
        registration,
        Some(scope),
        picked,
        Some((earlier, previous_rooms)),
    )?;
    if selected.front + selected.inner + selected.overlap + selected.occupied + selected.unselected
        != added
    {
        return Err("新增层与保留层数量不符");
    }
    Ok(selected)
}

fn select(
    basis: &Baseline,
    rooms: &[Room],
    registration: usize,
    scope: Option<Scope>,
    picked: &[Anchor],
    previous: Option<(&World, &[Room])>,
) -> Result<LayerSelection> {
    basis.validate()?;
    let area = basis.outline.area;
    let w = area.right - area.left + 1;
    let world = &basis.world;
    if rooms.get(registration).map(|r| r.area) != Some(area) || rooms.len() > 512 {
        return Err("所选房间与原登记不符");
    }
    let mut overlaps = vec![false; world.tiles.len()];
    let mut budget = 0;
    let prior = previous.map_or(&[][..], |(_, records)| records);
    if prior.len() > 512 {
        return Err("较早文件的登记数异常");
    }
    // At most one identical registration can describe the same footprint.
    // Repeated or differently typed registrations still veto their cells.
    let same = prior.iter().position(|r| r == &rooms[registration]);
    let adjacent = rooms
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != registration)
        .chain(prior.iter().enumerate().filter(|(i, _)| Some(*i) != same));
    for (_, room) in adjacent {
        let a = room.area;
        if a.left > a.right
            || a.top > a.bottom
            || a.right >= world.width
            || a.bottom >= world.height
        {
            return Err("相邻登记位置异常");
        }
        budget += (a.right - a.left + 1) * (a.bottom - a.top + 1);
        if budget > 1_000_000 {
            return Err("房间登记累计范围异常");
        }
        for row in a.top.max(area.top)..=a.bottom.min(area.bottom) {
            for col in a.left.max(area.left)..=a.right.min(area.right) {
                overlaps[row * world.width + col] = true;
            }
        }
    }
    let matched = basis.outline.objects.iter().collect::<BTreeSet<_>>();
    let chosen = picked.iter().collect::<BTreeSet<_>>();
    if chosen.len() != picked.len() || picked.len() > 512 || !chosen.is_subset(&matched) {
        return Err("只能逐条勾选此轮廓唯一吻合的固定对象");
    }
    let selected_cells = chosen
        .iter()
        .map(|o| o.row * world.width + o.col)
        .collect::<BTreeSet<_>>();
    if selected_cells.iter().any(|&i| overlaps[i]) {
        return Err("手选记录位于重叠登记，结构副本保留该记录");
    }
    let Some(scope) = scope else {
        return Ok(LayerSelection {
            scope: Scope::Both,
            area,
            registration,
            front: 0,
            inner: 0,
            overlap: 0,
            occupied: 0,
            unselected: 0,
            anchors_kept: basis.outline.objects.len() - chosen.len(),
            released: 0,
            steps: Vec::new(),
            cells: Vec::new(),
        });
    };
    let mut fixed = world
        .objects
        .iter()
        .filter(|o| !chosen.contains(o))
        .map(|o| o.row * world.width + o.col)
        .collect::<BTreeSet<_>>();
    if let Some((old, _)) = previous {
        fixed.extend(old.objects.iter().map(|o| o.row * world.width + o.col));
    }
    let mut sides = [BTreeMap::new(), BTreeMap::new()];
    let mut cells = Vec::new();
    let (mut overlap, mut occupied, mut unselected) = (0, 0, 0);
    let mut released = 0;
    for &(index, front, inner) in &basis.outline.expected {
        let pos = (area.top + index / w) * world.width + area.left + index % w;
        let (a, b) = world.tiles[pos];
        let mut pair = [a, b];
        for (side, expected) in [front, inner].into_iter().enumerate() {
            let Some(id) = expected else { continue };
            if matches!((scope, side), (Scope::Front, 1) | (Scope::Inner, 0)) {
                unselected += 1;
            } else if overlaps[pos] {
                overlap += 1;
            } else if fixed.contains(&pos) {
                occupied += 1;
            } else {
                released += usize::from(selected_cells.contains(&pos));
                sides[side].insert(pos, id);
                pair[side] = EMPTY;
            }
        }
        if pair != [a, b] {
            cells.push((pos, pair[0], pair[1]));
        }
    }
    cells.sort_unstable_by_key(|c| c.0);
    let mut steps = Vec::new();
    material_runs(false, Layer::Front, &sides[0], world.width, &mut steps)?;
    material_runs(false, Layer::Inner, &sides[1], world.width, &mut steps)?;
    if steps.is_empty() {
        return Err("所选图层没有可单独处理的位置。重叠登记和固定对象所在格均保留");
    }
    Ok(LayerSelection {
        scope,
        area,
        registration,
        front: sides[0].len(),
        inner: sides[1].len(),
        overlap,
        occupied,
        unselected,
        anchors_kept: basis.outline.objects.len() - chosen.len(),
        released,
        steps,
        cells,
    })
}
