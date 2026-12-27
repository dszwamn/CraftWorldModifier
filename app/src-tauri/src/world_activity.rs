pub(super) mod fields;
#[cfg(test)]
mod tests;

// Event counters have different owners and lifetimes. A worker counter,
// a wave manager counter and a task condition are never added together.
use ctw_game::{valid_runtime_pointer, DwarfRoster, Game};
use ctw_memory::{MemorySource, STEAM_27408575, STEAM_27501645, STEAM_27594712};
use serde_json::{json, Value};
use std::collections::BTreeMap;

// Steam 27594712: Worker (TPI 0x17369) stores m_killsCount as a signed int.
// The primary Worker table is also checked by dwarf_spawn::arrival.
const WORKER_KILLS: u32 = 3332;
const WORKER_27594712_VTABLE: u32 = 0xc8ba48;

fn supports_verified_runtime_event_layout(build: Option<u32>) -> bool {
    matches!(build, Some(STEAM_27408575 | STEAM_27594712))
}

fn worker_kills<M: MemorySource>(game: &Game<'_, M>, worker: u32) -> Option<u32> {
    if game.reads.steam == Some(STEAM_27594712)
        && game.peek_i32(worker)? as u32 != game.base.checked_add(WORKER_27594712_VTABLE)?
    {
        return None;
    }
    u32::try_from(game.peek_i32(worker.checked_add(WORKER_KILLS)?)?).ok()
}

pub(super) fn personal_counts<M: MemorySource>(
    game: &mut Game<'_, M>,
    roster: &DwarfRoster,
    image: Option<&str>,
) -> BTreeMap<u32, u32> {
    let mut values = BTreeMap::new();
    if !supports_verified_runtime_event_layout(game.reads.steam)
        || roster.skipped() != 0
        || roster.rows.is_empty()
    {
        return values;
    }
    let map = if game.reads.steam == Some(STEAM_27594712) {
        let Ok(dims) = crate::map_dimensions(game.mem, game.base) else {
            return values;
        };
        Some(dims)
    } else {
        None
    };
    for row in &roster.rows {
        if let Some(n) = worker_kills(game, row.address) {
            values.insert(row.address, n);
        }
    }
    // The name, slot and address must still denote the same resident.
    let Ok(after) = game.read_dwarf_roster(image) else {
        return BTreeMap::new();
    };
    if after.skipped() != 0
        || roster.rows.len() != after.rows.len()
        || !roster.rows.iter().zip(&after.rows).all(|(a, b)| {
            a.index == b.index && a.address == b.address && a.name == b.name && a.gender == b.gender
        })
    {
        return BTreeMap::new();
    }
    values.retain(|a, n| worker_kills(game, *a) == Some(*n));
    if map.is_some_and(|dims| !crate::map_source_unchanged(game.mem, game.base, dims)) {
        values.clear();
    }
    values
}

fn field(buf: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(buf[offset..offset + 4].try_into().unwrap())
}
fn count(buf: &[u8], offset: usize, stride: u32) -> Option<u32> {
    let start = field(buf, offset);
    let end = field(buf, offset + 4);
    let cap = field(buf, offset + 8);
    if (start, end, cap) == (0, 0, 0) {
        return Some(0);
    }
    if ![start, end, cap]
        .iter()
        .all(|&p| valid_runtime_pointer(p as i32) && p % 4 == 0)
        || cap < end
    {
        return None;
    }
    let n = end.checked_sub(start)?;
    (n % stride == 0 && (cap - start) % stride == 0 && n / stride <= 200_000).then_some(n / stride)
}

// On the current build an idle wave can have a never-allocated creature
// list even after the game has used and emptied both other lists. Accept the
// canonical null triple only in a loaded, stable and otherwise empty wave.
fn list_count(
    build: Option<u32>,
    buf: &[u8],
    offset: usize,
    stride: u32,
    map_loaded: bool,
) -> Option<u32> {
    if build == Some(STEAM_27594712) && field(buf, offset) == 0 {
        let timer = f32::from_bits(field(buf, 36));
        if !map_loaded
            || buf[28] != 1
            || field(buf, 32) != 0
            || !timer.is_finite()
            || timer <= 0.0
            || [(44, 48), (56, 24), (72, 4)]
                .into_iter()
                .any(|(slot, size)| count(buf, slot, size) != Some(0))
        {
            return None;
        }
    }
    count(buf, offset, stride)
}

fn grid_size<M: MemorySource>(game: &Game<'_, M>, world: u32) -> Option<(u32, u32)> {
    let size = world.checked_add(game.reads.size)?;
    let w = game.peek_i32(size)?;
    let h = game.peek_i32(size.checked_add(4)?)?;
    ((1..=1000).contains(&w) && (1..=1000).contains(&h)).then_some((w as u32, h as u32))
}

// Size can remain cached while World detaches from Game. Use the same ownership
// and block-range checks as map_dimensions before reporting an empty scene.
fn wave_map_source<M: MemorySource>(
    game: &Game<'_, M>,
    world: u32,
    (width, height): (u32, u32),
) -> Option<(u32, u32, i32)> {
    let owner = game.peek_i32(game.base.checked_add(game.reads.game)?)?;
    let blocks = game.peek_i32(world.checked_add(game.reads.blocks)?)?;
    let cell = game.peek_i32(world.checked_add(0x488)?)?;
    if !valid_runtime_pointer(owner)
        || !valid_runtime_pointer(blocks)
        || !(1..=1024).contains(&cell)
        || game.peek_i32((owner as u32).checked_add(0x30)?)? as u32 != world
    {
        return None;
    }
    (blocks as u32).checked_add(width * height * 32)?;
    Some((owner as u32, blocks as u32, cell))
}

// Portal locations and pending placements are distinct lists. Do not
// equate a remaining spawn task with a currently present monster.
fn sites<M: MemorySource>(
    game: &Game<'_, M>,
    world: u32,
    b: &[u8],
    map_loaded: bool,
) -> Option<Vec<([u32; 2], Option<u32>)>> {
    let n = list_count(game.reads.steam, b, 56, 24, map_loaded)? as usize;
    if n == 0 {
        return map_loaded.then(Vec::new);
    }
    if n > 256 {
        return None;
    }
    let (w, h) = grid_size(game, world)?;
    let raw = game
        .peek_bytes(field(b, 56), n * 24)
        .filter(|v| v.len() == n * 24)?;
    let mut entries = BTreeMap::new();
    let mut ordered = Vec::with_capacity(n);
    let mut handles = std::collections::BTreeSet::new();
    for door in raw.chunks_exact(24) {
        let at = [field(door, 4), field(door, 8)];
        if game.reads.steam == Some(STEAM_27594712) {
            let handle = field(door, 12);
            if door[20] != 1
                || !handles.insert(handle)
                || !valid_runtime_pointer(handle as i32)
                || game.peek_i32(handle)? as u32 != game.base.checked_add(DOOR_27594712_VTABLE)?
            {
                return None;
            }
            ordered.push(at);
        }
        if at[0] >= w || at[1] >= h || entries.insert(at, 0u32).is_some() {
            return None;
        }
    }
    let tasks = (|| {
        let remaining = list_count(game.reads.steam, b, 44, 48, map_loaded)? as usize;
        if remaining > 4096 {
            return None;
        }
        if remaining == 0 {
            return map_loaded.then_some(());
        }
        let list = game
            .peek_bytes(field(b, 44), remaining * 48)
            .filter(|v| v.len() == remaining * 48)?;
        for task in list.chunks_exact(48) {
            let at = [field(task, 28), field(task, 32)];
            *entries.get_mut(&at)? += 1;
        }
        Some(())
    })();
    // Preserve the numbering from the selected scene, even for right-to-left placement.
    if !ordered.is_empty() {
        return Some(
            ordered
                .into_iter()
                .map(|p| (p, tasks.map(|_| entries[&p])))
                .collect(),
        );
    }
    Some(
        entries
            .into_iter()
            .map(|(p, n)| (p, tasks.map(|_| n)))
            .collect(),
    )
}

fn phase(state: u32) -> Option<&'static str> {
    // MonstersWaves::WaveState, 27594712 TPI 0x321B5.
    match state {
        0 => Some("等待下一波"),
        1 => Some("进行中"),
        2 => Some("撤退中"),
        3 => Some("传送中"),
        _ => None,
    }
}

// TPI 0x321D3: m_workersKilledCounter, m_monstersKilledCounter,
// m_workersCountBeforeWave and m_monstersCountBeforeWave, respectively.
fn wave_counters(first: &[u8], second: &[u8]) -> Value {
    let counter = |off| {
        let n = field(second, off) as i32;
        (n >= 0 && field(first, off) == n as u32).then_some(n)
    };
    json!({
        "workers_killed":counter(12), "monsters_killed":counter(16),
        "workers_recorded":counter(20), "monsters_recorded":counter(24)
    })
}

pub(super) fn waves<M: MemorySource>(game: &Game<'_, M>, manager: u32) -> Result<Value, String> {
    // Current builds also require a build-specific vtable check in waves_new_build.
    if game.reads.steam != Some(STEAM_27408575) || !valid_runtime_pointer(manager as i32) {
        return Err("红门状态与当前版本不匹配".into());
    }
    let bad = "波次、计数或所属世界正在变化，请刷新";
    let current = || {
        game.peek_i32(game.base.checked_add(game.reads.world)?)
            .filter(|p| valid_runtime_pointer(*p))
            .map(|p| p as u32)
    };
    let world = current().ok_or("请先进入存档世界")?;
    let read = || {
        game.peek_bytes(manager, 84)
            .filter(|b| b.len() == 84)
            .ok_or(bad)
    };
    let first = read()?;
    if field(&first, 68) != world {
        return Err(bad.into());
    }
    let locations = sites(game, world, &first, true);
    let confirmed = locations.filter(|v| sites(game, world, &first, true).as_ref() == Some(v));
    let b = read()?;
    if field(&b, 68) != world
        || current() != Some(world)
        || game.peek_i32(game.base.checked_add(game.reads.waves).ok_or(bad)?)
            != Some(manager as i32)
        || first[12..29] != b[12..29]
        || first[32..36] != b[32..36]
        || first[44..] != b[44..]
    {
        return Err(bad.into());
    }
    let raw = field(&b, 32);
    let timer = f32::from_bits(field(&b, 36));
    Ok(json!({
        "manager":format!("0x{manager:X}"),"build":game.reads.steam,"read_only":true,
        "enabled":(b[28]<=1).then_some(b[28]),"state":raw,"phase":phase(raw),
        "countdown":(timer.is_finite()&&timer>=0.0).then_some(timer),
        "portal_count":count(&b,56,24),"wave_count":count(&b,72,4),"spawn_tasks":count(&b,44,48),
        "sites":confirmed.map(|v|v.into_iter().map(|([col,row],pending)|json!({"col":col,"row":row,"pending":pending})).collect::<Vec<_>>()),
        "counters":wave_counters(&first, &b)
    }))
}

/// The two Steam profiles share the wave phase and the two location arrays.
/// Never infer the manager's identity just from a readable global slot.
pub(super) const WAVES_27594712_VTABLE: u32 = 0xC71468;
pub(super) const DOOR_27594712_VTABLE: u32 = 0xC64A54;

pub(super) fn waves_new_build<M: MemorySource>(
    game: &Game<'_, M>,
    manager: u32,
) -> Result<Value, String> {
    let manager_kind = match game.reads.steam {
        Some(STEAM_27501645) => 0xC70458,
        Some(STEAM_27594712) => WAVES_27594712_VTABLE,
        _ => return Err("红门状态与当前版本不匹配".into()),
    };
    if !valid_runtime_pointer(manager as i32) {
        return Err("当前没有可用的红门管理器".into());
    }
    const WORLD_OFF: usize = 0x44;
    const ENABLED_OFF: usize = 0x1c;
    const STATE_OFF: usize = 0x20;
    const TIMER_OFF: usize = 0x24;
    const PORTALS_OFF: usize = 0x38;
    const WAVES_OFF: usize = 0x48;
    const SPAWN_TASKS_OFF: usize = 0x2C;
    let read = || {
        game.peek_bytes(manager, 0x60)
            .filter(|bytes| bytes.len() == 0x60)
            .ok_or_else(|| "红门对象不可读或正在变化，请刷新".to_string())
    };
    let first = read()?;
    if field(&first, 0)
        != game
            .base
            .checked_add(manager_kind)
            .ok_or("红门类型地址溢出")?
    {
        return Err("新版红门对象 vtable 校验失败".into());
    }
    let world = game
        .peek_i32(
            game.base
                .checked_add(game.reads.world)
                .ok_or("世界根地址溢出")?,
        )
        .filter(|value| valid_runtime_pointer(*value))
        .map(|value| value as u32)
        .ok_or("请先进入存档世界")?;
    if field(&first, WORLD_OFF) != world {
        return Err("新版红门对象不属于当前世界".into());
    }
    let latest = game.reads.steam == Some(STEAM_27594712);
    // A manager may outlive its map. Check the grid even when no gates exist.
    let grid = if latest {
        Some(grid_size(game, world).ok_or("当前地图尚未加载，请刷新波次")?)
    } else {
        None
    };
    let map = grid.and_then(|size| wave_map_source(game, world, size));
    let map_loaded = !latest || map.is_some();
    // MonstersWaves::m_missionCompleted is a separate bool (TPI 0x321D3).
    // An unavailable flag must not invalidate the common manager prefix.
    let mission = || -> Option<bool> {
        let raw = game.peek_bytes(manager.checked_add(108)?, 1)?;
        match raw.as_slice() {
            [0] => Some(false),
            [1] => Some(true),
            _ => None,
        }
    };
    let completed = if latest && map_loaded {
        mission()
    } else {
        None
    };
    let confirmed_sites = if latest {
        sites(game, world, &first, map_loaded)
            .filter(|rows| sites(game, world, &first, map_loaded).as_ref() == Some(rows))
    } else {
        None
    };
    let completed = completed.filter(|flag| mission() == Some(*flag));
    let second = read()?;
    // The timer progresses each frame. Invalidate the sample only on an owner,
    // phase, enable flag or array change, not on normal clock progress.
    if first[..4] != second[..4]
        || (latest && grid_size(game, world) != grid)
        || grid.and_then(|size| wave_map_source(game, world, size)) != map
        || first[ENABLED_OFF] != second[ENABLED_OFF]
        || first[STATE_OFF..TIMER_OFF] != second[STATE_OFF..TIMER_OFF]
        || first[SPAWN_TASKS_OFF..0x54] != second[SPAWN_TASKS_OFF..0x54]
        || game.peek_i32(
            game.base
                .checked_add(game.reads.world)
                .ok_or("世界地址溢出")?,
        ) != Some(world as i32)
        || game.peek_i32(
            game.base
                .checked_add(game.reads.waves)
                .ok_or("波次根地址溢出")?,
        ) != Some(manager as i32)
    {
        return Err("红门对象在读取期间发生变化，请刷新".into());
    }
    let enabled = first[ENABLED_OFF];
    let enabled = (map_loaded && enabled <= 1).then_some(enabled);
    let state = field(&first, STATE_OFF);
    let timer = f32::from_bits(field(&second, TIMER_OFF));
    // Positive table lengths and individually validated gates are direct
    // observations. A missing map cannot establish that a list is empty.
    let vector_count = |offset: usize, stride: u32| {
        list_count(game.reads.steam, &first, offset, stride, map_loaded)
            .filter(|n| map_loaded || *n != 0)
    };
    let mut report = json!({
        "manager": format!("0x{manager:X}"),
        "build": game.reads.steam,
        "read_only": true,
        "enabled": enabled,
        "state": map_loaded.then_some(state),
        "phase": phase(state).filter(|_| map_loaded),
        "countdown": (map_loaded && timer.is_finite() && timer>=0.0).then_some(timer),
        "portal_count": vector_count(PORTALS_OFF, 24),
        "wave_count": vector_count(WAVES_OFF, 4),
        "spawn_tasks": vector_count(SPAWN_TASKS_OFF, 48),
        "sites":confirmed_sites.map(|v|v.into_iter().map(|([col,row],pending)|json!({"col":col,"row":row,"pending":pending})).collect::<Vec<_>>()),
        "counters": Value::Null,
        "verification": "部分读取",
        "layout_note": "活动门和待生成任务分别统计，死亡计数尚未核对",
    });
    if latest {
        report["mission_completed"] = json!(completed);
        if map_loaded {
            report["counters"] = wave_counters(&first, &second);
        }
        let complete = [
            "enabled",
            "phase",
            "countdown",
            "portal_count",
            "wave_count",
            "spawn_tasks",
            "mission_completed",
        ]
        .iter()
        .all(|key| !report[*key].is_null())
            && report["counters"]
                .as_object()
                .is_some_and(|c| c.values().all(Value::is_u64))
            && report["sites"]
                .as_array()
                .is_some_and(|sites| sites.iter().all(|s| s["pending"].is_u64()));
        report["verification"] = json!(if complete {
            "已读取"
        } else {
            "部分读取"
        });
        report["layout_note"] = json!(if map_loaded {
            "活动门、在场实体、待生成任务和波次统计分别读取，未确认的值留空"
        } else {
            "当前地图未确认，无法核对空列表和波次统计"
        });
    }
    Ok(report)
}

pub(super) fn event(state: Value) -> Value {
    let enabled = state["enabled"].as_u64().filter(|&v| v <= 1);
    let build = state["build"]
        .as_u64()
        .and_then(|value| u32::try_from(value).ok());
    let known = matches!(
        build,
        Some(STEAM_27408575 | STEAM_27501645 | STEAM_27594712)
    );
    let latest = build == Some(STEAM_27594712);
    let partial = latest && state["verification"] == "部分读取";
    let stage = known
        .then(|| {
            state["state"]
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .and_then(phase)
        })
        .flatten();
    let label = match enabled {
        Some(0) => "未启用",
        Some(1) => stage.unwrap_or("已启用，阶段未知"),
        _ => "未读取",
    };
    let valid_time = state["countdown"]
        .as_f64()
        .is_some_and(|v| v.is_finite() && v >= 0.0);
    json!({
        "ok":enabled.is_some(),"read_only":true,"pid":state["pid"],"world_session":state["world_session"],
        "partial_read":partial || (enabled.is_none() && valid_time),
        "verification":if partial {"部分读取"} else if known&&stage.is_some()&&enabled.is_some(){"已读取"}else{"未验证"},
        "state":label,"detail":state,
        "reason":if latest && partial {state["layout_note"].as_str().unwrap_or("波次记录未完整读取")}
            else if latest {"死亡记录与波次开始前的数量分别读取，不计入个人击败数。"}
            else if known && state["counters"].is_null() {"当前阶段、门数量和波次实体分别读取。"}
            else if known {"开关与阶段分别读取。波次死亡计数在本次传送开始时归零。"}
            else {"此版本仅确认开关和倒计时，未确认波次阶段。"}
    })
}
