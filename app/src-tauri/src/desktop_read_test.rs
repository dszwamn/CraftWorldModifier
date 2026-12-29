//! Windows-only integration test. Opt in with a loaded read-only world.
//! This uses the actual app handler and an isolated hidden WebView2 profile.
use std::{sync::mpsc, time::Duration};
use tauri::{Manager, WebviewWindowBuilder};

/// Only desktop tests running in their own process install these roots.
/// Keep changing game saves outside the multi-step UI session. Recheck all
/// staged bytes, including backups and metadata, when the session exits.
pub(super) static ISOLATED_SAVES: std::sync::OnceLock<Vec<std::path::PathBuf>> =
    std::sync::OnceLock::new();

fn isolated_profile() -> tempfile::TempDir {
    let profile = tempfile::tempdir().unwrap();
    let roots = super::test_saves::capture(profile.path());
    ISOLATED_SAVES.set(roots).unwrap();
    profile
}

fn fixture_hashes() -> std::collections::BTreeMap<std::path::PathBuf, String> {
    use super::save_snapshots::{digest, fixture_files};
    let mut hashes = std::collections::BTreeMap::new();
    if let Some(roots) = ISOLATED_SAVES.get() {
        for root in roots {
            for folder in std::fs::read_dir(root).unwrap() {
                let path = folder.unwrap().path();
                for (name, bytes) in fixture_files(&path).unwrap() {
                    hashes.insert(path.join(name), digest(&bytes));
                }
            }
        }
    }
    hashes
}

fn run_desktop(profile: &tempfile::TempDir, script: &str) -> serde_json::Value {
    run_desktop_at(profile.path(), script)
}

fn run_desktop_at(profile: &std::path::Path, script: &str) -> serde_json::Value {
    // Keep network opt-in for isolated desktop tests, including long-running ones.
    let script = format!("try {{ localStorage.setItem('ctw.updates.onStartup','0'); }} catch {{}}\n{script}");
    let staged = fixture_hashes();
    let browser_data = profile.join(format!("webview-{}", std::process::id()));
    super::reports::TEST_REPORT_DIR
        .set(profile.to_owned())
        .unwrap();
    let test_config = profile.join("config/user_data.json");
    assert_eq!(super::config_path().as_ref(), Some(&test_config));
    if !test_config.try_exists().unwrap() {
        std::fs::create_dir_all(test_config.parent().unwrap()).unwrap();
        std::fs::write(&test_config, b"{}").unwrap();
    }
    let mut context = tauri::generate_context!();
    let window = context.config_mut().app.windows.remove(0);
    let (send, recv) = mpsc::channel();
    let app = super::desktop_builder()
        .any_thread()
        .setup(move |app| {
            WebviewWindowBuilder::from_config(app, &window)?
                .visible(false)
                .focused(false)
                .inner_size(1280.0, 760.0)
                .data_directory(browser_data)
                .initialization_script(&script)
                .on_document_title_changed(move |webview, title| {
                    if let Some(data) = title.strip_prefix("CTW_TEST_RESULT:") {
                        let _ = send.send(data.to_owned());
                        webview.app_handle().exit(0);
                    }
                })
                .build()?;
            Ok(())
        })
        .build(context)
        .expect("创建临时桌面测试窗口失败");
    let handle = app.handle().clone();
    let watcher = std::thread::spawn(move || {
        let result = recv.recv_timeout(Duration::from_secs(150));
        if result.is_err() {
            handle.exit(1);
        }
        result
    });
    let code = app.run_return(|_, _| {});
    let sample = watcher.join().unwrap().expect("桌面读数测试未返回结果");
    let result: serde_json::Value = serde_json::from_str(&sample).unwrap();
    eprintln!("desktop test: {result}");
    assert_eq!(staged, fixture_hashes(), "临时来源文件发生变化");
    assert_eq!(code, 0);
    assert_eq!(result["ok"], true, "{result}");
    result
}

#[test]
#[ignore = "Isolated legacy route and retired save-rule controls. Run by itself"]
fn desktop_rule_saves() {
    let profile = isolated_profile();
    let staged = fixture_hashes();
    run_desktop(&profile, include_str!("../../tests/desktop_rule_saves.js"));
    assert_eq!(fixture_hashes(), staged);
    assert!(!profile.path().join("slot_sessions").exists());
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Opt-in isolated WebView2 test. Run by itself"]
fn desktop_rule_trial() {
    let profile = tempfile::tempdir().unwrap();
    run_desktop(&profile, include_str!("../../tests/desktop_rule_trial.js"));
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Requires paired world files with a confirmed standard cycle, run by itself"]
fn desktop_pandora_saves() {
    let profile = isolated_profile();
    let r = run_desktop(
        &profile,
        include_str!("../../tests/desktop_pandora_saves.js"),
    );
    assert_eq!(
        r["files"],
        super::save_map::paths(&super::save_roots()).len()
    );
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Opt-in isolated WebView2 test. Run by itself"]
fn desktop_scene_review() {
    let profile = tempfile::tempdir().unwrap();
    run_desktop(
        &profile,
        include_str!("../../tests/desktop_scene_review.js"),
    );
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Opt-in isolated WebView2 test. Run by itself"]
fn desktop_creature_trial() {
    let profile = tempfile::tempdir().unwrap();
    run_desktop(
        &profile,
        include_str!("../../tests/desktop_creature_trial.js"),
    );
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Opt-in isolated WebView2 navigation regression test"]
fn desktop_creature_navigation() {
    let profile = tempfile::tempdir().unwrap();
    run_desktop(
        &profile,
        include_str!("../../tests/desktop_creature_navigation.js"),
    );
}

#[test]
#[ignore = "Requires a loaded world. Only previews training and confirms the selection dialog is shown."]
fn desktop_resident_management() {
    let profile = isolated_profile();
    run_desktop(
        &profile,
        include_str!("../../tests/desktop_resident_management.js"),
    );
}

#[test]
#[ignore = "Creates exactly one ordinary resident through WebView2 in the explicitly selected world"]
fn desktop_resident_arrival() {
    let profile = isolated_profile();
    let options = super::get_dwarf_spawn_options(None);
    assert_eq!(options["ok"], true, "{options}");
    assert_eq!(options["build"], ctw_memory::STEAM_27594712);
    let pid = options["pid"].as_u64().unwrap();
    let token = options["world_session"].as_str().unwrap();
    assert_eq!(
        std::env::var("CTW_RESIDENT_TRIAL_WORLD").unwrap(),
        format!("{pid}/{token}")
    );
    assert_eq!(std::env::var("CTW_RESIDENT_TRIAL").as_deref(), Ok("one"));
    let before = super::read_dwarves();
    assert!(before.ok && before.skipped == 0 && before.count > 0);
    assert_eq!(before.world_session.as_deref(), Some(token));
    assert_eq!(options["resident_count"], before.count);
    let name = options["names"]["male"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| {
            let value = n["name"].as_str().unwrap();
            !value.is_empty()
                && before
                    .dwarves
                    .iter()
                    .all(|r| r.name != value && r.native_name != value)
        })
        .unwrap();
    let expected = serde_json::json!({"pid": pid, "world":token, "count":before.count,
        "gender":"male","index":name["index"],"name":name["name"]});
    let script = include_str!("../../tests/desktop_resident_arrival.js")
        .replace("/*CHECKED_TRIAL*/null", &expected.to_string());
    let result = run_desktop(&profile, &script);
    assert_eq!(result["clicks"], 1);
    let mut address = None;
    for _ in 0..2 {
        std::thread::sleep(Duration::from_millis(450));
        let after = super::read_dwarves();
        assert!(after.ok && after.skipped == 0);
        assert_eq!(after.world_session.as_deref(), Some(token));
        assert_eq!(after.count, before.count + 1);
        assert!(before.dwarves.iter().all(|r| after
            .dwarves
            .iter()
            .any(|s| s.address == r.address && s.native_name == r.native_name)));
        let new = after
            .dwarves
            .iter()
            .find(|r| before.dwarves.iter().all(|s| s.address != r.address))
            .unwrap();
        assert_eq!(new.native_name, name["name"].as_str().unwrap());
        assert_eq!(new.gender_id, 0);
        assert!(new.hp.is_some_and(|v| v > 0.0));
        assert_eq!(address.get_or_insert(new.address.clone()), &new.address);
        eprintln!(
            "arrival confirmed {} -> {} name={} hp={:?} position={},{}",
            before.count, after.count, new.native_name, new.hp, new.x, new.y
        );
    }
}

#[test]
#[ignore = "Requires explicit trial action, world and roster. Protects pre-existing pets."]
fn desktop_pet_lifecycle() {
    let profile = isolated_profile();
    let trial: serde_json::Value = serde_json::from_str(
        &std::env::var("CTW_PET_LIFECYCLE_TRIAL").expect("explicit trial required"),
    )
    .unwrap();
    let before = super::pets::get_pet_houses();
    assert_eq!(before["ok"], true, "{before}");
    assert_eq!(before["pid"], trial["pid"]);
    assert_eq!(before["world_session"], trial["world"]);
    assert_eq!(before["direct_only"], true);
    let set = |key: &str| -> std::collections::BTreeSet<u64> {
        let list = trial[key].as_array().unwrap();
        let ids = list
            .iter()
            .map(|x| x.as_u64().unwrap())
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(ids.len(), list.len());
        ids
    };
    let original = set("protect");
    let allowed = set("allowed");
    let selected = set("initial");
    assert!(
        original.is_subset(&selected)
            && allowed.is_disjoint(&original)
            && allowed.is_subset(&selected)
    );
    let actual = before["pets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["serial"].as_u64().unwrap())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(actual, selected);
    match trial["action"].as_str().unwrap() {
        "pair" => assert!(allowed.is_empty() && original == selected),
        "refill" => assert_eq!(allowed.len(), 1),
        "remove" => assert!((1..=2).contains(&allowed.len())),
        "inspect" => assert!(allowed.is_empty()),
        _ => panic!("unknown action"),
    }
    let script = include_str!("../../tests/desktop_pet_lifecycle.js")
        .replace("/*PET_LIFECYCLE_TRIAL*/null", &trial.to_string());
    let result = run_desktop(&profile, &script);
    let after = super::pets::get_pet_houses();
    assert_eq!(after["world_session"], trial["world"]);
    assert_eq!(after["auto_replenish"]["enabled"], false);
    assert_eq!(after["pet_count"], result["count"]);
    for id in original {
        assert!(after["pets"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["serial"] == id));
    }
}

#[test]
#[ignore = "Only in an explicitly selected, populated world. Checks application exit with a satisfied target."]
fn desktop_pet_shutdown() {
    let _profile = isolated_profile();
    let before = super::pets::get_pet_houses();
    let pid = before["pid"].as_u64().unwrap() as u32;
    let world = before["world_session"].as_str().unwrap();
    assert_eq!(
        std::env::var("CTW_PET_SHUTDOWN_WORLD").unwrap(),
        format!("{pid}/{world}")
    );
    let ids = |snapshot: &serde_json::Value| -> std::collections::BTreeSet<u64> {
        snapshot["pets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["serial"].as_u64().unwrap())
            .collect()
    };
    let original = ids(&before);
    assert!(
        before["pets"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["pet_type"] == "basilisk_pet"
                && row["hp"].as_f64().is_some_and(|hp| hp > 1.))
            .count()
            >= 2
    );
    assert_eq!(before["auto_replenish"]["enabled"], false);
    let result = super::pets::set_pet_replenish(
        true,
        pid,
        world.into(),
        Some("basilisk_pet".into()),
        Some(1),
        None,
    );
    assert_eq!(result["auto_replenish"]["enabled"], true, "{result}");
    std::thread::sleep(Duration::from_millis(1550));
    let enabled = super::pets::get_pet_houses();
    super::pets::dispose_pet_spawn_controller_on_exit();
    std::thread::sleep(Duration::from_millis(1500));
    let stopped = super::pets::get_pet_houses();
    assert_eq!(enabled["auto_replenish"]["phase"], "watching");
    assert_eq!(stopped["auto_replenish"]["enabled"], false);
    assert_eq!(stopped["auto_replenish"]["generated"], 0);
    assert_eq!(ids(&stopped), original);
    eprintln!(
        "exit while enabled: original pets={} phase={} generated={}",
        original.len(),
        stopped["auto_replenish"]["phase"],
        stopped["auto_replenish"]["generated"]
    );
}

// The ordinary panel test never clicks Generate. The separate opt-in test
// makes ONE real pet in the selected game and leaves it in the world.
fn run_pet_panel(generate: bool, target: Option<(i32, i32)>) {
    let before = super::pets::get_pet_houses();
    assert_eq!(before["ok"], true, "{before}");
    assert_eq!(before["direct_only"], true);
    assert_eq!(before["spawn_gate"]["explored"], true);
    let pid = before["pid"].as_u64().unwrap();
    let world = before["world_session"].as_str().unwrap();
    if generate {
        assert_eq!(
            std::env::var("CTW_PET_SINGLE_WORLD").as_deref(),
            Ok(format!("{pid}/{world}").as_str())
        );
        super::pets::check_direct_pet_entry_for_test();
    }
    let profile = isolated_profile();
    let script = include_str!("../../tests/desktop_pet_panel.js").replace(
        "__PET_TEST_SETTINGS__",
        &serde_json::json!({"pid":pid,"world":world,"generate":generate,"target":target}).to_string(),
    );
    let result = run_desktop(&profile, &script);
    if generate {
        super::pets::check_direct_pet_entry_for_test();
        let after = super::pets::get_pet_houses();
        assert_eq!(after["world_session"], before["world_session"]);
        assert_eq!(after["spawn_gate"], before["spawn_gate"]);
        assert_eq!(after["pending_error"], serde_json::Value::Null);
        let address = &result["created"];
        let matching = |group: &serde_json::Value| {
            group["pets"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|row| {
                    &row["address"] == address
                        && row["pet_type"] == "catowl_pet"
                        && row["explored"] == true
                })
                .count()
        };
        assert_eq!(matching(&before), 0);
        assert_eq!(matching(&after), 1);
        eprintln!("direct pet entry restored, request released, post-window read confirmed");
    }
}

#[test]
#[ignore = "Run independently in a loaded game, no generation"]
fn desktop_pet_panel() {
    run_pet_panel(false, None);
}

#[test]
#[ignore = "Creates exactly one pet, requires explicit PID and world token"]
fn desktop_pet_single_explicit() {
    run_pet_panel(true, None);
}

fn explicit_pet_target() -> (i32, i32) {
    let point = std::env::var("CTW_PET_MAP_TARGET").expect("需要显式指定一组地图格坐标");
    serde_json::from_str(&point).expect("坐标格式必须为 [X,Y]")
}

#[test]
#[ignore = "Read-only point picker check in a loaded world"]
fn desktop_pet_map_selection() {
    run_pet_panel(false, Some(explicit_pet_target()));
}

#[test]
#[ignore = "Creates one pet at an explicit cell, requires PID, world and target"]
fn desktop_pet_single_at_explicit() {
    run_pet_panel(true, Some(explicit_pet_target()));
}

#[test]
#[ignore = "Opt-in isolated WebView2 test. Run by itself"]
fn desktop_saved_gate() {
    let profile = isolated_profile();
    run_desktop(&profile, include_str!("../../tests/desktop_saved_gate.js"));
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Opt-in temporary light round trip with an already fully explored world. Run alone."]
fn desktop_temporary_visibility() {
    use ctw_memory::{LiveProcess, MemorySource};
    assert_eq!(
        std::env::var("CTW_TEST_TEMP_VISIBILITY").as_deref(),
        Ok("1")
    );
    let profile = isolated_profile();
    let mut game = LiveProcess::attach(crate::GAME_EXE).unwrap();
    let base = game.base;
    let dims = crate::map_dimensions(&mut game, base).unwrap();
    let flags = |p: &LiveProcess| {
        p.read(dims.0, (dims.2 * dims.3 * 32) as usize)
            .unwrap()
            .chunks_exact(32)
            .map(|t| t[8] & 2)
            .collect::<Vec<_>>()
    };
    let original = flags(&game);
    assert!(
        original.iter().all(|n| *n == 0),
        "Use a fully explored test world so normal play cannot change the baseline"
    );
    let status = || {
        let catalog = crate::world_effects::catalog();
        let row = catalog["features"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["key"] == "reveal_map")
            .unwrap();
        row["status"].as_str().unwrap().to_owned()
    };
    assert_eq!(status(), "off");
    struct Cleanup;
    impl Drop for Cleanup {
        fn drop(&mut self) {
            crate::world_effects::visibility::on_exit()
        }
    }
    let cleanup = Cleanup;
    let result = run_desktop(
        &profile,
        include_str!("../../tests/desktop_temporary_visibility.js"),
    );
    assert_eq!(
        result["states"],
        serde_json::json!(["off", "on", "off", "on"])
    );
    assert_eq!(status(), "on");
    drop(cleanup);
    assert_eq!(status(), "off");
    assert!(crate::map_source_unchanged(&mut game, base, dims));
    assert_eq!(flags(&game), original);
    eprintln!(
        "exit verified, scene light off, {} exploration flags unchanged",
        original.len()
    );
}

#[test]
#[ignore = "Check inventory pagination, both stock cases and map previews; cancel before edits."]
fn desktop_inventory_and_whole_map() {
    let profile = isolated_profile();
    run_desktop(&profile, include_str!("../../tests/desktop_inventory_and_whole_map.js"));
}

#[test]
#[ignore = "Preview a selected LevelPortal on the loaded map then cancel. Never activates a gate."]
fn desktop_structure_gates(){
    let profile=isolated_profile();
    run_desktop(&profile,include_str!("../../tests/desktop_structure_gates.js"));
}

#[test]
#[ignore = "Real desktop map selection and preview only. Cancel every confirmed plan."]
fn desktop_structure_placer() {
    let profile = isolated_profile();
    run_desktop(&profile, include_str!("../../tests/desktop_structure_placer.js"));
}

#[test]
#[ignore = "Inspect each matching structure and cancel. Requires a loaded map, never submits edits."]
fn desktop_structure_cleanup() {
    let profile = isolated_profile();
    run_desktop(&profile,include_str!("../../tests/desktop_structure_cleanup.js"));
}

#[test]
#[ignore = "Requires a loaded world. Inspect controls, artwork and map preview without submitting."]
fn desktop_game_controls() {
    let profile = isolated_profile();
    run_desktop(&profile, include_str!("../../tests/desktop_game_controls.js"));
}

#[test]
#[ignore = "Read objects, select a position, preview and cancel. Never commit a world change."]
fn desktop_live_object_mod() {
    let profile = isolated_profile();
    let check = run_desktop(
        &profile,
        include_str!("../../tests/desktop_live_object_mod.js"),
    );
    assert_eq!(check["confirmed"], false);
    assert_eq!(check["pid"], ctw_memory::find_pid(super::GAME_EXE).unwrap());
    assert!(!crate::MAP_WRITE_ENABLED.load(std::sync::atomic::Ordering::SeqCst));
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Opt-in isolated WebView2 test. Run by itself"]
fn desktop_object_layout() {
    let profile = isolated_profile();
    run_desktop(
        &profile,
        include_str!("../../tests/desktop_object_layout.js"),
    );
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

fn added_removal_desktop(n: usize) {
    use ctw_structure::save_objects;
    use std::fs;
    let profile = isolated_profile();
    let raw = fs::read(profile.path().join("source-0/saves/slot6/game1.sav")).unwrap();
    let prior = save_objects::decode(&raw).unwrap().1;
    let script = format!(
        "window.__placedCount={n};\n{}",
        include_str!("../../tests/desktop_added_removal.js")
    );
    let result = run_desktop(&profile, &script);
    let root = profile.path().join("placement_copies");
    let folders = fs::read_dir(&root)
        .unwrap()
        .map(|v| v.unwrap().path())
        .collect::<Vec<_>>();
    assert_eq!(folders.len(), 2, "double click must only publish once");
    let child = folders
        .iter()
        .find(|f| f.join("removal.json").is_file())
        .unwrap();
    let parent = folders
        .iter()
        .find(|f| f.join("placement.json").is_file())
        .unwrap();
    let applied = fs::read(parent.join("applied/game1.sav")).unwrap();
    let final_save = fs::read(child.join("applied/game1.sav")).unwrap();
    assert_eq!(raw, fs::read(parent.join("original/game1.sav")).unwrap());
    assert_eq!(raw, fs::read(child.join("original/game1.sav")).unwrap());
    assert_eq!(applied, fs::read(child.join("added/game1.sav")).unwrap());
    let added = save_objects::decode(&applied).unwrap().1;
    let after = save_objects::decode(&final_save).unwrap().1;
    let gone: Vec<u32> = serde_json::from_value(result["removed"].clone()).unwrap();
    assert_eq!(gone.len(), n.div_ceil(2));
    let k = prior.objects.len();
    assert_eq!(added.objects.len(), k + n);
    assert_eq!(prior.objects, added.objects[..k]);
    assert_eq!(
        result["ids"],
        serde_json::json!(added.objects[k..]
            .iter()
            .map(|r| r.serial)
            .collect::<Vec<_>>())
    );
    assert!(added.objects[k..].iter().all(|r| r.id == "dragon_egg"));
    assert!(after
        .objects
        .iter()
        .eq(added.objects.iter().filter(|o| !gone.contains(&o.serial))));
    assert_eq!(after.rooms, prior.rooms);
    assert_eq!(final_save == raw, n == 1);
    let verified = super::save_project::archive::slot::session::placement::reopen(child).unwrap();
    assert_eq!(verified["project"]["removed"], result["removed"]);
    assert_eq!(verified["project"]["original_restored"], n == 1);
    assert_eq!(verified["project"]["retained"], after.objects.len());
    eprintln!(
        "slot6 objects {} -> {} -> {}, original restored={} stock={} technologies={}",
        k,
        added.objects.len(),
        after.objects.len(),
        final_save == raw,
        verified["project"]["stock"],
        verified["project"]["technologies"]
    );
    assert_eq!(
        fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Requires a local slot6 containing a compatible dragon egg and a free top left cell. Isolated WebView2 only."]
fn desktop_single_added_removal() {
    added_removal_desktop(1);
}

#[test]
#[ignore = "Requires a local slot6 containing a compatible dragon egg and free top left cells. Isolated WebView2 only."]
fn desktop_partial_added_removal() {
    added_removal_desktop(4);
}

#[test]
#[ignore = "Batch layouts from an isolated disk world only. Run by itself"]
fn desktop_saved_layout() {
    let profile = isolated_profile();
    let sources = disk_map_fingerprints();
    let script = concat!(
        "window.__diskOnly=true;\n",
        include_str!("../../tests/desktop_object_layout.js")
    );
    let result = run_desktop(&profile, script);
    assert_eq!(result["layouts"], serde_json::json!([1, 4]));
    assert_eq!(disk_map_fingerprints(), sources);
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Requires an open read-only world. Temporary profile, no save roots. Run by itself"]
fn desktop_gold_session() {
    use serde_json::json;
    use std::fs;
    let profile = tempfile::tempdir().unwrap();
    ISOLATED_SAVES.set(Vec::new()).unwrap();
    let path = profile.path().join("config/user_data.json");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let damaged = json!({"mode":"floor","floor":-1});
    let original = json!({"other":42,"gold_economy_presets":{"异常样本":damaged}});
    fs::write(&path, original.to_string()).unwrap();
    let result = run_desktop(
        &profile,
        include_str!("../../tests/desktop_gold_session.js"),
    );
    let minimum_checks = if result["build"].as_u64() == Some(27501645) {
        31
    } else {
        46
    };
    assert!(result["checks"].as_u64().unwrap() >= minimum_checks);
    let config: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let rule = json!({"mode":"floor","floor":0,"ceiling":900,"fixed":null});
    assert_eq!(
        config,
        json!({"other":42,"gold_economy_presets":{
            "异常样本":damaged, "本地甲":rule, "本地丙":rule
        }})
    );
    assert!(!profile.path().join("slot_sessions").exists());
}

#[test]
#[ignore = "Player launcher routing in an isolated local profile. Run alone."]
pub(super) fn desktop_feature_scope() {
    let profile = tempfile::tempdir().unwrap();
    ISOLATED_SAVES.set(Vec::new()).unwrap();
    let result = run_desktop(&profile, include_str!("../../tests/desktop_feature_scope.js"));
    let catalog: serde_json::Value = serde_json::from_str(super::PLAYER_FEATURES).unwrap();
    assert_eq!(result["entries"], catalog["features"].as_array().unwrap().len());
    assert!(!profile.path().join("reports").exists());
    assert!(!profile.path().join("slot_sessions").exists());
    assert_eq!(std::fs::read(profile.path().join("config/user_data.json")).unwrap(), b"{}");
}

#[test]
#[ignore = "Opt-in isolated WebView2 test. Run by itself"]
fn desktop_update_rehearsal() {
    let profile = tempfile::tempdir().unwrap();
    run_desktop(
        &profile,
        include_str!("../../tests/desktop_update_rehearsal.js"),
    );
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Read actual non-map pages and IPC in a loaded world. Run in a standalone process."]
fn desktop_nonmap_check() {
    let profile = isolated_profile();
    let result = run_desktop(&profile, include_str!("../../tests/desktop_nonmap_check.js"));
    assert_eq!(result["pid"], ctw_memory::find_pid(super::GAME_EXE).unwrap());
    assert_eq!(result["calls"]["basics"][0], true);
    assert_eq!(result["calls"]["xp_control_state"][0], true);
    assert_eq!(result["calls"].as_object().unwrap().len(),39);
    assert_eq!(result["pages"].as_object().unwrap().len(),25);
    let effects = result["switches"].as_array().unwrap();
    assert_eq!(effects.len(), 9);
    for key in ["infinite_items", "infinite_mana", "instant_tech", "mega_xp",
        "infinite_health", "no_hunger", "fast_climb", "portal_mana", "reveal_map"] {
        assert!(effects.iter().any(|entry| entry == key), "missing {key}");
    }
    if result["build"] == ctw_memory::STEAM_27594712 {
        for picker in ["slotPicker", "spawnPicker"] {
            let fields = result[picker].as_array().expect("personal skill picker");
            assert_eq!(fields[0], 3);
            assert_eq!(fields[1], 15);
            assert_eq!(fields[fields.len()-3], "native");
            assert_eq!(fields[fields.len()-2], true);
            assert_eq!(fields[fields.len()-1], true);
        }
    }
    assert_eq!(result["catalog"],71);
    assert_eq!(result["baseline"][0],true);
    assert_eq!(result["library"],serde_json::json!([true,true,4]));
    assert_eq!(result["products"], result["calls"]["procurement_catalog"][1]);
    assert_eq!(result["options"], result["priced"]);
    assert_eq!(result["selectedWood"],"wood");
    assert!(!crate::MAP_WRITE_ENABLED.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
#[ignore = "Requires a supported read-only Steam build, an open world, synced frontend and WebView2"]
fn desktop_live_read_only() {
    let status = super::connection_status();
    assert!(status.connected);
    assert!(ctw_memory::supports_steam_read(status.read_only_build));
    let profile = tempfile::tempdir().unwrap();
    let reports = profile.path().join("reports");
    let test_config = profile.path().join("config/user_data.json");
    let result = run_desktop(&profile, include_str!("../../tests/desktop_read_only.js"));
    assert_eq!(result["pid"].as_u64(), status.pid.map(u64::from));
    let staged = std::fs::read(profile.path().join("config/pandora_queue_v1.json")).unwrap();
    let queue: serde_json::Value = serde_json::from_slice(&staged).unwrap();
    assert_eq!(queue["keys"], result["localPlan"]);
    assert_eq!(queue["keys"].as_array().unwrap().len(), 2);
    assert_eq!(std::fs::read(test_config).unwrap(), b"{}");
    let diagnostic_files = std::fs::read_dir(profile.path().join("diagnostics"))
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect::<Vec<_>>();
    assert_eq!(diagnostic_files.len(), 4);
    for path in diagnostic_files
        .iter()
        .filter(|p| p.extension().is_some_and(|ext| ext == "json"))
    {
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let text = std::fs::read_to_string(path.with_extension("txt")).unwrap();
        assert_eq!(json["connection"]["pid"], result["pid"]);
        assert_eq!(json["fingerprint"]["runtime_read_only"], true);
        assert_eq!(json["doctor"]["ok"], true);
        assert!(text.contains("本局只读") && text.contains("4 / 4 项可读"));
        assert!(text.contains(&format!("金币 {}", json["doctor"]["basics"]["gold"])));
    }
    assert_eq!(
        diagnostic_files
            .iter()
            .filter(|p| p.extension().is_some_and(|ext| ext == "json"))
            .count(),
        2
    );
    assert!(!reports.exists(), "Opening the directory must not export internal reports");
    assert_eq!(result["checks"], result["passed"]);
    assert!(result["passed"].as_u64().unwrap() >= 55);
}

#[test]
#[ignore = "单独运行，当前 Steam 存档，临时配置测试攀爬 1 倍开关并清理"]
fn desktop_rates_current_world() {
    struct Cleanup;
    impl Drop for Cleanup {
        fn drop(&mut self) {
            super::enhancements::dispose_ctw_enhancement_controllers();
        }
    }
    let profile = tempfile::tempdir().unwrap();
    let _cleanup = Cleanup;
    run_desktop(&profile, include_str!("../../tests/desktop_rates.js"));
}

#[test]
#[ignore = "当前 Steam 世界的搬运倍率现场效果检查"]
fn desktop_rate_effect_current_world() {
    struct Cleanup;
    impl Drop for Cleanup {
        fn drop(&mut self) {
            super::enhancements::dispose_ctw_enhancement_controllers();
        }
    }
    let profile = tempfile::tempdir().unwrap();
    let _cleanup = Cleanup;
    let result = run_desktop(&profile, include_str!("../../tests/desktop_rate_effect.js"));
    eprintln!("desktop rate effect: {result}");
}

#[test]
#[ignore = "当前 Steam 世界的矮人背包容量现场写入、读回和恢复"]
fn desktop_backpack_capacity_current_world() {
    let profile = tempfile::tempdir().unwrap();
    let result = run_desktop(
        &profile,
        include_str!("../../tests/desktop_backpack_capacity.js"),
    );
    eprintln!("desktop backpack capacity: {result}");
}

#[test]
#[ignore = "当前 Steam 世界的商店价格与每包数量现场写入、读回和恢复"]
fn desktop_shop_entry_current_world() {
    let profile = tempfile::tempdir().unwrap();
    let result = run_desktop(&profile, include_str!("../../tests/desktop_shop_entry.js"));
    eprintln!("desktop shop entry: {result}");
}

#[test]
#[ignore = "当前 Steam 世界的商店目录原生 order 与分类现场检查"]
fn desktop_shop_catalog_order_current_world() {
    let profile = tempfile::tempdir().unwrap();
    let result = run_desktop(
        &profile,
        include_str!("../../tests/desktop_shop_catalog_order.js"),
    );
    eprintln!("desktop shop catalog order: {result}");
}

#[test]
#[ignore = "当前 Steam 世界的时间快捷键和拖拽端到端自检"]
fn desktop_clock_controls_current_world() {
    let profile = tempfile::tempdir().unwrap();
    run_desktop(
        &profile,
        include_str!("../../tests/desktop_clock_controls.js"),
    );
}

/// Distinguish a stable roster from changes between IPC reads. A changing
/// count isn't itself a failed read. Only compare equal, complete observations.
#[test]
#[ignore = "Requires a supported read-only Steam build and a loaded world, read only"]
fn current_world_read_consistency() {
    let status = super::connection_status();
    assert!(status.connected);
    assert!(ctw_memory::supports_steam_read(status.read_only_build));
    let mut stable = 0;
    let mut stock_matches = 0;
    let mut previous = None;
    for i in 1..=5 {
        let before = super::get_compatibility_doctor();
        let roster = super::read_dwarves();
        let points = super::map_dwarf_markers();
        let items = super::read_items();
        let after = super::get_compatibility_doctor();
        assert!(roster.ok && items.ok);
        assert_eq!(roster.pid, status.pid);
        assert_eq!(items.pid, status.pid);
        assert_eq!(points["pid"].as_u64(), status.pid.map(u64::from));
        assert_eq!(points["ok"], true);
        assert_eq!(roster.dwarves.len(), roster.count);
        assert_eq!(items.items.len(), items.slots);
        assert_eq!(
            items.items.iter().filter(|r| r.qty > 0).count(),
            items.stocked
        );
        assert!(items.items.iter().all(|r| r.qty >= 0));
        for doctor in [&before, &after] {
            assert_eq!(doctor["checked_pid"].as_u64(), status.pid.map(u64::from));
            assert_eq!(doctor["ok"], true, "{:?}", doctor["errors"]);
            assert!(doctor["sample"]["map_key"].is_string());
        }
        let a = &before["sample"];
        let b = &after["sample"];
        assert_eq!(a["map_key"], b["map_key"]);
        if let Some(prev) = previous.as_ref() {
            assert_eq!(prev, &b["map_key"]);
        }
        previous = Some(b["map_key"].clone());
        let live = &b["roster"];
        let counts = &b["inventory"];
        let roster_ids = roster
            .dwarves
            .iter()
            .map(|d| d.address.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        let point_ids = points["dwarves"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["address"].as_str().unwrap())
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(roster_ids.len(), roster.count);
        assert_eq!(points["count"], point_ids.len());
        eprintln!("consistency #{i}: {} -> {} -> {} roster, {} skipped, {} points, {} outside, {}/{}/{} stocked of {}",
            a["roster"]["confirmed"],roster.count,live["confirmed"],roster.skipped,points["count"],points["outside_map"],
            a["inventory"]["stocked"],items.stocked,counts["stocked"],items.slots);
        if a["roster"] == *live
            && live["confirmed"] == roster.count
            && points["confirmed"] == roster.count
        {
            assert_eq!(roster.skipped, 0);
            assert_eq!(points["skipped"], 0);
            assert_eq!(live["entries"], roster.count);
            assert_eq!(live["on_map"], points["count"]);
            assert!(point_ids.is_subset(&roster_ids));
            assert_eq!(points["outside_map"], roster.count - point_ids.len());
            stable += 1;
        }
        if a["inventory"] == *counts
            && counts["stocked"] == items.stocked
            && counts["slots"] == items.slots
        {
            stock_matches += 1;
        }
    }
    eprintln!("consistency: {stable}/5 roster checks, {stock_matches}/5 inventory checks");
    assert!(stable > 0 && stock_matches > 0, "没有取得可比较的稳定读数");
}

#[test]
#[ignore = "Requires the current Primal Craft / Wonderwood installation and a loaded world, read only"]
fn desktop_recipe_labels() {
    let profile = tempfile::tempdir().unwrap();
    run_desktop(
        &profile,
        include_str!("../../tests/desktop_recipe_labels.js"),
    );
}

/// Confirm that the live inventory uses the game's localized resource names
/// when they are available, instead of displaying every runtime ID verbatim.
#[test]
#[ignore = "Requires a supported Steam build and a loaded world, read only"]
fn current_world_inventory_localization() {
    let items = super::read_items();
    assert!(items.ok);
    let translated = items
        .items
        .iter()
        .filter(|row| super::resource_catalog::has_chinese(&row.name_cn))
        .count();
    let samples = items
        .items
        .iter()
        .filter(|row| super::resource_catalog::has_chinese(&row.name_cn))
        .take(8)
        .map(|row| format!("{}={}", row.name_en, row.name_cn))
        .collect::<Vec<_>>();
    let missing = items
        .items
        .iter()
        .filter(|row| !super::resource_catalog::has_chinese(&row.name_cn))
        .take(20)
        .map(|row| row.name_en.clone())
        .collect::<Vec<_>>();
    eprintln!(
        "inventory localization: {translated}/{} translated, samples={samples:?}, missing={missing:?}",
        items.items.len(),
    );
    assert!(translated > 0, "当前目录未提供任何中文名称");
}

#[test]
#[ignore = "Requires a supported Steam build and a loaded world, read only"]
fn current_world_hidden_resource_localization() {
    let view = super::get_hidden_resources();
    assert_eq!(view["ok"], true, "{}", view["error"]);
    let rows = view["rows"].as_array().expect("隐藏资源行不是数组");
    let translated = rows
        .iter()
        .filter(|row| {
            row["name"]
                .as_str()
                .is_some_and(super::resource_catalog::has_chinese)
        })
        .count();
    let samples = rows
        .iter()
        .filter(|row| {
            row["name"]
                .as_str()
                .is_some_and(super::resource_catalog::has_chinese)
        })
        .take(8)
        .map(|row| format!("{}={}", row["id"], row["name"]))
        .collect::<Vec<_>>();
    eprintln!(
        "hidden localization: {translated}/{} translated, samples={samples:?}",
        rows.len()
    );
    assert!(translated > 0, "隐藏资源没有中文名称");
}

#[test]
#[ignore = "Requires a supported Steam installation, read only"]
fn current_recipe_catalog_localization() {
    let view = super::get_recipe_editor_catalog();
    assert_eq!(view["ok"], true, "{}", view["error"]);
    let rows = view["recipes"].as_array().expect("配方目录不是数组");
    let translated = rows
        .iter()
        .filter(|row| {
            row["name"]
                .as_str()
                .is_some_and(super::resource_catalog::has_chinese)
        })
        .count();
    let samples = rows
        .iter()
        .filter(|row| {
            row["name"]
                .as_str()
                .is_some_and(super::resource_catalog::has_chinese)
        })
        .take(8)
        .map(|row| format!("{}={}", row["id"], row["name"]))
        .collect::<Vec<_>>();
    eprintln!(
        "recipe localization: {translated}/{} translated, samples={samples:?}",
        rows.len()
    );
    assert!(translated > 0, "配方目录没有中文名称");
}

#[test]
#[ignore = "Requires the current game installation, read only"]
fn current_tech_recipe_localization() {
    let view = super::get_tech_definitions();
    assert_eq!(view["ok"], true, "{}", view["error"]);
    let nodes = view["trees"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|tree| tree["nodes"].as_array().into_iter().flatten());
    let recipes = nodes
        .flat_map(|node| node["recipes"].as_array().into_iter().flatten())
        .collect::<Vec<_>>();
    let translated = recipes
        .iter()
        .filter(|row| row["title"].as_str().is_some_and(super::resource_catalog::has_chinese))
        .count();
    let missing = recipes
        .iter()
        .filter(|row| !row["title"].as_str().is_some_and(super::resource_catalog::has_chinese))
        .map(|row| (&row["id"], &row["title"]))
        .collect::<Vec<_>>();
    eprintln!(
        "tech recipe localization: {translated}/{} translated, missing={missing:?}",
        recipes.len()
    );
    assert!(translated > 0, "科技关联配方没有中文名称");
    assert_eq!(translated, recipes.len(), "科技关联配方仍有未翻译项");
}

/// Inspect all currently listed workers without assuming that the first
/// worker is the one carrying items. Never treat a missing response as empty.
#[test]
#[ignore = "Requires a supported read-only Steam build with a populated world, read only"]
fn current_world_dwarf_details() {
    let status = super::connection_status();
    assert!(status.connected);
    assert!(ctw_memory::supports_steam_read(status.read_only_build));
    let roster = super::read_dwarves();
    assert!(roster.ok && roster.count > 0);
    assert_eq!(roster.pid, status.pid);
    assert_eq!(roster.skipped, 0);
    let mut carried = 0;
    let mut pack_count = 0;
    let mut names = 0;
    let mut total_skills = 0;
    let mut equipped = 0;
    for row in &roster.dwarves {
        let skills = super::read_dwarf_skills(row.address.clone());
        let equipment = super::read_dwarf_equipment(row.address.clone());
        let pack = super::get_dwarf_backpack(row.index);
        for result in [&skills, &equipment, &pack] {
            assert_eq!(
                result["ok"], true,
                "worker {}: {}",
                row.index, result["error"]
            );
            assert_eq!(result["pid"].as_u64(), status.pid.map(u64::from));
            assert_eq!(result["address"], row.address);
            assert_eq!(result["idx"], row.index);
            assert_eq!(result["native_name"], row.native_name);
            assert_eq!(result["gender"], row.gender);
        }
        let values = skills["skills"].as_array().unwrap();
        total_skills += values.len();
        let mut ids = std::collections::BTreeSet::new();
        for skill in values {
            let id = skill["id"].as_str().unwrap();
            assert!(!id.is_empty() && ids.insert(id));
            assert!(skill["value"].as_f64().is_some_and(|v| v.is_finite()));
        }
        let slots = equipment["slots"].as_array().unwrap();
        assert_eq!(slots.len(), 8);
        let mut keys = std::collections::BTreeSet::new();
        for slot in slots {
            assert!(keys.insert(slot["key"].as_str().unwrap()));
            let id = slot["value"].as_i64().unwrap();
            assert!(
                id >= -1,
                "worker {} slot {} value {id}",
                row.index,
                slot["key"]
            );
            equipped += usize::from(id >= 0);
        }
        let contents = pack["items"].as_array().unwrap();
        assert_eq!(pack["count"], contents.len());
        assert_eq!(pack["capacity"], pack["base_capacity"]);
        pack_count += usize::from(!contents.is_empty());
        carried += contents.len();
        for item in contents {
            assert!(item["id"].is_i64());
            assert!(item["name"].as_str().is_some_and(|n| !n.is_empty()));
            names += usize::from(item["name_en"].as_str().is_some_and(|n| !n.is_empty()));
        }
    }
    eprintln!("worker details: {} workers, {total_skills} skills, {equipped}/{} equipped, {pack_count} nonempty backpacks, {names}/{carried} labeled items",
        roster.count, roster.count * 8);
}

/// Read the currently adapted scenario pages in one process. This stays
/// ignored because it requires the running game, but it is the narrow live
/// acceptance path for the newest read-only build.
#[test]
#[ignore = "Requires a loaded supported Steam world, read only"]
fn current_world_scenario_reads() {
    let status = super::connection_status();
    assert!(status.connected);
    assert_eq!(status.read_only_build, Some(ctw_memory::STEAM_27501645));

    let weather = super::get_environment_state();
    let waves = super::read_monsters_waves().expect("读取红门状态失败");
    let quests = super::live_quests::get_live_quest_log();
    let fields = super::world_activity::fields::get_live_world_fields();
    let objects = super::world_objects::scan_map_world_objects(Some(false));

    eprintln!(
        "scenario build={} weather_ok={} wave_countdown={:?} quests_ok={} fields_ok={} objects={}/{}",
        status.read_only_build.unwrap_or_default(),
        weather["ok"],
        waves["countdown"],
        quests["ok"],
        fields["ok"],
        objects["count"],
        objects["raw_count"]
    );
    assert_eq!(weather["read_only"], true);
    assert_eq!(waves["read_only"], true);
    assert_eq!(quests["read_only"], true);
    assert_eq!(fields["read_only"], true);
    assert_eq!(objects["ok"], true, "{}", objects["error"]);
    assert_eq!(objects["state"], "verified");
    assert_eq!(objects["read_only"], true);
    assert_eq!(objects["build"], ctw_memory::STEAM_27501645);
    assert_eq!(objects["identity_state"], "verified");
    assert_eq!(
        objects["identity_fields"],
        serde_json::json!(["address", "id", "col", "row"])
    );
    assert_eq!(objects["unreadable_objects"], 0);
    assert!(objects["raw_count"].as_u64().unwrap_or(0) > 0);
    assert!(objects["entities"]
        .as_array()
        .unwrap()
        .iter()
        .all(|object| {
            object["confidence"] == "verified"
                && object["identity_evidence"] == "address+id+anchor"
                && object["address"]
                    .as_str()
                    .is_some_and(|address| address.starts_with("0x"))
        }));
}

#[test]
#[ignore = "Requires local V1 save, synced frontend and WebView2. Run this test by itself"]
fn desktop_map_copy() {
    use super::save_snapshots::digest;
    use std::fs;
    let profile = isolated_profile();
    let before = disk_map_fingerprints();
    assert!(!before.is_empty());
    let result = run_desktop(&profile, include_str!("../../tests/desktop_map_copy.js"));
    assert_eq!(disk_map_fingerprints(), before);
    assert_eq!(
        fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
    let folders = fs::read_dir(profile.path().join("map_copies"))
        .unwrap()
        .map(|f| f.unwrap().path())
        .collect::<Vec<_>>();
    let secondary = result.get("secondary");
    assert_eq!(folders.len(), 3 + usize::from(secondary.is_some()));
    let mut secondary_checks = 0;
    let mut copies = 0;
    let mut cleared = 0;
    for dir in folders {
        let project: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join("map-project.json")).unwrap()).unwrap();
        assert_eq!(
            dir.join("original").is_dir(),
            project["candidate_sha256"] == result["copy"]
        );
        if let Some(other) = secondary.filter(|other| other["source"] == project["source_sha256"]) {
            secondary_checks += 1;
            assert_eq!(project["file"], "game2.sav");
            assert_eq!(project["candidate_sha256"], other["copy"]);
            let old = before
                .iter()
                .find(|(_, h)| other["source"] == **h)
                .unwrap()
                .0;
            let original = fs::read(old).unwrap();
            let file = fs::read(dir.join("game2.sav")).unwrap();
            assert_eq!(digest(&file), other["copy"]);
            let (map, mut env) = ctw_structure::save_map::decode_environment(&original).unwrap();
            env.explored[0] ^= 1;
            env.water[0] = if env.water[0] == 159 { 0 } else { 159 };
            assert_eq!(
                ctw_structure::save_map::decode_copy_environment(&original, &file).unwrap(),
                (map, env)
            );
            assert_eq!(
                original.iter().zip(&file).filter(|(a, b)| a != b).count(),
                2
            );
            assert_eq!(
                ctw_structure::quest_log::parse(&original).unwrap(),
                ctw_structure::quest_log::parse(&file).unwrap()
            );
            continue;
        }
        assert_eq!(project["source_sha256"], result["source"]);
        assert!(project.get("profile").is_none());
        let save = dir.join(project["file"].as_str().unwrap());
        if project["candidate_sha256"] == result["empty"] {
            cleared += 1;
            let original = before
                .iter()
                .find(|(_, hash)| result["source"] == **hash)
                .unwrap()
                .0;
            let old = fs::read(original).unwrap();
            let bytes = fs::read(&save).unwrap();
            assert_eq!(digest(&bytes), result["empty"]);
            let (before_map, before_env) =
                ctw_structure::save_map::decode_environment(&old).unwrap();
            let (after_map, after_env) =
                ctw_structure::save_map::decode_copy_environment(&old, &bytes).unwrap();
            assert_eq!(before_map.names, after_map.names);
            assert_eq!(before_env, after_env);
            assert_eq!(
                project["retained_unused_ids"].as_array().unwrap().len(),
                after_map.names.len()
            );
            assert!(after_map.tiles.iter().all(|t| *t == (u16::MAX, u16::MAX)));
            assert_eq!(
                ctw_structure::quest_log::parse(&old).unwrap(),
                ctw_structure::quest_log::parse(&bytes).unwrap()
            );
        } else if project["steps"].as_array().unwrap().len() == 2 {
            assert!(!save.exists());
            assert_eq!(project["inner"], result["inner"]);
        } else {
            copies += 1;
            assert_eq!(project["candidate_sha256"], result["copy"]);
            let bytes = fs::read(save).unwrap();
            assert_eq!(digest(&bytes), result["copy"]);
            let original = before
                .iter()
                .find(|(_, hash)| result["source"] == **hash)
                .unwrap()
                .0;
            let data = fs::read(original).unwrap();
            let mut expected = ctw_structure::save_map::decode(&data).unwrap();
            assert!(
                fs::read(dir.join("original").join(project["file"].as_str().unwrap())).unwrap()
                    == data
            );
            let i = result["cell"][0].as_u64().unwrap() as usize;
            assert_eq!(result["cell"][1], expected.tiles[i].0);
            expected.tiles[i].0 = u16::MAX;
            assert_eq!(ctw_structure::save_map::decode(&bytes).unwrap(), expected);
            assert_eq!(data.len(), bytes.len());
            assert!((1..=2).contains(&bytes.iter().zip(&data).filter(|(a, b)| a != b).count()));
        }
    }
    assert_eq!(secondary_checks, usize::from(secondary.is_some()));
    assert_eq!(copies, 1);
    assert_eq!(cleared, 1);
}

fn disk_map_fingerprints() -> std::collections::BTreeMap<std::path::PathBuf, String> {
    use super::save_snapshots::digest;
    use std::fs;
    super::save_map::paths(&super::save_roots())
        .into_iter()
        .map(|path| {
            let hash = digest(&fs::read(&path).unwrap());
            (path, hash)
        })
        .collect()
}

#[test]
#[ignore = "Requires the local 20261117 backup, synced frontend and WebView2. Run by itself"]
fn desktop_snapshot_review() {
    let profile = isolated_profile();
    let before = disk_map_fingerprints();
    let result = run_desktop(
        &profile,
        include_str!("../../tests/desktop_snapshot_review.js"),
    );
    assert_eq!(disk_map_fingerprints(), before);
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
    assert!(result["runs"].as_u64().unwrap() >= 1);
    assert_eq!(result["kept"], true);
    let mut output = std::fs::read_dir(profile.path().join("save_projects")).unwrap();
    let folder = output.next().unwrap().unwrap().path();
    assert!(output.next().is_none());
    let archived = super::save_snapshots::review::retained::open(&folder).unwrap();
    assert_eq!(archived["origin_known"], false);
    assert_eq!(archived["restored"], 4);
}

#[test]
#[ignore = "Requires a read-only world with at least two residents, synced frontend and WebView2. Run by itself"]
fn desktop_dwarf_alias() {
    let status = super::connection_status();
    assert!(ctw_memory::supports_steam_read(status.read_only_build));
    let profile = tempfile::tempdir().unwrap();
    let real = super::config_path()
        .unwrap()
        .with_file_name("dwarf_aliases_v1.json");
    let original = std::fs::read(&real).ok();
    let result = run_desktop(&profile, include_str!("../../tests/desktop_dwarf_alias.js"));
    assert_eq!(std::fs::read(real).ok(), original);
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
    let stored = std::fs::read(profile.path().join("config/dwarf_aliases_v1.json")).unwrap();
    let book: serde_json::Value = serde_json::from_slice(&stored).unwrap();
    assert_eq!(book["aliases"], serde_json::json!({}));
    assert!(result["roster"].as_u64().unwrap() >= 2);
}

#[test]
#[ignore = "Uses portable object plans and an isolated WebView2 profile. Run by itself"]
fn desktop_object_archive() {
    let profile = tempfile::tempdir().unwrap();
    let input = super::object_review::archive::tests::sample_documents();
    let script = format!(
        "window.__archiveFiles={input};\n{}",
        include_str!("../../tests/desktop_object_archive.js")
    );
    let result = run_desktop(&profile, &script);
    assert_eq!(result["actions"], 2);
    for name in ["reports", "room_reviews", "map_copies"] {
        assert!(!profile.path().join(name).exists());
    }
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Requires an open read-only world with ordinary anchors and WebView2. Run by itself"]
fn desktop_object_review() {
    let profile = tempfile::tempdir().unwrap();
    let result = run_desktop(
        &profile,
        include_str!("../../tests/desktop_object_review.js"),
    );
    let reports = std::fs::read_dir(profile.path().join("reports"))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(reports.len(), 2);
    let mut actions = std::collections::BTreeSet::new();
    for f in reports {
        let bytes = std::fs::read_to_string(f.path()).unwrap();
        assert!(
            !bytes.contains("address") && !bytes.contains("signature") && !bytes.contains("pid")
        );
        let d: serde_json::Value = serde_json::from_str(&bytes).unwrap();
        assert_eq!(d["read_only"], true);
        assert_eq!(d["executed"], false);
        let n = d["before"].as_array().unwrap().len();
        assert_eq!(n as u64, result["anchors"].as_u64().unwrap());
        assert_eq!(d["format"], "ctw-object-review/2");
        let width = d["width"].as_u64().unwrap() as usize;
        let height = d["height"].as_u64().unwrap() as usize;
        let test_world = ctw_structure::room_review::World {
            width,
            height,
            materials: Default::default(),
            tiles: vec![(u16::MAX, u16::MAX); width * height],
            objects: serde_json::from_value(d["before"].clone()).unwrap(),
        };
        let later = super::room_history::generation::sample_world(
            test_world,
            d["captured_ms"].as_u64().unwrap() + 1,
        );
        let archive = super::object_review::archive::compare_object_archive(bytes, later);
        assert_eq!(archive["ok"], true, "{archive}");
        assert_eq!(archive["check"]["unchanged"], 1);
        assert_eq!(archive["check"]["protected_loss"], 0);
        assert_eq!(archive["check"]["protected_gain"], 0);
        let p = &d["projection"];
        let action = p["action"]["kind"].as_str().unwrap();
        assert_eq!(
            p["expected"].as_array().unwrap().len(),
            if action == "copy" { n + 1 } else { n - 1 }
        );
        actions.insert(action.to_owned());
    }
    assert_eq!(actions.len(), 2);
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Requires an open read-only world with a matched room and WebView2. Run by itself"]
fn desktop_room_review() {
    let profile = tempfile::tempdir().unwrap();
    let result = run_desktop(&profile, include_str!("../../tests/desktop_room_review.js"));
    let files = std::fs::read_dir(profile.path().join("room_reviews"))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(files.len(), 1);
    let doc = std::fs::read_to_string(files[0].path()).unwrap();
    for key in [
        "address",
        "instance_key",
        "pid",
        "signature",
        "token",
        "review_key",
        "path",
        "record_index",
    ] {
        assert!(!doc.contains(&format!("\"{key}\"")));
    }
    let imported = super::room_history::compare_room_baseline(None, Some(doc.clone()));
    assert_eq!(imported["ok"], true, "{:?}", imported["error"]);
    assert_eq!(imported["same_world_confirmed"], false);
    assert_eq!(imported["can_delete"], false);
    assert_eq!(imported["changes"]["unchanged"], result["layers"]);
    assert_eq!(imported["info"]["objects"], result["objects"]);
    assert_eq!(
        imported["changes"]["matched_objects"]
            .as_array()
            .unwrap()
            .len() as u64,
        result["objects"].as_u64().unwrap()
    );
    let mut damaged: serde_json::Value = serde_json::from_str(&doc).unwrap();
    damaged["baseline"]["label"] = serde_json::json!("other.map");
    let rejected = super::room_history::compare_room_baseline(None, Some(damaged.to_string()));
    assert_eq!(rejected["ok"], false);
    let old = super::room_history::compare_room_baseline(Some("stale".into()), None);
    assert_eq!(old["ok"], false);
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Requires a loaded read-only world, an inventory save and WebView2. Run by itself"]
fn desktop_inventory_copy() {
    let profile = isolated_profile();
    let out = run_desktop(
        &profile,
        include_str!("../../tests/desktop_inventory_copy.js"),
    );
    let dirs = std::fs::read_dir(profile.path().join("inventory_copies"))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(dirs.len(), 1);
    let dir = dirs[0].path();
    let plan: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("inventory-project.json")).unwrap())
            .unwrap();
    assert_eq!(plan["source_sha256"], out["source"]);
    assert_eq!(plan["total"], out["total"]);
    let mut bytes = std::fs::read(dir.join(plan["file"].as_str().unwrap())).unwrap();
    assert_eq!(plan["copy_sha256"], super::save_snapshots::digest(&bytes));
    let rows = super::save_table(&bytes, false).unwrap();
    let mut ids = out["ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_ascii_lowercase())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(plan["entries"].as_array().unwrap().len(), 2);
    for entry in plan["entries"].as_array().unwrap() {
        let id = entry["id"].as_str().unwrap();
        assert!(ids.remove(&id.to_ascii_lowercase()));
        let r = rows.iter().find(|r| r.id == id).unwrap();
        let before = entry["before"].as_i64().unwrap();
        assert_eq!(r.value, before + 2);
        bytes[r.payload..r.payload + 4].copy_from_slice(&(before as i32).to_le_bytes());
    }
    assert!(ids.is_empty());
    assert_eq!(out["source"], super::save_snapshots::digest(&bytes));
    assert!(
        std::fs::read(dir.join("original").join(plan["file"].as_str().unwrap())).unwrap() == bytes
    );
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Requires an open read-only world with known resident skills and WebView2. Run by itself"]
fn desktop_resident_plan() {
    let profile = isolated_profile();
    let result = run_desktop(
        &profile,
        concat!(
            include_str!("../../tests/desktop_trial_flow.js"),
            "\n",
            include_str!("../../tests/desktop_resident_plan.js")
        ),
    );
    let exports = std::fs::read_dir(profile.path().join("resident_plans"))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(exports.len(), 1);
    let text = std::fs::read_to_string(exports[0].path()).unwrap();
    for field in [
        "pid",
        "address",
        "native_name",
        "name_key",
        "stamp",
        "record",
        "revision",
        "idx",
    ] {
        assert!(!text.contains(&format!("\"{field}\"")));
    }
    let roster = super::read_dwarves();
    let key = roster.dwarves[0].name_key.clone().unwrap();
    let current = super::resident_plan::read_resident_plan(key.clone());
    assert_eq!(current["ok"], true);
    assert_eq!(
        current["frame"]["items"].as_object().unwrap().len() as u64,
        result["catalog"].as_u64().unwrap()
    );
    let compare = super::resident_plan::preview_resident_plan(
        key.clone(),
        current["stamp"].as_str().unwrap().to_owned(),
        None,
        Some(text.clone()),
    );
    assert_eq!(compare["ok"], true, "{:?}", compare["error"]);
    assert_eq!(compare["executed"], false);
    assert_eq!(compare["changes"].as_array().unwrap().len(), 3);
    let bad = super::resident_plan::preview_resident_plan(key, "stale".into(), None, Some(text));
    assert_eq!(bad["ok"], false);
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Requires a populated read-only world and WebView2. Run by itself"]
fn desktop_arrival_roster() {
    let result = super::population_plan::get_arrival_roster();
    assert_eq!(result["ok"], true);
    assert!(result["count"].as_u64().unwrap() > 0);
    assert_eq!(result["read_only"], true);
    assert!(result.get("target").is_none() && result.get("current_limit").is_none());
    eprintln!("desktop test: {}", serde_json::json!({"ok": true, "checks": 4}));
}

#[test]
#[ignore = "Requires local saves, Levels and WebView2. Run by itself"]
fn desktop_room_survey() {
    use super::save_structures::generation::added::tests::{example, install_prior, selected};
    let profile = isolated_profile();
    let original = disk_map_fingerprints();
    let levels = super::local_data::file_root().unwrap().join("Levels");
    let (path, source, sample) = original
        .keys()
        .find_map(|path| {
            let source = selected(path);
            let sample = example(&source, &std::fs::read(path).unwrap(), &levels)?;
            Some((path, source, sample))
        })
        .expect("需要一份能重建早期状态的隔离文件");
    install_prior(profile.path(), path, &sample);
    let before = fixture_hashes();
    let setup = serde_json::json!({"source":source,"room":sample.index,
        "serial":sample.header["serials"][0],"cells":sample.cells,
        "total":original.len(),"prior":super::save_snapshots::digest(&sample.prior)});
    let script = format!(
        "window.__surveySample={setup};\n{}",
        include_str!("../../tests/desktop_room_survey.js")
    );
    let result = run_desktop(&profile, &script);
    assert_eq!(result["serial"], setup["serial"]);
    assert_eq!(result["total"], setup["total"]);
    assert_eq!(before, fixture_hashes());
}

#[test]
#[ignore = "Requires local saves, Levels and WebView2. Run by itself"]
fn desktop_added_room_copy() {
    use super::save_structures::generation::added::tests::{example, install_prior, selected};
    let profile = isolated_profile();
    let original = disk_map_fingerprints();
    let levels = super::local_data::file_root().unwrap().join("Levels");
    let (path, source, sample) = original
        .keys()
        .find_map(|path| {
            let source = selected(path);
            let sample = example(&source, &std::fs::read(path).unwrap(), &levels)?;
            Some((path, source, sample))
        })
        .expect("需要一份能重建早期状态的隔离文件");
    install_prior(profile.path(), path, &sample);
    let setup = serde_json::json!({"source":source,"room":sample.index,
        "serial":sample.header["serials"][0],"cells":sample.cells});
    let script = format!(
        "window.__addedSample={setup};\n{}",
        include_str!("../../tests/desktop_added_room_copy.js")
    );
    let result = run_desktop(&profile, &script);
    assert_eq!(result["serial"], setup["serial"]);
    let dir = profile.path().join("added_room_copies");
    let mut entries = std::fs::read_dir(&dir).unwrap();
    let selected_dir = entries.next().unwrap().unwrap().path();
    assert!(entries.next().is_none());
    let plan: serde_json::Value =
        serde_json::from_slice(&std::fs::read(selected_dir.join("added-room.json")).unwrap())
            .unwrap();
    assert_eq!(plan["cells"], sample.cells);
    assert_eq!(plan["serials"], sample.header["serials"]);
    assert_eq!(plan["can_delete"], false);
    assert_eq!(plan["ownership_confirmed"], false);
    assert_eq!(
        plan["copy_sha256"],
        super::save_snapshots::digest(&sample.prior)
    );
    assert!(sample.prior == std::fs::read(selected_dir.join(&source.file)).unwrap());
    assert!(
        sample.prior == std::fs::read(selected_dir.join("earlier").join(&source.file)).unwrap()
    );
    assert!(
        std::fs::read(path).unwrap()
            == std::fs::read(selected_dir.join("original").join(&source.file)).unwrap()
    );
    assert!(super::save_project::archive::rebuilt_copy(&selected_dir).unwrap() == sample.prior);
    let mut copies = std::fs::read_dir(profile.path().join("save_projects")).unwrap();
    let archived = copies.next().unwrap().unwrap().path();
    assert!(copies.next().is_none());
    assert!(super::save_project::archive::rebuilt_copy(&archived).unwrap() == sample.prior);
    assert_eq!(
        std::fs::read(archived.join("plan/added-room.json")).unwrap(),
        std::fs::read(selected_dir.join("added-room.json")).unwrap()
    );
    assert!(
        std::fs::read(archived.join("plan/earlier").join(&source.file)).unwrap() == sample.prior
    );
    let sessions = profile.path().join("slot_sessions");
    let session = std::fs::read_dir(sessions)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let saved = session
        .join("working")
        .join(&source.slot)
        .join(&source.file);
    assert!(std::fs::read(saved).unwrap() == std::fs::read(path).unwrap());
    assert_eq!(disk_map_fingerprints(), original);
}

#[test]
#[ignore = "Requires an isolated exact portal/grotto intersection, Levels and WebView2. Run by itself"]
fn desktop_grotto_reopen() {
    use std::fmt::Write;
    let profile = isolated_profile();
    let before = fixture_hashes();
    let dir = profile.path().join("save_projects");
    std::fs::create_dir(&dir).unwrap();
    let (info, later) = super::save_project::room::desktop_files(&dir);
    let mut script = format!("window.__grotto={info};window.__fixtureBytes='");
    for byte in later {
        write!(script, "{byte:02x}").unwrap();
    }
    script.push_str("';\n");
    script.push_str(include_str!("../../tests/desktop_grotto_reopen.js"));
    let result = run_desktop(&profile, &script);
    assert_eq!(result["retained"], info["count"]);
    assert_eq!(before, fixture_hashes());
}

#[test]
#[ignore = "Requires local saves, Levels and WebView2. Run by itself"]
fn desktop_save_structures() {
    let profile = isolated_profile();
    let before = disk_map_fingerprints();
    let sample =
        super::save_structures::plan::tests::desktop_fixture(before.keys().next().unwrap());
    let script = format!(
        "window.__diskPlan={sample};\n{}\n{}",
        include_str!("../../tests/desktop_trial_flow.js"),
        include_str!("../../tests/desktop_save_structures.js")
    );
    let result = run_desktop(&profile, &script);
    assert_eq!(result["imported"], true);
    let proof = &result["layerCopy"];
    let raw_path = before
        .iter()
        .find(|(_, hash)| proof["sha"] == hash.as_str())
        .unwrap()
        .0;
    let raw = std::fs::read(raw_path).unwrap();
    let dirs = std::fs::read_dir(profile.path().join("map_copies"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect::<Vec<_>>();
    assert_eq!(dirs.len(), 1);
    let doc: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dirs[0].join("map-project.json")).unwrap()).unwrap();
    let file = doc["file"].as_str().unwrap();
    let copy = std::fs::read(dirs[0].join(file)).unwrap();
    assert_eq!(proof["hash"], super::save_snapshots::digest(&copy));
    assert_eq!(doc["cells"], proof["cells"]);
    assert_eq!(
        doc["clear_segments"],
        doc["steps"].as_array().unwrap().len()
    );
    assert_eq!(doc["room_source"]["template_key"], proof["key"]);
    assert_eq!(doc["room_source"]["scope"], "both");
    assert_eq!(doc["room_source"].as_object().unwrap().len(), 2);
    assert_eq!(
        super::map_copy::recover_project(&raw, file, proof["sha"].as_str().unwrap(), &doc).unwrap(),
        copy
    );
    assert_eq!(
        ctw_structure::save_objects::decode(&raw).unwrap().1,
        ctw_structure::save_objects::decode_derived(&raw, &copy).unwrap()
    );
    let mut saved = 0;
    for item in std::fs::read_dir(profile.path().join("reports")).unwrap() {
        let text = std::fs::read_to_string(item.unwrap().path()).unwrap();
        let p = super::save_structures::plan::Plan::parse(&text).unwrap();
        assert!(before.values().any(|sha| sha == &p.source_sha256));
        saved += 1;
    }
    assert_eq!(result["saved"], saved);
    assert_eq!(
        saved,
        result["copyProofs"].as_u64().unwrap() + result["pickedProofs"].as_u64().unwrap()
    );
    assert_eq!(result["worlds"].as_u64().unwrap() as usize, before.len());
    assert!(result["objects"].as_u64().unwrap() > 0);
    assert_eq!(result["baseline"], 1);
    assert_eq!(result["roomProofs"], result["matched"]);
    assert_eq!(result["pickedProofs"], result["worlds"]);
    if std::env::var_os("CTW_EXPECT_GROTTO").is_some() {
        assert!(result.get("intersection").is_some());
    }
    if result.get("paired").is_some() || result.get("intersection").is_some() {
        let folder = profile.path().join("save_projects");
        let entries = std::fs::read_dir(&folder).unwrap();
        let mut seen = std::collections::BTreeSet::new();
        for entry in entries {
            let selected = entry.unwrap().path();
            let doc: serde_json::Value =
                serde_json::from_slice(&std::fs::read(selected.join("save-project.json")).unwrap())
                    .unwrap();
            let link = &doc["plan"]["map"]["picked_room"];
            let tag = if link.get("intersection").is_some() {
                "intersection"
            } else {
                "paired"
            };
            assert!(seen.insert(tag));
            let pair = &result[tag];
            assert_eq!(doc["source_sha256"], pair["sha"]);
            assert_eq!(link["template_key"], pair["key"]);
            assert_eq!(link["scope"], "both");
            let name = doc["file"].as_str().unwrap();
            let old = std::fs::read(selected.join("original").join(name)).unwrap();
            assert_eq!(super::save_snapshots::digest(&old), pair["sha"]);
            let ids = super::save_structures::plan::removal_serials(&old, &doc["plan"]["objects"])
                .unwrap();
            if tag == "intersection" {
                assert_eq!(serde_json::json!(ids), pair["serials"]);
                assert!(link["intersection"]["retained"].as_u64().unwrap() >= 50);
                assert_eq!(link["intersection"]["can_delete"], false);
                assert_eq!(link["intersection"]["ownership_confirmed"], false);
            } else {
                assert!(link["released_layers"].as_u64().unwrap() > 0);
                assert_eq!(ids, [pair["serial"].as_u64().unwrap() as u32]);
            }
            let restored = super::save_project::archive::rebuilt_copy(&selected).unwrap();
            assert!(restored == std::fs::read(selected.join(name)).unwrap());
            assert_eq!(super::save_snapshots::digest(&restored), doc["copy_sha256"]);
        }
        for tag in ["intersection", "paired"] {
            assert_eq!(seen.contains(tag), result.get(tag).is_some());
        }
    }
    let whole = &result["fullCopy"];
    let source_path = before
        .iter()
        .find(|(_, hash)| whole["sha"] == hash.as_str())
        .unwrap()
        .0;
    let original = std::fs::read(source_path).unwrap();
    let serials: Vec<u32> = serde_json::from_value(whole["ids"].clone()).unwrap();
    let (expected, receipt) =
        ctw_structure::save_objects::remove_copy(&original, &serials).unwrap();
    let entries = std::fs::read_dir(profile.path().join("object_copies"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect::<Vec<_>>();
    assert_eq!(entries.len(), 1);
    let saved_file = entries[0].join(whole["file"].as_str().unwrap());
    assert!(std::fs::read(saved_file).unwrap() == expected);
    let raw = entries[0]
        .join("original")
        .join(whole["file"].as_str().unwrap());
    assert!(std::fs::read(raw).unwrap() == original);
    assert!(super::save_project::archive::rebuilt_copy(&entries[0]).unwrap() == expected);
    let document = std::fs::read_to_string(entries[0].join("save-object-plan.json")).unwrap();
    let plan = super::save_structures::plan::Plan::parse(&document).unwrap();
    assert_eq!(plan.source_sha256, receipt.restored_sha256);
    assert_eq!(plan.projection.source.len(), serials.len());
    assert_eq!(
        plan.projection.expected.len() + plan.outside + whole["moving"].as_u64().unwrap() as usize,
        receipt.retained
    );
    if result["duplicates"].as_u64().unwrap() > 0 {
        assert!(result["sharedProofs"].as_u64().unwrap() > 0);
    }
    let reports = profile.path().join("room_reviews");
    let mut pairs = 0;
    for entry in std::fs::read_dir(reports).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        if path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("room-pair-")
        {
            let v = super::room_history::generation::read_room_generation(text);
            assert_eq!(v["ok"], true);
            assert_eq!(v["can_delete"], false);
            assert_eq!(v["archived"], true);
            assert!(v["before"]["captured_ms"].as_u64() < v["info"]["captured_ms"].as_u64());
            pairs += 1;
        } else {
            super::room_history::generation::archived_world(&text).unwrap();
        }
    }
    assert_eq!(result["pairs"], pairs);
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
    assert_eq!(disk_map_fingerprints(), before);
}

#[test]
#[ignore = "Read wave and resident counters in a loaded Steam 27594712 world. Run by itself"]
fn desktop_world_current() {
    let profile = isolated_profile();
    let result = run_desktop(
        &profile,
        include_str!("../../tests/desktop_world_current.js"),
    );
    assert_eq!(result["ok"], true);
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Read Pandora in a loaded Steam 27594712 world. Does not open or generate boxes."]
fn desktop_live_pandora() {
    let profile = isolated_profile();
    run_desktop(
        &profile,
        include_str!("../../tests/desktop_pandora_runtime.js"),
    );
}

#[test]
#[ignore = "Requires a loaded, supported Steam world and WebView2. Run by itself"]
fn desktop_live_quests() {
    let profile = isolated_profile();
    let result = run_desktop(&profile, include_str!("../../tests/desktop_live_quests.js"));
    let build = ctw_memory::LiveProcess::attach(super::GAME_EXE)
        .unwrap()
        .read_only_build()
        .unwrap();
    assert!(matches!(
        build,
        ctw_memory::STEAM_27408575 | ctw_memory::STEAM_27501645 | ctw_memory::STEAM_27594712
    ));
    assert_eq!(result["build"], build);
    assert_eq!(
        result["pid"],
        ctw_memory::find_pid(super::GAME_EXE).unwrap()
    );
    assert_eq!(
        result["tech"].as_u64().unwrap(),
        result["linked"].as_u64().unwrap() + result["unresolved"].as_u64().unwrap()
    );
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Isolated event history and adjacent backup. Run by itself"]
fn desktop_saved_chronicle() {
    let profile = isolated_profile();
    let result = run_desktop(
        &profile,
        include_str!("../../tests/desktop_saved_chronicle.js"),
    );
    assert_eq!(
        result["worlds"].as_u64().unwrap() as usize,
        disk_map_fingerprints().len()
    );
    assert!(result["rows"].as_u64().unwrap() > 0);
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
    assert!(!profile.path().join("slot_sessions").exists());
}

#[test]
#[ignore = "Requires local saves, a definition catalog and WebView2. Run by itself"]
fn desktop_save_quests() {
    let profile = isolated_profile();
    let before = disk_map_fingerprints();
    let result = run_desktop(&profile, include_str!("../../tests/desktop_save_quests.js"));
    assert!(result["rows"].as_u64().unwrap() > 0);
    assert_eq!(result["worlds"].as_u64().unwrap() as usize, before.len());
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
    assert_eq!(disk_map_fingerprints(), before);
}

#[test]
#[ignore = "Requires an open read-only world with a matched room and WebView2. Run by itself"]
fn desktop_room_generation() {
    use super::room_history::generation::{compare_room_generation, read_room_generation};
    let profile = tempfile::tempdir().unwrap();
    let result = run_desktop(
        &profile,
        include_str!("../../tests/desktop_room_generation.js"),
    );
    let paths = std::fs::read_dir(profile.path().join("room_reviews"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect::<Vec<_>>();
    assert_eq!(paths.len(), 2);
    let mut files = std::collections::BTreeMap::new();
    for path in paths {
        let doc = std::fs::read_to_string(path).unwrap();
        for key in [
            "pid",
            "signature",
            "review_key",
            "token",
            "path",
            "address",
            "instance_key",
            "record_index",
        ] {
            assert!(!doc.contains(&format!("\"{key}\"")));
        }
        let v: serde_json::Value = serde_json::from_str(&doc).unwrap();
        assert!(files
            .insert(v["format"].as_str().unwrap().to_owned(), doc)
            .is_none());
    }
    let before = &files["ctw-world-observation/1"];
    let document = &files["ctw-room-pair/1"];
    let saved: serde_json::Value = serde_json::from_str(document).unwrap();
    let expected: serde_json::Value = serde_json::from_str(before).unwrap();
    assert_eq!(saved["before"], expected);
    let replay = read_room_generation(document.to_string());
    assert_eq!(replay["archived"], true);
    assert_eq!(replay["can_delete"], false);
    assert_eq!(replay["changes"]["unchanged"], result["layers"]);
    assert_eq!(replay["info"]["objects"], result["objects"]);
    assert_eq!(replay["changes"]["replay"]["roundtrip"], true);
    let raw = super::scan_map_structures();
    let key = raw["structures"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|row| row["review_key"].as_str())
        .unwrap();
    let loaded = compare_room_generation(key.into(), None, Some(before.clone()));
    assert_eq!(loaded["ok"], true, "{loaded}");
    assert_eq!(loaded["before"]["sha256"], expected["sha256"]);
    assert_eq!(loaded["can_delete"], false);
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Requires a local catalog with duplicate recipe names and WebView2. Run by itself"]
fn desktop_recipe_copy() {
    let profile = tempfile::tempdir().unwrap();
    let fingerprints = || {
        super::recipe_files()
            .into_iter()
            .map(|path| {
                let hash = super::save_snapshots::digest(&std::fs::read(&path).unwrap());
                (path, hash)
            })
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let before = fingerprints();
    let result = run_desktop(&profile, include_str!("../../tests/desktop_recipe_copy.js"));
    let entries = std::fs::read_dir(profile.path().join("recipe_copies"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect::<Vec<_>>();
    assert_eq!(entries.len(), 1);
    let raw = std::fs::read_to_string(entries[0].join("recipe-project.json")).unwrap();
    let response = super::recipe_files::copy::preview_recipe_copy(None, Some(raw));
    assert_eq!(response["ok"], true, "{response}");
    let p = &response["document"]["project"];
    assert_eq!(p["changed_cells"], 2);
    assert_eq!(p["files"].as_array().unwrap().len(), 2);
    let mut selected = Vec::new();
    for row in p["changes"].as_array().unwrap() {
        assert_eq!(row["id"], result["id"]);
        for (i, id) in row["after"].as_array().unwrap().iter().enumerate() {
            if *id != row["before"][i] {
                selected.push((i, id.clone()));
            }
        }
    }
    selected.sort_by_key(|(i, _)| *i);
    assert_eq!(
        selected,
        vec![
            (0, result["selected"][0].clone()),
            (8, result["selected"][1].clone())
        ]
    );
    for item in p["files"].as_array().unwrap() {
        let bytes = std::fs::read(entries[0].join(item["file"].as_str().unwrap())).unwrap();
        assert_eq!(item["copy"], super::save_snapshots::digest(&bytes));
    }
    assert_eq!(fingerprints(), before);
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Requires local resource XML with duplicate IDs and WebView2. Run by itself"]
fn desktop_shop_copy() {
    desktop_xml_copy(
        "craft_resources",
        "shop",
        include_str!("../../tests/desktop_shop_copy.js"),
        |raw| super::shop_copy::preview_shop_copy(None, Some(raw)),
        2,
        2,
        2,
    );
}

#[test]
#[ignore = "Requires local spell variants, Mod items and WebView2. Run by itself"]
fn desktop_magic_copy() {
    desktop_xml_copy(
        "items",
        "magic",
        include_str!("../../tests/desktop_magic_copy.js"),
        |raw| super::magic_copy::preview_magic_copy(None, Some(raw)),
        3,
        4,
        3,
    );
}

#[test]
#[ignore = "Timed portal XML only. Uses a disposable report directory"]
fn desktop_portal_copy() {
    let root = super::local_data::file_root().unwrap();
    let world = root.join("data/world.xml");
    let before = std::fs::read(&world).unwrap();
    desktop_xml_copy(
        "items",
        "magic",
        include_str!("../../tests/desktop_portal_copy.js"),
        |raw| {
            let r = super::magic_copy::preview_magic_copy(None, Some(raw));
            let c = &r["document"]["project"]["changes"][0];
            assert_eq!(c["item"], "mportal");
            assert_eq!(c["field"], "time");
            assert_eq!(c["before"], "240");
            assert_eq!(c["after"], "600");
            r
        },
        1,
        1,
        1,
    );
    assert_eq!(std::fs::read(world).unwrap(), before);
}

#[test]
#[ignore = "Read local XML, export only to the temporary WebView2 profile"]
fn desktop_rate_copy() {
    use std::fs;
    let profile = tempfile::tempdir().unwrap();
    let root = super::local_data::file_root().unwrap();
    let files = [
        "data/creatures.xml",
        "data/world.xml",
        "data/blocks.xml",
        "data/craft_resources.xml",
        "data/items.xml",
    ];
    let original = files.map(|name| fs::read(root.join(name)).unwrap());
    run_desktop(&profile, include_str!("../../tests/desktop_rate_copy.js"));
    let single = |name: &str| {
        let mut dirs = fs::read_dir(profile.path().join(name)).unwrap();
        let dir = dirs.next().unwrap().unwrap().path();
        assert!(dirs.next().is_none());
        dir
    };
    let folder = single("xml_projects");
    let recovered = single("xml_recoveries");
    let doc: serde_json::Value =
        serde_json::from_slice(&fs::read(folder.join("xml-project.json")).unwrap()).unwrap();
    let rates = &doc["documents"][0];
    assert_eq!(
        fs::read(folder.join("plans/rate-project.json")).unwrap(),
        rates.to_string().as_bytes()
    );
    let part = super::rate_copy::for_bundle(&root, &rates.to_string()).unwrap();
    assert_eq!(rates["project"]["fields"], 16);
    assert_eq!(part.outputs.len(), files.len());
    for (name, bytes) in files.into_iter().zip(original) {
        assert_eq!(fs::read(root.join(name)).unwrap(), bytes);
        assert_eq!(fs::read(folder.join("original").join(name)).unwrap(), bytes);
        assert_eq!(fs::read(recovered.join(name)).unwrap(), bytes);
        let changed = fs::read(folder.join("modified").join(name)).unwrap();
        assert_ne!(changed, bytes);
        assert_eq!(changed, part.outputs[std::path::Path::new(name)]);
        if name == "data/world.xml" {
            let xml = roxmltree::Document::parse(std::str::from_utf8(&changed).unwrap()).unwrap();
            let value = |id: &str| {
                xml.descendants()
                    .find(|n| n.attribute("name") == Some(id))
                    .unwrap()
                    .attribute("value")
                    .unwrap()
            };
            assert_eq!(value("RespawnWorkerTimeInterval"), "150");
            assert_eq!(value("RespawnWorkerTimeFreq"), "120");
            assert_eq!(value("DefaultMagicPortalTime"), "300");
        }
    }
    assert_eq!(
        fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
    eprintln!(
        "rate copy: 16 verified fields, 5 modified and restored files, original hashes unchanged"
    );
}

#[test]
#[ignore = "Requires a different local catalog and WebView2. Run by itself"]
fn desktop_retained_xml() {
    use std::fs;
    let profile = tempfile::tempdir().unwrap();
    let file = "data/craft_resources.xml";
    let installed = super::local_data::file_root().unwrap().join(file);
    let current = fs::read(&installed).unwrap();
    let archived = super::xml_bundle::retained_shop(profile.path());
    assert_ne!(current, archived);
    run_desktop(
        &profile,
        include_str!("../../tests/desktop_retained_xml.js"),
    );
    let single = |name: &str| {
        let mut folders = fs::read_dir(profile.path().join(name)).unwrap();
        let item = folders.next().unwrap().unwrap().path();
        assert!(folders.next().is_none());
        item
    };
    assert_eq!(
        fs::read(single("xml_projects").join("original").join(file)).unwrap(),
        archived
    );
    assert_eq!(
        fs::read(single("xml_recoveries").join(file)).unwrap(),
        archived
    );
    assert_eq!(fs::read(installed).unwrap(), current);
    assert_eq!(
        fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Requires six local XML catalogs and WebView2. Run by itself"]
fn desktop_xml_bundle() {
    use super::save_snapshots::digest;
    use std::fs;
    let profile = tempfile::tempdir().unwrap();
    let root = super::local_data::file_root().unwrap();
    let hashes = || {
        let mut paths = super::recipe_files_in(&root);
        paths.push(root.join("data/pandora_events.xml"));
        paths.push(root.join("data/wave.xml"));
        for entry in fs::read_dir(root.join("data/Components")).unwrap() {
            let path = entry.unwrap().path().join("MonstersWaves.xml");
            if path.is_file() {
                paths.push(path);
            }
        }
        for prefix in ["craft_resources", "items"] {
            paths.extend(super::equipment_resources::numbered_files(&root, prefix));
        }
        paths
            .into_iter()
            .map(|p| (p.clone(), digest(&fs::read(&p).unwrap())))
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let before = hashes();
    let result = run_desktop(&profile, include_str!("../../tests/desktop_xml_bundle.js"));
    let single = |name: &str| {
        let mut folders = fs::read_dir(profile.path().join(name)).unwrap();
        let item = folders.next().unwrap().unwrap().path();
        assert!(folders.next().is_none());
        item
    };
    let project = single("xml_projects");
    let recovery = single("xml_recoveries");
    let read =
        |path| serde_json::from_slice::<serde_json::Value>(&fs::read(path).unwrap()).unwrap();
    let manifest = read(project.join("xml-project.json"));
    let restored = read(recovery.join("xml-recovery.json"));
    assert_eq!(manifest["revision"], restored["revision"]);
    assert_eq!(
        result["projects"],
        manifest["documents"].as_array().unwrap().len()
    );
    assert_eq!(restored["files"].as_array().unwrap().len(), 7);
    assert_eq!(manifest["merged"].as_object().unwrap().len(), 2);
    let plans = ["recipe", "shop", "magic", "pandora", "rate", "wave"].map(|name| {
        fs::read_to_string(project.join(format!("plans/{name}-project.json"))).unwrap()
    });
    let preview = super::xml_bundle::preview_xml_bundle(plans.into_iter().rev().collect());
    assert_eq!(preview["ok"], true, "{preview}");
    assert_eq!(preview["revision"], manifest["revision"]);
    assert_eq!(preview["documents"], manifest["documents"]);
    assert_eq!(preview["merged"], manifest["merged"]);
    for doc in manifest["documents"].as_array().unwrap() {
        for f in doc["project"]["files"].as_array().unwrap() {
            let path = f["file"].as_str().unwrap();
            let old = fs::read(root.join(path)).unwrap();
            assert_eq!(digest(&old), f["original"]);
            assert_eq!(old, fs::read(project.join("original").join(path)).unwrap());
            assert_eq!(old, fs::read(recovery.join(path)).unwrap());
            let content = fs::read(project.join("modified").join(path)).unwrap();
            let hash = digest(&content);
            if let Some(merged) = manifest["merged"].get(path) {
                assert_eq!(merged, &hash);
                assert_ne!(hash, f["copy"]);
                let text = std::str::from_utf8(&content).unwrap();
                let xml = roxmltree::Document::parse(text).unwrap();
                let row = |id: &str| {
                    xml.descendants()
                        .find(|n| n.attribute("name") == Some(id))
                        .unwrap()
                };
                if path == "data/craft_resources.xml" {
                    assert_eq!(row("iron").attribute("shop_cost"), Some("0"));
                    assert!(row("iron")
                        .attribute("properties")
                        .unwrap()
                        .split(',')
                        .any(|p| p == "craft_time=x1"));
                } else {
                    assert_eq!(path, "data/items.xml");
                    assert!(row("mexplosion")
                        .attribute("properties")
                        .unwrap()
                        .contains("radius=4"));
                    assert!(row("mfireball")
                        .attribute("properties")
                        .unwrap()
                        .contains("healt=-2.25"));
                }
            } else {
                assert_eq!(hash, f["copy"]);
                if path == "data/wave.xml" || path.ends_with("/MonstersWaves.xml") {
                    let text = std::str::from_utf8(&content).unwrap();
                    let xml = roxmltree::Document::parse(text).unwrap();
                    let val = |tag, key| {
                        xml.descendants()
                            .find(|n| n.has_tag_name(tag))
                            .unwrap()
                            .attribute(key)
                    };
                    if path == "data/wave.xml" {
                        let node = xml
                            .descendants()
                            .find(|n| n.attribute("name") == Some("gargoyley"))
                            .unwrap();
                        assert_eq!(node.attribute("count"), Some("5"));
                        assert_eq!(node.attribute("weight"), Some("2.5"));
                        assert_eq!(node.attribute("level"), Some("8"));
                    } else if path.contains("Highland") {
                        assert_eq!(val("interval_days", "value"), Some("4"));
                    } else {
                        assert!(path.contains("PrimalCraft"));
                        assert_eq!(val("portal_min_distance", "value"), Some("22"));
                        assert_eq!(val("monster", "weight"), Some("11.25"));
                    }
                }
            }
            assert_ne!(f["copy"], f["original"]);
        }
    }
    assert_eq!(hashes(), before);
    assert_eq!(
        fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
    eprintln!("XML bundle: 6 categories, 2 merged, 7 modified, 7 retained, 7 restored, {} local source hashes unchanged", before.len());
}

fn desktop_xml_copy(
    prefix: &str,
    name: &str,
    script: &'static str,
    load: impl FnOnce(String) -> serde_json::Value,
    entries: usize,
    fields: usize,
    files: usize,
) {
    use super::save_snapshots::digest;
    let profile = tempfile::tempdir().unwrap();
    let root = super::local_data::file_root().unwrap();
    let hashes = || {
        super::equipment_resources::numbered_files(&root, prefix)
            .into_iter()
            .map(|p| (p.clone(), digest(&std::fs::read(&p).unwrap())))
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let before = hashes();
    let result = run_desktop(&profile, script);
    let folders = std::fs::read_dir(profile.path().join(format!("{name}_copies")))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect::<Vec<_>>();
    assert_eq!(folders.len(), 1);
    let folder = &folders[0];
    let raw = std::fs::read_to_string(folder.join(format!("{name}-project.json"))).unwrap();
    let checked = load(raw);
    assert_eq!(checked["ok"], true, "{checked}");
    assert_eq!(checked["revision"], result["revision"]);
    assert_eq!(checked["entries"], entries);
    assert_eq!(checked["fields"], fields);
    assert_eq!(checked["files"], files);
    for f in checked["document"]["project"]["files"].as_array().unwrap() {
        let bytes = std::fs::read(folder.join(f["file"].as_str().unwrap())).unwrap();
        assert_eq!(f["copy"], digest(&bytes));
    }
    assert_eq!(hashes(), before);
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Private profile, dynamic resource selection and verified backup. Run by itself"]
fn desktop_saved_drops() {
    use super::save_snapshots::digest;
    use std::fs;
    let profile = isolated_profile();
    let result = run_desktop(&profile, include_str!("../../tests/desktop_saved_drops.js"));
    assert_eq!(
        fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
    let mut dirs = fs::read_dir(profile.path().join("collection_copies")).unwrap();
    let path = dirs.next().unwrap().unwrap().path();
    assert!(dirs.next().is_none());
    let project: serde_json::Value =
        serde_json::from_slice(&fs::read(path.join("collection.json")).unwrap()).unwrap();
    let file = project["file"].as_str().unwrap();
    let original = fs::read(path.join("original").join(file)).unwrap();
    let applied = fs::read(path.join("applied").join(file)).unwrap();
    assert_eq!(project["source_sha256"], result["source"]);
    assert_eq!(digest(&original), result["source"].as_str().unwrap());
    assert_eq!(digest(&applied), project["copy_sha256"].as_str().unwrap());
    let inv = super::save_table(&original, false).unwrap();
    let next = super::save_table(&applied, false).unwrap();
    let count = result["available"].as_i64().unwrap();
    assert_eq!(project["serials"].as_array().unwrap().len() as i64, count);
    assert_eq!(original.len() - applied.len(), count as usize * 169);
    assert_eq!(inv.len(), next.len());
    let sum: i64 = inv
        .iter()
        .zip(&next)
        .map(|(a, b)| {
            assert_eq!(a.id, b.id);
            assert!(a.value <= b.value);
            b.value - a.value
        })
        .sum();
    assert_eq!(sum, count);
    eprintln!(
        "applied {sum}, kept {}, same cell {}, {} inventory rows; {} tasks",
        project["kept"],
        project["same_cell_kept"],
        next.len(),
        project["quests"]
    );
}

#[test]
#[ignore = "Isolated creature selection, project comparison and undo. Run by itself"]
fn desktop_saved_health() {
    use super::save_snapshots::{digest, fixture_files};
    use ctw_structure::save_objects::{health, residents};
    use std::fs;
    let profile = isolated_profile();
    let result = run_desktop(
        &profile,
        include_str!("../../tests/desktop_saved_health.js"),
    );
    assert_eq!(
        fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
    let mut slots = fs::read_dir(profile.path().join("slot_sessions")).unwrap();
    let trial = slots.next().unwrap().unwrap().path();
    assert!(slots.next().is_none());
    let slot = result["slot"].as_str().unwrap();
    let original = fixture_files(&trial.join("backup").join(slot)).unwrap();
    assert_eq!(
        original,
        fixture_files(&trial.join("working").join(slot)).unwrap()
    );
    let raw = &original[result["file"].as_str().unwrap()];
    let after = fs::read(trial.join("steps/01.bin")).unwrap();
    assert_eq!(digest(raw), result["source"].as_str().unwrap());
    assert_eq!(digest(&after), result["copy"].as_str().unwrap());
    let mut expected = health::inspect(raw).unwrap();
    let changes = result["basics"].as_array().unwrap();
    assert_eq!(changes.len(), if result["injured"] == true { 3 } else { 2 });
    for item in changes {
        let id = u32::try_from(item["serial"].as_u64().unwrap()).unwrap();
        let row = expected.get_mut(&id).unwrap();
        let (value, cap) = row.health.as_mut().unwrap();
        assert_eq!(f64::from(*value), item["before"].as_f64().unwrap());
        *value = if item["field"] == "pet_hp" { *cap } else { 0. };
        assert_eq!(f64::from(*value), item["after"].as_f64().unwrap());
    }
    assert_eq!(expected, health::inspect(&after).unwrap());
    let persons = residents::decode(raw).unwrap();
    let next = residents::decode(&after).unwrap();
    let diff = super::resident_plan::disk::compare::compare(&persons, &next).unwrap();
    assert!(diff["changes"].as_array().unwrap().is_empty());
    assert_eq!(
        ctw_structure::quest_log::parse(&after).unwrap(),
        ctw_structure::quest_log::parse(raw).unwrap()
    );
    eprintln!(
        "health trial: {} creatures, {} residents, {} files restored",
        expected.len(),
        persons.len(),
        original.len()
    );
}

#[test]
#[ignore = "Isolated roster comparison and one selected new resident. Run by itself"]
fn desktop_saved_arrivals() {
    use super::save_snapshots::{digest, fixture_files};
    use ctw_structure::save_objects::residents;
    use std::fs;
    let profile = isolated_profile();
    let result = run_desktop(
        &profile,
        concat!(
            include_str!("../../tests/desktop_trial_flow.js"),
            "\n",
            include_str!("../../tests/desktop_saved_arrivals.js")
        ),
    );
    let slots = profile.path().join("slot_sessions");
    assert_eq!(
        fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
    if result["empty"] == true {
        assert!(!slots.exists());
        eprintln!("No only-current resident in the available pairs. No draft tested.");
        return;
    }
    let mut files = fs::read_dir(slots).unwrap();
    let trial = files.next().unwrap().unwrap().path();
    assert!(files.next().is_none());
    let slot = result["slot"].as_str().unwrap();
    let original = fixture_files(&trial.join("backup").join(slot)).unwrap();
    assert_eq!(
        original,
        fixture_files(&trial.join("working").join(slot)).unwrap()
    );
    let raw = &original[result["file"].as_str().unwrap()];
    let after = fs::read(trial.join("steps/01.bin")).unwrap();
    assert_eq!(digest(raw), result["source"].as_str().unwrap());
    assert_eq!(digest(&after), result["copy"].as_str().unwrap());
    let previous = residents::decode(raw).unwrap();
    let actual = residents::decode(&after).unwrap();
    let diff = super::resident_plan::disk::compare::compare(&previous, &actual).unwrap();
    assert_eq!(diff["changes"].as_array().unwrap().len(), 1);
    let change = &diff["changes"][0];
    assert_eq!(change["serial"], result["serial"]);
    assert_eq!(change["kind"], "skill");
    assert_eq!(change["key"], "miner");
    assert_eq!(change["after"], 22.);
    assert_eq!(
        ctw_structure::quest_log::parse(&after).unwrap(),
        ctw_structure::quest_log::parse(raw).unwrap()
    );
    eprintln!(
        "arrival trial: {} people, {} files restored, one skill changed",
        actual.len(),
        original.len()
    );
}

#[test]
#[ignore = "Requires a multi-world slot and a synced WebView2 interface. Run by itself"]
fn desktop_saved_residents() {
    use super::save_snapshots::digest;
    use ctw_structure::save_objects::residents;
    let profile = isolated_profile();
    let result = run_desktop(
        &profile,
        concat!(
            include_str!("../../tests/desktop_trial_flow.js"),
            "\n",
            include_str!("../../tests/desktop_saved_residents.js")
        ),
    );
    let copies = std::fs::read_dir(profile.path().join("resident_copies"))
        .unwrap()
        .map(|p| p.unwrap().path())
        .collect::<Vec<_>>();
    assert_eq!(copies.len(), 4);
    let read = |name: &str, hash: &serde_json::Value| {
        copies
            .iter()
            .filter_map(|p| std::fs::read(p.join(name)).ok())
            .find(|bytes| *hash == digest(bytes))
            .expect("没有找到预览对应的居民副本")
    };
    let bytes = read("game2.sav", &result["copy"]);
    assert_eq!(result["copy"], digest(&bytes));
    assert_ne!(result["original"], result["copy"]);
    let rows = residents::decode(&bytes).unwrap();
    let row = rows.iter().find(|r| result["serial"] == r.serial).unwrap();
    let skill = row.skills.iter().find(|s| result["id"] == s.id).unwrap();
    assert_eq!(result["value"].as_f64().unwrap(), f64::from(skill.value));
    let removed = read("game2.sav", &result["removed"]);
    let retained: Vec<_> = copies
        .iter()
        .filter(|p| p.join("original").is_dir())
        .collect();
    assert_eq!(retained.len(), 1);
    let raw = std::fs::read(retained[0].join("original/game2.sav")).unwrap();
    assert_eq!(digest(&raw), result["original"]);
    assert!(super::save_project::archive::rebuilt_copy(retained[0]).unwrap() == removed);
    let without = residents::decode(&removed).unwrap();
    let person = without
        .iter()
        .find(|r| result["serial"] == r.serial)
        .unwrap();
    assert_eq!(person.skills.len() + 1, row.skills.len());
    assert!(!person.skills.iter().any(|s| result["id"] == s.id));
    let added = read("game2.sav", &result["added"]["digest"]);
    let with = residents::decode(&added).unwrap();
    let person = with.iter().find(|r| result["serial"] == r.serial).unwrap();
    assert_eq!(person.skills.len(), row.skills.len() + 1);
    assert!(person
        .skills
        .iter()
        .any(|s| result["added"]["key"] == s.id && s.value == 0.0));
    let gear = &result["gear"];
    let changed = read("game1.sav", &gear["copy"]);
    assert_eq!(gear["copy"], digest(&changed));
    assert_ne!(gear["original"], gear["copy"]);
    let original = fixture_hashes()
        .into_iter()
        .find(|(_, hash)| gear["original"] == *hash)
        .unwrap()
        .0;
    let base = std::fs::read(original).unwrap();
    let slots = residents::decode(&changed).unwrap();
    let person = slots.iter().find(|r| gear["serial"] == r.serial).unwrap();
    for (key, previous) in [("item_1", "right"), ("item_2", "left")] {
        assert_eq!(
            person.equipment.iter().find(|(k, _)| *k == key).unwrap().1,
            gear[previous].as_str().unwrap_or_default()
        );
    }
    let quantities = |raw: &[u8]| {
        super::save_table(raw, false)
            .unwrap()
            .into_iter()
            .map(|r| (r.id, r.value, r.payload))
            .collect::<Vec<_>>()
    };
    assert_eq!(quantities(&base), quantities(&changed));
    assert_eq!(
        std::fs::read_dir(profile.path().join("resident_plans"))
            .unwrap()
            .count(),
        1
    );
}

#[test]
#[ignore = "Requires an isolated world with residents, local world.xml and WebView2. Run alone"]
fn desktop_save_basics() {
    let profile = isolated_profile();
    let out = run_desktop(&profile, include_str!("../../tests/desktop_save_basics.js"));
    assert!(out["changed"].as_u64().unwrap() >= 4);
    let mut paths = std::fs::read_dir(profile.path().join("save_projects")).unwrap();
    let retained = paths.next().unwrap().unwrap().path();
    assert!(paths.next().is_none());
    let rebuilt = super::save_project::archive::rebuilt_copy(&retained).unwrap();
    assert!(rebuilt == std::fs::read(retained.join("game1.sav")).unwrap());
}

#[test]
#[ignore = "Requires local primary saves with a partially researched technology and WebView2. Run by itself"]
fn desktop_save_project() {
    check_save_project(false);
}

#[test]
#[ignore = "Requires a local slot with game1.sav and game2.sav and WebView2. Run by itself"]
fn desktop_secondary_project() {
    check_save_project(true);
}

#[test]
#[ignore = "Requires at least one complete world, synced frontend and WebView2. Run alone"]
fn desktop_slot_reopen() {
    use std::fs;
    // Test-only restart. A fresh process has no source roots or archive picker.
    const SESSION_ENV: &str = "CTW_TEMP_SLOT_REOPEN";
    if let Some(dir) = std::env::var_os(SESSION_ENV) {
        let dir = std::path::PathBuf::from(dir).canonicalize().unwrap();
        assert_eq!(
            dir.parent().unwrap(),
            std::env::temp_dir().canonicalize().unwrap()
        );
        let info = fs::read_to_string(dir.join("restart-fixture.json")).unwrap();
        let expected: serde_json::Value = serde_json::from_str(&info).unwrap();
        assert_eq!(
            expected["marker"],
            std::env::var("CTW_TEMP_SLOT_MARKER").unwrap()
        );
        assert_eq!(fs::read(dir.join("config/user_data.json")).unwrap(), b"{}");
        ISOLATED_SAVES.set(Vec::new()).unwrap();
        let script = format!(
            "window.__slotReopen={info};\n{}",
            include_str!("../../tests/desktop_session_restart.js")
        );
        let result = run_desktop_at(&dir, &script);
        assert_ne!(expected["owner"], std::process::id());
        eprintln!(
            "desktop process {} without source roots",
            std::process::id()
        );
        assert_eq!(result["id"], expected["id"]);
        assert_eq!(fs::read(dir.join("config/user_data.json")).unwrap(), b"{}");
        return;
    }
    let profile = isolated_profile();
    let worlds = disk_map_fingerprints();
    let source = worlds
        .keys()
        .find(|p| p.file_name().is_some_and(|n| n == "game2.sav"))
        .or_else(|| worlds.keys().next())
        .unwrap();
    let info = super::save_project::archive::slot::tests::desktop_archive(profile.path(), source);
    let before = disk_map_fingerprints();
    assert!(!before.contains_key(source));
    let script = format!(
        "window.__slotReopen={info};\n{}",
        include_str!("../../tests/desktop_slot_reopen.js")
    );
    let result = run_desktop(&profile, &script);
    assert_eq!(result["file"], info["file"]);
    assert_eq!(result["files"], info["files"]);
    assert_eq!(before, disk_map_fingerprints());
    assert!(!source.exists());
    let mut dirs = fs::read_dir(profile.path().join("save_projects")).unwrap();
    let retained = dirs.next().unwrap().unwrap().path();
    assert!(dirs.next().is_none());
    let copy = super::save_project::archive::rebuilt_copy(&retained).unwrap();
    assert_eq!(super::save_snapshots::digest(&copy), info["copy"]);
    let previous =
        super::save_snapshots::fixture_files(&profile.path().join("rotated-source")).unwrap();
    let slot = info["slot"].as_str().unwrap();
    assert!(
        super::save_snapshots::fixture_files(&retained.join("original").join(slot)).unwrap()
            == previous
    );
    let mut slots = fs::read_dir(profile.path().join("slot_sessions")).unwrap();
    let session = slots.next().unwrap().unwrap().path();
    assert!(slots.next().is_none());
    let slot_id = session.file_name().unwrap().to_string_lossy().to_string();
    let marker = super::save_snapshots::unique_id();
    let mut restart = info.clone();
    restart["id"] = serde_json::json!(slot_id);
    restart["marker"] = serde_json::json!(marker);
    restart["owner"] = serde_json::json!(std::process::id());
    for step in [0, 1] {
        restart["step"] = serde_json::json!(step);
        fs::write(
            profile.path().join("restart-fixture.json"),
            serde_json::to_vec(&restart).unwrap(),
        )
        .unwrap();
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "desktop_read_test::desktop_slot_reopen",
                "--ignored",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(SESSION_ENV, profile.path())
            .env("CTW_TEMP_SLOT_MARKER", &marker)
            .output()
            .unwrap();
        eprintln!("restart {step} {}", String::from_utf8_lossy(&child.stderr));
        assert!(
            child.status.success(),
            "{}",
            String::from_utf8_lossy(&child.stdout)
        );
        let mut current =
            super::save_snapshots::fixture_files(&session.join("working").join(slot)).unwrap();
        let name = info["file"].as_str().unwrap();
        if step == 0 {
            assert_eq!(current[name], copy);
            current.insert(name.into(), previous[name].clone());
        }
        assert_eq!(current, previous);
        assert_eq!(
            super::save_snapshots::fixture_files(&session.join("backup").join(slot)).unwrap(),
            previous
        );
    }
    for side in ["backup", "working"] {
        assert!(
            super::save_snapshots::fixture_files(&session.join(side).join(slot)).unwrap()
                == previous
        );
    }
    let mut exports = fs::read_dir(profile.path().join("save_projects"))
        .unwrap()
        .map(|d| d.unwrap().path())
        .filter(|p| p != &retained);
    let saved = exports.next().expect("portable session export");
    assert!(exports.next().is_none());
    assert_eq!(
        super::save_project::archive::rebuilt_copy(&saved).unwrap(),
        copy
    );
    for side in ["original", "applied"] {
        assert!(
            super::save_snapshots::fixture_files(&saved.join(side).join(slot)).unwrap()
                == super::save_snapshots::fixture_files(&retained.join(side).join(slot)).unwrap()
        );
    }
    eprintln!("portable session export and both slot trees match after subsequent undo");
    assert_eq!(
        fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

fn check_save_project(secondary: bool) {
    use super::save_snapshots::digest;
    let profile = isolated_profile();
    let before = disk_map_fingerprints();
    let file = if secondary { "game2.sav" } else { "game1.sav" };
    let selections = before
        .iter()
        .filter(|(path, _)| path.file_name().and_then(|v| v.to_str()) == Some(file))
        .filter_map(|(path, hash)| {
            let raw = std::fs::read(path).unwrap();
            super::save_structures::plan::sample_removal(&raw)
                .ok()
                .map(|p| (hash, p))
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    assert!(!selections.is_empty());
    let selections = serde_json::to_string(&selections).unwrap();
    let result = run_desktop(
        &profile,
        &format!(
            "window.__CTW_SECONDARY_TEST={secondary};window.__CTW_OBJECT_TEST={selections};\n{}",
            include_str!("../../tests/desktop_save_project.js")
        ),
    );
    assert_eq!(before, disk_map_fingerprints());
    let folders = std::fs::read_dir(profile.path().join("save_projects"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect::<Vec<_>>();
    assert_eq!(folders.len(), 3);
    let training = folders
        .iter()
        .find(|p| !p.join("original").exists())
        .unwrap();
    let training_doc: serde_json::Value =
        serde_json::from_slice(&std::fs::read(training.join("save-project.json")).unwrap())
            .unwrap();
    assert_eq!(training_doc["source_sha256"], result["source"]);
    assert_eq!(
        training_doc["copy_sha256"],
        digest(&std::fs::read(training.join(file)).unwrap())
    );
    assert_eq!(
        training_doc["plan"]["residents"].as_array().unwrap().len(),
        1
    );
    assert_eq!(
        training_doc["plan"]["residents"][0]["changes"][0]["after"].as_f64(),
        Some(777.0)
    );
    let combined = folders
        .iter()
        .find(|p| p.join("original").is_dir() && p.join("save-project.json").is_file())
        .unwrap();
    let slot_project = folders
        .iter()
        .find(|p| p.join("slot-project.json").is_file())
        .unwrap();
    let slot_name = result["slot"].as_str().unwrap();
    let mut applied =
        super::save_snapshots::fixture_files(&slot_project.join("applied").join(slot_name))
            .unwrap();
    let returned =
        super::save_snapshots::fixture_files(&slot_project.join("original").join(slot_name))
            .unwrap();
    if !secondary {
        let sessions = profile.path().join("slot_sessions");
        let mut dirs = std::fs::read_dir(sessions).unwrap();
        let dir = dirs.next().unwrap().unwrap().path();
        assert!(dirs.next().is_none());
        for part in ["backup", "working"] {
            assert!(
                super::save_snapshots::fixture_files(&dir.join(part).join(slot_name)).unwrap()
                    == returned
            );
        }
        assert_eq!(result["trial"], digest(&applied[file]));
    }
    assert_eq!(
        serde_json::json!(applied.keys().collect::<Vec<_>>()),
        result["slotFiles"]
    );
    assert_eq!(digest(&returned[file]), result["source"]);
    assert!(applied[file] == std::fs::read(combined.join(file)).unwrap());
    assert!(super::save_project::archive::rebuilt_copy(slot_project).unwrap() == applied[file]);
    applied.insert(file.into(), returned[file].clone());
    assert!(applied == returned);
    assert!(before.iter().any(|(path, hash)| **hash == result["source"]
        && super::save_snapshots::fixture_files(path.parent().unwrap()).unwrap() == returned));
    let raw = std::fs::read_to_string(combined.join("save-project.json")).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(doc["source_sha256"], result["source"]);
    let archive = combined.join("original");
    assert_eq!(std::fs::read_dir(&archive).unwrap().count(), 1);
    let original = std::fs::read(archive.join(doc["file"].as_str().unwrap())).unwrap();
    assert_eq!(digest(&original), result["source"]);
    assert!(before.iter().any(|(_, hash)| result["source"] == **hash));
    assert_eq!(doc["plan"]["map"]["cells"], 1);
    assert_eq!(doc["plan"]["inventory"]["changed"], 1);
    assert_eq!(doc["plan"]["residents"].as_array().unwrap().len(), 2);
    assert!(doc["resident_stock"].as_array().unwrap().is_empty());
    assert_eq!(doc["plan"]["technology"][0]["id"], result["id"]);
    assert_eq!(doc["plan"]["technology"][0]["before"], result["before"]);
    assert_eq!(doc["file"], result["file"]);
    assert_eq!(
        doc["file"],
        if secondary { "game2.sav" } else { "game1.sav" }
    );
    if secondary {
        let mut entries = std::fs::read_dir(profile.path().join("inventory_copies")).unwrap();
        let folder = entries.next().unwrap().unwrap().path();
        assert!(entries.next().is_none());
        let inventory = std::fs::read(folder.join("game2.sav")).unwrap();
        assert!(!folder.join("game1.sav").exists());
        let plan: serde_json::Value =
            serde_json::from_slice(&std::fs::read(folder.join("inventory-project.json")).unwrap())
                .unwrap();
        assert_eq!(plan["source_sha256"], result["source"]);
        assert_eq!(plan["copy_sha256"], digest(&inventory));
        assert_eq!(plan["changed"], 1);
        let a = super::save_table(&original, false).unwrap();
        let b = super::save_table(&inventory, false).unwrap();
        assert_eq!(a.len(), b.len());
        assert_eq!(a[0].value + 1, b[0].value);
        assert!(a
            .iter()
            .skip(1)
            .zip(b.iter().skip(1))
            .all(|(x, y)| x.id == y.id && x.value == y.value));
    } else {
        assert_eq!(result["before"], 1);
    }
    assert_eq!(doc["plan"]["technology"][0]["after"], 2);
    let copy = std::fs::read(combined.join(doc["file"].as_str().unwrap())).unwrap();
    assert_eq!(doc["copy_sha256"], digest(&copy));
    let removed =
        super::save_structures::plan::removal_serials(&original, &doc["plan"]["objects"]).unwrap();
    assert_eq!(doc["object_removal"]["removed"], removed.len());
    assert_eq!(
        doc["object_removal"]["removed_bytes"],
        original.len() - copy.len()
    );
    let mut remaining = ctw_structure::save_objects::decode(&original).unwrap().1;
    remaining.objects.retain(|o| !removed.contains(&o.serial));
    assert_eq!(
        ctw_structure::save_objects::decode(&copy).unwrap().1,
        remaining
    );
    let mut expected = ctw_structure::save_objects::residents::decode(&original).unwrap();
    for (index, record) in doc["plan"]["residents"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        assert_eq!(record["serial"], result["residents"][index]);
        let member = expected
            .iter_mut()
            .find(|r| r.serial == record["serial"])
            .unwrap();
        let entry = &record["changes"][0];
        let skill = member
            .skills
            .iter_mut()
            .find(|s| s.id == entry["id"])
            .unwrap();
        assert_eq!(f64::from(skill.value), entry["before"].as_f64().unwrap());
        skill.value = entry["after"].as_f64().unwrap() as f32;
    }
    assert_eq!(
        ctw_structure::save_objects::residents::decode(&copy).unwrap(),
        expected
    );
    let entries = super::save_table(&copy, true).unwrap();
    let row = entries
        .iter()
        .find(|r| r.id == result["id"].as_str().unwrap())
        .unwrap();
    assert_eq!((row.value, row.progress), (2, 1.0));
    assert_eq!(
        std::fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
}

#[test]
#[ignore = "Requires installed event catalog, synced frontend and WebView2"]
fn desktop_event_rehearsal() {
    let original = super::local_data::file_root()
        .unwrap()
        .join("data/pandora_events.xml");
    let before = std::fs::read(&original).unwrap();
    let profile = tempfile::tempdir().unwrap();
    let clock = std::env::var_os("CTW_PANDORA_LIVE_READ").is_some();
    let script = format!(
        "window.__CTW_TIMER_CHECK={clock};\n{}",
        include_str!("../../tests/desktop_event_rehearsal.js")
    );
    let result = run_desktop(&profile, &script);
    if clock {
        assert!(result["clock"]
            .as_array()
            .is_some_and(|v| (1..=3).contains(&v.len())));
    }
    assert_eq!(result["digest"], super::save_snapshots::digest(&before));
    assert_eq!(std::fs::read(original).unwrap(), before);
    let key = result["preset"].as_str().unwrap();
    assert!(key.ends_with("#2"));
    let expected =
        super::pandora_file::rewrite(std::str::from_utf8(&before).unwrap(), key).unwrap();
    let single = |name: &str| {
        let mut folders = std::fs::read_dir(profile.path().join(name)).unwrap();
        let item = folders.next().unwrap().unwrap().path();
        assert!(folders.next().is_none());
        item
    };
    let project = single("xml_projects");
    let restored = single("xml_recoveries");
    let file = "data/pandora_events.xml";
    assert_eq!(
        std::fs::read(project.join("original").join(file)).unwrap(),
        before
    );
    assert_eq!(
        std::fs::read(project.join("modified").join(file)).unwrap(),
        expected.0.as_bytes()
    );
    assert_eq!(std::fs::read(restored.join(file)).unwrap(), before);
    eprintln!(
        "event preset: {key}, {} edits, {} bytes restored",
        expected.1,
        before.len()
    );
    let config = profile.path().join("config");
    assert_eq!(std::fs::read(config.join("user_data.json")).unwrap(), b"{}");
    let raw = std::fs::read(config.join("pandora_queue_v1.json")).unwrap();
    let plan: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(plan["keys"], result["keys"]);
    assert!(!config.join("pandora_override_v1.json").exists());
}

#[test]
#[ignore = "Requires readable saves, synced frontend and WebView2 with isolated settings"]
fn desktop_quick_copy() {
    use super::save_snapshots::digest;
    use std::fs;
    let profile = isolated_profile();
    let before = disk_map_fingerprints();
    let result = run_desktop(&profile, include_str!("../../tests/desktop_quick_copy.js"));
    assert_eq!(disk_map_fingerprints(), before);
    let original = before
        .iter()
        .find(|(_, hash)| result["source"] == **hash)
        .unwrap()
        .0;
    let raw = fs::read(original).unwrap();
    let table = super::save_table(&raw, false).unwrap();
    assert_eq!(table.len(), result["total"]);
    let targets = result["targets"].as_array().unwrap();
    let config = super::read_config();
    let mut counts = Vec::new();
    for entry in fs::read_dir(profile.path().join("inventory_copies")).unwrap() {
        let dir = entry.unwrap().path();
        let doc: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join("inventory-project.json")).unwrap()).unwrap();
        let bytes = fs::read(dir.join(doc["file"].as_str().unwrap())).unwrap();
        assert_eq!(doc["source_sha256"], digest(&raw));
        assert_eq!(doc["copy_sha256"], digest(&bytes));
        let n = doc["changed"].as_u64().unwrap() as usize;
        counts.push(n);
        let mut expected = raw.clone();
        for t in &targets[2 - n..] {
            let id = t["id"].as_str().unwrap();
            let pos = table.iter().find(|r| r.id == id).unwrap().payload;
            expected[pos..pos + 4]
                .copy_from_slice(&(t["qty"].as_i64().unwrap() as i32).to_le_bytes());
            assert_eq!(config["item_quick_settings"][id]["qty"], t["qty"]);
            assert_eq!(config["item_quick_settings"][id]["lock"], t["lock"]);
        }
        assert_eq!(bytes, expected);
        assert!(doc["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r.get("lock").is_none()));
    }
    counts.sort();
    // The whole-list floor and a single exact target produce identical bytes.
    assert_eq!(counts, [1, 1, 2]);
}

#[test]
#[ignore = "Uses an isolated save and checks two local template placements. Run by itself"]
fn desktop_template_copy() {
    use super::save_snapshots::digest;
    use ctw_structure::save_map::{decode_copy_environment, decode_environment};
    use serde_json::json;
    use std::fs;
    let profile = isolated_profile();
    let sources = disk_map_fingerprints();
    let (path, sha, raw, grid, env, name) = sources
        .iter()
        .filter_map(|(p, hash)| {
            if p.file_name()? != "game1.sav" {
                return None;
            }
            let raw = fs::read(p).unwrap();
            let (grid, env) = decode_environment(&raw).unwrap();
            let name = super::map_copy::template::example(&grid)?;
            Some((p, hash, raw, grid, env, name))
        })
        .next()
        .expect("need a world with a compatible template");
    let folder = path.parent().unwrap();
    // Select a real second fixture by actual feasibility, not by slot number.
    // The first map with temple1 can lack all alternative portal materials.
    let levels = super::local_data::file_root().unwrap().join("Levels");
    let segment = fs::read(levels.join("portal_old.map")).unwrap();
    let tpl = ctw_structure::template::decode(&segment).unwrap();
    let manual = sources
        .iter()
        .find_map(|(path, hash)| {
            let bytes = fs::read(path).ok()?;
            let (map, _, objects) = ctw_structure::save_objects::decode_environment(&bytes).ok()?;
            if !objects
                .objects
                .iter()
                .any(|o| o.id == "portal" && o.anchor().is_some())
            {
                return None;
            }
            let request = ctw_structure::grid_edit::placement::Request {
                left: 0,
                top: 0,
                nearest: true,
                variant: Some(8),
                scope: ctw_structure::grid_edit::generation::Scope::Inner,
            };
            let plan = ctw_structure::grid_edit::placement::plan_in_world(
                &map, &objects, &tpl, &segment, request,
            )
            .ok()?;
            let folder = path.parent()?;
            Some(
                json!({"profile":folder.parent()?,"slot":folder.file_name()?.to_str()?,
            "file":path.file_name()?.to_str()?,"hash":hash,"area":plan.area}),
            )
        })
        .expect("need a world supporting portal_old.map layout 8");
    let info = json!({"profile":folder.parent().unwrap(),"slot":folder.file_name().unwrap().to_str().unwrap(),
        "file":path.file_name().unwrap().to_str().unwrap(),"hash":sha,"width":grid.width,"height":grid.height,"name":name,"manual":manual});
    let script = format!(
        "window.__roomTest={info};\n{}",
        include_str!("../../tests/desktop_template_copy.js")
    );
    let result = run_desktop(&profile, &script);
    assert_eq!(result["manual"], json!(["portal_old.map", 8, 1]));
    assert_eq!(result["layout"], json!([1, 0]));
    assert_eq!(disk_map_fingerprints(), sources);
    assert_eq!(
        fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
    let dirs = fs::read_dir(profile.path().join("map_copies"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect::<Vec<_>>();
    assert_eq!(dirs.len(), 1);
    let doc: serde_json::Value =
        serde_json::from_slice(&fs::read(dirs[0].join("map-project.json")).unwrap()).unwrap();
    let bytes = fs::read(dirs[0].join(doc["file"].as_str().unwrap())).unwrap();
    assert_eq!(doc["fill_groups"].as_array().unwrap().len(), 2);
    assert_eq!(doc["placement_sources"].as_array().unwrap().len(), 2);
    for origin in doc["placement_sources"].as_array().unwrap() {
        assert_eq!(origin["file"], name);
        assert!(origin.get("name").is_none());
        assert_eq!(
            origin["template_sha256"],
            digest(&fs::read(levels.join(&name)).unwrap())
        );
    }
    assert_eq!(doc["source_sha256"], *sha);
    assert_eq!(doc["candidate_sha256"], digest(&bytes));
    assert_eq!(doc["candidate_sha256"], result["hash"]);
    assert_eq!(
        super::map_copy::recover_project(&raw, "game1.sav", sha, &doc).unwrap(),
        bytes
    );
    let (after, overlay) = decode_copy_environment(&raw, &bytes).unwrap();
    assert_eq!(env, overlay);
    assert_eq!(grid.names, after.names);
    let (_, obs) = ctw_structure::save_objects::decode(&raw).unwrap();
    let fixed: std::collections::BTreeSet<_> = obs
        .objects
        .iter()
        .filter_map(|o| o.anchor())
        .map(|a| a.row * grid.width + a.col)
        .collect();
    assert_eq!(result["fixed_cells"], fixed.len());
    assert_eq!(
        ctw_structure::save_objects::decode_derived(&raw, &bytes).unwrap(),
        obs
    );
    for pos in fixed {
        assert_eq!(grid.tiles[pos], after.tiles[pos]);
    }
    let mut changed = 0;
    for (&(a, b), &(x, y)) in grid.tiles.iter().zip(&after.tiles) {
        assert!(a == u16::MAX || a == x);
        assert!(b == u16::MAX || b == y);
        if (a, b) != (x, y) {
            changed += 1;
        }
    }
    assert!(changed > 0);
    assert_eq!(doc["cells"], changed);
    assert_eq!(doc["cells"], result["cells"]);
    assert_eq!(
        ctw_structure::quest_log::parse(&raw).unwrap(),
        ctw_structure::quest_log::parse(&bytes).unwrap()
    );
}

#[test]
#[ignore = "Requires a V1 save and a synced WebView2 frontend. Run by itself"]
fn desktop_generation_copy() {
    use super::save_snapshots::digest;
    use ctw_structure::save_map::{decode_copy_environment, decode_environment};
    use serde_json::json;
    use std::fs;
    let profile = isolated_profile();
    let sources = disk_map_fingerprints();
    let (path, sha) = sources
        .iter()
        .find(|(p, _)| p.file_name().is_some_and(|n| n == "game1.sav"))
        .unwrap();
    let raw = fs::read(path).unwrap();
    let (grid, env) = decode_environment(&raw).unwrap();
    let (pair, expected) = super::map_copy::test_observation(&grid);
    let folder = path.parent().unwrap();
    let info = json!({"profile":folder.parent().unwrap(),"slot":folder.file_name().unwrap().to_str().unwrap(),
        "file":path.file_name().unwrap().to_str().unwrap(),"hash":sha,"pair":pair,"latest":super::room_history::generation::sample_follow_up(&pair)});
    let script = format!(
        "window.__roomTest={info};\n{}",
        include_str!("../../tests/desktop_generation_copy.js")
    );
    let result = run_desktop(&profile, &script);
    assert_eq!(disk_map_fingerprints(), sources);
    assert_eq!(
        fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
    let dirs = fs::read_dir(profile.path().join("map_copies"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect::<Vec<_>>();
    assert_eq!(dirs.len(), 1);
    let doc: serde_json::Value =
        serde_json::from_slice(&fs::read(dirs[0].join("map-project.json")).unwrap()).unwrap();
    assert_eq!(doc["steps"].as_array().unwrap().len(), 2);
    assert_eq!(doc["clear_segments"], 2);
    assert_eq!(doc["source_sha256"], result["source"]);
    assert_eq!(doc["source_sha256"], *sha);
    let bytes = fs::read(dirs[0].join(doc["file"].as_str().unwrap())).unwrap();
    assert_eq!(doc["candidate_sha256"], digest(&bytes));
    let (after, overlay) = decode_copy_environment(&raw, &bytes).unwrap();
    assert_eq!(after, expected);
    assert_eq!(env, overlay);
    assert_eq!(raw.len(), bytes.len());
    assert!((2..=4).contains(&raw.iter().zip(&bytes).filter(|(a, b)| a != b).count()));
    assert_eq!(
        ctw_structure::quest_log::parse(&raw).unwrap(),
        ctw_structure::quest_log::parse(&bytes).unwrap()
    );
}

#[test]
#[ignore = "Requires two eligible records of one type in a cell, a skilled resident and WebView2. Run alone"]
fn desktop_retained_records() {
    use crate::save_project::archive::Standalone;
    use ctw_structure::save_objects::{self, residents};
    use std::{collections::BTreeMap, fmt::Write, fs};
    let profile = isolated_profile();
    let sources = disk_map_fingerprints();
    for (path, hash) in &sources {
        let raw = fs::read(path).unwrap();
        let (map, observation) = save_objects::decode(&raw).unwrap();
        let mut groups = BTreeMap::<_, Vec<u32>>::new();
        for o in &observation.objects {
            if let Some(key) = o.anchor() {
                groups.entry(key).or_default().push(o.serial);
            }
        }
        for group in groups.values().filter(|v| v.len() > 1) {
            let blocked = save_objects::removal_protection(&raw, group).unwrap();
            let eligible: Vec<_> = group
                .iter()
                .copied()
                .filter(|n| !blocked.contains_key(n))
                .collect();
            if eligible.len() < 2 {
                continue;
            }
            let roster = residents::decode(&raw).unwrap();
            let Some(person) = roster.iter().find(|p| !p.skills.is_empty()) else {
                continue;
            };
            let skill = &person.skills[0];
            let file = path.file_name().unwrap().to_str().unwrap();
            let (picked, wrong) = (eligible[0], eligible[1]);
            let plan =
                crate::save_structures::plan::picked_document(&raw, 123, vec![picked]).unwrap();
            let folder = profile.path().join("object_copies").join("sample");
            fs::create_dir_all(&folder).unwrap();
            let kind = Standalone::Objects;
            fs::write(folder.join(kind.manifest()), plan.to_string()).unwrap();
            let copy = save_objects::remove_copy(&raw, &[picked]).unwrap().0;
            fs::write(folder.join(file), &copy).unwrap();
            kind.retain(&folder, file, &raw).unwrap();
            let other = save_objects::remove_copy(&raw, &[wrong]).unwrap().0;
            let amount = if skill.value == 0.0 { 12.5 } else { 0.0 };
            let latest =
                residents::skill_copy(&other, person.serial, &[(&skill.id, skill.value, amount)])
                    .unwrap();
            let observed = profile.path().join("observed_slot");
            fs::create_dir(&observed).unwrap();
            let mut files = super::save_snapshots::fixture_files(path.parent().unwrap()).unwrap();
            files.insert(file.to_owned(), latest.clone());
            for (name, content) in &files {
                fs::write(observed.join(name), content).unwrap();
            }
            let (left, top) = (0..map.width * map.height)
                .map(|i| (i % map.width, i / map.width))
                .find(|&(x, y)| groups.keys().all(|o| (o.col, o.row) != (x, y)))
                .unwrap();
            let selected = crate::save_structures::generation::added::tests::selected(path);
            let info = serde_json::json!({"source":hash,"picked":picked,"wrong":wrong,"person":person.serial,
                "skill":skill.id,"selected":selected,"left":left,"top":top,"coincident":group.len(),
                "groups":groups.len()+1});
            let mut script = format!("window.__retainedTest={info};window.__fixtureBytes='");
            for byte in latest {
                write!(script, "{byte:02x}").unwrap();
            }
            script.push_str("';\n");
            script.push_str(include_str!("../../tests/desktop_retained_records.js"));
            let result = run_desktop(&profile, &script);
            assert_eq!(result["checked"], hash.as_str());
            assert!(super::save_snapshots::fixture_files(&observed).unwrap() == files);
            assert_eq!(disk_map_fingerprints(), sources);
            assert!(fs::read(folder.join(file)).unwrap() == copy);
            assert!(fs::read(folder.join("original").join(file)).unwrap() == raw);
            let mut count = 0;
            for entry in fs::read_dir(profile.path().join("slot_sessions")).unwrap() {
                let session = entry.unwrap().path();
                let original =
                    super::save_snapshots::fixture_files(path.parent().unwrap()).unwrap();
                for side in ["working", "backup"] {
                    let files = super::save_snapshots::fixture_files(
                        &session.join(side).join(&selected.slot),
                    )
                    .unwrap();
                    assert!(files == original);
                }
                count += 1;
            }
            assert_eq!(count, 2);
            return;
        }
    }
    panic!("未找到可独立取出的两条同名同格记录与非空居民技能");
}

#[test]
#[ignore = "Requires a V1 save and the synced frontend in WebView2. Run alone"]
fn desktop_copy_digest() {
    use super::save_snapshots::digest;
    use serde_json::json;
    use std::{fmt::Write, fs};
    let profile = isolated_profile();
    let sources = disk_map_fingerprints();
    let (path, sha) = sources
        .iter()
        .filter(|(p, _)| p.file_name().is_some_and(|n| n == "game1.sav"))
        .min_by_key(|(p, _)| p.metadata().unwrap().len())
        .unwrap();
    let mut bytes = fs::read(path).unwrap();
    let table = super::save_table(&bytes, false).unwrap();
    let row = &table[0];
    let second = &table[1];
    let next: i32 = if row.value == 0 { 1 } else { 0 };
    bytes[row.payload..row.payload + 4].copy_from_slice(&next.to_le_bytes());
    let folder = path.parent().unwrap();
    let info = json!({"profile":folder.parent().unwrap(),"slot":folder.file_name().unwrap().to_str().unwrap(),
        "id":row.id,"qty":next,"source":sha,"expected":digest(&bytes),
        "fields":[row.payload,row.value,second.payload,second.value]});
    // This fixture is injected only into the isolated, hidden test profile.
    // Prepare it independently from both production copy generators.
    let mut script = format!("window.__hashTest={info};window.__fixtureBytes='");
    for byte in bytes {
        write!(script, "{byte:02x}").unwrap();
    }
    script.push_str("';\n");
    script.push_str(include_str!("../../tests/desktop_copy_digest.js"));
    let result = run_desktop(&profile, &script);
    assert_eq!(result["source"], *sha);
    assert_eq!(result["expected"], info["expected"]);
    assert_eq!(disk_map_fingerprints(), sources);
    assert_eq!(
        fs::read(profile.path().join("config/user_data.json")).unwrap(),
        b"{}"
    );
    for (folder, name) in [
        ("inventory_copies", "inventory-project.json"),
        ("save_projects", "save-project.json"),
    ] {
        let exports = fs::read_dir(profile.path().join(folder))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect::<Vec<_>>();
        assert_eq!(exports.len(), 1);
        let doc: serde_json::Value =
            serde_json::from_slice(&fs::read(exports[0].join(name)).unwrap()).unwrap();
        let raw = fs::read(exports[0].join(doc["file"].as_str().unwrap())).unwrap();
        assert_eq!(digest(&raw), info["expected"]);
        assert_eq!(doc["copy_sha256"], info["expected"]);
    }
}

#[test]
#[ignore = "Isolated WebView2 preview and point selection, no wave submitted"]
fn desktop_red_points() {
    let profile = isolated_profile();
    run_desktop(&profile, include_str!("../../tests/desktop_red_points.js"));
}


// Only the opt-in placement test passes a preflight-checked world here.
pub(super) fn run_red_submission(expected: &serde_json::Value) {
    let profile = isolated_profile();
    let script = include_str!("../../tests/desktop_red_submission.js")
        .replace("/*EXPECTED_WAVE*/null", &expected.to_string());
    run_desktop(&profile, &script);
}

pub(super) fn run_workshop_trial(expected: &serde_json::Value, portals: bool) {
    let profile = isolated_profile();
    let template = if portals {
        include_str!("../../tests/desktop_magic_portals.js")
    } else {
        include_str!("../../tests/desktop_magic_collection.js")
    };
    let script = template.replace("/*CHECKED_TRIAL*/null", &expected.to_string());
    run_desktop(&profile, &script);
}

#[test]
#[ignore = "An open world is required. Submits only identical foreground with zero changes."]
fn desktop_map_front_contract() {
    let profile = isolated_profile();
    let result = run_desktop(&profile, include_str!("../../tests/desktop_map_front.js"));
    assert_eq!(result["ok"], true);
    assert_eq!(result["unchanged"], true);
    assert_eq!(result["staleRejected"], true);
    assert_eq!(result["canRestore"], false);
    assert_eq!(result["areaPreview"], true);
    assert_eq!(result["areaNoChange"], true);
    assert_eq!(result["envNoChange"], true);
    assert_eq!(result["scroll"][0], result["scroll"][1]);
}

#[test]
#[ignore = "Active game required. Read only. Uses a temporary WebView and isolated copies of saves."]
fn desktop_workbench() {
    let profile = isolated_profile();
    let result = run_desktop(&profile, include_str!("../../tests/desktop_workbench.js"));
    assert_eq!(result["limits"], 2);
    assert!(result["checks"].as_u64().unwrap_or(0) >= 20);
}

#[test]
#[ignore="Active map and installed scene previews. View controls only."]
fn desktop_map_scenery(){
    let profile=isolated_profile();
    run_desktop(&profile,include_str!("../../tests/desktop_map_scenery.js"));
}

#[test]
#[ignore = "Read-only inventory preview on a loaded game. Cancels before any disassembly."]
fn desktop_inventory_dismantle_preview() {
    let profile = isolated_profile();
    run_desktop(&profile, include_str!("../../tests/desktop_inventory_dismantle.js"));
}

#[test]
#[ignore = "2.0, requires a loaded world. Only temporary config changes and live read-only previews."]
fn desktop_toolbox_v2() {
    let profile = tempfile::tempdir().unwrap();
    ISOLATED_SAVES.set(Vec::new()).unwrap();
    let report = run_desktop(&profile, include_str!("../../tests/desktop_toolbox_v2.js"));
    assert_eq!(report["levels"].as_array().unwrap().len(), 4);
    let config = super::read_config();
    assert_eq!(config["portal_director_presets"], serde_json::json!({}));
}

#[test]
#[ignore = "Read-only loaded game. Changes only the isolated WebView and test category config."]
fn desktop_player_views() {
    let profile = tempfile::tempdir().unwrap();
    ISOLATED_SAVES.set(Vec::new()).unwrap();
    let data = run_desktop(&profile, include_str!("../../tests/desktop_player_views.js"));
    let config = super::read_config();
    assert_eq!(config["categories"], serde_json::json!(["临时分类甲"]));
    assert_eq!(config["category_overrides"], serde_json::json!({}));
    assert_eq!(data["version"], "2.2.0");
}

#[test]
#[ignore = "Read the project's public release using the actual startup timer, in an isolated profile."]
fn desktop_update_live() {
    let profile = tempfile::tempdir().unwrap();
    ISOLATED_SAVES.set(Vec::new()).unwrap();
    run_desktop(&profile, include_str!("../../tests/desktop_update_live.js"));
    assert_eq!(std::fs::read(profile.path().join("config/user_data.json")).unwrap(), b"{}");
}

// Exercise the actual animal picker, with its own nonpersistent WebView.
#[test]
#[ignore = "Read-only animal preview on a loaded world. Requires CTW_ANIMAL_CELL"]
fn desktop_ground_preview(){
    let info=super::get_creature_list();
    assert_eq!(info["ok"],true);
    let pid=info["pid"].as_u64().unwrap();
    let world=info["world_session"].as_str().unwrap();
    let cell=std::env::var("CTW_ANIMAL_CELL").expect("explicit test cell");
    let (x,y)=cell.split_once(',').unwrap();
    let (x,y)=(x.parse::<i32>().unwrap(),y.parse::<i32>().unwrap());
    let species="sheep";
    super::pets::check_direct_pet_entry_for_test();
    let profile=isolated_profile();
    let script=include_str!("../../tests/desktop_ground_animal.js").replace(
        "__GROUND_OPTIONS__",&serde_json::json!({"pid":pid,"world":world,"species":species,
        "col":x,"row":y}).to_string());
    let result=run_desktop(&profile,&script);
    assert_eq!(result["submitted"],false);
    super::pets::check_direct_pet_entry_for_test();
}
#[test]
#[ignore = "Read-only map and batch preview using the current live world, no creatures generated"]
fn desktop_creature_batch_preview() {
    let profile = isolated_profile();
    let result = run_desktop(&profile, include_str!("../../tests/desktop_creature_batch.js"));
    assert_eq!(result["submitted"],false);
    assert_eq!(result["checked"].as_array().unwrap().len(),6);
}

/// Read-only audit across the current catalog, including profiles that require
/// wider space or water. This executable never invokes a spawn command.
#[test]
#[ignore = "Full catalog validation on a loaded world. No submissions"]
fn all_creature_previews_read_only() {
    use super::pets::{animals, PetCell};
    let info=super::get_creature_list();
    assert_eq!(info["ok"],true);
    let pid=info["pid"].as_u64().unwrap() as u32;
    let token=info["world_session"].as_str().unwrap().to_string();
    let map=animals::get_ground_animal_map(pid,token.clone());
    assert_eq!(map["ok"],true,"{}",map["error"]);
    let cat=map["catalog"].as_array().unwrap();
    assert_eq!(cat.len(),320);
    let w=map["width"].as_u64().unwrap() as usize;
    let room=map["headroom"].as_str().unwrap().as_bytes();
    let mut passed=Vec::new();
    let mut blocked=Vec::new();
    // The live world can rain on exposed cells while this full read-only
    // sweep runs. Prefer dry, covered cells without weakening any checks.
    let land=map["terrain"].as_str().unwrap().as_bytes();
    let mut dry:Vec<_>=land.iter().enumerate().filter(|(_,tile)|**tile==b'+').map(|(i,_)|i).collect();
    dry.sort_by_key(|&i|{
        let covered=(1..=(i/w).min(24)).any(|up|land[i-up*w]==b'#');
        (!covered, std::cmp::Reverse(room[i]))
    });
    let pool:Vec<_>=map["water_terrain"].as_str().unwrap().bytes().enumerate()
        .filter(|(_,tile)|*tile==b'+').map(|(i,_)|i).collect();
    for kind in cat.iter().filter(|r|r["enabled"]==true){
        let name=kind["id"].as_str().unwrap();
        let aquatic=kind["water"]==true;
        let wide=kind["wide"]==true;
        let high=kind["height"].as_u64().unwrap() as u8+b'0';
        let required=if kind["single_only"]==true {1}else{3};
        let mut picked:Vec<PetCell>=vec![];
        let specific=kind["area"].is_array();
        let mask=kind["habitat"].as_str().unwrap_or_default();
        let zones:Vec<usize>=if specific {
            map["sites"][mask].as_str().unwrap().bytes().enumerate().filter(|(_,c)|*c==b'+').map(|(i,_)|i).collect()
        }else{vec![]};
        for &index in if specific {&zones}else if aquatic {&pool} else {&dry} {
            if kind["habitat"]=="cave" && map["cave_terrain"].as_str().unwrap().as_bytes()[index]!=b'+' {continue;}
            if kind["kind"]=="hero" && map["hero_terrain"].as_str().unwrap().as_bytes()[index]!=b'+' {continue;}
            if !aquatic && !specific && (room[index]<high || wide &&
                (index%w==0 || index%w+1==w || room[index-1]<high || room[index+1]<high)){continue;}
            let here=PetCell{col:(index%w)as i32,row:(index/w)as i32};
            if picked.iter().any(|p|p.col.abs_diff(here.col)<4&&p.row.abs_diff(here.row)<4){continue;}
            picked.push(here);
            if picked.len()==required{break;}
        }
        if picked.len()<required{blocked.push(format!("{name} · 缺少测试位置"));continue;}
        let result=animals::preview_ground_animal(name.to_string(),picked[0],pid,token.clone(),Some(picked));
        if result["ok"]==true&&result["points"].as_array().is_some_and(|list|list.len()==required)
            && result["species"]==name && result["cross_world"]==kind["cross_world"] {
            passed.push(name);
        }else{blocked.push(format!("{name} · {}",result["error"]));}
        std::thread::sleep(Duration::from_millis(60));
    }
    eprintln!("PREFLIGHT_ONLY {}",serde_json::json!({"ok":passed,"blocked":blocked,"submitted":0,"catalog":cat.len()}));
    assert_eq!(super::get_creature_list()["world_session"],token);
    assert!(passed.contains(&"sheep")&&passed.contains(&"skeleton")&&passed.contains(&"zombie"));
}
