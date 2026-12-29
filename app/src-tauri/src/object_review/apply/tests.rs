use super::*;
use crate::object_review::Pick;
use ctw_structure::object_plan::Area;

fn scene() -> Scene {
    Scene::from_scan(
        &json!({"ok":true,"state":"verified","read_only":true,
        "identity_state":"verified","pid":5,"signature":"world","precise":false,
        "transient_failures":0,"unreadable_objects":0,"raw_count":4,"count":4,
        "entities":[
        {"address":"0x0000000A","id":"dragon_egg","col":2,"row":1,"confidence":"verified","occupancy_state":"anchor-only"},
        {"address":"0x0000000B","id":"portal","col":2,"row":1,"confidence":"verified","occupancy_state":"anchor-only"},
        {"address":"0x0000000C","id":"scroll_chest","col":4,"row":1,"confidence":"verified","occupancy_state":"anchor-only"},
        {"address":"0x0000000D","id":"dragon_egg","col":6,"row":7,"confidence":"verified","occupancy_state":"anchor-only"}]}),
        5,
        "world",
        10,
        10,
    )
    .unwrap()
}

fn plan(action: Action, ids: &[&str]) -> Review {
    plan_in(scene(), action, ids)
}

fn plan_in(s: Scene, action: Action, ids: &[&str]) -> Review {
    let picks = ids
        .iter()
        .map(|&address| {
            let a = &s.rows[address];
            Pick {
                address: address.into(),
                serial: s.serials.get(address).copied(),
                id: a.id.clone(),
                col: a.col,
                row: a.row,
            }
        })
        .collect::<Vec<_>>();
    Review::create(
        s,
        &picks,
        Area {
            left: 1,
            top: 1,
            right: 4,
            bottom: 2,
        },
        action,
    )
    .unwrap()
}

#[test]
fn exact_removal_preserves_coincident_and_outside_records() {
    let r = plan(Action::Remove, &["0x0000000a", "0x0000000c"]);
    let mut one = scene();
    one.rows.remove("0x0000000a");
    let mut both = one.clone();
    both.rows.remove("0x0000000c");
    let mut steps = [scene(), one, both].into_iter();
    let mut submitted = Vec::new();
    let out = apply(
        &r,
        || Ok(steps.next().unwrap()),
        |_, _| panic!(),
        |prior, id, source, to| {
            assert_eq!(prior.rows.len(), 4 - submitted.len());
            assert!(to.is_none());
            submitted.push((id.to_owned(), source.col, source.row));
            Ok(json!({"ok":true,"deleted_count":1}))
        },
    );
    assert_eq!(
        submitted,
        vec![("0x0000000a".into(), 2, 1), ("0x0000000c".into(), 4, 1)]
    );
    assert_eq!(out["verified"], 2);
    assert_eq!(out["ok"], true);
    assert_eq!(r.projection.shared_cells.len(), 1);
    assert_eq!(r.projection.unselected_outside, 1);
}

#[test]
fn copy_only_accepts_new_identities_at_the_projected_offsets() {
    let r = plan(
        Action::Copy { left: 1, top: 4 },
        &["0x0000000c", "0x0000000a"],
    );
    let mut one = scene();
    one.rows
        .insert("new1".into(), r.projection.copies[0].clone());
    let mut two = one.clone();
    two.rows
        .insert("new2".into(), r.projection.copies[1].clone());
    let mut steps = [scene(), one.clone(), two].into_iter();
    let mut submitted = Vec::new();
    let out = apply(
        &r,
        || Ok(steps.next().unwrap()),
        |_, _| panic!(),
        |_, _, _, to| {
            let anchor = to.unwrap();
            submitted.push((anchor.col, anchor.row));
            Ok(json!({"ok":true,"created":true,"state":"verified"}))
        },
    );
    assert_eq!(submitted, [(3, 4), (1, 4)]);
    assert_eq!(out["verified"], 2);
    assert_eq!(out["ok"], true);
    one.rows.get_mut("new1").unwrap().col += 1;
    assert!(verify_step(&r, 0, &scene(), &one, None).is_err());
}

#[test]
fn stale_preview_and_protected_types_never_reach_submit() {
    let r = plan(Action::Remove, &["0x0000000a"]);
    let mut swapped = scene();
    let same = swapped.rows.remove("0x0000000a").unwrap();
    swapped.rows.insert("replaced".into(), same);
    let mut changed = scene();
    changed.signature = "other".into();
    for current in [swapped, changed] {
        let v = apply(
            &r,
            || Ok(current.clone()),
            |_, _| panic!(),
            |_, _, _, _| panic!(),
        );
        assert_eq!(v["ok"], false);
        assert_eq!(v["attempted"], 0);
    }
    let mut changed_session = scene();
    changed_session.world_session = Some("new-session".into());
    let v = apply(
        &r,
        || Ok(changed_session.clone()),
        |_, _| panic!(),
        |_, _, _, _| panic!(),
    );
    assert_eq!(v["ok"], false);
    assert_eq!(v["attempted"], 0);
    let v = apply(
        &plan(Action::Remove, &["0x0000000a", "0x0000000b"]),
        || panic!(),
        |_, _| panic!(),
        |_, _, _, _| panic!(),
    );
    assert_eq!(v["attempted"], 0);
}

#[test]
fn wrong_survivor_and_ambiguous_failures_stop_the_batch() {
    let r = plan(Action::Remove, &["0x0000000a", "0x0000000c"]);
    let mut wrong = scene();
    wrong.rows.remove("0x0000000b");
    let mut steps = [scene(), wrong].into_iter();
    let v = apply(
        &r,
        || Ok(steps.next().unwrap()),
        |_, _| panic!(),
        |_, _, _, _| Ok(json!({"ok":true,"deleted_count":1})),
    );
    assert_eq!(v["ok"], false);
    assert_eq!(v["attempted"], 1);
    assert_eq!(v["verified"], 0);
    let mut one = scene();
    one.rows.remove("0x0000000a");
    let mut steps = [scene(), one].into_iter();
    let v = apply(
        &r,
        || Ok(steps.next().unwrap()),
        |_, _| panic!(),
        |_, address, _, _| {
            if address == "0x0000000c" {
                Err("timeout".into())
            } else {
                Ok(json!({"ok":true,"deleted_count":1}))
            }
        },
    );
    assert_eq!(v["verified"], 1);
    assert_eq!(v["attempted"], 2);
    assert_eq!(v["retry_safe"], false);
    assert_eq!(v["objects"], json!([{"id":"dragon_egg","col":2,"row":1}]));
    let error = v["error"].as_str().unwrap();
    assert!(error.contains("第 2 项") && error.contains("(4, 1)") && error.contains("timeout"));
}

#[test]
fn removal_checks_each_identity_in_exact_cells_before_the_first_operation() {
    let mut s = scene();
    let egg = s.rows.remove("0x0000000a").unwrap();
    s.rows.insert("0x00abcdef".into(), egg);
    let chest = s.rows.remove("0x0000000c").unwrap();
    s.rows.insert("0x00abcdee".into(), chest);
    let cells = [vec![2, 1]];
    let a = 0xabcdef;
    let c = 0xabcdee;
    assert!(s.validate_removal(&cells, &[a]).is_ok());
    assert!(s.validate_removal(&cells, &[a, c]).is_err());
    assert!(s.validate_removal(&cells, &[a, a]).is_err());
    assert!(s.validate_removal(&cells, &[0x00dddddd]).is_err());
    assert!(s
        .validate_removal(&[vec![2, 1], vec![-1, 0]], &[a])
        .is_err());
    assert!(s.validate_removal(&[vec![2, 1, 3]], &[a]).is_err());
    assert!(s
        .validate_removal(&[vec![2, 1], vec![4, 1]], &[c, a])
        .is_ok());
    let mut shifted = s.clone();
    shifted.rows.get_mut("0x00abcdef").unwrap().col += 1;
    assert!(s.unchanged(&shifted).is_err());
    assert!(s.unchanged(&s).is_ok());
}

#[test]
fn confirmation_is_single_use_and_bound_to_action_and_count() {
    let r = Arc::new(plan(Action::Remove, &["0x0000000a"]));
    let last = Mutex::new(Some(r.clone()));
    assert!(take(&last, "old", Action::Remove, 1).is_err());
    assert!(take(&last, &r.key, Action::Copy { left: 1, top: 4 }, 1).is_err());
    assert!(take(&last, &r.key, Action::Remove, 2).is_err());
    assert!(take(&last, &r.key, Action::Remove, 1).is_ok());
    assert!(take(&last, &r.key, Action::Remove, 1).is_err());
}

const EGG: &str = "0x0000000a";
const TWIN: &str = "0x0000000b";
const CHEST: &str = "0x0000000c";
const OUTSIDE: &str = "0x0000000d";
const NEW: &str = "0x000000ef";
const COPY: Action = Action::Copy { left: 2, top: 3 };

fn current_scene() -> Scene {
    let mut s = scene();
    s.current_build = true;
    s.world_session = Some("session".into());
    s.rows.get_mut(TWIN).unwrap().id = "dragon_egg".into();
    for (address, serial) in [(EGG, 81), (TWIN, 82), (CHEST, 42), (OUTSIDE, 84)] {
        s.serials.insert(address.into(), serial);
        s.bound_items.insert(address.into());
        s.removable.insert(address.into());
    }
    s
}

fn removed(s: &Scene, address: &str) -> Scene {
    let mut after = s.clone();
    after.rows.remove(address);
    after.serials.remove(address);
    after.bound_items.remove(address);
    after.removable.remove(address);
    after
}

fn added(s: &Scene, address: &str, to: &Anchor, row: usize, serial: u32) -> Scene {
    let mut after = s.clone();
    after
        .rows
        .insert(address.into(), Anchor { row, ..to.clone() });
    after.serials.insert(address.into(), serial);
    after.bound_items.insert(address.into());
    after.removable.insert(address.into());
    after
}

fn deletion(address: &str) -> Value {
    json!({"ok":true,"error":null,"deleted_count":1,"requested_count":1,
        "submitted":true,"retry_safe":false,"pid":5,"world_session":"session",
        "signature":"world","addresses":[address]})
}

fn creation(to: &Anchor, address: &str, row: usize, serial: u32) -> Value {
    json!({"ok":true,"created":true,"state":"verified","submitted":true,
        "pid":5,"world_session":"session","signature":"world",
        "entity_id":to.id,"col":to.col,"row":to.row,"landed":row!=to.row,
        "entity":{"id":to.id,"item_id":to.id,"address":address,
        "col":to.col,"row":row,"serial":serial,"registered":true}})
}

fn replay(
    r: &Review,
    reads: impl IntoIterator<Item = Scene>,
    replies: impl IntoIterator<Item = Value>,
) -> Value {
    let mut reads = reads.into_iter();
    let mut replies = replies.into_iter();
    apply(
        r,
        || Ok(reads.next().expect("unexpected scan")),
        |_, _| Ok(()),
        |_, _, _, _| Ok(replies.next().expect("unexpected submission")),
    )
}

fn stopped(out: &Value, attempted: usize, verified: usize, details: &[&str]) {
    assert_eq!(out["ok"], false, "{out}");
    assert_eq!(out["attempted"], attempted, "{out}");
    assert_eq!(out["verified"], verified, "{out}");
    assert_eq!(out["objects"].as_array().unwrap().len(), verified, "{out}");
    assert_eq!(out["retry_safe"], false);
    let error = out["error"].as_str().unwrap();
    for &part in details {
        assert!(error.contains(part), "missing {part} in {out}");
    }
}

#[test]
fn stale_later_source_or_lost_eligibility_prevents_the_entire_batch() {
    for action in [Action::Remove, COPY] {
        let r = plan_in(current_scene(), action, &[EGG, CHEST]);
        let mut moved = r.scene.clone();
        moved.rows.get_mut(CHEST).unwrap().row += 1;
        let mut duplicated = r.scene.clone();
        duplicated.serials.insert(OUTSIDE.into(), 42);
        let mut wrong_item = r.scene.clone();
        wrong_item.bound_items.remove(CHEST);
        let mut changes = vec![moved, duplicated, wrong_item, removed(&r.scene, CHEST)];
        for serial in [None, Some(0), Some(u32::MAX), Some(81), Some(95)] {
            let mut s = r.scene.clone();
            s.serials.remove(CHEST);
            if let Some(id) = serial {
                s.serials.insert(CHEST.into(), id);
            }
            changes.push(s);
        }
        if action == Action::Remove {
            let mut s = r.scene.clone();
            s.removable.remove(CHEST);
            changes.push(s);
        }
        for s in changes {
            let out = apply(&r, || Ok(s.clone()), |_, _| panic!(), |_, _, _, _| panic!());
            stopped(&out, 0, 0, &["第 2 项", "卷轴宝箱", "#42", "(4, 1)"]);
        }
    }
}

#[test]
fn invalid_preview_identities_and_incomplete_destinations_never_reach_submission() {
    for action in [Action::Remove, COPY] {
        for bad in [None, Some(0), Some(u32::MAX), Some(81), Some(82)] {
            let mut r = plan_in(current_scene(), action, &[EGG, CHEST]);
            r.scene.serials.remove(CHEST);
            if let Some(id) = bad {
                r.scene.serials.insert(CHEST.into(), id);
            }
            stopped(&replay(&r, [], []), 0, 0, &["编号"]);
        }
        let mut r = plan_in(current_scene(), action, &[EGG, CHEST]);
        r.selected[1] = EGG.into();
        r.projection.source[1] = r.projection.source[0].clone();
        stopped(&replay(&r, [], []), 0, 0, &["第 2 项", "重复"]);
    }
    let mut r = plan_in(current_scene(), COPY, &[EGG, CHEST]);
    let valid = r.projection.copies[1].clone();
    for (id, col, row) in [
        ("dragon_egg", 4, 3),
        ("scroll_chest", 10, 3),
        ("scroll_chest", 2, 3),
        ("scroll_chest", 2, 1),
    ] {
        r.projection.copies[1] = Anchor {
            id: id.into(),
            col,
            row,
        };
        stopped(&replay(&r, [], []), 0, 0, &["第 2 项", "#42"]);
    }
    r.projection.copies.truncate(1);
    stopped(&replay(&r, [], []), 0, 0, &["第 2 项", "缺少"]);
    r.projection.copies.extend([valid.clone(), valid]);
    stopped(&replay(&r, [], []), 0, 0, &["数量"]);
}

#[test]
fn modern_removal_receipts_bind_only_the_selected_serial() {
    let r = plan_in(current_scene(), Action::Remove, &[TWIN, CHEST]);
    let one = removed(&r.scene, TWIN);
    let both = removed(&one, CHEST);
    let mut reads = [r.scene.clone(), one, both].into_iter();
    let mut submitted = Vec::new();
    let out = apply(
        &r,
        || Ok(reads.next().unwrap()),
        |_, _| panic!(),
        |prior, address, source, target| {
            assert_eq!(prior.serials[EGG], 81);
            assert_eq!(source, &prior.rows[address]);
            assert!(target.is_none());
            submitted.push((address.to_owned(), prior.approved_serial(address).unwrap()));
            Ok(deletion(address))
        },
    );
    assert_eq!(submitted, [(TWIN.to_owned(), 82), (CHEST.to_owned(), 42)]);
    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["verified"], 2);
    assert_eq!(
        out["objects"],
        json!([
        {"id":"dragon_egg","serial":82,"col":2,"row":1},
        {"id":"scroll_chest","serial":42,"col":4,"row":1}])
    );
}

#[test]
fn deletion_requires_the_exact_returned_address_and_unchanged_survivors() {
    let r = plan_in(current_scene(), Action::Remove, &[EGG]);
    for (key, bad) in [
        ("addresses", Value::Null),
        ("addresses", json!([TWIN])),
        ("addresses", json!([EGG, TWIN])),
        ("deleted_count", json!(0)),
        ("requested_count", json!(2)),
        ("submitted", json!(false)),
        ("pid", json!(6)),
        ("signature", json!("other")),
        ("world_session", json!("other")),
    ] {
        let mut reply = deletion(EGG);
        reply[key] = bad;
        stopped(
            &replay(&r, [r.scene.clone()], [reply]),
            1,
            0,
            &["第 1 项", "#81"],
        );
    }
    let one = removed(&r.scene, EGG);
    let mut modified = vec![removed(&r.scene, TWIN), removed(&one, TWIN)];
    for address in [TWIN, OUTSIDE] {
        let mut replaced = one.clone();
        replaced.serials.insert(address.into(), 91);
        modified.push(replaced);
        let mut changed = one.clone();
        changed.removable.remove(address);
        modified.push(changed);
    }
    let mut dangling = one;
    dangling.serials.insert(EGG.into(), 81);
    modified.push(dangling);
    for after in modified {
        let out = replay(&r, [r.scene.clone(), after], [deletion(EGG)]);
        stopped(&out, 1, 0, &["第 1 项", "#81", "回读"]);
    }
}

#[test]
fn interrupted_deletion_preserves_only_the_confirmed_prefix() {
    let r = plan_in(current_scene(), Action::Remove, &[EGG, CHEST, TWIN]);
    let first = removed(&r.scene, EGG);
    let receipt = json!([{"id":"dragon_egg","serial":81,"col":2,"row":1}]);
    let mut locked = first.clone();
    locked.removable.remove(TWIN);
    let out = replay(&r, [r.scene.clone(), locked], [deletion(EGG)]);
    stopped(&out, 1, 1, &["第 3 项", "#82", "(2, 1)", "删除资格"]);
    assert_eq!(out["objects"], receipt);

    let failure = json!({"ok":false,"error":"尚未确认","deleted_count":1,"retry_safe":true});
    let out = replay(
        &r,
        [r.scene.clone(), first.clone()],
        [deletion(EGG), failure],
    );
    stopped(&out, 2, 1, &["第 2 项", "#42", "(4, 1)", "尚未确认"]);
    assert_eq!(out["objects"], receipt);
    assert_eq!(out["requested"], 3);

    let mut reads = [Ok(r.scene.clone()), Ok(first), Err("回读中断".into())].into_iter();
    let out = apply(
        &r,
        || reads.next().unwrap(),
        |_, _| panic!(),
        |_, address, _, _| Ok(deletion(address)),
    );
    stopped(&out, 2, 1, &["第 2 项", "#42", "(4, 1)", "回读中断"]);
    assert_eq!(out["objects"], receipt);
}

#[test]
fn both_items_require_a_distinct_confirmed_serial_and_the_reported_cell() {
    for src in [EGG, CHEST] {
        let mut s = current_scene();
        s.removable.remove(src);
        let r = plan_in(s, COPY, &[src]);
        let to = &r.projection.copies[0];
        let reply = creation(to, "0x000000EF", 5, 109);
        let good = added(&r.scene, NEW, to, 5, 109);
        let out = replay(&r, [r.scene.clone(), good.clone()], [reply.clone()]);
        assert_eq!(out["ok"], true, "{out}");
        assert_eq!(
            out["objects"],
            json!([{"id":to.id,"serial":109,
            "source_serial":r.scene.serials[src],"col":2,"row":5}])
        );

        let mut changed = good.clone();
        changed.serials.insert(TWIN.into(), 97);
        for after in [
            changed,
            added(&r.scene, NEW, to, 4, 109),
            added(&r.scene, "0x000000ff", to, 5, 109),
            added(&r.scene, NEW, to, 5, 100),
        ] {
            let out = replay(&r, [r.scene.clone(), after], [reply.clone()]);
            stopped(&out, 1, 0, &["第 1 项", "回读"]);
        }
        for reused in [r.scene.serials[src], 82] {
            let out = replay(
                &r,
                [r.scene.clone(), added(&r.scene, NEW, to, 5, reused)],
                [creation(to, NEW, 5, reused)],
            );
            stopped(&out, 1, 0, &["第 1 项", "回读"]);
        }
        let outside = replay(
            &r,
            [r.scene.clone(), added(&r.scene, NEW, to, 10, 109)],
            [creation(to, NEW, 10, 109)],
        );
        stopped(&outside, 1, 0, &["第 1 项", "回读"]);
        for (field, bad) in [
            ("serial", json!(0)),
            ("serial", json!(u32::MAX)),
            ("serial", Value::Null),
            ("address", Value::Null),
            ("row", json!(1)),
            ("col", json!(3)),
            ("registered", json!(false)),
            ("item_id", json!("home")),
        ] {
            let mut invalid = reply.clone();
            invalid["entity"][field] = bad;
            assert!(placed(to, &invalid).is_err());
        }
        for (field, bad) in [
            ("state", json!("unconfirmed")),
            ("created", json!(false)),
            ("submitted", json!(false)),
            ("world_session", json!("other")),
            ("signature", json!("other")),
            ("entity_id", json!("home")),
            ("landed", json!(false)),
            ("row", json!(5)),
        ] {
            let mut invalid = reply.clone();
            invalid[field] = bad;
            stopped(
                &replay(&r, [r.scene.clone()], [invalid]),
                1,
                0,
                &["第 1 项"],
            );
        }
    }
}

#[test]
fn independent_copy_points_are_checked_and_submitted_in_selection_order() {
    let mut r = plan_in(current_scene(), COPY, &[CHEST, EGG]);
    r.projection.copies[0].col = 2;
    r.projection.copies[1].col = 8;
    r.projection.copies[1].row = 6;
    let to = &r.projection.copies;
    let failed = apply(
        &r,
        || Ok(r.scene.clone()),
        |_, points| {
            assert_eq!(points, to.as_slice());
            Err("落点 (8, 6) 有前景方块，请选择空格".into())
        },
        |_, _, _, _| panic!(),
    );
    stopped(&failed, 0, 0, &["第 2 项", "#81", "(8, 6)", "前景方块"]);
    let shared = "多个对象可能落到同一格 (2, 5)，请分列放置";
    assert_eq!(copy_preflight_error(&r, shared.into()), shared);

    let first = added(&r.scene, NEW, &to[0], 5, 109);
    let second = added(&first, "0x000000ff", &to[1], 6, 110);
    let mut reads = [r.scene.clone(), first.clone(), second].into_iter();
    let mut submitted = Vec::new();
    let out = apply(
        &r,
        || Ok(reads.next().unwrap()),
        |_, points| {
            assert_eq!(points, to.as_slice());
            Ok(())
        },
        |prior, address, source, target| {
            let target = target.unwrap();
            assert_eq!(source.id, target.id);
            submitted.push((prior.serials[address], target.col, target.row));
            match address {
                CHEST => Ok(creation(target, NEW, 5, 109)),
                EGG => Ok(creation(target, "0x000000ff", 6, 110)),
                _ => panic!(),
            }
        },
    );
    assert_eq!(submitted, [(42, 2, 3), (81, 8, 6)]);
    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["verified"], 2);
    assert_eq!(
        out["objects"],
        json!([
        {"id":"scroll_chest","source_serial":42,"serial":109,"col":2,"row":5},
        {"id":"dragon_egg","source_serial":81,"serial":110,"col":8,"row":6}])
    );

    let reused = added(&first, "0x000000ff", &to[1], 6, 109);
    let duplicate = replay(
        &r,
        [r.scene.clone(), first.clone(), reused],
        [
            creation(&to[0], NEW, 5, 109),
            creation(&to[1], "0x000000ff", 6, 109),
        ],
    );
    stopped(&duplicate, 2, 1, &["第 2 项", "#81", "(8, 6)", "#109"]);
    assert_eq!(duplicate["objects"][0], out["objects"][0]);

    let timeout = json!({"ok":false,"created":false,"submitted":true,"retry_safe":false,
        "created_count":0,"pid":5,"world_session":"session","signature":"world",
        "state":"unconfirmed","error":"游戏未确认"});
    let partial = replay(
        &r,
        [r.scene.clone(), first],
        [creation(&to[0], NEW, 5, 109), timeout],
    );
    stopped(
        &partial,
        2,
        1,
        &["第 2 项", "#81", "(2, 1)", "(8, 6)", "游戏未确认"],
    );
    assert_eq!(partial["objects"][0], out["objects"][0]);
}

#[test]
fn an_unexpected_fall_cannot_occupy_a_later_target_or_stack_two_copies() {
    let mut r = plan_in(current_scene(), COPY, &[EGG, CHEST]);
    r.projection.copies[1].col = 2;
    r.projection.copies[1].row = 5;
    let first = added(&r.scene, NEW, &r.projection.copies[0], 5, 109);
    let reply = creation(&r.projection.copies[0], NEW, 5, 109);
    let blocked = replay(&r, [r.scene.clone(), first.clone()], [reply.clone()]);
    stopped(&blocked, 1, 1, &["第 2 项", "#42", "(2, 5)", "占用"]);

    r.projection.copies[1].row = 4;
    let to = &r.projection.copies[1];
    let stacked = added(&first, "0x000000ff", to, 5, 110);
    let out = replay(
        &r,
        [r.scene.clone(), first, stacked],
        [reply, creation(to, "0x000000ff", 5, 110)],
    );
    stopped(&out, 2, 1, &["第 2 项", "#42", "(2, 4)", "(2, 5)", "重叠"]);
    assert_eq!(out["objects"], blocked["objects"]);
}

#[test]
fn every_independent_type_checks_actual_receipts_and_protects_world_roots() {
    use crate::special_entities::policy;
    for &(id, _, _, _, _) in &crate::SPECIAL_ENTITY_DEFINITIONS {
        let mut s = current_scene();
        s.rows.get_mut(EGG).unwrap().id = id.to_owned();
        let removal = plan_in(s.clone(), Action::Remove, &[EGG]);
        if policy::removable(id) {
            let result = replay(&removal, [s.clone(), removed(&s, EGG)], [deletion(EGG)]);
            assert_eq!(result["ok"], true, "{id} {result}");
            assert_eq!(result["objects"][0]["serial"], 81);
        } else {
            assert!(validate(&removal).is_err(), "{id}");
        }
        let copy = plan_in(s.clone(), COPY, &[EGG]);
        if !policy::copyable(id) {
            assert!(validate(&copy).is_err(), "{id}");
            continue;
        }
        let to = &copy.projection.copies[0];
        let reply = creation(to, NEW, to.row, 501);
        let after = added(&s, NEW, to, to.row, 501);
        let result = replay(&copy, [s.clone(), after.clone()], [reply.clone()]);
        assert_eq!(result["ok"], true, "{id} {result}");
        assert_eq!(result["objects"][0]["source_serial"], 81);
        let mut wrong = after;
        wrong.bound_items.remove(NEW);
        assert_eq!(replay(&copy, [s.clone(), wrong], [reply])["ok"], false);
        let moved = replay(
            &copy,
            [s.clone(), added(&s, NEW, to, 5, 501)],
            [creation(to, NEW, 5, 501)],
        );
        let mode = policy::rule(id).unwrap();
        assert_eq!(
            moved["ok"],
            mode.can_fall && !mode.breaks_on_fall,
            "{id} {moved}"
        );
    }
}
#[test]
fn mixed_plan_tracks_chest_trap_and_long_named_source_individually() {
    let mut s = current_scene();
    s.rows.get_mut(EGG).unwrap().id = "boost_chest".into();
    s.rows.get_mut(CHEST).unwrap().id = "iron_trap".into();
    s.rows.get_mut(TWIN).unwrap().id = "large_crystal_of_the_main_hall".into();
    let r = plan_in(s.clone(), Action::Remove, &[TWIN, EGG, CHEST]);
    let a = removed(&s, TWIN);
    let b = removed(&a, EGG);
    let c = removed(&b, CHEST);
    let actual = replay(
        &r,
        [s, a, b, c],
        [deletion(TWIN), deletion(EGG), deletion(CHEST)],
    );
    assert_eq!(actual["ok"], true, "{actual}");
    assert_eq!(actual["objects"][0]["serial"], 82);
    assert_eq!(actual["objects"][1]["serial"], 81);
    assert_eq!(actual["objects"][2]["serial"], 42);
}

fn target_review(scene: Scene, id: &str) -> Review {
    let at = scene.rows[TWIN].clone();
    let p = Pick {
        address: TWIN.to_owned(),
        serial: Some(scene.serials[TWIN]),
        id: id.to_owned(),
        col: at.col,
        row: at.row,
    };
    Review::create(
        scene,
        &[p],
        Area {
            left: at.col,
            right: at.col,
            top: at.row,
            bottom: at.row,
        },
        Action::Remove,
    )
    .unwrap()
}

#[test]
fn map_only_removal_is_bound_to_one_specific_instance() {
    for id in [
        "portal",
        "primal_portal",
        "hero_barry_statue",
        "hero_barry_statue_broken",
    ] {
        let mut s = current_scene();
        s.rows.get_mut(TWIN).unwrap().id = id.into();
        let review = target_review(s.clone(), id);
        validate(&review).unwrap();
        check_confirmation(&review, Some(82)).unwrap();
        assert!(check_confirmation(&review, Some(81)).is_err());
        assert!(check_confirmation(&review, None).is_err());
        assert!(validate(&plan_in(s.clone(), Action::Remove, &[TWIN, CHEST])).is_err());
        assert!(validate(&plan_in(s.clone(), Action::Remove, &[TWIN])).is_err());
        assert!(validate(&plan_in(s.clone(), COPY, &[TWIN])).is_err());
        let after = removed(&s, TWIN);
        assert_eq!(
            verify_step(&review, 0, &s, &after, None).unwrap()["serial"],
            82
        );
        assert!(verify_step(&review, 0, &s, &removed(&s, EGG), None).is_err());
        assert!(verify_step(&review, 0, &s, &removed(&after, EGG), None).is_err());
        let mut switched = s.clone();
        switched.serials.insert(TWIN.into(), 888);
        assert!(check_sources(&review, &switched, 0).is_err());
        let mut old = s.clone();
        old.removable.remove(TWIN);
        assert!(check_sources(&review, &old, 0).is_err());
        assert!(check_confirmation(&plan_in(s, Action::Remove, &[EGG]), None).is_ok());
    }
    let mut home = current_scene();
    home.rows.get_mut(TWIN).unwrap().id = "home".into();
    assert!(validate(&target_review(home, "home")).is_err());
}

#[test]
#[ignore = "only reads the open game. No commands, editing or submissions"]
fn current_map_object_preview_read_only() {
    let mut p = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
    let scene = Scene::read(&mut p, None).unwrap();
    for (key, a) in &scene.rows {
        if a.id == "home" {
            assert!(scene.approved_serial(key).is_none())
        }
        if crate::special_entities::policy::map_target(&a.id).is_none() {
            continue;
        }
        let Some(&n) = scene.serials.get(key) else {
            continue;
        };
        let candidate = Pick {
            address: key.to_string(),
            serial: Some(n),
            id: a.id.clone(),
            col: a.col,
            row: a.row,
        };
        let area = Area {
            left: a.col,
            right: a.col,
            top: a.row,
            bottom: a.row,
        };
        let preview = Review::create(scene.clone(), &[candidate], area, Action::Remove).unwrap();
        let eligible = validate(&preview).is_ok();
        eprintln!(
            "MAP_PREVIEW {} #{} ({}, {}) eligible={} applied=false",
            a.id, n, a.col, a.row, eligible
        );
        assert_eq!(eligible, scene.approved_serial(key) == Some(n));
        if eligible {
            check_confirmation(&preview, Some(n)).unwrap();
            assert!(check_confirmation(&preview, None).is_err());
            scene
                .validate_removal(
                    &[vec![a.col as i32, a.row as i32]],
                    &[u32::from_str_radix(&key[2..], 16).unwrap()],
                )
                .unwrap();
        }
    }
}
