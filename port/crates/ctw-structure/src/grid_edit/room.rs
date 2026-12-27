//! Matched outlines describe layers, never ownership. Rehearsal keeps the
//! grid and the object table separate. The optional map copy further excludes
//! intersections and fixed objects, and never changes an object record.
mod selection;
use super::{material_runs, prepare_grouped, Layer, Stroke, EMPTY};
use crate::{
    room_review::{Baseline, Outline, World},
    save_map::{decode_copy_environment, decode_environment},
    save_objects::{self, Object, Observation, Rehearsal},
};
pub use selection::{
    select_added_layers, select_added_records, select_layers, select_picked_layers, LayerSelection,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, &'static str>;

/// The same coordinate may contain another layer, including the exact
/// same material. Side and coordinate are part of the identity.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct SharedLayer {
    pub col: usize,
    pub row: usize,
    pub front: u16,
    pub inner: u16,
    pub keep_front: bool,
}

impl SharedLayer {
    fn from_cell(col: usize, row: usize, pair: (u16, u16), selected: [bool; 2]) -> Option<Self> {
        let (front, inner) = pair;
        (front != EMPTY && inner != EMPTY && selected[0] != selected[1]).then_some(Self {
            col,
            row,
            front,
            inner,
            keep_front: !selected[0],
        })
    }
    fn verify(&self, after: (u16, u16)) -> bool {
        if self.keep_front {
            after == (self.front, EMPTY)
        } else {
            after == (EMPTY, self.inner)
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Proof {
    pub shared: Vec<SharedLayer>,
    pub protected_front: usize,
    pub cells: usize,
    pub front: usize,
    pub inner: usize,
    pub preserved_layers: usize,
    pub opposite_layers: usize,
    pub hole_layers: usize,
    pub preserved_cells: usize,
    pub preserved_in_room: usize,
    pub overlapping_anchors: usize,
    pub off_grid: usize,
    pub moving: usize,
    pub unchanged_outside: usize,
    pub environment_cells: usize,
    pub restored: bool,
    pub separate_tables: bool,
}

fn mask(basis: &Baseline) -> Result<(Vec<Stroke>, Proof)> {
    basis.validate()?;
    let world = &basis.world;
    let a = basis.outline.area;
    let w = a.right - a.left + 1;
    let h = a.bottom - a.top + 1;
    let mut layers = [BTreeMap::new(), BTreeMap::new()];
    for &(i, front, inner) in &basis.outline.expected {
        let pos = (a.top + i / w) * world.width + a.left + i % w;
        for (k, id) in [front, inner].into_iter().enumerate() {
            if let Some(n) = id {
                layers[k].insert(pos, n);
            }
        }
    }
    let mut steps = vec![];
    material_runs(false, Layer::Front, &layers[0], world.width, &mut steps)?;
    material_runs(false, Layer::Inner, &layers[1], world.width, &mut steps)?;
    let mut shared = Vec::new();
    let (mut opposite_layers, mut hole_layers, mut preserved_cells) = (0, 0, 0);
    for y in a.top..=a.bottom {
        for x in a.left..=a.right {
            let pos = y * world.width + x;
            let tile = world.tiles[pos];
            let mask = [layers[0].contains_key(&pos), layers[1].contains_key(&pos)];
            let keep =
                usize::from(!mask[0] && tile.0 != EMPTY) + usize::from(!mask[1] && tile.1 != EMPTY);
            if mask[0] || mask[1] {
                opposite_layers += keep;
                if let Some(mixed) = SharedLayer::from_cell(x, y, tile, mask) {
                    shared.push(mixed);
                }
            } else {
                hole_layers += keep;
            }
            preserved_cells += usize::from(keep != 0);
        }
    }
    Ok((
        steps,
        Proof {
            protected_front: shared.iter().filter(|r| r.keep_front).count(),
            shared,
            cells: basis.outline.expected.len(),
            front: layers[0].len(),
            inner: layers[1].len(),
            opposite_layers,
            hole_layers,
            preserved_layers: opposite_layers + hole_layers,
            preserved_cells,
            preserved_in_room: 0,
            overlapping_anchors: 0,
            off_grid: 0,
            moving: 0,
            unchanged_outside: world.tiles.len() - w * h,
            environment_cells: world.tiles.len(),
            restored: false,
            separate_tables: true,
        },
    ))
}

fn verify(
    basis: &Baseline,
    mut comparison: World,
    objects: &Observation,
    selected: &[Object],
    proof: &mut Proof,
) -> Result<()> {
    if proof.shared.len() != proof.opposite_layers
        || proof.shared.iter().any(|record| {
            let at = record.row * basis.world.width + record.col;
            basis.world.tiles.get(at) != Some(&(record.front, record.inner))
                || !comparison
                    .tiles
                    .get(at)
                    .is_some_and(|&actual| record.verify(actual))
        })
    {
        return Err("同格另一层已改变或记录不完整");
    }
    let serials = selected.iter().map(|o| o.serial).collect::<BTreeSet<_>>();
    let taken: Vec<_> = objects
        .objects
        .iter()
        .filter(|o| serials.contains(&o.serial))
        .cloned()
        .collect();
    let picked = taken
        .iter()
        .filter_map(Object::anchor)
        .collect::<BTreeSet<_>>();
    if selected != taken
        || selected.len() != serials.len()
        || picked.len() != selected.len()
        || picked != basis.outline.objects.iter().cloned().collect()
    {
        return Err("所选对象与模板的名称、位置或序号不一致");
    }
    let contains = |o: &Object, a: crate::object_plan::Area| {
        o.on_map
            && !o.moving()
            && (a.left..=a.right).contains(&(o.col as usize))
            && (a.top..=a.bottom).contains(&(o.row as usize))
    };
    proof.overlapping_anchors = taken
        .iter()
        .filter(|o| {
            objects
                .rooms
                .iter()
                .filter(|r| contains(o, r.area))
                .take(2)
                .count()
                > 1
        })
        .count();
    proof.off_grid = objects.objects.iter().filter(|o| !o.on_map).count();
    proof.moving = objects.objects.iter().filter(|o| o.moving()).count();
    // The equal-length grid copy must still contain every original object.
    // Only the in-memory comparison below uses the independently verified
    // retained set. No shortened object table enters a save buffer.
    let retained = objects
        .objects
        .iter()
        .filter(|o| !serials.contains(&o.serial));
    proof.preserved_in_room = retained
        .clone()
        .filter(|o| contains(o, basis.outline.area))
        .count();
    comparison.objects = retained.filter_map(Object::anchor).collect();
    let diff = basis.compare(&comparison)?;
    if diff.cleared != proof.front + proof.inner
        || diff.unchanged != 0
        || diff.replaced != 0
        || diff.distant_count != 0
        || diff.other_count != 0
        || !diff.duplicate_objects.is_empty()
        || !diff.matched_objects.is_empty()
        || diff.absent_objects.len() != selected.len()
        || [&diff.neighbours, &diff.distant_objects]
            .iter()
            .any(|c| !c.missing.is_empty() || !c.unexpected.is_empty())
    {
        return Err("逐层演练影响到未选图层、邻格或其他对象");
    }
    Ok(())
}

/// The caller re-derives the outline and serials from the same verified source.
pub fn rehearse(
    bytes: &[u8],
    outline: Outline,
    label: String,
    serials: &[u32],
) -> Result<(Proof, Rehearsal)> {
    let (map, table) = save_objects::decode(bytes)?;
    let baseline = Baseline {
        world: World {
            width: map.width,
            height: map.height,
            tiles: map.tiles,
            materials: map.names,
            objects: table.objects.iter().filter_map(Object::anchor).collect(),
        },
        outline,
        label,
    };
    if !table.rooms.iter().any(|r| r.area == baseline.outline.area) {
        return Err("当前文件缺少对应的房间登记");
    }
    let (steps, mut proof) = mask(&baseline)?;
    let draft = prepare_grouped(bytes.to_vec(), &steps, steps.len())?;
    let copy = draft
        .copy
        .ok_or(draft.blocked.unwrap_or("没有可复核的图层副本"))?;
    if draft.changes.total != proof.cells
        || draft.changes.front != proof.front
        || draft.changes.inner != proof.inner
        || !draft.changes.terrain.is_empty()
    {
        return Err("图层演练格数与匹配轮廓不符");
    }
    let (view, env) = decode_copy_environment(bytes, &copy)?;
    if env != decode_environment(bytes)?.1 || save_objects::decode_derived(bytes, &copy)? != table {
        return Err("图层演练改变了水位、探索、房间登记或独立对象");
    }
    let split = save_objects::rehearse(bytes, serials)?;
    let world = World {
        width: view.width,
        height: view.height,
        materials: view.names,
        tiles: view.tiles,
        objects: vec![],
    };
    verify(&baseline, world, &table, &split.selected, &mut proof)?;
    // prepare_grouped checked the inverse byte-for-byte. split independently
    // decoded both groups and interleaved all original records in order.
    proof.restored = true;
    Ok((proof, split))
}

#[cfg(test)]
mod tests;
