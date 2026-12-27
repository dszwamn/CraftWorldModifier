//! Read-only history for arrivals and manual slot edits. A serial is useful
//! only within a confirmed save, together with the native name and gender.
use super::{skill_snapshot, unique_spawn_dwarf, worker_serial};
use ctw_game::{skill_slots::Snapshot, Dwarf, Game, PERSONAL_SKILL_TITLES};
use ctw_memory::{LiveProcess, STEAM_27594712};
use serde_json::{json, Value};
use std::collections::BTreeMap;

type Result<T> = std::result::Result<T, String>;

#[derive(PartialEq, Eq)]
struct Identity<'a> {
    name: &'a str,
    gender: i32,
    serial: Option<u32>,
}

fn identity(t: &Value) -> Result<Identity<'_>> {
    let name = t["name"]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 512 && !s.chars().any(char::is_control))
        .ok_or("个人技能记录缺少有效的居民姓名")?;
    let gender = t["gender"]
        .as_i64()
        .filter(|g| matches!(g, 0 | 1))
        .ok_or("居民性别无效")? as i32;
    // A corrupt serial must never turn a current record into a legacy lookup.
    let serial = t
        .get("serial")
        .map(|v| {
            v.as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .filter(|&n| n != 0 && n != u32::MAX)
                .ok_or("居民编号无效")
        })
        .transpose()?;
    Ok(Identity {
        name,
        gender,
        serial,
    })
}

fn numbered(
    rows: &[Dwarf],
    serial: u32,
    mut read: impl FnMut(&Dwarf) -> Result<u32>,
) -> Result<&Dwarf> {
    let mut found = None;
    for row in rows {
        if read(row)? == serial && found.replace(row).is_some() {
            return Err("当前名单有重复的居民编号，无法唯一复核".into());
        }
    }
    found.ok_or_else(|| "当前名单中没有原居民编号，无法确认身份".into())
}

fn resolve<'a>(
    rows: &'a [Dwarf],
    who: &Identity<'_>,
    read: impl FnMut(&Dwarf) -> Result<u32>,
) -> Result<&'a Dwarf> {
    let Some(serial) = who.serial else {
        return unique_spawn_dwarf(rows, who.name, who.gender);
    };
    let row = numbered(rows, serial, read)?;
    if row.name != who.name || row.gender != who.gender {
        return Err("居民编号对应的姓名或性别已变化，无法确认身份".into());
    }
    Ok(row)
}

fn snapshot(s: &Snapshot) -> Value {
    s.skills_with_progress()
        .map(|(skill, progress)| {
            json!({
                "id":skill.id, "value":f64::from(skill.value), "prev_add":f64::from(progress)
            })
        })
        .collect()
}

struct Skill {
    value: f64,
    prev_add: Option<f64>,
}

fn skills(t: &Value, numbered: bool) -> Result<BTreeMap<String, Skill>> {
    let rows = t["skills"].as_array().ok_or("个人技能快照格式无效")?;
    let limit = if numbered {
        ctw_game::skill_slots::MAX_SLOTS
    } else {
        ctw_game::skill_offsets::MAX_COUNT as usize
    };
    if rows.len() > limit {
        return Err("个人技能快照数量无效".into());
    }
    let number = |v: &Value| {
        v.as_f64()
            .filter(|n| n.is_finite() && (0.0..=1_000_000.0).contains(n))
            .ok_or("个人技能快照数值无效")
    };
    let mut result = BTreeMap::new();
    for row in rows {
        let id = row["id"]
            .as_str()
            .map(str::trim)
            .filter(|s| {
                !s.is_empty()
                    && s.len() <= 32
                    && s.bytes().all(|v| v.is_ascii_alphanumeric() || v == b'_')
            })
            .ok_or("个人技能快照编号无效")?
            .to_ascii_lowercase();
        if numbered && !PERSONAL_SKILL_TITLES.iter().any(|&(k, _)| k == id) {
            return Err("个人技能快照含有未知技能".into());
        }
        let value = number(&row["value"])?;
        let prev_add = row.get("prev_add").map(number).transpose()?;
        if numbered != prev_add.is_some() {
            return Err("居民编号与个人技能进度快照不完整".into());
        }
        if result.insert(id, Skill { value, prev_add }).is_some() {
            return Err("个人技能快照包含重复技能".into());
        }
    }
    Ok(result)
}

/// Whitelist for history_review::journal::project. The journal adds origin_hash.
pub(crate) fn project(kind: &str, t: &Value) -> Result<Value> {
    let who = identity(t)?;
    if !matches!(kind, "dwarf_spawn" | "dwarf_personal_skill")
        || t.get("kind").is_some_and(|v| v != kind)
        || (kind == "dwarf_personal_skill" && who.serial.is_none())
    {
        return Err("居民技能记录类型或编号无效".into());
    }
    let key = t["save_key"]
        .as_str()
        .filter(|s| crate::history_review::valid_save_key(s))
        .ok_or("居民操作缺少可确认的存档身份")?;
    let values = skills(t, who.serial.is_some())?;
    if values.values().any(|s| s.value > 100_000.) {
        return Err("原技能快照超出可设置范围".into());
    }
    let rows: Vec<_> = values
        .into_iter()
        .map(|(id, skill)| {
            let mut row = json!({"id":id, "value":skill.value});
            if let Some(progress) = skill.prev_add {
                row["prev_add"] = json!(progress);
            }
            row
        })
        .collect();
    let mut compact =
        json!({"kind":kind,"save_key":key,"name":who.name,"gender":who.gender,"skills":rows});
    if let Some(serial) = who.serial {
        compact["serial"] = json!(serial);
    }
    if let Some(hash) = t.get("origin_world_hash") {
        let value = hash
            .as_str()
            .filter(|s| s.len() == 64 && s.bytes().all(|v| v.is_ascii_hexdigit()))
            .ok_or("居民操作来源世界标识无效")?;
        if who.serial.is_none() {
            return Err("旧记录不能附加来源世界标识".into());
        }
        compact["origin_world_hash"] = json!(value);
    }
    Ok(compact)
}

/// The same comparison feeds both the summary and the numeric history rows.
/// Never infer growth for a legacy record without a per-skill baseline.
fn evaluate(expected: &Value, live: &Value) -> Result<(Vec<Value>, bool)> {
    let who = identity(expected)?;
    if identity(live)? != who {
        return Err("技能复核的居民身份不一致".into());
    }
    let before = skills(expected, who.serial.is_some())?;
    let after = skills(live, who.serial.is_some())?;
    let mut growth = false;
    let name = who.name;
    let mut rows = vec![
        json!({"label":format!("{name} · 技能数量"),"expected":before.len(),
        "actual":after.len(),"matched":before.len()==after.len()}),
    ];
    let label = |id: &str| {
        let title = PERSONAL_SKILL_TITLES
            .iter()
            .find(|(k, _)| *k == id)
            .map(|(_, v)| *v)
            .unwrap_or(id);
        format!("{name} · {title}")
    };
    for (id, old) in &before {
        let title = label(id);
        let Some(now) = after.get(id) else {
            rows.push(json!({"label":format!("{title} · 缺失"),"expected":old.value,"actual":null,"matched":false}));
            continue;
        };
        let (title, same) = if let Some(prev) = old.prev_add {
            let progress_kept = old.prev_add == now.prev_add;
            rows.push(
                json!({"label":format!("{title} · 原有进度"), "expected":prev,
                "actual":now.prev_add, "matched":progress_kept}),
            );
            if progress_kept && now.value > old.value {
                growth = true;
                (format!("{title} · 数值上升，进度保留"), true)
            } else {
                (title, now.value == old.value)
            }
        } else {
            (title, (now.value - old.value).abs() <= 0.05)
        };
        rows.push(json!({"label":title,"expected":old.value,"actual":now.value,"matched":same}));
    }
    for id in after.keys().filter(|id| !before.contains_key(*id)) {
        rows.push(
            json!({"label":format!("{} · 新增",label(id)),"expected":0,"actual":1,"matched":false}),
        );
    }
    Ok((rows, growth))
}

pub(crate) fn details(expected: &Value, live: &Value) -> Result<Vec<Value>> {
    evaluate(expected, live).map(|(rows, _)| rows)
}

fn compare(expected: Value, mut live: Value) -> Result<(bool, Value, Value)> {
    let (rows, growth) = evaluate(&expected, &live)?;
    let matched = rows.iter().all(|r| r["matched"] == true);
    let state = if !matched {
        "changed"
    } else if growth {
        "grown"
    } else {
        "retained"
    };
    live["skill_state"] = json!(state);
    Ok((matched, expected, live))
}

/// Capture the exact post-commit snapshot. Only an unconfigured random arrival
/// needs a fresh read. The in-session address is never a persisted selector.
pub(crate) fn target(
    p: &mut LiveProcess,
    worker: u32,
    serial: u32,
    world: &str,
    roster: Option<&str>,
    verified: Option<&Snapshot>,
) -> Option<Value> {
    if p.read_only_build() != Some(STEAM_27594712)
        || crate::world_session::source(p).as_deref() != Some(world)
    {
        return None;
    }
    let base = p.base;
    let image = p.image_path();
    let rows = Game::new(p, base).read_dwarves(image.as_deref()).ok()?;
    if roster
        .is_some_and(|key| crate::vital_session::roster_key(world, &rows).as_deref() != Some(key))
    {
        return None;
    }
    let row = numbered(&rows, serial, |d| worker_serial(p, d.address)).ok()?;
    if row.address != worker {
        return None;
    }
    let skills = match verified {
        Some(s) => snapshot(s),
        None => snapshot(&Game::new(p, base).personal_slots(worker).ok()?),
    };
    let key = crate::active_profile::resident_key(p, world)?;
    if crate::world_session::source(p).as_deref() != Some(world)
        || worker_serial(p, worker).ok()? != serial
    {
        return None;
    }
    Some(
        json!({"name":row.name,"gender":row.gender,"serial":serial,"skills":skills,
        "save_key":key, "origin_world_hash":receipt_world(world)?,"source_pid":p.pid,"source_base":p.base}),
    )
}

fn summary(s: &Snapshot) -> String {
    if s.skills.is_empty() {
        return "无个人技能".into();
    }
    s.skills
        .iter()
        .map(|item| format!("{} {}", item.title, item.value))
        .collect::<Vec<_>>()
        .join("、")
}

pub(crate) fn record(
    result: &mut Value,
    target: Option<Value>,
    edit: Option<(&Snapshot, &Snapshot)>,
) {
    let kind = if edit.is_some() {
        "dwarf_personal_skill"
    } else {
        "dwarf_spawn"
    };
    let Some(mut t) = target.filter(|t| {
        result["ok"] == true
            && project(kind, t).is_ok()
            && result.get("serial") == t.get("serial")
            && ["name", "gender"]
                .into_iter()
                .all(|key| result.get(key).is_none_or(|v| v == &t[key]))
    }) else {
        result["reentry_available"] = json!(false);
        result["reentry_note"] = json!("未能确认原存档、居民身份或个人技能快照，无法重进复核");
        return;
    };
    t["kind"] = json!(kind);
    let name = t["name"].as_str().unwrap_or_default();
    let who = t["serial"]
        .as_u64()
        .map(|n| format!("{name} #{n}"))
        .unwrap_or_else(|| name.to_owned());
    let (title, before, after) = match edit {
        Some((before, after)) => (format!("个人技能：{who}"), summary(before), summary(after)),
        None => (
            format!("生成居民：{who}"),
            "未生成".into(),
            format!("新增 {who}"),
        ),
    };
    crate::push_history_verifiable(kind, title, before, after, None, None, t);
    let warning = crate::history_review::journal::warning();
    result["reentry_available"] = json!(warning.is_none());
    result["reentry_note"] = json!(warning
        .unwrap_or_else(|| "已记录居民身份和个人技能，重进同一存档后可在操作记录中复核".into()));
}

fn receipt_world(world: &str) -> Option<String> {
    (world.len() == 64 && world.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| crate::save_snapshots::digest(format!("resident-snapshot/{world}").as_bytes()))
}

// Reloading the same save can start a new world without a new executable.
// This only relaxes the process test. The save key, actor serial, gender,
// name and current skill snapshot must still pass the full comparison.
pub(crate) fn reloaded_in_process(kind: &str, t: &Value, current: Option<&str>) -> bool {
    matches!(kind, "dwarf_spawn" | "dwarf_personal_skill")
        && t["kind"] == kind
        && t.get("serial").is_some()
        && project(kind, t).is_ok()
        && t["origin_world_hash"]
            .as_str()
            .zip(current.and_then(receipt_world))
            .is_some_and(|(old, now)| old != now)
}

fn same_save(expected: &Value, key: Option<&str>) -> Result<()> {
    if key.is_none() || expected["save_key"].as_str() != key {
        return Err("未能确认居民操作时的原存档".into());
    }
    Ok(())
}

pub(crate) fn compare_reentry(p: &mut LiveProcess, t: &Value) -> Result<(bool, Value, Value)> {
    let kind = t["kind"].as_str().unwrap_or("dwarf_spawn");
    let mut expected = project(kind, t)?;
    let world = crate::world_session::source(p).ok_or("当前世界未就绪")?;
    let key = if expected.get("serial").is_some() {
        crate::active_profile::resident_key(p, &world)
    } else {
        crate::structure_identity::current_save_key(p)
    };
    same_save(&expected, key.as_deref())?;
    let who = identity(&expected)?;
    if who.serial.is_some() && p.read_only_build() != Some(STEAM_27594712) {
        return Err("当前版本无法复核原居民编号和技能进度".into());
    }
    let base = p.base;
    let image = p.image_path();
    let locate = |p: &mut LiveProcess| -> Result<Dwarf> {
        let rows = Game::new(p, base).read_dwarves(image.as_deref())?;
        resolve(&rows, &who, |d| worker_serial(p, d.address)).cloned()
    };
    let dwarf = locate(p)?;
    let worker = dwarf.address;
    let mut game = Game::new(p, base);
    let values = if who.serial.is_some() {
        snapshot(&game.personal_slots(worker)?)
    } else {
        skill_snapshot(&game.read_personal_skills(worker)?)
    };
    if locate(p)?.address != worker || crate::world_session::source(p).as_ref() != Some(&world) {
        return Err("复核期间居民身份或当前世界已变化，请重新读取".into());
    }
    let mut live = json!({"name":dwarf.name,"gender":dwarf.gender,"skills":values});
    if let Some(serial) = who.serial {
        live["serial"] = json!(serial);
    }
    if who.serial.is_some() && crate::active_profile::resident_key(p, &world) != key {
        return Err("复核期间存档槽位已切换".into());
    }
    let fields = expected.as_object_mut().ok_or("居民记录格式无效")?;
    fields.remove("origin_world_hash");
    fields.remove("kind");
    fields.remove("save_key");
    compare(expected, live)
}

#[cfg(test)]
mod tests;
