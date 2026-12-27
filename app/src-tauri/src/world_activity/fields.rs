//! Typed world event values. Sample only the current world's owned component.
//! Never substitute a save when the current component is unavailable.
use super::field;
use ctw_game::{valid_runtime_pointer, Game};
use ctw_memory::{LiveProcess, MemorySource};
use ctw_structure::world_fields::{self, Field, Fields, LIMIT};
use serde_json::{json, Value};
use std::collections::BTreeSet;
type Result<T> = std::result::Result<T, String>;
const BAD: &str = "本局事件记录不完整或正在变化，请刷新";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BlackboardLayout {
    root: u32,
    primary: u32,
    singleton: u32,
    debugger: u32,
}

const STEAM_27408575_LAYOUT: BlackboardLayout = BlackboardLayout {
    root: 0xe7e434,
    primary: 0xc3c3f8,
    singleton: 0xc3c438,
    debugger: 0xc3c440,
};

// CraftWorld_steam.pdb 61AC04F1-CCDB-4192-8502-1C333FE5F852, age 2.
// `reference` is the Blackboard singleton pointer in section 3. The three
// vtables are in section 2. Blackboard remains 216 bytes in this image, and
// its map node/data types remain the layouts consumed below.
const STEAM_27501645_LAYOUT: BlackboardLayout = BlackboardLayout {
    root: 0xe8fad4,
    primary: 0xc4c408,
    singleton: 0xc4c448,
    debugger: 0xc4c450,
};

// Steam 27594712, CraftWorld_steam.pdb F4DAB38A-5BDE-4944-902E-0CBAD83BE2AD, age 1.
// Blackboard (TPI 0xFEAC): GameBehaviour, SingletonBehaviour and Debugger
// at 0/176/180; dictionary at 208, size 216. Each symbol is build-specific.
const STEAM_27594712_LAYOUT: BlackboardLayout = BlackboardLayout {
    root: 0xe90acc,
    primary: 0xc4d408,
    singleton: 0xc4d448,
    debugger: 0xc4d450,
};

fn layout_for(build: Option<u32>) -> Result<BlackboardLayout> {
    match build {
        Some(ctw_memory::STEAM_27408575) => Ok(STEAM_27408575_LAYOUT),
        Some(ctw_memory::STEAM_27501645) => Ok(STEAM_27501645_LAYOUT),
        Some(ctw_memory::STEAM_27594712) => Ok(STEAM_27594712_LAYOUT),
        _ => Err("此版本暂不支持世界事件字段读取".into()),
    }
}

pub(crate) fn describe(fields: &Fields) -> Value {
    describe_with_flags(fields, None)
}

fn describe_with_flags(fields: &Fields, changed: Option<&BTreeSet<String>>) -> Value {
    let rows = fields
        .iter()
        .map(|(key, entry)| {
            let mut row = json!({"key":key,"entry":entry});
            if let Some(flags) = changed {
                row["is_changed"] = json!(flags.contains(key));
            }
            row
        })
        .collect::<Vec<_>>();
    let mut report = json!({"ok":true,"count":rows.len(),"rows":rows,
        "unset":fields.values().filter(|f|matches!(f,Field::Unset)).count(),
        "unsupported":fields.values().filter(|f|matches!(f,Field::Unsupported(_))).count()});
    if let Some(flags) = changed {
        report["changed_count"] = json!(flags.len());
    }
    report
}

pub(crate) fn from_save(raw: &[u8]) -> Value {
    match world_fields::parse(raw) {
        Ok(fields) => describe(&fields),
        Err(error) => json!({"ok":false,"error":error}),
    }
}
pub(crate) fn compare_files(before: &[u8], after: &[u8]) -> Value {
    match world_fields::compare_files(before, after) {
        Ok(delta) => {
            let mut response = json!(delta);
            response["ok"] = json!(true);
            response
        }
        Err(error) => json!({"ok":false,"error":error}),
    }
}

#[derive(Debug, PartialEq)]
struct Observation {
    component: u32,
    owner: u32,
    head: u32,
    nodes: BTreeSet<u32>,
    fields: Fields,
    // Native Blackboard::Data::isChanged, independent of save-file comparisons.
    changed: Option<BTreeSet<String>>,
}

impl Observation {
    fn report(&self) -> Value {
        describe_with_flags(&self.fields, self.changed.as_ref())
    }
}

fn observe<M: MemorySource>(game: &Game<'_, M>, world: u32) -> Result<Observation> {
    let layout = layout_for(game.reads.steam)?;
    let latest = game.reads.steam == Some(ctw_memory::STEAM_27594712);
    let read = |p: u32, n: usize| -> Result<Vec<u8>> {
        let end = p.checked_add((n - 1) as u32).ok_or(BAD)?;
        if !valid_runtime_pointer(p as i32)
            || !valid_runtime_pointer(end as i32)
            || p % 4 != 0
            || n > 65536
        {
            return Err(BAD.into());
        }
        game.peek_bytes(p, n)
            .filter(|v| v.len() == n)
            .ok_or_else(|| BAD.into())
    };
    let root = game.base.checked_add(layout.root).ok_or(BAD)?;
    let component = field(&read(root, 4)?, 0);
    let raw = read(component, 216)?;
    if field(&raw, 0) != game.base.checked_add(layout.primary).ok_or(BAD)?
        || field(&raw, 176) != game.base.checked_add(layout.singleton).ok_or(BAD)?
        || field(&raw, 180) != game.base.checked_add(layout.debugger).ok_or(BAD)?
        || raw[64..67] != [1, 1, 0]
        || raw[168] != 0
    {
        return Err("世界事件组件尚未就绪".into());
    }
    let owner = field(&raw, 16);
    let obj = read(owner, 168)?;
    let begin = field(&obj, 128);
    let end = field(&obj, 132);
    let capacity = field(&obj, 136);
    let span = end
        .checked_sub(begin)
        .filter(|&v| v > 0 && v <= 4096 && v % 4 == 0)
        .ok_or(BAD)?;
    if field(&obj, 108) != world
        || obj[122] != 0
        || obj[166] != 0
        || obj[167] != 0
        || capacity < end
        || (latest && (capacity % 4 != 0 || !valid_runtime_pointer(capacity as i32)))
        || read(begin, span as usize)?
            .chunks_exact(4)
            .filter(|v| field(v, 0) == component)
            .count()
            != 1
    {
        return Err("事件记录与当前世界不一致".into());
    }
    let head = field(&raw, 208);
    let count = field(&raw, 212) as usize;
    if count > LIMIT {
        return Err("本局事件字段数量异常".into());
    }
    let root_node = read(head, 16)?;
    if root_node[13] != 1 {
        return Err(BAD.into());
    }
    let min = field(&root_node, 0);
    let max = field(&root_node, 8);
    let mut stack = vec![(field(&root_node, 4), head)];
    let mut nodes = BTreeSet::new();
    let mut fields = Fields::new();
    let mut changed = latest.then(BTreeSet::new);
    // 27594712 TPI 0xC92A node._Myval + 0xE739 pair.second + 0xFEBF Data.isChanged.
    const CHANGED: usize = 16 + 32 + 48;
    while let Some((ptr, parent)) = stack.pop() {
        if ptr == head {
            continue;
        }
        if nodes.len() >= count || !nodes.insert(ptr) {
            return Err(BAD.into());
        }
        let node = read(ptr, if latest { CHANGED + 1 } else { 72 })?;
        if node[13] != 0 || field(&node, 4) != parent || node[12] > 1 {
            return Err(BAD.into());
        }
        let n = field(&node, 36) as usize;
        let cap = field(&node, 40) as usize;
        if n == 0 || n > 128 || cap < n || !(15..=1024).contains(&cap) {
            return Err(BAD.into());
        }
        let bytes = if cap == 15 {
            node[20..20 + n + 1].to_vec()
        } else {
            read(field(&node, 20), n + 1)?
        };
        let name = world_fields::key(bytes.strip_suffix(&[0]).ok_or(BAD)?)?;
        let entry = world_fields::decode(field(&node, 48), &node[56..72])?;
        if let Some(flags) = &mut changed {
            match node[CHANGED] {
                0 => {}
                1 => {
                    flags.insert(name.clone());
                }
                _ => return Err("世界事件字段变更标记无效".into()),
            }
        }
        if fields.insert(name, entry).is_some() {
            return Err("本局存在重复事件字段".into());
        }
        stack.push((field(&node, 0), ptr));
        stack.push((field(&node, 8), ptr));
    }
    if nodes.len() != count
        || [min, max].iter().any(|p| {
            if count == 0 {
                *p != head
            } else {
                !nodes.contains(p)
            }
        })
        || field(&read(root, 4)?, 0) != component
        || read(head, 16)? != root_node
    {
        return Err(BAD.into());
    }
    Ok(Observation {
        component,
        owner,
        head,
        nodes,
        fields,
        changed,
    })
}

fn capture_observation<M: MemorySource>(
    process: &mut M,
    base: u32,
) -> Result<(Observation, crate::MapDimensions)> {
    let build = process.read_build();
    layout_for(build)?;
    let dims = crate::map_dimensions(process, base)?;
    let game = Game::new(process, base);
    if game.reads.steam != build {
        return Err(BAD.into());
    }
    let first = observe(&game, dims.1)?;
    if observe(&game, dims.1)? != first
        || !crate::map_source_unchanged(process, base, dims)
        || process.read_build() != build
    {
        return Err(BAD.into());
    }
    Ok((first, dims))
}

pub(crate) fn capture<M: MemorySource>(
    process: &mut M,
    base: u32,
) -> Result<(Fields, crate::MapDimensions)> {
    capture_observation(process, base).map(|(snapshot, dims)| (snapshot.fields, dims))
}

fn current() -> Result<Value> {
    let mut process = LiveProcess::attach(crate::GAME_EXE).map_err(|e| e.to_string())?;
    let base = process.base;
    let (values, (data, _, width, height, w, h)) = capture_observation(&mut process, base)?;
    Ok(
        json!({"ok":true,"live":true,"read_only":true,"build":process.read_only_build(),
       "pid":process.pid,"captured_ms":crate::now_ms(),"fields":values.report(),
       "width":width,"height":height,"signature":crate::map_signature(data,width,height,w,h)}),
    )
}
#[tauri::command(async)]
pub(crate) fn get_live_world_fields() -> Value {
    current().unwrap_or_else(|error| json!({"ok":false,"read_only":true,"live":true,"error":error}))
}
#[cfg(test)]
mod tests;
