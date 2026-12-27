//! Identity of a recruited Heroes DLC worker. The numeric name index may
//! legitimately be -1. That alone is not sufficient to identify a hero.
use super::{valid_runtime_pointer, Game, MemorySource};

const WORKER_TYPE: u32 = 0xC8BA48;
const CLASS: u32 = 0x5C;
const MAX_SATIETY: u32 = 0x1D4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hero {
    pub id: &'static str,
    pub title: &'static str,
    pub serial: u32,
}

pub const HERO_NAMES: &[(&str, &str)] = &[
    ("hero_barry", "天才发明家：矮迪生"),
    ("hero_dragon_mage", "传奇法师：甘道夫·烧烬"),
    ("hero_frog", "蛙仙人"),
    ("hero_girl_nature", "大地女神"),
    ("hero_magni", "铜须·蛮锤"),
    ("hero_monkey_king", "美猴王孙悟空"),
    ("hero_priestess", "圣骑士"),
    ("hero_scientist", "矮因斯坦"),
    ("hero_skjall", "狼人沃尔夫"),
];

fn identify(id: &str, serial: u32) -> Option<Hero> {
    if matches!(serial, 0 | u32::MAX) {
        return None;
    }
    let &(id, title) = HERO_NAMES.iter().find(|pair| pair.0 == id)?;
    Some(Hero { id, title, serial })
}

impl<M: MemorySource> Game<'_, M> {
    pub fn resident_class(&self, worker: u32) -> Option<(String, u32)> {
        if self.reads.steam != Some(ctw_memory::STEAM_27594712)
            || !valid_runtime_pointer(worker as i32)
        {
            return None;
        }
        let word = |a| self.peek_i32(a).map(|n| n as u32);
        if word(worker)? != self.base.checked_add(WORKER_TYPE)? {
            return None;
        }
        let transform = word(worker.checked_add(0x74)?)?;
        if !valid_runtime_pointer(transform as i32)
            || word(transform.checked_add(4)?)? != worker.checked_add(0x4c)?
        {
            return None;
        }
        let uid = transform.checked_add(0x7c)?;
        let serial = word(uid)?;
        if matches!(serial, 0 | u32::MAX) {
            return None;
        }
        let at = worker.checked_add(CLASS)?;
        let header = self.peek_bytes(at, 24)?;
        let len = u32::from_le_bytes(header.get(16..20)?.try_into().ok()?) as usize;
        let cap = u32::from_le_bytes(header.get(20..24)?.try_into().ok()?) as usize;
        if !(1..=64).contains(&len) || cap < len || !(15..=1023).contains(&cap) {
            return None;
        }
        let heap;
        let name = if cap == 15 {
            header.get(..=len)?
        } else {
            let ptr = u32::from_le_bytes(header.get(..4)?.try_into().ok()?);
            if !valid_runtime_pointer(ptr as i32) {
                return None;
            }
            heap = self.peek_bytes(ptr, len + 1)?;
            heap.get(..=len)?
        };
        if name[len] != 0
            || !name[..len]
                .iter()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
            || self.peek_bytes(at, 24)? != header
            || word(uid)? != serial
            || word(worker.checked_add(0x74)?)? != transform
        {
            return None;
        }
        Some((std::str::from_utf8(&name[..len]).ok()?.to_owned(), serial))
    }
    pub(crate) fn recruited_hero(&self, worker: u32) -> Option<Hero> {
        let (id, n) = self.resident_class(worker)?;
        identify(&id, n)
    }
    pub(crate) fn satiety_limit(&self, worker: u32) -> f32 {
        if self.reads.steam == Some(ctw_memory::STEAM_27594712) {
            if let Some(n) = worker
                .checked_add(MAX_SATIETY)
                .and_then(|a| self.peek_i32(a))
                .filter(|v| (1..=100).contains(v))
            {
                return n as f32;
            }
        }
        10.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_exact_living_hero_roles_have_names() {
        for &(id, title) in HERO_NAMES {
            assert_eq!(identify(id, 12).unwrap().title, title);
            assert!(identify(id, 0).is_none());
            assert!(identify(id, u32::MAX).is_none());
        }
        for invalid in [
            "worker",
            "hero_werewolf",
            "hero_barry_statue",
            "hero_dragon_mag",
            "hero_magni\0",
            "",
        ] {
            assert!(identify(invalid, 42).is_none());
        }
    }
}
