use super::*;
use ctw_memory::{MemError, MemorySource, MockMemory};

struct FailOnceMemory {
    inner: MockMemory,
    fail_address: u32,
}

impl MemorySource for FailOnceMemory {
    fn read(&self, address: u32, length: usize) -> ctw_memory::Result<Vec<u8>> {
        self.inner.read(address, length)
    }

    fn write(&mut self, address: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
        if address == self.fail_address {
            self.fail_address = 0;
            return Err(MemError::Io("模拟宠物请求字段写入失败".into()));
        }
        self.inner.write(address, bytes)
    }
}

#[test]
fn pet_request_transaction_rolls_back_after_a_late_write_failure() {
    let mut memory = FailOnceMemory {
        inner: MockMemory::new(),
        fail_address: 0x1008,
    };
    memory.inner.map(0x1000, vec![0; 0x20]);
    let fields = vec![
        (0x1000, vec![0xAA, 0xAA, 0xAA, 0xAA], "目标"),
        (0x1004, vec![0xBB, 0xBB, 0xBB, 0xBB], "结果"),
        (0x1008, vec![0xCC, 0xCC, 0xCC, 0xCC], "请求"),
    ];

    let error = write_queue_bytes_transactional(&mut memory, &fields).unwrap_err();
    assert!(error.contains("已回滚"), "{error}");
    assert_eq!(memory.inner.read(0x1000, 4).unwrap(), vec![0; 4]);
    assert_eq!(memory.inner.read(0x1004, 4).unwrap(), vec![0; 4]);
    assert_eq!(memory.inner.read(0x1008, 4).unwrap(), vec![0; 4]);
}

#[test]
fn pet_request_transaction_rejects_empty_and_duplicate_fields_before_writing() {
    let mut memory = MockMemory::new();
    memory.map(0x1000, vec![0; 0x10]);
    assert!(write_queue_bytes_transactional(&mut memory, &[]).is_err());
    assert!(write_queue_bytes_transactional(
        &mut memory,
        &[(0x1000, vec![1], "字段一"), (0x1000, vec![2], "重复字段"),],
    )
    .is_err());
    assert_eq!(memory.read(0x1000, 1).unwrap(), vec![0]);
}

#[test]
fn runtime_candidate_links_are_accepted_only_when_they_are_reciprocal() {
    let mut pets = vec![json!({
        "address": "0x30000",
        "pet_type": "imp_pet",
        "runtime_house_candidates": ["0x40000"]
    })];
    let mut houses = vec![json!({
        "address": "0x40000",
        "pet_type": "imp_pet",
        "runtime_pet_candidates": ["0x30000"],
        "state_status": "verified",
        "identity_state": "verified"
    })];

    let summary = annotate_pet_house_associations(&mut pets, &mut houses);
    assert_eq!(summary["verified"], 1);
    assert_eq!(pets[0]["association_state"], ASSOCIATION_VERIFIED);
    assert_eq!(houses[0]["association_state"], ASSOCIATION_VERIFIED);
}

#[test]
fn multiple_runtime_candidates_remain_ambiguous() {
    let mut pets = vec![json!({
        "address": "0x30000",
        "pet_type": "imp_pet",
        "runtime_house_candidates": ["0x40000", "0x50000"]
    })];
    let mut houses = vec![json!({
        "address": "0x40000",
        "pet_type": "imp_pet",
        "runtime_pet_candidates": ["0x30000"],
        "state_status": "verified",
        "identity_state": "verified"
    })];

    let summary = annotate_pet_house_associations(&mut pets, &mut houses);
    assert_eq!(summary["verified"], 0);
    assert_eq!(summary["ambiguous"], 1);
    assert_eq!(pets[0]["association_state"], ASSOCIATION_AMBIGUOUS);
}

#[test]
fn invalid_runtime_candidate_does_not_become_a_house_link() {
    let mut pets = vec![json!({
        "address": "0x30000",
        "pet_type": "imp_pet",
        "runtime_house_candidates": ["not-an-address"]
    })];
    let mut houses = vec![json!({
        "address": "0x40000",
        "pet_type": "imp_pet",
        "runtime_pet_candidates": ["0x30000"],
        "state_status": "verified",
        "identity_state": "verified"
    })];

    let summary = annotate_pet_house_associations(&mut pets, &mut houses);
    assert_eq!(summary["verified"], 0);
    assert_eq!(summary["ambiguous"], 1);
    assert!(pets[0]["house_address"].is_null());
}

#[test]
fn limit_patch_is_a_six_byte_return_constant() {
    assert_eq!(limit_patch(1), vec![0xB8, 1, 0, 0, 0, 0xC3]);
    assert_eq!(limit_patch(999), vec![0xB8, 0xE7, 0x03, 0, 0, 0xC3]);
}

#[test]
fn current_build_uses_the_confirmed_pet_native_locations() {
    assert_eq!(
        pet_factory_rva_for_build(Some(ctw_memory::STEAM_27501645)).unwrap(),
        STEAM_275_PET_FACTORY_RVA
    );
    assert_eq!(
        pet_kill_rva_for_build(Some(ctw_memory::STEAM_27501645)).unwrap(),
        STEAM_275_PET_KILL_RVA
    );
    assert_eq!(
        pet_limit_getter_rva_for_build(Some(ctw_memory::STEAM_27501645)).unwrap(),
        STEAM_275_PET_LIMIT_GETTER_RVA
    );
    assert!(pet_timer_rva_for_build(Some(ctw_memory::STEAM_27501645)).is_err());
    assert!(pet_timer_rva_for_build(Some(12345678)).is_err());
}

fn verified_empty_house(address: &str, kind: &str) -> Value {
    json!({
        "address": address,
        "identity_state": "verified",
        "state": "empty",
        "state_status": "verified",
        "pet_type": kind,
        "type_state": "verified"
    })
}

#[test]
fn current_batch_plan_reserves_one_verified_empty_house_per_request() {
    let houses = vec![
        verified_empty_house("0x30000", "imp_pet"),
        verified_empty_house("0x40000", "imp_pet"),
        verified_empty_house("0x50000", "basilisk_pet"),
        json!({
            "address": "0x60000",
            "identity_state": "verified",
            "state": "occupied",
            "state_status": "unverified",
            "pet_type": "imp_pet",
            "type_state": "verified"
        }),
    ];
    assert_eq!(
        plan_current_pet_house_spawns(&houses, " IMP_PET ", 2).unwrap(),
        vec![0x30000, 0x40000]
    );
    let error = plan_current_pet_house_spawns(&houses, "imp_pet", 3).unwrap_err();
    assert!(error.contains("需要 3 座"), "{error}");
    assert!(error.contains("实际只有 2 座"), "{error}");
}

#[test]
fn current_batch_plan_rejects_unknown_or_duplicate_house_identity() {
    let unknown = vec![json!({
        "address": "0x30000",
        "identity_state": "verified",
        "state": "empty",
        "state_status": "unverified",
        "pet_type": "imp_pet",
        "type_state": "verified"
    })];
    let error = plan_current_pet_house_spawns(&unknown, "imp_pet", 1).unwrap_err();
    assert!(error.contains("实际只有 0 座"), "{error}");

    let duplicate = vec![
        verified_empty_house("0x30000", "imp_pet"),
        verified_empty_house("0x30000", "imp_pet"),
    ];
    let error = plan_current_pet_house_spawns(&duplicate, "imp_pet", 2).unwrap_err();
    assert!(error.contains("地址重复"), "{error}");
}

#[test]
fn current_spawn_requires_the_planned_house_to_remain_empty() {
    let mut houses = vec![verified_empty_house("0x30000", "imp_pet")];
    assert_eq!(
        current_pet_house_for_spawn(&houses, "imp_pet", Some(0x30000)).unwrap(),
        0x30000
    );
    houses[0]["state"] = json!("idle");
    let error = current_pet_house_for_spawn(&houses, "imp_pet", Some(0x30000)).unwrap_err();
    assert!(error.message.contains("empty"), "{}", error.message);
    assert!(error.retry_safe);
    assert!(!error.submitted);
}

#[test]
fn current_pet_rules_have_non_overlapping_verified_patch_sites() {
    let mut ranges = Vec::new();
    for (rva, expected, patch) in CURRENT_PET_INFINITE_SITES {
        assert!(!expected.is_empty());
        assert_eq!(expected.len(), patch.len());
        let end = rva + expected.len() as u32;
        assert!(ranges
            .iter()
            .all(|(start, other_end)| { end <= *start || *other_end <= *rva }));
        ranges.push((*rva, end));
    }
    let (house_rva, house_expected, house_patch) = CURRENT_PET_HOUSE_SITE;
    assert_eq!(house_expected.len(), house_patch.len());
    assert!(ranges.iter().all(|(start, end)| {
        house_rva + house_expected.len() as u32 <= *start || *end <= house_rva
    }));
}

#[test]
fn current_build_allows_house_and_infinite_rules_together() {
    assert!(!pet_rule_conflicts(
        Some(ctw_memory::STEAM_27501645),
        true,
        true
    ));
    assert!(pet_rule_conflicts(None, true, true));
    assert!(!pet_rule_conflicts(
        Some(ctw_memory::STEAM_27501645),
        true,
        false
    ));
}

fn seed_secure_health(memory: &mut MockMemory, address: u32, value: f32) {
    let key_a: u32 = 0x1357_9BDF;
    let key_b: u32 = 0x2468_ACE0;
    memory.write(address + 8, &key_a.to_le_bytes()).unwrap();
    memory.write(address + 12, &key_b.to_le_bytes()).unwrap();
    memory
        .write(address, &(value.to_bits() ^ key_a).to_le_bytes())
        .unwrap();
    memory
        .write(address + 4, &(value.to_bits() ^ key_b).to_le_bytes())
        .unwrap();
}

#[test]
fn secure_pet_health_write_reads_back_and_preserves_the_original_on_success() {
    let address = 0x2000;
    let mut memory = MockMemory::new();
    memory.map(address, vec![0; 16]);
    seed_secure_health(&mut memory, address, 30.0);

    let after = set_secure_health(&mut memory, address, 30.0, 80.0).unwrap();
    assert!((after - 80.0).abs() <= 0.05);
    assert!((read_secure_pair(&memory, address, 0.0, 10_000.0).unwrap() - 80.0).abs() <= 0.05);
}

#[test]
fn secure_pet_health_write_rolls_back_both_copies_after_the_second_write_fails() {
    let address = 0x2000;
    let mut memory = FailOnceMemory {
        inner: MockMemory::new(),
        fail_address: address + 4,
    };
    memory.inner.map(address, vec![0; 16]);
    seed_secure_health(&mut memory.inner, address, 30.0);

    let error = set_secure_health(&mut memory, address, 30.0, 80.0).unwrap_err();
    assert!(error.contains("已回滚"), "{error}");
    assert!(
        (read_secure_pair(&memory.inner, address, 0.0, 10_000.0).unwrap() - 30.0).abs() <= 0.05
    );
}

#[test]
fn direct_request_matches_python_types_and_native_gate_units() {
    for kind in PET_TYPES {
        let data = direct_pet_payload(kind, 111, 39).unwrap();
        let word =
            |i: u32| u32::from_le_bytes(data[i as usize..i as usize + 4].try_into().unwrap());
        assert_eq!(word(CURRENT_PET_REQUEST), 0);
        assert_eq!(word(CURRENT_PET_RESULT), 0);
        assert_eq!(word(CURRENT_DIRECT_PET_STATUS), 0);
        let offset = CURRENT_PET_KIND as usize;
        assert_eq!(&data[offset..offset + kind.len()], kind.as_bytes());
        assert_eq!(data[offset + kind.len()], 0);
        assert_eq!(word(CURRENT_PET_KIND_LENGTH), kind.len() as u32);
        assert_eq!(word(CURRENT_PET_KIND_LENGTH + 4), 15);
        assert_eq!(word(CURRENT_DIRECT_PET_COORDS), 111);
        assert_eq!(word(CURRENT_DIRECT_PET_COORDS + 4), 39);
    }
    assert!(direct_pet_payload("basilisk_pet_house", 10, 4).is_err());
    assert!(direct_pet_payload("catowl_pet", -1, 4).is_err());
}

#[test]
fn direct_request_consumed_is_not_done() {
    for (request, status, done) in [
        (Some(1), Some(0), false),
        (Some(0), Some(0), false),
        (None, Some(1), false),
        (Some(0), None, false),
        (Some(0), Some(1), true),
        (Some(0), Some(2), true),
        (Some(1), Some(1), false),
        (Some(0), Some(99), false),
    ] {
        assert_eq!(pet_request_complete(request, status), done);
    }
}

#[test]
fn live_position_respects_map_dimensions_and_does_not_rescale_cells_twice() {
    let dims = (0, 0, 230, 100, 13800., 6000.);
    let pos = pet_position(dims, (111, 39), (6690., 2370.)).unwrap();
    assert_eq!(pos, (111.5, 39.5));
    assert!(pet_position(dims, (3, 1), (11550., 4715.)).is_none());
    assert!(pet_position(dims, (111, 39), (414030., 180030.)).is_none());
    assert!(pet_position(dims, (230, 99), (13799., 5999.)).is_none());
    assert!(pet_position(dims, (229, 99), (13800., 5999.)).is_none());
    assert!(pet_position(dims, (11, 99), (f32::NAN, 5999.)).is_none());
    assert_eq!(rounded(15.30000019), 15.3);
    assert_eq!(rounded(0.36000001), 0.36);
}

#[test]
fn verify_spawn_by_exact_new_active_pet_near_explored_gate_even_if_idle() {
    let pet = json!({"address":"0x50000","pet_type":"catowl_pet", "identity_state":"verified",
        "hp":15.3, "hp_state":"verified", "explored":true, "map_col":111, "map_row":39,
        "map_coords_state":"verified","coords_state":"verified"});
    let before = HashSet::from([0x40000]);
    let ok = |row: &Value| verified_new_pet(row, &before, 0x50000, "catowl_pet", (111, 39));
    assert!(ok(&pet));
    assert!(!verified_new_pet(
        &pet,
        &HashSet::from([0x50000]),
        0x50000,
        "catowl_pet",
        (111, 39)
    ));
    for (key, value) in [
        ("explored", json!(false)),
        ("hp", json!(0.)),
        ("address", json!("0x60000")),
        ("map_row", json!(78)),
        ("map_col", json!(2)),
        ("pet_type", json!("basilisk_pet")),
        ("identity_state", json!("unverified")),
        ("coords_state", json!("unverified")),
    ] {
        let mut other = pet.clone();
        other[key] = value;
        assert!(!ok(&other), "{key}");
    }
}

#[test]
fn custom_spawn_requires_world_and_cannot_pass_using_gate_coordinates() {
    let cell = PetCell { col: 170, row: 39 };
    let missing_session = spawn_direct_pets("catowl_pet".into(), 1, None, None, Some(cell));
    assert_eq!(missing_session["state"], "stale");
    let payload = direct_pet_payload("catowl_pet", cell.col, cell.row).unwrap();
    let offset = CURRENT_DIRECT_PET_COORDS as usize;
    assert_eq!(payload[offset..offset + 4], cell.col.to_le_bytes());
    assert_eq!(payload[offset + 4..offset + 8], cell.row.to_le_bytes());
    let mut row = json!({"address":"0x50000","pet_type":"catowl_pet","identity_state":"verified",
        "hp":15.3,"hp_state":"verified","map_col":111,"map_row":39,"explored":true,
        "map_coords_state":"verified","coords_state":"verified"});
    let check = |row: &Value| {
        verified_new_pet(
            row,
            &HashSet::new(),
            0x50000,
            "catowl_pet",
            (cell.col, cell.row),
        )
    };
    assert!(!check(&row));
    row["map_col"] = json!(170);
    assert!(check(&row));
}
