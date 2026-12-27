use super::*;
use crate::save_structures::generation::{self, added::tests::selected};
use ctw_structure::save_objects;
use storage::Action;

#[test]
fn configured_paired_exports_reject_stale_steps_and_reopen_without_slot() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _scope = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join(ROOT);
    for path in crate::save_map::paths(&roots) {
        let source = selected(&path);
        let raw = fs::read(&path).unwrap();
        let (_, obs) = save_objects::decode(&raw).unwrap();
        let Some(egg) = obs.objects.iter().find(|o| o.id == "dragon_egg") else {
            continue;
        };
        let at =
            crate::save_tables::inventory_start(&crate::save_table(&raw, false).unwrap()).unwrap();
        let targets = (0..4)
            .map(|i| save_objects::trials::Target {
                serial: egg.serial,
                col: i % 2,
                row: i / 2,
            })
            .collect::<Vec<_>>();
        if place_copy(&raw, at, &targets).is_err() {
            continue;
        }
        for kind in ["copy", "batch"] {
            let output = tmp.path().join(format!("{DIR}-{kind}"));
            let (selection, revision) = if kind == "batch" {
                let batch = json!({"id":egg.id,"count":4,"col":0,"row":0,"spacing":1});
                let plan = crate::object_layout::plan_saved_objects(
                    source.clone(),
                    Some(serde_json::from_value(batch.clone()).unwrap()),
                );
                (
                    json!({"batch":batch}),
                    plan["plan"]["layout_revision"].clone(),
                )
            } else {
                let req = generation::Selection::Copy {
                    serials: vec![egg.serial],
                    left: 0,
                    top: 0,
                };
                let plan = generation::rehearse_save_objects(source.clone(), req).unwrap();
                (
                    json!({"serials":[egg.serial],"left":0,"top":0}),
                    plan["result"]["layout_revision"].clone(),
                )
            };
            let origin = serde_json::from_value(
                json!({"kind":"layout","source":source,"revision":revision,"selection":selection}),
            )
            .unwrap();
            let state = create(origin, &roots, &root, vec![]).unwrap();
            let id = state["id"].as_str().unwrap();
            let old = state["stamp"].as_str().unwrap();
            assert!(process(&root, id, old, None).is_err());
            let step = |s: &str, action: Action| {
                let mut slot = storage::open(&root, id).unwrap();
                slot.change(s, action, |_| Ok(())).unwrap();
                slot.report().unwrap()
            };
            let done = step(old, Action::Apply);
            let stamp = done["stamp"].as_str().unwrap();
            let preview = process(&root, id, stamp, None).unwrap();
            let rev = preview["revision"].as_str().unwrap();
            assert!(process(&root, id, old, Some((&output, rev, &roots))).is_err());
            assert!(process(&root, id, stamp, Some((&output, &"0".repeat(64), &roots))).is_err());
            assert!(!output.exists() || fs::read_dir(&output).unwrap().next().is_none());
            let saved = process(&root, id, stamp, Some((&output, rev, &roots))).unwrap();
            assert_eq!(preview["project"], saved["project"]);
            assert_eq!(saved["project"]["kind"], kind);
            let expected = if kind == "batch" { 4 } else { 1 };
            assert_eq!(
                saved["project"]["proof"]["rows"].as_array().unwrap().len(),
                expected
            );
            let folder = Path::new(saved["path"].as_str().unwrap());
            let world = Path::new(saved["save_path"].as_str().unwrap());
            let original = Path::new(saved["original_path"].as_str().unwrap());
            let copy = fs::read(world).unwrap();
            assert_eq!(
                save_objects::decode(&copy).unwrap().1.objects.len(),
                obs.objects.len() + expected
            );
            let added = saved["project"]["proof"]["rows"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v["serial"].as_u64().unwrap() as u32)
                .collect::<Vec<_>>();
            let destination = tmp.path().join(format!("removed-{kind}"));
            assert!(
                removal::export(folder, &"f".repeat(64), &added, &destination, &roots).is_err()
            );
            assert!(removal::export(folder, rev, &[egg.serial], &destination, &roots).is_err());
            assert!(!destination.exists());
            let mut selections = vec![added.clone()];
            if added.len() >= 4 {
                selections.push(vec![added[0], added[2]]);
            }
            for picked in &selections {
                let r = removal::export(folder, rev, picked, &destination, &roots).unwrap();
                let child = Path::new(r["path"].as_str().unwrap());
                assert_eq!(
                    r["project"]["original_restored"],
                    picked.len() == added.len()
                );
                assert_eq!(r["project"]["removed"], json!(picked));
                assert_eq!(r["project"]["parent_revision"], rev);
                assert_eq!(r["project"]["parent"], saved["project"]);
                assert_eq!(fs::read(r["added_path"].as_str().unwrap()).unwrap(), copy);
                let final_path = Path::new(r["save_path"].as_str().unwrap());
                let result = fs::read(final_path).unwrap();
                let out = save_objects::decode(&result).unwrap().1;
                assert_eq!(out.objects[..obs.objects.len()], obs.objects);
                assert_eq!(
                    out.objects[obs.objects.len()..]
                        .iter()
                        .map(|o| o.serial)
                        .collect::<Vec<_>>(),
                    added
                        .iter()
                        .copied()
                        .filter(|s| !picked.contains(s))
                        .collect::<Vec<_>>()
                );
                if picked.len() == added.len() {
                    assert_eq!(result, raw);
                }
                assert_eq!(reopen(child).unwrap(), r);
                // Replacing an output, its input or a selection must fail a fresh check.
                for (role, bad) in [
                    ("original_path", &copy),
                    ("save_path", &copy),
                    ("added_path", &raw),
                ] {
                    let name = Path::new(r[role].as_str().unwrap());
                    let bytes = fs::read(name).unwrap();
                    fs::write(name, bad).unwrap();
                    assert!(reopen(child).is_err());
                    fs::write(name, bytes).unwrap();
                }
                let changed = Path::new(r["project_path"].as_str().unwrap());
                let mut forged = r["project"].clone();
                forged["removed"] = json!([egg.serial]);
                fs::write(changed, encode(&forged).unwrap()).unwrap();
                assert!(reopen(child).is_err());
                assert_eq!(fs::read(world).unwrap(), copy);
                assert_eq!(fs::read(original).unwrap(), raw);
                eprintln!(
                    "{}: removed {}/{} new IDs, retained {} records, restored {}",
                    kind,
                    picked.len(),
                    added.len(),
                    out.objects.len(),
                    result == raw
                );
            }
            let undone = step(stamp, Action::Undo);
            assert!(process(&root, id, stamp, Some((&output, rev, &roots))).is_err());
            assert_eq!(
                fs::read(Path::new(undone["working"].as_str().unwrap()).join(&source.file))
                    .unwrap(),
                raw
            );
            fs::rename(root.join(id), tmp.path().join(kind)).unwrap();
            assert_eq!(reopen(folder).unwrap()["revision"], rev);
            let bad = folder.join("extra");
            fs::write(&bad, b"unknown").unwrap();
            assert!(reopen(folder).is_err());
            fs::remove_file(bad).unwrap();
            fs::write(original, &copy).unwrap();
            assert!(reopen(folder).is_err());
            fs::write(original, &raw).unwrap();
            fs::write(world, &raw).unwrap();
            assert!(reopen(folder).is_err());
            fs::write(world, &copy).unwrap();
            let mut forged = saved["project"].clone();
            forged["proof"]["first"] = json!(0);
            fs::write(folder.join(DOC), encode(&forged).unwrap()).unwrap();
            assert!(reopen(folder).is_err());
            forged = saved["project"].clone();
            forged["file"] = json!("../game1.sav");
            forged["layout"]["file"] = forged["file"].clone();
            fs::write(folder.join(DOC), encode(&forged).unwrap()).unwrap();
            assert!(reopen(folder).is_err());
            assert_eq!(fs::read(&path).unwrap(), raw);
            eprintln!("placement {kind} original={} added={expected} bytes={} world={} quests={} reopened without slot; stale and tampered exports refused",obs.objects.len(),copy.len()-raw.len(),source.file,saved["project"]["proof"]["quests"]);
        }
        return;
    }
    panic!("missing eligible single-cell object sample")
}
