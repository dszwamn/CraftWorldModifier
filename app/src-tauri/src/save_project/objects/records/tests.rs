use super::*;

fn object(serial: u32, marker: u64) -> Object {
    Object {
        id: "pillar".into(),
        col: 4,
        row: 2,
        serial,
        marker,
        on_map: true,
    }
}

fn observation(objects: Vec<Object>) -> Observation {
    Observation {
        objects,
        rooms: Vec::new(),
    }
}

fn outcome_for(kept: &[u32], next: Option<Vec<Object>>) -> Value {
    let original = observation(vec![object(11, 1011), object(12, 1012), object(13, 1013)]);
    let expected = Target {
        id: "pillar".into(),
        col: 4,
        row: 2,
        original: vec![11, 12, 13],
        kept: kept.to_vec(),
    };
    let next = next.map(observation);
    compare(&[expected], next.as_ref().map(|v| (&original, v))).remove(0)
}

#[test]
fn count_agreement_does_not_hide_changed_serials_or_markers() {
    let check = |objects| outcome_for(&[13], Some(objects));
    assert_eq!(check(vec![object(13, 1013)])["status"], 0);
    assert_eq!(
        check(vec![object(13, 1013), object(11, 1011), object(12, 1012)])["status"],
        1
    );
    assert_eq!(check(vec![])["status"], 2);
    assert_eq!(outcome_for(&[13], None)["status"], 3);
    for wrong in [
        vec![object(12, 1012)],
        vec![object(33, 1013)],
        vec![object(13, 1000)],
        vec![object(11, 1012), object(12, 1011), object(13, 1013)],
        vec![object(13, 1013), object(11, 1011), object(17, 1017)],
    ] {
        let row = check(wrong);
        assert_eq!(row["status"], RECORD_MISMATCH);
        assert!(row.get("record_alerts").is_none());
    }
}

#[test]
fn elsewhere_and_repeated_markers_cannot_be_used_as_identity() {
    let relocated = Object {
        col: 1,
        ..object(31, 1011)
    };
    let moving = Object {
        id: "goblin_airship".into(),
        ..object(12, 2012)
    };
    let camp = Object {
        id: "frostling_camp".into(),
        row: -1,
        on_map: false,
        ..object(88, 1013)
    };
    let row = outcome_for(&[13], Some(vec![object(13, 1013), relocated, moving, camp]));
    assert_eq!(row["status"], RECORD_MISMATCH);
    assert_eq!(
        row["record_alerts"],
        json!({"reused":[12],"elsewhere":[11],"repeated":[13]})
    );
    assert!(!row.to_string().contains("1011"));
    let moved = Object {
        row: 4,
        ..object(13, 1013)
    };
    let empty = outcome_for(&[], Some(vec![moved]));
    assert_eq!(empty["actual"], 0);
    assert_eq!(empty["status"], RECORD_MISMATCH);
    assert_eq!(
        empty["record_alerts"],
        json!({"reused":[13],"elsewhere":[13],"repeated":[]})
    );
    let before = observation(vec![
        object(11, 0),
        object(12, u64::MAX),
        object(13, 77),
        object(14, 77),
    ]);
    let after = observation(vec![
        Object {
            col: 7,
            ..object(25, 0)
        },
        Object {
            col: 7,
            ..object(26, u64::MAX)
        },
        Object {
            col: 7,
            ..object(27, 77)
        },
    ]);
    let target = Target {
        id: "pillar".into(),
        col: 4,
        row: 2,
        original: vec![11, 12, 13, 14],
        kept: vec![],
    };
    let result = compare(&[target], Some((&before, &after)));
    assert_eq!(result[0]["status"], 0);
    assert!(result[0].get("record_alerts").is_none());
}

#[test]
fn configured_same_cell_wrong_removal_is_flagged_in_the_later_file() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    use crate::save_project::{follow_up, Plan, Review, Source};
    use ctw_structure::save_objects;
    let _scope = crate::test_saves::isolated();
    let roots = crate::test_saves::current().unwrap();
    let mut total = [0usize; 3];
    for path in crate::save_map::paths(&roots) {
        let raw = crate::save_map::stable_file(&path).unwrap();
        let (_, table) = save_objects::decode(&raw).unwrap();
        let index = Index::new(&table);
        for group in index.groups.values().filter(|v| v.len() > 1) {
            total[0] += 1;
            let blocked = save_objects::removal_protection(&raw, group).unwrap();
            let eligible = group
                .iter()
                .filter(|n| !blocked.contains_key(n))
                .copied()
                .collect::<Vec<_>>();
            if eligible.len() < 2 {
                total[1] += 1;
                continue;
            }
            let doc = crate::save_structures::plan::picked_document(&raw, 123, vec![eligible[0]])
                .unwrap();
            let name = path.file_name().unwrap().to_str().unwrap();
            let source = Source::retained(name, &crate::save_snapshots::digest(&raw));
            let plan = Plan {
                objects: Some(doc),
                ..Plan::default()
            };
            let review = Review::build(&source, &raw, plan).unwrap();
            let (wrong, _) = save_objects::remove_copy(&raw, &[eligible[1]]).unwrap();
            for (copy, status) in [(&review.bytes, 0), (&raw, 1), (&wrong, RECORD_MISMATCH)] {
                let report = json!(follow_up::compare(&raw, &review, copy).unwrap());
                assert_eq!(report["object_targets"][0]["status"], status);
                assert!(report["layers"].as_array().unwrap().is_empty());
                assert_eq!(report["objects"]["rooms_changed"], false);
            }
            assert!(crate::save_map::stable_file(&path).unwrap() == raw);
            total[2] += 1;
        }
    }
    eprintln!(
        "same-cell groups / excluded / checked correct, unchanged and wrong record {total:?}"
    );
    assert_eq!(total[0], total[1] + total[2]);
}
