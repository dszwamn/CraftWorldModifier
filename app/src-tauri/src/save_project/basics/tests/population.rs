use super::*;

#[test]
fn saved_population_only_changes_a_typed_integer_and_retains_residents() {
    let Ok(files) = std::env::var("CTW_QUEST_SAVE_FILES") else {
        return;
    };
    let mut totals = [0usize; 6];
    let mut exported = false;
    use Field::*;
    for path in files.split('|').filter(|s| !s.is_empty()) {
        let raw = fs::read(path).unwrap();
        let f = Frame::read(&raw).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("saves");
        let file = if crate::save_tables::secondary(&raw) {
            "game2.sav"
        } else {
            "game1.sav"
        };
        let dest = root.join("slot1").join(file);
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::write(&dest, &raw).unwrap();
        let src: Source = serde_json::from_value(
            json!({"profile":root,"slot":"slot1","file":file,"sha256":digest(&raw)}),
        )
        .unwrap();
        let roots = [root];
        let info = f.info(&src, &[], None, true).unwrap();
        let attempt = |n| {
            f.info(
                &src,
                &[],
                Some(act(AdditionalDwarfs, 0, "population", Some(n))),
                true,
            )
        };
        totals[0] += 1;
        if info["additional_dwarfs"].is_null() {
            assert!(attempt(20.).is_err());
            assert!(f
                .info(
                    &src,
                    &[],
                    Some(act(AdditionalDwarfs, 0, "set", Some(2.))),
                    true
                )
                .is_err());
            assert!(info["population_error"].is_string());
            totals[1] += 1;
            continue;
        }
        if info["thresholds"].is_null() {
            assert!(attempt(20.).is_err());
            totals[2] += 1;
            continue;
        }
        let level = info["level"].as_f64().unwrap();
        let extra = info["additional_dwarfs"].as_f64().unwrap();
        let n = if extra == 3. { 2. } else { 3. };
        eprintln!(
            "{} level {level} extra {extra} roster {} -> extra {n}",
            Path::new(path).file_name().unwrap().to_string_lossy(),
            info["people"].as_array().unwrap().len()
        );
        for bad in [0., level - 1., 10000., level + 0.5] {
            assert!(attempt(bad).is_err());
        }
        let edits: Vec<Edit> =
            serde_json::from_value(attempt(level + n).unwrap()["changes"].clone()).unwrap();
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].before, extra);
        assert_eq!(edits[0].after, n);
        assert_eq!(edits[0].field, AdditionalDwarfs);
        assert_eq!(attempt(level + extra).unwrap()["changes"], json!([]));
        assert_eq!(
            f.info(
                &src,
                &edits,
                Some(act(AdditionalDwarfs, 0, "reset", None)),
                true
            )
            .unwrap()["changes"],
            json!([])
        );
        let mut bad = edits.clone();
        for v in [-1., 0.5, 10000. - level] {
            bad[0].after = v;
            assert!(f.validate(&bad).is_err());
        }
        bad[0].after = n;
        bad[0].serial = 1;
        assert!(f.validate(&bad).is_err());
        let plan = Plan {
            basics: edits.clone(),
            ..Plan::default()
        };
        let reviewed = Review::run(&roots, &src, plan.clone()).unwrap();
        assert_eq!(
            Frame::read(&reviewed.bytes)
                .unwrap()
                .value((AdditionalDwarfs, 0)),
            Ok(n)
        );
        assert!(reviewed.basics.project(&reviewed.bytes).as_ref() == raw.as_slice());
        assert_eq!(
            residents::decode(&reviewed.bytes).unwrap(),
            residents::decode(&raw).unwrap()
        );
        assert_eq!(
            compare_snapshots(&raw, &reviewed.bytes).unwrap()["changes"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            reviewed
                .basics
                .compare(&raw, &reviewed.bytes, false)
                .unwrap()[0]["status"],
            0
        );
        assert_eq!(
            reviewed.basics.compare(&raw, &raw, false).unwrap()[0]["status"],
            1
        );
        totals[3] += 1;
        if !exported {
            let info = f
                .info(
                    &src,
                    &edits,
                    Some(act(
                        Level,
                        0,
                        "level",
                        Some(if level == 13. { 14. } else { 13. }),
                    )),
                    true,
                )
                .unwrap();
            let combined = Plan {
                basics: serde_json::from_value(info["changes"].clone()).unwrap(),
                ..Plan::default()
            };
            let mixed = Review::run(&roots, &src, combined.clone()).unwrap();
            assert_eq!(
                Frame::read(&mixed.bytes)
                    .unwrap()
                    .value((AdditionalDwarfs, 0)),
                Ok(n)
            );
            assert!(mixed.basics.project(&mixed.bytes).as_ref() == raw.as_slice());
            let opened = Review::import(&roots, &src, &mixed.project.to_string()).unwrap();
            assert_eq!(opened.revision, mixed.revision);
            let paths = publish(
                &roots,
                &src,
                combined,
                &mixed.revision,
                &tmp.path().join("copies"),
                true,
            )
            .unwrap();
            let folder = Path::new(paths["project_path"].as_str().unwrap())
                .parent()
                .unwrap();
            assert!(archive::rebuilt_copy(folder).unwrap() == mixed.bytes);
            totals[4] += 1;
            exported = true;
        }
        if extra > 0. {
            let smaller = attempt(level).unwrap();
            assert_eq!(smaller["changes"][0]["after"], 0);
            totals[5] += 1;
        }
        assert!(fs::read(&dest).unwrap() == raw);
    }
    eprintln!(
        "population files / untyped / no level / reversed / mixed archive / zeroed {totals:?}"
    );
    if std::env::var_os("CTW_REQUIRE_LOADED_PACK").is_some() {
        assert!(totals[1] > 0 && totals[3] > 0 && totals[4] > 0 && totals[5] > 0);
    }
}
