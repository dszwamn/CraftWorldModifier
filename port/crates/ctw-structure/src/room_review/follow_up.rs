//! Three chronological observations of a room, including the surrounding
//! one-cell ring. Presence is by material name or (ID, coordinate, count).
//! A match after re-entry cannot establish identity or ownership.
use super::{adjacent, Anchor, Baseline, Result, World, EMPTY};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// World x,y, side (0 front, 1 inner), and three dictionary-local IDs.
/// Keep rows numeric so that a large number of changes remains portable.
type Layer = (usize, usize, u8, u16, u16, u16);
type Object = (Anchor, usize, usize, usize);

#[derive(Default, Debug, Serialize, PartialEq)]
pub struct Check {
    pub added_layers: Vec<Layer>,
    pub retained: usize,
    pub emptied: usize,
    pub replaced: usize,
    pub protected_layers: Vec<Layer>,
    pub nearby_layers: Vec<Layer>,
    pub added_objects: Vec<Object>,
    pub present: usize,
    pub absent: usize,
    pub repeated: usize,
    pub protected_objects: Vec<Object>,
    pub nearby_objects: Vec<Object>,
    pub distant_cells: usize,
    pub distant_populated: usize,
    pub distant_missing: usize,
    pub distant_extra: usize,
}

impl Baseline {
    pub fn follow_up(&self, first: &World, last: &World) -> Result<Check> {
        self.validate()?;
        first.validate()?;
        last.validate()?;
        let middle = &self.world;
        let (w, h) = (middle.width, middle.height);
        if [first, last].iter().any(|v| (v.width, v.height) != (w, h)) {
            return Err("三次记录的地图尺寸不同");
        }
        let area = self.outline.area;
        let span = area.right - area.left + 1;
        let mut mask = vec![0u8; w * h];
        for &(i, front, inner) in &self.outline.expected {
            let pos = (area.top + i / span) * w + area.left + i % span;
            mask[pos] = u8::from(front.is_some()) + 2 * u8::from(inner.is_some());
        }
        let mut out = Check::default();
        for (i, &bits) in mask.iter().enumerate() {
            let (x, y) = (i % w, i / w);
            let near = adjacent(area, x, y);
            let (a, b) = first.tiles[i];
            let (c, d) = middle.tiles[i];
            let (e, f) = last.tiles[i];
            let mut distant = false;
            for (layer, (old, seen, now)) in [(a, c, e), (b, d, f)].into_iter().enumerate() {
                let row = (x, y, layer as u8, old, seen, now);
                let same = middle.name(seen).eq_ignore_ascii_case(last.name(now));
                if bits & (1 << layer) != 0 {
                    if old == EMPTY {
                        out.added_layers.push(row);
                        if same {
                            out.retained += 1;
                        } else if now == EMPTY {
                            out.emptied += 1;
                        } else {
                            out.replaced += 1;
                        }
                    } else if !same {
                        // This includes replacements during generation. Restoring a
                        // pre-generation value is reported, never silently ignored.
                        out.protected_layers.push(row);
                    }
                } else if near && !same {
                    out.nearby_layers.push(row);
                } else if !near && !same {
                    distant = true;
                }
            }
            out.distant_cells += usize::from(distant);
            out.distant_populated += usize::from(!near && (c != EMPTY || d != EMPTY));
        }
        let targets = self.outline.objects.iter().collect::<BTreeSet<_>>();
        let mut counts = BTreeMap::<&Anchor, [usize; 3]>::new();
        for (n, world) in [first, middle, last].into_iter().enumerate() {
            for obj in &world.objects {
                counts.entry(obj).or_default()[n] += 1;
            }
        }
        for (k, [a, b, c]) in counts {
            if targets.contains(k) {
                if b != 1 {
                    return Err("匹配对象在生成时不唯一");
                }
                if a == 0 {
                    out.added_objects.push((k.clone(), a, b, c));
                    match c {
                        0 => out.absent += 1,
                        1 => out.present += 1,
                        _ => out.repeated += 1,
                    }
                } else if b != c {
                    out.protected_objects.push((k.clone(), a, b, c));
                }
            } else if b != c && adjacent(area, k.col, k.row) {
                out.nearby_objects.push((k.clone(), a, b, c));
            } else if b != c {
                out.distant_missing += b.saturating_sub(c);
                out.distant_extra += c.saturating_sub(b);
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{object_plan::Area, room_review::Outline};

    fn sample() -> (World, Baseline) {
        let obj = |id: &str, col, row| Anchor {
            id: id.into(),
            col,
            row,
        };
        let gate = obj("gate", 2, 2);
        let ore = obj("ore", 3, 2);
        let mut first = World {
            width: 7,
            height: 5,
            materials: [(1, "soil".into()), (2, "rock".into())].into(),
            tiles: vec![(EMPTY, EMPTY); 35],
            objects: vec![ore.clone(), obj("tree", 2, 2), obj("grass", 6, 4)],
        };
        first.tiles[16].1 = 2;
        first.tiles[17].0 = 1;
        first.tiles[18].0 = 1;
        first.tiles[34] = (1, 2);
        let mut world = first.clone();
        world.objects.push(gate.clone());
        world.tiles[16].0 = 1;
        world.tiles[17] = (2, 1);
        let outline = Outline {
            area: Area {
                left: 2,
                right: 3,
                top: 2,
                bottom: 2,
            },
            expected: vec![(0, Some(1), Some(2)), (1, Some(2), Some(1))],
            objects: vec![gate, ore],
        };
        (
            first,
            Baseline {
                world,
                outline,
                label: "garden.map".into(),
            },
        )
    }

    #[test]
    fn distinguishes_renumbered_materials_and_anchor_multiplicity() {
        let (first, base) = sample();
        let mut now = base.world.clone();
        now.materials = [(11, "SOIL".into()), (22, "Rock".into())].into();
        for t in &mut now.tiles {
            for v in [&mut t.0, &mut t.1] {
                if *v != EMPTY {
                    *v *= 11;
                }
            }
        }
        now.objects.reverse();
        let report = base.follow_up(&first, &now).unwrap();
        assert_eq!(
            (report.retained, report.present, report.distant_cells),
            (2, 1, 0)
        );
        assert!(report.nearby_layers.is_empty() && report.protected_layers.is_empty());
        now.objects.push(now.objects[0].clone());
        let r = base.follow_up(&first, &now).unwrap();
        assert_eq!((r.repeated, r.present, r.absent), (1, 0, 0));
        assert_eq!(r.added_objects[0].3, 2);
        assert!(r.nearby_objects.is_empty());
    }
    #[test]
    fn reports_other_layers_and_bystanders_independently() {
        let (first, base) = sample();
        let mut now = base.world.clone();
        now.tiles[16] = (EMPTY, EMPTY);
        now.tiles[17] = (1, 2);
        now.tiles[18].0 = EMPTY;
        now.tiles[34] = (EMPTY, EMPTY);
        now.objects.clear();
        let r = base.follow_up(&first, &now).unwrap();
        assert_eq!((r.retained, r.emptied, r.replaced), (0, 1, 1));
        assert_eq!((r.absent, r.present, r.repeated), (1, 0, 0));
        assert_eq!(
            r.protected_layers,
            vec![(2, 2, 1, 2, 2, EMPTY), (3, 2, 0, 1, 2, 1)]
        );
        assert_eq!(r.nearby_layers, vec![(4, 2, 0, 1, 1, EMPTY)]);
        assert_eq!(r.protected_objects[0].0.id, "ore");
        assert_eq!(r.nearby_objects[0].0.id, "tree");
        assert_eq!(
            (r.distant_cells, r.distant_populated, r.distant_missing),
            (1, 1, 1)
        );
    }
    #[test]
    fn rejects_invalid_observations_and_never_treats_existing_objects_as_new() {
        let (first, base) = sample();
        let mut now = first.clone();
        now.width = 5;
        now.height = 7;
        now.objects.clear();
        assert!(base.follow_up(&first, &now).is_err());
        now = first.clone();
        now.tiles[3].1 = 57;
        assert!(base.follow_up(&first, &now).is_err());
        let report = base.follow_up(&base.world, &first).unwrap();
        assert!(report.added_objects.is_empty() && report.added_layers.is_empty());
        assert_eq!(report.protected_objects.len(), 1);
        assert_eq!(report.protected_layers.len(), 3);
    }
}
