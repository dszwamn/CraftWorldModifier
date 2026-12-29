//! Independent disk-world observations. Only the outer record identifies the
//! object. The base type inside can describe a different upgrade level. Grid
//! locations, registration numbers and serials do not establish ownership.
use crate::{
    object_plan::{Anchor, Area},
    save_map::{self, SaveMap, CELL},
};
use serde::Serialize;

mod board;
pub mod chronicle;
mod comparison;
mod relocation;
pub use relocation::globals::{read_clock_and_mana, ClockAndMana};
pub mod pandora;
pub use relocation::drops;
pub use relocation::health;
pub use relocation::inhabitants;
mod removal;
pub use removal::{
    removal_protection, remove_copy, remove_from_project, ProjectRemoval, RemovalProof,
};
pub mod gates;
pub mod placement;
pub mod residents;
pub mod trials;
pub use comparison::{trace_anchors, trace_room_anchors, AnchorTrace, MarkerMatch};
mod rehearsal;
pub use rehearsal::duplicate::{rehearse_copy, CopyProof};
pub use rehearsal::{rehearse, Rehearsal};
use rehearsal::{Placement, Record, Table};
use std::collections::BTreeSet;
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Object {
    pub id: String,
    /// Only unique within this one file. Never a session handle.
    pub serial: u32,
    /// Opaque bytes after the type sentinel. Only compare observations.
    /// Not an instance ID, not part of a template key or exported anchor.
    #[serde(skip)]
    pub marker: u64,
    pub col: i32,
    pub row: i32,
    pub on_map: bool,
}
impl Object {
    /// The sprite can be mid-flight. Its containing cell is useful for
    /// display only, including when it happens to cross a cell centre.
    pub fn moving(&self) -> bool {
        Self::moving_type(&self.id)
    }
    pub fn moving_type(id: &str) -> bool {
        // Both vehicles have FlyAgentBehaviour even when a save catches
        // them parked exactly at a tile centre.
        matches!(id, "dwarf_ghost" | "goblin_airship" | "alien_spaceshuttle")
    }
    /// The only verified exception has its centre one cell above the grid.
    /// Coordinates remain signed. It can be displayed but has no tile anchor.
    pub fn validate_position(&self, width: usize, height: usize) -> Result<()> {
        let column_valid = self.col >= 0 && (self.col as usize) < width;
        let inside = column_valid && self.row >= 0 && (self.row as usize) < height;
        if self.on_map != inside
            || (!inside && !(column_valid && self.id == "frostling_camp" && self.row == -1))
        {
            return Err("未识别的存档对象越界位置");
        }
        Ok(())
    }
    pub fn anchor(&self) -> Option<Anchor> {
        (self.on_map && !self.moving()).then(|| Anchor {
            id: self.id.clone(),
            col: self.col as usize,
            row: self.row as usize,
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Room {
    pub kind: u32,
    pub area: Area,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    pub objects: Vec<Object>,
    pub rooms: Vec<Room>,
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}
impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(n).ok_or("存档对象长度越界")?;
        let data = self.data.get(self.pos..end).ok_or("存档对象记录被截断")?;
        self.pos = end;
        Ok(data)
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn number(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn count(&mut self, max: usize) -> Result<usize> {
        let n = self.number()? as usize;
        if n > max {
            return Err("存档对象或区域数量异常");
        }
        Ok(n)
    }
    fn float(&mut self) -> Result<f32> {
        let n = f32::from_bits(self.number()?);
        if !n.is_finite() {
            return Err("存档坐标无效");
        }
        Ok(n)
    }
    fn name(&mut self, empty: bool, space: bool) -> Result<&'a str> {
        let n = self.count(128)?;
        let Some((&0, s)) = self.take(n)?.split_last() else {
            return Err("存档对象名称不完整");
        };
        if (!empty && s.is_empty())
            || !s.iter().all(|c| {
                c.is_ascii_alphanumeric() || matches!(*c, b'_' | b'.' | b'-') || space && *c == b' '
            })
        {
            return Err("存档对象名称异常");
        }
        std::str::from_utf8(s).map_err(|_| "存档对象名称编码异常")
    }
    fn rect(&mut self, w: usize, h: usize) -> Result<[f32; 4]> {
        let [x, y, r, b] = [self.float()?, self.float()?, self.float()?, self.float()?];
        if self.float()? != 0.5
            || self.float()? != 0.5
            || x < 0.0
            || y < 0.0
            || r <= x
            || b <= y
            || r > w as f32
            || b > h as f32
        {
            return Err("存档区域范围与地图不符");
        }
        Ok([x, y, r, b])
    }
    fn record_end(&mut self, minimum: usize) -> Result<usize> {
        let pos = self.pos;
        let end = self.number()? as usize;
        if end > self.data.len() || end < pos + minimum {
            return Err("存档对象记录边界不正确");
        }
        Ok(end)
    }
}

// The outer item name and its serialized <this name="..."> need not
// coincide. The eleven aliases here are the unique pairs in the local
// items*.xml files. Tower upgrades use the base name in disk observations.
// Several items share a base. Never look up the outer ID by the base name.
fn base_matches(id: &str, base: &str) -> bool {
    base.eq_ignore_ascii_case(id)
        || matches!(
            (id, base),
            ("tesla_tower2" | "tesla_tower3", "tesla_tower1")
                | ("cave_orcs_totem", "Totem Colony")
                | ("goblin_airship", "Airship Goblin")
                | ("alien_capsule", "Alien Capsule")
                | ("alien_spaceshuttle", "Alien Shuttle")
                | (
                    "goblin_merchant" | "pure_sys_bule" | "superior_boiler",
                    "Merchant Goblin"
                )
                | (
                    "hidden_hole" | "primal_hidden_hole" | "wood_hidden_hole" | "worker_ladder",
                    "Hole"
                )
        )
}

fn transform(
    c: &mut Cursor<'_>,
    id: &str,
    w: usize,
    h: usize,
    outer: usize,
) -> Result<(Object, Vec<usize>, Placement)> {
    // Type-specific state ends at a tagged header. Require the entire
    // transform, each behaviour link, the common closing link and the
    // typed suffix to agree within this record's own boundary.
    let category = c.number()?;
    if !(category == u32::MAX || (id == "achive_pennant" && category == 4))
        || c.number()? != 0x7fff_ffff
    {
        return Err("存档对象类型标记异常");
    }
    let marker_at = c.pos;
    let marker = u64::from_le_bytes(c.take(8)?.try_into().unwrap());
    let header = c.take(4)?;
    if header != [0, 0, 1, 1] && header != [0, 0, 0, 1] {
        return Err("存档对象头无效");
    }
    let base = c.name(false, true)?;
    if !base_matches(id, base) {
        return Err("存档对象基础类型无法对应");
    }
    if c.take(2)? != [0, 1] {
        return Err("存档对象标志异常");
    }
    let tags = c.count(32)?;
    for _ in 0..tags {
        c.name(false, true)?;
    }
    let rect_at = c.pos;
    // Some pyramid treasuries store two identical missing visual bounds.
    // Their separate world centre and vertical transform are still present.
    // Never relax Cursor::float for coordinates or other records.
    let l = f32::from_bits(c.number()?);
    let t = c.float()?;
    let r = f32::from_bits(c.number()?);
    let b = c.float()?;
    let u = c.float()?;
    let v = c.float()?;
    let serial_at = c.pos;
    let serial = c.number()?;
    if serial == 0 || serial == u32::MAX {
        return Err("存档对象序号无效");
    }
    let related = c.number()?;
    let centre_at = c.pos;
    let x = c.float()?;
    let y = c.float()?;
    // Fractional transforms need a known size and pivot. The airship
    // additionally requires a serialized flight component below.
    let centred = x.abs() % 60.0 == 30.0 && y.abs() % 60.0 == 30.0;
    let spirit = id == "dwarf_ghost"
        && (r - l - 60.0).abs() < 0.01
        && (b - t - 60.0).abs() < 0.01
        && u == 0.5
        && v == 0.5;
    let airship = id == "goblin_airship"
        && base == "Airship Goblin"
        && (r - l - 600.0).abs() < 0.01
        && (b - t - 600.0).abs() < 0.01
        && u == 0.5
        && v == 0.95;
    let missing_width = id == "pyramid_treasury"
        && base == id
        && header == [0, 0, 1, 1]
        && tags == 0
        && related == u32::MAX
        && centred
        && x >= 0.0
        && y >= 0.0
        && l.to_bits() == 0xffc00000
        && r.to_bits() == 0xffc00000
        && u == 0.5
        && v == 0.75
        && t == y - 45.0
        && b == y + 15.0;
    if !missing_width
        && !(l.is_finite()
            && r.is_finite()
            && l < r
            && (l..=r).contains(&x)
            && (l + (r - l) * u - x).abs() <= 0.1)
    {
        return Err("存档对象横向边界或中心无效");
    }
    if t >= b
        || !(0.0..=1.0).contains(&u)
        || !(0.0..=1.0).contains(&v)
        || !(t..=b).contains(&y)
        || (t + (b - t) * v - y).abs() > 0.1
        || !(centred || spirit || airship)
        || c.float()? != 0.0
        || c.float()?.abs() != 1.0
        || c.float()?.abs() != 1.0
        || c.byte()? != 0
    {
        return Err("存档对象中心、格子或变换不一致");
    }
    let col = (x / 60.0).floor() as i32;
    let row = (y / 60.0).floor() as i32;
    let on_map = (0..w as i32).contains(&col) && (0..h as i32).contains(&row);
    let record = Object {
        id: id.to_ascii_lowercase(),
        serial,
        marker,
        col,
        row,
        on_map,
    };
    #[cfg(test)]
    if record.validate_position(w, h).is_err() {
        eprintln!("unrecognised position {id} #{serial} grid={w}x{h} cell=({col},{row}) centre=({x},{y}) rect=({l},{t},{r},{b}) pivot=({u},{v})");
    }
    record.validate_position(w, h)?;
    let mut links = vec![outer];
    let mut fly_agent = false;
    for _ in 0..c.count(128)? {
        links.push(c.pos);
        let end = c.record_end(11)?;
        if c.byte()? != 1 {
            return Err("附加行为标记异常");
        }
        fly_agent |= c.name(false, false)? == "FlyAgentBehaviour";
        if c.pos > end {
            return Err("附加行为名称越界");
        }
        c.pos = end;
    }
    if !centred && airship && !fly_agent {
        return Err("飞艇坐标未对齐，缺少飞行行为记录");
    }
    let flags = c.take(3)?;
    links.push(c.pos + 4);
    let transform_kind = c.number()?;
    if (flags != [1, 1, 0] && flags != [0, 0, 0])
        || !matches!(transform_kind, 2 | 10)
        || c.number()? as usize != c.pos
    {
        return Err("存档对象变换尾部不完整");
    }
    let mut lighthouse = None;
    match id {
        "animal_trap" if matches!(c.name(false, false)?, "open" | "closed") => {}
        "lighthouse" => lighthouse = Some(read_lighthouse(c)?),
        // Same two-byte suffix as the original primal_greate_portal
        // template. The inner end was verified above. Only consume this
        // exact shape and preserve the suffix in relocated object copies.
        "greate_portal"
            if base == id
                && header == [0, 0, 1, 1]
                && tags == 0
                && related == u32::MAX
                && links.len() == 2
                && flags == [1, 1, 0]
                && transform_kind == 2
                && centred
                && (u, v, r - l, b - t) == (0.5, 0.5, 60., 60.)
                && c.data.get(c.pos..) == Some(&[0, 0]) =>
        {
            c.take(2)?;
        }
        "frostling_camp" if c.number()? == 0 => {}
        "animal_trap" | "frostling_camp" => return Err("对象扩展记录异常"),
        _ => {}
    }
    if c.pos != c.data.len() {
        return Err("未识别的对象扩展记录");
    }
    if missing_width && (links.len() != 2 || flags != [1, 1, 0]) {
        return Err("宝箱显示范围缺失且对象状态不匹配");
    }
    Ok((
        record,
        links,
        Placement {
            lighthouse,
            marker_at,
            missing_width,
            rect_at,
            serial_at,
            centre_at,
            related,
        },
    ))
}

fn object(c: &mut Cursor<'_>, w: usize, h: usize) -> Result<(Object, Vec<usize>, Placement)> {
    let id = c.name(false, false)?;
    let outer = c.pos;
    let end = c.record_end(96)?;
    let mut found = None;
    let mut last = "存档对象变换头不完整";
    let prefix = &c.data[c.pos..end.min(c.pos + 4096)];
    for (i, tag) in prefix.windows(8).enumerate() {
        if tag[4..] != [255, 255, 255, 127] {
            continue;
        }
        let mut candidate = Cursor {
            data: &c.data[..end],
            pos: c.pos + i,
        };
        match transform(&mut candidate, id, w, h, outer) {
            Ok(o) if found.is_none() => found = Some(o),
            Ok(_) => return Err("存档对象有多个可能的坐标记录"),
            Err(e) => last = e,
        }
    }
    c.pos = end;
    found.ok_or(last)
}

fn object_table(c: &mut Cursor<'_>, w: usize, h: usize) -> Result<(Vec<Object>, Table)> {
    let start = c.pos;
    let n = c.count(20000)?;
    let mut objects = Vec::with_capacity(n);
    let mut records = Vec::with_capacity(n);
    let mut ids = BTreeSet::new();
    for _ in 0..n {
        let at = c.pos;
        let (entry, links, placement) = object(c, w, h)?;
        if !ids.insert(entry.serial) {
            return Err("同一文件内的对象序号重复");
        }
        records.push(Record {
            bytes: at..c.pos,
            links,
            placement,
        });
        objects.push(entry);
    }
    Ok((
        objects,
        Table {
            bytes: start..c.pos,
            records,
        },
    ))
}

#[cfg(test)]
fn after_grid(bytes: &[u8], start: usize, w: usize, h: usize) -> Result<Observation> {
    with_records(bytes, start, w, h).map(|(obs, _)| obs)
}

fn with_records(bytes: &[u8], start: usize, w: usize, h: usize) -> Result<(Observation, Table)> {
    world_records(bytes, start, w, h).map(|(obs, table, _)| (obs, table))
}

fn world_records(
    bytes: &[u8],
    start: usize,
    w: usize,
    h: usize,
) -> Result<(Observation, Table, usize)> {
    // The two sets of auxiliary rectangles are not room registrations.
    let mut c = Cursor {
        data: bytes,
        pos: start,
    };
    for _ in 0..c.count(20000)? {
        c.rect(w, h)?;
        c.take(8)?;
        c.name(true, false)?;
        if c.byte()? > 1 {
            return Err("存档附属区域标记异常");
        }
    }
    for _ in 0..c.count(20000)? {
        c.rect(w, h)?;
    }
    if c.number()? as usize > h {
        return Err("存档对象表边界无效");
    }
    let (objects, table) = object_table(&mut c, w, h)?;
    if c.number()? != 0 {
        return Err("存档对象表结尾异常");
    }
    let count = c.count(4096)?;
    let mut rooms = Vec::with_capacity(count);
    for _ in 0..count {
        let kind = c.number()?;
        if kind > 1 || c.byte()? > 1 {
            return Err("存档房间登记类型未知");
        }
        let [x, y, r, b] = c.rect(w, h)?;
        if [x + r, y + b, r - x, b - y]
            .iter()
            .any(|v| v.fract() != 0.0)
            || r.ceil() >= w as f32
            || b.ceil() >= h as f32
        {
            return Err("存档房间登记未对齐或越界");
        }
        let (left, top, cols, rows) = crate::span_bounds(
            (x + r) as f64 / 2.,
            (y + b) as f64 / 2.,
            (r - x) as f64,
            (b - y) as f64,
            w as i64,
            h as i64,
        )
        .ok_or("存档房间登记范围无效")?;
        rooms.push(Room {
            kind,
            area: Area {
                left: left as usize,
                top: top as usize,
                right: (left + cols - 1) as usize,
                bottom: (top + rows - 1) as usize,
            },
        });
    }
    // The records belong to a complete world file. Reject a truncated table.
    c.take(8)?;
    Ok((Observation { objects, rooms }, table, c.pos))
}

/// Snapshot-only appearance. Do not use a save's serial as a live handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LighthouseAppearance {
    /// Order from items_1.xml, bottom, middle and top.
    pub built: [bool; 3],
    pub lit: bool,
}

fn read_lighthouse(c: &mut Cursor<'_>) -> Result<LighthouseAppearance> {
    let lit = match c.name(false, false)? {
        "active" => true,
        "inactive" => false,
        _ => return Err("对象扩展记录异常"),
    };
    if c.number()? != 3 {
        return Err("灯塔记录异常");
    }
    // The final byte is not a fourth piece or an activation bit.
    let flags = c.take(4)?;
    if flags.iter().any(|&f| f > 1) {
        return Err("灯塔记录异常");
    }
    Ok(LighthouseAppearance {
        built: [flags[0] == 1, flags[1] == 1, flags[2] == 1],
        lit,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneParts {
    Lighthouse(LighthouseAppearance),
    LevelPortal([bool; 5]),
    MatureDragonEgg,
}

// The egg timer is checked only inside a verified current-format record.
// Intermediate animation thresholds aren't serialized. Don't invent them.
fn egg_end_state(prefix: &[u8]) -> bool {
    if prefix.len() != 16 || prefix[4..] != [0, 0, 0, 0, 128, 191, 1, 0, 0, 0, 0, 0] {
        return false;
    }
    let remaining = f32::from_le_bytes([prefix[0], prefix[1], prefix[2], prefix[3]]);
    (-1.0..=0.0).contains(&remaining)
}

// Parse only the five named slots at the beginning of this verified record.
// On an unknown layout skip the picture variant, never reject the world.
fn portal_parts(bytes: &[u8]) -> Option<[bool; 5]> {
    let mut c = Cursor {
        data: bytes,
        pos: 0,
    };
    if c.name(false, false).ok()? != "portal" {
        return None;
    }
    c.number().ok()?; // end link already verified by object_table
    if c.number().ok()? != 5 {
        return None;
    }
    let mut parts = [false; 5];
    for (n, part) in parts.iter_mut().enumerate() {
        if c.name(false, false).ok()? != format!("portal_block{}", n + 1) {
            return None;
        }
        c.number().ok()?; // resource slot varies by installation
        *part = match c.byte().ok()? {
            0 => false,
            1 => true,
            _ => return None,
        };
    }
    Some(parts)
}

/// Use only the world object table that has passed the complete decoder.
/// The same strings also occur in crafting dictionaries and quest data.
pub fn scene_parts(bytes: &[u8]) -> Result<(SaveMap, Vec<(Object, SceneParts)>)> {
    let (map, obs, table) = decode_with_records(bytes)?;
    let entries = obs
        .objects
        .into_iter()
        .zip(table.records)
        .filter(|(o, _)| o.on_map)
        .filter_map(|(o, r)| {
            let state = match o.id.as_str() {
                "lighthouse" => SceneParts::Lighthouse(r.placement.lighthouse?),
                "portal" => SceneParts::LevelPortal(portal_parts(bytes.get(r.bytes)?)?),
                "dragon_egg" if save_map::is_recent_magic(bytes) => {
                    let mut c = Cursor {
                        data: bytes.get(r.bytes.start..r.placement.marker_at.checked_sub(8)?)?,
                        pos: 0,
                    };
                    if c.name(false, false).ok()? != "dragon_egg" {
                        return None;
                    }
                    c.number().ok()?;
                    if !egg_end_state(&c.data[c.pos..]) {
                        return None;
                    }
                    SceneParts::MatureDragonEgg
                }
                _ => return None,
            };
            Some((o, state))
        })
        .collect();
    Ok((map, entries))
}

/// Attach to the unique verified material dictionary. No fallback to scanning
/// for object names when a world version or any table boundary is unknown.
pub fn decode(bytes: &[u8]) -> Result<(SaveMap, Observation)> {
    decode_with_records(bytes).map(|(map, obs, _)| (map, obs))
}
fn decode_with_records(bytes: &[u8]) -> Result<(SaveMap, Observation, Table)> {
    let (map, cells) = save_map::decode_located(bytes)?;
    let (observation, table) = located_records(bytes, &map, cells)?;
    Ok((map, observation, table))
}

fn after_auxiliary_grid(map: &SaveMap, cells: usize) -> Result<usize> {
    if map.width % 2 != 0 || map.height % 2 != 0 {
        return Err("存档附属网格尺寸无法核对");
    }
    let n = map.tiles.len();
    Ok(cells + n * CELL + n / 4 * 7)
}

fn located_records(bytes: &[u8], map: &SaveMap, cells: usize) -> Result<(Observation, Table)> {
    with_records(
        bytes,
        after_auxiliary_grid(map, cells)?,
        map.width,
        map.height,
    )
}

/// Inclusive of the complete material dictionary, auxiliary grids, fixed
/// and moving objects, and room registrations. Tables in a secondary save
/// must be disjoint from this entire span, even if a string happens to match.
pub fn secondary_world_span(bytes: &[u8]) -> Result<std::ops::Range<usize>> {
    let (map, cells) = save_map::decode_located(bytes)?;
    if bytes.get(4..8) != Some(&save_map::SECONDARY_VERSION.to_le_bytes()[..])
        || !save_map::secondary_grid_checked(bytes, cells, map.tiles.len())
    {
        return Err("第二世界的网格标记无法复核");
    }
    let start = save_map::dictionary_start(&map, cells)?;
    let (_, _, end) = world_records(
        bytes,
        after_auxiliary_grid(&map, cells)?,
        map.width,
        map.height,
    )?;
    Ok(start..end)
}

/// Use only with the grid and start returned by decode_located for these bytes.
pub(crate) fn observed_at(bytes: &[u8], map: &SaveMap, cells: usize) -> Result<Observation> {
    located_records(bytes, map, cells).map(|(obs, _)| obs)
}

/// Read the grid, environment and object table from one verified offset.
pub fn decode_environment(bytes: &[u8]) -> Result<(SaveMap, save_map::Environment, Observation)> {
    let (map, start) = save_map::decode_located(bytes)?;
    let table = observed_at(bytes, &map, start)?;
    let env = save_map::Environment::read_at(bytes, start, map.tiles.len());
    Ok((map, env, table))
}

/// A full fill/clear may leave unused names in the source dictionary.
/// Only the verified equal-layout path may reuse the original grid location.
pub fn decode_derived(original: &[u8], copy: &[u8]) -> Result<Observation> {
    let (map, cells) = save_map::decode_located(original)?;
    save_map::decode_copy_environment(original, copy)?;
    observed_at(copy, &map, cells)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn u(bytes: &mut Vec<u8>, x: u32) {
        bytes.extend(x.to_le_bytes());
    }
    fn f(bytes: &mut Vec<u8>, x: f32) {
        bytes.extend(x.to_le_bytes());
    }
    fn name(bytes: &mut Vec<u8>, s: &str) {
        u(bytes, 1 + s.len() as u32);
        bytes.extend(s.as_bytes());
        bytes.push(0);
    }
    pub(super) fn obj(bytes: &mut Vec<u8>, serial: u32, y: f32, kind: &str) -> (usize, usize) {
        name(bytes, kind);
        let link = bytes.len();
        u(bytes, 0);
        u(bytes, 0);
        u(bytes, u32::MAX);
        u(bytes, 0x7fff_ffff);
        bytes.extend([0; 8]);
        bytes.extend([0, 0, 1, 1]);
        name(bytes, kind);
        bytes.extend([0, 1]);
        u(bytes, 0);
        for v in [0., y - 30., 60., y + 30., 0.5, 0.5] {
            f(bytes, v);
        }
        u(bytes, serial);
        u(bytes, u32::MAX);
        let center = bytes.len();
        for v in [30., y, 0., 1., 1.] {
            f(bytes, v);
        }
        bytes.extend([0, 0, 0, 0, 0, 1, 1, 0]);
        u(bytes, 2);
        let end = bytes.len() + 4;
        u(bytes, end as u32);
        if kind == "frostling_camp" {
            u(bytes, 0);
        }
        let end = bytes.len() as u32;
        bytes[link..link + 4].copy_from_slice(&end.to_le_bytes());
        (link, center)
    }
    fn finish(bytes: &mut Vec<u8>) {
        u(bytes, 0);
        u(bytes, 1);
        u(bytes, 0);
        bytes.push(0);
        for v in [0.5, 0., 2.5, 2., 0.5, 0.5] {
            f(bytes, v);
        }
        bytes.extend([0; 8]);
    }
    #[test]
    fn large_portal_suffix_is_bounded_and_stays_out_of_the_next_record() {
        let fixture = |kind: &str, suffix: &[u8]| {
            let mut bytes = vec![0; 12];
            u(&mut bytes, 2);
            let (link, _) = obj(&mut bytes, 1, 30., kind);
            bytes.extend_from_slice(suffix);
            let end = bytes.len() as u32;
            bytes[link..link + 4].copy_from_slice(&end.to_le_bytes());
            obj(&mut bytes, 2, 90., "portal");
            finish(&mut bytes);
            bytes
        };
        for suffix in [&[][..], &[0, 0]] {
            let raw = fixture("greate_portal", suffix);
            let snapshot = after_grid(&raw, 0, 4, 4).unwrap();
            assert_eq!(snapshot.objects.len(), 2);
            assert_eq!(snapshot.objects[0].id, "greate_portal");
            assert_eq!(snapshot.objects[1].serial, 2);
            assert_eq!(snapshot.objects[1].row, 1);
        }
        for suffix in [&[0][..], &[0, 1], &[1, 0], &[0, 0, 0]] {
            assert!(after_grid(&fixture("greate_portal", suffix), 0, 4, 4).is_err());
        }
        assert!(after_grid(&fixture("portal", &[0, 0]), 0, 4, 4).is_err());
    }

    #[test]
    fn retains_coincident_and_off_map_rows_without_attaching_them_to_the_border() {
        let mut bytes = vec![0; 12];
        u(&mut bytes, 3);
        obj(&mut bytes, 1, 30., "portal");
        obj(&mut bytes, 2, 30., "portal");
        obj(&mut bytes, 3, -30., "frostling_camp");
        finish(&mut bytes);
        let table = after_grid(&bytes, 0, 4, 4).unwrap();
        assert_eq!(table.objects.len(), 3);
        assert_eq!(table.objects[0].anchor(), table.objects[1].anchor());
        assert_ne!(table.objects[0].serial, table.objects[1].serial);
        assert!(table.objects[2].anchor().is_none());
        assert_eq!(table.objects[2].row, -1);
        assert_eq!(
            table.rooms[0].area,
            Area {
                left: 1,
                top: 0,
                right: 3,
                bottom: 2
            }
        );
    }
    #[test]
    fn treasury_with_missing_visual_width_keeps_only_its_verified_centre() {
        let sample = |kind: &str| {
            let mut bytes = vec![0; 12];
            u(&mut bytes, 2);
            let (_, at) = obj(&mut bytes, 145294, 5490., kind);
            for (back, v) in [
                (32, f32::from_bits(0xffc00000)),
                (28, 5445.),
                (24, f32::from_bits(0xffc00000)),
                (20, 5505.),
                (12, 0.75),
                (0, 10290.),
            ] {
                bytes[at - back..at - back + 4].copy_from_slice(&v.to_le_bytes());
            }
            obj(&mut bytes, 14, 30., "portal");
            finish(&mut bytes);
            (bytes, at)
        };
        let (raw, at) = sample("pyramid_treasury");
        let (obs, table) = with_records(&raw, 0, 230, 100).unwrap();
        assert_eq!(obs.objects.len(), 2);
        assert_eq!(obs.objects[0].serial, 145294);
        assert_eq!((obs.objects[0].col, obs.objects[0].row), (171, 91));
        assert_eq!(obs.objects[1].id, "portal");
        assert!(table.records[0].placement.missing_width);
        assert!(!table.records[1].placement.missing_width);
        assert_eq!(obs.objects[0].anchor().unwrap().col, 171);
        for (back, bits) in [
            (32, 0u32),
            (24, 0x7fc00000),
            (32, 0xff800000),
            (28, 0xffc00000),
            (12, 0.5f32.to_bits()),
            (20, 5506f32.to_bits()),
            (0, 0xffc00000),
            (0, 10291f32.to_bits()),
            (4, 5),
        ] {
            let mut bad = raw.clone();
            bad[at - back..at - back + 4].copy_from_slice(&bits.to_le_bytes());
            assert!(after_grid(&bad, 0, 230, 100).is_err(), "offset {back}");
        }
        assert!(after_grid(&sample("portal").0, 0, 230, 100).is_err());
    }

    #[test]
    fn a_flying_spirit_is_a_record_but_never_a_structural_anchor() {
        let sample = |kind: &str, x: f32, y: f32, width: f32| {
            let mut bytes = vec![0; 12];
            u(&mut bytes, 2);
            let (_, at) = obj(&mut bytes, 223836, y, kind);
            for (offset, value) in [(32, x - width / 2.0), (24, x + width / 2.0), (0, x)] {
                bytes[at - offset..at - offset + 4].copy_from_slice(&value.to_le_bytes());
            }
            obj(&mut bytes, 17, 30., "portal");
            finish(&mut bytes);
            after_grid(&bytes, 0, 230, 100)
        };
        let result = sample("dwarf_ghost", 7342.098, 1933.4504, 60.).unwrap();
        let ghost = &result.objects[0];
        assert_eq!((ghost.col, ghost.row, ghost.serial), (122, 32, 223836));
        assert!(ghost.on_map && ghost.moving() && ghost.anchor().is_none());
        assert_eq!(result.objects[1].anchor().unwrap().id, "portal");
        assert!(sample("dwarf_ghost", 30., 30., 60.).unwrap().objects[0]
            .anchor()
            .is_none());
        for (kind, x, y, w) in [
            ("portal", 7342.098, 1933.4504, 60.),
            ("dwarf_ghost", 7342.098, 1933.4504, 61.),
            ("dwarf_ghost", -0.1, 30., 60.),
            ("dwarf_ghost", 30., 6000., 60.),
            ("dwarf_ghost", f32::NAN, 30., 60.),
        ] {
            assert!(sample(kind, x, y, w).is_err());
        }
    }

    #[test]
    fn rejects_broken_boundaries_geometry_counts_and_duplicate_codes() {
        let mut bytes = vec![0; 12];
        u(&mut bytes, 2);
        let (link, center) = obj(&mut bytes, 71, 30., "portal");
        let (second, other) = obj(&mut bytes, 72, 30., "prison_door");
        finish(&mut bytes);
        assert!(after_grid(&bytes, 0, 4, 4).is_ok());
        for cut in 0..bytes.len() {
            assert!(after_grid(&bytes[..cut], 0, 4, 4).is_err(), "cut {cut}");
        }
        for (key, value) in [
            (0, u32::MAX),
            (12, 1),
            (link, second as u32),
            (center, 90f32.to_bits()),
            (center + 4, f32::NAN.to_bits()),
            (other - 8, 71),
            (other + 32, 0),
            (bytes.len() - 32, 0.3f32.to_bits()),
            (bytes.len() - 24, 5f32.to_bits()),
        ] {
            let mut data = bytes.clone();
            data[key..key + 4].copy_from_slice(&value.to_le_bytes());
            assert!(after_grid(&data, 0, 4, 4).is_err(), "key {key}");
        }
        let mut data = vec![0; 12];
        u(&mut data, 1);
        obj(&mut data, 1, -30., "portal");
        finish(&mut data);
        assert!(after_grid(&data, 0, 4, 4).is_err());
    }

    #[test]
    fn accepts_only_verified_pairs_and_keeps_the_outer_type() {
        assert!(base_matches("goblin_airship", "Airship Goblin"));
        assert!(base_matches("goblin_merchant", "Merchant Goblin"));
        assert!(base_matches("hidden_hole", "Hole"));
        assert!(!base_matches("goblin_airship", "Merchant Goblin"));
        assert!(!base_matches("portal", "Hole"));
        assert!(!base_matches("Airship Goblin", "goblin_airship"));
        let mut data = vec![0; 12];
        u(&mut data, 1);
        let (start, _) = obj(&mut data, 37, 30.0, "goblin_airship");
        finish(&mut data);
        let outer = b"goblin_airship";
        let hit = data[start..]
            .windows(outer.len())
            .position(|w| w == outer)
            .unwrap()
            + start;
        data[hit..hit + outer.len()].copy_from_slice(b"Airship Goblin");
        let table = after_grid(&data, 0, 4, 4).unwrap();
        assert_eq!(table.objects[0].id, "goblin_airship");
        assert!(table.objects[0].moving() && table.objects[0].anchor().is_none());
        let shuttle = Object {
            id: "alien_spaceshuttle".into(),
            ..table.objects[0].clone()
        };
        assert!(shuttle.moving() && shuttle.anchor().is_none());
        let merchant = Object {
            id: "goblin_merchant".into(),
            ..table.objects[0].clone()
        };
        assert!(!merchant.moving() && merchant.anchor().is_some());
        data[hit] = b'Z';
        assert!(after_grid(&data, 0, 4, 4).is_err());
    }

    #[test]
    fn selection_is_serial_specific_and_does_not_fold_coincident_or_moving_records() {
        let mut raw = vec![0; 12];
        u(&mut raw, 5);
        obj(&mut raw, 11, 30., "portal");
        obj(&mut raw, 12, 30., "portal");
        obj(&mut raw, 13, 30., "tree");
        obj(&mut raw, 14, -30., "frostling_camp");
        obj(&mut raw, 15, 30., "dwarf_ghost");
        finish(&mut raw);
        let (obs, index) = with_records(&raw, 0, 4, 4).unwrap();
        let run = |ids: &[u32]| rehearsal::split(&raw, 4, 4, &obs.objects, &index, ids);
        let d = run(&[12]).unwrap();
        assert_eq!(d.original, 5);
        assert_eq!(d.kept, 4);
        assert_eq!(d.selected, obs.objects[1..2]);
        assert_eq!(d.selected_bytes + d.kept_bytes, d.original_bytes);
        assert_eq!(d.table_sha256, d.restored_sha256);
        assert_eq!(
            d.same_cell_kept
                .iter()
                .map(|o| o.serial)
                .collect::<Vec<_>>(),
            [11, 13, 15]
        );
        assert_eq!(
            run(&[13, 11])
                .unwrap()
                .selected
                .iter()
                .map(|o| o.serial)
                .collect::<Vec<_>>(),
            [11, 13]
        );
        for invalid in [&[][..], &[11, 11], &[0], &[14], &[15], &[13, 99]] {
            assert!(run(invalid).is_err());
        }
        let mut changed = raw.clone();
        let word = index.records[0].links[0];
        changed[word..word + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(rehearsal::split(&changed, 4, 4, &obs.objects, &index, &[13]).is_err());
    }

    #[test]
    fn independent_table_relocates_verified_behaviour_boundaries_and_restores_exact_bytes() {
        let mut data = vec![7; 36];
        data.extend([0; 12]);
        u(&mut data, 2);
        for (num, kind) in [(17, "portal"), (18, "prison_door")] {
            let (record, center) = obj(&mut data, num, 30., kind);
            let count_at = center + 21;
            data.truncate(count_at);
            u(&mut data, 2);
            for label in ["BuildingBehaviour", "AnimationBehaviour"] {
                let link = data.len();
                u(&mut data, 0);
                data.push(1);
                name(&mut data, label);
                // An opaque payload resembling a location must not be rebased.
                u(&mut data, (link + 4) as u32);
                let end = data.len() as u32;
                data[link..link + 4].copy_from_slice(&end.to_le_bytes());
            }
            data.extend([1, 1, 0]);
            u(&mut data, 2);
            let end = data.len() as u32 + 4;
            u(&mut data, end);
            data[record..record + 4].copy_from_slice(&end.to_le_bytes());
        }
        finish(&mut data);
        let (obs, index) = with_records(&data, 36, 4, 4).unwrap();
        for ids in [&[17][..], &[18], &[18, 17]] {
            let d = rehearsal::split(&data, 4, 4, &obs.objects, &index, ids).unwrap();
            assert_eq!(d.original_bytes, d.selected_bytes + d.kept_bytes);
            assert_eq!(d.table_sha256, d.restored_sha256);
            assert_eq!(d.selected_behaviours, ids.len() * 2);
            assert_eq!(d.kept, 2 - ids.len());
            assert_eq!(d.verified_links, 8);
        }
    }

    #[test]
    fn configured_airship_is_excluded_even_while_stationary() {
        let Some(file) = std::env::var_os("CTW_AIRSHIP_SAMPLE") else {
            return;
        };
        let raw = std::fs::read(&file).unwrap();
        let (_, table, layout) = decode_with_records(&raw).unwrap();
        let index = table
            .objects
            .iter()
            .position(|o| o.id == "goblin_airship")
            .unwrap();
        let ship = &table.objects[index];
        assert!(ship.on_map && ship.moving() && ship.anchor().is_none());
        assert!(rehearse(&raw, &[ship.serial]).is_err());
        let fixed = table
            .objects
            .iter()
            .filter(|o| o.anchor().is_some())
            .map(|o| o.serial)
            .take(512)
            .collect::<Vec<_>>();
        let proof = rehearse(&raw, &fixed).unwrap();
        assert!(proof.kept >= 1 && proof.restored_sha256 == proof.table_sha256);
        let record = &layout.records[index];
        let body = &raw[record.bytes.clone()];
        let find = |bytes: &[u8]| {
            record.bytes.start + body.windows(bytes.len()).position(|v| v == bytes).unwrap()
        };
        let serial = find(&ship.serial.to_le_bytes());
        let name = find(b"FlyAgentBehaviour");
        // Shift only the x component and its two bounds in an in-memory copy.
        let mut shifted = raw.clone();
        for at in [serial - 24, serial - 16, serial + 8] {
            let x = f32::from_le_bytes(raw[at..at + 4].try_into().unwrap());
            shifted[at..at + 4].copy_from_slice(&(x + 0.375).to_le_bytes());
        }
        assert_eq!(decode(&shifted).unwrap().1.objects, table.objects);
        let mut wrong = shifted.clone();
        wrong[serial - 4..serial].copy_from_slice(&0.5f32.to_le_bytes());
        assert!(decode(&wrong).is_err());
        shifted[name] = b'Z';
        assert!(decode(&shifted).is_err());
        assert_eq!(std::fs::read(file).unwrap(), raw);
        eprintln!(
            "airship at ({}, {}), {} fixed records, {} retained, {} bytes restored",
            ship.col,
            ship.row,
            fixed.len(),
            proof.kept,
            proof.original_bytes
        );
    }

    #[test]
    fn configured_full_tables_split_and_restore_selected_and_other_records() {
        let Ok(paths) = std::env::var("CTW_QUEST_SAVE_FILES") else {
            return;
        };
        let mut totals = [0usize; 7];
        for file in paths.split('|').filter(|s| !s.is_empty()) {
            let raw = std::fs::read(file).unwrap();
            let (_, obs) = decode(&raw).unwrap();
            let ids = obs
                .objects
                .iter()
                .filter(|o| o.anchor().is_some())
                .map(|o| o.serial)
                .collect::<Vec<_>>();
            assert!(!ids.is_empty());
            let mut batches = 0;
            let mut restored = 0;
            let mut seen = 0;
            let mut links = 0;
            let mut behaviours = 0;
            for part in [0, 1] {
                let selected = ids
                    .iter()
                    .copied()
                    .skip(part)
                    .step_by(2)
                    .collect::<Vec<_>>();
                for batch in selected.chunks(512) {
                    let r = rehearse(&raw, batch).unwrap();
                    assert_eq!(r.table_sha256, r.restored_sha256);
                    assert_eq!(r.original_bytes, r.selected_bytes + r.kept_bytes);
                    assert_eq!(r.kept + r.selected.len(), obs.objects.len());
                    assert_eq!(
                        r.selected.iter().map(|o| o.serial).collect::<Vec<_>>(),
                        batch
                    );
                    seen += r.selected.len();
                    restored += r.selected_bytes;
                    links = r.verified_links;
                    behaviours += r.selected_behaviours;
                    batches += 1;
                }
            }
            assert_eq!(seen, ids.len());
            for (n, inc) in totals.iter_mut().zip([
                1,
                obs.objects.len(),
                batches,
                seen,
                restored,
                links,
                behaviours,
            ]) {
                *n += inc;
            }
        }
        assert!(totals[0] > 0);
        eprintln!(
            "record tables: files, rows, rehearsals, selected, bytes, links, behaviours {totals:?}"
        );
    }

    #[test]
    fn installed_world_tables_when_configured() {
        let Ok(paths) = std::env::var("CTW_QUEST_SAVE_FILES") else {
            return;
        };
        let mut totals = [0usize; 5];
        let mut disk = std::collections::BTreeMap::new();
        let mut markers = [0usize; 6];
        let mut seen = BTreeSet::new();
        for (i, file) in paths.split('|').filter(|f| !f.is_empty()).enumerate() {
            let raw = std::fs::read(file).unwrap();
            let (map, evidence) = decode(&raw).unwrap_or_else(|e| panic!("file {i}: {e}"));
            let mut anchors = BTreeSet::new();
            let (mut outside, mut duplicate) = (0, 0);
            for o in &evidence.objects {
                seen.insert(o.id.clone());
                if let Some(a) = o.anchor() {
                    assert!(a.col < map.width && a.row < map.height);
                    duplicate += usize::from(!anchors.insert(a));
                } else if o.moving() {
                    assert!(
                        o.on_map
                            && matches!(
                                o.id.as_str(),
                                "dwarf_ghost" | "goblin_airship" | "alien_spaceshuttle"
                            )
                    );
                } else {
                    assert_eq!((&o.id[..], o.row), ("frostling_camp", -1));
                    outside += 1;
                }
            }
            for room in &evidence.rooms {
                assert!(room.area.right < map.width && room.area.bottom < map.height);
            }
            let mut unique = BTreeSet::new();
            for o in &evidence.objects {
                markers[0] += usize::from(matches!(o.marker, 0 | u64::MAX));
                markers[1] += usize::from(!unique.insert(o.marker));
            }
            for (field, number) in totals.iter_mut().zip([
                1,
                evidence.objects.len(),
                evidence.rooms.len(),
                duplicate,
                outside,
            ]) {
                *field += number;
            }
            disk.insert(file, evidence);
        }
        for (path, now) in &disk {
            let Some(old) = disk.get(format!("{path}.bak").as_str()) else {
                continue;
            };
            markers[2] += 1;
            let prior = old
                .objects
                .iter()
                .map(|o| (o.serial, o))
                .collect::<std::collections::BTreeMap<_, _>>();
            for o in &now.objects {
                markers[3] += 1;
                if let Some(prev) = prior.get(&o.serial) {
                    if (&prev.id, prev.col, prev.row) == (&o.id, o.col, o.row) {
                        markers[4] += 1;
                        markers[5] += usize::from(prev.marker == o.marker);
                    }
                }
            }
        }
        println!("object markers: sentinel/duplicate/pairs/current/same type cell serial/same bytes {markers:?}");
        assert!(totals[0] > 0);
        println!(
            "disk table files/objects/rooms/coincident/outside: {totals:?}, {} types",
            seen.len()
        );
    }
}

#[cfg(test)]
mod appearance_tests {
    use super::*;

    #[test]
    fn egg_path_does_not_estimate_intermediate_stages() {
        let mut prefix = [0, 0, 0, 0, 0, 0, 0, 0, 128, 191, 1, 0, 0, 0, 0, 0];
        for (n, ready) in [
            (-0.005f32, true),
            (0., true),
            (-100., false),
            (123., false),
            (f32::NAN, false),
        ] {
            prefix[..4].copy_from_slice(&n.to_le_bytes());
            assert_eq!(egg_end_state(&prefix), ready);
        }
        assert!(!egg_end_state(&prefix[..8]));
    }

    #[test]
    fn portal_requires_all_named_slots_and_boolean_state() {
        let mut data = b"\x07\0\0\0portal\0\0\0\0\0\x05\0\0\0".to_vec();
        for i in 1u8..=5 {
            data.extend_from_slice(b"\x0e\0\0\0");
            data.extend_from_slice(format!("portal_block{i}\0").as_bytes());
            data.extend_from_slice(&[30 + i, 0, 0, 0, i % 2]);
        }
        assert_eq!(portal_parts(&data), Some([true, false, true, false, true]));
        assert_eq!(portal_parts(&data[..data.len() - 1]), None);
        *data.last_mut().unwrap() = 2;
        assert_eq!(portal_parts(&data), None);
        *data.last_mut().unwrap() = 1;
        data[23] = b'x';
        assert_eq!(portal_parts(&data), None);
    }

    #[test]
    fn lighthouse_parts_are_separate_from_state_and_final_flag() {
        let parse = |data: &[u8]| read_lighthouse(&mut Cursor { data, pos: 0 });
        let mut data = b"\x09\0\0\0inactive\0\x03\0\0\0\x01\x00\x01\x01".to_vec();
        assert_eq!(
            parse(&data).unwrap(),
            LighthouseAppearance {
                built: [true, false, true],
                lit: false
            }
        );
        assert!(parse(&data[..data.len() - 1]).is_err());
        data[18] = 2;
        assert!(parse(&data).is_err());
        data[18] = 0;
        data[13] = 4;
        assert!(parse(&data).is_err());
        assert_eq!(
            parse(b"\x07\0\0\0active\0\x03\0\0\0\x01\x01\x01\x00").unwrap(),
            LighthouseAppearance {
                built: [true; 3],
                lit: true
            }
        );
    }
}
