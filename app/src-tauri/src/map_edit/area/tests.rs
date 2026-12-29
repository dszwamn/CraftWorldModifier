use super::*;
mod whole;
use ctw_memory::{MemError, MockMemory};

const BASE: u32 = 0x20000;
const DIMS: MapDimensions = (BASE, 0x110000, 20, 13, 1200., 780.);
const LIMIT: usize = 260;
fn env() -> (MockMemory, Editor) {
    let mut m = MockMemory::new();
    let mut raw = vec![0x55u8; LIMIT * BYTES];
    for (i, v) in raw.chunks_exact_mut(BYTES).enumerate() {
        v[0..2].copy_from_slice(&0u16.to_le_bytes());
        v[2..4].copy_from_slice(&8u16.to_le_bytes());
        v[8] = 0xe5;
        v[12] = 0x6a;
        v[29] = i as u8;
    }
    m.map(BASE, raw);
    let mut e = Editor::default();
    e.palette.extend([0, 1, 2, 3]);
    e.inner_palette.extend([8, 9]);
    (m, e)
}
fn unchanged(_: &mut MockMemory) -> Result<()> {
    Ok(())
}
fn plan(n: usize) -> Plan {
    let mut before = vec![1; LIMIT];
    before[..n].fill(0);
    Plan {
        bounds: Bounds {
            left: 0,
            right: 19,
            top: 0,
            bottom: 12,
            runs: None,
        },
        mode: Mode::Fill,
        front: Some(Layer {
            target: 1,
            source: None,
        }),
        inner: None,
        water: None,
        explored: None,
        expected: Expected {
            front: Some(before),
            ..Expected::default()
        },
        changes: n,
    }
}
fn environment() -> Plan {
    Plan {
        mode: Mode::Environment,
        front: None,
        water: Some(31),
        explored: Some(false),
        expected: Expected {
            water: Some(vec![10; LIMIT]),
            explored: Some(vec![1; LIMIT]),
            ..Expected::default()
        },
        ..plan(LIMIT)
    }
}
#[test]
fn precise_bounds_and_independent_two_layer_replace() {
    let (mut m, mut edit) = env();
    let addr = BASE + (4 * 20 + 3) * 32;
    m.write(addr, &2u16.to_le_bytes()).unwrap();
    m.write(addr + 32 + 2, &9u16.to_le_bytes()).unwrap();
    let before = m.snapshot();
    let p: Plan = serde_json::from_value(json!({
        "mode":"replace","bounds":{"left":3,"top":4,"right":5,"bottom":4},
        "front":{"source":0,"target":3},"inner":{"source":8,"target":0},
        "expected":{"front":[2,0,0],"inner":[8,9,8]},"changes":3
    }))
    .unwrap();
    let (reply, changes) = edit
        .capture_changes(|e| apply(e, &mut m, DIMS, p, unchanged))
        .unwrap();
    assert_eq!(changes, [(3, 4, 2), (4, 4, 1), (5, 4, 3)]);
    assert_eq!(
        reply["layers"],
        json!({"front":2,"inner":2,"water":0,"explored":0})
    );
    assert_eq!(reply["changed"], 3);
    assert_eq!(m.read(addr, 4).unwrap(), [2, 0, 0, 0]);
    assert_eq!(m.read(addr + 32, 4).unwrap(), [3, 0, 9, 0]);
    assert_eq!(m.read(addr + 64, 4).unwrap(), [3, 0, 0, 0]);
    let mut expected = before.clone();
    for (a, v) in [
        (addr + 2, 0),
        (addr + 32, 3),
        (addr + 64, 3),
        (addr + 66, 0),
    ] {
        expected[0].1[(a - BASE) as usize] = v;
    }
    assert_eq!(m.snapshot(), expected);
    let id = reply["undo_id"].as_u64().unwrap();
    let (_, reverted) = edit
        .capture_changes(|e| undo(e, &mut m, DIMS, id, unchanged))
        .unwrap();
    assert_eq!(reverted, changes);
    assert_eq!(m.snapshot(), before);
    assert!(edit.history.is_empty());
    assert!(edit.inner_history.is_empty());
}
#[test]
fn clear_only_inner_and_restore_keeps_current_foreground_and_water() {
    let (mut m, mut e) = env();
    let p = Plan {
        front: None,
        inner: Some(Layer {
            source: None,
            target: EMPTY,
        }),
        mode: Mode::Clear,
        expected: Expected {
            inner: Some(vec![8; LIMIT]),
            ..Expected::default()
        },
        ..plan(LIMIT)
    };
    let reply = apply(&mut e, &mut m, DIMS, p, unchanged).unwrap();
    assert_eq!(m.read(BASE, 4).unwrap(), [0, 0, 255, 255]);
    assert!(e.history.is_empty());
    m.write(BASE, &1u16.to_le_bytes()).unwrap();
    m.write(BASE + 12, &[0x90]).unwrap();
    let id = reply["undo_id"].as_u64().unwrap();
    assert!(undo(&mut e, &mut m, DIMS, id + 1, unchanged).is_err());
    undo(&mut e, &mut m, DIMS, id, unchanged).unwrap();
    assert_eq!(m.read(BASE, 4).unwrap(), [1, 0, 8, 0]);
    assert_eq!(m.read(BASE + 12, 1).unwrap(), [0x90]);
    assert!(undo(&mut e, &mut m, DIMS, id, unchanged).is_err());
}
#[test]
fn drain_fill_and_explore_preserve_other_bits_and_reject_stale_levels() {
    let (mut m, mut e) = env();
    let before = m.snapshot();
    let (r, changes) = e
        .capture_changes(|e| apply(e, &mut m, DIMS, environment(), unchanged))
        .unwrap();
    assert!(changes.is_empty());
    assert_eq!(
        r["layers"],
        json!({"front":0,"inner":0,"water":260,"explored":260})
    );
    for i in 0..LIMIT {
        let mut check = before[0].1[i * 32..i * 32 + 32].to_vec();
        check[8] = 0xe7;
        check[12] = 0xff;
        assert_eq!(m.read(BASE + i as u32 * 32, 32).unwrap(), check);
    }
    let id = r["undo_id"].as_u64().unwrap();
    let (_, reverted) = e
        .capture_changes(|e| undo(e, &mut m, DIMS, id, unchanged))
        .unwrap();
    assert!(reverted.is_empty());
    assert_eq!(before, m.snapshot());
    let mut p = environment();
    p.water = Some(0);
    p.explored = None;
    p.expected.explored = None;
    let r = apply(&mut e, &mut m, DIMS, p, unchanged).unwrap();
    assert_eq!(m.read(BASE + 12, 1).unwrap(), [0xe0]);
    assert_eq!(m.read(BASE + 8, 1).unwrap(), [0xe5]);
    m.write(BASE + 12, &[0xe3]).unwrap();
    let current = m.snapshot();
    assert!(undo(
        &mut e,
        &mut m,
        DIMS,
        r["undo_id"].as_u64().unwrap(),
        unchanged
    )
    .is_err());
    assert_eq!(m.snapshot(), current);
}
#[test]
fn validates_all_cells_and_counts_before_first_write() {
    let (mut m, mut e) = env();
    let before = m.snapshot();
    let mut p = environment();
    p.water = Some(32);
    let mut q = plan(LIMIT);
    q.expected.front.as_mut().unwrap().pop();
    let mut z = plan(LIMIT);
    z.bounds.bottom = 13;
    let mut r = environment();
    r.expected.explored.as_mut().unwrap()[259] = 0;
    let mut x = plan(LIMIT);
    x.front.as_mut().unwrap().target = 65534;
    let mut f = plan(LIMIT);
    f.changes = LIMIT - 1;
    let mut b = plan(LIMIT);
    b.mode = Mode::Environment;
    for bad in [p, q, z, r, x, f, b, plan(128)] {
        let res = apply(&mut e, &mut m, DIMS, bad, |_| -> Result<()> {
            panic!("bad plan reached writes")
        });
        assert!(res.is_err());
        assert_eq!(before, m.snapshot());
    }
}
#[test]
fn change_count_not_rectangle_size_controls_batching() {
    for n in [0usize, 1, 128, 129, LIMIT] {
        let (mut m, mut e) = env();
        for i in n..LIMIT {
            m.write(BASE + i as u32 * 32, &1u16.to_le_bytes()).unwrap();
        }
        let mut calls = 0;
        let guard = |_: &mut MockMemory| {
            calls += 1;
            Ok(())
        };
        let (r, changes) = e
            .capture_changes(|e| apply(e, &mut m, DIMS, plan(n), guard))
            .unwrap();
        assert_eq!(changes.len(), n);
        for (i, &change) in changes.iter().enumerate() {
            assert_eq!(change, (i as u32 % 20, i as u32 / 20, 1));
        }
        assert_eq!(calls, n.div_ceil(128));
        assert_eq!(r["cells"], LIMIT);
        assert_eq!(r["changed"], n);
        assert_eq!(e.history.len(), n);
        assert_eq!(e.undo_area.is_some(), n != 0);
    }
}
struct Fault {
    mem: MockMemory,
    writes: usize,
}
impl MemorySource for Fault {
    fn read(&self, a: u32, n: usize) -> ctw_memory::Result<Vec<u8>> {
        self.mem.read(a, n)
    }
    fn write(&mut self, a: u32, b: &[u8]) -> ctw_memory::Result<()> {
        self.writes += 1;
        if self.writes == 147 {
            self.mem.write(a, &[0xff])?;
            return Err(MemError::Io("partial write".into()));
        }
        self.mem.write(a, b)
    }
}
#[test]
fn failed_second_batch_rolls_back_previous_and_partial_writes() {
    let (m, mut e) = env();
    let mut f = Fault { mem: m, writes: 0 };
    let before = f.mem.snapshot();
    let err = e
        .capture_changes(|e| apply(e, &mut f, DIMS, plan(LIMIT), |_| Ok(())))
        .unwrap_err();
    assert!(e.user_changes.is_none());
    assert!(err.contains("未保留"));
    assert_eq!(f.mem.snapshot(), before);
    assert!(e.undo_area.is_none() && e.history.is_empty());
}
#[test]
fn late_change_preserved_and_new_world_never_receives_rollback() {
    for switched in [false, true] {
        let (mut m, mut e) = env();
        let mut calls = 0;
        let err = apply(&mut e, &mut m, DIMS, plan(LIMIT), |m| {
            calls += 1;
            if calls == 2 {
                m.write(BASE, &3u16.to_le_bytes()).unwrap();
                m.write(BASE + 129 * 32, &2u16.to_le_bytes()).unwrap();
            }
            if switched && calls >= 2 {
                return Err("world changed".into());
            }
            Ok(())
        })
        .unwrap_err();
        assert!(err.contains("未确认回退"));
        assert_eq!(m.read(BASE, 2).unwrap(), [3, 0]);
        assert_eq!(m.read(BASE + 129 * 32, 2).unwrap(), [2, 0]);
        assert_eq!(m.read(BASE + 32, 2).unwrap(), [u8::from(switched), 0]);
        assert!(e.undo_area.is_none());
    }
}

// Use current material IDs, flags, fluid states, and real world dimensions;
// the accepted target of every write here is the private snapshot only.
#[test]
#[ignore = "Needs loaded game. The active map is only read."]
fn current_world_private_rectangles() {
    let mut p = connect().unwrap();
    let (owner, dims) = Owner::current(&mut p).unwrap();
    let w = dims.2 as u32;
    let h = dims.3 as u32;
    assert!(w >= 22 && h >= 14);
    let original = p.read_bytes(dims.0, (w * h) as usize * BYTES).unwrap();
    let mut m = MockMemory::new();
    m.map(dims.0, original.clone());
    let mut e = Editor::default();
    let cells: Vec<_> = original.chunks_exact(BYTES).collect();
    let w1 = |c: &&[u8]| u16::from_le_bytes(c[0..2].try_into().unwrap());
    let w2 = |c: &&[u8]| u16::from_le_bytes(c[2..4].try_into().unwrap());
    e.observe(owner.clone(), cells.iter().map(w1));
    e.inner_palette
        .extend(cells.iter().map(w2).filter(|v| *v != EMPTY));
    let fields = [
        (1, 0, Mode::Fill),
        (0, 1, Mode::Fill),
        (1, 1, Mode::Replace),
        (1, 1, Mode::Clear),
        (1, 0, Mode::Clear),
        (0, 1, Mode::Clear),
        (1, 1, Mode::Environment),
        (1, 0, Mode::Environment),
        (0, 1, Mode::Environment),
    ];
    let mut changed = 0;
    let a = Bounds {
        left: w - 21,
        right: w - 1,
        top: h - 13,
        bottom: h - 1,
        runs: None,
    };
    let indices: Vec<_> = (a.top..=a.bottom)
        .flat_map(|y| (a.left..=a.right).map(move |x| (y * w + x) as usize))
        .collect();
    let selected = indices.iter().map(|&i| cells[i]).collect::<Vec<_>>();
    for (f, b, mode) in fields {
        let mut wanted = original.clone();
        let env = mode == Mode::Environment;
        let target = |from: u16| {
            if mode == Mode::Clear {
                EMPTY
            } else {
                *e.palette.iter().find(|&&id| id != from).unwrap()
            }
        };
        let old_front = selected
            .iter()
            .map(w1)
            .find(|id| *id != EMPTY)
            .unwrap_or(EMPTY);
        let old_inner = selected
            .iter()
            .map(w2)
            .find(|id| *id != EMPTY)
            .unwrap_or(EMPTY);
        let spec = |from| Layer {
            target: target(from),
            source: (mode == Mode::Replace).then_some(from),
        };
        let mut plan = Plan {
            bounds: a.clone(),
            mode,
            front: (!env && f == 1).then(|| spec(old_front)),
            inner: (!env && b == 1).then(|| spec(old_inner)),
            water: (env && f == 1).then_some(if b == 1 { 31 } else { 0 }),
            explored: (env && b == 1).then_some(f == 1),
            expected: Expected {
                front: (!env && f == 1).then(|| selected.iter().map(w1).collect()),
                inner: (!env && b == 1).then(|| selected.iter().map(w2).collect()),
                water: (env && f == 1).then(|| selected.iter().map(|c| c[12] & 31).collect()),
                explored: (env && b == 1)
                    .then(|| selected.iter().map(|c| u8::from(c[8] & 2 == 0)).collect()),
            },
            changes: 0,
        };
        for &i in &indices {
            let c = &mut wanted[i * BYTES..(i + 1) * BYTES];
            for (off, op) in [(0, plan.front), (2, plan.inner)] {
                if let Some(op) = op {
                    if op
                        .source
                        .is_none_or(|id| id.to_le_bytes() == c[off..off + 2])
                    {
                        c[off..off + 2].copy_from_slice(&op.target.to_le_bytes());
                    }
                }
            }
            if let Some(level) = plan.water {
                if c[12] & 31 != level {
                    c[12] = (c[12] & 0x60) | 0x80 | level;
                }
            }
            if let Some(explored) = plan.explored {
                if explored {
                    c[8] &= !2;
                } else {
                    c[8] |= 2;
                }
            }
            plan.changes += usize::from(c != cells[i]);
        }
        let result = apply(&mut e, &mut m, dims, plan, unchanged).unwrap();
        assert_eq!(m.read(dims.0, wanted.len()).unwrap(), wanted);
        if let Some(id) = result["undo_id"].as_u64() {
            changed += result["changed"].as_u64().unwrap();
            undo(&mut e, &mut m, dims, id, unchanged).unwrap();
        }
        assert_eq!(m.read(dims.0, wanted.len()).unwrap(), original);
    }
    assert_eq!(Owner::current(&mut p).unwrap().0, owner);
    eprintln!(
        "private {} x {}, {} rectangle cells, {} modes, {} changes, {} bytes restored",
        w,
        h,
        indices.len(),
        fields.len(),
        changed,
        original.len()
    );
}

#[test]
fn disjoint_spans_touch_only_selected_cells_and_undo_them_as_one_edit() {
    let (mut m, mut e) = env();
    let spans = json!([[1, 2, 3], [1, 8, 8], [6, 4, 5]]);
    let p: Plan = serde_json::from_value(json!({
        "bounds":{"left":2,"right":8,"top":1,"bottom":6,"runs":spans},
        "mode":"fill","front":{"target":1},"inner":{"target":9},
        "expected":{"front":[0,0,0,0,0],"inner":[8,8,8,8,8]},"changes":5
    }))
    .unwrap();
    let before = m.read(BASE, LIMIT * BYTES).unwrap();
    let sent = apply(&mut e, &mut m, DIMS, p, unchanged).unwrap();
    assert_eq!(sent["cells"], 5);
    assert_eq!(sent["changed"], 5);
    assert_eq!(sent["bounds"]["runs"], spans);
    let addr = |i: usize| BASE + (i * BYTES) as u32;
    for i in 0..LIMIT {
        let mut expected = before[i * BYTES..(i + 1) * BYTES].to_vec();
        if [22, 23, 28, 124, 125].contains(&i) {
            expected[..4].copy_from_slice(&[1, 0, 9, 0]);
        }
        assert_eq!(m.read(addr(i), BYTES).unwrap(), expected);
    }
    m.write(addr(24), &[11, 0]).unwrap();
    let r = undo(
        &mut e,
        &mut m,
        DIMS,
        sent["undo_id"].as_u64().unwrap(),
        unchanged,
    )
    .unwrap();
    assert_eq!(r["bounds"], sent["bounds"]);
    assert_eq!(r["cells"], 5);
    let mut expected = before;
    expected[24 * BYTES] = 11;
    assert_eq!(m.read(BASE, LIMIT * BYTES).unwrap(), expected);
}
#[test]
fn sparse_masks_require_exact_non_overlapping_ordered_rows() {
    let (mut m, mut e) = env();
    let before = m.read(BASE, LIMIT * BYTES).unwrap();
    for runs in [
        json!(null),
        json!([]),
        json!([[0, 0, 0], [12, 18, 18]]),
        json!([[0, 0, 19], [0, 6, 7], [12, 0, 19]]),
        json!([[0, 0, 4], [0, 5, 9], [12, 10, 19]]),
        json!([[0, 0, 0], [12, 19, 19], [3, 1, 1]]),
        json!([[0, 0, 0], [12, 0, 20]]),
        json!([[0, 2, 1], [12, 0, 19]]),
    ] {
        let p = serde_json::from_value::<Plan>(json!({
            "bounds":{"left":0,"right":19,"top":0,"bottom":12,"runs":runs},
            "mode":"clear","front":{"target":65535},
            "expected":{"front":vec![0;LIMIT]},"changes":LIMIT
        }));
        if let Ok(p) = p {
            assert!(p.bounds.dimensions(DIMS).is_err());
            assert!(apply(&mut e, &mut m, DIMS, p, unchanged).is_err());
        }
        assert_eq!(m.read(BASE, LIMIT * BYTES).unwrap(), before);
    }
}
#[test]
fn corners_are_not_a_whole_world_command_and_stale_second_point_prevents_every_write() {
    let (mut m, mut e) = env();
    let mut p = environment();
    p.bounds.runs = Some(vec![[0, 0, 0], [12, 19, 19]]);
    p.expected.water = Some(vec![10, 9]);
    p.expected.explored = Some(vec![1, 1]);
    p.changes = 2;
    assert!(check_world_request(&p, DIMS, Whole::Explore).is_err());
    let before = m.read(BASE, LIMIT * BYTES).unwrap();
    assert!(apply(&mut e, &mut m, DIMS, p, unchanged).is_err());
    assert_eq!(m.read(BASE, LIMIT * BYTES).unwrap(), before);
    assert!(e.undo_area.is_none());
}
