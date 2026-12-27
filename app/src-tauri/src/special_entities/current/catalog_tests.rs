use super::*;
use ctw_memory::MockMemory;

fn grid() -> (MockMemory, MapDimensions, WorldSnapshot) {
    let dim = (0x210000, 0x310000, 12, 10, 720., 600.);
    let mut m = MockMemory::new();
    m.map(dim.0, vec![255; 12 * 10 * 32]);
    for x in 0..12 {
        m.write(dim.0 + 32 * (x + 7 * 12), &845u16.to_le_bytes())
            .unwrap()
    }
    (
        m,
        dim,
        WorldSnapshot {
            runtime: RuntimeIdentity {
                pid: 1,
                world_session: "s".repeat(64),
                signature: "sample".into(),
            },
            rows: vec![],
        },
    )
}
#[test]
fn exact_python_catalog_only_and_three_single_only_entries() {
    let mut seen = BTreeSet::new();
    let mut single = BTreeSet::new();
    let mut falling = BTreeSet::new();
    let mut groups = BTreeMap::new();
    for &(id, name, _, enabled, _) in &crate::SPECIAL_ENTITY_DEFINITIONS {
        assert!(seen.insert(id) && enabled);
        kind(id).unwrap();
        let rule = policy::rule(id).unwrap();
        assert!(!rule.note.is_empty());
        assert_eq!(crate::world_objects::display_name(id), name);
        if rule.single_only {
            single.insert(id);
        }
        if rule.can_fall {
            falling.insert(id);
        }
        *groups.entry(rule.group).or_insert(0) += 1;
        assert_eq!(policy::copyable(id), !rule.single_only);
        assert_eq!(policy::removable(id), !matches!(id, "home" | "portal"));
        assert!(
            batch_positions(id, (2, 2), 2, 2, (12, 10), Some(true), None, true).is_ok()
                != rule.single_only
        );
        assert!(kind(&format!("{id}_fake")).is_err())
    }
    assert_eq!(seen.len(), 57);
    assert_eq!(groups.len(), 7);
    assert_eq!(
        single,
        BTreeSet::from(["home", "portal", "pyramid_spawner"])
    );
    assert_eq!(
        falling,
        BTreeSet::from([
            "dragon_egg",
            "beetle_egg",
            "pirate_cannon",
            "scroll_chest",
            "animal_trap",
            "wooden_trap",
            "iron_trap",
            "slime_trap",
            "dig_machine_crystal"
        ])
    );
}

#[test]
fn avoids_overlapping_trajectories_but_stacks_fixed_objects() {
    let (m, dim, before) = grid();
    let raw = m.snapshot();
    let check = |a, b| check_free_cells(&m, dim, &before, [(a, 2, 2), (b, 2, 4)]);
    assert!(check("dragon_egg", "boost_chest").is_err());
    assert!(check("evil_chest", "scroll_chest").is_ok());
    assert!(check("boost_chest", "goblin_chest").is_ok());
    assert!(check("animal_trap", "beetle_egg").is_err());
    assert!(check("snow_globe", "snow_globe").is_ok());
    assert!(check("snow_globe", "unlisted").is_err());
    for name in ["wooden_trap", "iron_trap", "slime_trap"] {
        assert!(landing(&m, dim, &before, name, 2, 4).is_err());
        assert!(landing(&m, dim, &before, name, 2, 6).unwrap().is_none());
        assert!(landing(&m, dim, &before, name, 2, 9).is_err());
    }
    assert_eq!(
        landing(&m, dim, &before, "scroll_chest", 2, 2)
            .unwrap()
            .unwrap()
            .bottom,
        6
    );
    assert!(landing(&m, dim, &before, "boost_chest", 2, 2)
        .unwrap()
        .is_none());
    assert_eq!(m.snapshot(), raw);
}
#[test]
fn protect_registered_world_roots_and_real_occupied_cells_not_rectangles() {
    let (m, dim, mut scene) = grid();
    check_single(&scene, "home").unwrap();
    check_single(&scene, "portal").unwrap();
    scene
        .rows
        .push(json!({"id":"home","col":3,"row":2,"width":5,"height":3,
        "occupancy_state":"native-cell-hit","cells":[{"col":3,"row":2},{"col":4,"row":2}]}));
    assert!(check_single(&scene, "home").is_err());
    assert!(check_single(&scene, "home_add").is_ok());
    assert!(free(&m, dim, &scene, 4, 2).is_err());
    assert!(free(&m, dim, &scene, 4, 3).is_ok());
    for id in ["portal", "primal_portal", "tf_level_portal"] {
        let mut another = scene.clone();
        another.rows.push(json!({"id":id,"col":8,"row":4}));
        assert!(check_single(&another, "portal").is_err());
    }
}
#[test]
fn fixed_objects_never_acquire_an_unrelated_lower_item_as_their_receipt() {
    let (m, dim, before) = grid();
    let lower = drop_path(&m, dim, &before, 4, 3).unwrap();
    for &(id, _, _, _, _) in &crate::SPECIAL_ENTITY_DEFINITIONS {
        let mut now = before.clone();
        let row = json!({"address":"0x00200004","serial":89,"id":id,"item_id":id,
            "registered":true,"col":4,"row":6,"vtable":"0x10000000"});
        now.rows.push(row);
        assert!(addition(&before, &now, id, 4, 6).is_ok(), "{id}");
        let spec = policy::rule(id).unwrap();
        assert_eq!(
            confirmed_drop(&m, dim, &before, &now, id, 4, 3, lower.as_ref()).is_ok(),
            spec.can_fall && !spec.breaks_on_fall,
            "{id}"
        );
        now.rows[0]["item_id"] = json!("another_id");
        assert!(addition(&before, &now, id, 4, 6).is_err());
    }
}

#[test]
#[ignore = "Current registry, existing instance checks and dry placement preparation. No object actions or world writes."]
fn verify_live_catalog_and_inputs() {
    let mut p = LiveProcess::attach(crate::GAME_EXE).unwrap();
    let before = world_snapshot(&mut p).unwrap();
    let dim = world(&mut p, &before).unwrap();
    let now = Instant::now();
    let data = crate::get_special_entity_catalog();
    let elapsed = now.elapsed();
    assert_eq!(data["live_scan_ok"], true);
    assert_eq!(data["world_session"], before.runtime.world_session);
    let rows = data["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 57);
    let ids = crate::world_objects::registered_items(
        &p,
        dim.1,
        rows.iter().map(|r| r["id"].as_str().unwrap()),
    )
    .unwrap();
    let (x, y) = (1..dim.2 - 1)
        .find_map(|x| {
            (1..dim.3 - 1)
                .find(|&y| {
                    free(&p, dim, &before, x, y).is_ok()
                        && layers(&p, dim, x, y + 1).unwrap()[..2] != [255, 255]
                })
                .map(|y| (x, y))
        })
        .unwrap();
    let scene = crate::object_review::Scene::read(&mut p, None).unwrap();
    let mut protected = vec![];
    let mut prepared = 0;
    let mut removable = 0;
    let mut batch = 0;
    let mut existing = 0;
    assert_eq!(crate::set_map_write_enabled(true)["write_enabled"], true);
    for entry in rows {
        let id = entry["id"].as_str().unwrap();
        assert_eq!(entry["live_type"], true, "{id}");
        assert_eq!(entry["available"], ids.contains_key(id));
        if entry["live_spawn"] == true {
            let ticket = ItemPlacement::prepare(&mut p, &before, id, x, y).unwrap();
            let inputs = ticket.inputs();
            assert_eq!(inputs.definition, ids[id]);
            assert_eq!((inputs.col, inputs.row, inputs.world), (x, y, dim.1));
            ticket.recheck(&mut p).unwrap();
            prepared += 1;
            if entry["batch_allowed"] == true {
                preflight_batch(&mut p, &before, id, &[(x, y)]).unwrap();
                assert_eq!(entry["live_copy"], true);
                batch += 1;
            }
        } else if ids.contains_key(id) {
            assert!(matches!(id, "portal" | "home"), "{entry}");
            assert!(ItemPlacement::prepare(&mut p, &before, id, x, y).is_err());
            protected.push(id);
        }
        for row in before.rows.iter().filter(|r| r["id"] == id) {
            let address = u32::from_str_radix(&row["address"].as_str().unwrap()[2..], 16).unwrap();
            existing += 1;
            let actual = stable_target(&scene, &before, address);
            if entry["single_only"] == true && id != "pyramid_spawner" {
                assert!(actual.is_err());
            }
            if row["removable"] == true {
                assert_eq!(entry["live_remove"], true);
                let (_, serial) = actual.unwrap();
                assert_eq!(
                    registered_serial(&p, p.base, dim.1, address).unwrap(),
                    Some(serial)
                );
                check_lifecycle(&p, address, ids[id]).unwrap();
                removable += 1
            }
        }
    }
    assert_eq!(crate::set_map_write_enabled(false)["write_enabled"], false);
    validate_spawn_state(&before, &world_snapshot(&mut p).unwrap(), &[]).unwrap();
    eprintln!("Catalog {} in {elapsed:?}, definitions {}, placement inputs {prepared}, batch/copy {batch}, roots {protected:?}. Existing {existing}, eligible for independent removal {removable}. World unchanged.",rows.len(),ids.len());
}
