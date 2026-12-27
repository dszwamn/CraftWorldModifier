use super::*;
use crate::save_objects::{after_auxiliary_grid, save_map, world_records};

fn layout(data: &[u8]) -> Result<(Layout, usize)> {
    let (map, cells) = save_map::decode_located(data)?;
    let (_, _, pos) = world_records(
        data,
        after_auxiliary_grid(&map, cells)?,
        map.width,
        map.height,
    )?;
    Ok((Layout::read(data, pos, map.width, map.height)?, pos))
}

#[test]
fn configured_all_links_reparse_shift_back_and_reject_stale_positions() {
    let Ok(paths) = std::env::var("CTW_QUEST_SAVE_FILES") else {
        return;
    };
    let mut totals = [0usize; 6];
    let mut issues = Vec::new();
    for (i, path) in paths.split('|').filter(|s| !s.is_empty()).enumerate() {
        let raw = std::fs::read(path).unwrap();
        let (before, pos) = match layout(&raw) {
            Ok(x) => x,
            Err(e) => {
                issues.push((i, e));
                continue;
            }
        };
        let map = save_map::decode(&raw).unwrap();
        let mut moved = raw[..pos].to_vec();
        moved.extend_from_slice(&[0; 37]);
        before.append(&raw, pos, &mut moved).unwrap();
        let after = Layout::read(&moved, pos + 37, map.width, map.height).unwrap();
        before.verify_tail(&after, raw.len(), moved.len()).unwrap();
        let mut reversed = moved[..pos].to_vec();
        after.append(&moved, pos + 37, &mut reversed).unwrap();
        assert!(raw == reversed);
        for &at in [before.links[0], *before.links.last().unwrap()].iter() {
            let mut broken = raw.clone();
            broken[at..at + 4].copy_from_slice(&0u32.to_le_bytes());
            assert!(
                Layout::read(&broken, pos, map.width, map.height).is_err(),
                "{i} @ {at}"
            );
        }
        for (t, v) in totals.iter_mut().zip([
            1,
            before.residents.len(),
            before.creatures,
            before.journal.records.len(),
            before.globals,
            before.links.len(),
        ]) {
            *t += v;
        }
    }
    eprintln!("relocation: files/residents/creatures/tasks/globals/links {totals:?}");
    assert!(issues.is_empty(), "{issues:?}");
    assert!(totals[0] > 0);
}

#[test]
fn unknown_behaviours_and_truncation_cannot_supply_offsets() {
    let mut bytes = vec![1, 0, 0, 0];
    bytes.extend(15u32.to_le_bytes());
    bytes.extend([1, 2, 0, 0, 0, b'X', 0]);
    let mut links = Vec::new();
    assert!(behaviours(
        &mut Cursor {
            data: &bytes,
            pos: 0
        },
        15,
        &mut links
    )
    .is_ok());
    assert_eq!(links, [4]);
    for shift in 0..bytes.len() {
        assert!(behaviours(
            &mut Cursor {
                data: &bytes[..shift],
                pos: 0
            },
            15,
            &mut vec![]
        )
        .is_err());
    }
    for i in [0, 4, 8, 9, 14] {
        let mut broken = bytes.clone();
        broken[i] = 255;
        assert!(behaviours(
            &mut Cursor {
                data: &broken,
                pos: 0
            },
            15,
            &mut vec![]
        )
        .is_err());
    }
}
