use super::*;
use ctw_memory::MockMemory;
const BASE: u32 = 0x400000;
const WORLD: u32 = 0x310000;
const OBJ: u32 = 0x320000;
const BOARD: u32 = 0x330000;
const HEAD: u32 = 0x340000;
const NODE: u32 = 0x350000;
struct Data(MockMemory, u32);
impl MemorySource for Data {
    fn read_build(&self) -> Option<u32> {
        Some(self.1)
    }
    fn read(&self, p: u32, n: usize) -> ctw_memory::Result<Vec<u8>> {
        self.0.read(p, n)
    }
    fn write(&mut self, _: u32, _: &[u8]) -> ctw_memory::Result<()> {
        panic!("read only")
    }
}
fn put(buf: &mut [u8], off: usize, n: u32) {
    buf[off..off + 4].copy_from_slice(&n.to_le_bytes())
}
fn sample_for(build: u32) -> Data {
    let layout = layout_for(Some(build)).unwrap();
    let mut m = MockMemory::new();
    let mut board = vec![0; 216];
    for (i, v) in [
        (0, BASE + layout.primary),
        (16, OBJ),
        (64, 0x101),
        (176, BASE + layout.singleton),
        (180, BASE + layout.debugger),
        (208, HEAD),
        (212, 1),
    ] {
        put(&mut board, i, v);
    }
    m.map(BASE + layout.root, BOARD.to_le_bytes().to_vec())
        .map(BOARD, board);
    let mut owner = vec![0; 168];
    for (i, v) in [
        (108, WORLD),
        (128, 0x360000),
        (132, 0x360004),
        (136, 0x360004),
    ] {
        put(&mut owner, i, v);
    }
    m.map(OBJ, owner)
        .map(0x360000, BOARD.to_le_bytes().to_vec());
    let mut header = vec![0; 16];
    for i in [0, 4, 8] {
        put(&mut header, i, NODE);
    }
    header[13] = 1;
    m.map(HEAD, header);
    let mut node = vec![
        0;
        if build == ctw_memory::STEAM_27594712 {
            112
        } else {
            72
        }
    ];
    for i in [0, 4, 8] {
        put(&mut node, i, HEAD);
    }
    node[20..24].copy_from_slice(b"test");
    put(&mut node, 36, 4);
    put(&mut node, 40, 15);
    put(&mut node, 48, 1);
    node[65] = 3;
    m.map(NODE, node);
    Data(m, build)
}
fn sample() -> Data {
    sample_for(ctw_memory::STEAM_27408575)
}
#[test]
fn typed_component_requires_world_parent_and_exact_tree_membership() {
    let mut m = sample();
    let value = observe(&Game::new(&mut m, BASE), WORLD).unwrap();
    assert_eq!(value.fields["test"], Field::Boolean(false));
    assert_eq!(describe(&value.fields)["rows"][0]["entry"]["value"], false);
    for (ptr, n) in [
        (BOARD, 0u32),
        (BOARD + 168, 1),
        (BOARD + 176, 0),
        (BOARD + 212, 2),
        (OBJ + 108, 0),
        (0x360000, 0),
        (NODE, NODE),
        (NODE + 4, 0),
        (NODE + 56, 2),
        (NODE + 36, 1000),
        (HEAD, HEAD),
    ] {
        let mut m = sample();
        m.0.write(ptr, &n.to_le_bytes()).unwrap();
        assert!(observe(&Game::new(&mut m, BASE), WORLD).is_err(), "{ptr:x}");
    }
}

#[test]
fn newer_blackboard_layout_reads_the_same_typed_tree() {
    let mut memory = sample_for(ctw_memory::STEAM_27501645);
    let value = observe(&Game::new(&mut memory, BASE), WORLD).unwrap();
    assert_eq!(value.fields["test"], Field::Boolean(false));
    assert_eq!(value.fields.len(), 1);
    assert_eq!(value.report(), describe(&value.fields));
    assert!(value.report()["rows"][0].get("is_changed").is_none());
}

#[test]
fn unsupported_blackboard_builds_fail_before_reading_a_root() {
    assert!(layout_for(None).is_err());
    for build in [
        ctw_memory::STEAM_27313933,
        ctw_memory::STEAM_27408575 + 1,
        ctw_memory::STEAM_27594712 + 1,
    ] {
        let mut memory = sample_for(ctw_memory::STEAM_27408575);
        memory.1 = build;
        assert!(observe(&Game::new(&mut memory, BASE), WORLD).is_err());
    }
}

#[test]
#[ignore = "Requires the running Steam 27501645 world, read only"]
fn current_new_build_blackboard_is_non_empty() {
    let value = super::current().unwrap();
    assert_eq!(value["read_only"], true);
    assert_eq!(value["build"], ctw_memory::STEAM_27501645);
    assert_eq!(value["fields"]["ok"], true);
    assert!(value["fields"]["count"].as_u64().unwrap_or(0) > 0);
}

#[test]
#[ignore = "Requires an explicitly selected matching save and Steam 27408575"]
fn compare_current_event_dictionary() {
    let path = std::path::PathBuf::from(std::env::var_os("CTW_LIVE_QUEST_COMPARE").unwrap());
    let raw = crate::save_map::stable_file(&path).unwrap();
    let disk = world_fields::parse(&raw).unwrap();
    let mut process = LiveProcess::attach(crate::GAME_EXE).unwrap();
    let base = process.base;
    let (live, _) = capture(&mut process, base).unwrap();
    let report = describe(&live);
    println!(
        "world events live={} unset={} unsupported={} disk={} keys={:?}",
        report["count"],
        report["unset"],
        report["unsupported"],
        disk.len(),
        live.keys().collect::<Vec<_>>()
    );
    assert_eq!(Some(raw), crate::save_map::stable_file(&path));
    assert_eq!(live, disk);
}

fn current_sample() -> Data {
    let mut m = sample_for(ctw_memory::STEAM_27594712);
    super::super::tests::map_current_world(&mut m.0, WORLD);
    m
}

#[test]
fn steam_27594712_uses_its_own_board_and_keeps_change_flags_separate_from_values() {
    let layout = layout_for(Some(ctw_memory::STEAM_27594712)).unwrap();
    assert_eq!(
        (
            layout.root,
            layout.primary,
            layout.singleton,
            layout.debugger
        ),
        (0xe90acc, 0xc4d408, 0xc4d448, 0xc4d450)
    );
    for (tag, bits, flag, expected) in [
        (0u32, 0u32, 0u8, Field::Unset),
        (1, 0, 1, Field::Boolean(false)),
        (1, 1, 0, Field::Boolean(true)),
        (2, 0, 1, Field::Integer(0)),
        (3, 1.25f32.to_bits(), 0, Field::Float(1.25)),
        (8, 123, 1, Field::Unsupported(8)),
    ] {
        let mut m = current_sample();
        m.0.write(NODE + 48, &tag.to_le_bytes()).unwrap();
        m.0.write(NODE + 56, &bits.to_le_bytes()).unwrap();
        m.0.write(NODE + 96, &[flag]).unwrap();
        let (snapshot, dims) = capture_observation(&mut m, BASE).unwrap();
        assert_eq!(dims.1, WORLD);
        let report = snapshot.report();
        assert_eq!(report["count"], 1);
        assert_eq!(report["rows"][0]["entry"], json!(expected));
        assert_eq!(report["rows"][0]["is_changed"], flag == 1);
        assert_eq!(report["changed_count"], u32::from(flag));
        assert_eq!(report["unset"], u32::from(tag == 0));
        assert_eq!(report["unsupported"], u32::from(tag == 8));
        assert_eq!(capture(&mut m, BASE).unwrap().0, snapshot.fields);
    }
}

#[test]
fn current_board_rejects_stale_types_unloaded_map_and_incomplete_tree() {
    let mut old = sample_for(ctw_memory::STEAM_27501645);
    old.1 = ctw_memory::STEAM_27594712;
    assert!(observe(&Game::new(&mut old, BASE), WORLD).is_err());
    let mut unloaded = sample_for(ctw_memory::STEAM_27594712);
    assert!(capture(&mut unloaded, BASE).is_err());
    for (ptr, n) in [
        (BOARD, BASE + STEAM_27501645_LAYOUT.primary),
        (BOARD + 176, BASE + STEAM_27501645_LAYOUT.singleton),
        (BOARD + 180, BASE + STEAM_27501645_LAYOUT.debugger),
        (BOARD + 64, 0x01),
        (BOARD + 168, 1),
        (OBJ + 108, WORLD + 4),
        (OBJ + 132, 0x360000),
        (BOARD + 208, 0),
        (BOARD + 212, 0),
        (BOARD + 212, LIMIT as u32 + 1),
        (NODE + 96, 2),
        (WORLD + 0x468, 0),
        (WORLD + 0x47c, 0),
    ] {
        let mut m = current_sample();
        m.0.write(ptr, &n.to_le_bytes()).unwrap();
        assert!(capture(&mut m, BASE).is_err(), "{ptr:#x}");
    }
}

#[test]
fn current_empty_dictionary_requires_a_valid_sentinel_and_world() {
    let mut m = current_sample();
    m.0.write(BOARD + 212, &0u32.to_le_bytes()).unwrap();
    for link in [0, 4, 8] {
        m.0.write(HEAD + link, &HEAD.to_le_bytes()).unwrap();
    }
    let (snapshot, _) = capture_observation(&mut m, BASE).unwrap();
    assert_eq!(snapshot.report()["count"], 0);
    assert_eq!(snapshot.report()["changed_count"], 0);
    m.0.write(HEAD + 13, &[0]).unwrap();
    assert!(capture(&mut m, BASE).is_err());
}

#[test]
fn changing_native_flag_invalidates_the_snapshot_even_when_value_is_stable() {
    struct Changed(Data, std::cell::Cell<bool>);
    impl MemorySource for Changed {
        fn read_build(&self) -> Option<u32> {
            self.0.read_build()
        }
        fn read(&self, p: u32, n: usize) -> ctw_memory::Result<Vec<u8>> {
            let mut bytes = self.0.read(p, n)?;
            if p == NODE && self.1.replace(true) {
                bytes[96] = 1;
            }
            Ok(bytes)
        }
        fn write(&mut self, _: u32, _: &[u8]) -> ctw_memory::Result<()> {
            panic!("read only")
        }
    }
    let mut m = Changed(current_sample(), std::cell::Cell::new(false));
    assert!(capture(&mut m, BASE).is_err());
}

#[test]
#[ignore = "Read only: requires a loaded Steam 27594712 world"]
fn steam_27594712_current_world_read_only() {
    use crate::world_activity::{event, personal_counts};
    use ctw_memory::STEAM_27594712;

    let mut process = LiveProcess::attach(crate::GAME_EXE).expect("无法读取游戏进程");
    assert_eq!(process.read_only_build(), Some(STEAM_27594712));
    let base = process.base;
    let (snapshot, dims) = capture_observation(&mut process, base).expect("世界事件字段未通过核对");
    let fields = snapshot.report();
    let wave = crate::read_waves_from(&mut process, base).expect("红门管理器未通过核对");
    let report = event(wave);
    let mut game = Game::new(&mut process, base);
    let roster = game.read_dwarf_roster(None).expect("居民名单不可读");
    let counts = personal_counts(&mut game, &roster, None);
    let individual: Vec<_> = roster
        .rows
        .iter()
        .map(|worker| (worker.index, counts.get(&worker.address).copied()))
        .collect();
    assert!(
        crate::map_source_unchanged(&mut process, base, dims),
        "读取期间地图发生变化"
    );
    println!(
        "Steam {STEAM_27594712} pid={} map={}x{} fields={fields}",
        process.pid, dims.2, dims.3
    );
    println!("waves={report}");
    println!(
        "resident_kills(index, count)={individual:?} skipped={}",
        roster.skipped()
    );

    assert_eq!(fields["count"], snapshot.fields.len());
    assert_eq!(
        fields["changed_count"],
        fields["rows"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["is_changed"] == true)
            .count()
    );
    assert_eq!(report["ok"], true);
    assert_eq!(report["detail"]["build"], STEAM_27594712);
    assert!(report["detail"]["phase"].is_string());
    assert!(report["detail"]["mission_completed"].is_boolean());
    assert!(report["detail"]["counters"].is_object());
    assert_eq!(roster.skipped(), 0);
    assert_eq!(counts.len(), roster.rows.len(), "部分个人计数未确认");
}
