//! F031. A visibility edit owns just the first byte of the flag record.
//! Keep each confirmed hidden row until its restoration is verified.
use crate::{resolve_resource_table, stock_session::Source};
use ctw_game::{item_offsets, Game, Item};
use ctw_memory::MemorySource;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

type Result<T> = std::result::Result<T, String>;
static JOURNAL: Mutex<Journal> = Mutex::new(Journal {
    source: None,
    rows: BTreeMap::new(),
});
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Mode {
    Show,
    ShowAll,
    Restore,
}

#[derive(Clone, Debug, PartialEq)]
struct Key {
    name: String,
    slot: u32,
}
#[derive(Default)]
struct Journal {
    source: Option<Source>,
    rows: BTreeMap<u32, Key>,
}
impl Journal {
    fn indices(&self, source: &Source) -> Vec<u32> {
        if self.source.as_ref() != Some(source) {
            return vec![];
        }
        self.rows.keys().copied().collect()
    }
    fn keep(&mut self, source: &Source, entries: impl Iterator<Item = (u32, Key)>) {
        for (i, key) in entries {
            if self.source.as_ref() != Some(source) {
                self.rows.clear();
                self.source = Some(source.clone());
            }
            self.rows.insert(i, key);
        }
    }
}
pub(super) fn shown(source: &Source) -> Value {
    JOURNAL
        .lock()
        .map(|j| json!(j.indices(source)))
        .unwrap_or(Value::Null)
}

struct Entry {
    index: u32,
    key: Key,
    flag: u32,
    original: [u8; 8],
}
impl Entry {
    fn matches<M: MemorySource>(&self, game: &Game<M>, value: u8) -> bool {
        let mut expected = self.original;
        expected[0] = value;
        game.peek_bytes(self.flag, 8).as_deref() == Some(expected.as_slice())
    }
}
fn inspect<M: MemorySource>(game: &Game<M>, begin: u32, row: &Item) -> Result<Entry> {
    let index = row.index as u32;
    if index >= item_offsets::MAX_SLOTS
        || row.slot != begin + index * game.reads.resource_size
        || game.peek_i32(row.slot + item_offsets::RESOURCE_ID) != Some(row.index)
        || game.resource_name(row.slot) != row.name_en
    {
        return Err("资源标识或位置发生变化".into());
    }
    let flag = row.slot + game.reads.shop - 4;
    let original: [u8; 8] = game
        .peek_bytes(flag, 8)
        .and_then(|v| v.try_into().ok())
        .ok_or("资源显示状态不完整")?;
    if original[0] > 1 || i32::from_le_bytes(original[4..8].try_into().unwrap()) != row.shop_qty {
        return Err("资源标记或每包数量发生变化，请刷新".into());
    }
    Ok(Entry {
        index,
        key: Key {
            name: row.name_en.clone(),
            slot: row.slot,
        },
        flag,
        original,
    })
}
fn apply<M: MemorySource>(
    game: &mut Game<M>,
    source: &Source,
    items: &[Item],
    requested: &[u32],
    mode: Mode,
    journal: &mut Journal,
) -> Result<Value> {
    source.world()?;
    if game.reads.steam.is_some() || game.mem.read_build().is_some() {
        return Err("当前构建只支持读取资源可见性".into());
    }
    source.check(items)?;
    let table = resolve_resource_table(game)?;
    let (begin, _, count) = table;
    let selected: BTreeSet<_> = requested.iter().copied().collect();
    if !items.first().is_some_and(|item| {
        item.table.start == begin
            && item.table.count == count
            && item.table.stride == game.reads.resource_size
    }) || (mode == Mode::ShowAll && count as usize != items.len())
        || requested.is_empty()
        || selected.len() != requested.len()
        || selected.last().is_some_and(|i| *i >= count)
    {
        return Err("资源目录不完整或选择重复、越界".into());
    }
    let show = mode != Mode::Restore;
    if !show && journal.source.as_ref() != Some(source) {
        return Err("没有可用于当前世界和目录的恢复记录".into());
    }
    let mut entries = Vec::with_capacity(requested.len());
    for item in items {
        let chosen = selected.contains(&(item.index as u32));
        if !chosen && mode != Mode::ShowAll {
            continue;
        }
        let entry = inspect(game, begin, item)?;
        let hidden = entry.original[0] == 0 && item.shop_qty > 0;
        if mode == Mode::ShowAll && chosen != hidden {
            return Err("全部隐藏项已变化，请重新确认".into());
        }
        if !chosen {
            continue;
        }
        if show && !hidden {
            return Err(format!("{} 已不属于隐藏资源", item.name_en));
        }
        if !show && journal.rows.get(&entry.index) != Some(&entry.key) {
            return Err("选中资源不属于本次显示记录，未恢复".into());
        }
        entries.push(entry);
    }
    if entries.len() != requested.len() || resolve_resource_table(game)? != table {
        return Err("资源表已变化，未提交".into());
    }
    let wanted = u8::from(show);
    let mut attempted = Vec::with_capacity(entries.len());
    let result = (|| -> Result<()> {
        for e in &entries {
            if e.original[0] == wanted {
                continue;
            }
            attempted.push(e);
            game.mem
                .write(e.flag, &[wanted])
                .map_err(|_| "可见性写入失败")?;
        }
        if resolve_resource_table(game)? != table
            || !entries.iter().all(|e| e.matches(game, wanted))
        {
            return Err("资源可见性或相邻字段读回不符".into());
        }
        Ok(())
    })();
    if let Err(error) = result {
        if resolve_resource_table(game) != Ok(table) {
            return Err(format!("{error}，目录已变化，未向旧位置回退，请核对本局"));
        }
        for e in attempted.iter().rev() {
            let _ = game.mem.write(e.flag, &e.original[..1]);
        }
        let uncertain: Vec<_> = attempted
            .iter()
            .filter(|e| !e.matches(game, e.original[0]))
            .collect();
        if uncertain.is_empty() {
            return Err(format!("{error}，已核对原值"));
        }
        if show {
            journal.keep(source, uncertain.iter().map(|e| (e.index, e.key.clone())));
        }
        return Err(format!(
            "{error}，{} 项恢复未确认，已保留恢复记录",
            uncertain.len()
        ));
    }
    if show {
        journal.keep(source, entries.iter().map(|e| (e.index, e.key.clone())))
    } else {
        for i in &selected {
            journal.rows.remove(i);
        }
    }
    let mut reply = source.reply();
    reply["indices"] = json!(selected);
    reply["visible"] = json!(show);
    reply["requested"] = json!(selected.len());
    reply["changed"] = json!(attempted.len());
    reply["shown"] = json!(journal.indices(source));
    reply["readback_ok"] = json!(true);
    Ok(reply)
}

pub(super) fn run(source: Source, indices: Vec<u32>, mode: Mode) -> Value {
    let result = (|| -> Result<Value> {
        let world = source.world()?;
        let mut process = world.open()?;
        let path = process.image_path();
        let base = process.base;
        let mut journal = JOURNAL.lock().map_err(|_| "显示记录不可用")?;
        let items = Game::new(&mut process, base).read_items(path.as_deref())?;
        let _frame = process
            .suspend()
            .map_err(|e| format!("无法核对同一帧的资源状态 · {e}"))?;
        world.check(&mut process)?;
        let data = apply(
            &mut Game::new(&mut process, base),
            &source,
            &items,
            &indices,
            mode,
            &mut journal,
        )?;
        world.check(&mut process)?;
        Ok(data)
    })();
    result.unwrap_or_else(|error| json!({"ok":false,"error":error}))
}
