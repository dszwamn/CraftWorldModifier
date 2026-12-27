//! Material-only staging in an independent map. A hole never means "clear".
//! Placement uses names in the receiving save, never the template's local IDs.
use super::{generation::Scope, material_runs, Layer, Stroke, EMPTY, MAX_VISITS};
use crate::{object_plan::Area, portal_room::PortalRoom, save_map::SaveMap, template::Template};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod sections;
use sections::Choices;
pub use sections::{reference_markers, MarkerIssue, ReferenceMarkers, SkippedMarkers};
type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub left: usize,
    pub top: usize,
    pub nearest: bool,
    pub scope: Scope,
    pub variant: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct Placement {
    pub area: Area,
    pub added_front: usize,
    pub added_inner: usize,
    pub unchanged: usize,
    pub examined: usize,
    /// Distinct occupied positions in the source world. A room's bounds
    /// are never used to expand an object's position.
    pub fixed_cells: usize,
    /// Origins rejected on the first conflicting fixed object.
    pub object_conflicts: usize,
    #[serde(skip)]
    pub steps: Vec<Stroke>,
}

#[derive(Debug)]
struct Pixel {
    x: usize,
    y: usize,
    side: usize,
    id: u16,
}

struct Pattern {
    width: usize,
    height: usize,
    layers: Vec<Pixel>,
}

impl Pattern {
    fn resolve(
        grid: &SaveMap,
        tpl: &Template,
        choices: Option<&Choices>,
        request: Request,
    ) -> Result<Self> {
        // Repeated spellings in the destination are ambiguous even if one of
        // the integers happens to match the source's local resource number.
        let mut by_name = BTreeMap::new();
        for (&id, name) in &grid.names {
            if id != EMPTY {
                by_name
                    .entry(name.to_ascii_lowercase())
                    .and_modify(|v| *v = None)
                    .or_insert(Some(id));
            }
        }
        let mut missing = BTreeSet::new();
        let mut cache = BTreeMap::new();
        let mut layers = Vec::new();
        let mut add = |x, y, front, inner| -> Result<()> {
            for (side, from) in [front, inner].into_iter().enumerate() {
                if from == EMPTY
                    || (request.scope == Scope::Front && side != 0)
                    || (request.scope == Scope::Inner && side != 1)
                {
                    continue;
                }
                let id = if let Some(&id) = cache.get(&from) {
                    id
                } else {
                    let name = tpl.names.get(&from).ok_or("模板缺少材质名称")?;
                    let Some(&Some(id)) = by_name.get(&name.to_ascii_lowercase()) else {
                        missing.insert(name.as_str());
                        continue;
                    };
                    cache.insert(from, id);
                    id
                };
                layers.push(Pixel { x, y, side, id });
            }
            Ok(())
        };
        let (width, height) = match (choices, request.variant) {
            (None, None) => {
                let g = &tpl.grid;
                let [left, top, right, bottom] = g.bounds;
                if g.width == 0
                    || left > right
                    || top > bottom
                    || right >= g.width
                    || bottom >= g.height
                {
                    return Err("模板边界无效".into());
                }
                for &(pos, a, b) in &tpl.cells {
                    let (x, y) = (pos % g.width, pos / g.width);
                    if !(left..=right).contains(&x) || !(top..=bottom).contains(&y) {
                        return Err("模板图层越过边界".into());
                    }
                    add(
                        (x - left) as usize,
                        (y - top) as usize,
                        a.unwrap_or(EMPTY),
                        b.unwrap_or(EMPTY),
                    )?;
                }
                ((right - left + 1) as usize, (bottom - top + 1) as usize)
            }
            (Some(room), Some(number)) => {
                let (w, h, cells) = room
                    .get(number)
                    .ok_or_else(|| format!("分段组合应为 1 至 {}", room.len()))?;
                for &(x, y, (a, b)) in cells {
                    add(x, y, a, b)?;
                }
                (w, h)
            }
            (Some(_), None) => return Err("请先选择传送门的分段组合".into()),
            (None, Some(_)) => return Err("固定模板不接受分段组合".into()),
        };
        if !missing.is_empty() {
            let names = missing
                .iter()
                .take(5)
                .copied()
                .collect::<Vec<_>>()
                .join("、");
            return Err(format!(
                "此地图缺少或无法唯一匹配 {} 种材质（{}）。请换模板或图层。",
                missing.len(),
                names
            ));
        }
        if layers.is_empty() {
            return Err("模板在所选图层没有材质".into());
        }
        if width > grid.width || height > grid.height {
            return Err(format!("模板 {} × {} 超过地图尺寸", width, height));
        }
        Ok(Self {
            width,
            height,
            layers,
        })
    }
}

/// A particular layout with file padding removed. Coordinates are relative
/// to its placement origin. Empty layers are absent, never instructions to clear.
#[derive(Debug)]
pub struct Footprint {
    pub width: usize,
    pub height: usize,
    pub variant_count: usize,
    pub cells: Vec<(usize, usize, Option<u16>, Option<u16>)>,
    pub objects: ReferenceMarkers,
}

/// Reuse the save editor's validated segment layout for a live projection.
/// Every label is resolved against the destination registry by name. This
/// method has no access to a process and cannot submit an edit.
pub fn footprint(
    tpl: &Template,
    bytes: &[u8],
    variant: usize,
    names: &BTreeMap<u16, String>,
) -> Result<Footprint> {
    let choices = Choices::read(tpl, bytes)?;
    let variant_count = choices.as_ref().map_or(1, Choices::len);
    if !(1..=variant_count).contains(&variant) {
        return Err(format!("请选择第 1 至 {variant_count} 个组合"));
    }
    let request = Request {
        left: 0,
        top: 0,
        nearest: false,
        scope: Scope::Both,
        variant: choices.as_ref().map(|_| variant),
    };
    let grid = SaveMap {
        width: 400,
        height: 400,
        names: names.clone(),
        tiles: vec![],
    };
    let pattern = Pattern::resolve(&grid, tpl, choices.as_ref(), request)?;
    let (width, height) = (pattern.width, pattern.height);
    let objects = reference_markers(tpl, bytes, request.variant, width, height)
        .ok_or("模板对象与所选布局无法对齐")?;
    let mut points = BTreeMap::<(usize, usize), [Option<u16>; 2]>::new();
    for p in pattern.layers {
        let entry = points.entry((p.y, p.x)).or_default();
        if p.x >= width || p.y >= height || entry[p.side].replace(p.id).is_some() {
            return Err("模板图层重复或超出该组合范围".into());
        }
    }
    let cells = points
        .into_iter()
        .map(|((y, x), [f, i])| (x, y, f, i))
        .collect();
    Ok(Footprint {
        width,
        height,
        variant_count,
        cells,
        objects,
    })
}

/// Index only material requirements and footprint size. No layout, save
/// content, object records or installation path are embedded in the index.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Requirements {
    pub width: usize,
    pub height: usize,
    pub front: BTreeSet<String>,
    pub inner: BTreeSet<String>,
}

impl Requirements {
    pub fn matches(
        &self,
        width: usize,
        height: usize,
        names: &BTreeSet<String>,
        scope: Scope,
    ) -> bool {
        self.width <= width
            && self.height <= height
            && match scope {
                Scope::Front => !self.front.is_empty() && self.front.is_subset(names),
                Scope::Inner => !self.inner.is_empty() && self.inner.is_subset(names),
                Scope::Both => {
                    !(self.front.is_empty() && self.inner.is_empty())
                        && self.front.is_subset(names)
                        && self.inner.is_subset(names)
                }
            }
    }
}

/// The public catalog contains a single row for a fixed template, one
/// row per selectable combination. Unknown segmentation stops indexing.
pub fn requirements(tpl: &Template, bytes: &[u8]) -> Result<Vec<Requirements>> {
    let choices = Choices::read(tpl, bytes)?;
    let grid = SaveMap {
        width: 400,
        height: 400,
        names: tpl.names.clone(),
        tiles: Vec::new(),
    };
    (1..=choices.as_ref().map_or(1, Choices::len))
        .map(|n| {
            let request = Request {
                left: 0,
                top: 0,
                nearest: false,
                scope: Scope::Both,
                variant: choices.is_some().then_some(n),
            };
            let p = Pattern::resolve(&grid, tpl, choices.as_ref(), request)?;
            let mut sides = [BTreeSet::new(), BTreeSet::new()];
            for pixel in p.layers {
                sides[pixel.side].insert(pixel.id);
            }
            let [front, inner] = sides.map(|ids| {
                ids.into_iter()
                    .map(|id| tpl.names[&id].to_ascii_lowercase())
                    .collect()
            });
            Ok(Requirements {
                width: p.width,
                height: p.height,
                front,
                inner,
            })
        })
        .collect()
}

/// Fixed objects have no verified foreground/background assignment. Protect
/// their exact cell on either layer, only when that layer would be added.
/// Moving sprites and the known off-map camp have no permanent tile anchor.
#[derive(Default)]
pub(super) struct FixedCells {
    counts: BTreeMap<usize, usize>,
}

impl FixedCells {
    pub(super) fn read(
        map: &SaveMap,
        table: &crate::save_objects::Observation,
    ) -> std::result::Result<Self, &'static str> {
        if !(1..=1000).contains(&map.width) || !(1..=1000).contains(&map.height) {
            return Err("对象位置与地图尺寸不符");
        }
        let mut cells = Self::default();
        for obj in &table.objects {
            obj.validate_position(map.width, map.height)?;
            if obj.on_map && !obj.moving() {
                let pos = obj.row as usize * map.width + obj.col as usize;
                *cells.counts.entry(pos).or_default() += 1;
            }
        }
        Ok(cells)
    }
    pub(super) fn at(&self, pos: usize) -> usize {
        self.counts.get(&pos).copied().unwrap_or_default()
    }
}

/// Resolve the complete segment directory before accepting a placement.
/// Segmented sheets never fall back to the full raw image.
/// This geometry-only API has no save objects. Use plan_in_world for disk maps.
pub fn plan_template(
    grid: &SaveMap,
    tpl: &Template,
    bytes: &[u8],
    request: Request,
) -> Result<Placement> {
    let choices = Choices::read(tpl, bytes)?;
    plan(grid, tpl, choices.as_ref(), request)
}

pub fn plan_in_world(
    grid: &SaveMap,
    table: &crate::save_objects::Observation,
    tpl: &Template,
    bytes: &[u8],
    request: Request,
) -> Result<Placement> {
    let occupied = FixedCells::read(grid, table)?;
    let choices = Choices::read(tpl, bytes)?;
    guarded_plan(grid, tpl, choices.as_ref(), request, &occupied)
}

fn plan(
    grid: &SaveMap,
    tpl: &Template,
    choices: Option<&Choices>,
    request: Request,
) -> Result<Placement> {
    guarded_plan(grid, tpl, choices, request, &FixedCells::default())
}

fn guarded_plan(
    grid: &SaveMap,
    tpl: &Template,
    choices: Option<&Choices>,
    request: Request,
    occupied: &FixedCells,
) -> Result<Placement> {
    let (w, h) = (grid.width, grid.height);
    if !(1..=1000).contains(&w)
        || !(1..=1000).contains(&h)
        || w * h > 200_000
        || w * h != grid.tiles.len()
        || request.left >= w
        || request.top >= h
    {
        return Err("地图尺寸或起点无效".into());
    }
    let p = Pattern::resolve(grid, tpl, choices, request)?;
    let (last_x, last_y) = (w - p.width, h - p.height);
    let mut origins = Vec::new();
    if request.nearest {
        for y in 0..=last_y {
            for x in 0..=last_x {
                origins.push((request.left.abs_diff(x) + request.top.abs_diff(y), y, x));
            }
        }
        origins.sort_unstable();
    } else {
        if request.left > last_x || request.top > last_y {
            return Err(format!(
                "模板 {} × {} 超出地图，左上角最大为 ({last_x}, {last_y})",
                p.width, p.height
            ));
        }
        origins.push((0, request.top, request.left));
    }
    let mut budget = MAX_VISITS;
    let mut object_conflicts = 0;
    'candidate: for (i, (_, top, left)) in origins.into_iter().enumerate() {
        let mut unchanged = 0;
        for pixel in &p.layers {
            budget = budget
                .checked_sub(1)
                .ok_or("已达到本次查找上限，请将起点移到空旷处重试")?;
            let (x, y) = (left + pixel.x, top + pixel.y);
            let cell = grid.tiles[y * w + x];
            let old = if pixel.side == 0 { cell.0 } else { cell.1 };
            if old == pixel.id {
                unchanged += 1;
            } else if old == EMPTY {
                let count = occupied.at(y * w + x);
                if count > 0 {
                    if request.nearest {
                        object_conflicts += 1;
                        continue 'candidate;
                    }
                    let side = ["前景", "内层"][pixel.side];
                    return Err(format!(
                        "({x}, {y}) 有 {count} 个固定对象，未添加{side}。可查找附近空位。"
                    ));
                }
            } else {
                if request.nearest {
                    continue 'candidate;
                }
                let name = grid
                    .names
                    .get(&old)
                    .map(String::as_str)
                    .unwrap_or("未知材质");
                let side = ["前景", "内层"][pixel.side];
                return Err(format!(
                    "({x}, {y}) 的{side}已有 {name}，未放置。可查找附近空位。"
                ));
            }
        }
        if unchanged == p.layers.len() {
            if request.nearest {
                continue;
            }
            return Err("所选位置的材质已全部相同，无需重复放置".into());
        }
        let mut masks = [BTreeMap::new(), BTreeMap::new()];
        for pixel in &p.layers {
            let pos = (top + pixel.y) * w + left + pixel.x;
            let (a, b) = grid.tiles[pos];
            if [a, b][pixel.side] == EMPTY && masks[pixel.side].insert(pos, pixel.id).is_some() {
                return Err("模板含重复的图层记录".into());
            }
        }
        let mut steps = Vec::new();
        material_runs(true, Layer::Front, &masks[0], w, &mut steps)?;
        material_runs(true, Layer::Inner, &masks[1], w, &mut steps)?;
        return Ok(Placement {
            area: Area {
                left,
                top,
                right: left + p.width - 1,
                bottom: top + p.height - 1,
            },
            added_front: masks[0].len(),
            added_inner: masks[1].len(),
            unchanged,
            examined: i + 1,
            fixed_cells: occupied.counts.len(),
            object_conflicts,
            steps,
        });
    }
    if object_conflicts > 0 {
        return Err(format!(
            "没有可放置的空位，{object_conflicts} 个起点遇到固定对象，现有草稿已保留"
        ));
    }
    Err("没有可放置的空位，现有草稿已保留".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        grid_edit::{plan_batches, FillGroup, Filter, Groups},
        save_map::Environment,
        template::Grid,
    };

    fn sample() -> (SaveMap, Template, Request) {
        let mut grid = SaveMap {
            width: 6,
            height: 4,
            names: [(0, "Rock".into()), (9, "wall".into()), (80, "sand".into())].into(),
            tiles: vec![(EMPTY, EMPTY); 24],
        };
        grid.tiles[7].1 = 80; // Unselected layer under the leftmost tile.
        grid.tiles[8] = (80, 80); // Hole inside the rectangle.
        grid.tiles[9].0 = 0; // Same name, different ID.
        let tpl = Template {
            grid: Grid {
                version: 629,
                width: 5,
                height: 4,
                bounds: [1, 1, 3, 2],
            },
            names: [(9, "rock".into()), (80, "wall".into())].into(),
            cells: vec![
                (6, Some(9), None),
                (8, Some(9), Some(80)),
                (11, Some(9), None),
                (12, None, Some(80)),
                (13, Some(9), Some(80)),
            ],
            tail_start: 0,
        };
        (
            grid,
            tpl,
            Request {
                left: 1,
                top: 1,
                scope: Scope::Both,
                nearest: false,
                variant: None,
            },
        )
    }

    fn environment(n: usize) -> Environment {
        Environment {
            water: vec![159; n],
            explored: vec![1; n],
        }
    }
    fn fill(n: usize) -> Groups {
        Groups {
            clear_segments: 0,
            fills: vec![FillGroup { start: 0, count: n }],
        }
    }
    #[test]
    fn translated_ids_skip_existing_layers_holes_and_unselected_sides() {
        let (grid, tpl, r) = sample();
        let p = plan(&grid, &tpl, None, r).unwrap();
        assert_eq!(
            p.area,
            Area {
                left: 1,
                top: 1,
                right: 3,
                bottom: 2
            }
        );
        assert_eq!((p.added_front, p.added_inner, p.unchanged), (3, 3, 1));
        let out = plan_batches(&grid, &environment(24), &p.steps, &fill(p.steps.len())).unwrap();
        assert_eq!(
            out.cells,
            vec![
                (7, 0, 80),
                (9, 0, 9),
                (13, 0, EMPTY),
                (14, EMPTY, 9),
                (15, 0, 9)
            ]
        );
        assert!(out.terrain.is_empty());
        let mut grid = grid;
        grid.names.remove(&9);
        assert!(plan(&grid, &tpl, None, r).unwrap_err().contains("wall"));
        let p = plan(
            &grid,
            &tpl,
            None,
            Request {
                scope: Scope::Front,
                ..r
            },
        )
        .unwrap();
        assert_eq!((p.added_front, p.added_inner, p.unchanged), (3, 0, 1));
        grid.names.insert(100, "ROCK".into());
        assert!(plan(
            &grid,
            &tpl,
            None,
            Request {
                scope: Scope::Front,
                ..r
            }
        )
        .unwrap_err()
        .contains("rock"));
    }
    #[test]
    fn conflict_reports_exact_coordinate_and_nearest_search_is_bounded_and_stable() {
        let (mut grid, tpl, r) = sample();
        grid.tiles[15].1 = 80;
        let first = plan(&grid, &tpl, None, r).unwrap_err();
        assert!(
            first.contains("(3, 2)") && first.contains("内层") && first.contains("sand"),
            "{first}"
        );
        let nearby = Request { nearest: true, ..r };
        let choice = plan(&grid, &tpl, None, nearby).unwrap();
        let again = plan(&grid, &tpl, None, nearby).unwrap();
        assert_eq!(choice.area, again.area);
        assert!(choice.examined > 1);
        let unchanged = plan_batches(
            &grid,
            &environment(24),
            &choice.steps,
            &fill(choice.steps.len()),
        )
        .unwrap();
        for (i, a, b) in unchanged.cells {
            let old = grid.tiles[i];
            assert!(old.0 == EMPTY || old.0 == a);
            assert!(old.1 == EMPTY || old.1 == b);
        }
        for bad in [
            Request { left: 4, ..r },
            Request {
                left: usize::MAX,
                ..nearby
            },
            Request { top: 3, ..r },
            Request {
                variant: Some(1),
                ..r
            },
        ] {
            assert!(plan(&grid, &tpl, None, bad).is_err());
        }
        grid.tiles.fill((80, 80));
        assert!(plan(&grid, &tpl, None, nearby)
            .unwrap_err()
            .contains("没有可放置"));
        grid.tiles.fill((0, 9));
        assert!(plan(&grid, &tpl, None, r).unwrap_err().contains("全部相同"));
    }
    fn object(id: &str, col: i32, row: i32) -> crate::save_objects::Object {
        crate::save_objects::Object {
            id: id.into(),
            col,
            row,
            on_map: row >= 0,
            serial: 1,
            marker: 0,
        }
    }

    #[test]
    fn existing_anchors_block_only_actual_additions_and_count_coincident_records() {
        let (grid, tpl, r) = sample();
        let mut table = crate::save_objects::Observation {
            rooms: vec![],
            objects: vec![
                object("gate", 2, 1), // hole
                object("dwarf_ghost", 1, 1),
                object("goblin_airship", 1, 2),
                object("alien_spaceshuttle", 2, 2),
                object("frostling_camp", 3, -1),
            ],
        };
        let fits = |req, obs: &crate::save_objects::Observation| {
            guarded_plan(&grid, &tpl, None, req, &FixedCells::read(&grid, obs)?)
        };
        let p = fits(r, &table).unwrap();
        assert_eq!((p.fixed_cells, p.object_conflicts), (1, 0));
        assert_eq!(p.steps, plan(&grid, &tpl, None, r).unwrap().steps);
        for id in ["gate", "tree"] {
            table.objects.push(object(id, 3, 1));
        }
        // Existing matching foreground is untouched. The blank inner layer
        // at the same position is not a vacant object cell.
        let front = fits(
            Request {
                scope: Scope::Front,
                ..r
            },
            &table,
        )
        .unwrap();
        assert_eq!((front.fixed_cells, front.unchanged), (2, 1));
        for scope in [Scope::Both, Scope::Inner] {
            let why = fits(Request { scope, ..r }, &table).unwrap_err();
            assert!(why.contains("(3, 1)") && why.contains("2 个固定对象") && why.contains("内层"));
        }
        let nearest = fits(Request { nearest: true, ..r }, &table).unwrap();
        assert!(nearest.examined > 1 && nearest.object_conflicts >= 1);
        let occupied = FixedCells::read(&grid, &table).unwrap();
        let apply = |steps: &[Stroke]| {
            super::super::plan_checked(
                &grid,
                &environment(24),
                steps,
                &fill(steps.len()),
                &occupied,
            )
        };
        assert!(apply(&p.steps).unwrap_err().contains("固定对象"));
        assert!(apply(&front.steps).is_ok());
        assert!(apply(&nearest.steps).is_ok());
        table.objects.push(object("gate", 1, -1));
        assert!(fits(r, &table).is_err());
    }

    #[test]
    fn no_vacancy_when_all_origins_touch_anchors_even_on_empty_layers() {
        let (mut grid, tpl, r) = sample();
        grid.tiles.fill((EMPTY, EMPTY));
        let all = crate::save_objects::Observation {
            rooms: vec![],
            objects: (0..24).map(|i| object("gate", i % 6, i / 6)).collect(),
        };
        let occupied = FixedCells::read(&grid, &all).unwrap();
        let why =
            guarded_plan(&grid, &tpl, None, Request { nearest: true, ..r }, &occupied).unwrap_err();
        assert!(why.contains("12 个起点遇到固定对象"), "{why}");
        let one = plan(&grid, &tpl, None, r).unwrap().steps[0];
        let undo = Stroke {
            filter: Filter::Only(one.target),
            target: EMPTY,
            ..one
        };
        // A fill that gets erased later must still be checked, while the
        // same coordinates as an ordinary manual edit are a separate action.
        let check = |groups: &Groups| {
            super::super::plan_checked(&grid, &environment(24), &[one, undo], groups, &occupied)
        };
        assert!(check(&fill(1)).unwrap_err().contains("固定对象"));
        assert_eq!(check(&Groups::default()).unwrap().total, 0);
    }

    #[test]
    fn clear_fill_and_manual_edits_preserve_action_limits_and_reject_overlaps() {
        let (grid, tpl, r) = sample();
        let fill1 = plan(&grid, &tpl, None, r).unwrap().steps[0];
        let erase = Stroke {
            target: EMPTY,
            filter: Filter::Only(fill1.target),
            ..fill1
        };
        let filler = Stroke {
            layer: Layer::Explored,
            target: 0,
            filter: Filter::Any,
            ..fill1
        };
        let clear = Stroke {
            left: 2,
            right: 2,
            top: 1,
            bottom: 1,
            filter: Filter::Only(80),
            ..erase
        };
        let steps = [clear, fill1, erase, fill1, filler];
        let mut groups = Groups {
            clear_segments: 1,
            fills: vec![
                FillGroup { start: 1, count: 1 },
                FillGroup { start: 3, count: 1 },
            ],
        };
        let env = environment(24);
        let changes = plan_batches(&grid, &env, &steps, &groups).unwrap();
        assert_eq!((changes.front, changes.explored), (3, 2));
        assert_eq!(changes.per_step, vec![1, 2, 2, 2, 2]);
        for invalid in [
            FillGroup { start: 0, count: 1 },
            FillGroup { start: 1, count: 1 },
            FillGroup { start: 3, count: 0 },
            FillGroup {
                start: usize::MAX,
                count: 1,
            },
            FillGroup {
                start: 3,
                count: usize::MAX,
            },
            FillGroup { start: 4, count: 1 },
            FillGroup { start: 3, count: 3 },
        ] {
            groups.fills[1] = invalid;
            assert!(plan_batches(&grid, &env, &steps, &groups).is_err());
        }
        for invalid in [
            fill1,
            erase,
            Stroke {
                filter: Filter::Any,
                ..fill1
            },
            Stroke {
                target: 500,
                ..fill1
            },
            filler,
        ] {
            assert!(plan_batches(&grid, &env, &[fill1, invalid], &fill(2)).is_err());
        }
    }
    // Construct expected output in reverse (destination -> source) without
    // using the production segment records, grouping or layout builder.
    fn check_manual(
        tpl: &Template,
        bytes: &[u8],
        file: &str,
        v: usize,
        stride: usize,
        expected: &mut [(u16, u16)],
    ) {
        let w = tpl.grid.width as usize;
        let mut source = vec![(EMPTY, EMPTY); w * tpl.grid.height as usize];
        for &(i, a, b) in &tpl.cells {
            source[i as usize] = (a.unwrap_or(EMPTY), b.unwrap_or(EMPTY));
        }
        let (cols, rows, y0) = match file {
            "portal_old.map" => (16 + 2 * (v % 2), 8, 3),
            "portal_m.map" => (26, 19, 3),
            "ww_portal_01.map" => (43, 19, 19),
            _ => panic!("unexpected segmented sheet {file}"),
        };
        let table = tpl.objects(bytes).unwrap();
        let mut anchors = Vec::new();
        for y in 0..rows {
            for x in 0..cols {
                let sx = match file {
                    "portal_old.map" => match x {
                        0..=3 => [3, 32][v / 8] + x,
                        4..=5 => [7, 22, 26, 29][v / 2 % 4] + x - 4,
                        6..=12 => x + 3,
                        _ => [16, 37][v % 2] + x - 13,
                    },
                    "portal_m.map" if y < 14 && x >= 16 => x + 3 + 11 * v,
                    "portal_m.map" => x + 3,
                    _ if x < 12 && y < 18 => x + 28 + 44 * (v / 2),
                    _ if x >= 31 && y < 18 => x + 28 + 26 * (v % 2),
                    _ => x + 28,
                };
                expected[(y + 1) * stride + x + 1] = source[(y + y0) * w + sx];
                for m in &table.markers {
                    if (m.col, m.row) == (sx, y + y0) {
                        anchors.push((m.id.as_str(), x, y));
                    }
                }
            }
        }
        let refs = reference_markers(tpl, bytes, Some(v + 1), cols, rows).unwrap();
        let mut found = refs
            .markers
            .iter()
            .map(|m| (m.id.as_str(), m.col, m.row))
            .collect::<Vec<_>>();
        anchors.sort();
        found.sort();
        assert_eq!(found, anchors, "{file} layout {}", v + 1);
        assert_eq!(
            refs.skipped.invalid,
            usize::from(file == "ww_portal_01.map")
        );
        assert_eq!(refs.skipped.duplicate + refs.skipped.outside, 0);
        assert_eq!(refs.skipped.unselected + anchors.len(), table.markers.len());
        assert!(reference_markers(tpl, bytes, None, cols, rows).is_none());
        assert!(reference_markers(tpl, bytes, Some(v + 1), cols + 1, rows).is_none());
        assert!(reference_markers(tpl, bytes, Some(v + 1), cols, rows - 1).is_none());
    }

    #[test]
    fn segmented_directories_must_match_before_projection_when_configured() {
        let Some(dir) = std::env::var_os("CTW_RECIPE_TEST_DATA") else {
            return;
        };
        let levels = std::path::Path::new(&dir).parent().unwrap().join("Levels");
        for (file, n) in [
            ("portal_m.map", 3),
            ("portal_old.map", 16),
            ("ww_portal_01.map", 4),
        ] {
            let bytes = std::fs::read(levels.join(file)).unwrap();
            let tpl = crate::template::decode(&bytes).unwrap();
            let meta = tpl.objects(&bytes).unwrap();
            let choices = Choices::read(&tpl, &bytes).unwrap().unwrap();
            assert_eq!(choices.len(), n);
            assert!(choices.get(0).is_none() && choices.get(n + 1).is_none());
            let (w, h, _) = choices.get(1).unwrap();
            for index in [0, n + 1, usize::MAX] {
                assert!(reference_markers(&tpl, &bytes, Some(index), w, h).is_none());
            }
            assert!(PortalRoom::from_template(&tpl, &bytes).is_none());
            for i in 0..meta.segment_count {
                for field in 0..7 {
                    let mut corrupt = bytes.clone();
                    corrupt[meta.segment_start + 4 + 32 * i + 4 * field] ^= 1;
                    assert!(Choices::read(&tpl, &corrupt).is_err(), "{file} {i} {field}");
                    assert!(reference_markers(&tpl, &corrupt, Some(1), w, h).is_none());
                }
            }
        }
    }

    #[test]
    fn configured_placements_match_original_sparse_pixels_and_numbered_portal_previews() {
        let Some(dir) = std::env::var_os("CTW_RECIPE_TEST_DATA") else {
            return;
        };
        let levels = std::path::Path::new(&dir).parent().unwrap().join("Levels");
        let (mut fixed, mut variants, mut layers, mut max_runs, mut large) = (0, 0, 0, 0, 0);
        let mut manual = 0;
        for entry in std::fs::read_dir(levels).unwrap() {
            let file = entry.unwrap().path();
            if !file
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("map"))
            {
                continue;
            }
            let bytes = std::fs::read(&file).unwrap();
            let tpl = crate::template::decode(&bytes).unwrap();
            let portal = PortalRoom::from_template(&tpl, &bytes);
            let selected = Choices::read(&tpl, &bytes).unwrap();
            let numbered = portal
                .as_ref()
                .map(PortalRoom::previews)
                .unwrap_or_default();
            for variant in 0..selected.as_ref().map_or(1, Choices::len) {
                let (w, h) = (tpl.grid.width as usize + 3, tpl.grid.height as usize + 3);
                let mut grid = SaveMap {
                    width: w,
                    height: h,
                    names: tpl.names.clone(),
                    tiles: vec![(EMPTY, EMPTY); w * h],
                };
                let (_, _, mut r) = sample();
                let mut expected = grid.tiles.clone();
                if let Some(preview) = numbered.get(variant) {
                    variants += 1;
                    r.variant = Some(variant + 1);
                    let stride = preview["width"].as_u64().unwrap() as usize;
                    for row in preview["cells"].as_array().unwrap() {
                        let i = row[0].as_u64().unwrap() as usize;
                        let value = |j: usize| row[j].as_u64().map_or(EMPTY, |id| id as u16);
                        expected[(1 + i / stride) * w + 1 + i % stride] = (value(1), value(2));
                    }
                } else if selected.is_some() {
                    manual += 1;
                    r.variant = Some(variant + 1);
                    check_manual(
                        &tpl,
                        &bytes,
                        file.file_name().unwrap().to_str().unwrap(),
                        variant,
                        w,
                        &mut expected,
                    );
                } else {
                    fixed += 1;
                    let [x, y, _, _] = tpl.grid.bounds;
                    for &(index, a, b) in &tpl.cells {
                        let pos = (1 + (index / tpl.grid.width - y) as usize) * w
                            + 1
                            + (index % tpl.grid.width - x) as usize;
                        expected[pos] = (a.unwrap_or(EMPTY), b.unwrap_or(EMPTY));
                    }
                }
                let p = plan(&grid, &tpl, selected.as_ref(), r)
                    .unwrap_or_else(|e| panic!("{file:?} {e}"));
                let n = p.steps.len();
                let out = plan_batches(&grid, &environment(w * h), &p.steps, &fill(n)).unwrap();
                assert!(out.terrain.is_empty());
                assert_eq!(p.added_front + p.added_inner, out.front + out.inner);
                for (i, a, b) in out.cells {
                    grid.tiles[i] = (a, b);
                }
                assert_eq!(grid.tiles, expected, "{file:?} {variant}");
                assert!(plan(&grid, &tpl, selected.as_ref(), r)
                    .unwrap_err()
                    .contains("全部相同"));
                layers += out.front + out.inner;
                max_runs = max_runs.max(n);
                large += usize::from(n > 128);
            }
        }
        eprintln!("placements: {fixed} fixed, {variants} portal layouts, {manual} manual layouts, {layers} layers, {large} above 128, max {max_runs}");
        assert!(fixed == 1362 && variants == 48 && manual == 23 && max_runs > 128);
    }
}
