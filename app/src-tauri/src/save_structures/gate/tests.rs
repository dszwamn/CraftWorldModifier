use super::*;

#[test]
fn installed_gate_copies_keep_source_stock_and_archive() {
    let Some(root) = std::env::var_os("CTW_EQUIPMENT_ROOT").map(PathBuf::from) else {
        return;
    };
    let Ok(files) = std::env::var("CTW_QUEST_SAVE_FILES") else {
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let saves = tmp.path().join("saves");
    let roots = vec![saves.clone()];
    let folder = saves.join("slot1");
    let out = tmp.path().join("gates");
    fs::create_dir_all(&folder).unwrap();
    let mut n = [0; 4];
    for name in files.split('|').filter(|s| s.ends_with(".sav")) {
        let raw = fs::read(name).unwrap();
        let file = if name.contains("game2.") {
            "game2.sav"
        } else {
            "game1.sav"
        };
        let path = folder.join(file);
        fs::write(&path, &raw).unwrap();
        fs::copy(format!("{name}.bak"), folder.join(format!("{file}.bak"))).unwrap();
        let source = Selected {
            profile: saves.to_str().unwrap().to_owned(),
            slot: "slot1".into(),
            file: file.into(),
            size: raw.len() as u64,
            modified_ms: crate::file_modified_ms(&fs::metadata(&path).unwrap()),
            sha256: digest(&raw),
        };
        for gate in gates::inspect(&raw).unwrap() {
            n[0] += 1;
            let review = build(&roots, Some(&root), &source, gate.serial).unwrap();
            assert_eq!(
                review.result["catalog"], true,
                "{}",
                review.result["reason"]
            );
            assert_eq!(review.result["backup"]["ok"], true);
            assert_eq!(review.result["game_active"], Value::Null);
            n[1] += review.result["inventory"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|v| v.is_number())
                .count();
            if !gate.can_project {
                assert!(review.bytes.is_none());
                assert!(review.result["revision"].is_null());
                n[2] += 1;
                continue;
            }
            let revision = review.result["revision"].as_str().unwrap();
            assert!(export(&roots, &root, &out, &source, gate.serial, "wrong", true).is_err());
            let other = build(&roots, None, &source, gate.serial).unwrap();
            assert!(other.bytes.is_none());
            let res = export(&roots, &root, &out, &source, gate.serial, revision, true).unwrap();
            let read = |key: &str| fs::read(res[key].as_str().unwrap()).unwrap();
            let copy = read("save_path");
            assert_eq!(read("original_path"), raw);
            assert_eq!(copy, review.bytes.unwrap());
            assert_eq!(digest(&copy), res["copy_sha256"]);
            assert_eq!(
                serde_json::from_slice::<Value>(&read("project_path")).unwrap(),
                review.doc
            );
            assert_eq!(gates::inspect(&copy).unwrap()[0].grouped, Some(true));
            assert_eq!(fs::read(&path).unwrap(), raw);
            let folder = PathBuf::from(res["project_path"].as_str().unwrap())
                .parent()
                .unwrap()
                .to_owned();
            let opened = crate::save_project::archive::remember_for_test(&folder).unwrap();
            assert_eq!(opened["manifest"], "gate-project.json");
            assert_eq!(opened["project"]["format"], "ctw-save-project/1");
            assert_eq!(
                opened["project"]["plan"]["gate"]["format"],
                "ctw-gate-copy/1"
            );
            let reopened = crate::save_project::archive::review_retained_gate(
                opened["revision"].as_str().unwrap().to_owned(),
            )
            .unwrap();
            assert_eq!(reopened["before"]["serial"], gate.serial);
            assert_eq!(reopened["after"]["serial"], gate.serial);
            assert!(reopened["before"]["parts"]
                .as_array()
                .unwrap()
                .iter()
                .all(|part| part["present"] == false));
            assert!(reopened["after"]["parts"]
                .as_array()
                .unwrap()
                .iter()
                .all(|part| part["present"] == true));
            let replay = crate::save_project::archive::rehearse_retained_project(
                opened["revision"].as_str().unwrap().to_owned(),
            )
            .unwrap();
            assert_eq!(replay["applied"]["sha256"], digest(&copy));
            assert_eq!(replay["returned"]["sha256"], digest(&raw));
            n[3] += 1;
        }
    }
    eprintln!("primary gates/stock matched/protected/exported {n:?}");
}
