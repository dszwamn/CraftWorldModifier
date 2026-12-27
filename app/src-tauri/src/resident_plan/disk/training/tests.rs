use super::*;
use crate::resident_plan::disk::tests::source;

fn empty() -> save_project::Plan {
    serde_json::from_value(json!({"technology":[],"inventory":null,"map":null})).unwrap()
}
fn base() -> Request {
    Request {
        serials: vec![2, 1],
        profile: Some("miner".into()),
        level: Some(10.),
        raise_only: false,
        equipment: vec![],
    }
}

#[test]
fn reject_duplicate_people_unknown_profile_slots_and_invalid_amounts() {
    for serials in [vec![], vec![2, 2], (1..=41).collect()] {
        assert!(Request { serials, ..base() }.validate().is_err());
    }
    for level in [None, Some(-1.), Some(100001.), Some(f64::NAN)] {
        assert!(Request { level, ..base() }.validate().is_err());
    }
    assert!(Request {
        profile: Some("missing".into()),
        ..base()
    }
    .validate()
    .is_err());
    for equipment in [
        vec![("helmet".into(), None), ("helmet".into(), None)],
        vec![("wrong".into(), None)],
        vec![("helmet".into(), Some("".into()))],
    ] {
        assert!(Request {
            equipment,
            ..base()
        }
        .validate()
        .is_err());
    }
    for (id, _, skills) in TRAINING_PROFILES {
        let req = Request {
            profile: Some(id.into()),
            level: Some(0.),
            ..base()
        };
        assert_eq!(req.validate().unwrap(), (skills, 0.));
    }
}

#[test]
fn configured_training_uses_held_skills_and_one_shared_stock() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _fixtures = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let mut checked = BTreeSet::new();
    let mut presets = BTreeSet::new();
    let (mut changed, mut ignored, mut gear, mut blocked) = (0, 0, 0, 0);
    for path in crate::save_map::paths(&roots) {
        let raw = std::fs::read(&path).unwrap();
        let src = source(&path, &raw);
        let people = residents::decode(&raw).unwrap();
        if people.len() < 2 {
            continue;
        }
        let catalog = read_saved_training(src.clone());
        assert!(catalog["ok"] == true && catalog["read_only"] == true);
        assert_eq!(catalog["people"].as_array().unwrap().len(), people.len());
        assert_eq!(catalog["profiles"].as_array().unwrap().len(), 5);
        assert_eq!(catalog["slots"].as_array().unwrap().len(), 8);
        assert_eq!(catalog["source_sha256"], src.sha256());
        if checked.is_empty() {
            if let Some((id, _, skills)) = TRAINING_PROFILES.iter().find(|p| {
                people.iter().any(|r| {
                    r.skills
                        .iter()
                        .any(|s| p.2.contains(&s.id.as_str()) && s.value > 0.)
                })
            }) {
                let serials = people.iter().take(40).map(|p| p.serial).collect();
                let r = build(
                    src.clone(),
                    empty(),
                    Request {
                        serials,
                        profile: Some((*id).into()),
                        level: Some(0.),
                        raise_only: true,
                        ..base()
                    },
                )
                .unwrap();
                let count = people
                    .iter()
                    .take(40)
                    .flat_map(|p| &p.skills)
                    .filter(|s| skills.contains(&s.id.as_str()) && s.value > 0.)
                    .count();
                assert_eq!(r["training"]["preserved"].as_array().unwrap().len(), count);
                assert_eq!(r["training"]["changed"], 0);
                assert!(r["project"].is_null());
            }
            assert!(build(
                src.clone(),
                empty(),
                Request {
                    serials: vec![0],
                    ..base()
                }
            )
            .is_err());
            let row = &people[0];
            if let Some((id, _, _)) = TRAINING_PROFILES
                .iter()
                .find(|r| !row.skills.iter().any(|s| r.2.contains(&s.id.as_str())))
            {
                let req = Request {
                    serials: vec![row.serial],
                    profile: Some((*id).into()),
                    ..base()
                };
                let none = build(src.clone(), empty(), req).unwrap();
                assert_eq!(none["training"]["skipped"][0]["serial"], row.serial);
                assert!(none["project"].is_null());
            }
        }
        for (id, _, skills) in TRAINING_PROFILES {
            if presets.contains(id) && checked.contains(src.file()) {
                continue;
            }
            let holds =
                |r: &&residents::Resident| r.skills.iter().any(|s| skills.contains(&s.id.as_str()));
            let mut selected = people.iter().filter(holds).take(2).collect::<Vec<_>>();
            if selected.is_empty() {
                continue;
            }
            let expected = selected.len();
            if let Some(skip) = people.iter().find(|r| !holds(r)) {
                selected.push(skip);
            }
            let request = Request {
                serials: selected.iter().map(|r| r.serial).collect(),
                profile: Some(id.into()),
                level: Some(773.25),
                raise_only: false,
                equipment: vec![],
            };
            let result = build(src.clone(), empty(), request.clone()).unwrap();
            assert_eq!(result["ok"], true, "{result}");
            assert_eq!(result["verified_rollback"], true);
            assert_eq!(result["training"]["changed"], expected);
            assert_eq!(
                result["training"]["skipped"].as_array().unwrap().len(),
                selected.len() - expected
            );
            let docs = result["project"]["plan"]["residents"].as_array().unwrap();
            assert_eq!(docs.len(), expected);
            for (d, r) in docs.iter().zip(selected.iter()) {
                assert_eq!(d["serial"], r.serial);
                assert_eq!(d["format"], "ctw-resident-copy/1");
                for edit in d["changes"].as_array().unwrap() {
                    let key = edit["id"].as_str().unwrap();
                    assert!(skills.contains(&key));
                    assert!(r.skills.iter().any(|s| s.id == key));
                    assert_eq!(edit["after"], 773.25);
                }
            }
            let imported = save_project::preview_save_project(
                src.clone(),
                None,
                Some(result["project"].to_string()),
            );
            assert_eq!(result["revision"], imported["revision"]);
            let previous = serde_json::from_value(result["project"]["plan"].clone()).unwrap();
            assert!(build(src.clone(), previous, request)
                .unwrap_err()
                .contains("已在整合"));
            presets.insert(id);
            checked.insert(src.file().to_string());
            changed += expected;
            ignored += selected.len() - expected;
        }
        if (gear == 0 || blocked == 0) && !catalog["items"].as_array().unwrap().is_empty() {
            for p in &people {
                for (key, id) in &p.equipment {
                    if id.is_empty() {
                        continue;
                    }
                    let protected = p.reserved_slot(key);
                    if (protected && blocked > 0) || (!protected && gear > 0) {
                        continue;
                    }
                    let request = Request {
                        serials: vec![p.serial],
                        profile: None,
                        level: None,
                        raise_only: false,
                        equipment: vec![(key.to_string(), None)],
                    };
                    let item = catalog["items"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|r| r["id"] == *id);
                    if !protected && item.is_none() {
                        continue;
                    }
                    let result = build(src.clone(), empty(), request);
                    if protected {
                        assert!(result.unwrap_err().contains("附属值"));
                        blocked += 1;
                    } else {
                        let report = result.unwrap();
                        let stock = &report["project"]["resident_stock"][0];
                        assert_eq!(stock["id"], *id);
                        assert_eq!(
                            stock["after"].as_u64().unwrap(),
                            item.unwrap()["available"].as_u64().unwrap() + 1
                        );
                        assert_eq!(report["project"]["length_delta"], -(id.len() as i64));
                        gear += 1;
                    }
                }
            }
        }
        assert_eq!(src.read(&roots).unwrap(), raw);
        if checked.len() >= 2 && presets.len() == 5 && gear > 0 && blocked > 0 {
            break;
        }
    }
    eprintln!("training worlds {checked:?}, profiles {presets:?}, changed {changed}, skipped {ignored}, unequipped {gear}, protected {blocked}");
    assert!(changed > 0 && ignored > 0 && checked.len() >= 2);
    if std::env::var_os("CTW_EQUIPMENT_ROOT").is_some() {
        assert!(gear > 0 && blocked > 0);
    }
}
