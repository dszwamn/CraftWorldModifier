//! On a standalone object table only, split out the selected records, read
//! both groups again, then interleave them to reproduce the original bytes.
//! No modified save is constructed. Other sections and opaque behaviours
//! can contain references whose lifetime is not established by this test.
use super::{decode_with_records, object_table, Cursor, Object, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, ops::Range};

pub(super) mod duplicate;

/// Positions come only from the unique transform validated by the decoder.
pub(super) struct Placement {
    pub(super) lighthouse: Option<super::LighthouseAppearance>,
    pub(super) marker_at: usize,
    pub(super) rect_at: usize,
    // A validated world centre is independent of the sprite's visual width.
    pub(super) missing_width: bool,
    pub(super) serial_at: usize,
    pub(super) centre_at: usize,
    pub(super) related: u32,
}

pub(super) struct Record {
    pub(super) placement: Placement,
    pub(super) bytes: Range<usize>,
    pub(super) links: Vec<usize>,
}
pub(super) struct Table {
    pub(super) bytes: Range<usize>,
    pub(super) records: Vec<Record>,
}

#[derive(Debug, Serialize)]
pub struct Rehearsal {
    pub selected: Vec<Object>,
    pub same_cell_kept: Vec<Object>,
    pub original: usize,
    pub kept: usize,
    pub original_bytes: usize,
    pub selected_bytes: usize,
    pub kept_bytes: usize,
    pub selected_behaviours: usize,
    pub verified_links: usize,
    pub table_sha256: String,
    pub restored_sha256: String,
}

impl Record {
    // Only relocate the verified outer end, behaviour boundaries and
    // transform end. Never infer links by scanning opaque bytes for numbers.
    pub(super) fn append(&self, src: &[u8], dst: &mut Vec<u8>, base: usize) -> Result<()> {
        let bad = "对象记录的内部边界无法复核";
        let start = dst.len();
        let original = src.get(self.bytes.clone()).ok_or(bad)?;
        dst.extend_from_slice(original);
        for &at in &self.links {
            let delta = at.checked_sub(self.bytes.start).ok_or(bad)?;
            let word = original.get(delta..delta + 4).ok_or(bad)?;
            let end = u32::from_le_bytes(word.try_into().unwrap()) as usize;
            if end < at + 4 || end > self.bytes.end {
                return Err(bad);
            }
            let relative = end - self.bytes.start;
            let target = base
                .checked_add(start)
                .and_then(|n| n.checked_add(relative))
                .and_then(|v| u32::try_from(v).ok())
                .ok_or(bad)?;
            dst[start + delta..start + delta + 4].copy_from_slice(&target.to_le_bytes());
        }
        Ok(())
    }
}

fn reread(bytes: &[u8], width: usize, height: usize, expected: &[Object]) -> Result<Table> {
    let mut c = Cursor {
        data: bytes,
        pos: 0,
    };
    let (entries, table) = object_table(&mut c, width, height)?;
    if entries != expected || c.pos != bytes.len() {
        return Err("对象重新解析后数量、顺序或内容不一致");
    }
    Ok(table)
}

pub(super) fn split(
    raw: &[u8],
    width: usize,
    height: usize,
    all: &[Object],
    table: &Table,
    serials: &[u32],
) -> Result<Rehearsal> {
    let targets = serials.iter().copied().collect::<BTreeSet<_>>();
    if !(1..=512).contains(&targets.len())
        || targets.len() != serials.len()
        || targets.len() > all.len()
        || table.records.len() != all.len()
    {
        return Err("请选择 1 到 512 条不重复的对象记录");
    }
    let mut selected = Vec::new();
    let mut kept = Vec::new();
    let mut chosen = (targets.len() as u32).to_le_bytes().to_vec();
    let mut remaining = ((all.len() - targets.len()) as u32).to_le_bytes().to_vec();
    let mut selected_behaviours = 0;
    for (o, r) in all.iter().zip(&table.records) {
        if targets.contains(&o.serial) {
            if o.anchor().is_none() {
                return Err("移动对象或图外记录只可查看");
            }
            selected.push(o.clone());
            selected_behaviours += r.links.len() - 2;
            r.append(raw, &mut chosen, 0)?;
        } else {
            kept.push(o.clone());
            r.append(raw, &mut remaining, 0)?;
        }
    }
    if selected.len() != targets.len() {
        return Err("某个对象序号已不在该存档中");
    }
    let selected_table = reread(&chosen, width, height, &selected)?;
    let kept_table = reread(&remaining, width, height, &kept)?;
    let mut a = selected_table.records.iter();
    let mut b = kept_table.records.iter();
    let mut restored = (all.len() as u32).to_le_bytes().to_vec();
    for o in all {
        let (r, src) = if targets.contains(&o.serial) {
            (a.next(), &chosen)
        } else {
            (b.next(), &remaining)
        };
        r.ok_or("还原所需的对象记录不完整")?
            .append(src, &mut restored, table.bytes.start)?;
    }
    let original = &raw[table.bytes.clone()];
    if a.next().is_some() || b.next().is_some() || restored != original {
        return Err("还原后的对象表与原始字节不一致");
    }
    let cells = selected
        .iter()
        .map(|o| (o.col, o.row))
        .collect::<BTreeSet<_>>();
    let same_cell_kept = kept
        .iter()
        .filter(|o| cells.contains(&(o.col, o.row)))
        .cloned()
        .collect();
    Ok(Rehearsal {
        selected,
        same_cell_kept,
        original: all.len(),
        kept: kept.len(),
        original_bytes: original.len(),
        selected_bytes: chosen.len() - 4,
        kept_bytes: remaining.len(),
        selected_behaviours,
        verified_links: table.records.iter().map(|r| r.links.len()).sum(),
        table_sha256: format!("{:x}", Sha256::digest(original)),
        restored_sha256: format!("{:x}", Sha256::digest(&restored)),
    })
}

/// The caller binds the serials to a specific file digest. Never interpret a
/// number from another file as a persistent object handle.
pub fn rehearse(bytes: &[u8], serials: &[u32]) -> Result<Rehearsal> {
    let (map, observation, table) = decode_with_records(bytes)?;
    split(
        bytes,
        map.width,
        map.height,
        &observation.objects,
        &table,
        serials,
    )
}
