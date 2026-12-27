//! Explicit, read-only comparison of a selected disk journal and a fresh
//! observation. The disk save need not belong to the current session.
use super::{capture, quest_build, save_quests, LiveProcess, Research, Result, GAME_EXE};
use crate::{save_map::Selected, world_activity::fields};
use ctw_structure::{
    quest_log::{self, Journal},
    save_map, world_fields,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn paired_research(
    file: &Journal,
    file_table: Option<&Research>,
    now: &Journal,
    live_table: Option<&Research>,
) -> Value {
    let collect = |journal: &Journal, table: Option<&Research>| {
        journal
            .records
            .iter()
            .filter_map(|row| {
                let tech = save_quests::technology(row)?;
                let at = row.requirements.first()?.research;
                Some((
                    row.id.clone(),
                    (tech.to_owned(), at, Research::lookup(table, tech, at)),
                ))
            })
            .collect::<BTreeMap<_, _>>()
    };
    let before = collect(file, file_table);
    let after = collect(now, live_table);
    let mut compared = 0usize;
    let mut changes = Vec::new();
    let mut unresolved = Vec::new();
    for (id, (tech, at, a)) in &before {
        let Some((next, other, b)) = after.get(id) else {
            continue;
        };
        // A task with a relocated target is already reported in requirements.
        // Don't infer progress across two different or ambiguous targets.
        if tech != next || at != other || a["status"] != "matched" || b["status"] != "matched" {
            unresolved.push(id);
            continue;
        }
        compared += 1;
        if a != b {
            changes.push(json!({"id":id,"tech":tech,"before":a,"after":b}));
        }
    }
    json!({"compared":compared,"changes":changes,"unresolved":unresolved})
}

fn check_map(width: usize, height: usize, dims: crate::MapDimensions) -> Result<()> {
    if width != dims.2 as usize || height != dims.3 as usize {
        return Err(format!(
            "地图尺寸不同，存档 {width} × {height}，本局 {} × {}。请重新选择世界文件。",
            dims.2, dims.3
        ));
    }
    Ok(())
}

fn checked_build(
    expected_pid: u32,
    expected_build: u32,
    pid: u32,
    loaded_build: Option<u32>,
) -> Result<u32> {
    if expected_pid == 0 || pid != expected_pid {
        return Err("游戏进程已切换，请刷新连接".into());
    }
    let actual = quest_build(loaded_build)?;
    if actual != expected_build {
        return Err("游戏构建已变化，请刷新连接后重新对照".into());
    }
    Ok(actual)
}

fn run(source: &Selected, pid: u32, build: u32) -> Result<Value> {
    if pid == 0 || quest_build(Some(build)).is_err() {
        return Err("本局对照需要连接已适配的 Steam 版本并进入存档世界".into());
    }
    let roots = crate::save_roots();
    let bytes = source.read(&roots)?;
    let file = quest_log::parse(&bytes)?;
    let grid = save_map::decode(&bytes)?;
    let file_table = Research::read(&bytes).ok();
    let disk_fields = world_fields::parse(&bytes);
    let mut process =
        LiveProcess::attach(GAME_EXE).map_err(|e| format!("请先进入存档世界。{e}"))?;
    let build = checked_build(pid, build, process.pid, process.read_only_build())?;
    let base = process.base;
    let (first, dims) = capture(&mut process, base)?;
    check_map(grid.width, grid.height, dims)?;
    let events = match (disk_fields, fields::capture(&mut process, base)) {
        (Ok(old), Ok((new, world))) if world == dims => {
            let mut result = json!(world_fields::compare(&old, &new));
            result["ok"] = json!(true);
            result
        }
        (_, Ok((_, world))) if world != dims => return Err("世界已切换，请重新对照".into()),
        (Err(error), _) => json!({"ok":false,"error":format!("存档 · {error}")}),
        (_, Err(error)) => json!({"ok":false,"error":format!("本局 · {error}")}),
        _ => return Err("无法确定本局世界来源".into()),
    };
    let captured_ms = crate::now_ms();
    let (last, end) = capture(&mut process, base)?;
    if first != last || dims != end {
        return Err("对照期间任务、科技或地图发生变化，请重试".into());
    }
    let tasks = save_quests::compare(&file, &last.journal);
    let research = paired_research(
        &file,
        file_table.as_ref(),
        &last.journal,
        last.research.as_ref(),
    );
    if source.read(&roots)? != bytes || !crate::map_source_unchanged(&mut process, base, dims) {
        return Err("对照期间所选文件或本局世界发生变化，请重新读取".into());
    }
    let (data, _, width, height, w, h) = dims;
    Ok(
        json!({"ok":true,"read_only":true,"live":true,"same_world_confirmed":false,"reward_claimed":null,
        "source":source,"build":build,"pid":process.pid,"signature":crate::map_signature(data,width,height,w,h),
        "width":width,"height":height,"captured_ms":captured_ms,"quests":tasks,"fields":events,"research":research,
        "before_count":file.records.len(),"after_count":last.journal.records.len()}),
    )
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn compare_live_save_quests(source: Selected, pid: u32, build: u32) -> Value {
    run(&source, pid, build)
        .unwrap_or_else(|error| json!({"ok":false,"read_only":true,"error":error}))
}

#[cfg(test)]
mod tests;
