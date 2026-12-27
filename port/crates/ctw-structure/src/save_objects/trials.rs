//! Isolated, whole-file rehearsal. Never expose a modified byte buffer or
//! the throwaway identifiers. Objects in a real world have additional state
//! and identity allocation requirements that this exercise cannot establish.
use super::{rehearsal::duplicate::relocate, removal::World, Record, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
pub struct Target {
    pub serial: u32,
    pub col: usize,
    pub row: usize,
}

#[derive(Debug, Serialize)]
pub struct Proof {
    pub original: usize,
    pub inserted: usize,
    pub inserted_bytes: usize,
    pub restored_sha256: String,
    pub links: usize,
    pub residents: usize,
    pub rooms: usize,
    pub tiles: usize,
    pub creatures: usize,
    pub quests: usize,
    pub globals: usize,
    pub linked: usize,
    pub positions: Vec<Position>,
}

#[derive(Debug, Serialize)]
pub struct Position {
    pub serial: u32,
    pub col: usize,
    pub row: usize,
    pub rect: [i32; 4],
    pub clipped: bool,
    pub other_anchors: usize,
    pub same_batch: usize,
    pub front: usize,
    pub inner: usize,
}

// The serialized transform is a visual rectangle, not a collision shape.
// AABB intersections are hints. No selection/removal ever uses this box.
pub(super) fn rect(raw: &[u8], r: &Record) -> Result<[i32; 4]> {
    let mut out = [0; 4];
    let at = r.placement.rect_at;
    for (i, c) in raw
        .get(at..at + 16)
        .ok_or("缺少对象边界")?
        .chunks_exact(4)
        .enumerate()
    {
        let f = f32::from_le_bytes(c.try_into().unwrap()) / 60.;
        if !f.is_finite() || f.abs() > 4096. {
            return Err("对象显示范围无法核对");
        }
        out[i] = if i < 2 { f.floor() } else { f.ceil() - 1. } as i32;
    }
    if out[0] > out[2] || out[1] > out[3] {
        return Err("对象显示范围异常");
    }
    Ok(out)
}

fn positions(
    before: &World,
    after: &World,
    shadow: &[u8],
    targets: &[Target],
) -> Result<Vec<Position>> {
    let grid = &before.map;
    let mut list = Vec::new();
    let mut budget = 4_000_000usize;
    let mut anchors = BTreeMap::<(i32, i32), usize>::new();
    for o in &before.obs.objects {
        if o.on_map {
            *anchors.entry((o.col, o.row)).or_default() += 1;
        }
    }
    let first = before.obs.objects.len();
    for (v, record) in targets.iter().zip(&after.table.records[first..]) {
        let [l, t, r, b] = rect(shadow, record)?;
        let w = grid.width as i32;
        let h = grid.height as i32;
        let mut p = Position {
            serial: v.serial,
            col: v.col,
            row: v.row,
            rect: [l, t, r, b],
            clipped: l < 0 || t < 0 || r >= w || b >= h,
            other_anchors: 0,
            same_batch: 0,
            front: 0,
            inner: 0,
        };
        for y in t.max(0)..=b.min(h - 1) {
            for x in l.max(0)..=r.min(w - 1) {
                budget = budget
                    .checked_sub(1)
                    .ok_or("对象显示范围过大，请减少数量")?;
                p.other_anchors += anchors.get(&(x, y)).copied().unwrap_or_default();
                let (a, b) = grid.tiles[y as usize * grid.width + x as usize];
                p.front += usize::from(a != u16::MAX);
                p.inner += usize::from(b != u16::MAX);
            }
        }
        list.push(p);
    }
    for i in 0..list.len() {
        let [l, t, r, b] = list[i].rect;
        for j in 0..i {
            let [x, y, a, z] = list[j].rect;
            if l <= a && x <= r && t <= z && y <= b {
                list[i].same_batch += 1;
                list[j].same_batch += 1;
            }
        }
    }
    Ok(list)
}

/// 'serial' identifies one exact source record in raw. Repeated sources
/// are permitted for a batch. Original slots and new anchors must be disjoint.
pub fn rehearse(raw: &[u8], targets: &[Target]) -> Result<Proof> {
    if !(1..=512).contains(&targets.len()) {
        return Err("请选择 1 到 512 个落点");
    }
    let before = World::read(raw)?;
    let table = &before.table;
    let objects = &before.obs.objects;
    let total = objects.len() + targets.len();
    if total > 20000 {
        return Err("对象记录数量超出范围");
    }
    let sources = objects
        .iter()
        .enumerate()
        .map(|(i, o)| (o.serial, i))
        .collect::<BTreeMap<_, _>>();
    let mut ids = sources.keys().copied().collect::<BTreeSet<_>>();
    let mut marks = objects.iter().map(|o| o.marker).collect::<BTreeSet<_>>();
    let mut occupied = objects
        .iter()
        .map(|o| (o.col, o.row))
        .collect::<BTreeSet<_>>();
    let mut used = Vec::new();
    let mut len = raw.len();
    for t in targets {
        let &i = sources.get(&t.serial).ok_or("来源对象已变化")?;
        if t.col >= before.map.width || t.row >= before.map.height || objects[i].anchor().is_none()
        {
            return Err("来源不是固定记录或新落点越界");
        }
        if !occupied.insert((t.col as i32, t.row as i32)) {
            return Err("同组落点重合或已有对象，未部分复制");
        }
        len = len
            .checked_add(table.records[i].bytes.len())
            .filter(|&n| n <= 64 * 1024 * 1024)
            .ok_or("临时文件将超出大小限制")?;
        used.push(i);
    }
    let (mut serial, mut marker) = (u32::MAX, u64::MAX);
    let mut shadow = Vec::with_capacity(len);
    shadow.extend_from_slice(&raw[..table.bytes.end]);
    shadow[table.bytes.start..table.bytes.start + 4].copy_from_slice(&(total as u32).to_le_bytes());
    let mut expected = objects.clone();
    let mut linked = 0;
    for (&i, t) in used.iter().zip(targets) {
        let r = &table.records[i];
        let src = &objects[i];
        loop {
            serial -= 1;
            if ids.insert(serial) {
                break;
            }
        }
        loop {
            marker -= 1;
            if marks.insert(marker) {
                break;
            }
        }
        let mut dst = src.clone();
        dst.col = t.col as i32;
        dst.row = t.row as i32;
        dst.serial = serial;
        dst.marker = marker;
        linked += usize::from(r.placement.related != u32::MAX);
        relocate(raw, r, &mut shadow, 0, src, &dst)?;
        expected.push(dst);
    }
    before.tail.append(raw, table.bytes.end, &mut shadow)?;
    let after = World::read(&shadow)?;
    let n = objects.len();
    if shadow.len() != len
        || before.map != after.map
        || before.obs.rooms != after.obs.rooms
        || after.obs.objects != expected
        || before.tail.residents != after.tail.residents
        || table.bytes.start != after.table.bytes.start
        || table.bytes.end + len - raw.len() != after.table.bytes.end
    {
        return Err("整档重读时原有对象、地图、居民或房间发生变化");
    }
    before
        .tail
        .verify_tail(&after.tail, raw.len(), shadow.len())?;
    for (j, &i) in used.iter().enumerate() {
        let r = &table.records[i];
        let mut reverted = Vec::new();
        relocate(
            &shadow,
            &after.table.records[n + j],
            &mut reverted,
            r.bytes.start,
            &expected[n + j],
            &objects[i],
        )?;
        if reverted != raw[r.bytes.clone()] {
            return Err("新记录反向复核失败");
        }
    }
    let mut restored = shadow[..table.bytes.end].to_vec();
    restored[table.bytes.start..table.bytes.start + 4].copy_from_slice(&(n as u32).to_le_bytes());
    after
        .tail
        .append(&shadow, after.table.bytes.end, &mut restored)?;
    if restored != raw {
        return Err("整档复制演练回退未通过");
    }
    let positions = positions(&before, &after, &shadow, targets)?;
    Ok(Proof {
        original: n,
        inserted: targets.len(),
        inserted_bytes: len - raw.len(),
        restored_sha256: format!("{:x}", Sha256::digest(&restored)),
        links: before.tail.links.len(),
        residents: before.tail.residents.len(),
        rooms: before.obs.rooms.len(),
        tiles: before.map.tiles.len(),
        creatures: before.tail.creatures,
        quests: before.tail.journal.records.len(),
        globals: before.tail.globals,
        linked,
        positions,
    })
}

#[cfg(test)]
mod tests;
