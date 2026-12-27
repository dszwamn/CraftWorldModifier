use super::*;
use crate::{
    inventory_copy, map_copy,
    save_map::{paths, stable_file},
    save_project::{order, publish, Change},
    save_table, save_tables,
};
use ctw_structure::{quest_log, save_map, save_objects};
use std::collections::BTreeSet;

#[test]
fn unknown_headers_short_data_and_inconsistent_names_are_rejected() {
    for (magic, version) in [(0x267u32, 1u32), (0x276, 2), (0x26d, 3), (0x26d, 2)] {
        let mut raw = magic.to_le_bytes().to_vec();
        raw.extend(version.to_le_bytes());
        raw.resize(255, 0);
        for name in ["game1.sav", "game2.sav", "game3.sav"] {
            assert!(save_tables::check(&raw, Some(name)).is_err());
        }
    }
    for i in 0..8 {
        assert!(save_tables::check(&vec![0; i], None).is_err());
    }
}

#[test]
fn secondary_inventory_technology_and_full_map_with_retained_original_when_configured() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _isolated = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let output = tempfile::tempdir().unwrap();
    let mut distinct = BTreeSet::new();
    let mut stats = [0usize; 6];
    for path in paths(&roots) {
        let bytes = stable_file(&path).unwrap();
        if !save_tables::secondary(&bytes) {
            continue;
        }
        let home = path.parent().unwrap();
        let profile = home.parent().unwrap().to_str().unwrap();
        let slot = home.file_name().unwrap().to_str().unwrap();
        let file = path.file_name().unwrap().to_str().unwrap();
        let get = |name: Option<&str>| {
            crate::get_offline_save_data(
                slot.into(),
                Some(true),
                None,
                Some(profile.into()),
                name.map(String::from),
            )
        };
        let main = get(None);
        assert_eq!(main["ok"], true);
        assert_eq!(main["file"], "game1.sav");
        assert_eq!(main["copy_only"], false);
        let primary = stable_file(&home.join("game1.sav")).unwrap();
        for bad in [
            "game0.sav",
            "game99.sav",
            "game2.sav.bak",
            "../slot2/game2.sav",
            "info",
            "",
        ] {
            assert_eq!(get(Some(bad))["ok"], false, "{bad}");
        }
        for candidate in [path.clone(), path.with_extension("sav.bak")] {
            if !candidate.exists() {
                continue;
            }
            let raw = stable_file(&candidate).unwrap();
            if !distinct.insert(digest(&raw)) {
                continue;
            }
            // The isolated root is always a copy. Repeat the same code path
            // for current bytes and the other timestamp kept in .sav.bak.
            fs::write(&path, &raw).unwrap();
            let disk = get(Some(file));
            assert_eq!(disk["ok"], true, "{}", &disk["error"]);
            assert_eq!(disk["copy_only"], true);
            assert_eq!(disk["file"], file);
            assert_eq!(disk["sha256"], digest(&raw));
            assert_ne!(disk["sha256"], main["sha256"]);
            assert_eq!(get(None)["sha256"], main["sha256"]);
            let data = json!({"profile":profile,"slot":slot,"file":file,"sha256":digest(&raw)});
            let source: Source = serde_json::from_value(data.clone()).unwrap();
            let items = save_table(&raw, false).unwrap();
            let tech = save_table(&raw, true).unwrap();
            let world = save_objects::secondary_world_span(&raw).unwrap();
            assert_eq!(disk["chain_length"], items.len());
            assert_eq!(disk["technology_count"], tech.len());
            let (grid, env, objects) = save_objects::decode_environment(&raw).unwrap();
            let journal = quest_log::parse(&raw).unwrap();
            let mut expected = raw.clone();
            let inv: Vec<_> = [0, items.len() / 2, items.len() - 1]
                .into_iter()
                .map(|i| {
                    let r = &items[i];
                    let next = if r.value > 0 { 0i32 } else { 77 };
                    expected[r.payload..r.payload + 4].copy_from_slice(&next.to_le_bytes());
                    json!({"id":r.id,"before":r.value,"after":next})
                })
                .collect();
            let payload = serde_json::from_value(json!(inv)).unwrap();
            let inventory = inventory_copy::preview_inventory_copy(source.clone(), payload, None);
            assert_eq!(inventory["ok"], true, "{inventory}");
            assert_eq!(digest(&expected), inventory["project"]["copy_sha256"]);
            let inventory_bytes =
                inventory_copy::recover_project(&raw, &source, &inventory["project"]).unwrap();
            assert_eq!(inventory_bytes[world.clone()], raw[world.clone()]);
            assert_eq!(inventory_bytes, expected);
            assert!(save_tables::check(&raw, Some("game1.sav")).is_err());
            let mut fake = raw.clone();
            fake[..4].copy_from_slice(&0x276u32.to_le_bytes());
            assert!(save_tables::check(&fake, Some(file)).is_err());
            let bad = crate::stage_offline_candidate(
                path.clone(),
                output.path(),
                slot.into(),
                "inventory",
                items[0].id.clone(),
                1,
                Some(digest(&raw)),
                false,
            );
            assert_eq!(bad["ok"], false);
            assert!(bad["error"].as_str().unwrap().contains("版本"));
            for r in [&items[0], &tech[0]] {
                let mut truncated = raw.clone();
                let head = r.payload - r.id.len() - 9;
                truncated[head..head + 4].fill(0);
                assert!(save_tables::check(&truncated, Some(file)).is_err());
            }
            let ordered = order::review_technology_order(
                source.clone(),
                serde_json::from_value(
                    json!({"technology":[],"selected":[tech.last().unwrap().id]}),
                )
                .unwrap(),
            );
            assert_eq!(ordered["ok"], true, "{ordered}");
            assert_eq!(
                ordered["report"]["rows"].as_array().unwrap().len(),
                tech.len()
            );
            let edits: Vec<Change> =
                serde_json::from_value(ordered["report"]["whole"].clone()).unwrap();
            assert_eq!(edits.len(), tech.iter().filter(|r| r.value != 2).count());
            for row in &tech {
                if row.value != 2 {
                    expected[row.payload..row.payload + 4].copy_from_slice(&1f32.to_le_bytes());
                    expected[row.payload + 4..row.payload + 8].copy_from_slice(&2u32.to_le_bytes());
                }
            }
            let meta = path.metadata().unwrap();
            let mut map_source = data.clone();
            map_source["size"] = json!(meta.len());
            map_source["modified_ms"] = json!(crate::file_modified_ms(&meta));
            let steps = json!([{"layer":"front","left":0,"top":0,"right":grid.width-1,"bottom":grid.height-1,"filter":"any","target":65535},
                {"layer":"inner","left":0,"top":0,"right":grid.width-1,"bottom":grid.height-1,"filter":"any","target":65535}]);
            let map = map_copy::preview_save_map_copy(
                serde_json::from_value(map_source).unwrap(),
                serde_json::from_value(steps).unwrap(),
                None,
                None,
                None,
                None,
            );
            assert_eq!(map["ok"], true, "{map}");
            assert!(!map["project"]["retained_unused_ids"]
                .as_array()
                .unwrap()
                .is_empty());
            let map_bytes =
                map_copy::recover_project(&raw, file, source.sha256(), &map["project"]).unwrap();
            expected[world.clone()].copy_from_slice(&map_bytes[world.clone()]);
            let plan = Plan {
                technology: edits.clone(),
                map: Some(map["project"].clone()),
                inventory: Some(inventory["project"].clone()),
                ..Plan::default()
            };
            let reviewed = Review::run(&roots, &source, plan.clone()).unwrap();
            assert_eq!(digest(&reviewed.bytes), digest(&expected));
            let imported = Review::import(&roots, &source, &reviewed.project.to_string()).unwrap();
            assert_eq!(imported.bytes, expected);
            let out = publish(
                &roots,
                &source,
                plan,
                &reviewed.revision,
                &output.path().join("exports"),
                true,
            )
            .unwrap();
            let dir = Path::new(out["project_path"].as_str().unwrap())
                .parent()
                .unwrap();
            let archive = Archive::read(dir).unwrap();
            assert_eq!(archive.original, raw);
            assert_eq!(archive.review.bytes, expected);
            assert_eq!(quest_log::parse(&expected).unwrap(), journal);
            let only = save_tables::grid_part(&raw, &expected).unwrap();
            assert_eq!(only.as_ref(), map_bytes);
            assert_eq!(save_objects::decode_derived(&raw, &only).unwrap(), objects);
            let (new, environment) = save_map::decode_copy_environment(&raw, &only).unwrap();
            assert_eq!(environment, env);
            assert!(new.tiles.iter().all(|pair| pair == &(65535, 65535)));
            assert!(save_map::decode_copy_environment(&raw, &expected).is_err());
            let mut changed = expected.clone();
            changed[items[1].payload + 4] ^= 1;
            let unrelated = save_tables::grid_part(&raw, &changed).unwrap();
            assert!(save_map::decode_copy_environment(&raw, &unrelated).is_err());
            let report = serde_json::to_value(archive.compare(None).unwrap()).unwrap();
            assert_eq!(report["ok"], true);
            assert_eq!(report["counts"][4][0], 3);
            assert_eq!(report["counts"][5][0], edits.len());
            assert_eq!(report["objects"]["ok"], true);
            assert_eq!(report["rooms"]["ok"], true);
            assert_eq!(report["quests"], json!([]));
            assert!(archive.compare(Some(&primary)).is_err());
            let later = serde_json::to_value(archive.compare(Some(&raw)).unwrap()).unwrap();
            assert_eq!(later["counts"][4][1], 3);
            assert_eq!(later["counts"][5][1], edits.len());
            assert_eq!(fs::read(&path).unwrap(), raw);
            assert_eq!(fs::read(home.join("game1.sav")).unwrap(), primary);
            for (s, n) in stats.iter_mut().zip([
                items.len(),
                tech.len(),
                edits.len(),
                grid.tiles.len(),
                objects.objects.len(),
                journal.records.len(),
            ]) {
                *s += n;
            }
        }
    }
    assert!(!distinct.is_empty());
    eprintln!("secondary combined: {} distinct files, [items, tech, changed tech, tiles, objects, quests] {stats:?}",distinct.len());
}
