//! Batch changes to an isolated copy of the selected save. Never fall back
//! to live slot numbers or silently skip a missing or ambiguous identifier.
use super::{
    copy_output::{finish, stage, verified_file},
    save_map::{grid_file, stable_file},
    save_snapshots::digest,
    save_table, save_tables,
};
#[cfg(test)]
use super::{read_u32_at, SAVE_MAGICS, SAVE_VERSION};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, String>;
const FORMAT: &str = "ctw-inventory-copy/1";
pub(super) const MAX: i64 = 2_000_000_000;
const LIMIT: usize = 10000;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Source {
    profile: String,
    slot: String,
    file: String,
    sha256: String,
}
impl Source {
    pub(super) fn selected(world: &crate::save_map::Selected) -> Self {
        Self {
            profile: world.profile.clone(),
            slot: world.slot.clone(),
            file: world.file.clone(),
            sha256: world.sha256.clone(),
        }
    }
    /// For replay on verified bytes only. This identity has no resolvable slot.
    pub(super) fn retained(file: &str, sha256: &str) -> Self {
        Self {
            profile: String::new(),
            slot: String::new(),
            file: file.into(),
            sha256: sha256.into(),
        }
    }

    pub(super) fn file(&self) -> &str {
        &self.file
    }
    pub(super) fn sha256(&self) -> &str {
        &self.sha256
    }
    pub(super) fn read(&self, roots: &[PathBuf]) -> Result<Vec<u8>> {
        let path = self.path(roots)?;
        let data = stable_file(&path).ok_or("存档读取期间发生变化，请重新选择槽位")?;
        if digest(&data) != self.sha256 {
            return Err("存档内容已变化，请重新读取后再预览".into());
        }
        save_tables::check(&data, Some(&self.file))?;
        Ok(data)
    }
    pub(super) fn path(&self, roots: &[PathBuf]) -> Result<PathBuf> {
        grid_file(roots, &self.profile, &self.slot, &self.file)
    }

    /// Both observations are bound to one selected world and its own neighbor.
    /// The order is .bak, .sav. A matching header does not establish history.
    pub(crate) fn with_adjacent<T>(
        &self,
        roots: &[PathBuf],
        inspect: impl FnOnce(&[u8], &[u8]) -> Result<T>,
    ) -> Result<T> {
        let current = self.read(roots)?;
        let backup = crate::save_structures::backup_path(&self.path(roots)?)?;
        let meta = std::fs::symlink_metadata(&backup).map_err(|e| e.to_string())?;
        let read =
            || crate::save_map::checked_bytes(&backup, meta.len(), crate::file_modified_ms(&meta));
        let previous = read()?;
        if previous.get(..8) != current.get(..8) {
            return Err("备份版本或世界编号与所选存档不同".into());
        }
        crate::save_tables::check(&previous, Some(&self.file))?;
        let dimensions = |bytes: &[u8]| {
            ctw_structure::save_map::decode(bytes)
                .map(|m| (m.width, m.height))
                .map_err(str::to_owned)
        };
        if dimensions(&previous)? != dimensions(&current)? {
            return Err("备份与当前地图的尺寸不同".into());
        }
        let result = inspect(&previous, &current)?;
        if self.read(roots)? != current || read()? != previous {
            return Err("核对期间存档或备份发生变化，请重新读取".into());
        }
        Ok(result)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Change {
    pub(super) id: String,
    pub(super) before: i64,
    pub(super) after: i64,
}

/// A quick-list entry is identified by its saved ID, never a live slot.
/// Lock preferences are checked for staleness but are not encoded in a save.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Target {
    id: String,
    qty: i64,
    lock: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct QuickScope {
    all: bool,
    #[serde(default)]
    minimum: bool,
    entries: Vec<Target>,
}

impl QuickScope {
    fn check_config(&self, config: &Value) -> Result<()> {
        let items = config["item_quick_settings"]
            .as_object()
            .ok_or("找不到常用清单，请刷新")?;
        if !(1..=crate::ITEM_QUICK_LIMIT).contains(&self.entries.len())
            || items.len() > crate::ITEM_QUICK_LIMIT
            || self.all && items.len() != self.entries.len()
        {
            return Err("清单数量或选择范围已变化，请刷新".into());
        }
        let mut available = BTreeMap::new();
        for (id, item) in items {
            if id.trim() != id
                || id.is_empty()
                || id.chars().count() > 160
                || !item.is_object()
                || available.insert(id.to_ascii_lowercase(), item).is_some()
            {
                return Err("常用清单包含重名或无效的物品".into());
            }
        }
        for t in &self.entries {
            let item = available
                .remove(&t.id.to_ascii_lowercase())
                .ok_or("常用清单缺项或存在重复选择")?;
            let locked = match item.get("lock") {
                Some(v) => v.as_bool().ok_or("常用物品锁定设置无效")?,
                None => false,
            };
            if !(0..=99999).contains(&t.qty)
                || item["qty"].as_i64() != Some(t.qty)
                || locked != t.lock
            {
                return Err(format!("{} 的数量或锁定设置已变化，请刷新并重新选择", t.id));
            }
        }
        Ok(())
    }

    fn validate(&self, bytes: &[u8], changes: &[Change], config: &Value) -> Result<()> {
        self.check_config(config)?;
        let mut required = self
            .entries
            .iter()
            .map(|row| (row.id.to_ascii_lowercase(), row.qty))
            .collect::<BTreeMap<_, _>>();
        let mut expected = Vec::new();
        for row in save_table(bytes, false)? {
            if let Some(qty) = required.remove(&row.id.to_ascii_lowercase()) {
                if !(0..=MAX).contains(&row.value) {
                    return Err(format!("{} 在原档中的库存数量超出范围", row.id));
                }
                let qty = if self.minimum {
                    qty.max(row.value)
                } else {
                    qty
                };
                if row.value != qty {
                    expected.push(Change {
                        id: row.id,
                        before: row.value,
                        after: qty,
                    });
                }
            }
        }
        if !required.is_empty() {
            return Err("原存档缺少清单中的物品，未部分套用".into());
        }
        if expected != changes {
            return Err("库存差异与所选常用目标不一致，请重新读取".into());
        }
        Ok(())
    }
}

struct Review {
    revision: String,
    document: Value,
    copy: Vec<u8>,
    // Derived from the re-read counts. Keep existing portable manifests valid.
    impact: Value,
}
impl Review {
    fn run(roots: &[PathBuf], source: &Source, changes: &[Change]) -> Result<Self> {
        Self::prepare(source.read(roots)?, source, changes)
    }
    fn checked(
        roots: &[PathBuf],
        source: &Source,
        changes: &[Change],
        quick: Option<&QuickScope>,
    ) -> Result<Self> {
        let Some(scope) = quick else {
            return Self::run(roots, source, changes);
        };
        let bytes = source.read(roots)?;
        scope.validate(&bytes, changes, &crate::read_config_for_write()?)?;
        let mut review = Self::prepare(bytes, source, changes)?;
        // A preview for the whole list is not a preview for selected items
        // even when their final quantities happen to be the same.
        review.revision =
            digest(&serde_json::to_vec(&(&review.revision, scope)).map_err(|e| e.to_string())?);
        Ok(review)
    }
    fn prepare(mut copy: Vec<u8>, source: &Source, changes: &[Change]) -> Result<Self> {
        if !(1..=LIMIT).contains(&changes.len()) {
            return Err("请选择有变化的库存条目，最多 10000 项".into());
        }
        let mut targets = BTreeMap::new();
        for row in changes {
            if row.id.is_empty()
                || row.id.len() > 511
                || row.id.trim() != row.id
                || row.before == row.after
                || !(0..=MAX).contains(&row.before)
                || !(0..=MAX).contains(&row.after)
            {
                return Err("库存条目或数量无效，请移除未变化的行并核对 0 至 20 亿的范围".into());
            }
            if targets.insert(row.id.to_ascii_lowercase(), row).is_some() {
                return Err(format!("同一物品重复选择：{}", row.id));
            }
        }
        let secondary = save_tables::secondary(&copy);
        let journal = secondary
            .then(|| ctw_structure::quest_log::parse(&copy))
            .transpose()?;
        let rows = save_table(&copy, false)?;
        let mut entries = Vec::with_capacity(changes.len());
        let mut offsets = Vec::with_capacity(changes.len());
        let mut planned = Vec::with_capacity(rows.len());
        let mut seen = std::collections::BTreeSet::new();
        for row in &rows {
            let id = row.id.to_ascii_lowercase();
            if !seen.insert(id.clone()) {
                return Err(format!("库存有重名条目：{}", row.id));
            }
            if let Some(target) = targets.remove(&id) {
                if row.value != target.before {
                    return Err(format!("{} 的原数量已变更，请重新读取", row.id));
                }
                planned.push(target.after);
                offsets.push((row.payload, row.value as i32, target.after as i32));
                entries.push(Change {
                    id: row.id.clone(),
                    before: row.value,
                    after: target.after,
                });
            } else {
                planned.push(row.value)
            }
        }
        if let Some((_, missing)) = targets.first_key_value() {
            return Err(format!("本份存档中没有 {}，整批未执行", missing.id));
        }
        // All edits have been validated. Only the four bytes for a selected
        // quantity may differ, including when the old or new quantity is zero.
        for &(at, _, after) in &offsets {
            copy[at..at + 4].copy_from_slice(&after.to_le_bytes());
        }
        let verified = save_table(&copy, false)?;
        if verified.len() != rows.len()
            || verified
                .iter()
                .zip(&rows)
                .zip(&planned)
                .any(|((b, a), n)| b.id != a.id || b.payload != a.payload || b.value != *n)
        {
            return Err("副本库存回读不一致，已停止导出".into());
        }
        if let Some(original) = journal {
            save_tables::check(&copy, Some(source.file()))?;
            if ctw_structure::quest_log::parse(&copy)? != original {
                return Err("库存副本不应改变第二世界的任务记录".into());
            }
        }
        let mut increased = 0usize;
        let mut decreased = 0usize;
        let mut zeroed = 0usize;
        let mut activated = 0usize;
        let mut added = 0i64;
        let mut removed = 0i64;
        for (a, b) in rows.iter().zip(&verified) {
            if b.value > a.value {
                increased += 1;
                added += b.value - a.value;
                activated += usize::from(a.value == 0);
            } else if b.value < a.value {
                decreased += 1;
                removed += a.value - b.value;
                zeroed += usize::from(b.value == 0);
            }
        }
        let impact = json!({"increased":increased,"decreased":decreased,"zeroed":zeroed,
            "activated":activated,"added":added,"removed":removed,"unchanged":rows.len()-entries.len()});
        let candidate = digest(&copy);
        for &(at, before, _) in &offsets {
            copy[at..at + 4].copy_from_slice(&before.to_le_bytes());
        }
        if digest(&copy) != source.sha256 {
            return Err("副本回退不能还原原文件".into());
        }
        for &(at, _, after) in &offsets {
            copy[at..at + 4].copy_from_slice(&after.to_le_bytes());
        }
        let document = json!({"format":FORMAT,"file":source.file,"source_sha256":source.sha256,
            "copy_sha256":candidate,"total":rows.len(),"changed":entries.len(),"entries":entries});
        let revision =
            digest(&serde_json::to_vec(&(source, &document)).map_err(|e| e.to_string())?);
        Ok(Self {
            revision,
            document,
            copy,
            impact,
        })
    }
    fn preview(&self) -> Value {
        json!({"ok":true,"revision":self.revision,"project":self.document,"read_only":true,
            "verified_rollback":true,"impact":self.impact})
    }
}

pub(crate) fn reviewed_document(
    bytes: &[u8],
    source: &Source,
    changes: &[Change],
) -> Result<Value> {
    Ok(Review::prepare(bytes.to_vec(), source, changes)?.document)
}

/// Apply the complete stock balance of a resident's reviewed loadout. A swap
/// of two owned accessories requires no inventory entries.
pub(super) fn balanced_copy(bytes: &[u8], source: &Source, changes: &[Change]) -> Result<Vec<u8>> {
    if digest(bytes) != source.sha256 {
        return Err("装备库存与所选文件不符".into());
    }
    if changes.is_empty() {
        return Ok(bytes.to_vec());
    }
    Ok(Review::prepare(bytes.to_vec(), source, changes)?.copy)
}

pub(super) fn recover_project(bytes: &[u8], source: &Source, doc: &Value) -> Result<Vec<u8>> {
    let entries: Vec<Change> =
        serde_json::from_value(doc["entries"].clone()).map_err(|_| "库存副本清单格式错误")?;
    let checked = Review::prepare(bytes.to_vec(), source, &entries)?;
    if *doc != checked.document {
        return Err("库存清单来源、数量或副本摘要不一致".into());
    }
    Ok(checked.copy)
}

pub(crate) fn publish(
    roots: &[PathBuf],
    output: &Path,
    source: &Source,
    changes: &[Change],
    revision: &str,
    quick: Option<&QuickScope>,
    keep_original: bool,
) -> Result<Value> {
    let review = Review::checked(roots, source, changes, quick)?;
    if review.revision != revision {
        return Err("目标或数量与上次预览不符，请重新预览".into());
    }
    let temp = stage(roots, output, ".inventory-")?;
    let project = serde_json::to_vec_pretty(&review.document).map_err(|e| e.to_string())?;
    let kind = crate::save_project::archive::Standalone::Inventory;
    verified_file(&temp.path().join(kind.manifest()), &project)?;
    verified_file(&temp.path().join(&source.file), &review.copy)?;
    if keep_original {
        kind.retain(temp.path(), &source.file, &source.read(roots)?)?;
    }
    // A source can change during export. Stop before publication in that case.
    source.read(roots)?;
    if let Some(scope) = quick {
        scope.check_config(&crate::read_config_for_write()?)?;
    }
    let path = finish(temp, output, "inventory")?;
    Ok(
        json!({"ok":true,"read_only":true,"verified_rollback":true,"revision":review.revision,
        "changed":review.document["changed"],"source_sha256":source.sha256,
        "copy_sha256":review.document["copy_sha256"],"save_path":path.join(&source.file),
        "project_path":path.join(kind.manifest()),
        "original_path":keep_original.then(|| path.join(crate::save_project::archive::BASE).join(&source.file))}),
    )
}
fn failed(error: String) -> Value {
    json!({"ok":false,"error":error})
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn preview_inventory_copy(
    source: Source,
    changes: Vec<Change>,
    quick: Option<QuickScope>,
) -> Value {
    Review::checked(&super::save_roots(), &source, &changes, quick.as_ref())
        .map(|r| r.preview())
        .unwrap_or_else(failed)
}
#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn export_inventory_copy(
    source: Source,
    changes: Vec<Change>,
    revision: String,
    quick: Option<QuickScope>,
    keep_original: Option<bool>,
) -> Value {
    super::reports::output_dir("inventory_copies")
        .and_then(|output| {
            publish(
                &super::save_roots(),
                &output,
                &source,
                &changes,
                &revision,
                quick.as_ref(),
                keep_original.unwrap_or(false),
            )
        })
        .unwrap_or_else(failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    fn change(id: &str, before: i64, after: i64) -> Change {
        Change {
            id: id.into(),
            before,
            after,
        }
    }
    fn source(root: &Path) -> Source {
        Source {
            profile: root.to_string_lossy().into_owned(),
            slot: "slot2".into(),
            file: "game1.sav".into(),
            sha256: digest(&fs::read(root.join("slot2/game1.sav")).unwrap()),
        }
    }
    fn setup(duplicate: bool) -> (tempfile::TempDir, Vec<PathBuf>, Source) {
        let tmp = tempfile::tempdir().unwrap();
        let roots = vec![tmp.path().join("one"), tmp.path().join("two")];
        let mut bytes = SAVE_MAGICS[0].to_le_bytes().to_vec();
        bytes.extend(SAVE_VERSION.to_le_bytes());
        bytes.extend(60u32.to_le_bytes());
        for i in 0..60_i32 {
            let id = match i {
                0 => "dirt".to_owned(),
                1 if duplicate => "DIRT".to_owned(),
                _ => format!("item_{i}"),
            };
            bytes.extend((id.len() as u32 + 1).to_le_bytes());
            bytes.extend(id.as_bytes());
            bytes.push(0);
            bytes.extend(i.to_le_bytes());
            bytes.extend([172; 10]);
        }
        bytes.extend(b"other save fields");
        for root in &roots {
            fs::create_dir_all(root.join("slot2")).unwrap();
            fs::write(root.join("slot2/game1.sav"), &bytes).unwrap();
        }
        let input = source(&roots[0]);
        (tmp, roots, input)
    }
    #[test]
    fn quick_list_requires_exact_scope_and_includes_unchanged_items_in_identity() {
        let (_tmp, roots, input) = setup(false);
        let bytes = input.read(&roots).unwrap();
        let config = json!({"item_quick_settings":{"DIRT":{"qty":18,"lock":true},"item_3":{"qty":0},"item_4":{"qty":4}}});
        let mut scope = QuickScope {
            all: true,
            minimum: false,
            entries: vec![
                Target {
                    id: "dirt".into(),
                    qty: 18,
                    lock: true,
                },
                Target {
                    id: "item_3".into(),
                    qty: 0,
                    lock: false,
                },
                Target {
                    id: "item_4".into(),
                    qty: 4,
                    lock: false,
                },
            ],
        };
        let expected = vec![change("dirt", 0, 18), change("item_3", 3, 0)];
        scope.validate(&bytes, &expected, &config).unwrap();
        let mut minimum = scope.clone();
        minimum.minimum = true;
        minimum.validate(&bytes, &expected[..1], &config).unwrap();
        assert!(minimum.validate(&bytes, &expected, &config).is_err());
        assert!(minimum.validate(&bytes, &[], &config).is_err());
        let mut updated = config.clone();
        updated["item_quick_settings"]["item_3"]["qty"] = json!(1);
        assert!(minimum.validate(&bytes, &expected[..1], &updated).is_err());
        // Even a target below the current stock remains part of the scope.
        let mut missing = minimum.clone();
        missing.entries.remove(1);
        assert!(missing.validate(&bytes, &expected[..1], &config).is_err());
        minimum.all = false;
        minimum.entries = vec![minimum.entries[1].clone()];
        minimum.validate(&bytes, &[], &config).unwrap();
        assert!(minimum.validate(&bytes, &expected[1..], &config).is_err());
        assert!(scope.validate(&bytes, &expected[..1], &config).is_err());
        assert!(scope
            .validate(
                &bytes,
                &[change("dirt", 0, 7), expected[1].clone()],
                &config
            )
            .is_err());
        let mut extra = expected.clone();
        extra.push(change("item_5", 5, 3));
        assert!(scope.validate(&bytes, &extra, &config).is_err());
        for key in ["qty", "lock"] {
            let mut stale = config.clone();
            stale["item_quick_settings"]["item_4"][key] =
                if key == "qty" { json!(0) } else { json!(true) };
            assert!(scope.validate(&bytes, &expected, &stale).is_err());
        }
        let mut repeated = config.clone();
        repeated["item_quick_settings"]["dirt"] = json!({"qty":0});
        assert!(scope.validate(&bytes, &expected, &repeated).is_err());
        scope.entries.truncate(1);
        assert!(scope.validate(&bytes, &expected[..1], &config).is_err());
        scope.all = false;
        scope.validate(&bytes, &expected[..1], &config).unwrap();
        assert!(scope.validate(&bytes, &expected, &config).is_err());
        let mut missing = config.clone();
        missing["item_quick_settings"]["unavailable"] = json!({"qty":1});
        scope.entries.push(Target {
            id: "unavailable".into(),
            qty: 1,
            lock: false,
        });
        assert!(scope.validate(&bytes, &expected[..1], &missing).is_err());
        scope.entries[1] = scope.entries[0].clone();
        assert!(scope.validate(&bytes, &expected[..1], &config).is_err());
        assert_eq!(input.read(&roots).unwrap(), bytes);
    }

    #[test]
    fn whole_inventory_round_trip_keeps_non_quantity_fields_unchanged() {
        let (_tmp, roots, input) = setup(false);
        let bytes = input.read(&roots).unwrap();
        let all = save_table(&bytes, false)
            .unwrap()
            .iter()
            .map(|r| change(&r.id, r.value, 321))
            .collect::<Vec<_>>();
        let reviewed = Review::run(&roots, &input, &all).unwrap();
        assert_eq!(reviewed.document["changed"], 60);
        assert_eq!(reviewed.document["total"], 60);
        let mut restored = reviewed.copy;
        let actual = save_table(&restored, false).unwrap();
        for (r, item) in actual.iter().zip(&all) {
            assert_eq!(r.value, 321);
            restored[r.payload..r.payload + 4].copy_from_slice(&(item.before as u32).to_le_bytes());
        }
        assert_eq!(restored, bytes);
    }

    #[test]
    fn changes_only_selected_bytes_and_reverses_in_any_order() {
        let (tmp, roots, input) = setup(false);
        let steps = [
            change("item_59", 59, MAX),
            change("DIRT", 0, 127),
            change("item_31", 31, 0),
        ];
        let review = Review::run(&roots, &input, &steps).unwrap();
        assert_eq!(
            review.preview()["impact"],
            json!({"increased":2,"decreased":1,"activated":1,
            "zeroed":1,"added":MAX-59+127,"removed":31,"unchanged":57})
        );
        let path = roots[0].join("slot2/game1.sav");
        let original = fs::read(&path).unwrap();
        let mut expected = original.clone();
        let rows = save_table(&expected, false).unwrap();
        for (i, n) in [(0, 127_i32), (31, 0), (59, MAX as i32)] {
            let at = rows[i].payload;
            expected[at..at + 4].copy_from_slice(&n.to_le_bytes());
        }
        assert_eq!(expected, review.copy);
        assert_eq!(review.document["entries"][0]["id"], "dirt");
        let folder = tmp.path().join("out");
        let mut reverse_order = steps.clone();
        reverse_order.reverse();
        for _ in 0..2 {
            let result = publish(
                &roots,
                &folder,
                &input,
                &reverse_order,
                &review.revision,
                None,
                false,
            )
            .unwrap();
            let bytes = fs::read(result["save_path"].as_str().unwrap()).unwrap();
            assert_eq!(bytes, expected);
            let document = fs::read_to_string(result["project_path"].as_str().unwrap()).unwrap();
            assert!(!document.contains("profile") && !document.contains("slot2"));
            assert_eq!(
                serde_json::from_str::<Value>(&document).unwrap(),
                review.document
            );
        }
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
        assert_eq!(fs::read(&path).unwrap(), original);
        let inverted = steps
            .iter()
            .map(|r| change(&r.id, r.after, r.before))
            .collect::<Vec<_>>();
        fs::write(roots[1].join("slot2/game1.sav"), &expected).unwrap();
        let reverted = Review::run(&roots, &source(&roots[1]), &inverted).unwrap();
        assert_eq!(original, reverted.copy);
    }
    #[test]
    fn rejects_missing_duplicate_noop_or_invalid_quantity_as_a_whole() {
        let (_tmp, roots, input) = setup(false);
        let base = change("dirt", 0, 1);
        for bad in [
            change("DIRT", 0, 1),
            change("missing", 0, 1),
            change("item_1", 2, 0),
            change("item_2", 2, 2),
            change("item_1", 1, MAX + 1),
            change("item_1", 1, -1),
            change(" item_1", 1, 0),
        ] {
            assert!(Review::run(&roots, &input, &[base.clone(), bad]).is_err());
        }
        assert!(Review::run(&roots, &input, &[]).is_err());
        assert!(Review::run(&roots, &input, &vec![base.clone(); LIMIT + 1]).is_err());
        let (_tmp, roots, input) = setup(true);
        assert!(Review::run(&roots, &input, &[base]).is_err());
    }
    #[test]
    fn rejects_other_profile_changed_target_stale_source_or_output_in_save_tree() {
        let (tmp, roots, input) = setup(false);
        let set = [change("dirt", 0, 1)];
        let revision = Review::run(&roots, &input, &set).unwrap().revision;
        let output = tmp.path().join("outside");
        let attempt =
            |s: &Source, c: &[Change], p: &Path| publish(&roots, p, s, c, &revision, None, false);
        assert!(attempt(&source(&roots[1]), &set, &output).is_err());
        assert!(attempt(&input, &[change("dirt", 0, 2)], &output).is_err());
        assert!(attempt(&input, &set, &roots[1].join("bad")).is_err());
        assert!(!roots[1].join("bad").exists());
        let mut invalid = input.clone();
        invalid.file = "../slot2/game1.sav".into();
        assert!(attempt(&invalid, &set, &output).is_err());
        let file = roots[0].join("slot2/game1.sav");
        let mut data = fs::read(&file).unwrap();
        data.push(1);
        fs::write(&file, data).unwrap();
        assert!(attempt(&input, &set, &output).is_err());
        assert!(!output.exists());
    }
    #[test]
    fn technology_distributions_when_requested() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        let mut distribution = BTreeMap::new();
        let mut sizes = BTreeMap::new();
        let mut samples = Vec::new();
        for file in crate::save_map::paths(&crate::save_roots()) {
            let bytes = stable_file(&file).unwrap();
            if read_u32_at(&bytes, 4) != Some(SAVE_VERSION) {
                continue;
            }
            let rows = save_table(&bytes, true).unwrap();
            *sizes.entry(rows.len()).or_insert(0usize) += 1;
            for row in rows {
                let category = if row.progress == 0.0 {
                    "zero"
                } else if row.progress == 1.0 {
                    "one"
                } else {
                    "between"
                };
                *distribution.entry((row.value, category)).or_insert(0usize) += 1;
                if samples.len() < 4 {
                    samples.push((row.id, row.value, row.progress));
                }
            }
        }
        eprintln!("technology sources: {sizes:?} counts={distribution:?} sample={samples:?}");
    }

    #[test]
    fn installed_whole_inventory_copies_when_requested() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        let _fixtures = crate::test_saves::isolated();
        let roots = crate::save_roots();
        let temp = tempfile::tempdir().unwrap();
        let output = temp.path().join("inventory");
        let (mut worlds, mut total, mut removed, mut increased) = (0, 0, 0, 0);
        for file in crate::save_map::paths(&roots) {
            let bytes = stable_file(&file).unwrap();
            if crate::read_u32_at(&bytes, 4) != Some(crate::SAVE_VERSION) {
                continue;
            }
            let folder = file.parent().unwrap();
            let input = Source {
                profile: folder.parent().unwrap().to_str().unwrap().to_owned(),
                slot: folder.file_name().unwrap().to_str().unwrap().to_owned(),
                file: file.file_name().unwrap().to_str().unwrap().to_owned(),
                sha256: digest(&bytes),
            };
            let original = save_table(&bytes, false).unwrap();
            let mut expected = bytes.clone();
            let mut changes = Vec::with_capacity(original.len());
            for row in &original {
                let target = if row.value == 0 {
                    increased += 1;
                    1
                } else {
                    removed += 1;
                    0
                };
                changes.push(change(&row.id, row.value, target));
                expected[row.payload..row.payload + 4]
                    .copy_from_slice(&(target as i32).to_le_bytes());
            }
            // A whole selection can be sorted by the UI. Stored entries
            // and the exported bytes must still follow on-disk order.
            changes.reverse();
            let review = Review::run(&roots, &input, &changes).unwrap();
            assert_eq!(review.document["changed"], original.len());
            let result = publish(
                &roots,
                &output,
                &input,
                &changes,
                &review.revision,
                None,
                false,
            )
            .unwrap();
            let doc: Value = serde_json::from_slice(
                &fs::read(result["project_path"].as_str().unwrap()).unwrap(),
            )
            .unwrap();
            let actual = fs::read(result["save_path"].as_str().unwrap()).unwrap();
            assert_eq!(actual, expected);
            assert_eq!(doc["copy_sha256"], digest(&actual));
            assert_eq!(recover_project(&bytes, &input, &doc).unwrap(), actual);
            assert_eq!(
                ctw_structure::quest_log::parse(&bytes).unwrap(),
                ctw_structure::quest_log::parse(&actual).unwrap()
            );
            assert_eq!(
                ctw_structure::save_map::decode_environment(&bytes).unwrap(),
                ctw_structure::save_map::decode_environment(&actual).unwrap()
            );
            assert_eq!(stable_file(&file).unwrap(), bytes);
            worlds += 1;
            total += original.len();
        }
        assert!(worlds > 0 && total == removed + increased);
        eprintln!("full inventory: {worlds} worlds, {total} entries, {removed} cleared, {increased} zero to one");
    }

    #[test]
    fn installed_inventory_copies_when_requested() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        let _fixtures = crate::test_saves::isolated();
        let roots = crate::save_roots();
        let temp = tempfile::tempdir().unwrap();
        let output = temp.path().join("reports");
        let mut counts = (0, 0, 0, 0);
        for root in &roots {
            let Ok(folders) = fs::read_dir(root) else {
                continue;
            };
            for f in folders.flatten() {
                let slot = f.file_name().to_string_lossy().into_owned();
                if !crate::save_snapshots::valid_slot(&slot) {
                    continue;
                }
                let Ok(file) = crate::save_snapshots::game_file(&f.path()) else {
                    continue;
                };
                let before = stable_file(&file).unwrap();
                let input = Source {
                    profile: root.to_string_lossy().into_owned(),
                    slot,
                    file: file.file_name().unwrap().to_string_lossy().into_owned(),
                    sha256: digest(&before),
                };
                let Ok(entries) = save_table(&before, false) else {
                    counts.3 += 1;
                    continue;
                };
                let mut steps = Vec::new();
                for (i, row) in entries.iter().enumerate() {
                    if i == 0 || i == entries.len() / 2 || i + 1 == entries.len() {
                        steps.push(change(
                            &row.id,
                            row.value,
                            if row.value == 0 { 1 } else { 0 },
                        ));
                    }
                }
                let review = Review::run(&roots, &input, &steps).unwrap();
                let result = publish(
                    &roots,
                    &output,
                    &input,
                    &steps,
                    &review.revision,
                    None,
                    false,
                )
                .unwrap();
                let mut copy = fs::read(result["save_path"].as_str().unwrap()).unwrap();
                let modified = save_table(&copy, false).unwrap();
                for (old, new) in entries.iter().zip(modified) {
                    assert_eq!(old.id, new.id);
                    let wanted = steps.iter().find(|s| s.id == old.id);
                    assert_eq!(new.value, wanted.map(|s| s.after).unwrap_or(old.value));
                    if wanted.is_some() {
                        copy[old.payload..old.payload + 4]
                            .copy_from_slice(&(old.value as i32).to_le_bytes());
                    }
                }
                assert_eq!(digest(&copy), input.sha256);
                assert_eq!(digest(&std::fs::read(&file).unwrap()), input.sha256);
                counts.0 += 1;
                counts.1 += steps.len();
                counts.2 += entries.len() - steps.len();
            }
        }
        eprintln!(
            "inventory copies: slots={}, changes={}, untouched={}, unrecognized={}",
            counts.0, counts.1, counts.2, counts.3
        );
        assert!(counts.0 > 0);
    }
}
