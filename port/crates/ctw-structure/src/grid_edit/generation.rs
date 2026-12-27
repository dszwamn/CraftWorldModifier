//! Convert the *observed* transition from empty to populated into exact
//! dry-run strokes on a user-selected save copy. A rectangle alone is never
//! evidence. No game objects, replaced layers, or pre-existing tiles are edited.
use super::{plan_grouped, Layer, Stroke, EMPTY};
#[cfg(test)]
use super::{Filter, MAX_SEGMENTS};
use crate::{
    room_review::{Baseline, World},
    save_map::{Environment, SaveMap},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Front,
    Inner,
    Both,
}
#[derive(Debug, Serialize)]
pub struct OutlinePlan {
    pub steps: Vec<Stroke>,
    pub scope: Scope,
    pub added_front: usize,
    pub added_inner: usize,
    pub unchanged: usize,
    pub replaced: usize,
    pub anchors_kept: usize,
    pub other_layers: usize,
}

type Result<T> = std::result::Result<T, &'static str>;

fn runs(
    layer: Layer,
    mask: &BTreeMap<usize, u16>,
    width: usize,
    out: &mut Vec<Stroke>,
) -> Result<()> {
    super::material_runs(false, layer, mask, width, out)
}

pub fn plan(
    earlier: &World,
    later: &Baseline,
    grid: &SaveMap,
    env: &Environment,
    scope: Scope,
) -> Result<OutlinePlan> {
    let comparison = later.compare_generation(earlier)?;
    let observed = &later.world;
    if (observed.width, observed.height, observed.tiles.len())
        != (grid.width, grid.height, grid.tiles.len())
    {
        return Err("存档尺寸与生成后的地图不同");
    }
    // Full map by name, not just a rectangular crop or equal numeric IDs.
    let same = |disk: u16, live: u16| {
        if disk == EMPTY || live == EMPTY {
            return disk == live;
        }
        matches!((grid.names.get(&disk),observed.materials.get(&live)),(Some(a),Some(b)) if a.eq_ignore_ascii_case(b))
    };
    if !grid
        .tiles
        .iter()
        .zip(&observed.tiles)
        .all(|(&(a, b), &(c, d))| same(a, c) && same(b, d))
    {
        return Err("存档与生成后的全图双层材质不一致，请核对来源或保存时间");
    }
    let area = later.outline.area;
    let width = area.right - area.left + 1;
    let mut masks = [BTreeMap::new(), BTreeMap::new()];
    let mut expected = grid.tiles.clone();
    for &(local, side, old, _) in &comparison.layers {
        if old.is_some() {
            continue;
        }
        let idx = (area.top + local / width) * grid.width + area.left + local % width;
        let (original, field) = if side == 0 {
            (earlier.tiles[idx].0, &mut expected[idx].0)
        } else {
            (earlier.tiles[idx].1, &mut expected[idx].1)
        };
        if original != EMPTY
            || *field == EMPTY
            || masks[side as usize].insert(idx, *field).is_some()
        {
            return Err("新增图层重复或与生成前后的记录不符");
        }
        if matches!(
            (scope, side),
            (Scope::Both, _) | (Scope::Front, 0) | (Scope::Inner, 1)
        ) {
            *field = EMPTY;
        }
    }
    let mut steps = Vec::new();
    if scope != Scope::Inner {
        runs(Layer::Front, &masks[0], grid.width, &mut steps)?;
    }
    if scope != Scope::Front {
        runs(Layer::Inner, &masks[1], grid.width, &mut steps)?;
    }
    if steps.is_empty() {
        return Err("所选图层没有从空白变为有材质的匹配记录");
    }
    let changes = plan_grouped(grid, env, &steps, steps.len())?;
    let mut actual = grid.tiles.clone();
    for &(i, a, b) in &changes.cells {
        actual[i] = (a, b);
    }
    if actual != expected
        || !changes.terrain.is_empty()
        || masks[0].len() + masks[1].len() != comparison.added
        || steps
            .iter()
            .zip(changes.per_step)
            .any(|(s, n)| n != (s.right - s.left + 1) * (s.bottom - s.top + 1))
    {
        return Err("预览越过新增图层，已拒绝整份计划");
    }
    Ok(OutlinePlan {
        steps,
        scope,
        added_front: masks[0].len(),
        added_inner: masks[1].len(),
        unchanged: comparison.unchanged,
        replaced: comparison.replaced,
        anchors_kept: later.outline.objects.len(),
        other_layers: comparison.other_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        object_plan::{Anchor, Area},
        room_review::Outline,
    };
    fn sample() -> (World, Baseline, SaveMap, Environment) {
        let portal = Anchor {
            id: "portal".into(),
            col: 2,
            row: 1,
        };
        let old = World {
            width: 5,
            height: 3,
            materials: [(100, "Rock".into()), (101, "wall".into())].into(),
            tiles: vec![(EMPTY, EMPTY); 15],
            objects: vec![],
        };
        let mut before = old.clone();
        before.tiles[1] = (100, 101);
        before.tiles[5].1 = 100;
        let mut after = old;
        after.objects = vec![
            portal.clone(),
            Anchor {
                id: "tree".into(),
                col: 2,
                row: 1,
            },
        ];
        after.tiles.fill((100, 101));
        let outline = Outline {
            area: Area {
                left: 0,
                top: 0,
                right: 3,
                bottom: 2,
            },
            objects: vec![portal],
            expected: vec![
                (0, Some(100), Some(101)),
                (1, Some(100), Some(101)),
                (2, Some(100), None),
                (4, Some(100), Some(101)),
                (6, Some(100), None),
                (8, Some(100), None),
                (10, Some(100), None),
            ],
        };
        let later = Baseline {
            label: "room".into(),
            outline,
            world: after,
        };
        let map = SaveMap {
            width: 5,
            height: 3,
            names: [(9, "rock".into()), (3, "WALL".into())].into(),
            tiles: vec![(9, 3); 15],
        };
        let env = Environment {
            water: vec![128; 15],
            explored: vec![1; 15],
        };
        (before, later, map, env)
    }

    #[test]
    fn mixed_materials_same_cell_holes_and_replacements_are_independent() {
        let (before, later, grid, env) = sample();
        for scope in [Scope::Front, Scope::Inner, Scope::Both] {
            let out = plan(&before, &later, &grid, &env, scope).unwrap();
            assert_eq!(
                (
                    out.added_front,
                    out.added_inner,
                    out.replaced,
                    out.unchanged
                ),
                (6, 1, 1, 2)
            );
            let delta = plan_grouped(&grid, &env, &out.steps, out.steps.len()).unwrap();
            assert_eq!(delta.front, if scope == Scope::Inner { 0 } else { 6 });
            assert_eq!(delta.inner, if scope == Scope::Front { 0 } else { 1 });
            assert_eq!(
                out.steps.len(),
                match scope {
                    Scope::Both => 3,
                    Scope::Front => 2,
                    Scope::Inner => 1,
                }
            );
            assert_eq!(later.world.objects.len(), 2);
            for (i, a, b) in delta.cells {
                assert!(matches!(i, 0 | 2 | 5 | 7 | 10 | 12));
                if scope != Scope::Inner {
                    assert_eq!(a, EMPTY);
                }
                if i != 0 || scope == Scope::Front {
                    assert_eq!(b, 3);
                }
            }
        }
    }

    #[test]
    fn even_distant_changes_or_mismatched_names_refuse_the_entire_projection() {
        let (before, later, mut grid, env) = sample();
        grid.tiles[14].0 = EMPTY;
        assert!(plan(&before, &later, &grid, &env, Scope::Both).is_err());
        grid.tiles[14].0 = 9;
        grid.names.insert(9, "wall".into());
        assert!(plan(&before, &later, &grid, &env, Scope::Both).is_err());
        grid.names.insert(9, "rock".into());
        assert!(plan(&later.world, &later, &grid, &env, Scope::Both).is_err());
    }

    #[test]
    fn a_group_counts_as_one_action_only_if_all_original_cells_match() {
        let (_, _, grid, env) = sample();
        let mut group = Vec::new();
        runs(
            Layer::Front,
            &[(0, 9), (2, 9)].into(),
            grid.width,
            &mut group,
        )
        .unwrap();
        let stroke = group[0];
        assert!(plan_grouped(&grid, &env, &group, 2).is_ok());
        assert!(plan_grouped(&grid, &env, &group, 3).is_err());
        assert!(plan_grouped(&grid, &env, &[stroke, stroke], 2).is_err());
        for invalid in [
            Stroke {
                layer: Layer::Explored,
                ..stroke
            },
            Stroke {
                filter: Filter::Any,
                ..stroke
            },
            Stroke {
                target: 9,
                ..stroke
            },
            Stroke {
                filter: Filter::Only(3),
                ..stroke
            },
        ] {
            assert!(plan_grouped(&grid, &env, &[invalid], 1).is_err());
        }
        group.extend(std::iter::repeat_n(stroke, 127));
        assert!(plan_grouped(&grid, &env, &group, 2).is_ok());
        assert!(super::super::plan_layers(&grid, &env, &group).is_err());
        group.push(stroke);
        assert!(plan_grouped(&grid, &env, &group, 2).is_err());
    }

    #[test]
    fn configured_template_layers_replay_without_filling_any_holes() {
        let Some(dir) = std::env::var_os("CTW_RECIPE_TEST_DATA") else {
            return;
        };
        let levels = std::path::Path::new(&dir).parent().unwrap().join("Levels");
        let (mut maps, mut large, mut max, mut layers, mut skipped) = (0, 0, 0, 0, 0);
        for entry in std::fs::read_dir(levels).unwrap() {
            let file = entry.unwrap().path();
            if !file
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("map"))
            {
                continue;
            }
            let bytes = std::fs::read(&file).unwrap();
            let Ok(tpl) = crate::template::decode(&bytes) else {
                skipped += 1;
                continue;
            };
            let (w, h) = (tpl.grid.width as usize, tpl.grid.height as usize);
            let mut grid = SaveMap {
                width: w,
                height: h,
                names: tpl.names,
                tiles: vec![(EMPTY, EMPTY); w * h],
            };
            let env = Environment {
                water: vec![0; w * h],
                explored: vec![1; w * h],
            };
            let mut by_side = [BTreeMap::new(), BTreeMap::new()];
            for (i, a, b) in tpl.cells {
                let i = i as usize;
                grid.tiles[i] = (a.unwrap_or(EMPTY), b.unwrap_or(EMPTY));
                for (side, id) in [a, b].into_iter().enumerate() {
                    if let Some(id) = id {
                        by_side[side].insert(i, id);
                    }
                }
            }
            let mut steps = Vec::new();
            for (n, k) in [Layer::Front, Layer::Inner].into_iter().enumerate() {
                runs(k, &by_side[n], w, &mut steps).unwrap();
            }
            let delta = plan_grouped(&grid, &env, &steps, steps.len()).unwrap();
            assert_eq!(delta.front, by_side[0].len());
            assert_eq!(delta.inner, by_side[1].len());
            assert_eq!(
                delta.per_step.iter().sum::<usize>(),
                delta.front + delta.inner
            );
            assert!(delta
                .cells
                .iter()
                .all(|(_, a, b)| (*a, *b) == (EMPTY, EMPTY)));
            assert!(delta.terrain.is_empty());
            max = max.max(steps.len());
            large += usize::from(steps.len() > 128);
            maps += 1;
            layers += delta.front + delta.inner;
        }
        assert!(maps > 0 && large > 0);
        eprintln!("grouped templates: {maps} decoded, {skipped} skipped, {layers} layers, {large} above 128, max {max}");
    }

    #[test]
    fn stroke_budget_never_truncates_or_bridges_a_gap() {
        let mask = (0usize..=MAX_SEGMENTS)
            .map(|n| (2 * n, if n % 2 == 0 { 3 } else { 4 }))
            .collect();
        assert!(runs(Layer::Front, &mask, 302, &mut Vec::new()).is_err());
        let mask = [
            (0, 4),
            (1, 4),
            (2, 5),
            (4, 4),
            (5, 4),
            (6, 4),
            (12, 4),
            (13, 4),
        ]
        .into();
        let mut strokes = Vec::new();
        runs(Layer::Front, &mask, 4, &mut strokes).unwrap();
        assert_eq!(strokes.len(), 4);
        assert!(strokes.iter().all(|s| s.top == s.bottom));
    }
}
