use super::*;
use crate::{save_map::paths, save_structures::generation::added::tests::selected};
use std::fs;

fn input(v: Value) -> Vec<Rule> {
    serde_json::from_value(v).unwrap()
}

#[test]
fn disk_rules_share_trigger_edges_but_never_consume_form_samples() {
    for v in [
        json!([{"key":"gold_fixed","target":15,"base":123}]),
        json!([{"key":"gold_floor","target":15},{"key":"gold_range","target":0,"upper":10}]),
        json!([{"key":"mana_reserve","target":30,"upper":30}]),
        json!([{"key":"item_floor","target":2,"item":"money"}]),
        json!([{"key":"item_floor","target":2,"item":"wood"},{"key":"item_lock","target":1,"item":"wood"}]),
        json!([{"key":"pandora","target":17}]),
        json!([{"key":"game_speed","target":2}]),
        json!([{"key":"infinite_items"}]),
    ] {
        assert!(for_save(&input(v)).is_err());
    }
    let rules = for_save(&input(json!([
        {"key":"gold_range","target":3,"upper":8},
        {"key":"mana_reserve","target":30,"upper":80},
        {"key":"item_floor","item":"coal","target":4},
        {"key":"item_lock","item":"wood","target":5}
    ])))
    .unwrap();
    for (n, expected) in [(1., 3.), (3., 3.), (6., 6.), (9., 8.)] {
        assert_eq!(rules[0].target(n, None, None).unwrap(), expected);
    }
    assert_eq!(rules[1].target(60., None, Some(200.)).unwrap(), 60.);
    assert_eq!(rules[1].target(59., None, Some(200.)).unwrap(), 160.);
    assert_eq!(rules[2].target(7., None, None).unwrap(), 7.);
    assert_eq!(rules[3].target(7., None, None).unwrap(), 5.);
}

#[test]
fn configured_rules_recompute_on_both_worlds_and_refuse_a_rotated_backup() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _scope = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let mut tested = [false; 2];
    let mut observations = [0; 4];
    for path in paths(&roots) {
        let source = Source::selected(&selected(&path));
        let raw = source.read(&roots).unwrap();
        let backup = crate::save_structures::backup_path(&path).unwrap();
        if !backup.is_file() {
            continue;
        }
        let gold = input(json!([{"key":"gold_lock"}]));
        let r = prepare(&roots, &source, &gold, None).unwrap();
        observations[0] += 1;
        observations[1] += r["changed"].as_u64().unwrap();
        let checked = input(json!([{"key":"mana_lock"},{"key":"xp_lock"},{"key":"maximum_lock"}]));
        if let Ok(out) = prepare(&roots, &source, &checked, None) {
            observations[2] += 1;
            observations[3] += out["changed"].as_u64().unwrap();
        }
        let index = usize::from(crate::save_tables::secondary(&raw));
        if tested[index] {
            continue;
        }
        let frame = Frame::read(&raw).unwrap();
        let money = frame.value((Field::Gold, 0)).unwrap() as i64;
        let items = save_table(&raw, false).unwrap();
        let wood = items.iter().find(|r| r.id == "wood").unwrap();
        let target = if wood.value > 0 { wood.value - 1 } else { 1 };
        let time = if frame.value((Field::Time, 0)).unwrap() == 60. {
            61
        } else {
            60
        };
        let batch = input(json!([
            {"key":"gold_fixed","target":money^1},
            {"key":"item_lock","item":"wood","target":target},
            {"key":"game_time","target":time},
            {"key":"mana_reserve","target":0,"upper":100}
        ]));
        let result = prepare(&roots, &source, &batch, None).unwrap();
        assert_eq!(result["changed"], 3);
        assert_eq!(result["backup_sha256"], Value::Null);
        let stamp = result["stamp"].as_str().unwrap();
        let confirmed = prepare(&roots, &source, &batch, Some(stamp)).unwrap();
        assert_eq!(result, confirmed);
        assert!(prepare(&roots, &source, &gold, Some(stamp)).is_err());
        let project = &result["review"]["project"];
        let reviewed = Review::import(&roots, &source, &project.to_string()).unwrap();
        assert_eq!(reviewed.info(), result["review"]);
        let next = Frame::read(&reviewed.bytes).unwrap();
        assert_eq!(next.value((Field::Gold, 0)).unwrap(), (money ^ 1) as f64);
        assert_eq!(next.value((Field::Time, 0)).unwrap(), time as f64);
        assert_eq!(
            next.value((Field::Mana, 0)).unwrap(),
            frame.value((Field::Mana, 0)).unwrap()
        );
        for (a, b) in items
            .iter()
            .zip(save_table(&reviewed.bytes, false).unwrap())
        {
            assert_eq!(a.id, b.id);
            assert_eq!(
                b.value,
                match a.id.as_str() {
                    "wood" => target,
                    "money" => money ^ 1,
                    _ => a.value,
                }
            );
        }
        let unchanged = input(
            json!([{"key":"coin_min","target":0},{"key":"item_floor","item":"wood","target":0}]),
        );
        let none = prepare(&roots, &source, &unchanged, None).unwrap();
        assert_eq!(none["changed"], 0);
        assert!(none["review"].is_null());
        assert!(prepare(
            &roots,
            &source,
            &input(json!([{"key":"item_floor","item":"ctw_missing_item","target":10}])),
            None
        )
        .is_err());
        assert!(prepare(
            &roots,
            &source,
            &input(json!([{"key":"game_time","target":620}])),
            None
        )
        .is_err());
        // Rotate only the captured test copy. Even when other fields are
        // identical the previous review may not be accepted again.
        let original = fs::read(&backup).unwrap();
        fs::write(&backup, &raw).unwrap();
        let same = prepare(&roots, &source, &gold, None).unwrap();
        assert_eq!(same["changed"], 0);
        fs::write(&backup, &reviewed.bytes).unwrap();
        assert!(prepare(&roots, &source, &gold, same["stamp"].as_str())
            .unwrap_err()
            .contains("变化"));
        let rotated = prepare(&roots, &source, &gold, None).unwrap();
        assert_eq!(rotated["changed"], 1);
        assert_eq!(
            rotated["rows"][0]["reference"].as_f64(),
            Some((money ^ 1) as f64)
        );
        assert!(rotated["review"]["project"]["plan"]["inventory"].is_null());
        fs::write(&backup, original).unwrap();
        assert_eq!(source.read(&roots).unwrap(), raw);
        tested[index] = true;
        eprintln!(
            "rules: {} ordinary changes, {} unselected inventory entries, {} quests",
            result["changed"],
            items.len() - 2,
            project["quests"]
        );
    }
    eprintln!(
        "paired rules: {} worlds, {} gold differences, {} compatible mana/xp pairs, {} differences",
        observations[0], observations[1], observations[2], observations[3]
    );
    assert!(observations[0] > 0 && observations[2] > 0 && tested.into_iter().all(|ok| ok));
}
