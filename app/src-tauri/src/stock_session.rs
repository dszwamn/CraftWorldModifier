//! One inventory transaction for individual, selected, saved and whole-table edits.
use crate::{world_session::World, InventorySelection, ItemLocks};
use ctw_game::{Game, Item};
use ctw_memory::LiveProcess;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

type Result<T> = std::result::Result<T, String>;
mod locks;
pub(crate) mod dismantle;
#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Source {
    pid: u32,
    world_session: String,
    catalog_token: String,
}
impl Source {
    pub(super) fn new(pid: u32, world_session: String, catalog_token: String) -> Self {
        Self {
            pid,
            world_session,
            catalog_token,
        }
    }
    pub(super) fn world(&self) -> Result<World> {
        if self.catalog_token.len() != 64
            || !self.catalog_token.bytes().all(|v| v.is_ascii_hexdigit())
        {
            return Err("库存目录标识无效".into());
        }
        World::new(self.pid, self.world_session.clone())
    }
    pub(super) fn check(&self, items: &[Item]) -> Result<()> {
        if crate::hidden_catalog::catalog_token(self.pid, items).as_ref()
            != Some(&self.catalog_token)
        {
            return Err("库存目录已变化，请刷新并重新选择".into());
        }
        Ok(())
    }
    pub(super) fn reply(&self) -> Value {
        json!({"ok":true,"pid":self.pid,"world_session":self.world_session,"catalog_token":self.catalog_token})
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Scope {
    One,
    Selected,
    Quick,
    TopUp,
    All,
    History,
}
impl Scope {
    fn kind(self) -> &'static str {
        match self {
            Self::One => "item",
            Self::Selected => "item_selection",
            Self::Quick | Self::TopUp => "item_batch",
            Self::All => "item_all",
            Self::History => "replay",
        }
    }
}

pub(super) enum Request {
    Rows(InventorySelection, Scope, Vec<(String, i32)>),
    Whole {
        quantity: i32,
        snapshot: Option<String>,
    },
}

pub(super) fn single(
    source: &Source,
    name: String,
    slot: String,
    before: i32,
    qty: i32,
    lock: bool,
) -> Result<Request> {
    let selection = InventorySelection::parse(
        source.pid,
        &json!({(name.clone()):{"slot":slot,"before":before,"qty":qty}}),
    )?;
    Ok(Request::Rows(
        selection,
        Scope::One,
        if lock { vec![(name, qty)] } else { vec![] },
    ))
}

#[derive(Debug)]
struct Target<'a> {
    row: &'a Item,
    after: i32,
}

#[derive(Debug)]
struct Plan<'a> {
    scope: Scope,
    rows: Vec<Target<'a>>,
    skipped: usize,
    preview: bool,
    lock: Vec<(String, i32)>,
    summary: Value,
}
impl<'a> Plan<'a> {
    fn build(
        source: &Source,
        items: &'a [Item],
        request: Request,
        locks: &ItemLocks,
    ) -> Result<Self> {
        source.check(items)?;
        let mut plan = Self {
            scope: Scope::All,
            rows: vec![],
            skipped: 0,
            preview: false,
            lock: vec![],
            summary: json!({}),
        };
        match request {
            Request::Rows(selection, scope, requested) => {
                if scope == Scope::TopUp && !requested.is_empty() {
                    return Err("只补不足不会启用持续锁定".into());
                }
                if scope == Scope::All || (scope == Scope::One && selection.rows.len() != 1) {
                    return Err("库存操作范围无效".into());
                }
                selection.validate(source.pid, items)?;
                let by_slot: HashMap<_, _> = items.iter().map(|i| (i.slot, i)).collect();
                for (name, qty) in selection.rows {
                    let (slot, _) = selection.expected[&name.to_ascii_lowercase()];
                    let row = by_slot[&slot];
                    if !name.eq_ignore_ascii_case(&row.name_en) {
                        return Err("库存位置存在冲突".into());
                    }
                    let after = if scope == Scope::TopUp {
                        qty.max(row.qty)
                    } else {
                        qty
                    };
                    plan.rows.push(Target { row, after });
                }
                if requested.iter().any(|(name, n)| {
                    !plan
                        .rows
                        .iter()
                        .any(|t| t.row.name_en.eq_ignore_ascii_case(name) && t.after == *n)
                }) {
                    return Err("锁定清单与选定目标不一致".into());
                }
                plan.scope = scope;
                plan.lock = requested;
            }
            Request::Whole { quantity, snapshot } => {
                let total = items.first().ok_or("库存目录为空")?.table.count as usize;
                if !(0..=99999).contains(&quantity) || total > crate::ITEM_BATCH_HISTORY_LIMIT {
                    return Err("全库数量或条目数不在允许范围".into());
                }
                plan.skipped = total - items.len();
                let mut seen = HashSet::new();
                let (mut added, mut up, mut down, mut cleared, mut same) =
                    (0usize, 0usize, 0usize, 0usize, 0usize);
                for row in items {
                    if row.name_en.trim() != row.name_en
                        || row.name_en.chars().count() > 160
                        || !seen.insert(row.name_en.to_ascii_lowercase())
                    {
                        return Err("库存标识有重复或不完整，无法还原全库".into());
                    }
                    if !(0..=99999).contains(&row.qty) {
                        plan.skipped += 1;
                        continue;
                    }
                    if row.qty == quantity {
                        same += 1
                    } else if row.qty == 0 {
                        added += 1
                    } else if quantity == 0 {
                        cleared += 1
                    } else if row.qty < quantity {
                        up += 1
                    } else {
                        down += 1
                    }
                    plan.rows.push(Target {
                        row,
                        after: quantity,
                    });
                }
                let bytes = serde_json::to_vec(&(
                    source,
                    quantity,
                    items.iter().map(|v| (v.slot, v.qty)).collect::<Vec<_>>(),
                ))
                .map_err(|_| "库存摘要不可用")?;
                let digest = crate::save_snapshots::digest(&bytes);
                if snapshot.as_ref().is_some_and(|s| s != &digest) {
                    return Err("全库数量或目标已变化，请重新预览".into());
                }
                plan.preview = snapshot.is_none();
                plan.summary = json!({"snapshot":digest,"quantity":quantity,"total":total,"added":added,
                    "increased":up,"decreased":down,"cleared":cleared,"unchanged":same,"skipped":plan.skipped});
            }
        }
        if plan.rows.is_empty() {
            return Err("没有可核对的库存条目".into());
        }
        for target in &plan.rows {
            if plan.scope == Scope::TopUp && target.row.qty == target.after {
                continue;
            }
            locks.check(&target.row.name_en, target.after)?;
        }
        Ok(plan)
    }

    fn changes(&self) -> impl Iterator<Item = &Target<'a>> {
        self.rows.iter().filter(|t| t.row.qty != t.after)
    }
    fn reply(&self, source: &Source) -> Value {
        let mut data = source.reply();
        let n = self.changes().count();
        data["applied"] = json!(self.rows.len());
        data["changed_values"] = json!(n);
        data["missing"] = json!([]);
        data["locked"] = json!(self.lock.len());
        if matches!(self.scope, Scope::Quick | Scope::TopUp) {
            data["top_up"] = json!(self.scope == Scope::TopUp);
        }
        data["readback_ok"] = json!(!self.preview);
        if self.scope == Scope::All {
            data.as_object_mut()
                .unwrap()
                .extend(self.summary.as_object().unwrap().clone());
            data["preview"] = json!(self.preview);
            data["written"] = json!(if self.preview { 0 } else { n });
            data["changed"] = json!(n);
        } else {
            data["verified"]=Value::Array(self.rows.iter().map(|t|json!({
                "name_en":t.row.name_en,"slot":format!("0x{:X}",t.row.slot),"before":t.row.qty,"qty":t.after
            })).collect());
            if self.scope == Scope::One {
                let t = &self.rows[0];
                data["before"] = json!(t.row.qty);
                data["after"] = json!(t.after);
                data["changed"] = json!(n > 0);
                data["enabled"] = json!(!self.lock.is_empty());
            }
        }
        data
    }
}

impl Plan<'_> {
    fn payload(&self, source: &Source, undo: bool) -> Value {
        let entries: Vec<_>=self.changes().map(|t|{
            let (before,qty)=if undo{(t.after,t.row.qty)}else{(t.row.qty,t.after)};
            json!({"name_en":t.row.name_en,"slot":format!("0x{:X}",t.row.slot),"before":before,"qty":qty})
        }).collect();
        let mut data = json!({"source":source,"kind":self.scope.kind(),"items":entries});
        if self.scope == Scope::One {
            data["qty"] = data["items"][0]["qty"].clone();
            data["name"] = data["items"][0]["name_en"].clone();
        }
        data
    }
    fn record(&self, source: &Source, base: u32) {
        let count = self.changes().count();
        if self.preview || count == 0 || self.scope == Scope::History {
            return;
        }
        let undo = self.payload(source, true);
        let redo = self.payload(source, false);
        let (kind, title) = match self.scope {
            Scope::One => ("item", format!("物品数量 {}", self.rows[0].row.name_en)),
            Scope::Quick => ("item_quick", "应用常用物资清单".into()),
            Scope::TopUp => ("item_quick", "补足常用物资".into()),
            Scope::Selected => ("item_selection", "批量设置已选库存".into()),
            Scope::All => ("item_all", "全库批量设置".into()),
            Scope::History => return,
        };
        let mut target = json!({"kind":self.scope.kind(),"source_pid":source.pid,"source_base":base,
                "world_session":source.world_session});
        let (before, after) = if self.scope == Scope::One {
            let t = &self.rows[0];
            target["name_en"] = json!(t.row.name_en);
            target["qty"] = json!(t.after);
            (t.row.qty.to_string(), t.after.to_string())
        } else {
            target["items"] = Value::Array(
                self.changes()
                    .map(|t| json!({"name_en":t.row.name_en,"qty":t.after}))
                    .collect(),
            );
            (
                format!("共 {} 项", self.rows.len()),
                format!("已变更 {count} 项"),
            )
        };
        crate::push_history_verifiable(kind, title, before, after, Some(undo), Some(redo), target);
    }
}

fn history(payload: &Value) -> Result<(Source, Request)> {
    let source: Source = serde_json::from_value(payload["source"].clone())
        .map_err(|_| "旧库存记录缺少本局与目录标识")?;
    source.world()?;
    let limit = match payload["kind"].as_str() {
        Some("item") => 1,
        Some("item_batch") => crate::ITEM_QUICK_LIMIT,
        Some("item_all" | "item_selection") => crate::ITEM_BATCH_HISTORY_LIMIT,
        _ => return Err("无法识别库存记录".into()),
    };
    let rows = crate::parse_item_batch_with_limit(payload, limit)?;
    if limit == 1 && (payload["name"] != rows[0].0 || payload["qty"] != rows[0].1) {
        return Err("库存记录目标不一致".into());
    }
    let mut settings = serde_json::Map::new();
    for (i, (name, qty)) in rows.into_iter().enumerate() {
        let row = &payload["items"][i];
        if row["before"] == qty {
            return Err("库存记录没有变化".into());
        }
        settings.insert(
            name,
            json!({"slot":row["slot"],"before":row["before"],"qty":qty}),
        );
    }
    let selection = InventorySelection::parse(source.pid, &Value::Object(settings))?;
    Ok((source, Request::Rows(selection, Scope::History, vec![])))
}

pub(super) fn replay(payload: &Value) -> Result<()> {
    let (source, request) = history(payload)?;
    run(source, request).map(|_| ())
}

fn execute(
    p: &mut LiveProcess,
    world: &World,
    items: &[Item],
    plan: &Plan<'_>,
    poll: bool,
) -> Result<()> {
    let base = p.base;
    let _frame = p
        .suspend()
        .map_err(|e| format!("无法在同一帧核对库存 · {e}"))?;
    commit(p, base, items, plan, poll, |p| world.check(p))
}

// The caller holds the frame guard for the entire transaction. The same path
// accepts a synthetic resource table for tests without attaching to a game.
fn commit<M: ctw_memory::MemorySource>(
    p: &mut M,
    base: u32,
    items: &[Item],
    plan: &Plan<'_>,
    poll: bool,
    mut check: impl FnMut(&mut M) -> Result<()>,
) -> Result<()> {
    let rows: Vec<_> = plan.rows.iter().map(|t| t.row).collect();
    check(p)?;
    let game = Game::new(p, base);
    let table = items.first().ok_or("库存目录为空")?.table;
    let before = game.inventory_counts(table.start, table.count as usize, &rows)?;
    let mut changes = Vec::with_capacity(plan.rows.len());
    for (target, n) in plan.rows.iter().zip(before) {
        if !poll && target.row.qty != n {
            return Err("物品数量已变化，请重新确认".into());
        }
        if n != target.after {
            changes.push((target.row.slot, n, target.after))
        }
    }
    if !plan.preview && !changes.is_empty() {
        check(p)?;
        Game::new(p, base).write_item_quantities_checked(&changes)?;
    }
    check(p).map_err(|_| "世界发生变化，请重新核对库存".to_owned())
}

pub(super) fn run(source: Source, request: Request) -> Result<Value> {
    let world = source.world()?;
    let mut process = world.open()?;
    let base = process.base;
    let image = process.image_path();
    let mut locks = crate::checked_locks(source.pid)?;
    let items = Game::new(&mut process, base).read_items(image.as_deref())?;
    world.check(&mut process)?;
    source.check(&items)?;
    locks.observe(&source);
    let plan = Plan::build(&source, &items, request, &locks)?;
    execute(&mut process, &world, &items, &plan, false)?;
    plan.record(&source, base);
    let result = plan.reply(&source);
    if !plan.lock.is_empty() {
        let generation = locks.start(&source, &plan.lock);
        drop(locks);
        locks::schedule(process, world, items, generation);
    }
    Ok(result)
}

pub(super) fn unlock(source: Source, name: String, qty: i32) -> Result<Value> {
    source.world()?;
    let mut locks = crate::checked_locks(source.pid)?;
    locks.remove(&source, &name, qty)?;
    let mut result = source.reply();
    result["enabled"] = json!(false);
    result["name_en"] = json!(name);
    result["qty"] = json!(qty);
    Ok(result)
}

pub(super) fn response(result: Result<Value>) -> Value {
    result.unwrap_or_else(|error| json!({"ok":false,"error":error}))
}
