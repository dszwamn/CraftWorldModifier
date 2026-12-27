use super::*;
use crate::save_project::{digest, follow_up, publish, Review};
use std::fs;

#[test]
fn configured_multiple_residents_survive_table_and_grid_edits_in_both_worlds() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _isolated = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let dir = tempfile::tempdir().unwrap();
    let mut worlds = BTreeSet::new();
    for path in crate::save_map::paths(&roots) {
        let file = path.file_name().unwrap().to_str().unwrap();
        if worlds.contains(file) {
            continue;
        }
        let bytes = fs::read(&path).unwrap();
        let mut people = decode(&bytes).unwrap();
        people.retain(|r| !r.skills.is_empty());
        if people.len() < 2 {
            continue;
        }
        let slot = path.parent().unwrap();
        let mut raw = json!({"profile":slot.parent().unwrap(),"slot":slot.file_name().unwrap().to_str(),
             "file":file,"sha256":digest(&bytes)});
        let source: Source = serde_json::from_value(raw.clone()).unwrap();
        let mut docs = Vec::new();
        for row in people.iter().take(2) {
            let skill = &row.skills[0];
            let amount = if skill.value == 0. { 3.875 } else { 0. };
            let state = disk::read_saved_resident_plan(source.clone(), row.serial);
            let edits =
                serde_json::from_value(json!({"skills":[[skill.id,amount]],"equipment":[]}))
                    .unwrap();
            let preview = disk::preview_saved_resident_plan(
                source.clone(),
                row.serial,
                state["stamp"].as_str().unwrap().into(),
                Some(edits),
                None,
            );
            assert_eq!(preview["copy"]["verified_rollback"], true, "{preview}");
            docs.push(preview["copy"]["document"].clone());
        }
        let t = save_table(&bytes, true).unwrap().remove(0);
        let v = save_table(&bytes, false).unwrap().remove(0);
        let qty = if v.value == 0 { 3 } else { 0 };
        let inv = inventory_copy::preview_inventory_copy(
            source.clone(),
            vec![Change {
                id: v.id,
                before: v.value,
                after: qty,
            }],
            None,
        );
        assert_eq!(inv["ok"], true);
        let meta = path.metadata().unwrap();
        raw["modified_ms"] = json!(crate::file_modified_ms(&meta));
        raw["size"] = json!(meta.len());
        let (_, env) = ctw_structure::save_map::decode_environment(&bytes).unwrap();
        let steps = json!([{"layer":"explored","left":0,"top":0,"right":0,"bottom":0,"filter":"any","target":1-env.explored[0]}]);
        let grid = crate::map_copy::preview_save_map_copy(
            serde_json::from_value(raw).unwrap(),
            serde_json::from_value(steps).unwrap(),
            None,
            None,
            None,
            None,
        );
        assert_eq!(grid["ok"], true, "{}", grid["error"]);
        let mut plan = Plan {
            basics: vec![],
            technology: vec![crate::save_project::Change {
                id: t.id,
                before: t.value,
                progress: t.progress,
                after: if t.value == 2 { 0 } else { 2 },
            }],
            inventory: Some(inv["project"].clone()),
            map: Some(grid["project"].clone()),
            residents: docs,
            objects: None,
            gate: None,
        };
        let reviewed = Review::run(&roots, &source, plan.clone()).unwrap();
        assert_eq!(reviewed.project["resident_stock"], json!([]));
        let mut browser_plan = json!(plan);
        web_numbers(&mut browser_plan);
        let browser_plan: Plan = serde_json::from_value(browser_plan).unwrap();
        let replay = Review::run(&roots, &source, browser_plan.clone()).unwrap();
        assert_eq!(reviewed.revision, replay.revision);
        assert!(reviewed.bytes == replay.bytes);
        let out = publish(
            &roots,
            &source,
            browser_plan,
            &reviewed.revision,
            dir.path(),
            true,
        )
        .unwrap();
        let doc = fs::read_to_string(out["project_path"].as_str().unwrap()).unwrap();
        let reload = Review::import(&roots, &source, &doc).unwrap();
        assert!(fs::read(out["save_path"].as_str().unwrap()).unwrap() == reload.bytes);
        assert!(fs::read(out["original_path"].as_str().unwrap()).unwrap() == bytes);
        for (actual, status) in [(&bytes, 1), (&reload.bytes, 0)] {
            let report = json!(follow_up::compare(&bytes, &reload, actual).unwrap());
            if status == 1 {
                assert_eq!(report["roster"]["ok"], true);
                assert_eq!(report["roster"]["changes"], json!([]));
            } else {
                assert!(report.get("roster").is_none());
            }
            assert_eq!(report["residents"].as_array().unwrap().len(), 2);
            assert!(report["residents"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["status"] == status));
            for kind in [3, 4, 5] {
                assert_eq!(report["counts"][kind][status as usize], 1);
            }
        }
        let first = &people[0];
        let skill = &first.skills[0];
        let other = ctw_structure::save_objects::residents::skill_copy(
            &bytes,
            first.serial,
            &[(
                &skill.id,
                skill.value,
                if skill.value == 5. { 6. } else { 5. },
            )],
        )
        .unwrap();
        let (rows, roster) = reviewed.people.compare(&bytes, &other, false).unwrap();
        assert_eq!(rows[0]["status"], 2);
        assert_eq!(rows[1]["status"], 1);
        assert_eq!(roster.unwrap()["changes"].as_array().unwrap().len(), 1);
        // Both targets belong to different residents. A plan that only
        // targets the first must still expose the other person's change.
        let mut personal = plan.clone();
        personal.residents.truncate(1);
        let partial = Review::build(&source, &bytes, personal).unwrap();
        let result = json!(follow_up::compare(&bytes, &partial, &reload.bytes).unwrap());
        assert_eq!(result["residents"].as_array().unwrap().len(), 1);
        assert_eq!(result["residents"][0]["status"], 0);
        assert_eq!(result["roster"]["ok"], true);
        let extra = result["roster"]["changes"].as_array().unwrap();
        assert_eq!(extra.len(), 2);
        assert!(extra.iter().any(|v| v["serial"] == people[1].serial));
        let mut no_people = plan.clone();
        no_people.residents.clear();
        let only_tables = Review::build(&source, &bytes, no_people).unwrap();
        let result = json!(follow_up::compare(&bytes, &only_tables, &reload.bytes).unwrap());
        assert!(result.get("residents").is_none());
        assert_eq!(result["roster"]["changes"], json!(extra));
        eprintln!("other resident changes checked with one or no roster targets in {file}");
        // Two different-length removals in one file. The old skill of one
        // person may supply the reference for another in the same source.
        let mut flexible = plan.clone();
        flexible.residents.clear();
        let mut length_delta = 0i64;
        for row in people.iter().take(2) {
            let skill = &row.skills[0];
            let state = disk::read_saved_resident_plan(source.clone(), row.serial);
            let edits =
                serde_json::from_value(json!({"skills":[[skill.id,null]],"equipment":[]})).unwrap();
            let res = disk::preview_saved_resident_plan(
                source.clone(),
                row.serial,
                state["stamp"].as_str().unwrap().into(),
                Some(edits),
                None,
            );
            let doc = &res["copy"]["document"];
            assert_eq!(doc["format"], "ctw-resident-copy/3", "{res}");
            assert_eq!(doc["length_delta"], -13 - (skill.id.len() as i64));
            length_delta += doc["length_delta"].as_i64().unwrap();
            flexible.residents.push(doc.clone());
        }
        let resized = Review::run(&roots, &source, flexible.clone()).unwrap();
        assert_eq!(resized.project["length_delta"], length_delta);
        assert_eq!(
            resized.bytes.len() as i64,
            bytes.len() as i64 + length_delta
        );
        let changed = publish(
            &roots,
            &source,
            flexible.clone(),
            &resized.revision,
            dir.path(),
            true,
        )
        .unwrap();
        let file_path = std::path::Path::new(changed["project_path"].as_str().unwrap());
        let check =
            Review::import(&roots, &source, &fs::read_to_string(file_path).unwrap()).unwrap();
        assert!(check.bytes == resized.bytes);
        assert!(fs::read(changed["save_path"].as_str().unwrap()).unwrap() == resized.bytes);
        let archived =
            crate::save_project::archive::rebuilt_copy(file_path.parent().unwrap()).unwrap();
        assert!(archived == resized.bytes);
        for (actual, status) in [(&bytes, 1), (&resized.bytes, 0)] {
            let report = json!(follow_up::compare(&bytes, &resized, actual).unwrap());
            assert_eq!(report["residents"].as_array().unwrap().len(), 2);
            assert!(report["residents"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["status"] == status && r["expected"] == ""));
            for kind in [3, 4, 5] {
                assert_eq!(report["counts"][kind][status as usize], 1);
            }
        }
        // Final operation removes only a hand-selected subset. The earlier
        // two variable-sized edits must survive another layout change.
        let selection = crate::save_structures::plan::sample_removal(&bytes).unwrap();
        let ids = crate::save_structures::plan::removal_serials(&bytes, &selection).unwrap();
        let mut with_objects = flexible.clone();
        with_objects.objects = Some(selection.clone());
        let joined = Review::run(&roots, &source, with_objects.clone()).unwrap();
        let removed = resized.bytes.len() - joined.bytes.len();
        assert_eq!(joined.project["object_removal"]["removed_bytes"], removed);
        assert_eq!(joined.project["object_removal"]["removed"], ids.len());
        assert_eq!(
            joined.project["object_removal"]["ownership_confirmed"],
            false
        );
        assert_eq!(
            joined.project["length_delta"],
            length_delta - removed as i64
        );
        let check = publish(
            &roots,
            &source,
            with_objects,
            &joined.revision,
            dir.path(),
            true,
        )
        .unwrap();
        let manifest = std::path::Path::new(check["project_path"].as_str().unwrap());
        assert!(
            crate::save_project::archive::rebuilt_copy(manifest.parent().unwrap()).unwrap()
                == joined.bytes
        );
        assert!(
            Review::import(&roots, &source, &fs::read_to_string(manifest).unwrap())
                .unwrap()
                .bytes
                == joined.bytes
        );
        assert!(fs::read(check["save_path"].as_str().unwrap()).unwrap() == joined.bytes);
        for (latest, expected) in [(&bytes, 1), (&joined.bytes, 0), (&resized.bytes, 1)] {
            let r = json!(follow_up::compare(&bytes, &joined, latest).unwrap());
            let outcomes = r["object_targets"].as_array().unwrap();
            assert!(!outcomes.is_empty() && outcomes.iter().all(|v| v["status"] == expected));
            assert_eq!(
                r["objects"]["removed"],
                if expected == 0 { ids.len() } else { 0 }
            );
            assert_eq!(r["residents"].as_array().unwrap().len(), 2);
            assert_eq!(r["target_cells"], 1);
        }
        let just_objects = Plan {
            objects: Some(selection.clone()),
            ..Plan::default()
        };
        let checked = Review::run(&roots, &source, just_objects.clone()).unwrap();
        assert!(
            checked.bytes
                == ctw_structure::save_objects::remove_copy(&bytes, &ids)
                    .unwrap()
                    .0
        );
        for key in [
            "selected",
            "source_sha256",
            "sha256",
            "captured_ms",
            "projection",
        ] {
            let mut wrong = just_objects.clone();
            wrong.objects.as_mut().unwrap()[key] = json!(null);
            assert!(Review::run(&roots, &source, wrong).is_err());
        }
        eprintln!("joint object, roster, grid, inventory and technology: {file}, objects {ids:?}, removed bytes {removed}");
        flexible.residents.reverse();
        assert!(
            Review::run(&roots, &source, flexible.clone())
                .unwrap()
                .bytes
                == resized.bytes
        );
        flexible.residents[0]["length_delta"] = json!(0);
        assert!(Review::run(&roots, &source, flexible).is_err());
        eprintln!("two variable-size residents with map, stock and tech: {file}, size change {length_delta}");
        let mut wrong = plan.clone();
        wrong.residents[1] = wrong.residents[0].clone();
        assert!(Review::run(&roots, &source, wrong)
            .err()
            .unwrap()
            .contains("已有一份"));
        let mut wrong = plan.clone();
        wrong.residents[0]["source_sha256"] = json!("0".repeat(64));
        assert!(Review::run(&roots, &source, wrong).is_err());
        let mut wrong = plan.clone();
        wrong.residents[0]["changes"][0]["after"] = json!(12345);
        assert!(Review::run(&roots, &source, wrong).is_err());
        plan.residents.reverse();
        assert!(Review::run(&roots, &source, plan).unwrap().bytes == reviewed.bytes);
        assert!(bytes == fs::read(&path).unwrap());
        worlds.insert(file.to_owned());
        if worlds.len() == 2 {
            break;
        }
    }
    eprintln!("combined two residents, inventory, technology and explored cell, verified project reload and follow-up: {worlds:?}");
    assert!(worlds.contains("game1.sav") && worlds.contains("game2.sav"));
}
