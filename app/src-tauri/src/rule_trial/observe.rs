//! Collect requested values through the existing read-only readers, under
//! one world identity. Unrequested expensive sources are not scanned.
use super::{Entry, Result, Sample};
use crate::{map_dimensions, map_source_unchanged, runtime_checks, save_snapshots::digest};
use ctw_memory::LiveProcess;
use serde_json::json;

pub(super) fn read(entries: &[Entry]) -> Result<Sample> {
    let mut process =
        LiveProcess::attach(crate::GAME_EXE).map_err(|_| "游戏未连接，可使用样例试算")?;
    let (pid, base, image) = (process.pid, process.base, process.image_path());
    let dims = map_dimensions(&mut process, base)?;
    let mut sample = Sample {
        pid,
        ..Default::default()
    };
    let want = |domain: &str| entries.iter().any(|r| r.domain == domain);
    let mut identity = json!([pid, dims]);
    if ["gold", "mana", "maximum", "xp"]
        .iter()
        .any(|key| want(key))
    {
        let b = runtime_checks::read_basics_from(&mut process, base, pid, image.as_deref());
        if b.pid != Some(pid) {
            return Err("基础数据来源已变化".into());
        }
        if let Some(n) = b.gold {
            sample.values.insert("gold".into(), n as f64);
        }
        if let (Some(cur), Some(max)) = (b.mana_current, b.mana_max) {
            if max > 0. && cur >= 0. && cur <= max {
                sample.values.insert("mana".into(), cur as f64);
                sample.values.insert("maximum".into(), max as f64);
            }
        }
        if let (Some(first), Some(n), Some(next)) = (b.level_start_xp, b.xp, b.xp_next) {
            if (first..next).contains(&n) {
                sample.values.insert("xp".into(), n as f64);
                sample.level = b.level
            }
        }
    }
    if entries.iter().any(|r| r.rule.item.is_some()) {
        let items = ctw_game::Game::new(&mut process, base).read_items(image.as_deref())?;
        let catalog = crate::hidden_catalog::catalog_token(pid, &items).ok_or("物品表不完整")?;
        identity = json!([identity, catalog]);
        for e in entries {
            let Some(id) = &e.rule.item else { continue };
            let mut found = items.iter().filter(|v| v.name_en.eq_ignore_ascii_case(id));
            let row = found.next().ok_or_else(|| format!("找不到物资 {id}"))?;
            if found.next().is_some() || row.qty < 0 {
                return Err(format!("物资 {id} 数量无效或不唯一"));
            }
            sample.values.insert(e.domain.clone(), row.qty as f64);
        }
    }
    if want("game_time") || want("game_speed") {
        let t = crate::read_time_from(&mut process);
        if !t.ok || t.pid != Some(pid) {
            return Err("当前时刻或速度不可读".into());
        }
        sample.cycle = t.cycle.map(f64::from);
        if let Some(n) = t.current {
            sample.values.insert("game_time".into(), n as f64);
        }
        if let (Some(n), Some(active)) = (t.speed, t.active_speed) {
            if crate::save_project::basics::valid_speed(n)
                && (active == 0. || crate::save_project::basics::valid_speed(active))
            {
                sample.values.insert("game_speed".into(), n as f64);
                sample.paused = active == 0.;
            }
        }
    }
    if want("countdown") {
        let state = crate::read_waves_from(&mut process, base)?;
        if state["enabled"] != 1 || !state["phase"].is_string() {
            return Err("本局红门未启用或阶段未确认".into());
        }
        sample.phase = state["state"].as_u64();
        sample.wave_id = state["manager"].as_str().map(str::to_owned);
        sample.values.insert(
            "countdown".into(),
            state["countdown"].as_f64().ok_or("红门计时无效")?,
        );
    }
    if want("pandora") {
        let state = crate::read_pandora_status(&mut process);
        if state["ok"] != true
            || state["pid"] != pid
            || state["read_only"] != true
            || state["chest_exists"] != false
        {
            if state["chest_exists"] == true {
                return Err("潘多拉盒已出现，已停止试算".into());
            }
            return Err(format!(
                "潘多拉已停止试算 · {}",
                state["reason"]
                    .as_str()
                    .or_else(|| state["error"].as_str())
                    .unwrap_or("生成器未确认")
            ));
        }
        sample.spawner = state["spawner"].as_str().map(str::to_owned);
        sample.chests = state["chest_count"].as_u64();
        sample.values.insert(
            "pandora".into(),
            state["countdown_seconds"]
                .as_f64()
                .ok_or("潘多拉计时无效")?,
        );
    }
    if !map_source_unchanged(&mut process, base, dims) {
        return Err("读取期间世界变化，已停止试算".into());
    }
    sample.world = digest(identity.to_string().as_bytes());
    Ok(sample)
}
