use super::*;
use crate::{save_map::paths, save_structures::generation::added::tests::selected};

#[test]
fn empty_or_invalid_record_supplies_no_arrival_evidence() {
    assert!(arrivals(b"bad header", b"").is_empty());
    let empty = Log {
        day: 1,
        rows: Vec::new(),
    };
    let (types, names) = dictionary(&[&empty], &Value::Null);
    assert_eq!((types, names), (json!([]), json!([])));
    assert_eq!(standard_title("dwarf_new"), Some("矮人到达"));
    assert_eq!(standard_title("unknown"), None);
}

#[test]
fn selected_world_and_adjacent_history() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _scope = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let mut stats = [0usize; 12];
    let mut checked_missing = false;
    let mut checked_dictionary = false;
    for path in paths(&roots) {
        let selected = selected(&path);
        let mut world = json!(selected);
        world.as_object_mut().unwrap().remove("sha256");
        let read = |v| read_saved_chronicle(serde_json::from_value(v).unwrap());
        let report = read(world.clone());
        assert_eq!(report["ok"], true, "{}", report["error"]);
        assert_eq!(report["source"], json!(selected));
        assert_eq!(report["current"]["sha256"], selected.sha256);
        assert_eq!(report["same_world_confirmed"], false);
        let raw = selected.read(&roots).unwrap();
        let current = chronicle::inspect(&raw).unwrap();
        let rows = report["current"]["rows"].as_array().unwrap();
        assert_eq!(rows.len(), current.rows.len());
        assert!(rows.iter().all(|r| r.get("icon").is_none()));
        stats[0] += 1;
        stats[1] += rows.len();
        stats[2] += usize::from(report["current"]["roster_matches"] == true);
        stats[3] += usize::from(selected.file != "game1.sav");
        for typ in report["types"].as_array().unwrap() {
            match typ["group"].as_str().unwrap() {
                "waves" => stats[4] += 1,
                "pandora" => stats[5] += 1,
                "other" | "people" => (),
                v => panic!("{v}"),
            }
        }
        if !checked_dictionary {
            if let Some(row) = current.rows.iter().find(|r| !r.standard) {
                let (types, _) = dictionary(
                    &[&current],
                    &json!({"events":[
                    {"id":row.id,"title":"重复","key":"a"},
                    {"id":row.id,"title":"重复","key":"a#2"}]}),
                );
                let found = types
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|t| t["id"] == row.id && t["standard"] == false)
                    .unwrap();
                assert_eq!(found["keys"], json!(["a", "a#2"]));
                assert_eq!(found["group"], "pandora");
                checked_dictionary = true;
            }
        }
        let mut stale = world.clone();
        stale["size"] = json!(selected.size + 1);
        assert_eq!(read(stale)["ok"], false);
        if let Some(old) = report["backup"].as_object() {
            let file = path.with_extension("sav.bak");
            let previous = std::fs::read(&file).unwrap();
            let prior = chronicle::inspect(&previous).unwrap();
            assert_eq!(old["sha256"], digest(&previous));
            let expected = current.common_prefix(&prior);
            assert_eq!(report["common"], expected);
            stats[6] += 1;
            stats[7] += usize::from(expected == prior.rows.len());
            stats[8] += current.rows.len() - expected;
            stats[9] += prior.rows.len() - expected;
            stats[10] += arrivals(&previous, &raw)
                .values()
                .map(Vec::len)
                .sum::<usize>();
            if !checked_missing {
                // Only the captured, temporary backup is moved for this case.
                let away = path.with_extension("sav.paused");
                std::fs::rename(&file, &away).unwrap();
                let single = read(world);
                std::fs::rename(&away, &file).unwrap();
                assert_eq!(single["ok"], true);
                assert_eq!(single["current"], report["current"]);
                assert!(
                    single["reason"].is_string()
                        && single["backup"].is_null()
                        && single["common"].is_null()
                );
                checked_missing = true;
            }
        } else {
            stats[11] += 1;
        }
        assert_eq!(selected.read(&roots).unwrap(), raw);
    }
    eprintln!("worlds/rows/roster/second/wave-types/catalog-types/pairs/old-prefix/current-tail/old-tail/arrivals/missing {stats:?} duplicate_case={checked_dictionary}, missing_case={checked_missing}");
    assert!(stats[0] > 0);
}
