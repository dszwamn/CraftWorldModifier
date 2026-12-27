use super::*;
use crate::world_session::identity;

fn wallet() -> Wallet {
    Wallet {
        world: Some("a".to_owned()),
        ..Default::default()
    }
}

fn rule() -> GoldRule {
    clean_gold_rule("floor", Some(100), Some(500), None).unwrap()
}

#[test]
fn session_changes_with_process_world_grid_or_dimensions() {
    let dims = (1, 2, 3, 4, 5., 6.);
    let token = identity(123, 456, dims);
    assert_eq!(token.len(), 64);
    assert_eq!(token, identity(123, 456, dims));
    assert_ne!(token, identity(124, 456, dims));
    assert_ne!(token, identity(123, 789, dims));
    for other in [
        (2, 2, 3, 4, 5., 6.),
        (1, 1, 3, 4, 5., 6.),
        (1, 2, 4, 3, 5., 6.),
        (1, 2, 3, 4, 5., 7.),
    ] {
        assert_ne!(token, identity(123, 456, other));
    }
}

#[test]
fn restore_tracks_latest_success_only_including_zero_and_noop() {
    let mut w = wallet();
    w.record(18, 0, true);
    w.record(0, 200, true);
    w.record(200, 200, true);
    assert_eq!(w.request("a", 200, "restore", Some(0.), Some(200)), Ok(0));
    assert!(w
        .request("a", 200, "restore", Some(18.), Some(200))
        .is_err());
    assert!(w.request("a", 200, "restore", None, Some(200)).is_err());
    w.record(200, 0, false);
    assert!(w.request("a", 0, "restore", Some(200.), Some(0)).is_err());
}

#[test]
fn stale_balance_world_and_failed_read_invalidate_restore() {
    for (world, amount) in [
        (Some("b"), Some(100)),
        (Some("a"), Some(90)),
        (None, Some(100)),
        (Some("a"), None),
    ] {
        let mut w = wallet();
        w.record(1, 100, true);
        w.observe(world, amount);
        assert!(w.request("a", 100, "restore", Some(1.), Some(100)).is_err());
    }
    assert!(wallet().request("a", 4, "set", Some(3.), Some(5)).is_err());
}

#[test]
fn targets_reject_invalid_input_and_clamp_arithmetic() {
    let mut w = wallet();
    let mut op = |name: &str, value: f64| w.request("a", 51, name, Some(value), Some(51));
    assert_eq!(op("set", 0.), Ok(0));
    assert_eq!(op("add", -60.), Ok(0));
    assert_eq!(op("add", 2e9), Ok(2_000_000_000));
    assert_eq!(op("multiply", 1.5), Ok(77));
    assert_eq!(op("percent", 50.), Ok(26));
    for (name, value) in [
        ("set", 1.5),
        ("set", -1.),
        ("set", 2e9 + 1.),
        ("add", f64::NAN),
        ("percent", -1.),
        ("multiply", f64::INFINITY),
        ("bad", 1.),
    ] {
        assert!(op(name, value).is_err());
    }
}

#[test]
fn floor_fixed_and_range_respect_only_their_own_limits() {
    let range = rule();
    for (n, expected) in [
        (0, Some(100)),
        (100, None),
        (250, None),
        (500, None),
        (501, Some(500)),
    ] {
        assert_eq!(gold_target(&range, n), expected);
    }
    let floor = clean_gold_rule("floor", Some(1), None, None).unwrap();
    assert_eq!(gold_target(&floor, 700), None);
    let fixed = clean_gold_rule("fixed", Some(40), Some(5), Some(50)).unwrap();
    assert_eq!((fixed.floor, fixed.ceiling), (None, None));
    assert_eq!(gold_target(&fixed, 700), Some(50));
    assert_eq!(gold_target(&fixed, 50), None);
}

#[test]
fn old_tick_and_failed_tick_cannot_overwrite_next_rule() {
    let mut w = wallet();
    w.record(10, 20, true);
    let old = w.start(rule(), false);
    assert!(w.previous.is_none());
    let new = w.start(rule(), false);
    assert!(!tick(&mut w, old, |_| panic!("stale tick")));
    assert!(tick(&mut w, new, |r| {
        assert_eq!(r.floor, Some(100));
        Ok(())
    }));
    assert!(!tick(&mut w, new, |_| Err("read failed".into())));
    assert!(w.running.is_none());
    assert!(!tick(&mut w, new, |_| panic!("failed worker restarted")));
}

#[test]
fn stop_requires_matching_kind_and_world_and_blocks_manual_edits() {
    for quick in [false, true] {
        let mut w = wallet();
        let gen = w.start(rule(), quick);
        assert!(w.request("a", 50, "add", Some(1.), Some(50)).is_err());
        assert!(w.stop("b", quick).is_err());
        assert!(w.stop("a", !quick).is_err());
        assert!(w.active(gen).is_some());
        w.stop("a", quick).unwrap();
        assert!(w.active(gen).is_none());
        assert_eq!(w.request("a", 50, "add", Some(1.), Some(50)), Ok(51));
    }
}

#[test]
fn rules_stop_on_switch_or_unreadable_balance_but_not_on_spending() {
    for (world, amount) in [(Some("b"), Some(1)), (None, None), (Some("a"), None)] {
        let mut w = wallet();
        let gen = w.start(rule(), false);
        w.observe(Some("a"), Some(2));
        w.observe(Some("a"), Some(1));
        assert!(w.active(gen).is_some());
        w.observe(world, amount);
        assert!(w.active(gen).is_none());
    }
}

#[test]
fn undo_requires_world_pid_and_expected_amount_before_connecting() {
    let sample = history_value(&"a".repeat(64), 1, 150, 200);
    for key in ["world", "pid", "expected", "value"] {
        let mut damaged = sample.clone();
        damaged.as_object_mut().unwrap().remove(key);
        assert!(replay(&damaged).is_err());
    }
    assert!(replay(&json!({"kind":"gold","value":42})).is_err());
    assert!(replay(&history_value("a", 1, 1, 1)).is_err());
    assert!(replay(&history_value(&"a".repeat(64), 0, 1, 1)).is_err());
}

#[test]
#[ignore = "requires a loaded read-only game; no live edits"]
fn live_read_only_balance_agrees_with_inventory() {
    let p = LiveProcess::attach(crate::GAME_EXE).unwrap();
    assert!(p.read_only_build().is_some());
    let basics = crate::read_basics();
    let gold = crate::read_gold();
    let rules = crate::get_gold_economy_state();
    let items = crate::read_items();
    let token = basics.world_session.unwrap();
    let balance = basics.gold.unwrap();
    assert_eq!(token.len(), 64);
    assert_eq!(basics.pid, Some(p.pid));
    assert_eq!(gold.pid, basics.pid);
    assert_eq!(gold.world_session.as_ref(), Some(&token));
    assert_eq!(gold.value, Some(balance));
    assert_eq!(rules["pid"], p.pid);
    assert_eq!(rules["world_session"], token);
    assert_eq!(rules["current"], balance);
    assert!(rules["rule"].is_null() && basics.gold_restore.is_none());
    assert!(items.ok);
    assert_eq!(
        items
            .items
            .iter()
            .find(|v| v.name_en == "money")
            .map(|v| v.qty as u32),
        Some(balance)
    );
    println!(
        "read-only balance = {balance}, inventory money matched, items = {}",
        items.items.len()
    );
}
