//! Keep the local catalog, the selected save and the current quest queue separate.
use crate::{
    local_data, quests,
    save_quests::{self, Research},
    GAME_EXE,
};
use ctw_memory::{LiveProcess, MemorySource, STEAM_27408575, STEAM_27501645, STEAM_27594712};
use serde_json::{json, Value};
type Result<T> = std::result::Result<T, String>;
pub(crate) mod comparison;
mod reader;

// Having a readable world alone does not establish the QuestInstance and
// QuestRequire layouts. Keep the log and the comparison on the same allowlist.
fn quest_build(build: Option<u32>) -> Result<u32> {
    match build {
        Some(id @ (STEAM_27408575 | STEAM_27501645 | STEAM_27594712)) => Ok(id),
        _ => Err("本局任务暂仅支持已适配的 Steam 版本，可查看存档任务或本地定义".into()),
    }
}

fn capture<M: MemorySource>(
    process: &mut M,
    base: u32,
) -> Result<(reader::Snapshot, crate::MapDimensions)> {
    let build = quest_build(process.read_build())?;
    let dims = crate::map_dimensions(process, base)?;
    let game = ctw_game::Game::new(process, base);
    if game.reads.steam != Some(build) {
        return Err("读取期间游戏版本已变化，请刷新连接".into());
    }
    let reading = reader::stable(&game, dims.1)?;
    if !crate::map_source_unchanged(process, base, dims) || process.read_build() != Some(build) {
        return Err("读取期间地图已变化，请刷新本局任务".into());
    }
    Ok((reading, dims))
}

fn present(reading: &reader::Snapshot, catalog: &Value) -> Result<Value> {
    let mut log = save_quests::summary(&reading.journal, catalog);
    save_quests::add_research(&mut log, reading.research.as_ref(), &reading.journal);
    let mut pending = 0usize;
    for row in log["rows"].as_array_mut().ok_or("未读取到任务表")? {
        let id = row["id"].as_str().ok_or("任务 ID 缺失")?;
        let status = reading.flags.get(id).ok_or("任务状态与名单不一致")?;
        pending += usize::from(status.pending.is_some());
        row["pending_position"] = json!(status.pending);
        row["marked_done"] = json!(status.done);
        row["marked_read"] = json!(status.read);
    }
    log["pending"] = json!(pending);
    Ok(log)
}

fn current() -> Result<Value> {
    let mut process =
        LiveProcess::attach(GAME_EXE).map_err(|e| format!("请先连接并进入存档世界。{e}"))?;
    let base = process.base;
    let catalog = quests::catalog(local_data::file_root().as_deref());
    let (reading, (data, _, width, height, w, h)) = capture(&mut process, base)?;
    let log = present(&reading, &catalog)?;
    Ok(
        json!({"ok":true,"read_only":true,"live":true,"pid":process.pid,
      "build":process.read_only_build(),
      "width":width,"height":height,"signature":crate::map_signature(data,width,height,w,h),
      "captured_ms":crate::now_ms(),"journal":log,"reward_claimed":null}),
    )
}

#[tauri::command(async)]
pub(super) fn get_live_quest_log() -> Value {
    current().unwrap_or_else(|error| json!({"ok":false,"read_only":true,"live":true,"error":error}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Requires a supported Steam world and an explicitly selected matching save"]
    fn compare_current_to_selected_save() {
        let path = std::env::var_os("CTW_LIVE_QUEST_COMPARE").expect("select the matching save");
        let bytes = crate::save_map::stable_file(std::path::Path::new(&path)).unwrap();
        let mut file = ctw_structure::quest_log::parse(&bytes).unwrap();
        let mut process = LiveProcess::attach(GAME_EXE).unwrap();
        let base = process.base;
        let (mut current, dims) = capture(&mut process, base).unwrap();
        let log = present(
            &current,
            &quests::catalog(local_data::file_root().as_deref()),
        )
        .unwrap();
        println!(
            "live {}x{}: total={} listed={} pending={} definitions={} technology={} evidence={}",
            dims.2,
            dims.3,
            log["count"],
            log["listed"],
            log["pending"],
            log["known"],
            log["technology"],
            log["evidence"]
        );
        assert_eq!(
            Some(bytes),
            crate::save_map::stable_file(std::path::Path::new(&path))
        );
        assert!(
            current.research.is_some() || log["technology"] == 0,
            "missing live technology table"
        );
        file.records.sort_by(|a, b| a.id.cmp(&b.id));
        current.journal.records.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(file.listed, current.journal.listed);
        assert_eq!(file.records.len(), current.journal.records.len());
        for (a, b) in file.records.iter().zip(&current.journal.records) {
            assert_eq!(a, b);
        }
        for task in log["rows"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["listed"] == true)
        {
            println!(
                "{} {} progress={} research={} done={} read={}",
                task["position"],
                task["id"],
                task["progress"],
                task["research"],
                task["marked_done"],
                task["marked_read"]
            );
        }
        assert_eq!(
            log["technology"].as_u64().unwrap(),
            log["evidence"]["linked"].as_u64().unwrap()
                + log["evidence"]["unresolved"].as_u64().unwrap()
        );
    }

    #[test]
    #[ignore = "需要已载入世界的 Steam 27594712，仅通过本局任务命令读取，不需要指定存档"]
    fn current_27594712_read_only_snapshot() {
        let log = get_live_quest_log();
        assert_eq!(log["ok"], true, "本局任务读取失败：{}", log["error"]);
        assert_eq!(log["build"], STEAM_27594712);
        assert_eq!(log["live"], true);
        assert_eq!(log["read_only"], true);
        assert_eq!(log.get("reward_claimed"), Some(&Value::Null));
        assert!(log["pid"].as_u64().is_some_and(|pid| pid > 0));
        let (width, height) = (
            log["width"].as_u64().unwrap(),
            log["height"].as_u64().unwrap(),
        );
        assert!((1..=1000).contains(&width) && (1..=1000).contains(&height));
        assert!(log["signature"]
            .as_str()
            .unwrap()
            .contains(&format!(":{width}x{height}:")));
        let journal = &log["journal"];
        let rows = journal["rows"].as_array().unwrap();
        let mut pending = Vec::new();
        let mut listed = 0;
        let mut technology = 0;
        let mut unknown = 0;
        for row in rows {
            assert!(row["marked_read"].is_boolean() && row["marked_done"].is_boolean());
            if row["listed"] == true {
                listed += 1;
                assert_eq!(row["position"], listed);
                assert!(row["pending_position"].is_null());
            } else {
                assert!(row["position"].is_null());
                if let Some(position) = row["pending_position"].as_u64() {
                    pending.push(position);
                }
            }
            technology += usize::from(row["source"] == "technology");
            unknown += row["requirements"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|req| req["kind"] == "unknown")
                .count();
        }
        pending.sort_unstable();
        assert!(pending.iter().copied().eq(1..=pending.len() as u64));
        assert_eq!(journal["count"], rows.len());
        assert_eq!(journal["listed"], listed);
        assert_eq!(journal["pending"], pending.len());
        assert_eq!(journal["technology"], technology);
        assert_eq!(
            technology as u64,
            journal["evidence"]["linked"].as_u64().unwrap()
                + journal["evidence"]["unresolved"].as_u64().unwrap()
        );
        eprintln!("Steam 27594712 {width}x{height}: total={} listed={listed} pending={} technology={technology} unknown_conditions={unknown}",
            rows.len(), pending.len());
    }

    #[test]
    #[ignore = "Requires an open Steam 27501645 world, read only"]
    fn current_275_read_only_snapshot() {
        let log = current().unwrap();
        assert_eq!(log["build"], STEAM_27501645);
        assert_eq!(log["read_only"], true);
        assert_eq!(log["live"], true);
        let journal = &log["journal"];
        println!(
            "Steam {} live quest snapshot: total={} listed={} pending={} known={} technology={} linked={} unresolved={}",
            log["build"],
            journal["count"],
            journal["listed"],
            journal["pending"],
            journal["known"],
            journal["technology"],
            journal["evidence"]["linked"],
            journal["evidence"]["unresolved"],
        );
        assert_eq!(
            journal["technology"],
            json!(
                journal["evidence"]["linked"].as_u64().unwrap()
                    + journal["evidence"]["unresolved"].as_u64().unwrap()
            )
        );
    }
}
