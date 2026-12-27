//! Active game fauna table for the supported Steam build. Names are read
//! from the manager for this world, never from an arbitrary client address.
use super::super::super::{read_u32, valid_pointer, STEAM_27594712_MONSTERS_MANAGER_RVA};
use ctw_memory::{MemorySource, STEAM_27594712};
use std::collections::BTreeMap;

const WORLD: u32 = 36;
const FAUNA: u32 = 44;
const DEFAULT: u32 = 28;
pub(crate) const WORLD_FIELD: u8 = WORLD as u8;
pub(crate) const FAUNA_DEFAULT: u8 = (FAUNA + DEFAULT) as u8;
const VECTOR: u32 = 32;
const ROW: u32 = 36;
const LIMIT: u32 = 4096;
#[derive(Debug, PartialEq, Eq, Clone)]
pub(crate) struct LiveTable {
    pub name: String,
    pub default: bool,
    pub items: BTreeMap<String, bool>,
    manager: u32,
    world: u32,
    first: u32,
    last: u32,
}

fn text(m: &impl MemorySource, at: u32) -> Option<String> {
    // The game stores a 4-byte name key before the string value.
    let s = at.checked_add(4)?;
    let n = read_u32(m, s.checked_add(16)?)?;
    let cap = read_u32(m, s.checked_add(20)?)?;
    if !(1..=96).contains(&n) || cap < n || cap > 4096 {
        return None;
    }
    let chars = if cap <= 15 {
        s
    } else {
        read_u32(m, s).filter(|p| valid_pointer(*p))?
    };
    chars.checked_add(n)?;
    let name = String::from_utf8(m.read(chars, n as usize).ok()?).ok()?;
    if !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
        return None;
    }
    Some(name)
}

fn boolean(m: &impl MemorySource, a: u32) -> Option<bool> {
    match m.read(a, 1).ok()?.as_slice() {
        [0] => Some(false),
        [1] => Some(true),
        _ => None,
    }
}

impl LiveTable {
    pub fn read(m: &impl MemorySource, base: u32, world: u32) -> Result<Self, String> {
        if m.read_build() != Some(STEAM_27594712) || !valid_pointer(world) {
            return Err("世界或版本不匹配".into());
        }
        let slot = base
            .checked_add(STEAM_27594712_MONSTERS_MANAGER_RVA)
            .ok_or("生物表读取失败")?;
        let manager = read_u32(m, slot)
            .filter(|a| valid_pointer(*a) && a.checked_add(120).is_some())
            .ok_or("未找到活动生物表")?;
        if read_u32(m, manager + WORLD) != Some(world) {
            return Err("生物表与当前世界不匹配".into());
        }
        let fauna = manager + FAUNA;
        let name = text(m, fauna).ok_or("本局生物表名称不可读")?;
        let default = boolean(m, fauna + DEFAULT).ok_or("默认生物设置无效")?;
        let vec = fauna + VECTOR;
        let first = read_u32(m, vec).ok_or("无法读取生物表起点")?;
        let last = read_u32(m, vec + 4).ok_or("无法读取生物表终点")?;
        let end = read_u32(m, vec + 8).ok_or("无法读取生物表范围")?;
        if !(first == 0 && last == 0 && end == 0)
            && (!valid_pointer(first)
                || !valid_pointer(last)
                || !valid_pointer(end)
                || last < first
                || end < last
                || (last - first) % ROW != 0
                || (end - first) % ROW != 0
                || end - first > LIMIT * ROW)
        {
            return Err("生物表范围无效".into());
        }
        if !default && first == last {
            return Err("生物表尚未加载完整".into());
        }
        let mut items = BTreeMap::new();
        for i in 0..((last - first) / ROW) {
            let record = first + i * ROW;
            let id = text(m, record).ok_or_else(|| format!("第 {} 项生物名未核实", i + 1))?;
            let enabled = boolean(m, record + DEFAULT).ok_or("生物开关状态无法核实")?;
            if items.insert(id, enabled).is_some_and(|old| old != enabled) {
                return Err("同名生物状态冲突".into());
            }
        }
        if read_u32(m, slot) != Some(manager)
            || read_u32(m, manager + WORLD) != Some(world)
            || read_u32(m, vec) != Some(first)
            || read_u32(m, vec + 4) != Some(last)
            || read_u32(m, vec + 8) != Some(end)
            || boolean(m, fauna + DEFAULT) != Some(default)
            || text(m, fauna).as_ref() != Some(&name)
        {
            return Err("读取时世界或生物表已变化".into());
        }
        Ok(Self {
            name,
            default,
            items,
            manager,
            world,
            first,
            last,
        })
    }
    pub fn allows(&self, id: &str) -> bool {
        self.items.get(id).copied().unwrap_or(self.default)
    }
}

/// A one-call exception is only meaningful for a name missing from a
/// restrictive template. Explicit per-species exclusions remain in force.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Guest {
    pub(crate) species: super::super::Species,
    pub(crate) manager: u32,
    pub(crate) world: u32,
    first: u32,
    last: u32,
}
impl LiveTable {
    pub(in crate::pets) fn is_guest(&self, id: &str) -> bool {
        !self.default && !self.items.contains_key(id)
    }
    pub(in crate::pets) fn guest(&self, species: super::super::Species) -> Option<Guest> {
        self.is_guest(species.id()).then_some(Guest {
            species,
            manager: self.manager,
            world: self.world,
            first: self.first,
            last: self.last,
        })
    }
}
impl Guest {
    pub(crate) fn verify(&self, p: &ctw_memory::LiveProcess) -> Result<(), String> {
        let now = LiveTable::read(p, p.base, self.world)?;
        if now.guest(self.species) != Some(*self) {
            return Err("当前世界的生物表已变化，已停止此次生成".into());
        }
        Ok(())
    }
    #[cfg(test)]
    pub(crate) fn sample(species: super::super::Species, world: u32) -> Guest {
        Guest {
            species,
            world,
            manager: world + 1024,
            first: 0,
            last: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::Species;
    use super::*;
    use ctw_memory::{MockMemory, Result as MemoryResult};

    const BASE: u32 = 0x400000;
    const OWNER: u32 = 0x200000;
    const MAP: u32 = 0x500000;
    const FIRST: u32 = 0x310000;
    struct Sample(MockMemory);
    impl MemorySource for Sample {
        fn read_build(&self) -> Option<u32> {
            Some(STEAM_27594712)
        }
        fn read(&self, address: u32, n: usize) -> MemoryResult<Vec<u8>> {
            self.0.read(address, n)
        }
        fn write(&mut self, _: u32, _: &[u8]) -> MemoryResult<()> {
            panic!("the catalog reader must not write")
        }
    }
    fn label(m: &mut MockMemory, at: u32, id: &str) {
        let mut data = vec![0u8; 24];
        if id.len() < 16 {
            data[..id.len()].copy_from_slice(id.as_bytes());
        } else {
            data[..4].copy_from_slice(&0x680000u32.to_le_bytes());
            m.map(0x680000, id.as_bytes().to_vec());
        }
        data[16..20].copy_from_slice(&(id.len() as u32).to_le_bytes());
        data[20..24].copy_from_slice(&(id.len().max(15) as u32).to_le_bytes());
        m.map(at + 4, data);
    }
    fn sample(all: bool, name: &str, enabled: u8) -> Sample {
        let mut m = MockMemory::new();
        let header = OWNER + FAUNA;
        for (address, word) in [
            (BASE + STEAM_27594712_MONSTERS_MANAGER_RVA, OWNER),
            (OWNER + WORLD, MAP),
            (header + VECTOR, FIRST),
            (header + VECTOR + 4, FIRST + ROW),
            (header + VECTOR + 8, FIRST + 2 * ROW),
        ] {
            m.map(address, word.to_le_bytes().to_vec());
        }
        label(&mut m, header, "normal");
        label(&mut m, FIRST, name);
        m.map(header + DEFAULT, vec![all as u8]);
        m.map(FIRST + DEFAULT, vec![enabled]);
        Sample(m)
    }
    #[test]
    fn only_missing_names_in_a_restrictive_world_are_guests() {
        let kind = Species::parse("ww_lizard_worker").unwrap();
        for (all, name, val, allowed, guest) in [
            (false, "sheep", 1, false, true),
            (true, "sheep", 1, true, false),
            (true, "ww_lizard_worker", 0, false, false),
            (false, "ww_lizard_worker", 1, true, false),
        ] {
            let s = sample(all, name, val);
            let data = LiveTable::read(&s, BASE, MAP).unwrap();
            assert_eq!(data.name, "normal");
            assert_eq!(data.allows(kind.id()), allowed);
            assert_eq!(data.guest(kind).is_some(), guest);
            assert!(LiveTable::read(&s, BASE, MAP + 4).is_err());
        }
    }
    #[test]
    fn a_damaged_or_empty_restricted_table_never_grants_guests() {
        let end = OWNER + FAUNA + VECTOR + 4;
        assert!(LiveTable::read(&sample(false, "sheep", 2), BASE, MAP).is_err());
        for invalid in [FIRST - 4, FIRST, FIRST + 3, FIRST + 3 * ROW] {
            let mut s = sample(false, "sheep", 1);
            s.0.write(end, &invalid.to_le_bytes()).unwrap();
            assert!(LiveTable::read(&s, BASE, MAP).is_err());
        }
    }
}
