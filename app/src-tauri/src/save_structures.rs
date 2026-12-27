//! Disk-only room review for one explicit file. Every registration is kept
//! separate, including overlapping rooms and rooms with no identified anchor.
pub(crate) mod area;
pub(crate) mod gate;
pub(crate) mod generation;
pub(crate) mod history;
pub(crate) mod intersection;
pub(crate) mod layers;
pub(crate) mod plan;
use crate::{
    room_templates,
    save_map::{checked_bytes, grid_file},
    save_snapshots::{digest, plain},
    world_objects,
};
use ctw_structure::{
    object_plan::Area,
    save_map::SaveMap,
    save_objects::{self, Object, Observation},
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, String>;

pub(crate) fn title(id: &str) -> String {
    title_with(&crate::item_display_names(&crate::read_config()), id)
}

fn title_with(names: &std::collections::HashMap<String, String>, id: &str) -> String {
    match id {
        "dwarf_ghost" => "矮人幽灵".into(),
        "goblin_airship" => "地精飞艇".into(),
        "alien_spaceshuttle" => "外星飞船".into(),
        _ if world_objects::cave_anchor(id) => world_objects::display_name(id),
        "imp_pet_house" => "小恶魔宠物屋".into(),
        _ => names
            .get(&id.to_ascii_lowercase())
            .cloned()
            .unwrap_or_else(|| world_objects::display_name(id)),
    }
}
fn in_area(o: &Object, a: Area) -> bool {
    o.on_map
        && !o.moving()
        && (a.left..=a.right).contains(&(o.col as usize))
        && (a.top..=a.bottom).contains(&(o.row as usize))
}
#[cfg(test)]
fn object_value(o: &Object) -> Value {
    object_value_with(o, &crate::item_display_names(&crate::read_config()))
}

fn object_value_with(o: &Object, names: &std::collections::HashMap<String, String>) -> Value {
    json!({"id":o.id,"name":title_with(names, &o.id),"col":o.col,"row":o.row,"serial":o.serial,"on_map":o.on_map,"moving":o.moving()})
}

// Only a new match calculated from the selected bytes may supply the private
// expected layers. The UI gets a digest, never the ability to supply a mask.
pub(crate) fn report(
    map: &SaveMap,
    table: &Observation,
    levels: Option<&Path>,
    requested: Option<&str>,
) -> Result<(Value, Option<Value>)> {
    report_with(map, table, levels, requested, |_, _, _| Ok(()))
}

// The full template and its exact record indices stay in Rust. Both disk
// viewers use the same classifier, including candidate rejection rules.
fn report_with(
    map: &SaveMap,
    table: &Observation,
    levels: Option<&Path>,
    requested: Option<&str>,
    mut matched_room: impl FnMut(usize, &Value, &BTreeSet<usize>) -> Result<()>,
) -> Result<(Value, Option<Value>)> {
    let mut selected = None;
    if table.rooms.len() > 512 || table.objects.len().saturating_mul(table.rooms.len()) > 2_000_000
    {
        return Err("房间或对象记录过多，无法逐一核对".into());
    }
    let mut counts = BTreeMap::new();
    let mut cells = BTreeMap::new();
    let names = crate::item_display_names(&crate::read_config());
    for o in &table.objects {
        *counts.entry((&o.id, o.col, o.row)).or_insert(0usize) += 1;
        *cells.entry((o.col, o.row)).or_insert(0usize) += 1;
    }
    let mut objects = table
        .objects
        .iter()
        .map(|o| {
            let mut v = object_value_with(o, &names);
            v["same"] = json!(counts[&(&o.id, o.col, o.row)]);
            v["at_cell"] = json!(cells[&(o.col, o.row)]);
            v["rooms"] = json!([]);
            v["matched"] = json!([]);
            v
        })
        .collect::<Vec<_>>();
    let mut records = Vec::new();
    let mut regions = Vec::new();
    let mut members = Vec::new();
    let mut budget = 0usize;
    let mut links = 0;
    for (i, room) in table.rooms.iter().enumerate() {
        let a = room.area;
        let (w, h) = (a.right - a.left + 1, a.bottom - a.top + 1);
        budget += w * h;
        if budget > 1_000_000 {
            return Err("房间登记累计范围异常".into());
        }
        let area = json!({"col":a.left,"row":a.top,"width":w,"height":h});
        records.push(json!({"record_index":i,"native_type":room.kind,"candidate_bounds":area}));
        let mut linked = Vec::new();
        let mut indices = Vec::new();
        for (index, o) in table
            .objects
            .iter()
            .enumerate()
            .filter(|(_, o)| in_area(o, a))
        {
            links += 1;
            if links > 50000 {
                return Err("同一区域的关联对象过多".into());
            }
            objects[index]["rooms"]
                .as_array_mut()
                .unwrap()
                .push(json!(i));
            linked.push(json!({"id":o.id,"col":o.col,"row":o.row,"name":title_with(&names, &o.id)}));
            indices.push(index);
        }
        members.push(indices);
        regions.push(json!({"registry_members":[{"index":i}],"linked_objects":linked}));
    }
    let note = if let Some(levels) = levels.filter(|p| p.is_dir()) {
        let catalog = crate::get_structure_catalog();
        let resources = map
            .names
            .iter()
            .map(|(&id, n)| (id, n.as_str()))
            .collect::<Vec<_>>();
        room_templates::refine(
            &mut regions,
            &records,
            &map.tiles,
            map.width,
            levels,
            &resources,
            catalog["rows"].as_array().ok_or("内嵌结构目录缺失")?,
        )
        .err()
    } else {
        Some("没有可读取的 Levels 目录，仅显示登记与对象坐标".into())
    };
    let mut rooms = Vec::new();
    let (mut matched, mut near, mut layer_count) = (0, 0, 0);
    for (i, row) in regions.into_iter().enumerate() {
        let bounds = &records[i]["candidate_bounds"];
        let mut entry = json!({"index":i,"kind":table.rooms[i].kind,"bounds":bounds,
            "members":members[i],"anchors":[],"candidates":[],"state":"registered"});
        if let Some(t) = row["template_match"].as_object() {
            if row["template_match"]["record_index"] != i
                || row["template_match"]["bounds"] != *bounds
            {
                return Err("匹配图层与登记位置不符".into());
            }
            let mut used = BTreeSet::new();
            for target in row["template_match"]["objects"]
                .as_array()
                .ok_or("模板对象缺失")?
            {
                let mut indices = members[i].iter().copied().filter(|&j| {
                    let o = &objects[j];
                    o["id"] == target["id"]
                        && o["col"] == target["col"]
                        && o["row"] == target["row"]
                });
                let one = indices.next().ok_or("存档缺少匹配锚点")?;
                if indices.next().is_some() || !used.insert(one) {
                    return Err("存档模板锚点不唯一".into());
                }
            }
            if used.is_empty() {
                return Err("没有可复查的匹配锚点".into());
            }
            matched_room(i, &row, &used)?;
            for &j in &used {
                objects[j]["matched"].as_array_mut().unwrap().push(json!(i));
            }
            let key = digest(
                &serde_json::to_vec(&(
                    &records[i],
                    t,
                    used.iter().map(|&j| &table.objects[j]).collect::<Vec<_>>(),
                ))
                .map_err(|e| e.to_string())?,
            );
            if requested == Some(key.as_str()) {
                if selected.is_some() {
                    return Err("房间登记与模板不唯一".into());
                }
                selected = Some(json!({"template_match":t}));
            }
            entry["template_key"] = json!(key);
            let mut info = t.clone();
            info.remove("expected");
            info.remove("columns");
            info.remove("objects");
            entry["anchors"] = json!(used);
            entry["template"] = Value::Object(info);
            entry["state"] = json!("matched");
            entry["title"] = row["name"].clone();
            let layers = |key: &str| row["template_match"][key].as_u64().unwrap_or(0);
            layer_count += layers("front_only") + layers("inner_only") + 2 * layers("both");
            matched += 1;
        } else if row["layer_candidates"].is_array() || row["object_candidate"].is_object() {
            if let Some(list) = row["layer_candidates"].as_array() {
                entry["candidates"] = json!(list);
            }
            if row["object_candidate"].is_object() {
                entry["possible"] = row["object_candidate"]["file"].clone();
            }
            entry["state"] = json!("candidate");
            near += 1;
        }
        rooms.push(entry);
    }
    Ok((
        json!({"rooms":rooms,"objects":objects,"warning":note,"matches":matched,"near":near,
       "layers":layer_count,"outside":table.objects.iter().filter(|o|!o.on_map).count(),
       "moving":table.objects.iter().filter(|o|o.moving()).count(),
       "duplicate_groups":counts.values().filter(|&&n|n>1).count(),
       "shared_cells":cells.values().filter(|&&n|n>1).count()}),
        selected,
    ))
}

// Compare counts by anchor, then show serial sets within that anchor.
// Equal numbers cannot establish that an instance survived a world reload.
pub(super) fn changes(before: &Observation, after: &Observation) -> Value {
    let names = crate::item_display_names(&crate::read_config());
    let markers = |t: &Observation| {
        t.objects
            .iter()
            .map(|o| (o.serial, o.marker))
            .collect::<BTreeMap<_, _>>()
    };
    let (earlier, later) = (markers(before), markers(after));
    let mut marker_changes = 0usize;
    let mut keys = BTreeMap::new();
    for (side, t) in [before, after].into_iter().enumerate() {
        for o in &t.objects {
            let group = keys
                .entry((&o.id, o.col, o.row))
                .or_insert_with(|| (o, [Vec::new(), Vec::new()]));
            group.1[side].push(o.serial);
        }
    }
    let mut rows = Vec::new();
    let (mut added, mut removed, mut renumbered) = (0, 0, 0);
    for (_, (o, [mut prev, mut current])) in keys {
        prev.sort_unstable();
        current.sort_unstable();
        // Show same-serial changes even when two files have identical anchor counts.
        let changed = prev
            .iter()
            .copied()
            .filter(|n| current.binary_search(n).is_ok() && earlier[n] != later[n])
            .collect::<Vec<_>>();
        if prev == current && changed.is_empty() {
            continue;
        }
        marker_changes += changed.len();
        added += current.len().saturating_sub(prev.len());
        removed += prev.len().saturating_sub(current.len());
        renumbered += usize::from(current.len() == prev.len() && current != prev);
        let mut row = object_value_with(o, &names);
        row.as_object_mut().unwrap().remove("serial");
        row["before"] = json!(prev);
        row["after"] = json!(current);
        row["changed_markers"] = json!(changed);
        rows.push(row);
    }
    json!({"ok":true,"rows":rows,"added":added,"removed":removed,"renumbered":renumbered,"marker_changes":marker_changes,
        "before_count":before.objects.len(),"after_count":after.objects.len(),
        "rooms_changed":before.rooms!=after.rooms,"before_rooms":before.rooms.len(),"after_rooms":after.rooms.len()})
}

/// Compare two already selected files. A snapshot may predate a game
/// update. Require supported tables in both files and matching world numbers
/// and dimensions, but don't infer a common world from that alone.
pub(super) fn compare_files(before: &[u8], after: &[u8], allow_derived: bool) -> Result<Value> {
    let (first, old) = save_objects::decode(before).map_err(|e| format!("原文件 · {e}"))?;
    if before.get(4..8) != after.get(4..8) {
        return Err("两个文件的世界编号不同".into());
    }
    let new = match save_objects::decode(after) {
        Ok((grid, table)) => {
            if (first.width, first.height) != (grid.width, grid.height) {
                return Err("两次对象记录的地图尺寸不同".into());
            }
            table
        }
        Err(e) if allow_derived => {
            save_objects::decode_derived(before, after).map_err(|_| format!("对照文件 · {e}"))?
        }
        Err(e) => return Err(format!("对照文件 · {e}")),
    };
    Ok(changes(&old, &new))
}

pub(crate) fn backup_path(path: &Path) -> Result<PathBuf> {
    let mut name = path.as_os_str().to_owned();
    name.push(".bak");
    let path = PathBuf::from(name);
    if !path.try_exists().map_err(|e| e.to_string())? {
        return Err("同目录没有对应的 .bak".into());
    }
    plain(&path, false)?;
    Ok(path)
}

// A disturbed template supplies individual diagnostic coordinates only.
// Compare by material name even when the two dictionaries number them differently.
fn candidate_cells(details: &Value, old: &SaveMap, now: &SaveMap) -> Result<Value> {
    let mut samples = BTreeMap::new();
    let bad = "候选差异与所选地图不一致";
    if (old.width, old.height) != (now.width, now.height) {
        return Err(bad.into());
    }
    for room in details["rooms"].as_array().ok_or(bad)? {
        for candidate in room["candidates"].as_array().ok_or(bad)? {
            for diff in candidate["differences"].as_array().ok_or(bad)? {
                let read = |name: &str| diff[name].as_u64().and_then(|n| usize::try_from(n).ok());
                let col = read("col").filter(|x| *x < now.width).ok_or(bad)?;
                let row = read("row").filter(|y| *y < now.height).ok_or(bad)?;
                let pos = row * now.width + col;
                let id = |grid: &SaveMap| -> Result<u16> {
                    let tile = grid.tiles.get(pos).ok_or(bad)?;
                    match diff["layer"].as_str() {
                        Some("front") => Ok(tile.0),
                        Some("inner") => Ok(tile.1),
                        _ => Err(bad.into()),
                    }
                };
                let actual = id(now)?;
                let prior = id(old)?;
                let entry = |grid: &SaveMap, n: u16| -> Result<Value> {
                    if n == u16::MAX {
                        return Ok(Value::Null);
                    }
                    Ok(json!(grid.names.get(&n).ok_or(bad)?))
                };
                if diff["actual_id"] != json!((actual != u16::MAX).then_some(actual))
                    || diff["actual"] != entry(now, actual)?
                {
                    return Err(bad.into());
                }
                let side = usize::from(diff["layer"] == "inner");
                samples.insert(pos * 2 + side, entry(old, prior)?);
            }
        }
    }
    Ok(json!(samples))
}

fn compare_backup(
    path: &Path,
    bytes: &[u8],
    map: &SaveMap,
    table: &Observation,
    details: &Value,
) -> Result<Value> {
    let path = backup_path(path)?;
    let meta = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
    let modified_ms = crate::file_modified_ms(&meta);
    let read = || checked_bytes(&path, meta.len(), modified_ms);
    let raw = read()?;
    let (grid, old) = save_objects::decode(&raw)?;
    if raw[..8] != bytes[..8] || (grid.width, grid.height) != (map.width, map.height) {
        return Err("备份版本、世界编号或地图尺寸不一致".into());
    }
    let mut result = changes(&old, table);
    result["candidate_layers"] = candidate_cells(details, &grid, map)?;
    result["sha256"] = json!(digest(&raw));
    result["size"] = json!(meta.len());
    result["modified_ms"] = json!(modified_ms);
    result["outside"] = json!(old.objects.iter().filter(|o| !o.on_map).count());
    if read()? != raw {
        return Err("复核期间备份发生变化".into());
    }
    Ok(result)
}

fn inspect(
    path: &Path,
    size: u64,
    modified_ms: u64,
    sha256: &str,
    levels: Option<&Path>,
) -> Result<Value> {
    let read = || checked_bytes(path, size, modified_ms);
    let bytes = read()?;
    if digest(&bytes) != sha256 {
        return Err("存档内容与当前地图不符，请重新读取地图".into());
    }
    let (map, table) = save_objects::decode(&bytes)?;
    let (details, _) = report(&map, &table, levels, None)?;
    let backup = compare_backup(path, &bytes, &map, &table, &details)
        .unwrap_or_else(|error| json!({"ok":false,"error":error}));
    if read()? != bytes {
        return Err("结构核对期间存档发生变化，请重新读取地图".into());
    }
    Ok(
        json!({"ok":true,"read_only":true,"live":false,"can_delete":false,"same_world_confirmed":false,
        "sha256":sha256,"width":map.width,"height":map.height,"report":details,"backup":backup}),
    )
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn get_save_structure_review(
    profile: String,
    slot: String,
    file: String,
    size: u64,
    modified_ms: u64,
    sha256: String,
) -> Value {
    (|| -> Result<Value> {
        let path = grid_file(&crate::save_roots(), &profile, &slot, &file)?;
        let levels = crate::local_data::file_root().map(|root| root.join("Levels"));
        let mut result = inspect(&path, size, modified_ms, &sha256, levels.as_deref())?;
        result["profile"] = json!(profile);
        result["slot"] = json!(slot);
        result["file"] = json!(file);
        result["size"] = json!(size);
        result["modified_ms"] = json!(modified_ms);
        Ok(result)
    })()
    .unwrap_or_else(|error| json!({"ok":false,"read_only":true,"live":false,"error":error}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save_map::stable_file;
    mod candidate_drawing;
    fn obj(serial: u32, col: i32) -> Object {
        Object {
            id: "portal".into(),
            marker: serial.into(),
            col,
            row: 1,
            on_map: true,
            serial,
        }
    }
    fn obs(objects: Vec<Object>) -> Observation {
        Observation {
            objects,
            rooms: Vec::new(),
        }
    }
    #[test]
    fn tracks_counts_same_cell_and_changed_serials_without_matching_instances() {
        let old = obs(vec![obj(1, 2), obj(2, 2), obj(3, 7), obj(4, 4)]);
        let now = obs(vec![obj(2, 2), obj(1, 2), obj(3, 5), obj(6, 4), obj(7, 5)]);
        let view = changes(&old, &now);
        assert_eq!(view["rows"].as_array().unwrap().len(), 3);
        assert_eq!(view["added"], 2);
        assert_eq!(view["removed"], 1);
        assert_eq!(view["renumbered"], 1);
        assert_eq!(view["rows"][0]["before"], json!([4]));
        assert_eq!(view["rows"][0]["after"], json!([6]));
        assert_eq!(view["rows"][1]["after"], json!([3, 7]));
        assert!(changes(&old, &old)["rows"].as_array().unwrap().is_empty());
    }

    #[test]
    fn same_cell_and_code_can_hide_a_different_marker() {
        let before = obs(vec![obj(1, 1), obj(2, 1), obj(3, 2)]);
        let mut now = before.clone();
        now.objects[1].marker = 333;
        let diff = changes(&before, &now);
        assert_eq!(diff["renumbered"], 0);
        assert_eq!(diff["marker_changes"], 1);
        assert_eq!(diff["rows"][0]["changed_markers"], json!([2]));
        assert_eq!(diff["rows"][0]["before"], diff["rows"][0]["after"]);
        now.objects[0].serial = 22;
        assert_eq!(changes(&before, &now)["renumbered"], 1);
        now.objects[1].col = 2;
        assert_eq!(changes(&before, &now)["marker_changes"], 0);
    }

    #[test]
    fn candidate_differences_are_per_layer_and_use_the_backup_dictionary() {
        let map = SaveMap {
            width: 2,
            height: 1,
            names: [(1, "wood".into()), (2, "soil".into())].into(),
            tiles: vec![(1, 2), (u16::MAX, 1)],
        };
        let prior = SaveMap {
            width: 2,
            height: 1,
            names: [(1, "soil".into()), (2, "wood".into())].into(),
            tiles: vec![(1, u16::MAX), (2, 1)],
        };
        let a = json!({"col":0,"row":0,"layer":"front","actual_id":1,"actual":"wood"});
        let b = json!({"col":0,"row":0,"layer":"inner","actual_id":2,"actual":"soil"});
        let c = json!({"col":1,"row":0,"layer":"front","actual_id":null,"actual":null});
        let source =
            json!({"rooms":[{"candidates":[{"differences":[a,b,c]},{"differences":[a]}]}]});
        let result = candidate_cells(&source, &prior, &map).unwrap();
        assert_eq!(result, json!({"0":"soil","1":null,"2":"wood"}));
        for (key, value) in [
            ("layer", json!("water")),
            ("col", json!(2)),
            ("row", json!(-1)),
            ("actual", json!("soil")),
            ("actual_id", json!(2)),
        ] {
            let mut stale = source.clone();
            stale["rooms"][0]["candidates"][0]["differences"][0][key] = value;
            assert!(candidate_cells(&stale, &prior, &map).is_err());
        }
        let mut other = prior;
        other.width = 1;
        assert!(candidate_cells(&source, &other, &map).is_err());
    }

    #[test]
    fn configured_room_replay() {
        if std::env::var_os("CTW_SAVE_STRUCTURE_FIXTURES").is_none() {
            return;
        }
        let _fixtures = crate::test_saves::isolated();
        let catalog = crate::get_save_manager_catalog();
        let mut best = None;
        let mut score = None;
        for slot in catalog["slots"].as_array().unwrap() {
            let profile = slot["profile"].as_str().unwrap().to_owned();
            let name = slot["slot"].as_str().unwrap().to_owned();
            for f in slot["files"].as_array().unwrap() {
                let file = f["name"].as_str().unwrap().to_owned();
                if !file.to_ascii_lowercase().ends_with(".sav") || !crate::is_save_file(&file) {
                    continue;
                }
                let size = f["size"].as_u64().unwrap();
                let stamp = f["modified_ms"].as_u64().unwrap();
                let bytes = stable_file(&Path::new(&profile).join(&name).join(&file)).unwrap();
                let value = get_save_structure_review(
                    profile.clone(),
                    name.clone(),
                    file.clone(),
                    size,
                    stamp,
                    digest(&bytes),
                );
                assert_eq!(value["ok"], true, "{}", value["error"]);
                let p = &value["report"];
                let portal = p["rooms"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|r| r["template"]["file"] == "portal.map");
                let points = (
                    p["outside"] == 0 && portal,
                    p["outside"] == 0 && p["matches"].as_u64().unwrap() > 0,
                    p["near"].as_u64().unwrap() > 0,
                    stamp,
                );
                if score.is_none_or(|n| points > n) {
                    score = Some(points);
                    let map = crate::save_map::get_offline_save_map(
                        profile.clone(),
                        name.clone(),
                        file,
                        size,
                        stamp,
                    );
                    assert_eq!(map["sha256"], value["sha256"]);
                    best = Some((value, map, bytes));
                }
            }
        }
        let (structure, map, bytes) = best.unwrap();
        let rooms = structure["report"]["rooms"].as_array().unwrap();
        let target = rooms
            .iter()
            .find(|r| r["template"]["file"] == "portal.map")
            .or_else(|| rooms.iter().find(|r| r["state"] == "matched"))
            .unwrap();
        let levels = crate::local_data::file_root().unwrap().join("Levels");
        let pair = generation::tests::fixture(&structure, &bytes, target, &levels);
        let available = |r: &&Value| {
            r["state"] == "matched"
                && r["anchors"].as_array().unwrap().iter().any(|id| {
                    let o = &structure["report"]["objects"][id.as_u64().unwrap() as usize];
                    o["rooms"].as_array().unwrap().len() == 1 && o["at_cell"] == 1
                })
        };
        let unshared = rooms
            .iter()
            .find(available)
            .expect("需要至少一个不与其他登记重叠的固定锚点");
        let added_pair =
            generation::tests::added_fixture(&structure, &bytes, unshared, &levels, false);
        let overlap = rooms.iter().find(|r| {
            r["state"] == "matched"
                && r["anchors"].as_array().unwrap().iter().any(|id| {
                    let o = &structure["report"]["objects"][id.as_u64().unwrap() as usize];
                    o["rooms"].as_array().unwrap().len() > 1 && o["at_cell"] == 1
                })
        });
        let overlap_pair = overlap
            .map(|room| generation::tests::added_fixture(&structure, &bytes, room, &levels, true));
        let source = || {
            serde_json::from_value(
                json!({"profile":map["profile"],"slot":map["slot"],"file":map["file"],
            "size":map["size"],"modified_ms":map["modified_ms"],"sha256":map["sha256"]}),
            )
            .unwrap()
        };
        let backup = &structure["backup"];
        let history = (backup["ok"] == true).then(|| {
            let reference = serde_json::from_value(json!({
                "size": backup["size"], "modified_ms": backup["modified_ms"],
                "sha256": backup["sha256"],
            }))
            .unwrap();
            history::adjacent::review_save_room_changes(source(), reference)
        });
        let split = generation::rehearse_save_objects(
            source(),
            generation::Selection::Matched {
                template_key: target["template_key"].as_str().unwrap().to_owned(),
            },
        )
        .unwrap();
        let j = target["anchors"][0].as_u64().unwrap() as usize;
        let serial = structure["report"]["objects"][j]["serial"]
            .as_u64()
            .unwrap() as u32;
        let single = generation::rehearse_save_objects(
            source(),
            generation::Selection::Picked {
                serials: vec![serial],
            },
        )
        .unwrap();
        let (grid, table) = save_objects::decode(&bytes).unwrap();
        let (left, top) = (0..grid.tiles.len())
            .map(|i| (i % grid.width, i / grid.width))
            .find(|&(x, y)| {
                table
                    .objects
                    .iter()
                    .all(|o| o.col != x as i32 || o.row != y as i32)
            })
            .unwrap();
        let copy = generation::rehearse_save_objects(
            source(),
            generation::Selection::Copy {
                serials: vec![serial],
                left,
                top,
            },
        )
        .unwrap();
        let plan = plan::tests::fixture(
            &bytes,
            map["modified_ms"].as_u64().unwrap(),
            generation::Selection::Copy {
                serials: vec![serial],
                left,
                top,
            },
        );
        let take = plan::tests::fixture(
            &bytes,
            map["modified_ms"].as_u64().unwrap(),
            generation::Selection::Picked {
                serials: vec![serial],
            },
        );
        let layer_copy = layers::preview_room_layer_copy(
            source(),
            target["template_key"].as_str().unwrap().into(),
            ctw_structure::grid_edit::generation::Scope::Both,
        );
        assert_eq!(layer_copy["ok"], true, "{}", layer_copy["error"]);
        let paired = structure["report"]["rooms"].as_array().unwrap().iter()
            .filter(|r|r["state"]=="matched").find_map(|room| {
                let key=room["template_key"].as_str()?.to_string();
                let split=generation::rehearse_save_objects(source(),generation::Selection::Matched{template_key:key.clone()}).ok()?;
                let blocked=split["room_protection"].as_object()?;
                for i in room["anchors"].as_array()? {
                    let serial=structure["report"]["objects"][i.as_u64()? as usize]["serial"].as_u64()? as u32;
                    if blocked.contains_key(&serial.to_string()) {continue;}
                    let preview=crate::save_project::room::preview_picked_room(source(),key.clone(),ctw_structure::grid_edit::generation::Scope::Both,vec![serial],None);
                    if preview["ok"]==true {
                        return Some(json!({"room":room["index"],"serial":serial,"split":split,"preview":preview}));
                    }
                }
                None
            });
        let intersection_plan =
            split["intersection"]["evidence"]["revision"]
                .as_str()
                .map(|revision| {
                    let blocked = split["intersection"]["blocked"].as_object().unwrap();
                    let serials = target["anchors"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|id| table.objects[id.as_u64().unwrap() as usize].serial)
                        .filter(|serial| !blocked.contains_key(&serial.to_string()))
                        .collect::<Vec<_>>();
                    let preview = crate::save_project::room::preview_picked_room(
                        source(),
                        target["template_key"].as_str().unwrap().into(),
                        ctw_structure::grid_edit::generation::Scope::Both,
                        serials.clone(),
                        Some(revision.into()),
                    );
                    json!({"serials":serials,"preview":preview})
                });
        let added_draft = generation::added::tests::replay(&source(), &bytes, &levels);
        let area = Area {
            left: 0,
            top: 0,
            right: grid.width - 1,
            bottom: grid.height - 1,
        };
        let visible = table
            .objects
            .iter()
            .filter(|o| o.on_map)
            .map(|o| o.serial)
            .collect::<Vec<_>>();
        let area_review = (!visible.is_empty() && visible.len() <= 512)
            .then(|| area::review_saved_object_area(source(), area, visible).unwrap());
        println!(
            "CTW_DISK_ROOMS={}",
            json!({"catalog":catalog,"structure":structure,"map":map,"history":history,"pair":pair,"added_pair":added_pair,"overlap_pair":overlap_pair,"split":split,"single":single,"copy":copy,"copy_plan":plan,"take_plan":take,"layer_copy":layer_copy,"paired":paired,"intersection_plan":intersection_plan,"added_draft":added_draft,"area_review":area_review})
        );
    }

    #[test]
    fn selected_world_objects_rooms_and_backup_when_configured() {
        let Some(root) = std::env::var_os("CTW_STEAM_READ_BASELINE") else {
            return;
        };
        let _fixtures = crate::test_saves::isolated();
        let levels = PathBuf::from(root).join("Levels");
        assert!(levels.is_dir());
        let mut count = [0u64; 12];
        let mut candidates = [0usize; 4];
        let mut diagrams = [0usize; 7];
        let mut grottos = [0usize; 4];
        let mut caves = [0usize; 7];
        let mut fixtures = 0;
        for path in crate::save_map::paths(&crate::save_roots()) {
            let raw = stable_file(&path).unwrap();
            let meta = fs::metadata(&path).unwrap();
            let result = inspect(
                &path,
                meta.len(),
                crate::file_modified_ms(&meta),
                &digest(&raw),
                Some(&levels),
            )
            .unwrap();
            assert_eq!(result["can_delete"], false);
            assert_eq!(result["live"], false);
            let p = &result["report"];
            let rooms = p["rooms"].as_array().unwrap();
            let objects = p["objects"].as_array().unwrap();
            let grid = save_objects::decode(&raw).unwrap().0;
            candidate_drawing::audit(&levels, &grid, rooms, &mut diagrams);
            let mut anchors = 0;
            let mut cells = 0;
            for (i, r) in rooms.iter().enumerate() {
                assert_eq!(r["index"], i);
                let matched = r["anchors"].as_array().unwrap();
                if r["state"] != "matched" {
                    assert!(r["template"].is_null() && matched.is_empty());
                    for c in r["candidates"].as_array().unwrap() {
                        if let Some(n) = c["object_review"]["unresolved"].as_u64() {
                            assert!(n > 0 && r["template_key"].is_null());
                            assert_eq!(r["state"], "candidate");
                            caves[4] += 1;
                            caves[5] += n as usize;
                            caves[6] += c["object_review"]["matched"].as_u64().unwrap() as usize;
                        }
                        if r["kind"] == 1
                            && c["file"].as_str().is_some_and(|f| f.starts_with("grotto"))
                        {
                            assert_eq!(c["object_review"]["expected"], 0);
                            assert_eq!(r["state"], "candidate");
                            assert!(r["template_key"].is_null());
                            grottos[0] += 1;
                            grottos[1] += usize::from(c["total"] == c["matched"]);
                            grottos[2] += c["total"].as_u64().unwrap() as usize;
                            grottos[3] += c["differences"].as_array().unwrap().len();
                        }
                    }
                    continue;
                }
                let t = &r["template"];
                let fifth = matched
                    .iter()
                    .filter(|v| objects[v.as_u64().unwrap() as usize]["id"] == "stone_eater_cave5")
                    .count();
                if fifth != 0 {
                    assert_eq!(r["kind"], 1);
                    caves[0] += 1;
                    caves[1] += fifth;
                    caves[2] += matched.len();
                    caves[3] += (t["front_only"].as_u64().unwrap()
                        + t["inner_only"].as_u64().unwrap()
                        + 2 * t["both"].as_u64().unwrap()) as usize;
                }
                assert_eq!(t["bounds"], r["bounds"]);
                assert_eq!(
                    t["layers"].as_array().unwrap().len() as u64,
                    t["bounds"]["height"]
                );
                assert!(!matched.is_empty());
                for m in matched {
                    let v = &objects[m.as_u64().unwrap() as usize];
                    assert_eq!(v["on_map"], true);
                    assert_eq!(v["same"], 1);
                    assert!(v["matched"].as_array().unwrap().contains(&json!(i)));
                    assert!(r["members"].as_array().unwrap().contains(m));
                }
                let occupied = t["layers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|row| row.as_str().unwrap().bytes().filter(|&b| b != b'0').count())
                    .sum::<usize>();
                cells += occupied;
                anchors += matched.len();
                if raw[..4] == 0x276u32.to_le_bytes() {
                    println!(
                        "current disk room {i}: {} {} cells {} layers, {} anchors, {} bystanders",
                        t["file"],
                        occupied,
                        occupied as u64 + t["both"].as_u64().unwrap(),
                        matched.len(),
                        r["members"].as_array().unwrap().len() - matched.len()
                    );
                }
            }
            let b = &result["backup"];
            if b["ok"] == true {
                let raw_backup = stable_file(&backup_path(&path).unwrap()).unwrap();
                let (prior, _) = save_objects::decode(&raw_backup).unwrap();
                let mut seen = BTreeSet::new();
                for c in rooms
                    .iter()
                    .flat_map(|room| room["candidates"].as_array().unwrap())
                {
                    candidates[0] += 1;
                    let diffs = c["differences"].as_array().unwrap();
                    assert_eq!(
                        c["matched"].as_u64().unwrap() + diffs.len() as u64,
                        c["total"]
                    );
                    for d in diffs {
                        let pos = d["row"].as_u64().unwrap() as usize * prior.width
                            + d["col"].as_u64().unwrap() as usize;
                        let (a, before) = prior.tiles[pos];
                        let inner = d["layer"] == "inner";
                        let material = if inner { before } else { a };
                        let k = (2 * pos + usize::from(inner)).to_string();
                        let item = &b["candidate_layers"][&k];
                        assert!(b["candidate_layers"].get(&k).is_some());
                        assert_eq!(*item, json!(prior.names.get(&material)));
                        candidates[1] += 1;
                        if seen.insert(k) {
                            candidates[2] += 1;
                            candidates[3] += usize::from(d["actual"] != *item);
                        }
                    }
                }
                assert_eq!(seen.len(), b["candidate_layers"].as_object().unwrap().len());
            }
            for (field, n) in count.iter_mut().zip([
                1,
                objects.len() as u64,
                rooms.len() as u64,
                p["matches"].as_u64().unwrap(),
                p["near"].as_u64().unwrap(),
                p["layers"].as_u64().unwrap(),
                anchors as u64,
                cells as u64,
                u64::from(b["ok"] == true),
                b["rows"].as_array().map_or(0, |x| x.len()) as u64,
                p["outside"].as_u64().unwrap(),
                p["duplicate_groups"].as_u64().unwrap(),
            ]) {
                *field += n;
            }
            assert!(p["warning"].is_null(), "{:?}", p["warning"]);
            if fixtures == 0 {
                let tmp = tempfile::tempdir().unwrap();
                let source = tmp.path().join("game1.sav");
                fs::write(&source, &raw).unwrap();
                let stamp = crate::file_modified_ms(&fs::metadata(&source).unwrap());
                let check = |hash: &str| inspect(&source, raw.len() as u64, stamp, hash, None);
                assert!(check(&"0".repeat(64)).is_err());
                let x = check(&digest(&raw)).unwrap();
                assert_eq!(x["report"]["matches"], 0);
                assert_eq!(x["backup"]["ok"], false);
                assert!(x["report"]["warning"].is_string());
                fs::write(tmp.path().join("game1.sav.bak"), &raw[..96]).unwrap();
                let x = check(&digest(&raw)).unwrap();
                assert_eq!(x["backup"]["ok"], false);
                assert_eq!(
                    x["report"]["objects"].as_array().unwrap().len(),
                    objects.len()
                );
                assert_eq!(raw, fs::read(&source).unwrap());
                fixtures += 1;
            }
        }
        assert!(count[0] > 0);
        println!("disk structures: files objects rooms matches candidates layers anchors cells backups differences outside duplicate groups {count:?}");
        eprintln!("plain grotto candidates: all, equal, layers, differences {grottos:?}");
        eprintln!("candidate diagrams: rooms, variants, matched front/inner, differences, extras at same cells/in gaps {diagrams:?}");
        eprintln!("caves with fifth parts: complete, fifth, anchors, layers, partial, skipped, aligned {caves:?}");
        eprintln!("candidate backup review: variants, differing layers, unique positions and sides, changed vs backup {candidates:?}");
    }
}
