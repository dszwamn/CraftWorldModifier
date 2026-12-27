//! Pets use the currently loaded world. Only Pandora requests the newest file.
//! A save can lag behind the game. Never use these records as write authority.
use crate::{file_modified_ms, save_map, save_snapshots::digest};
use ctw_structure::save_objects::{inhabitants, pandora};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

mod pet_world;
pub(crate) use pet_world::{saved_fauna_hint, scene_looks, SavedLook};

type Result<T> = std::result::Result<T, String>;

#[derive(Debug, PartialEq, Eq)]
struct SaveFile {
    path: PathBuf,
    size: u64,
    modified: u64,
}

impl SaveFile {
    fn bytes(&self) -> Result<Vec<u8>> {
        if self.modified == 0 || self.modified > crate::now_ms() {
            return Err("存档时间异常，暂不自动对照".into());
        }
        save_map::checked_bytes(&self.path, self.size, self.modified)
    }
}

fn latest(roots: &[PathBuf]) -> Result<SaveFile> {
    let mut newest: Option<SaveFile> = None;
    let mut tied = false;
    for path in save_map::paths(roots) {
        let meta = std::fs::symlink_metadata(&path).map_err(|_| "存档目录正在变化，请稍后刷新")?;
        let modified = file_modified_ms(&meta);
        if let Some(prev) = &newest {
            if modified <= prev.modified {
                tied |= modified == prev.modified;
                continue;
            }
        }
        newest = Some(SaveFile {
            path,
            size: meta.len(),
            modified,
        });
        tied = false;
    }
    let file = newest.ok_or("未找到本地世界存档")?;
    if tied {
        return Err("有多份同一时刻的存档，暂不自动对照".into());
    }
    Ok(file)
}

fn file_name(path: &Path) -> Result<&str> {
    path.file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| "存档名称无效".into())
}

fn pets(bytes: &[u8]) -> Result<Value> {
    let data = inhabitants::inspect(bytes)?;
    let mut roster: Vec<_> = data
        .pets
        .into_iter()
        .map(|pet| (pet.serial, pet.id))
        .collect();
    roster.sort_unstable();
    if roster.len() > 4096
        || roster.iter().any(|p| matches!(p.0, 0 | u32::MAX))
        || roster.windows(2).any(|w| w[0].0 == w[1].0)
    {
        return Err("存档宠物编号不完整".into());
    }
    Ok(json!({"pets":roster}))
}

fn events(bytes: &[u8]) -> Result<Value> {
    let (save, log) = pandora::observe_with_history(bytes)?;
    let log = log?;
    let catalog = crate::get_pandora_events();
    let ids: std::collections::HashSet<_> = catalog["events"]
        .as_array()
        .ok_or("事件目录不可用")?
        .iter()
        .filter_map(|e| e["id"].as_str())
        .collect();
    let mut rows = Vec::new();
    for (i, event) in log.rows.iter().enumerate().rev() {
        if event.standard || !ids.contains(event.id.as_str()) {
            continue;
        }
        // The log may share one ID across several XML variants. Its numeric
        // variant is not the occurrence index used in a preset key.
        rows.push(json!({"index":i,"day":event.day,"id":event.id,"variant":event.variant}));
        if rows.len() == 8 {
            break;
        }
    }
    let chests: Vec<_> = save
        .chests
        .iter()
        .map(|b| (b.serial, b.col, b.row))
        .collect();
    Ok(json!({"day":save.day,"chests":chests,"history_count":log.rows.len(),"events":rows}))
}

// A cache hit skips only the table parse. For pets the caller always verifies
// the profile, loaded world, terrain and exact file again, even on a hit.
fn record(
    file: &SaveFile,
    raw: &[u8],
    known: Option<&str>,
    owner: Option<(u32, &str)>,
) -> Result<Value> {
    let parent = file.path.parent().ok_or("存档目录缺失")?;
    let slot = file_name(parent)?;
    let name = file_name(&file.path)?;
    let key = digest(format!("{}/{}", crate::map_pins::slot_key(parent), name).as_bytes());
    let content = digest(raw);
    let (topic, source, scope) = match owner {
        Some((_, world)) => (
            "pets",
            "current_save",
            format!("{key}/pets/{world}/{content}"),
        ),
        None => ("pandora", "recent_save", format!("{key}/pandora/{content}")),
    };
    let tag = digest(scope.as_bytes());
    let unchanged = known == Some(tag.as_str());
    let data = if unchanged {
        Value::Null
    } else if owner.is_some() {
        pets(raw)?
    } else {
        events(raw)?
    };
    let mut reply = json!({"ok":true,"source":source,"topic":topic,"slot":slot,"file":name,
        "written":file.modified,"key":key,"tag":tag,"unchanged":unchanged,"data":data});
    if let Some((pid, world)) = owner {
        reply["pid"] = json!(pid);
        reply["world_session"] = json!(world);
    }
    Ok(reply)
}

fn read_pandora(roots: &[PathBuf], known: Option<&str>) -> Result<Value> {
    let file = latest(roots)?;
    let raw = file.bytes()?;
    let reply = record(&file, &raw, known, None)?;
    if latest(roots)? != file || (reply["unchanged"] == false && file.bytes()? != raw) {
        return Err("自动存档正在更新，请稍后重试".into());
    }
    Ok(reply)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn get_recent_play_record(
    topic: String,
    known: Option<String>,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
) -> Value {
    let result = match topic.as_str() {
        "pets" => pet_world::current(
            known.as_deref(),
            expected_pid,
            expected_world_session.as_deref(),
        ),
        "pandora" => read_pandora(&crate::save_roots(), known.as_deref()),
        _ => Err("未知的记录类型".into()),
    };
    result.unwrap_or_else(|error| {
        let source = if topic == "pets" {
            "current_save"
        } else {
            "recent_save"
        };
        json!({"ok":false,"topic":topic,"error":error,"source":source})
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selects_latest_game_world_and_rejects_ties_and_partial_files() {
        let tmp = tempfile::tempdir().unwrap();
        let roots = [tmp.path().to_owned()];
        let dir = tmp.path().join("slot2");
        std::fs::create_dir(&dir).unwrap();
        let before = std::time::SystemTime::now() - std::time::Duration::from_secs(90);
        let data = |n: &str, ago: u64| {
            let path = dir.join(n);
            let f = std::fs::File::create(&path).unwrap();
            f.set_modified(before - std::time::Duration::from_secs(ago))
                .unwrap();
            path
        };
        data("game2.sav.bak", 0);
        data("info", 0);
        data("bad.sav", 0);
        assert!(latest(&roots).is_err());
        data("game1.sav", 9);
        let most = data("game2.sav", 2);
        assert_eq!(latest(&roots).unwrap().path, most);
        assert!(read_pandora(&roots, None).is_err());
        data("game3.sav", 2);
        assert!(latest(&roots).unwrap_err().contains("同一时刻"));
        assert_eq!(
            get_recent_play_record("inventory".into(), None, None, None)["ok"],
            false
        );
    }

    #[test]
    #[ignore = "optional previously captured saves, never opens a running game"]
    fn recent_pet_and_event_samples() {
        let base =
            PathBuf::from(std::env::var_os("CTW_PLAY_RECORD_SAMPLES").expect("sample folder"));
        let mut previous = None;
        for (sample, expected) in [
            ("before-pet-pair", Some(5)),
            ("before-pet-replenish", Some(7)),
            ("after-pet-replenish", Some(7)),
            ("after-pet-cleanup", Some(5)),
            ("recent", None),
        ] {
            let roots = [base.join(sample)];
            let list = pet_world::replay(&roots[0], None).unwrap();
            let entries = list["data"]["pets"].as_array().unwrap();
            if let Some(expected) = expected {
                assert_eq!(entries.len(), expected);
            }
            let mut expected_pets = vec![
                (263903, "basilisk_pet"),
                (263904, "catowl_pet"),
                (263906, "catowl_pet"),
                (264593, "basilisk_pet"),
                (265173, "basilisk_pet"),
            ];
            match sample {
                "before-pet-replenish" => {
                    expected_pets.extend([(265925, "catowl_pet"), (265926, "catowl_pet")])
                }
                "after-pet-replenish" => {
                    expected_pets.extend([(265926, "catowl_pet"), (265927, "catowl_pet")])
                }
                _ => (),
            }
            if expected.is_some() {
                assert_eq!(list["data"]["pets"], json!(expected_pets));
            }
            assert_eq!(list["source"], "current_save");
            assert_eq!(list["slot"], "slot6");
            assert_eq!(list["file"], "game1.sav");
            let cached = pet_world::replay(&roots[0], list["tag"].as_str()).unwrap();
            assert_eq!(cached["unchanged"], true);
            assert_eq!(cached["data"], Value::Null);
            let history = read_pandora(&roots, list["tag"].as_str()).unwrap();
            assert_eq!(history["unchanged"], false);
            assert_eq!(history["key"], list["key"]);
            if let Some(last) = previous {
                assert_ne!(list["key"], last);
            }
            previous = Some(list["key"].clone());
            eprintln!("{sample} {} {}", list["data"], history["data"]);
        }
    }
}
