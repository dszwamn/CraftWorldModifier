//! Derive one group of additions from a checked local template. The public
//! command is preview-only. Export and later imports replay exact strokes.
use super::{failed, FillGroup, Groups, Result, Review, Source, Stroke};
use crate::room_templates::checked_file;
use crate::save_structures::layers::RoomSource;
#[path = "template_locations.rs"]
mod locations;
#[path = "template_origins.rs"]
pub(super) mod origins;
use ctw_structure::{
    grid_edit::{
        self,
        placement::{self, Request},
    },
    save_map::SaveMap,
    save_objects::{self, Observation},
};
pub(crate) use origins::PlacementSource;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

use ctw_structure::grid_edit::{generation::Scope, placement::Requirements};
use std::collections::BTreeMap;
const INDEX: &str = include_str!("../data/structure_layers.json");

fn options(grid: &SaveMap) -> Result<Value> {
    let mut index: BTreeMap<String, Vec<Requirements>> =
        serde_json::from_str(INDEX).map_err(|_| "无法读取模板材质索引")?;
    let names = grid
        .names
        .values()
        .map(|s| s.to_ascii_lowercase())
        .collect();
    let mut catalog = crate::get_structure_catalog();
    let rows = catalog["rows"].as_array_mut().ok_or("无法读取模板目录")?;
    for row in rows.iter_mut() {
        let file = row["file"].as_str().ok_or("目录缺少模板名称")?;
        let shapes = index.remove(file).ok_or("模板材质索引不完整")?;
        let expected = match file {
            "portal.map" | "primal_portal.map" => 24,
            "portal_old.map" => 16,
            "portal_m.map" => 3,
            "ww_portal_01.map" => 4,
            _ => 1,
        };
        if shapes.len() != expected {
            return Err("分段组合数量无效".into());
        }
        let choices=shapes.iter().map(|shape|{
            let accepts=|scope|shape.matches(grid.width,grid.height,&names,scope);
            json!({"width":shape.width, "height":shape.height,
                "front":accepts(Scope::Front),"inner":accepts(Scope::Inner),"both":accepts(Scope::Both)})
        }).collect::<Vec<_>>();
        *row = json!({"file":file,"name":row["name"],"category":row["category"],"choices":choices});
    }
    if !index.is_empty() {
        return Err("模板材质索引有额外文件".into());
    }
    Ok(json!({"ok":true,"read_only":true,"rows":rows}))
}

/// No template is read from disk until a specific preview is requested.
/// Compatibility flags are hints only. Each preview checks the local file.
#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn get_template_copy_options(source: Source) -> Value {
    let run = || -> Result<Value> {
        let bytes = source.read(&crate::save_roots())?;
        let mut data = options(&ctw_structure::save_map::decode(&bytes)?)?;
        data["source_sha256"] = json!(source.sha256);
        Ok(data)
    };
    run().unwrap_or_else(failed)
}

fn listed<'a>(catalog: &'a Value, filename: &str) -> Result<&'a Value> {
    catalog["rows"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["file"] == filename))
        .ok_or_else(|| "请选择目录中的结构文件".into())
}

fn load(
    levels: &Path,
    row: &Value,
    grid: &SaveMap,
    table: &Observation,
    request: Request,
) -> Result<(placement::Placement, Value)> {
    let (template, bytes) = checked_file(levels, row).ok_or("本机模板不可读或与内嵌目录不符")?;
    let plan = placement::plan_in_world(grid, table, &template, &bytes, request)?;
    let mut detail = serde_json::to_value(&plan).map_err(|e| e.to_string())?;
    detail["file"] = row["file"].clone();
    detail["name"] = row["name"].clone();
    detail["request"] = json!(request);
    detail["objects_edited"] = json!(0);
    let projected = locations::project(&template, &bytes, request.variant, plan.area, table);
    detail["object_locations"] = json!(projected.as_ref().map(|(locations, ..)| locations));
    detail["object_skipped"] = json!(projected.as_ref().map(|(_, skipped, _)| skipped));
    detail["object_issues"] = json!(projected.as_ref().map(|(_, _, issues)| issues));
    detail["template_sha256"] = json!(crate::save_snapshots::digest(&bytes));
    Ok((plan, detail))
}

fn preview(
    roots: &[PathBuf],
    levels: &Path,
    source: &Source,
    mut steps: Vec<Stroke>,
    mut groups: Groups,
    room_source: Option<&RoomSource>,
    mut placements: Vec<PlacementSource>,
    row: &Value,
    request: Request,
) -> Result<Value> {
    let bytes = source.read(roots)?;
    let (mut grid, env, table) = save_objects::decode_environment(&bytes)
        .map_err(|why| format!("无法核对固定对象，未放置模板。{why}"))?;
    // A target is blank only if it is still blank after every previous
    // operation, including manual edits between two placement groups.
    if !steps.is_empty() {
        let changes = grid_edit::plan_with_objects(&grid, &env, &steps, &groups, &table)?;
        for (i, a, b) in changes.cells {
            grid.tiles[i] = (a, b);
        }
    } else if groups.clear_segments != 0 || !groups.fills.is_empty() {
        return Err("空草稿不应包含区段记录".into());
    }
    let (plan, mut detail) = load(levels, row, &grid, &table, request)?;
    let start = steps.len();
    if placements.iter().any(|p| p.start >= start) {
        return Err("放置来源不属于已有草稿".into());
    }
    placements.push(PlacementSource {
        start,
        file: row["file"].as_str().ok_or("模板名称无效")?.to_owned(),
        template_sha256: detail["template_sha256"]
            .as_str()
            .ok_or("模板摘要无效")?
            .to_owned(),
        left: plan.area.left,
        top: plan.area.top,
        scope: request.scope,
        variant: request.variant,
    });
    groups.fills.push(FillGroup {
        start,
        count: plan.steps.len(),
    });
    steps.extend(plan.steps);
    let review =
        Review::run_with_sources(roots, source, &steps, &groups, room_source, &placements)?;
    if review.draft.changes.per_step[start..].iter().sum::<usize>()
        != plan.added_front + plan.added_inner
    {
        return Err("放置区段与实际新增图层不符".into());
    }
    let mut data = review.preview();
    if detail["object_locations"]
        .as_array()
        .is_some_and(|v| !v.is_empty())
    {
        if let Some(copy) = review.draft.copy.as_deref() {
            detail["object_trial"] = trial(
                copy,
                &table,
                grid.width,
                grid.height,
                &detail["object_locations"],
                &review.document,
            )
            .unwrap_or_else(|error| json!({"error":error}));
        }
    }
    data["placement"] = detail;
    Ok(data)
}

fn trial(
    copy: &[u8],
    table: &Observation,
    width: usize,
    height: usize,
    refs: &Value,
    doc: &Value,
) -> Result<Value> {
    let mut plan = crate::object_layout::template(copy, table, width, height, refs)?;
    crate::object_layout::bind_layout(&mut plan, "template", doc)?;
    Ok(plan)
}

/// Reconstruct the last template placement and independently derive the
/// object locations from the local map template. The caller supplies no
/// prototype numbers or coordinates for individual objects.
pub(crate) fn replay_layout(
    raw: &[u8],
    file: &str,
    table: &Observation,
    doc: &Value,
) -> Result<Value> {
    let hash = crate::save_snapshots::digest(raw);
    let (copy, _, verified) = super::recover_with_placements(raw, file, &hash, doc)?;
    let last = verified.last().ok_or("缺少模板来源")?;
    let origin: PlacementSource =
        serde_json::from_value(last["source"].clone()).map_err(|_| "模板来源无效")?;
    let group = doc["fill_groups"]
        .as_array()
        .and_then(|v| v.last())
        .ok_or("缺少模板分组")?;
    let steps = doc["steps"].as_array().ok_or("缺少模板区段")?.len();
    if group["start"] != origin.start
        || origin.start >= steps
        || group["count"] != steps - origin.start
    {
        return Err("只能核对本次预览的最后一组模板".into());
    }
    let levels = crate::local_data::file_root()
        .ok_or("请确认游戏目录")?
        .join("Levels");
    let catalog = crate::get_structure_catalog();
    let row = listed(&catalog, &origin.file)?;
    let (tpl, bytes) = checked_file(&levels, row).ok_or("本机模板不可读或已变化")?;
    if crate::save_snapshots::digest(&bytes) != origin.template_sha256 {
        return Err("放置模板摘要已变化".into());
    }
    let map = ctw_structure::save_map::decode(raw)?;
    let area = serde_json::from_value(last["area"].clone()).map_err(|_| "模板范围无效")?;
    let (refs, _, _) = locations::project(&tpl, &bytes, origin.variant, area, table)
        .ok_or("无法还原模板对象位置")?;
    trial(&copy, table, map.width, map.height, &json!(refs), doc)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn preview_template_copy(
    source: Source,
    steps: Vec<Stroke>,
    clear_segments: Option<usize>,
    fill_groups: Option<Vec<FillGroup>>,
    room_source: Option<RoomSource>,
    placement_sources: Option<Vec<PlacementSource>>,
    filename: String,
    request: Request,
) -> Value {
    let run = || -> Result<Value> {
        let root = crate::local_data::file_root().ok_or("请在设置中确认游戏目录")?;
        let catalog = crate::get_structure_catalog();
        let row = listed(&catalog, &filename)?;
        let groups = Groups {
            clear_segments: clear_segments.unwrap_or(0),
            fills: fill_groups.unwrap_or_default(),
        };
        preview(
            &crate::save_roots(),
            &root.join("Levels"),
            &source,
            steps,
            groups,
            room_source.as_ref(),
            placement_sources.unwrap_or_default(),
            row,
            request,
        )
    };
    run().unwrap_or_else(failed)
}

#[cfg(test)]
pub(crate) fn example(grid: &SaveMap) -> Option<String> {
    let index: BTreeMap<String, Vec<Requirements>> = serde_json::from_str(INDEX).unwrap();
    let names = grid
        .names
        .values()
        .map(|s| s.to_ascii_lowercase())
        .collect();
    index
        .iter()
        .filter(|(_, shapes)| shapes.len() == 1)
        .filter(|(_, shapes)| {
            let a = &shapes[0];
            a.width <= grid.width / 3
                && a.height <= 20
                && !a.front.is_empty()
                && !a.inner.is_empty()
                && a.matches(grid.width, grid.height, &names, Scope::Both)
        })
        .min_by_key(|(name, shapes)| {
            (
                name.as_str() != "temple1.map",
                (shapes[0].width * shapes[0].height).abs_diff(90),
            )
        })
        .map(|(name, _)| name.clone())
}

#[cfg(test)]
mod tests {
    use super::super::{publish, recover_project, stable_file};
    use super::*;
    use ctw_structure::save_map::{decode_copy_environment, decode_environment};
    use std::fs;

    #[test]
    fn embedded_material_hints_keep_combinations_separate_and_use_names() {
        let mut grid = SaveMap {
            width: 200,
            height: 200,
            names: BTreeMap::new(),
            tiles: Vec::new(),
        };
        grid.names.insert(23, "WALL_ancient".into());
        let catalog = options(&grid).unwrap();
        assert_eq!(catalog["rows"].as_array().unwrap().len(), 1367);
        let temple = listed(&catalog, "temple1.map").unwrap();
        assert_eq!(temple["choices"][0]["inner"], true);
        assert_eq!(temple["choices"][0]["both"], false);
        for (name, count) in [
            ("portal.map", 24),
            ("primal_portal.map", 24),
            ("portal_old.map", 16),
            ("portal_m.map", 3),
            ("ww_portal_01.map", 4),
        ] {
            assert_eq!(
                listed(&catalog, name).unwrap()["choices"]
                    .as_array()
                    .unwrap()
                    .len(),
                count
            );
        }
        assert!(listed(&catalog, "../portal.map").is_err());
        grid.width = 10;
        assert_eq!(
            listed(&options(&grid).unwrap(), "temple1.map").unwrap()["choices"][0]["inner"],
            false
        );
    }

    #[test]
    fn installed_material_index_and_checked_files_agree_when_configured() {
        let Some(dir) = std::env::var_os("CTW_RECIPE_TEST_DATA") else {
            return;
        };
        let levels = Path::new(&dir).parent().unwrap().join("Levels");
        let mut index: BTreeMap<String, Vec<Requirements>> = serde_json::from_str(INDEX).unwrap();
        let mut counts = [0; 3];
        for row in crate::get_structure_catalog()["rows"].as_array().unwrap() {
            let file = row["file"].as_str().unwrap();
            let (tpl, bytes) =
                checked_file(&levels, row).unwrap_or_else(|| panic!("unable to verify {file}"));
            let local = placement::requirements(&tpl, &bytes).unwrap();
            assert_eq!(index.remove(file).unwrap(), local, "{file}");
            counts[match local.len() {
                0 => 0,
                1 => 1,
                3 | 4 | 16 | 24 => 2,
                _ => panic!("{file}"),
            }] += 1;
            if local.len() != 1 {
                let grid = SaveMap {
                    width: 100,
                    height: 100,
                    names: tpl.names.clone(),
                    tiles: vec![(65535, 65535); 10000],
                };
                let r = Request {
                    variant: None,
                    scope: Scope::Both,
                    left: 1,
                    top: 1,
                    nearest: false,
                };
                let table = Observation {
                    objects: vec![],
                    rooms: vec![],
                };
                assert!(load(&levels, row, &grid, &table, r).is_err());
                assert!(load(
                    &levels,
                    row,
                    &grid,
                    &table,
                    Request {
                        variant: Some(0),
                        ..r
                    }
                )
                .is_err());
                for n in 1..=local.len() {
                    let (p, detail) = load(
                        &levels,
                        row,
                        &grid,
                        &table,
                        Request {
                            variant: Some(n),
                            ..r
                        },
                    )
                    .unwrap();
                    assert_eq!(p.area.right, local[n - 1].width);
                    assert_eq!(detail["objects_edited"], 0);
                }
            }
        }
        assert!(index.is_empty());
        assert_eq!(counts, [0, 1362, 5]);
    }

    #[test]
    fn installed_placements_reopen_without_changing_neighbor_layers_when_configured() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        let Some(dir) = std::env::var_os("CTW_RECIPE_TEST_DATA") else {
            return;
        };
        let levels = Path::new(&dir).parent().unwrap().join("Levels");
        let catalog = crate::get_structure_catalog();
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().join("saves");
        let path = root.join("slot2/game1.sav");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let roots = [root.clone()];
        let mut worlds = 0;
        let mut rejected = 0;
        let mut no_fit = 0;
        let (mut positions, mut conflicts, mut rejected_groups) = (0, 0, 0);
        let index: BTreeMap<String, Vec<Requirements>> = serde_json::from_str(INDEX).unwrap();
        let mut layers = 0;
        let mut cells = 0;
        let mut changed = 0;
        for input in crate::save_map::paths(&crate::save_roots()) {
            let bytes = stable_file(&input).unwrap();
            if crate::read_u32_at(&bytes, 4) != Some(crate::SAVE_VERSION) {
                continue;
            }
            let (original, env) = decode_environment(&bytes).unwrap();
            let (_, table) = save_objects::decode(&bytes).unwrap();
            let occupied = table
                .objects
                .iter()
                .filter_map(|o| o.anchor())
                .map(|a| a.row * original.width + a.col)
                .collect::<std::collections::BTreeSet<_>>();
            positions += occupied.len();
            fs::write(&path, &bytes).unwrap();
            let meta = path.metadata().unwrap();
            let source = Source {
                profile: root.to_str().unwrap().into(),
                slot: "slot2".into(),
                file: "game1.sav".into(),
                size: meta.len(),
                modified_ms: crate::file_modified_ms(&meta),
                sha256: crate::save_snapshots::digest(&bytes),
            };
            let mut request = Request {
                left: 1,
                top: 1,
                nearest: true,
                scope: Scope::Both,
                variant: None,
            };
            let names = original
                .names
                .values()
                .map(|v| v.to_ascii_lowercase())
                .collect();
            let mut candidates = Vec::new();
            for (name, shapes) in &index {
                if shapes.len() != 1 {
                    continue;
                }
                let shape = &shapes[0];
                for scope in [Scope::Both, Scope::Front, Scope::Inner] {
                    if shape.matches(original.width, original.height, &names, scope) {
                        let score = (
                            scope != Scope::Both,
                            name != "temple1.map",
                            shape.front.is_empty() || shape.inner.is_empty(),
                            shape.width * shape.height,
                        );
                        candidates.push((score, name, scope));
                    }
                }
            }
            candidates.sort_by_key(|c| c.0);
            assert!(
                !candidates.is_empty(),
                "no template with matching materials at {input:?}"
            );
            let mut found = None;
            for (_, name, scope) in candidates {
                let row = listed(&catalog, name).unwrap();
                request.scope = scope;
                match load(&levels, row, &original, &table, request) {
                    Ok(_) => {
                        found = Some(row);
                        break;
                    }
                    Err(err) if err.contains("没有可放置的空位") => {
                        rejected += 1;
                        // Independent check for every rejected pattern: each
                        // possible origin must clash or have no additions.
                        let (tpl, _) = checked_file(&levels, row).unwrap();
                        let [x0, y0, x1, y1] = tpl.grid.bounds.map(|n| n as usize);
                        let ids = tpl
                            .names
                            .iter()
                            .filter_map(|(id, s)| {
                                original
                                    .names
                                    .iter()
                                    .find(|(_, n)| n.eq_ignore_ascii_case(s))
                                    .map(|(&j, _)| (*id, j))
                            })
                            .collect::<BTreeMap<_, _>>();
                        let stride = tpl.grid.width as usize;
                        let pattern = tpl
                            .cells
                            .iter()
                            .map(|&(i, a, b)| {
                                let x = i as usize % stride - x0;
                                let y = i as usize / stride - y0;
                                (
                                    y * original.width + x,
                                    [
                                        a.filter(|_| scope != Scope::Inner).map(|id| ids[&id]),
                                        b.filter(|_| scope != Scope::Front).map(|id| ids[&id]),
                                    ],
                                )
                            })
                            .collect::<Vec<_>>();
                        for y in 0..original.height - (y1 - y0) {
                            for x in 0..original.width - (x1 - x0) {
                                let mut adds = false;
                                let fits = pattern.iter().all(|(off, layers)| {
                                    let pos = y * original.width + x + off;
                                    let (a, b) = original.tiles[pos];
                                    layers.iter().zip([a, b]).all(|(id, current)| {
                                        if let Some(id) = id {
                                            adds |= current == u16::MAX;
                                            (current == u16::MAX && !occupied.contains(&pos))
                                                || current == *id
                                        } else {
                                            true
                                        }
                                    })
                                });
                                assert!(!fits || !adds, "unexpectedly rejected {name} at {x},{y}");
                            }
                        }
                    }
                    Err(err) => panic!("{name} {input:?}: {err}"),
                }
            }
            let Some(row) = found else {
                assert_eq!(source.read(&roots).unwrap(), bytes);
                no_fit += 1;
                continue;
            };
            let first = preview(
                &roots,
                &levels,
                &source,
                Vec::new(),
                Groups::default(),
                None,
                Vec::new(),
                row,
                request,
            )
            .unwrap();
            let p = &first["project"];
            let origins: Vec<PlacementSource> =
                serde_json::from_value(p["placement_sources"].clone()).unwrap();
            assert_eq!(origins.len(), 1);
            assert_eq!(
                origins[0].left,
                first["placement"]["area"]["left"].as_u64().unwrap() as usize
            );
            assert_eq!(
                origins[0].top,
                first["placement"]["area"]["top"].as_u64().unwrap() as usize
            );
            assert_eq!(
                first["verified_placements"][0]["source"],
                p["placement_sources"][0]
            );
            assert_eq!(first["verified_placements"][0]["name"], row["name"]);
            assert_eq!(
                first["verified_placements"][0]["area"],
                first["placement"]["area"]
            );
            let steps: Vec<Stroke> = serde_json::from_value(p["steps"].clone()).unwrap();
            let groups = Groups {
                clear_segments: 0,
                fills: serde_json::from_value(p["fill_groups"].clone()).unwrap(),
            };
            assert_eq!(
                (groups.fills.len(), groups.fills[0].count),
                (1, steps.len())
            );
            assert_eq!(first["placement"]["objects_edited"], 0);
            assert_eq!(first["placement"]["fixed_cells"], occupied.len());
            conflicts += first["placement"]["object_conflicts"].as_u64().unwrap();
            let mut projected = original.clone();
            for (i, a, b) in
                serde_json::from_value::<Vec<(usize, u16, u16)>>(first["changes"]["cells"].clone())
                    .unwrap()
            {
                assert!(
                    !occupied.contains(&i),
                    "template covered fixed object at {i}"
                );
                let (f, g) = original.tiles[i];
                assert!(f == 65535 || f == a);
                assert!(g == 65535 || g == b);
                projected.tiles[i] = (a, b);
            }
            let recovered = recover_project(&bytes, &source.file, &source.sha256, p).unwrap();
            let (actual, overlay) = decode_copy_environment(&bytes, &recovered).unwrap();
            assert_eq!(actual, projected);
            assert_eq!(
                save_objects::decode_derived(&bytes, &recovered).unwrap(),
                table
            );
            if let Some(&pos) = occupied.iter().next() {
                use grid_edit::{Filter, Layer};
                let left = pos % original.width;
                let top = pos / original.width;
                let clear = Stroke {
                    layer: Layer::Front,
                    left,
                    top,
                    right: left,
                    bottom: top,
                    filter: Filter::Any,
                    target: u16::MAX,
                };
                let add = Stroke {
                    filter: Filter::Only(u16::MAX),
                    target: *original.names.keys().next().unwrap(),
                    ..clear
                };
                let fake = [clear, add, clear];
                let grouped = Groups {
                    clear_segments: 0,
                    fills: vec![FillGroup { start: 1, count: 1 }],
                };
                let ungrouped = Review::run(&roots, &source, &fake, &Groups::default()).unwrap();
                let mut doc = ungrouped.document;
                doc["fill_groups"] = json!(grouped.fills);
                // The last stroke hides the addition in the output. The replay
                // must still reject that group's intermediate object conflict.
                assert!(recover_project(&bytes, &source.file, &source.sha256, &doc)
                    .unwrap_err()
                    .contains("固定对象"));
                let dest = scratch.path().join("invalid");
                assert!(publish(
                    &roots,
                    &dest,
                    &source,
                    &fake,
                    &ungrouped.revision,
                    true,
                    &grouped
                )
                .unwrap_err()
                .contains("固定对象"));
                assert!(!dest.exists());
                rejected_groups += 1;
            }
            assert_eq!(overlay, env);
            assert_eq!(bytes.len(), recovered.len());
            let n = p["front"].as_u64().unwrap() + p["inner"].as_u64().unwrap();
            let diff = bytes.iter().zip(&recovered).filter(|(a, b)| a != b).count() as u64;
            assert!((n..=2 * n).contains(&diff));
            assert_eq!(
                ctw_structure::quest_log::parse(&bytes).unwrap(),
                ctw_structure::quest_log::parse(&recovered).unwrap()
            );
            if worlds == 0 {
                let pos = &first["placement"]["area"];
                let exact = Request {
                    nearest: false,
                    left: pos["left"].as_u64().unwrap() as usize,
                    top: pos["top"].as_u64().unwrap() as usize,
                    ..request
                };
                assert!(preview(
                    &roots,
                    &levels,
                    &source,
                    steps.clone(),
                    groups.clone(),
                    None,
                    origins.clone(),
                    row,
                    exact
                )
                .unwrap_err()
                .contains("全部相同"));
                let second = preview(
                    &roots,
                    &levels,
                    &source,
                    steps.clone(),
                    groups.clone(),
                    None,
                    origins.clone(),
                    row,
                    Request {
                        left: original.width / 2,
                        ..request
                    },
                )
                .unwrap();
                let q = &second["project"];
                assert_eq!(q["placement_sources"][0], p["placement_sources"][0]);
                assert_eq!(second["verified_placements"].as_array().unwrap().len(), 2);
                assert_eq!(q["fill_groups"][1]["start"], steps.len());
                assert!(recover_project(&bytes, &source.file, &source.sha256, q).is_ok());
                let recover =
                    |doc: &Value| recover_project(&bytes, &source.file, &source.sha256, doc);
                // Legacy spans remain anonymous and can be mixed with new placements.
                let mut legacy = p.clone();
                legacy.as_object_mut().unwrap().remove("placement_sources");
                assert_eq!(recover(&legacy).unwrap(), recovered);
                let mut mixed = q.clone();
                mixed["placement_sources"].as_array_mut().unwrap().remove(0);
                assert_eq!(recover(&mixed).unwrap(), recover(q).unwrap());
                let mut reversed = q.clone();
                reversed["placement_sources"]
                    .as_array_mut()
                    .unwrap()
                    .reverse();
                assert!(recover(&reversed).is_err());
                for (field, value) in [
                    ("file", json!("../temple1.map")),
                    ("start", json!(1)),
                    ("template_sha256", json!("0".repeat(64))),
                    ("left", json!(exact.left + 1)),
                    ("top", json!(exact.top + 1)),
                    ("variant", json!(1)),
                    ("name", json!("未核实的房间")),
                ] {
                    let mut altered = p.clone();
                    altered["placement_sources"][0][field] = value;
                    assert!(recover(&altered).is_err(), "accepted {field}");
                }
                if steps.len() > 1 {
                    let mut altered = p.clone();
                    altered["steps"].as_array_mut().unwrap().swap(0, 1);
                    assert!(recover(&altered).unwrap_err().contains("放置区段"));
                }
                // Clearing additions then replaying them at the same location
                // is valid only when the intervening strokes are respected.
                let mut repeated_steps = steps.clone();
                repeated_steps.extend(steps.iter().map(|s| Stroke {
                    target: u16::MAX,
                    filter: grid_edit::Filter::Only(s.target),
                    ..*s
                }));
                if steps.len() <= 126 {
                    let repeated = preview(
                        &roots,
                        &levels,
                        &source,
                        repeated_steps,
                        groups.clone(),
                        None,
                        origins.clone(),
                        row,
                        exact,
                    )
                    .unwrap();
                    assert_eq!(
                        repeated["verified_placements"][1]["area"],
                        first["placement"]["area"]
                    );
                    assert_eq!(recover(&repeated["project"]).unwrap(), recovered);
                }
                let mut altered = q.clone();
                altered["fill_groups"][1]["start"] = json!(0);
                assert!(recover_project(&bytes, &source.file, &source.sha256, &altered).is_err());
                let mut invalid = p.clone();
                invalid["fill_groups"][0]["count"] = json!(0);
                assert!(recover_project(&bytes, &source.file, &source.sha256, &invalid).is_err());
                let target = scratch.path().join("out");
                assert!(publish(
                    &roots,
                    &target,
                    &source,
                    &steps,
                    first["revision"].as_str().unwrap(),
                    true,
                    &Groups::default()
                )
                .is_err());
                assert!(publish(
                    &roots,
                    &target,
                    &source,
                    &steps,
                    first["revision"].as_str().unwrap(),
                    true,
                    &groups
                )
                .is_err());
                let saved = super::super::publish_with_sources(
                    &roots,
                    &target,
                    &source,
                    &steps,
                    first["revision"].as_str().unwrap(),
                    super::super::Export::Copy,
                    &groups,
                    None,
                    &origins,
                )
                .unwrap();
                assert_eq!(
                    fs::read(saved["save_path"].as_str().unwrap()).unwrap(),
                    recovered
                );
                assert_eq!(
                    serde_json::from_slice::<Value>(
                        &fs::read(saved["project_path"].as_str().unwrap()).unwrap()
                    )
                    .unwrap(),
                    *p
                );
                assert!(preview(
                    &roots,
                    &levels,
                    &source,
                    Vec::new(),
                    groups,
                    None,
                    Vec::new(),
                    row,
                    exact
                )
                .is_err());
            }
            assert_eq!(source.read(&roots).unwrap(), bytes);
            worlds += 1;
            layers += n;
            cells += original.tiles.len();
            changed += p["cells"].as_u64().unwrap();
        }
        eprintln!("placed copies: {worlds} worlds, {cells} verified cells, {changed} changed, {layers} added layers, {rejected} unavailable positions verified, {no_fit} worlds with no fit");
        eprintln!("placement guard: {positions} fixed positions, {conflicts} occupied origins skipped, {rejected_groups} hidden conflicts rejected at both import and export");
        assert!(worlds > 0);
        assert!(rejected_groups > 0);
    }
}
