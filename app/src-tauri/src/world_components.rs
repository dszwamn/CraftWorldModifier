//! Resolve the two registered singleton components from the loaded scene.
//! Limit the lookup to its current object list and recheck owner membership.
use ctw_game::Game;
use ctw_memory::{MemorySource, STEAM_27594712};

const MANAGER: u32 = 0xe90548;
const OBJECTS: u32 = 0x18;
const COMPONENTS: u32 = 0x80;

fn pointer(v: u32) -> bool {
    v % 4 == 0 && ctw_game::valid_runtime_pointer(v as i32)
}
fn word(raw: &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(raw.get(..4)?.try_into().ok()?))
}
fn vector(m: &impl MemorySource, head: u32, max: usize) -> Option<Vec<u32>> {
    let raw = m.read(head, 12).ok()?;
    let from = word(&raw)?;
    let end = word(raw.get(4..)?)?;
    let cap = word(raw.get(8..)?)?;
    if end == from {
        return Some(vec![]);
    }
    let bytes = end.checked_sub(from)? as usize;
    if !pointer(from) || !pointer(end) || end > cap || bytes % 4 != 0 || bytes > max * 4 {
        return None;
    }
    let list = m.read(from, bytes).ok()?;
    if list.len() != bytes {
        return None;
    }
    list.chunks_exact(4).map(word).collect()
}

#[derive(Clone, Copy)]
enum Kind {
    Clock,
    Library,
}
fn component(kind: Kind, m: &mut impl MemorySource, base: u32) -> Option<u32> {
    let game = Game::new(m, base);
    if game.reads.steam != Some(STEAM_27594712) {
        return None;
    }
    let slot = base.checked_add(MANAGER)?;
    let manager = game.peek_i32(slot)? as u32;
    if !pointer(manager) {
        return None;
    }
    let head = manager.checked_add(OBJECTS)?;
    let vtable = base.checked_add(match kind {
        Kind::Clock => game.reads.daytime,
        Kind::Library => game.reads.library_types?.0,
    })? as i32;
    let valid = |at| {
        game.peek_i32(at) == Some(vtable)
            && match kind {
                Kind::Clock => game.read_time_state(at).is_some(),
                Kind::Library => game.read_library_levels(at).is_some(),
            }
    };
    let list = vector(game.mem, head, 50000)?;
    let mut found = None;
    for obj in list.iter().copied().filter(|v| pointer(*v)) {
        let Some(parts) = vector(game.mem, obj.checked_add(COMPONENTS)?, 256) else {
            continue;
        };
        for at in parts.into_iter().filter(|v| pointer(*v)) {
            if !valid(at) {
                continue;
            }
            if found.is_some() {
                return None;
            }
            found = Some((obj, at));
        }
    }
    let (owner, address) = found?;
    if game.peek_i32(slot)? as u32 != manager
        || !vector(game.mem, head, 50000)?.contains(&owner)
        || !vector(game.mem, owner.checked_add(COMPONENTS)?, 256)?.contains(&address)
        || !valid(address)
    {
        return None;
    }
    Some(address)
}
pub(super) fn clock(m: &mut impl MemorySource, base: u32) -> Option<u32> {
    component(Kind::Clock, m, base)
}

pub(super) fn library(m: &mut impl MemorySource, base: u32) -> Option<(u32, [i32; 4])> {
    let address = component(Kind::Library, m, base)?;
    let levels = Game::new(m, base).read_library_levels(address)?;
    Some((address, levels))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_memory::{LiveProcess, MockMemory};
    struct Local(MockMemory);
    impl MemorySource for Local {
        fn read_build(&self) -> Option<u32> {
            Some(STEAM_27594712)
        }
        fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
            self.0.read(addr, len)
        }
        fn write(&mut self, _: u32, _: &[u8]) -> ctw_memory::Result<()> {
            panic!("a clock lookup may only read")
        }
    }
    fn vector_fixture(m: &mut MockMemory, head: u32, table: u32, values: &[u32]) {
        let end = table + values.len() as u32 * 4;
        m.map(
            head,
            [table, end, end]
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect(),
        );
        m.map(table, values.iter().flat_map(|v| v.to_le_bytes()).collect());
    }
    #[test]
    fn only_a_unique_clock_in_the_current_scene_is_used() {
        let base = 0x500000;
        let mut m = Local(MockMemory::new());
        let manager = 0x22000000u32;
        let object = manager + 0x2000;
        let clock = manager + 0x4000;
        let other = clock + 0x2000;
        m.0.map(base + MANAGER, manager.to_le_bytes().to_vec());
        vector_fixture(&mut m.0, manager + OBJECTS, manager + 0x1000, &[0, object]);
        vector_fixture(
            &mut m.0,
            object + COMPONENTS,
            manager + 0x3000,
            &[other, clock],
        );
        let tag = base + ctw_game::read_layout::ReadLayout::for_build(Some(STEAM_27594712)).daytime;
        let mut bytes = 123u32.to_le_bytes().to_vec();
        for v in [44f32, 300., 330., 360., 560., 590., 620.] {
            bytes.extend(v.to_le_bytes());
        }
        m.0.map(clock, tag.to_le_bytes().to_vec());
        assert_eq!(super::clock(&mut m, base), None);
        m.0.map(clock + ctw_game::time_offsets::DAY_COUNT, bytes.clone());
        assert_eq!(super::clock(&mut m, base), Some(clock));
        m.0.map(other, tag.to_le_bytes().to_vec());
        m.0.map(other + ctw_game::time_offsets::DAY_COUNT, bytes);
        assert_eq!(super::clock(&mut m, base), None);
        m.0.write(manager + OBJECTS + 4, &(manager + 0x0ffc).to_le_bytes())
            .unwrap();
        assert_eq!(super::clock(&mut m, base), None);
    }
    #[test]
    #[ignore = "Read the actual registered clock and speed without moving either."]
    fn live_clock_cold_and_cached() {
        let mut p = LiveProcess::attach(crate::GAME_EXE).unwrap();
        assert_eq!(p.read_only_build(), Some(STEAM_27594712));
        let start = std::time::Instant::now();
        let (day, speed) = crate::locate_time_objects(&mut p);
        let cold = start.elapsed();
        assert!(day.is_some() && speed.is_some());
        let start = std::time::Instant::now();
        for _ in 0..20 {
            assert_eq!(crate::locate_time_objects(&mut p), (day, speed));
        }
        let warm = start.elapsed() / 20;
        let r = crate::read_time_from(&mut p);
        assert!(r.ok);
        eprintln!("day={:?} cold={cold:?} mean cached={warm:?}", r.day_count);
    }
}
