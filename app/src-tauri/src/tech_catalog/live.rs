//! One checked interpretation of a technology lane for display, lookup and
//! confirmation. The 32-bit addresses may be above 2 GiB on a modded world.
use crate::tech_offsets as tech;
use ctw_game::{valid_runtime_pointer, Game};
use ctw_memory::MemorySource;

pub(crate) const MAX_NODES: u32 = 512;

pub(crate) fn lane<M: MemorySource>(game: &Game<M>, owner: u32, group: u32) -> Option<(u32, u32)> {
    if !valid_runtime_pointer(owner as i32) || group >= tech::GROUP_COUNT {
        return None;
    }
    let vector = owner.checked_add(tech::GROUPS + group * tech::GROUP_STRIDE)?;
    let start = game.peek_i32(vector)? as u32;
    let end = game.peek_i32(vector + 4)? as u32;
    if start == 0 && end == 0 {
        return Some((0, 0));
    }
    let span = end.checked_sub(start)?;
    if !valid_runtime_pointer(start as i32)
        || !valid_runtime_pointer(end as i32)
        || span % tech::NODE_SIZE != 0
        || span / tech::NODE_SIZE > MAX_NODES
    {
        return None;
    }
    Some((start, span / tech::NODE_SIZE))
}

fn identifier(bytes: &[u8]) -> Option<&str> {
    let name = std::str::from_utf8(bytes).ok()?;
    if name.is_empty()
        || name.len() > 512
        || !name.chars().any(char::is_alphanumeric)
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':'))
    {
        return None;
    }
    Some(name)
}

pub(crate) fn key<M: MemorySource>(game: &Game<M>, address: u32) -> String {
    let read = || -> Option<String> {
        let at = address.checked_add(tech::NODE_NAME)?;
        let header = game.peek_bytes(at, 24).filter(|b| b.len() == 24)?;
        let word = |offset| u32::from_le_bytes(header[offset..offset + 4].try_into().unwrap());
        let len = word(16) as usize;
        let cap = word(20) as usize;
        if len == 0 && cap == 0 && game.reads.steam.is_none() {
            // Historical inlined and pointer recordings had no string header.
            if let Some(id) = header[..16]
                .iter()
                .position(|&b| b == 0)
                .map(|n| &header[..n])
                .and_then(identifier)
            {
                return Some(id.to_owned());
            }
            let ptr = word(0);
            if !valid_runtime_pointer(ptr as i32) {
                return None;
            }
            let raw = game.peek_bytes(ptr, 80)?;
            return identifier(&raw[..raw.iter().position(|&b| b == 0)?]).map(str::to_owned);
        }
        if len == 0 || len > 512 || len > cap || !(15..=65535).contains(&cap) {
            return None;
        }
        let heap;
        let bytes = if cap == 15 {
            &header[..=len]
        } else {
            let ptr = word(0);
            if !valid_runtime_pointer(ptr as i32) {
                return None;
            }
            heap = game
                .peek_bytes(ptr, len + 1)
                .filter(|b| b.len() == len + 1)?;
            &heap[..]
        };
        identifier(bytes.strip_suffix(&[0])?).map(str::to_owned)
    };
    read().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_memory::MockMemory;
    #[test]
    fn high_reciper_and_long_mod_name_survive_lane_lookup_across_signed_boundary() {
        let mut memory = MockMemory::new();
        let owner = 0x90000100u32;
        let start = 0x7ffff000u32;
        let vector = owner + tech::GROUPS;
        let ptr = 0xc0000100u32;
        let name = "模组:master-tools.v2";
        let mut head = [0; 24];
        head[..4].copy_from_slice(&ptr.to_le_bytes());
        head[16..20].copy_from_slice(&(name.len() as u32).to_le_bytes());
        head[20..].copy_from_slice(&31u32.to_le_bytes());
        let end = start + 100 * tech::NODE_SIZE;
        memory.map(vector, start.to_le_bytes().to_vec());
        memory.map(vector + 4, end.to_le_bytes().to_vec());
        let at = end - tech::NODE_SIZE;
        memory.map(at + tech::NODE_NAME, head.to_vec());
        memory.map(ptr, format!("{name}\0").into_bytes());
        let game = Game::new(&mut memory, 0);
        assert_eq!(lane(&game, owner, 0), Some((start, 100)));
        assert_eq!(key(&game, at), name);
        game.mem.write(ptr + name.len() as u32, b"!").unwrap();
        assert!(key(&game, at).is_empty());
        for last in [
            start - 4,
            end + 1,
            start + (MAX_NODES + 1) * tech::NODE_SIZE,
        ] {
            game.mem.write(vector + 4, &last.to_le_bytes()).unwrap();
            assert_eq!(lane(&game, owner, 0), None);
        }
    }
}
