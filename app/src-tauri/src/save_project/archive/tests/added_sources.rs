use super::*;
use added::tests::{example, export_retained, selected};

#[test]
fn configured_separate_added_folders_reopen_with_only_the_expected_changes() {
    if std::env::var_os("CTW_STEAM_READ_BASELINE").is_none() {
        return;
    }
    let _scope = crate::test_saves::isolated();
    let roots = crate::test_saves::current().expect("isolated temporary slots");
    let levels = crate::local_data::file_root().unwrap().join("Levels");
    let out = tempfile::tempdir().unwrap();
    let (mut count, mut sides) = (0, 0);
    for path in paths(&roots) {
        let source = selected(&path);
        let raw = fs::read(&path).unwrap();
        let Some(sample) = example(&source, &raw, &levels) else {
            continue;
        };
        for mode in ["layers", "objects"] {
            let objects = mode == "objects";
            let only = sample.single(&raw, mode);
            let export = export_retained(&roots, &levels, &only, out.path());
            let archive = Archive::read(&export).unwrap();
            let doc = &archive.review.project;
            let plan = &doc["plan"];
            let proof = &doc["added_room"];
            assert_eq!(proof["mode"], mode);
            assert_eq!(proof["object_sha256"].is_string(), objects);
            assert_eq!(proof["ownership_confirmed"], false);
            assert_eq!(proof["can_delete"], false);
            assert_eq!(plan.get("objects").is_some(), objects);
            assert_eq!(plan["map"].is_null(), objects);
            assert_eq!(doc.get("object_removal").is_some(), objects);
            assert_eq!(doc.get("length_delta").is_some(), objects);
            assert!(fs::read(export.join(&source.file)).unwrap() == only.prior);
            assert!(archive.review.bytes == only.prior);
            assert!(archive.original == raw);
            let direct = json!(archive.compare(None).unwrap());
            assert_eq!(direct["width"], proof["width"]);
            assert_eq!(direct["height"], proof["height"]);
            assert_eq!(direct["boundary"]["area"], proof["selection"]["area"]);
            assert_eq!(direct["boundary"]["template_key"], proof["template_key"]);
            assert_eq!(direct["boundary"]["overridden"], 0);
            assert_eq!(
                direct["boundary"]["counts"],
                json!([only.cells + usize::from(objects), 0, 0, 0, 0])
            );
            assert_eq!(direct["layers"].as_array().unwrap().len(), only.cells);
            assert_eq!(direct["target_cells"], only.cells);
            if objects {
                assert_eq!(direct["objects"]["removed"], 1);
                assert_eq!(direct["object_targets"][0]["status"], 0);
                assert_eq!(
                    direct["object_targets"][0]["original_serials"],
                    sample.header["serials"]
                );
            } else {
                assert!(direct.get("object_targets").is_none());
                assert_eq!(direct["objects"]["removed"], 0);
                assert_eq!(direct["objects"]["added"], 0);
                assert_eq!(direct["objects"]["rows"], json!([]));
                assert_eq!(plan["map"]["candidate_sha256"], doc["copy_sha256"]);
                assert!(direct["layers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|v| v[1] == 0 && v[4] == 0));
                sides += only.cells;
            }
            if count == 0 {
                let _picker = PICKER.lock().unwrap();
                let opened = remember(&export).unwrap();
                let rev = opened["revision"].as_str().unwrap();
                let result = rehearse_retained_project(rev.into()).unwrap();
                assert_eq!(result["returned"]["size"], raw.len());
                assert_eq!(result["applied"]["size"], only.prior.len());
                assert_eq!(result["applied"]["sha256"], digest(&only.prior));
                assert_eq!(result["returned"]["sha256"], digest(&raw));
                let later = json!(archive.compare(Some(&sample.prior)).unwrap());
                if objects {
                    assert_eq!(later["object_targets"][0]["status"], 0);
                    assert!(later["layers"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|v| v[1] == 4));
                    assert_eq!(later["layers"].as_array().unwrap().len(), sample.cells);
                } else {
                    assert_eq!(later["objects"]["removed"], 1);
                    assert!(later.get("object_targets").is_none());
                }
                let manifest = export.join(added::MANIFEST);
                let known = fs::read(&manifest).unwrap();
                for (key, value) in [
                    ("mode", json!("joint")),
                    ("mode", json!(if objects { "layers" } else { "objects" })),
                    ("preserved_objects", json!(u32::MAX)),
                    ("can_delete", json!(true)),
                ] {
                    let mut bad: Value = serde_json::from_slice(&known).unwrap();
                    bad[key] = value;
                    fs::write(&manifest, bad.to_string()).unwrap();
                    assert!(Archive::read(&export).is_err());
                    assert!(archive.recheck().is_err());
                }
                fs::write(&manifest, known).unwrap();
                archive.recheck().unwrap();
                let mut mixed = only.clone();
                mixed.header["pair"] = sample.header["pair"].clone();
                mixed.prior = sample.prior.clone();
                let other = export_retained(&roots, &levels, &mixed, out.path());
                let reopened = Archive::read(&other).unwrap();
                assert!(reopened.review.bytes == only.prior);
                assert_ne!(reopened.review.revision, archive.review.revision);
            }
        }
        assert!(source.read(&roots).unwrap() == raw);
        count += 1;
    }
    assert!(count > 0 && sides > 0);
    eprintln!("separate added folders: {count} layers-only ({sides} sides), {count} objects-only ({count} records), 2 mixed observations");
}

#[test]
fn configured_added_room_survives_rotation_and_checks_each_retained_file() {
    if std::env::var_os("CTW_STEAM_READ_BASELINE").is_none() {
        return;
    }
    let _scope = crate::test_saves::isolated();
    let roots = crate::test_saves::current().expect("isolated temporary slots");
    let levels = crate::local_data::file_root().unwrap().join("Levels");
    let out = tempfile::tempdir().unwrap();
    let mut count = 0;
    let mut checked_layers = 0;
    for path in paths(&roots) {
        let source = selected(&path);
        let raw = fs::read(&path).unwrap();
        let Some(sample) = example(&source, &raw, &levels) else {
            continue;
        };
        let export = export_retained(&roots, &levels, &sample, out.path());
        let name = &source.file;
        let older = export.join(added::EARLIER).join(name);
        let original = export.join(BASE).join(name);
        let copy = export.join(name);
        let manifest = export.join(added::MANIFEST);
        assert!(fs::read(&older).unwrap() == sample.prior);
        assert!(fs::read(&original).unwrap() == raw);
        assert!(fs::read(&copy).unwrap() == sample.prior);
        assert_eq!(source.read(&roots).unwrap(), raw);
        assert_eq!(fs::read_dir(&export).unwrap().count(), 4);
        let archive = Archive::read(&export).unwrap();
        let info = archive.review.info();
        let proof = &info["project"]["added_room"];
        assert_eq!(proof["ownership_confirmed"], false);
        assert_eq!(proof["can_delete"], false);
        assert_eq!(proof["same_world_confirmed"], false);
        assert_eq!(proof["earlier_sha256"], digest(&sample.prior));
        assert_eq!(proof["source_ms"], source.modified_ms);
        let report = json!(archive.compare(None).unwrap());
        let layers = report["layers"].as_array().unwrap();
        assert_eq!(layers.len(), sample.cells);
        assert!(layers.iter().all(|v| v[1] == 0 && v[4] == 0));
        assert_eq!(report["object_targets"][0]["status"], 0);
        assert_eq!(
            report["object_targets"][0]["original_serials"],
            sample.header["serials"]
        );
        assert_eq!(report["objects"]["removed"], 1);
        assert_eq!(report["objects"]["added"], 0);
        count += 1;
        checked_layers += layers.len();
        if count != 1 {
            continue;
        }

        // The archive and the slot live in different, isolated temporary trees.
        // Discard the path from the test catalog before invoking the IPC code.
        let moved = path.with_extension("sav.rotated");
        assert!(!moved.exists());
        fs::rename(&path, &moved).unwrap();
        let _picker = PICKER.lock().unwrap();
        let opened = remember(&export).unwrap();
        let rev = opened["revision"].as_str().unwrap();
        assert_eq!(opened["retained"], true);
        let restored = rehearse_retained_project(rev.into()).unwrap();
        assert_eq!(restored["applied"]["sha256"], digest(&sample.prior));
        assert_eq!(restored["returned"]["sha256"], digest(&raw));
        assert_eq!(opened["project"], info["project"]);
        assert_eq!(json!(review_retained_changes(rev.into()).unwrap()), report);
        let follow = |bytes: &[u8]| {
            follow_up::run(
                || panic!("must not consult the save catalog"),
                &packet(json!({"retained":true}), &opened, bytes),
            )
        };
        let reverted = json!(follow(&raw).unwrap());
        assert!(reverted["layers"]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v[1] == 1));
        assert_eq!(reverted["object_targets"][0]["status"], 1);
        assert_eq!(reverted["same_world_confirmed"], false);
        assert_eq!(json!(follow(&sample.prior).unwrap()), report);
        assert!(later(rev, &Plan::default(), &raw).is_err());
        let known = fs::read(&manifest).unwrap();
        let doc: Value = serde_json::from_slice(&known).unwrap();
        for file in [&original, &older, &copy, &manifest] {
            let good = fs::read(file).unwrap();
            let mut changed = good.clone();
            let middle = changed.len() / 2;
            changed[middle] ^= 1;
            fs::write(file, changed).unwrap();
            assert!(archive.recheck().is_err());
            assert!(follow(&raw).is_err(), "{}", file.display());
            assert!(rehearse_retained_project(rev.into()).is_err());
            fs::write(file, good).unwrap();
        }
        for (key, value) in [
            ("/steps/0/target", json!(0)),
            ("/selection/front", json!(600)),
            ("/can_delete", json!(true)),
            ("/earlier_ms", json!(source.modified_ms)),
            ("/file", json!("../game1.sav")),
            ("/serials", json!([])),
        ] {
            let mut bad = doc.clone();
            *bad.pointer_mut(key).unwrap() = value;
            fs::write(&manifest, bad.to_string()).unwrap();
            assert!(Archive::read(&export).is_err(), "{key}");
        }
        // A different valid timestamp is a different review even with the same target.
        let mut shifted = doc;
        shifted["earlier_ms"] = json!(source.modified_ms - 10);
        fs::write(&manifest, shifted.to_string()).unwrap();
        assert_ne!(Archive::read(&export).unwrap().review.revision, rev);
        assert!(follow(&raw).is_err());
        fs::write(&manifest, known).unwrap();
        let extra = export.join("original/unlisted.sav");
        fs::write(&extra, b"extra").unwrap();
        assert!(Archive::read(&export).is_err());
        fs::remove_file(&extra).unwrap();
        fs::rename(&older, out.path().join("old.sav")).unwrap();
        assert!(Archive::read(&export).is_err());
        assert!(!path.exists());
        assert!(fs::read(&moved).unwrap() == raw);
        fs::rename(moved, &path).unwrap();
    }
    assert!(count > 0);
    eprintln!("retained added rooms: {count} folders, {checked_layers} layers, {count} objects, checked changes to all four files and a missing source");
}
