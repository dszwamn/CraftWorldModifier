use super::*;
use ctw_game::item_offsets as it;
use ctw_memory::{MemError, MockMemory};

const ROOT: u32 = 0x410000;
const WORLD: u32 = 0x420000;
const FIRST: u32 = 0x500000;
const N: u32 = 5;
#[derive(Default)]
struct Table {
    mem: MockMemory,
    writes: Vec<(u32, usize)>,
    build: Option<u32>,
    fail: Option<usize>,
    fail_restore: bool,
}
impl MemorySource for Table {
    fn read_build(&self) -> Option<u32> {
        self.build
    }
    fn read(&self, a: u32, n: usize) -> ctw_memory::Result<Vec<u8>> {
        self.mem.read(a, n)
    }
    fn write(&mut self, a: u32, b: &[u8]) -> ctw_memory::Result<()> {
        self.writes.push((a, b.len()));
        let n = self.writes.len();
        if self.fail_restore && self.fail.is_some_and(|i| n > i) {
            return Ok(());
        }
        self.mem.write(a, b)?;
        if self.fail == Some(n) {
            return Err(MemError::Unmapped {
                addr: a,
                len: b.len(),
            });
        }
        Ok(())
    }
}
fn flag(i: u32) -> u32 {
    FIRST + it::SLOT_SIZE * i + 0x190
}
fn fixture() -> (Table, Source, Vec<Item>, Journal) {
    let mut t = Table::default();
    let layout = Game::new(&mut t, 0).reads;
    t.mem.map(layout.game, ROOT.to_le_bytes().to_vec());
    t.mem.map(ROOT + 0x30, WORLD.to_le_bytes().to_vec());
    t.mem.map(layout.world, WORLD.to_le_bytes().to_vec());
    t.mem
        .map(WORLD + it::ARR_START, FIRST.to_le_bytes().to_vec());
    t.mem.map(
        WORLD + it::ARR_END,
        (FIRST + it::SLOT_SIZE * N).to_le_bytes().to_vec(),
    );
    t.mem.map(FIRST, vec![0; (it::SLOT_SIZE * N) as usize]);
    for i in 0..N {
        let at = FIRST + it::SLOT_SIZE * i;
        t.mem.write(at + it::RESOURCE_ID, &i.to_le_bytes()).unwrap();
        t.mem
            .write(at + it::NAME_EN, format!("item_{i}").as_bytes())
            .unwrap();
        t.mem
            .write(flag(i), &[u8::from(i == 3), 0xfe, 0x23, 0x44])
            .unwrap();
        t.mem
            .write(flag(i) + 4, &u32::from(i != 4).to_le_bytes())
            .unwrap();
        t.mem.write(flag(i) + 8, &120u32.to_le_bytes()).unwrap();
        t.mem.write(at + it::COUNT_DEC, &i.to_le_bytes()).unwrap();
    }
    let items = Game::new(&mut t, 0)
        .read_items(Some("CraftTheWorld.exe"))
        .unwrap();
    assert_eq!(items.len(), N as usize);
    let catalog = crate::hidden_catalog::catalog_token(33, &items).unwrap();
    (
        t,
        Source::new(33, "b".repeat(64), catalog),
        items,
        Journal::default(),
    )
}
#[test]
fn multiple_shows_merge_and_restore_only_owned_bytes() {
    let (mut t, source, items, mut j) = fixture();
    let before = t.mem.snapshot();
    let mut expected = t.mem.clone();
    let mut g = Game::new(&mut t, 0);
    apply(&mut g, &source, &items, &[1], Mode::Show, &mut j).unwrap();
    let r = apply(&mut g, &source, &items, &[2, 0], Mode::ShowAll, &mut j).unwrap();
    assert_eq!(r["shown"], json!([0, 1, 2]));
    for i in 0..3 {
        expected.write(flag(i), &[1]).unwrap()
    }
    assert_eq!(g.mem.mem.snapshot(), expected.snapshot());
    assert!(apply(&mut g, &source, &items, &[3], Mode::Restore, &mut j).is_err());
    apply(&mut g, &source, &items, &[1], Mode::Restore, &mut j).unwrap();
    assert_eq!(j.indices(&source), [0, 2]);
    apply(&mut g, &source, &items, &[0, 2], Mode::Restore, &mut j).unwrap();
    assert_eq!(g.mem.mem.snapshot(), before);
    assert!(j.indices(&source).is_empty());
    assert!(g.mem.writes.iter().all(|(_, size)| *size == 1));
}
#[test]
fn duplicates_unlisted_missing_invalid_or_partial_all_rejected_before_writing() {
    let (mut t, src, items, mut j) = fixture();
    let mut g = Game::new(&mut t, 0);
    for (req, mode) in [
        (&[1, 1][..], Mode::Show),
        (&[1, 9], Mode::Show),
        (&[0, 3], Mode::Show),
        (&[4], Mode::Show),
        (&[0, 1], Mode::ShowAll),
    ] {
        assert!(apply(&mut g, &src, &items, req, mode, &mut j).is_err());
    }
    g.mem.mem.write(flag(2), &[2]).unwrap();
    assert!(apply(&mut g, &src, &items, &[0, 2], Mode::Show, &mut j).is_err());
    assert!(t.writes.is_empty());
}
#[test]
fn restore_is_bound_to_world_and_failed_restore_is_retryable() {
    let (mut t, src, items, mut j) = fixture();
    let before = t.mem.snapshot();
    apply(
        &mut Game::new(&mut t, 0),
        &src,
        &items,
        &[0, 1],
        Mode::Show,
        &mut j,
    )
    .unwrap();
    let other = Source::new(
        33,
        "d".repeat(64),
        crate::hidden_catalog::catalog_token(33, &items).unwrap(),
    );
    let shown = t.mem.snapshot();
    assert!(apply(
        &mut Game::new(&mut t, 0),
        &other,
        &items,
        &[0, 1],
        Mode::Restore,
        &mut j
    )
    .is_err());
    assert_eq!(t.writes.len(), 2);
    t.fail = Some(4);
    assert!(apply(
        &mut Game::new(&mut t, 0),
        &src,
        &items,
        &[0, 1],
        Mode::Restore,
        &mut j
    )
    .is_err());
    assert_eq!(shown, t.mem.snapshot());
    assert_eq!(j.indices(&src), [0, 1]);
    apply(
        &mut Game::new(&mut t, 0),
        &src,
        &items,
        &[0, 1],
        Mode::Restore,
        &mut j,
    )
    .unwrap();
    assert_eq!(before, t.mem.snapshot());
}
#[test]
fn failed_show_keeps_unconfirmed_rows_for_recovery() {
    for lose in [false, true] {
        let (mut t, src, items, mut j) = fixture();
        let before = t.mem.snapshot();
        t.fail = Some(2);
        t.fail_restore = lose;
        let err = apply(
            &mut Game::new(&mut t, 0),
            &src,
            &items,
            &[0, 1],
            Mode::Show,
            &mut j,
        )
        .unwrap_err();
        assert_eq!(err.contains("恢复未确认"), lose);
        assert_eq!(j.indices(&src).is_empty(), !lose);
        if lose {
            t.fail = None;
            apply(
                &mut Game::new(&mut t, 0),
                &src,
                &items,
                &[0, 1],
                Mode::Restore,
                &mut j,
            )
            .unwrap();
        }
        assert_eq!(before, t.mem.snapshot());
    }
}
#[test]
fn readonly_builds_never_write() {
    for build in [27408575, 27313933, 1] {
        let (mut t, src, items, mut j) = fixture();
        t.build = Some(build);
        assert!(apply(
            &mut Game::new(&mut t, 0),
            &src,
            &items,
            &[0],
            Mode::Show,
            &mut j
        )
        .is_err());
        assert!(t.writes.is_empty());
    }
}

#[test]
fn mod_hole_preserves_hidden_stock_and_physical_selection() {
    let (mut t, _, _, mut journal) = fixture();
    t.mem
        .write(FIRST + it::RESOURCE_ID, &u32::MAX.to_le_bytes())
        .unwrap();
    let before = t.mem.snapshot();
    let mut game = Game::new(&mut t, 0);
    let table = resolve_resource_table(&mut game).unwrap();
    let view = crate::hidden_catalog::snapshot(
        &mut game,
        Some("CraftTheWorld.exe"),
        33,
        table,
        &Default::default(),
        true,
    )
    .unwrap();
    assert_eq!(view["total"], N);
    assert_eq!(view["skipped"], 1);
    assert!(view["inventory_warning"].as_str().unwrap().contains("#0"));
    assert_eq!(view["hidden_count"], 2);
    assert_eq!(view["rows"][0]["index"], 1);
    assert_eq!(view["rows"][1]["stock"], 2);
    let rows = game.read_items(Some("CraftTheWorld.exe")).unwrap();
    let src = Source::new(
        33,
        "a".repeat(64),
        view["catalog_token"].as_str().unwrap().to_owned(),
    );
    assert!(apply(&mut game, &src, &rows, &[0], Mode::Show, &mut journal).is_err());
    assert!(apply(&mut game, &src, &rows, &[1, 2], Mode::ShowAll, &mut journal).is_err());
    assert!(game.mem.writes.is_empty());
    apply(&mut game, &src, &rows, &[2], Mode::Show, &mut journal).unwrap();
    assert_eq!(game.mem.writes, [(flag(2), 1)]);
    apply(&mut game, &src, &rows, &[2], Mode::Restore, &mut journal).unwrap();
    assert!(game.mem.mem.snapshot() == before);
}
