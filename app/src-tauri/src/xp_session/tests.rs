use super::*;
fn frame(xp: i32) -> XpState {
    let thresholds = vec![0, 100, 200, 400, 800];
    let index = thresholds.partition_point(|x| *x <= xp);
    XpState {
        xp,
        level: index as i32,
        start: thresholds[index - 1],
        next: thresholds[index],
        thresholds,
        target_supported: true,
    }
}
fn world(k: &str) -> World {
    World::new(110, k.repeat(64)).unwrap()
}

#[test]
fn same_level_and_promotion_are_separate() {
    let s = frame(150);
    let before = Expected::from(&s);
    assert_eq!(plan(&s, before, "progress", Some(50.)), Ok(Goal::Same));
    assert_eq!(
        plan(&s, before, "progress", Some(12.5)),
        Ok(Goal::Progress(112))
    );
    assert_eq!(
        plan(&s, before, "next_minus_one", None),
        Ok(Goal::Progress(199))
    );
    assert_eq!(plan(&s, before, "next", None), Ok(Goal::Promote(200)));
    assert_eq!(plan(&s, before, "level", Some(4.)), Ok(Goal::Promote(400)));
    for (op, n) in [
        ("set", 200.),
        ("set", 110.1),
        ("level", 1.),
        ("level", 2.),
        ("add_levels", 0.),
        ("set", 99.),
        ("level", 5.),
        ("progress", 100.),
    ] {
        assert!(plan(&s, before, op, Some(n)).is_err(), "{op}/{n}");
    }
    let last = frame(415);
    assert!(plan(&last, Expected::from(&last), "next", None).is_err());
    assert!(plan(&last, Expected::from(&last), "max_level", None).is_err());
}
#[test]
fn missing_or_inconsistent_start_cannot_be_used_as_a_real_threshold() {
    let mut s = frame(150);
    s.start = 0;
    assert!(plan(&s, Expected::from(&s), "progress", Some(40.)).is_err());
    assert!(Expected::from(&frame(0)).valid());
    s.level = 1;
    s.start = 10;
    assert!(!Expected::from(&s).valid());
}
#[test]
fn same_process_old_progress_or_changed_level_table_stops() {
    let s = frame(150);
    let old = Expected::from(&s);
    for changed in [
        Expected { xp: 155, ..old },
        Expected { level: 3, ..old },
        Expected {
            level_start_xp: 98,
            ..old
        },
        Expected {
            next_xp: 250,
            ..old
        },
    ] {
        assert!(plan(&s, changed, "next", None).is_err());
    }
    assert!(old.same_level(Expected::from(&frame(199))));
    assert!(!old.same_level(Expected::from(&frame(200))));
    assert!(!old.same_level(Expected { xp: 90, ..old }));
}

#[test]
fn a_partial_or_unrelated_gain_never_confirms_a_level() {
    let before = frame(150);
    assert!(confirmed_level(&before, &frame(400), 400));
    for actual in [151, 199, 200, 401] {
        assert!(!confirmed_level(&before, &frame(actual), 400))
    }
    let mut changed = frame(400);
    changed.thresholds[1] = 101;
    assert!(!confirmed_level(&before, &changed, 400));
    let mut partial = before;
    partial.target_supported = false;
    assert!(confirmed_level(&partial, &frame(200), 200));
    assert!(!confirmed_level(&partial, &frame(400), 400));
}

#[test]
fn stale_worker_cannot_stop_or_reapply_a_new_lock() {
    let mut s = State::default();
    let a = world("a");
    let b = world("b");
    let n = Expected::from(&frame(150));
    let first = s.start(a.clone(), n).unwrap();
    assert!(s.stop(&b).is_err());
    assert!(s.start(b.clone(), n).is_err());
    s.stop(&a).unwrap();
    let second = s.start(b.clone(), n).unwrap();
    assert!(!s.tick(first, |_, _| panic!("old lock")));
    assert!(s.tick(second, |o, t| {
        assert_eq!(o, &b);
        assert_eq!(t, n);
        Ok(())
    }));
    assert!(!s.tick(second, |_, _| Err("changed".into())));
    assert_eq!(s.error.as_deref(), Some("changed"));
    assert!(s.held.is_none());
    assert!(!s.tick(second, |_, _| panic!("disabled lock")));
}

#[test]
fn untrusted_requests_fail_before_process_access() {
    assert!(World::new(0, "0".repeat(64)).is_err());
    assert!(serde_json::from_value::<Expected>(json!({"xp":100,"level":1})).is_err());
    assert!(configure(world("b"), true, None).is_err());
    let bad = Expected {
        xp: 1,
        level: 0,
        level_start_xp: 0,
        next_xp: 11,
    };
    assert!(State::default().start(world("a"), bad).is_err());
}

#[test]
#[ignore = "需要正在运行的 Steam 27501645 存档，仅用于现场回归"]
fn current_steam_progress_write_failure_keeps_the_original_value() {
    let state = crate::get_xp_control_state();
    assert_eq!(state["ok"], true, "{state}");
    let pid = state["pid"].as_u64().unwrap() as u32;
    let world_session = state["world_session"].as_str().unwrap().to_owned();
    let before = Expected {
        xp: state["xp"].as_i64().unwrap() as i32,
        level: state["level"].as_i64().unwrap() as i32,
        level_start_xp: state["level_start_xp"].as_i64().unwrap() as i32,
        next_xp: state["next_xp"].as_i64().unwrap() as i32,
    };
    let target = if before.xp + 1 < before.next_xp {
        before.xp + 1
    } else {
        before.xp - 1
    };
    assert!((before.level_start_xp..before.next_xp).contains(&target));
    let applied = crate::xp_apply_progress(
        pid,
        world_session.clone(),
        before,
        "set".into(),
        Some(f64::from(target)),
    );
    if applied["ok"] == true {
        let after: Expected = serde_json::from_value(applied["after"].clone()).unwrap();
        let restored = crate::xp_apply_progress(
            pid,
            world_session,
            after,
            "set".into(),
            Some(f64::from(before.xp)),
        );
        assert_eq!(restored["ok"], true, "{restored}");
        assert_eq!(restored["after"]["xp"], before.xp);
    } else {
        let current = crate::get_xp_control_state();
        assert_eq!(current["ok"], true, "{current}");
        assert_eq!(current["xp"], before.xp);
        eprintln!("current Steam progress write rejected safely: {applied}");
    }
}

#[test]
#[ignore = "需要正在运行的 Steam 27501645 存档，跨级后恢复原始经验和等级"]
fn current_steam_cross_level_write_reads_back_and_restores() {
    let state = crate::get_xp_control_state();
    assert_eq!(state["ok"], true, "{state}");
    assert_eq!(
        state["target_supported"], true,
        "当前版本等级表未完整定位：{state}"
    );
    let pid = state["pid"].as_u64().unwrap() as u32;
    let world_session = state["world_session"].as_str().unwrap().to_owned();
    let before = Expected {
        xp: state["xp"].as_i64().unwrap() as i32,
        level: state["level"].as_i64().unwrap() as i32,
        level_start_xp: state["level_start_xp"].as_i64().unwrap() as i32,
        next_xp: state["next_xp"].as_i64().unwrap() as i32,
    };
    let applied = crate::xp_apply_progress(pid, world_session, before, "next".into(), None);
    if applied["ok"] != true {
        let current = crate::get_xp_control_state();
        assert_eq!(current["xp"], before.xp);
        assert_eq!(current["level"], before.level);
        panic!("跨级经验写入失败：{applied}");
    }
    assert_eq!(applied["readback_ok"], true, "跨级经验读回失败：{applied}");
    assert_eq!(applied["after"]["level"], before.level + 1);
    assert_eq!(applied["after"]["xp"], before.next_xp);

    let mut process = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
    let base = process.base;
    let object = {
        let game = ctw_game::Game::new(&mut process, base);
        game.peek_i32(base + game.reads.levels)
            .map(|value| value as u32)
            .unwrap()
    };
    let _pause = process.suspend().unwrap();
    let mut game = ctw_game::Game::new(&mut process, base);
    game.write_i32(object + ctw_game::offsets::XP_VALUE, before.xp)
        .unwrap();
    game.write_i32(object + ctw_game::offsets::XP_LEVEL, before.level)
        .unwrap();
    assert_eq!(
        game.peek_i32(object + ctw_game::offsets::XP_VALUE),
        Some(before.xp)
    );
    assert_eq!(
        game.peek_i32(object + ctw_game::offsets::XP_LEVEL),
        Some(before.level)
    );
}

#[cfg(test)]
mod promotion {
    use super::*;
    use ctw_memory::{MemError, MemorySource, MockMemory, STEAM_27594712};
    const BASE: u32 = 0x500000;
    const OBJECT: u32 = 0x21000000;
    const TABLE: u32 = 0x22000000;
    const LEVELS: [i32; 8] = [0, 100, 200, 400, 800, 1400, 2100, 3200];

    struct Levels {
        bytes: MockMemory,
        calls: usize,
        fail: Vec<usize>,
    }
    impl MemorySource for Levels {
        fn read_build(&self) -> Option<u32> {
            Some(STEAM_27594712)
        }
        fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
            self.bytes.read(addr, len)
        }
        fn write(&mut self, addr: u32, data: &[u8]) -> ctw_memory::Result<()> {
            self.calls += 1;
            if self.fail.contains(&self.calls) {
                return Err(MemError::Io("fixture".into()));
            }
            self.bytes.write(addr, data)
        }
    }
    fn sample(xp: i32) -> Levels {
        let mut bytes = MockMemory::new();
        let layout = ctw_game::read_layout::ReadLayout::for_build(Some(STEAM_27594712));
        bytes.map(BASE + layout.levels, OBJECT.to_le_bytes().to_vec());
        let level = LEVELS.partition_point(|x| *x <= xp) as i32;
        bytes.map(OBJECT, vec![0; 24]);
        for (offset, value) in [
            (ctw_game::offsets::XP_LEVEL, level),
            (ctw_game::offsets::XP_VALUE, xp),
            (ctw_game::offsets::XP_TABLE, TABLE as i32),
        ] {
            bytes.write(OBJECT + offset, &value.to_le_bytes()).unwrap();
        }
        let stride = ctw_game::offsets::XP_ENTRY_SIZE as usize;
        let mut table = vec![0u8; (LEVELS.len() + 1) * stride];
        for (index, n) in LEVELS.iter().enumerate() {
            let i = index * stride + 4;
            table[i..i + 4].copy_from_slice(&n.to_le_bytes());
        }
        bytes.map(TABLE, table);
        Levels {
            bytes,
            calls: 0,
            fail: Vec::new(),
        }
    }
    fn run(memory: &mut Levels, action: &str, goal: Option<f64>) -> Value {
        let mut g = ctw_game::Game::new(memory, BASE);
        let before = xp_control::read(&mut g, None).unwrap();
        let Goal::Promote(target) = plan(&before, Expected::from(&before), action, goal).unwrap()
        else {
            panic!("wrong goal")
        };
        let mut receipt = promote_checked(&mut g, None, &before, target).unwrap();
        receipt["pid"] = json!(123);
        receipt["world_session"] = json!("b".repeat(64));
        receipt
    }
    #[test]
    fn current_build_receipts_for_next_target_and_ceiling() {
        let mut replies = Vec::new();
        for (xp, action, goal, level, value) in [
            (199, "next", None, 3, 200),
            (200, "level", Some(5.), 5, 800),
            (800, "level", Some(6.), 6, 1400),
            (1400, "level", Some(7.), 7, 2100),
        ] {
            let mut m = sample(xp);
            let result = run(&mut m, action, goal);
            assert_eq!(result["ok"], true, "{result}");
            assert_eq!(result["native"], false);
            assert_eq!(result["readback_ok"], true);
            assert_eq!(result["requested_xp"], value);
            assert_eq!(result["before"]["xp"], xp);
            assert_eq!(result["after"]["level"], level);
            assert_eq!(result["after"]["xp"], value);
            assert_eq!(result["after"]["level_start_xp"], value);
            assert_eq!(result["after"]["next_xp"], LEVELS[level as usize]);
            assert_eq!(m.calls, 2);
            replies.push(result);
        }
        // Hand the exact serialized responses to the browser regression.
        println!("CTW_XP_RECEIPTS={}", json!(replies));
    }
    #[test]
    fn failed_promotion_checks_both_restorations_and_never_confirms_partial_progress() {
        for failures in [vec![1], vec![2], vec![2, 3]] {
            let mut m = sample(199);
            m.fail = failures.clone();
            let initial = m.bytes.snapshot();
            let result = run(&mut m, "next", None);
            let restored = m.bytes.snapshot() == initial;
            assert_eq!(result["ok"], false);
            assert_eq!(result["rolled_back"], restored);
            assert_eq!(result["retry_safe"], restored);
            assert_eq!(result["submitted"], !restored);
            assert_eq!(restored, failures.len() == 1);
            assert_eq!(m.calls, failures[0] + 2);
        }
    }
    #[test]
    fn stale_level_window_rejects_without_touching_progress() {
        let mut m = sample(150);
        let mut g = ctw_game::Game::new(&mut m, BASE);
        let mut before = xp_control::read(&mut g, None).unwrap();
        before.xp += 1;
        assert!(promote_checked(&mut g, None, &before, 200).is_err());
        assert_eq!(m.calls, 0);
    }
}
