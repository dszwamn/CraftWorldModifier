//! F042. Local file workflow for moving verified dynamic resource entries
//! into their own world's inventory. The scope never comes from live play.
use crate::{
    copy_output, inventory_copy::Source, reports, save_snapshots::digest, save_table, save_tables,
    SaveRecord,
};
use ctw_structure::save_objects::drops::{self, Census, Drop};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

pub(crate) mod archive;
#[cfg(test)]
mod tests;
type Result<T> = std::result::Result<T, String>;

struct Frame {
    at: usize,
    drops: Census,
}

impl Frame {
    fn read(raw: &[u8]) -> Result<Self> {
        let inventory = save_table(raw, false)?;
        let at = save_tables::inventory_start(&inventory)?;
        let drops = drops::inspect(raw, at)?;
        if inventory.len() != drops.stock.len()
            || inventory
                .iter()
                .any(|i| drops.stock.get(&i.id).copied().map(i64::from) != Some(i.value))
        {
            return Err("地面物品目录与本档库存不符".into());
        }
        Ok(Self { at, drops })
    }

    fn view(&self) -> Value {
        let names = crate::item_display_names(&crate::read_config());
        let mut stock = BTreeMap::new();
        let rows = self
            .drops
            .rows
            .iter()
            .map(|r| {
                stock.entry(&r.id).or_insert_with(
                    || json!({"title":names.get(&r.id.to_ascii_lowercase()).cloned().unwrap_or_else(|| r.id.clone()),"before":self.drops.stock[&r.id]}),
                );
                json!({"id":r.id,"serial":r.serial,"col":r.col,"row":r.row,"reason":r.protection})
            })
            .collect::<Vec<_>>();
        json!({"width":self.drops.width,"height":self.drops.height,"rows":rows,"stock":stock,
            "ready":self.drops.rows.iter().filter(|d|d.protection.is_none()).count()})
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Scope {
    Picked { serials: Vec<u32> },
    Circle { col: u32, row: u32, radius: u32 },
    World {},
}

impl Scope {
    fn select(&self, frame: &Census) -> Result<(Vec<u32>, usize)> {
        let mut picked = BTreeSet::new();
        match self {
            Self::Picked { serials } => {
                if serials.is_empty()
                    || serials.len() > frame.rows.len()
                    || serials.windows(2).any(|v| v[0] >= v[1])
                {
                    return Err("请按序号选择不重复的地面物品".into());
                }
                picked.extend(serials.iter().copied());
            }
            Self::Circle { col, row, radius } => {
                if *col as usize >= frame.width
                    || *row as usize >= frame.height
                    || !(1..=512).contains(radius)
                {
                    return Err("中心需在地图内，半径限 1 至 512 格".into());
                }
            }
            Self::World {} => {}
        }
        let within = |r: &Drop| match self {
            Self::Picked { .. } => picked.contains(&r.serial),
            Self::Circle { col, row, radius } => {
                let x = u64::from(r.col.abs_diff(*col as i32));
                let y = u64::from(r.row.abs_diff(*row as i32));
                x * x + y * y <= u64::from(*radius).pow(2)
            }
            Self::World {} => true,
        };
        let mut ids = vec![];
        let mut protected = 0;
        for r in frame.rows.iter().filter(|r| within(r)) {
            if r.protection.is_some() {
                protected += 1;
            } else {
                ids.push(r.serial);
            }
        }
        if !picked.is_empty() && ids.len() != picked.len() {
            return Err("勾选项缺失、序号错误或包含需要保留的记录".into());
        }
        if ids.is_empty() {
            return Err("范围内没有可收集的记录".into());
        }
        ids.sort_unstable();
        Ok((ids, protected))
    }
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct StockChange {
    id: String,
    before: u32,
    amount: u32,
    after: u32,
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Project {
    format: String,
    file: String,
    source_sha256: String,
    copy_sha256: String,
    scope: Scope,
    serials: Vec<u32>,
    stock: Vec<StockChange>,
    kept: usize,
    protected: usize,
    same_cell_kept: usize,
    objects: usize,
    residents: usize,
    creatures: usize,
    quests: usize,
    moved_links: usize,
    source_bytes: usize,
    copy_bytes: usize,
}

struct Review {
    project: Project,
    revision: String,
    copy: Vec<u8>,
}

fn technology(rows: &[SaveRecord]) -> Vec<(&str, i64, u32)> {
    rows.iter()
        .map(|r| (r.id.as_str(), r.value, r.progress.to_bits()))
        .collect()
}

impl Review {
    fn build(file: &str, raw: &[u8], frame: &Frame, scope: Scope) -> Result<Self> {
        let (serials, protected) = scope.select(&frame.drops)?;
        let moved = drops::collect(raw, frame.at, &serials)?;
        let copy = moved.bytes;
        save_tables::check(&copy, Some(file))?;
        let after = save_table(&copy, false)?;
        let tech = save_table(raw, true)?;
        let tech_after = save_table(&copy, true)?;
        if save_tables::inventory_start(&after)? + drops::RECORD_SIZE * serials.len() != frame.at
            || technology(&tech) != technology(&tech_after)
            || after.len() != frame.drops.stock.len()
        {
            return Err("收集后的库存边界或科技表与原档不符".into());
        }
        let mut stock = vec![];
        for r in &after {
            let before = *frame
                .drops
                .stock
                .get(&r.id)
                .ok_or("收集后物品标识发生变化")?;
            let amount = moved.added.get(&r.id).copied().unwrap_or(0);
            if i64::from(before) + i64::from(amount) != r.value {
                return Err("收集前后库存差异与所选记录不符".into());
            }
            if amount != 0 {
                stock.push(StockChange {
                    id: r.id.clone(),
                    before,
                    amount,
                    after: r.value as u32,
                });
            }
        }
        if stock.iter().map(|r| r.amount as usize).sum::<usize>() != serials.len()
            || moved.kept + serials.len() != frame.drops.rows.len()
        {
            return Err("地面减少数与库存增加数不相等".into());
        }
        let project = Project {
            format: "ctw-ground-collection/1".into(),
            file: file.into(),
            source_sha256: digest(raw),
            copy_sha256: digest(&copy),
            scope,
            serials,
            stock,
            kept: moved.kept,
            protected,
            same_cell_kept: moved.same_cell_kept,
            objects: moved.objects,
            residents: moved.residents,
            creatures: moved.creatures,
            quests: moved.quests,
            moved_links: moved.links,
            source_bytes: raw.len(),
            copy_bytes: copy.len(),
        };
        let revision = digest(&serde_json::to_vec(&project).map_err(|e| e.to_string())?);
        Ok(Self {
            project,
            revision,
            copy,
        })
    }
    fn reply(&self) -> Value {
        json!({"ok":true,"read_only":true,"verified_rollback":true,"revision":self.revision,"project":self.project})
    }
}
fn response(result: Result<Value>) -> Value {
    result.unwrap_or_else(|error| json!({"ok":false,"read_only":true,"error":error}))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn read_saved_drops(source: Source) -> Value {
    response(source.read(&crate::save_roots()).and_then(|raw|{
        let frame=Frame::read(&raw)?;
        let radius=crate::local_data::file_root().as_deref().and_then(crate::magic_copy::collection_radius);
        Ok(json!({"ok":true,"read_only":true,"source":source,"data":frame.view(),"radius":radius,"size":raw.len()}))
    }))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn preview_saved_collection(source: Source, scope: Scope) -> Value {
    response(source.read(&crate::save_roots()).and_then(|raw| {
        let frame = Frame::read(&raw)?;
        Ok(Review::build(source.file(), &raw, &frame, scope)?.reply())
    }))
}

fn adjacent(backup: &[u8], current: &[u8]) -> Result<Value> {
    let before = Frame::read(backup)?.drops;
    let after = Frame::read(current)?.drops;
    if (before.width, before.height) != (after.width, after.height) {
        return Err("两份地图尺寸不同".into());
    }
    let old = before
        .rows
        .iter()
        .map(|r| (r.serial, r))
        .collect::<BTreeMap<_, _>>();
    // The serial alone cannot identify an object in two files. Different
    // markers or resource codes count as distinct entries, not movement.
    let mut by_type = BTreeMap::<&str, [usize; 5]>::new();
    for row in &before.rows {
        by_type.entry(&row.id).or_default()[0] += 1;
    }
    let mut conflicts = 0;
    let names = crate::item_display_names(&crate::read_config());
    for row in &after.rows {
        let stats = by_type.entry(&row.id).or_default();
        stats[1] += 1;
        if let Some(prior) = old.get(&row.serial) {
            if !matches!(row.marker, 0 | u64::MAX)
                && prior.marker == row.marker
                && prior.id == row.id
            {
                stats[2] += 1;
                if (row.col, row.row) != (prior.col, prior.row) {
                    stats[3] += 1;
                }
            } else {
                conflicts += 1;
                stats[4] += 1;
            }
        }
    }
    let items=by_type.into_iter().map(|(id,[previous,current,paired,moved,different])|
        json!({"id":id,"title":names.get(&id.to_ascii_lowercase()).cloned().unwrap_or_else(|| id.to_owned()),"previous":previous,"current":current,"paired":paired,"moved":moved,
            "different":different,"before":before.stock.get(id),"after":after.stock.get(id)})).collect::<Vec<_>>();
    Ok(
        json!({"ok":true,"read_only":true,"same_world_confirmed":false,"source_sha256":digest(current),
        "backup_sha256":digest(backup),"width":after.width,"height":after.height,"previous":before.rows.len(),
        "current":after.rows.len(),"conflicts":conflicts,"items":items}),
    )
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn compare_saved_drops(source: Source) -> Value {
    response(source.with_adjacent(&crate::save_roots(), adjacent))
}
