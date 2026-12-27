//! Screen known save/backup pairs on demand. Every row is a pointer to a
//! fresh two-file review. Counts are per outline, never a deletion mask.
use super::{adjacent, json, Path, Result, Value, BAD};
use crate::save_map::{checked_bytes, paths, Selected};
use crate::save_snapshots::{digest, plain};
use crate::save_structures::backup_path;
use std::{collections::BTreeMap, fs, path::PathBuf};

const MAX_PAIRS: usize = 128;
const MAX_TOTAL: u64 = 512 * 1024 * 1024;

fn summary(report: &Value, keys: &[Value]) -> Result<Value> {
    let rows = report["rows"].as_array().ok_or(BAD)?;
    let mut list = Vec::new();
    for row in rows {
        let count = |k: &str| row[k].as_u64().ok_or(BAD);
        let (mut gained, mut lost, mut changed, mut conflicts) = (0usize, 0usize, 0usize, 0usize);
        let mut near =
            count("near_lost")? + count("near_gained")? > 0 || count("adjacent_total")? > 0;
        for o in row["objects"].as_array().ok_or(BAD)? {
            let len = |key: &str| o[key].as_array().map(Vec::len).ok_or(BAD);
            let (a, b) = (len("before")?, len("after")?);
            if a == 0 && b > 0 {
                gained += 1;
            } else if b == 0 && a > 0 {
                lost += 1;
            } else if o["marker"] != "same" || o["before"] != o["after"] {
                changed += 1;
            }
            near |= o["other_before"] != o["other_after"];
            if a > 1
                || b > 1
                || len("rooms_before")? > 1
                || len("rooms_after")? > 1
                || o["other_before"] != 0
                || o["other_after"] != 0
                || !o["other_use"].is_null()
                || o["elsewhere"] != 0
            {
                conflicts += 1;
            }
        }
        let new = count("filled")? > 0 || gained > 0;
        let touched = new
            || lost + changed > 0
            || count("emptied")? + count("replaced")? > 0
            || row["before_index"].is_null()
            || row["after_index"].is_null();
        list.push(json!({"label":row["label"],"col":row["col"],"row":row["row"],
            "before_index":row["before_index"],"after_index":row["after_index"],
            "total":row["total"],"filled":row["filled"],"emptied":row["emptied"],"replaced":row["replaced"],
            "gained":gained,"lost":lost,"changed":changed,"conflicts":conflicts,"near":near,
            "distant":row["distant"],"comparable":row["comparable"],
            "kind":if new{"added"}else if touched{"changed"}else if near{"near"}else{"same"}}));
    }
    let brief = |side: &str| {
        let info = &report[side];
        json!({"registered":info["registered"],"matches":info["matches"],"candidates":info["candidates"],
            "outside":info["outside"].as_array().map(Vec::len),"warning":info["warning"]})
    };
    Ok(
        json!({"before":brief("before"),"after":brief("after"),"rooms":list,
        "comparison":adjacent::fingerprint(report,keys)?}),
    )
}

fn stamp(path: &Path) -> Result<(u64, u64)> {
    plain(path, false)?;
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !(8..=64 * 1024 * 1024).contains(&meta.len()) {
        return Err("文件不足 8 字节或超过 64 MiB".into());
    }
    Ok((meta.len(), crate::file_modified_ms(&meta)))
}

fn scan(roots: &[PathBuf], levels: &Path) -> Result<Value> {
    if !levels.is_dir() {
        return Err("找不到本机 Levels 目录，无法逐层核对房间".into());
    }
    let files = paths(roots);
    let mut budget = MAX_TOTAL;
    let mut cache = BTreeMap::<(String, String), (usize, Value)>::new();
    let mut entries = Vec::new();
    for (index, path) in files.iter().take(MAX_PAIRS).enumerate() {
        let dir = path.parent().ok_or(BAD)?;
        let profile = dir.parent().and_then(Path::to_str).ok_or(BAD)?;
        let slot = dir.file_name().and_then(|s| s.to_str()).ok_or(BAD)?;
        let file = path.file_name().and_then(|s| s.to_str()).ok_or(BAD)?;
        let mut inspect = || -> Result<Value> {
            let backup = backup_path(path)?;
            let (size, modified_ms) = stamp(path)?;
            let (n, ms) = stamp(&backup)?;
            if modified_ms == 0 || modified_ms > crate::now_ms() {
                return Err("当前文件时间不可用".into());
            }
            budget = budget
                .checked_sub(size + n)
                .ok_or("累计读取达到 512 MiB，请单独打开世界复查")?;
            let data = checked_bytes(path, size, modified_ms)?;
            let prior = checked_bytes(&backup, n, ms)?;
            let key = (digest(&prior), digest(&data));
            let source = Selected {
                profile: profile.into(),
                slot: slot.into(),
                file: file.into(),
                size,
                modified_ms,
                sha256: key.1.clone(),
            };
            let (duplicate, details) = match cache.get(&key) {
                Some((first, details)) => (Some(*first), details.clone()),
                None => {
                    let (report, keys) = adjacent::compare_pair(&prior, &data, levels)?;
                    (None, summary(&report, &keys)?)
                }
            };
            if source.read(roots)? != data || checked_bytes(&backup_path(path)?, n, ms)? != prior {
                return Err("筛查期间存档或备份有变化，请刷新后再试".into());
            }
            let row = json!({"ok":true,"source":source,"backup":{"size":n,"modified_ms":ms,"sha256":key.0},
                "duplicate":duplicate,"details":details});
            if duplicate.is_none() {
                cache.insert(key, (index, details));
            }
            Ok(row)
        };
        entries.push(inspect().unwrap_or_else(
            |error| json!({"ok":false,"profile":profile,"slot":slot,"file":file,"error":error}),
        ));
    }
    Ok(
        json!({"ok":true,"read_only":true,"can_delete":false,"live":false,"ownership_confirmed":false,
        "entries":entries,"total":files.len(),"distinct":cache.len()}),
    )
}

#[tauri::command(async)]
pub(crate) fn scan_save_room_changes() -> Value {
    crate::local_data::file_root()
        .ok_or_else(|| "尚未选择本地目录".to_owned())
        .and_then(|root| {
            let out = scan(&crate::save_roots(), &root.join("Levels"))?;
            if crate::local_data::file_root().as_ref() != Some(&root) {
                return Err("筛查时本机目录有变化，请重新筛查".into());
            }
            Ok(out)
        })
        .unwrap_or_else(
            |error| json!({"ok":false,"error":error,"read_only":true,"can_delete":false}),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save_structures::generation::added::tests::{example, selected};
    #[test]
    fn screens_every_configured_world_without_counting_replicas_twice() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        let _copy = crate::test_saves::isolated();
        let roots = crate::save_roots();
        let files = paths(&roots);
        let levels = crate::local_data::file_root().unwrap().join("Levels");
        let first = scan_save_room_changes();
        assert_eq!(first["total"], files.len());
        assert_eq!(first["can_delete"], false);
        let rows = first["entries"].as_array().unwrap();
        let mut counts = [0usize; 6];
        for entry in rows {
            if !entry["duplicate"].is_null() {
                counts[4] += 1;
                continue;
            }
            if entry["ok"] != true {
                counts[5] += 1;
                eprintln!("skipped {}: {}", entry["slot"], entry["error"]);
                continue;
            }
            let detail = &entry["details"];
            let rooms = detail["rooms"].as_array().unwrap();
            for r in rooms {
                counts[match r["kind"].as_str().unwrap() {
                    "added" => 0,
                    "changed" => 1,
                    "near" => 2,
                    "same" => 3,
                    _ => unreachable!(),
                }] += 1;
                if r["kind"] != "same" {
                    eprintln!("{} / {} {} {} layers +{} -{} `{} anchors +{} -{} different {} comparable {}",
                        entry["source"]["slot"],entry["source"]["file"],r["label"],r["kind"],r["filled"],r["emptied"],r["replaced"],r["gained"],r["lost"],r["changed"],r["comparable"]);
                }
            }
        }
        eprintln!("screened {} pairs, {} distinct, [added,changed,near,same,duplicates,skipped] {counts:?}",rows.len(),first["distinct"]);
        assert!(first["distinct"].as_u64().unwrap() > 0);
        let (data, sample) = files
            .iter()
            .find_map(|path| {
                let bytes = fs::read(path).unwrap();
                let sample = example(&selected(path), &bytes, &levels)?;
                Some((bytes, sample))
            })
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_owned();
        let folder = root.join("slot1");
        fs::create_dir(&folder).unwrap();
        for i in 1..=5 {
            let path = folder.join(format!("game{i}.sav"));
            fs::write(&path, &data).unwrap();
            let bak = path.with_extension("sav.bak");
            match i {
                1 | 2 => fs::write(bak, &sample.prior).unwrap(),
                3 => {}
                4 => fs::write(bak, b"bad").unwrap(),
                _ => {
                    let mut bytes = sample.prior.clone();
                    bytes[4] ^= 1;
                    fs::write(bak, bytes).unwrap();
                }
            }
        }
        let out = scan(std::slice::from_ref(&root), &levels).unwrap();
        assert_eq!(out["total"], 5);
        assert_eq!(out["distinct"], 1);
        let entries = out["entries"].as_array().unwrap();
        assert_eq!(entries[1]["duplicate"], 0);
        assert_eq!(entries[1]["details"], entries[0]["details"]);
        assert_ne!(entries[1]["source"]["file"], entries[0]["source"]["file"]);
        for (row, reason) in entries[2..].iter().zip([".bak", "8 字节", "世界编号"]) {
            assert!(row["error"].as_str().unwrap().contains(reason));
        }
        let detail = &entries[0]["details"];
        let row = detail["rooms"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["after_index"] == sample.index)
            .unwrap();
        assert_eq!(row["kind"], "added");
        assert_eq!(row["filled"], sample.cells);
        assert_eq!(row["gained"], 1);
        let (again, keys) = adjacent::compare_pair(&sample.prior, &data, &levels).unwrap();
        assert_eq!(
            detail["comparison"],
            adjacent::fingerprint(&again, &keys).unwrap()
        );
        let mut altered = keys;
        altered[sample.index] = Value::Null;
        assert_ne!(
            detail["comparison"],
            adjacent::fingerprint(&again, &altered).unwrap()
        );
    }
}
