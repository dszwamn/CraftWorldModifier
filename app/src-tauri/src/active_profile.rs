//! Validated current slot for structure receipts, pets and personal skills.
use ctw_memory::{MemorySource, STEAM_27594712};
const CHANGED: &str = "读取时档案已变化，请刷新";
const UNBOUND: &str = "无法确认当前槽位和世界编号";
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Profile {
    addr: u32,
    pub(crate) slot: u32,
    pub(crate) game: u32,
}

impl Profile {
    // GetCurrentSlot is zero-based. The game number is already one-based.
    pub(crate) fn read(p: &impl MemorySource, base: u32) -> Result<Self, String> {
        if p.read_build() != Some(STEAM_27594712) || base == 0 {
            return Err(UNBOUND.into());
        }
        let at = base.checked_add(0xe90ad4).ok_or(UNBOUND)?;
        let pointer = || Some(u32::from_le_bytes(p.read(at, 4).ok()?.try_into().ok()?));
        let addr = pointer()
            .filter(|v| ctw_game::valid_runtime_pointer(*v as i32))
            .ok_or(UNBOUND)?;
        let data = p.read(addr, 24).map_err(|_| UNBOUND)?;
        if data.len() != 24 || pointer() != Some(addr) {
            return Err(CHANGED.into());
        }
        let word = |i: usize| u32::from_le_bytes(data[i..i + 4].try_into().unwrap());
        let slot = word(12);
        let game = word(20);
        if word(0).checked_sub(base) != Some(0xc7878c)
            || word(8).checked_sub(base) != Some(0xc78794)
            || slot >= 999
            || !(1..=4).contains(&game)
        {
            return Err(UNBOUND.into());
        }
        Ok(Self {
            addr,
            slot: slot + 1,
            game,
        })
    }

    /// The durable key covers the game profile, slot, child world and
    /// geometry. game1 stays compatible with the existing Python key.
    pub(crate) fn slot_key(&self, dims: crate::MapDimensions) -> Option<String> {
        let root = std::path::PathBuf::from(std::env::var_os("APPDATA")?);
        if !root.is_absolute() {
            return None;
        }
        let path = root
            .join("dekovir")
            .join("CraftTheWorld")
            .join("saves")
            .join(format!("slot{}", self.slot))
            .join("game1.sav");
        ctw_structure::structure_save_key(dims.2, dims.3, dims.4, dims.5, path.to_str()?)
    }
    pub(crate) fn world_key(&self, dims: crate::MapDimensions) -> Option<String> {
        let key = self.slot_key(dims)?;
        if self.game == 1 {
            return Some(key);
        }
        let s = crate::save_snapshots::digest(format!("{key}/game{}.sav", self.game).as_bytes());
        Some(format!("world-{}", &s[..24]))
    }
}

pub(crate) fn resident_key(p: &mut ctw_memory::LiveProcess, world: &str) -> Option<String> {
    let (base, pid) = (p.base, p.pid);
    let profile = Profile::read(p, base).ok()?;
    let d = crate::map_dimensions(p, base).ok()?;
    if crate::world_session::identity(pid, base, d) != world
        || !crate::map_source_unchanged(p, base, d)
        || profile != Profile::read(p, base).ok()?
    {
        return None;
    }
    profile.world_key(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_shape_is_not_a_slot_and_another_child_world_is_not_game_one() {
        let d = (0, 0, 230, 100, 13800., 6000.);
        let key = |slot, game| {
            Profile {
                addr: 1,
                slot,
                game,
            }
            .world_key(d)
            .unwrap()
        };
        assert_ne!(key(6, 1), key(6, 2));
        assert_ne!(key(6, 3), key(7, 3));
        for game in 1..=4 {
            assert!(crate::history_review::valid_save_key(&key(6, game)));
        }
    }
}
