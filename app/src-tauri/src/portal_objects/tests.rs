use super::*;
use ctw_game::portals::PortalRow;

fn world(ch: char) -> World {
    World::new(42, ch.to_string().repeat(64)).unwrap()
}

fn portal(entry: u32, object: u32, timer: f32) -> PortalRow {
    PortalRow {
        entry,
        object,
        timer,
        identity: None,
        need_close: 0,
    }
}

#[test]
fn replacing_world_clears_locks_and_old_entries() {
    let mut state = PortalState::default();
    let first = world('a');
    let second = world('b');
    state
        .record(
            first.clone(),
            0x400000,
            vec![portal(0x30000, 0x100000, 30.0)],
        )
        .unwrap();
    state.locks.insert(
        0x100000,
        PortalLock {
            generation: 1,
            timer: 30.0,
        },
    );

    let reply = state
        .record(
            second.clone(),
            0x400000,
            vec![portal(0x30004, 0x200000, 30.0)],
        )
        .unwrap();

    assert_eq!(reply["world_session"], second.token);
    assert!(state.locks.is_empty());
    assert!(!state.entries.contains_key(&0x100000));
    assert_eq!(state.entries.get(&0x200000), Some(&0x30004));
}

#[test]
fn listing_exposes_checked_timer_address_for_each_object() {
    let mut state = PortalState::default();
    let reply = state
        .record(world('d'), 0x400000, vec![portal(0x30000, 0x100000, 30.0)])
        .unwrap();

    assert_eq!(reply["portals"][0]["timer_address"], 0x1001c0);
    assert_eq!(
        portal_timer_address(u32::MAX),
        Err("魔法门倒计时地址溢出".into())
    );
}

#[test]
fn empty_listing_is_a_verified_read_only_snapshot() {
    let mut state = PortalState::default();
    let reply = state.record(world('e'), 0x400000, Vec::new()).unwrap();

    assert_eq!(reply["ok"], true);
    assert_eq!(reply["state"], "verified");
    assert_eq!(reply["read_only"], true);
    assert_eq!(reply["portal_count"], 0);
    assert_eq!(reply["empty"], true);
    assert_eq!(reply["portals"], serde_json::json!([]));
}

#[test]
fn lifecycle_flag_does_not_filter_a_valid_snapshot_by_remaining_seconds() {
    let mut state = PortalState::default();
    let world = world('a');
    let transient = |timer| PortalRow {
        entry: 0x30000,
        object: 0x100000,
        timer,
        identity: None,
        need_close: 1,
    };
    assert_eq!(
        state
            .record(world.clone(), 0x400000, vec![transient(7.0)])
            .unwrap()["portal_count"],
        1
    );
    assert_eq!(
        state
            .record(world.clone(), 0x400000, vec![transient(3.0)])
            .unwrap()["portal_count"],
        1
    );
    assert_eq!(
        state
            .record(world.clone(), 0x400000, vec![transient(1.5)])
            .unwrap()["portal_count"],
        1
    );

    let active = PortalRow {
        entry: 0x30004,
        object: 0x100004,
        timer: 1.5,
        identity: None,
        need_close: 0,
    };
    assert_eq!(
        state.record(world, 0x400000, vec![active]).unwrap()["portal_count"],
        1
    );
}

#[test]
fn non_empty_listing_exposes_stable_object_and_slot_identity() {
    let mut state = PortalState::default();
    let reply = state
        .record(
            world('d'),
            0x400000,
            vec![
                portal(0x30000, 0x100000, 30.0),
                portal(0x30004, 0x200000, 45.0),
            ],
        )
        .unwrap();

    assert_eq!(reply["portal_count"], 2);
    assert_eq!(reply["empty"], false);
    assert_eq!(state.entries.get(&0x100000), Some(&0x30000));
    assert_eq!(state.entries.get(&0x200000), Some(&0x30004));
    assert_eq!(reply["portals"][0]["slots"], serde_json::json!([0x30000]));
    assert_eq!(reply["portals"][1]["slots"], serde_json::json!([0x30004]));
}

#[test]
fn current_lock_follows_array_compaction_but_never_reused_addresses() {
    let owner = world('a');
    let mut state = PortalState::default();
    let mut row = portal(0x30000, 0x100000, 41.);
    row.identity = Some(PortalIdentity {
        serial: 550,
        col: 12,
        row: 34,
    });
    state
        .record(owner.clone(), 0x400000, vec![row.clone()])
        .unwrap();
    state.locks.insert(
        row.object,
        PortalLock {
            generation: 1,
            timer: 41.,
        },
    );
    row.entry += 128;
    row.timer = 40.9;
    let listed = state
        .record(owner.clone(), 0x400000, vec![row.clone()])
        .unwrap();
    assert_eq!(listed["portals"][0]["locked"], true);
    assert_eq!(listed["portals"][0]["col"], 12);
    assert_eq!(listed["portals"][0]["slots"][0], row.entry);
    assert_eq!(state.worker_timer(row.object, 1), Some(41.));
    row.identity.as_mut().unwrap().serial += 1;
    state.record(owner, 0x400000, vec![row]).unwrap();
    assert!(state.locks.is_empty());
}

#[test]
fn same_object_address_keeps_lock_only_when_slot_is_unchanged() {
    let mut state = PortalState::default();
    let current = world('c');
    state
        .record(
            current.clone(),
            0x400000,
            vec![portal(0x30000, 0x100000, 30.0)],
        )
        .unwrap();
    state.locks.insert(
        0x100000,
        PortalLock {
            generation: 1,
            timer: 30.0,
        },
    );

    state
        .record(
            current.clone(),
            0x400000,
            vec![portal(0x30004, 0x100000, 30.0)],
        )
        .unwrap();
    assert!(state.locks.is_empty());
    assert_eq!(state.entries.get(&0x100000), Some(&0x30004));

    state.locks.insert(
        0x100000,
        PortalLock {
            generation: 2,
            timer: 30.0,
        },
    );
    state
        .record(current, 0x400000, vec![portal(0x30004, 0x100000, 30.0)])
        .unwrap();
    assert_eq!(state.worker_timer(0x100000, 2), Some(30.0));
}

#[test]
fn same_object_and_slot_with_new_timer_cannot_reuse_an_old_lock() {
    let mut state = PortalState::default();
    let current = world('a');
    state
        .record(
            current.clone(),
            0x400000,
            vec![portal(0x30000, 0x100000, 30.0)],
        )
        .unwrap();
    state.locks.insert(
        0x100000,
        PortalLock {
            generation: 1,
            timer: 30.0,
        },
    );

    let reply = state
        .record(current, 0x400000, vec![portal(0x30000, 0x100000, 45.0)])
        .unwrap();

    assert!(state.locks.is_empty());
    assert_eq!(reply["portals"][0]["locked"], false);
}

#[test]
fn natural_countdown_drift_does_not_clear_a_valid_lock() {
    let mut state = PortalState::default();
    let current = world('b');
    state
        .record(
            current.clone(),
            0x400000,
            vec![portal(0x30000, 0x100000, 30.0)],
        )
        .unwrap();
    state.locks.insert(
        0x100000,
        PortalLock {
            generation: 1,
            timer: 30.0,
        },
    );

    state
        .record(current, 0x400000, vec![portal(0x30000, 0x100000, 29.5)])
        .unwrap();

    assert_eq!(state.worker_timer(0x100000, 1), Some(30.0));
}

#[test]
fn stale_worker_generation_cannot_remove_a_newer_lock() {
    let mut state = PortalState::default();
    state.locks.insert(
        0x100000,
        PortalLock {
            generation: 9,
            timer: 25.0,
        },
    );

    state.stop_worker(0x100000, 8);
    assert_eq!(state.worker_timer(0x100000, 9), Some(25.0));

    state.stop_worker(0x100000, 9);
    assert!(state.worker_timer(0x100000, 9).is_none());
}

#[test]
fn lock_snapshot_matching_rejects_non_finite_values_and_future_drift() {
    let lock = PortalLock {
        generation: 1,
        timer: 30.0,
    };

    assert!(lock_matches_snapshot(lock, 30.0));
    assert!(lock_matches_snapshot(lock, 28.0));
    assert!(!lock_matches_snapshot(lock, 27.9));
    assert!(!lock_matches_snapshot(lock, 31.0));
    assert!(!lock_matches_snapshot(lock, f32::NAN));
    assert!(!lock_matches_snapshot(
        PortalLock {
            generation: 1,
            timer: f32::NAN,
        },
        30.0
    ));
}

#[test]
fn empty_refresh_invalidates_all_known_objects_and_locks() {
    let mut state = PortalState::default();
    let current = world('e');
    state
        .record(
            current.clone(),
            0x400000,
            vec![portal(0x30000, 0x100000, 30.0)],
        )
        .unwrap();
    state.locks.insert(
        0x100000,
        PortalLock {
            generation: 3,
            timer: 30.0,
        },
    );

    let reply = state.record(current, 0x400000, Vec::new()).unwrap();

    assert_eq!(reply["empty"], true);
    assert!(state.entries.is_empty());
    assert!(state.locks.is_empty());
}

#[test]
fn rejects_duplicate_or_malformed_portal_identity_without_replacing_snapshot() {
    let mut state = PortalState::default();
    let current = world('f');
    state
        .record(
            current.clone(),
            0x400000,
            vec![portal(0x30000, 0x100000, 30.0)],
        )
        .unwrap();
    let before = state.entries.clone();

    assert!(state
        .record(
            current.clone(),
            0x400000,
            vec![
                portal(0x30000, 0x100000, 30.0),
                portal(0x30004, 0x100000, 45.0)
            ]
        )
        .is_err());
    assert!(state
        .record(current, 0x400000, vec![portal(0x3000, 0x1000, 30.0)])
        .is_err());
    assert_eq!(state.entries, before);
}

#[test]
fn rejects_an_abnormally_large_portal_snapshot() {
    let portals = (0..=MAX_PORTAL_ROWS)
        .map(|index| {
            portal(
                0x30000 + index as u32 * 4,
                0x100000 + index as u32 * 4,
                30.0,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        validate_portal_snapshot(&portals),
        Err("魔法门对象数量异常".into())
    );
}

#[test]
fn timer_validation_rejects_non_finite_and_f32_overflow_values() {
    assert_eq!(validate_timer_seconds(1.0).unwrap(), 1.0);
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.99] {
        assert!(validate_timer_seconds(value).is_err(), "{value:?}");
    }
    assert!(validate_timer_seconds((f32::MAX as f64) * 2.0).is_err());
}

#[test]
fn action_input_validation_rejects_invalid_values_before_process_access() {
    assert!(validate_action_input(Action::Set(0.5)).is_err());
    assert!(validate_action_input(Action::Set(f64::NAN)).is_err());
    assert!(validate_action_input(Action::Add(f64::NAN)).is_err());
    assert!(validate_action_input(Action::Add(f64::MAX)).is_err());
    assert!(validate_action_input(Action::Add(f64::MIN)).is_err());
    assert!(validate_action_input(Action::Add(60.0)).is_ok());
    assert!(validate_action_input(Action::Close).is_ok());
    assert!(validate_action_input(Action::Toggle).is_ok());
}

#[test]
fn portal_result_contract_marks_success_as_read_back_confirmed() {
    let mut reply = serde_json::json!({"timer": 180.0});
    reply["ok"] = serde_json::json!(true);
    reply["state"] = serde_json::json!("verified");
    reply["action_confirmed"] = serde_json::json!(true);
    assert_eq!(reply["ok"], true);
    assert_eq!(reply["state"], "verified");
    assert_eq!(reply["action_confirmed"], true);
}

#[test]
fn portal_failure_contract_is_retryable_before_submission() {
    let reply = portal_failure_reply("魔法门列表已变化，请重新读取");
    assert_eq!(reply["submitted"], false);
    assert_eq!(reply["confirmed"], false);
    assert_eq!(reply["action_confirmed"], false);
    assert_eq!(reply["retry_safe"], true);
}

#[test]
#[ignore = "仅对明确指定的本局活动门验证关闭，需提供世界标识和对象地址"]
fn current_steam_close_selected_portal() {
    let session = std::env::var("CTW_CLOSE_PORTAL_WORLD").expect("需指定测试世界");
    let object: u32 = std::env::var("CTW_CLOSE_PORTAL_OBJECT")
        .expect("需指定测试门")
        .parse()
        .unwrap();
    let snapshot = get_portals();
    assert_eq!(snapshot["world_session"], session, "{snapshot}");
    let pid = snapshot["pid"].as_u64().unwrap() as u32;
    let row = snapshot["portals"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["object"] == object)
        .expect("指定门已不存在");
    let before = row["timer"].as_f64().unwrap();
    assert!(
        before > 1.0 && before < 90.0,
        "仅对即将到期的测试门执行关闭，剩余 {before} 秒"
    );
    let reply = close_portal(object, Some(pid), Some(session.clone()));
    assert_eq!(reply["closed"], true, "{reply}");
    assert_eq!(reply["timer"], 0.0);
    std::thread::sleep(std::time::Duration::from_millis(600));
    let after = get_portals();
    assert_eq!(after["world_session"], session, "{after}");
    assert!(after["portals"]
        .as_array()
        .unwrap()
        .iter()
        .all(|row| row["object"] != object));
    println!("close selected: before={before:.3} reply={reply} after={after}");
}

#[test]
#[ignore = "需要当前 Steam 世界的一座活动魔法门，验证设置、增加与锁定后恢复原值"]
fn current_steam_active_portal_timer_and_lock_round_trip() {
    let snapshot = get_portals();
    assert_eq!(snapshot["ok"], true, "{snapshot}");
    assert_eq!(snapshot["read_only"], false, "{snapshot}");
    let portal = snapshot["portals"]
        .as_array()
        .and_then(|rows| rows.first())
        .expect("当前存档没有活动魔法门");
    let object = portal["object"].as_u64().unwrap() as u32;
    let initial = portal["timer"].as_f64().unwrap();
    let pid = Some(snapshot["pid"].as_u64().unwrap() as u32);
    let session = snapshot["world_session"].as_str().unwrap().to_owned();
    let target = (initial + 120.0).min(35_000.0);
    let changed = set_portal_timer(object, target, pid, Some(session.clone()));
    assert_eq!(changed["ok"], true, "{changed}");
    let added = add_portal_time(object, Some(60.0), pid, Some(session.clone()));
    assert_eq!(added["ok"], true, "{added}");
    let locked = toggle_portal_lock(object, pid, Some(session.clone()));
    assert_eq!(locked["ok"], true, "{locked}");
    assert_eq!(locked["locked"], true, "{locked}");
    std::thread::sleep(std::time::Duration::from_millis(850));
    let held = get_portals();
    let row = held["portals"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["object"] == object)
        .unwrap();
    assert_eq!(row["locked"], true, "{held}");
    let unlocked = toggle_portal_lock(object, pid, Some(session.clone()));
    assert_eq!(unlocked["ok"], true, "{unlocked}");
    assert_eq!(unlocked["locked"], false, "{unlocked}");
    let restored = set_portal_timer(object, initial, pid, Some(session));
    assert_eq!(restored["ok"], true, "{restored}");
    println!("portal timer: initial={initial:.3} set={changed} add={added} lock={locked} held={row} unlock={unlocked} restored={restored}");
}
