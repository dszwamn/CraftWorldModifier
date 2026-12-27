use super::{dwarf_offsets as off, Game, MemorySource};
use ctw_memory::{MemError, MockMemory};

const PERSON: u32 = 0x520000;
const PERSON2: u32 = 0x521000;
const X: u32 = PERSON + off::DWARF_X;
const HP: u32 = PERSON + off::DWARF_HP_SECURE;
const SAT: u32 = PERSON + off::DWARF_SAT_SECURE;

#[derive(Default)]
struct Fault {
    mem: MockMemory,
    build: Option<u32>,
    incomplete: bool,
    partial: bool,
    corrupt: bool,
    lose_rollback: bool,
    writes: Vec<(u32, usize)>,
}
impl MemorySource for Fault {
    fn read_build(&self) -> Option<u32> {
        self.build
    }
    fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
        if self.incomplete && addr == SAT && len == 16 {
            return self.mem.read(addr, 12);
        }
        self.mem.read(addr, len)
    }
    fn write(&mut self, addr: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
        self.writes.push((addr, bytes.len()));
        if (self.partial || self.corrupt) && self.writes.len() == 2 {
            self.mem.write(addr, &bytes[..4])?;
            if self.corrupt {
                return Ok(());
            }
            return Err(MemError::Unmapped {
                addr,
                len: bytes.len(),
            });
        }
        if self.lose_rollback && self.writes.len() > 2 {
            return Ok(());
        }
        self.mem.write(addr, bytes)
    }
}

fn seed_person(m: &mut MockMemory, person: u32, hp: f32, sat: f32) {
    m.map(person, vec![0x6a; 0x500]);
    let x = person + off::DWARF_X;
    let hp_addr = person + off::DWARF_HP_SECURE;
    let sat_addr = person + off::DWARF_SAT_SECURE;
    for (a, f) in [(x, 45f32), (x + 4, 66.5f32)] {
        m.write(a, &f.to_le_bytes()).unwrap();
    }
    for (a, n) in [(hp_addr, hp), (sat_addr, sat)] {
        for (i, k) in [(0, 0x123456u32), (4, 0x99afabcd)] {
            m.write(a + i, &(n.to_bits() ^ k).to_le_bytes()).unwrap();
            m.write(a + i + 8, &k.to_le_bytes()).unwrap();
        }
    }
}

fn fixture() -> Fault {
    let mut m = MockMemory::new();
    seed_person(&mut m, PERSON, 6., 7.5);
    Fault {
        mem: m,
        ..Default::default()
    }
}
fn write(m: &mut Fault) -> Result<Vec<&'static str>, String> {
    Game::new(m, 0).write_dwarf_fields(PERSON, Some(0.), None, Some(9.), Some(10.))
}

#[test]
fn writes_only_chosen_values_and_preserves_keys() {
    let mut m = fixture();
    let hp_key = m.read(HP + 8, 8).unwrap();
    let sat_key = m.read(SAT + 8, 8).unwrap();
    assert_eq!(write(&mut m).unwrap(), ["x", "hp", "sat"]);
    assert_eq!(m.writes, [(X, 4), (HP, 8), (SAT, 8)]);
    assert_eq!(m.read(HP + 8, 8).unwrap(), hp_key);
    assert_eq!(m.read(SAT + 8, 8).unwrap(), sat_key);
    let game = Game::new(&mut m, 0);
    assert_eq!(game.read_f32(X), Some(0.));
    assert_eq!(game.read_f32(X + 4), Some(66.5));
    assert_eq!(game.read_secure_float(HP, 0., 10., 0.), Some(9.));
    assert_eq!(game.read_secure_float(SAT, 0., 10., 0.), Some(10.));
}

#[test]
fn batch_writes_multiple_people_with_one_transaction_and_keeps_each_key() {
    let mut m = fixture();
    seed_person(&mut m.mem, PERSON2, 4., 3.);
    let first_keys = m.read(HP + 8, 8).unwrap();
    let second_hp = PERSON2 + off::DWARF_HP_SECURE;
    let second_keys = m.read(second_hp + 8, 8).unwrap();
    let changed = Game::new(&mut m, 0)
        .write_dwarf_fields_batch(&[
            (PERSON, None, None, Some(9.), Some(10.)),
            (PERSON2, None, None, Some(8.), Some(10.)),
        ])
        .unwrap();
    assert_eq!(changed, vec![vec!["hp", "sat"], vec!["hp", "sat"]]);
    assert_eq!(m.read(HP + 8, 8).unwrap(), first_keys);
    assert_eq!(m.read(second_hp + 8, 8).unwrap(), second_keys);
    assert_eq!(
        Game::new(&mut m, 0).read_secure_float(HP, 0., 10., 0.),
        Some(9.)
    );
    assert_eq!(
        Game::new(&mut m, 0).read_secure_float(second_hp, 0., 10., 0.),
        Some(8.)
    );
}

#[test]
fn incomplete_last_snapshot_or_read_profile_prevents_even_first_write() {
    for build in [None, Some(27408575), Some(27313933), Some(1)] {
        let mut m = fixture();
        m.build = build;
        m.incomplete = build.is_none();
        let before = m.mem.snapshot();
        assert!(write(&mut m).is_err());
        assert!(m.writes.is_empty());
        assert_eq!(before, m.mem.snapshot());
    }
}

#[test]
fn partial_failure_and_false_success_restore_every_attempted_field_in_reverse() {
    for partial in [true, false] {
        let mut m = fixture();
        m.partial = partial;
        m.corrupt = !partial;
        let before = m.mem.snapshot();
        assert!(write(&mut m).unwrap_err().contains("已核对原值"));
        let n = if partial { 2 } else { 3 };
        assert_eq!(m.writes.len(), n * 2);
        assert!(m.writes[..n].iter().eq(m.writes[n..].iter().rev()));
        assert_eq!(before, m.mem.snapshot());
    }
}

#[test]
fn failed_rollback_does_not_claim_success() {
    let mut m = fixture();
    m.partial = true;
    m.lose_rollback = true;
    assert!(write(&mut m).unwrap_err().contains("无法确认原值已恢复"));
}
