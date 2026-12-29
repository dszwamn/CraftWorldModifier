//! Steam 27594712 only. The world owns the item entities. The manager
//! also tracks unrelated objects, so only compare membership of our rows.
pub(crate) mod encounters;
use super::{
    anchor_cell, object_id_from, object_vector, read_u32, valid_pointer, DESTROYED_OFFSET,
    NAME_OFFSET, X_OFFSET, Y_OFFSET,
};
use crate::special_entities::policy;
use ctw_memory::{MemorySource, STEAM_27594712};
use serde_json::{json, Value};
use std::collections::HashSet;

const MANAGER_SLOT: u32 = 0xe90548;
const GAME_OBJECTS: u32 = 0x18;
const ITEMS: u32 = 0x4a0;
const ITEM_NAME: u32 = 0x64;
const TRANSFORM: usize = 0x28;
const WORLD: usize = 0x6c;
const USING_BUILD_BLOCK: u32 = 0x108;
const ITEM: u32 = 0x164;
const STALE: &str = "独立对象登记或归属已变化，请刷新";
const BAD_ITEM: &str = "当前世界的物品定义不可读或不唯一";
const BAD_LIST: &str = "登记表边界或内容无效";

fn current(p: &impl MemorySource, world: u32) -> Result<(), String> {
    if p.read_build() != Some(STEAM_27594712) || !pointer(world) {
        return Err("当前构建或世界未匹配独立对象登记布局".into());
    }
    Ok(())
}

fn pointer(v: u32) -> bool {
    valid_pointer(v) && v % 4 == 0
}

fn word(bytes: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap())
}

fn block<const N: usize>(p: &impl MemorySource, at: u32) -> Result<[u8; N], String> {
    p.read(at, N)
        .map_err(|e| e.to_string())?
        .try_into()
        .map_err(|_| STALE.into())
}

#[derive(PartialEq, Eq)]
struct Table {
    start: u32,
    entries: Vec<u32>,
}

fn table<const N: usize>(p: &impl MemorySource, at: u32, limit: u32) -> Result<Table, String> {
    let header = block::<N>(p, at)?;
    let (start, end) = (word(&header, 0), word(&header, 4));
    // Only GameObjectManager has a confirmed capacity pointer. For World
    // use the two verified Item* range boundaries at +0x4a0 and +0x4a4.
    let capacity = if N == 12 { word(&header, 8) } else { end };
    if header != [0; N]
        && (!pointer(start)
            || !pointer(end)
            || !pointer(capacity)
            || start > end
            || end > capacity
            || (end - start) / 4 > limit)
    {
        return Err(BAD_LIST.into());
    }
    let len = (end - start) as usize;
    let bytes = if len == 0 {
        Vec::new()
    } else {
        p.read(start, len).map_err(|e| e.to_string())?
    };
    if bytes.len() != len || block::<N>(p, at)? != header {
        return Err(STALE.into());
    }
    let entries = bytes
        .chunks_exact(4)
        .map(|b| word(b, 0))
        .collect::<Vec<_>>();
    if !entries.iter().copied().all(pointer) {
        return Err(BAD_LIST.into());
    }
    Ok(Table { start, entries })
}

fn manager(p: &impl MemorySource, base: u32) -> Result<(u32, Table), String> {
    let slot = base
        .checked_add(MANAGER_SLOT)
        .filter(|_| pointer(base))
        .ok_or(BAD_LIST)?;
    let address = read_u32(p, slot).filter(|&a| pointer(a)).ok_or(BAD_LIST)?;
    let entries = table::<12>(p, address + GAME_OBJECTS, 100_000)?;
    if read_u32(p, slot) != Some(address) {
        return Err(STALE.into());
    }
    Ok((address, entries))
}

// Item::name is an MSVC string on the Item* itself. Resource records and
// their hashes do not establish membership of this definition in the world.
fn item_name(p: &impl MemorySource, item: u32) -> Result<String, String> {
    let s = block::<24>(p, item + ITEM_NAME)?;
    let (len, cap) = (word(&s, 16) as usize, word(&s, 20) as usize);
    if len > 256 || len > cap || !(15..=65535).contains(&cap) {
        return Err(BAD_ITEM.into());
    }
    let heap;
    let text = if cap < 16 {
        &s[..=len]
    } else {
        let addr = word(&s, 0);
        if !valid_pointer(addr) {
            return Err(BAD_ITEM.into());
        }
        heap = p.read(addr, len + 1).map_err(|e| e.to_string())?;
        if heap.len() != len + 1 || block::<24>(p, item + ITEM_NAME)? != s {
            return Err(BAD_ITEM.into());
        }
        &heap[..]
    };
    if text[len] != 0 || text[..len].contains(&0) {
        return Err(BAD_ITEM.into());
    }
    String::from_utf8(text[..len].to_vec()).map_err(|_| BAD_ITEM.into())
}

fn definitions(p: &impl MemorySource, world: u32) -> Result<Table, String> {
    let items = table::<8>(p, world + ITEMS, 4096)?;
    if items.entries.is_empty() {
        return Err(BAD_ITEM.into());
    }
    Ok(items)
}

// Template markers are normalized to lowercase. Resolve only these
// independently checked spellings from items_3, items_6 and items_12.
// Knowing the name never authorizes placement or removal of a fixture.
fn marker_name(name: &str) -> &str {
    match name {
        "Fishborn_statue_01" => "fishborn_statue_01",
        "drilling_machine_02_L" => "drilling_machine_02_l",
        "statue_dwarf_TF_L" => "statue_dwarf_tf_l",
        "statue_dwarf_TF_broken" => "statue_dwarf_tf_broken",
        "dark_elfs_staircase_L" => "dark_elfs_staircase_l",
        "dark_elfs_staircase_R" => "dark_elfs_staircase_r",
        "side_staircase_L" => "side_staircase_l",
        "side_staircase_R" => "side_staircase_r",
        "vip_staircase_L" => "vip_staircase_l",
        "vip_staircase_R" => "vip_staircase_r",
        "Additional_warehouse_hl" => "additional_warehouse_hl",
        "Gate_main" => "gate_main",
        "Gate_Jormund" => "gate_jormund",
        "main_bridge_L" => "main_bridge_l",
        "main_bridge_R" => "main_bridge_r",
        "throne_dwarf_TF" => "throne_dwarf_tf",
        _ => name,
    }
}

/// Read the registry once for a whole palette. A duplicate DLC name
/// affects only its own availability. A changing or unreadable registry
/// cannot be interpreted as a partially available palette.
pub(crate) fn catalog_items<'a>(
    process: &impl MemorySource,
    world: u32,
    ids: impl IntoIterator<Item = &'a str>,
) -> Result<std::collections::BTreeMap<String, Option<u32>>, String> {
    current(process, world)?;
    let wanted: HashSet<&str> = ids.into_iter().collect();
    if wanted.is_empty() || wanted.iter().any(|id| !super::valid_identifier(id)) {
        return Err(BAD_ITEM.into());
    }
    let items = definitions(process, world)?;
    let mut found = std::collections::BTreeMap::new();
    let mut spellings = std::collections::BTreeMap::new();
    for &item in &items.entries {
        let name = item_name(process, item)?;
        let key = if wanted.contains(name.as_str()) {
            name.as_str()
        } else {
            marker_name(&name)
        };
        if wanted.contains(key) {
            found
                .entry(key.to_owned())
                .and_modify(|v| *v = None)
                .or_insert(Some(item));
            spellings.insert(item, name);
        }
    }
    if definitions(process, world)? != items {
        return Err(STALE.into());
    }
    for item in found.values().flatten() {
        if spellings.get(item) != Some(&item_name(process, *item)?) {
            return Err(STALE.into());
        }
    }
    Ok(found)
}

/// For a submitted plan every requested definition has to be unambiguous.
pub(crate) fn registered_items<'a>(
    process: &impl MemorySource,
    world: u32,
    ids: impl IntoIterator<Item = &'a str>,
) -> Result<std::collections::BTreeMap<String, u32>, String> {
    catalog_items(process, world, ids)?
        .into_iter()
        .map(|(id, item)| item.map(|p| (id, p)).ok_or_else(|| BAD_ITEM.to_owned()))
        .collect()
}

/// Look up exactly one native Item* in this world. An unreadable definition
/// cannot be skipped because it might be a second match.
pub(crate) fn registered_item(
    process: &impl MemorySource,
    world: u32,
    id: &str,
) -> Result<Option<u32>, String> {
    Ok(registered_items(process, world, [id])?.get(id).copied())
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Identity {
    transform: u32,
    owner: u32,
    serial: u32,
    cell: (i32, i32),
}

impl Identity {
    fn read(p: &impl MemorySource, transform: u32) -> Result<Self, String> {
        if !pointer(transform) {
            return Err(STALE.into());
        }
        let bytes = block::<0x80>(p, transform)?;
        Ok(Self {
            transform,
            owner: word(&bytes, 4),
            serial: word(&bytes, 0x7c),
            cell: (word(&bytes, 0x24) as i32, word(&bytes, 0x28) as i32),
        })
    }
    fn valid(&self, object: u32) -> bool {
        self.owner == object && !matches!(self.serial, 0 | u32::MAX)
    }
}

type Header = [u8; 0xa8];

fn identity(p: &impl MemorySource, object: u32, world: u32) -> Result<Identity, String> {
    let h: Header = block(p, object)?;
    if word(&h, WORLD) != world || h[DESTROYED_OFFSET as usize] != 0 {
        return Err(STALE.into());
    }
    let tr = Identity::read(p, word(&h, TRANSFORM))?;
    if !tr.valid(object) {
        return Err(STALE.into());
    }
    Ok(tr)
}

/// A missing map row is not a removal receipt. Check the requested address
/// in both containers, without dereferencing it after it has left the world.
pub(crate) fn registered_serial(
    process: &impl MemorySource,
    base: u32,
    world: u32,
    object: u32,
) -> Result<Option<u32>, String> {
    current(process, world)?;
    if !pointer(object) {
        return Err(STALE.into());
    }
    let membership = || -> Result<(u32, bool), String> {
        let (_, bytes) = object_vector(process, world)?;
        if bytes.chunks_exact(4).any(|entry| !pointer(word(entry, 0))) {
            return Err(BAD_LIST.into());
        }
        let (mgr, all) = manager(process, base)?;
        let world_hits = bytes
            .chunks_exact(4)
            .filter(|v| word(v, 0) == object)
            .count();
        let manager_hits = all.entries.iter().filter(|&&v| v == object).count();
        match (world_hits, manager_hits) {
            (0, 0) => Ok((mgr, false)),
            (1, 1) => Ok((mgr, true)),
            _ => Err(STALE.into()),
        }
    };
    let before = membership()?;
    let first = if before.1 {
        Some(identity(process, object, world)?)
    } else {
        None
    };
    if before != membership()? {
        return Err(STALE.into());
    }
    let Some(first) = first else { return Ok(None) };
    let again = identity(process, object, world)?;
    if again.transform != first.transform || again.serial != first.serial {
        return Err(STALE.into());
    }
    Ok(Some(first.serial))
}

#[derive(PartialEq, Eq)]
struct ItemState {
    address: u32,
    name: String,
    using_block: Option<u32>,
    idle: bool,
}

impl ItemState {
    fn read(p: &impl MemorySource, object: u32, items: &HashSet<u32>) -> Option<Self> {
        let address = read_u32(p, object + ITEM)?;
        if !items.contains(&address) {
            return None;
        }
        Some(Self {
            address,
            name: item_name(p, address).ok()?,
            using_block: read_u32(p, object + USING_BUILD_BLOCK),
            idle: crate::special_entities::check_item_lifecycle(p, object, address).is_ok(),
        })
    }
}

pub(super) struct Row {
    header: Header,
    pub(super) id: String,
    identity: Option<Identity>,
    registered: bool,
    item: Option<ItemState>,
}

impl Row {
    fn read(p: &impl MemorySource, object: u32) -> Option<Self> {
        if !pointer(object) {
            return None;
        }
        let header: Header = block(p, object).ok()?;
        let start = NAME_OFFSET as usize;
        let destroyed = header[DESTROYED_OFFSET as usize] != 0;
        Some(Self {
            id: if destroyed {
                String::new()
            } else {
                object_id_from(p, &header[start..start + 32])
            },
            identity: if destroyed {
                None
            } else {
                Identity::read(p, word(&header, TRANSFORM)).ok()
            },
            header,
            registered: false,
            item: None,
        })
    }

    pub(super) fn destroyed(&self) -> bool {
        self.header[DESTROYED_OFFSET as usize] != 0
    }

    pub(super) fn number(&self, offset: u32) -> f32 {
        f32::from_bits(word(&self.header, offset as usize))
    }

    pub(super) fn vtable(&self) -> u32 {
        word(&self.header, 0)
    }

    fn candidate(&self) -> bool {
        policy::known(&self.id) || policy::map_target(&self.id).is_some()
    }

    fn stable_item(&self, dims: crate::MapDimensions) -> bool {
        let (Some(tr), Some(item)) = (self.identity, self.item.as_ref()) else {
            return false;
        };
        let (_, _, cols, rows, width, height) = dims;
        let (cw, ch) = (width / cols as f32, height / rows as f32);
        let (x, y) = (self.number(X_OFFSET), self.number(Y_OFFSET));
        let (col, row) = tr.cell;
        self.registered
            && item.idle
            && item.name == self.id
            && item.using_block == Some(u32::MAX)
            && self.header[0x7a..0x7c] == [0, 0]
            && self.header[0xa6..0xa8] == [0, 0]
            && anchor_cell(x, y, cw, ch, cols, rows) == Some(tr.cell)
            && x == (col as f32 + 0.5) * cw
            && y == (row as f32 + 0.5) * ch
    }

    pub(super) fn extend(&self, entity: &mut Value, dims: crate::MapDimensions, base: u32) {
        let serial = self
            .identity
            .filter(|_| self.registered)
            .map_or(0, |t| t.serial);
        entity["registered"] = json!(self.registered);
        entity["serial"] = json!(serial);
        let stable = self.stable_item(dims);
        let direct = policy::map_target(&self.id);
        let ordinary = stable && direct.is_none() && policy::removable(&self.id);
        let allowed = ordinary
            || (stable
                && direct
                    .is_some_and(|kind| self.vtable().checked_sub(base) == Some(kind.class())));
        entity["removable"] = json!(ordinary);
        entity["map_removable"] = json!(allowed);
        if let Some(role) = direct {
            entity["map_single"] = json!(true);
            entity["map_warning"] = json!(role.warning());
        } else if let Some(rule) = policy::rule(&self.id) {
            entity["map_warning"] = json!(rule.warning);
        }
        if !allowed {
            let reason = if self.id == "home" {
                "主门同时是主仓库，关系到库存和居民到达，已保留。"
            } else if !policy::map_removable(&self.id) {
                "该类型暂不支持单独移除。"
            } else if !self.registered || self.item.is_none() {
                "未核实本局的登记编号与物件定义，请刷新地图。"
            } else if !stable {
                "物件正被使用、绑定方块或位置有变化，暂时无法安全移除。"
            } else {
                "与本版本的物件类型不符，已保留。"
            };
            entity["map_remove_reason"] = json!(reason);
        }
        if self.registered && self.candidate() {
            entity["item_id"] = json!(self.item.as_ref().map(|i| &i.name));
        }
    }
}

fn unique(values: impl IntoIterator<Item = u32>) -> HashSet<u32> {
    let mut once = HashSet::new();
    let mut multiple = HashSet::new();
    for value in values {
        if !once.insert(value) {
            multiple.insert(value);
        }
    }
    once.retain(|value| !multiple.contains(value));
    once
}

// Read just the two compact headers for each world entry, including hidden
// fragments. A filtered record still participates in serial/owner uniqueness.
// Never walk unrelated manager objects or rescan a whole table per entity.
pub(super) fn scan(
    p: &impl MemorySource,
    base: u32,
    world: u32,
    vector: &[u8],
) -> Result<Vec<Option<Row>>, String> {
    current(p, world)?;
    let (mgr, all) = manager(p, base)?;
    let in_manager = unique(all.entries);
    let addresses = vector
        .chunks_exact(4)
        .map(|v| word(v, 0))
        .collect::<Vec<_>>();
    let in_world = unique(addresses.iter().copied());
    let mut rows = addresses
        .iter()
        .map(|&obj| Row::read(p, obj))
        .collect::<Vec<_>>();
    let transforms = unique(rows.iter().flatten().map(|r| word(&r.header, TRANSFORM)));
    let serials = unique(
        rows.iter()
            .flatten()
            .filter_map(|r| r.identity.map(|tr| tr.serial)),
    );
    let need_items = rows.iter().flatten().any(Row::candidate);
    let items = need_items.then(|| definitions(p, world).ok()).flatten();
    // An Item definition can be shared by many eggs. It must never alias
    // a live instance from either registration list.
    let mut item_pointers = unique(items.iter().flat_map(|t| t.entries.iter().copied()));
    item_pointers.retain(|addr| !in_world.contains(addr) && !in_manager.contains(addr));

    for (&object, row) in addresses.iter().zip(&mut rows) {
        let Some(row) = row else { continue };
        let Some(tr) = row.identity else { continue };
        let verified = word(&row.header, WORLD) == world
            && tr.valid(object)
            && in_world.contains(&object)
            && in_manager.contains(&object)
            && transforms.contains(&tr.transform)
            && serials.contains(&tr.serial);
        if verified && row.candidate() {
            row.item = ItemState::read(p, object, &item_pointers);
        }
        // Recheck even a filtered or duplicate ID. A replacement can also
        // invalidate another row's uniqueness while leaving both lists intact.
        let check = Row::read(p, object).ok_or(STALE)?;
        let after = check.identity.ok_or(STALE)?;
        if after.transform != tr.transform || after.serial != tr.serial {
            return Err(STALE.into());
        }
        if !verified
            || word(&check.header, WORLD) != world
            || !after.valid(object)
            || check.vtable() != row.vtable()
            || check.id != row.id
        {
            continue;
        }
        if row.item.is_some()
            && (tr.cell != after.cell
                || row.item != ItemState::read(p, object, &item_pointers)
                || row.header[0x38..0x40] != check.header[0x38..0x40]
                || row.header[0x7a..0x7c] != check.header[0x7a..0x7c]
                || row.header[0xa7] != check.header[0xa7])
        {
            row.item = None;
        }
        row.registered = true;
    }
    if let Some(items) = items {
        if definitions(p, world)? != items {
            return Err(STALE.into());
        }
    }
    let (again, now) = manager(p, base)?;
    let confirmed = unique(now.entries);
    if mgr != again
        || addresses
            .iter()
            .any(|obj| in_manager.contains(obj) != confirmed.contains(obj))
    {
        return Err(STALE.into());
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    const BASE: u32 = 0x400000;
    const SLOT: u32 = BASE + MANAGER_SLOT;
    const W: u32 = SLOT + 0x1000;
    const M: u32 = SLOT + 0x2000;
    const LIST: u32 = SLOT + 0x3000;
    const ALL: u32 = SLOT + 0x3100;
    const DEFS: u32 = SLOT + 0x3200;
    const EGG: u32 = SLOT + 0x4000;
    const CHEST: u32 = SLOT + 0x5000;
    const TR: u32 = SLOT + 0x6000;
    const TR2: u32 = SLOT + 0x7000;
    const A: u32 = SLOT + 0x8000;
    const B: u32 = SLOT + 0x9000;
    const HEAP: u32 = SLOT + 0xa000;
    const DIMS: crate::MapDimensions = (LIST, W, 230, 100, 13800., 6000.);

    struct Sample {
        data: Vec<u8>,
        build: Option<u32>,
        change: Option<(u32, usize, u32)>,
        seen: Cell<usize>,
        manager_reads: Cell<usize>,
        definition_reads: Cell<usize>,
    }
    impl MemorySource for Sample {
        fn read_build(&self) -> Option<u32> {
            self.build
        }
        fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
            let off = addr.wrapping_sub(SLOT) as usize;
            let mut bytes = self
                .data
                .get(off..off + len)
                .ok_or(ctw_memory::MemError::Unmapped { addr, len })?
                .to_vec();
            if addr == ALL {
                self.manager_reads.set(self.manager_reads.get() + 1);
            }
            if addr == DEFS {
                self.definition_reads.set(self.definition_reads.get() + 1);
            }
            if let Some((at, pos, value)) = self.change {
                if at == addr {
                    self.seen.set(self.seen.get() + 1);
                    if self.seen.get() >= 2 {
                        bytes[pos..pos + 4].copy_from_slice(&value.to_le_bytes());
                    }
                }
            }
            Ok(bytes)
        }
        fn write(&mut self, _: u32, _: &[u8]) -> ctw_memory::Result<()> {
            panic!("read-only sample")
        }
    }

    impl Sample {
        fn bytes(&mut self, address: u32, data: &[u8]) {
            let i = (address - SLOT) as usize;
            self.data[i..i + data.len()].copy_from_slice(data);
        }
        fn set(&mut self, address: u32, value: u32) {
            self.bytes(address, &value.to_le_bytes());
        }
        fn name(&mut self, addr: u32, name: &str, heap: bool) {
            let s = addr + ITEM_NAME;
            self.bytes(s, &[0; 24]);
            self.set(s + 16, name.len() as u32);
            self.set(s + 20, if heap { 31 } else { 15 });
            if heap {
                self.set(s, HEAP);
                self.bytes(HEAP, name.as_bytes());
                self.bytes(HEAP + name.len() as u32, &[0]);
            } else {
                self.bytes(s, name.as_bytes());
            }
        }
        fn serial(&self) -> Result<Option<u32>, String> {
            registered_serial(self, BASE, W, EGG)
        }
        fn rows(&self) -> Result<Vec<Value>, String> {
            let (_, v) = object_vector(self, W)?;
            scan(self, BASE, W, &v)?
                .into_iter()
                .map(|row| {
                    let row = row.ok_or(STALE)?;
                    let mut out = json!({"id":row.id});
                    row.extend(&mut out, DIMS, BASE);
                    Ok(out)
                })
                .collect()
        }
    }

    fn sample() -> Sample {
        let mut p = Sample {
            data: vec![0; 0xb000],
            build: Some(STEAM_27594712),
            change: None,
            seen: Cell::new(0),
            manager_reads: Cell::new(0),
            definition_reads: Cell::new(0),
        };
        p.set(SLOT, M);
        for (addr, start) in [
            (W + super::super::WORLD_BEGIN, LIST),
            (M + GAME_OBJECTS, ALL),
            (W + ITEMS, DEFS),
        ] {
            p.set(addr, start);
            p.set(addr + 4, start + 8);
        }
        p.set(M + GAME_OBJECTS + 8, ALL + 16);
        for (i, obj, tr, item, id) in [
            (0, EGG, TR, A, "dragon_egg"),
            (1, CHEST, TR2, B, "scroll_chest"),
        ] {
            p.set(LIST + i * 4, obj);
            p.set(ALL + (1 - i) * 4, obj);
            p.set(DEFS + i * 4, item);
            p.set(obj, BASE + 0x1000 + i * 4);
            p.bytes(obj + NAME_OFFSET, id.as_bytes());
            p.set(obj + TRANSFORM as u32, tr);
            p.set(obj + WORLD as u32, W);
            p.set(obj + ITEM, item);
            p.set(obj + USING_BUILD_BLOCK, u32::MAX);
            p.bytes(obj + 0x78, &[1, 1, 0, 0, 1, 1]);
            p.set(obj + X_OFFSET, (150f32 + 60. * i as f32).to_bits());
            p.set(obj + Y_OFFSET, 90f32.to_bits());
            p.set(obj + 0x40, 60f32.to_bits());
            p.set(obj + 0x44, 60f32.to_bits());
            p.set(tr + 4, obj);
            p.set(tr + 0x24, 2 + i);
            p.set(tr + 0x28, 1);
            p.set(tr + 0x7c, 100 + i);
            p.name(item, id, i == 1);
        }
        p
    }

    #[test]
    fn scene_bodies_use_real_transform_local_coordinates_and_current_owners() {
        for (id, class) in [
            ("kraken", 0xc656ac),
            ("scorpio_sphinx", 0xc7c7d8),
            ("tentacles_weak", 0xc82260),
            ("ww_boss", 0xc8a978),
        ] {
            let mut p = sample();
            p.set(EGG, BASE + class);
            p.bytes(EGG + 16, &[0; 24]);
            p.bytes(EGG + 16, id.as_bytes());
            p.set(EGG + 0xe4, 60f32.to_bits());
            p.set(EGG + 0xe8, 70f32.to_bits());
            p.set(TR + 0x1c, 150f32.to_bits());
            p.set(TR + 0x20, 90f32.to_bits());
            let scene = encounters::read(&p, BASE, DIMS).unwrap();
            assert_eq!(scene.actors.len(), 1, "{id}");
            let a = &scene.actors[0];
            assert_eq!(
                (a.name.as_str(), a.col, a.row, a.serial, a.hp),
                (id, 2, 1, 100, 60.)
            );
            // No fallback to the unused (0,0) cache when local data is inconsistent.
            p.set(TR + 0x24, 5);
            assert!(encounters::read(&p, BASE, DIMS).unwrap().actors.is_empty());
            p.set(TR + 0x24, 2);
            p.set(TR + 4, CHEST);
            let bad = encounters::read(&p, BASE, DIMS).unwrap();
            assert!(!bad.uncertain.is_empty() && bad.actors.is_empty());
            p.set(TR + 4, EGG);
            p.set(EGG + 0xe4, f32::NAN.to_bits());
            assert!(encounters::read(&p, BASE, DIMS).unwrap().actors.is_empty());
            p.set(EGG + 0xe4, 60f32.to_bits());
            p.bytes(
                EGG + 0xf0,
                if id == "kraken" {
                    b"scorpio_sphinx"
                } else {
                    b"kraken"
                },
            );
            assert!(encounters::read(&p, BASE, DIMS).unwrap().actors.is_empty());
        }
    }

    #[test]
    fn scene_checks_ship_tags_membership_and_build() {
        let mut p = sample();
        p.bytes(EGG + 16, b"pirate_ship\0");
        p.set(EGG + 0x40, 120f32.to_bits());
        let sites = encounters::sites(&p, DIMS).unwrap();
        assert!(sites.ship && sites.anchors.contains(&(2, 1)) && sites.anchors.contains(&(1, 1)));
        p.set(CHEST, BASE + 0xc767cc);
        p.set(EGG, BASE + 0xc76508);
        let scene = encounters::read(&p, BASE, DIMS).unwrap();
        assert!(scene.lighthouse && scene.pirates);
        p.change = Some((ALL, 0, EGG));
        assert!(encounters::read(&p, BASE, DIMS).is_err());
        p.build = None;
        assert!(encounters::read(&p, BASE, DIMS).is_err() && encounters::sites(&p, DIMS).is_err());
    }

    #[test]
    fn exact_template_case_differences_require_a_single_native_match() {
        for (original, canonical) in [
            ("Fishborn_statue_01", "fishborn_statue_01"),
            ("drilling_machine_02_L", "drilling_machine_02_l"),
            ("statue_dwarf_TF_L", "statue_dwarf_tf_l"),
            ("statue_dwarf_TF_broken", "statue_dwarf_tf_broken"),
            ("dark_elfs_staircase_L", "dark_elfs_staircase_l"),
            ("dark_elfs_staircase_R", "dark_elfs_staircase_r"),
            ("side_staircase_L", "side_staircase_l"),
            ("side_staircase_R", "side_staircase_r"),
            ("vip_staircase_L", "vip_staircase_l"),
            ("vip_staircase_R", "vip_staircase_r"),
            ("Additional_warehouse_hl", "additional_warehouse_hl"),
            ("Gate_main", "gate_main"),
            ("Gate_Jormund", "gate_jormund"),
            ("main_bridge_L", "main_bridge_l"),
            ("main_bridge_R", "main_bridge_r"),
            ("throne_dwarf_TF", "throne_dwarf_tf"),
        ] {
            let mut p = sample();
            p.name(B, original, original.len() > 15);
            assert_eq!(registered_item(&p, W, canonical).unwrap(), Some(B));
            assert_eq!(registered_item(&p, W, original).unwrap(), Some(B));
            if canonical.len() > 15 {
                // The second valid name must own a different string.
                p.name(A, canonical, true);
                p.set(B + ITEM_NAME, HEAP + 128);
                p.bytes(HEAP + 128, original.as_bytes());
            } else {
                p.name(A, canonical, false);
            }
            assert!(registered_item(&p, W, canonical).is_err());
        }
        let mut p = sample();
        p.name(A, "Dragon_EGG", false);
        assert!(registered_item(&p, W, "dragon_egg").unwrap().is_none());
    }

    #[test]
    fn duplicate_definition_disables_that_name_only() {
        let mut p = sample();
        let alias = SLOT + 0x8100;
        p.name(alias, "dragon_egg", false);
        p.set(DEFS + 8, alias);
        p.set(W + ITEMS + 4, DEFS + 12);
        let palette = catalog_items(&p, W, ["scroll_chest", "dragon_egg", "evil_chest"]).unwrap();
        assert_eq!(palette.len(), 2);
        assert_eq!(palette["scroll_chest"], Some(B));
        assert_eq!(palette["dragon_egg"], None);
        assert!(registered_item(&p, W, "dragon_egg").is_err());
        assert_eq!(registered_item(&p, W, "scroll_chest"), Ok(Some(B)));
        assert!(!palette.contains_key("evil_chest"));
    }

    #[test]
    fn targeted_statues_and_level_gates_need_confirmed_identity_and_class() {
        let roles = crate::special_entities::recruitment::HEROES
            .iter()
            .flat_map(|(_, id)| [id.to_string(), format!("{id}_broken")])
            .chain(["portal", "primal_portal"].map(String::from));
        for id in roles {
            let mut p = sample();
            let name_len = id.len();
            p.name(B, &id, name_len > 15);
            let s = CHEST + NAME_OFFSET;
            p.bytes(s, &[0; 24]);
            if name_len > 15 {
                p.set(s, HEAP);
                p.set(s + 20, 31);
            } else {
                p.bytes(s, id.as_bytes());
                p.set(s + 20, 15);
            }
            p.set(s + 16, name_len as u32);
            let roles = policy::map_target(&id).unwrap();
            let wrong = p.rows().unwrap();
            assert_eq!(wrong[1]["map_removable"], false, "{id}");
            p.set(CHEST, BASE + roles.class());
            let row = &p.rows().unwrap()[1];
            assert_eq!(row["id"], id);
            assert!(policy::removal_allowed(&id, row), "{id} {row}");
            assert_eq!(row["map_single"], true);
            assert_eq!(row["removable"], false);
            assert!(!policy::copyable(&id));
            assert!(row["map_warning"].is_string());
            p.set(CHEST + USING_BUILD_BLOCK, 1);
            assert_eq!(p.rows().unwrap()[1]["map_removable"], false);
            p.set(CHEST + USING_BUILD_BLOCK, u32::MAX);
            p.bytes(CHEST + 0xdc, &[1]);
            assert_eq!(p.rows().unwrap()[1]["map_removable"], false);
            p.bytes(CHEST + 0xdc, &[0]);
            p.set(TR2 + 0x7c, 100);
            assert_eq!(p.rows().unwrap()[1]["map_removable"], false);
        }
        for other in [
            "home",
            "hero_barry",
            "hero_barry_statue_copy",
            "other_statue",
            "my_portal",
            "portal_part1",
        ] {
            assert!(policy::map_target(other).is_none());
            assert!(!policy::map_removable(other));
        }
    }

    #[test]
    fn long_catalog_names_and_protected_world_instances() {
        for &(id, _, _, _, _) in &crate::SPECIAL_ENTITY_DEFINITIONS {
            let mut p = sample();
            p.name(B, id, id.len() > 15);
            let s = CHEST + NAME_OFFSET;
            p.bytes(s, &[0; 24]);
            if id.len() > 15 {
                p.set(s, HEAP);
                p.set(s + 20, 31);
            } else {
                p.bytes(s, id.as_bytes());
                p.set(s + 20, 15);
            }
            p.set(s + 16, id.len() as u32);
            let row = &p.rows().unwrap()[1];
            assert_eq!(row["id"], id, "{id}");
            assert_eq!(row["item_id"], id, "{id}");
            assert_eq!(row["removable"], !matches!(id, "home" | "portal"), "{id}");
        }
    }

    #[test]
    fn current_scan_joins_both_lists_and_only_world_definitions() {
        let p = sample();
        let rows = p.rows().unwrap();
        assert_eq!(p.manager_reads.get(), 2);
        assert_eq!(p.definition_reads.get(), 2);
        for (i, row) in rows.iter().enumerate() {
            assert_eq!(row["registered"], true);
            assert_eq!(row["serial"], 100 + i);
            assert_eq!(row["item_id"], row["id"]);
            assert_eq!(row["removable"], true);
        }
        assert_eq!(p.serial().unwrap(), Some(100));
        assert_eq!(registered_item(&p, W, "dragon_egg").unwrap(), Some(A));
        assert_eq!(registered_item(&p, W, "scroll_chest").unwrap(), Some(B));
        assert_eq!(registered_item(&p, W, "other").unwrap(), None);
    }

    #[test]
    fn absence_needs_two_stable_registries() {
        for (world, manager) in [(true, false), (false, true), (false, false)] {
            let mut p = sample();
            if !world {
                p.set(W + super::super::WORLD_END, LIST);
            }
            if !manager {
                p.set(M + GAME_OBJECTS + 4, ALL + 4);
            }
            if !world && !manager {
                assert_eq!(p.serial().unwrap(), None);
            } else {
                assert!(p.serial().is_err());
            }
        }
        for (at, pos, value) in [
            (ALL, 4, CHEST),
            (LIST, 0, CHEST),
            (TR, 0x7c, 501),
            (SLOT, 0, 0),
        ] {
            let mut p = sample();
            p.change = Some((at, pos, value));
            assert!(p.serial().is_err());
        }
        let mut p = sample();
        p.set(ALL + 4, CHEST);
        p.set(LIST, CHEST);
        p.change = Some((ALL, 4, EGG));
        assert!(p.serial().is_err());
    }

    #[test]
    fn aliases_bad_owners_and_hidden_duplicate_serials_are_not_registered() {
        for (addr, value) in [
            (ALL, EGG),
            (LIST + 4, EGG),
            (EGG + WORLD as u32, W + 16),
            (TR + 4, CHEST),
            (TR + 0x7c, 0),
            (TR + 0x7c, u32::MAX),
            (EGG + 0xa6, 1),
        ] {
            let mut p = sample();
            p.set(addr, value);
            assert!(p.serial().is_err());
            let row = &p.rows().unwrap()[0];
            assert_eq!(row["registered"], false);
            assert_eq!(row["removable"], false);
        }
        for (addr, value) in [(TR2 + 0x7c, 100), (CHEST + TRANSFORM as u32, TR)] {
            let mut p = sample();
            p.bytes(CHEST + NAME_OFFSET, b"r1\0");
            p.set(addr, value);
            let rows = p.rows().unwrap();
            assert_eq!(rows[0]["registered"], false);
            assert_eq!(rows[0]["serial"], 0);
            assert_eq!(rows[1]["registered"], false);
        }
    }

    #[test]
    fn removal_requires_matching_definition_idle_state_and_cell_centre() {
        for (addr, value) in [
            (EGG + ITEM, B),
            (EGG + ITEM, HEAP),
            (EGG + USING_BUILD_BLOCK, 0),
            (EGG + 0xdc, 1),
            (EGG + 0xe0, 1),
            (EGG + 0x160, 1),
            (EGG + 0x1a4, 1),
            (EGG + 0x7a, 1),
            (EGG + 0xa7, 1),
            (TR + 0x24, 3),
            (EGG + X_OFFSET, 151f32.to_bits()),
            (EGG + Y_OFFSET, (-30f32).to_bits()),
            (DEFS + 4, A),
        ] {
            let mut p = sample();
            p.set(addr, value);
            let row = &p.rows().unwrap()[0];
            assert_eq!(row["registered"], true);
            assert_eq!(row["removable"], false, "{addr:x}");
        }
        let mut p = sample();
        p.bytes(CHEST + NAME_OFFSET, b"dragon_egg\0");
        p.set(CHEST + ITEM, A);
        assert!(p.rows().unwrap().iter().all(|r| r["removable"] == true));
    }

    #[test]
    fn same_address_with_a_new_serial_invalidates_the_scan() {
        for at in [TR, TR2] {
            let mut p = sample();
            p.change = Some((at, 0x7c, 300));
            assert!(p.rows().is_err());
        }
        let mut p = sample();
        p.change = Some((EGG + ITEM, 0, B));
        let rows = p.rows().unwrap();
        assert_eq!(rows[0]["registered"], true);
        assert_eq!(rows[0]["removable"], false);
        assert!(rows[0]["item_id"].is_null());
    }

    #[test]
    fn definition_lookup_checks_the_last_of_407_items() {
        let mut p = sample();
        let first = SLOT + 0xb000;
        p.data.resize(0xb000 + 407 * 0x100, 0);
        p.set(W + ITEMS + 4, DEFS + 407 * 4);
        for i in 2..407 {
            let address = first + i * 0x100;
            p.set(DEFS + i * 4, address);
            p.name(address, &format!("item_{i}"), false);
        }
        assert_eq!(registered_item(&p, W, "dragon_egg").unwrap(), Some(A));
        assert_eq!(registered_item(&p, W, "scroll_chest").unwrap(), Some(B));
        p.name(first + 406 * 0x100, "dragon_egg", false);
        assert!(registered_item(&p, W, "dragon_egg").is_err());
    }

    #[test]
    fn definitions_reject_duplicates_stale_strings_and_wrong_builds() {
        let mut p = sample();
        p.name(B, "dragon_egg", true);
        assert!(registered_item(&p, W, "dragon_egg").is_err());
        for (addr, value) in [
            (B + ITEM_NAME + 16, 99),
            (B + ITEM_NAME, 0),
            (W + ITEMS + 4, DEFS + 5),
            (DEFS + 4, A),
        ] {
            let mut p = sample();
            p.set(addr, value);
            assert!(registered_item(&p, W, "dragon_egg").is_err());
        }
        let mut p = sample();
        p.change = Some((DEFS, 0, B));
        assert!(registered_item(&p, W, "dragon_egg").is_err());
        for build in [None, Some(ctw_memory::STEAM_27501645), Some(1)] {
            let mut p = sample();
            p.build = build;
            assert!(registered_item(&p, W, "dragon_egg").is_err());
            assert!(p.serial().is_err());
            assert!(p.rows().is_err());
        }
    }
}

/// The map UI uses the same read-only scene here. Do not request occupancy
/// callbacks or submit game operations while inspecting a running single-player map.
#[test]
#[ignore = "read-only: requires a user-loaded local map"]
fn inspect_map_object_choices_read_only() {
    use ctw_memory::LiveProcess;
    let mut p = LiveProcess::attach(crate::GAME_EXE).unwrap();
    let base = p.base;
    let dims = crate::map_dimensions(&mut p, base).unwrap();
    let data = super::scan_from(&mut p, dims, Some(false), false).unwrap();
    assert_eq!(data["read_only"], true);
    let rows = data["entities"].as_array().unwrap();
    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    let mut diagnostics = Vec::new();
    for r in rows {
        let id = r["id"].as_str().unwrap();
        *counts.entry(id.to_owned()).or_default() += 1;
        if !id.contains("statue") && !id.contains("portal") && !matches!(id, "home" | "lighthouse")
        {
            continue;
        }
        let addr = u32::from_str_radix(&r["address"].as_str().unwrap()[2..], 16).unwrap();
        let it = registered_item(&p, dims.1, id).unwrap_or_default();
        let verified = it.is_some_and(|i| Some(i) == read_u32(&p, addr + ITEM));
        let idle =
            it.is_some_and(|i| crate::special_entities::check_item_lifecycle(&p, addr, i).is_ok());
        if policy::map_target(id).is_some() && r["map_removable"] == true {
            assert!(verified && idle && r["removable"] == false);
            assert!(policy::removal_allowed(id, r));
        }
        assert!(id != "home" || r["map_removable"] == false);
        diagnostics.push(json!({"id":id,"name":r["name"],"slot":r["serial"],
            "cell":[r["col"],r["row"]],"registered_item":verified,"idle":idle,
            "map_allowed":r["map_removable"],"item_id":r["item_id"]}));
    }
    assert!(crate::map_source_unchanged(&mut p, base, dims));
    eprintln!(
        "MAP_OBJECTS_ONLY {}",
        json!({"size":[dims.2,dims.3],"counts":counts,
        "incomplete":[data["transient_failures"].clone(),data["unreadable_objects"].clone()],"examples":diagnostics})
    );
}
