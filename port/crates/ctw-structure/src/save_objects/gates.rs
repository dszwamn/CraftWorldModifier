//! Decode part flags only inside a completely validated, typed object record.
//! The byte after the five parts is an observed group flag. We never infer
//! traversal, a quest result, or ownership from this flag or from inventory.
use super::{decode_with_records, Cursor, Object, Record, Result};
use serde::Serialize;

const SUFFIX: &[u8] = &[0, 0, 0, 128, 191, 1, 0, 0, 0, 0, 0];
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Part {
    pub id: String,
    pub code: u32,
    pub present: bool,
    #[serde(skip)]
    offset: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Gate {
    pub serial: u32,
    pub id: String,
    pub col: i32,
    pub row: i32,
    pub parts: Vec<Part>,
    pub grouped: Option<bool>,
    pub can_project: bool,
    #[serde(skip)]
    group_at: usize,
}

fn flag(c: &mut Cursor<'_>) -> Result<bool> {
    match c.byte()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("传送门部件标记不是已知的 0 或 1"),
    }
}

fn parse(bytes: &[u8], o: &Object, r: &Record) -> Result<Gate> {
    let end = r
        .placement
        .marker_at
        .checked_sub(8)
        .ok_or("传送门记录不完整")?;
    let mut c = Cursor {
        pos: r.bytes.start,
        data: bytes.get(..end).ok_or("部件超出对象边界")?,
    };
    if c.name(false, false)? != o.id || c.number()? as usize != r.bytes.end || c.count(5)? != 5 {
        return Err("传送门记录与五部件布局不匹配");
    }
    let mut parts = Vec::new();
    for i in 1..=5 {
        let id = c.name(false, false)?.to_owned();
        let code = c.number()?;
        if id != format!("{}_block{}", o.id, i)
            || code == 0
            || code == u32::MAX
            || parts.iter().any(|v: &Part| v.code == code)
        {
            return Err("传送门部件名称、次序或编号异常");
        }
        let offset = c.pos;
        parts.push(Part {
            id,
            code,
            present: flag(&mut c)?,
            offset,
        });
    }
    let group_at = c.pos;
    let extra = &c.data[group_at..];
    let known = bytes.starts_with(&0x26du32.to_le_bytes())
        && o.id == "portal"
        && parts
            .iter()
            .enumerate()
            .all(|(i, p)| p.code == 69 + i as u32)
        && extra.len() == 13
        && &extra[2..] == SUFFIX
        && extra[1] <= 1;
    let grouped = if known { Some(flag(&mut c)?) } else { None };
    // Only (0,1) -> (1,1) has a complete counterpart with identical neighbours.
    // 0x276 has two extra bytes. Do not abbreviate or transplant those fields.
    let can_project = known
        && bytes.get(4..8) == Some(&1u32.to_le_bytes()[..])
        && grouped == Some(false)
        && extra[1] == 1
        && parts.iter().all(|p| !p.present);
    Ok(Gate {
        serial: o.serial,
        id: o.id.clone(),
        col: o.col,
        row: o.row,
        parts,
        grouped,
        can_project,
        group_at,
    })
}

pub fn inspect(bytes: &[u8]) -> Result<Vec<Gate>> {
    let (_, obs, table) = decode_with_records(bytes)?;
    obs.objects
        .iter()
        .zip(&table.records)
        .filter(|(o, _)| matches!(o.id.as_str(), "portal" | "primal_portal"))
        .map(|(o, r)| parse(bytes, o, r))
        .collect()
}

/// Produce the observed complete bit pattern only in a new byte buffer.
pub fn project(raw: &[u8], serial: u32) -> Result<(Vec<u8>, Gate)> {
    let (grid, obs, table) = decode_with_records(raw)?;
    let (o, r) = obs
        .objects
        .iter()
        .zip(&table.records)
        .find(|(o, _)| o.serial == serial && o.id == "portal")
        .ok_or("未找到选中的主传送门记录")?;
    let mut gate = parse(raw, o, r)?;
    if !gate.can_project {
        return Err("尚无对应格式和状态的完整部件样本，保留原始记录");
    }
    let mut copy = raw.to_vec();
    let mut offsets = vec![gate.group_at];
    for p in &mut gate.parts {
        offsets.push(p.offset);
        p.present = true;
    }
    for &i in &offsets {
        copy[i] = 1;
    }
    gate.grouped = Some(true);
    gate.can_project = false;
    let (new_grid, new_obs, new_table) = decode_with_records(&copy)?;
    if grid != new_grid
        || new_obs != obs
        || table.bytes != new_table.bytes
        || parse(&copy, o, r)? != gate
    {
        return Err("主门部件、对象、登记或地图回读不一致");
    }
    let mut restored = copy.clone();
    for i in offsets {
        restored[i] = 0;
    }
    if restored != raw {
        return Err("主门部件副本回退不一致");
    }
    Ok((copy, gate))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_six_exact_flags_are_reversible() {
        let Ok(paths) = std::env::var("CTW_QUEST_SAVE_FILES") else {
            return;
        };
        let mut n = [0; 5];
        for path in paths.split('|').filter(|p| !p.is_empty()) {
            let raw = std::fs::read(path).unwrap();
            for gate in inspect(&raw).unwrap() {
                n[0] += 1;
                n[1] += usize::from(gate.parts.iter().all(|p| p.present));
                n[2] += usize::from(gate.parts.iter().all(|p| !p.present));
                n[3] += usize::from(gate.grouped.is_none());
                let out = project(&raw, gate.serial);
                if !gate.can_project {
                    assert!(out.is_err());
                    continue;
                }
                n[4] += 1;
                let (copy, after) = out.unwrap();
                assert_eq!(after.grouped, Some(true));
                assert!(after.parts.iter().all(|p| p.present));
                assert_eq!(raw.iter().zip(&copy).filter(|(a, b)| a != b).count(), 6);
                assert!(project(&copy, gate.serial).is_err());
                for (i, v) in [
                    (gate.parts[0].offset, 2),
                    (gate.parts[1].offset - 4, 69),
                    (gate.group_at, 2),
                ] {
                    let mut bad = raw.clone();
                    bad[i] = v;
                    assert!(inspect(&bad).is_err());
                }
                let mut partial = raw.clone();
                partial[gate.parts[0].offset] = 1;
                assert!(project(&partial, gate.serial).is_err());
                assert!(
                    !inspect(&partial)
                        .unwrap()
                        .iter()
                        .find(|p| p.serial == gate.serial)
                        .unwrap()
                        .can_project
                );
            }
        }
        eprintln!("gate records/complete/empty/unknown-group/projected {n:?}");
    }
}
