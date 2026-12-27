use super::*;
use crate::{inventory_copy, map_copy, save_table};
use added::tests::selected;
use ctw_structure::grid_edit::{Groups, Stroke};

#[test]
fn invalid_single_exports_have_no_fallback_to_another_manifest() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path();
    for kind in [Standalone::Inventory, Standalone::Map, Standalone::Resident] {
        let p = folder.join(kind.manifest());
        for bad in [
            "../game1.sav",
            "game1.sav.bak",
            "a/game1.sav",
            "info",
            "game1.sav:xx",
        ] {
            fs::write(&p, json!({"file":bad}).to_string()).unwrap();
            assert!(Archive::read(folder).err().unwrap().contains("世界文件名"));
        }
        fs::write(&p, json!({"file":"game1.sav"}).to_string()).unwrap();
        assert!(Archive::read(folder).err().unwrap().contains("未保留原档"));
        fs::remove_file(p).unwrap();
    }
    let selection = folder.join(Standalone::Objects.manifest());
    fs::write(&selection, b"{}").unwrap();
    assert!(Archive::read(folder).err().unwrap().contains("未保留原档"));
    let base = folder.join(BASE);
    fs::create_dir(&base).unwrap();
    for bad in ["other.sav", "game1.sav.bak", "game.sav"] {
        let name = base.join(bad);
        fs::write(&name, b"unused").unwrap();
        assert!(Archive::read(folder).err().unwrap().contains("世界文件名"));
        fs::remove_file(name).unwrap();
    }
    for name in ["game1.sav", "game2.sav"] {
        fs::write(base.join(name), b"unused").unwrap();
    }
    assert!(Archive::read(folder).err().unwrap().contains("只能有一个"));
}

fn folder_of(receipt: &Value, name: &str, kind: Standalone) -> PathBuf {
    let project = PathBuf::from(receipt["project_path"].as_str().unwrap());
    let folder = project.parent().unwrap();
    assert_eq!(project, folder.join(kind.manifest()));
    assert_eq!(
        receipt["original_path"],
        json!(folder.join(BASE).join(name))
    );
    assert_eq!(receipt["save_path"], json!(folder.join(name)));
    assert!(!folder.join(MANIFEST).exists());
    folder.to_owned()
}

fn check_rotation(
    folder: &Path,
    kind: Standalone,
    name: &str,
    raw: &[u8],
    expected: &[u8],
    changes: usize,
) {
    let _lock = PICKER.lock().unwrap();
    let opened = remember(folder).unwrap();
    assert_eq!(opened["manifest"], kind.manifest());
    assert_eq!(opened["project"]["copy_sha256"], digest(expected));
    let id = opened["revision"].as_str().unwrap();
    let proof = rehearse_retained_project(id.into()).unwrap();
    assert_eq!(proof["applied"]["sha256"], digest(expected));
    assert_eq!(proof["returned"]["sha256"], digest(raw));
    assert_eq!(proof["loaded_in_game"], false);
    let inspect = |bytes: &[u8]| {
        follow_up::run(
            || panic!("no slot lookup for retained exports"),
            &packet(json!({"retained":true}), &opened, bytes),
        )
    };
    for (sample, index) in [(expected, 0usize), (raw, 1)] {
        let result = json!(inspect(sample).unwrap());
        if index == 0 {
            assert_eq!(result, json!(review_retained_changes(id.into()).unwrap()));
        }
        assert_eq!(result["same_world_confirmed"], false);
        let counts = result["counts"].as_array().unwrap();
        let total: u64 = counts.iter().map(|c| c[index].as_u64().unwrap()).sum();
        if matches!(kind, Standalone::Objects) {
            let rows = result["object_targets"].as_array().unwrap();
            assert_eq!(total, 0);
            assert!(!rows.is_empty());
            assert!(rows.iter().all(|r| r["status"] == index));
            assert_eq!(
                result["objects"]["removed"],
                if index == 0 { changes } else { 0 }
            );
            assert_eq!(result["objects"]["added"], 0);
            assert_eq!(result["objects"]["rooms_changed"], false);
            let picked: u64 = rows
                .iter()
                .map(|r| r["before"].as_u64().unwrap() - r["expected"].as_u64().unwrap())
                .sum();
            assert_eq!(picked, changes as u64);
        } else {
            assert_eq!(total, changes as u64);
        }
        assert!(counts.iter().all(|row| row
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .all(|(i, v)| i == index || v == 0)));
    }
    let manifest = folder.join(kind.manifest());
    let archive = Archive::read(folder).unwrap();
    for path in [
        folder.join(BASE).join(name),
        folder.join(name),
        manifest.clone(),
    ] {
        let original = fs::read(&path).unwrap();
        let mut corrupt = original.clone();
        let i = corrupt.len() / 2;
        corrupt[i] ^= 1;
        fs::write(&path, &corrupt).unwrap();
        assert!(archive.recheck().is_err());
        assert!(rehearse_retained_project(id.into()).is_err());
        assert!(inspect(raw).is_err());
        fs::write(&path, &original).unwrap();
    }
    let saved = fs::read(&manifest).unwrap();
    let mut shifted = saved.clone();
    shifted.push(b' ');
    fs::write(&manifest, shifted).unwrap();
    assert_ne!(Archive::read(folder).unwrap().review.revision, id);
    assert!(review_retained_changes(id.into()).is_err());
    fs::write(&manifest, &saved).unwrap();
    for extra in [folder.join(MANIFEST), folder.join(BASE).join("other.sav")] {
        fs::write(&extra, b"{}").unwrap();
        assert!(Archive::read(folder).is_err());
        assert!(archive.recheck().is_err());
        fs::remove_file(extra).unwrap();
    }
    assert!(fs::read(folder.join(name)).unwrap() == expected);
    assert!(fs::read(folder.join(BASE).join(name)).unwrap() == raw);
}

#[test]
fn configured_native_objects_compare_and_rehearse_without_a_source_slot() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    use crate::save_structures::plan::{removal_serials, sample_removal};
    let _scope = crate::test_saves::isolated();
    let roots = crate::test_saves::current().unwrap();
    let mut checked = std::collections::BTreeSet::new();
    for path in paths(&roots) {
        let world = selected(&path);
        if checked.contains(&world.file) {
            continue;
        }
        let raw = world.read(&roots).unwrap();
        let Ok(doc) = sample_removal(&raw) else {
            continue;
        };
        let serials = removal_serials(&raw, &doc).unwrap();
        let (copy, proof) = ctw_structure::save_objects::remove_copy(&raw, &serials).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path();
        let kind = Standalone::Objects;
        fs::write(folder.join(kind.manifest()), doc.to_string()).unwrap();
        fs::write(folder.join(&world.file), &copy).unwrap();
        kind.retain(folder, &world.file, &raw).unwrap();
        // The selected source belongs only to the isolated test profile.
        let rotated = path.with_extension("sav.rotated");
        assert!(!rotated.exists());
        fs::rename(&path, &rotated).unwrap();
        check_rotation(folder, kind, &world.file, &raw, &copy, proof.removed);
        assert!(!path.exists());
        fs::rename(rotated, &path).unwrap();
        assert!(world.read(&roots).unwrap() == raw);
        checked.insert(world.file);
    }
    eprintln!("standalone object replay with absent source, worlds {checked:?}");
    assert!(!checked.is_empty());
}

#[test]
fn configured_native_inventory_and_map_backups_reopen_without_the_original_slot() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _scope = crate::test_saves::isolated();
    let roots = crate::test_saves::current().expect("isolated temporary slots");
    let out = tempfile::tempdir().unwrap();
    let mut worlds = std::collections::BTreeSet::new();
    let mut totals = [0usize; 5];
    for path in paths(&roots) {
        let world = selected(&path);
        let source = Source::selected(&world);
        let raw = source.read(&roots).unwrap();
        let rows = save_table(&raw, false).unwrap();
        let mut target = raw.clone();
        let mut changes = Vec::new();
        let positions = if totals[0] % 2 == 0 {
            vec![rows.len() / 2]
        } else {
            vec![0, rows.len() / 2, rows.len() - 1]
        };
        for i in positions {
            let r = &rows[i];
            let after = if r.value == 0 { 11i32 } else { 0 };
            target[r.payload..r.payload + 4].copy_from_slice(&after.to_le_bytes());
            changes.push(inventory_copy::Change {
                id: r.id.clone(),
                before: r.value,
                after: after as i64,
            });
        }
        let stock = inventory_copy::preview_inventory_copy(source.clone(), changes.clone(), None);
        assert_eq!(stock["ok"], true, "{}", stock["error"]);
        let key = stock["revision"].as_str().unwrap();
        let inventory =
            inventory_copy::publish(&roots, out.path(), &source, &changes, key, None, true)
                .unwrap();
        let inventory_dir = folder_of(&inventory, source.file(), Standalone::Inventory);
        assert!(rebuilt_copy(&inventory_dir).unwrap() == target);
        totals[1] += changes.len();
        totals[2] += rows.len() - changes.len();

        let (grid, env) = ctw_structure::save_map::decode_environment(&raw).unwrap();
        let x = grid.width - 1;
        let y = grid.height - 1;
        let last = grid.tiles.len() - 1;
        let steps:Vec<Stroke>=serde_json::from_value(json!([
            {"layer":"explored","left":x,"top":y,"right":x,"bottom":y,"filter":"any","target":1-env.explored[last]},
            {"layer":"water","left":x,"top":y,"right":x,"bottom":y,"filter":"any","target":if env.water[last]==159{0}else{159}}
        ])).unwrap();
        let groups = Groups::clearing(0);
        let review = map_copy::Review::run(&roots, &world, &steps, &groups).unwrap();
        let map = map_copy::publish_with_sources(
            &roots,
            out.path(),
            &world,
            &steps,
            review.preview()["revision"].as_str().unwrap(),
            map_copy::Export::Retained,
            &groups,
            None,
            &[],
        )
        .unwrap();
        let map_dir = folder_of(&map, source.file(), Standalone::Map);
        let copy = rebuilt_copy(&map_dir).unwrap();
        assert!(copy == review.draft.copy.unwrap());
        assert_eq!(raw.iter().zip(&copy).filter(|(a, b)| a != b).count(), 2);
        let (next, mut after) =
            ctw_structure::save_map::decode_copy_environment(&raw, &copy).unwrap();
        assert!(next == grid);
        assert_eq!(after.explored[last], 1 - env.explored[last]);
        assert_eq!(
            after.water[last],
            if env.water[last] == 159 { 0 } else { 159 }
        );
        after.explored[last] = env.explored[last];
        after.water[last] = env.water[last];
        assert!(after == env);
        totals[0] += 1;
        totals[3] += last;

        if worlds.insert(world.file.clone()) {
            let moved = path.with_extension("sav.rotated");
            assert!(!moved.exists());
            fs::rename(&path, &moved).unwrap();
            check_rotation(
                &inventory_dir,
                Standalone::Inventory,
                source.file(),
                &raw,
                &target,
                changes.len(),
            );
            check_rotation(&map_dir, Standalone::Map, source.file(), &raw, &copy, 2);
            assert!(!path.exists());
            fs::rename(moved, &path).unwrap();
            totals[4] += 2;
        }
        assert!(world.read(&roots).unwrap() == raw);
    }
    eprintln!("standalone worlds / changed inventory / unchanged inventory / unchanged cells / rotated folders {totals:?}");
    assert!(totals[0] > 0 && totals[4] >= 2);
}
