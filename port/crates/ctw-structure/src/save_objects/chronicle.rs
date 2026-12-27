//! One ordered history stream, located only via the typed global behaviour
//! table. Repeated rows are meaningful. This is not an active wave timer.
use super::{relocation::globals, Cursor, Result};
use serde::Serialize;

const BAD: &str = "事件日志的记录数、名称或边界无法核对";
const HEADER: &[u8] = b"\x01\x1a\0\0\0ChronicleManagerBehaviour\0";
const MAX: usize = 65536;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Event {
    pub id: String,
    pub day: u32,
    pub variant: u32,
    pub standard: bool,
    pub name_index: Option<u32>,
    pub female: Option<bool>,
    // Verify opaque icon identifiers when comparing two observations, but
    // neither return file paths to the client nor read an icon from disk.
    #[serde(skip)]
    icon: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Log {
    pub day: u32,
    pub rows: Vec<Event>,
}

impl Log {
    pub fn common_prefix(&self, other: &Self) -> usize {
        self.rows
            .iter()
            .zip(&other.rows)
            .take_while(|(a, b)| a == b)
            .count()
    }

    /// An empty, diverged or later backup is unsuitable for inferring additions.
    pub fn appended_since(&self, old: &Self) -> &[Event] {
        if old.day > self.day || old.rows.is_empty() || !self.rows.starts_with(&old.rows) {
            return &[];
        }
        &self.rows[old.rows.len()..]
    }
}

fn event(c: &mut Cursor<'_>, earliest: u32, day: u32) -> Result<Event> {
    let id = c.name(false, false)?;
    let title = c.name(false, false)?;
    let description = c.name(false, false)?;
    let when = c.number()?;
    let variant = c.number()?;
    let standard = match c.number()? {
        0 => false,
        1 => true,
        _ => return Err(BAD),
    };
    let index = c.number()?;
    let sex = c.number()?;
    if !(earliest..=day).contains(&when)
        || id.len() > 64
        || variant > 4096
        || if standard {
            title.strip_prefix("chronicle_") != Some(id)
        } else {
            title != id
        }
        || description.strip_suffix("_desc") != Some(title)
        || sex > 1
        || (index != u32::MAX && index >= 4096)
        || (index == u32::MAX && sex != 0)
    {
        return Err(BAD);
    }
    if standard
        && (variant != 0
            || (matches!(id, "dwarf_new" | "dwarf_die") && index == u32::MAX)
            || (matches!(id, "monster_wave_good" | "monster_wave_bad") && index != u32::MAX))
    {
        return Err(BAD);
    }
    let n = c.count(512)?;
    let icon = c.take(n)?.strip_suffix(&[0]).ok_or(BAD)?;
    if !icon
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || b"/\\_-".contains(b))
        || !(icon.starts_with(b"gfx/ui/icons/") || icon.starts_with(b"gfx\\ui\\icons\\"))
    {
        return Err(BAD);
    }
    Ok(Event {
        id: id.to_owned(),
        day: when,
        variant,
        standard,
        name_index: (index != u32::MAX).then_some(index),
        female: (index != u32::MAX).then_some(sex == 1),
        icon: std::str::from_utf8(icon).map_err(|_| BAD)?.to_owned(),
    })
}

pub(super) fn parse(raw: &[u8], links: &[usize], day: u32) -> Result<Log> {
    let mut matches = links
        .iter()
        .copied()
        .filter(|&p| raw.get(p + 4..p + 4 + HEADER.len()) == Some(HEADER));
    let at = matches.next().ok_or("这个世界没有可核对的事件日志")?;
    let mut c = Cursor { data: raw, pos: at };
    let end = c.record_end(4 + HEADER.len() + 44)?;
    c.data = &raw[..end];
    if matches.next().is_some()
        || c.take(HEADER.len())? != HEADER
        || c.name(false, false)? != "Chronicles.xml"
        || c.name(true, false)? != ""
        || c.take(8)? != [0; 8]
    {
        return Err(BAD);
    }
    let count = c.count(MAX)?;
    if count > (end - c.pos) / 52 {
        return Err(BAD);
    }
    let mut rows = Vec::with_capacity(count);
    let mut earliest = 1;
    for _ in 0..count {
        let e = event(&mut c, earliest, day)?;
        earliest = e.day;
        rows.push(e);
    }
    if c.byte()? != 1 || c.byte()? > 1 || c.take(6)? != [1, 1, 0, 0, 0, 0] || c.pos != end {
        return Err(BAD);
    }
    Ok(Log { day, rows })
}

pub fn inspect(raw: &[u8]) -> Result<Log> {
    let (clock, links) = globals::read_clock_with_links(raw)?;
    parse(raw, &links, clock.day)
}

#[cfg(test)]
mod tests;
