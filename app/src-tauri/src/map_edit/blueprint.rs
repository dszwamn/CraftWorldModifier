use super::*;

// Largest reviewed manual layout. The generation service also enforces
// the original 4096 bound for other files, or the exact reviewed size.
const MAX_STAMPS: usize = 12_582;

/// Backend-resolved [front, inner] pairs. An unchanged word is still a guard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct Stamp {
    pub col: i32,
    pub row: i32,
    pub before: [u16; 2],
    pub after: [u16; 2],
}

fn check_count(count: usize) -> Result<()> {
    if !(1..=MAX_STAMPS).contains(&count) {
        return Err(format!("结构生成或还原需要 1 至 {MAX_STAMPS} 个变更格"));
    }
    Ok(())
}

pub(crate) fn apply(
    pid: u32,
    signature: &str,
    world_session: &str,
    stamps: &[Stamp],
    overwrite: bool,
    reverse: bool,
    validate: impl FnOnce(&mut LiveProcess, MapDimensions) -> Result<()>,
) -> Result<usize> {
    check_count(stamps.len())?;
    let request = Owner::new(pid, signature.to_owned(), world_session.to_owned())?;
    let mut changed = 0;
    with_frame(request, |edit, process, frame| {
        changed = apply_in_frame(edit, process, frame, stamps, overwrite, reverse, validate)?;
        Ok(json!({}))
    })?;
    Ok(changed)
}

fn apply_in_frame<M: MemorySource>(
    edit: &mut Editor,
    mem: &mut M,
    dims: MapDimensions,
    stamps: &[Stamp],
    overwrite: bool,
    reverse: bool,
    validate: impl FnOnce(&mut M, MapDimensions) -> Result<()>,
) -> Result<usize> {
    validate(mem, dims)?;
    let mut visited = BTreeSet::new();
    let mut changes = Vec::with_capacity(stamps.len());
    for &Stamp {
        col,
        row,
        before,
        after,
    } in stamps
    {
        let (Ok(col), Ok(row)) = (u32::try_from(col), u32::try_from(row)) else {
            return Err(format!("格 ({col}, {row}) 已超出地图范围"));
        };
        let point = Point { col, row };
        if !visited.insert(point) {
            return Err(point.note("被重复提交"));
        }
        let addr = point.address(dims)?;
        if before == after {
            return Err(point.note("两层均无变化"));
        }

        // Check the original placement in either direction. Only reverse may
        // write EMPTY, and only to restore a word that was originally empty.
        for (from, to) in before.into_iter().zip(after) {
            if from != EMPTY && from >= INNER_ID_LIMIT {
                return Err(point.note("原材质编号无效"));
            }
            if from == to {
                continue;
            }
            // Compound blocks are resolved by the caller against this world's
            // registry and need not be selectable in the single-tile palette.
            if to >= INNER_ID_LIMIT {
                return Err(point.note("生成材质为空或编号无效"));
            }
            if !reverse && !overwrite && from != EMPTY {
                return Err(point.note("待写入图层非空，请先允许覆盖"));
            }
        }

        let (expected, target) = if reverse {
            (after, before)
        } else {
            (before, after)
        };
        let old = read_cell(mem, addr).ok_or_else(|| point.note("读取失败，未写入"))?;
        if first(&old) != expected[0] {
            return Err(point.note("前景已变化，请重新预览"));
        }
        if inner(&old) != expected[1] {
            return Err(point.note("内层已变化，请重新预览"));
        }
        let mut new = old;
        if before[0] != after[0] {
            new[..2].copy_from_slice(&target[0].to_le_bytes());
        }
        if before[1] != after[1] {
            new[2..4].copy_from_slice(&target[1].to_le_bytes());
        }
        changes.push(Change {
            point,
            addr,
            old,
            new,
        });
    }
    edit.commit(mem, &changes)
}

#[cfg(test)]
const BASE: u32 = 0x20000;

#[cfg(test)]
fn mock_tail(index: usize) -> [u8; BYTES - 4] {
    std::array::from_fn(|offset| (0x87 + 7 * index + offset) as u8)
}

#[cfg(test)]
fn mock_map(tiles: &[(u16, u16)]) -> ctw_memory::MockMemory {
    let mut bytes = Vec::with_capacity(tiles.len() * BYTES);
    for (index, &(front, inner)) in tiles.iter().enumerate() {
        bytes.extend(front.to_le_bytes());
        bytes.extend(inner.to_le_bytes());
        bytes.extend(mock_tail(index));
    }
    let mut mem = ctw_memory::MockMemory::default();
    mem.map(BASE, bytes);
    mem
}

#[cfg(test)]
pub(crate) fn replay(
    width: usize,
    tiles: &[(u16, u16)],
    stamps: &[Stamp],
    overwrite: bool,
    reverse: bool,
) -> Result<Vec<(u16, u16)>> {
    check_count(stamps.len())?;
    if !(1..=1000).contains(&width) || tiles.len() % width != 0 {
        return Err("地图尺寸异常".into());
    }
    let rows = tiles.len() / width;
    if !(1..=1000).contains(&rows) {
        return Err("地图尺寸异常".into());
    }
    let dims = (
        BASE,
        0x110000,
        width as i32,
        rows as i32,
        width as f32 * 60.,
        rows as f32 * 60.,
    );
    let mut mem = mock_map(tiles);
    let changed = apply_in_frame(
        &mut Editor::default(),
        &mut mem,
        dims,
        stamps,
        overwrite,
        reverse,
        |_, _| Ok(()),
    )?;
    assert_eq!(changed, stamps.len());

    let bytes = mem.snapshot().remove(0).1;
    Ok(bytes
        .chunks_exact(BYTES)
        .enumerate()
        .map(|(index, cell)| {
            let cell: &[u8; BYTES] = cell.try_into().unwrap();
            assert_eq!(&cell[4..], &mock_tail(index)[..]);
            (first(cell), inner(cell))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_memory::{MemError, MockMemory};

    const BLANK: [u16; 2] = [EMPTY; 2];
    const DIMS: MapDimensions = (BASE, 0x110000, 3, 2, 180., 120.);

    fn stamp(col: i32, row: i32, before: [u16; 2], after: [u16; 2]) -> Stamp {
        Stamp {
            col,
            row,
            before,
            after,
        }
    }

    #[test]
    fn sparse_round_trip_preserves_gaps_and_unselected_layers_without_a_palette() {
        let tiles = [
            (EMPTY, 9),
            (12, 13),
            (EMPTY, EMPTY),
            (7, EMPTY),
            (EMPTY, EMPTY),
            (EMPTY, EMPTY),
        ];
        let stamps = [
            stamp(2, 1, BLANK, [0, 16_383]),
            stamp(0, 0, [EMPTY, 9], [27, 9]),
            stamp(0, 1, [7, EMPTY], [7, 32]),
        ];
        let placed = replay(3, &tiles, &stamps, false, false).unwrap();
        assert_eq!(
            placed,
            [
                (27, 9),
                (12, 13),
                (EMPTY, EMPTY),
                (7, 32),
                (EMPTY, EMPTY),
                (0, 16_383),
            ]
        );
        assert_eq!(replay(3, &placed, &stamps, false, true).unwrap(), tiles);
    }

    #[test]
    fn overwrite_never_bypasses_either_guard_and_reverse_restores_occupied_words() {
        for after in [[8, 2], [1, 9], [8, 9]] {
            let stamps = [stamp(0, 0, [1, 2], after)];
            let tiles = [(1, 2)];
            assert!(replay(1, &tiles, &stamps, false, false).is_err());
            let placed = replay(1, &tiles, &stamps, true, false).unwrap();
            assert_eq!(placed, [(after[0], after[1])]);
            assert_eq!(replay(1, &placed, &stamps, false, true).unwrap(), tiles);
            for stale in [[(3, 2)], [(1, 3)]] {
                assert!(replay(1, &stale, &stamps, true, false).is_err());
            }
            for stale in [[(3, after[1])], [(after[0], 3)]] {
                assert!(replay(1, &stale, &stamps, true, true).is_err());
            }
        }
    }

    #[test]
    fn invalid_placements_cannot_be_used_as_restoration_records() {
        for (before, after) in [
            (BLANK, BLANK),
            ([1, 2], [1, 2]),
            ([1, 2], [EMPTY, 3]),
            ([1, 2], [3, EMPTY]),
            (BLANK, [16_384, 1]),
            (BLANK, [1, 65_534]),
            ([16_384, 2], [1, 2]),
            ([1, 65_534], [1, 2]),
        ] {
            let stamps = [stamp(0, 0, before, after)];
            for (pair, reverse) in [(before, false), (after, true)] {
                let tiles = [(pair[0], pair[1])];
                assert!(
                    replay(1, &tiles, &stamps, true, reverse).is_err(),
                    "{stamps:?}"
                );
            }
        }
    }

    struct Probe {
        mem: MockMemory,
        writes: Vec<(u32, usize)>,
        partial_at: Option<usize>,
        silent: bool,
    }

    impl Probe {
        fn new(tiles: &[(u16, u16)]) -> Self {
            Self {
                mem: mock_map(tiles),
                writes: vec![],
                partial_at: None,
                silent: false,
            }
        }

        fn run(&mut self, edit: &mut Editor, stamps: &[Stamp], reverse: bool) -> Result<usize> {
            apply_in_frame(edit, self, DIMS, stamps, false, reverse, |_, _| Ok(()))
        }
    }

    impl MemorySource for Probe {
        fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
            self.mem.read(addr, len)
        }

        fn write(&mut self, addr: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
            self.writes.push((addr, bytes.len()));
            if self.partial_at == Some(self.writes.len()) {
                self.mem.write(addr, &bytes[..1])?;
                if !self.silent {
                    return Err(MemError::Io("模拟部分写入".into()));
                }
                return Ok(());
            }
            self.mem.write(addr, bytes)
        }
    }

    #[test]
    fn validation_and_all_preflight_checks_precede_the_first_write() {
        let mut p = Probe::new(&[(EMPTY, EMPTY); 5]); // Last in-bounds tile is unmapped.
        let mut edit = Editor::default();
        let first = stamp(0, 0, BLANK, [1, EMPTY]);
        let err = apply_in_frame(
            &mut edit,
            &mut p,
            DIMS,
            &[first],
            false,
            false,
            |_, dims| {
                assert_eq!(dims, DIMS);
                Err("模板已变化".into())
            },
        )
        .unwrap_err();
        assert_eq!(err, "模板已变化");

        for bad in [
            stamp(0, 0, BLANK, [EMPTY, 2]),
            stamp(-1, 0, BLANK, [1, 2]),
            stamp(0, -1, BLANK, [1, 2]),
            stamp(3, 0, BLANK, [1, 2]),
            stamp(0, 2, BLANK, [1, 2]),
            stamp(2, 1, BLANK, [1, 2]),
            stamp(1, 0, BLANK, BLANK),
            stamp(1, 0, BLANK, [16_384, 2]),
            stamp(1, 0, [EMPTY, 3], [1, 3]),
        ] {
            let pair = [first, bad];
            assert!(p.run(&mut edit, &pair, false).is_err(), "{bad:?}");
        }
        assert!(p.writes.is_empty());
        assert!(edit.history.is_empty() && edit.inner_history.is_empty());
    }

    #[test]
    fn failed_write_or_readback_rolls_back_both_directions_and_keeps_history() {
        let stamps = [
            stamp(0, 0, BLANK, [EMPTY, 0x1234]),
            stamp(2, 1, BLANK, [0x123, 0x345]),
        ];
        for reverse in [false, true] {
            for silent in [false, true] {
                let mut p = Probe::new(&[(EMPTY, EMPTY); 6]);
                let mut edit = Editor::default();
                if reverse {
                    assert_eq!(p.run(&mut edit, &stamps, false).unwrap(), 2);
                    assert_eq!(p.writes, [(BASE + 2, 2), (BASE + 160, 2), (BASE + 162, 2)]);
                    p.writes.clear();
                }
                let before = p.mem.snapshot();
                let history = edit.history.clone();
                let inner_history = edit.inner_history.clone();
                p.partial_at = Some(3);
                p.silent = silent;
                let err = p.run(&mut edit, &stamps, reverse).unwrap_err();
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
                assert_eq!(edit.history, history);
                assert_eq!(edit.inner_history, inner_history);
            }
        }
    }

    #[test]
    fn reverse_keeps_fresh_metadata_but_rejects_a_changed_guard_before_any_write() {
        let stamps = [stamp(0, 0, BLANK, [1, 2]), stamp(1, 0, [7, EMPTY], [7, 3])];
        let mut p = Probe::new(&[(1, 2), (8, 3)]);
        let mut edit = Editor::default();
        assert!(p.run(&mut edit, &stamps, true).is_err());
        assert!(p.writes.is_empty());
        p.mem.write(BASE + 32, &7u16.to_le_bytes()).unwrap();
        p.mem.write(BASE + 12, &[0x93]).unwrap();
        let mut expected = p.mem.snapshot();
        expected[0].1[..4].fill(0xff);
        expected[0].1[34..36].fill(0xff);
        assert_eq!(p.run(&mut edit, &stamps, true).unwrap(), 2);
        assert_eq!(p.mem.snapshot(), expected);
        assert_eq!(p.writes, [(BASE, 2), (BASE + 2, 2), (BASE + 34, 2)]);
    }

    #[test]
    fn replay_checks_map_shape_and_counts_changed_cells_once() {
        let mut stamps: Vec<_> = (0..4096)
            .map(|i| stamp(i % 64, i / 64, BLANK, [1, 2]))
            .collect();
        let tiles = vec![(EMPTY, EMPTY); 4096];
        assert!(replay(64, &tiles, &[], false, false).is_err());
        assert!(replay(0, &tiles, &stamps[..1], false, false).is_err());
        assert!(replay(3, &tiles, &stamps[..1], false, false).is_err());
        assert_eq!(
            replay(64, &tiles, &stamps, false, false).unwrap(),
            vec![(1, 2); 4096]
        );
        stamps.push(stamp(0, 64, BLANK, [1, 2]));
        let grid = vec![(EMPTY, EMPTY); 64 * 65];
        let next = replay(64, &grid, &stamps, false, false).unwrap();
        assert_eq!(replay(64, &next, &stamps, false, true).unwrap(), grid);
        assert!(check_count(MAX_STAMPS).is_ok());
        assert!(check_count(MAX_STAMPS + 1).is_err());
    }
}
