use super::*;
use crate::{
    save_map::paths,
    save_project::{Plan, Review},
    save_structures::generation::added::tests::selected,
};
fn pick(field: Field, ids: Option<Vec<u32>>, percent: Option<u32>) -> Selection {
    Selection {
        field,
        all: ids.is_none(),
        serials: ids,
        percent,
    }
}
#[test]
fn disk_species_are_restricted_and_targets_are_directional() {
    use Field::*;
    assert_eq!(species("imp_pet").unwrap().0, PetHp);
    assert_eq!(species("rat").unwrap().0, MonsterHp);
    assert_eq!(species("sheep").unwrap().0, AnimalHp);
    for id in [
        "worker",
        "worker_female",
        "base_mob",
        "new_pet",
        "unknown",
        "",
        "cat_pet_house",
    ] {
        assert!(species(id).is_none());
    }
    for (field, before, after, ok) in [
        (PetHp, 0.4, 0.5, true),
        (PetHp, 0.4, 0.3, false),
        (PetHp, 0., 1., false),
        (MonsterHp, 1., 0., true),
        (MonsterHp, 1., 0.1, false),
        (AnimalHp, 1., 0., true),
        (AnimalHp, 1., 2., false),
    ] {
        assert_eq!(
            Edit {
                field,
                serial: 1,
                before,
                after
            }
            .allowed_health(),
            ok
        );
    }
}
#[test]
fn configured_pet_and_group_plans_round_trip_and_do_not_change_other_records() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    use Field::*;
    let _scope = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let mut seen = [false; 3];
    for path in paths(&roots) {
        if seen.iter().all(|s| *s) {
            break;
        }
        let src = Source::selected(&selected(&path));
        let bytes = src.read(&roots).unwrap();
        let secondary = crate::save_tables::secondary(&bytes);
        let rows = health::inspect(&bytes).unwrap();
        let pet = rows.values().find(|r| {
            species(&r.entry.id).is_some_and(|s| s.0 == PetHp)
                && r.health.is_some_and(|(hp, cap)| hp > 0. && hp < cap)
        });
        let sample = if pet.is_some() && !seen[2] {
            2
        } else {
            usize::from(secondary)
        };
        if seen[sample] {
            continue;
        }
        let mut frame = Frame::read(&bytes).unwrap();
        frame.animals = Some(rows.clone());
        let mut changes = Changes::new();
        let count = |field| {
            rows.values()
                .filter(|r| species(&r.entry.id).is_some_and(|s| s.0 == field))
                .count()
        };
        let Some(one) = rows.values().find(|r| {
            species(&r.entry.id).is_some_and(|s| s.0 == MonsterHp)
                && r.health.is_some_and(|v| v.0 > 0.)
        }) else {
            continue;
        };
        let serial = one.entry.serial;
        for bad in [
            pick(Hp, None, None),
            pick(PetHp, None, Some(0)),
            pick(PetHp, None, Some(101)),
            pick(PetHp, Some(vec![serial]), Some(90)),
            pick(AnimalHp, Some(vec![serial]), None),
            pick(MonsterHp, Some(vec![]), None),
            pick(MonsterHp, Some(vec![serial, serial]), None),
            pick(MonsterHp, None, Some(40)),
            Selection {
                field: MonsterHp,
                serials: None,
                all: false,
                percent: None,
            },
        ] {
            assert!(apply(&frame, &mut changes, bad).is_err());
            assert!(changes.is_empty());
        }
        assert_eq!(
            apply(
                &frame,
                &mut changes,
                pick(MonsterHp, Some(vec![serial]), None)
            )
            .unwrap()["changed"],
            1
        );
        if count(AnimalHp) > 0 {
            let result = apply(&frame, &mut changes, pick(AnimalHp, None, None)).unwrap();
            assert_eq!(
                result["changed"].as_u64().unwrap() as usize
                    + result["skipped"].as_array().unwrap().len(),
                count(AnimalHp)
            );
        }
        if let Some(p) = pet {
            let id = p.entry.serial;
            let (hp, cap) = p.health.unwrap();
            let percent = pick(PetHp, Some(vec![id]), Some(75));
            let partial = apply(&frame, &mut changes, percent).unwrap();
            let expected = (f64::from(cap) * 0.75) as f32;
            if hp < expected {
                assert_eq!(partial["changed"], 1);
                assert_eq!(changes[&(PetHp, id)].after, f64::from(expected));
            }
            apply(&frame, &mut changes, pick(PetHp, None, Some(100))).unwrap();
            let lower = apply(&frame, &mut changes, pick(PetHp, Some(vec![id]), Some(50))).unwrap();
            assert_eq!(lower["unchanged"], 1);
            assert_eq!(changes[&(PetHp, id)].after, f64::from(cap));
        }
        let edits = changes.into_values().collect::<Vec<_>>();
        let plan = Plan {
            basics: edits.clone(),
            ..Default::default()
        };
        let review = Review::run(&roots, &src, plan.clone()).unwrap();
        assert!(review.basics.project(&review.bytes).as_ref() == bytes);
        let checked = health::inspect(&review.bytes).unwrap();
        for (&id, entry) in &rows {
            let actual = &checked[&id];
            if let Some(e) = edits.iter().find(|e| e.serial == id) {
                assert_eq!(
                    actual.health,
                    Some((e.after as f32, entry.health.unwrap().1))
                );
            } else {
                assert_eq!(entry, actual);
            }
        }
        for (b, target) in [(&bytes, 1), (&review.bytes, 0)] {
            let diff = crate::save_project::follow_up::compare(&bytes, &review, b).unwrap();
            let report = json!(diff);
            let details = report["basics"].as_array().unwrap();
            assert_eq!(details.len(), edits.len());
            assert!(details
                .iter()
                .all(|e| e["status"] == target && e["name"].is_string()));
        }
        let result = project(&src, &bytes, &edits, None).unwrap();
        let parsed: Vec<Edit> = serde_json::from_value(result["changes"].clone()).unwrap();
        assert_eq!(parsed, edits);
        let mut tampered = plan;
        tampered.basics[0].field = Hp;
        assert!(Review::run(&roots, &src, tampered).is_err());
        assert!(src.read(&roots).unwrap() == bytes);
        seen[sample] = true;
        eprintln!(
            "health {} {sample} records {} pets {} edits {} kept {}",
            src.file(),
            rows.len(),
            count(PetHp),
            edits.len(),
            rows.len() - edits.len()
        );
    }
    eprintln!("main/secondary/injured pet {seen:?}");
    assert!(seen[0]);
}
