//! Offline longitudinal comparison. This module never infers ownership:
//! "present" only means that a named layer/anchor matches at a given point.
pub mod follow_up;
pub mod generation;
use crate::object_plan::{compare, Anchor, Area, Comparison};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
type Result<T> = std::result::Result<T, &'static str>;
const EMPTY: u16 = u16::MAX;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct World {
    pub width: usize,
    pub height: usize,
    pub materials: BTreeMap<u16, String>,
    pub tiles: Vec<(u16, u16)>,
    pub objects: Vec<Anchor>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outline {
    pub area: Area,
    // Local row-major index and only the required layers from the matched template.
    pub expected: Vec<(usize, Option<u16>, Option<u16>)>,
    pub objects: Vec<Anchor>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Baseline {
    pub world: World,
    pub outline: Outline,
    pub label: String,
}
#[derive(Debug, PartialEq, Serialize)]
pub struct Changes {
    pub unchanged: usize,
    pub cleared: usize,
    pub replaced: usize,
    pub grid: Vec<String>,
    // Localized changes in unrelated layers. One shared cell can appear twice.
    pub other: Vec<(usize, usize, usize, String, String)>,
    pub other_count: usize,
    pub distant_count: usize,
    pub distant_populated: usize,
    pub matched_objects: Vec<Anchor>,
    pub absent_objects: Vec<Anchor>,
    pub duplicate_objects: Vec<Anchor>,
    pub neighbours: Comparison,
    pub distant_objects: Comparison,
}
fn inside(a: Area, col: usize, row: usize) -> bool {
    (a.left..=a.right).contains(&col) && (a.top..=a.bottom).contains(&row)
}
fn adjacent(a: Area, col: usize, row: usize) -> bool {
    col + 1 >= a.left && row + 1 >= a.top && col <= a.right + 1 && row <= a.bottom + 1
}
impl World {
    pub fn validate(&self) -> Result<()> {
        if !(1..=1000).contains(&self.width)
            || !(1..=1000).contains(&self.height)
            || self.width * self.height > 200000
            || self.tiles.len() != self.width * self.height
            || self.objects.len() > 20000
            || self.materials.len() > 8192
            || self.materials.contains_key(&EMPTY)
        {
            return Err("地图尺寸、方块表或对象数量无效");
        }
        let mut seen = BTreeSet::new();
        for name in self.materials.values() {
            if name.is_empty()
                || name.len() > 128
                || !name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'))
                || !seen.insert(name.to_ascii_lowercase())
            {
                return Err("材质字典重复或含未知名称");
            }
        }
        if self.tiles.iter().any(|&(a, b)| {
            [a, b]
                .iter()
                .any(|v| *v != EMPTY && !self.materials.contains_key(v))
        }) {
            return Err("地图包含未经确认的材质编号，需在同一世界保存后再读");
        }
        if self.objects.iter().any(|a| {
            a.col >= self.width
                || a.row >= self.height
                || a.id.trim().is_empty()
                || a.id.len() > 128
        }) {
            return Err("地图对象不完整或坐标越界");
        }
        Ok(())
    }
    fn name(&self, id: u16) -> &str {
        if id == EMPTY {
            ""
        } else {
            &self.materials[&id]
        }
    }
}
impl Baseline {
    pub fn validate(&self) -> Result<()> {
        let world = &self.world;
        world.validate()?;
        let r = &self.outline;
        let a = r.area;
        if a.left > a.right
            || a.top > a.bottom
            || a.right >= world.width
            || a.bottom >= world.height
            || a.right - a.left >= 400
            || a.bottom - a.top >= 400
            || self.label.is_empty()
            || self.label.len() > 256
        {
            return Err("登记范围或模板名称无效");
        }
        let w = a.right - a.left + 1;
        let h = a.bottom - a.top + 1;
        if r.expected.is_empty()
            || r.expected.len() > w * h
            || r.objects.is_empty()
            || r.objects.len() > 20000
        {
            return Err("未取得完整模板图层与锚点");
        }
        let mut seen = BTreeSet::new();
        for &(index, front, inner) in &r.expected {
            if index >= w * h
                || !seen.insert(index)
                || (front.is_none() && inner.is_none())
                || front == Some(EMPTY)
                || inner == Some(EMPTY)
            {
                return Err("轮廓重复、越界或缺少材质");
            }
            let tile = world.tiles[(a.top + index / w) * world.width + a.left + index % w];
            if front.is_some_and(|n| n != tile.0) || inner.is_some_and(|n| n != tile.1) {
                return Err("基准图层和模板不符");
            }
        }
        let mut counts = BTreeMap::new();
        for object in &world.objects {
            *counts.entry(object).or_insert(0usize) += 1;
        }
        let mut pairs = BTreeSet::new();
        for o in &r.objects {
            if !inside(a, o.col, o.row) || !pairs.insert(o) || counts.get(o) != Some(&1) {
                return Err("模板锚点缺失、重复或越界");
            }
        }
        Ok(())
    }

    pub fn compare(&self, now: &World) -> Result<Changes> {
        self.validate()?;
        now.validate()?;
        let old = &self.world;
        if old.width != now.width || old.height != now.height {
            return Err("地图尺寸不同，无法逐格复核");
        }
        let a = self.outline.area;
        let w = a.right - a.left + 1;
        let h = a.bottom - a.top + 1;
        let mut mask = vec![0u8; w * h];
        let mut grid = vec![vec![b'0'; w]; h];
        for &(i, f, b) in &self.outline.expected {
            mask[i] = u8::from(f.is_some()) + 2 * u8::from(b.is_some());
        }
        let mut unchanged = 0;
        let mut cleared = 0;
        let mut replaced = 0;
        let (mut other_count, mut distant_count, mut distant_populated) = (0, 0, 0);
        let mut other = Vec::new();
        for (i, (&(f, g), &(x, y))) in old.tiles.iter().zip(&now.tiles).enumerate() {
            let col = i % old.width;
            let row = i / old.width;
            let local = inside(a, col, row).then(|| (row - a.top) * w + col - a.left);
            let near = adjacent(a, col, row);
            if !near && (f != EMPTY || g != EMPTY) {
                distant_populated += 1;
            }
            let mut outside_changed = false;
            for (layer, (left, right)) in [(f, x), (g, y)].into_iter().enumerate() {
                let before = old.name(left);
                let after = now.name(right);
                let same = before.eq_ignore_ascii_case(after);
                if let Some(k) = local.filter(|&n| mask[n] & (1 << layer) != 0) {
                    // Two base-4 digits: 0 unrelated, 1 present, 2 cleared, 3 replaced.
                    let code = if same {
                        unchanged += 1;
                        1
                    } else if right == EMPTY {
                        cleared += 1;
                        2
                    } else {
                        replaced += 1;
                        3
                    };
                    let v =
                        (grid[k / w][k % w] as char).to_digit(16).unwrap() | (code << (layer * 2));
                    grid[k / w][k % w] = char::from_digit(v, 16).unwrap() as u8;
                } else if !same && near {
                    other_count += 1;
                    if other.len() < 256 {
                        other.push((col, row, layer, before.to_owned(), after.to_owned()));
                    }
                } else if !same {
                    outside_changed = true;
                }
            }
            distant_count += usize::from(outside_changed);
        }
        let mut pool = BTreeMap::new();
        for o in &now.objects {
            *pool.entry(o).or_insert(0usize) += 1;
        }
        let mut matched_objects = Vec::new();
        let mut absent_objects = Vec::new();
        let mut duplicate_objects = Vec::new();
        for o in &self.outline.objects {
            match pool.get(o).copied().unwrap_or_default() {
                0 => absent_objects.push(o.clone()),
                1 => matched_objects.push(o.clone()),
                _ => duplicate_objects.push(o.clone()),
            }
        }
        let partition = |world: &World| {
            let mut targets = self.outline.objects.iter().collect::<BTreeSet<_>>();
            world
                .objects
                .iter()
                .filter(|o| !targets.remove(*o))
                .cloned()
                .partition::<Vec<_>, _>(|o| adjacent(a, o.col, o.row))
        };
        let (near_a, far_a) = partition(old);
        let (near_b, far_b) = partition(now);
        Ok(Changes {
            unchanged,
            cleared,
            replaced,
            grid: grid
                .into_iter()
                .map(|v| String::from_utf8(v).unwrap())
                .collect(),
            other_count,
            other,
            distant_count,
            distant_populated,
            matched_objects,
            absent_objects,
            duplicate_objects,
            neighbours: compare(&near_a, &near_b),
            distant_objects: compare(&far_a, &far_b),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Baseline {
        let gate = Anchor {
            id: "door".into(),
            col: 1,
            row: 1,
        };
        let tree = Anchor {
            id: "tree".into(),
            col: 1,
            row: 1,
        };
        let mut tiles = vec![(EMPTY, EMPTY); 25];
        tiles[6] = (0, 1);
        tiles[7] = (1, 1);
        tiles[8] = (0, 0);
        tiles[22] = (0, 1);
        Baseline {
            world: World {
                width: 5,
                height: 5,
                materials: [(0, "stone".into()), (1, "wood".into())].into(),
                tiles,
                objects: vec![gate.clone(), tree],
            },
            outline: Outline {
                area: Area {
                    left: 1,
                    top: 1,
                    right: 3,
                    bottom: 2,
                },
                expected: vec![(0, None, Some(1)), (1, Some(1), Some(1))],
                objects: vec![gate],
            },
            label: "room".into(),
        }
    }
    #[test]
    fn front_and_inner_clear_replace_other_layer_ring_and_distant_are_independent() {
        let b = sample();
        let mut current = b.world.clone();
        current.tiles[6] = (EMPTY, EMPTY);
        current.tiles[7] = (0, 1);
        current.tiles[8] = (EMPTY, EMPTY);
        current.tiles[0] = (0, EMPTY);
        current.tiles[22] = (1, 0);
        current.objects.remove(0);
        let d = b.compare(&current).unwrap();
        assert_eq!((d.unchanged, d.cleared, d.replaced), (1, 1, 1));
        assert_eq!(d.grid, ["870", "000"]);
        assert_eq!(
            (d.other_count, d.distant_count, d.distant_populated),
            (4, 1, 1)
        );
        assert_eq!(d.absent_objects, b.outline.objects);
        assert_eq!(d.neighbours.matched, 1);
        assert!(d.neighbours.missing.is_empty());
        current.objects.push(b.outline.objects[0].clone());
        current.objects.push(b.outline.objects[0].clone());
        let d = b.compare(&current).unwrap();
        assert_eq!(d.duplicate_objects.len(), 1);
        assert_eq!(d.neighbours.unexpected.len(), 1);
    }
    #[test]
    fn generation_keeps_existing_replacements_shared_cells_and_other_changes_separate() {
        let mut b = sample();
        let mut old = b.world.clone();
        old.tiles[6] = (EMPTY, EMPTY); // Only inner belongs to this outline.
        old.tiles[7] = (0, 1); // Replaced front, retained inner.
        old.tiles[8] = (1, 0); // Unrelated change inside the bounds.
        old.tiles[22] = (1, 0); // Distant, two layers.
        old.objects.remove(0);
        old.objects.push(Anchor {
            id: "before".into(),
            col: 3,
            row: 1,
        });
        b.world.objects.push(Anchor {
            id: "after".into(),
            col: 1,
            row: 4,
        });
        let d = b.compare_generation(&old).unwrap();
        assert_eq!((d.added, d.replaced, d.unchanged), (1, 1, 1));
        assert_eq!((d.other_count, d.distant_count), (2, 1));
        assert_eq!(d.other[0], (1, 1, 0, "".into(), "stone".into()));
        assert_eq!(d.other[1], (3, 1, 0, "wood".into(), "stone".into()));
        assert_eq!(d.added_objects, b.outline.objects);
        assert_eq!(d.shared_objects, b.outline.objects);
        assert_eq!(d.neighbours.matched, 1);
        assert_eq!(d.neighbours.missing[0].id, "before");
        assert_eq!(d.distant_objects.unexpected[0].id, "after");
        assert_eq!(d.replay.remaining_layers, 5);
        assert_eq!(d.replay.remaining_objects, 2);
        assert!(d.replay.roundtrip);
        assert_eq!(d.replay.added_layers, 1);
        assert_eq!(d.replay.added_objects, 1);
        assert_eq!(d.grid, ["870", "000"]);
        assert_eq!(b.world.tiles[6], (0, 1));
        assert_eq!(b.world.objects[1].id, "tree");
    }

    #[test]
    fn blank_map_needs_no_dictionary_and_ambiguous_objects_stay_unchanged() {
        let b = sample();
        let mut old = World {
            width: 5,
            height: 5,
            materials: BTreeMap::new(),
            tiles: vec![(EMPTY, EMPTY); 25],
            objects: Vec::new(),
        };
        let d = b.compare_generation(&old).unwrap();
        assert_eq!(
            (d.added, d.added_objects.len(), d.distant_populated),
            (3, 1, 0)
        );
        assert!(d.before_materials.is_empty());
        old.objects.push(b.outline.objects[0].clone());
        let d = b.compare_generation(&old).unwrap();
        assert_eq!((d.added_objects.len(), d.matched_objects.len()), (0, 1));
        old.objects.push(b.outline.objects[0].clone());
        let d = b.compare_generation(&old).unwrap();
        assert_eq!((d.duplicate_objects.len(), d.replay.added_objects), (1, 0));
        old.tiles[9].0 = 9;
        assert!(b.compare_generation(&old).is_err());
        old.tiles[9].0 = EMPTY;
        old.width = 4;
        old.tiles.truncate(20);
        assert!(b.compare_generation(&old).is_err());
    }

    #[test]
    fn compare_by_name_across_reindexed_dictionaries() {
        let b = sample();
        let mut now = b.world.clone();
        now.materials = [(6, "STONE".into()), (9, "wood".into())].into();
        for (a, b) in &mut now.tiles {
            let code = |v| match v {
                0 => 6,
                1 => 9,
                _ => EMPTY,
            };
            *a = code(*a);
            *b = code(*b);
        }
        let across = b.compare_generation(&now).unwrap();
        assert_eq!((across.added, across.replaced, across.unchanged), (0, 0, 3));
        assert_eq!(across.replay.remaining_layers, 0);
        assert_eq!(across.before_materials[&9], across.after_materials[&1]);
        let d = b.compare(&now).unwrap();
        assert_eq!(
            (
                d.unchanged,
                d.replaced,
                d.cleared,
                d.other_count,
                d.distant_count
            ),
            (3, 0, 0, 0, 0)
        );
        let mut corrupt = b.clone();
        corrupt.outline.expected.push(corrupt.outline.expected[0]);
        assert!(corrupt.compare(&now).is_err());
        corrupt = b.clone();
        corrupt.outline.area.left = usize::MAX;
        assert!(corrupt.compare(&now).is_err());
        corrupt = b.clone();
        corrupt.outline.expected[0].1 = Some(EMPTY);
        assert!(corrupt.compare(&now).is_err());
        corrupt = b.clone();
        corrupt
            .world
            .objects
            .push(corrupt.outline.objects[0].clone());
        assert!(corrupt.compare(&now).is_err());
        now.materials.remove(&6);
        assert!(b.compare(&now).is_err());
    }
}
