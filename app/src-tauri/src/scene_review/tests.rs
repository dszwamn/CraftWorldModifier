use super::*;
use plans::{build, Drop};

fn map() -> Frame {
    Frame {
        width: 7,
        height: 7,
        world: "test".into(),
        signature: "test".into(),
        layers: Some(Layers {
            front: vec![65535; 49],
            w2: vec![65535; 49],
            bg: vec![0; 49],
            water: vec![0; 49],
            explored: vec![1; 49],
        }),
        ..Default::default()
    }
}

#[test]
fn batch_layout_separates_anchor_terrain_edge_and_water() {
    let mut f = map();
    f.row("one".into(), "同格".into(), json!({"col":5,"row":5}))
        .unwrap();
    let l = f.layers.as_mut().unwrap();
    l.front[6 + 7 * 5] = 7;
    l.water[5 + 7 * 6] = 133;
    let b =
        serde_json::from_value(json!({"id":"dragon_egg","col":5,"row":5,"count":9,"spacing":1}))
            .unwrap();
    let v = plans::layout(&f, &b).unwrap();
    assert_eq!(v["rows"][0]["reason"], "已有对象");
    assert_eq!(v["rows"][1]["reason"], "地形占用或有标记");
    assert_eq!(v["rows"][2]["reason"], "越界");
    assert_eq!(v["rows"][3]["water"], 5);
    assert_eq!(v["candidates"], 2);
    assert_eq!(v["skipped"], 7);
    assert_eq!(v["inserted"], 0);
}

#[test]
fn pets_retain_unknown_and_never_remove_or_assign_occupied_houses() {
    let mut f = map();
    f.data = json!({"pets":[{"hp":2.,"max":10.},{"hp":9.,"max":10.},{"hp":null,"max":null}],
        "houses":[{"kind":"imp_pet","state":"empty"},{"kind":"imp_pet","state":"idle"}]});
    let single = build(
        Scene::Pets,
        &f,
        Request::Heal {
            index: Some(0),
            percent: 50.,
        },
    )
    .unwrap();
    assert_eq!(single["changes"][0]["after"], 5.);
    assert_eq!(single["unselected"], 2);
    let group = build(
        Scene::Pets,
        &f,
        Request::Heal {
            index: None,
            percent: 80.,
        },
    )
    .unwrap();
    assert_eq!(group["changes"].as_array().unwrap().len(), 1);
    assert_eq!(group["unchanged"], 1);
    assert_eq!(group["skipped"], json!([2]));
    let add = |count, house, limit| {
        build(
            Scene::Pets,
            &f,
            Request::Pets {
                species: "imp_pet".into(),
                count,
                house,
                limit,
                automatic: true,
            },
        )
    };
    assert!(add(1, Some(1), None).is_err());
    assert!(add(2, Some(0), None).is_err());
    assert_eq!(add(1, Some(0), None).unwrap()["after"], 4);
    assert_eq!(add(1, Some(0), Some(8)).unwrap()["next_batch"], 0);
    assert_eq!(add(1, Some(0), None).unwrap()["next_batch"], 0);
    assert_eq!(add(1, Some(0), Some(3)).unwrap()["omitted"], 1);
    assert!(add(1, None, None).unwrap()["next_batch"].is_null());
    assert_eq!(add(10, None, Some(2)).unwrap()["after"], 3);
    assert_eq!(add(10, None, Some(7)).unwrap()["omitted"], 6);
    assert_eq!(add(2, None, Some(6)).unwrap()["next_batch"], 1);
    assert!(add(21, None, None).is_err());
}

#[test]
fn transfer_requires_the_same_world_and_spell_but_ignores_existing_timers() {
    let mut first = map();
    first.data = json!({"magic":{"time":240,"use_mana":2,"radius":1},"doors":[{"timer":12.}]});
    let mut next = map();
    next.data = first.data.clone();
    next.data["doors"][0]["timer"] = json!(9.);
    assert_eq!(
        matching_door_spell(&first, &next).unwrap(),
        first.data["magic"]
    );
    for key in ["time", "use_mana", "radius"] {
        next.data["magic"][key] = json!(300);
        assert!(matching_door_spell(&first, &next).is_err());
        next.data["magic"] = first.data["magic"].clone();
    }
    next.world = "another".into();
    assert!(matching_door_spell(&first, &next).is_err());
    assert!(matching_door_spell(&map(), &map()).is_err());
}

#[test]
fn existing_doors_and_future_lifetimes_are_separate() {
    let mut f = map();
    f.data = json!({"doors":[{"timer":7.5},{"timer":61.}],"magic":{"time":240}});
    let r = build(Scene::Doors, &f, Request::Duration { multiplier: 2.5 }).unwrap();
    assert_eq!(r["target"], 600.);
    assert_eq!(r["restore"], 240);
    assert_eq!(r["preserved"], 2);
    let door = |index, op: &str, seconds| {
        build(
            Scene::Doors,
            &f,
            Request::Door {
                index,
                operation: op.into(),
                seconds,
                elapsed: 5.,
            },
        )
    };
    for (op, v) in [
        ("set", 25.),
        ("add", 32.5),
        ("close", 0.),
        ("resume", 2.5),
        ("lock", 7.5),
    ] {
        let r = door(0, op, 30.).unwrap();
        assert_eq!(r["projected"], v);
        assert_eq!(r["preserved"], 1);
    }
    assert!(door(2, "add", 30.).is_err());
    assert!(door(0, "set", 0.).is_err());
    assert_eq!(f.data["doors"][1]["timer"], 61.);
}

#[test]
fn collect_closed_disk_and_full_map_preserve_unselected_stock() {
    let mut f = map();
    f.data = json!({"magic":{"use_mana":3,"radius":2},"mana":2});
    f.row("stock:wood".into(), "木".into(), json!(8)).unwrap();
    f.row("stock:iron".into(), "铁".into(), json!(7)).unwrap();
    let plan = |f: &Frame, point| {
        build(
            Scene::Collect,
            f,
            Request::Collect {
                point,
                drops: [("wood", 3, 5, 5), ("wood", 2, 3, 1), ("iron", 1, 1, 2)]
                    .into_iter()
                    .map(|(id, col, row, quantity)| Drop {
                        id: id.into(),
                        col,
                        row,
                        quantity,
                    })
                    .collect(),
            },
        )
    };
    let r = plan(&f, Some([3, 3])).unwrap();
    assert_eq!(r["covered"], 13);
    assert_eq!(r["enough"], false);
    assert_eq!(r["inside"], 2);
    assert_eq!(r["outside"], 1);
    assert_eq!(r["stock"][0]["after"], 14);
    assert_eq!(r["stock"].as_array().unwrap().len(), 1);
    assert!(plan(&f, Some([7, 2])).is_err());
    assert_eq!(plan(&f, Some([0, 0])).unwrap()["covered"], 6);
    f.layers.as_mut().unwrap().bg[24] = 2;
    let r = plan(&f, None).unwrap();
    assert_eq!(r["covered"], 49);
    assert_eq!(r["col"], 2);
    assert_eq!(r["stock"].as_array().unwrap().len(), 2);
    assert_eq!(r["cost"], 0);
    f.layers.as_mut().unwrap().front.fill(3);
    assert!(plan(&f, None).is_err());
}

#[test]
fn red_sites_and_pandora_events_keep_source_and_irreversibility() {
    let mut f = map();
    f.data = json!({"state":1,"phase":"进行中","countdown":100,"enabled":1,"night":true,"sites":[{"col":1,"row":1}]});
    f.layers.as_mut().unwrap().w2[15] = 3;
    f.layers.as_mut().unwrap().water[10] = 34;
    let sites = |points, signature: &str| {
        build(
            Scene::Waves,
            &f,
            Request::Sites {
                points,
                duration: 30.,
                signature: signature.into(),
            },
        )
    };
    let got = sites(vec![vec![1, 1], vec![3, 1]], "test").unwrap();
    assert_eq!(got["points"][0]["support"], true);
    assert_eq!(got["points"][0]["existing"], true);
    assert_eq!(got["points"][1]["water"], 2);
    assert!(sites(vec![vec![1, 1], vec![1, 1]], "test").is_err());
    assert!(sites(vec![vec![7, 1]], "test").is_err());
    assert!(sites(vec![vec![1, 1]], "old").is_err());
    let wave = |f: &Frame, op: &str| {
        build(
            Scene::Waves,
            f,
            Request::Wave {
                operation: op.into(),
                seconds: 20.,
            },
        )
    };
    assert_eq!(wave(&f, "end").unwrap()["irreversible"], true);
    assert_eq!(wave(&f, "add").unwrap()["target"], 120.);
    assert_eq!(wave(&f, "lock").unwrap()["locked"], true);
    f.data["state"] = json!(0);
    assert!(wave(&f, "end").is_err());
    f.data = json!({"status":{"chests":1,"seconds":12.},"available":true,"events":[]});
    let q = |f: &Frame, key| build(Scene::Pandora, f, Request::Pandora { key, seconds: 10. });
    assert_eq!(q(&f, None).unwrap()["timer_verified"], false);
    f.data["status"]["chests"] = json!(0);
    assert_eq!(q(&f, None).unwrap()["timer_verified"], true);
    assert!(q(&f, Some("unknown".into())).is_err());
}

#[test]
fn quest_reward_and_field_differences_do_not_claim_collection() {
    let mut a = map();
    a.row(
        "quest:one".into(),
        "任务".into(),
        json!({"listed":true,"done":false}),
    )
    .unwrap();
    a.row("reward:wood".into(), "木材".into(), json!(3))
        .unwrap();
    let mut b = map();
    b.row(
        "quest:one".into(),
        "任务".into(),
        json!({"listed":false,"done":true}),
    )
    .unwrap();
    b.row("reward:wood".into(), "木材".into(), json!(7))
        .unwrap();
    b.row("field:extra".into(), "累计".into(), json!(10))
        .unwrap();
    let diff = b.differences(&a).unwrap();
    assert_eq!(diff.len(), 3);
    assert!(diff.iter().all(|v| v.get("reward_claimed").is_none()));
    b.world = "other".into();
    assert!(b.differences(&a).is_err());
}
