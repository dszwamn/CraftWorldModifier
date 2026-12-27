use super::*;
use ctw_memory::MockMemory;

fn row(address: u32, serial: u32, x: u32, y: u32) -> Value {
    json!({"id":"dragon_egg","item_id":"dragon_egg","col":x,"row":y,"address":format!("0x{address:08X}"),
        "serial":serial,"registered":true,"removable":true,"vtable":"0x10000000"})
}
fn snapshot(rows: Vec<Value>) -> WorldSnapshot {
    WorldSnapshot {
        runtime: RuntimeIdentity {
            pid: 5,
            world_session: "a".repeat(64),
            signature: "grid".into(),
        },
        rows,
    }
}
#[test]
fn only_one_new_registered_item_at_the_correct_cell_qualifies() {
    let before = snapshot(vec![row(0x100000, 101, 4, 8)]);
    let mut newer = before.clone();
    newer.rows.push(row(0x200000, 107, 7, 9));
    assert_eq!(
        addition(&before, &newer, "dragon_egg", 7, 9).unwrap().2,
        107
    );
    assert!(addition(&before, &newer, "dragon_egg", 8, 9).is_err());
    assert!(addition(&before, &newer, "scroll_chest", 7, 9).is_err());
    for (k, v) in [
        ("serial", json!(101)),
        ("registered", json!(false)),
        ("serial", Value::Null),
        ("item_id", json!("dragon_egg_shell")),
        ("item_id", Value::Null),
    ] {
        let mut wrong = newer.clone();
        wrong.rows[1][k] = v;
        assert!(addition(&before, &wrong, "dragon_egg", 7, 9).is_err());
    }
    let mut replaced = newer.clone();
    replaced.rows[0]["serial"] = json!(1456);
    assert!(addition(&before, &replaced, "dragon_egg", 7, 9).is_err());
    newer.rows.push(row(0x300000, 109, 7, 10));
    assert!(addition(&before, &newer, "dragon_egg", 7, 9).is_err());
}
#[test]
fn independent_drop_preserves_background_and_refuses_occupied_cells() {
    let mut m = MockMemory::new();
    let map = 0x200000;
    let dims = (map, 0x110000, 10, 8, 600., 480.);
    let s = snapshot(vec![row(0x100000, 10, 2, 1)]);
    m.map(map, vec![255; 10 * 8 * 32]);
    m.write(map + 32 * 12 + 2, &160u16.to_le_bytes()).unwrap();
    m.write(map + 32 * 13, &10u16.to_le_bytes()).unwrap();
    m.write(map + 32 * 14 + 2, &160u16.to_le_bytes()).unwrap();
    let old = m.snapshot();
    assert!(free(&m, dims, &s, 2, 1).is_err());
    assert!(free(&m, dims, &s, 3, 1).is_err());
    assert!(free(&m, dims, &s, -1, 4).is_err());
    assert_eq!(free(&m, dims, &s, 4, 1).unwrap(), [255, 255, 160, 0]);
    assert_eq!(old, m.snapshot());
    for unsupported in [
        "staging",
        "dirt",
        "fake_chest",
        "portalX",
        "dragon_egg_shell",
        "unused",
        "",
    ] {
        assert!(kind(unsupported).is_err());
    }
}
#[test]
fn removal_only_requests_the_selected_entity_and_leaves_its_neighbour_and_world_alone() {
    let target = 0x120000;
    let item = 0x300000u32;
    let mut bytes = vec![0u8; 0x1f0];
    bytes[0x78..0x7e].copy_from_slice(&[1, 1, 0, 0, 1, 1]);
    bytes[0x108..0x10c].copy_from_slice(&u32::MAX.to_le_bytes());
    bytes[0x164..0x168].copy_from_slice(&item.to_le_bytes());
    for off in [
        0xa6, 0xa7, 0x7a, 0x7b, 0xdc, 0xe0, 0x160, 0x1a4, 0x108, 0x164,
    ] {
        let mut m = MockMemory::new();
        m.map(target, bytes.clone());
        m.write(target + off, &[1]).unwrap();
        let old = m.snapshot();
        assert!(submit_removal(&mut m, target, item).is_err());
        assert_eq!(old, m.snapshot());
    }
    let mut m = MockMemory::new();
    m.map(target, bytes.clone());
    m.map(target + 0x1000, bytes.clone());
    m.map(0x330000, vec![20; 400]);
    submit_removal(&mut m, target, item).unwrap();
    let mut changed = bytes.clone();
    changed[0xdc] = 1;
    assert_eq!(m.read(target, bytes.len()).unwrap(), changed);
    assert_eq!(m.read(target + 0x1000, bytes.len()).unwrap(), bytes);
    assert_eq!(m.read(0x330000, 400).unwrap(), vec![20; 400]);
    assert!(submit_removal(&mut m, target, item).is_err());
}

#[test]
#[ignore = "Read only. Requires an active Steam 27594712 map containing a dragon egg."]
fn loaded_world_preflight_including_registered_egg_without_writes() {
    let mut p = LiveProcess::attach(crate::GAME_EXE).unwrap();
    assert_eq!(p.read_only_build(), Some(STEAM_27594712));
    let before = world_snapshot(&mut p).unwrap();
    let dim = world(&mut p, &before).unwrap();
    let first = before
        .rows
        .iter()
        .find(|o| o["id"] == "dragon_egg")
        .unwrap();
    let key = first["address"].as_str().unwrap();
    let address = u32::from_str_radix(&key[2..], 16).unwrap();
    let scene = crate::object_review::Scene::read(&mut p, None).unwrap();
    let (_, serial) = stable_target(&scene, &before, address).unwrap();
    let egg = registered_item(&p, dim.1, "dragon_egg").unwrap().unwrap();
    assert_eq!(
        registered_serial(&p, p.base, dim.1, address).unwrap(),
        Some(serial)
    );
    check_lifecycle(&p, address, egg).unwrap();
    assert!(preflight_batch(
        &mut p,
        &before,
        "dragon_egg",
        &[(
            first["col"].as_i64().unwrap() as i32,
            first["row"].as_i64().unwrap() as i32
        )]
    )
    .is_err());
    let chest = registered_item(&p, dim.1, "scroll_chest").unwrap();
    let catalog = crate::get_special_entity_catalog();
    assert_eq!(
        catalog["live_scan_ok"], true,
        "{}",
        catalog["live_scan_error"]
    );
    assert_eq!(catalog["world_session"], before.runtime.world_session);
    let item = catalog["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "dragon_egg")
        .unwrap();
    assert_eq!(item["live_remove"], true);
    assert!(catalog.get("object_mod").is_none());
    assert_eq!(
        catalog["placement"]["ready"], true,
        "{}",
        catalog["placement"]["message"]
    );
    assert_eq!(item["live_spawn"], true);
    let chest_entry = catalog["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "scroll_chest")
        .unwrap();
    assert_eq!(chest_entry["live_spawn"], chest.is_some());
    let mut checked = BTreeSet::new();
    // Only modify this test instance's edit switch. Stop before publishing
    // any request, including for the two real in-world item definitions.
    assert_eq!(crate::set_map_write_enabled(true)["write_enabled"], true);
    for x in 1..dim.2 - 1 {
        if !checked.is_empty() {
            break;
        }
        for y in 1..dim.3 - 1 {
            if layers(&p, dim, x, y + 1).unwrap()[..2] == [255, 255]
                || free(&p, dim, &before, x, y).is_err()
            {
                continue;
            }
            for (key, expected) in [("dragon_egg", Some(egg)), ("scroll_chest", chest)] {
                let Some(expected) = expected else { continue };
                let prepared = ItemPlacement::prepare(&mut p, &before, key, x, y).unwrap();
                let args = prepared.inputs();
                let definition = args.definition;
                assert_eq!(read_u32(&mut p, args.world_slot), Some(dim.1));
                assert_eq!(
                    (args.world, definition, args.col, args.row),
                    (dim.1, expected, x, y)
                );
                assert!(!before
                    .rows
                    .iter()
                    .any(|o| o["address"] == format!("0x{definition:08X}")));
                prepared.recheck(&mut p).unwrap();
                checked.insert(key);
            }
            break;
        }
    }
    assert_eq!(crate::set_map_write_enabled(false)["write_enabled"], false);
    assert!(checked.contains("dragon_egg"));
    assert_eq!(checked.contains("scroll_chest"), chest.is_some());
    let after = world_snapshot(&mut p).unwrap();
    validate_spawn_state(&before, &after, &[]).unwrap();
    let eggs = after
        .rows
        .iter()
        .filter(|o| o["id"] == "dragon_egg" && o["removable"] == true)
        .count();
    eprintln!("pid {} grid {}x{} rows {} registered {} eggs {} first #{} scroll_chest={} direct={} prepared={:?}",
        p.pid,dim.2,dim.3,before.rows.len(),before.rows.iter().filter(|o|o["registered"]==true).count(),
        eggs,serial,chest.is_some(),catalog["placement"]["ready"],checked);
}

#[test]
fn drop_requires_matching_ground_and_unchanged_clear_path() {
    let mut mem = MockMemory::new();
    let dim = (0x300000, 0x110000, 10, 8, 600., 480.);
    mem.map(dim.0, vec![255; 10 * 8 * 32]);
    let before = snapshot(vec![row(0x100000, 9, 6, 6)]);
    let mut after = before.clone();
    after.rows.push(row(0x200000, 12, 3, 5));
    assert_eq!(drop_path(&mem, dim, &before, 3, 2).unwrap(), None);
    mem.write(dim.0 + 63 * 32, &845u16.to_le_bytes()).unwrap();
    let path = drop_path(&mem, dim, &before, 3, 2).unwrap().unwrap();
    assert_eq!(path.bottom, 5);
    assert_eq!(drop_path(&mem, dim, &before, 3, 5).unwrap(), None);
    assert_eq!(
        confirmed_drop(&mem, dim, &before, &after, "dragon_egg", 3, 2, Some(&path))
            .unwrap()
            .2,
        12
    );
    for (col, y) in [(3, 4), (3, 1), (3, 6), (2, 5)] {
        after.rows[1] = row(0x200000, 12, col, y);
        assert!(
            confirmed_drop(&mem, dim, &before, &after, "dragon_egg", 3, 2, Some(&path)).is_err()
        );
    }
    after.rows[1] = row(0x200000, 12, 3, 5);
    mem.write(dim.0 + 43 * 32 + 2, &80u16.to_le_bytes())
        .unwrap();
    assert!(confirmed_drop(&mem, dim, &before, &after, "dragon_egg", 3, 2, Some(&path)).is_err());
    let mut blocked = before.clone();
    blocked.rows.push(row(0x300000, 21, 3, 4));
    assert_eq!(drop_path(&mem, dim, &blocked, 3, 2).unwrap(), None);
}

#[test]
fn whole_copy_preflight_rejects_last_block_or_overlap_before_writing() {
    let mut mem = MockMemory::new();
    let dim = (0x300000, 0x110000, 10, 8, 600., 480.);
    mem.map(dim.0, vec![255; 10 * 8 * 32]);
    mem.write(dim.0 + 32 * 64, &845u16.to_le_bytes()).unwrap();
    let before = snapshot(vec![row(0x100000, 7, 3, 1)]);
    let raw = mem.snapshot();
    for tail in [(4, 6), (3, 1), (1, 2), (10, 2), (4, 8), (-1, 4)] {
        assert!(check_free_cells(
            &mem,
            dim,
            &before,
            [("dragon_egg", 1, 2), ("scroll_chest", tail.0, tail.1)]
        )
        .is_err());
    }
    // (4, 2) and (4, 5) would land together just above the stone at (4, 6).
    assert!(check_free_cells(
        &mem,
        dim,
        &before,
        [("dragon_egg", 4, 2), ("scroll_chest", 4, 5)]
    )
    .is_err());
    check_free_cells(
        &mem,
        dim,
        &before,
        [("dragon_egg", 1, 2), ("scroll_chest", 3, 4)],
    )
    .unwrap();
    assert_eq!(mem.snapshot(), raw);
}

/// Inspect the item registry and real examples without changing the world
/// or the editor switch. Do not infer ground movement from the display name.
#[test]
#[ignore = "Read the 57 Python catalog names in a loaded Steam world, no placements or removals."]
fn current_registry_inventory() {
    let mut p = LiveProcess::attach(crate::GAME_EXE).unwrap();
    assert_eq!(p.read_only_build(), Some(STEAM_27594712));
    let start = world_snapshot(&mut p).unwrap();
    let dim = world(&mut p, &start).unwrap();
    let found = crate::world_objects::registered_items(
        &p,
        dim.1,
        crate::SPECIAL_ENTITY_DEFINITIONS.iter().map(|r| r.0),
    )
    .unwrap();
    let mut missing = vec![];
    let mut samples = Vec::new();
    for &(id, _, _, _, _) in &crate::SPECIAL_ENTITY_DEFINITIONS {
        let Some(&item) = found.get(id) else {
            missing.push(id);
            continue;
        };
        let group: Vec<_> = start.rows.iter().filter(|r| r["id"] == id).collect();
        if group.is_empty() {
            continue;
        }
        let mut owned = 0;
        let mut ready = 0;
        let mut centered = 0;
        let mut first = String::new();
        for r in &group {
            let obj =
                u32::from_str_radix(r["address"].as_str().unwrap().trim_start_matches("0x"), 16)
                    .unwrap();
            let b = p.read_bytes(obj, 0x1a5).unwrap();
            let v = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
            if v(0x164) == item {
                owned += 1;
            }
            if check_lifecycle(&p, obj, item).is_ok() {
                ready += 1;
            }
            let x = f32::from_bits(v(0x38)) * dim.2 as f32 / dim.4;
            let y = f32::from_bits(v(0x3c)) * dim.3 as f32 / dim.5;
            if x.fract() == 0.5 && y.fract() == 0.5 {
                centered += 1
            }
            if first.is_empty() {
                first = format!(
                    "first={x:.2},{y:.2} flags={:?}/{:?}/{}/{} block={:x} registered={}",
                    &b[0x78..0x7e],
                    &b[0xa6..0xa8],
                    b[0xdc],
                    b[0x1a4],
                    v(0x108),
                    r["registered"]
                );
            }
        }
        samples.push(format!(
            "{id} x{} matched {owned} idle {ready} centered {centered} {first}",
            group.len()
        ))
    }
    eprintln!(
        "world {}x{}: {} rows; {} registered types. Missing {missing:?}",
        dim.2,
        dim.3,
        start.rows.len(),
        found.len()
    );
    for line in samples {
        eprintln!("{line}")
    }
    assert_eq!(world(&mut p, &start).unwrap(), dim);
}
