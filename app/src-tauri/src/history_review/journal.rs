//! Only re-entry comparisons survive a restart. Never serialize a HistoryRecord,
//! its execution payloads, a raw address, or an entire training row.
use crate::{HistoryEntry, HistoryRecord};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
};
type Result<T> = std::result::Result<T, String>;
const LIMIT: usize = 32 * 1024 * 1024;
const MAX_ID: u64 = 9_007_199_254_740_991;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    version: u8,
    entries: Vec<Entry>,
    checksum: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    view: HistoryEntry,
    comparison: Value,
    details: Vec<Value>,
}

#[derive(Deserialize, Serialize)]
struct Training {
    name: String,
    gender: i32,
    skills_after: BTreeMap<String, f64>,
    equipment_after: BTreeMap<String, i32>,
}

fn session(pid: u32, base: u32) -> String {
    crate::sha256_hex(format!("ctw-reentry/1/{pid}/{base}").as_bytes())
}

pub(crate) fn previous(target: &Value) -> bool {
    target.get("origin_hash").is_some()
}

fn origin(target: &Value) -> Result<String> {
    if let Some(hash) = target["origin_hash"].as_str() {
        if hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Ok(hash.to_owned());
        }
        return Err("跨会话来源标识无效".into());
    }
    let number = |k: &str| {
        target[k]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|&n| n != 0)
            .ok_or("缺少操作时的游戏标识")
    };
    Ok(session(number("source_pid")?, number("source_base")?))
}

pub(crate) fn same_source(target: &Value, pid: u32, base: u32) -> Result<bool> {
    super::validate_reentry_target(target)?;
    if previous(target) {
        return Ok(origin(target)? == session(pid, base));
    }
    let old_pid = target["source_pid"]
        .as_u64()
        .filter(|&n| n > 0)
        .ok_or("操作记录缺少原游戏进程标识")?;
    let old_base = target["source_base"]
        .as_u64()
        .filter(|&n| n > 0)
        .ok_or("操作记录缺少原游戏模块标识")?;
    Ok(crate::same_game_process(old_pid, old_base, pid, base))
}

/// Compare a runtime row against both the process and the world identity.
/// The command path uses `same_source` first and lets the specific comparison
/// module validate its own world key. This stricter helper is also available to
/// offline callers that already have the current world's identity.
pub(crate) fn same_source_in_world(
    target: &Value,
    pid: u32,
    base: u32,
    world_key: &str,
) -> Result<bool> {
    if !same_source(target, pid, base)? {
        return Ok(false);
    }
    // A target can carry the on-disk save identity and the in-memory world
    // session together.  They are different identifiers, so selecting
    // `save_key` unconditionally makes a valid world-session check fail.
    // Resolve the field from the shape of the current identity and require
    // that matching field to be present in the target.
    let expected = if super::valid_save_key(world_key) {
        target["save_key"].as_str().ok_or("复核记录缺少存档身份")?
    } else if super::valid_world_session(world_key) {
        target["world_session"]
            .as_str()
            .ok_or("复核记录缺少世界会话标识")?
    } else {
        return Err("当前世界会话标识格式无效".into());
    };
    Ok(expected == world_key)
}

fn project(view: &HistoryEntry) -> Result<Value> {
    let t = view.target.as_ref().ok_or("缺少复核快照")?;
    let key = || {
        t["save_key"]
            .as_str()
            .filter(|key| super::valid_save_key(key))
            .ok_or("复核快照缺少存档身份")
    };
    let undo = match view.verification_state.as_deref() {
        Some("reentry_confirmed") => view
            .review
            .as_ref()
            .and_then(|r| r["was_undo"].as_bool())
            .ok_or("缺少复核方向")?,
        _ => super::review_direction(view)?,
    };
    let mut compact = match view.kind.as_str() {
        "gold" => {
            super::target_number(view, "value", undo)?;
            json!({"value":t["value"]})
        }
        "item" => {
            super::target_number(view, "qty", undo)?;
            let name = t["name_en"]
                .as_str()
                .filter(|s| !s.trim().is_empty() && s.chars().count() <= 160)
                .ok_or("复核记录缺少物品编号")?;
            json!({"name_en":name,"qty":t["qty"]})
        }
        "shop" => {
            let (name, price, qty) = crate::parse_shop_history(t)?;
            json!({"name_en":name,"price":price,"qty":qty})
        }
        "item_quick" | "item_selection" | "item_all" => {
            let limit = if view.kind == "item_quick" {
                crate::ITEM_QUICK_LIMIT
            } else {
                crate::ITEM_BATCH_HISTORY_LIMIT
            };
            let rows = crate::parse_item_batch_with_limit(t, limit)?;
            json!({"items":rows.into_iter().map(|(name,qty)|json!({"name_en":name,"qty":qty})).collect::<Vec<_>>()})
        }
        "dwarf" | "heal" | "backpack" => {
            let samples: Vec<crate::dwarf_review::Sample> =
                serde_json::from_value(t["samples"].clone()).map_err(|_| "居民复核内容不完整")?;
            if samples.is_empty() || samples.len() > 2048 {
                return Err("居民复核数量无效".into());
            }
            json!({"save_key":key()?,"samples":samples})
        }
        "dwarf_training" => {
            let rows: Vec<Training> =
                serde_json::from_value(t["rows"].clone()).map_err(|_| "培养复核内容不完整")?;
            if rows.is_empty()
                || rows.len() > 40
                || rows.iter().any(|r| {
                    r.name.trim().is_empty()
                        || (r.skills_after.is_empty() && r.equipment_after.is_empty())
                })
            {
                return Err("培养复核快照无效".into());
            }
            json!({"save_key":key()?,"rows":rows})
        }
        "dwarf_spawn" | "dwarf_personal_skill" => {
            if undo {
                return Err("个人技能和生成记录没有撤销方向".into());
            }
            crate::dwarf_spawn::reentry::project(&view.kind, t)?
        }
        _ => return Err("无法保存未知类型的复核记录".into()),
    };
    compact["origin_hash"] = json!(origin(t)?);
    Ok(compact)
}

// Reconstruct placeholders only for the existing read-only comparison parser.
// No address or reverse operation ever comes from disk.
fn restore_target(mut t: Value, kind: &str) -> Value {
    if kind == "dwarf_training" {
        if let Some(rows) = t["rows"].as_array_mut() {
            for row in rows {
                if let Some(r) = row.as_object_mut() {
                    r.insert("index".into(), json!(0));
                    r.insert("address".into(), json!(0));
                    r.insert("skills_before".into(), json!({}));
                    r.insert("equipment_before".into(), json!({}));
                }
            }
        }
    }
    t
}

fn validate(view: &HistoryEntry, details: &[Value]) -> Result<()> {
    if view.scope.as_deref() != Some("runtime")
        || view.id == 0
        || view.id >= MAX_ID
        || view.at_ms == 0
        || view.at_ms > MAX_ID
        || view.undoable
        || view.redoable
        || view.title.trim().is_empty()
        || [&view.title, &view.before, &view.after]
            .iter()
            .any(|s| s.len() > 8192)
    {
        return Err("跨会话记录身份或状态异常".into());
    }
    let state = view.verification_state.as_deref();
    if matches!(state, Some("pending_reentry" | "undo_pending_reentry"))
        && view.review.is_none()
        && details.is_empty()
    {
        return Ok(());
    }
    if matches!(state, Some("pending_reentry" | "undo_pending_reentry")) {
        return Err("待复核记录不能携带旧复核结果".into());
    }
    let review = view.review.as_ref().ok_or("缺少历史复核结果")?;
    let (different, _) = super::validate_review_details(review, details)?;
    let expected_state = if different == 0 {
        "reentry_confirmed"
    } else {
        "reentry_mismatch"
    };
    if state != Some(expected_state) {
        return Err("历史复核状态与明细不符".into());
    }
    Ok(())
}

fn checksum(entries: &[Entry]) -> Result<String> {
    Ok(crate::sha256_hex(
        &serde_json::to_vec(entries).map_err(|e| e.to_string())?,
    ))
}
fn encode(stack: &[HistoryRecord]) -> Result<Vec<u8>> {
    let mut entries = Vec::new();
    for record in stack
        .iter()
        .filter(|r| r.view.scope.as_deref() == Some("runtime") && r.view.target.is_some())
    {
        let mut view = record.view.clone();
        view.undoable = false;
        view.redoable = false;
        validate(&view, &record.details)?;
        let comparison = project(&view)?;
        view.target = None;
        entries.push(Entry {
            view,
            comparison,
            details: record.details.clone(),
        });
    }
    if entries.len() > 40 {
        return Err("复核记录超过 40 条".into());
    }
    let doc = Journal {
        version: 1,
        checksum: checksum(&entries)?,
        entries,
    };
    let bytes = serde_json::to_vec(&doc).map_err(|e| e.to_string())?;
    if bytes.len() > LIMIT {
        return Err("复核记录超过 32 MiB".into());
    }
    Ok(bytes)
}

fn decode(bytes: &[u8]) -> Result<Vec<HistoryRecord>> {
    let doc: Journal = serde_json::from_slice(bytes).map_err(|_| "跨会话复核记录格式错误")?;
    if doc.version != 1 || doc.entries.len() > 40 || doc.checksum != checksum(&doc.entries)? {
        return Err("跨会话复核记录版本或校验失败".into());
    }
    let mut ids = BTreeSet::new();
    doc.entries
        .into_iter()
        .map(
            |Entry {
                 mut view,
                 comparison,
                 details,
             }| {
                validate(&view, &details)?;
                view.target = Some(restore_target(comparison.clone(), &view.kind));
                super::validate_reentry_entry(&view)?;
                if !ids.insert(view.id) || project(&view)? != comparison {
                    return Err("跨会话复核记录重复或包含未知字段".into());
                }
                Ok(HistoryRecord {
                    view,
                    details,
                    undo: None,
                    redo: None,
                })
            },
        )
        .collect()
}

fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
        Ok(m) if m.len() > LIMIT as u64 => return Err("复核记录超过 32 MiB".into()),
        Ok(_) => {}
    }
    crate::save_snapshots::plain(path, false)?;
    fs::read(path).map(Some).map_err(|e| e.to_string())
}

#[derive(Default)]
struct Store {
    revision: Option<String>,
    warning: Option<String>,
}
impl Store {
    fn open(&mut self, path: &Path) -> Vec<HistoryRecord> {
        self.revision = None;
        self.warning = None;
        match read(path).and_then(|data| {
            let Some(bytes) = data else { return Ok(vec![]) };
            let stack = decode(&bytes)?;
            self.revision = Some(crate::sha256_hex(&bytes));
            Ok(stack)
        }) {
            Ok(stack) => stack,
            Err(e) => {
                self.warning = Some(format!("{e}，已保留原文件，当前只在本次会话记录"));
                Vec::new()
            }
        }
    }
    fn save(&mut self, path: &Path, stack: &[HistoryRecord]) -> Result<()> {
        if self.warning.is_some() {
            return Err("无法覆盖异常复核文件".into());
        }
        if self.revision.is_none() && !stack.iter().any(|r| r.view.target.is_some()) {
            return Ok(());
        }
        let bytes = encode(stack)?;
        let hash = crate::sha256_hex(&bytes);
        if self.revision.as_ref() == Some(&hash) {
            return Ok(());
        }
        let dir = path.parent().ok_or("找不到复核目录")?;
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        crate::save_snapshots::plain(dir, true)?;
        let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
        file.write_all(&bytes)
            .and_then(|_| file.as_file().sync_all())
            .map_err(|e| e.to_string())?;
        if read(path)?.as_deref().map(crate::sha256_hex) != self.revision {
            return Err("复核文件已被其他会话更改".into());
        }
        if self.revision.is_none() {
            file.persist_noclobber(path).map_err(|e| e.to_string())?;
        } else {
            file.persist(path).map_err(|e| e.to_string())?;
        }
        self.revision = Some(hash);
        Ok(())
    }
}

static STORE: Mutex<Store> = Mutex::new(Store {
    revision: None,
    warning: None,
});
fn path() -> Option<PathBuf> {
    #[cfg(test)]
    crate::reports::TEST_REPORT_DIR.get()?;
    Some(crate::config_path()?.with_file_name("reentry-v1.json"))
}
pub(crate) fn load() -> Vec<HistoryRecord> {
    let Some(path) = path() else {
        return Vec::new();
    };
    STORE.lock().map(|mut s| s.open(&path)).unwrap_or_default()
}
pub(crate) fn save(stack: &[HistoryRecord]) {
    let Some(path) = path() else { return };
    if let Ok(mut store) = STORE.lock() {
        if store.warning.is_none() {
            if let Err(error) = store.save(&path, stack) {
                store.warning = Some(format!("跨会话复核未保存，{error}。本次会话仍可查看记录。"))
            }
        }
    }
}
pub(crate) fn warning() -> Option<String> {
    STORE.lock().ok()?.warning.clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history_review::{public_rows, record_review, review_direction};
    fn sample(id: u64, kind: &str, mut t: Value, undo: bool) -> HistoryRecord {
        t["source_pid"] = json!(777);
        t["source_base"] = json!(4194304);
        t["private"] = json!("private_payload");
        let view = HistoryEntry {
            id,
            kind: kind.into(),
            title: format!("跨会话样本 {id}"),
            before: "7".into(),
            after: "9".into(),
            at_ms: 1700000000000 + id,
            undoable: !undo,
            redoable: undo,
            scope: Some("runtime".into()),
            verification_state: Some(
                if undo {
                    "undo_pending_reentry"
                } else {
                    "pending_reentry"
                }
                .into(),
            ),
            review: None,
            target: Some(t),
        };
        HistoryRecord {
            view,
            details: vec![],
            undo: Some(json!({"private":"undo_secret"})),
            redo: Some(json!({"private":"redo_secret"})),
        }
    }

    #[test]
    fn process_and_save_identity_must_both_match() {
        let target = json!({
            "source_pid": 777,
            "source_base": 4194304,
            "save_key": "world-abcdef012345abcdef012345"
        });
        assert!(
            same_source_in_world(&target, 777, 4194304, "world-abcdef012345abcdef012345").unwrap()
        );
        assert!(
            !same_source_in_world(&target, 777, 4194304, "world-abcdef012345abcdef012346").unwrap()
        );
        assert!(
            !same_source_in_world(&target, 778, 4194304, "world-abcdef012345abcdef012345").unwrap()
        );
    }

    #[test]
    fn world_identity_uses_the_matching_field_when_both_are_present() {
        let session = "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";
        let target = json!({
            "source_pid": 777,
            "source_base": 4194304,
            "save_key": "world-abcdef012345abcdef012345",
            "world_session": session,
        });

        assert!(
            same_source_in_world(&target, 777, 4194304, "world-abcdef012345abcdef012345").unwrap()
        );
        assert!(same_source_in_world(&target, 777, 4194304, session).unwrap());
        assert!(!same_source_in_world(
            &target,
            777,
            4194304,
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        )
        .unwrap());

        let save_only = json!({
            "source_pid": 777,
            "source_base": 4194304,
            "save_key": "world-abcdef012345abcdef012345",
        });
        assert!(same_source_in_world(&save_only, 777, 4194304, session).is_err());
        assert!(same_source_in_world(&target, 777, 4194304, "bad-world-key").is_err());
    }
    #[test]
    fn skill_journal_keeps_the_old_stack_survives_retry_and_accepts_retained_growth() {
        let origin = json!({"save_key":"world-0123456789abcdef01234567","name":"托里","gender":0,"serial":299788,
            "address":4194304,"skills":[{"id":"carpenter","value":10.5,"prev_add":10.0}]});
        let mut records = vec![
            sample(201, "gold", json!({"value":9}), false),
            sample(202, "dwarf_spawn", origin.clone(), false),
            sample(203, "dwarf_personal_skill", origin.clone(), false),
        ];
        for step in 0..=2 {
            let bytes = encode(&records).unwrap();
            let text = String::from_utf8_lossy(&bytes);
            for private in [
                "source_pid",
                "source_base",
                "address",
                "4194304",
                "private_payload",
                "undo_secret",
            ] {
                assert!(!text.contains(private), "{private}");
            }
            records = decode(&bytes).unwrap();
            assert_eq!(records.len(), 3);
            assert_eq!(records[0].view.kind, "gold");
            for row in &mut records[1..] {
                assert!(row.undo.is_none() && row.redo.is_none());
                let entry = row.view.clone();
                let target = entry.target.as_ref().unwrap();
                assert_eq!(target["serial"], 299788);
                assert_eq!(target["kind"], entry.kind);
                assert_eq!(target["skills"][0]["prev_add"], 10.0);
                if step == 2 {
                    assert_eq!(
                        entry.verification_state.as_deref(),
                        Some("reentry_confirmed")
                    );
                    assert!(row
                        .details
                        .iter()
                        .any(|d| d["label"].as_str().unwrap().contains("数值上升")));
                    continue;
                }
                let mut current = target.clone();
                if step == 0 {
                    current["skills"] = json!([]);
                } else {
                    current["skills"][0]["value"] = json!(14.0);
                }
                let result =
                    super::super::record_review(row, &entry, target, &current, step == 1, false)
                        .unwrap();
                assert_eq!(result["different"].as_u64().unwrap() == 0, step == 1);
            }
        }
        let mut legacy = origin;
        legacy.as_object_mut().unwrap().remove("serial");
        legacy["skills"][0]
            .as_object_mut()
            .unwrap()
            .remove("prev_add");
        assert!(
            decode(&encode(&[sample(205, "dwarf_spawn", legacy.clone(), false)]).unwrap()).is_ok()
        );
        assert!(encode(&[sample(206, "dwarf_personal_skill", legacy, false)]).is_err());
    }

    #[test]
    fn restart_keeps_direction_not_execution_and_retries() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("history.json");
        let mut store = Store::default();
        let records = vec![
            sample(41, "gold", json!({"value":7}), true),
            sample(42, "item", json!({"name_en":"money","qty":9}), false),
            sample(
                43,
                "item_selection",
                json!({"items":[{"name_en":"wood","qty":9,"address":4194304}]}),
                false,
            ),
            sample(
                44,
                "shop",
                json!({"name_en":"stone","price":20,"qty":4}),
                false,
            ),
            sample(
                45,
                "dwarf",
                json!({"save_key":"world-abcdef012345abcdef012345","samples":[{"name":"One","gender":1,"field":"Health","before":3.6749323456,"after":22.5}]}),
                true,
            ),
            sample(
                46,
                "dwarf_training",
                json!({"save_key":"world-abcdef012345abcdef012345","rows":[{"name":"One","gender":1,"address":4194304,"skills_before":{"one":1},"skills_after":{"one":2.25},"equipment_after":{}}]}),
                false,
            ),
        ];
        store.save(&path, &records).unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        for token in [
            "source_pid",
            "source_base",
            "4194304",
            "address",
            "private_payload",
            "undo_secret",
            "redo_secret",
            "skills_before",
        ] {
            assert!(!raw.contains(token), "{token}")
        }
        let mut second = Store::default();
        let mut restored = second.open(&path);
        assert_eq!(restored.len(), records.len(), "{:?}", second.warning);
        assert!(restored
            .iter()
            .all(|r| r.undo.is_none() && r.redo.is_none() && !r.view.undoable && !r.view.redoable));
        for r in &restored {
            let t = r.view.target.as_ref().unwrap();
            assert!(same_source(t, 777, 4194304).unwrap());
            assert!(!same_source(t, 778, 4194304).unwrap());
        }
        assert!(!review_direction(&restored[1].view).unwrap());
        let old = restored[0].view.clone();
        assert!(review_direction(&old).unwrap());
        assert!(record_review(&mut restored[0], &old, &json!(7), &json!(9), false, false).is_err());
        record_review(&mut restored[0], &old, &json!(7), &json!(9), false, true).unwrap();
        second.save(&path, &restored).unwrap();
        let mut third = Store::default();
        let mut again = third.open(&path);
        let before = again[0].view.clone();
        assert!(review_direction(&before).unwrap());
        assert_eq!(again[0].details[0]["actual"], 9);
        let public = public_rows(&again, true);
        assert!(public
            .iter()
            .all(|row| row["previous_session"] == true && row.get("target").is_none()));
        let summary = json!(public).to_string();
        for private in [
            "origin_hash",
            "save_key",
            "source_base",
            "address",
            "target",
        ] {
            assert!(!summary.contains(private))
        }
        if std::env::var_os("CTW_UI_FIXTURES").is_some() {
            println!("CTW_RESTORED={summary}")
        }
        record_review(&mut again[0], &before, &json!(7), &json!(7), true, true).unwrap();
        third.save(&path, &again).unwrap();
        let final_rows = Store::default().open(&path);
        assert_eq!(
            final_rows[0].view.verification_state.as_deref(),
            Some("reentry_confirmed")
        );
        assert_eq!(
            final_rows[0].view.review.as_ref().unwrap()["was_undo"],
            true
        );
        assert!(review_direction(&final_rows[0].view).is_err());
    }
    #[test]
    fn reject_damaged_duplicate_stale_or_unavailable_journals() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("h.json");
        let mut first = Store::default();
        let rows = vec![sample(3, "gold", json!({"value":9}), false)];
        first.save(&path, &rows).unwrap();
        let mut damaged = fs::read(&path).unwrap();
        let index = damaged.windows(5).position(|s| s == b"\"9\",\"").unwrap();
        damaged[index + 1] = b'6';
        fs::write(&path, &damaged).unwrap();
        let mut other = Store::default();
        assert!(other.open(&path).is_empty() && other.warning.is_some());
        assert!(first.save(&path, &[]).is_err());
        assert!(other.save(&path, &rows).is_err());
        assert_eq!(fs::read(&path).unwrap(), damaged);
        let same = || sample(5, "gold", json!({"value":9}), false);
        assert!(decode(&encode(&[same(), same()]).unwrap()).is_err());
        assert!(encode(&(0..41).map(|_| same()).collect::<Vec<_>>()).is_err());
        assert!(encode(&[sample(1, "gold", json!({"value":9}), true)]).is_err());
        let mut changed: Journal = serde_json::from_slice(&encode(&rows).unwrap()).unwrap();
        changed.entries[0].view.undoable = true;
        changed.checksum = checksum(&changed.entries).unwrap();
        assert!(decode(&serde_json::to_vec(&changed).unwrap()).is_err());
    }

    #[test]
    fn stale_session_cannot_replace_a_newer_non_empty_journal() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("h.json");
        let first_rows = vec![sample(11, "gold", json!({"value": 9}), false)];

        // The first store represents a session that loaded the old file.
        let mut stale = Store::default();
        stale.save(&path, &first_rows).unwrap();
        let mut stale_rows = vec![sample(11, "gold", json!({"value": 9}), false)];
        stale_rows[0].view.title.push_str(" · 旧会话更新");

        // A second session writes a valid, non-empty journal before the first
        // session tries to persist its older in-memory view.
        let mut current = Store::default();
        assert_eq!(current.open(&path).len(), 1);
        let current_rows = vec![
            sample(11, "gold", json!({"value": 9}), false),
            sample(12, "item", json!({"name_en": "stone", "qty": 9}), false),
        ];
        current.save(&path, &current_rows).unwrap();
        let newer_bytes = fs::read(&path).unwrap();

        // The stale session must fail closed.  It must not replace the newer
        // journal, and the non-empty candidate it was holding stays intact.
        assert!(stale.save(&path, &stale_rows).is_err());
        assert_eq!(fs::read(&path).unwrap(), newer_bytes);
        assert_eq!(stale_rows.len(), 1);
        assert!(stale_rows[0].view.target.is_some());

        let mut reopened = Store::default();
        let restored = reopened.open(&path);
        assert!(reopened.warning.is_none(), "{:?}", reopened.warning);
        assert_eq!(restored.len(), 2);
        assert_eq!(restored[0].view.id, 11);
        assert_eq!(restored[1].view.id, 12);
    }
}
