//! Insert complete single-cell prototypes into an independent file only.
//! The ordinary rehearsal uses disposable IDs and is never an input here.
use super::{
    drops, health,
    rehearsal::duplicate::relocate,
    removal::World,
    removal_protection, remove_copy, save_map,
    trials::{rect, Target},
    Cursor, Object, Record, Result,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

mod counter;
mod profile;
use counter::Counter;

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub id: String,
    pub source: u32,
    pub serial: u32,
    pub col: usize,
    pub row: usize,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Proof {
    pub first: u32,
    pub next: u32,
    pub rows: Vec<Placed>,
    pub original: usize,
    pub added_bytes: usize,
    pub links: usize,
    pub rooms: usize,
    pub residents: usize,
    pub creatures: usize,
    pub globals: usize,
    pub ground: usize,
    pub quests: usize,
    pub restored_sha256: String,
}

// This is only an exclusion check for new objects. Missing sprite width
// blocks the two touched rows for placement, never for selection or removal.
fn blocked_bounds(raw: &[u8], record: &Record) -> Result<[i32; 4]> {
    if !record.placement.missing_width {
        return rect(raw, record);
    }
    let at = record.placement.rect_at;
    let value = |off: usize| -> Result<f32> {
        Ok(f32::from_le_bytes(
            raw.get(at + off..at + off + 4)
                .ok_or("宝箱显示范围缺失")?
                .try_into()
                .unwrap(),
        ))
    };
    let (t, b) = (value(4)?, value(12)?);
    if !t.is_finite() || !b.is_finite() || b - t != 60.0 {
        return Err("宝箱纵向范围无效");
    }
    Ok([
        i32::MIN,
        (t / 60.).floor() as i32,
        i32::MAX,
        (b / 60.).ceil() as i32 - 1,
    ])
}

fn validate_targets(
    raw: &[u8],
    world: &World,
    inventory_at: usize,
    targets: &[Target],
    counter: &Counter,
) -> Result<(Vec<usize>, usize)> {
    let grid = &world.map;
    let (_, environment) = save_map::decode_environment(raw)?;
    let ground = drops::inspect(raw, inventory_at)?;
    let creatures = health::inspect(raw)?;
    if ground.rows.iter().any(|r| r.serial >= counter.next)
        || creatures.keys().any(|s| *s >= counter.next)
        || creatures.len() != world.tail.creatures
    {
        return Err("地面物品或生物编号无法与世界计数核对");
    }
    let mut occupied = BTreeSet::new();
    for obj in &world.tail.residents {
        occupied.insert((obj.col as i32, obj.row as i32));
    }
    for obj in creatures.values() {
        occupied.insert((obj.entry.col, obj.entry.row));
    }
    for obj in &ground.rows {
        occupied.insert((obj.col, obj.row));
    }
    let indices = world
        .obs
        .objects
        .iter()
        .enumerate()
        .map(|(i, o)| (o.serial, i))
        .collect::<BTreeMap<_, _>>();
    let boxes = world
        .table
        .records
        .iter()
        .map(|r| blocked_bounds(raw, r))
        .collect::<Result<Vec<_>>>()?;
    let mut from = Vec::new();
    let mut selected = BTreeSet::new();
    for t in targets {
        let &idx = indices.get(&t.serial).ok_or("布局来源对象已变化")?;
        let source = &world.obs.objects[idx];
        let record = &world.table.records[idx];
        profile::check(raw, source, record)?;
        if t.col >= grid.width || t.row >= grid.height {
            return Err("布局落点在地图外，未部分另存");
        }
        let (x, y) = (t.col as i32, t.row as i32);
        let cell = t.row * grid.width + t.col;
        let (front, inner) = grid.tiles[cell];
        let origin = source.row as usize * grid.width + source.col as usize;
        if front != u16::MAX
            || (inner != u16::MAX && inner != grid.tiles[origin].1)
            || environment.water[cell] != 0
        {
            return Err("落点有前景、水或与来源不同的内层，请选择空格或同内层的干燥位置");
        }
        if !occupied.insert((x, y))
            || boxes
                .iter()
                .any(|&[l, t, r, b]| l <= x && x <= r && t <= y && y <= b)
        {
            return Err("落点与对象显示范围、居民、生物、地面物品或其他落点重叠");
        }
        from.push(idx);
        selected.insert(t.serial);
    }
    let ids = selected.into_iter().collect::<Vec<_>>();
    if let Some(reason) = removal_protection(raw, &ids)?.values().next() {
        return Err(*reason);
    }
    Ok((from, ground.rows.len()))
}

fn marker(hash: &[u8], t: &Target, serial: u32) -> u64 {
    // A reproducible file-local token for the independent copy. This is
    // explicitly not a claim about the game's random generator.
    let value = Sha256::new()
        .chain_update(b"ctw-placement/1\0")
        .chain_update(hash)
        .chain_update(t.serial.to_le_bytes())
        .chain_update((t.col as u32).to_le_bytes())
        .chain_update((t.row as u32).to_le_bytes())
        .chain_update(serial.to_le_bytes())
        .finalize();
    u64::from_le_bytes(value[..8].try_into().unwrap())
}

pub fn place_copy(raw: &[u8], inventory_at: usize, targets: &[Target]) -> Result<(Vec<u8>, Proof)> {
    if !(1..=512).contains(&targets.len()) {
        return Err("请选择 1 至 512 个独立落点");
    }
    let before = World::read(raw)?;
    let table = &before.table;
    let count = before.obs.objects.len();
    let total = count + targets.len();
    if total > 20_000 {
        return Err("存档对象总数超出限制");
    }
    let counter = Counter::read(raw, &before, inventory_at)?;
    let (from, ground) = validate_targets(raw, &before, inventory_at, targets, &counter)?;
    let next = counter.reserve(raw, targets.len())?;
    let first = counter.next;
    let shift = from
        .iter()
        .map(|&i| table.records[i].bytes.len())
        .sum::<usize>();
    if raw.len() + shift > 64 * 1024 * 1024 {
        return Err("新增对象后世界文件超过 64 MiB");
    }
    let source_digest = Sha256::digest(raw);
    let mut dest = Vec::with_capacity(raw.len() + shift);
    dest.extend_from_slice(&raw[..table.bytes.end]);
    dest[table.bytes.start..table.bytes.start + 4].copy_from_slice(&(total as u32).to_le_bytes());
    let mut rows = Vec::new();
    let mut expected = before.obs.objects.clone();
    for ((&i, t), serial) in from.iter().zip(targets).zip(first..next) {
        let src = &before.obs.objects[i];
        let dst = Object {
            id: src.id.clone(),
            serial,
            marker: marker(&source_digest, t, serial),
            col: t.col as i32,
            row: t.row as i32,
            on_map: true,
        };
        relocate(raw, &table.records[i], &mut dest, 0, src, &dst)?;
        rows.push(Placed {
            id: src.id.clone(),
            source: src.serial,
            serial,
            col: t.col,
            row: t.row,
        });
        expected.push(dst);
    }
    before.tail.append(raw, table.bytes.end, &mut dest)?;
    counter.set(&mut dest, shift, next)?;
    let after = World::read(&dest)?;
    let new_counter = Counter::read(&dest, &after, inventory_at)?;
    counter.verify(&new_counter, next, shift)?;
    if dest.len() != raw.len() + shift
        || after.table.bytes.start != table.bytes.start
        || after.table.bytes.end != table.bytes.end + shift
        || after.map != before.map
        || after.obs.rooms != before.obs.rooms
        || after.obs.objects != expected
        || after.tail.residents != before.tail.residents
    {
        return Err("另存后地图、房间、对象或居民与预期不一致");
    }
    before
        .tail
        .verify_tail(&after.tail, raw.len(), dest.len())?;
    for (j, &i) in from.iter().enumerate() {
        let mut check = Vec::new();
        let src = &table.records[i];
        let added = &after.table.records[count + j];
        let obj = &expected[count + j];
        profile::check(&dest, obj, added)?;
        relocate(&dest, added, &mut check, src.bytes.start, obj, &expected[i])?;
        if check != raw[src.bytes.clone()] {
            return Err("新增记录无法还原为来源对象");
        }
    }
    // Use the independent removal path, including its full-file duplicate
    // and reference checks. Only this inverse proof rolls back both cursors.
    let (mut restored, removed) = remove_copy(&dest, &(first..next).collect::<Vec<_>>())?;
    let folded = Counter::read(&restored, &World::read(&restored)?, inventory_at)?;
    counter.verify(&folded, next, 0)?;
    folded.set(&mut restored, 0, first)?;
    if removed.removed != targets.len() || removed.retained != count || restored != raw {
        return Err("取出新增对象并还原两处编号后，与原档不一致");
    }
    Ok((
        dest,
        Proof {
            first,
            next,
            rows,
            original: count,
            added_bytes: shift,
            links: before.tail.links.len(),
            rooms: before.obs.rooms.len(),
            residents: before.tail.residents.len(),
            ground,
            creatures: before.tail.creatures,
            globals: before.tail.globals,
            quests: before.tail.journal.records.len(),
            restored_sha256: format!("{source_digest:x}"),
        },
    ))
}

/// Remove only a subset of the records appended by a verified placement.
/// A partial removal leaves both serial cursors and every surviving ID intact.
/// Restoring all additions must reproduce the original bytes, not just its size.
pub fn remove_added_copy(
    original: &[u8],
    added: &[u8],
    inventory_at: usize,
    serials: &[u32],
) -> Result<(Vec<u8>, super::RemovalProof)> {
    if serials.is_empty() || serials.len() > 512 || serials.windows(2).any(|s| s[0] >= s[1]) {
        return Err("请选择新增对象，不要重复选择编号");
    }
    let before = World::read(original)?;
    let applied = World::read(added)?;
    let count = before.obs.objects.len();
    let extra = applied
        .obs
        .objects
        .get(count..)
        .ok_or("对象副本没有新增记录")?;
    if extra.is_empty()
        || extra.len() > 512
        || applied.obs.objects[..count] != before.obs.objects
        || applied.map != before.map
        || applied.obs.rooms != before.obs.rooms
        || applied.tail.residents != before.tail.residents
    {
        return Err("来源和新增副本的地图、名单或原有对象不一致");
    }
    let initial = Counter::read(original, &before, inventory_at)?;
    let next = initial.reserve(original, extra.len())?;
    let cursor = Counter::read(added, &applied, inventory_at)?;
    let growth = added
        .len()
        .checked_sub(original.len())
        .ok_or("新增记录长度异常")?;
    initial.verify(&cursor, next, growth)?;
    if !extra.iter().map(|o| o.serial).eq(initial.next..next)
        || serials.iter().any(|s| !(initial.next..next).contains(s))
    {
        return Err("只能移除本次副本新增的对象");
    }
    for (obj, record) in extra.iter().zip(&applied.table.records[count..]) {
        profile::check(added, obj, record)?;
    }
    let (mut kept, proof) = remove_copy(added, serials)?;
    let leftover = World::read(&kept)?;
    let remaining = Counter::read(&kept, &leftover, inventory_at)?;
    let offset = kept
        .len()
        .checked_sub(original.len())
        .ok_or("保留记录长度异常")?;
    initial.verify(&remaining, next, offset)?;
    if proof.removed != serials.len()
        || proof.retained != count + extra.len() - serials.len()
        || !leftover.obs.objects.iter().eq(applied
            .obs
            .objects
            .iter()
            .filter(|o| serials.binary_search(&o.serial).is_err()))
    {
        return Err("移除后的对象名单与所选编号不符");
    }
    if serials.len() == extra.len() {
        remaining.set(&mut kept, 0, initial.next)?;
        if kept != original {
            return Err("移除全部新增对象后未能逐字节还原原件");
        }
    }
    Ok((kept, proof))
}

#[cfg(test)]
mod tests;
