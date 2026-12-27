//! 科技树会话的纯数据校验与批量计划。
//!
//! 这里不连接进程，也不执行写入。它只负责把一次读取得到的科技树
//! 固化成可核对的身份，并计算批量操作应处理、已完成和未处理的节点。
//! 真实操作层在同一份计划上逐项执行，页面只展示这里确认过的统计。

use serde_json::{json, Value};
use std::collections::HashSet;

type Result<T> = std::result::Result<T, String>;

const DIGEST_LENGTH: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CompletionPlan {
    pub tree_key: String,
    pub total: usize,
    pub pending: Vec<String>,
    pub already_done: Vec<String>,
}

/// Result of comparing a previously confirmed tree with a later read.
///
/// A mismatch is represented as data instead of being collapsed into one
/// generic error. Callers can show the precise reason and must require a new
/// confirmation whenever `matches` is false.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReentryCheck {
    pub matches: bool,
    pub process_matches: bool,
    pub world_matches: bool,
    pub tree_matches: bool,
    pub expected_tree_key: String,
    pub actual_tree_key: String,
    pub reason: &'static str,
}

fn valid_digest(value: &str, label: &str) -> Result<String> {
    let value = value.trim().to_ascii_lowercase();
    if value.len() != DIGEST_LENGTH || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(format!("{label}格式无效，请重新读取"));
    }
    Ok(value)
}

fn canonical_world_session(world_session: Option<&str>) -> Result<String> {
    match world_session {
        None => Ok(String::new()),
        Some(value) if value.trim().is_empty() => Err("本局标识为空，请重新读取".into()),
        Some(value) => valid_digest(value, "本局标识"),
    }
}

fn canonical_progress(node: &Value, id: &str) -> Result<f64> {
    let Some(value) = node.get("progress") else {
        return Ok(0.0);
    };
    let progress = value
        .as_f64()
        .ok_or_else(|| format!("科技节点 {id} 的进度无效"))?;
    if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
        return Err(format!("科技节点 {id} 的进度超出范围"));
    }
    Ok(progress)
}

fn canonical_nodes(nodes: &[Value]) -> Result<Vec<Value>> {
    if nodes.is_empty() {
        return Err("科技节点为空".into());
    }
    let mut seen = HashSet::new();
    let mut canonical = Vec::with_capacity(nodes.len());
    for (position, node) in nodes.iter().enumerate() {
        let id = node
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .ok_or_else(|| format!("第 {} 个科技节点缺少 id", position + 1))?;
        let state = node
            .get("state")
            .and_then(Value::as_i64)
            .filter(|state| (0..=2).contains(state))
            .ok_or_else(|| format!("科技节点 {id} 的状态无效"))?;
        if !seen.insert(id.to_lowercase()) {
            return Err(format!("科技节点重复：{id}"));
        }
        let group = node
            .get("group")
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("科技节点 {id} 缺少路线编号"))?;
        let index = node
            .get("index")
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("科技节点 {id} 缺少顺序编号"))?;
        let progress = canonical_progress(node, id)?;
        canonical.push(json!({
            "id": id.to_lowercase(),
            "group": group,
            "index": index,
            "state": state,
            "progress": progress
        }));
    }
    Ok(canonical)
}

pub(crate) fn tree_key(pid: u32, world_session: Option<&str>, nodes: &[Value]) -> Result<String> {
    if pid == 0 {
        return Err("游戏进程标识无效，请重新读取科技树".into());
    }
    let canonical = canonical_nodes(nodes)?;
    let world_session = canonical_world_session(world_session)?;
    let payload = serde_json::to_vec(&json!({
        "pid": pid,
        "world_session": world_session,
        "nodes": canonical
    }))
    .map_err(|error| format!("科技树身份序列化失败：{error}"))?;
    Ok(crate::save_snapshots::digest(&payload))
}

pub(crate) fn completion_plan(
    pid: u32,
    world_session: Option<&str>,
    nodes: &[Value],
) -> Result<CompletionPlan> {
    let key = tree_key(pid, world_session, nodes)?;
    let canonical = canonical_nodes(nodes)?;
    let mut pending = Vec::new();
    let mut already_done = Vec::new();
    for node in canonical {
        let id = node["id"].as_str().unwrap_or_default().to_string();
        if node["state"] == 2 {
            already_done.push(id);
        } else {
            pending.push(id);
        }
    }
    Ok(CompletionPlan {
        tree_key: key,
        total: pending.len() + already_done.len(),
        pending,
        already_done,
    })
}

pub(crate) fn completion_reply(
    plan: &CompletionPlan,
    completed: &[String],
    failed: &[Value],
) -> Value {
    completion_reply_checked(plan, completed, failed).unwrap_or_else(|error| {
        // Fail closed. The caller must not receive a successful-looking
        // summary when a worker returned duplicate, unknown, or conflicting
        // node IDs.
        json!({
            "ok": false,
            "protocol_error": true,
            "error": error,
            "tree_key": plan.tree_key,
            "tech_count": plan.total,
            "pending_count": plan.pending.len(),
            "already_done_count": plan.already_done.len(),
            "attempted_count": 0,
            "completed_count": plan.already_done.len(),
            "changed": 0,
            "completed": [],
            "already_done": plan.already_done,
            "failed": [],
            "unprocessed": plan.pending,
            "stopped_after_failure": true,
            "stop_reason": "invalid_result",
            "retry_safe": false,
            "requires_fresh_read": true
        })
    })
}

fn pending_set(plan: &CompletionPlan) -> HashSet<&str> {
    plan.pending.iter().map(String::as_str).collect()
}

fn outcome_id(value: &str, label: &str) -> Result<String> {
    let id = value.trim().to_lowercase();
    if id.is_empty() {
        return Err(format!("{label}缺少节点 id"));
    }
    Ok(id)
}

/// Validate and summarize the only result shape accepted from a batch worker.
///
/// The validation deliberately rejects duplicate IDs, an ID reported as both
/// completed and failed, and IDs outside the captured pending set. This keeps
/// a partial or replayed worker response from being mistaken for a completed
/// tree.
pub(crate) fn completion_reply_checked(
    plan: &CompletionPlan,
    completed: &[String],
    failed: &[Value],
) -> Result<Value> {
    let pending = pending_set(plan);
    let mut completed_ids = Vec::with_capacity(completed.len());
    let mut seen_completed = HashSet::new();
    for id in completed {
        let id = outcome_id(id, "完成结果")?;
        if !pending.contains(id.as_str()) {
            return Err(format!("完成结果包含本次计划外节点：{id}"));
        }
        if !seen_completed.insert(id.clone()) {
            return Err(format!("完成结果包含重复节点：{id}"));
        }
        completed_ids.push(id);
    }

    let mut failed_rows = Vec::with_capacity(failed.len());
    let mut seen_failed = HashSet::new();
    for row in failed {
        let object = row
            .as_object()
            .ok_or("失败结果格式无效，已停止后续科技节点")?;
        let raw_id = object
            .get("id")
            .and_then(Value::as_str)
            .ok_or("失败结果缺少节点 id，已停止后续科技节点")?;
        let id = outcome_id(raw_id, "失败结果")?;
        if !pending.contains(id.as_str()) {
            return Err(format!("失败结果包含本次计划外节点：{id}"));
        }
        if seen_completed.contains(id.as_str()) {
            return Err(format!("节点同时出现在完成和失败结果中：{id}"));
        }
        if !seen_failed.insert(id.clone()) {
            return Err(format!("失败结果包含重复节点：{id}"));
        }
        let mut normalized = row.clone();
        normalized["id"] = json!(id);
        failed_rows.push(normalized);
    }

    let unprocessed = plan
        .pending
        .iter()
        .filter(|id| !seen_completed.contains(id.as_str()) && !seen_failed.contains(id.as_str()))
        .cloned()
        .collect::<Vec<_>>();
    let stopped_after_failure = !failed_rows.is_empty();
    let stop_reason = if stopped_after_failure {
        "failure"
    } else if !unprocessed.is_empty() {
        "early_stop"
    } else {
        "complete"
    };
    let processed = completed_ids.len() + plan.already_done.len();
    let attempted = completed_ids.len() + failed_rows.len();
    let complete = failed_rows.is_empty() && unprocessed.is_empty();
    Ok(json!({
        "ok": complete,
        "tree_key": plan.tree_key,
        "tech_count": plan.total,
        "pending_count": plan.pending.len(),
        "already_done_count": plan.already_done.len(),
        "attempted_count": attempted,
        "completed_count": processed,
        "changed": completed_ids.len(),
        "completed": completed_ids,
        "already_done": plan.already_done,
        "failed": failed_rows,
        "unprocessed": unprocessed,
        "stopped_after_failure": stopped_after_failure,
        "stop_reason": stop_reason,
        // A partial response may already have changed some nodes. The caller
        // must read the tree again before submitting another batch.
        "retry_safe": complete,
        "requires_fresh_read": !complete
    }))
}

/// Compare a captured confirmation with a fresh read after a world re-entry.
///
/// The tree digest is calculated even when the process or world differs so a
/// diagnostic can show the complete comparison. A false result always means
/// that the old confirmation must be discarded.
pub(crate) fn verify_reentry(
    expected_pid: u32,
    expected_world_session: Option<&str>,
    expected_tree_key: &str,
    actual_pid: u32,
    actual_world_session: Option<&str>,
    actual_nodes: &[Value],
) -> Result<ReentryCheck> {
    if expected_pid == 0 || actual_pid == 0 {
        return Err("重进复核缺少有效游戏进程标识".into());
    }
    let expected_world = canonical_world_session(expected_world_session)?;
    let actual_world = canonical_world_session(actual_world_session)?;
    let expected_tree_key = valid_digest(expected_tree_key, "科技树身份")?;
    let actual_tree_key = tree_key(actual_pid, actual_world_session, actual_nodes)?;
    let process_matches = expected_pid == actual_pid;
    let world_matches = expected_world == actual_world;
    let tree_matches = expected_tree_key == actual_tree_key;
    let reason = if !process_matches {
        "游戏进程已变化"
    } else if !world_matches {
        "当前世界已变化"
    } else if !tree_matches {
        "科技树节点快照已变化"
    } else {
        "重进复核通过"
    };
    Ok(ReentryCheck {
        matches: process_matches && world_matches && tree_matches,
        process_matches,
        world_matches,
        tree_matches,
        expected_tree_key,
        actual_tree_key,
        reason,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nodes(states: &[i64]) -> Vec<Value> {
        states
            .iter()
            .enumerate()
            .map(|(index, state)| {
                json!({
                    "id": format!("node_{index}"),
                    "group": index % 2,
                    "index": index,
                    "state": state,
                    "progress": if *state == 2 { 1.0 } else { 0.0 }
                })
            })
            .collect()
    }

    #[test]
    fn plan_separates_pending_and_already_done() {
        let plan = completion_plan(12, Some(&"a".repeat(64)), &nodes(&[0, 2, 1])).unwrap();
        assert_eq!(plan.total, 3);
        assert_eq!(plan.pending, ["node_0", "node_2"]);
        assert_eq!(plan.already_done, ["node_1"]);
    }

    #[test]
    fn tree_key_changes_when_world_or_state_changes() {
        let rows = nodes(&[0, 1]);
        let a = tree_key(12, Some(&"a".repeat(64)), &rows).unwrap();
        let b = tree_key(12, Some(&"b".repeat(64)), &rows).unwrap();
        let mut changed = rows.clone();
        changed[0]["state"] = json!(2);
        let c = tree_key(12, Some(&"a".repeat(64)), &changed).unwrap();
        assert_ne!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn rejects_duplicate_or_malformed_nodes() {
        let mut rows = nodes(&[0, 1]);
        rows[1]["id"] = json!("NODE_0");
        assert!(completion_plan(1, None, &rows).is_err());
        rows = nodes(&[0, 1]);
        rows[0]["state"] = json!(9);
        assert!(completion_plan(1, None, &rows).is_err());
    }

    #[test]
    fn reply_counts_success_failure_and_unprocessed_separately() {
        let plan = completion_plan(1, None, &nodes(&[0, 2, 0])).unwrap();
        let reply = completion_reply(
            &plan,
            &["node_0".into()],
            &[json!({"id":"node_2","error":"失败"})],
        );
        assert_eq!(reply["tech_count"], 3);
        assert_eq!(reply["pending_count"], 2);
        assert_eq!(reply["already_done_count"], 1);
        assert_eq!(reply["attempted_count"], 2);
        assert_eq!(reply["completed_count"], 2);
        assert_eq!(reply["changed"], 1);
        assert_eq!(reply["unprocessed"], json!([]));
        assert_eq!(reply["stopped_after_failure"], true);
        assert_eq!(reply["stop_reason"], "failure");
        assert_eq!(reply["retry_safe"], false);
        assert_eq!(reply["requires_fresh_read"], true);
    }

    #[test]
    fn reply_retains_nodes_after_an_early_stop() {
        let plan = completion_plan(1, None, &nodes(&[0, 0, 0])).unwrap();
        let reply = completion_reply(
            &plan,
            &["node_0".into()],
            &[json!({"id":"node_1","error":"切档"})],
        );
        assert_eq!(reply["unprocessed"], json!(["node_2"]));
        assert_eq!(reply["stopped_after_failure"], true);
        assert_eq!(reply["stop_reason"], "failure");
    }

    #[test]
    fn rejects_invalid_process_world_and_progress_identity_inputs() {
        let rows = nodes(&[0, 2]);
        assert!(tree_key(0, None, &rows).is_err());
        assert!(tree_key(1, Some("short"), &rows).is_err());
        assert!(tree_key(1, Some(&"g".repeat(64)), &rows).is_err());
        let mut invalid = rows.clone();
        invalid[0]["progress"] = json!(1.5);
        assert!(tree_key(1, None, &invalid).is_err());
        invalid[0]["progress"] = json!("0");
        assert!(tree_key(1, None, &invalid).is_err());
    }

    #[test]
    fn rejects_duplicate_unknown_and_conflicting_worker_results() {
        let plan = completion_plan(1, None, &nodes(&[0, 0, 2])).unwrap();
        let duplicate = completion_reply(&plan, &["node_0".into(), "node_0".into()], &[]);
        assert_eq!(duplicate["ok"], false);
        assert_eq!(duplicate["protocol_error"], true);
        assert_eq!(duplicate["retry_safe"], false);
        assert_eq!(duplicate["requires_fresh_read"], true);
        assert_eq!(duplicate["unprocessed"], json!(["node_0", "node_1"]));

        let unknown = completion_reply(&plan, &["other".into()], &[]);
        assert_eq!(unknown["protocol_error"], true);

        let conflict = completion_reply(
            &plan,
            &["node_0".into()],
            &[json!({"id":"node_0", "error":"重复回报"})],
        );
        assert_eq!(conflict["protocol_error"], true);
        assert_eq!(conflict["completed_count"], 1);
        assert_eq!(conflict["changed"], 0);
    }

    #[test]
    fn reentry_requires_the_same_process_world_and_ordered_tree_snapshot() {
        let rows = nodes(&[0, 2, 1]);
        let world = "a".repeat(64);
        let key = tree_key(12, Some(&world), &rows).unwrap();

        let same = verify_reentry(12, Some(&world), &key, 12, Some(&world), &rows).unwrap();
        assert!(same.matches);
        assert!(same.process_matches && same.world_matches && same.tree_matches);

        let different_pid =
            verify_reentry(12, Some(&world), &key, 13, Some(&world), &rows).unwrap();
        assert!(!different_pid.matches);
        assert_eq!(different_pid.reason, "游戏进程已变化");

        let other_world = "b".repeat(64);
        let different_world =
            verify_reentry(12, Some(&world), &key, 12, Some(&other_world), &rows).unwrap();
        assert!(!different_world.matches);
        assert_eq!(different_world.reason, "当前世界已变化");

        let mut reordered = rows.clone();
        reordered.reverse();
        let different_tree =
            verify_reentry(12, Some(&world), &key, 12, Some(&world), &reordered).unwrap();
        assert!(!different_tree.matches);
        assert_eq!(different_tree.reason, "科技树节点快照已变化");
    }

    #[test]
    fn completed_plan_is_explicitly_complete_and_sequential_repeat_is_empty() {
        let rows = nodes(&[0, 2]);
        let first = completion_plan(1, None, &rows).unwrap();
        let first_reply = completion_reply(&first, &["node_0".into()], &[]);
        assert_eq!(first_reply["ok"], true);
        assert_eq!(first_reply["stop_reason"], "complete");

        let second_rows = nodes(&[2, 2]);
        let second = completion_plan(1, None, &second_rows).unwrap();
        assert!(second.pending.is_empty());
        let second_reply = completion_reply(&second, &[], &[]);
        assert_eq!(second_reply["ok"], true);
        assert_eq!(second_reply["changed"], 0);
        assert_eq!(second_reply["stop_reason"], "complete");
        assert_eq!(second_reply["retry_safe"], true);
        assert_eq!(second_reply["requires_fresh_read"], false);
    }
}
