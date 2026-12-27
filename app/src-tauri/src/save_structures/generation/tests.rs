use super::*;
use crate::room_history::generation::archived_world;
use ctw_structure::grid_edit::{self, Filter, Layer, Stroke};
use serde_json::json;
use std::{
    fs,
    time::{Duration, UNIX_EPOCH},
};

fn packet(header: &Value, payload: &[u8]) -> Vec<u8> {
    let text = serde_json::to_vec(header).unwrap();
    let mut data = (text.len() as u32).to_le_bytes().to_vec();
    data.extend(text);
    data.extend(payload);
    data
}
fn stamp(path: &Path) -> u64 {
    crate::file_modified_ms(&fs::metadata(path).unwrap())
}
fn set_time(path: &Path, time: u64) {
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(UNIX_EPOCH + Duration::from_millis(time))
        .unwrap();
}
fn header(source: &Selected, key: &str, previous: &[u8], time: u64, backup: bool) -> Value {
    json!({"source":source,"template_key":key,"earlier":{"backup":backup,
        "size":previous.len(),"modified_ms":time,"sha256":digest(previous)}})
}

#[test]
fn strict_request_flags_times_and_digests() {
    let bytes = b"12345678";
    let source = Selected {
        profile: "source".into(),
        slot: "slot1".into(),
        file: "game1.sav".into(),
        modified_ms: 111,
        size: 8,
        sha256: "a".repeat(64),
    };
    let good = header(&source, &"b".repeat(64), bytes, 110, false);
    assert!(unpack(&packet(&good, bytes)).is_ok());
    for data in [
        vec![],
        vec![0; 4],
        u32::MAX.to_le_bytes().to_vec(),
        packet(&good, &[]),
        packet(&good, &bytes[..7]),
        packet(&good, &[0; 9]),
    ] {
        assert!(unpack(&data).is_err());
    }
    for (path, value) in [
        ("/source/sha256", json!("z".repeat(64))),
        ("/template_key", json!("x")),
        ("/earlier/modified_ms", json!(111)),
        ("/earlier/modified_ms", json!(112)),
        ("/earlier/modified_ms", json!(0)),
        ("/earlier/backup", json!(true)),
        ("/earlier/size", json!(MAX_FILE + 1)),
        ("/earlier/sha256", json!(source.sha256)),
    ] {
        let mut bad = good.clone();
        *bad.pointer_mut(path).unwrap() = value;
        assert!(unpack(&packet(&bad, bytes)).is_err(), "{path}");
    }
    for name in ["source", "earlier", ""] {
        let mut bad = good.clone();
        let node = if name.is_empty() {
            &mut bad
        } else {
            &mut bad[name]
        };
        node["template_match"] = json!({"expected":[0,1,2]});
        assert!(unpack(&packet(&bad, bytes)).is_err());
    }
}

#[test]
fn counts_duplicates_keeps_unselected_layers_and_rejects_invalid_anchors() {
    use save_objects::Object;
    let grid = SaveMap {
        width: 4,
        height: 3,
        names: [(1, "iron".to_owned()), (2, "dirt".to_owned())].into(),
        tiles: vec![(1, 2); 12],
    };
    let gate = Object {
        id: "gate".into(),
        col: 1,
        row: 1,
        on_map: true,
        marker: 107,
        serial: 7,
    };
    let tree = Object {
        id: "tree".into(),
        serial: 8,
        ..gate.clone()
    };
    let mut table = Observation {
        rooms: vec![],
        objects: vec![gate.clone(), tree.clone(), Object { serial: 9, ..tree }],
    };
    table.objects.push(Object {
        id: "dwarf_ghost".into(),
        serial: 12,
        ..gate.clone()
    });
    let now = world(grid.clone(), &table).unwrap();
    assert_eq!(now.objects.len(), 3);
    let mut old = now.clone();
    old.tiles[5] = (u16::MAX, u16::MAX);
    old.tiles[6] = (u16::MAX, 2);
    old.objects.remove(0);
    let template = json!({"template_match":{"file":"room.map","bounds":{"col":1,"row":1,"width":2,"height":1},
        "objects":[gate],"expected":[[0,1,null]]}});
    let pair = disk_pair(old.clone(), 10, now.clone(), 20, &template, |_| Ok(())).unwrap();
    assert_eq!(pair["changes"]["added"], 1);
    assert_eq!(pair["changes"]["other_count"], 2);
    assert_eq!(
        pair["changes"]["shared_objects"].as_array().unwrap().len(),
        1
    );
    assert_eq!(pair["changes"]["neighbours"]["matched"], 2);
    assert_eq!(pair["changes"]["replay"]["remaining_layers"], 2);
    assert_eq!(pair["changes"]["replay"]["remaining_objects"], 0);
    assert_eq!(pair["info"]["captured_ms"], 20);
    assert_eq!(pair["before"]["captured_ms"], 10);
    assert_eq!(pair["can_delete"], false);
    assert!(disk_pair(old.clone(), 20, now, 20, &template, |_| Ok(())).is_err());
    table.objects.push(Object {
        serial: 10,
        ..gate.clone()
    });
    assert!(disk_pair(
        old,
        10,
        world(grid.clone(), &table).unwrap(),
        20,
        &template,
        |_| Ok(())
    )
    .is_err());
    table.objects.push(Object {
        serial: 11,
        row: -1,
        on_map: false,
        ..gate
    });
    assert!(world(grid, &table).unwrap_err().contains("地图外"));
}

fn apply_single_grid_change(bytes: &[u8], room: &Value) -> Vec<u8> {
    let (grid, _) = save_objects::decode(bytes).unwrap();
    let bounds = &room["bounds"];
    let left = bounds["col"].as_u64().unwrap() as usize;
    let top = bounds["row"].as_u64().unwrap() as usize;
    // Find a common material that remains elsewhere in the dictionary.
    for (y, line) in room["template"]["layers"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        for (x, mask) in line.as_str().unwrap().bytes().enumerate() {
            if mask == b'0' {
                continue;
            }
            let index = (top + y) * grid.width + left + x;
            let (a, b) = grid.tiles[index];
            let (layer, material) = if (mask - b'0') & 1 != 0 {
                (Layer::Front, a)
            } else {
                (Layer::Inner, b)
            };
            if grid
                .tiles
                .iter()
                .filter(|p| p.0 == material || p.1 == material)
                .take(2)
                .count()
                < 2
            {
                continue;
            }
            let step = Stroke {
                layer,
                left: left + x,
                right: left + x,
                top: top + y,
                bottom: top + y,
                filter: Filter::Only(material),
                target: u16::MAX,
            };
            let draft = grid_edit::prepare(bytes.to_vec(), &[step]).unwrap();
            assert_eq!(draft.changes.total, 1);
            return draft.copy.unwrap();
        }
    }
    panic!("没有重复使用的材质")
}

/// Recomputed fixture, used by the browser even if the real .bak has just
/// rotated. It models one changed layer and leaves every object intact.
pub(crate) fn fixture(source: &Value, bytes: &[u8], room: &Value, levels: &Path) -> Value {
    let selected = selected(source);
    let prev = apply_single_grid_change(bytes, room);
    let h = header(
        &selected,
        room["template_key"].as_str().unwrap(),
        &prev,
        selected.modified_ms - 1000,
        false,
    );
    let data = packet(&h, &prev);
    review(&crate::save_roots(), Some(levels), &data).unwrap()
}

// Only the earlier in-memory observation is synthetic. The later records
// and the byte-exact object-table round trip come from the selected file.
pub(crate) fn added_fixture(
    source: &Value,
    raw: &[u8],
    room: &Value,
    levels: &Path,
    overlap: bool,
) -> Value {
    let source = selected(source);
    let key = room["template_key"].as_str().unwrap();
    let (map, now) = save_objects::decode(raw).unwrap();
    let (details, row) = report(&map, &now, Some(levels), Some(key)).unwrap();
    let row = row.unwrap();
    let serials = matched_serials(&details, key, &now).unwrap();
    let target = now
        .objects
        .iter()
        .find(|o| {
            serials.contains(&o.serial)
                && now
                    .objects
                    .iter()
                    .filter(|v| !v.moving() && o.col == v.col && o.row == v.row)
                    .count()
                    == 1
                && (now
                    .rooms
                    .iter()
                    .filter(|r| super::super::in_area(o, r.area))
                    .count()
                    > 1)
                    == overlap
        })
        .unwrap();
    let mut old = now.clone();
    old.objects.retain(|o| o.serial != target.serial);
    let pair = |prior: &Observation| {
        disk_pair(
            world(map.clone(), prior).unwrap(),
            source.modified_ms - 1000,
            world(map.clone(), &now).unwrap(),
            source.modified_ms,
            &row,
            |pair| {
                pair["records"] = record_evidence(raw, prior, &now, &details, key, pair)?;
                Ok(())
            },
        )
        .unwrap()
    };
    let mut result = pair(&old);
    assert_eq!(
        result["changes"]["added_objects"].as_array().unwrap().len(),
        1
    );
    result["source_sha256"] = json!(source.sha256);
    result["earlier_sha256"] = json!(digest(b"fixture-early"));
    result["template_key"] = json!(key);
    result["backup"] = json!(false);
    result["moving_before"] = json!(old.objects.iter().filter(|o| o.moving()).count());
    result["moving_after"] = json!(now.objects.iter().filter(|o| o.moving()).count());
    if overlap {
        assert!(result["records"]["split"].is_null());
        return result;
    }
    assert_eq!(result["records"]["split"]["selected"], json!([target]));
    assert_eq!(result["records"]["split"]["kept"], now.objects.len() - 1);
    assert_eq!(
        result["records"]["split"]["restored_sha256"],
        result["records"]["split"]["table_sha256"]
    );
    for (mut relative, want) in [(target.clone(), "elsewhere"), (target.clone(), "unknown")] {
        relative.id = "tree".into();
        relative.col = (relative.col + 1) % map.width as i32;
        relative.serial = (1..u32::MAX)
            .find(|n| !now.objects.iter().any(|v| v.serial == *n))
            .unwrap();
        if want == "unknown" {
            relative.marker = 0;
        }
        let mut variant = old.clone();
        variant.objects.push(relative);
        let r = pair(&variant);
        assert!(r["records"]["split"].is_null());
        let trace = r["records"]["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["current"]["serial"] == target.serial)
            .unwrap();
        assert_eq!(trace["marker"], want);
        assert_eq!(trace["missing_elsewhere"], 0);
        assert!(trace["previous_use"].is_null());
    }
    for n in 0..5 {
        let mut variant = old.clone();
        let mut o = target.clone();
        let fresh = (1..u32::MAX)
            .find(|n| !now.objects.iter().any(|v| v.serial == *n))
            .unwrap();
        if n != 0 {
            o.serial = fresh;
        }
        if n == 0 || n == 2 {
            o.col = (o.col + 1) % map.width as i32;
        }
        if n == 0 || n == 1 {
            o.id = "other".into();
        }
        if n == 4 {
            variant.objects.push(target.clone());
        }
        variant.objects.push(o);
        let rejected = pair(&variant);
        assert!(rejected["records"]["split"].is_null(), "{n}");
        assert_eq!(
            rejected["changes"]["added_objects"]
                .as_array()
                .unwrap()
                .len(),
            usize::from(n < 3)
        );
        let trace = rejected["records"]["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["current"]["serial"] == target.serial)
            .unwrap();
        match n {
            0 => assert_eq!(trace["previous_use"]["serial"], target.serial),
            1 => assert_eq!(trace["other_before"], 1),
            2 => assert_eq!(trace["missing_elsewhere"], 1),
            3 => assert_eq!(trace["previous"], json!([fresh])),
            _ => assert_eq!(trace["previous"].as_array().unwrap().len(), 2),
        }
    }
    let mut ambiguous = now.clone();
    ambiguous.rooms.extend(now.rooms.clone());
    assert!(
        record_evidence(raw, &old, &ambiguous, &details, key, &result).unwrap()["split"].is_null()
    );
    let mut different = result.clone();
    different["comparable"] = json!(false);
    assert!(
        record_evidence(raw, &old, &now, &details, key, &different).unwrap()["split"].is_null()
    );
    let mut missing = result.clone();
    missing["changes"]["added_objects"] = json!([]);
    assert!(record_evidence(raw, &old, &now, &details, key, &missing).is_err());
    result
}

fn selected(source: &Value) -> Selected {
    Selected {
        profile: source["profile"].as_str().unwrap().into(),
        slot: source["slot"].as_str().unwrap().into(),
        file: source["file"].as_str().unwrap().into(),
        sha256: source["sha256"].as_str().unwrap().into(),
        size: source["size"].as_u64().unwrap(),
        modified_ms: source["modified_ms"].as_u64().unwrap(),
    }
}

#[test]
fn configured_flying_spirit_is_listed_without_changing_the_room_mask() {
    if let Some(file) = std::env::var_os("CTW_MOVING_OBJECT_SAMPLE") {
        check_moving(PathBuf::from(file), "dwarf_ghost");
    }
}

#[test]
fn configured_merchant_airship_is_not_a_fixed_ingredient_of_a_room() {
    if let Some(file) = std::env::var_os("CTW_AIRSHIP_SAMPLE") {
        check_moving(PathBuf::from(file), "goblin_airship");
    }
}

fn check_moving(path: PathBuf, expected: &str) {
    let levels = PathBuf::from(std::env::var_os("CTW_STEAM_READ_BASELINE").unwrap()).join("Levels");
    let bytes = crate::save_map::stable_file(&path).unwrap();
    let (map, table) = save_objects::decode(&bytes).unwrap();
    let (with, _) = report(&map, &table, Some(&levels), None).unwrap();
    assert!(with["moving"].as_u64().unwrap() > 0);
    assert!(table.objects.iter().any(|o| o.moving() && o.id == expected));
    assert!(with["matches"].as_u64().unwrap() > 0);
    let mut fixed = table.clone();
    fixed.objects.retain(|o| !o.moving());
    for o in with["objects"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["moving"] == true)
    {
        assert!(matches!(
            o["id"].as_str(),
            Some("dwarf_ghost" | "goblin_airship" | "alien_spaceshuttle")
        ));
        assert_eq!(o["matched"], json!([]));
        assert_eq!(o["rooms"], json!([]));
    }
    let (without, _) = report(&map, &fixed, Some(&levels), None).unwrap();
    assert_eq!(with["layers"], without["layers"]);
    for (a, b) in with["rooms"]
        .as_array()
        .unwrap()
        .iter()
        .zip(without["rooms"].as_array().unwrap())
    {
        assert_eq!(a["template_key"], b["template_key"]);
        assert_eq!(a["template"], b["template"]);
    }
    assert_eq!(
        world(map.clone(), &table).unwrap(),
        world(map, &fixed).unwrap()
    );
    assert_eq!(bytes, crate::save_map::stable_file(&path).unwrap());
    eprintln!(
        "moving sample {expected}: {} fixed, {} mobile, {} matches, {} unchanged layers",
        fixed.objects.len(),
        with["moving"],
        with["matches"],
        with["layers"]
    );
}

#[test]
fn configured_pairs_inputs_exports_and_stale_sources() {
    let Some(root) = std::env::var_os("CTW_STEAM_READ_BASELINE") else {
        return;
    };
    let _fixtures = crate::test_saves::isolated();
    let levels = PathBuf::from(root).join("Levels");
    let mut counts = [0usize; 9];
    let mut split = [0usize; 4];
    let mut masks = [0usize; 9];
    let mut guard_totals = [0usize; 2];
    let mut fixtures = 0;
    let mut traced = [0usize; 6];
    let temp = tempfile::tempdir().unwrap();
    let roots = [temp.path().join("saves")];
    let dir = roots[0].join("slot1");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("game1.sav");
    let backup = dir.join("game1.sav.bak");
    let output = temp.path().join("reports");
    let run = |h: &Value, raw: &[u8]| review(&roots, Some(&levels), &packet(h, raw));
    for input in crate::save_map::paths(&crate::save_roots()) {
        let current = crate::save_map::stable_file(&input).unwrap();
        let old_path = backup_path(&input).unwrap();
        let old = crate::save_map::stable_file(&old_path).unwrap();
        let time = stamp(&input);
        let earlier = stamp(&old_path);
        fs::write(&path, &current).unwrap();
        fs::write(&backup, &old).unwrap();
        set_time(&path, time);
        set_time(&backup, earlier);
        let (grid, table) = save_objects::decode(&current).unwrap();
        let (details, _) = report(&grid, &table, Some(&levels), None).unwrap();
        let source = Selected {
            profile: roots[0].to_str().unwrap().into(),
            slot: "slot1".into(),
            file: "game1.sav".into(),
            modified_ms: time,
            size: current.len() as u64,
            sha256: digest(&current),
        };
        counts[0] += 1;
        let by_hand = table
            .objects
            .iter()
            .find(|v| v.anchor().is_some())
            .unwrap()
            .serial;
        let run_pick =
            |serials| rehearse_records(&roots, None, &source, Selection::Picked { serials });
        let only = run_pick(vec![by_hand]).unwrap();
        assert_eq!(only["result"]["selected"][0]["serial"], by_hand);
        assert_eq!(only["result"]["kept"], table.objects.len() - 1);
        assert!(only["template_key"].is_null());
        assert_eq!(only["scope"], "object_table_only");
        assert!(only["layers"].is_null());
        let origin = table.objects.iter().find(|o| o.serial == by_hand).unwrap();
        let try_copy = |left, top| {
            rehearse_records(
                &roots,
                None,
                &source,
                Selection::Copy {
                    serials: vec![by_hand],
                    left,
                    top,
                },
            )
        };
        assert!(try_copy(origin.col as usize, origin.row as usize).is_err());
        let (x, y) = (0..grid.tiles.len())
            .map(|i| (i % grid.width, i / grid.width))
            .find(|&(x, y)| {
                table
                    .objects
                    .iter()
                    .all(|o| o.col != x as i32 || o.row != y as i32)
            })
            .unwrap();
        let copy = try_copy(x, y).unwrap();
        assert_eq!(copy["scope"], "object_copy_only");
        assert_eq!(copy["result"]["selection"], only["result"]);
        assert_eq!(
            copy["result"]["targets"][0],
            json!({"id":origin.id,"col":x,"row":y})
        );
        assert_eq!(copy["result"]["total"], table.objects.len() + 1);
        assert_eq!(copy["result"]["restored"], true);
        assert_eq!(copy["executed"], false);
        assert_eq!(copy["can_delete"], false);
        assert!(copy["template_key"].is_null() && copy["layers"].is_null());
        assert_eq!(crate::save_map::stable_file(&path).unwrap(), current);
        if counts[0] == 1 {
            for ids in [vec![], vec![by_hand, by_hand], vec![u32::MAX]] {
                assert!(run_pick(ids).is_err());
            }
            let stale = Selected {
                sha256: "0".repeat(64),
                ..selected(&json!(source))
            };
            assert!(rehearse_records(
                &roots,
                None,
                &stale,
                Selection::Picked {
                    serials: vec![by_hand]
                }
            )
            .is_err());
            assert!(rehearse_records(
                &roots,
                Some(&levels),
                &source,
                Selection::Matched {
                    template_key: "f".repeat(64)
                }
            )
            .is_err());
            for invalid in [
                json!({"kind":"copy","serials":[by_hand],"left":-1,"top":0}),
                json!({"kind":"copy","serials":[by_hand],"left":0,"top":0,"new_serial":17}),
                json!({"kind":"copy","serials":[by_hand],"top":0}),
            ] {
                assert!(serde_json::from_value::<Selection>(invalid).is_err());
            }
            assert!(rehearse_records(
                &roots,
                None,
                &stale,
                Selection::Copy {
                    serials: vec![by_hand],
                    left: 0,
                    top: 0
                }
            )
            .is_err());
            assert!(serde_json::from_value::<Selection>(
                json!({"kind":"matched","template_key":"a".repeat(64),"serials":[by_hand]})
            )
            .is_err());
        }
        for room in details["rooms"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["state"] == "matched")
        {
            let key = room["template_key"].as_str().unwrap().to_owned();
            let proof = rehearse_records(
                &roots,
                Some(&levels),
                &source,
                Selection::Matched {
                    template_key: key.clone(),
                },
            )
            .unwrap();
            assert_eq!(proof["source_sha256"], source.sha256);
            assert_eq!(proof["template_key"], key);
            assert_eq!(proof["can_delete"], false);
            assert_eq!(proof["executed"], false);
            assert_eq!(proof["ownership_confirmed"], false);
            let r = &proof["result"];
            assert_eq!(r["table_sha256"], r["restored_sha256"]);
            assert_eq!(proof["scope"], "matched_layers_and_table");
            let layers = &proof["layers"];
            let count = |k: &str| layers[k].as_u64().unwrap() as usize;
            let t = &room["template"];
            let n = |k: &str| t[k].as_u64().unwrap() as usize;
            assert_eq!(layers["restored"], true);
            assert_eq!(layers["separate_tables"], true);
            assert_eq!(
                count("cells"),
                n("front_only") + n("inner_only") + n("both")
            );
            assert_eq!(count("front"), n("front_only") + n("both"));
            assert_eq!(count("inner"), n("inner_only") + n("both"));
            assert_eq!(count("preserved_layers"), n("other_layers"));
            let protected = layers["shared"].as_array().unwrap();
            assert_eq!(protected.len(), count("opposite_layers"));
            for row in protected {
                let pos = row["row"].as_u64().unwrap() as usize * grid.width
                    + row["col"].as_u64().unwrap() as usize;
                assert_eq!(json!(grid.tiles[pos]), json!([row["front"], row["inner"]]));
            }
            guard_totals[0] += count("protected_front");
            guard_totals[1] += protected.len() - count("protected_front");
            assert_eq!(
                count("opposite_layers") + count("hole_layers"),
                n("other_layers")
            );
            assert_eq!(
                count("preserved_in_room") + room["anchors"].as_array().unwrap().len(),
                room["members"].as_array().unwrap().len()
            );
            assert_eq!(layers["off_grid"], details["outside"]);
            assert_eq!(layers["moving"], details["moving"]);
            let area = room["bounds"]["width"].as_u64().unwrap()
                * room["bounds"]["height"].as_u64().unwrap();
            assert_eq!(
                count("unchanged_outside") + area as usize,
                count("environment_cells")
            );
            for (i, k) in [
                "cells",
                "front",
                "inner",
                "opposite_layers",
                "hole_layers",
                "preserved_in_room",
                "overlapping_anchors",
                "environment_cells",
                "unchanged_outside",
            ]
            .into_iter()
            .enumerate()
            {
                masks[i] += count(k);
            }
            if t["file"] == "portal.map" && split[0] < 3 {
                eprintln!("portal rehearsal: {layers}");
            }
            let expected = room["anchors"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| &table.objects[n.as_u64().unwrap() as usize])
                .collect::<Vec<_>>();
            assert_eq!(r["selected"], json!(expected));
            assert_eq!(r["kept"], table.objects.len() - expected.len());
            split[0] += 1;
            split[1] += expected.len();
            split[2] += r["selected_bytes"].as_u64().unwrap() as usize;
            split[3] += r["selected_behaviours"].as_u64().unwrap() as usize;
        }
        if details["outside"] != 0 {
            assert!(export(&roots, &source, &output)
                .unwrap_err()
                .contains("地图外"));
            counts[1] += 1;
            continue;
        }
        let published = export(&roots, &source, &output).unwrap();
        let doc = fs::read_to_string(published["path"].as_str().unwrap()).unwrap();
        let (frame, when, sha) = archived_world(&doc).unwrap();
        assert_eq!(when, time);
        assert_eq!(sha, published["info"]["sha256"]);
        assert_eq!(frame, world(grid, &table).unwrap());
        assert!(!doc.contains("profile") && !doc.contains("serial"));
        counts[2] += 1;
        for room in details["rooms"].as_array().unwrap() {
            if room["state"] != "matched" {
                assert!(room.get("template_key").is_none());
                continue;
            }
            let key = room["template_key"].as_str().unwrap();
            let h = header(&source, key, &old, earlier, true);
            let record = run(&h, &[]);
            if earlier >= time || current == old {
                assert!(record.is_err());
                counts[3] += 1;
                continue;
            }
            let (_, old_table) = save_objects::decode(&old).unwrap();
            if old_table.objects.iter().any(|o| !o.on_map) {
                assert!(record.unwrap_err().contains("地图外"));
                counts[3] += 1;
                continue;
            }
            let result = record.unwrap();
            let mut explicit = run(&header(&source, key, &old, earlier, false), &old).unwrap();
            assert_eq!(explicit["backup"], false);
            explicit["backup"] = json!(true);
            assert_eq!(result, explicit);
            let t = &room["template"];
            let n = |k: &str| t[k].as_u64().unwrap() as usize;
            assert_eq!(
                result["info"]["cells"],
                n("front_only") + n("inner_only") + n("both")
            );
            assert_eq!(
                result["info"]["layers"],
                n("front_only") + n("inner_only") + 2 * n("both")
            );
            assert_eq!(
                result["info"]["objects"],
                room["anchors"].as_array().unwrap().len()
            );
            assert_eq!(result["info"]["captured_ms"], time);
            assert_eq!(result["before"]["captured_ms"], earlier);
            assert_eq!(result["can_delete"], false);
            assert_eq!(result["same_world_confirmed"], false);
            assert_eq!(result["live"], false);
            assert!(result.get("pid").is_none() && result.get("token").is_none());
            assert_eq!(result["changes"]["replay"]["roundtrip"], true);
            let traces = result["records"]["rows"].as_array().unwrap();
            assert_eq!(traces.len(), room["anchors"].as_array().unwrap().len());
            assert_eq!(result["records"]["executed"], false);
            assert_eq!(result["records"]["ownership_confirmed"], false);
            for (t, index) in traces.iter().zip(room["anchors"].as_array().unwrap()) {
                let o = &table.objects[index.as_u64().unwrap() as usize];
                assert_eq!(t["current"], json!(o));
                let mut ids = old_table
                    .objects
                    .iter()
                    .filter(|v| v.anchor() == o.anchor())
                    .map(|v| v.serial)
                    .collect::<Vec<_>>();
                ids.sort_unstable();
                assert_eq!(t["previous"], json!(ids));
                traced[ids.len().min(2)] += 1;
                traced[3] += usize::from(ids.len() == 1 && ids[0] != o.serial);
                traced[4] += usize::from(!t["previous_use"].is_null());
            }
            if let Some(split) = result["records"]["split"]["selected"].as_array() {
                traced[5] += split.len();
                for item in split {
                    let trace = traces.iter().find(|v| v["current"] == *item).unwrap();
                    assert_eq!(trace["previous"], json!([]));
                    assert_eq!(trace["missing_elsewhere"], 0);
                    assert!(trace["previous_use"].is_null());
                    assert_eq!(trace["other_before"], 0);
                    assert_eq!(trace["other_after"], 0);
                }
            }
            counts[4] += 1;
            counts[5] += result["info"]["layers"].as_u64().unwrap() as usize;
            counts[6] += result["info"]["objects"].as_u64().unwrap() as usize;
            counts[7] += result["changes"]["added"].as_u64().unwrap() as usize;
            counts[8] += result["changes"]["added_objects"].as_array().unwrap().len();
            if fixtures == 0 {
                let prev = apply_single_grid_change(&current, room);
                let v = run(&header(&source, key, &prev, time - 1000, false), &prev).unwrap();
                assert_eq!(v["changes"]["added"], 1);
                assert_eq!(v["changes"]["replaced"], 0);
                assert_eq!(v["changes"]["other_count"], 0);
                assert!(v["changes"]["added_objects"].as_array().unwrap().is_empty());
                assert_eq!(v["changes"]["replay"]["remaining_layers"], 0);
                for (k, val) in [
                    ("/template_key", json!("0".repeat(64))),
                    ("/source/sha256", json!("1".repeat(64))),
                    ("/source/size", json!(current.len() + 1)),
                    ("/source/modified_ms", json!(time + 1)),
                    ("/source/profile", json!("missing")),
                    ("/source/file", json!("../game1.sav")),
                    ("/earlier/size", json!(old.len() + 1)),
                    ("/earlier/modified_ms", json!(earlier - 1)),
                    ("/earlier/sha256", json!("2".repeat(64))),
                ] {
                    let mut stale = h.clone();
                    *stale.pointer_mut(k).unwrap() = val;
                    assert!(run(&stale, &[]).is_err(), "{k}");
                }
                let mut wrong = old.clone();
                wrong[4] ^= 3;
                assert!(run(&header(&source, key, &wrong, earlier, false), &wrong)
                    .unwrap_err()
                    .contains("世界编号"));
                assert!(run(&header(&source, key, &old, earlier, false), &wrong)
                    .unwrap_err()
                    .contains("摘要"));
                assert!(review(&roots, None, &packet(&h, &[])).is_err());
                fs::write(&backup, &wrong).unwrap();
                set_time(&backup, earlier);
                assert!(run(&h, &[]).unwrap_err().contains("摘要"));
                fs::write(&backup, &old).unwrap();
                set_time(&backup, earlier);
                fixtures += 1;
            }
            if current[0..4] == 0x276u32.to_le_bytes() && t["file"] == "portal.map" {
                if let Ok(id) = std::env::var("CTW_CHECK_SNAPSHOT_ID") {
                    let file = crate::save_backup_root()
                        .unwrap()
                        .join("slot2")
                        .join(&id)
                        .join("game1.sav");
                    let raw = crate::save_map::stable_file(&file).unwrap();
                    let manifest: Value = serde_json::from_slice(
                        &fs::read(file.with_file_name("manifest.json")).unwrap(),
                    )
                    .unwrap();
                    assert!(manifest["files"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|v| v["name"] == "game1.sav" && v["sha256"] == digest(&raw)));
                    let old_pair =
                        run(&header(&source, key, &raw, stamp(&file), false), &raw).unwrap();
                    let c = &old_pair["changes"];
                    eprintln!("portal vs historical snapshot: matching={} added={} replaced={} new anchors={} distant={} comparable={}",c["unchanged"],c["added"],c["replaced"],c["added_objects"].as_array().unwrap().len(),c["distant_count"],old_pair["comparable"]);
                    assert_eq!(old_pair["can_delete"], false);
                    assert_eq!(old_pair["same_world_confirmed"], false);
                }
            }
        }
        assert_eq!(fs::read(&path).unwrap(), current);
        assert_eq!(fs::read(&backup).unwrap(), old);
    }
    eprintln!("disk traces: absent, present, multiple, renumbered, reused, split {traced:?}");
    assert_eq!(traced[0] + traced[1] + traced[2], counts[6]);
    assert_eq!(traced[0], counts[8]);
    eprintln!("original layer preserved: front, inner {guard_totals:?}");
    eprintln!("room grid rehearsals: cells front inner opposite holes unselected overlapping environment outside {masks:?}");
    eprintln!("room object rehearsals: rooms, matched, bytes, behaviours {split:?}");
    assert!(split[0] > 0 && split[1] >= split[0]);
    eprintln!("disk pair files, outside, exports, unavailable rooms, pairs, layers, anchors, added layers, added anchors: {counts:?}");
    assert_eq!(counts[0], counts[1] + counts[2]);
    assert!(counts[4] > 0 && fixtures == 1);
}
