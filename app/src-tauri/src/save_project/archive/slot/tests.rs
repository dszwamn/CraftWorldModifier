use super::*;
use crate::{
    inventory_copy::{self, Source as ProjectSource},
    save_map::paths,
    save_project::archive::{
        rehearse_retained_project, remember, review_retained_changes, tests::PICKER,
    },
    save_snapshots::fixture_files,
    save_structures::generation::added::tests::{example, export_retained, selected},
};

#[test]
fn slot_inventory_requires_complete_unambiguous_files_and_limits() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("slot1");
    fs::create_dir(&path).unwrap();
    let name = "game1.sav";
    fs::write(path.join(name), b"original").unwrap();
    let load = || read_slot(&path, name, b"original", 8);
    assert!(load().is_err());
    fs::write(path.join("info"), b"test").unwrap();
    let mut files = load().unwrap();
    files.insert(name.to_ascii_uppercase(), b"original".to_vec());
    assert!(complete(&files, name).is_err());
    assert!(read_slot(&path, name, b"incorrect", 8).is_err());
    assert!(read_slot(&path, name, b"original", MAX_PAIR).is_err());
    for extra in ["other.dat", "game2.sav", "game1.sav.bak.bak"] {
        fs::write(path.join(extra), b".").unwrap();
        assert!(load().is_err());
        fs::remove_file(path.join(extra)).unwrap();
    }
    fs::create_dir(path.join("extra")).unwrap();
    assert!(load().is_err());
}

fn inventory(path: &Path, roots: &[PathBuf], out: &Path) -> PathBuf {
    let world = selected(path);
    let source = ProjectSource::selected(&world);
    let raw = source.read(roots).unwrap();
    let row = crate::save_table(&raw, false).unwrap().remove(0);
    let changes = vec![inventory_copy::Change {
        id: row.id,
        before: row.value,
        after: if row.value == 0 { 10 } else { 0 },
    }];
    let info = inventory_copy::preview_inventory_copy(source.clone(), changes.clone(), None);
    let saved = inventory_copy::publish(
        roots,
        out,
        &source,
        &changes,
        info["revision"].as_str().unwrap(),
        None,
        true,
    )
    .unwrap();
    PathBuf::from(saved["project_path"].as_str().unwrap())
        .parent()
        .unwrap()
        .to_owned()
}

#[test]
fn configured_same_slot_in_different_profiles_needs_its_own_preview() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _scope = crate::test_saves::isolated();
    let roots = crate::test_saves::current().unwrap();
    let path = paths(&roots).into_iter().next().unwrap();
    let world = selected(&path);
    let temp = tempfile::tempdir().unwrap();
    let project = inventory(&path, &roots, &temp.path().join("plans"));
    let _lock = PICKER.lock().unwrap();
    let info = remember(&project).unwrap();
    let rev = info["revision"].as_str().unwrap();
    let archive = current(rev).unwrap();
    let before = fixture_files(path.parent().unwrap()).unwrap();
    let peers = ["first", "second", "incomplete"].map(|name| {
        let root = temp.path().join(name);
        let dir = root.join(&world.slot);
        fs::create_dir_all(&dir).unwrap();
        for (key, bytes) in &before {
            if name != "incomplete" || key != "info" {
                fs::write(dir.join(key), bytes).unwrap();
            }
        }
        root
    });
    let report = matching(&archive, &peers).unwrap();
    assert_eq!(report["skipped"], 1);
    let choices = report["choices"].as_array().unwrap();
    assert_eq!(choices.len(), 2);
    assert_eq!(choices[0]["whole_slot"], choices[1]["whole_slot"]);
    assert_ne!(choices[0]["stamp"], choices[1]["stamp"]);
    for (i, choice) in choices.iter().enumerate() {
        let profile = choice["profile"].as_str().unwrap();
        let apply = |n: usize| {
            run(
                &archive,
                &peers,
                profile,
                &world.slot,
                choices[n]["stamp"].as_str().unwrap(),
                None,
            )
        };
        assert!(apply(1 - i).is_err());
        assert_eq!(apply(i).unwrap()["whole_slot"], choice["whole_slot"]);
        assert!(fixture_files(&Path::new(profile).join(&world.slot)).unwrap() == before);
    }
    eprintln!("identical whole slots: two profiles verified, mismatched previews rejected, incomplete profile skipped");
}

#[cfg(windows)]
pub(crate) fn desktop_archive(profile: &Path, source: &Path) -> Value {
    // Keep the native export outside the picker. Remove the entire disposable
    // source slot and drop the native export before starting the WebView.
    assert!(source.starts_with(profile));
    let roots = crate::save_roots();
    let world = selected(source);
    let temp = tempfile::tempdir().unwrap();
    let project = inventory(source, &roots, &temp.path().join("plans"));
    let info = remember(&project).unwrap();
    let rev = info["revision"].as_str().unwrap();
    let archive = current(rev).unwrap();
    let source_root = Path::new(&world.profile);
    let pick = Source::load(source_root, &world.slot, &archive).unwrap();
    let out = profile.join("save_projects");
    let receipt = run(
        &archive,
        &roots,
        &world.profile,
        &world.slot,
        &pick.stamp,
        Some(&out),
    )
    .unwrap();
    let folder = PathBuf::from(receipt["path"].as_str().unwrap());
    assert!(folder.starts_with(&out));
    fs::rename(source.parent().unwrap(), profile.join("rotated-source")).unwrap();
    temp.close().unwrap();
    assert!(!source.exists() && !project.exists());
    assert!(Archive::read(&folder).unwrap().review.bytes == archive.review.bytes);
    json!({"file":world.file, "slot":world.slot, "source":world.sha256,
        "copy":receipt["applied"]["sha256"], "files":pick.files.keys().collect::<Vec<_>>()})
}

fn exercise(path: &Path, roots: &[PathBuf], project: &Path, out: &Path, attack: bool) -> usize {
    let world = selected(path);
    let slot = path.parent().unwrap();
    let before = fixture_files(slot).unwrap();
    let _lock = PICKER.lock().unwrap();
    let info = remember(project).unwrap();
    let rev = info["revision"].as_str().unwrap();
    let archive = current(rev).unwrap();
    let matches = matching(&archive, roots).unwrap();
    let choice = matches["choices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["profile"] == world.profile && v["whole_slot"]["slot"] == world.slot)
        .unwrap();
    let stamp = choice["stamp"].as_str().unwrap();
    let apply =
        |dest: Option<&Path>| run(&archive, roots, &world.profile, &world.slot, stamp, dest);
    if attack {
        for (profile, slot, stamp) in [
            ("other", world.slot.as_str(), stamp),
            (world.profile.as_str(), "../slot1", stamp),
            (world.profile.as_str(), world.slot.as_str(), &"0".repeat(64)),
        ] {
            assert!(run(&archive, roots, profile, slot, stamp, Some(out)).is_err());
        }
        // Change just a companion file in the temporary source. An exact
        // world digest must not allow reuse of the stale full-slot preview.
        let other = before.keys().find(|n| *n != &world.file).unwrap();
        let mut changed = before[other].clone();
        changed.push(1);
        fs::write(slot.join(other), changed).unwrap();
        assert!(apply(Some(out)).is_err());
        fs::write(slot.join(other), &before[other]).unwrap();
        assert!(!out.exists());
        assert!(apply(Some(&slot.join("bad"))).is_err());
        assert!(!slot.join("bad").exists());
        let private = apply(None).unwrap();
        assert!(private.get("path").is_none() && !out.exists());
        assert_eq!(private["whole_slot"], choice["whole_slot"]);
    }
    let answer = apply(Some(out)).unwrap();
    let folder = PathBuf::from(answer["path"].as_str().unwrap());
    assert_eq!(answer["whole_slot"], choice["whole_slot"]);
    assert_eq!(answer["unchanged"], before.len() - 1);
    assert_eq!(answer["loaded_in_game"], false);
    let applied = folder.join(APPLIED).join(&world.slot);
    let original = folder.join(BASE).join(&world.slot);
    let mut expected = before.clone();
    expected.insert(world.file.clone(), archive.review.bytes.clone());
    assert!(fixture_files(&original).unwrap() == before);
    assert!(fixture_files(&applied).unwrap() == expected);
    assert!(fixture_files(slot).unwrap() == before);
    let text = fs::read_to_string(folder.join(MANIFEST)).unwrap();
    assert!(!text.contains("profile") && !text.contains("token") && !text.contains("path"));
    // Both the native source and its profile are disposable test inputs.
    let rotated = slot.with_extension("old");
    let prior = project.with_extension("old");
    fs::rename(slot, &rotated).unwrap();
    fs::rename(project, &prior).unwrap();
    let opened = remember(&folder).unwrap();
    let rev2 = opened["revision"].as_str().unwrap();
    assert_ne!(rev2, rev);
    assert_eq!(opened["whole_slot"], answer["whole_slot"]);
    assert_eq!(opened["project"], info["project"]);
    assert_eq!(opened["manifest"], info["manifest"]);
    assert!(preview_project_slots(rev2.into()).is_err());
    let report = json!(review_retained_changes(rev2.into()).unwrap());
    assert_eq!(report["sha256"], info["project"]["copy_sha256"]);
    assert_eq!(report["original_sha256"], world.sha256);
    let replay = rehearse_retained_project(rev2.into()).unwrap();
    assert_eq!(replay["whole_slot"], answer["whole_slot"]);
    assert_eq!(replay["applied"], answer["applied"]);
    assert_eq!(replay["returned"], answer["returned"]);
    assert!(replay.get("path").is_none());
    let checked = Archive::read(&folder).unwrap();
    assert!(checked.review.bytes == archive.review.bytes);
    if attack {
        for side in [&applied, &original] {
            for name in before.keys() {
                let p = side.join(name);
                let saved = fs::read(&p).unwrap();
                fs::write(&p, b"modified").unwrap();
                assert!(checked.recheck().is_err());
                assert!(rehearse_retained_project(rev2.into()).is_err());
                fs::write(&p, &saved).unwrap();
            }
            fs::write(side.join("game8.sav"), b"unexpected").unwrap();
            assert!(checked.recheck().is_err());
            fs::remove_file(side.join("game8.sav")).unwrap();
        }
        let file = folder.join(MANIFEST);
        for (key, value) in [
            ("slot", json!("../slot1")),
            ("loaded_in_game", json!(true)),
            ("format", json!("other")),
            ("rehearsal_only", json!(false)),
        ] {
            let mut bad: Value = serde_json::from_str(&text).unwrap();
            bad[key] = value;
            let mut rec: Record = serde_json::from_value(bad).unwrap();
            rec.sha256 = rec.checksum().unwrap();
            fs::write(&file, serde_json::to_vec(&rec).unwrap()).unwrap();
            assert!(Archive::read(&folder).is_err());
        }
        fs::write(&file, &text).unwrap();
        let native = folder
            .join(PLAN)
            .join(checked.whole.as_ref().unwrap().document.name.clone());
        let saved = fs::read(&native).unwrap();
        fs::write(&native, b"{}").unwrap();
        assert!(checked.recheck().is_err());
        fs::write(&native, saved).unwrap();
        checked.recheck().unwrap();
    }
    if info["project"].get("added_room").is_some() {
        assert_eq!(report["boundary"]["can_delete"], false);
        let older = folder.join(PLAN).join(added::EARLIER).join(&world.file);
        fs::write(older, b"bad").unwrap();
        assert!(Archive::read(&folder).is_err());
    }
    fs::rename(&rotated, slot).unwrap();
    fs::rename(&prior, project).unwrap();
    assert!(fixture_files(slot).unwrap() == before);
    before.len()
}

#[test]
fn configured_slot_replays_keep_other_world_and_backups_after_rotation() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _scope = crate::test_saves::isolated();
    let roots = crate::test_saves::current().unwrap();
    let out = tempfile::tempdir().unwrap();
    let mut totals = [0usize; 4];
    let mut checked = BTreeSet::new();
    let mut primary = false;
    for path in paths(&roots) {
        let world = selected(&path);
        let cross = path.parent().unwrap().join("game2.sav").exists();
        if !checked.insert((world.file.clone(), cross)) {
            continue;
        }
        let project = inventory(&path, &roots, &out.path().join("plans"));
        let folder = out.path().join(format!("case-{}", totals[0]));
        let n = exercise(&path, &roots, &project, &folder, true);
        totals[0] += 1;
        totals[1] += n;
        totals[2] += n - 1;
        totals[3] += usize::from(cross);
        primary |= world.file == "game1.sav";
    }
    assert!(primary);
    eprintln!("slot sets / files per direction / untouched / with second world {totals:?}");
}

#[test]
fn configured_two_source_room_replays_whole_slot_without_changing_the_source() {
    if std::env::var_os("CTW_STEAM_READ_BASELINE").is_none() {
        return;
    }
    let _scope = crate::test_saves::isolated();
    let roots = crate::test_saves::current().unwrap();
    let out = tempfile::tempdir().unwrap();
    let levels = crate::local_data::file_root().unwrap().join("Levels");
    for path in paths(&roots) {
        let world = selected(&path);
        let raw = fs::read(&path).unwrap();
        if let Some(pair) = example(&world, &raw, &levels) {
            let project = export_retained(&roots, &levels, &pair, out.path());
            let n = exercise(&path, &roots, &project, &out.path().join("slots"), false);
            eprintln!("two-source room archive verified in both directions using {n} files");
            return;
        }
    }
    panic!("需要可核对的独立结构来源");
}
