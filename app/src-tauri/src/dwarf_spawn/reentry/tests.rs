use super::*;

fn dwarf(address: u32, index: i32) -> Dwarf {
    Dwarf {
        hero: None,
        max_satiety: 10.,
        address,
        index,
        name: "托里".into(),
        gender: 0,
        x: 0.,
        y: 0.,
        hp: None,
        max_hp: None,
        satiety: None,
    }
}

fn target_row() -> Value {
    json!({"save_key":"world-0123456789abcdef01234567","name":"托里","gender":0,"serial":299788,
        "skills":[{"id":"carpenter","value":10.837483,"prev_add":10.0},
                  {"id":"smith","value":0.0,"prev_add":7.25}]})
}

#[test]
fn repeated_names_require_one_matching_serial_in_the_same_save() {
    // Same-name pair from the archived slot4 roster. Simulate a new address
    // and roster position, including reuse of the old address by the other row.
    let mut saved = target_row();
    saved["address"] = json!(0x10000);
    saved["index"] = json!(0);
    let who = identity(&saved).unwrap();
    let rows = [dwarf(0x10000, 0), dwarf(0x80000, 1)];
    assert!(same_save(&saved, None).is_err());
    assert!(same_save(&saved, Some("world-1123456789abcdef01234567")).is_err());
    same_save(&saved, saved["save_key"].as_str()).unwrap();
    let read = |d: &Dwarf| Ok(if d.index == 1 { 299788 } else { 283929 });
    assert_eq!(resolve(&rows, &who, read).unwrap().address, 0x80000);
    assert!(resolve(&rows[..1], &who, read).is_err());
    assert!(resolve(&rows, &who, |_| Ok(299788)).is_err());
    assert!(resolve(&rows, &who, |d| if d.index == 0 {
        Err("未读到".into())
    } else {
        read(d)
    })
    .is_err());
    let mut renamed = rows.clone();
    renamed[1].name = "不同".into();
    assert!(resolve(&renamed, &who, read).is_err());
    let mut changed = rows;
    changed[1].gender = 1;
    assert!(resolve(&changed, &who, read).is_err());
}

#[test]
fn legacy_target_never_uses_addresses_or_progress_as_tie_breakers() {
    let original = json!({"name":"托里","gender":0,"address":0x10000,"index":0,
        "save_key":"world-0123456789abcdef01234567","skills":[{"id":"smith","value":10.0}]});
    let saved = project("dwarf_spawn", &original).unwrap();
    let who = identity(&saved).unwrap();
    let rows = [dwarf(0x10000, 0), dwarf(0x20000, 1)];
    assert!(resolve(&rows, &who, |_| panic!()).is_err());
    assert_eq!(
        resolve(&rows[1..], &who, |_| panic!()).unwrap().address,
        0x20000
    );
    let mut now = saved.clone();
    now["skills"][0]["value"] = json!(10.04);
    assert_eq!(
        compare(saved.clone(), now.clone()).unwrap().2["skill_state"],
        "retained"
    );
    now["skills"][0]["value"] = json!(10.18);
    assert!(!compare(saved, now).unwrap().0);
    assert!(project("dwarf_personal_skill", &original).is_err());
}

#[test]
fn history_round_trip_contains_only_identity_and_per_skill_numbers() {
    for kind in ["dwarf_spawn", "dwarf_personal_skill"] {
        let mut original = target_row();
        original["source_pid"] = json!(44);
        original["source_base"] = json!(0x400000);
        original["address"] = json!(0x11000);
        original["skills"][0]["record"] = json!("0x1ABC");
        let compact = project(kind, &original).unwrap();
        let mut wanted = target_row();
        wanted["kind"] = json!(kind);
        assert_eq!(compact, wanted);
        let mut stored: Value =
            serde_json::from_slice(&serde_json::to_vec(&compact).unwrap()).unwrap();
        stored["origin_hash"] = json!("a".repeat(64));
        assert_eq!(project(kind, &stored).unwrap(), compact);
        assert!(compare(compact, stored).unwrap().0);
    }
}

#[test]
fn verified_manual_edit_round_trips_its_original_progress_without_any_pointers() {
    use ctw_game::{read_layout::ReadLayout, skill_offsets as off, skill_slots::choices};
    use ctw_memory::MockMemory;

    let (worker, first, node) = (0x20000, 0x23000, 0x30000u32);
    let mut memory = MockMemory::new();
    memory.map(worker, vec![0; 0x900]);
    memory.map(first, vec![0; off::RECORD_SIZE as usize]);
    memory.map(node, vec![0; 0x100]);
    let mut game = Game::new(&mut memory, 0);
    game.reads = ReadLayout::for_build(Some(STEAM_27594712));
    let end = first + off::RECORD_SIZE;
    for (at, word) in [
        (worker + off::V1_VECTOR - 4, 3),
        (worker + off::V1_VECTOR, first),
        (worker + off::V1_VECTOR + 4, end),
        (worker + off::V1_VECTOR + 8, end),
        (first, node),
        (node, node + 8),
    ] {
        game.poke_bytes(at, &word.to_le_bytes()).unwrap();
    }
    game.poke_bytes(node + 8 + off::DEF_ID_OFF, b"swimmer")
        .unwrap();
    game.write_secure_float(first + off::VALUE_OFF, 11.785658)
        .unwrap();
    game.write_secure_float(first + 24, 10.).unwrap();
    let before = game.personal_slots(worker).unwrap();
    let desired = choices([("swimmer", 0.)]).unwrap();
    let after = game
        .save_personal_slots(&before, &desired, &[("swimmer", node)], None, None)
        .unwrap();
    let mut original = target_row();
    original["skills"] = snapshot(&after);
    let saved = project("dwarf_personal_skill", &original).unwrap();
    assert_eq!(
        saved["skills"],
        json!([{"id":"swimmer","value":0.0,"prev_add":10.0}])
    );
    let bytes = serde_json::to_vec(&saved).unwrap();
    let restored: Value = serde_json::from_slice(&bytes).unwrap();
    game.write_secure_float(first + off::VALUE_OFF, 0.125)
        .unwrap();
    let mut now = original;
    now["skills"] = snapshot(&game.personal_slots(worker).unwrap());
    assert_eq!(
        compare(restored.clone(), now.clone()).unwrap().2["skill_state"],
        "grown"
    );
    game.write_secure_float(first + 24, 0.).unwrap();
    now["skills"] = snapshot(&game.personal_slots(worker).unwrap());
    assert_eq!(compare(restored, now).unwrap().2["skill_state"], "changed");
}

#[test]
fn invalid_identity_and_partial_snapshots_do_not_fall_back_to_legacy() {
    let bad = |field: &str, v: Value| {
        let mut t = target_row();
        t[field] = v;
        assert!(project("dwarf_spawn", &t).is_err(), "{t}");
    };
    for v in [
        json!(0),
        json!(-1),
        json!(u32::MAX),
        json!(4294967296u64),
        json!(null),
        json!("299788"),
    ] {
        bad("serial", v);
    }
    bad("gender", json!(2));
    bad("name", json!(" "));
    bad("save_key", json!("other"));
    bad("kind", json!("dwarf_personal_skill"));
    bad("skills", json!([{"id":"smith","value":0.0}]));
    bad(
        "skills",
        json!([{"id":"smith","value":0.0,"prev_add":null}]),
    );
    bad(
        "skills",
        json!([{"id":"smith","value":0.0,"prev_add":-1.0}]),
    );
    bad(
        "skills",
        json!([{"id":"smith","value":0.0,"prev_add":1},{"id":" SMITH ","value":10,"prev_add":10}]),
    );
    bad("skills", json!([{"id":"unknown","value":10,"prev_add":10}]));
    bad(
        "skills",
        json!([{"id":"smith","value":100000.01,"prev_add":10}]),
    );
    bad(
        "skills",
        json!([{"id":"smith","value":1,"prev_add":10},
        {"id":"cook","value":1,"prev_add":10},{"id":"miner","value":1,"prev_add":10},
        {"id":"archer","value":1,"prev_add":10}]),
    );
    let mut t = target_row();
    t.as_object_mut().unwrap().remove("serial");
    assert!(project("dwarf_spawn", &t).is_err());
}

#[test]
fn same_ids_and_baselines_allow_reordering_and_growth_including_saved_examples() {
    let expected = target_row();
    let mut live = expected.clone();
    live["skills"].as_array_mut().unwrap().reverse();
    live["skills"][0]["id"] = json!("SMITH");
    let (ok, _, view) = compare(expected.clone(), live.clone()).unwrap();
    assert!(ok);
    assert_eq!(view["skill_state"], "retained");
    live["skills"][0]["value"] = json!(0.01);
    let (ok, _, view) = compare(expected.clone(), live).unwrap();
    assert!(ok);
    assert_eq!(view["skill_state"], "grown");
    assert_eq!(view["skills"][0]["value"], 0.01);
    assert!(details(&expected, &view)
        .unwrap()
        .iter()
        .all(|v| v["matched"] == true));
    // Two adjacent .sav.bak -> .sav pairs with the same second value.
    for (id, before, after) in [
        ("swimmer", 11.785658, 12.489962),
        ("swordsman", 10.0, 10.18),
    ] {
        let mut saved = target_row();
        saved["skills"] = json!([{"id":id,"value":before,"prev_add":10.0}]);
        let mut current = saved.clone();
        current["skills"][0]["value"] = json!(after);
        let (ok, _, view) = compare(saved, current).unwrap();
        assert!(ok);
        assert_eq!(view["skill_state"], "grown");
    }
}

#[test]
fn any_loss_change_or_new_skill_overrides_another_skills_growth() {
    let before = target_row();
    for (key, value) in [
        ("value", json!(10.837482)),
        ("id", json!("cook")),
        ("prev_add", json!(10.01)),
        ("prev_add", json!(0.0)),
    ] {
        let mut now = before.clone();
        now["skills"][1]["value"] = json!(75.25);
        now["skills"][0][key] = value;
        let (ok, _, view) = compare(before.clone(), now).unwrap();
        assert!(!ok);
        assert_eq!(view["skill_state"], "changed");
        assert!(details(&before, &view)
            .unwrap()
            .iter()
            .any(|v| v["matched"] == false));
    }
    let mut reset = before.clone();
    reset["skills"][0]["value"] = json!(30.0);
    reset["skills"][0]["prev_add"] = json!(30.0);
    assert!(!compare(before.clone(), reset).unwrap().0);
    let mut fewer = before.clone();
    fewer["skills"].as_array_mut().unwrap().pop();
    assert!(!compare(before.clone(), fewer.clone()).unwrap().0);
    assert!(!compare(fewer, before).unwrap().0);
}

#[test]
fn clearing_every_slot_is_a_real_comparison() {
    let mut cleared = target_row();
    cleared["skills"] = json!([]);
    let rows = details(&cleared, &cleared).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["expected"], 0);
    assert!(compare(cleared.clone(), cleared.clone()).unwrap().0);
    let mut added = cleared.clone();
    added["skills"] = json!([{"id":"smith","value":0.,"prev_add":0.}]);
    assert!(!compare(cleared, added).unwrap().0);
}

#[test]
fn failed_assignment_or_replaced_arrival_never_creates_a_success_record() {
    for mut receipt in [
        json!({"ok":false,"created":true,"serial":299788,"skills_applied":false,"retry_safe":false}),
        json!({"ok":true,"name":"托里","gender":0}),
        json!({"ok":true,"serial":283929}),
        json!({"ok":true,"serial":299788,"name":"其他"}),
        json!({"ok":true,"serial":299788,"gender":1}),
    ] {
        record(&mut receipt, Some(target_row()), None);
        assert_eq!(receipt["reentry_available"], false);
    }
}

#[test]
fn only_changed_world_with_valid_receipt_can_be_checked_in_the_same_process() {
    let kind = "dwarf_personal_skill";
    let a = "a".repeat(64);
    let b = "b".repeat(64);
    let mut t = target_row();
    t["kind"] = json!(kind);
    assert!(!reloaded_in_process(kind, &t, Some(&b)));
    t["origin_world_hash"] = json!(receipt_world(&a).unwrap());
    assert!(!reloaded_in_process(kind, &t, None));
    assert!(!reloaded_in_process(kind, &t, Some(&a)));
    assert!(!reloaded_in_process(kind, &t, Some("bad")));
    assert!(!reloaded_in_process("gold", &t, Some(&b)));
    assert!(reloaded_in_process(kind, &t, Some(&b)));
    assert!(reloaded_in_process(
        kind,
        &project(kind, &t).unwrap(),
        Some(&b)
    ));
    t["origin_world_hash"] = json!("bad");
    assert!(!reloaded_in_process(kind, &t, Some(&b)));
}

#[test]
#[ignore = "Read current roster, profile and skill snapshots only. Never requests an edit or a spawn."]
fn inspect_loaded_resident_snapshots() {
    let mut p = LiveProcess::attach(crate::GAME_EXE).unwrap();
    let base = p.base;
    let image = p.image_path();
    let world = crate::world_session::source(&mut p).unwrap();
    let profile = crate::active_profile::Profile::read(&p, base).unwrap();
    let key = crate::active_profile::resident_key(&mut p, &world).unwrap();
    let rows = Game::new(&mut p, base)
        .read_dwarves(image.as_deref())
        .unwrap();
    let roster = crate::vital_session::roster_key(&world, &rows).unwrap();
    let start = std::time::Instant::now();
    let mut total_skills = 0;
    for d in &rows {
        let serial = worker_serial(&p, d.address).unwrap();
        let t = target(&mut p, d.address, serial, &world, Some(&roster), None).unwrap();
        assert_eq!(t["save_key"], key);
        total_skills += t["skills"].as_array().unwrap().len();
        for kind in ["dwarf_spawn", "dwarf_personal_skill"] {
            let restored = project(kind, &t).unwrap();
            assert!(!reloaded_in_process(kind, &restored, Some(&world)));
            let (matched, expected, read) = compare_reentry(&mut p, &restored).unwrap();
            assert!(matched && !details(&expected, &read).unwrap().is_empty());
        }
    }
    assert!(!rows.is_empty());
    assert_eq!(
        crate::active_profile::Profile::read(&p, base).unwrap(),
        profile
    );
    println!("resident snapshots (same session only) slot={} game={} residents={} slots={} elapsed_ms={}",profile.slot,profile.game,rows.len(),total_skills,start.elapsed().as_millis());
}
