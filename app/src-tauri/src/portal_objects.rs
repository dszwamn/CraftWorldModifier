use crate::world_session::{self, World};
use ctw_game::{
    portals::{PortalIdentity, PortalRow},
    Game,
};
use ctw_memory::{LiveProcess, MemorySource};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

const PORTAL_TIMER_OFFSET: u32 = 0x1C0;
const MAX_PORTAL_ROWS: usize = 50_000;
const MIN_ACTIVE_TIMER: f32 = 0.01;
const MAX_ACTIVE_TIMER: f32 = 36_000.0;
const MAX_LOCK_TIMER_DRIFT: f32 = 2.0;

fn portal_timer_address(object: u32) -> Result<u32, String> {
    object
        .checked_add(PORTAL_TIMER_OFFSET)
        .ok_or_else(|| "魔法门倒计时地址溢出".into())
}

fn validate_portal_identity(object: u32, entry: u32) -> Result<(), String> {
    if object == 0
        || entry == 0
        || object & 3 != 0
        || entry & 3 != 0
        || !ctw_game::valid_runtime_pointer(object as i32)
        || !ctw_game::valid_runtime_pointer(entry as i32)
    {
        return Err("魔法门对象或管理器槽位地址无效".into());
    }
    portal_timer_address(object)?;
    Ok(())
}

fn validate_portal_row(portal: &PortalRow) -> Result<(), String> {
    validate_portal_identity(portal.object, portal.entry)?;
    if !portal.timer.is_finite()
        || portal.timer <= MIN_ACTIVE_TIMER
        || portal.timer > MAX_ACTIVE_TIMER
    {
        return Err("魔法门倒计时不是有效的活动值".into());
    }
    Ok(())
}

fn validate_portal_snapshot(portals: &[PortalRow]) -> Result<(), String> {
    if portals.len() > MAX_PORTAL_ROWS {
        return Err("魔法门对象数量异常".into());
    }
    let mut objects = HashSet::with_capacity(portals.len());
    let mut entries = HashSet::with_capacity(portals.len());
    for portal in portals {
        validate_portal_row(portal)?;
        if !objects.insert(portal.object) || !entries.insert(portal.entry) {
            return Err("魔法门对象或管理器槽位出现重复身份".into());
        }
    }
    Ok(())
}

fn validate_timer_seconds(seconds: f64) -> Result<f32, String> {
    if !seconds.is_finite() || !(1.0..=f64::from(MAX_ACTIVE_TIMER)).contains(&seconds) {
        return Err("目标时间必须是不小于 1 秒的有效数字".into());
    }
    let converted = seconds as f32;
    if !converted.is_finite() || !(1.0..=MAX_ACTIVE_TIMER).contains(&converted) {
        return Err("目标时间超出游戏可接受范围".into());
    }
    Ok(converted)
}

fn lock_matches_snapshot(lock: PortalLock, timer: f32) -> bool {
    if !lock.timer.is_finite() || !timer.is_finite() {
        return false;
    }
    if lock.timer.to_bits() == timer.to_bits() {
        return true;
    }
    timer <= lock.timer && lock.timer - timer <= MAX_LOCK_TIMER_DRIFT
}

#[cfg(test)]
mod tests;

// Serialize listing, foreground edits and worker ticks. A newly observed
// world/slot must never inherit a lock from an earlier use of the address.
static PORTALS: LazyLock<Mutex<PortalState>> = LazyLock::new(Default::default);

#[derive(Clone, Copy)]
struct PortalLock {
    generation: u64,
    timer: f32,
}

#[derive(Default)]
struct PortalState {
    owner: Option<World>,
    base: u32,
    entries: HashMap<u32, u32>,
    identities: HashMap<u32, PortalIdentity>,
    // The game may remove the initiating door before its companion.
    return_endpoints: HashMap<u32, PortalIdentity>,
    locks: HashMap<u32, PortalLock>,
    generation: u64,
}

#[derive(Clone, Copy)]
enum Action {
    Set(f64),
    Add(f64),
    Close,
    Toggle,
}

fn same_portal(
    previous_entry: u32,
    previous: Option<&PortalIdentity>,
    entry: u32,
    current: Option<&PortalIdentity>,
) -> bool {
    match (previous, current) {
        (Some(old), Some(now)) => old == now,
        (None, None) => previous_entry == entry,
        _ => false,
    }
}
impl PortalState {
    fn visible_portals<M: MemorySource>(
        &mut self,
        game: &Game<'_, M>,
        world: &World,
        mut rows: Vec<PortalRow>,
    ) -> Vec<PortalRow> {
        if self.owner.as_ref() != Some(world) || self.base != game.base {
            self.return_endpoints.clear();
        }
        let mut found = HashMap::new();
        rows.retain(|portal| {
            let Some(id) = portal.identity else {
                return true;
            };
            if self.return_endpoints.get(&portal.object) == Some(&id)
                || game.is_return_endpoint(portal)
            {
                found.insert(portal.object, id);
                false
            } else {
                true
            }
        });
        self.return_endpoints = found;
        rows
    }

    fn record(
        &mut self,
        world: World,
        base: u32,
        portals: Vec<PortalRow>,
    ) -> Result<Value, String> {
        validate_portal_snapshot(&portals)?;
        let entries: HashMap<_, _> = portals.iter().map(|p| (p.object, p.entry)).collect();
        let timers: HashMap<_, _> = portals.iter().map(|p| (p.object, p.timer)).collect();
        let identities: HashMap<_, _> = portals
            .iter()
            .filter_map(|p| p.identity.map(|v| (p.object, v)))
            .collect();
        if self.owner.as_ref() != Some(&world) || self.base != base {
            self.locks.clear();
        } else {
            self.locks.retain(|object, lock| {
                let (Some(&was), Some(&now), Some(&timer)) = (
                    self.entries.get(object),
                    entries.get(object),
                    timers.get(object),
                ) else {
                    return false;
                };
                same_portal(
                    was,
                    self.identities.get(object),
                    now,
                    identities.get(object),
                ) && lock_matches_snapshot(*lock, timer)
            });
        }
        self.identities = identities;
        self.entries = entries;
        self.owner = Some(world.clone());
        self.base = base;
        let rows: Vec<Value> = portals
            .into_iter()
            .map(|p| {
                json!({
                    "object": p.object,
                    "serial":p.identity.map(|id|id.serial),
                    "col":p.identity.map(|id|id.col),
                    "row":p.identity.map(|id|id.row),
                    "timer_address": portal_timer_address(p.object)
                        .expect("validated portal timer address"),
                    "timer": p.timer,
                    "locked": self.locks.contains_key(&p.object),
                    "active": true,
                    "slots": [p.entry]
                })
            })
            .collect();
        let portal_count = rows.len();
        Ok(json!({
            "ok":true,
            "state":"verified",
            "read_only":true,
            "pid":world.pid,
            "world_session":world.token,
            "portal_count":portal_count,
            "empty":portal_count == 0,
            "portals":rows
        }))
    }

    fn current<M: MemorySource>(
        &self,
        game: &Game<'_, M>,
        world: &World,
        object: u32,
    ) -> Result<PortalRow, String> {
        if !ctw_memory::supports_steam_write(game.mem.read_build())
            || self.owner.as_ref() != Some(world)
            || self.base != game.base
        {
            return Err("当前版本只读或已切换世界，请刷新魔法门列表".into());
        }
        let entry = self.entries.get(&object).ok_or("请先刷新魔法门列表")?;
        validate_portal_identity(object, *entry)?;
        game.scan_magic_portals()?
            .into_iter()
            .find(|p| {
                p.object == object
                    && p.need_close == 0
                    && same_portal(
                        *entry,
                        self.identities.get(&object),
                        p.entry,
                        p.identity.as_ref(),
                    )
            })
            .ok_or_else(|| "魔法门已消失或对象槽位已变化，请刷新列表".into())
    }

    fn apply<M: MemorySource>(
        &mut self,
        game: &mut Game<'_, M>,
        portal: PortalRow,
        action: Action,
    ) -> Result<Value, String> {
        let object = portal.object;
        validate_portal_row(&portal)?;
        match action {
            Action::Close => {
                // Keep the old lock on rejection or failed readback. Only a
                // confirmed close invalidates the timer and the listed object.
                let before = game.close_magic_portal_at(portal.entry, object)?;
                self.locks.remove(&object);
                self.entries.remove(&object);
                self.identities.remove(&object);
                Ok(json!({
                    "before":before,
                    "timer":0.0,
                    "closed":true,
                    "submitted":true,
                    "confirmed":true,
                    "retry_safe":true,
                    "message":"已确认将魔法门倒计时置零，游戏恢复运行后会自行清理对象"
                }))
            }
            Action::Toggle => {
                if self.locks.remove(&object).is_some() {
                    return Ok(json!({
                        "locked":false,
                        "confirmed":true,
                        "retry_safe":true
                    }));
                }
                if portal.timer < 1.0 {
                    return Err("魔法门剩余时间不足 1 秒，无法锁定".into());
                }
                // 先写入并读回同一个倒计时，确认对象仍然有效后再启动
                // 周期保持线程。这样页面收到锁定成功时，游戏内状态已经确认。
                let (_, timer) =
                    game.write_magic_portal_timer_at(portal.entry, object, portal.timer)?;
                self.generation = self
                    .generation
                    .checked_add(1)
                    .ok_or("魔法门锁定序号已用尽")?;
                self.locks.insert(
                    object,
                    PortalLock {
                        generation: self.generation,
                        timer,
                    },
                );
                Ok(json!({
                    "locked":true,
                    "timer":timer,
                    "confirmed":true,
                    "retry_safe":true
                }))
            }
            Action::Set(_) | Action::Add(_) => {
                let seconds = match action {
                    Action::Set(value) => value,
                    Action::Add(delta) => f64::from(portal.timer) + delta,
                    _ => unreachable!(),
                };
                let seconds = validate_timer_seconds(seconds)?;
                let (before, timer) =
                    game.write_magic_portal_timer_at(portal.entry, object, seconds)?;
                if let Some(lock) = self.locks.get_mut(&object) {
                    lock.timer = timer;
                }
                Ok(json!({
                    "before":before,
                    "timer":timer,
                    "submitted":true,
                    "confirmed":true,
                    "retry_safe":true
                }))
            }
        }
    }

    fn worker_timer(&self, object: u32, generation: u64) -> Option<f32> {
        self.locks
            .get(&object)
            .filter(|lock| lock.generation == generation)
            .map(|lock| lock.timer)
    }

    fn stop_worker(&mut self, object: u32, generation: u64) {
        if self.worker_timer(object, generation).is_some() {
            self.locks.remove(&object);
        }
    }
}

fn with_portal<T>(
    state: &mut PortalState,
    world: &World,
    object: u32,
    run: impl FnOnce(&mut PortalState, &mut Game<'_, LiveProcess>, PortalRow) -> Result<T, String>,
) -> Result<T, String> {
    if state.owner.as_ref() != Some(world) || !state.entries.contains_key(&object) {
        return Err("魔法门列表已变化，请重新读取".into());
    }
    let mut process = world.open()?;
    let _pause = process
        .suspend()
        .map_err(|error| format!("无法暂停游戏：{error}"))?;
    world.check(&mut process)?;
    let base = process.base;
    let mut game = Game::new(&mut process, base);
    let portal = state.current(&game, world, object)?;
    run(state, &mut game, portal)
}

fn validate_action_input(action: Action) -> Result<(), String> {
    match action {
        Action::Set(seconds) => {
            validate_timer_seconds(seconds)?;
        }
        Action::Add(seconds)
            if !seconds.is_finite() || seconds.abs() > f64::from(MAX_ACTIVE_TIMER) =>
        {
            return Err("增加时间必须是有限且不超过安全范围的数字".into());
        }
        Action::Add(_) | Action::Close | Action::Toggle => {}
    }
    Ok(())
}

fn portal_failure_reply(error: impl Into<String>) -> Value {
    json!({
        "ok":false,
        "state":"failed",
        "submitted":false,
        "confirmed":false,
        "action_confirmed":false,
        "retry_safe":true,
        "error":error.into()
    })
}

fn run_portal_lock_worker(world: World, object: u32, generation: u64) -> Result<(), String> {
    std::thread::Builder::new()
        .spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_millis(350));
            let Ok(mut state) = PORTALS.lock() else {
                return;
            };
            let Some(timer) = state.worker_timer(object, generation) else {
                return;
            };
            if with_portal(&mut state, &world, object, |_, game, portal| {
                if !lock_matches_snapshot(PortalLock { timer, generation }, portal.timer) {
                    return Err("魔法门倒计时已重置，原锁定已停止".into());
                }
                game.write_magic_portal_timer_at(portal.entry, object, timer)
            })
            .is_err()
            {
                state.stop_worker(object, generation);
                return;
            }
        })
        .map(|_| ())
        .map_err(|e| format!("无法启动魔法门锁定：{e}"))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn get_portals() -> Value {
    let Ok(mut state) = PORTALS.lock() else {
        return json!({"ok":false,"state":"failed","portals":null,"error":"魔法门状态不可用"});
    };
    let mut process = match LiveProcess::attach(super::GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return json!({"ok":false,"state":"disconnected","portals":null,"error":error.to_string()})
        }
    };
    let direct_steam_275_layout = matches!(
        process.read_only_build(),
        Some(ctw_memory::STEAM_27501645 | ctw_memory::STEAM_27594712)
    );
    if !direct_steam_275_layout {
        let layout = super::native_layout_profile_for_process(&mut process);
        if layout["read_recognized"] != true && layout["recognized"] != true {
            return json!({
                "ok":false, "state":"unsupported", "portals":null,
                "error":layout.get("error").and_then(Value::as_str).unwrap_or("当前游戏版本未通过布局校验")
            });
        }
    }
    let mut read_snapshot = |process: &mut LiveProcess| -> Result<Value, String> {
        let base = process.base;
        let dims = crate::map_dimensions(process, base)?;
        let pid = process.pid;
        let world = World::new(pid, world_session::identity(pid, base, dims))?;
        let game = Game::new(process, base);
        let raw = game.scan_magic_portals()?;
        let total = raw.len();
        let portals = state.visible_portals(&game, &world, raw);
        let helpers = total - portals.len();
        if !crate::map_source_unchanged(process, base, dims) {
            return Err("读取魔法门期间已切换世界，请刷新列表".into());
        }
        let build = process.read_only_build();
        let mut reply = state.record(world, base, portals)?;
        reply["build"] = json!(build);
        reply["return_endpoints"] = json!(helpers);
        reply["read_only"] = json!(!ctw_memory::supports_steam_write(build));
        Ok(reply)
    };
    // The current writable build can be paused for a coherent object-array
    // snapshot. Read-only builds remain readable because suspend() rejects
    // them by design.
    let snapshot = if ctw_memory::supports_steam_write(process.read_only_build()) {
        (|| -> Result<Value, String> {
            let _pause = process
                .suspend()
                .map_err(|error| format!("无法暂停游戏读取魔法门：{error}"))?;
            read_snapshot(&mut process)
        })()
    } else {
        read_snapshot(&mut process)
    };
    snapshot
        .unwrap_or_else(|error| json!({"ok":false,"state":"stale","portals":null,"error":error}))
}

fn command(
    object: u32,
    action: Action,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
) -> Value {
    let Ok(world) = World::new(
        expected_pid.unwrap_or_default(),
        expected_world_session.unwrap_or_default(),
    ) else {
        return json!({
            "ok":false,
            "state":"stale",
            "submitted":false,
            "confirmed":false,
            "action_confirmed":false,
            "retry_safe":true,
            "error":"缺少有效的本局标识，请刷新魔法门列表"
        });
    };
    if let Err(error) = validate_action_input(action) {
        return portal_failure_reply(error);
    }
    let Ok(mut state) = PORTALS.lock() else {
        return portal_failure_reply("魔法门状态不可用");
    };
    let result = with_portal(&mut state, &world, object, |state, game, portal| {
        state.apply(game, portal, action)
    });
    match result {
        Ok(mut reply) => {
            if reply["locked"] == true {
                let generation = state.generation;
                if let Err(error) = run_portal_lock_worker(world.clone(), object, generation) {
                    state.stop_worker(object, generation);
                    return json!({"ok":false,"state":"failed","error":error});
                }
            }
            reply["ok"] = json!(true);
            reply["state"] = json!("verified");
            reply["pid"] = json!(world.pid);
            reply["world_session"] = json!(world.token);
            reply["action_confirmed"] = json!(true);
            reply
        }
        Err(error) => portal_failure_reply(error),
    }
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn set_portal_timer(
    object_addr: u32,
    seconds: f64,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
) -> Value {
    command(
        object_addr,
        Action::Set(seconds),
        expected_pid,
        expected_world_session,
    )
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn add_portal_time(
    object_addr: u32,
    seconds: Option<f64>,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
) -> Value {
    command(
        object_addr,
        Action::Add(seconds.unwrap_or(60.0)),
        expected_pid,
        expected_world_session,
    )
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn close_portal(
    object_addr: u32,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
) -> Value {
    command(
        object_addr,
        Action::Close,
        expected_pid,
        expected_world_session,
    )
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn toggle_portal_lock(
    object_addr: u32,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
) -> Value {
    command(
        object_addr,
        Action::Toggle,
        expected_pid,
        expected_world_session,
    )
}
