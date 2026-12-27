//! Saved evidence: exact spawner layout, typed chests, and the world clock.
//! The interval is a what-if input, never a measured Pandora countdown.
use super::track::{remaining, MAX};
use crate::{
    inventory_copy::Source,
    save_project::basics::{standard_cycle, CYCLE},
    save_snapshots::digest,
};
use ctw_structure::save_objects::{
    chronicle::Log,
    pandora::{observe, observe_with_history, Saved},
};
use serde_json::{json, Value};
use std::path::PathBuf;

fn interval(before: &Saved, after: &Saved, standard: bool) -> Result<f64, &'static str> {
    if !before.spawner || !after.spawner {
        return Err("有一份存档未确认生成器");
    }
    for sample in [before, after] {
        if sample.chest_flag != Some(!sample.chests.is_empty()) {
            return Err("盒子标记缺失或与独立对象不符");
        }
    }
    if !before.chests.is_empty() || !after.chests.is_empty() {
        return Err("存档或备份中已有潘多拉盒");
    }
    if before.event_flag.is_none() || after.event_flag.is_none() {
        return Err("潘多拉事件标记缺失，无法核对间隔");
    }
    if before.event_flag == Some(true) || after.event_flag == Some(true) {
        return Err("无盒，但潘多拉事件标记仍开启");
    }
    if !standard
        || ![before.elapsed, after.elapsed]
            .iter()
            .all(|n| (0.0..f64::from(CYCLE)).contains(n))
    {
        return Err("未核实标准昼夜周期或保存时刻越界");
    }
    let days = i64::from(after.day) - i64::from(before.day);
    let gap = days as f64 * f64::from(CYCLE) + after.elapsed - before.elapsed;
    if gap <= 0. {
        return Err("备份到当前的世界时钟未前进");
    }
    Ok(gap)
}

// A disappearing box can leave both endpoints empty. A nonstandard event
// in the intervening log is evidence against uninterrupted countdown.
fn history(before: &Log, after: &Log) -> Result<usize, &'static str> {
    if before.rows.is_empty() || before.day > after.day || !after.rows.starts_with(&before.rows) {
        return Err("事件记录为空、分歧或天数倒退");
    }
    let extra = &after.rows[before.rows.len()..];
    if extra.iter().any(|e| !e.standard) {
        return Err("备份后有新增特殊事件，请先核对存档事件记录");
    }
    Ok(extra.len())
}

fn compare(
    source: &Source,
    roots: &[PathBuf],
    target: Option<f64>,
    backup_sha256: Option<&str>,
    standard: bool,
) -> Result<Value, String> {
    if target.is_some() != backup_sha256.is_some()
        || target.is_some_and(|n| !(0.1..=MAX).contains(&n))
    {
        return Err("请先核对备份，再填写 0.1 至 604800 秒的目标".into());
    }
    let path = source.path(roots)?;
    let mut result = json!({"ok":true,"live":false,"read_only":true,"applied":false,"lock_active":false,
        "same_world_confirmed":false,"file":source.file(),"source_sha256":source.sha256(),
        "cycle":standard.then_some(CYCLE),"actual_timer":null,"simulation":null,"gap":null,
        "backup":null,"backup_sha256":null,"reason":null,"history_added":null});
    let mut adjacent = path.into_os_string();
    adjacent.push(".bak");
    if !PathBuf::from(adjacent)
        .try_exists()
        .map_err(|e| e.to_string())?
    {
        if target.is_some() {
            return Err("复查时找不到先前的备份".into());
        }
        let raw = source.read(roots)?;
        result["current"] = json!(observe(&raw)?);
        result["reason"] = json!("没有同名备份，仅显示所选存档");
        return Ok(result);
    }
    source.with_adjacent(roots, |previous, current| {
        let sha = digest(previous);
        if backup_sha256.is_some_and(|expected| expected != sha) {
            return Err("相邻备份已变化，请重新核对".into());
        }
        let (before, old_log) = observe_with_history(previous)?;
        let (after, new_log) = observe_with_history(current)?;
        result["current"] = json!(after);
        result["backup"] = json!(before);
        result["backup_sha256"] = json!(sha);
        let gap = interval(&before, &after, standard).and_then(|gap| {
            let (Ok(a), Ok(b)) = (old_log, new_log) else {
                return Err("无法核对两份存档的事件记录");
            };
            result["history_added"] = json!(history(&a, &b)?);
            Ok(gap)
        });
        match gap {
            Err(reason) if target.is_none() => result["reason"] = json!(reason),
            Err(reason) => return Err(reason.to_string()),
            Ok(gap) => {
                result["gap"] = json!(gap);
                if let Some(t) = target {
                    let left = remaining(t, gap, 0.);
                    result["simulation"] =
                        json!({"target":t,"remaining":left,"would_expire":left==0.});
                }
            }
        }
        Ok(result)
    })
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct World {
    profile: String,
    slot: String,
    file: String,
    sha256: Option<String>,
}
impl World {
    fn bind(self, roots: &[PathBuf], preview: bool) -> Result<Source, String> {
        let Self {
            profile,
            slot,
            file,
            sha256,
        } = self;
        let sha256 = match sha256 {
            Some(hash) => hash,
            None if preview => {
                let path = crate::save_map::grid_file(roots, &profile, &slot, &file)?;
                digest(&crate::save_map::stable_file(&path).ok_or("存档读取期间变化")?)
            }
            None => return Err("请先选择已核对的存档与备份".into()),
        };
        serde_json::from_value(json!({"profile":profile,"slot":slot,"file":file,"sha256":sha256}))
            .map_err(|e| e.to_string())
    }
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn compare_saved_pandora(
    source: World,
    target: Option<f64>,
    backup_sha256: Option<String>,
) -> Value {
    let roots = crate::save_roots();
    source
        .bind(&roots, target.is_none())
        .and_then(|source| {
            compare(
                &source,
                &roots,
                target,
                backup_sha256.as_deref(),
                standard_cycle(),
            )
        })
        .unwrap_or_else(|error| json!({"ok":false,"read_only":true,"applied":false,"error":error}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_observations_are_not_a_timer() {
        let make = |day, elapsed| Saved {
            spawner: true,
            chests: vec![],
            chest_flag: Some(false),
            event_flag: Some(false),
            day,
            elapsed,
        };
        let a = make(12, f64::from(CYCLE) - 5.);
        let mut b = make(13, 5.);
        assert_eq!(interval(&a, &b, true), Ok(10.));
        assert!(interval(&a, &b, false).is_err());
        assert!(interval(&a, &a, true).is_err());
        assert!(interval(&b, &a, true).is_err());
        assert!(interval(&a, &make(13, f64::from(CYCLE)), true).is_err());
        b.chest_flag = Some(true);
        assert!(interval(&a, &b, true).unwrap_err().contains("标记"));
        b.chest_flag = Some(false);
        b.event_flag = Some(true);
        assert!(interval(&a, &b, true).unwrap_err().contains("仍开启"));
        b.event_flag = None;
        assert!(interval(&a, &b, true).unwrap_err().contains("缺失"));
        b.spawner = false;
        assert!(interval(&a, &b, true).is_err());
    }
    #[test]
    fn configured_spawners_chests_and_paired_clocks() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        let _isolated = crate::test_saves::isolated();
        let roots = crate::save_roots();
        let standard = standard_cycle();
        let mut counts = [0usize; 8];
        let mut tested_history = false;
        for path in crate::save_map::paths(&roots) {
            let raw = std::fs::read(&path).unwrap();
            let dir = path.parent().unwrap();
            let source:Source=serde_json::from_value(json!({"file":path.file_name().unwrap().to_str(),
                "slot":dir.file_name().unwrap().to_str(),"profile":dir.parent().unwrap(),"sha256":digest(&raw)})).unwrap();
            let state = compare(&source, &roots, None, None, standard)
                .unwrap_or_else(|e| panic!("{} {e}", source.file()));
            assert!(
                state["actual_timer"].is_null()
                    && state["simulation"].is_null()
                    && state["applied"] == false
            );
            let a = &state["backup"];
            let b = &state["current"];
            counts[0] += 1;
            counts[1] += usize::from(b["spawner"] == true);
            counts[2] += b["chests"].as_array().unwrap().len();
            if a.is_null() {
                continue;
            }
            counts[3] += 1;
            if a["spawner"] == true
                && b["spawner"] == true
                && a["chests"] == json!([])
                && b["chests"] == json!([])
            {
                counts[4] += 1;
            }
            let backup = state["backup_sha256"].as_str();
            if let Some(gap) = state["gap"].as_f64() {
                counts[5] += 1;
                assert!(state["history_added"].is_u64());
                assert!([a, b]
                    .iter()
                    .all(|s| s["chest_flag"] == false && s["event_flag"] == false));
                if !tested_history {
                    let log = observe_with_history(&raw).unwrap().1.unwrap();
                    let mut next = log.clone();
                    assert_eq!(history(&log, &next), Ok(0));
                    let mut event = next.rows.last().unwrap().clone();
                    event.standard = false;
                    next.rows.push(event);
                    assert!(history(&log, &next).unwrap_err().contains("特殊事件"));
                    assert!(history(&next, &log).is_err());
                    tested_history = true;
                }
                eprintln!(
                    "pair {} {} day {} -> {}, gap {gap}",
                    dir.file_name().unwrap().to_string_lossy(),
                    source.file(),
                    a["day"],
                    b["day"]
                );
                let result = compare(&source, &roots, Some(120.), backup, standard).unwrap();
                assert_eq!(result["simulation"]["would_expire"], gap >= 120.);
                assert_eq!(result["simulation"]["remaining"], (120. - gap).max(0.));
                assert!(
                    compare(&source, &roots, Some(120.), Some(&"0".repeat(64)), standard).is_err()
                );
            } else {
                assert!(state["reason"].is_string());
                assert!(state["history_added"].is_null());
                counts[6] += usize::from(a["event_flag"] == true || b["event_flag"] == true);
                counts[7] += usize::from(a["event_flag"].is_null() || b["event_flag"].is_null());
                assert!(compare(&source, &roots, Some(120.), backup, standard).is_err());
            }
            assert_eq!(std::fs::read(&path).unwrap(), raw);
        }
        eprintln!("typed Pandora observations worlds,spawners,chests,pairs,without chests,usable,event flag,unknown flag {counts:?}, cycle verified {standard}");
        assert!(counts[0] > 0 && counts[1] > 0);
    }
}
