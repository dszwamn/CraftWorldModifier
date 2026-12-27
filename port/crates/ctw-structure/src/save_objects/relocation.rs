//! Length-changing edits are restricted to copies whose downstream record
//! boundaries can all be re-derived. Collect links from their typed owners,
//! never by replacing integers that merely look like offsets.
use super::{residents, Cursor, Result};
use crate::{quest_log, save_map, world_fields};

mod creatures;
pub mod drops;
pub(super) mod globals;
pub mod health;
pub mod inhabitants;

pub(super) struct Layout {
    pub residents: Vec<residents::Resident>,
    pub creatures: usize,
    pub globals: usize,
    pub allocation: globals::Allocation,
    pub journal: quest_log::Journal,
    pub fields: world_fields::Fields,
    pub links: Vec<usize>,
}

impl Layout {
    pub fn read(data: &[u8], start: usize, w: usize, h: usize) -> Result<Self> {
        let recent = save_map::is_recent_magic(data);
        let (residents, pos, mut links) = residents::located(data, start, w, h, recent)?;
        let mut c = Cursor { data, pos };
        let creatures = creatures::read(&mut c, &mut links)?;
        let (journal, range, requirements) = quest_log::located(data)?;
        if c.pos > range.start || range.start - c.pos > 4 * 1024 * 1024 {
            return Err("生物表和任务表的顺序或间距无法核对");
        }
        links.extend(requirements);
        c.pos = range.end;
        let (globals, allocation) = globals::read(&mut c, &mut links)?;
        let fields = world_fields::parse(data)?;
        if c.pos != data.len() || links.windows(2).any(|w| w[0] + 4 > w[1]) {
            return Err("存档结尾或记录边界有重叠");
        }
        Ok(Self {
            residents,
            creatures,
            globals,
            allocation,
            journal,
            fields,
            links,
        })
    }

    /// Prefix up to 'from' has already been rebuilt. Carry the remaining
    /// bytes verbatim except for end positions obtained from the parsers.
    pub fn append(&self, data: &[u8], from: usize, dst: &mut Vec<u8>) -> Result<()> {
        let to = dst.len();
        let bad = "存档后续记录边界无效";
        dst.extend_from_slice(data.get(from..).ok_or(bad)?);
        for &at in &self.links {
            if at < from {
                if at + 4 > from || word(data, at)? > from {
                    return Err("存档编辑区域与记录边界相交");
                }
                continue;
            }
            let end = word(data, at)?;
            if end < at + 4 || end > data.len() {
                return Err(bad);
            }
            let index = to + (at - from);
            let target = u32::try_from(to + (end - from)).map_err(|_| bad)?;
            dst.get_mut(index..index + 4)
                .ok_or(bad)?
                .copy_from_slice(&target.to_le_bytes());
        }
        Ok(())
    }

    /// The new decoder, independently of the writer, must find the same
    /// owners in the same order, at the expected distances from the EOF.
    pub fn verify_tail(&self, other: &Self, old: usize, new: usize) -> Result<()> {
        let distances = |links: &[usize], end: usize| {
            links
                .iter()
                .map(|x| end.checked_sub(*x))
                .collect::<Vec<_>>()
        };
        if self.creatures != other.creatures
            || self.globals != other.globals
            || self.fields != other.fields
            || self.journal != other.journal
            || distances(&self.links, old) != distances(&other.links, new)
        {
            return Err("重读后生物、任务、世界事件或记录边界变化");
        }
        Ok(())
    }
}

fn word(data: &[u8], pos: usize) -> Result<usize> {
    let bytes = data.get(pos..pos + 4).ok_or("存档记录末端不完整")?;
    Ok(u32::from_le_bytes(bytes.try_into().unwrap()) as usize)
}

fn behaviours(c: &mut Cursor<'_>, end: usize, links: &mut Vec<usize>) -> Result<()> {
    for _ in 0..c.count(128)? {
        links.push(c.pos);
        let next = c.record_end(11)?;
        if next > end || c.byte()? != 1 {
            return Err("附加行为越界或类型异常");
        }
        c.name(false, false)?;
        if c.pos > next {
            return Err("附加行为名称超出边界");
        }
        c.pos = next;
    }
    if c.pos != end {
        return Err("附加行为与变换末端不一致");
    }
    Ok(())
}

struct Transform {
    flat: bool,
    serial: u32,
    x: f32,
    y: f32,
}

fn transform(c: &mut Cursor<'_>, creature: bool) -> Result<Transform> {
    let (l, t, r, b) = (c.float()?, c.float()?, c.float()?, c.float()?);
    let (u, v) = (c.float()?, c.float()?);
    let serial = c.number()?;
    c.number()?;
    let (x, y) = (c.float()?, c.float()?);
    // A controller can use local coordinates relative to a parent. Only
    // creatures in this table use the verified world-space centre.
    if !(l < r && t <= b && (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v))
        || matches!(serial, 0 | u32::MAX)
        || (creature
            && (t == b
                || u != 0.5
                || v != 0.5
                || (x - (l + (r - l) * u)).abs() > 0.1
                || (y - (t + (b - t) * v)).abs() > 0.1))
        || c.float()? != 0.0
        || c.float()? != 1.0
        || c.float()? != 1.0
        || c.byte()? > u8::from(!creature)
    {
        return Err("生物或世界对象的变换记录无法核对");
    }
    Ok(Transform {
        flat: t == b,
        serial,
        x,
        y,
    })
}

#[cfg(test)]
mod tests;
