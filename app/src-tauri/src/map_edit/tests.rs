use super::*;
use ctw_memory::{MemError, MockMemory, STEAM_27594712};

const BASE: u32 = 0x14000;
const MAP: MapDimensions = (BASE, 0x21000, 16, 10, 960., 600.);
fn owner(n: u32) -> Owner {
    Owner::new(n, "x".into(), format!("{n:064x}")).unwrap()
}
fn editor_with(ids: &[u16]) -> Editor {
    let mut e = Editor::default();
    e.observe(owner(1), ids.iter().copied());
    e.enabled = true;
    e
}
fn fixture() -> MockMemory {
    let mut data = vec![0u8; 160 * BYTES];
    for (i, row) in data.chunks_exact_mut(BYTES).enumerate() {
        for (n, v) in row.iter_mut().enumerate() {
            *v = (n + i * 7) as u8;
        }
        row[..2].copy_from_slice(&(i as u16).to_le_bytes());
    }
    let mut m = MockMemory::new();
    m.map(BASE, data);
    m
}
fn req(i: u32, from: u16, to: u16) -> Cell {
    Cell {
        row: i / 16,
        col: i % 16,
        expected_front: from,
        front: to,
        ..Default::default()
    }
}
#[test]
fn replace_clear_restore_original_including_block_zero() {
    let mut mem = fixture();
    let original = mem.snapshot();
    let mut edit = editor_with(&[0, 5, 99]);
    for (from, to) in [(0, 5), (5, 99), (99, EMPTY)] {
        let result = edit.run(&mut mem, MAP, &[req(0, from, to)], false).unwrap();
        assert_eq!(result["verified"], true);
        assert_eq!(result["original"], 0);
        assert_eq!(first(&read_cell(&mem, BASE).unwrap()), to);
        assert_eq!(
            mem.read(BASE + 2, 160 * BYTES - 2).unwrap(),
            original[0].1[2..]
        );
    }
    let next = mem.snapshot();
    assert!(edit.run(&mut mem, MAP, &[req(0, EMPTY, 5)], true).is_err());
    assert_eq!(next, mem.snapshot());
    edit.run(&mut mem, MAP, &[req(0, EMPTY, 0)], true).unwrap();
    assert!(edit.history.is_empty());
    assert_eq!(original, mem.snapshot());
}
#[test]
fn restore_empty_after_reselect_does_not_overwrite_new_water_or_other_edits() {
    let mut mem = fixture();
    let mut e = editor_with(&[0, 12, 5]);
    mem.write(BASE, &EMPTY.to_le_bytes()).unwrap();
    let mut other = read_cell(&mem, BASE).unwrap();
    other[12] = 0x86;
    e.run(&mut mem, MAP, &[req(0, EMPTY, 0)], false).unwrap();
    e.run(&mut mem, MAP, &[req(12, 12, 5)], false).unwrap();
    e.observe(owner(1), [5].into_iter());
    assert_eq!(e.history.len(), 2);
    mem.write(BASE + 12, &[0x86]).unwrap();
    e.run(&mut mem, MAP, &[req(0, 0, EMPTY)], true).unwrap();
    assert_eq!(read_cell(&mem, BASE), Some(other));
    assert_eq!(e.history.len(), 1);
    assert_eq!(first(&read_cell(&mem, BASE + 12 * 32).unwrap()), 5);
}
#[test]
fn same_dimensions_different_world_invalidates_permission_and_originals() {
    let mut mem = fixture();
    let mut e = editor_with(&[0, 7]);
    e.run(&mut mem, MAP, &[req(0, 0, 7)], false).unwrap();
    let previous = owner(1);
    let mut next = previous.clone();
    next.world_session = "e".repeat(64);
    assert!(e.require(&previous, &previous).is_ok());
    assert!(e.require(&next, &previous).is_err());
    assert!(e.require(&previous, &next).is_err());
    e.observe(next.clone(), [9].into_iter());
    assert!(!e.enabled);
    assert!(e.history.is_empty());
    assert!(!e.palette.contains(&7));
    assert!(e.require(&next, &next).is_err());
    assert!(Owner::new(1, "x".into(), String::new()).is_err());
}
#[test]
fn stale_selection_changed_front_invalid_material_duplicate_and_bounds_are_atomic() {
    let mut mem = fixture();
    let before = mem.snapshot();
    let mut edit = editor_with(&[0, 1, 7]);
    for bad in [
        req(1, 5, 7),
        req(160, 0, 7),
        req(1, 1, 1234),
        req(0, 0, 1),
        Cell {
            bg: Some(1),
            ..req(1, 1, 7)
        },
        Cell {
            inner: Some(0),
            ..req(1, 1, 7)
        },
    ] {
        assert!(edit
            .run(&mut mem, MAP, &[req(0, 0, 7), bad], false)
            .is_err());
        assert!(edit.history.is_empty());
        assert_eq!(mem.snapshot(), before);
    }
    assert!(serde_json::from_value::<Cell>(json!({"row":0,"col":0,"front":5})).is_err());
    assert!(serde_json::from_value::<Cell>(
        json!({"row":0,"col":0,"expected_front":7,"front":65536})
    )
    .is_err());
    assert!(
        serde_json::from_value::<Cell>(json!({"row":0,"col":-1,"expected_front":7,"front":5}))
            .is_err()
    );
}
#[test]
fn stale_restoration_cannot_replace_player_changes() {
    let mut mem = fixture();
    let mut e = editor_with(&[0, 1, 4]);
    e.run(&mut mem, MAP, &[req(0, 0, 1)], false).unwrap();
    mem.write(BASE, &4u16.to_le_bytes()).unwrap();
    assert!(e.run(&mut mem, MAP, &[req(0, 1, 0)], true).is_err());
    assert!(e.run(&mut mem, MAP, &[req(0, 4, 0)], true).is_err());
    let result = e.run(&mut mem, MAP, &[req(0, 4, 1)], false).unwrap();
    assert_eq!(result["original"], 4);
}
#[test]
fn limit_counts_actual_requested_tiles_before_any_write() {
    let mut m = fixture();
    let mut e = editor_with(&[140]);
    let cells = (0..129).map(|i| req(i, i as u16, 140)).collect::<Vec<_>>();
    let baseline = m.snapshot();
    assert!(e.run(&mut m, MAP, &cells, false).is_err());
    assert_eq!(baseline, m.snapshot());
    let result = e.run(&mut m, MAP, &cells[..128], false).unwrap();
    assert_eq!(result["changed"], 128);
    assert_eq!(e.history.len(), 128);
}
struct Interrupt {
    m: MockMemory,
    writes: Vec<(u32, usize)>,
    stop: usize,
    corrupt: bool,
    deny_restore: bool,
}
impl MemorySource for Interrupt {
    fn read(&self, a: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
        self.m.read(a, len)
    }
    fn write(&mut self, a: u32, d: &[u8]) -> ctw_memory::Result<()> {
        self.writes.push((a, d.len()));
        if self.deny_restore && self.writes.len() > self.stop {
            return Err(MemError::Io("恢复失败".into()));
        }
        if self.stop == self.writes.len() {
            if self.corrupt {
                return self.m.write(a, &[0x43, 0x45]);
            }
            self.m.write(a, &d[..1])?;
            return Err(MemError::Io("写入中断".into()));
        }
        self.m.write(a, d)
    }
}
#[test]
fn partial_writes_and_bad_readback_restore_every_touched_tile() {
    for fail in 1..=3 {
        for corrupt in [false, true] {
            let mut m = Interrupt {
                m: fixture(),
                writes: Vec::new(),
                stop: fail,
                corrupt,
                deny_restore: false,
            };
            let before = m.m.snapshot();
            let mut e = editor_with(&[5]);
            let err = e
                .run(
                    &mut m,
                    MAP,
                    &[req(0, 0, 5), req(17, 17, 5), req(159, 159, 5)],
                    false,
                )
                .unwrap_err();
            assert!(err.contains("未保留"), "{err}");
            assert_eq!(before, m.m.snapshot());
            assert!(m.writes.iter().all(|(_, length)| *length == 2));
            assert!(e.history.is_empty());
        }
    }
}
#[test]
fn unconfirmed_recovery_names_the_affected_coordinates() {
    let mut m = Interrupt {
        m: fixture(),
        writes: Vec::new(),
        stop: 2,
        corrupt: false,
        deny_restore: true,
    };
    let err = editor_with(&[5])
        .run(&mut m, MAP, &[req(0, 0, 5), req(17, 17, 5)], false)
        .unwrap_err();
    assert!(
        err.contains("未确认恢复") && err.contains("(0, 0)") && err.contains("(1, 1)"),
        "{err}"
    );
}

#[test]
fn inner_and_front_keep_independent_originals_across_rescan_and_restore() {
    let mut m = fixture();
    let mut e = editor_with(&[0, 5]);
    let p = Point { row: 0, col: 0 };
    m.write(BASE + 2, &0u16.to_le_bytes()).unwrap();
    e.inner_palette.insert(9);
    e.run(&mut m, MAP, &[req(0, 0, 5)], false).unwrap();
    for (from, to) in [(0, 9), (9, 5), (5, EMPTY)] {
        let mut reply = e.run_inner(&mut m, MAP, p, to, from, false).unwrap();
        owner(1).stamp(&mut reply);
        assert_eq!(
            reply,
            json!({
                "ok":true,"verified":true,"row":0,"col":0,"before":from,"inner":to,
                "original":0,"changed":1,"pid":1,"signature":"x","world_session":owner(1).world_session
            })
        );
        e.observe(owner(1), [5].into_iter());
        assert_eq!(
            e.inner_edits(),
            [json!({"row":0,"col":0,"inner":to,"original":0})]
        );
        assert_eq!(e.edits(), [json!({"row":0,"col":0,"front":5,"original":0})]);
    }
    m.write(BASE + 8, &[0xfd, 3, 4, 5, 0xe5]).unwrap();
    let mut expected = m.snapshot();
    expected[0].1[2..4].copy_from_slice(&0u16.to_le_bytes());
    let reply = e.run_inner(&mut m, MAP, p, 0, EMPTY, true).unwrap();
    assert_eq!(reply["original"], 0);
    assert!(e.inner_edits().is_empty());
    assert_eq!(m.snapshot(), expected);
    e.run(&mut m, MAP, &[req(0, 5, 0)], true).unwrap();
    assert!(e.edits().is_empty());
}

#[test]
fn inner_rejects_stale_forged_unknown_and_out_of_bounds_requests() {
    let mut m = fixture();
    let mut e = editor_with(&[0, 5]);
    let p = Point { row: 0, col: 0 };
    e.inner_palette.extend([8, 9, 65534]);
    e.palette.insert(INNER_ID_LIMIT);
    m.write(BASE + 2, &8u16.to_le_bytes()).unwrap();
    e.run(&mut m, MAP, &[req(0, 0, 5)], false).unwrap();
    let before = m.snapshot();
    for (point, target, expected, restore) in [
        (p, 0, 8, true), // A foreground original cannot authorize an inner restore.
        (p, 9, 7, false),
        (p, 1234, 8, false),
        (p, INNER_ID_LIMIT, 8, false),
        (p, 65534, 8, false),
        (Point { row: 10, col: 0 }, 9, 8, false),
        (Point { row: 0, col: 16 }, 9, 8, false),
    ] {
        assert!(e
            .run_inner(&mut m, MAP, point, target, expected, restore)
            .is_err());
        assert_eq!(m.snapshot(), before);
        assert!(e.inner_history.is_empty());
    }
    e.run_inner(&mut m, MAP, p, 9, 8, false).unwrap();
    assert!(e.run_inner(&mut m, MAP, p, 5, 9, true).is_err());
    m.write(BASE + 2, &5u16.to_le_bytes()).unwrap();
    let external = m.snapshot();
    for expected in [9, 5] {
        assert!(e.run_inner(&mut m, MAP, p, 8, expected, true).is_err());
        assert_eq!(m.snapshot(), external);
    }
    let noop = e.run_inner(&mut m, MAP, p, 5, 5, false).unwrap();
    assert_eq!(noop["original"], 5);
    assert_eq!(noop["changed"], 0);
    let reply = e.run_inner(&mut m, MAP, p, 9, 5, false).unwrap();
    assert_eq!(reply["original"], 5);
    let mut next = owner(1);
    next.world_session = "b".repeat(64);
    e.observe(next, [5].into_iter());
    assert!(!e.enabled && e.inner_history.is_empty() && e.inner_palette.is_empty());
    assert!(e.run_inner(&mut m, MAP, p, 5, 9, true).is_err());
}

#[test]
fn user_changes_capture_only_written_layers_even_when_restoring_originals() {
    let mut m = fixture();
    let mut e = editor_with(&[0, 5, 18, 19, 20]);
    let p = Point { row: 1, col: 3 };
    e.inner_palette.extend([8, 9]);
    m.write(p.address(MAP).unwrap() + 2, &8u16.to_le_bytes())
        .unwrap();
    let cells = [
        req(18, 18, 5),
        Cell {
            inner: Some(9),
            expected_inner: Some(8),
            ..req(19, 19, 5)
        },
        req(20, 20, 20),
        Cell {
            preserve_water: Some(false),
            expected_water: Some(12),
            water: Some(1),
            ..req(0, 0, 0)
        },
    ];
    let (reply, changes) = e
        .capture_changes(|e| e.run(&mut m, MAP, &cells, false))
        .unwrap();
    assert_eq!(reply["changed"], 3);
    assert_eq!(changes, [(2, 1, 1), (3, 1, 3)]);
    let (_, changes) = e
        .capture_changes(|e| e.run(&mut m, MAP, &[req(19, 5, 19)], true))
        .unwrap();
    assert_eq!(changes, [(3, 1, 1)]);
    assert!(!e.history.contains_key(&p));
    for (from, to, restore) in [(9, 8, true), (8, 9, false), (9, 8, false)] {
        let (_, changes) = e
            .capture_changes(|e| e.run_inner(&mut m, MAP, p, to, from, restore))
            .unwrap();
        assert_eq!(changes, [(3, 1, 2)]);
    }
    assert!(e.inner_history.is_empty());
}

#[test]
fn failed_and_internal_edits_do_not_leak_into_the_next_capture() {
    let mut m = fixture();
    let mut e = editor_with(&[0, 5]);
    assert!(e
        .capture_changes(|e| e.run(&mut m, MAP, &[req(0, 1, 5)], false))
        .is_err());
    assert!(e.user_changes.is_none());
    e.run(&mut m, MAP, &[req(0, 0, 5)], false).unwrap();
    assert!(e.user_changes.is_none());
    let (_, changes) = e
        .capture_changes(|e| e.run(&mut m, MAP, &[req(0, 5, 5)], false))
        .unwrap();
    assert!(changes.is_empty());
    assert!(e.user_changes.is_none());
}

#[test]
fn batch_inner_changes_share_the_same_target_guard_and_original() {
    let mut m = fixture();
    let mut e = editor_with(&[0, 1]);
    e.inner_palette.extend([8, 9, 65534]);
    m.write(BASE + 2, &8u16.to_le_bytes()).unwrap();
    let cell = |to| Cell {
        inner: Some(to),
        expected_inner: Some(8),
        ..req(0, 0, 1)
    };
    let before = m.snapshot();
    assert!(e.run(&mut m, MAP, &[cell(65534)], false).is_err());
    assert_eq!(m.snapshot(), before);
    e.run(&mut m, MAP, &[cell(9)], false).unwrap();
    let p = Point { row: 0, col: 0 };
    let reply = e.run_inner(&mut m, MAP, p, EMPTY, 9, false).unwrap();
    assert_eq!(reply["original"], 8);
    e.run(&mut m, MAP, &[req(0, 1, 0)], true).unwrap();
    assert_eq!(e.inner_history.len(), 1);
    e.run_inner(&mut m, MAP, p, 8, EMPTY, true).unwrap();
    assert_eq!(m.snapshot(), before);
    assert!(e.history.is_empty() && e.inner_history.is_empty());
}

#[test]
fn inner_and_area_undo_share_history_only_after_verified_changes() {
    let mut m = fixture();
    let mut e = editor_with(&[0, 1]);
    let p = Point { row: 0, col: 0 };
    e.inner_palette.extend([8, 9]);
    m.write(BASE + 2, &EMPTY.to_le_bytes()).unwrap();
    e.run_inner(&mut m, MAP, p, 8, EMPTY, false).unwrap();
    let before_area = m.snapshot();
    let plan = || {
        serde_json::from_value::<area::Plan>(json!({
            "mode":"fill","bounds":{"left":0,"top":0,"right":0,"bottom":0},
            "front":{"target":1},"inner":{"target":9},
            "expected":{"front":[0],"inner":[8]},"changes":1
        }))
        .unwrap()
    };
    for undo in [true, false] {
        let result = area::apply(&mut e, &mut m, MAP, plan(), |_| Ok(())).unwrap();
        let id = result["undo_id"].as_u64().unwrap();
        assert_eq!(
            e.inner_edits(),
            [json!({"row":0,"col":0,"original":EMPTY,"inner":9})]
        );
        assert!(e.run_inner(&mut m, MAP, p, 8, 9, true).is_err());
        let noop = e.run_inner(&mut m, MAP, p, 9, 9, false).unwrap();
        assert_eq!(noop["changed"], 0);
        assert_eq!(noop["original"], EMPTY);
        if undo {
            area::undo(&mut e, &mut m, MAP, id, |_| Ok(())).unwrap();
            assert_eq!(m.snapshot(), before_area);
            assert!(e.history.is_empty());
            assert_eq!(
                e.inner_edits(),
                [json!({"row":0,"col":0,"original":EMPTY,"inner":8})]
            );
        } else {
            e.run_inner(&mut m, MAP, p, EMPTY, 9, true).unwrap();
            assert!(e.undo_area.is_none() && e.inner_history.is_empty());
            assert_eq!(e.history.len(), 1);
            assert!(area::undo(&mut e, &mut m, MAP, id, |_| Ok(())).is_err());
            assert_eq!(m.read(BASE, 4).unwrap(), [1, 0, 255, 255]);
        }
    }
}

#[test]
fn inner_rechecks_the_entire_tile_before_writing() {
    struct Drift {
        mem: MockMemory,
        reads: std::cell::Cell<usize>,
    }
    impl MemorySource for Drift {
        fn read(&self, addr: u32, n: usize) -> ctw_memory::Result<Vec<u8>> {
            let mut bytes = self.mem.read(addr, n)?;
            self.reads.set(self.reads.get() + 1);
            if self.reads.get() == 2 {
                bytes[12] ^= 1;
            }
            Ok(bytes)
        }
        fn write(&mut self, _: u32, _: &[u8]) -> ctw_memory::Result<()> {
            panic!("stale tile must not be written");
        }
    }
    let mut m = Drift {
        mem: fixture(),
        reads: std::cell::Cell::new(0),
    };
    let from = inner(&read_cell(&m.mem, BASE).unwrap());
    let mut e = editor_with(&[0]);
    let err = e
        .run_inner(&mut m, MAP, Point { row: 0, col: 0 }, 0, from, false)
        .unwrap_err();
    assert!(err.contains("内容已变化"));
    assert_eq!(m.reads.get(), 2);
    assert!(e.inner_history.is_empty());
}

#[test]
fn inner_partial_write_and_bad_readback_roll_back_only_two_bytes() {
    let p = Point { row: 9, col: 15 };
    let addr = p.address(MAP).unwrap();
    for corrupt in [false, true] {
        let mut m = Interrupt {
            m: fixture(),
            writes: vec![],
            stop: 1,
            corrupt,
            deny_restore: false,
        };
        let mut e = editor_with(&[5]);
        let before = m.m.snapshot();
        let from = inner(&read_cell(&m, addr).unwrap());
        let err = e.run_inner(&mut m, MAP, p, 5, from, false).unwrap_err();
        assert!(err.contains(if corrupt {
            "读回不一致"
        } else {
            "写入中断"
        }));
        assert_eq!(m.writes, [(addr + 2, 2), (addr + 2, 2)]);
        assert_eq!(m.m.snapshot(), before);
        assert!(e.inner_history.is_empty());
    }
}

#[test]
fn private_fixture_inner_roundtrip_preserves_every_other_byte() {
    let source = fixture();
    let original = source.read(BASE, 160 * BYTES).unwrap();
    // The fixture randomizes non-front bytes. Reuse its valid IDs in reverse
    // order so every tile has distinct, legal front and inner values.
    let mut raw = original.clone();
    for (cell, sample) in raw
        .chunks_exact_mut(BYTES)
        .zip(original.chunks_exact(BYTES).rev())
    {
        cell[2..4].copy_from_slice(&sample[..2]);
    }
    let mut copy = MockMemory::new();
    copy.map(BASE, raw.clone());
    let mut e = editor_with(&[0]);
    for (index, cell) in raw.chunks_exact(BYTES).enumerate() {
        let p = Point {
            row: index as u32 / 16,
            col: index as u32 % 16,
        };
        let from = u16::from_le_bytes([cell[2], cell[3]]);
        e.inner_palette.insert(from);
        let to = if from == 0 { EMPTY } else { 0 };
        e.run_inner(&mut copy, MAP, p, to, from, false).unwrap();
        let mut expected = raw.clone();
        expected[index * BYTES + 2..index * BYTES + 4].copy_from_slice(&to.to_le_bytes());
        assert_eq!(copy.read(BASE, raw.len()).unwrap(), expected);
        e.run_inner(&mut copy, MAP, p, from, to, true).unwrap();
        assert!(e.history.is_empty() && e.inner_history.is_empty());
    }
    assert_eq!(copy.read(BASE, raw.len()).unwrap(), raw);
    assert_eq!(source.read(BASE, original.len()).unwrap(), original);
}

// Copy one whole map using an immutable read handle, and run the same editor
// as the command against a private image. Never submit live map changes here.
#[test]
#[ignore = "Requires a loaded game. Only changes the private snapshot."]
fn current_world_private_front_roundtrip() {
    let mut p = connect().unwrap();
    assert_eq!(p.read_only_build(), Some(STEAM_27594712));
    let (identity, dims) = Owner::current(&mut p).unwrap();
    let size = (dims.2 * dims.3) as usize * BYTES;
    let bytes = p.read_bytes(dims.0, size).unwrap();
    let ids = bytes
        .chunks_exact(BYTES)
        .map(|r| u16::from_le_bytes([r[0], r[1]]))
        .collect::<Vec<_>>();
    let mut e = Editor::default();
    e.observe(identity, ids.iter().copied());
    let mut m = MockMemory::new();
    m.map(dims.0, bytes.clone());
    let mut count = 0;
    for (i, from) in ids.iter().copied().enumerate() {
        let to = e.palette.iter().copied().find(|n| *n != from).unwrap();
        let cell = |v, t| Cell {
            row: i as u32 / dims.2 as u32,
            col: i as u32 % dims.2 as u32,
            front: t,
            expected_front: v,
            ..Default::default()
        };
        e.run(&mut m, dims, &[cell(from, to)], false).unwrap();
        if from != EMPTY {
            e.run(&mut m, dims, &[cell(to, EMPTY)], false).unwrap();
            e.run(&mut m, dims, &[cell(EMPTY, from)], true).unwrap();
        } else {
            e.run(&mut m, dims, &[cell(to, EMPTY)], true).unwrap();
        }
        assert!(e.history.is_empty());
        count += 1;
    }
    assert_eq!(m.read(dims.0, size).unwrap(), bytes);
    println!(
        "{}x{} / {count} tiles / {} front types / {} bytes restored",
        dims.2,
        dims.3,
        e.palette.len(),
        size
    );
}

#[test]
#[ignore = "Loaded map required. Uses a private copy for every inner-layer operation."]
fn current_world_private_inner_roundtrip() {
    let mut p = connect().unwrap();
    assert_eq!(p.read_only_build(), Some(STEAM_27594712));
    let (owner, dim) = Owner::current(&mut p).unwrap();
    let size = (dim.2 * dim.3) as usize * BYTES;
    let bytes = p.read_bytes(dim.0, size).unwrap();
    assert_eq!(Owner::current(&mut p).unwrap().0, owner);
    drop(p);
    let mut edit = Editor::default();
    edit.observe(
        owner,
        bytes
            .chunks_exact(BYTES)
            .map(|b| u16::from_le_bytes([b[0], b[1]])),
    );
    let ids = bytes
        .chunks_exact(BYTES)
        .map(|b| u16::from_le_bytes([b[2], b[3]]))
        .collect::<Vec<_>>();
    edit.inner_palette
        .extend(ids.iter().copied().filter(|i| *i < INNER_ID_LIMIT));
    let mut memory = MockMemory::new();
    memory.map(dim.0, bytes.clone());
    for (i, &original) in ids.iter().enumerate() {
        let target = edit
            .inner_palette
            .iter()
            .copied()
            .find(|&n| n != original)
            .unwrap();
        let q = Point {
            row: i as u32 / dim.2 as u32,
            col: i as u32 % dim.2 as u32,
        };
        let applied = edit
            .run_inner(&mut memory, dim, q, target, original, false)
            .unwrap();
        assert_eq!(applied["inner"], target);
        let addr = q.address(dim).unwrap();
        let mut expected = bytes[i * BYTES..(i + 1) * BYTES].to_vec();
        expected[2..4].copy_from_slice(&target.to_le_bytes());
        assert_eq!(memory.read(addr, BYTES).unwrap(), expected);
        edit.run_inner(&mut memory, dim, q, EMPTY, target, original == EMPTY)
            .unwrap();
        if original != EMPTY {
            edit.run_inner(&mut memory, dim, q, original, EMPTY, true)
                .unwrap();
        }
        assert!(edit.history.is_empty() && edit.inner_history.is_empty());
    }
    assert_eq!(memory.read(dim.0, size).unwrap(), bytes);
    println!(
        "{}x{} / {} cells / {} inner types / {} bytes restored",
        dim.2,
        dim.3,
        ids.len(),
        edit.inner_palette.len(),
        size
    );
}
