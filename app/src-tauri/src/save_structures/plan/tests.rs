use super::*;
use crate::{
    object_review::archive::compare_object_archive, room_history::generation::sample_world,
};
use ctw_structure::room_review::World;

fn a(id: &str, col: usize, row: usize) -> Anchor {
    Anchor {
        id: id.to_owned(),
        col,
        row,
    }
}
fn artificial(orders: Vec<usize>, action: Action) -> Plan {
    let before = vec![
        a("door", 1, 1),
        a("tree", 1, 1),
        a("door", 1, 1),
        a("rock", 6, 5),
    ];
    let projection = project_records(9, 8, &before, &orders, action).unwrap();
    let mut p = Plan {
        format: FORMAT.into(),
        read_only: true,
        executed: false,
        source_sha256: "a".repeat(64),
        captured_ms: 150,
        width: 9,
        height: 8,
        outside: 0,
        moving: 0,
        before,
        selected: orders,
        projection,
        sha256: String::new(),
    };
    p.sha256 = p.checksum().unwrap();
    p
}
fn later(p: &Plan, objects: Vec<Anchor>) -> String {
    sample_world(
        World {
            width: p.width,
            height: p.height,
            tiles: vec![(u16::MAX, u16::MAX); p.width * p.height],
            materials: Default::default(),
            objects,
        },
        p.captured_ms + 100,
    )
}
pub(crate) fn example() -> Value {
    let p = artificial(vec![2], Action::Remove);
    let goal = p.projection.expected.clone();
    let last = later(&p, goal);
    let result = compare_object_archive(serde_json::to_string(&p).unwrap(), last.clone());
    json!({"document":p,"latest":last,"result":result})
}

#[test]
fn later_counts_do_not_identify_coincident_instances() {
    for (indices, action) in [
        (vec![0], Action::Remove),
        (vec![0, 2], Action::Remove),
        (vec![2], Action::Copy { left: 4, top: 2 }),
    ] {
        let p = artificial(indices, action);
        let doc = serde_json::to_string(&p).unwrap();
        let compare = |objects| compare_object_archive(doc.clone(), later(&p, objects));
        let expected = compare(p.projection.expected.clone());
        assert_eq!(expected["ok"], true, "{expected}");
        assert_eq!(expected["same_instances_confirmed"], false);
        assert_eq!(expected["check"]["matched"], 1);
        assert_eq!(expected["check"]["targets"], 1);
        assert_eq!(expected["check"]["protected_loss"], 0);
        assert_eq!(compare(p.before.clone())["check"]["unchanged"], 1);
        let mut less = p.projection.expected.clone();
        less.retain(|a| a.id != "tree");
        assert_eq!(compare(less)["check"]["protected_loss"], 1);
        let mut partial = p;
        partial.outside = 1;
        partial.sha256 = partial.checksum().unwrap();
        let text = serde_json::to_string(&partial).unwrap();
        assert_eq!(Plan::parse(&text).unwrap(), partial);
        assert_eq!(
            compare_object_archive(text, later(&partial, vec![]))["ok"],
            false
        );
    }
}

#[test]
fn reparse_checks_the_projection_even_if_the_checksum_is_recomputed() {
    let good = artificial(vec![0, 2], Action::Remove);
    let raw = serde_json::to_string(&good).unwrap();
    assert_eq!(Plan::parse(&raw).unwrap(), good);
    assert!(Plan::parse(&raw.replace("door", "rock")).is_err());
    let mut unknown = json!(good);
    unknown["exec"] = json!(true);
    assert!(Plan::parse(&unknown.to_string()).is_err());
    for corrupt in 0..13 {
        let mut p = artificial(vec![0, 2], Action::Remove);
        match corrupt {
            0 => p.read_only = false,
            1 => p.executed = true,
            2 => p.selected.reverse(),
            3 => p.selected.push(2),
            4 => p.selected = vec![0, 9],
            5 => p.projection.expected.clear(),
            6 => p.projection.copies.push(a("tree", 2, 2)),
            7 => p.projection.area.right += 1,
            8 => p.captured_ms = 0,
            9 => p.source_sha256 = "Z".repeat(64),
            10 => p.before[0].id = "dwarf_ghost".into(),
            11 => p.moving = usize::MAX,
            _ => p.outside = 20000,
        }
        p.sha256 = p.checksum().unwrap();
        assert!(
            Plan::parse(&serde_json::to_string(&p).unwrap()).is_err(),
            "{corrupt}"
        );
    }
}

pub(crate) fn fixture(raw: &[u8], time: u64, selection: Selection) -> Value {
    let (p, serials) = build(raw, time, selection).unwrap();
    let result = p.receipt(&serials);
    json!({"document":p,"result":result})
}

pub(crate) fn desktop_fixture(path: &Path) -> Value {
    let raw = crate::save_map::stable_file(path).unwrap();
    let time = crate::file_modified_ms(&fs::metadata(path).unwrap());
    let (_, table) = save_objects::decode(&raw).unwrap();
    let serial = table
        .objects
        .iter()
        .find(|a| a.anchor().is_some())
        .unwrap()
        .serial;
    fixture(
        &raw,
        time,
        Selection::Picked {
            serials: vec![serial],
        },
    )
}

#[test]
fn configured_save_plans_match_exact_sources_after_reopening() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _isolated = crate::test_saves::isolated();
    let dir = tempfile::tempdir().unwrap();
    let roots = crate::save_roots();
    let mut totals = [0usize; 6];
    for path in crate::save_map::paths(&roots) {
        let raw = crate::save_map::stable_file(&path).unwrap();
        let (map, table) = save_objects::decode(&raw).unwrap();
        let parent = path.parent().unwrap();
        let s = Selected {
            profile: parent.parent().unwrap().to_str().unwrap().into(),
            slot: parent.file_name().unwrap().to_str().unwrap().into(),
            file: path.file_name().unwrap().to_str().unwrap().into(),
            size: raw.len() as u64,
            modified_ms: crate::file_modified_ms(&fs::metadata(&path).unwrap()),
            sha256: digest(&raw),
        };
        let objects = &table.objects;
        let fixed: Vec<_> = objects.iter().filter(|o| o.anchor().is_some()).collect();
        let dup = fixed.iter().rev().copied().find(|o| {
            fixed
                .iter()
                .any(|x| x.serial != o.serial && x.anchor() == o.anchor())
        });
        let picked = dup.unwrap_or(fixed[0]);
        let (left, top) = (0..map.tiles.len())
            .map(|i| (i % map.width, i / map.width))
            .find(|&(x, y)| {
                !objects
                    .iter()
                    .any(|o| o.col == x as i32 && o.row == y as i32)
            })
            .unwrap();
        totals[0] += 1;
        totals[1] += usize::from(dup.is_some());
        let serials = vec![picked.serial];
        for sel in [
            Selection::Picked {
                serials: serials.clone(),
            },
            Selection::Copy {
                serials: serials.clone(),
                left,
                top,
            },
        ] {
            let mut receipt = save(&roots, &s, sel, dir.path()).unwrap();
            let file = PathBuf::from(
                receipt
                    .as_object_mut()
                    .unwrap()
                    .remove("path")
                    .unwrap()
                    .as_str()
                    .unwrap(),
            );
            let text = fs::read_to_string(&file).unwrap();
            let p = Plan::parse(&text).unwrap();
            for key in [
                "serial", "marker", "address", "profile", "slot", "path", "pid",
            ] {
                assert!(!text.contains(&format!("\"{key}\":")));
            }
            assert_eq!(restore(&roots, &s, &text).unwrap(), receipt);
            assert_eq!(receipt["serials"], json!(serials));
            totals[2] += 1;
            totals[3] += p.projection.copies.len();
            let review = compare_object_archive(text.clone(), later(&p, p.before.clone()));
            if p.outside > 0 {
                assert_eq!(review["ok"], false);
                totals[4] += 1;
            } else {
                assert_eq!(review["check"]["unchanged"], 1, "{review}");
            }
            if totals[0] == 1 {
                let mut bad = Plan::parse(&text).unwrap();
                bad.source_sha256 = "0".repeat(64);
                bad.sha256 = bad.checksum().unwrap();
                assert!(restore(&roots, &s, &serde_json::to_string(&bad).unwrap()).is_err());
                let mut changed = Plan::parse(&text).unwrap();
                changed.moving += 1;
                changed.sha256 = changed.checksum().unwrap();
                let text = serde_json::to_string(&changed).unwrap();
                assert!(Plan::parse(&text).is_ok());
                assert!(restore(&roots, &s, &text).is_err());
            }
        }
        for invalid in [
            Selection::Picked {
                serials: vec![picked.serial, picked.serial],
            },
            Selection::Copy {
                serials: serials.clone(),
                left: picked.col as usize,
                top: picked.row as usize,
            },
            Selection::Matched {
                template_key: "a".repeat(64),
            },
        ] {
            assert!(save(&roots, &s, invalid, dir.path()).is_err());
            totals[5] += 1;
        }
        assert_eq!(s.read(&roots).unwrap(), raw);
    }
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), totals[2]);
    assert!(totals[0] > 0);
    eprintln!("saved object plans: worlds, duplicate worlds, reopened, copies, outside refused later, invalid {totals:?}");
}
