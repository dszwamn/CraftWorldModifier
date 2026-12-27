use super::*;
use crate::save_snapshots::{publish, read_files};

#[test]
fn archived_rehearsal_survives_slot_rotation_and_detects_partial_or_corrupt_folders() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("backups");
    let output = tmp.path().join("save_projects");
    let roots = [tmp.path().join("profile"), tmp.path().join("other")];
    let profile = roots[0].to_str().unwrap();
    let slot = "slot2";
    let dir = roots[0].join(slot);
    fs::create_dir_all(&dir).unwrap();
    for name in ["game1.sav", "game2.sav", "game1.sav.bak", "info"] {
        fs::write(dir.join(name), format!("archived {name}")).unwrap();
    }
    let snapshot = read_files(&dir).unwrap();
    let saved = publish(&root, &dir, slot, "manual", &snapshot).unwrap();
    let id = saved["snapshot_id"].as_str().unwrap();
    let first = read_pair(&root, &roots, slot, profile, id).unwrap();
    fs::remove_file(dir.join("game2.sav")).unwrap();
    fs::write(dir.join("game1.sav"), b"later game1.sav").unwrap();
    fs::write(dir.join("info.bak"), b"later info").unwrap();
    let current = read_files(&dir).unwrap();
    let pair = read_pair(&root, &roots, slot, profile, id).unwrap();
    let save = |to: &Path, rev: &str| retain(&root, &roots, slot, profile, id, rev, to);
    assert!(save(&output, &first.revision).is_err());
    assert!(!output.exists());
    for path in [dir.join("out"), root.join("out")] {
        assert!(save(&path, &pair.revision).is_err());
        assert!(!path.exists());
    }
    let result = save(&output, &pair.revision).unwrap();
    assert_eq!(read_files(&dir).unwrap(), current);
    let path = Path::new(result["archive"]["path"].as_str().unwrap());
    let revision = result["archive"]["revision"].as_str().unwrap();
    assert_eq!(fs::read_dir(&output).unwrap().count(), 1);
    assert_eq!(read_files(&path.join("restored/slot2")).unwrap(), snapshot);
    assert_eq!(read_files(&path.join("returned/slot2")).unwrap(), current);
    // Only the private synthetic input trees disappear.
    fs::rename(&dir, tmp.path().join("rotated")).unwrap();
    fs::rename(&root, tmp.path().join("old_backups")).unwrap();
    let text = fs::read_to_string(path.join(MANIFEST)).unwrap();
    assert!(!text.contains("profile") && !text.contains("token") && !text.contains("path"));
    let report = compare(path, revision, None).unwrap();
    assert_eq!(report["maps"], json!(["game1.sav"]));
    assert_eq!(report["can_rehearse"], false);
    assert_eq!(report["profile"], Value::Null);
    assert_eq!(report["origin_known"], true);
    assert_eq!(report["files"].as_array().unwrap().len(), 5);
    assert_eq!(report["files"][2]["state"], "snapshot_only");
    assert_eq!(report["files"][4]["state"], "current_only");
    assert!(compare(path, &"0".repeat(64), None).is_err());
    assert!(compare(path, revision, Some("game2.sav")).is_err());
    for side in SIDES {
        let folder = path.join(side).join(slot);
        let file = folder.join("game1.sav");
        let original = fs::read(&file).unwrap();
        fs::remove_file(&file).unwrap();
        assert!(open(path).is_err());
        let mut wrong = original.clone();
        wrong[0] ^= 1;
        fs::write(&file, wrong).unwrap();
        assert!(open(path).is_err());
        fs::write(&file, &original).unwrap();
        fs::write(folder.join("extra"), b"unexpected").unwrap();
        assert!(open(path).is_err());
        fs::remove_file(folder.join("extra")).unwrap();
        assert!(open(path).is_ok());
    }
    let original: Value = serde_json::from_str(&text).unwrap();
    for (key, value) in [
        ("/slot", json!("../slot1")),
        ("/format", json!("bad")),
        ("/snapshot_id", json!("../id")),
        ("/loaded_in_game", json!(true)),
        ("/rehearsal_only", json!(false)),
        ("/restored/0/name", json!("../game1.sav")),
        ("/returned/1/name", json!("GAME1.SAV")),
        ("/returned/0/size", json!(MAX_FILE + 1)),
        ("/restored/0/sha256", json!("0".repeat(64))),
    ] {
        let mut bad = original.clone();
        *bad.pointer_mut(key).unwrap() = value;
        let mut bad: Record = serde_json::from_value(bad).unwrap();
        bad.sha256 = bad.checksum().unwrap();
        fs::write(path.join(MANIFEST), serde_json::to_vec(&bad).unwrap()).unwrap();
        assert!(open(path).is_err(), "{key}");
    }
    let mut changed = original;
    changed["origin_known"] = json!(false);
    fs::write(path.join(MANIFEST), changed.to_string()).unwrap();
    assert!(open(path).is_err());
    assert!(compare(path, revision, None).is_err());
}

#[test]
fn configured_three_profiles_with_a_legacy_snapshot() {
    let Ok(id) = std::env::var("CTW_CHECK_SNAPSHOT_ID") else {
        return;
    };
    let _isolated = crate::test_saves::isolated();
    let temp = tempfile::tempdir().unwrap();
    let roots = crate::save_roots();
    let root = crate::save_snapshots::root().unwrap();
    let mut totals = [0usize; 4];
    for profile in &roots {
        if !profile.join("slot2").is_dir() {
            continue;
        }
        let profile = profile.to_str().unwrap();
        let read = || read_pair(&root, &roots, "slot2", profile, &id).unwrap();
        let pair = read();
        let result = retain(
            &root,
            &roots,
            "slot2",
            profile,
            &id,
            &pair.revision,
            &temp.path().join("out"),
        )
        .unwrap();
        let meta = &result["archive"];
        let folder = Path::new(meta["path"].as_str().unwrap());
        let rev = meta["revision"].as_str().unwrap();
        let archived = compare(folder, rev, None).unwrap();
        assert_eq!(archived["origin_known"], false);
        assert_eq!(archived["can_rehearse"], false);
        let actual = pair.describe(None).unwrap();
        for key in ["files", "maps", "file", "detail", "same", "origin_known"] {
            assert_eq!(archived[key], actual[key], "{key}");
        }
        assert_eq!(pair.revision, read().revision);
        totals[0] += 1;
        totals[1] += pair.snapshot.len();
        totals[2] += pair.current.len();
        totals[3] += meta["bytes"].as_u64().unwrap() as usize;
    }
    assert!(totals[0] > 0);
    eprintln!("retained snapshots: profiles, restored, returned, bytes {totals:?}");
}
