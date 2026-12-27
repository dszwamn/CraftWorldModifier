//! Named, typed values in the world's Blackboard behaviour. Only the active
//! part of a cell has a value. The remaining bytes can vary between saves.
use super::{relocation::globals, Cursor, Result};
use std::collections::BTreeSet;

const HEADER: &[u8] = b"\x01\x0b\0\0\0Blackboard\0";
const BAD: &str = "世界状态表的边界、字段或类型无法核对";

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(super) struct Board {
    pub(super) chest: Option<bool>,
    pub(super) event: Option<bool>,
    extra: Option<(usize, u32)>,
}

pub(super) fn read(data: &[u8], links: &[usize]) -> Result<Board> {
    let mut found = links
        .iter()
        .copied()
        .filter(|&i| data.get(i + 4..i + 4 + HEADER.len()) == Some(HEADER));
    let at = found.next().ok_or("存档缺少可识别的世界状态表")?;
    let mut c = Cursor { data, pos: at };
    let end = c.record_end(42)?;
    c.data = &data[..end];
    if found.next().is_some()
        || c.take(HEADER.len())? != HEADER
        || c.name(true, false)? != ""
        || c.name(true, false)? != ""
        || c.take(8)? != [0; 8]
    {
        return Err(BAD);
    }
    let mut board = Board::default();
    let mut keys = BTreeSet::new();
    for _ in 0..c.count(4096)? {
        let name = c.name(false, false)?;
        let tag = c.byte()?;
        let at = c.pos;
        let value = c.take(16)?;
        if !keys.insert(name) || tag > 3 || c.take(5)? != [1, 0, 0, 0, 0] {
            return Err(BAD);
        }
        let flag = || match (tag, value[0]) {
            (1, 0) => Some(false),
            (1, 1) => Some(true),
            _ => None,
        };
        match name {
            "has_pandora_chest" => board.chest = flag(),
            "has_pandora_event" => board.event = flag(),
            "additional_dwarfs" if tag == 2 => {
                let n = u32::from_le_bytes(value[..4].try_into().unwrap());
                if n < 9999 {
                    board.extra = Some((at, n));
                }
            }
            _ => (),
        }
    }
    if c.pos != end {
        return Err(BAD);
    }
    Ok(board)
}

impl globals::ClockAndMana {
    pub fn additional_dwarfs(&self) -> Result<u32> {
        self.board
            .as_ref()
            .map_err(|s| *s)?
            .extra
            .map(|(_, n)| n)
            .ok_or("存档没有明确的额外人口整数，保留原记录")
    }
    /// Never invent an entry or change an untyped cell into an integer.
    pub fn copy_with_additional_dwarfs(&self, raw: &[u8], n: u32) -> Result<Vec<u8>> {
        let current = self.additional_dwarfs()?;
        if n >= 9999 || self != &globals::read_clock_and_mana(raw)? {
            return Err("额外人口越界或存档状态已变化");
        }
        let mut expected = self.clone();
        let (at, value) = expected
            .board
            .as_mut()
            .map_err(|e| *e)?
            .extra
            .as_mut()
            .ok_or(BAD)?;
        if raw.get(*at..*at + 4) != Some(&current.to_le_bytes()[..]) {
            return Err(BAD);
        }
        let mut data = raw.to_vec();
        data[*at..*at + 4].copy_from_slice(&n.to_le_bytes());
        *value = n;
        if globals::read_clock_and_mana(&data)? != expected {
            return Err("额外人口或其他世界字段回读不符");
        }
        Ok(data)
    }
}

#[cfg(test)]
mod tests;
