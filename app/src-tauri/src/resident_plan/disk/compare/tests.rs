use super::*;

#[test]
fn cannot_turn_an_unreadable_roster_into_an_empty_one() {
    assert!(files(&[], &[]).unwrap_err().contains("前一份"));
    let empty = compare(&[], &[]).unwrap();
    assert_eq!(empty["matched"], 0);
    assert_eq!(empty["changes"], json!([]));
}

#[test]
fn configured_resident_snapshot_pairs_and_ambiguous_keys() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _isolated = crate::test_saves::isolated();
    let mut totals = [0usize; 10];
    let mut exercised = false;
    for path in crate::save_map::paths(&crate::save_roots()) {
        let current = std::fs::read(&path).unwrap();
        let Ok(backup) = std::fs::read(path.with_extension("sav.bak")) else {
            continue;
        };
        let d = files(&backup, &current).unwrap();
        let backwards = files(&current, &backup).unwrap();
        let x = d["changes"].as_array().unwrap();
        let y = backwards["changes"].as_array().unwrap();
        assert_eq!(x.len(), y.len());
        for (a, b) in x.iter().zip(y) {
            assert_ne!(a["before"], a["after"]);
            assert_eq!(a["before"], b["after"]);
            assert_eq!(a["after"], b["before"]);
            for key in ["serial", "kind", "key", "name", "label"] {
                assert_eq!(a[key], b[key]);
            }
            totals[match a["kind"].as_str().unwrap() {
                "identity" => 6,
                "skill" => 7,
                "equipment" => 8,
                "carried" => 9,
                _ => unreachable!(),
            }] += 1;
        }
        let count = |k: &str| d[k].as_u64().unwrap() as usize;
        totals[0] += 1;
        totals[1] += count("before");
        totals[2] += count("after");
        totals[3] += count("matched");
        totals[4] += count("conflicts");
        totals[5] += x.len();
        assert_eq!(
            count("before"),
            count("matched") + count("old_only") + count("conflicts")
        );
        assert_eq!(
            count("after"),
            count("matched") + count("new_only") + count("conflicts")
        );
        let rows = residents::decode(&current).unwrap();
        assert_eq!(rows.len(), count("after"));
        let mut reversed = rows.clone();
        reversed.reverse();
        assert_eq!(compare(&rows, &reversed).unwrap()["changes"], json!([]));
        if exercised {
            continue;
        }
        let Some(old) = rows.iter().find(|p| !p.skills.is_empty()) else {
            continue;
        };
        let sample = std::slice::from_ref(old);
        assert!(files(&current, &[1, 2, 3]).unwrap_err().contains("后一份"));
        assert!(compare(sample, &[old.clone(), old.clone()]).is_err());
        let mut edited = old.clone();
        edited.skills[0].value = 0.;
        edited.carried = vec!["rock".into(), "rock".into(), "wood".into()];
        edited.equipment[0].1 = String::new();
        let mut actual = edited.clone();
        actual.skills.remove(0);
        actual.equipment[0].1 = "helmet".into();
        actual.carried = vec!["wood".into(), "rock".into()];
        let diff = compare(std::slice::from_ref(&edited), std::slice::from_ref(&actual)).unwrap();
        let fields = diff["changes"].as_array().unwrap();
        assert_eq!(fields.len(), 3);
        assert_eq!(fields[0]["before"].as_f64(), Some(0.));
        assert!(fields[0]["after"].is_null());
        assert!(fields[1]["before"].is_null());
        assert_eq!(fields[1]["after"]["id"], "helmet");
        assert_eq!(fields[2]["before"], 2);
        assert_eq!(fields[2]["after"], 1);
        actual.carried.reverse();
        assert_eq!(
            compare(std::slice::from_ref(&edited), std::slice::from_ref(&actual)).unwrap(),
            diff
        );
        for i in 0..4 {
            let mut other = actual.clone();
            match i {
                0 => other.serial ^= 1,
                1 => other.name_index ^= 1,
                2 => other.custom_name.push('甲'),
                _ => other.female = !other.female,
            }
            let report = compare(sample, &[other]).unwrap();
            assert_eq!(report["matched"], 0);
            assert_eq!(report["conflicts"], usize::from(i != 0));
            assert!(report["changes"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["kind"] == "identity"));
            assert_eq!(
                report["changes"].as_array().unwrap().len(),
                if i == 0 { 2 } else { 1 }
            );
        }
        exercised = true;
    }
    eprintln!("snapshot pairs / before / after / matched / collisions / fields / identity / skills / gear / bag: {totals:?}");
    assert!(exercised && totals[0] > 0);
}
