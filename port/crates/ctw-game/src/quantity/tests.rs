use super::*;
use ctw_memory::{MemError, MockMemory};
const A: u32 = 0x10000;
const B: u32 = 0x11000;
const C: u32 = 0x12000;

#[derive(Default)]
struct Memory {
    mem: MockMemory,
    build: Option<u32>,
    writes: Vec<u32>,
    fail: Option<usize>,
    skip_restore: bool,
    swap: bool,
}
impl MemorySource for Memory {
    fn read_build(&self) -> Option<u32> {
        self.build
    }
    fn read(&self, a: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
        self.mem.read(a, len)
    }
    fn write(&mut self, a: u32, data: &[u8]) -> ctw_memory::Result<()> {
        self.writes.push(a);
        if self.swap && self.writes.len() == 3 {
            self.mem.write(A + q::ENC1, &101u32.to_le_bytes())?;
        }
        if let Some(n) = self.fail {
            if n == self.writes.len() {
                self.mem.write(a, &data[..2])?;
                return Err(MemError::Unmapped {
                    addr: a,
                    len: data.len(),
                });
            }
            if self.skip_restore && self.writes.len() > n {
                return Ok(());
            }
        }
        self.mem.write(a, data)
    }
}
fn memory() -> Memory {
    let mut m = Memory::default();
    for (addr, n) in [(A, 0i32), (B, 50), (C, 99_999)] {
        m.mem.map(addr, vec![0x5c; 0x290]);
        for (offset, v) in [
            (q::ENC1, 32),
            (q::ENC2, 45),
            (q::DEC1, 32 ^ n),
            (q::DEC2, 45 ^ n),
        ] {
            m.mem.write(addr + offset, &v.to_le_bytes()).unwrap();
        }
    }
    m
}
#[test]
fn check_entire_selection_before_first_write() {
    for rows in [
        vec![(A, 0, 1), (C, 99, 1)],
        vec![(A, 0, 1), (A, 0, 2)],
        vec![(B, 50, 1), (C, 99_999, 100_000)],
        vec![(A, 0, 11), (u32::MAX, 0, 1)],
    ] {
        let mut m = memory();
        assert!(Game::new(&mut m, 0)
            .write_item_quantities_checked(&rows)
            .is_err());
        assert!(m.writes.is_empty());
    }
    let mut m = memory();
    m.mem.write(B + q::DEC2, &0i32.to_le_bytes()).unwrap();
    assert!(Game::new(&mut m, 0)
        .write_item_quantities_checked(&[(A, 0, 4), (B, 50, 6)])
        .is_err());
    assert!(m.writes.is_empty());
}
#[test]
fn read_profiles_do_not_accept_single_or_batch() {
    for build in [1, 27313933, 27408575] {
        let mut m = memory();
        m.build = Some(build);
        let mut g = Game::new(&mut m, 0);
        assert!(g.write_item_quantity(A, 1).is_err());
        assert!(g.write_item_quantities_checked(&[(B, 50, 4)]).is_err());
        assert!(g.write_item_quantities_atomic(&[(C, 0)]).is_err());
        assert!(m.writes.is_empty());
    }
}
#[test]
fn zero_round_trip_preserves_adjacent_and_unchanged_stacks() {
    let mut m = memory();
    let snapshot = m.mem.snapshot();
    let mut g = Game::new(&mut m, 0);
    assert_eq!(
        g.write_item_quantities_checked(&[(A, 0, 99_999), (C, 99_999, 99_999)])
            .unwrap(),
        vec![(0, 99_999), (99_999, 99_999)]
    );
    g.write_item_quantities_checked(&[(A, 99_999, 0)]).unwrap();
    assert_eq!(
        m.writes,
        [A + q::DEC1, A + q::DEC2, A + q::DEC1, A + q::DEC2]
    );
    assert_eq!(m.mem.snapshot(), snapshot);
}
#[test]
fn partial_second_slot_restores_all_bytes_or_reports_unverified() {
    for skip in [false, true] {
        let mut m = memory();
        m.fail = Some(4);
        m.skip_restore = skip;
        let snapshot = m.mem.snapshot();
        let error = Game::new(&mut m, 0)
            .write_item_quantities_checked(&[(B, 50, 61), (C, 99_999, 0)])
            .unwrap_err();
        assert_eq!(error.contains("无法确认"), skip);
        assert_eq!(m.mem.snapshot() == snapshot, !skip);
        assert!(m.writes[..4].iter().eq(m.writes[4..].iter().rev()));
    }
}
#[test]
fn swapped_key_after_first_row_fails_final_read_and_is_never_overwritten() {
    let mut m = memory();
    m.swap = true;
    let e = Game::new(&mut m, 0)
        .write_item_quantities_checked(&[(A, 0, 3), (B, 50, 2)])
        .unwrap_err();
    assert!(e.contains("无法确认"));
    assert_eq!(m.writes.iter().filter(|a| **a == A + q::DEC1).count(), 1);
    assert_eq!(m.read(A + q::ENC1, 4).unwrap(), 101u32.to_le_bytes());
}
