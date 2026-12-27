//! A saved spawner and an independent chest are different records. Neither
//! the trailing flag nor the time of day is evidence of remaining seconds.
use super::{chronicle, decode_with_records, relocation::globals, Cursor, Object, Result};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Saved {
    pub spawner: bool,
    pub chests: Vec<Object>,
    pub chest_flag: Option<bool>,
    pub event_flag: Option<bool>,
    pub day: u32,
    pub elapsed: f64,
}

fn spawner(data: &[u8], links: &[usize]) -> Result<bool> {
    const HEADER: &[u8] = b"\x01\x14\0\0\0PandoraChestSpawner\0";
    const CONFIG: &[u8] = b"Pandora/PandoraChestSpawner.xml\0";
    let mut matches = links
        .iter()
        .copied()
        .filter(|&at| data.get(at + 4..at + 4 + HEADER.len()) == Some(HEADER));
    let Some(at) = matches.next() else {
        return Ok(false);
    };
    let mut c = Cursor { data, pos: at };
    if matches.next().is_some()
        || c.record_end(85)? != at + 85
        || c.take(HEADER.len())? != HEADER
        || c.number()? as usize != CONFIG.len()
        || c.take(CONFIG.len())? != CONFIG
        || !c.name(true, false)?.is_empty()
        || c.take(8)? != [0; 8]
        || c.byte()? > 1
        || c.take(6)? != [1, 1, 0, 0, 0, 0]
        || c.pos != at + 85
    {
        return Err("潘多拉生成器记录重复或布局未核实");
    }
    Ok(true)
}

pub fn observe(data: &[u8]) -> Result<Saved> {
    observe_with_history(data).map(|(v, _)| v)
}

pub fn observe_with_history(data: &[u8]) -> Result<(Saved, Result<chronicle::Log>)> {
    let (clock, links) = globals::read_clock_with_links(data)?;
    let spawner = spawner(data, &links)?;
    let (_, objects, table) = decode_with_records(data)?;
    let mut chests = vec![];
    for (obj, row) in objects.objects.into_iter().zip(&table.records) {
        let mut count = 0;
        for &at in &row.links[1..row.links.len() - 1] {
            let mut c = Cursor { data, pos: at + 5 };
            if c.name(false, false)? == "PandoraChestBehaviour" {
                count += 1;
            }
        }
        if count != usize::from(obj.id == "pandora_chest") {
            return Err("潘多拉盒类型与存档中的行为记录不匹配");
        }
        if count == 1 {
            chests.push(obj);
        }
    }
    let board = clock.board.ok();
    let history = chronicle::parse(data, &links, clock.day);
    Ok((
        Saved {
            spawner,
            chests,
            chest_flag: board.as_ref().and_then(|b| b.chest),
            event_flag: board.as_ref().and_then(|b| b.event),
            day: clock.day,
            elapsed: f64::from(clock.elapsed),
        },
        history,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ignore_unlinked_text_and_reject_duplicate_or_damaged_spawner() {
        let mut b = Vec::from(85u32.to_le_bytes());
        b.extend_from_slice(b"\x01\x14\0\0\0PandoraChestSpawner\0\x20\0\0\0Pandora/PandoraChestSpawner.xml\0\x01\0\0\0\0");
        b.extend_from_slice(&[0; 8]);
        b.extend_from_slice(&[0, 1, 1, 0, 0, 0, 0]);
        assert_eq!(spawner(&b, &[]), Ok(false));
        assert_eq!(spawner(&b, &[0]), Ok(true));
        assert!(spawner(&b, &[0, 0]).is_err());
        b[78] = 1;
        assert_eq!(spawner(&b, &[0]), Ok(true));
        b[78] = 3;
        assert!(spawner(&b, &[0]).is_err());
        assert!(spawner(&b[..80], &[0]).is_err());
    }
}
