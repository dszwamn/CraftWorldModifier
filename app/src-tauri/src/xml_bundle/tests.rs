use super::*;
use tempfile::{tempdir, TempDir};

// A version 1 input from the standalone shop editor, generated without the
// bundle serializer so schema or field-order changes are caught on import.
fn sample() -> (TempDir, PathBuf, String) {
    let temp = tempdir().unwrap();
    let root = temp.path().join("source");
    let original = "<root><resource name='ore' shop_cost='3' shop_count='4'/></root>";
    let file = "data/craft_resources.xml";
    write(&root.join(file), original.as_bytes()).unwrap();
    let old = digest(original.as_bytes());
    let new = digest(original.replace("cost='3'", "cost='0'").as_bytes());
    let change = format!(
        r#"{{"file":"{file}","index":0,"id":"ore","file_revision":"{old}","before":{{"price":3,"pack":4}},"after":{{"price":0,"pack":4}}}}"#
    );
    let entry =
        format!(r#"{{"file":"{file}","original":"{old}","copy":"{new}","total":1,"edited":1}}"#);
    let project = format!(
        r#"{{"format":"ctw-shop-copy/1","changes":[{change}],"files":[{entry}],"fields":1}}"#
    );
    let revision = digest(project.as_bytes());
    let doc = format!(r#"{{"project":{project},"revision":"{revision}"}}"#);
    (temp, root, doc)
}

/// The source is dropped before the WebView opens this folder.
pub(crate) fn retained_shop(profile: &Path) -> Vec<u8> {
    let (_temp, root, doc) = sample();
    Bundle::build(&root, vec![doc])
        .unwrap()
        .publish(&root, &profile.join(FOLDER), std::slice::from_ref(&root))
        .unwrap();
    fs::read(root.join("data/craft_resources.xml")).unwrap()
}

#[test]
fn individual_plans_reimport_exactly_and_older_archives_still_open() {
    let (temp, root, doc) = sample();
    let project = Bundle::build(&root, vec![doc]).unwrap();
    let result = project
        .publish(
            &root,
            &temp.path().join(FOLDER),
            std::slice::from_ref(&root),
        )
        .unwrap();
    assert_eq!(result["plans"], json!(["plans/shop-project.json"]));
    let folder = Path::new(result["folder"].as_str().unwrap());
    let plan = folder.join("plans/shop-project.json");
    let raw = fs::read_to_string(&plan).unwrap();
    let rebuilt = Bundle::build(&root, vec![raw.clone()]).unwrap();
    assert!(rebuilt.manifest == project.manifest);
    fs::write(&plan, raw.replace("\"price\":0", "\"price\":1")).unwrap();
    assert!(Bundle::open(folder, None).is_err());
    fs::write(&plan, &raw).unwrap();
    let mut wrong = serde_json::to_value(&project.manifest).unwrap();
    wrong["plans"] = json!(["../unexpected.json"]);
    fs::write(folder.join(MANIFEST), wrong.to_string()).unwrap();
    assert!(Bundle::open(folder, None)
        .err()
        .unwrap()
        .contains("单类清单"));
    fs::write(
        folder.join(MANIFEST),
        serde_json::to_vec(&project.manifest).unwrap(),
    )
    .unwrap();
    fs::remove_file(&plan).unwrap();
    assert!(Bundle::open(folder, None).is_err());
    fs::remove_dir(folder.join("plans")).unwrap();
    let mut legacy = project.manifest;
    legacy.plans.clear();
    fs::write(folder.join(MANIFEST), serde_json::to_vec(&legacy).unwrap()).unwrap();
    let reopened = Bundle::open(folder, Some(&legacy.revision)).unwrap();
    assert!(reopened.manifest == legacy);
    let restored = reopened
        .recover(folder, &temp.path().join("restored"), &[])
        .unwrap();
    assert_eq!(restored["plans"], json!([]));
}

#[test]
fn duplicate_unknown_stale_and_oversized_inputs_do_not_become_projects() {
    let (_temp, root, doc) = sample();
    for input in [
        vec![],
        vec![doc.clone(), doc.clone()],
        vec![doc.replace("ctw-shop-copy/1", "ctw-shop-copy/2")],
        vec![doc.replace("data/craft_resources.xml", "../craft_resources.xml")],
        vec![doc.replace("\"price\":0", "\"price\":9")],
        vec!["x".repeat(DOC_LIMIT + 1)],
    ] {
        assert!(Bundle::build(&root, input).is_err());
    }
    let b = Bundle::build(&root, vec![doc.clone()]).unwrap();
    assert!(b.expect_revision(&"a".repeat(64)).is_err());
    let dest = root.join("xml_projects");
    assert!(b.publish(&root, &dest, &[root.clone()]).is_err());
    assert!(!dest.exists());
    fs::write(root.join("data/craft_resources.xml"), b"<root/>").unwrap();
    assert!(Bundle::build(&root, vec![doc]).is_err());
    assert!(b.recheck(&root).is_err());
}

#[test]
fn retained_files_outlive_the_install_but_do_not_enable_stale_exports() {
    let (temp, root, doc) = sample();
    let name = "data/craft_resources.xml";
    let source = fs::read(root.join(name)).unwrap();
    let project = Bundle::build(&root, vec![doc.clone()]).unwrap();
    let excluded = std::slice::from_ref(&root);
    let saved = project
        .publish(&root, &temp.path().join(FOLDER), excluded)
        .unwrap();
    let folder = Path::new(saved["folder"].as_str().unwrap());
    assert_eq!(project.comparison(Some(&root)), "matching");
    fs::write(root.join(name), b"<new/>").unwrap();
    assert!(Bundle::build(&root, vec![doc]).is_err());
    let loaded = Bundle::open(folder, Some(&project.manifest.revision)).unwrap();
    assert_eq!(loaded.comparison(Some(&root)), "different");
    assert!(loaded
        .publish(&root, &temp.path().join(FOLDER), excluded)
        .is_err());
    assert_eq!(fs::read(root.join(name)).unwrap(), b"<new/>");
    fs::rename(&root, temp.path().join("moved")).unwrap();
    let loaded = Bundle::open(folder, None).unwrap();
    assert_eq!(loaded.comparison(None), "unavailable");
    assert_eq!(loaded.comparison(Some(&root)), "unavailable");
    let result = loaded
        .recover(folder, &temp.path().join("recovery"), excluded)
        .unwrap();
    let restored = Path::new(result["recovery_path"].as_str().unwrap());
    assert_eq!(fs::read(restored.join(name)).unwrap(), source);
    assert!(!root.exists());
    for invalid in [
        "../data/a.xml",
        "data/../../other.xml",
        "data//a.xml",
        "data/c:/file.xml",
        "data/./a.xml",
        "mods/test\\..\\extra/data/a.xml",
        "data/craft_resources.xml:old.xml",
    ] {
        let mut bad = serde_json::to_value(&loaded.manifest).unwrap();
        bad["documents"][0]["project"]["files"][0]["file"] = json!(invalid);
        fs::write(folder.join(MANIFEST), bad.to_string()).unwrap();
        assert!(Bundle::open(folder, None)
            .err()
            .unwrap()
            .contains("路径无效"));
    }
}

#[test]
fn reopen_and_recover_only_matching_xml_and_exact_originals() {
    let (temp, root, doc) = sample();
    let file = "data/craft_resources.xml";
    let before = fs::read(root.join(file)).unwrap();
    let b = Bundle::build(&root, vec![doc]).unwrap();
    let excluded = std::slice::from_ref(&root);
    let result = b
        .publish(&root, &temp.path().join(FOLDER), excluded)
        .unwrap();
    let folder = Path::new(result["folder"].as_str().unwrap());
    assert!(Bundle::open(folder, Some("wrong")).is_err());
    let current = Bundle::open(folder, None).unwrap();
    let dest = temp.path().join("recovered");
    let restored = current.recover(folder, &dest, excluded).unwrap();
    let path = Path::new(restored["recovery_path"].as_str().unwrap());
    assert_eq!(fs::read(path.join(file)).unwrap(), before);
    assert_ne!(
        fs::read(folder.join("modified").join(file)).unwrap(),
        before
    );
    for key in [
        "original/data/craft_resources.xml",
        "modified/data/craft_resources.xml",
        "plans/shop-project.json",
        MANIFEST,
    ] {
        let path = folder.join(key);
        let data = fs::read(&path).unwrap();
        let mut invalid = data.clone();
        invalid[0] ^= 1;
        fs::write(&path, invalid).unwrap();
        assert!(Bundle::open(folder, None).is_err());
        assert!(current.recover(folder, &dest, excluded).is_err());
        fs::write(&path, data).unwrap();
    }
    fs::write(folder.join("extra.xml"), b"").unwrap();
    assert!(Bundle::open(folder, None).is_err());
    assert_eq!(fs::read_dir(&dest).unwrap().count(), 1);
    assert_eq!(fs::read(root.join(file)).unwrap(), before);
}

#[test]
fn event_projects_bind_occurrence_conditions_and_exact_source() {
    let (temp, root, shop) = sample();
    let file = "data/pandora_events.xml";
    let source = crate::embedded_catalogs()["pandora_events"]
        .as_str()
        .unwrap();
    write(&root.join(file), source.as_bytes()).unwrap();
    let keys = [
        "miner_luck".to_string(),
        "miner_luck#2".into(),
        "airborne_assault".into(),
    ];
    let review = crate::pandora_queue::rehearsal::review(Some(&root), None, &keys).unwrap();
    let steps = &review["steps"];
    let first = &steps[0]["document"];
    let second = &steps[1]["document"];
    let air = &steps[2]["document"];
    assert_ne!(first["revision"], second["revision"]);
    assert!(air["project"]["changes"][0]["before"]
        .as_str()
        .unwrap()
        .contains("dlc_temples"));
    let mut wrong_id = second.clone();
    wrong_id["project"]["changes"][0]["id"] = first["project"]["changes"][0]["id"].clone();
    let mut tampered = second.clone();
    tampered["project"]["changes"][0]["after"] = json!("unchanged");
    let mut extra = second.clone();
    extra["xml"] = json!("<root/>");
    let mut mixed = second.clone();
    mixed["project"]["files"][0]["copy"] = first["project"]["files"][0]["copy"].clone();
    for doc in [wrong_id, tampered, extra, mixed] {
        assert!(Bundle::build(&root, vec![doc.to_string()]).is_err());
    }
    assert!(Bundle::build(&root, vec![second.to_string(), first.to_string()]).is_err());
    let project = Bundle::build(&root, vec![second.to_string(), shop]).unwrap();
    assert_eq!(project.manifest.documents[1], *second);
    let excluded = std::slice::from_ref(&root);
    let saved = project
        .publish(&root, &temp.path().join(FOLDER), excluded)
        .unwrap();
    let folder = Path::new(saved["folder"].as_str().unwrap());
    let expected = crate::pandora_file::rewrite(source, &keys[1]).unwrap().0;
    assert_eq!(
        fs::read_to_string(folder.join("modified").join(file)).unwrap(),
        expected
    );
    let reopened = Bundle::open(folder, None).unwrap();
    let result = reopened
        .recover(folder, &temp.path().join("restore"), excluded)
        .unwrap();
    let restored = Path::new(result["recovery_path"].as_str().unwrap());
    assert_eq!(fs::read(restored.join(file)).unwrap(), source.as_bytes());
    assert_eq!(fs::read(root.join(file)).unwrap(), source.as_bytes());
    let different_lines = if source.contains("\r\n") {
        source.replace("\r\n", "\n")
    } else {
        source.replace('\n', "\r\n")
    };
    fs::write(root.join(file), different_lines).unwrap();
    assert!(Bundle::build(&root, vec![second.to_string()]).is_err());
    fs::write(root.join(file), b"<root/>").unwrap();
    assert!(Bundle::build(&root, vec![air.to_string()]).is_err());
}
