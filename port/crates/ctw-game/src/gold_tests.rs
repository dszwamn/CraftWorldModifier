use super::{item_offsets as items, item_qty_offsets as qty, offsets, Game, MemorySource};
use ctw_memory::{MemError, MockMemory};

const BASE: u32 = 0x400000;
const WORLD: u32 = 0x500000;
const TABLE: u32 = 0x600000;
const INDEX: u32 = (offsets::V1_GOLD_ENC - qty::ENC1) / items::SLOT_SIZE;
const SLOT: u32 = TABLE + INDEX * items::SLOT_SIZE;

fn fixture(count: u32) -> MockMemory {
    let mut m = MockMemory::new();
    let size = (INDEX + 1) * items::SLOT_SIZE;
    m.map(BASE + items::V1_WORLD, WORLD.to_le_bytes().to_vec());
    m.map(WORLD + items::ARR_START, TABLE.to_le_bytes().to_vec());
    m.map(
        WORLD + items::ARR_END,
        (TABLE + size).to_le_bytes().to_vec(),
    );
    m.map(TABLE, vec![0; size as usize]);
    for (i, name, n) in [(INDEX - 1, "gold", 88), (INDEX, "money", count)] {
        let start = TABLE + i * items::SLOT_SIZE;
        m.write(start + items::NAME_EN, name.as_bytes()).unwrap();
        for (offset, value) in [
            (items::RESOURCE_ID, i),
            (qty::DEC1, n ^ 123),
            (qty::ENC1, 123),
            (qty::DEC2, n ^ 456),
            (qty::ENC2, 456),
        ] {
            m.write(start + offset, &value.to_le_bytes()).unwrap();
        }
    }
    m
}

#[test]
fn gold_round_trip_keeps_ore_unchanged_and_allows_zero_and_upper_limit() {
    let mut m = fixture(0);
    let before = m.snapshot();
    let mut game = Game::new(&mut m, BASE);
    let mut old = 0;
    for n in [1, 99_999, 100_000, 2_000_000_000, 0] {
        assert_eq!(game.write_gold_checked(old, n), Ok(n));
        assert_eq!(game.read_gold(None), Some(n));
        assert_eq!(game.read_money(), Some(n));
        old = n;
    }
    assert_eq!(m.snapshot(), before);
}

#[test]
fn gold_rejects_wrong_id_wrong_slot_torn_pair_and_stale_balance() {
    for (offset, value) in [
        (items::RESOURCE_ID, 0),
        (qty::DEC1, 33),
        (qty::DEC2, 0),
        (items::NAME_EN, 0),
    ] {
        let mut m = fixture(10);
        m.write(SLOT + offset, &(value as u32).to_le_bytes())
            .unwrap();
        let snapshot = m.snapshot();
        assert!(Game::new(&mut m, BASE).write_gold_checked(10, 100).is_err());
        assert_eq!(m.snapshot(), snapshot);
    }
    let mut m = fixture(10);
    let snapshot = m.snapshot();
    assert!(Game::new(&mut m, BASE).write_gold_checked(0, 100).is_err());
    assert!(Game::new(&mut m, BASE)
        .write_gold_checked(10, 2_000_000_001)
        .is_err());
    assert_eq!(snapshot, m.snapshot());
}

struct Fault {
    mem: MockMemory,
    build: Option<u32>,
    writes: usize,
}
impl MemorySource for Fault {
    fn read_build(&self) -> Option<u32> {
        self.build
    }
    fn read(&self, a: u32, n: usize) -> ctw_memory::Result<Vec<u8>> {
        self.mem.read(a, n)
    }
    fn write(&mut self, a: u32, b: &[u8]) -> ctw_memory::Result<()> {
        self.writes += 1;
        if self.writes == 2 {
            return Err(MemError::Unmapped {
                addr: a,
                len: b.len(),
            });
        }
        self.mem.write(a, b)
    }
}
#[test]
fn gold_partial_failure_restores_first_copy_and_read_profiles_receive_no_writes() {
    for build in [
        None,
        Some(ctw_memory::STEAM_27313933),
        Some(ctw_memory::STEAM_27408575),
    ] {
        let mut fault = Fault {
            mem: fixture(9),
            build,
            writes: 0,
        };
        let before = fault.mem.snapshot();
        assert!(Game::new(&mut fault, BASE)
            .write_gold_checked(9, 200)
            .is_err());
        assert_eq!(before, fault.mem.snapshot());
        assert_eq!(fault.writes, if build.is_none() { 4 } else { 0 });
    }
}

#[test]
fn ambiguous_mod_wallet_never_targets_the_first_match() {
    let mut memory = fixture(42);
    memory.write(TABLE + items::NAME_EN, b"MONEY").unwrap();
    let before = memory.snapshot();
    let mut game = Game::new(&mut memory, BASE);
    assert_eq!(game.read_money(), None);
    assert!(game.write_gold_checked(42, 80).is_err());
    assert!(before == memory.snapshot());
}
