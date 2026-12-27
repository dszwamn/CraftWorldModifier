use super::*;
use crate::save_snapshots::digest;
use ctw_memory::{STEAM_27313933, STEAM_27408575, STEAM_27501645, STEAM_27594712};
use ctw_structure::quest_log::{Entry, Requirement};
use std::fs;

fn quest(at: [u32; 2]) -> Journal {
    Journal {
        listed: 1,
        records: vec![Entry {
            id: "basic_1".into(),
            title_key: "%ExploreTechnologyTitle,#basic".into(),
            description_key: String::new(),
            experience: 9,
            rewards: vec![],
            listed: true,
            position: Some(1),
            requirements: vec![Requirement {
                kind: "technology",
                research: Some(at),
                targets: vec![],
                points: None,
                tunnel: None,
                current: None,
                goal: None,
            }],
        }],
    }
}
#[test]
fn comparison_requires_exact_loaded_pid_and_reviewed_build() {
    for build in [STEAM_27408575, STEAM_27501645, STEAM_27594712] {
        assert_eq!(checked_build(17, build, 17, Some(build)).unwrap(), build);
        assert!(checked_build(0, build, 0, Some(build)).is_err());
        assert!(checked_build(17, build, 18, Some(build)).is_err());
        assert!(checked_build(17, build, 17, None).is_err());
    }
    for build in [STEAM_27313933, STEAM_27594712 + 1] {
        assert!(checked_build(17, build, 17, Some(build)).is_err());
    }
    for (expected, actual) in [
        (STEAM_27501645, STEAM_27594712),
        (STEAM_27594712, STEAM_27501645),
        (STEAM_27408575, STEAM_27594712),
    ] {
        assert!(checked_build(17, expected, 17, Some(actual))
            .unwrap_err()
            .contains("构建"));
    }
}

#[test]
fn research_requires_matching_id_and_position_on_both_sides() {
    let a = quest([1, 2]);
    let b = quest([0, 2]);
    let t1 = Research::from_nodes(vec![([1, 2], "basic".into(), 1, 0.25)]).unwrap();
    let t2 = Research::from_nodes(vec![([1, 2], "basic".into(), 2, 1.0)]).unwrap();
    let t3 = Research::from_nodes(vec![
        ([1, 2], "another".into(), 2, 1.0),
        ([0, 2], "basic".into(), 1, 0.25),
    ])
    .unwrap();
    let result = paired_research(&a, Some(&t1), &a, Some(&t2));
    assert_eq!(result["compared"], 1);
    assert_eq!(result["changes"][0]["before"]["progress"], 0.25);
    assert_eq!(result["changes"][0]["after"]["progress"], 1.0);
    assert_eq!(result["unresolved"], json!([]));
    assert_eq!(
        paired_research(&a, Some(&t1), &a, Some(&t1))["changes"],
        json!([])
    );
    for (row, table) in [(&b, Some(&t3)), (&a, Some(&t3)), (&a, None)] {
        let view = paired_research(&a, Some(&t1), row, table);
        assert_eq!(view["compared"], 0);
        assert_eq!(view["unresolved"], json!(["basic_1"]));
        assert_eq!(view["changes"], json!([]));
    }
}

#[test]
fn changed_file_is_rejected_even_if_name_size_and_timestamp_match() {
    let folder = tempfile::tempdir().unwrap();
    let profile = folder.path().join("saves");
    let slot = profile.join("slot1");
    fs::create_dir_all(&slot).unwrap();
    let file = slot.join("game1.sav");
    fs::write(&file, b"initial!").unwrap();
    let stamp = fs::metadata(&file).unwrap();
    let roots = [profile.clone()];
    let selected = Selected {
        slot: "slot1".into(),
        profile: profile.to_str().unwrap().into(),
        file: "game1.sav".into(),
        modified_ms: crate::file_modified_ms(&stamp),
        size: 8,
        sha256: digest(b"initial!"),
    };
    assert_eq!(selected.read(&roots).unwrap(), b"initial!");
    fs::write(&file, b"changed!").unwrap();
    fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(stamp.modified().unwrap())
        .unwrap();
    assert!(selected.read(&roots).unwrap_err().contains("内容已变化"));
    assert!(run(&selected, 0, STEAM_27408575).is_err());
    assert!(run(&selected, 1, 0).is_err());
    let mut malformed = json!(selected);
    malformed["live"] = json!(true);
    assert!(serde_json::from_value::<Selected>(malformed).is_err());
}

#[test]
#[ignore = "Requires a supported Steam world and an explicitly selected save for comparison"]
fn compare_running_world_and_selected_file() {
    let path = std::path::PathBuf::from(
        std::env::var_os("CTW_LIVE_QUEST_COMPARE").expect("expected selected world"),
    );
    let profile = path.parent().unwrap().parent().unwrap();
    let meta = fs::metadata(&path).unwrap();
    let raw = crate::save_map::stable_file(&path).unwrap();
    let selected = Selected {
        profile: profile.to_str().unwrap().into(),
        slot: path
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .into(),
        file: path.file_name().unwrap().to_str().unwrap().into(),
        size: meta.len(),
        modified_ms: crate::file_modified_ms(&meta),
        sha256: digest(&raw),
    };
    let process = LiveProcess::attach(GAME_EXE).unwrap();
    let pid = process.pid;
    let build = quest_build(process.read_only_build()).unwrap();
    assert!(run(&selected, pid + 1, build).unwrap_err().contains("进程"));
    let stale_build = if build == STEAM_27594712 {
        STEAM_27501645
    } else {
        STEAM_27594712
    };
    assert!(run(&selected, pid, stale_build)
        .unwrap_err()
        .contains("构建"));
    let response = run(&selected, pid, build).unwrap();
    assert_eq!(response["build"], build);
    assert_eq!(response["pid"], pid);
    assert_eq!(response["source"], json!(selected));
    assert_eq!(response["read_only"], true);
    assert_eq!(response["same_world_confirmed"], false);
    assert!(response["reward_claimed"].is_null());
    assert_eq!(response["fields"]["ok"], true);
    assert_eq!(response["quests"]["ok"], true);
    eprintln!("journal disk/live {} -> {}, listed {} -> {}, {} changes. Research {} comparable, {} changed, {} unresolved. Events {} -> {}, {} changes.",
        response["before_count"],response["after_count"],response["quests"]["before"],response["quests"]["after"],
        response["quests"]["changes"].as_array().unwrap().len(),response["research"]["compared"],
        response["research"]["changes"].as_array().unwrap().len(),response["research"]["unresolved"].as_array().unwrap().len(),
        response["fields"]["before"],response["fields"]["after"],response["fields"]["changes"].as_array().unwrap().len());
    assert_eq!(crate::save_map::stable_file(&path), Some(raw));
}

#[test]
fn mismatched_map_dimensions_are_rejected() {
    let dim = (1, 2, 230, 100, 13800.0, 6000.0);
    assert!(check_map(230, 100, dim).is_ok());
    assert!(check_map(100, 230, dim).is_err());
}
