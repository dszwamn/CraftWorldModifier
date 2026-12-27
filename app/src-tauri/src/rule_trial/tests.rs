use super::*;

fn rule(key: &str, target: Option<f64>) -> Rule {
    Rule {
        key: key.into(),
        target,
        upper: None,
        item: None,
        base: None,
    }
}
fn sample() -> Sample {
    Sample {
        world: "A".into(),
        pid: 123,
        values: [
            ("mana", 29.),
            ("maximum", 100.),
            ("xp", 11.),
            ("gold", 90.),
            ("item:wood", 1.),
            ("countdown", 40.),
            ("pandora", 50.),
            ("game_speed", 1.),
            ("game_time", 25.),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect(),
        phase: Some(0),
        chests: Some(0),
        spawner: Some("A".into()),
        wave_id: Some("wave".into()),
        paused: true,
        level: Some(1),
        cycle: Some(620.),
    }
}
fn item(key: &str, id: &str) -> Rule {
    Rule {
        item: Some(id.into()),
        ..rule(key, Some(7.))
    }
}
fn mana() -> Rule {
    Rule {
        upper: Some(80.),
        ..rule("mana_reserve", Some(30.))
    }
}
#[test]
fn resource_thresholds_and_pairwise_conflicts() {
    let range = Rule {
        upper: Some(150.),
        ..rule("gold_range", Some(100.))
    };
    let set = validate(&[range.clone(), mana(), item("item_floor", "wood")]).unwrap();
    let mut now = sample();
    for (key, i, cases) in [
        (
            "gold",
            0,
            vec![(99., 100.), (100., 100.), (150., 150.), (151., 150.)],
        ),
        ("mana", 1, vec![(29., 80.), (30., 30.), (31., 31.)]),
        ("item:wood", 2, vec![(0., 7.), (7., 7.), (8., 8.)]),
    ] {
        for (raw, expected) in cases {
            now.values.insert(key.into(), raw);
            let row = evaluate(&set[i], Some(&now), Some(&now)).unwrap();
            assert_eq!(row["projected"], expected);
            assert_eq!(row["restore"], raw);
        }
    }
    for pair in [
        vec![range.clone(), rule("gold_lock", None)],
        vec![range, rule("coin_min", Some(1.))],
        vec![mana(), rule("mana_lock", None)],
        vec![rule("infinite_mana", None), rule("portal_mana", None)],
        vec![rule("mega_xp", None), rule("xp_lock", None)],
        vec![
            rule("no_hunger", None),
            rule("hunger_rate_multiplier", Some(1.)),
        ],
        vec![
            rule("fast_climb", None),
            rule("climb_speed_multiplier", Some(1.)),
        ],
        vec![item("item_lock", "wood"), item("item_floor", "wood")],
        vec![item("item_floor", "wood"), rule("infinite_items", None)],
    ] {
        assert!(validate(&pair).is_err(), "{pair:?}")
    }
    assert!(validate(&[item("item_floor", "wood"), item("item_lock", "stone")]).is_ok());
    for r in [
        rule("gold_fixed", Some(1.5)),
        rule("bogus", None),
        rule("gold_floor", Some(MONEY + 1.)),
        Rule {
            upper: Some(30.),
            ..mana()
        },
        item("item_lock", "money"),
        item("item_lock", ""),
        rule("game_speed", Some(20.1)),
    ] {
        assert!(validate(&[r]).is_err())
    }
}

#[test]
fn sample_values_cannot_escape_the_domain_used_by_projection() {
    for (key, base) in [
        ("gold_floor", (MONEY + 1.) as f64),
        ("xp_lock", i32::MAX as f64 + 1.),
        ("game_time", 36000.),
        ("game_speed", 0.1),
        ("countdown", SECOND + 1.),
        ("pandora", 0.),
        ("item_floor", 1.5),
    ] {
        let candidate = if key == "item_floor" {
            item(key, "wood")
        } else {
            rule(key, if key == "xp_lock" { None } else { Some(1.) })
        };
        assert!(
            validate(&[Rule {
                base: Some(base),
                ..candidate
            }])
            .is_err(),
            "{key} accepted invalid sample value {base}"
        );
    }

    for (key, base) in [
        ("gold_floor", MONEY),
        ("xp_lock", i32::MAX as f64),
        ("game_time", 35999.999),
        ("game_speed", 0.25),
        ("countdown", 0.1),
        ("pandora", SECOND),
        ("item_floor", 1.),
    ] {
        let candidate = if key == "item_floor" {
            item(key, "wood")
        } else {
            rule(key, if key == "xp_lock" { None } else { Some(1.) })
        };
        assert!(
            validate(&[Rule {
                base: Some(base),
                ..candidate
            }])
            .is_ok(),
            "{key} rejected valid sample value {base}"
        );
    }
}

#[test]
fn all_effect_overlaps_are_rejected_before_a_live_session_starts() {
    for pair in [
        vec![rule("infinite_items", None), item("item_floor", "wood")],
        vec![rule("portal_mana", None), rule("infinite_mana", None)],
        vec![rule("mega_xp", None), rule("xp_lock", None)],
        vec![
            rule("no_hunger", None),
            rule("hunger_rate_multiplier", Some(2.)),
        ],
        vec![
            rule("fast_climb", None),
            rule("climb_speed_multiplier", Some(2.)),
        ],
    ] {
        assert!(
            validate(&pair).is_err(),
            "overlap escaped validation: {pair:?}"
        );
    }
}

#[test]
fn catalog_individual_cases_directions_and_restore() {
    let all = specs();
    assert_eq!(all.len(), 37);
    assert_eq!(all.iter().map(|s| s.key).collect::<BTreeSet<_>>().len(), 37);
    for s in all {
        let r = match s.kind {
            "switch" | "capture" => rule(s.key, None),
            "item" => item(s.key, "wood"),
            "percent" => mana(),
            "range" => Rule {
                upper: Some(9000.),
                ..rule(s.key, Some(5000.))
            },
            _ => rule(s.key, Some(s.default)),
        };
        let trial = run(&mut None, "preview", vec![r.clone()], None, |_| {
            panic!("preview must stay offline")
        })
        .unwrap();
        let row = &trial["rows"][0];
        assert_eq!(row["actual"], row["restore"]);
        if s.kind == "switch" {
            assert_eq!(row["projected"], true);
            assert_eq!(row["restore"], false)
        }
        if s.key.ends_with("_multiplier") {
            let entries = validate(&[rule(s.key, Some(2.))]).unwrap();
            let row = evaluate(&entries[0], None, None).unwrap();
            assert_eq!(row["projected"], 20.);
            if s.kind == "speed" {
                assert_eq!(row["duration_factor"], 0.5)
            }
            for v in [0.009, 1001., f64::NAN] {
                assert!(validate(&[rule(s.key, Some(v))]).is_err())
            }
            for v in [0.01, 1000.] {
                assert!(validate(&[rule(s.key, Some(v))]).is_ok())
            }
        }
    }
}

#[test]
fn watching_discarded_on_world_or_timer_change_and_never_reuses_targets() {
    let rules = vec![
        rule("gold_lock", None),
        rule("mana_lock", None),
        rule("maximum_lock", None),
        rule("xp_lock", None),
        rule("game_speed", Some(1.5)),
        rule("game_time", Some(0.)),
        rule("countdown", Some(100.)),
        rule("pandora", Some(200.)),
    ];
    for kind in 0..16 {
        let mut state = None;
        let initial = run(&mut state, "start", rules.clone(), None, |_| Ok(sample())).unwrap();
        let token = Some(initial["token"].as_str().unwrap().to_owned());
        assert!(run(
            &mut state,
            "step",
            vec![],
            Some("stale".into()),
            |_| panic!()
        )
        .is_err());
        assert!(state.is_some());
        let mut newer = sample();
        newer.values.insert("gold".into(), 5.);
        newer.values.insert("pandora".into(), 48.);
        let r = run(&mut state, "step", vec![], token.clone(), |_| {
            Ok(newer.clone())
        })
        .unwrap();
        assert_eq!(r["rows"][0]["projected"], 90.);
        assert_eq!(r["rows"][0]["actual"], 5.);
        assert!(r["rows"][4]["note"].as_str().unwrap().contains("暂停"));
        match kind {
            0 => newer.pid += 1,
            1 => newer.world = "B".into(),
            2 => newer.spawner = None,
            3 => newer.chests = Some(1),
            4 => newer.phase = Some(1),
            5 => {
                newer.values.insert("pandora".into(), 49.);
            }
            6 => {
                newer.values.insert("countdown".into(), 0.);
            }
            7 => newer.level = Some(2),
            8 => {
                newer.values.insert("maximum".into(), 200.);
            }
            9 => {
                newer.values.remove("mana");
            }
            10 => newer.cycle = Some(600.),
            11 => newer.wave_id = Some("other".into()),
            12 => newer.spawner = Some("B".into()),
            13 => newer.spawner = Some("".into()),
            14 => newer.chests = None,
            _ => {
                let stopped = run(&mut state, "stop", vec![], token.clone(), |_| panic!()).unwrap();
                assert_eq!(stopped["rows"][0]["projected"], 5.);
                assert!(stopped["token"].is_null());
            }
        }
        assert!(run(&mut state, "step", vec![], token, |_| Ok(newer)).is_err());
        assert!(state.is_none());
    }
}

#[test]
fn continuous_timer_uses_each_drop_and_releases_the_whole_group_at_zero() {
    for key in ["pandora", "countdown"] {
        let mut state = None;
        let mut s = sample();
        let start = s.value(key).unwrap();
        let r = run(
            &mut state,
            "start",
            vec![rule("gold_lock", None), rule(key, Some(0.5))],
            None,
            |_| Ok(s.clone()),
        )
        .unwrap();
        let token = Some(r["token"].as_str().unwrap().to_owned());
        assert_eq!(r["rows"][1]["timer"]["advanced"], start);
        for n in 1..=120 {
            let elapsed = (n - n / 3) as f64 * 0.25;
            s.values.insert(key.into(), start - elapsed);
            let result = run(&mut state, "step", vec![], token.clone(), |_| Ok(s.clone())).unwrap();
            let row = &result["rows"][1];
            assert_eq!(row["projected"], 0.5);
            assert_eq!(row["restore"], start - elapsed);
            assert_eq!(
                row["timer"]["advanced"],
                if n % 3 == 0 { 0.5 } else { 0.25 }
            );
            assert_eq!(row["timer"]["elapsed"], elapsed);
            assert_eq!(row["timer"]["holds"], n - n / 3);
            assert_eq!(row["timer"]["unchanged"], n / 3);
        }
        s.values.insert(key.into(), start - 20.5);
        let e = run(&mut state, "step", vec![], token.clone(), |_| Ok(s)).unwrap_err();
        assert!(e.contains("归零") && state.is_none());
        assert!(run(&mut state, "step", vec![], token, |_| panic!(
            "stopped must not sample"
        ))
        .is_err());
    }
}
