//! The catalog comes from the current world, including in-memory recipe
//! edits. Resource IDs identify recipe ingredients, inventory slots do not.
use super::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

const RESOURCE: usize = 0x298;
const ROW: usize = 0x10c;
pub(super) const CLIENT: u32 = 0xe90a94;
const CONFIG: u32 = 0xe90e7c;
pub(super) const WORLD: u32 = 0xeb2650;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(super) struct Material {
    pub name_en: String,
    pub min: u32,
    pub limit: u32,
    pub max: u32,
    #[serde(skip)]
    pub id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Recipe {
    pub id: u32,
    pub address: u32,
    pub start: u32,
    pub count: u32,
    pub grid: Vec<(u32, u32)>,
    pub per_item: u32,
    pub materials: Vec<Material>,
    pub revision: String,
    pub safe_count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Header {
    pub world: u32,
    pub first: u32,
    pub last: u32,
    pub recipes: u32,
    pub end: u32,
    pub mode: u32,
    pub config: u32,
    pub settings: u32,
    pub max_stock: u32,
    pub biome: bool,
}

fn ptr(addr: u32) -> Result<u32> {
    if (0x10000..0xff00_0000).contains(&addr) && addr % 4 == 0 {
        Ok(addr)
    } else {
        Err("本局库存或配方位置无效".into())
    }
}
pub(super) fn value(p: &LiveProcess, addr: u32) -> Result<u32> {
    Ok(word(&read(p, addr, 4)?, 0))
}
impl Header {
    pub fn load(p: &LiveProcess) -> Result<Self> {
        if p.read_only_build() != Some(ctw_memory::STEAM_27594712) {
            return Err("当前游戏版本未匹配分解功能".into());
        }
        let world = ptr(value(p, p.base + WORLD)?)?;
        if value(p, p.base + CLIENT)? != 0 {
            return Err("请在本地单人世界使用物品分解".into());
        }
        let config = ptr(value(p, p.base + CONFIG)?)?;
        let mode = value(p, ptr(value(p, config + 12)?)? + 20)?;
        let settings = ptr(value(p, p.base + 0xe90a90)?)?;
        let max_stock = value(p, settings + 0x20)?;
        if max_stock == 0 || max_stock > i32::MAX as u32 {
            return Err("原版库存上限无效".into());
        }
        let biome = match read(p, config + 0x3c8, 1)?[0] {
            0 => false,
            1 => true,
            _ => return Err("本局世界类型无法核对".into()),
        };
        let data = read(p, world + 0x1c, 24)?;
        let header = Self {
            world,
            first: ptr(word(&data, 0))?,
            last: ptr(word(&data, 4))?,
            recipes: ptr(word(&data, 16))?,
            end: ptr(word(&data, 20))?,
            mode,
            config,
            settings,
            max_stock,
            biome,
        };
        for (start, end, stride, limit) in [
            (header.first, header.last, RESOURCE, 65536),
            (header.recipes, header.end, ROW, 10000),
        ] {
            let len = end.checked_sub(start).ok_or("本局资源或配方表范围异常")? as usize;
            if len == 0 || len % stride != 0 || len / stride > limit {
                return Err("本局资源或配方表长度不匹配".into());
            }
        }
        Ok(header)
    }
    fn verify_row(&self, item: &Item) -> Result<()> {
        let delta = item.slot.checked_sub(self.first).ok_or("物品槽位已变化")?;
        if item.slot >= self.last
            || delta % RESOURCE as u32 != 0
            || delta / RESOURCE as u32 != item.index as u32
        {
            return Err("物品编号与库存位置不匹配".into());
        }
        Ok(())
    }
}

// BackCraft divides first (integer division), then subtracts the rounded
// loss on the full grid, minimum one. A nonpositive result is refused.
pub(super) fn returned(n: u32, output: u32) -> Option<u32> {
    if !(1..=9).contains(&n) || output == 0 {
        return None;
    }
    let loss = ((n * 3 + 5) / 10).max(1);
    (n / output).checked_sub(loss).filter(|q| *q > 0)
}
fn first_recipes(raw: &[u8]) -> HashMap<u32, usize> {
    let mut map = HashMap::new();
    for (n, row) in raw.chunks_exact(ROW).enumerate() {
        if row[0x54] == 0 && word(row, 0x9c) != 0 {
            // Even if this recipe is ineligible, do not skip to another
            // variant of the same item. The engine uses the first hit.
            map.entry(word(row, 0x98)).or_insert(n);
        }
    }
    map
}
fn permitted(b: &[u8], mode: u32) -> bool {
    (mode != 0 || word(b, 0x14) & 0x80 == 0)
        && word(b, 0x34) & 1 == 0
        && word(b, 0x90) != 6
        && word(b, 0x18) & 0x8000_0000 == 0
        && word(b, 0x1c) & 1 == 0
}

pub(super) fn quota(biome: bool, setting: u32, properties: u32) -> u32 {
    if !biome {
        setting
    } else if properties & 0x400000 != 0 {
        50
    } else {
        200
    }
}
pub(super) fn fits(stock: u32, limit: u32, maximum: u32) -> u32 {
    limit
        .saturating_sub(stock)
        .checked_div(maximum)
        .unwrap_or_default()
}

fn quantity_safe(b: &[u8]) -> bool {
    // The native count operation may ignore, cap, transform, or redirect
    // special currencies and unlimited supplies. Don't book those as items.
    b[0x198] != 0
        && word(b, 0x1c) & 4 == 0
        && word(b, 0x24) & 0x0040_0000 == 0
        && word(b, 0x34) & 0x2000_0000 == 0
        && word(b, 0x48) & 0x4000_0000 == 0
        && word(b, 0x40) & 0x0200_0000 == 0
}

pub(super) struct Catalog<'a> {
    pub header: Header,
    items: Arc<HashMap<u32, &'a Item>>,
    names: Arc<HashMap<String, u32>>,
    recipes: Vec<u8>,
    first: HashMap<u32, usize>,
    locks: &'a ItemLocks,
}
impl<'a> Catalog<'a> {
    pub fn new(p: &LiveProcess, items: &'a [Item], locks: &'a ItemLocks) -> Result<Self> {
        let header = Header::load(p)?;
        let mut ids = HashMap::new();
        let mut names = HashMap::new();
        for row in items {
            header.verify_row(row)?;
            let id = row.index as u32;
            if ids.insert(id, row).is_some() {
                return Err("库存编号重复，请重新读取".into());
            }
            names
                .entry(row.name_en.to_ascii_lowercase())
                .and_modify(|v| *v = u32::MAX)
                .or_insert(id);
        }
        let raw = read(p, header.recipes, (header.end - header.recipes) as usize)?;
        Ok(Self {
            header,
            items: Arc::new(ids),
            names: Arc::new(names),
            first: first_recipes(&raw),
            recipes: raw,
            locks,
        })
    }
    pub fn reloaded(&self, p: &LiveProcess) -> Result<Self> {
        let header = Header::load(p)?;
        if header != self.header {
            return Err("本局配方已变化".into());
        }
        let raw = read(p, header.recipes, (header.end - header.recipes) as usize)?;
        Ok(Self {
            header,
            items: self.items.clone(),
            names: self.names.clone(),
            first: first_recipes(&raw),
            recipes: raw,
            locks: self.locks,
        })
    }
    fn item(&self, id: u32) -> Result<&'a Item> {
        let r = self
            .items
            .get(&id)
            .copied()
            .ok_or("配方引用了本局没有的物品")?;
        if self.names.get(&r.name_en.to_ascii_lowercase()) != Some(&id) {
            return Err("本局存在同名资源，无法确认分解对象".into());
        }
        Ok(r)
    }
    fn check(&self, p: &LiveProcess, id: u32, material: bool) -> Result<(&'a Item, u32)> {
        let r = self.item(id)?;
        let key = r.name_en.to_ascii_lowercase();
        if self.locks.targets.contains_key(&key) {
            return Err(if material {
                format!("返还材料 {} 的数量已锁定", r.name_en)
            } else {
                "请先解除物品数量锁定".into()
            });
        }
        if key == "money" {
            crate::gold_session::inventory_check()?;
        }
        let b = read(p, r.slot, 0x19c)?;
        if word(&b, 0x50) != id {
            return Err("本局资源目录已变化".into());
        }
        if !material && !permitted(&b, self.header.mode) {
            return Err("游戏规则禁止分解该物品".into());
        }
        if !quantity_safe(&b) {
            return Err(if material {
                "含特殊或不可入库的返还材料"
            } else {
                "特殊或不可扣减的物品"
            }
            .into());
        }
        let limit = quota(self.header.biome, self.header.max_stock, word(&b, 0x1c));
        if r.qty as u32 > limit {
            return Err(format!(
                "{} 超过原版库存上限 {}，扣减或返还会截断数量",
                r.name_en, limit
            ));
        }
        Ok((r, limit))
    }
    pub fn lookup(&self, p: &LiveProcess, selection: &Selection) -> Result<Recipe> {
        let id = *self
            .names
            .get(&selection.name_en.to_ascii_lowercase())
            .ok_or("库存目录已变化")?;
        let target = self.item(id)?;
        if Some(target.slot) != selection.slot_id()
            || target.qty != selection.before
            || target.name_en != selection.name_en
        {
            return Err("本局数量或物品已变化，请刷新库存".into());
        }
        if target.qty <= 0 {
            return Err("没有库存".into());
        }
        self.check(p, id, false)?;
        let n = *self.first.get(&id).ok_or("本局没有可用于分解的配方")?;
        let row = &self.recipes[n * ROW..(n + 1) * ROW];
        let count = word(row, 0x9c);
        let start = word(row, 0x80);
        let end = word(row, 0x84);
        let cap = word(row, 0x88);
        let len = end.checked_sub(start).ok_or("配方的材料表不可用")?;
        if len == 0 {
            return Err("配方没有返还材料".into());
        }
        if len > 9 * 8
            || len % 8 != 0
            || ptr(start).is_err()
            || end > cap
            || cap >= 0xff00_0000
            || count > ctw_game::recipes::MAX_OUTPUT_COUNT
        {
            return Err("当前配方的材料或产量不可核对".into());
        }
        let per_item = returned(len / 8, count).ok_or_else(|| {
            format!(
                "{} 格材料产出 {} 件，按原版规则无可返还材料",
                len / 8,
                count
            )
        })?;
        let bytes = read(p, start, len as usize)?;
        let mut grid = vec![];
        let mut seen = HashSet::new();
        let mut qty = BTreeMap::new();
        for m in bytes.chunks_exact(8) {
            let child = word(m, 0);
            let pos = word(m, 4);
            if child == id {
                return Err("配方会返还成品本身，请核对配方".into());
            }
            if !(1..=9).contains(&pos) || !seen.insert(pos) {
                return Err("材料格位无效或重复".into());
            }
            grid.push((child, pos));
            *qty.entry(child).or_insert(0u32) += 1;
        }
        let mut materials = Vec::new();
        let mut safe_count = target.qty as u32;
        for (child, slots) in qty {
            let (material, limit) = self.check(p, child, true)?;
            let (min, max) = limits(len / 8, slots, per_item);
            let space = fits(material.qty as u32, limit, max);
            if space == 0 {
                return Err(format!(
                    "返还材料 {} 的库存空间不足（上限 {}）",
                    material.name_en, limit
                ));
            }
            safe_count = safe_count.min(space);
            materials.push(Material {
                id: child,
                name_en: material.name_en.clone(),
                min,
                limit,
                max,
            });
        }
        let address = self.header.recipes + (n * ROW) as u32;
        let revision = crate::save_snapshots::digest(
            &serde_json::to_vec(&(
                self.header.world,
                address,
                start,
                id,
                count,
                &grid,
                &materials,
            ))
            .unwrap(),
        );
        Ok(Recipe {
            id,
            address,
            start,
            count,
            grid,
            per_item,
            safe_count,
            materials,
            revision,
        })
    }
}
pub(super) fn limits(n: u32, copies: u32, take: u32) -> (u32, u32) {
    (take.saturating_sub(n - copies), take.min(copies))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn set(raw: &mut [u8], off: usize, v: u32) {
        raw[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }
    #[test]
    fn engine_order_ignores_disabled_rows_and_zero_outputs_only() {
        let mut rows = vec![0; ROW * 5];
        for (i, r) in rows.chunks_exact_mut(ROW).enumerate() {
            set(r, 0x98, if i == 4 { 82 } else { 81 });
            set(r, 0x9c, if i == 1 { 0 } else { 1 });
        }
        rows[0x54] = 1;
        let first = first_recipes(&rows);
        assert_eq!(first[&81], 2);
        assert_eq!(first[&82], 4);
        // First hit has an empty grid. Native code refuses it rather than
        // picking a different material list for the same product.
        assert_eq!(first.len(), 2);
    }
    #[test]
    fn disassembly_is_not_implied_by_a_forward_recipe() {
        let mut r = vec![0u8; RESOURCE];
        assert!(!quantity_safe(&r));
        r[0x198] = 1;
        assert!(quantity_safe(&r));
        assert!(permitted(&r, 0));
        set(&mut r, 0x14, 128);
        assert!(!permitted(&r, 0));
        assert!(permitted(&r, 1));
        set(&mut r, 0x14, 0);
        for (addr, value) in [(0x34, 1), (0x90, 6), (0x18, 1 << 31), (0x1c, 1)] {
            set(&mut r, addr, value);
            assert!(!permitted(&r, 1));
            set(&mut r, addr, 0);
        }
        for (addr, value) in [
            (0x1c, 4),
            (0x24, 0x400000),
            (0x34, 1 << 29),
            (0x48, 1 << 30),
            (0x40, 1 << 25),
        ] {
            set(&mut r, addr, value);
            assert!(!quantity_safe(&r));
            set(&mut r, addr, 0);
        }
    }
}
