use super::*;
use crate::save_map::stable_file;
use ctw_structure::{
    object_plan::Area,
    save_objects::{Object, Room},
};
const EMPTY: u16 = u16::MAX;

fn object(id: &str, serial: u32, col: i32) -> Object {
    Object {
        id: id.into(),
        col,
        row: 1,
        marker: serial.into(),
        serial,
        on_map: true,
    }
}
fn frame(material: u16, serial: u32) -> Frame {
    let wall = material + 1;
    let mut tiles = vec![(EMPTY, EMPTY); 30];
    tiles[7] = (wall, material); // only inner belongs to this template
    tiles[8] = (material, material);
    tiles[9] = (wall, EMPTY); // a hole within the same registration
    tiles[29] = (material, EMPTY);
    let map = SaveMap {
        width: 6,
        height: 5,
        names: BTreeMap::from([(material, "rock".into()), (wall, "wood".into())]),
        tiles,
    };
    let area = Area {
        left: 1,
        top: 1,
        right: 3,
        bottom: 2,
    };
    let gate = object("door", serial, 1);
    let outline = Outline {
        area,
        expected: vec![
            (0, None, Some(material)),
            (1, Some(material), Some(material)),
        ],
        objects: vec![gate.anchor().unwrap()],
    };
    let table = Observation {
        objects: vec![gate, object("tree", 42, 1), object("goblin_airship", 70, 1)],
        rooms: vec![Room { kind: 0, area }],
    };
    let label = "door.map".to_string();
    let key = identity(&map, &outline, &label, 0).unwrap();
    let world = generation::world(map, &table).unwrap();
    Frame {
        world,
        objects: table,
        patterns: vec![Pattern {
            index: 0,
            label,
            outline,
            serials: vec![serial],
            key,
        }],
        candidates: 0,
        warning: Value::Null,
    }
}
fn without_registration(f: &mut Frame) {
    f.patterns.clear();
    f.objects.rooms.clear();
}

#[test]
fn vanished_room_preserves_the_other_side_holes_and_unselected_objects() {
    let first = frame(1, 17);
    let mut later = frame(8, 17);
    without_registration(&mut later);
    later.world.tiles[7].1 = EMPTY;
    later.world.tiles[8] = (EMPTY, EMPTY);
    later.world.objects.remove(0);
    later.objects.objects.remove(0);
    let pair = compare(&first, &later).unwrap();
    assert_eq!(pair["before"]["moving"], 1);
    assert_eq!(pair["after"]["moving"], 1);
    assert_eq!(pair["rows"].as_array().unwrap().len(), 1);
    let room = &pair["rows"][0];
    assert_eq!(room["before_index"], 0);
    assert!(room["after_index"].is_null());
    assert_eq!(room["total"], 3);
    assert_eq!(room["cells"], 2);
    assert_eq!(room["emptied"], 3);
    assert_eq!(room["adjacent_total"], 0);
    assert_eq!(room["near_lost"], 0);
    assert_eq!(room["near_gained"], 0);
    assert_eq!(room["comparable"], true);
    assert_eq!(
        room["layers"],
        json!([
            [1, 1, 1, "rock", null],
            [2, 1, 0, "rock", null],
            [2, 1, 1, "rock", null]
        ])
    );
    let obj = &room["objects"][0];
    assert_eq!(obj["before"], json!([17]));
    assert_eq!(obj["after"], json!([]));
    assert_eq!(obj["other_before"], 1);
    assert_eq!(obj["other_after"], 1);
    assert_eq!(obj["rooms_after"], json!([]));
    assert_eq!(pair["can_delete"], false);
    let inverse = compare(&later, &first).unwrap();
    let reverse = &inverse["rows"][0];
    assert!(reverse["before_index"].is_null());
    assert_eq!(reverse["after_index"], 0);
    assert_eq!(reverse["filled"], 3);
    assert_eq!(reverse["emptied"], 0);
    assert_eq!(reverse["layers"][0], json!([1, 1, 1, null, "rock"]));
    assert_eq!(reverse["objects"][0]["before"], json!([]));
    assert_eq!(reverse["objects"][0]["after"], json!([17]));
}

#[test]
fn moved_reused_and_overlapping_objects_are_explicit_and_bystanders_are_separate() {
    let mut first = frame(1, 17);
    first.objects.rooms.push(first.objects.rooms[0].clone());
    let mut later = frame(8, 17);
    without_registration(&mut later);
    later.world.tiles[7] = (EMPTY, 9);
    later.world.tiles[9] = (8, EMPTY);
    later.world.tiles[29] = (EMPTY, EMPTY);
    later.world.objects[0].col = 3;
    later.objects.objects[0].col = 3;
    let view = compare(&first, &later).unwrap();
    let room = &view["rows"][0];
    assert_eq!(room["unchanged"], 2);
    assert_eq!(room["replaced"], 1);
    assert_eq!(room["layers"], json!([[1, 1, 1, "rock", "wood"]]));
    assert_eq!(
        room["adjacent"],
        json!([[1, 1, 0, "wood", null], [3, 1, 0, "wood", "rock"]])
    );
    assert_eq!(room["distant"], 1);
    assert_eq!(room["comparable"], false);
    assert_eq!(room["near_gained"], 1);
    assert_eq!(room["objects"][0]["rooms_before"], json!([0, 1]));
    assert_eq!(room["objects"][0]["elsewhere"], 1);
    assert_eq!(room["objects"][0]["other_use"]["col"], 3);
    let inverse = compare(&later, &first).unwrap();
    assert_eq!(inverse["rows"][0]["near_lost"], 1);
    assert_eq!(
        inverse["rows"][0]["adjacent"][0],
        json!([1, 1, 0, null, "wood"])
    );
}

#[test]
fn pair_ignores_material_numbers_and_file_serials_but_not_ambiguous_registrations() {
    let first = frame(1, 18);
    let mut second = frame(7, 95);
    let result = compare(&first, &second).unwrap();
    assert_eq!(result["rows"].as_array().unwrap().len(), 1);
    let r = &result["rows"][0];
    assert_eq!(r["before_index"], 0);
    assert_eq!(r["after_index"], 0);
    assert_eq!(r["unchanged"], 3);
    assert_eq!(r["objects"][0]["before"], json!([18]));
    assert_eq!(r["objects"][0]["after"], json!([95]));
    second.patterns.push(Pattern {
        index: 1,
        ..second.patterns[0].clone()
    });
    second.objects.rooms.push(second.objects.rooms[0].clone());
    let report = compare(&first, &second).unwrap();
    let rows = report["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert!(rows
        .iter()
        .all(|r| r["before_index"].is_null() || r["after_index"].is_null()));
    second.world.height += 1;
    assert!(compare(&first, &second).is_err());
}

#[test]
fn duplicate_anchor_does_not_hide_a_leftover_record() {
    let first = frame(1, 17);
    let mut second = frame(1, 19);
    without_registration(&mut second);
    let duplicate = object("door", 21, 1);
    second.world.objects.push(duplicate.anchor().unwrap());
    second.objects.objects.push(duplicate);
    let view = compare(&first, &second).unwrap();
    assert_eq!(view["rows"][0]["objects"][0]["after"], json!([19, 21]));
    assert_eq!(view["rows"][0]["near_gained"], 1);
}

#[test]
fn off_map_camp_keeps_its_serial_and_signed_position_in_local_review_only() {
    let first = frame(1, 17);
    let mut second = frame(1, 17);
    without_registration(&mut second);
    second.world.objects.remove(0);
    second.objects.objects[0] = Object {
        id: "frostling_camp".into(),
        col: 1,
        row: -1,
        serial: 17,
        marker: 17,
        on_map: false,
    };
    let map = || SaveMap {
        width: 6,
        height: 5,
        names: second.world.materials.clone(),
        tiles: second.world.tiles.clone(),
    };
    assert!(generation::world(map(), &second.objects).is_err());
    let grid = generation::grid_view(map(), &second.objects).unwrap();
    assert_eq!(grid.objects, second.world.objects);
    assert_eq!(grid.objects.len(), 1);
    let mut invalid = second.objects.clone();
    invalid.objects[0].row = -2;
    assert!(generation::grid_view(map(), &invalid).is_err());
    for (a, b, side) in [(&first, &second, "after"), (&second, &first, "before")] {
        let view = compare(a, b).unwrap();
        assert_eq!(view["local_only"], true);
        assert_eq!(view["can_delete"], false);
        assert_eq!(view["ownership_confirmed"], false);
        assert_eq!(view[side]["outside"][0]["row"], -1);
        let room = &view["rows"][0];
        assert_eq!(room["unchanged"], 3);
        assert_eq!(room["comparable"], false);
        assert_eq!(room["near_lost"], 0);
        assert_eq!(room["near_gained"], 0);
        assert_eq!(room["objects"][0][side], json!([]));
        assert_eq!(room["objects"][0]["other_use"]["row"], -1);
        assert_eq!(room["objects"][0]["other_use"]["serial"], 17);
    }
    let no_matches = compare(&second, &second).unwrap();
    assert_eq!(no_matches["local_only"], true);
    assert_eq!(no_matches["rows"], json!([]));
    assert_eq!(
        no_matches["before"]["outside"],
        no_matches["after"]["outside"]
    );
}

#[test]
fn configured_disk_pairs_use_the_exact_same_masks_in_both_files() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _isolated = crate::test_saves::isolated();
    let levels = crate::local_data::file_root().unwrap().join("Levels");
    let mut n = [0usize; 9];
    for path in crate::save_map::paths(&crate::save_roots()) {
        let bytes = stable_file(&path).unwrap();
        let backup = stable_file(&super::super::backup_path(&path).unwrap()).unwrap();
        let pair = compare_files(&backup, &bytes, Some(&levels), false)
            .unwrap_or_else(|message| panic!("{}: {message}", path.display()));
        let mut local = false;
        for (side, data) in [("before", &backup), ("after", &bytes)] {
            let (map, table) = save_objects::decode(data).unwrap();
            let outside: Vec<_> = table
                .objects
                .iter()
                .filter(|o| !o.on_map)
                .map(object_value)
                .collect();
            assert_eq!(pair[side]["outside"], json!(outside));
            assert_eq!(generation::world(map, &table).is_ok(), outside.is_empty());
            local |= !outside.is_empty();
        }
        assert_eq!(pair["local_only"], local);
        if local {
            n[1] += 1;
            assert!(pair["rows"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["comparable"] == false));
            eprintln!(
                "local rooms: {} → {}, outside: {} → {}",
                pair["before"]["matches"],
                pair["after"]["matches"],
                pair["before"]["outside"],
                pair["after"]["outside"]
            );
            if std::env::var_os("CTW_LOCAL_ROOM_REPLAY").is_some() {
                let grid = crate::save_snapshots::review::compare_grids(
                    &save_objects::decode(&backup).unwrap().0,
                    &save_objects::decode(&bytes).unwrap().0,
                )
                .unwrap();
                let objects = super::super::compare_files(&backup, &bytes, false).unwrap();
                println!(
                    "CTW_LOCAL_ROOMS={}",
                    json!({"rooms":pair,"objects":objects,"grid":grid})
                );
            }
        }
        assert_eq!(pair["same_world_confirmed"], false);
        assert_eq!(pair["ownership_confirmed"], false);
        n[0] += 1;
        for r in pair["rows"].as_array().unwrap() {
            let both = !r["before_index"].is_null() && !r["after_index"].is_null();
            n[2] += usize::from(both);
            n[3] += usize::from(!both);
            n[4] += r["total"].as_u64().unwrap() as usize;
            n[5] += r["objects"].as_array().unwrap().len();
            n[6] += r["layers"].as_array().unwrap().len();
            n[7] += r["adjacent_total"].as_u64().unwrap() as usize;
            n[8] += usize::from(r["comparable"] == true);
            if both {
                assert_eq!(r["total"], r["unchanged"]);
                assert_eq!(r["layers"], json!([]));
                for obj in r["objects"].as_array().unwrap() {
                    assert_eq!(obj["before"].as_array().unwrap().len(), 1);
                    assert_eq!(obj["after"].as_array().unwrap().len(), 1);
                }
            }
        }
        if n[0] == 1 {
            assert!(compare_files(&backup, &bytes, None, false).is_err());
            let mut foreign = bytes.clone();
            foreign[4] ^= 3;
            assert!(compare_files(&backup, &foreign, Some(&levels), false)
                .unwrap_err()
                .contains("世界编号"));
        }
        assert_eq!(bytes, stable_file(&path).unwrap());
    }
    eprintln!("room history pairs, outside, paired, unpaired, layers, objects, changed, adjacent, comparable: {n:?}");
    assert!(n[0] > 0 && n[2] > 0);
}
