//! Optional retained outputs of a snapshot rehearsal. Both directory trees
//! are captured from the isolated destination, after actual byte-for-byte
//! verification in each direction. Never look up or restore a live slot here.
use super::{digest, is_map, plain, read_pair, rehearsal, Files, Pair, Result};
use crate::{copy_output, is_save_file, save_snapshots::valid_slot};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
};

pub(crate) const MANIFEST: &str = "snapshot-pair.json";
const FORMAT: &str = "ctw-snapshot-pair/1";
const SIDES: [&str; 2] = ["restored", "returned"];
const MAX_MANIFEST: u64 = 1024 * 1024;
const MAX_FILE: u64 = 64 * 1024 * 1024;
const MAX_TOTAL: u64 = 256 * 1024 * 1024;

#[derive(Serialize, Deserialize, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
struct Item {
    name: String,
    size: u64,
    sha256: String,
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
struct Record {
    format: String,
    slot: String,
    snapshot_id: String,
    origin_known: bool,
    rehearsal_only: bool,
    loaded_in_game: bool,
    restored: Vec<Item>,
    returned: Vec<Item>,
    sha256: String,
}

fn inventory(set: &Files) -> Vec<Item> {
    set.iter()
        .map(|(name, bytes)| Item {
            name: name.clone(),
            size: bytes.len() as u64,
            sha256: digest(bytes),
        })
        .collect()
}
impl Record {
    fn from_pair(slot: &str, id: &str, pair: &Pair) -> Result<Self> {
        let mut record = Self {
            format: FORMAT.into(),
            slot: slot.to_owned(),
            snapshot_id: id.to_owned(),
            origin_known: pair.origin_known,
            rehearsal_only: true,
            loaded_in_game: false,
            restored: inventory(&pair.snapshot),
            returned: inventory(&pair.current),
            sha256: String::new(),
        };
        record.sha256 = record.checksum()?;
        Ok(record)
    }
    fn checksum(&self) -> Result<String> {
        let doc = (
            &self.format,
            &self.slot,
            &self.snapshot_id,
            self.origin_known,
            self.rehearsal_only,
            self.loaded_in_game,
            &self.restored,
            &self.returned,
        );
        Ok(digest(
            &serde_json::to_vec(&doc).map_err(|e| e.to_string())?,
        ))
    }
    fn check(&self) -> Result<u64> {
        if self.format != FORMAT
            || !valid_slot(&self.slot)
            || self.snapshot_id.is_empty()
            || !self
                .snapshot_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            || !self.rehearsal_only
            || self.loaded_in_game
            || self.sha256 != self.checksum()?
        {
            return Err("需要完整的槽位演练副本清单".into());
        }
        let mut remaining = MAX_TOTAL;
        for list in [&self.restored, &self.returned] {
            let mut names = BTreeSet::new();
            if !list.iter().any(|f| is_map(&f.name)) {
                return Err("恢复和回退目录都必须包含世界文件".into());
            }
            for item in list {
                if !is_save_file(&item.name)
                    || !names.insert(item.name.to_ascii_lowercase())
                    || item.sha256.len() != 64
                    || !item
                        .sha256
                        .bytes()
                        .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
                {
                    return Err("槽位副本含无效名称、重复条目或异常摘要".into());
                }
                if item.size > MAX_FILE || item.size > remaining {
                    return Err("槽位副本单文件上限 64 MB，两份合计上限 256 MB".into());
                }
                remaining -= item.size;
            }
        }
        Ok(MAX_TOTAL - remaining)
    }
}

fn exact_names(path: &Path, names: impl IntoIterator<Item = impl AsRef<str>>) -> Result<()> {
    plain(path, true)?;
    let mut expected: BTreeSet<_> = names
        .into_iter()
        .map(|name| name.as_ref().to_owned())
        .collect();
    for entry in fs::read_dir(path).map_err(|e| e.to_string())? {
        let name = entry
            .map_err(|e| e.to_string())?
            .file_name()
            .into_string()
            .map_err(|_| "副本目录存在无效文件名")?;
        if !expected.remove(&name) {
            return Err(format!("槽位副本中有清单外的文件或目录 · {name}"));
        }
    }
    if !expected.is_empty() {
        return Err("槽位副本缺少清单所列的文件或目录".into());
    }
    Ok(())
}

fn limited(path: &Path, bound: u64) -> Result<Vec<u8>> {
    plain(path, false)?;
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let meta = file.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > bound {
        return Err("文件类型或大小与槽位副本不符".into());
    }
    let mut data = Vec::with_capacity(meta.len() as usize);
    file.take(bound + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    plain(path, false)?;
    if data.len() as u64 != meta.len() {
        return Err("读取时副本文件变化".into());
    }
    Ok(data)
}

struct Archive {
    record: Record,
    pair: Pair,
    bytes: u64,
}
impl Archive {
    fn read(folder: &Path) -> Result<Self> {
        exact_names(folder, [MANIFEST, SIDES[0], SIDES[1]])?;
        let path = folder.join(MANIFEST);
        let raw = limited(&path, MAX_MANIFEST)?;
        let record: Record = serde_json::from_slice(&raw).map_err(|_| "槽位副本清单格式无效")?;
        let bytes = record.check()?;
        let read = |side: &str, items: &[Item]| -> Result<Files> {
            let root = folder.join(side);
            exact_names(&root, [&record.slot])?;
            let dir = root.join(&record.slot);
            exact_names(&dir, items.iter().map(|v| &v.name))?;
            let mut files = BTreeMap::new();
            for item in items {
                let content = limited(&dir.join(&item.name), item.size)?;
                if content.len() as u64 != item.size || digest(&content) != item.sha256 {
                    return Err(format!("{} 中的 {} 与清单不符", side, item.name));
                }
                files.insert(item.name.clone(), content);
            }
            Ok(files)
        };
        let snapshot = read(SIDES[0], &record.restored)?;
        let current = read(SIDES[1], &record.returned)?;
        let pair = Pair {
            snapshot,
            current,
            origin_known: record.origin_known,
            revision: digest(&raw),
        };
        if limited(&path, MAX_MANIFEST)? != raw {
            return Err("核对过程中槽位清单被改动".into());
        }
        Ok(Self {
            record,
            pair,
            bytes,
        })
    }
    fn summary(&self) -> Value {
        json!({"ok":true,"retained":true,"read_only":true,"rehearsal_only":true,"loaded_in_game":false,
            "format":FORMAT,"revision":self.pair.revision,"slot":self.record.slot,"snapshot_id":self.record.snapshot_id,
            "origin_known":self.pair.origin_known,"restored":self.pair.snapshot.len(),"returned":self.pair.current.len(),
            "bytes":self.bytes})
    }
}

pub(crate) fn open(folder: &Path) -> Result<Value> {
    Ok(Archive::read(folder)?.summary())
}

fn compare(folder: &Path, revision: &str, file: Option<&str>) -> Result<Value> {
    let archive = Archive::read(folder)?;
    if archive.pair.revision != revision {
        return Err("槽位副本已变化，请重新选择目录".into());
    }
    let mut result = archive.pair.describe(file)?;
    if Archive::read(folder)?.pair.revision != revision {
        return Err("对照期间副本发生变化".into());
    }
    result
        .as_object_mut()
        .unwrap()
        .extend(archive.summary().as_object().unwrap().clone());
    result["can_rehearse"] = json!(false);
    result["profile"] = Value::Null;
    Ok(result)
}

#[tauri::command(async)]
pub(crate) fn review_retained_snapshot(revision: String, file: Option<String>) -> Value {
    super::super::answer(
        crate::save_project::archive::chosen(&revision)
            .and_then(|folder| compare(&folder, &revision, file.as_deref())),
    )
}

// No input path from the renderer. Only the selected snapshot, slot and
// revision can enter this branch. The application controls the output root.
pub(super) fn retain(
    root: &Path,
    roots: &[PathBuf],
    slot: &str,
    profile: &str,
    id: &str,
    revision: &str,
    output: &Path,
) -> Result<Value> {
    let pair = read_pair(root, roots, slot, profile, id)?;
    if pair.revision != revision {
        return Err("快照或槽位已更新，请重新对照".into());
    }
    let record = Record::from_pair(slot, id, &pair)?;
    record.check()?;
    let bytes = serde_json::to_vec_pretty(&record).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_MANIFEST {
        return Err("槽位副本清单超过 1 MB".into());
    }
    let mut excluded = roots.to_vec();
    excluded.push(root.to_owned());
    if let Some(game) = crate::local_data::file_root() {
        excluded.push(game);
    }
    let stage = copy_output::stage(&excluded, output, ".snapshot-")?;
    let mut result = rehearsal(&pair, |side, files| {
        let dir = stage.path().join(SIDES[side]).join(slot);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        for (name, data) in files {
            copy_output::verified_file(&dir.join(name), data)?;
        }
        Ok(())
    })?;
    copy_output::verified_file(&stage.path().join(MANIFEST), &bytes)?;
    let loaded = Archive::read(stage.path())?;
    if loaded.record != record
        || loaded.pair.snapshot != pair.snapshot
        || loaded.pair.current != pair.current
        || read_pair(root, roots, slot, profile, id)?.revision != revision
    {
        return Err("演练副本回读不一致或原档已变化，未发布目录".into());
    }
    let folder = copy_output::finish(stage, output, "snapshot-pair")?;
    result["slot"] = json!(slot);
    result["profile"] = json!(profile);
    result["snapshot_id"] = json!(id);
    result["archive"] = loaded.summary();
    result["archive"]["path"] = json!(folder);
    Ok(result)
}

#[cfg(test)]
#[path = "snapshot_pair_tests.rs"]
mod tests;
