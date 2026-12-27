//! Exercise interrupted restores exclusively in generated temporary slots.
use super::*;

fn recovery_dir(folder: &Path) -> PathBuf {
    let dirs: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|row| row.unwrap().path())
        .filter(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(".ctw-")
        })
        .collect();
    assert_eq!(dirs.len(), 1);
    dirs.into_iter().next().unwrap()
}

fn check_backup(root: &Path, folder: &Path, kind: &str, error: &str, original: &Files) {
    let profile = folder.parent().unwrap().to_str();
    let catalog = list(root, "slot2", profile).unwrap();
    let mut matches = catalog["snapshots"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["kind"] == kind);
    let id = matches.next().unwrap()["snapshot_id"].as_str().unwrap();
    assert!(matches.next().is_none());
    assert!(error.contains(id), "{error}");
    let (dir, manifest) = resolve(root, id, Some("slot2"), profile).unwrap();
    let (verification, files) = check(&dir, &manifest).unwrap();
    assert_eq!(verification["verified"], true);
    assert_eq!(&files, original);
}

#[test]
fn move_cannot_overwrite_an_existing_destination() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("原文件.sav");
    let target = tmp.path().join("已存在.sav");
    fs::write(&source, b"original").unwrap();
    fs::write(&target, b"external").unwrap();
    assert!(move_new(&source, &target).is_err());
    assert_eq!(fs::read(&source).unwrap(), b"original");
    assert_eq!(fs::read(&target).unwrap(), b"external");
}

#[test]
fn interrupted_at_every_move_preserves_all_worlds_and_auxiliary_files() {
    let (_tmp, _, roots, folder, _) = setup();
    let notes = folder.join("notes.txt");
    fs::write(&notes, b"keep").unwrap();
    fs::write(folder.join("game2.sav.bak"), b"old backup").unwrap();
    let before = read_files(&folder).unwrap();
    let mut after = before.clone();
    after.insert("game1.sav".into(), b"new".to_vec());
    after.remove("game2.sav.bak");
    after.insert("game3.sav".into(), b"additional".to_vec());
    // Park two files and install two files. The unchanged info file is never moved.
    for stop in 1..=4 {
        let mut calls = 0;
        let error = replace(&folder, &before, &after, || {
            calls += 1;
            if calls == stop {
                Err("interrupted".into())
            } else {
                Ok(())
            }
        })
        .unwrap_err();
        assert_eq!(calls, stop);
        assert!(error.contains("已回滚并核对原文件"), "{error}");
        assert_eq!(read_files(&folder).unwrap(), before);
        assert_eq!(fs::read(&notes).unwrap(), b"keep");
        assert_eq!(fs::read(roots[0].join("slot2/game1.sav")).unwrap(), b"old");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), before.len() + 1);
    }
    replace(&folder, &before, &after, || Ok(())).unwrap();
    assert_eq!(read_files(&folder).unwrap(), after);
    replace(&folder, &after, &before, || Ok(())).unwrap();
    assert_eq!(read_files(&folder).unwrap(), before);
}

#[test]
fn restore_keeps_a_later_external_edit_and_recovers_other_files() {
    let (_tmp, root, roots, folder, id) = setup();
    let target = folder.join("game1.sav");
    fs::write(&target, b"recent").unwrap();
    fs::write(folder.join("info"), b"recent info").unwrap();
    let before = read_files(&folder).unwrap();
    let preview = preview(&root, &roots, &id, None, None).unwrap();
    let token = preview["token"].as_str().unwrap();
    let mut injected = false;
    let error = restore(&root, &roots, &id, token, "RESTORE", || {
        if fs::read(&target).is_ok_and(|bytes| bytes == b"old") {
            fs::write(&target, b"external").unwrap();
            injected = true;
        }
        Ok(())
    })
    .unwrap_err();
    assert!(injected);
    assert!(error.contains("未能完整回滚"), "{error}");
    assert_eq!(fs::read(&target).unwrap(), b"external");
    assert_eq!(fs::read(folder.join("info")).unwrap(), b"recent info");
    let stage = recovery_dir(&folder);
    assert!(error.contains(stage.to_str().unwrap()));
    assert_eq!(
        fs::read(stage.join("original/game1.sav")).unwrap(),
        b"recent"
    );
    check_backup(&root, &folder, "pre_restore", &error, &before);
    assert!(restore(&root, &roots, &id, token, "RESTORE", || Ok(())).is_err());
    assert_eq!(fs::read(target).unwrap(), b"external");
}

#[test]
fn edit_keeps_a_recreated_file_and_identifies_the_exact_backup() {
    let (tmp, root, roots, folder, _) = setup();
    let target = folder.join("game1.sav");
    let before = read_files(&folder).unwrap();
    let candidate = Candidate {
        source: target.clone(),
        path: tmp.path().join("candidate"),
        slot: "slot2".into(),
        original: digest(b"old"),
        staged: digest(b"edited"),
        expires: now_ms() + 60000,
    };
    fs::write(&candidate.path, b"edited").unwrap();
    let error = commit_edit(&root, &roots, &candidate, || {
        if !target.exists() {
            fs::write(&target, b"external").unwrap();
        }
        Ok(())
    })
    .unwrap_err();
    assert!(error.contains("已被其他程序创建"), "{error}");
    assert!(error.contains("未能完整回滚"), "{error}");
    assert!(error.contains("编辑前快照"), "{error}");
    assert_eq!(fs::read(&target).unwrap(), b"external");
    assert_eq!(fs::read(folder.join("info")).unwrap(), b"info");
    let stage = recovery_dir(&folder);
    assert!(error.contains(stage.to_str().unwrap()));
    assert_eq!(fs::read(stage.join("original/game1.sav")).unwrap(), b"old");
    check_backup(&root, &folder, "pre_edit", &error, &before);
}
