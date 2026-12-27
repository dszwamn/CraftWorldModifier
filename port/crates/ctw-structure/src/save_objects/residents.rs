//! Residents follow the world registrations, vegetation and pending tasks.
//! This table is separate from both independent objects and moving creatures.
//! A serial is only an identity within the exact source bytes.
use super::{after_auxiliary_grid, save_map, world_records, BTreeSet, Cursor, Result};
use serde::Serialize;

/// Only the original Heroes DLC worker variants. A transformed wolf is not
/// a second resident. The item keys follow the installed game spellings.
pub const HERO_STATUES: &[(&str, &str)] = &[
    ("hero_barry", "hero_barry_statue"),
    ("hero_dragon_mage", "hero_dragon_mage_statue"),
    ("hero_frog", "hero_frog_statue"),
    ("hero_girl_nature", "hero_girl_nature_statue"),
    ("hero_magni", "hero_magni_statue"),
    ("hero_monkey_king", "monkey_king_statue"),
    ("hero_priestess", "hero_priestess_statue"),
    ("hero_scientist", "hero_scientist_satue"),
    ("hero_skjall", "hero_werewolf_statue"),
];

#[derive(Clone, Debug, Serialize)]
pub struct Skill {
    pub id: String,
    pub value: f32,
    #[serde(skip)]
    companion: f32,
    #[serde(skip)]
    offset: usize,
}

impl PartialEq for Skill {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.value.to_bits() == other.value.to_bits()
            && self.companion.to_bits() == other.companion.to_bits()
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Resident {
    pub serial: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hero: Option<&'static str>,
    pub female: bool,
    pub name_index: u32,
    pub custom_name: String,
    pub col: usize,
    pub row: usize,
    #[serde(skip)]
    body: body::Position,
    pub skills: Vec<Skill>,
    #[serde(skip)]
    skill_span: std::ops::Range<usize>,
    pub equipment: Vec<(&'static str, String)>,
    #[serde(skip)]
    equipment_span: std::ops::Range<usize>,
    #[serde(skip)]
    companions: Vec<String>,
    pub carried: Vec<String>,
}

const SLOT_KEYS: [&str; 8] = [
    "helmet", "boots", "armor", "pick", "axe", "weapon", "item_1", "item_2",
];

/// Private byte spans are relative to one file. Compare decoded contents,
/// including companion values that are deliberately absent from JSON.
impl Resident {
    pub(super) fn editable(&self) -> Result<()> {
        if self.hero.is_some() {
            return Err("英雄有独立的招募和专属装备记录，仅支持查看");
        }
        Ok(())
    }
}

impl PartialEq for Resident {
    fn eq(&self, y: &Self) -> bool {
        self.serial == y.serial
            && self.hero == y.hero
            && self.female == y.female
            && self.name_index == y.name_index
            && self.custom_name == y.custom_name
            && self.col == y.col
            && self.row == y.row
            && self.equipment == y.equipment
            && self.companions == y.companions
            && self.carried == y.carried
            && self.skills == y.skills
    }
}

fn cell(c: &mut Cursor<'_>, w: usize, h: usize) -> Result<()> {
    if c.number()? as usize >= w || c.number()? as usize >= h {
        return Err("居民表相邻记录超出地图范围");
    }
    Ok(())
}

// World 0x277 may have a counted vector of 32-bit entries following
// the plants (the captured 58-row world contains [45]). The table and
// its following sentinel must both validate. Keep the original bytes intact.
fn vegetation_tail(c: &mut Cursor<'_>, plants: usize) -> Result<()> {
    let limit = if c.data.get(..4) == Some(&0x277u32.to_le_bytes()) {
        plants
    } else {
        0
    };
    let n = c.count(limit)?;
    for _ in 0..n {
        if c.number()? as usize >= plants {
            return Err("植被扩展超出记录范围");
        }
    }
    Ok(())
}

fn start(c: &mut Cursor<'_>, w: usize, h: usize, recent: bool) -> Result<usize> {
    // The extra byte in 0x276 shifts the first two floats by one. The
    // caller has consumed eight bytes immediately after the room list.
    if recent {
        c.take(1)?;
    }
    c.count(20000)?;
    if c.number()? != 0 {
        return Err("植被表头异常");
    }
    let plants = c.count(20000)?;
    for _ in 0..plants {
        cell(c, w, h)?;
        c.take(4)?;
        c.name(false, false)?;
        c.take(4)?;
        if recent && c.byte()? != 0 {
            return Err("未识别的植被附加标记");
        }
    }
    if recent {
        vegetation_tail(c, plants)?;
    }
    if c.number()? != 0x7fff_ffff || c.number()? != 0 {
        return Err("植被表与居民表边界不符");
    }
    for _ in 0..c.count(20000)? {
        c.name(true, false)?;
        c.name(true, false)?;
        cell(c, w, h)?;
        c.take(39)?;
    }
    // A preceding counter can exceed the number of serialized residents.
    // Neither field establishes a population limit.
    c.take(4)?;
    c.count(4096)
}

fn closing(c: &mut Cursor<'_>, w: usize, h: usize) -> Result<usize> {
    if c.byte()? > 1 {
        return Err("居民表尾标记异常");
    }
    cell(c, w, h)?;
    if c.number()? != u32::MAX || c.number()? != 0 || c.number()? != 0 {
        return Err("居民表尾字段异常");
    }
    for _ in 0..c.count(20000)? {
        if c.number()? != 8 {
            return Err("居民表尾附加记录未识别");
        }
        c.name(false, false)?;
        c.take(21)?;
    }
    c.float()?;
    c.take(8)?;
    // Each creature has its own outer boundary. Check the first link and
    // common closing link without interpreting a creature as a resident.
    let creatures_at = c.pos;
    let n = c.count(100000)?;
    if n == 0 {
        return Err("未找到可复核的居民后续记录");
    }
    let end = c.record_end(32)?;
    c.name(false, false)?;
    if c.pos > end - 8
        || c.data[end - 8..end - 4] != 25u32.to_le_bytes()
        || c.data[end - 4..end] != (end as u32).to_le_bytes()
    {
        return Err("居民与生物表的边界不一致");
    }
    Ok(creatures_at)
}

fn names(c: &mut Cursor<'_>, max: usize) -> Result<Vec<String>> {
    let n = c.count(max)?;
    (0..n)
        .map(|_| c.name(false, false).map(str::to_owned))
        .collect()
}

fn custom_name(c: &mut Cursor<'_>) -> Result<String> {
    let n = c.count(512)?;
    let Some((&0, raw)) = c.take(n)?.split_last() else {
        return Err("居民姓名不完整");
    };
    let name = std::str::from_utf8(raw).map_err(|_| "居民姓名编码无效")?;
    if name.chars().any(char::is_control) {
        return Err("居民姓名包含控制字符");
    }
    Ok(name.into())
}

fn skills(c: &mut Cursor<'_>) -> Result<Vec<Skill>> {
    let n = c.count(32)?;
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let offset = c.pos;
        let value = c.float()?;
        let other = c.float()?;
        let id = c.name(false, false)?;
        if !(0.0..=1_000_000.0).contains(&value)
            || !(0.0..=1_000_000.0).contains(&other)
            || !seen.insert(id.to_ascii_lowercase())
        {
            return Err("个人技能数值无效或重复");
        }
        out.push(Skill {
            id: id.into(),
            value,
            companion: other,
            offset,
        });
    }
    if c.float()? != 1.0 {
        return Err("个人技能记录尾部异常");
    }
    Ok(out)
}

struct Location {
    serial: u32,
    col: usize,
    row: usize,
    body: body::Position,
}

// The two intervening animation/state sections vary with the resident's
// current action. A bounded search is confined to one record and must find
// exactly two repeats of its full type. Never restart at a later resident.
fn location(
    c: &mut Cursor<'_>,
    worker: &[u8],
    is_hero: bool,
    w: usize,
    h: usize,
    links: &mut Vec<usize>,
) -> Result<Location> {
    let from = c.pos;
    let prefix = &c.data[from..c.data.len().min(from + 65536)];
    let tail = prefix
        .windows(11)
        .position(|chunk| chunk[..7] == [1, 1, 0, 41, 0, 0, 0])
        .ok_or("居民记录缺少结束标记")?;
    let end = from + tail + 11;
    let mut typed = prefix[..tail]
        .windows(worker.len())
        .enumerate()
        .filter_map(|(i, s)| (s == worker).then_some(from + i));
    let action = typed.next().ok_or("居民缺少行动记录")?;
    let transform = typed.next().ok_or("居民缺少位置记录")?;
    if action < from + 18
        || transform < action + worker.len() + 12
        || (is_hero && typed.next().is_none())
        || typed.next().is_some()
    {
        return Err("居民记录含有歧义的类型标记");
    }
    let mut next = Cursor {
        data: &c.data[..end],
        pos: action - 18,
    };
    if next.number()? != 0x7fff_ffff {
        return Err("居民行动头不匹配");
    }
    next.take(8)?;
    if next.take(6)? != [0, 255, 255, 255, 255, 0] {
        return Err("居民行动标志不匹配");
    }
    next.take(worker.len() + 4)?;
    let (x, y) = (next.float()?, next.float()?);
    next.pos = transform + worker.len();
    if next.take(2)? != [0, 0] {
        return Err("居民位置标志不匹配");
    }
    let required = if is_hero { 2 } else { 1 };
    let n = next.count(required + 1)?;
    if n < required
        || next.name(false, false)? != "dwarf"
        || (is_hero && next.take(worker.len())? != worker)
        || (n > required && next.name(false, false)? != "burning")
    {
        return Err("居民类别标记不匹配");
    }
    let bounds = next.pos;
    let (l, t, r, b) = (next.float()?, next.float()?, next.float()?, next.float()?);
    if next.float()? != 0.5
        || next.float()? != 0.5
        || x < 0.0
        || y < 0.0
        || x >= w as f32 * 60.0
        || y >= h as f32 * 60.0
        || [
            (l - (x - 30.0)),
            (r - (x + 30.0)),
            (t - (y - 30.0)),
            (b - (y + 30.0)),
        ]
        .iter()
        .any(|v| v.abs() > 0.01)
    {
        return Err("居民行动坐标与占位不一致");
    }
    let serial = next.number()?;
    if matches!(serial, 0 | u32::MAX)
        || next.number()? != u32::MAX
        || next.float()? != x
        || next.float()? != y
        || next.float()? != 0.
        || next.float()?.abs() != 1.
        || next.float()?.abs() != 1.
        || next.byte()? != 0
    {
        return Err("居民序号、坐标或变换不匹配");
    }
    let mut kinds = BTreeSet::new();
    for _ in 0..next.count(32)? {
        links.push(next.pos);
        let link = next.record_end(11)?;
        if next.byte()? != 1 {
            return Err("居民附加行为标记异常");
        }
        let kind = next.name(false, false)?;
        if next.pos > link || !kinds.insert(kind) {
            return Err("居民行为记录越界或重复");
        }
        next.pos = link;
    }
    // Normal workers have LycanthropyBehaviour. Hero workers identify
    // themselves with a second exact transform tag and may have no links.
    if (!is_hero && !kinds.contains("LycanthropyBehaviour"))
        || next.take(3)? != [1, 1, 0]
        || next.number()? != 41
        || next.number()? as usize != end
        || next.pos != end
    {
        return Err("居民行为记录与结束位置不符");
    }
    links.push(end - 4);
    c.pos = end;
    Ok(Location {
        serial,
        col: (x / 60.).floor() as usize,
        row: (y / 60.).floor() as usize,
        body: body::Position::read(
            c.data,
            action + worker.len(),
            transform,
            bounds,
            [x, y],
            [w, h],
        ),
    })
}

fn resident(c: &mut Cursor<'_>, w: usize, h: usize, links: &mut Vec<usize>) -> Result<Resident> {
    let at = c.pos;
    let kind = c.name(false, false)?;
    let hero = HERO_STATUES
        .iter()
        .find(|&&(role, _)| role == kind)
        .map(|pair| pair.0);
    let female = match kind {
        "worker" => false,
        "worker_female" => true,
        _ if hero.is_some() => matches!(kind, "hero_girl_nature" | "hero_priestess"),
        _ => return Err("不支持的存档居民类型"),
    };
    let ty = &c.data[at..c.pos];
    c.take(8)?;
    let carried = names(c, 256)?;
    names(c, 256)?;
    names(c, 256)?;
    if c.number()? != SLOT_KEYS.len() as u32 {
        return Err("居民装备槽数量不匹配");
    }
    let start = c.pos;
    let mut equipment = Vec::with_capacity(8);
    let mut companions = Vec::with_capacity(8);
    for key in SLOT_KEYS {
        equipment.push((key, c.name(true, false)?.to_owned()));
        // Companion value can be non-empty even when another item is worn.
        // It is not an additional equipped item.
        companions.push(c.name(true, false)?.to_owned());
    }
    let equipment_span = start..c.pos;
    c.take(65)?;
    c.name(true, false)?;
    names(c, 256)?;
    c.take(4)?;
    let custom_name = custom_name(c)?;
    let name_index = c.number()?;
    let named = hero.is_some_and(|role| role == custom_name && name_index == u32::MAX);
    if (if hero.is_some() {
        !named
    } else {
        name_index >= 4096
    }) || c.number()? != 0
    {
        return Err("居民姓名编号无效");
    }
    c.take(21)?;
    if c.take(11)? != [0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0] {
        return Err("个人技能表标记异常");
    }
    let skill_start = c.pos;
    let skills = skills(c)?;
    let skill_span = skill_start..c.pos;
    let Location {
        serial,
        col,
        row,
        body,
    } = location(c, ty, hero.is_some(), w, h, links)?;
    Ok(Resident {
        serial,
        hero,
        female,
        name_index,
        custom_name,
        col,
        row,
        body,
        skills,
        skill_span,
        equipment,
        equipment_span,
        companions,
        carried,
    })
}

fn table(data: &[u8], pos: usize, w: usize, h: usize, recent: bool) -> Result<Vec<Resident>> {
    located(data, pos, w, h, recent).map(|(rows, _, _)| rows)
}

pub(super) fn located(
    data: &[u8],
    pos: usize,
    w: usize,
    h: usize,
    recent: bool,
) -> Result<(Vec<Resident>, usize, Vec<usize>)> {
    let mut c = Cursor { data, pos };
    let count = start(&mut c, w, h, recent)?;
    let mut residents = Vec::with_capacity(count);
    let mut links = Vec::new();
    let mut serials = BTreeSet::new();
    for _ in 0..count {
        let row = resident(&mut c, w, h, &mut links)?;
        if !serials.insert(row.serial) {
            return Err("该世界内有重复的居民序号");
        }
        residents.push(row);
    }
    let creatures = closing(&mut c, w, h)?;
    Ok((residents, creatures, links))
}

pub fn decode(data: &[u8]) -> Result<Vec<Resident>> {
    let (map, cells) = save_map::decode_located(data)?;
    let (w, h) = (map.width, map.height);
    let (_, _, pos) = world_records(data, after_auxiliary_grid(&map, cells)?, w, h)?;
    table(data, pos, w, h, save_map::is_recent_magic(data))
}

mod body;
mod gear;
pub use body::{body_copy, Condition, Targets};
pub use gear::equipment_copy;
mod patch;
pub use patch::RosterPatch;

/// Only replace existing, fixed-width skill values. Record boundaries and
/// both skill order and companion values must survive byte-for-byte.
pub fn skill_copy(data: &[u8], serial: u32, changes: &[(&str, f32, f32)]) -> Result<Vec<u8>> {
    if changes.is_empty() || changes.len() > 32 {
        return Err("请选择已有的个人技能");
    }
    let mut expected = decode(data)?;
    let selected = expected
        .iter_mut()
        .find(|r| r.serial == serial)
        .ok_or("找不到所选存档居民")?;
    selected.editable()?;
    let mut seen = BTreeSet::new();
    let mut offsets = Vec::new();
    for &(id, before, after) in changes {
        let skill = selected
            .skills
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or("副本仅支持已有技能的数值")?;
        if !seen.insert(skill.offset)
            || skill.value.to_bits() != before.to_bits()
            || !(0.0..=100_000.0).contains(&after)
            || after == before
        {
            return Err("技能重复、原值已变化、数值不合法或没有实际变化");
        }
        offsets.push((skill.offset, before, after));
        skill.value = after;
    }
    let mut out = data.to_owned();
    for &(at, _, after) in &offsets {
        out[at..at + 4].copy_from_slice(&after.to_le_bytes());
    }
    if decode(&out)? != expected {
        return Err("居民技能副本复核失败");
    }
    let mut restored = out.clone();
    for (at, before, _) in offsets {
        restored[at..at + 4].copy_from_slice(&before.to_le_bytes());
    }
    if restored != data {
        return Err("回退后存在技能以外的差异");
    }
    Ok(out)
}

#[cfg(test)]
mod resize_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod plant_tail_tests {
    use super::*;

    fn header(version: u32, tail: &[u32], marker: u32) -> Vec<u8> {
        let mut bytes = version.to_le_bytes().to_vec();
        bytes.push(0);
        let words = |values: &[u32]| {
            values
                .iter()
                .copied()
                .flat_map(u32::to_le_bytes)
                .collect::<Vec<_>>()
        };
        bytes.extend(words(&[58, 0, 58]));
        for col in 0..58 {
            bytes.extend(words(&[col, 39, 1, 5]));
            bytes.extend_from_slice(b"bush\0");
            bytes.extend(words(&[1]));
            bytes.push(0);
        }
        bytes.extend(words(tail));
        bytes.extend(words(&[marker, 0, 0, 11, 11]));
        bytes
    }
    fn decode_header(bytes: &[u8]) -> Result<usize> {
        let mut c = Cursor {
            data: bytes,
            pos: 4,
        };
        let n = start(&mut c, 230, 100, true)?;
        if c.pos != bytes.len() {
            return Err("记录结束不匹配");
        }
        Ok(n)
    }
    #[test]
    fn recent_nonempty_vegetation_does_not_shift_residents_or_pets() {
        let marker = 0x7fff_ffff;
        for (v, t) in [
            (0x276, &[0u32][..]),
            (0x277, &[0]),
            (0x277, &[1, 45]),
            (0x277, &[2, 0, 57]),
        ] {
            assert_eq!(decode_header(&header(v, t, marker)), Ok(11));
        }
        assert!(decode_header(&header(0x276, &[1, 45], marker)).is_err());
        assert!(decode_header(&header(0x277, &[1, 58], marker)).is_err());
        assert!(decode_header(&header(0x277, &[59], marker)).is_err());
        assert!(decode_header(&header(0x277, &[2, 45], marker)).is_err());
        assert!(decode_header(&header(0x277, &[1, 45], 42)).is_err());
        let data = header(0x277, &[1, 45], marker);
        assert!(decode_header(&data[..data.len() - 22]).is_err());
    }
}
