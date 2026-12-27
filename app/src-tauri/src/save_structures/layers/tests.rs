use super::*;
use crate::{map_copy::recover_project, save_map::stable_file, save_snapshots::digest};
use std::fs;

fn inside(b: &Value, x: usize, y: usize) -> bool {
    let n = |k: &str| b[k].as_u64().unwrap() as usize;
    (n("col")..n("col") + n("width")).contains(&x)
        && (n("row")..n("row") + n("height")).contains(&y)
}

#[test]
fn configured_room_layers_compare_against_visible_masks_and_reopen_export() {
    let Some(root) = std::env::var_os("CTW_STEAM_READ_BASELINE") else {
        return;
    };
    let levels = PathBuf::from(root).join("Levels");
    let _fixture = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let mut totals = [0usize; 10];
    let temp = tempfile::tempdir().unwrap();
    for path in crate::save_map::paths(&roots) {
        let raw = stable_file(&path).unwrap();
        let slot = path.parent().unwrap();
        let source = Selected {
            profile: slot.parent().unwrap().to_str().unwrap().into(),
            slot: slot.file_name().unwrap().to_str().unwrap().into(),
            file: path.file_name().unwrap().to_str().unwrap().into(),
            modified_ms: crate::file_modified_ms(&fs::metadata(&path).unwrap()),
            size: raw.len() as u64,
            sha256: digest(&raw),
        };
        let (map, env, table) = save_objects::decode_environment(&raw).unwrap();
        let (info, _) = report(&map, &table, Some(&levels), None).unwrap();
        let rooms = info["rooms"].as_array().unwrap();
        totals[0] += 1;
        for (index, r) in rooms.iter().enumerate() {
            if r["state"] != "matched" {
                assert!(r.get("template_key").is_none());
                continue;
            }
            totals[1] += 1;
            let key = r["template_key"].as_str().unwrap();
            if totals[1] == 1 {
                let mut stale = source.clone();
                stale.sha256 = "1".repeat(64);
                assert!(preview(&roots, &levels, &stale, key, Scope::Both).is_err());
                assert!(preview(&roots, &levels, &source, &"0".repeat(64), Scope::Both).is_err());
                assert!(preview(&roots, &levels, &source, "", Scope::Both).is_err());
                assert!(preview(&roots, temp.path(), &source, key, Scope::Both).is_err());
            }
            let bounds = &r["bounds"];
            for scope in [Scope::Both, Scope::Front, Scope::Inner] {
                let mut expected = map.clone();
                let mut count = [0usize; 5];
                for (dy, line) in r["template"]["layers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .enumerate()
                {
                    for (dx, bits) in line.as_str().unwrap().bytes().enumerate() {
                        let x = bounds["col"].as_u64().unwrap() as usize + dx;
                        let y = bounds["row"].as_u64().unwrap() as usize + dy;
                        let i = y * map.width + x;
                        for side in 0..2 {
                            if (bits - b'0') & (1 << side) == 0 {
                                continue;
                            }
                            if matches!((side, scope), (0, Scope::Inner) | (1, Scope::Front)) {
                                count[4] += 1;
                            } else if rooms
                                .iter()
                                .enumerate()
                                .any(|(j, other)| j != index && inside(&other["bounds"], x, y))
                            {
                                count[2] += 1;
                            } else if table.objects.iter().any(|o| {
                                o.anchor().is_some() && o.col == x as i32 && o.row == y as i32
                            }) {
                                count[3] += 1;
                            } else {
                                count[side] += 1;
                                if side == 0 {
                                    expected.tiles[i].0 = u16::MAX;
                                } else {
                                    expected.tiles[i].1 = u16::MAX;
                                }
                            }
                        }
                    }
                }
                let response = preview(&roots, &levels, &source, key, scope);
                if expected == map {
                    assert!(response.unwrap_err().contains("没有可单独处理"));
                    totals[2] += 1;
                    continue;
                }
                let result = response.unwrap();
                let evidence = &result["outline"];
                assert_eq!(evidence["can_delete"], false);
                assert_eq!(evidence["ownership_confirmed"], false);
                assert_eq!(evidence["template_key"], key);
                let s = &evidence["selection"];
                for (i, k) in ["front", "inner", "overlap", "occupied", "unselected"]
                    .iter()
                    .enumerate()
                {
                    assert_eq!(s[*k], count[i]);
                }
                let p = &result["project"];
                let origin = RoomSource {
                    template_key: key.to_owned(),
                    scope,
                };
                assert_eq!(p["room_source"], json!(origin));
                assert_eq!(result["verified_room"]["selection"], *s);
                let copy = recover_project(&raw, &source.file, &source.sha256, p).unwrap();
                assert_eq!(
                    decode_copy_environment(&raw, &copy).unwrap(),
                    (expected, env.clone())
                );
                assert_eq!(save_objects::decode_derived(&raw, &copy).unwrap(), table);
                assert_eq!(digest(&copy), p["candidate_sha256"]);
                totals[3] += 1;
                if scope == Scope::Both {
                    for n in 0..4 {
                        totals[n + 4] += count[n];
                    }
                    let steps = serde_json::from_value::<Vec<ctw_structure::grid_edit::Stroke>>(
                        p["steps"].clone(),
                    )
                    .unwrap();
                    if totals[8] == 0 {
                        // A normal map draft only stores the template key. The
                        // comparison must use the freshly reconstructed mask.
                        let plan = crate::inventory_copy::Source::selected(&source);
                        let check =
                            crate::save_project::room::check_layer_project(&plan, &raw, p, &copy);
                        assert_eq!(check["boundary"]["area"], s["area"]);
                        assert_eq!(check["boundary"]["template_key"], key);
                        assert_eq!(
                            check["boundary"]["counts"],
                            json!([count[0] + count[1], 0, 0, 0, 0])
                        );
                        let mut old = p.clone();
                        old.as_object_mut().unwrap().remove("room_source");
                        assert_eq!(
                            recover_project(&raw, &source.file, &source.sha256, &old).unwrap(),
                            copy
                        );
                        for value in [
                            json!(null),
                            json!({"template_key":key,"scope":"both","can_delete":true}),
                            json!({"template_key":"0".repeat(64),"scope":"both"}),
                        ] {
                            let mut changed = p.clone();
                            changed["room_source"] = value;
                            assert!(
                                recover_project(&raw, &source.file, &source.sha256, &changed)
                                    .is_err()
                            );
                        }
                        assert!(origin.check(&raw, &steps, 0).is_err());
                        assert!(origin.check(&raw, &steps, steps.len() + 1).is_err());
                        if steps.len() > 1 {
                            let mut changed = p.clone();
                            changed["steps"].as_array_mut().unwrap().swap(0, 1);
                            assert!(
                                recover_project(&raw, &source.file, &source.sha256, &changed)
                                    .unwrap_err()
                                    .contains("原房间轮廓")
                            );
                        }
                        assert!(crate::map_copy::publish_with_sources(
                            &roots,
                            &temp.path().join("out"),
                            &source,
                            &steps,
                            result["revision"].as_str().unwrap(),
                            crate::map_copy::Export::Copy,
                            &Groups::clearing(steps.len()),
                            None,
                            &[],
                        )
                        .is_err());
                    }
                    let exported = crate::map_copy::publish_with_sources(
                        &roots,
                        &temp.path().join("out"),
                        &source,
                        &steps,
                        result["revision"].as_str().unwrap(),
                        crate::map_copy::Export::Copy,
                        &Groups::clearing(steps.len()),
                        Some(&origin),
                        &[],
                    )
                    .unwrap();
                    let disk = fs::read(exported["save_path"].as_str().unwrap()).unwrap();
                    let project: Value = serde_json::from_slice(
                        &fs::read(exported["project_path"].as_str().unwrap()).unwrap(),
                    )
                    .unwrap();
                    assert_eq!(disk, copy);
                    assert_eq!(project, *p);
                    totals[8] += 1;
                    totals[9] += p["cells"].as_u64().unwrap() as usize;
                }
            }
        }
        assert_eq!(source.read(&roots).unwrap(), raw);
    }
    eprintln!("room layer copies [maps, matched, no available layer, previews, front, inner, overlap, occupied, exports, cells] = {totals:?}");
    assert!(totals[1] > 0 && totals[8] > 0);
    assert_eq!(totals[2] + totals[3], totals[1] * 3);
}
