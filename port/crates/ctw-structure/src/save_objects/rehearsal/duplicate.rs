//! Duplicate fixed object records on an isolated, zero-based table. Neither
//! the temporary codes nor a modified byte stream leave this module. Embedded
//! state and references elsewhere in a world are intentionally not rewritten.
use super::{decode_with_records, reread, split, Object, Record, Rehearsal, Result, Table};
use crate::object_plan::Anchor;
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Debug, Serialize)]
pub struct CopyProof {
    pub selection: Rehearsal,
    pub targets: Vec<Anchor>,
    pub copied_bytes: usize,
    pub table_bytes: usize,
    pub total: usize,
    pub extra_fields: usize,
    pub preserved: usize,
    pub restored: bool,
}

// Patch only the validated transform fields of a freshly appended record.
// Undoing that same change on the decoded copy must recover every byte.
pub(in crate::save_objects) fn relocate(
    src: &[u8],
    r: &Record,
    dst: &mut Vec<u8>,
    base: usize,
    a: &Object,
    b: &Object,
) -> Result<()> {
    let start = dst.len();
    r.append(src, dst, base)?;
    let p = &r.placement;
    let bad = "对象变换字段超出记录范围";
    let dest = &mut dst[start..];
    let mut put = |at: usize, buf: &[u8]| -> Result<()> {
        let pos = at.checked_sub(r.bytes.start).ok_or(bad)?;
        dest.get_mut(pos..pos + buf.len())
            .ok_or(bad)?
            .copy_from_slice(buf);
        Ok(())
    };
    let dx = (b.col - a.col) as f32 * 60.;
    let dy = (b.row - a.row) as f32 * 60.;
    for (at, delta) in [
        (p.rect_at, dx),
        (p.rect_at + 4, dy),
        (p.rect_at + 8, dx),
        (p.rect_at + 12, dy),
        (p.centre_at, dx),
        (p.centre_at + 4, dy),
    ] {
        let f = f32::from_le_bytes(src.get(at..at + 4).ok_or(bad)?.try_into().unwrap());
        if p.missing_width && (at == p.rect_at || at == p.rect_at + 8) {
            // Serialized missing bounds are opaque, never translated into numbers.
            if f.to_bits() != 0xffc00000 {
                return Err(bad);
            }
            continue;
        }
        let translated = f + delta;
        if !translated.is_finite() || (translated - delta).to_bits() != f.to_bits() {
            return Err("对象坐标无法精确往返，请更换落点");
        }
        put(at, &translated.to_le_bytes())?;
    }
    put(p.marker_at, &b.marker.to_le_bytes())?;
    put(p.serial_at, &b.serial.to_le_bytes())?;
    Ok(())
}

fn duplicate(
    raw: &[u8],
    size: (usize, usize),
    all: &[Object],
    table: &Table,
    serials: &[u32],
    origin: (usize, usize),
) -> Result<CopyProof> {
    let (w, h) = size;
    if origin.0 >= w || origin.1 >= h || serials.len() > 512 || all.len() + serials.len() > 20000 {
        return Err("复制起点越界或对象数量超出限制");
    }
    // First split both groups, including any unselected duplicate at the
    // source. Keep file order, ignoring the order of clicks.
    let selection = split(raw, w, h, all, table, serials)?;
    let min_col = selection
        .selected
        .iter()
        .map(|o| o.col)
        .min()
        .ok_or("未选择对象")?;
    let min_row = selection.selected.iter().map(|o| o.row).min().unwrap();
    let mut occupied = all.iter().map(|o| (o.col, o.row)).collect::<BTreeSet<_>>();
    let mut serials_used = all.iter().map(|o| o.serial).collect::<BTreeSet<_>>();
    let mut markers = all.iter().map(|o| o.marker).collect::<BTreeSet<_>>();
    let mut temp_serial = u32::MAX;
    let mut temp_marker = u64::MAX;
    let mut expected = all.to_vec();
    let mut targets = Vec::new();
    for o in &selection.selected {
        let col = origin.0 as i32 + (o.col - min_col);
        let row = origin.1 as i32 + (o.row - min_row);
        if col as usize >= w || row as usize >= h {
            return Err("有复制落点在地图外，整组未复制");
        }
        if !occupied.insert((col, row)) {
            return Err("落点已有对象或与同组落点重合，整组未复制");
        }
        // Disposable table-local identifiers. No game ID is allocated.
        loop {
            temp_serial -= 1;
            if serials_used.insert(temp_serial) {
                break;
            }
        }
        loop {
            temp_marker -= 1;
            if markers.insert(temp_marker) {
                break;
            }
        }
        let new = Object {
            serial: temp_serial,
            marker: temp_marker,
            col,
            row,
            ..o.clone()
        };
        targets.push(new.anchor().ok_or("移动对象或图外记录不能复制")?);
        expected.push(new);
    }
    let mut expanded = (expected.len() as u32).to_le_bytes().to_vec();
    for r in &table.records {
        r.append(raw, &mut expanded, 0)?;
    }
    let initial = expanded.len();
    let mut extra_fields = 0;
    let selected = selection
        .selected
        .iter()
        .map(|o| o.serial)
        .collect::<BTreeSet<_>>();
    let source = all
        .iter()
        .zip(&table.records)
        .filter(|(o, _)| selected.contains(&o.serial))
        .collect::<Vec<_>>();
    for ((a, r), b) in source.iter().copied().zip(&expected[all.len()..]) {
        extra_fields += usize::from(r.placement.related != u32::MAX);
        relocate(raw, r, &mut expanded, 0, a, b)?;
    }
    let read = reread(&expanded, w, h, &expected)?;
    let mut restored = (all.len() as u32).to_le_bytes().to_vec();
    for r in &read.records[..all.len()] {
        r.append(&expanded, &mut restored, table.bytes.start)?;
    }
    if restored != raw[table.bytes.clone()]
        || initial != selection.original_bytes
        || expanded.len() != initial + selection.selected_bytes
    {
        return Err("复制期间原对象表发生变化");
    }
    // Verify the copied payload too. Removing the new records alone
    // would not catch an accidental change inside a behaviour or suffix.
    for (((a, r), b), copied) in source
        .into_iter()
        .zip(&expected[all.len()..])
        .zip(&read.records[all.len()..])
    {
        let mut reverted = Vec::new();
        relocate(&expanded, copied, &mut reverted, r.bytes.start, b, a)?;
        if reverted != raw[r.bytes.clone()] {
            return Err("逆向复核复制记录失败");
        }
    }
    Ok(CopyProof {
        targets,
        copied_bytes: expanded.len() - initial,
        table_bytes: expanded.len(),
        total: expected.len(),
        extra_fields,
        preserved: all.len(),
        restored: true,
        selection,
    })
}

pub fn rehearse_copy(raw: &[u8], serials: &[u32], left: usize, top: usize) -> Result<CopyProof> {
    let (map, observation, table) = decode_with_records(raw)?;
    duplicate(
        raw,
        (map.width, map.height),
        &observation.objects,
        &table,
        serials,
        (left, top),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save_objects::{
        object_table,
        tests::{obj, u},
        Cursor,
    };
    #[test]
    fn copy_specific_records_preserving_coincident_originals_and_relative_spacing() {
        let mut data = vec![0; 17];
        u(&mut data, 5);
        obj(&mut data, 1, 30., "portal");
        obj(&mut data, 2, 30., "portal");
        obj(&mut data, 3, 150., "gate");
        obj(&mut data, u32::MAX - 1, 270., "dwarf_ghost");
        obj(&mut data, 5, -30., "frostling_camp");
        let (all, table) = object_table(
            &mut Cursor {
                data: &data,
                pos: 17,
            },
            8,
            8,
        )
        .unwrap();
        let run = |ids: &[u32], x, y| duplicate(&data, (8, 8), &all, &table, ids, (x, y));
        let p = run(&[3, 2], 7, 5).unwrap();
        assert_eq!(p.selection.same_cell_kept, all[..1]);
        assert_eq!(
            p.targets.iter().map(|a| (a.col, a.row)).collect::<Vec<_>>(),
            [(7, 5), (7, 7)]
        );
        assert_eq!(p.total, 7);
        assert_eq!(p.preserved, 5);
        assert!(p.restored);
        assert_eq!(p.table_bytes, p.selection.original_bytes + p.copied_bytes);
        for (ids, x, y) in [
            (vec![1, 2], 4, 4),
            (vec![1, 3], 7, 6),
            (vec![3], 0, 0),
            (vec![1], 0, 4),
            (vec![5], 2, 2),
            (vec![u32::MAX - 1], 1, 1),
            (vec![1, 1], 1, 1),
            (vec![1], usize::MAX, 1),
            (vec![], 0, 0),
            (vec![9], 1, 1),
        ] {
            assert!(run(&ids, x, y).is_err());
        }
    }

    #[test]
    fn configured_world_copies_and_reverts_each_fixed_record() {
        let Ok(paths) = std::env::var("CTW_QUEST_SAVE_FILES") else {
            return;
        };
        let mut totals = [0usize; 7];
        for file in paths
            .split('|')
            .filter(|s| !s.is_empty() && !s.ends_with(".bak"))
        {
            let raw = std::fs::read(file).unwrap();
            let (map, obs, t) = decode_with_records(&raw).unwrap();
            let (w, h) = (map.width, map.height);
            let free = (0..w * h)
                .map(|i| (i % w, i / w))
                .find(|&(x, y)| {
                    obs.objects
                        .iter()
                        .all(|o| o.col != x as i32 || o.row != y as i32)
                })
                .unwrap();
            totals[0] += 1;
            for o in &obs.objects {
                let result = duplicate(&raw, (w, h), &obs.objects, &t, &[o.serial], free);
                if o.anchor().is_none() {
                    assert!(result.is_err());
                    totals[6] += 1;
                    continue;
                }
                let proof = result.unwrap_or_else(|e| panic!("{} #{}: {e}", o.id, o.serial));
                assert_eq!(
                    proof.targets,
                    [Anchor {
                        id: o.id.clone(),
                        col: free.0,
                        row: free.1
                    }]
                );
                assert!(proof.restored);
                assert_eq!(proof.preserved, obs.objects.len());
                assert_eq!(proof.total, proof.preserved + 1);
                assert_eq!(proof.copied_bytes, proof.selection.selected_bytes);
                assert_eq!(proof.selection.selected, [o.clone()]);
                totals[1] += 1;
                totals[2] += proof.copied_bytes;
                totals[3] += proof.selection.selected_behaviours;
                totals[4] += proof.extra_fields;
                totals[5] += proof.selection.same_cell_kept.len();
            }
        }
        eprintln!("object table copies: files, copied, bytes, behaviours, extra fields, shared kept, excluded {totals:?}");
    }
}
