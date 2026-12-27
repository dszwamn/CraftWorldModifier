use super::super::{archive, follow_up, publish};
use super::*;
use crate::save_snapshots::digest;
use std::fs;

mod intersection_copy;
pub(crate) use intersection_copy::desktop_files;

#[test]
fn configured_explicit_anchors_and_both_layers_rebuild_one_file_without_touching_neighbours() {
    if std::env::var_os("CTW_STEAM_READ_BASELINE").is_none() {
        return;
    }
    let _isolated = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let dir = tempfile::tempdir().unwrap();
    let mut totals = [0usize; 11];
    let mut exported = false;
    let levels = levels().unwrap();
    for path in crate::save_map::paths(&roots) {
        let raw = fs::read(&path).unwrap();
        let slot = path.parent().unwrap();
        let world = Selected {
            profile: slot.parent().unwrap().to_str().unwrap().into(),
            slot: slot.file_name().unwrap().to_str().unwrap().into(),
            file: path.file_name().unwrap().to_str().unwrap().into(),
            modified_ms: crate::file_modified_ms(&fs::metadata(&path).unwrap()),
            size: raw.len() as u64,
            sha256: digest(&raw),
        };
        let source = Source::selected(&world);
        let (map, env, table) = save_objects::decode_environment(&raw).unwrap();
        let (info, _) = crate::save_structures::report(&map, &table, Some(&levels), None).unwrap();
        let rooms = info["rooms"].as_array().unwrap();
        for r in rooms.iter().filter(|r| r["state"] == "matched") {
            totals[0] += 1;
            let key = r["template_key"].as_str().unwrap();
            let candidates = r["anchors"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_u64().unwrap() as usize)
                .collect::<Vec<_>>();
            let serials = candidates
                .iter()
                .map(|i| table.objects[*i].serial)
                .collect::<Vec<_>>();
            let skip = save_objects::removal_protection(&raw, &serials).unwrap();
            let mut chosen = Vec::new();
            for &i in &candidates {
                let o = &info["objects"][i];
                let serial = table.objects[i].serial;
                if o["rooms"].as_array().unwrap().len() > 1 {
                    if totals[1] == 0 {
                        assert!(
                            preview(&roots, &world, key, Scope::Both, vec![serial], None).is_err()
                        );
                    }
                    totals[1] += 1;
                } else if skip.contains_key(&serial) {
                    totals[2] += 1;
                } else {
                    chosen.push(serial);
                }
            }
            if chosen.is_empty() {
                continue;
            }
            let doc = picked_document(&raw, world.modified_ms, chosen.clone()).unwrap();
            let (grid, bytes) =
                compose(&raw, &source, &levels, key, Scope::Both, &doc, None).unwrap();
            let mut expected = map.clone();
            let b = &r["bounds"];
            let mut cells = 0usize;
            let mut released = 0usize;
            let mut cleared = 0usize;
            for (dy, line) in r["template"]["layers"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
            {
                for (dx, mask) in line.as_str().unwrap().bytes().enumerate() {
                    let x = b["col"].as_u64().unwrap() as usize + dx;
                    let y = b["row"].as_u64().unwrap() as usize + dy;
                    let pos = y * map.width + x;
                    let overlap = table.rooms.iter().enumerate().any(|(i, room)| {
                        r["index"] != i
                            && (room.area.left..=room.area.right).contains(&x)
                            && (room.area.top..=room.area.bottom).contains(&y)
                    });
                    let at = table
                        .objects
                        .iter()
                        .filter(|o| o.anchor().is_some() && o.col == x as i32 && o.row == y as i32)
                        .map(|o| o.serial)
                        .collect::<Vec<_>>();
                    if overlap || at.iter().any(|id| !chosen.contains(id)) {
                        continue;
                    }
                    let bits = mask - b'0';
                    if bits == 0 {
                        continue;
                    }
                    if bits & 1 != 0 {
                        expected.tiles[pos].0 = u16::MAX;
                    }
                    if bits & 2 != 0 {
                        expected.tiles[pos].1 = u16::MAX;
                    }
                    cells += 1;
                    cleared += bits.count_ones() as usize;
                    if !at.is_empty() {
                        released += bits.count_ones() as usize;
                    }
                }
            }
            assert_eq!(grid["picked_room"]["released_layers"], released);
            assert_eq!(grid["cells"], cells);
            let (changed, air) =
                ctw_structure::save_map::decode_copy_environment(&raw, &bytes).unwrap();
            assert!(changed == expected && env == air);
            let candidate = save_objects::remove_from_project(&raw, &bytes, &chosen).unwrap();
            let mut remaining = table.clone();
            remaining.objects.retain(|o| !chosen.contains(&o.serial));
            assert!(
                candidate.remaining == remaining
                    && candidate.map.0 == expected
                    && candidate.map.1 == env
            );
            totals[3] += 1;
            totals[4] += chosen.len();
            totals[5] += cells;
            totals[6] += cleared;
            totals[7] += released;
            totals[8] += remaining.objects.len();
            totals[9] += expected.tiles.len() - cells;
            totals[10] += candidate.proof.same_cell_kept;
            if exported || released == 0 {
                continue;
            }
            let proposal = preview(&roots, &world, key, Scope::Both, chosen.clone(), None).unwrap();
            let plan: Plan = serde_json::from_value(proposal["project"]["plan"].clone()).unwrap();
            assert_eq!(plan.map.as_ref().unwrap(), &grid);
            assert_eq!(proposal["project"]["copy_sha256"], digest(&candidate.bytes));
            assert!(
                map_copy::recover_project(&raw, source.file(), source.sha256(), &grid).is_err()
            );
            assert!(recover(&raw, &source, &grid, None).is_err());
            assert!(preview(&roots, &world, key, Scope::Both, vec![], None).is_err());
            assert!(preview(
                &roots,
                &world,
                key,
                Scope::Both,
                vec![chosen[0], chosen[0]],
                None
            )
            .is_err());
            if let Some(o) = table
                .objects
                .iter()
                .enumerate()
                .find(|(i, o)| !candidates.contains(i) && o.anchor().is_some())
            {
                assert!(preview(&roots, &world, key, Scope::Both, vec![o.1.serial], None).is_err());
            }
            for field in [
                "selection",
                "template_key",
                "released_layers",
                "scope",
                "object_sha256",
                "can_delete",
            ] {
                let mut broken = grid.clone();
                broken["picked_room"][field] = Value::Null;
                assert!(recover(&raw, &source, &broken, Some(&doc)).is_err());
            }
            let mut broken = grid.clone();
            broken["steps"][0]["target"] = json!(123);
            assert!(recover(&raw, &source, &broken, Some(&doc)).is_err());
            let saved = publish(
                &roots,
                &source,
                plan.clone(),
                proposal["revision"].as_str().unwrap(),
                dir.path(),
                true,
            )
            .unwrap();
            let path = Path::new(saved["project_path"].as_str().unwrap());
            assert!(archive::rebuilt_copy(path.parent().unwrap()).unwrap() == candidate.bytes);
            let loaded =
                Review::import(&roots, &source, &fs::read_to_string(path).unwrap()).unwrap();
            assert!(loaded.bytes == candidate.bytes);
            for (observed, want) in [(&candidate.bytes, 0), (&raw, 1)] {
                let report = json!(follow_up::compare(&raw, &loaded, observed).unwrap());
                assert_eq!(report["target_cells"], cells);
                let boundary = &report["boundary"];
                assert_eq!(boundary["template_key"], key);
                assert_eq!(boundary["area"], grid["picked_room"]["selection"]["area"]);
                assert_eq!(
                    boundary["counts"],
                    json!([cleared + chosen.len(), 0, 0, 0, 0])
                );
                assert_eq!(boundary["can_delete"], false);
                assert_eq!(boundary["ownership_confirmed"], false);
                assert!(report["object_targets"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|v| v["status"] == want));
                assert_eq!(report["objects"]["rooms_changed"], false);
            }
            exported = true;
        }
        assert_eq!(world.read(&roots).unwrap(), raw);
    }
    eprintln!("room joint matched/overlap/blocked/eligible/picked/cells/layers/released/objects_left/unchanged_cells/shared_kept {totals:?}; verified archive {exported}");
    assert!(totals[0] > 0);
    if totals[7] > 0 {
        assert!(exported);
    }
}
