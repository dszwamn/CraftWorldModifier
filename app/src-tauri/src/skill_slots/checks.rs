use super::*;
#[test]
#[ignore = "Read the definition list, matching resident catalog and limits only. No save or arrival."]
fn inspect_current_catalog() {
    let mut p = LiveProcess::attach(crate::GAME_EXE).unwrap();
    native::available(&p).unwrap();
    let base = p.base;
    let mut game = Game::new(&mut p, base);
    let table = native::catalog_from_game(&game).unwrap();
    assert_eq!(table, crate::psk_resolve_nodes(&mut game).unwrap());
    let roster = game.read_dwarf_roster(None).unwrap();
    assert_eq!(roster.skipped(), 0);
    let mut counts = [0usize; 4];
    for worker in roster.rows {
        let old = game.personal_slots(worker.address).unwrap();
        revision(game.mem, worker.address, &old).unwrap();
        counts[old.capacity()] += 1;
    }
    eprintln!("Live game catalog matches all {} resident definitions. Capacity histogram (0..3): {counts:?}",table.len());
}
