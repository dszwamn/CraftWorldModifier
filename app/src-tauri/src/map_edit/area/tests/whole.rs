use super::*;
use std::cell::Cell as Counter;

struct CheckedCopy {
    map: MockMemory,
    reads: Counter<usize>,
    writes: usize,
    short: Option<usize>,
}
impl MemorySource for CheckedCopy {
    fn read(&self, address: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
        let n = self.reads.get() + 1;
        self.reads.set(n);
        let mut buf = self.map.read(address, len)?;
        if self.short == Some(n) {
            buf.pop();
        }
        Ok(buf)
    }
    fn write(&mut self, address: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
        assert!(
            matches!(bytes.len(), 1 | 2),
            "only changed fields may be written"
        );
        self.writes += 1;
        self.map.write(address, bytes)
    }
}
#[test]
fn old_commands_reject_partial_scope_and_conflicting_layers() {
    let mut p = plan(LIMIT);
    check_world_request(&p, DIMS, Whole::Fill).unwrap();
    assert!(check_world_request(&p, DIMS, Whole::Clear).is_err());
    assert!(check_world_request(&p, DIMS, Whole::Explore).is_err());
    p.bounds.left = 1;
    assert!(check_world_request(&p, DIMS, Whole::Fill).is_err());
    let mut env = environment();
    env.explored = Some(true);
    assert!(check_world_request(&env, DIMS, Whole::Explore).is_err());
    env.water = None;
    check_world_request(&env, DIMS, Whole::Explore).unwrap();
    env.explored = Some(false);
    assert!(check_world_request(&env, DIMS, Whole::Explore).is_err());
}
#[test]
fn full_table_reads_are_bounded_and_short_reads_cannot_report_success() {
    // 13 snapshot rows, then a before/after read per batch.
    for fault in [None, Some(13), Some(14), Some(15), Some(16), Some(17)] {
        let (mem, mut e) = env();
        let before = mem.snapshot();
        let mut m = CheckedCopy {
            map: mem,
            reads: Counter::new(0),
            writes: 0,
            short: fault,
        };
        let result = apply(&mut e, &mut m, DIMS, plan(LIMIT), |_| Ok(()));
        if let Some(n) = fault {
            assert!(result.is_err(), "cut read {n}");
            if n <= 14 {
                assert_eq!(m.writes, 0);
            }
            assert!(e.undo_area.is_none());
        } else {
            let receipt = result.unwrap();
            assert_eq!(m.reads.get(), DIMS.3 as usize + 6);
            assert_eq!(receipt["changed"], LIMIT);
            assert_eq!(m.writes, LIMIT);
            undo(
                &mut e,
                &mut m,
                DIMS,
                receipt["undo_id"].as_u64().unwrap(),
                |_| Ok(()),
            )
            .unwrap();
        }
        assert_eq!(before, m.map.snapshot());
    }
}

fn replay(dims: MapDimensions, raw: Vec<u8>) {
    let count = dims.2 as usize * dims.3 as usize;
    let original = raw.clone();
    let mut map = MockMemory::default();
    map.map(dims.0, raw);
    let mut copy = CheckedCopy {
        map,
        reads: Counter::new(0),
        writes: 0,
        short: None,
    };
    let mut editor = Editor::default();
    let front: Vec<u16> = original
        .chunks_exact(BYTES)
        .map(|v| u16::from_le_bytes([v[0], v[1]]))
        .collect();
    let back: Vec<u16> = original
        .chunks_exact(BYTES)
        .map(|v| u16::from_le_bytes([v[2], v[3]]))
        .collect();
    let explored: Vec<u8> = original
        .chunks_exact(BYTES)
        .map(|v| u8::from(v[8] & 2 == 0))
        .collect();
    editor
        .palette
        .extend(front.iter().copied().filter(|&id| id != EMPTY));
    editor
        .inner_palette
        .extend(back.iter().copied().filter(|&id| id < INNER_ID_LIMIT));
    let material = *editor
        .palette
        .iter()
        .find(|&&v| v < INNER_ID_LIMIT)
        .unwrap();
    let inner = *editor.inner_palette.iter().next().unwrap();
    let bounds = Bounds {
        left: 0,
        top: 0,
        right: dims.2 as u32 - 1,
        bottom: dims.3 as u32 - 1,
        runs: None,
    };
    for (mode, f, b, fog) in [
        (Mode::Fill, Some(material), None, None),
        (Mode::Fill, None, Some(inner), None),
        (Mode::Clear, Some(EMPTY), None, None),
        (Mode::Clear, None, Some(EMPTY), None),
        (Mode::Clear, Some(EMPTY), Some(EMPTY), None),
        (Mode::Replace, Some(EMPTY), None, None),
        (Mode::Environment, None, None, Some(true)),
        (Mode::Environment, None, None, Some(false)),
    ] {
        let mut wanted = original.clone();
        let target = if mode == Mode::Replace {
            *editor
                .palette
                .iter()
                .find(|&&id| id != material && id < INNER_ID_LIMIT)
                .unwrap()
        } else {
            f.unwrap_or(EMPTY)
        };
        let mut changes = 0;
        for (i, c) in wanted.chunks_exact_mut(BYTES).enumerate() {
            if f.is_some() && (mode != Mode::Replace || front[i] == material) {
                c[..2].copy_from_slice(&target.to_le_bytes());
            }
            if let Some(id) = b {
                c[2..4].copy_from_slice(&id.to_le_bytes());
            }
            if let Some(value) = fog {
                c[8] = (c[8] & !2) | if value { 0 } else { 2 };
            }
            if c != &original[i * BYTES..(i + 1) * BYTES] {
                changes += 1;
            }
        }
        let plan = Plan {
            mode,
            bounds: bounds.clone(),
            changes,
            water: None,
            explored: fog,
            front: f.map(|_| Layer {
                target,
                source: (mode == Mode::Replace).then_some(material),
            }),
            inner: b.map(|id| Layer {
                target: id,
                source: None,
            }),
            expected: Expected {
                front: f.map(|_| front.clone()),
                inner: b.map(|_| back.clone()),
                water: None,
                explored: fog.map(|_| explored.clone()),
            },
        };
        let baseline_reads = copy.reads.get();
        let receipt = apply(&mut editor, &mut copy, dims, plan, |_| Ok(())).unwrap();
        assert_eq!(receipt["changed"], changes);
        assert_eq!(receipt["cells"], count);
        assert_eq!(receipt["batches"], changes.div_ceil(MAP_SAFE_EDIT_LIMIT));
        assert!(copy.map.read(dims.0, wanted.len()).unwrap() == wanted);
        println!("detached {mode:?} foreground={} inner={} explored={fog:?} {changes}/{count} changed, {} batches, {} reads",f.is_some(),b.is_some(),receipt["batches"],copy.reads.get()-baseline_reads);
        if changes > 0 {
            let id = receipt["undo_id"].as_u64().unwrap();
            let reverted = undo(&mut editor, &mut copy, dims, id, |_| Ok(())).unwrap();
            assert_eq!(reverted["changed"], changes);
        }
        assert!(editor.undo_area.is_none());
        assert!(
            copy.map.read(dims.0, original.len()).unwrap() == original,
            "byte-for-byte restore of {mode:?}"
        );
    }
}
#[test]
fn full_world_fill_clear_replace_explore_and_undo() {
    let dims = (BASE, 0x1A0000, 230, 100, 13800., 6000.);
    let mut table = vec![0x33; 230 * 100 * BYTES];
    for (i, c) in table.chunks_exact_mut(BYTES).enumerate() {
        c[0..2].copy_from_slice(&[0u16, 1, 100, EMPTY][i % 4].to_le_bytes());
        c[2..4].copy_from_slice(&[3u16, 7, EMPTY][i % 3].to_le_bytes());
        c[8] = i as u8;
        c[12] = i.wrapping_mul(3) as u8;
    }
    replay(dims, table)
}
#[test]
#[ignore = "Read a loaded world, replay all whole-map operations only on owned MockMemory"]
fn replay_loaded_world_on_owned_copy() {
    let (dims, bytes) = {
        let mut p = connect().unwrap();
        let (owner, dims) = Owner::current(&mut p).unwrap();
        let n = (dims.2 * dims.3) as usize;
        let bytes = p.read_bytes(dims.0, n * BYTES).unwrap();
        assert_eq!(Owner::current(&mut p).unwrap().0, owner);
        (dims, bytes)
    };
    replay(dims, bytes)
}
