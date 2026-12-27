use super::*;
use crate::{
    grid_edit::plan_grouped,
    object_plan::Area,
    save_map::{Environment, SaveMap},
    save_objects::Room,
};

fn example() -> (Baseline, Observation) {
    let gate = Object {
        id: "gate".into(),
        serial: 1,
        marker: 101,
        col: 1,
        row: 1,
        on_map: true,
    };
    let area = Area {
        left: 1,
        top: 1,
        right: 3,
        bottom: 2,
    };
    let objects = Observation {
        rooms: vec![
            Room { kind: 1, area },
            Room {
                kind: 4,
                area: Area { right: 2, ..area },
            },
        ],
        objects: vec![
            gate.clone(),
            Object {
                id: "lamp".into(),
                serial: 2,
                ..gate.clone()
            },
            Object {
                id: "gate".into(),
                serial: 3,
                col: 4,
                ..gate.clone()
            },
            Object {
                id: "dwarf_ghost".into(),
                serial: 4,
                ..gate.clone()
            },
            Object {
                id: "frostling_camp".into(),
                serial: 5,
                row: -1,
                on_map: false,
                ..gate.clone()
            },
        ],
    };
    let basis = Baseline {
        world: World {
            width: 6,
            height: 5,
            tiles: vec![(1, 2); 30],
            materials: BTreeMap::from([(1, "stone".into()), (2, "wood".into())]),
            objects: objects.objects.iter().filter_map(Object::anchor).collect(),
        },
        outline: Outline {
            area,
            expected: vec![
                (0, None, Some(2)),
                (2, Some(1), None),
                (3, Some(1), Some(2)),
            ],
            objects: vec![gate.anchor().unwrap()],
        },
        label: "example.map".into(),
    };
    (basis, objects)
}

#[test]
fn two_files_preserve_preexisting_replaced_opposite_and_previously_occupied_sides() {
    use crate::grid_edit::generation::Scope;
    let (mut basis, mut table) = example();
    table.rooms.truncate(1);
    basis.world.objects.remove(1);
    let picked = basis.outline.objects.clone();
    let mut old = basis.world.clone();
    old.objects.remove(0);
    old.tiles[7].1 = EMPTY;
    old.tiles[9].0 = 2;
    old.tiles[13].0 = EMPTY;
    let run = |prior: &World, scope: Scope| {
        select_added_layers(&basis, &table.rooms, 0, scope, &picked, prior, &table.rooms)
    };
    let both = run(&old, Scope::Both).unwrap();
    assert_eq!(both.cells, [(7, 1, EMPTY), (13, EMPTY, 2)]);
    assert_eq!((both.front, both.inner, both.released), (1, 1, 1));
    assert_eq!(run(&old, Scope::Inner).unwrap().cells, [(7, 1, EMPTY)]);
    assert_eq!(run(&old, Scope::Front).unwrap().cells, [(13, EMPTY, 2)]);
    old.objects.push(crate::object_plan::Anchor {
        id: "lamp".into(),
        col: 1,
        row: 2,
    });
    let held = run(&old, Scope::Both).unwrap();
    assert_eq!((held.occupied, held.released), (1, 1));
    assert_eq!(held.cells, [(7, 1, EMPTY)]);
    old.objects.push(picked[0].clone());
    assert!(run(&old, Scope::Both).is_err());
}

#[test]
fn added_records_without_new_layers_still_require_unique_unshared_positions() {
    let (mut basis, table) = example();
    basis.world.objects.remove(1);
    let picked = &basis.outline.objects;
    let mut prior = basis.world.clone();
    prior.objects.remove(0);
    let run = |current: &[Room],
               old: &World,
               previous: &[Room],
               selected: &[crate::object_plan::Anchor]| {
        select_added_records(&basis, current, 0, selected, old, previous)
    };
    let rooms = &table.rooms[..1];
    let clean = run(rooms, &prior, rooms, picked).unwrap();
    assert!(clean.cells.is_empty() && clean.steps.is_empty());
    assert_eq!(
        (clean.unselected, clean.anchors_kept, clean.released),
        (0, 0, 0)
    );
    assert!(run(rooms, &prior, rooms, &[]).is_err());
    assert!(run(rooms, &basis.world, rooms, picked).is_err());
    assert!(run(&table.rooms, &prior, rooms, picked).is_err());
    assert!(run(rooms, &prior, &table.rooms, picked).is_err());
    prior.tiles[7].1 = EMPTY;
    prior.tiles[13].0 = EMPTY;
    let kept = run(rooms, &prior, rooms, picked).unwrap();
    assert_eq!(
        (kept.front, kept.inner, kept.unselected, kept.released),
        (0, 0, 2, 0)
    );
    let only_layers = select_added_layers(
        &basis,
        rooms,
        0,
        crate::grid_edit::generation::Scope::Both,
        &[],
        &prior,
        rooms,
    )
    .unwrap();
    assert_eq!(only_layers.cells, [(13, EMPTY, 2)]);
    assert_eq!((only_layers.occupied, only_layers.anchors_kept), (1, 1));
    prior.tiles[29].0 = EMPTY;
    assert!(run(rooms, &prior, rooms, picked).is_err());
}

#[test]
fn two_files_require_a_comparable_world_and_unique_unshared_position_in_both_observations() {
    use crate::grid_edit::generation::Scope;
    let (mut basis, table) = example();
    let mut old = basis.world.clone();
    old.objects.drain(..2);
    old.tiles[7].1 = EMPTY;
    old.tiles[9].0 = EMPTY;
    let pick = |now: &Baseline, then: &World, prior: &[Room]| {
        select_added_layers(
            now,
            &table.rooms[..1],
            0,
            Scope::Both,
            &now.outline.objects,
            then,
            prior,
        )
    };
    assert!(pick(&basis, &old, &[]).is_err());
    let lamp = basis.world.objects.remove(1);
    assert!(pick(&basis, &old, &[]).is_ok());
    assert!(pick(&basis, &old, &table.rooms).is_err());
    assert!(pick(
        &basis,
        &old,
        &[table.rooms[0].clone(), table.rooms[0].clone()]
    )
    .is_err());
    let mut neighbour = table.rooms[0].clone();
    neighbour.area.left = 3;
    let selected = pick(&basis, &old, &[neighbour]).unwrap();
    assert_eq!((selected.overlap, selected.cells.len()), (1, 1));
    old.objects.push(lamp);
    assert!(pick(&basis, &old, &[]).is_err());
    old.objects.pop();
    old.tiles[29] = (EMPTY, EMPTY);
    assert!(pick(&basis, &old, &[]).is_err());
    assert!(pick(&basis, &basis.world, &[]).is_err());
}

#[test]
fn picked_record_does_not_release_an_overlap_another_record_or_the_unmatched_side() {
    use crate::grid_edit::generation::Scope;
    let (mut basis, mut table) = example();
    let gate = basis.outline.objects[0].clone();
    let lamp = basis.world.objects[1].clone();
    let select = |b: &Baseline, rooms: &[Room], picked: &[crate::object_plan::Anchor]| {
        select_picked_layers(b, rooms, 0, Scope::Both, picked)
    };
    assert!(select(&basis, &table.rooms, std::slice::from_ref(&gate)).is_err());
    table.rooms.truncate(1);
    assert!(select(&basis, &table.rooms, std::slice::from_ref(&lamp)).is_err());
    assert!(select(&basis, &table.rooms, &[gate.clone(), gate.clone()]).is_err());
    let still = select(&basis, &table.rooms, std::slice::from_ref(&gate)).unwrap();
    assert_eq!(
        (still.occupied, still.released, still.anchors_kept),
        (1, 0, 0)
    );
    assert!(!still.cells.iter().any(|c| c.0 == 7));
    basis.outline.objects.push(lamp.clone());
    let partial = select(&basis, &table.rooms, std::slice::from_ref(&gate)).unwrap();
    assert_eq!(
        (partial.occupied, partial.released, partial.anchors_kept),
        (1, 0, 1)
    );
    let picked = [gate, lamp];
    let both = select(&basis, &table.rooms, &picked).unwrap();
    assert_eq!((both.occupied, both.released, both.anchors_kept), (0, 1, 0));
    assert_eq!(
        both.cells,
        vec![(7, 1, EMPTY), (9, EMPTY, 2), (13, EMPTY, EMPTY)]
    );
    let front = select_picked_layers(&basis, &table.rooms, 0, Scope::Front, &picked).unwrap();
    assert_eq!(front.released, 0);
    assert_eq!(front.cells, vec![(9, EMPTY, 2), (13, EMPTY, 2)]);
}

#[test]
fn copy_keeps_intersections_objects_and_opposite_layers_even_with_the_same_id() {
    use crate::grid_edit::generation::Scope;
    let (mut basis, mut table) = example();
    let a = basis.outline.area;
    let plan = select_layers(&basis, &table.rooms, 0, Scope::Both).unwrap();
    assert_eq!(plan.cells, vec![(9, EMPTY, 2)]);
    assert_eq!(
        (
            plan.front,
            plan.inner,
            plan.overlap,
            plan.occupied,
            plan.unselected
        ),
        (1, 0, 3, 0, 0)
    );
    assert!(select_layers(&basis, &table.rooms, 0, Scope::Inner).is_err());
    assert!(select_layers(&basis, &table.rooms, 1, Scope::Both).is_err());
    assert!(select_layers(&basis, &table.rooms, 99, Scope::Both).is_err());
    table.rooms[1].area = a;
    assert!(select_layers(&basis, &table.rooms, 0, Scope::Both).is_err());
    table.rooms.pop();
    basis.world.tiles[9] = (1, 1);
    let front = select_layers(&basis, &table.rooms, 0, Scope::Front).unwrap();
    assert_eq!(front.cells, vec![(9, EMPTY, 1), (13, EMPTY, 2)]);
    assert_eq!((front.unselected, front.occupied), (2, 0));
    let inner = select_layers(&basis, &table.rooms, 0, Scope::Inner).unwrap();
    assert_eq!(inner.cells, vec![(13, 1, EMPTY)]);
    assert_eq!((inner.unselected, inner.occupied), (2, 1));
    let all = select_layers(&basis, &table.rooms, 0, Scope::Both).unwrap();
    assert_eq!(all.cells, vec![(9, EMPTY, 1), (13, EMPTY, EMPTY)]);
    assert_eq!((all.front, all.inner, all.occupied), (2, 1, 1));
    basis.world.tiles[9].0 = 2;
    assert!(select_layers(&basis, &table.rooms, 0, Scope::Both).is_err());
}

#[test]
fn a_room_with_holes_shared_cells_an_overlap_and_unselected_objects() {
    let (basis, table) = example();
    let (steps, mut proof) = mask(&basis).unwrap();
    let mut next = basis.world.clone();
    let map = SaveMap {
        width: 6,
        height: 5,
        tiles: next.tiles.clone(),
        names: next.materials.clone(),
    };
    let env = Environment {
        water: vec![129; 30],
        explored: vec![0; 30],
    };
    let changes = plan_grouped(&map, &env, &steps, steps.len()).unwrap();
    assert_eq!(
        changes.cells,
        vec![(7, 1, EMPTY), (9, EMPTY, 2), (13, EMPTY, EMPTY)]
    );
    assert!(changes.terrain.is_empty());
    assert_eq!((proof.front, proof.inner, proof.cells), (2, 2, 3));
    assert_eq!(
        (
            proof.preserved_layers,
            proof.opposite_layers,
            proof.hole_layers
        ),
        (8, 2, 6)
    );
    assert_eq!((proof.preserved_cells, proof.unchanged_outside), (5, 24));
    assert_eq!(proof.protected_front, 1);
    assert_eq!(proof.shared.len(), 2);
    assert_eq!(
        proof.shared[0],
        SharedLayer {
            col: 1,
            row: 1,
            front: 1,
            inner: 2,
            keep_front: true
        }
    );
    assert_eq!(
        proof.shared[1],
        SharedLayer {
            col: 3,
            row: 1,
            front: 1,
            inner: 2,
            keep_front: false
        }
    );
    for front in [false, true] {
        let r = SharedLayer::from_cell(2, 3, (40, 40), [!front, front]).unwrap();
        assert_eq!(r.verify((40, EMPTY)), front);
        assert_eq!(r.verify((EMPTY, 40)), !front);
        assert!(!r.verify((EMPTY, EMPTY)));
        assert!(!r.verify((40, 40)));
    }
    for (pos, f, g) in changes.cells {
        next.tiles[pos] = (f, g);
    }
    verify(
        &basis,
        next.clone(),
        &table,
        &table.objects[..1],
        &mut proof,
    )
    .unwrap();
    assert_eq!((proof.preserved_in_room, proof.overlapping_anchors), (1, 1));
    assert_eq!((proof.off_grid, proof.moving), (1, 1));
    for i in [1, 2, 3, 4] {
        assert!(verify(
            &basis,
            next.clone(),
            &table,
            &table.objects[i..=i],
            &mut proof
        )
        .is_err());
    }
    // Each independent extra difference invalidates the claimed scope.
    for i in [0, 7, 8, 11, 29] {
        let mut drift = next.clone();
        drift.tiles[i].0 = EMPTY;
        assert!(verify(&basis, drift, &table, &table.objects[..1], &mut proof).is_err());
    }
    next.tiles[13].1 = 2;
    assert!(verify(&basis, next, &table, &table.objects[..1], &mut proof).is_err());
}

// These archived attempts have no reliable per-room material dictionary.
// Use only their own declared IDs and coordinates, never a modern save's IDs.
// Count an already changed pair separately from an extra cleared layer.
#[test]
#[cfg_attr(not(feature = "historical-fixtures"), ignore = "Requires private historical map samples")]
fn archived_cleanup_protects_the_unlisted_side_even_after_a_successful_clear() {
    use serde_json::Value;
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../backups/structure-location-20261026/new-save-20261027");
    let strict: Value =
        serde_json::from_slice(&std::fs::read(dir.join("strict-delete-20261027.json")).unwrap())
            .unwrap();
    for (name, want) in [
        ("decor-block-cleanup", [15, 18, 20, 2, 0, 1, 0]),
        ("all-structure-decor-cleanup", [43, 60, 45, 0, 15, 2, 15]),
    ] {
        let report: Value = serde_json::from_slice(
            &std::fs::read(dir.join(format!("{name}-20261027.json"))).unwrap(),
        )
        .unwrap();
        let ids = serde_json::from_value::<BTreeSet<u16>>(report["decor_ids"].clone()).unwrap();
        let pos = |a: &Value| {
            (
                a["col"].as_u64().unwrap() as usize,
                a["row"].as_u64().unwrap() as usize,
            )
        };
        let pair = |a: &Value| {
            (
                a["front"].as_u64().unwrap() as u16,
                a["ground"].as_u64().unwrap() as u16,
            )
        };
        let mut original = BTreeMap::new();
        let mut checked = [0usize; 7];
        for found in report["found"].as_array().unwrap() {
            let (x, y) = pos(found);
            let idx = found["record"].as_u64().unwrap_or(2) as usize;
            let area = &strict["actions"][idx]["range"];
            let bound = |k: &str| area[k].as_u64().unwrap() as usize;
            assert!((bound("col")..bound("col") + bound("width")).contains(&x));
            assert!((bound("row")..bound("row") + bound("height")).contains(&y));
            let p = serde_json::from_value::<(u16, u16)>(found["before"].clone()).unwrap();
            assert!(original.insert((x, y), p).is_none());
        }
        let mut observed = original.clone();
        checked[0] = original.len();
        for action in report["actions"].as_array().unwrap() {
            let k = pos(action);
            let a = pair(&action["before"]);
            let b = pair(&action["after"]);
            assert_eq!(usize::from(a.0 != b.0) + usize::from(a.1 != b.1), 1);
            checked[1] += 1;
            checked[3] += usize::from(observed[&k] != a);
            observed.insert(k, b);
        }
        for ((x, y), p) in original {
            let mask = [ids.contains(&p.0), ids.contains(&p.1)];
            checked[2] += usize::from(mask[0]) + usize::from(mask[1]);
            if let Some(guard) = SharedLayer::from_cell(x, y, p, mask) {
                checked[if guard.keep_front { 4 } else { 5 }] += 1;
                let planned = if guard.keep_front {
                    (p.0, EMPTY)
                } else {
                    (EMPTY, p.1)
                };
                assert!(guard.verify(planned));
                if !guard.verify(observed[&(x, y)]) {
                    assert!(guard.keep_front);
                    assert_eq!(observed[&(x, y)], (EMPTY, EMPTY));
                    checked[6] += 1;
                }
            }
        }
        assert_eq!(checked, want);
        eprintln!("{name} cells actions listed drift preserve-front preserve-inner extra-cleared: {checked:?}");
    }
}

#[test]
fn missing_anchor_wrong_material_or_duplicate_layer_is_rejected_before_copying() {
    let (basis, _) = example();
    let mut bad = basis.clone();
    bad.world.objects.remove(0);
    assert!(mask(&bad).is_err());
    bad = basis.clone();
    bad.world.tiles[7].1 = 1;
    assert!(mask(&bad).is_err());
    bad = basis;
    bad.outline.expected.push(bad.outline.expected[0]);
    assert!(mask(&bad).is_err());
}
