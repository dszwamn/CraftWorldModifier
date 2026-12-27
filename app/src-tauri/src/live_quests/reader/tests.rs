use super::*;
use ctw_memory::{MockMemory, STEAM_27313933};
use std::cell::Cell;

const BASE: u32 = 0x400000;
const WORLD: u32 = 0x200000;
const CTX: u32 = 0x210000;
const MAN: u32 = 0x310000;
const ACTIVE: u32 = 0x320000;
const WAIT: u32 = 0x330000;
const ALL: u32 = 0x340000;
const A: u32 = 0x350000;
const B: u32 = 0x360000;
const CHILD: u32 = 0x370000;
const COND: u32 = 0x380000;

fn set(buf: &mut [u8], i: usize, v: u32) {
    buf[i..i + 4].copy_from_slice(&v.to_le_bytes());
}
fn text(buf: &mut [u8], i: usize, value: &str) {
    assert!(value.len() <= 15);
    buf[i..i + value.len()].copy_from_slice(value.as_bytes());
    set(buf, i + 16, value.len() as u32);
    set(buf, i + 20, 15);
}
fn vector(buf: &mut [u8], i: usize, ptr: u32, n: u32) {
    set(buf, i, ptr);
    set(buf, i + 4, ptr + n);
    set(buf, i + 8, ptr + n);
}
fn encode(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|n| n.to_le_bytes()).collect()
}

struct Fixture {
    data: MockMemory,
    build: Option<u32>,
    change: u32,
    hits: Cell<u32>,
}

impl MemorySource for Fixture {
    fn read_build(&self) -> Option<u32> {
        self.build
    }
    fn read(&self, ptr: u32, n: usize) -> ctw_memory::Result<Vec<u8>> {
        let mut raw = self.data.read(ptr, n)?;
        if ptr == self.change {
            self.hits.set(self.hits.get() + 1);
            if self.hits.get() > 1 {
                if ptr == COND {
                    set(&mut raw, 12, 4)
                } else if ptr == ALL {
                    set(&mut raw, 0, A);
                    set(&mut raw, 4, B)
                } else {
                    raw[0] ^= 8
                }
            }
        }
        Ok(raw)
    }
    fn write(&mut self, _: u32, _: &[u8]) -> ctw_memory::Result<()> {
        panic!("read-only")
    }
}
impl Fixture {
    fn put(&mut self, ptr: u32, value: u32) {
        self.data.write(ptr, &value.to_le_bytes()).unwrap()
    }
    fn sample(&mut self) -> Result<Snapshot> {
        crate::live_quests::capture(self, BASE).map(|p| p.0)
    }
}

fn source_for(build: u32) -> Fixture {
    // Keep the fixture independent of ReadLayout so a manager/record mix-up
    // or a stale singleton address cannot make the test pass by construction.
    let (
        world_rva,
        game_rva,
        manager_rva,
        task_vtable,
        manager_vtable,
        manager_secondary,
        requirement_vtable,
    ) = match build {
        STEAM_27408575 => (
            0xe9f6e8, 0xe7dec8, 0xe7debc, 0xc68d00, 0xc69310, 0xc69318, 0xc68e28,
        ),
        STEAM_27501645 => (
            0xeb0ea0, 0xe8f568, 0xe8f55c, 0xc78d40, 0xc79350, 0xc79358, 0xc78e68,
        ),
        STEAM_27594712 => (
            0xeb2650, 0xe90560, 0xe90554, 0xc79d60, 0xc7a370, 0xc7a378, 0xc79e88,
        ),
        _ => panic!("no quest fixture for Steam {build}"),
    };
    let mut data = MockMemory::new();
    let mut world = vec![0; 0x48c];
    set(&mut world, 0x468, 0x500000);
    set(&mut world, 0x47c, 230);
    set(&mut world, 0x480, 100);
    set(&mut world, 0x488, 60);
    data.map(BASE + world_rva, encode(&[WORLD]))
        .map(BASE + game_rva, encode(&[CTX]))
        .map(CTX + 0x30, encode(&[WORLD]))
        .map(WORLD, world);
    let mut manager = vec![0; 48];
    set(&mut manager, 0, BASE + manager_vtable);
    set(&mut manager, 8, BASE + manager_secondary);
    vector(&mut manager, 12, ACTIVE, 4);
    vector(&mut manager, 24, WAIT, 4);
    vector(&mut manager, 36, ALL, 8);
    data.map(BASE + manager_rva, encode(&[MAN]))
        .map(MAN, manager)
        .map(ACTIVE, encode(&[A]))
        .map(WAIT, encode(&[B]))
        .map(ALL, encode(&[B, A]));
    for (ptr, id, on) in [(A, "dig", true), (B, "later", false)] {
        let mut row = vec![0; 252];
        set(&mut row, 0, BASE + task_vtable);
        text(&mut row, 8, id);
        text(&mut row, 104, if on { "%title" } else { "" });
        text(&mut row, 128, if on { "%desc" } else { "" });
        row[197] = u8::from(on);
        if on {
            vector(&mut row, 184, CHILD, 4);
        }
        data.map(ptr, row);
    }
    data.map(CHILD, encode(&[COND])).map(
        COND,
        encode(&[BASE + requirement_vtable, 0, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
    );
    Fixture {
        data,
        build: Some(build),
        change: 0,
        hits: Cell::new(0),
    }
}

fn source() -> Fixture {
    source_for(STEAM_27408575)
}

#[test]
fn queues_are_independent_from_storage_order_and_zero_is_not_missing() {
    let read = source().sample().unwrap();
    assert_eq!(read.journal.listed, 1);
    assert_eq!(read.flags["later"].pending, Some(1));
    let report = crate::live_quests::present(&read, &serde_json::json!({})).unwrap();
    assert_eq!(report["rows"][0]["id"], "dig");
    assert_eq!(report["rows"][0]["progress"], "0 / 10");
    assert_eq!(report["rows"][1]["progress"], "");
    assert_eq!(report["rows"][1]["pending_position"], 1);
    assert!(report["rows"][1]["position"].is_null());
    assert_eq!(report["rows"][0]["marked_done"], false);
}

#[test]
fn steam_27501645_uses_current_manager_task_and_requirement_vtables() {
    let read = source_for(STEAM_27501645).sample().unwrap();
    assert_eq!(read.journal.listed, 1);
    assert_eq!(read.flags["later"].pending, Some(1));
    assert_eq!(read.journal.records[1].requirements[0].kind, "dig_property");
}

#[test]
fn steam_27594712_lists_and_compares_only_the_changed_requirement() {
    let mut s = source_for(STEAM_27594712);
    let before = s.sample().unwrap();
    s.put(COND + 12, 4);
    s.data.write(A + 198, &[1, 1]).unwrap();
    let after = s.sample().unwrap();
    let log = crate::live_quests::present(&after, &serde_json::json!({})).unwrap();
    assert_eq!(log["count"], 2);
    assert_eq!(log["listed"], 1);
    assert_eq!(log["pending"], 1);
    assert_eq!(log["rows"][0]["id"], "dig");
    assert_eq!(log["rows"][0]["position"], 1);
    assert_eq!(log["rows"][0]["marked_done"], true);
    assert_eq!(log["rows"][0]["marked_read"], true);
    assert_eq!(log["rows"][0]["requirements"][0]["kind"], "dig_property");
    assert_eq!(log["rows"][0]["progress"], "4 / 10");
    assert_eq!(log["rows"][1]["pending_position"], 1);
    let diff = crate::save_quests::compare(&before.journal, &after.journal);
    assert_eq!(diff["changes"].as_array().unwrap().len(), 1);
    assert_eq!(diff["changes"][0]["id"], "dig");
    assert_eq!(diff["changes"][0]["before"]["progress"], "0 / 10");
    assert_eq!(diff["changes"][0]["after"]["progress"], "4 / 10");
}

#[test]
fn steam_27594712_rejects_manager_instance_confusion_and_previous_layout() {
    for (ptr, wrong_rva) in [
        (MAN, 0xc79d60),
        (MAN, 0xc79350),
        (MAN + 8, 0xc79358),
        (A, 0xc7a370),
        (B, 0xc78d40),
    ] {
        let mut s = source_for(STEAM_27594712);
        s.put(ptr, BASE + wrong_rva);
        assert!(
            s.sample().is_err(),
            "accepted {ptr:x} with type {wrong_rva:x}"
        );
    }
    let mut old = source_for(STEAM_27501645);
    old.build = Some(STEAM_27594712);
    assert!(old.sample().is_err());
    let mut sample = source_for(STEAM_27594712);
    sample.put(COND, BASE + 0xc78e68);
    let journal = sample.sample().unwrap().journal;
    let unknown = &journal.records[1].requirements[0];
    assert_eq!(
        (unknown.kind, unknown.current, unknown.goal),
        ("unknown", None, None)
    );
}

#[test]
fn requirement_vtables_are_version_scoped() {
    let current = [
        (0xc78d6c, "dig_tunnel"),
        (0xc78df8, "build_block"),
        (0xc78e68, "dig_property"),
        (0xc78ed0, "craft"),
        (0xc78f18, "house_activate"),
        (0xc78f60, "food_to_table"),
        (0xc78fa8, "put_to_char_inv"),
        (0xc79020, "kill"),
        (0xc7906c, "house_area"),
        (0xc790b8, "deep"),
        (0xc790f8, "cast_spell"),
        (0xc7914c, "shop"),
        (0xc79184, "dig_res"),
        (0xc791e4, "use_device"),
        (0xc79228, "collect"),
        (0xc79288, "find_hidden"),
        (0xc792cc, "technology"),
    ];
    let newest = [
        0xc79d8c, 0xc79e18, 0xc79e88, 0xc79ef0, 0xc79f38, 0xc79f80, 0xc79fc8, 0xc7a040, 0xc7a08c,
        0xc7a0d8, 0xc7a118, 0xc7a16c, 0xc7a1a4, 0xc7a204, 0xc7a248, 0xc7a2a8, 0xc7a2ec,
    ];
    assert_eq!(current.len(), newest.len());
    for ((vtable, kind), latest) in current.into_iter().zip(newest) {
        assert_eq!(requirement_kind(Some(STEAM_27501645), vtable), kind);
        assert_eq!(requirement_kind(Some(STEAM_27408575), vtable), "unknown");
        assert_eq!(requirement_kind(Some(STEAM_27594712), latest), kind);
        assert_eq!(requirement_kind(Some(STEAM_27594712), vtable), "unknown");
        assert_eq!(requirement_kind(Some(STEAM_27501645), latest), "unknown");
        assert_eq!(
            requirement_kind(Some(STEAM_27594712 + 1), latest),
            "unknown"
        );
    }
    assert_eq!(requirement_kind(Some(STEAM_27594712), 0xc79ec0), "unknown");
    assert_eq!(requirement_kind(Some(STEAM_27501645), 0xc68e68), "unknown");
}
#[test]
fn wrong_build_missing_or_switched_world_never_supplies_tasks() {
    for build in [
        None,
        Some(STEAM_27313933),
        Some(1),
        Some(STEAM_27594712 + 1),
    ] {
        let mut s = source();
        s.build = build;
        assert!(s.sample().unwrap_err().contains("已适配"));
        let game = Game::new(&mut s, BASE);
        assert!(stable(&game, WORLD).unwrap_err().contains("已适配"));
    }
    let mut s = source();
    s.put(CTX + 0x30, 0);
    assert!(s.sample().is_err());
    let mut s = source();
    s.change = WORLD + 0x468;
    assert!(s.sample().unwrap_err().contains("地图已变化"));
}
#[test]
fn invalid_vectors_references_strings_and_flags_fail_closed() {
    for (ptr, v) in [
        (MAN, 0),
        (MAN + 8, 0),
        (A, 0),
        (ALL, A),
        (ACTIVE, B),
        (WAIT, A),
        (WAIT, CTX),
        (MAN + 40, ALL + 3),
        (MAN + 44, ALL + 4),
        (MAN + 40, ALL + 40_000),
        (MAN + 36, 0xfffffff0),
        (MAN + 36, ALL + 1),
        (A + 8 + 16, 16),
        (A + 104 + 20, 0),
        (COND + 8, 0),
        (COND + 12, u32::MAX),
        (A + 196, 0),
        (A + 196, 0x02000100),
        (A + 196, 0x00020100),
        (A + 172, 0x10000),
    ] {
        let mut s = source();
        s.put(ptr, v);
        assert!(s.sample().is_err(), "accepted {ptr:x} {v:x}");
    }
    let mut s = source();
    s.data.write(B + 8, b"DIG\0").unwrap();
    s.put(B + 24, 3);
    assert!(s.sample().unwrap_err().contains("ID 重复"));
}
#[test]
fn same_length_reorder_or_changed_counter_is_not_a_stable_read() {
    for build in [STEAM_27408575, STEAM_27501645, STEAM_27594712] {
        for addr in [ALL, COND] {
            let mut s = source_for(build);
            s.change = addr;
            assert!(s.sample().unwrap_err().contains("两次读取"));
        }
    }
}
#[test]
fn tunnel_counts_distinct_coordinates_and_series_instead_of_a_generic_counter() {
    let mut s = source();
    s.put(COND, BASE + 0xc68d2c);
    s.data
        .write(COND + 32, &encode(&[0x390000, 0x390020, 0x390020, 3]))
        .unwrap();
    s.data.map(0x390000, encode(&[8, 6, 8, 7, 4, 2, 8, 7]));
    let log = s.sample().unwrap().journal;
    let req = &log.records[1].requirements[0];
    assert_eq!(
        (req.current, req.goal, req.points),
        (None, Some(3), Some(4))
    );
    let tunnel = req.tunnel.as_ref().unwrap();
    assert_eq!(
        (tunnel.unique, tunnel.horizontal, tunnel.vertical),
        (3, 1, 2)
    );
}
#[test]
fn unknown_conditions_have_no_invented_fraction_and_kill_ids_stay_local() {
    let mut s = source();
    s.put(COND, BASE + 0xff0000);
    let log = s.sample().unwrap().journal;
    let req = &log.records[1].requirements[0];
    assert_eq!((req.kind, req.current, req.goal), ("unknown", None, None));
    s.put(COND, BASE + 0xc68fe0);
    s.data
        .write(COND + 16, &encode(&[0x390000, 0x390008, 0x390008]))
        .unwrap();
    s.data.map(0x390000, encode(&[35, 18]));
    let log = s.sample().unwrap().journal;
    assert_eq!(log.records[1].requirements[0].targets, [35, 18]);
}
#[test]
fn research_preserves_real_positions_past_empty_cells_and_rejects_duplicates() {
    for (build, requirement, reciper) in [
        (STEAM_27408575, 0xc6928c, 0xe7ccc8),
        (STEAM_27501645, 0xc792cc, 0xe8e368),
        (STEAM_27594712, 0xc7a2ec, 0xe8f360),
    ] {
        check_research_positions(build, requirement, reciper);
    }
}

fn check_research_positions(build: u32, requirement: u32, reciper: u32) {
    let mut s = source_for(build);
    s.put(COND, BASE + requirement);
    s.put(COND + 16, 1);
    let mut groups = vec![0; 48];
    vector(&mut groups, 0, 0x3c0000, tech::NODE_SIZE * 2);
    let mut cells = vec![0; tech::NODE_SIZE as usize * 2];
    text(&mut cells, 4, "");
    text(&mut cells, 144, "first");
    set(&mut cells, 140 + 104, 1);
    set(&mut cells, 140 + 100, 0.5f32.to_bits());
    s.data
        .map(BASE + reciper, encode(&[0x3a0000]))
        .map(0x3a0000 + tech::GROUPS, groups)
        .map(0x3c0000, cells);
    let read = s.sample().unwrap();
    assert_eq!(
        read.journal.records[1].requirements[0].research,
        Some([1, 0])
    );
    assert_eq!(
        read.research.unwrap(),
        Research::from_nodes(vec![([1, 0], "first".into(), 1, 0.5)]).unwrap()
    );
    let mut duplicate = vec![0; 24];
    text(&mut duplicate, 0, "FIRST");
    s.data.write(0x3c0004, &duplicate).unwrap();
    let read = s.sample().unwrap();
    assert!(read.research.is_none());
    assert_eq!(read.journal.records[1].requirements[0].current, None);
}
