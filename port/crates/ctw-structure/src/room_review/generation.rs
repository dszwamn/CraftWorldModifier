//! Compare a room seen later with an earlier, possibly empty map.
//! The earlier map need not contain a room registration or any template.
//! This is temporal evidence only. No inferred ownership or editable mask.
use super::{adjacent, Anchor, Baseline, Comparison, Result, World, EMPTY};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Serialize, PartialEq)]
pub struct Generation {
    pub unchanged: usize,
    pub added: usize,
    pub replaced: usize,
    pub grid: Vec<String>,
    // Offset within the later outline, layer, old ID, new ID. IDs are local
    // to one of the two dictionaries; equality is always checked by name.
    pub layers: Vec<(usize, u8, Option<u16>, u16)>,
    pub before_materials: BTreeMap<u16, String>,
    pub after_materials: BTreeMap<u16, String>,
    pub other: Vec<(usize, usize, usize, String, String)>,
    pub other_count: usize,
    pub distant_count: usize,
    pub distant_populated: usize,
    pub matched_objects: Vec<Anchor>,
    pub added_objects: Vec<Anchor>,
    pub duplicate_objects: Vec<Anchor>,
    pub shared_objects: Vec<Anchor>,
    pub neighbours: Comparison,
    pub distant_objects: Comparison,
    pub replay: Replay,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Replay {
    pub added_layers: usize,
    pub added_objects: usize,
    pub remaining_layers: usize,
    pub remaining_objects: usize,
    pub roundtrip: bool,
}

fn forward(mut delta: Comparison) -> Comparison {
    std::mem::swap(&mut delta.missing, &mut delta.unexpected);
    delta
}

impl Baseline {
    pub fn compare_generation(&self, earlier: &World) -> Result<Generation> {
        // Use the matched outline on the later frame. A layer which looks
        // "cleared" in reverse was empty in the earlier observation.
        let reverse = self.compare(earlier)?;
        let later = &self.world;
        let area = self.outline.area;
        let width = area.right - area.left + 1;
        let mut layers = Vec::new();
        let mut before_materials = BTreeMap::new();
        let mut after_materials = BTreeMap::new();
        let mut additions = Vec::new();
        for &(i, front, inner) in &self.outline.expected {
            let pos = (i / width + area.top) * later.width + i % width + area.left;
            let (a, b) = earlier.tiles[pos];
            for (layer, (from, to)) in [(a, front), (b, inner)].into_iter().enumerate() {
                let Some(to) = to else { continue };
                let old = (from != EMPTY).then_some(from);
                if let Some(n) = old {
                    before_materials
                        .entry(n)
                        .or_insert_with(|| earlier.name(n).to_owned());
                } else {
                    additions.push((pos, layer, to));
                }
                after_materials
                    .entry(to)
                    .or_insert_with(|| later.name(to).to_owned());
                layers.push((i, layer as u8, old, to));
            }
        }
        if additions.len() != reverse.cleared
            || layers.len() != reverse.unchanged + reverse.cleared + reverse.replaced
        {
            return Err("模板逐层差异与地图计数不符");
        }

        // Other anchors at the same coordinate remain separate. Count both
        // observations, since an earlier neighbour may have gone away.
        let mut occupied = BTreeMap::new();
        for o in earlier.objects.iter().chain(later.objects.iter()) {
            *occupied.entry((o.col, o.row)).or_insert(0usize) += 1;
        }
        let shared_objects = reverse
            .absent_objects
            .iter()
            .filter(|o| occupied[&(o.col, o.row)] > 1)
            .cloned()
            .collect();
        let distant_populated = earlier
            .tiles
            .iter()
            .enumerate()
            .filter(|(i, tile)| {
                **tile != (EMPTY, EMPTY) && !adjacent(area, i % earlier.width, i / earlier.width)
            })
            .count();
        let replay = rehearse(earlier, later, &additions, &reverse.absent_objects)?;
        Ok(Generation {
            unchanged: reverse.unchanged,
            added: reverse.cleared,
            replaced: reverse.replaced,
            grid: reverse.grid,
            layers,
            before_materials,
            after_materials,
            other: reverse
                .other
                .into_iter()
                .map(|(x, y, l, new, old)| (x, y, l, old, new))
                .collect(),
            other_count: reverse.other_count,
            distant_count: reverse.distant_count,
            distant_populated,
            matched_objects: reverse.matched_objects,
            added_objects: reverse.absent_objects,
            duplicate_objects: reverse.duplicate_objects,
            shared_objects,
            neighbours: forward(reverse.neighbours),
            distant_objects: forward(reverse.distant_objects),
            replay,
        })
    }
}

// Only undo new appearances in a disposable clone. Pre-existing materials,
// replacements, same-coordinate neighbours and unrelated layers survive.
// Compare by names and anchor multiplicity, never by a cross-save numeric ID.
fn rehearse(
    earlier: &World,
    later: &World,
    layers: &[(usize, usize, u16)],
    objects: &[Anchor],
) -> Result<Replay> {
    let mut tiles = later.tiles.clone();
    for &(pos, layer, value) in layers {
        let entry = if layer == 0 {
            &mut tiles[pos].0
        } else {
            &mut tiles[pos].1
        };
        if *entry != value {
            return Err("重复或不一致的新增图层");
        }
        *entry = EMPTY;
    }
    let targets = objects.iter().collect::<BTreeSet<_>>();
    let mut kept = Vec::new();
    let mut removed = Vec::new();
    for (index, o) in later.objects.iter().enumerate() {
        if targets.contains(o) {
            removed.push((index, o));
        } else {
            kept.push(o.clone());
        }
    }
    if removed.len() != targets.len() || targets.len() != objects.len() {
        return Err("新增对象无法唯一复核");
    }
    let delta = super::compare(&earlier.objects, &kept);
    let remaining_layers = tiles
        .iter()
        .zip(&earlier.tiles)
        .map(|(&(f, g), &(a, b))| {
            usize::from(!later.name(f).eq_ignore_ascii_case(earlier.name(a)))
                + usize::from(!later.name(g).eq_ignore_ascii_case(earlier.name(b)))
        })
        .sum();
    for &(pos, layer, value) in layers {
        if layer == 0 {
            tiles[pos].0 = value;
        } else {
            tiles[pos].1 = value;
        }
    }
    let mut restore = removed.into_iter().peekable();
    let mut other = kept.iter();
    let roundtrip = tiles == later.tiles
        && later.objects.iter().enumerate().all(|(i, original)| {
            let found = if restore.peek().is_some_and(|(index, _)| *index == i) {
                restore.next().map(|(_, o)| o)
            } else {
                other.next()
            };
            found == Some(original)
        })
        && restore.next().is_none()
        && other.next().is_none();
    if !roundtrip {
        return Err("临时副本未能逐层还原");
    }
    Ok(Replay {
        added_layers: layers.len(),
        added_objects: objects.len(),
        remaining_layers,
        remaining_objects: delta.missing.len() + delta.unexpected.len(),
        roundtrip,
    })
}
