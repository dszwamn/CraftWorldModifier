use super::*;
use crate::save_project::{archive, digest, follow_up, publish, Change, Plan, Review};
use std::{fs, path::Path};

mod population;

fn act(field: Field, serial: u32, op: &str, value: Option<f64>) -> Action {
    Action {
        field,
        serial,
        operation: op.into(),
        value,
    }
}
#[test]
fn gold_mana_and_speed_are_bounded_and_pause_preserves_the_selected_rate() {
    assert_eq!(gold_target(999, "multiply", Some(2.)).unwrap(), 1998);
    assert_eq!(gold_target(999, "percent", Some(50.)).unwrap(), 500);
    assert_eq!(gold_target(12, "add", Some(-80.)).unwrap(), 0);
    assert_eq!(
        gold_target(2_000_000_000, "add", Some(1.)).unwrap(),
        2_000_000_000
    );
    assert!(gold_target(4, "set", Some(1.2)).is_err());
    assert!(gold_target(4, "multiply", Some(f64::NAN)).is_err());
    assert_eq!(mana_target(40., 201., "percent", Some(50.)).unwrap(), 100.5);
    assert_eq!(mana_target(40., 201., "add", Some(-100.)).unwrap(), 0.);
    assert_eq!(mana_target(40., 201., "fill", None).unwrap(), 201.);
    assert_eq!(mana_target(40., 201., "set", Some(300.)).unwrap(), 201.);
    assert!(mana_target(40., 201., "percent", None).is_err());
    assert!(mana_target(201., 40., "fill", None).is_err());
    let mut time = crate::time_error("fixture");
    time.ok = true;
    time.speed = Some(2.);
    time.active_speed = Some(2.);
    time.pid = Some(7);
    let p = speed_plan(&time, 7, 2., "pause", None).unwrap();
    assert_eq!(p["rate"], 0.);
    assert_eq!(p["target"], 2.);
    time.active_speed = Some(0.);
    assert_eq!(
        speed_plan(&time, 7, 2., "set", Some(3.)).unwrap()["rate"],
        0.
    );
    assert_eq!(
        speed_plan(&time, 7, 2., "resume", None).unwrap()["rate"],
        2.
    );
    for v in [0., 0.24, 20.1, f32::NAN] {
        assert!(speed_plan(&time, 7, 2., "set", Some(v)).is_err())
    }
    assert!(speed_plan(&time, 8, 2., "resume", None).is_err());
    assert!(speed_plan(&time, 7, 1., "set", Some(2.)).is_err());
}

#[test]
fn configured_independent_basics_project_reopens_and_compares() {
    let Ok(paths) = std::env::var("CTW_QUEST_SAVE_FILES") else {
        return;
    };
    let levels_ok = growth::standard_levels();
    let cycle_ok = standard_cycle();
    if std::env::var_os("CTW_EQUIPMENT_ROOT").is_some() {
        assert!(cycle_ok && levels_ok);
    }
    let mut tested = [false; 2];
    for path in paths.split('|').filter(|s| s.ends_with(".sav")) {
        let raw = fs::read(path).unwrap();
        let secondary = crate::save_tables::secondary(&raw);
        if tested[usize::from(secondary)] {
            continue;
        }
        let frame = Frame::read(&raw).unwrap();
        let people = frame.people.as_ref().unwrap();
        let Some(p) = people
            .values()
            .find(|r| r.condition().can_move && r.condition().x > 90.)
        else {
            continue;
        };
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("saves");
        let dir = root.join("slot1");
        fs::create_dir_all(&dir).unwrap();
        let file = if secondary { "game2.sav" } else { "game1.sav" };
        let disk = dir.join(file);
        fs::write(&disk, &raw).unwrap();
        let source: Source = serde_json::from_value(
            json!({"profile":root,"slot":"slot1","file":file,"sha256":digest(&raw)}),
        )
        .unwrap();
        let roots = vec![root];
        let gold = *frame.gold.as_ref().unwrap();
        let mut edits = Changes::new();
        use Field::*;
        let move_to = p.condition().x - 60.;
        let operations = [
            act(Gold, 0, "add", Some(25.)),
            act(Maximum, 0, "sync", Some(377.)),
            act(Mana, 0, "percent", Some(50.)),
            act(Level, 0, "level", Some(13.)),
            act(Xp, 0, "progress", Some(50.)),
            act(Production, 0, "set", Some(8.)),
            act(Hardening, 0, "set", Some(7.)),
            act(Magic, 0, "set", Some(6.)),
            act(Education, 0, "set", Some(5.)),
            act(Time, 0, "set", Some(360.)),
            act(X, p.serial, "set", Some(move_to as f64)),
            act(Hp, 0, "fill_all", None),
            act(Satiety, 0, "fill_all", None),
        ];
        for a in operations {
            if (!levels_ok && matches!(a.field, Level | Xp)) || (!cycle_ok && a.field == Time) {
                continue;
            }
            frame.apply(&mut edits, a, true).unwrap();
        }
        assert!(frame
            .apply(&mut edits, act(Hp, u32::MAX, "set", Some(2.)), true)
            .is_err());
        let steps = edits.into_values().collect::<Vec<_>>();
        let r = frame
            .info(&source, &steps, Some(act(Gold, 0, "reset", None)), true)
            .unwrap();
        assert_eq!(r["changes"].as_array().unwrap().len(), steps.len() - 1);
        assert!(frame
            .info(&source, &steps, Some(act(Time, 0, "set", Some(620.))), true)
            .is_err());
        assert!(frame
            .info(&source, &steps, Some(act(Time, 0, "set", Some(1.))), false)
            .is_err());
        assert_eq!(frame.info(&source, &steps, None, false).is_err(), cycle_ok);
        let removed = frame
            .info(&source, &steps, Some(act(Time, 0, "reset", None)), false)
            .unwrap();
        assert_eq!(
            removed["changes"].as_array().unwrap().len(),
            steps.len() - usize::from(cycle_ok)
        );
        let mut bad = steps.clone();
        bad.push(bad[0].clone());
        assert!(frame.validate(&bad).is_err());
        bad.pop();
        bad[0].before += 1.;
        assert!(frame.validate(&bad).is_err());
        let plan = Plan {
            basics: steps.clone(),
            ..Plan::default()
        };
        let single = Review::run(&roots, &source, plan.clone()).unwrap();
        let verify = Frame::read(&single.bytes).unwrap();
        assert_eq!(verify.gold, Ok(gold + 25));
        assert_eq!(verify.value((Maximum, 0)), Ok(377.));
        assert_eq!(verify.value((Mana, 0)), Ok(188.5));
        if levels_ok {
            assert_eq!(verify.value((Level, 0)), Ok(13.));
            assert_eq!(verify.value((Xp, 0)), Ok(819200.));
        } else {
            for field in [Level, Xp] {
                assert_eq!(verify.value((field, 0)), frame.value((field, 0)));
            }
        }
        assert_eq!(verify.world.as_ref().unwrap().skills(), Ok([8, 7, 6, 5]));
        assert_eq!(
            verify.world.as_ref().unwrap().day,
            frame.world.as_ref().unwrap().day
        );
        assert_eq!(verify.person(p.serial).unwrap().condition().x, move_to);
        for row in people.values() {
            let a = row.condition();
            let b = verify.person(row.serial).unwrap().condition();
            assert_eq!(b.hp, Some(a.hp.unwrap().max(a.max_hp.unwrap())));
            assert_eq!(b.satiety, Some(10.));
            if row.serial != p.serial {
                assert_eq!((a.x, a.y), (b.x, b.y));
            }
        }
        assert!(single.basics.project(&single.bytes).as_ref() == raw.as_slice());
        let a = compare_snapshots(&raw, &single.bytes).unwrap();
        let b = compare_snapshots(&single.bytes, &raw).unwrap();
        assert_eq!(a["matched"], people.len());
        assert_eq!(a["changes"].as_array().unwrap().len(), steps.len());
        for (left, right) in a["changes"]
            .as_array()
            .unwrap()
            .iter()
            .zip(b["changes"].as_array().unwrap())
        {
            assert_eq!(left["serial"], right["serial"]);
            assert_eq!(left["field"], right["field"]);
            assert_eq!(left["before"], right["after"]);
            assert_eq!(left["after"], right["before"]);
        }
        let inv = save_table(&raw, false).unwrap();
        let other = inv
            .iter()
            .find(|r| r.id != "money" && r.value > 0)
            .unwrap_or(&inv[0]);
        let entry = inventory_copy::Change {
            id: other.id.clone(),
            before: other.value,
            after: other.value + 1,
        };
        let doc = |entry: inventory_copy::Change| {
            let b =
                inventory_copy::balanced_copy(&raw, &source, std::slice::from_ref(&entry)).unwrap();
            json!({"format":"ctw-inventory-copy/1","file":file,"source_sha256":digest(&raw),"copy_sha256":digest(&b),
                "entries":[entry],"total":inv.len(),"changed":1})
        };
        let conflict = Plan {
            inventory: Some(doc(inventory_copy::Change {
                id: "money".into(),
                before: gold,
                after: gold + 25,
            })),
            ..plan.clone()
        };
        assert!(Review::run(&roots, &source, conflict).is_err());
        let nodes = save_table(&raw, true).unwrap();
        let node = &nodes[0];
        let (grid, terrain) = ctw_structure::save_map::decode_environment(&raw).unwrap();
        let meta = disk.metadata().unwrap();
        let map_source = crate::save_map::Selected {
            profile: roots[0].to_string_lossy().into_owned(),
            slot: "slot1".into(),
            file: file.into(),
            size: meta.len(),
            modified_ms: crate::file_modified_ms(&meta),
            sha256: digest(&raw),
        };
        let steps_map:Vec<ctw_structure::grid_edit::Stroke> = serde_json::from_value(json!([
            {"layer":"explored","left":0,"right":1,"top":0,"bottom":0,"filter":{"only":terrain.explored[0]},"target":1-terrain.explored[0]},
            {"layer":"water","left":0,"right":0,"top":0,"bottom":0,"filter":{"only":terrain.water[0]},"target":if terrain.water[0]==0{128}else{0}}
        ])).unwrap();
        let map =
            crate::map_copy::Review::run(&roots, &map_source, &steps_map, &Default::default())
                .unwrap()
                .preview();
        assert_eq!(map["ok"], true, "{map}");
        assert_eq!(map["project"]["water"], 1);
        assert_eq!(
            map["project"]["explored"],
            1 + usize::from(terrain.explored[0] == terrain.explored[1])
        );
        assert_eq!(map["project"]["cells"], map["project"]["explored"]);
        let plan = Plan {
            map: Some(map["project"].clone()),
            inventory: Some(doc(entry)),
            technology: vec![Change {
                id: node.id.clone(),
                before: node.value,
                progress: node.progress,
                after: if node.value == 2 { 0 } else { 2 },
            }],
            ..plan
        };
        let reviewed = Review::run(&roots, &source, plan.clone()).unwrap();
        let imported = Review::import(&roots, &source, &reviewed.project.to_string()).unwrap();
        assert!(imported.bytes == reviewed.bytes);
        let (new_grid, new_terrain) =
            ctw_structure::save_map::decode_environment(&reviewed.bytes).unwrap();
        assert!(new_grid == grid);
        assert_ne!(new_terrain.water[0], terrain.water[0]);
        assert!(new_terrain.water[1..] == terrain.water[1..]);
        assert!(new_terrain.explored[2..] == terrain.explored[2..]);
        let new_nodes = save_table(&reviewed.bytes, true).unwrap();
        assert_eq!(new_nodes[0].value, plan.technology[0].after);
        assert!(new_nodes[1..]
            .iter()
            .zip(&nodes[1..])
            .all(|(a, b)| a.id == b.id && a.value == b.value && a.progress == b.progress));
        let updated = save_table(&reviewed.bytes, false).unwrap();
        assert!(inv.iter().zip(&updated).all(|(a, b)| a.id == b.id
            && b.value - a.value
                == if a.id == "money" {
                    25
                } else if a.id == other.id {
                    1
                } else {
                    0
                }));
        for (latest, status) in [(&raw, 1), (&reviewed.bytes, 0)] {
            let result =
                serde_json::to_value(follow_up::compare(&raw, &reviewed, latest).unwrap()).unwrap();
            assert_eq!(result["counts"][4][status], 2);
            assert_eq!(result["counts"][5][status], 1);
            assert_eq!(result["target_cells"], map["project"]["cells"]);
            let rows = result["basics"].as_array().unwrap();
            assert_eq!(rows.len(), steps.len() - 1);
            assert!(rows.iter().all(|r| r["status"] == status));
        }
        let out = tmp.path().join("exports");
        assert!(publish(&roots, &source, plan.clone(), &single.revision, &out, true).is_err());
        let paths = publish(
            &roots,
            &source,
            plan.clone(),
            &reviewed.revision,
            &out,
            true,
        )
        .unwrap();
        assert!(fs::read(&disk).unwrap() == raw);
        let folder = Path::new(paths["project_path"].as_str().unwrap())
            .parent()
            .unwrap();
        assert!(archive::rebuilt_copy(folder).unwrap() == reviewed.bytes);
        fs::write(&disk, &reviewed.bytes).unwrap();
        assert!(Review::run(&roots, &source, plan).is_err());
        assert!(archive::rebuilt_copy(folder).unwrap() == reviewed.bytes);
        eprintln!(
            "{file} verified {} basic fields, {} non-target inventory entries retained, {} people, {} untouched tech nodes, {} changed map cells (water + explored)",
            steps.len(),
            inv.len() - 2,
            people.len(),
            nodes.len()-1,
            map["project"]["cells"]
        );
        tested[usize::from(secondary)] = true;
    }
    assert!(tested[0] || tested[1]);
}

#[test]
fn configured_growth_layout_and_guarded_edits() {
    let Ok(paths) = std::env::var("CTW_QUEST_SAVE_FILES") else {
        return;
    };
    use Field::*;
    let mut totals = [0usize; 4];
    for path in paths.split('|').filter(|s| !s.is_empty()) {
        let raw = fs::read(path).unwrap();
        let frame = Frame::read(&raw).unwrap();
        totals[0] += 1;
        let world = frame.world.as_ref().unwrap();
        let skills = world.skills().unwrap();
        let mut edits = Changes::new();
        if skills.iter().all(|v| (1..=9999).contains(v)) {
            totals[1] += 1;
        } else {
            let mut target = skills;
            let i = skills.iter().position(|v| !(1..=9999).contains(v)).unwrap();
            target[i] = 1;
            assert!(world
                .copy_with_growth(&raw, 0., 1., 0., 620., Some(target))
                .is_err());
        }
        if frame.experience.is_ok() {
            totals[2] += 1;
        } else {
            assert!(
                frame
                    .experience
                    .as_ref()
                    .unwrap_err()
                    .contains("标准表不符"),
                "{path} {:?}",
                frame.experience
            );
            assert!(frame
                .apply(&mut edits, act(Level, 0, "next", None), true)
                .is_err());
        }
        if totals[3] != 0 || frame.experience.is_err() || world.current <= 1. || skills[0] > 9999 {
            continue;
        }
        totals[3] += 1;
        let plan = |changes: &Changes| changes.values().cloned().collect::<Vec<_>>();
        let change = |edits: &mut Changes, k, op, v| frame.apply(edits, act(k, 0, op, v), true);
        change(&mut edits, Maximum, "set", Some(1.)).unwrap();
        assert_eq!(frame.planned(&edits, Mana), Ok(1.));
        assert!(frame.validate(&[edits[&(Maximum, 0)].clone()]).is_err());
        assert!(change(&mut edits, Mana, "reset", None)
            .unwrap_err()
            .contains("一并恢复"));
        assert_eq!(frame.planned(&edits, Mana), Ok(1.));
        assert_eq!(
            change(&mut edits, Maximum, "reset", None).unwrap()["changed"],
            2
        );
        assert!(edits.is_empty());
        change(&mut edits, Maximum, "set", Some(1.)).unwrap();
        change(&mut edits, Maximum, "set", Some(850.)).unwrap();
        assert_eq!(frame.planned(&edits, Mana), Ok(1.));
        change(&mut edits, Mana, "fill", None).unwrap();
        assert_eq!(frame.planned(&edits, Mana), Ok(850.));
        change(&mut edits, Maximum, "reset", None).unwrap();
        assert!(edits.is_empty());
        if std::env::var_os("CTW_EQUIPMENT_ROOT").is_some() {
            assert!(growth::standard_levels());
            change(&mut edits, Level, "level", Some(1.)).unwrap();
            assert!(change(&mut edits, Level, "add_levels", Some(-1.)).is_err());
            change(&mut edits, Xp, "progress", Some(99.)).unwrap();
            assert_eq!(frame.planned(&edits, Xp), Ok(99.));
            change(&mut edits, Level, "next", None).unwrap();
            assert_eq!(frame.planned(&edits, Xp), Ok(100.));
            change(&mut edits, Level, "level", Some(40.)).unwrap();
            assert!(change(&mut edits, Level, "next", None).is_err());
            assert!(change(&mut edits, Xp, "progress", Some(33.)).is_err());
            assert!(change(&mut edits, Xp, "set", Some(1.1)).is_err());
            change(&mut edits, Xp, "set", Some(i32::MAX as f64)).unwrap();
            assert!(frame.validate(&plan(&edits)).is_ok());
            assert!(frame.validate(&[edits[&(Xp, 0)].clone()]).is_err());
            change(&mut edits, Xp, "reset", None).unwrap();
            assert!(edits.is_empty());
        }
        for v in [0., 0.9, 1.5, 10000.] {
            let mut attempt = Changes::new();
            assert!(
                change(&mut attempt, Production, "set", Some(v)).is_err()
                    || frame.validate(&plan(&attempt)).is_err()
            );
        }
        for v in [0., f64::NAN, 1e9] {
            assert!(change(&mut edits, Maximum, "sync", Some(v)).is_err());
        }
        let mut broken = raw.clone();
        let at = broken
            .windows(17)
            .position(|s| s == b"LibraryBehaviour\0")
            .unwrap();
        broken[at + 55] = 5;
        let guard = read_clock_and_mana(&broken).unwrap();
        assert!(guard.skills().is_err());
        assert!(guard.copy_with(&broken, 0., 0., 620.).is_ok());
    }
    eprintln!(
        "growth files={}, editable skills={}, aligned XP={}, boundary sample={}",
        totals[0], totals[1], totals[2], totals[3]
    );
    assert!(totals[0] > 0);
}
