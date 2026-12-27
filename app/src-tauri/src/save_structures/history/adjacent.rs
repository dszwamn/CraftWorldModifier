//! Reuse verified snapshot outlines on user request. A change identifies
//! where to inspect, never ownership or an edit target.
use super::{compare, json, save_objects, Frame, Path, Result, Value};
use crate::{save_map::Selected, save_snapshots::digest, save_structures::backup_path};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Backup {
    size: u64,
    modified_ms: u64,
    sha256: String,
}

fn review(
    roots: &[PathBuf],
    source: &Selected,
    reference: &Backup,
    levels: &Path,
) -> Result<Value> {
    let current = source.read(roots)?;
    let path = backup_path(&source.path(roots)?)?;
    let read = || crate::save_map::checked_bytes(&path, reference.size, reference.modified_ms);
    let old = read()?;
    if digest(&old) != reference.sha256 {
        return Err("备份已变化或世界编号不符，请重新读取存档地图".into());
    }
    let (report, keys) = compare_pair(&old, &current, levels)?;
    if read()? != old || source.read(roots)? != current {
        return Err("核对期间存档或备份有变化，请重新读取地图".into());
    }
    let comparison = fingerprint(&report, &keys)?;
    Ok(
        json!({"ok":true,"read_only":true,"live":false,"source":source,"backup":reference,
        "comparison":comparison,"rooms":report,"template_keys":keys,"can_delete":false,"ownership_confirmed":false}),
    )
}

pub(super) fn fingerprint(report: &Value, keys: &[Value]) -> Result<String> {
    Ok(digest(
        &serde_json::to_vec(&(report, keys)).map_err(|e| e.to_string())?,
    ))
}

pub(super) fn compare_pair(
    old: &[u8],
    current: &[u8],
    levels: &Path,
) -> Result<(Value, Vec<Value>)> {
    if old.len() < 8 || old.get(..8) != current.get(..8) {
        return Err("备份版本或世界编号与当前存档不一致".into());
    }
    if !levels.is_dir() {
        return Err("找不到本机 Levels 目录，无法逐层核对房间".into());
    }
    let (before, old_objects) = save_objects::decode(old)?;
    let (after, new_objects) = save_objects::decode(current)?;
    if (before.width, before.height) != (after.width, after.height) {
        return Err("备份与当前地图尺寸不一致".into());
    }
    let previous = Frame::load(before, old_objects, levels)?;
    let (now, keys) = Frame::load_keyed(after, new_objects, levels)?;
    Ok((compare(&previous, &now)?, keys))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn review_save_room_changes(source: Selected, backup: Backup) -> Value {
    crate::local_data::file_root()
        .ok_or_else(|| "尚未选择本地目录".to_string())
        .and_then(|root| review(&crate::save_roots(), &source, &backup, &root.join("Levels")))
        .unwrap_or_else(
            |error| json!({"ok":false,"error":error,"read_only":true,"can_delete":false}),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save_structures::generation::added::tests::selected;
    use std::fs;
    #[test]
    fn selected_room_changes_and_changed_backup_when_configured() {
        let Some(dir) = std::env::var_os("CTW_ROOM_OBSERVATION") else {
            return;
        };
        let root = PathBuf::from(dir);
        let path = root.join("slot2/game1.sav");
        let source = selected(&path);
        let old = backup_path(&path).unwrap();
        let meta = fs::metadata(&old).unwrap();
        let mut backup = Backup {
            size: meta.len(),
            modified_ms: crate::file_modified_ms(&meta),
            sha256: digest(&fs::read(&old).unwrap()),
        };
        let levels = crate::local_data::file_root().unwrap().join("Levels");
        let inspect = |b: &Backup| review(std::slice::from_ref(&root), &source, b, &levels);
        let out = inspect(&backup).unwrap();
        let report = &out["rooms"];
        let rows = report["rows"].as_array().unwrap();
        assert_eq!(report["ownership_confirmed"], false);
        assert_eq!(report["can_delete"], false);
        assert_eq!(
            out["template_keys"].as_array().unwrap().len() as u64,
            report["after"]["registered"]
        );
        let mut counts = [0u64; 7];
        for r in rows {
            if let Some(i) = r["after_index"].as_u64() {
                assert_eq!(out["template_keys"][i as usize].as_str().unwrap().len(), 64);
            }
            for (i, key) in ["total", "filled", "emptied", "replaced"]
                .into_iter()
                .enumerate()
            {
                counts[i] += r[key].as_u64().unwrap();
            }
            for o in r["objects"].as_array().unwrap() {
                counts[4] += 1;
                counts[5] += u64::from(o["before"].as_array().unwrap().is_empty());
                counts[6] += u64::from(o["after"].as_array().unwrap().is_empty());
            }
            eprintln!(
                "matched {} ({},{}), layers {} +{} -{} replaced {}, neighbours {}, far {}",
                r["label"],
                r["col"],
                r["row"],
                r["total"],
                r["filled"],
                r["emptied"],
                r["replaced"],
                r["adjacent_total"],
                r["distant"]
            );
        }
        eprintln!("room changes: {} -> {} matches, {} -> {} registrations, layers/fill/empty/replace/anchors/added/lost {counts:?}",
            report["before"]["matches"],report["after"]["matches"],report["before"]["registered"],report["after"]["registered"]);
        backup.sha256 = "0".repeat(64);
        assert!(inspect(&backup).unwrap_err().contains("备份已变化"));
        assert_eq!(
            source.read(std::slice::from_ref(&root)).unwrap(),
            fs::read(path).unwrap()
        );
        assert_eq!(out["backup"]["sha256"], digest(&fs::read(old).unwrap()));
    }
}
