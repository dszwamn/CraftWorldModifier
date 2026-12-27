use super::*;
use crate::resident_plan::disk::{copy, frame, key, tests::source, Read};
use ctw_structure::save_objects::residents;
use serde_json::json;
use std::{fs, path::PathBuf};

#[test]
fn capacity_properties_and_ambiguous_equipment() {
    assert_eq!(bonus("armor=25%, capacity=2,shine"), Some(2));
    assert_eq!(bonus("cap=2,description=capacity=4"), Some(0));
    for invalid in [
        "capacity",
        "capacity=-1",
        "capacity=1.5",
        "capacity=256",
        "capacity=2,capacity=2",
        "capacity=x3",
    ] {
        assert_eq!(bonus(invalid), None);
    }
    let pack = Pack {
        base: Some(3),
        carried: 5,
        bonuses: BTreeMap::from([
            ("small".into(), Some(1)),
            ("large".into(), Some(2)),
            ("bad".into(), None),
        ]),
    };
    assert_eq!(pack.estimate(["", "ring"].into_iter()).total, Some(3));
    assert_eq!(pack.estimate(["large", "ring"].into_iter()).total, Some(5));
    assert_eq!(pack.estimate(["small", "large"].into_iter()).total, None);
    assert_eq!(pack.estimate(["bad"].into_iter()).total, None);
}

#[test]
fn partial_worker_overrides_and_duplicate_gear() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    fs::create_dir(&data).unwrap();
    fs::write(data.join("creatures.xml"),r#"<root><creature name="worker"><params><ai value="worker"/><capacity value="3"/></params></creature><creature name="worker_female"><params><ai value="worker"/><capacity value="4"/></params></creature></root>"#).unwrap();
    fs::write(data.join("creatures_1.xml"),r#"<root><creature name="worker" merge="partial"><params><speed value="40"/></params></creature></root>"#).unwrap();
    let bag = |n| {
        format!(
            r#"<root><!-- <resource name="no" class="item" application="equip" properties="capacity=8"/> --><resource name="bag" class="item" application="equip" properties="capacity={n}"/></root>"#
        )
    };
    fs::write(data.join("craft_resources.xml"), bag(2)).unwrap();
    let initial = GearCatalog::load(dir.path());
    assert_eq!(initial.base, [Some(3), Some(4)]);
    assert_eq!(initial.bonus("bag"), Some(2));
    assert!(!initial.bonuses.contains_key("no"));
    fs::write(data.join("craft_resources_1.xml"), bag(4)).unwrap();
    fs::write(data.join("creatures_1.xml"),r#"<root><creature name="worker" merge="partial"><params><capacity value="8"/></params></creature></root>"#).unwrap();
    let changed = GearCatalog::load(dir.path());
    assert_eq!(changed.base, [None, Some(4)]);
    assert_eq!(changed.bonus("bag"), None);
}

#[test]
fn configured_full_backpack_cannot_be_removed_but_can_move_slots() {
    let (Some(root), Ok(files)) = (
        std::env::var_os("CTW_EQUIPMENT_ROOT"),
        std::env::var("CTW_QUEST_SAVE_FILES"),
    ) else {
        return;
    };
    let catalog = GearCatalog::load(&PathBuf::from(root));
    let actual = catalog
        .bonuses
        .iter()
        .filter(|(_, v)| v.is_some_and(|n| n > 0))
        .collect::<BTreeMap<_, _>>();
    eprintln!("worker base {:?}, equipment {actual:?}", catalog.base);
    assert!(catalog.base.iter().all(Option::is_some));
    let mut counts = [0usize; 9];
    for file in files.split('|').filter(|s| !s.is_empty()) {
        let raw = fs::read(file).unwrap();
        let rows = residents::decode(&raw).unwrap();
        counts[0] += 1;
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("slot1").join(if raw[4] == 2 {
            "game2.sav"
        } else {
            "game1.sav"
        });
        fs::create_dir(dest.parent().unwrap()).unwrap();
        fs::write(&dest, &raw).unwrap();
        let src = source(&dest, &raw);
        for row in rows {
            counts[1] += 1;
            let estimated = catalog.status(&row);
            counts[2] += usize::from(estimated.bonus.is_some_and(|v| v > 0));
            counts[3] += usize::from(estimated.total.is_none());
            counts[4] += usize::from(
                estimated
                    .total
                    .is_some_and(|v| usize::from(v) < row.carried.len()),
            );
            counts[5] = counts[5].max(row.carried.len());
            let Some((slot, bag)) = row
                .equipment
                .iter()
                .find(|(_, id)| catalog.bonus(id).is_some_and(|v| v > 0))
            else {
                continue;
            };
            let old = (*slot).to_owned();
            let alt = if old == "item_1" { "item_2" } else { "item_1" };
            let other = row
                .equipment
                .iter()
                .find(|(s, _)| *s == alt)
                .unwrap()
                .1
                .clone();
            let clear = Plan {
                equipment: vec![(old.clone(), None)],
                skills: vec![],
            };
            let swap = Plan {
                equipment: vec![
                    (old, (!other.is_empty()).then_some(other)),
                    (alt.into(), Some(bag.clone())),
                ],
                skills: vec![],
            };
            let would_overflow = row.carried.len() > usize::from(estimated.base.unwrap());
            let pack = catalog.pack(&row);
            assert_eq!(pack.restriction(&row, &clear).is_some(), would_overflow);
            assert!(pack.restriction(&row, &swap).is_none());
            if !would_overflow && counts[8] > 0 {
                continue;
            }
            let read = Read {
                key: key(&src, row.serial).unwrap(),
                frame: frame(&raw, &row, &catalog).unwrap(),
                row,
                raw: raw.clone(),
            };
            if would_overflow {
                assert!(copy::restriction(&read, &clear).unwrap().contains("容量"));
                assert!(copy::Candidate::build(&src, &read, &clear)
                    .unwrap()
                    .is_none());
                counts[6] += 1;
                if let Some(c) = copy::Candidate::build(&src, &read, &swap).unwrap() {
                    assert!(c.summary()["document"]["inventory"].is_null());
                    counts[7] += 1;
                }
            } else if let Some(c) = copy::Candidate::build(&src, &read, &clear).unwrap() {
                assert_eq!(
                    c.summary()["document"]["inventory"]
                        .as_array()
                        .unwrap()
                        .len(),
                    1
                );
                counts[8] += 1;
            }
        }
        assert_eq!(fs::read(&dest).unwrap(), raw);
    }
    eprintln!("files/residents/with-bonus/unknown/exceeded/most-carried/refused/shuffled/removed {counts:?}");
    assert!(counts[0] > 0);
    if std::env::var_os("CTW_REQUIRE_LOADED_PACK").is_some() {
        assert!(counts[6] > 0 && counts[7] > 0 && counts[8] > 0);
    }
}

#[test]
fn loaded_bag_guard_reaches_person_training_and_merged_project() {
    if std::env::var_os("CTW_REQUIRE_LOADED_PACK").is_none() {
        return;
    }
    use crate::resident_plan::disk::{
        preview_saved_resident_plan, training::preview_saved_training,
    };
    let _guard = crate::test_saves::isolated();
    let isolated = crate::test_saves::current().unwrap();
    let root = crate::local_data::file_root().unwrap();
    let catalog = GearCatalog::load(&root);
    let files = std::env::var("CTW_QUEST_SAVE_FILES").unwrap();
    for file in files.split('|').filter(|s| !s.is_empty()) {
        let bytes = fs::read(file).unwrap();
        for row in residents::decode(&bytes).unwrap() {
            let capacity = catalog.status(&row);
            if !capacity
                .base
                .is_some_and(|n| row.carried.len() > usize::from(n))
            {
                continue;
            }
            let Some((slot, id)) = row
                .equipment
                .iter()
                .find(|(s, id)| !row.reserved_slot(s) && catalog.bonus(id).is_some_and(|v| v > 0))
            else {
                continue;
            };
            let name = if bytes[4] == 2 {
                "game2.sav"
            } else {
                "game1.sav"
            };
            // Only the private copy owned by this test thread is replaced.
            let dest = isolated[0].join("slot1").join(name);
            fs::create_dir_all(dest.parent().unwrap()).unwrap();
            fs::write(&dest, &bytes).unwrap();
            let src = source(&dest, &bytes);
            let mut read = Read::current(&src, row.serial).unwrap();
            let snap = read.snapshot().unwrap();
            assert!(snap["equipment_stock"][id].is_u64());
            let clear = Plan {
                equipment: vec![((*slot).into(), None)],
                skills: vec![],
            };
            let current = preview_saved_resident_plan(
                src.clone(),
                row.serial,
                snap["stamp"].as_str().unwrap().to_owned(),
                Some(clear.clone()),
                None,
            );
            assert_eq!(current["ok"], true, "{current}");
            assert_eq!(current["plan"], json!(clear));
            assert!(
                current["copy"].is_null()
                    && current["copy_blocked"].as_str().unwrap().contains("容量")
            );
            let mut project = json!({"technology":[],"inventory":null,"map":null});
            let group = preview_saved_training(
                src.clone(),
                serde_json::from_value(project.clone()).unwrap(),
                serde_json::from_value(json!({"serials":[row.serial],"equipment":clear.equipment}))
                    .unwrap(),
            );
            assert_eq!(group["ok"], false, "{group}");
            assert!(
                group["project"].is_null() && group["error"].as_str().unwrap().contains("容量")
            );
            // Reproduce a plan created on a machine with a larger base limit.
            // A valid digest alone must not authorize it with this installation.
            read.frame.pack.as_mut().unwrap().base = Some(row.carried.len() as u16);
            assert_ne!(read.snapshot().unwrap()["stamp"], snap["stamp"]);
            let old = copy::Candidate::build(&src, &read, &clear)
                .unwrap()
                .unwrap();
            project["residents"] = json!([old.summary()["document"]]);
            let report = crate::save_project::preview_save_project(
                src.clone(),
                Some(serde_json::from_value(project).unwrap()),
                None,
            );
            assert_eq!(report["ok"], false, "{report}");
            assert!(
                report["error"].as_str().unwrap().contains("容量"),
                "{report}"
            );
            assert_eq!(src.read(&isolated).unwrap(), bytes);
            eprintln!(
                "{} #{} carried {} with {} · blocked personal, training, merged replay",
                name,
                row.serial,
                row.carried.len(),
                id
            );
            return;
        }
    }
    panic!("no full bag in the selected fixture set");
}
