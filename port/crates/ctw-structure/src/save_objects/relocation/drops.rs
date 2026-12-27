//! Dynamic resource records immediately before the stock table. The caller
//! supplies the verified stock count position. Every resource is resolved
//! against that world's complete inventory, never against the terrain palette.
use super::{
    super::{removal::World, save_map, Cursor, Result},
    transform, word,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub const RECORD_SIZE: usize = 169;
pub const MAX_ROWS: usize = 100_000;
const MAX_STOCK: u32 = 2_000_000_000;
const BAD: &str = "地面物品记录与库存边界不符";
const TAG: [u8; 7] = [1, 1, 0, 4, 0, 0, 0];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drop {
    pub serial: u32,
    pub marker: u64,
    pub id: String,
    pub col: i32,
    pub row: i32,
    pub protection: Option<&'static str>,
}

#[derive(Clone, Debug)]
pub struct Census {
    pub width: usize,
    pub height: usize,
    pub rows: Vec<Drop>,
    pub stock: BTreeMap<String, u32>,
}

struct Table {
    first: usize,
    end: usize,
    offsets: BTreeMap<String, usize>,
    census: Census,
}

struct Stock {
    offsets: BTreeMap<String, usize>,
    values: BTreeMap<String, u32>,
    names: BTreeMap<u32, String>,
}

// Read the complete table independently, including items currently at zero.
// Duplicate spellings, hash collisions and unknown resource codes all stop
// the operation. The outer reader also checks the exact stock/tech identity.
fn inventory(raw: &[u8], at: usize, limit: usize) -> Result<Stock> {
    let mut c = Cursor {
        data: raw.get(..limit).ok_or(BAD)?,
        pos: at,
    };
    let n = c.count(10_000)?;
    if n < 50 {
        return Err(BAD);
    }
    let mut offsets = BTreeMap::new();
    let mut values = BTreeMap::new();
    let mut names = BTreeMap::new();
    for _ in 0..n {
        let name = c.name(false, false)?;
        let code = save_map::name_hash(name.as_bytes());
        let at = c.pos;
        let qty = c.number()?;
        if qty > MAX_STOCK || names.insert(code, name.to_owned()).is_some() {
            return Err("资源标识重复、编码冲突或库存数量异常");
        }
        offsets.insert(name.to_owned(), at);
        values.insert(name.to_owned(), qty);
        c.take(10)?;
    }
    Ok(Stock {
        offsets,
        values,
        names,
    })
}

fn first_record(raw: &[u8], end: usize) -> Result<usize> {
    // The last four bytes of each entry are its own absolute end, including
    // the link itself. Walk backwards, then independently check the count.
    let mut first = end;
    for n in 0..=MAX_ROWS {
        let link = word(raw, first.checked_sub(4).ok_or(BAD)?)?;
        if link == n {
            if first < 12
                || first.checked_sub(11).and_then(|p| raw.get(p..first - 4)) == Some(&TAG[..])
            {
                return Err(BAD);
            }
            return Ok(first);
        }
        if link != first {
            return Err(BAD);
        }
        first = first.checked_sub(RECORD_SIZE).ok_or(BAD)?;
    }
    Err("地面物品数量超出可核对范围")
}

fn parse(raw: &[u8], pos: usize, w: usize, h: usize, stock: &Stock) -> Result<Drop> {
    let end = pos.checked_add(RECORD_SIZE).ok_or(BAD)?;
    let b = raw.get(pos..end).ok_or(BAD)?;
    let number = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    let id = stock
        .names
        .get(&number(0))
        .ok_or("地面物品未匹配当前库存中的唯一标识")?;
    if number(4) != 0
        || b[8] > 1
        || b[21] > 1
        || b[22] > 1
        || b[27] > 1
        || b[28] > 1
        || number(37) != 0
        || b[41..43] != [1, 1]
        || b[43..52] != [0; 9]
        || b[56] > 1
        || b[57] != 0
        || number(58) != 1
        || number(62) != u32::MAX
        || number(66) != 0
        || number(74) != 0x7fff_ffff
        || b[86..91] != [0, 0, 1, 1, 1]
        || b[91..96] != [0; 5]
        || number(96) != 1
        || b[100] != 0
        || number(153) != 0
        || b[157] != 0
        || b[158..165] != TAG
        || number(165) as usize != end
    {
        return Err("地面物品头、变换标志或记录尾异常");
    }
    let marker = u64::from_le_bytes(b[78..86].try_into().unwrap());
    let mut cursor = Cursor { data: b, pos: 101 };
    let t = transform(&mut cursor, true)?;
    let col = (t.x / 60.).floor() as i32;
    let row = (t.y / 60.).floor() as i32;
    let protection = if !(0..w as i32).contains(&col) || !(0..h as i32).contains(&row) {
        Some("图外")
    } else if number(129) != u32::MAX || matches!(marker, 0 | u64::MAX) {
        Some("关联或标记未确认")
    } else if b[8] != 1 || number(9) != 0 || number(13) != 0 {
        Some("移动状态未确认")
    } else if b[21] != 1
        || b[22] != 0
        || number(23) != 0
        || b[27] != 0
        || b[28] != 1
        || number(29) != 79
        || number(33) != (-1f32).to_bits()
        || number(70) != 0
        || number(17) != 2000f32.to_bits()
        || number(52) != 400f32.to_bits()
    {
        Some("附加状态未确认")
    } else if stock.values[id] == MAX_STOCK {
        Some("库存已达上限")
    } else {
        None
    };
    Ok(Drop {
        serial: t.serial,
        marker,
        id: id.clone(),
        col,
        row,
        protection,
    })
}

// A possible outside reference is a veto, never a link to rewrite. Use one
// pass over the input even when thousands of drops are in the same cell.
fn protect(raw: &[u8], first: usize, rows: &mut [Drop]) -> Result<()> {
    let mut serials = HashMap::new();
    let mut markers = HashMap::new();
    let mut prefix = vec![false; 65536];
    for (i, r) in rows.iter().enumerate() {
        if serials.insert(r.serial, i).is_some() {
            return Err("地面物品序号重复");
        }
        if !matches!(r.marker, 0 | u64::MAX) && markers.insert(r.marker, i).is_some() {
            return Err("地面物品标记重复");
        }
        prefix[r.serial as u16 as usize] = true;
        prefix[r.marker as u16 as usize] = true;
    }
    if rows.is_empty() {
        return Ok(());
    }
    for (at, b) in raw.windows(4).enumerate() {
        if !prefix[u16::from_le_bytes([b[0], b[1]]) as usize] {
            continue;
        }
        if let Some(&i) = serials.get(&u32::from_le_bytes(b.try_into().unwrap())) {
            if first + i * RECORD_SIZE + 125 != at {
                rows[i].protection = Some("序号另有匹配");
            }
        }
        if let Some(m) = raw.get(at..at + 8) {
            if let Some(&i) = markers.get(&u64::from_le_bytes(m.try_into().unwrap())) {
                if first + i * RECORD_SIZE + 78 != at {
                    rows[i].protection = Some("标记另有匹配");
                }
            }
        }
    }
    Ok(())
}

impl Table {
    fn read(raw: &[u8], stock_at: usize, w: usize, h: usize, limit: usize) -> Result<Self> {
        if stock_at > limit || limit > raw.len() {
            return Err(BAD);
        }
        let end = stock_at.checked_sub(4).ok_or(BAD)?;
        if word(raw, end)? != 0 {
            return Err(BAD);
        }
        let first = first_record(raw, end)?;
        let stock = inventory(raw, stock_at, limit)?;
        let mut rows = (first..end)
            .step_by(RECORD_SIZE)
            .map(|pos| parse(raw, pos, w, h, &stock))
            .collect::<Result<Vec<_>>>()?;
        protect(raw, first, &mut rows)?;
        Ok(Self {
            first,
            end,
            offsets: stock.offsets,
            census: Census {
                width: w,
                height: h,
                rows,
                stock: stock.values,
            },
        })
    }
}

pub fn inspect(raw: &[u8], stock_at: usize) -> Result<Census> {
    let (map, cells) = save_map::decode_located(raw)?;
    Ok(Table::read(raw, stock_at, map.width, map.height, cells)?.census)
}

/// Independent result. Each item removed from the dynamic table adds one
/// to the corresponding existing inventory entry. No spell is cast.
#[derive(Debug)]
pub struct Collection {
    pub bytes: Vec<u8>,
    pub kept: usize,
    pub added: BTreeMap<String, u32>,
    pub same_cell_kept: usize,
    pub objects: usize,
    pub residents: usize,
    pub creatures: usize,
    pub quests: usize,
    pub links: usize,
}

fn prefix(raw: &[u8], table: &Table, n: usize) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(raw.len());
    out.extend_from_slice(&raw[..table.first - 4]);
    out.extend_from_slice(&u32::try_from(n).map_err(|_| BAD)?.to_le_bytes());
    Ok(out)
}

fn body<'a>(raw: &'a [u8], table: &Table, index: usize) -> Result<&'a [u8]> {
    let at = table.first + index * RECORD_SIZE;
    raw.get(at..at + RECORD_SIZE - 4).ok_or(BAD)
}

fn append_entry(dst: &mut Vec<u8>, row: &[u8]) -> Result<()> {
    dst.extend_from_slice(row);
    dst.extend_from_slice(&u32::try_from(dst.len() + 4).map_err(|_| BAD)?.to_le_bytes());
    Ok(())
}

fn suffix(
    raw: &[u8],
    table: &Table,
    world: &World,
    dst: &mut Vec<u8>,
    delta: &BTreeMap<String, u32>,
    add: bool,
) -> Result<()> {
    let start = world.table.bytes.start;
    let target = dst.len();
    dst.extend_from_slice(raw.get(table.end..start + 4).ok_or(BAD)?);
    for (name, amount) in delta {
        let old = *table.census.stock.get(name).ok_or(BAD)?;
        let new = if add {
            old.checked_add(*amount)
        } else {
            old.checked_sub(*amount)
        }
        .filter(|n| *n <= MAX_STOCK)
        .ok_or("收集后的库存超过允许数量")?;
        let at = target + table.offsets[name].checked_sub(table.end).ok_or(BAD)?;
        dst.get_mut(at..at + 4)
            .ok_or(BAD)?
            .copy_from_slice(&new.to_le_bytes());
    }
    // Preserve each record. Only its own typed absolute end positions move.
    for r in &world.table.records {
        r.append(raw, dst, 0)?;
    }
    world.tail.append(raw, world.table.bytes.end, dst)
}

pub fn collect(raw: &[u8], stock_at: usize, serials: &[u32]) -> Result<Collection> {
    let bad = "请选择不重复且可以移动的地面物品";
    if serials.is_empty() || serials.len() > MAX_ROWS {
        return Err(bad);
    }
    let wanted = serials.iter().copied().collect::<BTreeSet<_>>();
    if wanted.len() != serials.len() {
        return Err(bad);
    }
    let world = World::read(raw)?;
    let table = Table::read(
        raw,
        stock_at,
        world.map.width,
        world.map.height,
        world.table.bytes.start,
    )?;
    let rows = &table.census.rows;
    let mut added = BTreeMap::<String, u32>::new();
    let mut positions = BTreeSet::new();
    let mut kept = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        if wanted.contains(&r.serial) {
            if let Some(why) = r.protection {
                return Err(why);
            }
            *added.entry(r.id.clone()).or_default() += 1;
            positions.insert((r.col, r.row));
        } else {
            kept.push(i);
        }
    }
    if kept.len() + wanted.len() != rows.len() {
        return Err(bad);
    }
    let same_cell_kept = kept
        .iter()
        .filter(|&&i| positions.contains(&(rows[i].col, rows[i].row)))
        .count();
    let mut copy = prefix(raw, &table, kept.len())?;
    for &i in &kept {
        append_entry(&mut copy, body(raw, &table, i)?)?;
    }
    let next_at = copy.len() + 4;
    suffix(raw, &table, &world, &mut copy, &added, true)?;
    let after = World::read(&copy)?;
    let next = Table::read(
        &copy,
        next_at,
        after.map.width,
        after.map.height,
        after.table.bytes.start,
    )?;
    let size_delta = RECORD_SIZE * wanted.len();
    if copy.len() + size_delta != raw.len()
        || next_at + size_delta != stock_at
        || next.first != table.first
        || after.table.bytes.start + size_delta != world.table.bytes.start
        || after.map != world.map
        || after.obs != world.obs
        || after.tail.residents != world.tail.residents
        || next.census.rows.len() != kept.len()
        || next.census.stock.len() != table.census.stock.len()
        || table.census.stock.iter().any(|(id, n)| {
            next.census.stock.get(id).copied() != n.checked_add(added.get(id).copied().unwrap_or(0))
        })
    {
        return Err("地面物品变化与库存、地图、对象或居民对照不符");
    }
    world.tail.verify_tail(&after.tail, raw.len(), copy.len())?;
    // Undo using the new file for every surviving record, both counted
    // tables and all subsequent bytes. Only removed rows come from raw.
    let mut restored = prefix(&copy, &next, rows.len())?;
    let mut j = 0;
    for (i, row) in rows.iter().enumerate() {
        if wanted.contains(&row.serial) {
            append_entry(&mut restored, body(raw, &table, i)?)?;
        } else {
            if next.census.rows[j].serial != row.serial
                || body(&copy, &next, j)? != body(raw, &table, i)?
            {
                return Err("未选地面物品的内容或顺序发生变化");
            }
            append_entry(&mut restored, body(&copy, &next, j)?)?;
            j += 1;
        }
    }
    suffix(&copy, &next, &after, &mut restored, &added, false)?;
    if restored != raw {
        return Err("收集副本逆向还原未通过逐字节核对");
    }
    let links = kept.len()
        + world.tail.links.len()
        + world
            .table
            .records
            .iter()
            .map(|r| r.links.len())
            .sum::<usize>();
    Ok(Collection {
        bytes: copy,
        kept: kept.len(),
        added,
        same_cell_kept,
        objects: world.obs.objects.len(),
        residents: world.tail.residents.len(),
        creatures: world.tail.creatures,
        quests: world.tail.journal.records.len(),
        links,
    })
}

#[cfg(test)]
mod tests;
