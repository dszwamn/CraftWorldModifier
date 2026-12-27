use super::{behaviours, transform, Cursor, Result};

pub(in crate::save_objects) struct Allocation {
    pub offset: usize,
    pub next: u32,
    pub largest_global: u32,
}

fn prelude(c: &mut Cursor<'_>) -> Result<Allocation> {
    let n = c.count(200_000)?;
    c.take(12 * n)?;
    if c.number()? != 0x7fff_ffff {
        return Err("任务后第一段边界不符");
    }
    let n = c.count(200_000)?;
    c.take(8 * n)?;
    if c.number()? != 0x7fff_ffff {
        return Err("任务后第二段边界不符");
    }
    for _ in 0..c.count(20_000)? {
        if c.name(false, false)? != "BurnLightTask" {
            return Err("世界对象表前的附加任务未识别");
        }
        c.take(10)?;
    }
    c.take(12)?;
    if !matches!(c.number()?, 20 | 22) || c.take(6)? != [0; 6] {
        return Err("世界对象表头无法核验");
    }
    // The serialized allocation counter belongs to the world. Removing a
    // record in a copy never rolls this value back or reuses its identifier.
    Ok(Allocation {
        offset: c.pos,
        next: c.number()?,
        largest_global: 0,
    })
}

fn label(c: &mut Cursor<'_>) -> Result<()> {
    let len = c.count(512)?;
    let text = c
        .take(len)?
        .strip_suffix(&[0])
        .ok_or("世界对象名称不完整")?;
    if text.iter().any(|b| b.is_ascii_control()) || std::str::from_utf8(text).is_err() {
        return Err("世界对象名称无效");
    }
    Ok(())
}

fn entry(c: &mut Cursor<'_>, links: &mut Vec<usize>) -> Result<u32> {
    links.push(c.pos);
    let outer = c.record_end(96)?;
    let mut row = Cursor {
        data: &c.data[..outer],
        pos: c.pos,
    };
    let kind = row.name(false, false)?;
    let end = match kind {
        "GameObject" | "SaveableGameObject" => {
            label(&mut row)?;
            outer
        }
        _ => {
            let skip = match kind {
                "BigPlant" | "WonderwoodBoss" => 12,
                "Ent" => 21,
                "Medved" | "Troll" | "TF_LevelBossElf" | "LevelBossOrc" => 20,
                _ => return Err("存档末尾存在未识别的世界对象类型"),
            };
            row.take(skip)?;
            let id = row.name(false, false)?;
            if id != row.name(false, false)? || id != row.name(false, false)? {
                return Err("世界对象基础类型不一致");
            }
            outer - 4
        }
    };
    if row.take(2)? != [1, 1] {
        return Err("世界对象变换头不匹配");
    }
    for _ in 0..row.count(32)? {
        row.name(false, true)?;
    }
    let placement = transform(&mut row, false)?;
    let first = links.len();
    behaviours(&mut row, end - 20, links)?;
    // A saved colony scanner can have a degenerate vertical extent.
    // Only preserve this opaque record with the two verified behaviours.
    // It never supplies geometry or an editable object.
    if placement.flat {
        let mut names = Vec::new();
        for &at in &links[first..] {
            let mut behaviour = Cursor {
                data: row.data,
                pos: at + 5,
            };
            names.push(behaviour.name(false, false)?);
        }
        if kind != "GameObject" || names != ["AreaScanAsyncBehaviour", "ColonyBehaviour"] {
            return Err("世界对象占位异常且行为类型无法核对");
        }
    }
    let flags = row.take(3)?;
    let tag = row.number()?;
    links.push(row.pos);
    if !(flags == [1, 1, 0] || flags == [1, 1, 1])
        || !(if end == outer {
            matches!(tag, 1 | 2 | 11 | 64)
        } else {
            tag == 25
        })
        || row.number()? as usize != end
    {
        return Err("世界对象行为尾部或边界不匹配");
    }
    row.take(8)?;
    if row.byte()? != 0 {
        return Err("世界对象后缀未识别");
    }
    if end < outer {
        row.float()?;
    }
    if row.pos != outer {
        return Err("世界对象尾部有额外字段");
    }
    c.pos = outer;
    Ok(placement.serial)
}

fn footer(c: &mut Cursor<'_>) -> Result<()> {
    for _ in 0..3 {
        c.float()?;
    }
    c.take(11)?;
    if c.number()? != 18 {
        return Err("存档快捷栏数量不符");
    }
    for _ in 0..18 {
        c.name(true, false)?;
    }
    c.take(8)?;
    c.float()?;
    for _ in 0..c.count(4096)? {
        c.name(false, false)?;
        if c.byte()? > 1 {
            return Err("存档引导标记异常");
        }
    }
    let recent = crate::save_map::is_recent_magic(c.data);
    let count = c.count(4096)?;
    if count != if recent { 98 } else { 94 } {
        return Err("存档尾表条数与版本不一致");
    }
    for _ in 0..count {
        let enabled = c.byte()?;
        c.number()?;
        if enabled > 1 || c.byte()? > 1 {
            return Err("存档尾表标记异常");
        }
    }
    if c.take(7)? != [0; 7] || c.number()? != 0x7fff_ffff || c.pos != c.data.len() {
        return Err("存档文件尾部不完整");
    }
    Ok(())
}

fn entries(c: &mut Cursor<'_>, links: &mut Vec<usize>) -> Result<(usize, Allocation)> {
    let mut allocation = prelude(c)?;
    let n = c.count(100_000)?;
    for _ in 0..n {
        allocation.largest_global = allocation.largest_global.max(entry(c, links)?);
    }
    Ok((n, allocation))
}

pub(super) fn read(c: &mut Cursor<'_>, links: &mut Vec<usize>) -> Result<(usize, Allocation)> {
    let count = entries(c, links)?;
    footer(c)?;
    Ok(count)
}

// A library is optional. Its absence, an ambiguous record, or a different
// layout must not disable the clock and mana in otherwise valid worlds.
fn library(data: &[u8], links: &[usize]) -> Result<(usize, [u32; 4])> {
    let mut rows = links
        .iter()
        .copied()
        .filter(|&at| data.get(at + 4..at + 26) == Some(b"\x01\x11\0\0\0LibraryBehaviour\0"));
    let at = rows.next().ok_or("未找到全局技能记录")?;
    let mut c = Cursor { data, pos: at };
    if rows.next().is_some()
        || c.number()? as usize != at + 84
        || c.byte()? != 1
        || c.name(false, false)? != "LibraryBehaviour"
        || c.name(false, false)? != "LibraryBehaviour.xml"
        || !c.name(true, false)?.is_empty()
        || c.take(8)? != [0; 8]
        || c.number()? != 4
    {
        return Err("全局技能记录重复或格式不符");
    }
    let start = c.pos;
    let levels = [c.number()?, c.number()?, c.number()?, c.number()?];
    if c.pos != at + 84 || levels.iter().any(|&v| v > i32::MAX as u32) {
        return Err("全局技能数据无效");
    }
    Ok((start, levels))
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClockAndMana {
    pub current: f32,
    pub maximum: f32,
    pub elapsed: f32,
    pub day: u32,
    library: Result<(usize, [u32; 4])>,
    pub(in crate::save_objects) board: Result<crate::save_objects::board::Board>,
    journal_start: usize,
    current_at: usize,
    elapsed_at: usize,
}

pub fn read_clock_and_mana(data: &[u8]) -> Result<ClockAndMana> {
    read_clock_with_links(data).map(|(clock, _)| clock)
}

pub(in crate::save_objects) fn read_clock_with_links(
    data: &[u8],
) -> Result<(ClockAndMana, Vec<usize>)> {
    let (_, range, _) = crate::quest_log::located(data)?;
    let mut c = Cursor {
        data,
        pos: range.end,
    };
    let mut links = Vec::new();
    entries(&mut c, &mut links)?;
    let mut tail = Cursor { data, pos: c.pos };
    footer(&mut c)?;
    let maximum = tail.float()?;
    let current_at = tail.pos;
    let current = tail.float()?;
    if !(maximum > 0.0 && maximum <= 100_000_000.0 && (0.0..=maximum).contains(&current)) {
        return Err("存档法力与上限不匹配");
    }
    // Traverse only links collected from typed world records. No searching
    // for free-standing strings or matching a particular saved amount.
    let library = library(data, &links);
    let mut candidates = links
        .iter()
        .copied()
        .filter(|&i| data.get(i + 4..i + 17) == Some(b"\x01\x08\0\0\0DayTime\0"));
    let at = candidates.next().ok_or("没有已识别的昼夜记录")?;
    let mut clock = Cursor { data, pos: at };
    if candidates.next().is_some()
        || clock.number()? as usize != at + 49
        || clock.take(13)? != b"\x01\x08\0\0\0DayTime\0"
        || !clock.name(true, false)?.is_empty()
        || !clock.name(true, false)?.is_empty()
        || clock.take(8)? != [0; 8]
        || clock.take(6)? != [1, 1, 0, 0, 0, 0]
    {
        return Err("昼夜记录重复或格式不符");
    }
    let elapsed_at = clock.pos;
    let elapsed = clock.float()?;
    let day = clock.number()?;
    if elapsed < 0.0 || day > 100_000_000 || clock.pos != at + 49 || clock.pos > current_at - 4 {
        return Err("昼夜时刻或天数无效");
    }
    Ok((
        ClockAndMana {
            current,
            maximum,
            elapsed,
            day,
            library,
            board: crate::save_objects::board::read(data, &links),
            journal_start: range.start,
            current_at,
            elapsed_at,
        },
        links,
    ))
}

impl ClockAndMana {
    pub fn skills(&self) -> Result<[u32; 4]> {
        self.library.map(|(_, values)| values)
    }

    /// The level record is bracketed by a complete technology table and
    /// the verified journal. Check both variable-length boundaries.
    pub fn growth_matches(&self, table_end: usize) -> bool {
        table_end.checked_add(67) == Some(self.journal_start)
    }

    /// Re-read the chosen world, including record ends, before and after.
    /// Never accept an offset supplied by a client or from another save.
    pub fn copy_with(
        &self,
        data: &[u8],
        current: f32,
        elapsed: f32,
        cycle: f32,
    ) -> Result<Vec<u8>> {
        self.copy_with_growth(data, current, self.maximum, elapsed, cycle, None)
    }

    pub fn copy_with_growth(
        &self,
        data: &[u8],
        current: f32,
        maximum: f32,
        elapsed: f32,
        cycle: f32,
        skills: Option<[u32; 4]>,
    ) -> Result<Vec<u8>> {
        if !(maximum > 0.0 && maximum <= 100_000_000.0)
            || !(0.0..=maximum).contains(&current)
            || !cycle.is_finite()
            || !(0.0..cycle).contains(&elapsed)
            || self != &read_clock_and_mana(data)?
        {
            return Err("法力或昼夜目标越界，或已切换存档");
        }
        let mut out = data.to_vec();
        let mut expected = self.clone();
        expected.current = current;
        expected.maximum = maximum;
        expected.elapsed = elapsed;
        if let Some(levels) = skills {
            let (start, old) = self.library?;
            for (i, &v) in levels.iter().enumerate() {
                if v != old[i] {
                    if !(1..=9999).contains(&v) || !(1..=9999).contains(&old[i]) {
                        return Err("全局技能超出可核对范围，保留该项原值");
                    }
                    out[start + 4 * i..start + 4 * i + 4].copy_from_slice(&v.to_le_bytes());
                }
            }
            expected.library = Ok((start, levels));
        }
        out[self.current_at - 4..self.current_at].copy_from_slice(&maximum.to_le_bytes());
        out[self.current_at..self.current_at + 4].copy_from_slice(&current.to_le_bytes());
        out[self.elapsed_at..self.elapsed_at + 4].copy_from_slice(&elapsed.to_le_bytes());
        if read_clock_and_mana(&out)? != expected {
            return Err("法力、全局技能、时刻或天数回读不符");
        }
        Ok(out)
    }
}
