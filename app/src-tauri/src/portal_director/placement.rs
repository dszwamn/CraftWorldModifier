//! Steam 27594712 red gates. The game advances the idle wave clock and runs
//! DoAction once, allocating both its doors and its monster tasks itself.
//! Do not invoke Begin after DoAction: Begin resets the phase and countdown.
use super::{
    portal_manager_state, read_f32, read_i32, read_u32, validate_event_request_session,
    validate_map_signature, validate_portal_manager_idle, write_f32_readback_transactional,
    write_queue_fields_transactional, EventFailure, CURRENT_MONSTERS_WAVES_TIMER_OFFSET as TIMER,
    MANAGER_EXPIRY_OWNER, MANAGER_PORTALS_BEGIN, MANAGER_STATE, POSITION_CAPACITY,
};
use crate::{map_dimensions, map_signature, world_activity, world_session, MapDimensions};
use ctw_memory::{LiveProcess, MemorySource, STEAM_27594712};
use serde_json::{json, Value};
use std::{
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

const ACTION: u32 = 0x5E3AF0;
const UPDATE: u32 = 0x5E6A80;
const GATE_SIZE: usize = 24;
const TASK_SIZE: usize = 48;
const GATE_POS: u32 = ACTION + 0x2ED;
const GATE_DELAY: u32 = ACTION + 0x331;
const GATE_COUNT: u32 = ACTION + 0x3BC;
const NATIVE_POINT: &[u8] = &[0x50, 0x8B, 0xCF, 0xE8, 0xAB, 0x02, 0, 0];
const NATIVE_DELAY: &[u8] = &[0xF3, 0x0F, 0x59, 0xC8];
const NATIVE_COUNT: &[u8] = &[0x3B, 0x5D, 0xF0];

type Point = (i32, i32);
type Result<T> = std::result::Result<T, String>;

/// Only the local, identified Steam image has these exact native call sites.
/// The two branches used to start and expire an event are checked independently.
pub(super) fn verify_game(game: &LiveProcess) -> Result<()> {
    if game.read_only_build() != Some(STEAM_27594712) {
        return Err("当前版本不支持红门指定落点".into());
    }
    let expected: &[(u32, &[u8])] = &[
        (
            UPDATE + 0xADC,
            &[
                0x0F, 0x57, 0xC0, 0x0F, 0x2F, 0x47, 0x24, 0x72, 0x07, 0x8B, 0xCF, 0xE8, 0x84, 0xC5,
                0xFF, 0xFF,
            ],
        ),
        (
            UPDATE + 0xD7C,
            &[
                0x83, 0xF8, 0x02, 0x75, 0x18, 0x0F, 0x57, 0xC0, 0x0F, 0x2F, 0x47, 0x24, 0x73, 0x08,
                0x8B, 0x47, 0x48, 0x3B, 0x47, 0x4C, 0x75, 0x07, 0x8B, 0xCF, 0xE8, 0x77, 0xBC, 0xFF,
                0xFF,
            ],
        ),
        (ACTION + 0x2BB, &[0x33, 0xDB, 0x39, 0x5D, 0xF0]),
        (GATE_POS, NATIVE_POINT),
        (
            ACTION + 0x2F5,
            &[
                0x8B, 0x08, 0x8B, 0x40, 0x04, 0x89, 0x4D, 0xE8, 0x89, 0x4D, 0xC0, 0x89, 0x45, 0xE4,
                0x89, 0x45, 0xC4,
            ],
        ),
        (GATE_DELAY, NATIVE_DELAY),
        (GATE_COUNT, NATIVE_COUNT),
        (ACTION + 0x3BF, &[0x0F, 0x8C, 0x0B, 0xFF, 0xFF, 0xFF]),
    ];
    for &(offset, original) in expected {
        let address = game.base.checked_add(offset).ok_or("当前红门配置无效")?;
        if game.read(address, original.len()).ok().as_deref() != Some(original) {
            return Err("红门原生生成流程与当前版本不匹配或正被占用".into());
        }
    }
    Ok(())
}

struct Session {
    pid: u32,
    base: u32,
    dims: MapDimensions,
    manager: u32,
}
impl Session {
    fn open(game: &mut LiveProcess, pid: Option<u32>, token: Option<&str>) -> Result<Self> {
        let (pid, token) = validate_event_request_session(pid, token)?;
        let base = game.base;
        let dims = map_dimensions(game, base)?;
        if pid != game.pid || world_session::identity(game.pid, base, dims) != token {
            return Err("世界已变化，请刷新红门状态并重新预览".into());
        }
        let layout = ctw_game::read_layout::ReadLayout::for_build(game.read_only_build());
        let manager = read_u32(game, base + layout.waves)
            .filter(|p| ctw_game::valid_runtime_pointer(*p as i32))
            .ok_or("当前波次管理器未就绪")?;
        let scene = Self {
            pid,
            base,
            dims,
            manager,
        };
        scene.check(game)?;
        Ok(scene)
    }

    fn check(&self, game: &mut LiveProcess) -> Result<()> {
        let layout = ctw_game::read_layout::ReadLayout::for_build(game.read_only_build());
        if game.pid != self.pid
            || game.base != self.base
            || game.read_only_build() != Some(STEAM_27594712)
            || read_u32(game, self.base + layout.waves) != Some(self.manager)
            || read_u32(game, self.manager)
                != self.base.checked_add(world_activity::WAVES_27594712_VTABLE)
            || read_u32(game, self.manager + MANAGER_EXPIRY_OWNER) != Some(self.dims.1)
            || !crate::map_source_unchanged(game, self.base, self.dims)
        {
            return Err("当前地图或波次已切换，请重新预览".into());
        }
        Ok(())
    }

    fn idle(&self, game: &mut LiveProcess) -> Result<f32> {
        self.check(game)?;
        let status = super::manager_status(game)?;
        validate_portal_manager_idle(portal_manager_state(&status)?)?;
        if !read_records(game, self.manager + 0x2C, TASK_SIZE, 4096)?.is_empty() {
            return Err("上一场红门仍有生成任务，请等本轮结束".into());
        }
        let timer = read_f32(game, self.manager + TIMER)
            .filter(|t| t.is_finite() && *t > 0.0)
            .ok_or("自然波次正在开始，请稍后刷新")?;
        if !matches!(read_i32(game, self.dims.1 + 0x64), Some(2 | 3)) {
            return Err("当前世界不在正常出怪阶段，请等到夜间后重新预览".into());
        }
        Ok(timer)
    }

    fn bounds(&self, points: &[Point], signature: Option<&str>) -> Result<()> {
        let (data, _, w, h, ww, wh) = self.dims;
        validate_map_signature(signature, &map_signature(data, w, h, ww, wh))?;
        if let Some(index) = points
            .iter()
            .position(|&(x, y)| !(0..w).contains(&x) || !(0..h).contains(&y))
        {
            return Err(format!("第 {} 个红门坐标超出本局地图", index + 1));
        }
        Ok(())
    }
}

fn read_records(
    memory: &impl MemorySource,
    header: u32,
    stride: usize,
    max: usize,
) -> Result<Vec<u8>> {
    let bounds = memory.read(header, 12).map_err(|_| "红门列表未就绪")?;
    if bounds.len() != 12 {
        return Err("红门列表头不完整".into());
    }
    let word = |at| u32::from_le_bytes(bounds[at..at + 4].try_into().unwrap());
    let (start, end, cap) = (word(0), word(4), word(8));
    if (start, end, cap) == (0, 0, 0) {
        return Ok(Vec::new());
    }
    if ![start, end, cap]
        .iter()
        .all(|p| ctw_game::valid_runtime_pointer(*p as i32) && p % 4 == 0)
        || end < start
        || end > cap
        || (cap - start) as usize % stride != 0
        || (end - start) as usize % stride != 0
        || (end - start) as usize / stride > max
    {
        return Err("红门列表范围已变化".into());
    }
    let len = (end - start) as usize;
    let bytes = if len == 0 {
        Vec::new()
    } else {
        memory.read(start, len).map_err(|_| "无法读取红门列表")?
    };
    if bytes.len() != len || memory.read(header, 12).ok() != Some(bounds) {
        return Err("红门列表正在更新".into());
    }
    Ok(bytes)
}

fn point(record: &[u8], offset: usize) -> Point {
    let read = |at| i32::from_le_bytes(record[at..at + 4].try_into().unwrap());
    (read(offset), read(offset + 4))
}

#[derive(Debug)]
struct Observed {
    points: Vec<Point>,
    handles: Vec<u32>,
    tasks: Vec<usize>,
}
/// Require a live door in every slot, not merely a non-zero manager phase.
/// Spawn tasks carry a copy of the origin independent of the graphics.
fn observe(
    memory: &impl MemorySource,
    base: u32,
    manager: u32,
    requested: &[Point],
) -> Result<Observed> {
    let records = read_records(
        memory,
        manager + MANAGER_PORTALS_BEGIN,
        GATE_SIZE,
        POSITION_CAPACITY,
    )?;
    let mut actual = Vec::new();
    let mut handles = Vec::new();
    for row in records.chunks_exact(GATE_SIZE) {
        let address = u32::from_le_bytes(row[12..16].try_into().unwrap());
        if row[20] != 1
            || !ctw_game::valid_runtime_pointer(address as i32)
            || read_u32(memory, address) != base.checked_add(world_activity::DOOR_27594712_VTABLE)
            || handles.contains(&address)
        {
            return Err("仍有红门实体未完成创建".into());
        }
        handles.push(address);
        actual.push(point(row, 4));
    }
    if requested.is_empty() || actual != requested {
        return Err(format!(
            "实际落点与预览不一致，预览 {requested:?}，实际 {actual:?}"
        ));
    }
    let mut tasks = vec![0; actual.len()];
    for row in read_records(memory, manager + 0x2C, TASK_SIZE, 4096)?.chunks_exact(TASK_SIZE) {
        let origin = point(row, 28);
        let slot = actual
            .iter()
            .position(|&p| p == origin)
            .ok_or("游戏出怪坐标与红门不一致")?;
        tasks[slot] += 1;
    }
    Ok(Observed {
        points: actual,
        handles,
        tasks,
    })
}

// Steam 27594712 DoAction iterates native 24-byte HellPortal records. While
// this single wave is built, the same index selects a pair of i32 map cells.
// Only the coordinate array is allocated, as non-executable data. No game
// container, door, task, or monster is ever allocated or spliced by the app.
struct Selection {
    pid: u32,
    base: u32,
    manager: u32,
    world: u32,
    table: u32,
    points: Vec<Point>,
    previous: f32,
    touched: bool,
    published: bool,
}
static PENDING: Mutex<Option<Selection>> = Mutex::new(None);

struct ManualWave {
    pid: u32,
    manager: u32,
    world: u32,
    handles: Vec<u32>,
    points: Vec<Point>,
    previous: f32,
}
static MANUAL: Mutex<Option<ManualWave>> = Mutex::new(None);

fn encode_points(points: &[Point]) -> Result<Vec<u8>> {
    if !(1..=POSITION_CAPACITY).contains(&points.len()) {
        return Err("请选择 1 到 20 个落点".into());
    }
    let mut bytes = Vec::with_capacity(points.len() * 8);
    for (index, &(col, row)) in points.iter().enumerate() {
        if col < 0 || row < 0 || points[..index].contains(&(col, row)) {
            return Err("红门位置无效或重复".into());
        }
        bytes.extend_from_slice(&col.to_le_bytes());
        bytes.extend_from_slice(&row.to_le_bytes());
    }
    Ok(bytes)
}

impl Selection {
    fn settings(&self) -> [(u32, &'static [u8], Vec<u8>); 3] {
        // Keep the game's original two coordinate loads and all its object
        // initialization. Only replace GetPlace's result with &points[index].
        let mut source = vec![0x8D, 0x04, 0xDD];
        source.extend_from_slice(&self.table.to_le_bytes());
        source.push(0x90);
        [
            (
                self.base + GATE_COUNT,
                NATIVE_COUNT,
                vec![0x83, 0xFB, self.points.len() as u8],
            ),
            (
                self.base + GATE_DELAY,
                NATIVE_DELAY,
                vec![0x0F, 0x57, 0xC9, 0x90],
            ),
            (self.base + GATE_POS, NATIVE_POINT, source),
        ]
    }

    // May run only while paused, before publishing the wave timer.
    fn install(&mut self, game: &mut LiveProcess) -> Result<()> {
        verify_game(game)?;
        self.touched = true;
        let settings = self.settings();
        for (index, (at, _, value)) in settings.iter().enumerate() {
            if !crate::write_cave_site(game, *at, value) {
                for (address, original, _) in settings[..=index].iter().rev() {
                    crate::write_cave_site(game, *address, original);
                }
                return Err("红门落点设置未通过读回检查".into());
            }
        }
        write_f32_readback_transactional(game, self.manager + TIMER, 0., "本次波次触发时间")?;
        self.published = true;
        Ok(())
    }

    // When state 3 is first visible, the placement loop may still be
    // iterating. Wait for its consumer (the task builder or next frame).
    fn can_detach(&self, game: &LiveProcess) -> bool {
        if !self.published {
            return true;
        }
        let layout = ctw_game::read_layout::ReadLayout::for_build(game.read_only_build());
        if read_u32(game, self.base + layout.waves).is_some_and(|p| p != self.manager) {
            return true;
        }
        match read_i32(game, self.manager + MANAGER_STATE) {
            Some(0..=2) => true,
            Some(3) => {
                read_records(game, self.manager + 0x2c, TASK_SIZE, 4096)
                    .is_ok_and(|v| !v.is_empty())
                    || read_records(
                        game,
                        self.manager + MANAGER_PORTALS_BEGIN,
                        GATE_SIZE,
                        POSITION_CAPACITY,
                    )
                    .is_ok_and(|v| v.chunks_exact(GATE_SIZE).any(|row| row[20] == 1))
            }
            _ => false,
        }
    }

    fn restore(&self, game: &mut LiveProcess) -> Result<()> {
        if self.pid != game.pid || self.base != game.base {
            return Ok(());
        }
        if !self.touched {
            return game.free(self.table).map_err(|e| e.to_string());
        }
        let _pause = game.suspend().map_err(|e| e.to_string())?;
        if !self.can_detach(game) {
            return Err("游戏正在创建红门，请稍后再操作".into());
        }
        let mut restored = true;
        for (address, native, ours) in self.settings().iter().rev() {
            let current = game.read(*address, native.len()).ok();
            if current.as_deref() == Some(*native) {
                continue;
            }
            if current.as_ref() != Some(ours) || !crate::write_cave_site(game, *address, native) {
                restored = false;
            }
        }
        if !restored {
            return Err("红门原生选址尚未恢复，已保留坐标数据".into());
        }
        if self.published
            && read_u32(game, self.manager + MANAGER_EXPIRY_OWNER) == Some(self.world)
            && read_i32(game, self.manager + MANAGER_STATE) == Some(0)
            && read_f32(game, self.manager + TIMER).is_some_and(|v| v <= 0.)
        {
            write_f32_readback_transactional(
                game,
                self.manager + TIMER,
                self.previous,
                "原波次倒计时",
            )?;
        }
        game.free(self.table)
            .map_err(|e| format!("临时红门位置数据未释放：{e}"))
    }
}

fn finish(game: &mut LiveProcess, pending: &mut Option<Selection>) -> Result<()> {
    if let Some(item) = pending.as_ref() {
        item.restore(game)?;
        *pending = None;
    }
    Ok(())
}

pub(super) fn dispose() {
    let Ok(mut active) = PENDING.lock() else {
        return;
    };
    if active.is_none() {
        return;
    }
    if let Ok(mut game) = LiveProcess::attach(crate::GAME_EXE) {
        let _ = finish(&mut game, &mut active);
    }
}

fn night_tick(game: &mut LiveProcess, clock: u32) -> Result<f32> {
    let base = game.base;
    let g = ctw_game::Game::new(game, base);
    if g.peek_i32(clock).map(|v| v as u32) != base.checked_add(g.reads.daytime) {
        return Err("昼夜状态已变化，请重新预览".into());
    }
    let t = g.read_time_state(clock).ok_or("读取昼夜时间失败")?;
    super::validate_night_values(
        true,
        Some(t.current),
        Some(t.night_begin),
        Some(t.night_end),
    )?;
    Ok(t.current)
}

fn check_running(game: &mut LiveProcess) -> Result<u32> {
    let clock = crate::locate_time_objects(game)
        .0
        .ok_or("未读取到当前游戏时间")?;
    let start = night_tick(game, clock)?;
    let deadline = Instant::now() + Duration::from_millis(900);
    while Instant::now() < deadline {
        thread::sleep(Duration::from_millis(12));
        if night_tick(game, clock)? > start {
            return Ok(clock);
        }
    }
    Err("请解除游戏时间暂停后再生成红门".into())
}

fn create(
    game: &mut LiveProcess,
    scene: &Session,
    points: &[Point],
    clock: u32,
    pending: &mut Option<Selection>,
) -> Result<()> {
    let data = encode_points(points)?;
    let table = game.allocate_data(data.len()).map_err(|e| e.to_string())?;
    *pending = Some(Selection {
        pid: scene.pid,
        base: scene.base,
        manager: scene.manager,
        world: scene.dims.1,
        table,
        points: points.to_vec(),
        previous: 0.,
        touched: false,
        published: false,
    });
    let item = pending.as_mut().unwrap();
    game.write(table, &data).map_err(|e| e.to_string())?;
    if game.read(table, data.len()).ok() != Some(data) {
        return Err("红门坐标回读不一致".into());
    }
    let _pause = game.suspend().map_err(|e| e.to_string())?;
    night_tick(game, clock)?;
    item.previous = scene.idle(game)?;
    let result = item.install(game);
    if result.is_err() && item.touched {
        // Keep the installation and its rollback in the same paused frame.
        for (address, native, ours) in item.settings().iter().rev() {
            if game.read(*address, native.len()).ok().as_ref() == Some(ours) {
                crate::write_cave_site(game, *address, native);
            }
        }
    }
    result
}

pub(super) fn spawn(
    game: &mut LiveProcess,
    points: &[Point],
    duration: f32,
    pid: Option<u32>,
    token: Option<&str>,
    signature: Option<&str>,
) -> std::result::Result<Value, EventFailure> {
    let _manual = crate::timer_session::manual("countdown")?;
    let mut pending = PENDING.lock().map_err(|_| "红门请求状态不可用")?;
    finish(game, &mut pending).map_err(EventFailure::uncertain)?;
    let scene = Session::open(game, pid, token)?;
    scene.bounds(points, signature)?;
    verify_game(game)?;
    scene.idle(game)?;
    let clock = check_running(game)?;
    if let Err(error) = create(game, &scene, points, clock, &mut pending) {
        if let Err(restore) = finish(game, &mut pending) {
            return Err(EventFailure::uncertain(format!("{error}。{restore}")));
        }
        return Err(error.into());
    }
    let previous = pending.as_ref().unwrap().previous;
    let deadline = Instant::now() + Duration::from_secs(4);
    let mut last = "游戏尚未进入本轮传送".to_string();
    let mut observed = None;
    while Instant::now() < deadline {
        if let Err(error) = scene.check(game) {
            last = error;
            break;
        }
        if matches!(read_i32(game, scene.manager + MANAGER_STATE), Some(1 | 3)) {
            match observe(game, scene.base, scene.manager, points) {
                Ok(value) => {
                    observed = Some(value);
                    break;
                }
                Err(e) => {
                    last = e;
                    // Already initialized every graphic? A wrong point or an
                    // unexpected type cannot be fixed by waiting for monsters.
                    if read_records(
                        game,
                        scene.manager + MANAGER_PORTALS_BEGIN,
                        GATE_SIZE,
                        POSITION_CAPACITY,
                    )
                    .is_ok_and(|v| !v.is_empty() && v.chunks_exact(GATE_SIZE).all(|r| r[20] == 1))
                    {
                        break;
                    }
                }
            }
        }
        thread::sleep(Duration::from_millis(8));
    }
    finish(game, &mut pending).map_err(EventFailure::submitted_uncertain)?;
    let observed = observed.ok_or_else(|| {
        EventFailure::submitted_uncertain(format!(
            "本次生成尚未确认。{last}。请先查看当前波次，勿重复提交"
        ))
    })?;
    let _pause = game
        .suspend()
        .map_err(|e| EventFailure::submitted_uncertain(e.to_string()))?;
    scene
        .check(game)
        .map_err(EventFailure::submitted_uncertain)?;
    verify_game(game).map_err(EventFailure::submitted_uncertain)?;
    let result = observe(game, scene.base, scene.manager, points)
        .map_err(EventFailure::submitted_uncertain)?;
    if result.handles != observed.handles
        || !matches!(read_i32(game, scene.manager + MANAGER_STATE), Some(1 | 3))
    {
        return Err(EventFailure::submitted_uncertain(
            "波次发生了变化，未调整其他事件的持续时间",
        ));
    }
    let (before, applied) =
        write_f32_readback_transactional(game, scene.manager + TIMER, duration, "红门持续时间")
            .map_err(EventFailure::submitted_uncertain)?;
    *MANUAL
        .lock()
        .map_err(|_| EventFailure::submitted_uncertain("红门状态记录失败"))? = Some(ManualWave {
        pid: scene.pid,
        manager: scene.manager,
        world: scene.dims.1,
        handles: result.handles,
        points: points.to_vec(),
        previous,
    });
    Ok(json!({
        "ok":true,"confirmed":true,"queued":true,"native":true,"placement":"指定落点",
        "count":result.points.len(),"points":result.points,"requested_points":points,
        "pending_per_door":result.tasks,"points_confirmed":true,
        "duration":duration,"duration_requested":duration,"duration_before":before,
        "duration_applied":applied,"duration_readback":applied,"native_timer":applied,
        "pid":scene.pid,"world_session":token,"signature":signature
    }))
}

fn expire(memory: &mut impl MemorySource, manager: u32) -> Result<()> {
    // Stage 2 with no time remaining is completed natively by MonstersWaves::Update.
    // Do not release door or monster references outside the game's own close path.
    write_queue_fields_transactional(
        memory,
        manager,
        &[
            (TIMER, 0.0f32.to_bits(), "本场剩余时间"),
            (MANAGER_STATE, 2, "结束当前波次"),
        ],
    )
    .map_err(|failure| failure.message)
}

pub(super) fn end(
    game: &mut LiveProcess,
    pid: Option<u32>,
    token: Option<&str>,
) -> std::result::Result<Value, EventFailure> {
    let _manual = crate::timer_session::manual("countdown")?;
    let mut pending = PENDING.lock().map_err(|_| "红门请求状态不可用")?;
    finish(game, &mut pending).map_err(EventFailure::uncertain)?;
    let scene = Session::open(game, pid, token)?;
    verify_game(game)?;
    let mut manual = MANUAL.lock().map_err(|_| "红门场次记录不可读")?;
    let previous = {
        let _pause = game.suspend().map_err(|e| e.to_string())?;
        scene.check(game)?;
        let state = portal_manager_state(&super::manager_status(game)?)?;
        if state.enabled != 1
            || !matches!(state.state, 1..=3)
            || (state.portals == 0 && state.spawn_entities == 0)
        {
            return Err("当前没有可结束的红门事件".into());
        }
        let previous = manual
            .as_ref()
            .filter(|wave| {
                wave.pid == scene.pid
                    && wave.manager == scene.manager
                    && wave.world == scene.dims.1
                    && observe(game, scene.base, scene.manager, &wave.points)
                        .is_ok_and(|r| r.handles == wave.handles)
            })
            .map(|wave| wave.previous);
        expire(game, scene.manager).map_err(EventFailure::uncertain)?;
        previous
    };
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
        scene
            .check(game)
            .map_err(EventFailure::submitted_uncertain)?;
        if read_i32(game, scene.manager + MANAGER_STATE) != Some(0) {
            continue;
        }
        let _pause = game
            .suspend()
            .map_err(|e| EventFailure::submitted_uncertain(e.to_string()))?;
        scene
            .check(game)
            .map_err(EventFailure::submitted_uncertain)?;
        let state = portal_manager_state(
            &super::manager_status(game).map_err(EventFailure::submitted_uncertain)?,
        )
        .map_err(EventFailure::submitted_uncertain)?;
        if state.state != 0
            || state.portals != 0
            || state.spawn_entities != 0
            || !read_records(game, scene.manager + 0x2C, TASK_SIZE, 4096)
                .map_err(EventFailure::submitted_uncertain)?
                .is_empty()
        {
            continue;
        }
        if let Some(seconds) = previous {
            write_f32_readback_transactional(game, scene.manager + TIMER, seconds, "原波次倒计时")
                .map_err(EventFailure::submitted_uncertain)?;
        }
        *manual = None;
        return Ok(
            json!({"ok":true,"queued":true,"confirmed":true,"native":true,
            "restored_countdown":previous,"portal_count":0,"wave_count":0,"spawn_tasks":0}),
        );
    }
    Err(EventFailure::submitted_uncertain(
        "游戏还没有完成波次清理，请恢复游戏运行并刷新",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_memory::MockMemory;
    const BASE: u32 = 0x400000;
    const M: u32 = 0x20000;
    const DOORS: u32 = 0x30000;
    const TASKS: u32 = 0x40000;
    fn put(buf: &mut [u8], offset: usize, value: u32) {
        buf[offset..offset + 4].copy_from_slice(&value.to_le_bytes())
    }
    fn fixture(points: &[Point]) -> MockMemory {
        let mut m = MockMemory::new();
        let mut manager = vec![0; 0x80];
        let mut doors = vec![0; points.len() * GATE_SIZE];
        let mut tasks = vec![0; points.len() * TASK_SIZE];
        for (off, table, n) in [(0x38, DOORS, doors.len()), (0x2c, TASKS, tasks.len())] {
            put(&mut manager, off, table);
            put(&mut manager, off + 4, table + n as u32);
            put(&mut manager, off + 8, table + n as u32);
        }
        for (i, &(x, y)) in points.iter().enumerate() {
            let handle = 0x50000 + i as u32 * 0x100;
            m.map(
                handle,
                (BASE + world_activity::DOOR_27594712_VTABLE)
                    .to_le_bytes()
                    .to_vec(),
            );
            put(&mut doors, i * GATE_SIZE + 4, x as u32);
            put(&mut doors, i * GATE_SIZE + 8, y as u32);
            put(&mut doors, i * GATE_SIZE + 12, handle);
            doors[i * GATE_SIZE + 20] = 1;
            put(&mut tasks, i * TASK_SIZE + 28, x as u32);
            put(&mut tasks, i * TASK_SIZE + 32, y as u32);
        }
        m.map(M, manager).map(DOORS, doors).map(TASKS, tasks);
        m
    }
    #[test]
    fn native_gate_table_preserves_all_pairs_in_preview_order() {
        for n in 1..=20 {
            let cells: Vec<_> = (0..n).map(|i| (100 - i, 30 + i % 4)).collect();
            let wire = encode_points(&cells).unwrap();
            assert_eq!(wire.len(), cells.len() * 8);
            assert_eq!(
                wire.chunks_exact(8)
                    .map(|row| point(row, 0))
                    .collect::<Vec<_>>(),
                cells
            );
            let m = fixture(&cells);
            let event = observe(&m, BASE, M, &cells).unwrap();
            assert_eq!(event.points, cells);
            assert_eq!(event.tasks, vec![1; cells.len()]);
            assert_eq!(event.handles.len(), cells.len());
        }
        for bad in [
            vec![],
            vec![(9, 4), (9, 4)],
            vec![(-1, 2)],
            (0..21).map(|col| (col, 1)).collect(),
        ] {
            assert!(encode_points(&bad).is_err());
        }
    }
    #[test]
    fn director_and_current_wave_share_the_same_order_and_reject_stale_doors() {
        const WORLD: u32 = 0x60000;
        let mut m = fixture(&[(145, 42), (27, 42)]);
        let layout = ctw_game::read_layout::ReadLayout::for_build(Some(STEAM_27594712));
        m.map(BASE + layout.world, WORLD.to_le_bytes().to_vec());
        m.map(BASE + layout.waves, M.to_le_bytes().to_vec());
        m.map(
            WORLD + layout.size,
            [230u32.to_le_bytes(), 100u32.to_le_bytes()].concat(),
        );
        m.write(
            M,
            &(BASE + world_activity::WAVES_27594712_VTABLE).to_le_bytes(),
        )
        .unwrap();
        m.write(M + MANAGER_EXPIRY_OWNER, &WORLD.to_le_bytes())
            .unwrap();
        m.write(M + MANAGER_STATE, &3u32.to_le_bytes()).unwrap();
        let mut game = ctw_game::Game::new(&mut m, BASE);
        game.reads = layout;
        let wave = world_activity::waves_new_build(&game, M).unwrap();
        assert_eq!(wave["portal_count"], 2);
        assert_eq!(
            wave["sites"],
            json!([{"col":145,"row":42,"pending":1},{"col":27,"row":42,"pending":1}])
        );
        game.mem.write(DOORS + 20, &[0]).unwrap();
        assert!(world_activity::waves_new_build(&game, M).unwrap()["sites"].is_null());
        game.mem.write(M, &0u32.to_le_bytes()).unwrap();
        assert!(world_activity::waves_new_build(&game, M).is_err());
    }

    #[test]
    fn never_confirms_natural_replacement_partial_duplicate_or_wrong_origin() {
        let expected = [(14, 40), (170, 39)];
        let m = fixture(&expected);
        assert!(observe(&m, BASE, M, &[(14, 40)]).is_err());
        assert!(observe(&m, BASE, M, &[(170, 39), (14, 40)]).is_err());
        assert!(observe(&m, BASE, M, &[(111, 39), (170, 39)]).is_err());
        for (at, value) in [
            (DOORS + 20, 0u32),
            (DOORS + 24 + 12, 0x50000),
            (DOORS + 12, 0),
            (TASKS + 28, 111),
            (M + 0x3c, DOORS + 7),
            (M + 0x34, TASKS),
            (0x50000, 0),
        ] {
            let mut other = fixture(&expected);
            other.write(at, &value.to_le_bytes()).unwrap();
            assert!(observe(&other, BASE, M, &expected).is_err(), "at={at}");
        }
    }
    #[test]
    fn finish_only_requests_the_native_expiry_and_preserves_lists() {
        let mut m = fixture(&[(47, 41), (145, 42)]);
        m.write(M + TIMER, &60f32.to_le_bytes()).unwrap();
        m.write(M + MANAGER_STATE, &3u32.to_le_bytes()).unwrap();
        let old = m.read(M + 0x2c, 0x28).unwrap();
        expire(&mut m, M).unwrap();
        assert_eq!(read_i32(&m, M + MANAGER_STATE), Some(2));
        assert_eq!(read_f32(&m, M + TIMER), Some(0.));
        assert_eq!(old, m.read(M + 0x2c, 0x28).unwrap());
    }
    #[test]
    fn request_settings_are_disjoint_and_replace_only_whole_instructions() {
        let select = Selection {
            pid: 1,
            base: BASE,
            manager: M,
            world: 0x80000,
            table: 0x61000,
            points: vec![(47, 41), (170, 39)],
            previous: 100.,
            published: false,
            touched: false,
        };
        let sites = select.settings();
        assert_eq!(sites[0].2.last(), Some(&2));
        for (i, (address, orig, replacement)) in sites.iter().enumerate() {
            assert_eq!(orig.len(), replacement.len());
            assert!(
                address >= &(BASE + ACTION)
                    && *address + orig.len() as u32 <= BASE + ACTION + 0x400
            );
            for (other, data, _) in &sites[..i] {
                assert!(
                    *other + data.len() as u32 <= *address
                        || *address + orig.len() as u32 <= *other
                );
            }
        }
    }

    fn live_preflight() -> (LiveProcess, Session, String, String, Vec<Point>, Value) {
        let before = crate::read_monsters_waves().unwrap();
        let pid = before["pid"].as_u64().unwrap() as u32;
        let token = before["world_session"].as_str().unwrap().to_string();
        let signature = before["signature"].as_str().unwrap().to_string();
        assert_eq!(before["build"], STEAM_27594712);
        assert_eq!(
            std::env::var("CTW_TEST_RED_WORLD").unwrap(),
            format!("{pid}/{token}")
        );
        let points: Vec<Point> =
            serde_json::from_str(&std::env::var("CTW_TEST_RED_CELLS").unwrap()).unwrap();
        assert!((1..=2).contains(&points.len()));
        assert_eq!(before["state"], 0);
        assert_eq!(before["spawn_tasks"], 0);
        assert_eq!(before["wave_count"], 0);
        assert_eq!(before["portal_count"], 0);
        assert!(before["countdown"].as_f64().unwrap() > 60.);
        let mut game = LiveProcess::attach(crate::GAME_EXE).unwrap();
        verify_game(&game).unwrap();
        let now = crate::read_time_from(&mut game);
        let remaining = now.bounds.as_ref().unwrap().night_end - now.current.unwrap();
        assert_eq!(now.phase.as_deref(), Some("夜晚"));
        assert!(
            remaining > 10. && now.speed.unwrap() <= 1. && now.active_speed.unwrap_or(1.) <= 1.
        );
        let scene = Session::open(&mut game, Some(pid), Some(&token)).unwrap();
        scene.idle(&mut game).unwrap();
        let terrain =
            crate::runtime_checks::read_layers(&mut game, scene.base, scene.dims).unwrap();
        scene.bounds(&points, Some(&signature)).unwrap();
        for &(x, y) in &points {
            assert!(y + 1 < scene.dims.3);
            let at = (y * scene.dims.2 + x) as usize;
            assert_eq!(terrain.front[at], 65535);
            assert_eq!(terrain.water[at] & 31, 0);
            assert_eq!(terrain.explored[at], 1);
            assert_ne!(terrain.w2[at + scene.dims.2 as usize], 65535);
        }
        (game, scene, token, signature, points, before)
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "Explicit opt-in. Submit and immediately end ONE wave with the real desktop controls."]
    fn one_desktop_wave() {
        assert_eq!(std::env::var("CTW_TEST_RED_UI").as_deref(), Ok("one-wave"));
        let (game, scene, token, signature, points, _) = live_preflight();
        let expected = json!({"pid":scene.pid,"token":token,"signature":signature,"points":points});
        let outcome =
            std::panic::catch_unwind(|| crate::desktop_read_test::run_red_submission(&expected));
        if let Err(problem) = outcome {
            // Never act on a different wave, even in the same world.
            let own = MANUAL.lock().unwrap().as_ref().is_some_and(|m| {
                m.pid == scene.pid
                    && m.world == scene.dims.1
                    && m.manager == scene.manager
                    && m.points == points
                    && observe(&game, scene.base, scene.manager, &points)
                        .is_ok_and(|v| v.handles == m.handles)
            });
            if own {
                let cleanup =
                    super::super::end_current_monster_portal_event(Some(scene.pid), Some(token));
                eprintln!("RED_TEST_CLEANUP={cleanup}");
            }
            std::panic::resume_unwind(problem);
        }
        assert!(MANUAL.lock().unwrap().is_none());
        assert!(PENDING.lock().unwrap().is_none());
        verify_game(&game).unwrap();
    }

    #[test]
    #[ignore = "Live night, explicit game/world and map cells. End only this test wave immediately."]
    fn one_verified_event_then_restore() {
        let (game, scene, token, signature, points, before) = live_preflight();
        let pid = scene.pid;
        let start = Instant::now();
        let result = super::super::spawn_monster_portal(
            points.iter().map(|&(x, y)| vec![x, y]).collect(),
            60.,
            Some(pid),
            Some(token.clone()),
            Some(signature),
        );
        let first = crate::read_monsters_waves();
        thread::sleep(Duration::from_millis(68));
        let active = crate::read_monsters_waves();
        let snapshot = read_records(&game, scene.manager + MANAGER_PORTALS_BEGIN, GATE_SIZE, 20);
        let details = snapshot.as_ref().ok().map(|raw| {
            raw.chunks_exact(GATE_SIZE)
                .map(|r| {
                    let a = u32::from_le_bytes(r[12..16].try_into().unwrap());
                    (
                        point(r, 4),
                        r[20],
                        read_u32(&game, a).map(|v| v.wrapping_sub(game.base)),
                    )
                })
                .collect::<Vec<_>>()
        });
        let ours = details.as_ref().is_some_and(|observations| {
            observations.iter().map(|r| r.0).collect::<Vec<_>>() == points
        });
        let elapsed = start.elapsed().as_millis();
        let ended = if ours && (result["submitted"] == true || result["confirmed"] == true) {
            super::super::end_current_monster_portal_event(Some(pid), Some(token.clone()))
        } else {
            Value::Null
        };
        let mut after = crate::read_monsters_waves();
        if ended["confirmed"] == true
            && ended["restored_countdown"].is_null()
            && after.as_ref().is_ok_and(|r| {
                r["state"] == 0 && r["world_session"] == token && r["portal_count"] == 0
            })
        {
            let restored = crate::write_timer(
                before["countdown"].as_f64().unwrap(),
                Some(pid),
                Some(token.clone()),
            );
            println!("RED_CLOCK_RESET={restored}");
            after = crate::read_monsters_waves();
        }
        println!("RED_RESULT={result}");
        println!("RED_CHECK={details:?} elapsed={elapsed}ms");
        println!("RED_STARTED={first:?}");
        println!("RED_ACTIVE={active:?}");
        println!("RED_END={ended}");
        println!("RED_AFTER={after:?}");
        verify_game(&game).unwrap();
        assert!(PENDING.lock().unwrap().is_none());
        assert_eq!(result["ok"], true, "{result}");
        assert_eq!(result["points"], json!(points));
        assert_eq!(result["duration_readback"], 60.);
        assert_eq!(ended["ok"], true, "{ended}");
        let wave = active.unwrap();
        let time = wave["countdown"].as_f64().unwrap();
        assert!(time < 60. && time > 57.);
        assert_eq!(wave["portal_count"], points.len());
        assert_eq!(wave["wave_count"], 0);
        assert!(wave["spawn_tasks"].as_u64().unwrap() > 0);
        assert_eq!(wave["sites"].as_array().unwrap().len(), points.len());
        let restored = after.unwrap();
        for k in ["state", "wave_count", "portal_count", "spawn_tasks"] {
            assert_eq!(restored[k], 0);
        }
        assert!(
            (restored["countdown"].as_f64().unwrap() - before["countdown"].as_f64().unwrap()).abs()
                < 3.
        );
    }
}
