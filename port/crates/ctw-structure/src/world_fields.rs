//! World Blackboard records. This is a typed event dictionary, separate from
//! the library's four skill levels and from per-wave and per-worker counters.
use crate::save_map::MAGICS;
use serde::Serialize;
use std::collections::BTreeMap;
type Result<T> = std::result::Result<T, &'static str>;
const INVALID: &str = "世界事件记录边界或字段不完整";
pub const LIMIT: usize = 1024;
pub type Fields = BTreeMap<String, Field>;

#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Field {
    Unset,
    Boolean(bool),
    Integer(i32),
    Float(f32),
    // No raw pointers, strings or payload bytes of unknown types are exported.
    Unsupported(u32),
}

pub fn decode(tag: u32, raw: &[u8]) -> Result<Field> {
    if raw.len() != 16 {
        return Err(INVALID);
    }
    let n = u32::from_le_bytes(raw[..4].try_into().unwrap());
    match tag {
        0 => Ok(Field::Unset),
        1 if raw[0] <= 1 => Ok(Field::Boolean(raw[0] == 1)),
        2 => Ok(Field::Integer(n as i32)),
        3 if f32::from_bits(n).is_finite() => Ok(Field::Float(f32::from_bits(n))),
        1 | 3 => Err("世界事件字段值无效"),
        other => Ok(Field::Unsupported(other)),
    }
}
pub fn key(raw: &[u8]) -> Result<String> {
    if raw.is_empty()
        || raw.len() > 128
        || !raw
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || b"_-.:/".contains(c))
    {
        return Err("世界事件的字段名无效");
    }
    String::from_utf8(raw.to_vec()).map_err(|_| INVALID)
}

fn word(b: &[u8], at: usize) -> Result<usize> {
    Ok(u32::from_le_bytes(b.get(at..at + 4).ok_or(INVALID)?.try_into().unwrap()) as usize)
}

fn take<'a>(data: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
    let (buf, rest) = data.split_at_checked(n).ok_or(INVALID)?;
    *data = rest;
    Ok(buf)
}
fn string<'a>(data: &mut &'a [u8], max: usize) -> Result<&'a [u8]> {
    let n = word(take(data, 4)?, 0)?;
    if n > max + 1 {
        return Err(INVALID);
    }
    take(data, n)?.strip_suffix(&[0]).ok_or(INVALID)
}
fn table(raw: &[u8], at: usize) -> Result<Fields> {
    let owner = at.checked_sub(96).ok_or(INVALID)?;
    let end = word(raw, at - 9)?;
    let outer = word(raw, owner)?;
    if outer != end.checked_add(20).ok_or(INVALID)?
        || outer > raw.len()
        || word(raw, owner + 4)? != 11
        || raw.get(owner + 8..owner + 19) != Some(b"GameObject\0")
        || word(raw, at - 13)? != 1
        || raw[at - 5] != 1
        || word(raw, at - 4)? != 11
        || raw.get(end..end + 7) != Some(&[1, 1, 0, 1, 0, 0, 0])
        || word(raw, end + 7)? != outer
        || raw[outer - 1] != 0
    {
        return Err(INVALID);
    }
    let mut data = raw.get(at + 11..end).ok_or(INVALID)?;
    if !string(&mut data, 128)?.is_empty()
        || !string(&mut data, 128)?.is_empty()
        || take(&mut data, 8)? != [0; 8]
    {
        return Err(INVALID);
    }
    let count = word(take(&mut data, 4)?, 0)?;
    if count > LIMIT {
        return Err("世界事件字段数量异常");
    }
    let mut rows = Fields::new();
    for _ in 0..count {
        let name = key(string(&mut data, 128)?)?;
        let tag = take(&mut data, 1)?[0] as u32;
        let value = decode(tag, take(&mut data, 16)?)?;
        let _text = string(&mut data, 8192)?;
        if rows.insert(name, value).is_some() {
            return Err("世界事件包含重复字段");
        }
    }
    if !data.is_empty() {
        return Err(INVALID);
    }
    Ok(rows)
}

pub fn parse(raw: &[u8]) -> Result<Fields> {
    if !MAGICS.contains(&(word(raw, 0)? as u32)) || !matches!(word(raw, 4)?, 1 | 2) {
        return Err("此存档版本暂不支持世界事件核对");
    }
    let mut candidates = raw
        .iter()
        .enumerate()
        .filter(|&(i, &b)| b == b'B' && raw[i..].starts_with(b"Blackboard\0"));
    let (pos, _) = candidates.next().ok_or("本份存档没有世界事件记录")?;
    if candidates.next().is_some() {
        return Err("多份世界事件记录，无法确定来源");
    }
    table(raw, pos)
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Change {
    pub key: String,
    pub before: Option<Field>,
    pub after: Option<Field>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Delta {
    pub before: usize,
    pub after: usize,
    pub changes: Vec<Change>,
    // Both sides have the same unknown tag. The payload has not been decoded.
    pub unresolved: usize,
}

pub fn compare(old: &Fields, new: &Fields) -> Delta {
    let mut result = Delta {
        before: old.len(),
        after: new.len(),
        changes: Vec::new(),
        unresolved: 0,
    };
    let keys = old
        .keys()
        .chain(new.keys())
        .collect::<std::collections::BTreeSet<_>>();
    for key in keys {
        let (before, after) = (old.get(key), new.get(key));
        if before != after {
            result.changes.push(Change {
                key: key.clone(),
                before: before.cloned(),
                after: after.cloned(),
            });
        } else if matches!(before, Some(Field::Unsupported(_))) {
            result.unresolved += 1;
        }
    }
    result
}

/// A different format revision is fine if both tables parse. The save's
/// world number must match, but is not sufficient to prove common origin.
pub fn compare_files(before: &[u8], after: &[u8]) -> std::result::Result<Delta, String> {
    let old = parse(before).map_err(|e| format!("原文件 · {e}"))?;
    let new = parse(after).map_err(|e| format!("对照文件 · {e}"))?;
    if before.get(4..8) != after.get(4..8) {
        return Err("两个文件的世界编号不同，无法对照世界事件".into());
    }
    Ok(compare(&old, &new))
}

#[cfg(test)]
mod tests;
