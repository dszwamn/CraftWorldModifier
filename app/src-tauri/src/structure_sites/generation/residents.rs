//! 同一世界内两次生物名单的只读差异。调用方负责核对世界和选择采样时机。
use ctw_game::{CreatureRow, Game};
use serde_json::{json, Value};
use std::collections::HashMap;

// 身份字段仅用于本次核对，不序列化名单、地址或诊断表的键。
pub(super) struct Snapshot {
    rows: Vec<CreatureRow>,
    unknown: u32,
}

pub(super) fn read(p: &mut ctw_memory::LiveProcess) -> Result<Snapshot, String> {
    let base = p.base;
    let game = Game::new(p, base);
    let (mut rows, unknown) = game.scan_creatures_with_diagnostics()?;
    for row in &mut rows {
        if let Some(id) = game.room_spawn_identity(row) {
            row.id = id;
        }
    }
    Ok(Snapshot {
        rows,
        unknown: unknown.values().sum(),
    })
}

// data/creatures.xml 的 params/ai 由多个变种共用。生命值也不能证明皮肤或变种。
fn family(id: &str) -> Option<&'static str> {
    match id {
        "dead_lord" => Some("vampire_guard"),
        "primal_lava_golem" => Some("golem"),
        "zombie_solder" => Some("zombie"),
        _ => None,
    }
}

fn arrivals(before: &Snapshot, after: &Snapshot) -> HashMap<(&'static str, usize, usize), usize> {
    // 在筛选坐标和种类前统计两帧。任一身份在基线出现或在后帧冲突都排除。
    // entry 是可移动的管理器槽位，不能用它判断对象是否新增。
    let mut objects = HashMap::new();
    let mut serials = HashMap::new();
    for row in before.rows.iter().chain(&after.rows) {
        *objects.entry(row.object).or_insert(0usize) += 1;
        if let Some(serial) = row.serial {
            *serials.entry(serial).or_insert(0usize) += 1;
        }
    }

    let mut counts = HashMap::new();
    for creature in &after.rows {
        let (Some(serial), Some(pos)) = (creature.serial, creature.position) else {
            continue;
        };
        if matches!(creature.object, 0 | u32::MAX)
            || matches!(serial, 0 | u32::MAX)
            || objects[&creature.object] != 1
            || serials[&serial] != 1
            || matches!(creature.id, "" | "base_mob")
            || creature.hp.is_some_and(|hp| !hp.is_finite() || hp <= 0.0)
        {
            continue;
        }
        let (Ok(col), Ok(row)) = (usize::try_from(pos.col), usize::try_from(pos.row)) else {
            continue;
        };
        *counts.entry((creature.id, col, row)).or_default() += 1;
    }
    counts
}

/// expected 已是世界格坐标。逐条保序，每只新增生物最多匹配一个标记。
/// candidates 包含 confirmed。missing 仅表示该次名单没有可匹配的新增生物。
pub(super) fn compare(
    before: &Snapshot,
    after: &Snapshot,
    expected: &[(String, usize, usize)],
) -> Value {
    let mut available = arrivals(before, after);
    let mut take = |id, col, row| {
        let count = available.get_mut(&(id, col, row))?;
        *count = count.checked_sub(1)?;
        Some(id)
    };
    // 先为所有精确 ID 留出名额，避免较早的变种标记抢走后面的精确匹配。
    let exact: Vec<_> = expected
        .iter()
        .map(|(id, col, row)| take(id.as_str(), *col, *row))
        .collect();
    let mut confirmed = 0usize;
    let mut candidates = 0usize;
    let mut rows = Vec::with_capacity(expected.len());
    for ((id, col, row), hit) in expected.iter().zip(exact) {
        let observed = hit.or_else(|| take(family(id)?, *col, *row));
        let status = if hit.is_some() {
            confirmed += 1;
            "confirmed"
        } else if observed.is_some() {
            "candidate"
        } else {
            "missing"
        };
        candidates += usize::from(observed.is_some());
        rows.push(json!({
            "id": id, "col": col, "row": row, "status": status, "observed_id": observed
        }));
    }
    json!({
        "expected": expected.len(), "confirmed": confirmed, "candidates": candidates,
        "rows": rows, "unknown_before": before.unknown, "unknown_after": after.unknown
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_game::creatures::CreaturePosition;

    fn snapshot(rows: impl Into<Vec<CreatureRow>>) -> Snapshot {
        Snapshot {
            rows: rows.into(),
            unknown: 0,
        }
    }

    fn creature(id: &'static str, n: u32) -> CreatureRow {
        CreatureRow {
            entry: 0x12000 + 4 * n,
            object: 0x20000 + 0x1000 * n,
            vtable_rva: 0x345678,
            serial: Some(n),
            id,
            name: "测试生物",
            category: "monster",
            hp: Some(5.0),
            secure: true,
            editable: false,
            position: Some(CreaturePosition {
                x: 270.0,
                y: 390.0,
                col: 4,
                row: 6,
            }),
        }
    }

    fn marker(id: &str) -> (String, usize, usize) {
        (id.into(), 4, 6)
    }

    #[test]
    fn shared_ai_even_with_xml_health_is_only_a_candidate_and_exposes_no_identity() {
        let mut guard = creature("vampire_guard", 1);
        guard.hp = Some(666.0);
        let mut before = snapshot([]);
        before.unknown = 3;
        let mut after = snapshot([guard, creature("zombie", 2)]);
        after.unknown = 7;
        let expected = [marker("zombie_solder"), marker("dead_lord")];
        assert_eq!(
            compare(&before, &after, &expected),
            json!({
                "expected": 2, "confirmed": 0, "candidates": 2,
                "unknown_before": 3, "unknown_after": 7,
                "rows": [
                    {"id":"zombie_solder","col":4,"row":6,"status":"candidate","observed_id":"zombie"},
                    {"id":"dead_lord","col":4,"row":6,"status":"candidate","observed_id":"vampire_guard"}
                ]
            })
        );
    }

    #[test]
    fn repeated_markers_consume_distinct_creatures_and_keep_input_order() {
        // 精确变种 ID 是模拟的，当前名单只能给出这两个变种的大类。
        let after = snapshot([
            creature("zombie", 1),
            creature("dead_lord", 2),
            creature("zombie_solder", 3),
        ]);
        let expected = [
            marker("zombie_solder"),
            marker("dead_lord"),
            marker("zombie_solder"),
            marker("zombie_solder"),
        ];
        let result = compare(&snapshot([]), &after, &expected);
        assert_eq!(result["expected"], 4);
        assert_eq!(result["confirmed"], 2);
        assert_eq!(result["candidates"], 3);
        let rows = result["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0]["status"], "confirmed");
        assert_eq!(rows[1]["observed_id"], "dead_lord");
        assert_eq!(rows[2]["status"], "candidate");
        assert_eq!(rows[3]["status"], "missing");
        assert!(rows[3]["observed_id"].is_null());
    }

    #[test]
    fn later_exact_id_has_priority_over_family_fallback() {
        let after = snapshot([creature("zombie", 1)]);
        let expected = [marker("zombie_solder"), marker("zombie")];
        let result = compare(&snapshot([]), &after, &expected);
        assert_eq!(result["rows"][0]["status"], "missing");
        assert_eq!(result["rows"][1]["status"], "confirmed");
        assert_eq!(result["candidates"], 1);
    }

    #[test]
    fn each_cell_including_origin_has_its_own_repeatable_supply() {
        let mut origin = creature("zombie", 1);
        origin.position = Some(CreaturePosition {
            x: 30.0,
            y: 30.0,
            col: 0,
            row: 0,
        });
        let before = snapshot([]);
        let after = snapshot([origin, creature("zombie", 2), creature("zombie", 3)]);
        let expected = [
            ("zombie_solder".into(), 0, 0),
            ("zombie_solder".into(), 0, 0),
            marker("zombie_solder"),
            marker("zombie_solder"),
        ];
        let result = compare(&before, &after, &expected);
        assert_eq!(result["candidates"], 3);
        assert_eq!(result["rows"][0]["status"], "candidate");
        assert_eq!(result["rows"][1]["status"], "missing");
        assert_eq!(result["rows"][2]["status"], "candidate");
        assert_eq!(result["rows"][3]["status"], "candidate");
        assert_eq!(compare(&before, &after, &expected), result);
    }

    #[test]
    fn baseline_blocks_either_identity_even_if_type_or_position_changes() {
        let mut old = creature("skeleton", 1);
        old.position = None;
        let mut same_object = creature("zombie", 2);
        same_object.object = old.object;
        let mut same_serial = creature("zombie", 3);
        same_serial.serial = old.serial;
        let mut reused_slot = creature("vampire_guard", 4);
        reused_slot.entry = old.entry;
        let before = snapshot([old]);
        let after = snapshot([same_object, same_serial, reused_slot]);
        let expected = [marker("zombie_solder"), marker("dead_lord")];
        let result = compare(&before, &after, &expected);
        assert_eq!(result["rows"][0]["status"], "missing");
        assert_eq!(result["rows"][1]["status"], "candidate");
        assert_eq!(result["candidates"], 1);
    }

    #[test]
    fn baseline_without_registration_still_reserves_its_object() {
        let current = creature("zombie", 1);
        let mut old = current.clone();
        old.serial = None;
        old.position = None;
        let result = compare(
            &snapshot([old]),
            &snapshot([current]),
            &[marker("zombie_solder")],
        );
        assert_eq!(result["candidates"], 0);
    }

    #[test]
    fn conflicting_identities_are_rejected_before_filtering_positions_and_types() {
        let zombie = creature("zombie", 1);
        let guard = creature("vampire_guard", 2);
        let mut same_object = creature("skeleton", 3);
        same_object.object = zombie.object;
        same_object.position = None;
        let mut same_serial = creature("skeleton", 4);
        same_serial.serial = guard.serial;
        let duplicate = creature("zombie_solder", 5);
        let after = snapshot([
            zombie,
            guard,
            same_object,
            same_serial,
            duplicate.clone(),
            duplicate,
        ]);
        let expected = [marker("zombie_solder"), marker("dead_lord")];
        let result = compare(&snapshot([]), &after, &expected);
        assert_eq!(result["confirmed"], 0);
        assert_eq!(result["candidates"], 0);
    }

    #[test]
    fn missing_or_wrong_cell_never_matches_even_on_integer_wraparound() {
        let mut left = creature("zombie", 1);
        left.position.as_mut().unwrap().col -= 1;
        let mut below = creature("zombie", 2);
        below.position.as_mut().unwrap().row += 1;
        let mut negative = creature("zombie", 3);
        negative.position.as_mut().unwrap().col = -1;
        let mut unlocated = creature("zombie", 4);
        unlocated.position = None;
        let after = snapshot([
            left,
            below,
            negative,
            unlocated,
            creature("vampire_guard", 5),
        ]);
        let expected = [
            marker("zombie_solder"),
            ("zombie_solder".into(), usize::MAX, 6),
        ];
        let result = compare(&snapshot([]), &after, &expected);
        assert_eq!(result["candidates"], 0);
        assert_eq!(result["rows"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn invalid_identity_dead_rows_and_unrelated_classes_are_not_evidence() {
        let mut rows = vec![creature("skeleton", 1), creature("base_mob", 2)];
        for (n, serial) in [(3, None), (4, Some(0)), (5, Some(u32::MAX))] {
            let mut invalid = creature("zombie", n);
            invalid.serial = serial;
            rows.push(invalid);
        }
        let mut dead = creature("zombie", 6);
        dead.hp = Some(0.0);
        let mut invalid = creature("zombie", 7);
        invalid.object = 0;
        rows.extend([dead, invalid]);
        let result = compare(&snapshot([]), &snapshot(rows), &[marker("zombie_solder")]);
        assert_eq!(result["candidates"], 0);
    }

    #[test]
    fn empty_request_does_not_count_unclaimed_arrivals() {
        let after = snapshot([creature("zombie", 1)]);
        let result = compare(&snapshot([]), &after, &[]);
        assert_eq!(result["expected"], 0);
        assert_eq!(result["confirmed"], 0);
        assert_eq!(result["candidates"], 0);
        assert_eq!(result["rows"], json!([]));
    }
}
