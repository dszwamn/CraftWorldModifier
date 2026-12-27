//! Read-only comparison from a verified snapshot to the selected disk slot.
//! A rehearsal exercises the normal restore and its inverse only in a private
//! temporary directory. The application receives no restore token from here.
use super::{check, digest, fingerprints, locate, plain, read_files, resolve, Files, Result};
use crate::{item_display_names, read_config, save_table, tech_catalog};
use ctw_structure::save_map::{decode_environment, SaveMap};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

#[path = "snapshot_pair.rs"]
pub(crate) mod retained;

struct Pair {
    snapshot: Files,
    current: Files,
    origin_known: bool,
    revision: String,
}

fn read_pair(root: &Path, roots: &[PathBuf], slot: &str, profile: &str, id: &str) -> Result<Pair> {
    let (dir, manifest) = resolve(root, id, Some(slot), Some(profile))?;
    let folder = locate(roots, slot, Some(profile))?;
    plain(folder.parent().ok_or("存档来源无效")?, true)?;
    let (verified, snapshot) = check(&dir, &manifest)?;
    if verified["verified"] != true {
        return Err("快照没有通过完整性校验，不能用于对照".into());
    }
    let current = read_files(&folder)?;
    let origin_known = manifest["profile"].as_str() == Some(profile);
    let evidence = serde_json::to_vec(&(
        slot,
        profile,
        id,
        origin_known,
        fingerprints(&snapshot),
        fingerprints(&current),
    ))
    .map_err(|e| e.to_string())?;
    Ok(Pair {
        snapshot,
        current,
        origin_known,
        revision: digest(&evidence),
    })
}

pub(crate) fn compare_grids(old: &SaveMap, new: &SaveMap) -> Result<Value> {
    if old.width != new.width || old.height != new.height {
        return Err(format!(
            "地图大小不同，无法逐格对照（{} × {} → {} × {}）",
            old.width, old.height, new.width, new.height
        ));
    }
    // Dictionary indices may differ between saves. Compare canonical names
    // and retain raw identifiers only for the displayed labels.
    let mut lookup = BTreeMap::new();
    let mut names = vec![json!({"id":"","title":"空"})];
    let titles = item_display_names(&read_config());
    let mut normalize = |grid: &SaveMap| {
        let mut dict = BTreeMap::from([(u16::MAX, 0usize)]);
        for (id, name) in &grid.names {
            let key = name.to_ascii_lowercase();
            let idx = *lookup.entry(key.clone()).or_insert_with(|| {
                let i = names.len();
                names.push(json!({"id":key,"title":titles.get(&key).unwrap_or(name)}));
                i
            });
            dict.insert(*id, idx);
        }
        dict
    };
    let a = normalize(old);
    let b = normalize(new);
    let mut cells = Vec::new();
    let (mut front, mut inner) = (0, 0);
    for (i, (&(f, g), &(x, y))) in old.tiles.iter().zip(&new.tiles).enumerate() {
        let (f, g, x, y) = (a[&f], a[&g], b[&x], b[&y]);
        if (f, g) == (x, y) {
            continue;
        }
        front += usize::from(f != x);
        inner += usize::from(g != y);
        cells.push([i, f, g, x, y]);
    }
    Ok(
        json!({"ok":true,"width":old.width,"height":old.height,"front":front,"inner":inner,"names":names,"cells":cells}),
    )
}

type Entries = BTreeMap<String, (i64, f32)>;
fn records(data: &[u8], tech: bool) -> Result<Entries> {
    crate::save_tables::check(data, None)?;
    let mut entries = Entries::new();
    for row in save_table(data, tech)? {
        let id = row.id.to_ascii_lowercase();
        if entries.insert(id, (row.value, row.progress)).is_some() {
            return Err(format!("条目标识重复，无法逐项比较：{}", row.id));
        }
    }
    Ok(entries)
}

#[cfg(test)]
fn table_changes(a: &Entries, b: &Entries, tech: bool) -> Value {
    let names = item_display_names(&read_config());
    table_changes_with(a, b, tech, &names)
}

fn table_changes_with(
    a: &Entries,
    b: &Entries,
    tech: bool,
    names: &std::collections::HashMap<String, String>,
) -> Value {
    let ids = a.keys().chain(b.keys()).collect::<BTreeSet<_>>();
    let mut changes = Vec::new();
    for id in ids {
        let before = a.get(id);
        let after = b.get(id);
        if before == after {
            continue;
        }
        let title = if tech {
            json!(tech_catalog::embedded_title(id))
        } else {
            json!(names.get(id).unwrap_or(id))
        };
        changes.push(json!({"id":id,"title":title,"before":before,"after":after}));
    }
    json!({"ok":true,"before":a.len(),"after":b.len(),"changes":changes})
}

fn compare_tables(a: &[u8], b: &[u8], tech: bool) -> Result<Value> {
    let old = records(a, tech).map_err(|e| format!("快照：{e}"))?;
    let new = records(b, tech).map_err(|e| format!("当前存档：{e}"))?;
    let names = item_display_names(&read_config());
    Ok(table_changes_with(&old, &new, tech, &names))
}
fn is_map(key: &str) -> bool {
    crate::is_save_file(key) && key.to_ascii_lowercase().ends_with(".sav")
}
fn detail(a: &[u8], b: &[u8]) -> Value {
    let unavailable = |error: String| json!({"ok":false,"error":error});
    let layers = (|| {
        let (old, env_a) = decode_environment(a).map_err(|e| format!("快照：{e}"))?;
        let (new, env_b) = decode_environment(b).map_err(|e| format!("当前存档：{e}"))?;
        let mut grid = compare_grids(&old, &new)?;
        if env_a.known_codes() && env_b.known_codes() {
            let mut terrain = Vec::new();
            let (mut water, mut explored) = (0, 0);
            for i in 0..old.tiles.len() {
                let (a, b, x, y) = (
                    env_a.water[i],
                    env_a.explored[i],
                    env_b.water[i],
                    env_b.explored[i],
                );
                if (a, b) == (x, y) {
                    continue;
                }
                water += usize::from(a != x);
                explored += usize::from(b != y);
                terrain.push((i, a, b, x, y));
            }
            grid["environment"] = json!({"water":water,"explored":explored,"cells":terrain});
        }
        Ok::<_, String>(grid)
    })()
    .unwrap_or_else(unavailable);
    let levels = crate::local_data::file_root().map(|root| root.join("Levels"));
    let rooms = crate::save_structures::history::compare_files(a, b, levels.as_deref(), false)
        .unwrap_or_else(unavailable);
    json!({"grid":layers,"rooms":rooms,"inventory":compare_tables(a,b,false).unwrap_or_else(unavailable),
           "tech":compare_tables(a,b,true).unwrap_or_else(unavailable),
           "basics":crate::save_project::basics::compare_snapshots(a,b).unwrap_or_else(unavailable),
           "residents":crate::resident_plan::disk::compare::files(a,b).unwrap_or_else(unavailable),
           "objects":crate::save_structures::compare_files(a,b,false).unwrap_or_else(unavailable),
           "fields":crate::world_activity::fields::compare_files(a,b),
           "quests":crate::save_quests::compare_files(a,b).unwrap_or_else(unavailable)})
}

impl Pair {
    fn describe(&self, selected: Option<&str>) -> Result<Value> {
        let names = self
            .snapshot
            .keys()
            .chain(self.current.keys())
            .collect::<BTreeSet<_>>();
        let mut rows = Vec::new();
        let mut common = Vec::new();
        for key in names {
            let a = self.snapshot.get(key);
            let b = self.current.get(key);
            let state = match (a, b) {
                (Some(x), Some(y)) if x == y => "same",
                (Some(_), Some(_)) => "changed",
                (Some(_), None) => "snapshot_only",
                _ => "current_only",
            };
            if is_map(key) && a.is_some() && b.is_some() {
                common.push(key.as_str());
            }
            rows.push(json!({"name":key,"state":state,
                "before":a.map(|data|digest(data)), "after":b.map(|data|digest(data)),
                "before_size":a.map(Vec::len),"after_size":b.map(Vec::len)}));
        }
        let file = if let Some(key) = selected {
            if !common.contains(&key) {
                return Err("所选地图没有同时出现在快照与当前存档中".into());
            }
            Some(key)
        } else {
            common.first().copied()
        };
        let diff = file.map(|key| detail(&self.snapshot[key], &self.current[key]));
        Ok(
            json!({"ok":true,"read_only":true,"verified":true,"same":self.current==self.snapshot,
            "revision":self.revision,"origin_known":self.origin_known,"files":rows,
            "maps":common,"file":file,"detail":diff,
            "can_rehearse":self.snapshot.keys().any(|name|is_map(name)) && self.current.keys().any(|name|is_map(name))}),
        )
    }
}

fn rehearsal(pair: &Pair, mut capture: impl FnMut(usize, &Files) -> Result<()>) -> Result<Value> {
    if ![&pair.snapshot, &pair.current]
        .iter()
        .all(|files| files.keys().any(|key| is_map(key)))
    {
        return Err("演练需要快照和当前槽位都有地图文件".into());
    }
    // Use a new, unrelated slot and profile even for a legacy manifest.
    let temp = tempfile::Builder::new()
        .prefix("ctw-restore-test-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let backup = temp.path().join("history");
    let roots = [temp.path().join("data")];
    let dest = roots[0].join("slot1");
    fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    for (key, data) in &pair.snapshot {
        if !crate::is_save_file(key) {
            return Err("快照文件名无效".into());
        }
        fs::write(dest.join(key), data).map_err(|e| e.to_string())?;
    }
    let stored = super::publish(&backup, &dest, "slot1", "rehearsal", &pair.snapshot)?;
    super::replace(&dest, &pair.snapshot, &pair.current, || Ok(()))?;
    let mut apply = |id: &str, expected: &Files, side: usize| -> Result<Value> {
        let preview = super::preview(&backup, &roots, id, Some("slot1"), roots[0].to_str())?;
        let result = super::restore(
            &backup,
            &roots,
            id,
            preview["token"].as_str().ok_or("演练预览无效")?,
            "RESTORE",
            || Ok(()),
        )?;
        let observed = read_files(&dest)?;
        if &observed != expected {
            return Err("演练回读与目标不一致".into());
        }
        capture(side, &observed)?;
        Ok(result)
    };
    let first = apply(
        stored["snapshot_id"].as_str().ok_or("演练快照编号无效")?,
        &pair.snapshot,
        0,
    )?;
    let second = apply(
        first["pre_restore_snapshot"]
            .as_str()
            .ok_or("演练没有生成恢复前快照")?,
        &pair.current,
        1,
    )?;
    temp.close().map_err(|e| format!("临时目录清理失败：{e}"))?;
    Ok(
        json!({"ok":true,"read_only":true,"revision":pair.revision,"restored":first["restored_count"],
        "returned":second["restored_count"],"rehearsal_only":true}),
    )
}

/// Apply and revert an entire set of isolated slot files. Only one specific
/// world can differ. Each side is read back from the temporary destination.
pub(crate) fn rehearse_slot_files(
    name: &str,
    current: Files,
    candidate: &[u8],
    revision: &str,
    capture: impl FnMut(usize, &Files) -> Result<()>,
) -> Result<Value> {
    let original = current.get(name).ok_or("槽位缺少待演练的世界")?;
    if !is_map(name)
        || original == candidate
        || original.len() < 8
        || candidate.len() < 8
        || original[..8] != candidate[..8]
    {
        return Err("世界文件名、版本、编号或副本内容无效".into());
    }
    let mut snapshot = current.clone();
    snapshot.insert(name.to_owned(), candidate.to_vec());
    let pair = Pair {
        snapshot,
        current,
        origin_known: true,
        revision: revision.to_owned(),
    };
    let mut report = rehearsal(&pair, capture)?;
    report["loaded_in_game"] = json!(false);
    Ok(report)
}

/// Replay only the world owned by a checked project. This function receives
/// no path, slot, restore token, or user-selected destination.
pub(crate) fn rehearse_world(
    name: &str,
    original: &[u8],
    candidate: &[u8],
    revision: &str,
) -> Result<Value> {
    let current = Files::from([(name.to_owned(), original.to_vec())]);
    let mut outputs = Vec::new();
    let result = rehearse_slot_files(name, current, candidate, revision, |side, files| {
        let bytes = files.get(name).ok_or("临时世界文件缺失")?;
        if side != outputs.len() || files.len() != 1 {
            return Err("临时世界文件或回退顺序不一致".into());
        }
        outputs.push(json!({"sha256":digest(bytes),"size":bytes.len()}));
        Ok(())
    })?;
    if result["restored"] != 1
        || result["returned"] != 1
        || outputs.len() != 2
        || outputs[0]["sha256"] != digest(candidate)
        || outputs[1]["sha256"] != digest(original)
    {
        return Err("临时副本或回退后的原档内容不一致".into());
    }
    Ok(
        json!({"ok":true,"read_only":true,"rehearsal_only":true,"loaded_in_game":false,
        "revision":revision,"file":name,"applied":outputs[0],"returned":outputs[1]}),
    )
}

fn review(
    root: &Path,
    roots: &[PathBuf],
    slot: &str,
    profile: &str,
    id: &str,
    file: Option<&str>,
    revision: Option<&str>,
) -> Result<Value> {
    let pair = read_pair(root, roots, slot, profile, id)?;
    let mut out = match revision {
        Some(expected) if pair.revision != expected => {
            return Err("快照或存档已更新，请重新对照".into())
        }
        Some(_) => rehearsal(&pair, |_, _| Ok(()))?,
        None => pair.describe(file)?,
    };
    if pair.revision != read_pair(root, roots, slot, profile, id)?.revision {
        return Err("比对期间快照或存档已变化，请重新读取".into());
    }
    out["slot"] = json!(slot);
    out["profile"] = json!(profile);
    out["snapshot_id"] = json!(id);
    Ok(out)
}
#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn compare_save_snapshot(
    slot: String,
    profile: String,
    snapshot_id: String,
    file: Option<String>,
) -> Value {
    super::answer(super::root().and_then(|root| {
        review(
            &root,
            &super::save_roots(),
            &slot,
            &profile,
            &snapshot_id,
            file.as_deref(),
            None,
        )
    }))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn rehearse_save_snapshot(
    slot: String,
    profile: String,
    snapshot_id: String,
    revision: String,
    retain: Option<bool>,
) -> Value {
    super::answer(super::root().and_then(|root| {
        if retain == Some(true) {
            return retained::retain(
                &root,
                &super::save_roots(),
                &slot,
                &profile,
                &snapshot_id,
                &revision,
                &crate::reports::output_dir("save_projects")?,
            );
        }
        review(
            &root,
            &super::save_roots(),
            &slot,
            &profile,
            &snapshot_id,
            None,
            Some(&revision),
        )
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layers_named_not_numeric_and_mixed_changes_count_cells_once() {
        let old = SaveMap {
            width: 2,
            height: 2,
            names: [(0, "Stone".into()), (3, "WOOD".into())].into(),
            tiles: vec![(0, 3), (65535, 3), (0, 0), (3, 0)],
        };
        let new = SaveMap {
            width: 2,
            height: 2,
            names: [(0, "wood".into()), (3, "stone".into())].into(),
            tiles: vec![(3, 0), (65535, 0), (0, 65535), (65535, 3)],
        };
        let diff = compare_grids(&old, &new).unwrap();
        assert_eq!(diff["front"], 2);
        assert_eq!(diff["inner"], 1);
        assert_eq!(diff["cells"], json!([[2, 1, 1, 2, 0], [3, 2, 1, 0, 1]]));
        assert!(compare_grids(
            &old,
            &SaveMap {
                width: 4,
                height: 1,
                ..new
            }
        )
        .is_err());
    }
    #[test]
    fn compare_absent_zero_and_progress_changes() {
        let old = Entries::from([
            ("a".into(), (0, 0.0)),
            ("b".into(), (1, 0.3)),
            ("c".into(), (2, 1.0)),
        ]);
        let new = Entries::from([
            ("b".into(), (1, 0.7)),
            ("c".into(), (2, 1.0)),
            ("d".into(), (0, 0.0)),
        ]);
        let diff = table_changes(&old, &new, true);
        let rows = diff["changes"].as_array().unwrap();
        assert_eq!(rows.len(), 3);
        assert!(rows[0]["after"].is_null());
        assert_ne!(rows[1]["before"][1], rows[1]["after"][1]);
        assert!(rows[2]["before"].is_null());
    }
    #[test]
    fn rehearsal_uses_private_slot_for_both_directions_and_rechecks_revision() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("snapshots");
        let roots = [tmp.path().join("profileA"), tmp.path().join("profileB")];
        for r in &roots {
            fs::create_dir_all(r.join("slot2")).unwrap();
            fs::write(r.join("slot2/game1.sav"), b"old").unwrap();
        }
        let slot = roots[0].join("slot2");
        fs::write(slot.join("game2.sav"), b"second").unwrap();
        let original = read_files(&slot).unwrap();
        let manifest = super::super::publish(&root, &slot, "slot2", "manual", &original).unwrap();
        let id = manifest["snapshot_id"].as_str().unwrap();
        let profile = roots[0].to_str().unwrap();
        let run = |file: Option<&str>, rev: Option<&str>| {
            review(&root, &roots, "slot2", profile, id, file, rev)
        };
        let same = run(None, None).unwrap();
        assert_eq!(same["same"], true);
        assert_eq!(same["maps"], json!(["game1.sav", "game2.sav"]));
        assert_eq!(run(Some("game2.sav"), None).unwrap()["file"], "game2.sav");
        assert!(run(Some("../game2.sav"), None).is_err());
        assert!(review(
            &root,
            &roots,
            "slot2",
            roots[1].to_str().unwrap(),
            id,
            None,
            None
        )
        .is_err());
        fs::remove_file(slot.join("game2.sav")).unwrap();
        fs::write(slot.join("game1.sav"), b"new").unwrap();
        fs::write(slot.join("info"), b"entry").unwrap();
        let current = read_files(&slot).unwrap();
        assert!(run(None, same["revision"].as_str())
            .unwrap_err()
            .contains("更新"));
        let diff = run(None, None).unwrap();
        assert_eq!(diff["same"], false);
        assert_eq!(diff["origin_known"], true);
        assert_eq!(diff["files"][0]["state"], "changed");
        assert_eq!(diff["files"][1]["state"], "snapshot_only");
        assert_eq!(diff["files"][2]["state"], "current_only");
        assert_eq!(diff["detail"]["grid"]["ok"], false);
        assert_eq!(diff["detail"]["fields"]["ok"], false);
        assert!(diff["detail"]["fields"]["error"].is_string());
        let check = run(None, diff["revision"].as_str()).unwrap();
        assert_eq!(check["restored"], 2);
        assert_eq!(check["returned"], 2);
        assert_eq!(check["rehearsal_only"], true);
        assert_eq!(read_files(&slot).unwrap(), current);
        assert_eq!(fs::read(roots[1].join("slot2/game1.sav")).unwrap(), b"old");
        assert_eq!(fs::read_dir(root.join("slot2")).unwrap().count(), 1);
        fs::write(root.join("slot2").join(id).join("game1.sav"), b"corrupt").unwrap();
        assert!(run(None, None).unwrap_err().contains("完整性校验"));
    }
    #[test]
    fn configured_snapshot_review_and_rehearsal() {
        let Ok(id) = std::env::var("CTW_CHECK_SNAPSHOT_ID") else {
            return;
        };
        let _fixtures = crate::test_saves::isolated();
        let roots = crate::save_roots();
        let root = super::super::root().unwrap();
        let mut checked = 0;
        for profile in &roots {
            if !profile.join("slot2").is_dir() {
                continue;
            }
            let run = |revision: Option<&str>| {
                review(
                    &root,
                    &roots,
                    "slot2",
                    profile.to_str().unwrap(),
                    &id,
                    None,
                    revision,
                )
            };
            let diff = run(None).unwrap();
            let result = run(diff["revision"].as_str()).unwrap();
            assert_eq!(result["rehearsal_only"], true);
            let d = &diff["detail"];
            eprintln!("snapshot review: origin={}, same={}, map={:?}, front={}, inner={}, inventory={:?}, tech={:?}, {} -> {} files",
                diff["origin_known"],diff["same"],d["grid"]["cells"].as_array().map(Vec::len),d["grid"]["front"],d["grid"]["inner"],
                d["inventory"]["changes"].as_array().map(Vec::len),d["tech"]["changes"].as_array().map(Vec::len),result["restored"],result["returned"]);
            let o = &d["objects"];
            if o["ok"] == true {
                assert_eq!(
                    o["before_count"].as_u64().unwrap() + o["added"].as_u64().unwrap(),
                    o["after_count"].as_u64().unwrap() + o["removed"].as_u64().unwrap()
                );
                eprintln!(
                    "snapshot objects: {} -> {}, {} rows, +{} -{}, {} serial-only, rooms {} -> {}",
                    o["before_count"],
                    o["after_count"],
                    o["rows"].as_array().unwrap().len(),
                    o["added"],
                    o["removed"],
                    o["renumbered"],
                    o["before_rooms"],
                    o["after_rooms"]
                );
            }
            let history = &d["rooms"];
            if history["ok"] == true {
                for item in history["rows"].as_array().unwrap() {
                    eprintln!("snapshot room {}: {} -> {}, {} unchanged, {} emptied, {} filled, {} replaced, {} other, {} anchors, {} distant",
                        item["label"],item["before_index"],item["after_index"],item["unchanged"],item["emptied"],
                        item["filled"],item["replaced"],item["adjacent_total"],item["objects"].as_array().unwrap().len(),item["distant"]);
                }
            } else {
                eprintln!("snapshot rooms unavailable: {}", history["error"]);
            }
            let events = &d["fields"];
            if events["ok"] == true {
                let entries = events["changes"].as_array().unwrap();
                let added = entries
                    .iter()
                    .filter(|entry| entry["before"].is_null())
                    .count();
                let removed = entries
                    .iter()
                    .filter(|entry| entry["after"].is_null())
                    .count();
                assert_eq!(
                    events["before"].as_u64().unwrap() + added as u64,
                    events["after"].as_u64().unwrap() + removed as u64
                );
                assert!(entries
                    .iter()
                    .all(|entry| entry["before"] != entry["after"]));
                eprintln!(
                    "snapshot events: {} -> {}, {} changed (+{}, -{}), {} unresolved",
                    events["before"],
                    events["after"],
                    entries.len(),
                    added,
                    removed,
                    events["unresolved"]
                );
            }
            if std::env::var_os("CTW_SNAPSHOT_REPLAY").is_some() && checked == 0 {
                println!("CTW_SNAPSHOT_REVIEW={diff}");
            }
            for k in [
                "grid",
                "inventory",
                "tech",
                "objects",
                "fields",
                "quests",
                "residents",
            ] {
                if d[k]["ok"] != true {
                    eprintln!("{k}: {}", d[k]["error"]);
                }
            }
            checked += 1;
        }
        assert!(checked > 0);
    }
}
