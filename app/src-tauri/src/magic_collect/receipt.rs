//! F042. Compare active ground resources with inventory changes in the
//! same world. A completed cast alone does not prove that items went into stock.
use super::read_u32;
use ctw_game::{valid_runtime_pointer, Game, Item};
use ctw_memory::{LiveProcess, MemorySource, STEAM_27594712};
use serde_json::{json, Value};
use std::collections::BTreeMap;

type Drops = BTreeMap<u32, u32>; // object -> resource ID
const DYNAMIC_ENTITY: u32 = 0xc57ef8;

/// World::dynamic list used by MCollect::CreateCollect. Drop receipts
/// are optional. A changing list must never turn into a reported zero.
pub(crate) fn drops(mem: &impl MemorySource, base: u32, world: u32) -> Option<Drops> {
    if mem.read_build() != Some(STEAM_27594712) {
        return None;
    }
    let address = world.checked_add(0x188)?;
    let header = mem.read(address, 12).ok()?;
    let word = |buf: &[u8], i: usize| u32::from_le_bytes(buf[i..i + 4].try_into().unwrap());
    if header.len() != 12 {
        return None;
    }
    let (start, end, cap) = (word(&header, 0), word(&header, 4), word(&header, 8));
    if (start, end, cap) == (0, 0, 0) {
        return Some(Drops::new());
    }
    if ![start, end, cap]
        .iter()
        .all(|&p| valid_runtime_pointer(p as i32) && p % 4 == 0)
        || end < start
        || cap < end
        || end - start > 4 * 8192
    {
        return None;
    }
    let mut active = Drops::new();
    if end != start {
        let entries = mem.read(start, (end - start) as usize).ok()?;
        if entries.len() != (end - start) as usize {
            return None;
        }
        for raw in entries.chunks_exact(4) {
            let p = word(raw, 0);
            if !valid_runtime_pointer(p as i32) {
                return None;
            }
            let row = mem.read(p, 0x180).ok()?;
            if row.len() != 0x180 {
                return None;
            }
            if word(&row, 0) != base.checked_add(DYNAMIC_ENTITY)?
                || row[0xd4] != 1
                || word(&row, 0x160) != 0
            {
                continue;
            }
            if active.insert(p, word(&row, 0x17c)).is_some() {
                return None;
            }
        }
    }
    if mem.read(address, 12).ok()? != header {
        return None;
    }
    Some(active)
}

// DynamicEntity::CanCollect checks the exploration bit for its own
// transform cell. Never change that bit to manufacture a successful cast.
fn unexplored(mem: &impl MemorySource, world: u32, rows: &Drops) -> Option<usize> {
    if rows.is_empty() {
        return Some(0);
    }
    let layout = ctw_game::read_layout::ReadLayout::for_build(mem.read_build());
    let map = read_u32(mem, world.checked_add(layout.blocks)?)?;
    let size = world.checked_add(layout.size)?;
    let w = read_u32(mem, size)?;
    let h = read_u32(mem, size + 4)?;
    if !valid_runtime_pointer(map as i32)
        || !(1..=1000).contains(&w)
        || !(1..=1000).contains(&h)
        || w * h > 200000
    {
        return None;
    }
    let mut hidden = 0;
    for &obj in rows.keys() {
        let t = read_u32(mem, obj.checked_add(0x28)?)?;
        if !valid_runtime_pointer(t as i32) || read_u32(mem, t + 4) != Some(obj) {
            return None;
        }
        let x = read_u32(mem, t + 0x24)?;
        let y = read_u32(mem, t + 0x28)?;
        if x >= w || y >= h {
            return None;
        }
        let flags = read_u32(
            mem,
            map.checked_add((y * w + x) * super::MAP_CELL_SIZE as u32 + 8)?,
        )?;
        hidden += usize::from(flags & 2 != 0);
    }
    Some(hidden)
}

pub(super) struct Sample {
    ground: Drops,
    stock: BTreeMap<u32, i32>,
    mana: Option<f32>,
}

impl Sample {
    pub(super) fn read(process: &mut LiveProcess, world: u32, inventory: &[Item]) -> Option<Self> {
        let base = process.base;
        let ground = drops(process, base, world)?;
        let stock = inventory
            .iter()
            .map(|item| (item.index as u32, item.qty))
            .collect();
        let mana = Game::new(process, base).read_mana(None).map(|v| v.0);
        Some(Self {
            ground,
            stock,
            mana,
        })
    }

    fn compare(&self, after: &Sample) -> Value {
        let mut removed = BTreeMap::<u32, i32>::new();
        for (&object, &id) in &self.ground {
            if after.ground.get(&object) != Some(&id) {
                *removed.entry(id).or_default() += 1;
            }
        }
        let mut matched = 0;
        let mut missing = 0;
        for (&id, &count) in &removed {
            if let (Some(before), Some(next)) = (self.stock.get(&id), after.stock.get(&id)) {
                matched += next.saturating_sub(*before).clamp(0, count);
            } else {
                missing += count;
            }
        }
        let gone: i32 = removed.values().sum();
        json!({"ground_before":self.ground.len(),"ground_after":after.ground.len(),
            "removed":gone,"matched":matched,"unreadable":missing,
            "mana_before":self.mana,"mana_after":after.mana,
            "effect_confirmed":matched>0 && matched==gone})
    }

    pub(super) fn finish(self, process: &mut LiveProcess, world: u32) -> Option<Value> {
        let base = process.base;
        let inventory = Game::new(process, base).read_items(None).ok()?;
        let after = Self::read(process, world, &inventory)?;
        if read_u32(
            process,
            base + ctw_game::read_layout::ReadLayout::for_build(process.read_only_build()).world,
        ) != Some(world)
        {
            return None;
        }
        let mut result = self.compare(&after);
        result["unexplored"] = json!(unexplored(process, world, &after.ground));
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn count_hidden_leftovers_without_using_distance_or_editing_cells() {
        let mut memory = ctw_memory::MockMemory::new();
        let world = 0x10000;
        let map = 0x20000u32;
        let layout = ctw_game::read_layout::ReadLayout::for_build(None);
        memory.map(world + layout.blocks, map.to_le_bytes().to_vec());
        memory.map(
            world + layout.size,
            [3u32.to_le_bytes(), 1u32.to_le_bytes()].concat(),
        );
        memory.map(map + 8, 2u32.to_le_bytes().to_vec());
        memory.map(map + 40, 0u32.to_le_bytes().to_vec());
        let mut rows = Drops::new();
        for n in 0..2 {
            let obj = 0x40000 + n * 1024;
            let tr = 0x50000u32 + n * 1024;
            memory.map(obj + 0x28, tr.to_le_bytes().to_vec());
            memory.map(tr + 4, obj.to_le_bytes().to_vec());
            memory.map(tr + 0x24, [n.to_le_bytes(), 0u32.to_le_bytes()].concat());
            rows.insert(obj, 3);
        }
        assert_eq!(unexplored(&memory, world, &rows), Some(1));
        assert_eq!(read_u32(&memory, map + 8), Some(2));
        rows.insert(0x60000, 3);
        assert_eq!(unexplored(&memory, world, &rows), None);
    }

    fn sample(rows: &[(u32, u32)], stock: &[(u32, i32)]) -> Sample {
        Sample {
            ground: rows.iter().copied().collect(),
            stock: stock.iter().copied().collect(),
            mana: Some(20.),
        }
    }
    #[test]
    fn matches_only_missing_ground_items_and_increases_of_the_same_resource() {
        let before = sample(&[(10, 1), (11, 1), (20, 2)], &[(1, 1), (2, 3)]);
        let after = sample(&[(20, 2), (21, 3)], &[(1, 3), (2, 40)]);
        let value = before.compare(&after);
        assert_eq!(value["matched"], 2);
        assert_eq!(value["effect_confirmed"], true);
        for stale in [
            sample(&[(20, 2)], &[(1, 2), (2, 40)]),
            sample(&[], &[(3, 80)]),
            sample(&[(10, 1), (11, 1), (20, 2)], &[(1, 8)]),
        ] {
            assert_eq!(before.compare(&stale)["effect_confirmed"], false);
        }
    }
}
