use super::*;
use ctw_memory::MockMemory;
use std::cell::Cell;
const BASE: u32 = 0x400000;
const OBJ: u32 = 0x300000;
const MAP: u32 = 0x310000;
struct Data {
    mem: MockMemory,
    changed: bool,
    reads: Cell<u32>,
}
impl MemorySource for Data {
    fn read_build(&self) -> Option<u32> {
        Some(STEAM_27408575)
    }
    fn read(&self, p: u32, n: usize) -> ctw_memory::Result<Vec<u8>> {
        let mut b = self.mem.read(p, n)?;
        if self.changed && p == OBJ {
            if self.reads.get() != 0 {
                b[32] = 2;
            }
            self.reads.set(self.reads.get() + 1);
        }
        Ok(b)
    }
    fn write(&mut self, _: u32, _: &[u8]) -> ctw_memory::Result<()> {
        panic!("read-only")
    }
}
fn sample() -> Data {
    let mut m = MockMemory::new();
    m.map(BASE + 0xe9f6e8, MAP.to_le_bytes().to_vec());
    m.map(BASE + 0xe832e8, OBJ.to_le_bytes().to_vec());
    let mut b = vec![0; 84];
    for (p, v) in [
        (12, 0),
        (16, 17),
        (20, 10),
        (24, u32::MAX),
        (28, 1),
        (32, 0),
        (36, 23.25f32.to_bits()),
        (68, MAP),
        (72, 0x90000),
        (76, 0x90004),
        (80, 0x90008),
    ] {
        b[p..p + 4].copy_from_slice(&v.to_le_bytes());
    }
    m.map(OBJ, b);
    Data {
        mem: m,
        changed: false,
        reads: Cell::new(0),
    }
}
#[test]
fn wait_is_enabled_but_not_active_and_counts_preserve_zero() {
    let mut m = sample();
    let value = crate::read_waves_from(&mut m, BASE).unwrap();
    let report = event(value.clone());
    assert_eq!(value["enabled"], 1);
    assert_eq!(value["portal_count"], 0);
    assert_eq!(value["wave_count"], 1);
    assert!(value.get("expiry_object").is_none());
    assert_eq!(value["counters"]["workers_killed"], 0);
    assert_eq!(value["counters"]["monsters_killed"], 17);
    assert!(value["counters"]["monsters_recorded"].is_null());
    assert_eq!(report["state"], "等待下一波");
    assert_eq!(report["detail"]["countdown"], 23.25);
}
fn wave_with_sites(doors: &[[u32; 2]], queue: &[[u32; 2]]) -> Data {
    let mut d = sample();
    d.mem.map(
        MAP + 0x47c,
        [230u32.to_le_bytes(), 100u32.to_le_bytes()].concat(),
    );
    for (offset, base, stride, xy, rows) in [
        (56, 0x100000u32, 24, 4, doors),
        (44, 0x200000u32, 48, 28, queue),
    ] {
        let mut bytes = vec![0; stride * rows.len()];
        for (row, point) in bytes.chunks_exact_mut(stride).zip(rows) {
            row[xy..xy + 4].copy_from_slice(&point[0].to_le_bytes());
            row[xy + 4..xy + 8].copy_from_slice(&point[1].to_le_bytes());
        }
        let end = base + bytes.len() as u32;
        d.mem.map(base, bytes);
        d.mem
            .write(
                OBJ + offset,
                &[base.to_le_bytes(), end.to_le_bytes(), end.to_le_bytes()].concat(),
            )
            .unwrap();
    }
    d
}
#[test]
fn sites_count_tasks_by_cell_independently_of_list_order_and_entity_count() {
    let mut m = wave_with_sites(&[[169, 41], [110, 42]], &[[110, 42], [169, 41], [110, 42]]);
    let v = crate::read_waves_from(&mut m, BASE).unwrap();
    assert_eq!(
        v["sites"],
        json!([{"col":110,"row":42,"pending":2},{"col":169,"row":41,"pending":1}])
    );
    assert_eq!(v["spawn_tasks"], 3);
    assert_eq!(v["wave_count"], 1);
    assert_eq!(v["portal_count"], 2);
}
#[test]
fn invalid_or_duplicate_sites_hide_positions_only() {
    for bad in [[110, 42], [230, 0], [0, 100], [u32::MAX, 0]] {
        let mut m = wave_with_sites(&[[110, 42], bad], &[]);
        let v = crate::read_waves_from(&mut m, BASE).unwrap();
        assert!(v["sites"].is_null());
        assert_eq!(v["portal_count"], 2);
        assert_eq!(v["spawn_tasks"], 0);
    }
    let mut m = wave_with_sites(&[[0, 0]], &[]);
    m.mem.write(MAP + 0x47c, &0u32.to_le_bytes()).unwrap();
    assert!(crate::read_waves_from(&mut m, BASE).unwrap()["sites"].is_null());
}
#[test]
fn unassigned_or_unavailable_tasks_are_not_displayed_as_zero() {
    let doors = [[0, 0], [229, 99]];
    let mut m = wave_with_sites(&doors, &[]);
    let v = crate::read_waves_from(&mut m, BASE).unwrap();
    assert_eq!(
        v["sites"],
        json!([{"col":0,"row":0,"pending":0},{"col":229,"row":99,"pending":0}])
    );
    let mut m = wave_with_sites(&doors, &[[0, 0], [20, 30]]);
    for malformed in [false, true] {
        if malformed {
            m.mem.write(OBJ + 48, &0x200004u32.to_le_bytes()).unwrap();
        }
        let v = crate::read_waves_from(&mut m, BASE).unwrap();
        assert_eq!(
            v["spawn_tasks"],
            if malformed { Value::Null } else { json!(2) }
        );
        assert_eq!(
            v["sites"],
            json!([{"col":0,"row":0,"pending":null},{"col":229,"row":99,"pending":null}])
        );
    }
}
#[test]
fn unknown_stage_missing_switch_and_disabled_are_distinct() {
    for (code, want) in [
        (1, "进行中"),
        (2, "撤退中"),
        (3, "传送中"),
        (4, "已启用，阶段未知"),
    ] {
        let state = event(json!({"build":STEAM_27408575,"enabled":1,"state":code}));
        assert_eq!(state["state"], want);
    }
    assert_eq!(
        event(json!({"enabled":1,"state":1}))["state"],
        "已启用，阶段未知"
    );
    assert_eq!(
        event(json!({"enabled":0,"build":STEAM_27408575,"state":1}))["state"],
        "未启用"
    );
    let mut m = sample();
    m.mem.write(OBJ + 28, &[4]).unwrap();
    m.mem.write(OBJ + 36, &0f32.to_le_bytes()).unwrap();
    m.mem.write(OBJ + 76, &0x90003u32.to_le_bytes()).unwrap();
    let e = event(crate::read_waves_from(&mut m, BASE).unwrap());
    assert_eq!(e["ok"], false);
    assert_eq!(e["partial_read"], true);
    assert_eq!(e["state"], "未读取");
    assert!(e["detail"]["wave_count"].is_null());
    assert_eq!(e["detail"]["countdown"], 0.0);
}
#[test]
fn refuse_a_wave_from_another_world_or_during_transition() {
    let mut m = sample();
    m.changed = true;
    assert!(crate::read_waves_from(&mut m, BASE).is_err());
    let mut m = sample();
    m.mem.write(OBJ + 68, &(MAP + 4).to_le_bytes()).unwrap();
    assert!(crate::read_waves_from(&mut m, BASE).is_err());
}

#[test]
fn newer_build_is_not_allowed_to_reuse_unverified_runtime_event_offsets() {
    assert!(supports_verified_runtime_event_layout(Some(STEAM_27408575)));
    assert!(!supports_verified_runtime_event_layout(Some(
        ctw_memory::STEAM_27501645
    )));
    assert!(!supports_verified_runtime_event_layout(None));
}

#[test]
#[ignore = "Requires a loaded Steam 27408575 world"]
fn check_current_activity() {
    let report = crate::get_monster_portal_event_state();
    let workers = crate::read_dwarves();
    assert!(workers.ok && workers.skipped == 0);
    assert_eq!(report["ok"], true);
    assert_eq!(report["pid"].as_u64(), workers.pid.map(u64::from));
    assert_eq!(report["detail"]["build"], STEAM_27408575);
    assert!(report["detail"]["phase"].is_string());
    assert!(report["detail"]["counters"]
        .as_object()
        .unwrap()
        .values()
        .all(|v| v.is_u64()));
    println!("wave locations {:?}", report["detail"]["sites"]);
    if report["detail"]["portal_count"].as_u64().unwrap() > 0 {
        let loc = report["detail"]["sites"].as_array().unwrap();
        assert_eq!(
            loc.len() as u64,
            report["detail"]["portal_count"].as_u64().unwrap()
        );
        if loc.iter().all(|p| p["pending"].is_u64()) {
            assert_eq!(
                report["detail"]["spawn_tasks"],
                loc.iter()
                    .map(|p| p["pending"].as_u64().unwrap())
                    .sum::<u64>()
            );
        }
    }
    let counts = workers
        .dwarves
        .iter()
        .map(|w| w.kill_count.unwrap())
        .collect::<Vec<_>>();
    println!(
        "activity {} {} portal={} wave={} tasks={} timer={} counters={} individual={counts:?}",
        report["state"],
        report["detail"]["enabled"],
        report["detail"]["portal_count"],
        report["detail"]["wave_count"],
        report["detail"]["spawn_tasks"],
        report["detail"]["countdown"],
        report["detail"]["counters"]
    );
}

// The field and wave readers share the same Steam 27594712 map anchors.
pub(super) fn map_current_world(mem: &mut MockMemory, world: u32) {
    const GAME: u32 = 0x380000;
    for (address, word) in [
        (BASE + 0xeb2650, world),
        (BASE + 0xe90560, GAME),
        (GAME + 0x30, world),
        (world + 0x468, 0x8200_0000),
        (world + 0x47c, 230),
        (world + 0x480, 100),
        (world + 0x488, 60),
    ] {
        mem.map(address, word.to_le_bytes().to_vec());
    }
}

struct Current {
    mem: MockMemory,
    change: Option<(u32, usize)>,
    seen: Cell<bool>,
}

impl MemorySource for Current {
    fn read_build(&self) -> Option<u32> {
        Some(STEAM_27594712)
    }
    fn read(&self, address: u32, size: usize) -> ctw_memory::Result<Vec<u8>> {
        let mut bytes = self.mem.read(address, size)?;
        if let Some((target, index)) = self.change {
            if address == target && self.seen.replace(true) {
                bytes[index] ^= 1;
            }
        }
        Ok(bytes)
    }
    fn write(&mut self, _: u32, _: &[u8]) -> ctw_memory::Result<()> {
        panic!("world activity must be read-only")
    }
}

fn current_wave() -> Current {
    let mut mem = MockMemory::new();
    map_current_world(&mut mem, MAP);
    mem.map(BASE + 0xe95980, OBJ.to_le_bytes().to_vec());
    let mut manager = vec![0; 124];
    for (offset, value) in [
        (0, BASE + 0xc71468),
        (12, 0),
        (16, 23),
        (20, 8),
        (24, 95),
        (28, 1),
        (32, 3),
        (36, 42.25f32.to_bits()),
        (68, MAP),
    ] {
        manager[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    // Three independently allocated, empty vectors.
    for (off, start, stride) in [(44, 0x90000u32, 48), (56, 0xa0000, 24), (72, 0xb0000, 4)] {
        for (i, word) in [start, start, start + stride].into_iter().enumerate() {
            let at = off + i * 4;
            manager[at..at + 4].copy_from_slice(&word.to_le_bytes());
        }
    }
    mem.map(OBJ, manager);
    Current {
        mem,
        change: None,
        seen: Cell::new(false),
    }
}

#[test]
fn current_phase_flags_and_statistics_are_independent() {
    let mut m = current_wave();
    let wave = crate::read_waves_from(&mut m, BASE).unwrap();
    assert_eq!(wave["mission_completed"], false);
    assert_eq!(wave["sites"], json!([]));
    for key in ["wave_count", "portal_count", "spawn_tasks"] {
        assert_eq!(wave[key], 0, "{key}");
    }
    assert_eq!(
        wave["counters"],
        json!({
            "workers_killed":0,"monsters_killed":23,"workers_recorded":8,"monsters_recorded":95
        })
    );
    let state = event(wave);
    assert_eq!(state["state"], "传送中");
    assert_eq!(state["verification"], "已读取");
    assert_eq!(state["partial_read"], false);

    m.mem.write(OBJ + 108, &[1]).unwrap();
    m.mem.write(OBJ + 28, &[0]).unwrap();
    let state = event(crate::read_waves_from(&mut m, BASE).unwrap());
    assert_eq!(state["detail"]["mission_completed"], true);
    assert_eq!(state["state"], "未启用");
    m.mem.write(OBJ + 108, &[2]).unwrap();
    m.mem.write(OBJ + 28, &[2]).unwrap();
    m.mem.write(OBJ + 24, &(-1i32).to_le_bytes()).unwrap();
    let state = event(crate::read_waves_from(&mut m, BASE).unwrap());
    assert_eq!(state["state"], "未读取");
    assert_eq!(state["partial_read"], true);
    assert!(state["detail"]["mission_completed"].is_null());
    assert!(state["detail"]["counters"]["monsters_recorded"].is_null());
    assert_eq!(state["detail"]["counters"]["workers_killed"], 0);
}

#[test]
fn idle_loaded_world_with_no_creature_allocation_can_still_preview_a_scene() {
    let mut m = current_wave();
    m.mem.write(OBJ + 32, &0u32.to_le_bytes()).unwrap();
    m.mem.write(OBJ + 72, &[0; 12]).unwrap();
    let wave = crate::read_waves_from(&mut m, BASE).unwrap();
    assert_eq!(wave["wave_count"], 0);
    assert_eq!(wave["verification"], "已读取");
    assert_eq!(wave["sites"], json!([]));
    for off in [44, 56] {
        m.mem.write(OBJ + off, &[0; 12]).unwrap();
    }
    let fresh = crate::read_waves_from(&mut m, BASE).unwrap();
    for key in ["wave_count", "portal_count", "spawn_tasks"] {
        assert_eq!(fresh[key], 0);
    }
    assert_eq!(fresh["sites"], json!([]));
    for (off, value) in [(28, 0u32), (32, 1), (36, 0), (60, 4), (76, 4), (80, 4)] {
        let old = m.mem.read(OBJ + off, 4).unwrap();
        m.mem.write(OBJ + off, &value.to_le_bytes()).unwrap();
        let changed = crate::read_waves_from(&mut m, BASE).unwrap();
        assert!(changed["wave_count"].is_null(), "{off}");
        m.mem.write(OBJ + off, &old).unwrap();
    }
}

#[test]
fn unloaded_or_invalid_current_lists_do_not_mean_zero() {
    for (off, key) in [
        (44, "spawn_tasks"),
        (56, "portal_count"),
        (72, "wave_count"),
    ] {
        for bad in [[0u32; 3], [0x90000, 0x90004, 0x90000]] {
            let mut m = current_wave();
            let bytes = bad
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect::<Vec<_>>();
            m.mem.write(OBJ + off, &bytes).unwrap();
            let wave = crate::read_waves_from(&mut m, BASE).unwrap();
            assert!(wave[key].is_null(), "{key}");
            assert_eq!(wave["verification"], "部分读取");
            if off == 56 {
                assert!(wave["sites"].is_null());
            }
            assert_eq!(wave["countdown"], 42.25);
        }
    }
    let mut m = current_wave();
    m.mem.write(OBJ + 44, &[0; 12]).unwrap();
    m.mem.write(OBJ + 60, &0xa0018u32.to_le_bytes()).unwrap();
    let mut door = vec![0; 24];
    door[4..8].copy_from_slice(&8u32.to_le_bytes());
    door[8..12].copy_from_slice(&4u32.to_le_bytes());
    door[12..16].copy_from_slice(&0xc0000u32.to_le_bytes());
    door[20] = 1;
    m.mem
        .map(0xa0000, door)
        .map(0xc0000, (BASE + 0xc64a54).to_le_bytes().to_vec());
    let wave = crate::read_waves_from(&mut m, BASE).unwrap();
    assert_eq!(wave["sites"], json!([{"col":8,"row":4,"pending":null}]));
    assert!(wave["spawn_tasks"].is_null());
}

#[test]
fn cached_dimensions_alone_cannot_establish_an_empty_world() {
    for address in [MAP + 0x468, MAP + 0x488, 0x380000 + 0x30] {
        let mut m = current_wave();
        m.mem.write(address, &0u32.to_le_bytes()).unwrap();
        let report = event(crate::read_waves_from(&mut m, BASE).unwrap());
        assert_eq!(report["state"], "未读取");
        assert_eq!(report["partial_read"], true);
        for key in [
            "state",
            "enabled",
            "countdown",
            "portal_count",
            "wave_count",
            "spawn_tasks",
            "sites",
            "counters",
            "mission_completed",
        ] {
            assert!(report["detail"][key].is_null(), "{address:#x} {key}");
        }
    }
}

#[test]
fn current_wave_rejects_ownership_drift_and_withholds_unstable_statistics() {
    for (address, word) in [
        (OBJ, BASE + 0xc70458),
        (OBJ + 68, MAP + 4),
        (BASE + 0xeb2650, 0),
        (MAP + 0x47c, 0),
        (MAP + 0x480, 1001),
    ] {
        let mut m = current_wave();
        m.mem.write(address, &word.to_le_bytes()).unwrap();
        assert!(
            crate::read_waves_from(&mut m, BASE).is_err(),
            "{address:#x}"
        );
    }
    for drift in [
        (OBJ, 0),
        (OBJ, 32),
        (OBJ, 44),
        (MAP + 0x47c, 0),
        (MAP + 0x468, 0),
    ] {
        let mut m = current_wave();
        m.change = Some(drift);
        assert!(crate::read_waves_from(&mut m, BASE).is_err());
    }
    let mut m = current_wave();
    m.change = Some((OBJ, 16));
    let wave = crate::read_waves_from(&mut m, BASE).unwrap();
    assert!(wave["counters"]["monsters_killed"].is_null());
    assert_eq!(wave["counters"]["workers_recorded"], 8);
    assert_eq!(wave["phase"], "传送中");
    let mut m = current_wave();
    m.change = Some((OBJ + 108, 0));
    assert!(crate::read_waves_from(&mut m, BASE).unwrap()["mission_completed"].is_null());
}

#[test]
fn current_statistics_do_not_enable_the_legacy_manager_or_unknown_builds() {
    let mut m = current_wave();
    let mut game = Game::new(&mut m, BASE);
    assert!(waves(&game, OBJ).is_err());
    for build in [
        None,
        Some(STEAM_27594712 + 1),
        Some(ctw_memory::STEAM_27313933),
    ] {
        game.reads = ctw_game::read_layout::ReadLayout::for_build(build);
        assert!(waves_new_build(&game, OBJ).is_err());
        assert!(!supports_verified_runtime_event_layout(build));
    }
    game.reads = ctw_game::read_layout::ReadLayout::for_build(Some(STEAM_27501645));
    game.mem
        .mem
        .map(BASE + game.reads.world, MAP.to_le_bytes().to_vec());
    game.mem
        .mem
        .map(BASE + game.reads.waves, OBJ.to_le_bytes().to_vec());
    game.mem
        .mem
        .write(OBJ, &(BASE + 0xc70458).to_le_bytes())
        .unwrap();
    game.mem.mem.write(OBJ + 44, &[0; 12]).unwrap();
    let old = waves_new_build(&game, OBJ).unwrap();
    assert!(old["counters"].is_null());
    assert!(old.get("mission_completed").is_none());
    assert_eq!(old["spawn_tasks"], 0);
}

#[test]
fn personal_counts_require_the_same_current_map_roster_type_and_value() {
    const MANAGER: u32 = 0x9000_0000;
    const LIST: u32 = 0x9100_0000;
    const WORKER: u32 = 0x9200_0000;
    let mut m = current_wave();
    for (address, word) in [
        (BASE + 0xe9054c, MANAGER),
        (MANAGER + 0x40, LIST),
        (MANAGER + 0x44, LIST + 4),
        (LIST, WORKER),
        (WORKER, BASE + 0xc8ba48),
        (WORKER + 0x428, 105f32.to_bits()),
        (WORKER + 0x42c, 17f32.to_bits()),
        (WORKER + 0x938, 1),
        (WORKER + 3332, 0),
    ] {
        m.mem.map(address, word.to_le_bytes().to_vec());
    }
    let mut game = Game::new(&mut m, BASE);
    let roster = game.read_dwarf_roster(None).unwrap();
    assert_eq!(roster.rows.len(), 1);
    assert_eq!(
        personal_counts(&mut game, &roster, None).get(&WORKER),
        Some(&0)
    );
    game.mem
        .mem
        .write(WORKER + 3332, &37u32.to_le_bytes())
        .unwrap();
    assert_eq!(
        personal_counts(&mut game, &roster, None).get(&WORKER),
        Some(&37)
    );
    for (address, previous) in [
        (WORKER, BASE + 0xc8ba48),
        (WORKER + 3332, 37),
        (LIST, WORKER),
        (MAP + 0x468, 0x8200_0000),
    ] {
        game.mem
            .mem
            .write(address, &u32::MAX.to_le_bytes())
            .unwrap();
        assert!(personal_counts(&mut game, &roster, None).is_empty());
        game.mem
            .mem
            .write(address, &previous.to_le_bytes())
            .unwrap();
    }
    game.mem.change = Some((WORKER + 3332, 0));
    assert!(personal_counts(&mut game, &roster, None).is_empty());
}
