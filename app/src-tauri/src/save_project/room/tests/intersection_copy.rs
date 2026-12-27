//! Rebuild from the two visible source templates, independently of the
//! overlap diagram or the selection algorithm. Check every tile and record.
use super::*;
use crate::save_structures::{
    generation::{self, added::tests::selected},
    report,
};
use ctw_structure::{save_map::SaveMap, template::decode};

// Change two retained layers in a derived file. Select the outermost one
// first, so a check restricted to the portal and its border would miss it.
fn changed_grotto(raw: &[u8], grid: &Value, ids: &[u32], map: &SaveMap, rows: &[Value]) -> Vec<u8> {
    use ctw_structure::grid_edit::{prepare, Filter, Layer, Stroke};
    let a = &grid["picked_room"]["selection"]["area"];
    let points = rows
        .iter()
        .map(|r| {
            (
                r[1].as_u64().unwrap() as usize,
                r[0].as_u64().unwrap() as usize,
            )
        })
        .collect::<Vec<_>>();
    let far = points
        .iter()
        .copied()
        .max_by_key(|&(p, _)| {
            let x = p % map.width;
            let y = p / map.width;
            (a["left"].as_u64().unwrap() as usize).saturating_sub(x)
                + x.saturating_sub(a["right"].as_u64().unwrap() as usize)
                + (a["top"].as_u64().unwrap() as usize).saturating_sub(y)
                + y.saturating_sub(a["bottom"].as_u64().unwrap() as usize)
        })
        .unwrap();
    let other = *points.iter().find(|p| p.0 != far.0).unwrap();
    let mut steps: Vec<Stroke> = serde_json::from_value(grid["steps"].clone()).unwrap();
    for (i, (p, s)) in [far, other].into_iter().enumerate() {
        let id = if s == 0 {
            map.tiles[p].0
        } else {
            map.tiles[p].1
        };
        let new = if i == 0 {
            u16::MAX
        } else {
            *map.names
                .keys()
                .find(|&&n| {
                    n != id && map.tiles.iter().filter(|&&(f, g)| f == n || g == n).count() > 500
                })
                .unwrap()
        };
        let x = p % map.width;
        let y = p / map.width;
        eprintln!("controlled retained side ({x},{y}) #{s}, material {id} -> {new}");
        steps.push(Stroke {
            left: x,
            right: x,
            top: y,
            bottom: y,
            layer: if s == 0 { Layer::Front } else { Layer::Inner },
            filter: Filter::Only(id),
            target: new,
        });
    }
    let bytes = prepare(raw.to_vec(), &steps).unwrap().copy.unwrap();
    save_objects::remove_from_project(raw, &bytes, ids)
        .unwrap()
        .bytes
}

fn expected(
    map: &SaveMap,
    table: &save_objects::Observation,
    room: &Value,
    ids: &[u32],
    scope: Scope,
) -> (SaveMap, usize, usize) {
    let mut want = map.clone();
    let mut cells = 0;
    let mut sides = 0;
    let bounds = &room["bounds"];
    for (y, row) in room["template"]["layers"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        for (x, mask) in row.as_str().unwrap().bytes().enumerate() {
            let x = x + bounds["col"].as_u64().unwrap() as usize;
            let y = y + bounds["row"].as_u64().unwrap() as usize;
            if table.objects.iter().any(|o| {
                o.anchor().is_some()
                    && o.col == x as i32
                    && o.row == y as i32
                    && !ids.contains(&o.serial)
            }) {
                continue;
            }
            let bits = (mask - b'0')
                & match scope {
                    Scope::Front => 1,
                    Scope::Inner => 2,
                    Scope::Both => 3,
                };
            let pair = &mut want.tiles[y * map.width + x];
            if bits & 1 != 0 {
                assert_ne!(pair.0, u16::MAX);
                pair.0 = u16::MAX;
            }
            if bits & 2 != 0 {
                assert_ne!(pair.1, u16::MAX);
                pair.1 = u16::MAX;
            }
            cells += usize::from(bits != 0);
            sides += bits.count_ones() as usize;
        }
    }
    (want, cells, sides)
}

fn preserved_grotto(levels: &Path, proof: &Value, before: &SaveMap, after: &SaveMap) -> usize {
    let tpl = decode(&fs::read(levels.join(proof["file"].as_str().unwrap())).unwrap()).unwrap();
    let mut count = 0;
    for (local, f, i) in tpl.cells {
        let x = (local % tpl.grid.width - tpl.grid.bounds[0]) as usize
            + proof["area"]["left"].as_u64().unwrap() as usize;
        let y = (local / tpl.grid.width - tpl.grid.bounds[1]) as usize
            + proof["area"]["top"].as_u64().unwrap() as usize;
        let n = y * before.width + x;
        for (side, prior, next) in [
            (f, before.tiles[n].0, after.tiles[n].0),
            (i, before.tiles[n].1, after.tiles[n].1),
        ] {
            let Some(side) = side else {
                continue;
            };
            if before
                .names
                .get(&prior)
                .is_some_and(|v| v.eq_ignore_ascii_case(&tpl.names[&side]))
            {
                assert_eq!(prior, next, "grotto changed at {x},{y}");
                count += 1;
            }
        }
    }
    assert_eq!(proof["retained"], count);
    count
}

#[test]
fn configured_portal_and_grotto_preserve_all_other_records_and_layers() {
    if std::env::var_os("CTW_STEAM_READ_BASELINE").is_none() {
        return;
    }
    let _isolation = crate::test_saves::isolated();
    let output = tempfile::tempdir().unwrap();
    let count = exercise(output.path(), |_, _| false);
    if std::env::var_os("CTW_EXPECT_GROTTO").is_some() {
        assert!(count > 0);
    }
}

pub(crate) fn desktop_files(output: &Path) -> (Value, Vec<u8>) {
    let mut example = None;
    exercise(output, |metadata, later| {
        example = Some((metadata, later));
        true
    });
    example.expect("需要一份主传送门与无对象洞穴重叠、可逐层区分的测试档")
}

fn exercise(output: &Path, mut done: impl FnMut(Value, Vec<u8>) -> bool) -> usize {
    let roots = crate::save_roots();
    let levels = levels().unwrap();
    let mut verified = 0;
    for path in crate::save_map::paths(&roots) {
        let world = selected(&path);
        let raw = world.read(&roots).unwrap();
        let source = Source::selected(&world);
        let (map, env, table) = save_objects::decode_environment(&raw).unwrap();
        let (details, _) = report(&map, &table, Some(&levels), None).unwrap();
        for r in details["rooms"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["template"]["kind"] == "segments" && r["state"] == "matched")
        {
            let key = r["template_key"].as_str().unwrap();
            let split = generation::rehearse_save_objects(
                selected(&path),
                generation::Selection::Matched {
                    template_key: key.into(),
                },
            )
            .unwrap();
            let check = &split["intersection"];
            if check.is_null() {
                continue;
            }
            let proof = &check["evidence"];
            let rev = proof["revision"].as_str().unwrap();
            assert_eq!(proof["portal_key"], key);
            assert_eq!(proof["can_delete"], false);
            assert_eq!(proof["ownership_confirmed"], false);
            let ids = r["anchors"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| table.objects[n.as_u64().unwrap() as usize].serial)
                .collect::<Vec<_>>();
            let blocked = save_objects::removal_protection(&raw, &ids).unwrap();
            assert_eq!(check["blocked"], json!(blocked));
            let ids = ids
                .into_iter()
                .filter(|s| !blocked.contains_key(s))
                .collect::<Vec<_>>();
            if ids.is_empty() {
                continue;
            }
            let (basis, index) = matched_basis(map.clone(), &table, &levels, key).unwrap();
            let peer = proof["registration"].as_u64().unwrap() as usize;
            let mut ambiguous = table.clone();
            ambiguous.rooms.push(table.rooms[peer].clone());
            assert!(intersection::review(&basis, &ambiguous, index, key, &levels).is_none());
            let mut cave = table.clone();
            let mut anchor = table.objects[0].clone();
            anchor.id = "stone_eater_cave1".into();
            anchor.col = table.rooms[peer].area.left as i32;
            anchor.row = table.rooms[peer].area.top as i32;
            anchor.on_map = true;
            cave.objects.push(anchor);
            assert!(intersection::review(&basis, &cave, index, key, &levels).is_none());
            if let Some(&id) = ids
                .iter()
                .find(|s| split["room_protection"].get(s.to_string()).is_some())
            {
                assert!(preview(&roots, &world, key, Scope::Both, vec![id], None).is_err());
            }
            assert!(preview(
                &roots,
                &world,
                key,
                Scope::Both,
                ids.clone(),
                Some(&"0".repeat(64))
            )
            .is_err());
            let mut cases = vec![
                (Scope::Both, ids.clone()),
                (Scope::Inner, ids.clone()),
                (Scope::Front, ids.clone()),
            ];
            if ids.len() > 1 {
                cases.extend(ids.iter().map(|&id| (Scope::Both, vec![id])));
            }
            for (scope, chosen) in cases {
                let (want, cells, sides) = expected(&map, &table, r, &chosen, scope);
                if cells == 0 {
                    continue;
                }
                let doc = picked_document(&raw, world.modified_ms, chosen.clone()).unwrap();
                let (grid, bytes) =
                    compose(&raw, &source, &levels, key, scope, &doc, Some(rev)).unwrap();
                assert_eq!(grid["picked_room"]["intersection"], *proof);
                assert_eq!(grid["picked_room"]["selection"]["registration"], index);
                assert_eq!(grid["cells"], cells);
                let copy = save_objects::remove_from_project(&raw, &bytes, &chosen).unwrap();
                let mut keep = table.clone();
                keep.objects.retain(|o| !chosen.contains(&o.serial));
                assert!(copy.remaining == keep && copy.map.0 == want && copy.map.1 == env);
                let retained = preserved_grotto(&levels, proof, &map, &copy.map.0);
                eprintln!("separated {scope:?} {chosen:?}: {cells} cells {sides} layers, {} other cells, {retained} grotto layers, {} other records, {} registrations",map.tiles.len()-cells,keep.objects.len(),keep.rooms.len());
                if scope != Scope::Both || chosen != ids {
                    continue;
                }
                let preview = preview(&roots, &world, key, scope, ids.clone(), Some(rev)).unwrap();
                let plan: Plan =
                    serde_json::from_value(preview["project"]["plan"].clone()).unwrap();
                assert_eq!(plan.map.as_ref().unwrap(), &grid);
                assert_eq!(preview["project"]["copy_sha256"], digest(&copy.bytes));
                for field in [
                    "drawing",
                    "template_sha256",
                    "area",
                    "revision",
                    "retained",
                    "can_delete",
                    "ownership_confirmed",
                    "registration",
                ] {
                    let mut broken = grid.clone();
                    broken["picked_room"]["intersection"][field] = Value::Null;
                    assert!(
                        recover(&raw, &source, &broken, Some(&doc)).is_err(),
                        "{field}"
                    );
                }
                let mut broken = grid.clone();
                broken["picked_room"]
                    .as_object_mut()
                    .unwrap()
                    .remove("intersection");
                assert!(recover(&raw, &source, &broken, Some(&doc)).is_err());
                let saved = publish(
                    &roots,
                    &source,
                    plan,
                    preview["revision"].as_str().unwrap(),
                    output,
                    true,
                )
                .unwrap();
                let path = Path::new(saved["project_path"].as_str().unwrap());
                assert!(archive::rebuilt_copy(path.parent().unwrap()).unwrap() == copy.bytes);
                assert!(fs::read(saved["original_path"].as_str().unwrap()).unwrap() == raw);
                let reread =
                    Review::import(&roots, &source, &fs::read_to_string(path).unwrap()).unwrap();
                assert!(reread.bytes == copy.bytes);
                let compare = json!(follow_up::compare(&raw, &reread, &copy.bytes).unwrap());
                assert_eq!(
                    compare["boundary"]["counts"],
                    json!([sides + ids.len(), 0, 0, 0, 0])
                );
                assert_eq!(compare["target_cells"], cells);
                assert_eq!(compare["objects"]["rooms_changed"], false);
                let rows = compare["grotto"].as_array().unwrap();
                assert_eq!(rows.len(), retained);
                assert!(rows.iter().all(|row| row[2] == row[3] && row[2] != 0));
                let later = changed_grotto(&raw, &grid, &ids, &map, rows);
                let observed = json!(follow_up::compare(&raw, &reread, &later).unwrap());
                let sides = observed["grotto"].as_array().unwrap();
                assert_eq!(sides.len(), retained);
                assert_eq!(sides.iter().filter(|r| r[2] != r[3]).count(), 2);
                assert_eq!(sides.iter().filter(|r| r[3] == 0).count(), 1);
                assert_eq!(observed["objects"]["rooms_changed"], false);
                eprintln!(
                    "reviewed {} retained sides, {} stable, 1 missing, 1 replaced",
                    sides.len(),
                    retained - 2
                );
                assert!(compare["object_targets"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|v| v["status"] == 0));
                verified += 1;
                let info = json!({"count":retained,"sha":digest(&raw),"targets":compare["boundary"]["counts"][0],"selected":ids.len()});
                if done(info, later) {
                    return verified;
                }
            }
        }
        assert!(world.read(&roots).unwrap() == raw);
    }
    eprintln!("isolated portal / grotto full-copy rebuilds: {verified}");
    verified
}
