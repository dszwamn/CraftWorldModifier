//! Explicitly selected disk records only. A template hit or a room rectangle
//! cannot authorize this operation. No change is ever made to an input file.
use super::{
    after_auxiliary_grid, rehearsal, relocation::Layout, save_map, world_records, BTreeSet, Object,
    Observation, Record, Result, SaveMap, Table,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct RemovalProof {
    pub removed: usize,
    pub retained: usize,
    pub same_cell_kept: usize,
    pub removed_bytes: usize,
    pub rewritten_bytes: usize,
    pub relocated_links: usize,
    pub residents: usize,
    pub creatures: usize,
    pub quests: usize,
    pub globals: usize,
    pub rooms: usize,
    pub tiles: usize,
    pub restored_sha256: String,
}

pub(super) struct World {
    pub(super) map: SaveMap,
    pub(super) obs: Observation,
    pub(super) table: Table,
    pub(super) tail: Layout,
}

impl World {
    pub(super) fn read(raw: &[u8]) -> Result<Self> {
        let (map, cells) = save_map::decode_located(raw)?;
        let start = after_auxiliary_grid(&map, cells)?;
        let (obs, table, pos) = world_records(raw, start, map.width, map.height)?;
        let tail = Layout::read(raw, pos, map.width, map.height)?;
        Ok(Self {
            map,
            obs,
            table,
            tail,
        })
    }
}

const RELATED: &str = "对象含有关联字段，暂不移出存档副本";
const SERIAL: &str = "对象序号在其他位置也出现，无法排除引用";
const MARKER: &str = "对象标记非唯一或无效，无法排除引用";

/// Conservative veto only. Unrelated data can contain the same integer.
/// Never infer a link, edit a match, or claim ownership from this search.
fn protected(
    raw: &[u8],
    obs: &[Object],
    records: &[Record],
    wanted: &BTreeSet<u32>,
) -> BTreeMap<u32, &'static str> {
    let mut blocked = BTreeMap::new();
    let mut ids = BTreeMap::new();
    let mut marks = BTreeMap::new();
    let mut prefix = vec![false; 65536];
    for (o, r) in obs
        .iter()
        .zip(records)
        .filter(|(o, _)| wanted.contains(&o.serial))
    {
        if r.placement.related != u32::MAX {
            blocked.insert(o.serial, RELATED);
        } else if matches!(o.marker, 0 | u64::MAX) {
            blocked.insert(o.serial, MARKER);
        } else {
            ids.insert(o.serial, r.placement.serial_at);
            if let Some((other, _)) = marks.insert(o.marker, (o.serial, r.placement.marker_at)) {
                blocked.insert(other, MARKER);
                blocked.insert(o.serial, MARKER);
            }
            prefix[o.serial as u16 as usize] = true;
            prefix[o.marker as u16 as usize] = true;
        }
    }
    if ids.is_empty() {
        return blocked;
    }
    for (at, bytes) in raw.windows(4).enumerate() {
        if !prefix[u16::from_le_bytes([bytes[0], bytes[1]]) as usize] {
            continue;
        }
        let s = u32::from_le_bytes(bytes.try_into().unwrap());
        if ids.get(&s).is_some_and(|&p| p != at) {
            blocked.insert(s, SERIAL);
        }
        if let Some(bytes) = raw.get(at..at + 8) {
            let m = u64::from_le_bytes(bytes.try_into().unwrap());
            if let Some(&(serial, p)) = marks.get(&m) {
                if p != at {
                    blocked.insert(serial, MARKER);
                }
            }
        }
    }
    blocked
}

/// Human-readable reasons for protecting specific file-local records.
/// The writer repeats these checks even if no preview was requested.
pub fn removal_protection(raw: &[u8], serials: &[u32]) -> Result<BTreeMap<u32, &'static str>> {
    let (_, obs, table) = super::decode_with_records(raw)?;
    let wanted = serials.iter().copied().collect::<BTreeSet<_>>();
    if !(1..=512).contains(&wanted.len())
        || serials.len() != wanted.len()
        || obs
            .objects
            .iter()
            .filter(|o| o.anchor().is_some() && wanted.contains(&o.serial))
            .count()
            != wanted.len()
    {
        return Err("请选择不重复的图内固定对象");
    }
    Ok(protected(raw, &obs.objects, &table.records, &wanted))
}

/// Rebuild only the counted object table, then move each validated absolute
/// boundary by the exact distance that its owner moved. The inverse uses
/// original bytes only for the removed records, never for the surviving ones.
pub fn remove_copy(raw: &[u8], serials: &[u32]) -> Result<(Vec<u8>, RemovalProof)> {
    let before = World::read(raw)?;
    let table = &before.table;
    let objects = &before.obs.objects;
    let selection = rehearsal::split(
        raw,
        before.map.width,
        before.map.height,
        objects,
        table,
        serials,
    )?;
    let wanted = serials.iter().copied().collect::<BTreeSet<_>>();
    let blocked = protected(raw, objects, &table.records, &wanted);
    if let Some(reason) = blocked.values().next() {
        return Err(*reason);
    }
    let start = table.bytes.start;
    let mut copy = raw[..start].to_vec();
    copy.extend_from_slice(&(selection.kept as u32).to_le_bytes());
    // Count changed count/link bytes at corresponding record-relative
    // positions. A shifted but otherwise identical suffix is not an edit.
    let changed = |old: &[u8], new: &[u8]| -> Result<usize> {
        if old.len() != new.len() {
            return Err("保留的记录长度变化");
        }
        Ok(old.iter().zip(new).filter(|(a, b)| a != b).count())
    };
    let mut rewritten_bytes = changed(&raw[start..start + 4], &copy[start..])?;
    let mut expected = Vec::with_capacity(selection.kept);
    let mut relocated_links = before.tail.links.len();
    for (o, r) in objects.iter().zip(&table.records) {
        if wanted.contains(&o.serial) {
            continue;
        }
        if r.bytes.start != copy.len() {
            relocated_links += r.links.len();
        }
        let offset = copy.len();
        r.append(raw, &mut copy, 0)?;
        rewritten_bytes += changed(&raw[r.bytes.clone()], &copy[offset..])?;
        expected.push(o.clone());
    }
    let offset = copy.len();
    before.tail.append(raw, table.bytes.end, &mut copy)?;
    rewritten_bytes += changed(&raw[table.bytes.end..], &copy[offset..])?;
    let after = World::read(&copy)?;
    if copy.len() + selection.selected_bytes != raw.len()
        || after.table.bytes.start != start
        || after.map != before.map
        || after.obs.rooms != before.obs.rooms
        || after.obs.objects != expected
        || before.tail.residents != after.tail.residents
    {
        return Err("移除后地图、登记、居民或未选择对象发生异常变化");
    }
    before
        .tail
        .verify_tail(&after.tail, raw.len(), copy.len())?;
    let mut restored = copy[..start].to_vec();
    restored.extend_from_slice(&(objects.len() as u32).to_le_bytes());
    let mut others = after.table.records.iter();
    for (o, r) in objects.iter().zip(&table.records) {
        if wanted.contains(&o.serial) {
            r.append(raw, &mut restored, 0)?;
        } else {
            others
                .next()
                .ok_or("存档副本缺少保留记录")?
                .append(&copy, &mut restored, 0)?;
        }
    }
    after
        .tail
        .append(&copy, after.table.bytes.end, &mut restored)?;
    if others.next().is_some() || restored != raw {
        return Err("对象整档副本逐字节回退失败");
    }
    let proof = RemovalProof {
        removed: selection.selected.len(),
        retained: selection.kept,
        same_cell_kept: selection.same_cell_kept.len(),
        removed_bytes: selection.selected_bytes,
        rewritten_bytes,
        relocated_links,
        residents: before.tail.residents.len(),
        creatures: before.tail.creatures,
        quests: before.tail.journal.records.len(),
        globals: before.tail.globals,
        rooms: before.obs.rooms.len(),
        tiles: before.map.tiles.len(),
        restored_sha256: format!("{:x}", Sha256::digest(&restored)),
    };
    Ok((copy, proof))
}

#[cfg(test)]
mod tests;

/// Checked result for an already reviewed combination of grid, technology,
/// inventory and residents. This is not a general decoder for foreign files.
pub struct ProjectRemoval {
    pub bytes: Vec<u8>,
    pub map: (SaveMap, save_map::Environment),
    pub remaining: Observation,
    pub proof: RemovalProof,
}

/// Temporarily restore the original tile data so that the ordinary, strict
/// decoder can find the object table even if a material's count fell to zero.
/// The grid is before all records whose length may have changed. Reapply it
/// only after the exact same dictionary and record positions are verified.
pub fn remove_from_project(
    original: &[u8],
    merged: &[u8],
    serials: &[u32],
) -> Result<ProjectRemoval> {
    if let Some(reason) = removal_protection(original, serials)?.values().next() {
        return Err(*reason);
    }
    let (grid, start) = save_map::decode_located(original)?;
    let cells = start..start + grid.tiles.len() * super::CELL;
    let overlay = merged.get(cells.clone()).ok_or("整合存档网格截断")?;
    if original[..8] != merged[..8]
        || original[cells.clone()]
            .chunks_exact(super::CELL)
            .zip(overlay.chunks_exact(super::CELL))
            .any(|(a, b)| a[4..6] != b[4..6] || a[7..10] != b[7..10] || a[11..] != b[11..])
    {
        return Err("对象整合时遇到未知图层或存档版本变化");
    }
    let mut base = merged.to_vec();
    base[cells.clone()].copy_from_slice(&original[cells.clone()]);
    let (before, at) = save_map::decode_located(&base)?;
    if before != grid || at != start || super::decode(&base)?.1 != super::decode(original)?.1 {
        return Err("整合前对象、登记、字典或网格位置与来源不一致");
    }
    let map = save_map::decode_copy_environment(&base, merged)?;
    let (short, mut proof) = remove_copy(&base, serials)?;
    if short.get(cells.clone()) != original.get(cells.clone())
        || save_map::decode_located(&short)? != (grid, start)
    {
        return Err("整合后原始地图的位置发生变化");
    }
    let mut bytes = short.clone();
    bytes[cells.clone()].copy_from_slice(overlay);
    if save_map::decode_copy_environment(&short, &bytes)? != map {
        return Err("取出勾选记录后预览图层变化");
    }
    let remaining = super::decode_derived(&short, &bytes)?;
    if remaining != super::decode(&short)?.1 {
        return Err("重放地图后独立记录不一致");
    }
    // remove_copy has already inverted its record and tail steps into base.
    // Invert the two grid exchanges separately, without relaxing the decoder.
    base[cells.clone()].copy_from_slice(&bytes[cells.clone()]);
    if base != merged {
        return Err("整合对象前的地图回退不完整");
    }
    proof.restored_sha256 = format!("{:x}", Sha256::digest(&base));
    Ok(ProjectRemoval {
        bytes,
        map,
        remaining,
        proof,
    })
}
