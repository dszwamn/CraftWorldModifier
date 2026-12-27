//! Public reports, local comparisons and session-only undo data are distinct.
pub(super) mod journal;
use super::{HistoryEntry, HistoryRecord};
use serde_json::{json, Value};
#[cfg(test)]
use std::fs;
use std::{collections::BTreeMap, path::Path};

type Result<T> = std::result::Result<T, String>;

fn valid_hex(value: &str, length: usize) -> bool {
    value.len() == length && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub(super) fn valid_save_key(value: &str) -> bool {
    value
        .strip_prefix("world-")
        .is_some_and(|suffix| valid_hex(suffix, 24))
}

fn valid_world_session(value: &str) -> bool {
    valid_hex(value, 64)
}

/// Validate the identity fields that are required before a runtime history
/// row may be compared.  A row restored from the journal carries `origin_hash`
/// instead of the original process numbers, so the latter are optional only
/// when that hash is present.
pub(super) fn validate_reentry_target(target: &Value) -> Result<()> {
    let object = target.as_object().filter(|value| !value.is_empty());
    if object.is_none() {
        return Err("复核记录缺少非空目标".into());
    }
    let has_origin = target.get("origin_hash").is_some();
    if has_origin {
        let hash = target["origin_hash"]
            .as_str()
            .filter(|value| valid_hex(value, 64))
            .ok_or("跨会话来源标识无效")?;
        if hash.is_empty() {
            return Err("跨会话来源标识无效".into());
        }
    } else {
        for key in ["source_pid", "source_base"] {
            let value = target[key]
                .as_u64()
                .and_then(|value| u32::try_from(value).ok())
                .filter(|&value| value != 0)
                .ok_or_else(|| format!("复核记录缺少有效的 {key}"))?;
            if value == 0 {
                return Err(format!("复核记录缺少有效的 {key}"));
            }
        }
    }
    if let Some(value) = target.get("save_key") {
        let key = value.as_str().ok_or("存档身份格式无效")?;
        if !valid_save_key(key) {
            return Err("存档身份格式无效".into());
        }
    }
    if let Some(value) = target.get("world_session") {
        let session = value.as_str().ok_or("世界会话标识格式无效")?;
        if !valid_world_session(session) {
            return Err("世界会话标识格式无效".into());
        }
    }
    Ok(())
}

pub(super) fn validate_reentry_entry(entry: &HistoryEntry) -> Result<()> {
    if entry.scope.as_deref() != Some("runtime")
        || entry.id == 0
        || entry.kind.trim().is_empty()
        || entry.title.trim().is_empty()
        || entry.before.trim().is_empty()
        || entry.after.trim().is_empty()
        || entry.at_ms == 0
    {
        return Err("运行时复核记录身份或显示值无效".into());
    }
    let target = entry.target.as_ref().ok_or("操作记录缺少复核目标")?;
    validate_reentry_target(target)?;
    if matches!(
        entry.kind.as_str(),
        "dwarf" | "heal" | "backpack" | "dwarf_training" | "dwarf_spawn" | "dwarf_personal_skill"
    ) && target.get("save_key").is_none()
    {
        return Err("居民复核记录缺少存档身份".into());
    }
    match entry.verification_state.as_deref() {
        Some(
            "pending_reentry" | "undo_pending_reentry" | "reentry_mismatch" | "reentry_confirmed",
        ) => {}
        _ => return Err("运行时复核状态无效".into()),
    }
    Ok(())
}

fn review_header(review: &Value) -> Result<bool> {
    if review.as_object().map(|object| object.len()) != Some(4)
        || review["checked"].as_u64().is_none()
        || review["different"].as_u64().is_none()
        || review["at_ms"].as_u64().is_none()
        || review["at_ms"].as_u64() == Some(0)
    {
        return Err("历史复核汇总格式错误".into());
    }
    review["was_undo"]
        .as_bool()
        .ok_or_else(|| "历史复核方向缺失".into())
}

/// Validate a previously recorded comparison before allowing it to be retried.
/// This keeps a malformed mismatch from becoming a valid confirmation later.
pub(super) fn validate_review_details(review: &Value, details: &[Value]) -> Result<(usize, bool)> {
    let was_undo = review_header(review)?;
    if details.is_empty() || details.len() > crate::ITEM_BATCH_HISTORY_LIMIT {
        return Err("历史复核明细为空或超出上限".into());
    }
    let different = details.iter().filter(|row| row["matched"] == false).count();
    if review["checked"].as_u64() != Some(details.len() as u64)
        || review["different"].as_u64() != Some(different as u64)
        || !details.iter().all(|detail| {
            detail.as_object().map(|object| object.len()) == Some(4)
                && detail["label"].is_string()
                && detail["matched"].is_boolean()
                && detail["expected"].is_number()
                && (detail["actual"].is_number()
                    || (detail["actual"].is_null() && detail["matched"] == false))
        })
    {
        return Err("历史复核结果与明细不符".into());
    }
    Ok((different, was_undo))
}

pub(super) fn item_index(items: &[ctw_game::Item]) -> BTreeMap<String, Option<&ctw_game::Item>> {
    let mut result = BTreeMap::new();
    for item in items {
        let key = item.name_en.to_ascii_lowercase();
        result
            .entry(key)
            .and_modify(|value| *value = None)
            .or_insert(Some(item));
    }
    result
}

pub(super) fn lookup<'a>(
    index: &BTreeMap<String, Option<&'a ctw_game::Item>>,
    name: &str,
) -> Result<Option<&'a ctw_game::Item>> {
    if name.trim().is_empty() {
        return Err("缺少物品 ID".into());
    }
    match index.get(&name.to_ascii_lowercase()) {
        Some(None) => Err(format!("物品 {name} 有多条同名记录，无法唯一复核")),
        Some(Some(item)) => Ok(Some(*item)),
        None => Ok(None),
    }
}

/// A retry has to compare the same side of the snapshot as its first pass.
/// An older mismatch with no direction cannot safely default to the after value.
pub(super) fn review_direction(entry: &HistoryEntry) -> Result<bool> {
    validate_reentry_entry(entry)?;
    match entry.verification_state.as_deref() {
        Some("pending_reentry") => Ok(false),
        Some("undo_pending_reentry") => Ok(true),
        Some("reentry_mismatch") => {
            let review = entry.review.as_ref().ok_or("原记录缺少复核方向")?;
            let was_undo = review_header(review)?;
            if review["different"].as_u64() == Some(0) {
                return Err("原记录没有差异，不能继续重进复核".into());
            }
            Ok(was_undo)
        }
        _ => Err("该操作当前不需要重进存档复核".into()),
    }
}

pub(super) fn target_number(entry: &HistoryEntry, key: &str, undo: bool) -> Result<f64> {
    let display = if undo { &entry.before } else { &entry.after };
    let stored = entry
        .target
        .as_ref()
        .and_then(|t| t[key].as_i64())
        .ok_or("数量快照缺少目标值")?;
    if !(0..=2_000_000_000).contains(&stored) || display.trim().parse::<i64>().ok() != Some(stored)
    {
        return Err("操作快照与目标数量不一致，无法复核".into());
    }
    Ok(stored as f64)
}

fn add(rows: &mut Vec<Value>, label: String, a: &Value, b: &Value, tolerance: f64) -> Result<()> {
    let expected = a
        .as_f64()
        .filter(|v| v.is_finite())
        .ok_or("复核目标数值无效")?;
    let same = if b.is_null() {
        false
    } else {
        let actual = b.as_f64().filter(|v| v.is_finite()).ok_or("复核读数无效")?;
        (expected - actual).abs() <= tolerance
    };
    rows.push(json!({"label":label,"expected":a,"actual":b,"matched":same}));
    Ok(())
}

fn comparisons(entry: &HistoryEntry, expected: &Value, live: &Value) -> Result<Vec<Value>> {
    let mut rows = Vec::new();
    let name = entry
        .target
        .as_ref()
        .and_then(|t| t["name_en"].as_str())
        .unwrap_or("物品");
    match entry.kind.as_str() {
        "dwarf_spawn" | "dwarf_personal_skill" => {
            return crate::dwarf_spawn::reentry::details(expected, live);
        }
        "gold" => add(&mut rows, "金币".into(), expected, live, 0.0)?,
        "dwarf" | "heal" | "backpack" => {
            let left = expected.as_array().ok_or("缺少矮人属性目标")?;
            let right = live.as_array().ok_or("缺少矮人属性读数")?;
            if left.len() != right.len() {
                return Err("矮人复核数量不符".into());
            }
            for (a, b) in left.iter().zip(right) {
                let label = a["label"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or("属性名缺失")?;
                if a["label"] != b["label"] {
                    return Err("复核字段不一致".into());
                }
                let tolerance = a["tolerance"]
                    .as_f64()
                    .filter(|v| *v == 0.0 || *v == 0.05)
                    .ok_or("精度无效")?;
                if entry.kind == "backpack"
                    && (tolerance != 0.0
                        || [&a["value"], &b["value"]].into_iter().any(|v| {
                            !v.is_null()
                                && !v
                                    .as_f64()
                                    .is_some_and(|n| n.fract() == 0.0 && (0.0..=256.0).contains(&n))
                        }))
                {
                    return Err("背包容量必须为有效整数且完全相同才可确认".into());
                }
                add(&mut rows, label.into(), &a["value"], &b["value"], tolerance)?;
            }
        }
        "item" => add(&mut rows, name.into(), expected, live, 0.0)?,
        "shop" => {
            for (k, label) in [("price", "价格"), ("qty", "每包数量")] {
                add(
                    &mut rows,
                    format!("{name} · {label}"),
                    &expected[k],
                    &live[k],
                    0.0,
                )?;
            }
        }
        "item_quick" | "item_all" | "item_selection" | "dwarf_training" => {
            let left = expected.as_array().ok_or("缺少复核目标列表")?;
            let right = live.as_array().ok_or("缺少复核读数列表")?;
            if left.len() != right.len() {
                return Err("复核目标数量与实际记录不符".into());
            }
            for (a, b) in left.iter().zip(right) {
                if entry.kind == "dwarf_training" {
                    let who = a["name"].as_str().ok_or("缺少矮人姓名")?;
                    if a["name"] != b["name"] {
                        return Err("培养对象不一致".into());
                    }
                    for (key, group, precision) in
                        [("skills", "技能", 0.05), ("equipment", "装备", 0.0)]
                    {
                        for (id, value) in a[key].as_object().ok_or("缺少培养快照")? {
                            add(
                                &mut rows,
                                format!("{who} · {group} · {id}"),
                                value,
                                &b[key][id],
                                precision,
                            )?;
                        }
                    }
                } else {
                    let item = a["name_en"].as_str().ok_or("物品 ID 缺失")?;
                    if a["name_en"] != b["name_en"] {
                        return Err("复核物品不一致".into());
                    }
                    add(&mut rows, item.into(), &a["qty"], &b["qty"], 0.0)?;
                }
            }
        }
        _ => return Err("暂不支持该复核类型".into()),
    }
    if rows.is_empty() {
        return Err("没有可比较的读数".into());
    }
    Ok(rows)
}

pub(super) fn record_review(
    record: &mut HistoryRecord,
    entry: &HistoryEntry,
    expected: &Value,
    live: &Value,
    matched: bool,
    undo: bool,
) -> Result<Value> {
    validate_reentry_entry(entry)?;
    validate_reentry_entry(&record.view)?;
    if matches!(
        entry.verification_state.as_deref(),
        Some("pending_reentry" | "undo_pending_reentry")
    ) && (entry.review.is_some() || !record.details.is_empty())
    {
        return Err("待复核记录包含旧的复核结果，已拒绝继续使用".into());
    }
    if entry.verification_state.as_deref() == Some("reentry_mismatch") {
        let review = entry.review.as_ref().ok_or("原记录缺少复核结果")?;
        let (different, previous_undo) = validate_review_details(review, &record.details)?;
        if different == 0 || previous_undo != undo {
            return Err("原复核方向或差异明细无效，请重新读取".into());
        }
    }
    if entry.id != record.view.id
        || entry.scope != record.view.scope
        || entry.kind != record.view.kind
        || entry.title != record.view.title
        || entry.before != record.view.before
        || entry.after != record.view.after
        || entry.at_ms != record.view.at_ms
        || entry.undoable != record.view.undoable
        || entry.redoable != record.view.redoable
        || review_direction(entry)? != undo
        || record.view.verification_state != entry.verification_state
        || entry.target != record.view.target
        || entry.review != record.view.review
    {
        return Err("复核期间记录已变化，请刷新后重试".into());
    }
    let rows = comparisons(entry, expected, live)?;
    let changed = rows.iter().filter(|r| r["matched"] != true).count();
    if (changed == 0) != matched {
        return Err("逐项核对与汇总结果不一致，请重新读取".into());
    }
    let summary =
        json!({"checked":rows.len(),"different":changed,"was_undo":undo,"at_ms":super::now_ms()});
    record.details = rows;
    record.view.review = Some(summary.clone());
    record.view.verification_state = Some(
        if matched {
            "reentry_confirmed"
        } else {
            "reentry_mismatch"
        }
        .into(),
    );
    Ok(summary)
}

fn public_rows(stack: &[HistoryRecord], full: bool) -> Vec<Value> {
    stack
        .iter()
        .rev()
        .map(|record| {
            let mut item = json!(record.view);
            if record.view.target.as_ref().is_some_and(journal::previous) {
                item["previous_session"] = json!(true);
            }
            if full && record.view.review.is_some() {
                item["comparisons"] = json!(record.details);
            }
            item
        })
        .collect()
}

pub(super) fn list() -> Result<Vec<Value>> {
    let stack = super::history().lock().map_err(|_| "历史记录不可用")?;
    Ok(public_rows(&stack, false))
}

#[tauri::command(rename_all = "snake_case")]
pub(super) fn get_operation_review(operation_id: u64) -> Value {
    let Ok(stack) = super::history().lock() else {
        return json!({"ok":false,"error":"历史记录不可用"});
    };
    let Some(record) = stack
        .iter()
        .find(|r| r.view.id == operation_id && r.view.review.is_some())
    else {
        return json!({"ok":false,"error":"该记录的复核结果已失效或不存在"});
    };
    json!({"ok":true,"entry":record.view,"comparisons":record.details})
}

fn publish(root: &Path, rows: Vec<Value>) -> Result<Value> {
    if rows.is_empty() {
        return Err("暂无可导出的操作记录".into());
    }
    let doc = json!({"format_version":1,"exported_at_ms":super::now_ms(),"count":rows.len(),"history":rows});
    let path = super::reports::publish_json(root, "history", &doc)?;
    Ok(json!({"ok":true,"path":path,"count":doc["count"]}))
}

#[tauri::command]
pub(super) fn export_operation_history() -> Value {
    let result = (|| -> Result<Value> {
        let rows = {
            let stack = super::history().lock().map_err(|_| "历史记录不可用")?;
            public_rows(&stack, true)
        };
        publish(&super::reports::output_dir("history")?, rows)
    })();
    result.unwrap_or_else(|error| json!({"ok":false,"error":error}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(kind: &str, id: u64) -> HistoryRecord {
        HistoryRecord {
            view: HistoryEntry {
                id,
                kind: kind.into(),
                title: format!("复核样本 {id}"),
                before: "0".into(),
                after: "9".into(),
                at_ms: 1700000000000 + id,
                undoable: false,
                redoable: false,
                scope: Some("runtime".into()),
                verification_state: Some("pending_reentry".into()),
                review: None,
                target: Some(
                    json!({"name_en":"stone","value":9,"source_pid":888,"source_base":777,"save_key":"world-abcdef012345abcdef012345"}),
                ),
            },
            undo: Some(json!({"private":"internal"})),
            redo: None,
            details: Vec::new(),
        }
    }
    #[test]
    fn verify_each_type_and_distinguish_missing_from_zero() {
        let items = json!([{"name_en":"wood","qty":0},{"name_en":"stone","qty":1}]);
        let live = json!([{"name_en":"wood","qty":null},{"name_en":"stone","qty":1}]);
        for kind in ["item_quick", "item_all", "item_selection"] {
            let mut record = sample(kind, 1);
            record.view.verification_state = Some("undo_pending_reentry".into());
            let entry = record.view.clone();
            let summary = record_review(&mut record, &entry, &items, &live, false, true).unwrap();
            assert_eq!(summary["different"], 1);
            assert_eq!(summary["was_undo"], true);
            assert_eq!(record.details[0]["actual"], Value::Null);
            assert_eq!(record.details[1]["matched"], true);
            assert!(record_review(&mut record, &entry, &items, &items, true, true).is_err());
            let retry = record.view.clone();
            record_review(&mut record, &retry, &items, &items, true, true).unwrap();
            assert_eq!(
                record.view.verification_state.as_deref(),
                Some("reentry_confirmed")
            );
        }
        let a = json!([{"name":"矮人","skills":{"mine":9.0},"equipment":{"head":33}}]);
        let b = json!([{"name":"矮人","skills":{"mine":9.04},"equipment":{"head":32}}]);
        let rows = comparisons(&sample("dwarf_training", 1).view, &a, &b).unwrap();
        assert_eq!(rows[0]["matched"], true);
        assert_eq!(rows[1]["matched"], false);
        let shop = json!({"qty":2,"price":30});
        assert_eq!(
            comparisons(&sample("shop", 1).view, &shop, &shop)
                .unwrap()
                .len(),
            2
        );
        for kind in ["gold", "item"] {
            assert_eq!(
                comparisons(&sample(kind, 1).view, &json!(0), &json!(0)).unwrap()[0]["matched"],
                true
            );
        }
    }
    #[test]
    fn reject_inconsistent_or_changed_targets() {
        let mut record = sample("gold", 1);
        assert_eq!(target_number(&record.view, "value", false).unwrap(), 9.0);
        assert!(target_number(&record.view, "value", true).is_err());
        let entry = record.view.clone();
        assert!(record_review(&mut record, &entry, &json!(9), &json!(7), true, false).is_err());
        record.view.target = Some(json!({"value":0}));
        assert!(record_review(&mut record, &entry, &json!(9), &json!(9), true, false).is_err());
        assert!(record.details.is_empty());
    }

    #[test]
    fn reentry_requires_non_empty_identity_and_valid_world_session() {
        let mut record = sample("gold", 21);
        record.view.target = Some(json!({}));
        assert!(review_direction(&record.view).is_err());

        let mut record = sample("gold", 22);
        record.view.target.as_mut().unwrap()["world_session"] = json!("short");
        assert!(review_direction(&record.view).is_err());

        let mut record = sample("gold", 23);
        record.view.target.as_mut().unwrap()["world_session"] =
            json!("abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789");
        assert_eq!(review_direction(&record.view), Ok(false));
    }

    #[test]
    fn changed_identity_old_review_and_failed_retry_leave_history_untouched() {
        let mut record = sample("gold", 24);
        let entry = record.view.clone();
        let mut changed = entry.clone();
        changed.title.push_str(" · stale");
        assert!(record_review(&mut record, &changed, &json!(9), &json!(9), true, false).is_err());
        assert!(record.details.is_empty());
        assert!(record.view.review.is_none());

        assert!(record_review(&mut record, &entry, &json!("bad"), &json!(9), true, false).is_err());
        assert!(record.details.is_empty());
        assert!(record.view.review.is_none());

        record.view.review = Some(json!({"checked":1,"different":1,"was_undo":false,"at_ms":1}));
        let stale = record.view.clone();
        assert!(record_review(&mut record, &stale, &json!(9), &json!(9), true, false).is_err());
        assert!(record.details.is_empty());
        assert_eq!(
            record.view.verification_state.as_deref(),
            Some("pending_reentry")
        );
    }
    #[test]
    fn retry_preserves_direction_and_rejects_a_missing_or_ambiguous_old_report() {
        for undo in [true, false] {
            let mut record = sample("item", 17);
            if undo {
                record.view.verification_state = Some("undo_pending_reentry".into());
            }
            let entry = record.view.clone();
            assert_eq!(review_direction(&entry), Ok(undo));
            record_review(&mut record, &entry, &json!(9), &json!(4), false, undo).unwrap();
            let retry = record.view.clone();
            assert_eq!(review_direction(&retry), Ok(undo));
            assert!(record_review(&mut record, &retry, &json!(9), &json!(9), true, !undo).is_err());
            assert_eq!(record.details[0]["actual"], 4);
            for old in [None, Some(json!({})), Some(json!({"was_undo":"true"}))] {
                let mut missing = retry.clone();
                missing.review = old;
                assert!(review_direction(&missing).is_err());
            }
            record_review(&mut record, &retry, &json!(9), &json!(9), true, undo).unwrap();
            assert!(review_direction(&record.view).is_err());
            assert_eq!(record.details.len(), 1);
            assert_eq!(record.details[0]["matched"], true);
        }
        let mut entry = sample("item", 1).view;
        entry.scope = Some("file".into());
        assert!(review_direction(&entry).is_err());
        entry.scope = Some("runtime".into());
        for state in [None, Some("unverified".into()), Some("unknown".into())] {
            entry.verification_state = state;
            assert!(review_direction(&entry).is_err());
        }
    }

    #[test]
    fn dwarf_and_heal_use_field_tolerance_and_keep_missing_separate_from_zero() {
        for kind in ["dwarf", "heal"] {
            let entry = sample(kind, 1).view;
            let a = json!([{"label":"甲 · 生命","value":10.0,"tolerance":0.05},
                {"label":"乙 · 饱食","value":0,"tolerance":0.05}]);
            let mut b =
                json!([{"label":"甲 · 生命","value":9.96},{"label":"乙 · 饱食","value":null}]);
            let rows = comparisons(&entry, &a, &b).unwrap();
            assert_eq!(rows[0]["matched"], true);
            assert_eq!(rows[1]["matched"], false);
            assert!(rows[1]["actual"].is_null());
            b[0]["value"] = json!(9.94);
            b[1]["value"] = json!(0);
            let rows = comparisons(&entry, &a, &b).unwrap();
            assert_eq!(rows[0]["matched"], false);
            assert_eq!(rows[1]["matched"], true);
            b[0]["value"] = json!("10.0");
            assert!(comparisons(&entry, &a, &b).is_err());
            b[0] = a[1].clone();
            assert!(comparisons(&entry, &a, &b).is_err());
            assert!(comparisons(&entry, &a, &json!([])).is_err());
            let mut bad = a.clone();
            bad[0]["tolerance"] = json!(1.0);
            assert!(comparisons(&entry, &bad, &a).is_err());
            bad[0] = json!({"label":"","value":1,"tolerance":0.0});
            assert!(comparisons(&entry, &bad, &bad).is_err());
        }
    }

    #[test]
    fn backpack_compares_only_integral_capacity_and_refuses_stale_view() {
        let mut record = sample("backpack", 9);
        let entry = record.view.clone();
        let a = json!([{"label":"甲 · 背包容量","value":24.0,"tolerance":0.0}]);
        let mut b = json!([{"label":"甲 · 背包容量","value":23.0}]);
        assert_eq!(comparisons(&entry, &a, &b).unwrap()[0]["matched"], false);
        for bad in [-1.0, 23.99, 257.0] {
            b[0]["value"] = json!(bad);
            assert!(comparisons(&entry, &a, &b).is_err());
        }
        let mut bad = a.clone();
        bad[0]["tolerance"] = json!(0.05);
        assert!(comparisons(&entry, &bad, &a).is_err());
        assert_eq!(comparisons(&entry, &a, &a).unwrap()[0]["matched"], true);
        record.view.kind = "heal".into();
        assert!(record_review(&mut record, &entry, &a, &a, true, false).is_err());
        assert!(record.details.is_empty() && record.view.review.is_none());
    }

    #[test]
    fn session_export_roundtrip_omits_internal_targets() {
        let dir = tempfile::tempdir().unwrap();
        assert!(publish(dir.path(), vec![]).is_err());
        let mut records: Vec<_> = (1..=8).map(|n| sample("gold", n)).collect();
        for index in [0, 1] {
            let entry = records[index].view.clone();
            record_review(
                &mut records[index],
                &entry,
                &json!(9),
                &json!(if index == 1 { 9 } else { 7 }),
                index == 1,
                false,
            )
            .unwrap();
        }
        let visible = public_rows(&records, false);
        assert_eq!(visible[0]["id"], 8);
        assert!(visible[7].get("comparisons").is_none());
        for _ in 0..2 {
            let result = publish(dir.path(), public_rows(&records, true)).unwrap();
            let text = fs::read_to_string(result["path"].as_str().unwrap()).unwrap();
            for hidden in [
                "internal",
                "source_pid",
                "source_base",
                "save_key",
                "\"target\"",
                "private",
            ] {
                assert!(!text.contains(hidden));
            }
            let data: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(data["count"], 8);
            assert_eq!(data["history"][7]["comparisons"][0]["actual"], 7);
            assert_eq!(data["history"][6]["review"]["different"], 0);
        }
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
        if std::env::var_os("CTW_UI_FIXTURES").is_some() {
            println!(
                "CTW_HISTORY={}",
                json!({"history":visible,"comparisons":records[0].details})
            );
        }
    }
}
