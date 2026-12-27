use super::*;
use crate::inventory_copy::{balanced_copy, Change};

fn check_copy(
    roots: &[PathBuf],
    dir: &Path,
    src: &Source,
    read: &Read,
    plan: &Plan,
    expected: &[Change],
) {
    let draft = copy::Candidate::build(src, read, plan)
        .unwrap()
        .unwrap_or_else(|| {
            panic!(
                "resident #{} in {}, carried {}, plan {plan:?}, reason {:?}, inventory {:?}",
                read.row.serial,
                src.file(),
                read.row.carried.len(),
                copy::restriction(read, plan),
                read.frame.rehearse(plan)
            )
        });
    let doc = draft.summary()["document"].clone();
    let delta: i64 = plan
        .equipment
        .iter()
        .map(|(key, v)| {
            let old = read.row.equipment.iter().find(|(k, _)| k == key).unwrap();
            v.as_deref().unwrap_or("").len() as i64 - old.1.len() as i64
        })
        .sum();
    if delta == 0 {
        assert_eq!(doc["format"], "ctw-resident-copy/2");
        assert!(doc.get("length_delta").is_none());
    } else {
        assert_eq!(doc["format"], "ctw-resident-copy/3");
        assert_eq!(doc["length_delta"], delta);
    }
    assert_eq!(
        doc["equipment"].as_array().unwrap().len(),
        plan.equipment.len()
    );
    assert_eq!(doc["changes"].as_array().unwrap().len(), plan.skills.len());
    if expected.is_empty() {
        assert!(doc.get("inventory").is_none());
    } else {
        assert_eq!(doc["inventory"], json!(expected));
    }
    let saved = draft.export(roots, src, dir, false).unwrap();
    let path = PathBuf::from(saved["save_path"].as_str().unwrap());
    let manifest = std::fs::read_to_string(saved["project_path"].as_str().unwrap()).unwrap();
    draft.verify(path.parent().unwrap(), src).unwrap();
    assert_eq!(
        &copy::Candidate::import(src, read, &manifest).unwrap(),
        plan
    );
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(bytes.len() as i64, read.raw.len() as i64 + delta);
    assert_eq!(doc["copy_sha256"], digest(&bytes));
    assert_ne!(doc["copy_sha256"], doc["source_sha256"]);
    assert!(src.read(roots).unwrap() == read.raw);
    let mut rows = residents::decode(&read.raw).unwrap();
    let selected = rows
        .iter_mut()
        .find(|r| r.serial == read.row.serial)
        .unwrap();
    for (key, after) in &plan.equipment {
        selected
            .equipment
            .iter_mut()
            .find(|(k, _)| k == key)
            .unwrap()
            .1 = after.clone().unwrap_or_default();
    }
    for (id, after) in &plan.skills {
        selected
            .skills
            .iter_mut()
            .find(|s| s.id == *id)
            .unwrap()
            .value = after.unwrap() as f32;
    }
    assert_eq!(rows, residents::decode(&bytes).unwrap());
    let old = save_table(&read.raw, false).unwrap();
    let new = save_table(&bytes, false).unwrap();
    assert_eq!(old.len(), new.len());
    let mut touched = 0;
    for (a, b) in old.iter().zip(new) {
        assert_eq!(a.id, b.id);
        assert_eq!(a.payload, b.payload);
        if let Some(entry) = expected.iter().find(|i| i.id.eq_ignore_ascii_case(&a.id)) {
            assert_eq!((a.value, b.value), (entry.before, entry.after));
            touched += 1;
        } else {
            assert_eq!(a.value, b.value);
        }
    }
    assert_eq!(touched, expected.len());
    if !expected.is_empty() && roots == crate::save_roots() {
        let mut project =
            json!({"residents":[doc.clone()],"map":null,"inventory":null,"technology":[]});
        let check = |plan: &Value| {
            crate::save_project::preview_save_project(
                src.clone(),
                Some(serde_json::from_value(plan.clone()).unwrap()),
                None,
            )
        };
        let result = check(&project);
        assert_eq!(result["ok"], true, "{}", result["error"]);
        assert_eq!(result["project"]["copy_sha256"], doc["copy_sha256"]);
        assert_eq!(result["project"]["resident_stock"], doc["inventory"]);
        let manual =
            crate::inventory_copy::preview_inventory_copy(src.clone(), expected.to_vec(), None);
        assert_eq!(manual["ok"], true);
        project["inventory"] = manual["project"].clone();
        assert!(check(&project)["error"]
            .as_str()
            .unwrap()
            .contains("同时用于"));
    }
    for field in ["before", "after", "key"] {
        let mut bad = doc.clone();
        bad["equipment"][0][field] = json!("invalid");
        assert!(copy::Candidate::import(src, read, &bad.to_string()).is_err());
    }
    let mut bad = doc.clone();
    bad["format"] = json!("ctw-resident-copy/1");
    assert!(copy::Candidate::import(src, read, &bad.to_string()).is_err());
    let mut bad = doc;
    if expected.is_empty() {
        bad["inventory"] = json!([{"id":"wood","before":1,"after":2}]);
    } else {
        bad["inventory"][0]["after"] = bad["inventory"][0]["before"].clone();
    }
    assert!(copy::Candidate::import(src, read, &bad.to_string()).is_err());
}

#[test]
fn configured_exchange_and_replacement_keep_a_single_balanced_inventory() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let Some(root) = std::env::var_os("CTW_EQUIPMENT_ROOT").map(PathBuf::from) else {
        return;
    };
    let _isolated = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let classes = capacity::GearCatalog::load(&root);
    let output = tempfile::tempdir().unwrap();
    let mut totals = [0; 10];
    for path in crate::save_map::paths(&roots) {
        let raw = std::fs::read(&path).unwrap();
        let src = source(&path, &raw);
        let mut exchanged = false;
        let mut replaced = false;
        let mut constructed = false;
        totals[0] += 1;
        for row in residents::decode(&raw).unwrap() {
            let f = frame(&raw, &row, &classes).unwrap();
            let read = Read {
                key: key(&src, row.serial).unwrap(),
                row,
                frame: f,
                raw: raw.clone(),
            };
            let skills = read
                .row
                .skills
                .first()
                .map(|s| (s.id.clone(), Some(if s.value == 0. { 7. } else { 0. })))
                .into_iter()
                .collect::<Vec<_>>();
            let f = &read.frame;
            let a = f.slots.iter().find(|s| s.key == "item_1").unwrap();
            let b = f.slots.iter().find(|s| s.key == "item_2").unwrap();
            if !exchanged
                && !a.unavailable
                && !b.unavailable
                && a.current != b.current
                && !read.row.reserved_slot(&a.key)
                && !read.row.reserved_slot(&b.key)
            {
                let plan = Plan {
                    skills: skills.clone(),
                    equipment: vec![
                        (a.key.clone(), b.current.clone()),
                        (b.key.clone(), a.current.clone()),
                    ],
                };
                check_copy(&roots, output.path(), &src, &read, &plan, &[]);
                totals[1] += 1;
                totals[2] += plan.skills.len();
                exchanged = true;
                let mut bad = plan.clone();
                bad.equipment[1] = bad.equipment[0].clone();
                assert!(copy::Candidate::build(&src, &read, &bad).is_err());
                let mut bad = plan;
                bad.skills = vec![("unknown-skill".into(), None)];
                assert!(copy::Candidate::build(&src, &read, &bad).unwrap().is_none());
            }
            if replaced && exchanged {
                break;
            }
            if replaced {
                continue;
            }
            for slot in &f.slots {
                let Some(id) = slot.current.as_deref() else {
                    continue;
                };
                if read.row.reserved_slot(&slot.key) {
                    continue;
                }
                let Some(old) = f.items[id].quantity else {
                    continue;
                };
                let other = f
                    .items
                    .values()
                    .filter(|it| {
                        it.class == slot.class
                            && it.id != id
                            && it.id.len() == id.len()
                            && it.quantity.is_some()
                    })
                    .max_by_key(|it| it.quantity);
                let Some(other) = other else {
                    continue;
                };
                let n = other.quantity.unwrap();
                let mut plan = Plan {
                    skills: vec![],
                    equipment: vec![(slot.key.clone(), Some(other.id.clone()))],
                };
                // A stock-balanced replacement may still strand carried items.
                // Exercise that refusal before looking for a legal replacement.
                if let Some(reason) = copy::restriction(&read, &plan) {
                    assert!(reason.contains("容量"), "{reason}");
                    assert!(copy::Candidate::build(&src, &read, &plan)
                        .unwrap()
                        .is_none());
                    totals[9] += 1;
                    continue;
                }
                let mut delta = vec![
                    Change {
                        id: id.into(),
                        before: old.into(),
                        after: i64::from(old) + 1,
                    },
                    Change {
                        id: other.id.clone(),
                        before: n.into(),
                        after: i64::from(n) - 1,
                    },
                ];
                if n > 0 {
                    delta.sort_by(|a, b| a.id.cmp(&b.id));
                    check_copy(&roots, output.path(), &src, &read, &plan, &delta);
                    totals[3] += 1;
                    replaced = true;
                } else if !constructed {
                    // Build a separate fixture, leaving the initial snapshot unchanged.
                    delta[1].after = 1;
                    let temp = balanced_copy(&raw, &src, &delta[1..]).unwrap();
                    let fixture = tempfile::tempdir().unwrap();
                    let folder = fixture.path().join("slot1");
                    std::fs::create_dir(&folder).unwrap();
                    let dest = folder.join(src.file());
                    std::fs::write(&dest, &temp).unwrap();
                    let fixture_src = source(&dest, &temp);
                    let fixture_roots = vec![fixture.path().to_owned()];
                    let supplied =
                        Read::load(&fixture_roots, &fixture_src, read.row.serial, Some(&root))
                            .unwrap();
                    delta[1].before = 1;
                    delta[1].after = 0;
                    delta.sort_by(|a, b| a.id.cmp(&b.id));
                    check_copy(
                        &fixture_roots,
                        output.path(),
                        &fixture_src,
                        &supplied,
                        &plan,
                        &delta,
                    );
                    totals[4] += 1;
                    constructed = true;
                } else {
                    continue;
                }
                plan.skills = skills.clone();
                if n == 0 {
                    assert!(copy::Candidate::build(&src, &read, &plan)
                        .unwrap()
                        .is_none());
                    totals[5] += 1;
                }
                let mut invalid = plan.clone();
                invalid.equipment[0].1 = None;
                if let Some(reason) = copy::restriction(&read, &invalid) {
                    assert!(reason.contains("容量"), "{reason}");
                    assert!(copy::Candidate::build(&src, &read, &invalid)
                        .unwrap()
                        .is_none());
                    totals[9] += 1;
                } else {
                    check_copy(
                        &roots,
                        output.path(),
                        &src,
                        &read,
                        &invalid,
                        &[Change {
                            id: id.into(),
                            before: old.into(),
                            after: i64::from(old) + 1,
                        }],
                    );
                    totals[6] += 1;
                }
                if let Some(wrong) = f.items.values().find(|it| it.class != slot.class) {
                    invalid.equipment[0].1 = Some(wrong.id.clone());
                    assert!(copy::Candidate::build(&src, &read, &invalid).is_err());
                    totals[7] += 1;
                }
                if let Some(guard) = f.slots.iter().find(|s| {
                    read.row.reserved_slot(&s.key) && !s.unavailable && s.current.is_some()
                }) {
                    invalid.equipment[0] = (guard.key.clone(), None);
                    assert!(copy::restriction(&read, &invalid)
                        .unwrap()
                        .contains("附属值"));
                    assert!(copy::Candidate::build(&src, &read, &invalid)
                        .unwrap()
                        .is_none());
                    totals[8] += 1;
                }
                if replaced {
                    break;
                }
            }
        }
        assert!(std::fs::read(path).unwrap() == raw);
    }
    eprintln!("gear files, swaps, with skill, natural stock, supplied fixture, shortage, unequip, class guard, companion guard, capacity guard: {totals:?}");
    assert!(
        totals[1] > 0
            && totals[2] > 0
            && totals[3] + totals[4] > 0
            && totals[6] > 0
            && totals[7] > 0
    );
}
