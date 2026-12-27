use super::*;

const MAX_TARGETS: usize = 4096;
const FRONT: u8 = 1;
const INNER: u8 = 2;

/// Both IDs guard the preview, even when only one layer is selected.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct Target {
    pub col: i32,
    pub row: i32,
    pub front: u16,
    pub inner: u16,
    pub bits: u8,
}

/// The general flag alone is insufficient after switching worlds.
pub(crate) fn require_editor(pid: u32, signature: &str, world_session: &str) -> Result<()> {
    let owner = Owner::new(pid, signature.to_owned(), world_session.to_owned())?;
    editor()?.require(&owner, &owner)
}

fn check_count(count: usize) -> Result<()> {
    if !(1..=MAX_TARGETS).contains(&count) {
        return Err(format!("结构删除需要 1 至 {MAX_TARGETS} 个格子"));
    }
    Ok(())
}

/// Returns the number of changed tiles. A two-layer deletion counts once.
pub(crate) fn clear(
    pid: u32,
    signature: &str,
    world_session: &str,
    targets: &[Target],
    validate: impl FnOnce(&mut LiveProcess, MapDimensions) -> Result<()>,
) -> Result<usize> {
    check_count(targets.len())?;
    let request = Owner::new(pid, signature.to_owned(), world_session.to_owned())?;
    // with_frame stamps a JSON reply for commands. Keep the typed count here.
    let mut changed = 0;
    with_frame(request, |edit, process, frame| {
        changed = clear_in_frame(edit, process, frame, targets, validate)?;
        Ok(json!({}))
    })?;
    Ok(changed)
}

fn clear_in_frame<M: MemorySource>(
    edit: &mut Editor,
    mem: &mut M,
    dims: MapDimensions,
    targets: &[Target],
    validate: impl FnOnce(&mut M, MapDimensions) -> Result<()>,
) -> Result<usize> {
    validate(mem, dims)?;
    let mut visited = BTreeSet::new();
    let mut changes = Vec::with_capacity(targets.len());
    for t in targets {
        let (Ok(col), Ok(row)) = (u32::try_from(t.col), u32::try_from(t.row)) else {
            return Err(format!("格 ({}, {}) 已超出地图范围", t.col, t.row));
        };
        let point = Point { col, row };
        if !visited.insert(point) {
            return Err(point.note("被重复提交"));
        }
        if t.bits == 0 || t.bits & !(FRONT | INNER) != 0 {
            return Err(point.note("删除图层标志无效"));
        }
        let addr = point.address(dims)?;
        let old = read_cell(mem, addr).ok_or_else(|| point.note("读取失败，未写入"))?;
        if first(&old) != t.front {
            return Err(point.note("前景已变化，请重新预览"));
        }
        if inner(&old) != t.inner {
            return Err(point.note("内层已变化，请重新预览"));
        }
        let mut new = old;
        if t.bits & FRONT != 0 {
            if t.front == EMPTY {
                return Err(point.note("前景已为空"));
            }
            new[..2].copy_from_slice(&EMPTY.to_le_bytes());
        }
        if t.bits & INNER != 0 {
            if t.inner == EMPTY {
                return Err(point.note("内层已为空"));
            }
            new[2..4].copy_from_slice(&EMPTY.to_le_bytes());
        }
        changes.push(Change {
            point,
            addr,
            old,
            new,
        });
    }
    // All selected tiles share the same readback, rollback and history update.
    edit.commit(mem, &changes)
}

#[cfg(test)]
pub(crate) fn replay(
    width: usize,
    tiles: &[(u16, u16)],
    targets: &[Target],
) -> Result<Vec<(u16, u16)>> {
    // Keep the type concrete so no live process can ever be used in this path.
    let mut heap = ctw_memory::MockMemory::default();
    let mut bytes = Vec::with_capacity(tiles.len() * BYTES);
    for &(f, i) in tiles {
        bytes.extend(f.to_le_bytes());
        bytes.extend(i.to_le_bytes());
        bytes.extend([0x53u8; BYTES - 4]);
    }
    let rows = tiles.len() / width;
    let dims = (
        0x20000,
        0x110000,
        width as i32,
        rows as i32,
        width as f32 * 60.,
        rows as f32 * 60.,
    );
    heap.map(dims.0, bytes);
    check_count(targets.len())?;
    let count = clear_in_frame(&mut Editor::default(), &mut heap, dims, targets, |_, _| {
        Ok(())
    })?;
    assert_eq!(count, targets.len());
    let bytes = heap.snapshot().remove(0).1;
    Ok(bytes
        .chunks_exact(BYTES)
        .map(|cell| {
            assert!(cell[4..].iter().all(|v| *v == 0x53));
            (
                u16::from_le_bytes([cell[0], cell[1]]),
                u16::from_le_bytes([cell[2], cell[3]]),
            )
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_memory::{MemError, MockMemory};

    const BASE: u32 = 0x20000;
    const DIMS: MapDimensions = (BASE, 0x110000, 5, 3, 300., 180.);
    const BLOCK: u16 = 0x1234;

    fn target(col: i32, row: i32, bits: u8) -> Target {
        Target {
            col,
            row,
            front: 0,
            inner: BLOCK,
            bits,
        }
    }

    #[derive(Default)]
    struct Probe {
        mem: MockMemory,
        writes: Vec<(u32, usize)>,
        fail_at: Option<usize>,
        silent: bool,
        deny_restore: Option<u32>,
    }

    impl MemorySource for Probe {
        fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
            self.mem.read(addr, len)
        }

        fn write(&mut self, addr: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
            self.writes.push((addr, bytes.len()));
            if self.fail_at == Some(self.writes.len()) {
                self.mem.write(addr, &bytes[..1])?;
                if self.silent {
                    return Ok(());
                }
                return Err(MemError::Io("模拟部分写入".into()));
            }
            if self.deny_restore == Some(addr) && bytes != EMPTY.to_le_bytes() {
                return Err(MemError::Io("模拟恢复失败".into()));
            }
            self.mem.write(addr, bytes)
        }
    }

    fn fixture(count: usize) -> Probe {
        let mut p = Probe::default();
        let mut data = vec![0; count * BYTES];
        for (i, cell) in data.chunks_exact_mut(BYTES).enumerate() {
            cell[2..4].copy_from_slice(&BLOCK.to_le_bytes());
            for (j, byte) in cell[4..].iter_mut().enumerate() {
                *byte = (0xe3 + 7 * i + j) as u8;
            }
        }
        p.mem.map(BASE, data);
        p
    }

    fn apply(edit: &mut Editor, p: &mut Probe, targets: &[Target]) -> Result<usize> {
        check_count(targets.len())?;
        clear_in_frame(edit, p, DIMS, targets, |_, _| Ok(()))
    }

    #[test]
    fn sparse_unsorted_tiles_only_write_selected_words_without_a_palette() {
        let mut p = fixture(15);
        let mut edit = Editor::default();
        let mut expected = p.mem.snapshot();
        let targets = [
            target(4, 2, 2),
            target(0, 0, 1),
            target(1, 2, 3),
            target(1, 0, 1),
        ];
        assert_eq!(apply(&mut edit, &mut p, &targets).unwrap(), 4);
        // Compute offsets independently on the 5 x 3 fixture, including both corners.
        let offsets: [usize; 5] = [14 * 32 + 2, 0, 11 * 32, 11 * 32 + 2, 32];
        for offset in offsets {
            expected[0].1[offset..offset + 2].fill(0xff);
        }
        assert_eq!(p.writes, offsets.map(|offset| (BASE + offset as u32, 2)));
        assert_eq!(p.mem.snapshot(), expected);
        assert_eq!(edit.history.len(), 3);
        assert_eq!(edit.inner_history.len(), 2);
    }

    #[test]
    fn invalid_last_tile_never_writes_the_valid_prefix() {
        let mut p = fixture(15);
        let mut edit = Editor::default();
        let before = p.mem.snapshot();
        for bad in [
            target(0, 0, 1),
            target(0, 0, 2),
            target(-1, 1, 1),
            target(0, -1, 1),
            target(5, 0, 1),
            target(0, 3, 1),
            target(1, 1, 0),
            target(1, 1, 4),
            target(1, 1, 0x83),
            Target {
                front: 1,
                ..target(1, 1, 1)
            },
            Target {
                inner: EMPTY,
                ..target(1, 1, 2)
            },
            // Either unselected layer changing also invalidates the preview.
            Target {
                front: EMPTY,
                ..target(1, 1, 2)
            },
            Target {
                inner: 0,
                ..target(1, 1, 1)
            },
        ] {
            let pair = [target(0, 0, 1), bad];
            assert!(apply(&mut edit, &mut p, &pair).is_err(), "{pair:?}");
        }
        assert!(p.writes.is_empty());
        assert_eq!(p.mem.snapshot(), before);
        assert!(edit.history.is_empty() && edit.inner_history.is_empty());
    }

    #[test]
    fn missing_selected_layer_rejects_the_whole_tile_but_empty_other_layer_is_valid() {
        for (front, inner, invalid, valid) in [(EMPTY, BLOCK, 1, 2), (0, EMPTY, 2, 1)] {
            let mut p = fixture(15);
            let mut edit = Editor::default();
            p.mem.write(BASE, &front.to_le_bytes()).unwrap();
            p.mem.write(BASE + 2, &inner.to_le_bytes()).unwrap();
            let tile = |bits| Target {
                front,
                inner,
                ..target(0, 0, bits)
            };
            for bits in [invalid, 3] {
                assert!(apply(&mut edit, &mut p, &[tile(bits)]).is_err());
            }
            assert!(p.writes.is_empty());
            assert_eq!(apply(&mut edit, &mut p, &[tile(valid)]).unwrap(), 1);
            assert_eq!(p.mem.read(BASE, 4).unwrap(), [0xff; 4]);
            p.writes.clear();
            for bits in 1..=3 {
                let blank = Target {
                    front: EMPTY,
                    inner: EMPTY,
                    ..tile(bits)
                };
                assert!(apply(&mut edit, &mut p, &[blank]).is_err());
            }
            assert!(p.writes.is_empty());
        }
    }

    #[test]
    fn validation_precedes_preflight_and_can_veto_every_write() {
        let mut p = fixture(0);
        let mut edit = Editor::default();
        let targets = [target(0, 0, 1), target(1, 0, 2)];
        let err = clear_in_frame(&mut edit, &mut p, DIMS, &targets, |_, dims| {
            assert_eq!(dims, DIMS);
            Err("拒绝".into())
        })
        .unwrap_err();
        assert_eq!(err, "拒绝");
        assert!(p.writes.is_empty());

        let mut p = fixture(1);
        let err = apply(&mut edit, &mut p, &targets).unwrap_err();
        assert!(err.contains("(1, 0)") && err.contains("读取失败"), "{err}");
        assert!(p.writes.is_empty());
    }

    #[test]
    fn invalid_dimensions_and_overflowing_tile_end_are_rejected_before_read() {
        let mut p = fixture(15);
        let mut edit = Editor::default();
        for (base, width, height) in [(BASE, 0, 3), (BASE, 5, 1001), (u32::MAX - 30, 5, 3)] {
            let dims = (base, DIMS.1, width, height, DIMS.4, DIMS.5);
            let err = clear_in_frame(&mut edit, &mut p, dims, &[target(0, 0, 1)], |_, _| Ok(()))
                .unwrap_err();
            assert!(
                err.contains("超出地图范围") || err.contains("地图尺寸异常"),
                "{err}"
            );
        }
        assert!(p.writes.is_empty());
    }

    #[test]
    fn partial_write_or_bad_readback_restores_both_layers_and_prior_tiles() {
        let targets = [target(0, 0, 1), target(3, 1, 3), target(4, 2, 2)];
        for silent in [false, true] {
            let mut p = fixture(15);
            let mut edit = Editor::default();
            let before = p.mem.snapshot();
            p.fail_at = Some(3); // Inner word of the second tile, after its front changed.
            p.silent = silent;
            let err = apply(&mut edit, &mut p, &targets).unwrap_err();
            assert!(
                err.contains(if silent {
                    "读回不一致"
                } else {
                    "写入中断"
                }),
                "{err}"
            );
            assert!(err.contains("原格已核对"), "{err}");
            assert_eq!(p.mem.snapshot(), before);
            assert!(edit.history.is_empty() && edit.inner_history.is_empty());
        }
    }

    #[test]
    fn failed_restore_reports_the_unconfirmed_tile_and_still_recovers_others() {
        let mut p = fixture(15);
        let mut edit = Editor::default();
        let mut expected = p.mem.snapshot();
        p.fail_at = Some(3);
        p.deny_restore = Some(BASE + 8 * 32 + 2);
        let err = apply(&mut edit, &mut p, &[target(0, 0, 1), target(3, 1, 3)]).unwrap_err();
        assert!(
            err.contains("未确认恢复") && err.ends_with("(3, 1)"),
            "{err}"
        );
        expected[0].1[8 * 32 + 2] = 0xff;
        assert_eq!(p.mem.snapshot(), expected);
        assert!(edit.history.is_empty() && edit.inner_history.is_empty());
    }

    #[test]
    fn exact_limit_is_one_transaction_even_after_the_normal_batch_boundary() {
        assert!(check_count(0).is_err());
        assert!(check_count(4097).is_err());
        let dims = (BASE, DIMS.1, 64, 64, 3840., 3840.);
        let targets: Vec<_> = (0..4096).map(|i| target(i % 64, i / 64, 1)).collect();
        check_count(targets.len()).unwrap();
        let mut p = fixture(4096);
        let mut edit = Editor::default();
        let before = p.mem.snapshot();
        p.fail_at = Some(257);
        let err = clear_in_frame(&mut edit, &mut p, dims, &targets, |_, _| Ok(())).unwrap_err();
        assert!(err.contains("原格已核对"), "{err}");
        assert_eq!(p.mem.snapshot(), before);
        assert!(edit.history.is_empty());

        p.fail_at = None;
        let count = clear_in_frame(&mut edit, &mut p, dims, &targets, |_, _| Ok(())).unwrap();
        assert_eq!(count, 4096);
        assert_eq!(edit.history.len(), count);
        assert!(edit.inner_history.is_empty());
    }

    #[test]
    fn verified_clear_preserves_first_originals_and_invalidates_area_undo_only_on_success() {
        let mut p = fixture(15);
        let mut edit = Editor::default();
        let point = Point { col: 0, row: 0 };
        let mut expected = p.mem.snapshot();
        edit.palette.insert(7);
        edit.inner_palette.extend([BLOCK, 9]);
        let plan: area::Plan = serde_json::from_value(json!({
            "mode":"fill","bounds":{"left":0,"top":0,"right":0,"bottom":0},
            "front":{"target":7},"inner":{"target":9},
            "expected":{"front":[0],"inner":[BLOCK]},"changes":1
        }))
        .unwrap();
        area::apply(&mut edit, &mut p.mem, DIMS, plan, |_| Ok(())).unwrap();
        let undo = edit.undo_area.as_ref().unwrap().summary();
        let before = p.mem.snapshot();
        let targets = [Target {
            front: 7,
            inner: 9,
            ..target(0, 0, 3)
        }];
        p.fail_at = Some(2);
        assert!(apply(&mut edit, &mut p, &targets).is_err());
        assert_eq!(p.mem.snapshot(), before);
        assert_eq!(edit.undo_area.as_ref().unwrap().summary(), undo);
        assert_eq!(edit.history[&point].current, 7);
        assert_eq!(edit.inner_history[&point].current, 9);

        p.fail_at = None;
        assert_eq!(apply(&mut edit, &mut p, &targets).unwrap(), 1);
        assert!(edit.undo_area.is_none());
        assert_eq!(
            edit.history[&point],
            Record {
                original: 0,
                current: EMPTY
            }
        );
        assert_eq!(
            edit.inner_history[&point],
            Record {
                original: BLOCK,
                current: EMPTY
            }
        );

        // A later single-layer restore must keep the other layer and fresh water.
        p.mem.write(BASE + 12, &[0x87]).unwrap();
        expected[0].1[12] = 0x87;
        let cell = Cell {
            expected_front: EMPTY,
            front: 0,
            ..Cell::default()
        };
        edit.run(&mut p.mem, DIMS, &[cell], true).unwrap();
        assert_eq!(inner(&read_cell(&p.mem, BASE).unwrap()), EMPTY);
        edit.run_inner(&mut p.mem, DIMS, point, BLOCK, EMPTY, true)
            .unwrap();
        assert_eq!(p.mem.snapshot(), expected);
        assert!(edit.history.is_empty() && edit.inner_history.is_empty());
    }
}
