//! Inventory disassembly is a gameplay action, not a stock edit. Only
//! CraftTablePanel::BackCraft selects rewards and applies XP/tech progress.
use super::{json, Game, Item, ItemLocks, LiveProcess, Result, Source, Value, World};
use serde::{Deserialize, Serialize};
use std::cell::OnceCell;
use std::collections::HashSet;

mod model;
pub(crate) mod native;
#[cfg(test)]
mod tests;
mod version;
use model::{Catalog, Header, Recipe};

const MAX_STEP: u32 = 32;
const MAX_ROWS: usize = 10_000;
fn word(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().unwrap())
}
fn read(p: &LiveProcess, address: u32, len: usize) -> Result<Vec<u8>> {
    p.read_bytes(address, len)
        .ok()
        .filter(|b| b.len() == len)
        .ok_or_else(|| "读取本局分解数据失败，请刷新库存".into())
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Selection {
    name_en: String,
    slot: String,
    before: i32,
}
impl Selection {
    fn slot_id(&self) -> Option<u32> {
        let k = self.slot.strip_prefix("0x")?;
        if k.is_empty() || k.len() > 8 || !k.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        u32::from_str_radix(k, 16).ok().filter(|n| *n > 0)
    }
}
fn validate(rows: &[Selection]) -> Result<()> {
    if !(1..=MAX_ROWS).contains(&rows.len()) {
        return Err("请先勾选要分解的物品".into());
    }
    let mut names = HashSet::new();
    let mut slots = HashSet::new();
    for row in rows {
        let id = row.slot_id().ok_or("物品槽位无效，请刷新库存")?;
        if row.name_en.trim() != row.name_en
            || row.name_en.is_empty()
            || row.name_en.len() > 256
            || row.before < 0
            || !slots.insert(id)
            || !names.insert(row.name_en.to_ascii_lowercase())
        {
            return Err("勾选内容无效或重复，请重新选择".into());
        }
    }
    Ok(())
}

fn with_stock<T>(
    source: &Source,
    run: impl FnOnce(&mut LiveProcess, &World, &Catalog<'_>) -> Result<T>,
) -> Result<T> {
    let world = source.world()?;
    let mut p = world.open()?;
    let base = p.base;
    let image = p.image_path();
    version::validate(&p)?;
    let mut locks = crate::checked_locks(source.pid)?;
    let items = Game::new(&mut p, base).read_items(image.as_deref())?;
    world.check(&mut p)?;
    source.check(&items)?;
    locks.observe(source);
    let cat = Catalog::new(&p, &items, &locks)?;
    run(&mut p, &world, &cat)
}
fn preview(source: &Source, rows: &[Selection]) -> Result<Value> {
    validate(rows)?;
    with_stock(source, |p, world, cat| {
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let result = match cat.lookup(p, row) {
                Ok(r) => {
                    json!({"allowed":true,"per_item":r.per_item,"safe_count":r.safe_count,"materials":r.materials,"revision":r.revision,
                    "input_slots":r.grid.len(),"output_count":r.count})
                }
                Err(reason) => json!({"allowed":false,"reason":reason}),
            };
            let mut item = json!(row);
            item.as_object_mut()
                .unwrap()
                .extend(result.as_object().unwrap().clone());
            out.push(item);
        }
        world.check(p)?;
        if Header::load(p)? != cat.header {
            return Err("配方或库存已切换，请重新预览".into());
        }
        let mut reply = source.reply();
        reply["rows"] = Value::Array(out);
        reply["max_step"] = json!(MAX_STEP);
        Ok(reply)
    })
}

pub(crate) struct Job<'a> {
    world: &'a World,
    cat: &'a Catalog<'a>,
    selection: &'a Selection,
    recipe: Recipe,
    count: u32,
    receipt: OnceCell<Vec<u8>>,
}
impl Job<'_> {
    pub(crate) fn recheck(&self, p: &mut LiveProcess) -> Result<()> {
        self.world.check(p)?;
        version::validate(p)?;
        if Header::load(p)? != self.cat.header {
            return Err("当前世界或配方目录已变化，已停止分解".into());
        }
        // The original first eligible row and all ingredient positions must
        // still match. This runs at the dispatcher's paused commit boundary.
        let cat = self.cat.reloaded(p)?;
        if cat.lookup(p, self.selection)? != self.recipe {
            return Err("配方已变化，请重新预览".into());
        }
        Ok(())
    }
}

fn apply(source: &Source, selection: &Selection, revision: &str, count: u32) -> Result<Value> {
    validate(std::slice::from_ref(selection))?;
    if !(1..=MAX_STEP).contains(&count) || count > selection.before as u32 || revision.len() != 64 {
        return Err("数量超过可用库存、未确认配方或请求过大".into());
    }
    with_stock(source, |p, world, cat| {
        let recipe = cat.lookup(p, selection)?;
        if count > recipe.safe_count {
            return Err(format!(
                "材料库存空间已变化，当前最多可分解 {} 件",
                recipe.safe_count
            ));
        }
        if revision != recipe.revision {
            return Err("配方已发生变化，请重新预览".into());
        }
        let job = Job {
            world,
            cat,
            selection,
            recipe,
            count,
            receipt: OnceCell::new(),
        };
        let outcome = crate::pets::run_dismantle_step(p, &job);
        let mut response = source.reply();
        response["name_en"] = json!(selection.name_en);
        response["slot"] = json!(selection.slot);
        response["requested"] = json!(count);
        let verified = match outcome {
            Err((false, e)) => return Err(e),
            Err((true, e)) => Err(e),
            Ok(()) => world
                .check(p)
                .and_then(|_| {
                    job.receipt
                        .get()
                        .ok_or_else(|| "未收到游戏内的库存回执".to_string())
                })
                .and_then(|raw| native::verify(raw, selection.before as u32, count, &job.recipe)),
        };
        match verified {
            Ok(receipt) => response
                .as_object_mut()
                .unwrap()
                .extend(receipt.as_object().unwrap().clone()),
            Err(e) => {
                response["status"] = json!("uncertain");
                response["verified"] = json!(false);
                response["error"] = json!(format!("{}。已停止，请核对库存，勿重复提交", e));
            }
        }
        Ok(response)
    })
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn preview_inventory_dismantle(
    pid: u32,
    world_session: String,
    catalog_token: String,
    rows: Vec<Selection>,
) -> Value {
    super::response(preview(
        &Source::new(pid, world_session, catalog_token),
        &rows,
    ))
}
#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn dismantle_inventory_chunk(
    pid: u32,
    world_session: String,
    catalog_token: String,
    selection: Selection,
    revision: String,
    count: u32,
) -> Value {
    super::response(apply(
        &Source::new(pid, world_session, catalog_token),
        &selection,
        &revision,
        count,
    ))
}
