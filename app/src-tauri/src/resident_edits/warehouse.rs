//! Adapted from the supplied bag-to-warehouse 0.1.0 (MIT). The desktop
//! app already owns roster identity, equipment and guarded stock writes.
//! No executable, save path, pointer or quantity supplied by a client is used.
use super::{Owner, Result};
use crate::{
    backpack_read::{contents, Contents},
    world_session::World,
    DwarfScan, ItemLocks,
};
use ctw_game::{Game, Item};
use ctw_memory::{LiveProcess, MemorySource, STEAM_27594712};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};

#[cfg(test)]
mod tests;
mod transaction;

const MAX_QTY: i32 = 99_999;
const CATEGORY: u32 = 0x94;
const DIFFERENT: &str = "居民、背包、装备或库存发生了变化。请刷新预览。";
const DISABLED: &str = "一键回仓仅支持 Steam 27594712。";
const EXPIRED: &str = "回仓预览已过期，请重新读取背包。";
type Items = BTreeMap<i32, Supply>;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Scope {
    all: bool,
    indices: Vec<i32>,
    include_equipment: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Bag {
    index: i32,
    address: u32,
    label: String,
    pack: Contents,
    equipped: [i32; 8],
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct Supply {
    id: i32,
    key: String,
    title: String,
    slot: u32,
    count: i32,
    category: i32,
}
#[derive(Debug, Clone)]
struct Load {
    owner: Owner,
    catalog: String,
    scope: Scope,
    bags: Vec<Bag>,
    skipped: Vec<String>,
    items: Items,
}
#[derive(Debug, Clone)]
struct Transfer {
    owner: Owner,
    catalog: String,
    bags: Vec<BagChange>,
    stock: Vec<StockChange>,
}
#[derive(Debug, Clone)]
struct BagChange {
    initial: Bag,
    kept: Vec<i32>,
}
#[derive(Debug, Clone)]
struct StockChange {
    item: Supply,
    add: i32,
}

impl BagChange {
    fn pack(&self, after: bool) -> Contents {
        let mut v = self.initial.pack.clone();
        if after {
            v.ids = self.kept.clone();
            v.end = v.begin + 4 * v.ids.len() as u32;
        }
        v
    }
}
impl Transfer {
    fn units(&self) -> i32 {
        self.stock.iter().map(|r| r.add).sum()
    }
    fn summary(&self, undo: bool) -> Value {
        let items=self.stock.iter().map(|r|{
            let (a,b)=(r.item.count,r.item.count+r.add);
            let (before,after)=if undo{(b,a)}else{(a,b)};
            json!({"id":r.item.id,"key":r.item.key,"name":r.item.title,"before":before,"after":after,"count":r.add})
        }).collect::<Vec<_>>();
        let people=self.bags.iter().map(|b|{
            let (a,k)=(b.initial.pack.ids.len(),b.kept.len());
            let (before,after)=if undo{(k,a)}else{(a,k)};
            json!({"index":b.initial.index,"name":b.initial.label,"before":before,"after":after,"count":a-k})
        }).collect::<Vec<_>>();
        json!({"ok":true,"verified":true,"undo":undo,"total":self.units(),"people":people,"items":items})
    }
}

fn supported(p: &LiveProcess) -> Result<()> {
    if p.read_only_build() == Some(STEAM_27594712) {
        Ok(())
    } else {
        Err(DISABLED.into())
    }
}

fn worn<M: MemorySource>(game: &mut Game<'_, M>, worker: u32) -> Result<[i32; 8]> {
    game.read_equipment_checked(worker)?
        .into_iter()
        .map(|v| v.value)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "未完整核实八个装备槽。".to_string())
}
fn category<M: MemorySource>(game: &Game<'_, M>, slot: u32) -> Result<i32> {
    game.peek_i32(slot.checked_add(CATEGORY).ok_or(DIFFERENT)?)
        .ok_or_else(|| "未能读取物品类别。".to_string())
}

fn table(p: &mut LiveProcess, pid: u32) -> Result<(Vec<Item>, String)> {
    let base = p.base;
    let path = p.image_path();
    let items = Game::new(p, base).read_items(path.as_deref())?;
    let token =
        crate::hidden_catalog::catalog_token(pid, &items).ok_or("库存目录不完整，请刷新。")?;
    Ok((items, token))
}
fn blocked(s: &Supply, n: i32, locks: &ItemLocks) -> Option<&'static str> {
    if s.key.eq_ignore_ascii_case("money") && crate::gold_session::inventory_check().is_err() {
        Some("金币已锁定、规则生效或正在核对")
    } else if locks.targets.contains_key(&s.key.to_ascii_lowercase()) {
        Some("库存已锁定")
    } else if !(0..=MAX_QTY).contains(&s.count) || n <= 0 || s.count > MAX_QTY - n {
        Some("超过库存上限")
    } else {
        None
    }
}
impl Load {
    fn collect(p: &mut LiveProcess, rows: &DwarfScan, owner: &Owner, scope: Scope) -> Result<Self> {
        supported(p)?;
        let requested: BTreeSet<i32> = scope.indices.iter().copied().collect();
        if scope.all != requested.is_empty()
            || requested.len() != scope.indices.len()
            || requested
                .iter()
                .any(|&i| i < 0 || !rows.dwarves.iter().any(|v| v.index == i))
        {
            return Err("请选择当前名单中的矮人。".into());
        }
        let (list, catalog) = table(p, owner.pid)?;
        let names = crate::item_display_names(&crate::read_config());
        let base = p.base;
        let mut game = Game::new(p, base);
        let mut items = BTreeMap::new();
        let mut bags = Vec::new();
        let mut skipped = Vec::new();
        for d in &rows.dwarves {
            if !scope.all && !requested.contains(&d.index) {
                continue;
            }
            if d.hero.is_some() || !d.hp.is_some_and(|n| n.is_finite() && n > 0.) {
                skipped.push(d.name.clone());
                continue;
            }
            let address = crate::parse_address(&d.address)?;
            let pack = contents(&game, address)?;
            if pack.capacity < 1 || pack.cap.saturating_sub(pack.begin) > 4096 * 4 {
                return Err(DIFFERENT.into());
            }
            let equipped = worn(&mut game, address)?;
            if contents(&game, address)? != pack || worn(&mut game, address)? != equipped {
                return Err(DIFFERENT.into());
            }
            for &id in &pack.ids {
                if items.contains_key(&id) {
                    continue;
                }
                let Some(item) = ctw_game::item_by_index(&list, id) else {
                    continue;
                };
                // Unclassified mod items remain in the bag. Do not turn
                // a single unreadable category into a failure for every dwarf.
                let Ok(category) = category(&game, item.slot) else {
                    continue;
                };
                let key = &item.name_en;
                let title = names
                    .get(&key.to_lowercase())
                    .cloned()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| {
                        if key.eq_ignore_ascii_case("money") {
                            "金币".into()
                        } else {
                            key.clone()
                        }
                    });
                items.insert(
                    id,
                    Supply {
                        id,
                        key: key.clone(),
                        title,
                        slot: item.slot,
                        count: item.qty,
                        category,
                    },
                );
            }
            bags.push(Bag {
                index: d.index,
                address,
                label: d.name.clone(),
                pack,
                equipped,
            });
        }
        Ok(Self {
            owner: owner.clone(),
            catalog,
            scope,
            bags,
            skipped,
            items,
        })
    }
    fn eligible(&self, bag: &Bag, id: i32) -> bool {
        let Some(s) = self.items.get(&id) else {
            return false;
        };
        s.id == id
            && id >= 0
            && !bag.equipped.contains(&id)
            && (s.key.eq_ignore_ascii_case("money")
                || s.category == 8
                || self.scope.include_equipment && matches!(s.category, 1 | 2))
    }
    fn candidates(&self, bag: &Bag) -> BTreeMap<i32, i32> {
        let mut groups = BTreeMap::new();
        for &id in &bag.pack.ids {
            if self.eligible(bag, id) {
                *groups.entry(id).or_default() += 1
            }
        }
        groups
    }
    fn preview(&self, locks: &ItemLocks, ticket: u64) -> Value {
        let mut totals: BTreeMap<i32, i32> = BTreeMap::new();
        let people=self.bags.iter().map(|bag|{
            let groups=self.candidates(bag);
            for (&id,n) in &groups{*totals.entry(id).or_default()+=n;}
            json!({"name":bag.label,"index":bag.index,"total":bag.pack.ids.len(),"items":groups})
        }).collect::<Vec<_>>();
        let items = totals
            .iter()
            .map(|(id, &n)| {
                let s = &self.items[id];
                json!({"id":id,"key":s.key,"name":s.title,"count":n,"before":s.count,
                "equipment":matches!(s.category,1|2)&&!s.key.eq_ignore_ascii_case("money"),"blocked":blocked(s,n,locks)})
            })
            .collect::<Vec<_>>();
        json!({"ok":true,"preview":true,"ticket":ticket,"people":people,"items":items,"skipped":self.skipped,
              "all":self.scope.all,"indices":self.scope.indices,"include_equipment":self.scope.include_equipment})
    }
    fn select(&self, ids: Vec<i32>, locks: &ItemLocks) -> Result<Transfer> {
        let selected: BTreeSet<_> = ids.iter().copied().collect();
        if selected.len() != ids.len() || selected.is_empty() {
            return Err("请选择要回仓的物品，不能重复选择。".into());
        }
        let mut bags = Vec::new();
        let mut totals: BTreeMap<i32, i32> = BTreeMap::new();
        for bag in &self.bags {
            let mut kept = Vec::new();
            for &id in &bag.pack.ids {
                if selected.contains(&id) && self.eligible(bag, id) {
                    *totals.entry(id).or_default() += 1
                } else {
                    kept.push(id)
                }
            }
            if kept.len() != bag.pack.ids.len() {
                bags.push(BagChange {
                    initial: bag.clone(),
                    kept,
                })
            }
        }
        if totals.len() != selected.len() {
            return Err("所选物品已失效或受到保护。".into());
        }
        let mut stock = Vec::new();
        for (id, add) in totals {
            let item = self.items.get(&id).ok_or(DIFFERENT)?;
            if let Some(reason) = blocked(item, add, locks) {
                return Err(format!("{} · {}", item.title, reason));
            }
            stock.push(StockChange {
                item: item.clone(),
                add,
            });
        }
        Ok(Transfer {
            owner: self.owner.clone(),
            catalog: self.catalog.clone(),
            bags,
            stock,
        })
    }
}

static NEXT: AtomicU64 = AtomicU64::new(1);
struct Review {
    ticket: u64,
    at: Instant,
    load: Load,
}
struct Record {
    id: u64,
    transfer: Transfer,
}
#[derive(Default)]
struct Book {
    pending: Option<Review>,
    last: Option<Record>,
}
static SESSION: Mutex<Book> = Mutex::new(Book {
    pending: None,
    last: None,
});
const BUSY: &str = "正在处理背包，请稍后刷新。";
impl Book {
    fn take(&mut self, owner: &Owner, ticket: u64) -> Result<Load> {
        let r = self.pending.take().ok_or(EXPIRED)?;
        if r.ticket != ticket || &r.load.owner != owner || r.at.elapsed() >= Duration::from_secs(60)
        {
            return Err(EXPIRED.into());
        }
        Ok(r.load)
    }
    fn available(&self, owner: &Owner) -> Option<Value> {
        self.last
            .as_ref()
            .filter(|r| &r.transfer.owner == owner)
            .map(|r| {
                let mut value = r.transfer.summary(true);
                value["record"] = json!(r.id);
                value
            })
    }
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn preview_bag_warehouse(owner: Owner, scope: Scope) -> Value {
    owner.run(|p, rows| {
        let mut state = SESSION.lock().map_err(|_| BUSY)?;
        state.pending = None;
        let load = Load::collect(p, rows, &owner, scope)?;
        let locks = crate::checked_locks(owner.pid)?;
        let ticket = NEXT.fetch_add(1, Ordering::Relaxed);
        let mut preview = load.preview(&locks, ticket);
        preview["last"] = json!(state.available(&owner));
        state.pending = Some(Review {
            ticket,
            load,
            at: Instant::now(),
        });
        Ok(preview)
    })
}

fn record(plan: &Transfer, reverse: bool) {
    let amount = format!("{} 位矮人 · {} 种物品", plan.bags.len(), plan.stock.len());
    let count = format!("{} 件", plan.units());
    crate::push_history(
        "backpack",
        if reverse {
            "撤销背包回仓"
        } else {
            "背包一键回仓"
        }
        .to_string(),
        amount,
        count,
        None,
        None,
    );
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn apply_bag_warehouse(owner: Owner, ticket: u64, ids: Vec<i32>) -> Value {
    owner.run(|p, _| {
        let mut state = SESSION.lock().map_err(|_| BUSY)?;
        let load = state.take(&owner, ticket)?;
        let locks = crate::checked_locks(owner.pid)?;
        let transfer = load.select(ids, &locks)?;
        transaction::run(p, &transfer, &locks, false)?;
        drop(locks);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let mut result = transfer.summary(false);
        result["ticket"] = json!(ticket);
        result["record"] = json!(id);
        record(&transfer, false);
        state.last = Some(Record { id, transfer });
        Ok(result)
    })
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn undo_bag_warehouse(owner: Owner, record_id: u64) -> Value {
    owner.run(|p, _| {
        let mut state = SESSION.lock().map_err(|_| BUSY)?;
        state.pending = None;
        let rec = state
            .last
            .as_ref()
            .filter(|v| v.id == record_id && v.transfer.owner == owner)
            .ok_or("未找到本局对应的回仓记录。")?;
        let locks = crate::checked_locks(owner.pid)?;
        transaction::run(p, &rec.transfer, &locks, true)?;
        drop(locks);
        let mut result = rec.transfer.summary(true);
        result["record"] = json!(rec.id);
        record(&rec.transfer, true);
        state.last = None;
        Ok(result)
    })
}
