use super::*;
use std::fs;

#[test]
fn configured_real_object_copies_rebuild_the_plan_and_reject_changes() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _isolated = crate::test_saves::isolated();
    let dir = tempfile::tempdir().unwrap();
    let roots = crate::save_roots();
    let mut totals = [0usize; 10];
    let mut formats = std::collections::BTreeSet::new();
    let mut stale = false;
    let mut blocked = false;
    for path in crate::save_map::paths(&roots) {
        let raw = crate::save_map::stable_file(&path).unwrap();
        let (_, obs) = save_objects::decode(&raw).unwrap();
        let parent = path.parent().unwrap();
        let source = Selected {
            profile: parent.parent().unwrap().to_str().unwrap().into(),
            slot: parent.file_name().unwrap().to_str().unwrap().into(),
            file: path.file_name().unwrap().to_str().unwrap().into(),
            size: raw.len() as u64,
            modified_ms: crate::file_modified_ms(&fs::metadata(&path).unwrap()),
            sha256: digest(&raw),
        };
        let ids = obs
            .objects
            .iter()
            .filter(|o| o.anchor().is_some())
            .take(512)
            .map(|o| o.serial)
            .collect::<Vec<_>>();
        let veto = save_objects::removal_protection(&raw, &ids).unwrap();
        let mut selected = ids
            .iter()
            .copied()
            .filter(|s| !veto.contains_key(s))
            .take(4)
            .collect::<Vec<_>>();
        assert!(!selected.is_empty());
        selected.reverse();
        if !blocked && !veto.is_empty() {
            let id = *veto.keys().next().unwrap();
            let denied = preview(&raw, &source, &[id, selected[0]]);
            assert_eq!(denied["ready"], false);
            assert!(denied["blocked"][id.to_string()].is_string());
            assert!(denied.get("revision").is_none());
            blocked = true;
        }
        let summary = preview(&raw, &source, &selected);
        assert_eq!(summary["ready"], true, "{summary}");
        let revision = summary["revision"].as_str().unwrap();
        let candidate = Candidate::checked(&roots, &source, &selected, revision).unwrap();
        let output = dir.path().join("objects");
        let done = candidate.export(&roots, &source, &output, true).unwrap();
        assert_eq!(done["executed"], false);
        assert_eq!(done["ownership_confirmed"], false);
        assert_eq!(done["can_delete"], false);
        assert_eq!(done["whole_copy"], summary);
        let file = Path::new(done["save_path"].as_str().unwrap());
        let folder = file.parent().unwrap();
        let manifest = folder.join(MANIFEST);
        assert!(candidate.verify(folder).unwrap());
        let original = folder.join(BASE).join(&source.file);
        assert_eq!(done["original_path"], json!(original));
        assert!(fs::read(&original).unwrap() == raw);
        assert!(crate::save_project::archive::rebuilt_copy(folder).unwrap() == candidate.bytes);
        let recovered =
            super::super::restore(&roots, &source, &fs::read_to_string(&manifest).unwrap())
                .unwrap();
        assert_eq!(recovered["serials"], summary["serials"]);
        assert_eq!(digest(&fs::read(file).unwrap()), summary["copy_sha256"]);
        assert_eq!(source.read(&roots).unwrap(), raw);
        if !stale {
            assert!(Candidate::checked(&roots, &source, &selected, "stale").is_err());
            if selected.len() > 1 {
                assert!(Candidate::checked(&roots, &source, &selected[1..], revision).is_err());
            }
            assert!(candidate
                .export(&roots, &source, &parent.join("must-not-create"), true)
                .is_err());
            assert!(!parent.join("must-not-create").exists());
            fs::write(&original, &candidate.bytes).unwrap();
            assert!(candidate.verify(folder).is_err());
            fs::write(&original, &raw).unwrap();
            let mut damaged = candidate.bytes.clone();
            damaged[50] ^= 1;
            fs::write(file, &damaged).unwrap();
            assert!(candidate.verify(folder).is_err());
            fs::write(file, &candidate.bytes).unwrap();
            fs::write(&manifest, b"{}").unwrap();
            assert!(candidate.verify(folder).is_err());
            fs::write(&manifest, &candidate.manifest).unwrap();
            candidate.verify(folder).unwrap();
            fs::write(folder.join("extra"), b"extra").unwrap();
            assert!(candidate.verify(folder).is_err());
            let mut changed = source.clone();
            changed.sha256 = "0".repeat(64);
            assert!(candidate.export(&roots, &changed, &output, false).is_err());
            assert_eq!(fs::read_dir(&output).unwrap().count(), 1);
            let plain = candidate.export(&roots, &source, &output, false).unwrap();
            let path = Path::new(plain["save_path"].as_str().unwrap())
                .parent()
                .unwrap();
            assert!(!path.join(BASE).exists());
            assert!(!candidate.verify(path).unwrap());
            stale = true;
        }
        formats.insert((crate::read_u32_at(&raw, 0).unwrap(), source.file.clone()));
        let proof = &summary["proof"];
        totals[0] += 1;
        for (total, item) in totals[1..].iter_mut().zip([
            &proof["removed"],
            &proof["retained"],
            &proof["tiles"],
            &proof["quests"],
            &proof["creatures"],
            &proof["residents"],
            &proof["relocated_links"],
            &summary["inventory"],
            &summary["technology"],
        ]) {
            *total += item.as_u64().unwrap() as usize;
        }
    }
    eprintln!("object exports/removed/kept/tiles/quests/creatures/residents/links/items/tech {totals:?}, formats {formats:?}, protected sample {blocked}");
    assert!(totals[0] > 0 && stale);
}
