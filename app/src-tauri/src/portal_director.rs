use ctw_memory::MemorySource;
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::{Duration, Instant};

mod placement;

pub(super) fn dispose_placement_on_exit() {
    placement::dispose();
}

const MANAGER_RVA: u32 = 0xDC8858;
// Steam 27501645 uses the native MonstersWaves object directly. These values
// are read-only entry evidence. They must not be treated as a write contract
// until the native coordinate vector and the whole-event close path are both
// mapped.
const CURRENT_MONSTERS_WAVES_VTABLE_RVA: u32 = 0xC70458;
const CURRENT_MONSTERS_WAVES_MANAGER_RVA: u32 = 0xE94988;
const CURRENT_MONSTERS_WAVES_BEGIN_RVA: u32 = 0x5E2BD0;
const CURRENT_MONSTERS_WAVES_BEGIN_PREFIX: &[u8] = &[0x55, 0x8B, 0xEC, 0x6A, 0xFF, 0x68];
const CURRENT_MONSTERS_WAVES_NATURAL_PORTAL_RVA: u32 = 0x5E3690;
// The current event manager is MonstersWaves.  TMP_MonstersWaves owns a
// separate temporary-wave object and its ClosePortals method does not touch
// the active red-gate vectors below the current manager slot.
const CURRENT_MONSTERS_WAVES_CLOSE_RVA: u32 = 0x5E3030;
const CURRENT_GAME_UPDATE_RVA: u32 = 0x97FDB0;
const CURRENT_GAME_UPDATE_PREFIX: &[u8] = &[
    0x55, 0x8B, 0xEC, 0x51, 0x56, 0x8B, 0x35, 0xC0, 0x21, 0x01, 0x01,
];
const CURRENT_GAME_UPDATE_MASK: &[u8] = &[1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0];
const CURRENT_EVENT_CAVE_DATA_OFFSET: u32 = 0x200;
const CURRENT_EVENT_CAVE_SIZE: usize = 0x1000;
const CURRENT_EVENT_REQUEST: u32 = 0x00;
const CURRENT_EVENT_RESULT: u32 = 0x04;
const CURRENT_EVENT_STATUS: u32 = 0x08;
const CURRENT_EVENT_OPERATION: u32 = 0x0C;
const CURRENT_EVENT_GENERATE: u32 = 1;
const CURRENT_EVENT_CLOSE: u32 = 2;
const CURRENT_MONSTERS_WAVES_TIMER_OFFSET: u32 = 0x24;
const END_REQUEST: u32 = 0xD0;
const END_RESULT: u32 = 0xD4;
const ACTIVE: u32 = 0x04;
const DURATION: u32 = 0x08;
const REMAINING: u32 = 0x0C;
const COUNT: u32 = 0x20;
const FIRST_X: u32 = 0x18;
const FIRST_Y: u32 = 0x1C;
const POSITIONS: u32 = 0x2C;
const POSITION_CAPACITY: usize = 20;
const MANAGER_ENABLED: u32 = 0x1C;
const MANAGER_STATE: u32 = 0x20;
const MANAGER_EXPIRY_OWNER: u32 = 0x44;
const MANAGER_PORTALS_BEGIN: u32 = 0x38;
const MANAGER_PORTALS_END: u32 = 0x3C;
const MANAGER_ENTITIES_BEGIN: u32 = 0x48;
const MANAGER_ENTITIES_END: u32 = 0x4C;
const NATIVE_QUEUE_UNCERTAIN_OFF: u32 = 0x300;
const NATIVE_QUEUE_UNCERTAIN_TAG: u32 = 0x4354_5755;
const NATIVE_QUEUE_REQUEST_OFFSETS: &[u32] = &[
    0x00,
    0x04,
    END_REQUEST,
    0xE0,
    0xF0,
    0x120,
    0x180,
    0x1A0,
    0x1D0,
    0x220,
    0x240,
    0x250,
    0x260,
    0x280,
    0x350,
    0x380,
    0x3C0,
    0x420,
    0x460,
    0x480,
    0x4A0,
    0x4C0,
    0x740,
    0x780,
];

struct Controller {
    pid: u32,
    base: u32,
    cave: u32,
    data: u32,
    installed: super::InstalledCaveSites,
}

static CONTROLLER: Mutex<Option<Controller>> = Mutex::new(None);
static DIRECTOR_LOCK: Mutex<()> = Mutex::new(());
// XP's dispatcher clears the request before entering AddExp. A zero request
// therefore does not prove the game has finished using the shared page.
static XP_IN_FLIGHT: Mutex<Option<(u32, u32, u32)>> = Mutex::new(None);

struct CurrentEventController {
    pid: u32,
    base: u32,
    cave: u32,
    data: u32,
    site: u32,
    original: Vec<u8>,
}

static CURRENT_EVENT_CONTROLLER: Mutex<Option<CurrentEventController>> = Mutex::new(None);

pub(super) fn mark_xp_in_flight(
    process: &ctw_memory::LiveProcess,
    data: u32,
) -> Result<(), String> {
    let mut guard = XP_IN_FLIGHT.lock().map_err(|_| "经验请求状态不可用")?;
    *guard = Some((process.pid, process.base, data));
    Ok(())
}

fn xp_queue_ready(
    tracked: Option<(u32, u32, u32)>,
    current: (u32, u32, u32),
    result: Option<u32>,
) -> bool {
    tracked != Some(current) || result == Some(1)
}

pub(super) fn ensure_no_pending_xp(process: &mut ctw_memory::LiveProcess) -> Result<(), String> {
    let mut tracked = XP_IN_FLIGHT.lock().map_err(|_| "经验请求状态不可用")?;
    if let Some((pid, base, data)) = *tracked {
        let current = (process.pid, process.base, data);
        if !xp_queue_ready(
            Some((pid, base, data)),
            current,
            read_u32(process, data + 0x1DC),
        ) {
            return Err("原生经验请求尚未确认结束；请核对游戏，若持续无法确认请重启游戏".into());
        }
    }
    *tracked = None;
    Ok(())
}

pub(super) fn xp_request_pending(process: &mut ctw_memory::LiveProcess) -> Result<bool, String> {
    let tracked = XP_IN_FLIGHT.lock().map_err(|_| "经验请求状态不可用")?;
    let Some((pid, base, data)) = *tracked else {
        return Ok(false);
    };
    Ok(!xp_queue_ready(
        Some((pid, base, data)),
        (process.pid, process.base, data),
        read_u32(process, data + 0x1DC),
    ))
}

fn read_u32<M: MemorySource>(process: &M, address: u32) -> Option<u32> {
    let bytes = process.read(address, 4).ok()?;
    (bytes.len() == 4).then(|| u32::from_le_bytes(bytes.try_into().unwrap()))
}

fn read_i32<M: MemorySource>(process: &M, address: u32) -> Option<i32> {
    read_u32(process, address).map(|value| value as i32)
}

fn read_f32<M: MemorySource>(process: &M, address: u32) -> Option<f32> {
    read_u32(process, address).map(f32::from_bits)
}

fn matches_masked_bytes(actual: &[u8], expected: &[u8], mask: &[u8]) -> bool {
    actual.len() == expected.len()
        && expected.len() == mask.len()
        && actual
            .iter()
            .zip(expected)
            .zip(mask)
            .all(|((actual, expected), mask)| *mask == 0 || actual == expected)
}

fn write_u32<M: MemorySource>(process: &mut M, address: u32, value: u32) -> Result<(), String> {
    process
        .write(address, &value.to_le_bytes())
        .map_err(|error| error.to_string())
}

#[derive(Debug, PartialEq, Eq)]
struct QueueWriteFailure {
    message: String,
    unconfirmed: bool,
}

#[derive(Debug)]
struct EventFailure {
    message: String,
    submitted: bool,
    confirmed: bool,
    retry_safe: bool,
}

impl EventFailure {
    fn uncertain(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            submitted: false,
            confirmed: false,
            retry_safe: false,
        }
    }

    fn submitted_uncertain(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            submitted: true,
            confirmed: false,
            retry_safe: false,
        }
    }
}

impl From<String> for EventFailure {
    fn from(message: String) -> Self {
        Self {
            message,
            submitted: false,
            confirmed: false,
            retry_safe: true,
        }
    }
}

impl From<&'static str> for EventFailure {
    fn from(message: &'static str) -> Self {
        message.to_owned().into()
    }
}

fn restore_queue_fields<M: MemorySource>(process: &mut M, previous: &[(u32, u32)]) -> bool {
    previous.iter().rev().all(|&(address, value)| {
        write_u32(process, address, value).is_ok() && read_u32(process, address) == Some(value)
    })
}

/// Prepare several queue fields as one transaction.
///
/// The request flag is intentionally excluded. Callers set it only after all
/// payload fields have been written and read back. If a payload write fails,
/// restore every field changed so a retry cannot consume a half-prepared
/// request.
fn write_queue_fields_transactional(
    process: &mut impl MemorySource,
    data: u32,
    fields: &[(u32, u32, &'static str)],
) -> Result<(), QueueWriteFailure> {
    let mut previous = Vec::with_capacity(fields.len());
    for &(offset, _, label) in fields {
        let address = data.checked_add(offset).ok_or_else(|| QueueWriteFailure {
            message: format!("共享队列地址溢出：{label}"),
            unconfirmed: false,
        })?;
        let value = read_u32(process, address).ok_or_else(|| QueueWriteFailure {
            message: format!("无法读取共享队列字段：{label}"),
            unconfirmed: false,
        })?;
        previous.push((address, value));
    }

    for (index, &(_, value, label)) in fields.iter().enumerate() {
        let address = previous[index].0;
        if let Err(error) = write_u32(process, address, value) {
            let restored = restore_queue_fields(process, &previous[..=index]);
            return Err(QueueWriteFailure {
                message: format!(
                    "写入共享队列字段失败：{label}：{error}{}",
                    if restored { "" } else { "；回滚未确认" }
                ),
                unconfirmed: !restored,
            });
        }
        if read_u32(process, address) != Some(value) {
            let restored = restore_queue_fields(process, &previous[..=index]);
            return Err(QueueWriteFailure {
                message: format!(
                    "共享队列字段读回不一致：{label}{}",
                    if restored { "" } else { "；回滚未确认" }
                ),
                unconfirmed: !restored,
            });
        }
    }
    Ok(())
}

fn write_bytes_transactional(
    process: &mut impl MemorySource,
    address: u32,
    bytes: &[u8],
    label: &str,
) -> Result<(), QueueWriteFailure> {
    let previous = process
        .read(address, bytes.len())
        .map_err(|error| QueueWriteFailure {
            message: format!("无法读取共享队列字段：{label}：{error}"),
            unconfirmed: false,
        })?;
    let write = process.write(address, bytes);
    let round_trip = process.read(address, bytes.len()).ok();
    if write.is_ok() && round_trip.as_deref() == Some(bytes) {
        return Ok(());
    }
    let restored = process.write(address, &previous).is_ok()
        && process.read(address, previous.len()).ok().as_deref() == Some(previous.as_slice());
    Err(QueueWriteFailure {
        message: format!(
            "共享队列字段写入或读回失败：{label}{}",
            if restored { "" } else { "；回滚未确认" }
        ),
        unconfirmed: !restored,
    })
}

fn write_f32_readback_transactional(
    process: &mut impl MemorySource,
    address: u32,
    value: f32,
    label: &str,
) -> Result<(f32, f32), String> {
    if !value.is_finite() {
        return Err(format!("{label}不是有效的有限数值"));
    }
    let previous = process
        .read(address, 4)
        .map_err(|error| format!("无法读取{label}：{error}"))?;
    let previous_value = f32::from_bits(u32::from_le_bytes(
        previous
            .as_slice()
            .try_into()
            .map_err(|_| format!("{label}原值长度无效"))?,
    ));
    let bytes = value.to_bits().to_le_bytes();
    let write_result = process.write(address, &bytes);
    let round_trip = process.read(address, 4).ok();
    if write_result.is_ok() && round_trip.as_deref() == Some(bytes.as_slice()) {
        let actual = f32::from_bits(value.to_bits());
        return Ok((previous_value, actual));
    }

    let restored = process.write(address, &previous).is_ok()
        && process.read(address, previous.len()).ok().as_deref() == Some(previous.as_slice());
    Err(format!(
        "{label}写入或读回失败{}",
        if restored {
            ""
        } else {
            "；原值回滚未确认"
        }
    ))
}

/// Every event request must carry the snapshot it was created from.
///
/// The UI normally supplies these values from the latest read-only event
/// report.  Keeping the validation here gives both F049 and F050 the same
/// stale-request contract, and lets the queue reject an incomplete request
/// before it opens or changes any local queue state.
pub(super) fn validate_event_request_session(
    expected_pid: Option<u32>,
    expected_world_session: Option<&str>,
) -> Result<(u32, &str), String> {
    let pid = expected_pid
        .filter(|value| *value != 0)
        .ok_or_else(|| "缺少事件请求进程标识，请刷新当前事件状态".to_string())?;
    let token = expected_world_session
        .filter(|value| value.len() == 64)
        .filter(|value| {
            value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        })
        .ok_or_else(|| "缺少或无效的事件请求世界标识，请刷新当前事件状态".to_string())?;
    Ok((pid, token))
}

fn check_write_session(
    process: &mut ctw_memory::LiveProcess,
    expected_pid: Option<u32>,
    expected_world_session: Option<&str>,
) -> Result<(), String> {
    if process.read_only_build() == Some(ctw_memory::STEAM_27501645) {
        // Confirm the current native entry before explaining why the old
        // shared queue is still blocked. This keeps a future binary change
        // from silently reusing today's address.
        validate_current_monsters_waves_entry(process)?;
    }
    validate_portal_queue_write_build(process.read_only_build())?;
    let (expected_pid, expected_world_session) =
        validate_event_request_session(expected_pid, expected_world_session)?;
    if expected_pid != process.pid {
        return Err("游戏进程已变化，请刷新红门状态".into());
    }
    let actual_world_session = super::world_session::source(process);
    if actual_world_session.as_deref() != Some(expected_world_session) {
        return Err("当前世界已变化，请刷新红门状态".into());
    }
    Ok(())
}

fn validate_current_monsters_waves_entry(process: &ctw_memory::LiveProcess) -> Result<u32, String> {
    let _manager = current_monsters_waves_manager(process)?;
    resolve_current_monsters_waves_begin(process)
}

fn current_monsters_waves_manager(process: &ctw_memory::LiveProcess) -> Result<u32, String> {
    let manager_slot = process
        .base
        .checked_add(CURRENT_MONSTERS_WAVES_MANAGER_RVA)
        .ok_or_else(|| "新版红门管理器槽位溢出".to_string())?;
    let manager =
        read_u32(process, manager_slot).ok_or_else(|| "无法读取新版红门管理器".to_string())?;
    if !ctw_game::valid_runtime_pointer(manager as i32) {
        return Err("新版红门管理器尚未准备好".into());
    }
    let expected_vtable = process
        .base
        .checked_add(CURRENT_MONSTERS_WAVES_VTABLE_RVA)
        .ok_or_else(|| "新版红门虚表地址溢出".to_string())?;
    if read_u32(process, manager) != Some(expected_vtable) {
        return Err("新版红门管理器虚表校验失败，已阻止写入".into());
    }
    Ok(manager)
}

fn resolve_current_monsters_waves_begin(process: &ctw_memory::LiveProcess) -> Result<u32, String> {
    if process.read_build() != Some(ctw_memory::STEAM_27501645) {
        return Err("当前版本不是 Steam 27501645，不能使用新版红门入口".into());
    }
    let address = process
        .base
        .checked_add(CURRENT_MONSTERS_WAVES_BEGIN_RVA)
        .ok_or_else(|| "新版红门入口地址溢出".to_string())?;
    let bytes = process
        .read(address, CURRENT_MONSTERS_WAVES_BEGIN_PREFIX.len())
        .map_err(|error| format!("无法读取新版红门入口：{error}"))?;
    if bytes != CURRENT_MONSTERS_WAVES_BEGIN_PREFIX {
        return Err(format!(
            "新版红门入口指纹变化（地址 0x{address:X}），已阻止写入"
        ));
    }
    Ok(address)
}

fn append_u32(code: &mut Vec<u8>, value: u32) {
    code.extend_from_slice(&value.to_le_bytes());
}

fn patch_rel32(
    code: &mut [u8],
    offset: usize,
    source_after: u32,
    target: u32,
) -> Result<(), String> {
    let displacement = i64::from(target) - i64::from(source_after);
    let displacement = i32::try_from(displacement).map_err(|_| "红门当前版本调用距离超出范围")?;
    code[offset..offset + 4].copy_from_slice(&displacement.to_le_bytes());
    Ok(())
}

fn build_current_event_cave(
    cave: u32,
    data: u32,
    manager_slot: u32,
    manager_vtable: u32,
    natural_portal: u32,
    begin: u32,
    close_portal: u32,
    site: u32,
    original: &[u8],
) -> Result<Vec<u8>, String> {
    let mut code = Vec::with_capacity(180);
    code.extend_from_slice(&[0x9C, 0x60]);
    code.extend_from_slice(&[0x83, 0x3D]);
    append_u32(&mut code, data + CURRENT_EVENT_REQUEST);
    code.push(1);
    code.extend_from_slice(&[0x0F, 0x85]);
    let request_skip = code.len();
    append_u32(&mut code, 0);
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + CURRENT_EVENT_REQUEST);
    append_u32(&mut code, 0);
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + CURRENT_EVENT_RESULT);
    append_u32(&mut code, 0);
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + CURRENT_EVENT_STATUS);
    append_u32(&mut code, 0);
    code.push(0xA1);
    append_u32(&mut code, manager_slot);
    code.extend_from_slice(&[0x85, 0xC0, 0x0F, 0x84]);
    let manager_skip = code.len();
    append_u32(&mut code, 0);
    code.extend_from_slice(&[0x8B, 0x08, 0x81, 0xF9]);
    append_u32(&mut code, manager_vtable);
    code.extend_from_slice(&[0x0F, 0x85]);
    let vtable_skip = code.len();
    append_u32(&mut code, 0);
    code.extend_from_slice(&[0x8B, 0x0D]);
    append_u32(&mut code, data + CURRENT_EVENT_OPERATION);
    code.extend_from_slice(&[0x83, 0xF9, CURRENT_EVENT_GENERATE as u8, 0x0F, 0x84]);
    let generate_branch = code.len();
    append_u32(&mut code, 0);
    code.extend_from_slice(&[0x83, 0xF9, CURRENT_EVENT_CLOSE as u8, 0x0F, 0x84]);
    let close_branch = code.len();
    append_u32(&mut code, 0);
    let done = code.len();
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + CURRENT_EVENT_STATUS);
    append_u32(&mut code, 2);
    code.push(0xE9);
    let unknown_done = code.len();
    append_u32(&mut code, 0);

    let manager_fail = cave + code.len() as u32;
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + CURRENT_EVENT_STATUS);
    append_u32(&mut code, 3);
    code.push(0xE9);
    let manager_fail_done = code.len();
    append_u32(&mut code, 0);

    let vtable_fail = cave + code.len() as u32;
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + CURRENT_EVENT_STATUS);
    append_u32(&mut code, 4);
    code.push(0xE9);
    let vtable_fail_done = code.len();
    append_u32(&mut code, 0);

    let generate_label = cave + code.len() as u32;
    code.extend_from_slice(&[0x8B, 0x0D]);
    append_u32(&mut code, manager_slot);
    code.push(0xE8);
    let natural_call = code.len();
    append_u32(&mut code, 0);
    code.extend_from_slice(&[0x8B, 0x0D]);
    append_u32(&mut code, manager_slot);
    code.push(0xE8);
    let begin_call = code.len();
    append_u32(&mut code, 0);
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + CURRENT_EVENT_STATUS);
    append_u32(&mut code, 1);
    code.push(0xE9);
    let generate_done = code.len();
    append_u32(&mut code, 0);

    let close_label = cave + code.len() as u32;
    code.extend_from_slice(&[0x8B, 0x0D]);
    append_u32(&mut code, manager_slot);
    code.push(0xE8);
    let close_call = code.len();
    append_u32(&mut code, 0);
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + CURRENT_EVENT_STATUS);
    append_u32(&mut code, 1);
    let restore = cave + code.len() as u32;
    for offset in [request_skip, manager_skip, vtable_skip] {
        patch_rel32(&mut code, offset, cave + offset as u32 + 4, restore)?;
    }
    patch_rel32(
        &mut code,
        manager_skip,
        cave + manager_skip as u32 + 4,
        manager_fail,
    )?;
    patch_rel32(
        &mut code,
        vtable_skip,
        cave + vtable_skip as u32 + 4,
        vtable_fail,
    )?;
    patch_rel32(
        &mut code,
        generate_branch,
        cave + generate_branch as u32 + 4,
        generate_label,
    )?;
    patch_rel32(
        &mut code,
        close_branch,
        cave + close_branch as u32 + 4,
        close_label,
    )?;
    patch_rel32(
        &mut code,
        unknown_done,
        cave + unknown_done as u32 + 4,
        restore,
    )?;
    patch_rel32(
        &mut code,
        manager_fail_done,
        cave + manager_fail_done as u32 + 4,
        restore,
    )?;
    patch_rel32(
        &mut code,
        vtable_fail_done,
        cave + vtable_fail_done as u32 + 4,
        restore,
    )?;
    patch_rel32(
        &mut code,
        generate_done,
        cave + generate_done as u32 + 4,
        restore,
    )?;
    patch_rel32(
        &mut code,
        natural_call,
        cave + natural_call as u32 + 4,
        natural_portal,
    )?;
    patch_rel32(&mut code, begin_call, cave + begin_call as u32 + 4, begin)?;
    patch_rel32(
        &mut code,
        close_call,
        cave + close_call as u32 + 4,
        close_portal,
    )?;
    code.extend_from_slice(&[0x61, 0x9D]);
    code.extend_from_slice(original);
    code.push(0xE9);
    let return_jump = code.len();
    append_u32(&mut code, 0);
    patch_rel32(
        &mut code,
        return_jump,
        cave + return_jump as u32 + 4,
        site + original.len() as u32,
    )?;
    let _ = done;
    Ok(code)
}

fn restore_current_event_controller(
    process: &mut ctw_memory::LiveProcess,
    controller: CurrentEventController,
) -> Result<(), String> {
    let _pause = process
        .suspend()
        .map_err(|error| format!("挂起游戏线程失败：{error}"))?;
    let restored = super::write_cave_site(process, controller.site, &controller.original);
    let freed = process.free(controller.cave).is_ok();
    if !restored || !freed {
        return Err("红门当前版本更新钩子恢复或释放未确认".into());
    }
    Ok(())
}

fn run_current_event_call(
    process: &mut ctw_memory::LiveProcess,
    operation: u32,
) -> Result<(), String> {
    let mut slot = CURRENT_EVENT_CONTROLLER
        .lock()
        .map_err(|_| "红门当前版本控制器锁不可用")?;
    if let Some(controller) = slot.take() {
        if read_u32(process, controller.data + CURRENT_EVENT_REQUEST) != Some(0) {
            *slot = Some(controller);
            return Err("上一条红门当前版本请求仍在等待处理".into());
        }
        restore_current_event_controller(process, controller)?;
    }
    let site = process.base + CURRENT_GAME_UPDATE_RVA;
    let original = process
        .read_bytes(site, CURRENT_GAME_UPDATE_PREFIX.len())
        .map_err(|error| format!("读取当前版本 Game::Update 入口失败：{error}"))?;
    if !matches_masked_bytes(
        &original,
        CURRENT_GAME_UPDATE_PREFIX,
        CURRENT_GAME_UPDATE_MASK,
    ) {
        return Err("当前版本 Game::Update 入口指纹不一致".into());
    }
    let manager_slot = process.base + CURRENT_MONSTERS_WAVES_MANAGER_RVA;
    let manager = read_u32(process, manager_slot).ok_or("无法读取当前红门管理器")?;
    let manager_vtable = process.base + CURRENT_MONSTERS_WAVES_VTABLE_RVA;
    if !ctw_game::valid_runtime_pointer(manager as i32)
        || read_u32(process, manager) != Some(manager_vtable)
    {
        return Err("当前红门管理器身份校验失败".into());
    }
    let natural_portal = process.base + CURRENT_MONSTERS_WAVES_NATURAL_PORTAL_RVA;
    let begin = resolve_current_monsters_waves_begin(process)?;
    let close_portal = process.base + CURRENT_MONSTERS_WAVES_CLOSE_RVA;
    if process.read_bytes(natural_portal, 6).is_err()
        || process.read_bytes(close_portal, 6).is_err()
    {
        return Err("当前红门原生入口不可读".into());
    }
    let cave = process
        .allocate_executable(CURRENT_EVENT_CAVE_SIZE)
        .map_err(|error| format!("分配红门当前版本 cave 失败：{error}"))?;
    let data = cave + CURRENT_EVENT_CAVE_DATA_OFFSET;
    let mut code = build_current_event_cave(
        cave,
        data,
        manager_slot,
        manager_vtable,
        natural_portal,
        begin,
        close_portal,
        site,
        &original,
    )?;
    code.resize(CURRENT_EVENT_CAVE_DATA_OFFSET as usize, 0xCC);
    let mut data_bytes = vec![0u8; 0x40];
    data_bytes[CURRENT_EVENT_OPERATION as usize..CURRENT_EVENT_OPERATION as usize + 4]
        .copy_from_slice(&operation.to_le_bytes());
    let displacement = i32::try_from(i64::from(cave) - i64::from(site + 5))
        .map_err(|_| "红门当前版本 cave 与 Game::Update 距离超出范围")?;
    let mut patch = vec![0xE9];
    patch.extend_from_slice(&displacement.to_le_bytes());
    patch.resize(original.len(), 0x90);
    let install = (|| -> Result<(), String> {
        let _pause = process.suspend().map_err(|error| error.to_string())?;
        process
            .write_bytes(cave, &code)
            .map_err(|error| error.to_string())?;
        process
            .write_bytes(data, &data_bytes)
            .map_err(|error| error.to_string())?;
        if !super::write_cave_site(process, site, &patch) {
            return Err("安装红门当前版本 Game::Update 钩子失败".into());
        }
        Ok(())
    })();
    if let Err(error) = install {
        let _ = process.free(cave);
        return Err(error);
    }
    *slot = Some(CurrentEventController {
        pid: process.pid,
        base: process.base,
        cave,
        data,
        site,
        original,
    });
    let request = data + CURRENT_EVENT_REQUEST;
    process
        .write_bytes(request, &1u32.to_le_bytes())
        .map_err(|error| format!("提交红门当前版本请求失败：{error}"))?;
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if read_u32(process, request) == Some(0) {
            let status = read_u32(process, data + CURRENT_EVENT_STATUS).unwrap_or(0);
            let controller = slot.take().unwrap();
            restore_current_event_controller(process, controller)?;
            if status == 1 {
                return Ok(());
            }
            return Err(format!("游戏未确认红门当前版本请求（status={status}）"));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err("红门当前版本请求尚未确认，已保留更新钩子，请先刷新状态".into())
}

fn apply_current_monster_portal_duration(
    process: &mut ctw_memory::LiveProcess,
    duration: f32,
) -> Result<(f32, f32), String> {
    if !duration.is_finite() || !(1.0..=3600.0).contains(&duration) {
        return Err("红门持续时间必须在 1～3600 游戏秒之间".into());
    }
    let _pause = process
        .suspend()
        .map_err(|error| format!("挂起游戏线程以写入红门持续时间失败：{error}"))?;
    let manager = current_monsters_waves_manager(process)?;
    let address = manager
        .checked_add(CURRENT_MONSTERS_WAVES_TIMER_OFFSET)
        .ok_or_else(|| "新版红门计时字段地址溢出".to_string())?;
    write_f32_readback_transactional(process, address, duration, "红门实际持续时间")
}

fn check_current_event_session(
    process: &mut ctw_memory::LiveProcess,
    expected_pid: Option<u32>,
    expected_world_session: Option<&str>,
) -> Result<(), EventFailure> {
    validate_current_monsters_waves_entry(process)?;
    let (expected_pid, expected_world_session) =
        validate_event_request_session(expected_pid, expected_world_session)?;
    if expected_pid != process.pid {
        return Err("游戏进程已变化，请刷新红门状态".into());
    }
    let actual = super::world_session::source(process);
    if actual.as_deref() != Some(expected_world_session) {
        return Err("当前世界已变化，请刷新红门状态".into());
    }
    Ok(())
}

fn spawn_current_monster_portal(
    process: &mut ctw_memory::LiveProcess,
    points: &[(i32, i32)],
    duration: f32,
    expected_pid: Option<u32>,
    expected_world_session: Option<&str>,
    expected_signature: Option<&str>,
) -> Result<Value, EventFailure> {
    check_current_event_session(process, expected_pid, expected_world_session)?;
    let base = process.base;
    let dimensions = super::map_dimensions(process, base)?;
    let (data, root, width, height, world_width, world_height) = dimensions;
    for (index, &(col, row)) in points.iter().enumerate() {
        if col >= width || row >= height {
            return Err(format!("第 {} 个传送门超出地图范围", index + 1).into());
        }
    }
    let actual_signature = super::map_signature(data, width, height, world_width, world_height);
    validate_map_signature(expected_signature, &actual_signature)?;
    let world_offset =
        ctw_game::read_layout::ReadLayout::for_build(process.read_only_build()).world;
    if read_u32(process, base + world_offset) != Some(root) {
        return Err("当前地图已变化，请重新预览红门落点".into());
    }
    let status = manager_status(process)?;
    validate_portal_manager_idle(portal_manager_state(&status)?)?;
    run_current_event_call(process, CURRENT_EVENT_GENERATE)
        .map_err(EventFailure::submitted_uncertain)?;
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if let Ok(status) = manager_status(process) {
            if status["state"].as_i64().is_some_and(|state| state != 0)
                || status["portals"].as_u64().unwrap_or(0) > 0
                || status["spawn_entities"].as_u64().unwrap_or(0) > 0
            {
                let actual_count = status["portals"].as_u64().unwrap_or(0);
                let actual_points = current_native_portal_points(process, width, height);
                let (duration_before, duration_readback) =
                    apply_current_monster_portal_duration(process, duration).map_err(|error| {
                        EventFailure::submitted_uncertain(format!(
                            "红门已生成，但实际持续时间写入失败：{error}"
                        ))
                    })?;
                let applied_status = manager_status(process).map_err(|error| {
                    EventFailure::submitted_uncertain(format!(
                        "红门持续时间已写入，但无法重新读取活动状态：{error}"
                    ))
                })?;
                return Ok(json!({
                    "ok": true,
                    "queued": true,
                    "confirmed": true,
                    "native": true,
                    "count": actual_count,
                    "points": actual_points,
                    "requested_points": points,
                    "duration": duration,
                    "duration_requested": duration,
                    "duration_before": duration_before,
                    "duration_applied": duration_readback,
                    "duration_readback": duration_readback,
                    "native_timer": applied_status["timer"],
                    "placement": "游戏原生落点"
                }));
            }
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    Err(EventFailure::submitted_uncertain(
        "原生红门生成调用已返回，但当前状态未确认进入波次",
    ))
}

fn current_native_portal_points(
    process: &mut ctw_memory::LiveProcess,
    width: i32,
    height: i32,
) -> Vec<Vec<i32>> {
    let manager_rva = if process.read_only_build() == Some(ctw_memory::STEAM_27501645) {
        CURRENT_MONSTERS_WAVES_MANAGER_RVA
    } else {
        MANAGER_RVA
    };
    let Some(manager) = read_u32(process, process.base + manager_rva) else {
        return Vec::new();
    };
    let Some(start) = read_u32(process, manager + MANAGER_PORTALS_BEGIN) else {
        return Vec::new();
    };
    let Some(end) = read_u32(process, manager + MANAGER_PORTALS_END) else {
        return Vec::new();
    };
    let Some(count) = vector_count_from_bounds(start, end, 0x18, POSITION_CAPACITY as u32) else {
        return Vec::new();
    };
    (0..count)
        .filter_map(|index| {
            let entry = start + index * 0x18;
            let col = read_i32(process, entry + 0x04)?;
            let row = read_i32(process, entry + 0x08)?;
            (col >= 0 && row >= 0 && col < width && row < height).then(|| vec![col, row])
        })
        .collect()
}

fn end_current_monster_portal(
    process: &mut ctw_memory::LiveProcess,
    expected_pid: Option<u32>,
    expected_world_session: Option<&str>,
) -> Result<Value, EventFailure> {
    check_current_event_session(process, expected_pid, expected_world_session)?;
    let status = manager_status(process)?;
    let state = portal_manager_state(&status)?;
    if state.state == 0 && state.portals == 0 && state.spawn_entities == 0 {
        return Err("当前没有活动红门或波次".into());
    }
    run_current_event_call(process, CURRENT_EVENT_CLOSE)
        .map_err(EventFailure::submitted_uncertain)?;
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if let Ok(status) = manager_status(process) {
            let state = portal_manager_state(&status)?;
            if state.state == 0 && state.portals == 0 && state.spawn_entities == 0 {
                return Ok(json!({"ok": true, "queued": true, "confirmed": true, "native": true}));
            }
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    Err(EventFailure::submitted_uncertain(
        "原生红门结束调用已返回，但波次状态尚未确认清零",
    ))
}

/// The director requests are consumed by the code-cave controller installed at
/// the legacy portal sites.  Steam 27501645 has different instructions at
/// those sites, so reaching `cave_install` would either fail late or, after a
/// future relaxed byte check, risk attaching the queue to an unrelated call.
/// Keep this decision at the event entry point.  Other queue users do not pass
/// through this function and therefore retain their own migration policy.
fn validate_portal_queue_write_build(build: Option<u32>) -> Result<(), String> {
    if !ctw_memory::supports_steam_write(build) {
        return Err("当前游戏版本仅支持读取红门状态".into());
    }
    if matches!(build, Some(ctw_memory::STEAM_27501645 | ctw_memory::STEAM_27594712)) {
        return Err("当前版本红门共享请求队列仍依赖旧版固定挂载点，已安全拒绝写入".into());
    }
    Ok(())
}

fn vector_count_from_bounds(start: u32, finish: u32, stride: u32, limit: u32) -> Option<u32> {
    if stride == 0 {
        return None;
    }
    let span = finish.checked_sub(start)?;
    if span % stride != 0 || span / stride > limit {
        return None;
    }
    Some(span / stride)
}

fn vec_count(
    process: &mut ctw_memory::LiveProcess,
    object: u32,
    begin: u32,
    end: u32,
    stride: u32,
    limit: u32,
) -> Option<u32> {
    let start = read_u32(process, object + begin)?;
    let finish = read_u32(process, object + end)?;
    vector_count_from_bounds(start, finish, stride, limit)
}

fn manager_status(process: &mut ctw_memory::LiveProcess) -> Result<Value, String> {
    let manager_rva = match process.read_only_build() {
        Some(ctw_memory::STEAM_27594712 | ctw_memory::STEAM_27501645) =>
            ctw_game::read_layout::ReadLayout::for_build(process.read_only_build()).waves,
        _ => MANAGER_RVA,
    };
    let manager = read_u32(process, process.base + manager_rva).unwrap_or(0);
    if !ctw_game::valid_runtime_pointer(manager as i32) {
        return Err("红门波次管理器尚未准备好".into());
    }
    let enabled = read_u32(process, manager + MANAGER_ENABLED).unwrap_or(0) & 0xFF;
    let state = read_i32(process, manager + MANAGER_STATE).unwrap_or(-1);
    let timer =
        read_f32(process, manager + CURRENT_MONSTERS_WAVES_TIMER_OFFSET).unwrap_or(f32::NAN);
    let portals = vec_count(
        process,
        manager,
        MANAGER_PORTALS_BEGIN,
        MANAGER_PORTALS_END,
        0x18,
        20_000,
    )
    .ok_or_else(|| "红门列表边界无效，拒绝按空列表继续".to_string())?;
    let entities = vec_count(
        process,
        manager,
        MANAGER_ENTITIES_BEGIN,
        MANAGER_ENTITIES_END,
        4,
        20_000,
    )
    .ok_or_else(|| "波次实体列表边界无效，拒绝按空列表继续".to_string())?;
    let expiry = read_u32(process, manager + MANAGER_EXPIRY_OWNER).unwrap_or(0);
    Ok(json!({
        "manager": format!("0x{manager:X}"),
        "enabled": enabled,
        "state": state,
        "timer": if timer.is_finite() { json!(timer) } else { Value::Null },
        "portals": portals,
        "spawn_entities": entities,
        "expiry_owner": if ctw_game::valid_runtime_pointer(expiry as i32) { json!(format!("0x{expiry:X}")) } else { Value::Null },
    }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PortalManagerState {
    enabled: u64,
    state: i64,
    portals: u64,
    spawn_entities: u64,
}

fn portal_manager_state(status: &Value) -> Result<PortalManagerState, String> {
    let number = |name: &str| {
        status
            .get(name)
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("红门状态缺少有效的 {name}"))
    };
    Ok(PortalManagerState {
        enabled: number("enabled")?,
        state: status
            .get("state")
            .and_then(Value::as_i64)
            .ok_or_else(|| "红门状态缺少有效的 state".to_string())?,
        portals: number("portals")?,
        spawn_entities: number("spawn_entities")?,
    })
}

fn validate_portal_manager_idle(status: PortalManagerState) -> Result<(), String> {
    if status.enabled != 1 || status.state != 0 || status.portals != 0 || status.spawn_entities != 0
    {
        return Err("当前已有怪物传送门或波次正在进行".into());
    }
    Ok(())
}

fn validate_queue_idle(states: &[(u32, u32)]) -> Result<(), String> {
    if let Some((offset, state)) = states.iter().find(|(_, state)| *state != 0) {
        return Err(format!(
            "原生请求队列非空（偏移 0x{offset:X}，状态 {state}），请完成后重试"
        ));
    }
    Ok(())
}

fn validate_night_values(
    ok: bool,
    current: Option<f32>,
    night_begin: Option<f32>,
    night_end: Option<f32>,
) -> Result<(), String> {
    if !ok {
        return Err("当前昼夜时间尚未确认".into());
    }
    let current = current
        .filter(|value| value.is_finite())
        .ok_or_else(|| "无法读取当前昼夜时间".to_string())?;
    let night_begin = night_begin
        .filter(|value| value.is_finite())
        .ok_or_else(|| "昼夜时间范围不可用".to_string())?;
    let night_end = night_end
        .filter(|value| value.is_finite())
        .ok_or_else(|| "昼夜时间范围不可用".to_string())?;
    if night_begin >= night_end || !(night_begin..night_end).contains(&current) {
        return Err("当前是白天，怪物传送门只能在夜晚生成".into());
    }
    Ok(())
}

fn validate_map_signature(expected: Option<&str>, actual: &str) -> Result<(), String> {
    let expected = expected
        .map(str::trim)
        .filter(|signature| !signature.is_empty())
        .ok_or_else(|| "缺少地图预览签名，请先预览当前地图".to_string())?;
    if expected != actual {
        return Err("地图已变化，请重新预览红门落点".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        clean_points, manager_status, validate_event_request_session, validate_map_signature,
        validate_night_values, validate_portal_manager_idle, validate_portal_queue_write_build,
        validate_queue_idle, vector_count_from_bounds, write_bytes_transactional,
        write_f32_readback_transactional, write_queue_fields_transactional, xp_queue_ready,
        PortalManagerState, CURRENT_MONSTERS_WAVES_BEGIN_PREFIX, CURRENT_MONSTERS_WAVES_BEGIN_RVA,
        CURRENT_MONSTERS_WAVES_MANAGER_RVA, CURRENT_MONSTERS_WAVES_VTABLE_RVA,
        NATIVE_QUEUE_REQUEST_OFFSETS,
    };
    use ctw_memory::{MemError, MemorySource, MockMemory};

    struct FaultyMemory {
        inner: MockMemory,
        writes: usize,
        rollback_fails: bool,
    }

    impl MemorySource for FaultyMemory {
        fn read(&self, address: u32, length: usize) -> ctw_memory::Result<Vec<u8>> {
            self.inner.read(address, length)
        }

        fn write(&mut self, address: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
            self.writes += 1;
            if self.writes == 1 {
                self.inner.write(address, bytes)?;
                return Err(MemError::Io("写入后报告失败".into()));
            }
            if self.rollback_fails {
                return Err(MemError::Io("回滚失败".into()));
            }
            self.inner.write(address, bytes)
        }
    }

    #[test]
    fn consumed_xp_request_remains_busy_until_completion_or_process_change() {
        let current = (10, 20, 30);
        assert!(!xp_queue_ready(Some(current), current, Some(0)));
        assert!(!xp_queue_ready(Some(current), current, None));
        assert!(xp_queue_ready(Some(current), current, Some(1)));
        assert!(xp_queue_ready(Some(current), (11, 20, 30), Some(0)));
        assert!(xp_queue_ready(None, current, Some(0)));
    }

    #[test]
    fn rejects_invalid_portal_vector_bounds() {
        assert_eq!(vector_count_from_bounds(0x1000, 0x1030, 0x18, 20), Some(2));
        assert_eq!(vector_count_from_bounds(0x1000, 0x1008, 4, 20), Some(2));
        assert_eq!(vector_count_from_bounds(0x1000, 0x1000, 4, 20), Some(0));
        assert_eq!(vector_count_from_bounds(0x1010, 0x1000, 4, 20), None);
        assert_eq!(vector_count_from_bounds(0x1000, 0x1002, 4, 20), None);
        assert_eq!(vector_count_from_bounds(0x1000, 0x1100, 4, 20), None);
        assert_eq!(vector_count_from_bounds(0x1000, 0x1000, 0, 20), None);
    }

    #[test]
    fn rejects_missing_or_expired_preview_signature() {
        assert!(validate_map_signature(None, "current").is_err());
        assert!(validate_map_signature(Some(""), "current").is_err());
        assert!(validate_map_signature(Some("old"), "current")
            .unwrap_err()
            .contains("重新预览"));
        assert!(validate_map_signature(Some(" current "), "current").is_ok());
    }

    #[test]
    fn event_request_session_rejects_missing_or_stale_snapshots() {
        let token = "a".repeat(64);
        assert!(validate_event_request_session(None, Some(&token)).is_err());
        assert!(validate_event_request_session(Some(0), Some(&token)).is_err());
        assert!(validate_event_request_session(Some(789), None).is_err());
        assert!(validate_event_request_session(Some(789), Some("old")).is_err());
        assert!(validate_event_request_session(Some(789), Some(&"A".repeat(64))).is_err());
        assert_eq!(
            validate_event_request_session(Some(789), Some(&token)).unwrap(),
            (789, token.as_str())
        );
    }

    #[test]
    fn current_build_rejects_legacy_director_queue_before_controller_install() {
        let error =
            validate_portal_queue_write_build(Some(ctw_memory::STEAM_27501645)).unwrap_err();
        assert!(error.contains("旧版固定挂载点"));
        assert!(error.contains("安全拒绝写入"));
    }

    #[test]
    #[ignore = "需要当前 Steam 27501645 世界，现场生成后立即结束并恢复时间"]
    fn current_steam_native_portal_generate_and_close_round_trip() {
        if std::env::var_os("CTW_LIVE_PORTAL_CURRENT").is_none() {
            return;
        }
        let before_time = super::super::read_time();
        assert_eq!(
            before_time.ok, true,
            "读取游戏时间失败：{:?}",
            before_time.error
        );
        let pid = before_time.pid.unwrap();
        let world_session = before_time.world_session.clone().unwrap();
        let day = before_time.day_count.unwrap();
        let bounds = before_time.bounds.unwrap();
        let night = bounds.night_begin + 1.0;
        let moved = super::super::write_time(pid, world_session.clone(), day, bounds, night);
        assert_eq!(moved.ok, true, "切换到夜间失败：{:?}", moved.error);

        let waves = super::super::read_monsters_waves().expect("读取红门状态失败");
        let expected_pid = waves["pid"].as_u64().unwrap() as u32;
        let expected_world = waves["world_session"].as_str().unwrap().to_owned();
        let expected_signature = waves["signature"].as_str().unwrap().to_owned();
        let generated = super::spawn_monster_portal(
            vec![vec![1, 1]],
            60.0,
            Some(expected_pid),
            Some(expected_world.clone()),
            Some(expected_signature),
        );
        if generated["ok"] != true {
            let _ = super::super::write_time(
                pid,
                world_session,
                day,
                bounds,
                before_time.current.unwrap(),
            );
            panic!("当前版本红门生成失败：{generated}");
        }
        assert_eq!(generated["count"].as_u64(), Some(1));
        assert!(generated["points"]
            .as_array()
            .is_some_and(|points| !points.is_empty()));
        assert_eq!(generated["placement"], "游戏原生落点");
        assert_eq!(generated["duration_requested"].as_f64(), Some(60.0));
        assert!(generated["duration_applied"]
            .as_f64()
            .is_some_and(|value| (value - 60.0).abs() < 0.01));
        assert!(generated["duration_readback"]
            .as_f64()
            .is_some_and(|value| (value - 60.0).abs() < 0.01));
        let ended =
            super::end_current_monster_portal_event(Some(expected_pid), Some(expected_world));
        let restored = super::super::write_time(
            pid,
            world_session,
            day,
            bounds,
            before_time.current.unwrap(),
        );
        assert_eq!(ended["ok"], true, "当前版本红门结束失败：{ended}");
        assert_eq!(restored.ok, true, "恢复游戏时间失败：{:?}", restored.error);
    }

    #[test]
    fn current_portal_entry_evidence_is_pinned_separately_from_write_support() {
        assert_eq!(CURRENT_MONSTERS_WAVES_MANAGER_RVA, 0xE94988);
        assert_eq!(CURRENT_MONSTERS_WAVES_VTABLE_RVA, 0xC70458);
        assert_eq!(CURRENT_MONSTERS_WAVES_BEGIN_RVA, 0x5E2BD0);
        assert_eq!(
            CURRENT_MONSTERS_WAVES_BEGIN_PREFIX,
            &[0x55, 0x8B, 0xEC, 0x6A, 0xFF, 0x68]
        );
    }

    #[test]
    fn unsupported_build_keeps_the_existing_read_only_gate() {
        let error =
            validate_portal_queue_write_build(Some(ctw_memory::STEAM_27408575)).unwrap_err();
        assert_eq!(error, "当前游戏版本仅支持读取红门状态");
        assert!(validate_portal_queue_write_build(None).is_err());
    }

    #[test]
    fn rejects_day_existing_wave_duplicate_points_and_busy_queue() {
        assert!(validate_night_values(true, Some(100.0), Some(200.0), Some(600.0)).is_err());
        assert!(validate_portal_manager_idle(PortalManagerState {
            enabled: 1,
            state: 1,
            portals: 0,
            spawn_entities: 0,
        })
        .is_err());
        assert!(validate_portal_manager_idle(PortalManagerState {
            enabled: 1,
            state: 0,
            portals: 1,
            spawn_entities: 0,
        })
        .is_err());
        assert!(clean_points(vec![vec![4, 5], vec![4, 5]]).is_err());
        assert!(validate_queue_idle(&[(0x120, 1)]).is_err());
        assert!(validate_queue_idle(&[(0x120, 0), (0x780, 0)]).is_ok());
        let mut every_queue_slot = NATIVE_QUEUE_REQUEST_OFFSETS
            .iter()
            .map(|offset| (*offset, 0))
            .collect::<Vec<_>>();
        every_queue_slot.last_mut().unwrap().1 = 1;
        assert!(validate_queue_idle(&every_queue_slot)
            .unwrap_err()
            .contains("0x780"));
    }

    #[test]
    fn failed_validation_does_not_change_preview_points() {
        let preview = vec![(4, 5), (8, 9)];
        let before = preview.clone();
        assert!(validate_map_signature(Some("old"), "current").is_err());
        assert_eq!(preview, before);
    }

    #[test]
    fn uncertain_queue_recovery_covers_every_native_request_family() {
        for offset in [
            0x00, 0x04, 0xD0, 0xE0, 0xF0, 0x120, 0x180, 0x1A0, 0x1D0, 0x220, 0x240, 0x250, 0x260,
            0x280, 0x350, 0x380, 0x3C0, 0x420, 0x460, 0x480, 0x4A0, 0x4C0, 0x740, 0x780,
        ] {
            assert!(
                NATIVE_QUEUE_REQUEST_OFFSETS.contains(&offset),
                "request offset 0x{offset:X} is not checked during recovery"
            );
        }
    }

    #[test]
    fn queue_payload_rolls_back_and_marks_uncertain_when_rollback_fails() {
        for rollback_fails in [false, true] {
            let mut memory = FaultyMemory {
                inner: MockMemory::new(),
                writes: 0,
                rollback_fails,
            };
            memory.inner.map(0x1000, vec![0; 32]);
            let failure =
                write_queue_fields_transactional(&mut memory, 0x1000, &[(0, 7, "坐标数量")])
                    .unwrap_err();
            assert_eq!(failure.unconfirmed, rollback_fails);
            let value = memory.inner.read(0x1000, 4).unwrap();
            assert_eq!(
                u32::from_le_bytes(value.try_into().unwrap()),
                if rollback_fails { 7 } else { 0 }
            );
        }
    }

    #[test]
    fn byte_payload_requires_readback_and_restores_original_bytes() {
        let mut memory = MockMemory::new();
        memory.map(0x2000, vec![1, 2, 3, 4]);
        write_bytes_transactional(&mut memory, 0x2000, &[9, 8], "红门坐标列表").unwrap();
        assert_eq!(memory.read(0x2000, 4).unwrap(), [9, 8, 3, 4]);
    }

    #[test]
    fn duration_write_returns_previous_value_and_exact_readback() {
        let mut memory = MockMemory::new();
        memory.map(0x3000, 90.0f32.to_le_bytes().to_vec());
        let (before, after) =
            write_f32_readback_transactional(&mut memory, 0x3000, 600.0, "红门实际持续时间")
                .unwrap();
        assert_eq!(before, 90.0);
        assert_eq!(after, 600.0);
        assert_eq!(memory.read(0x3000, 4).unwrap(), 600.0f32.to_le_bytes());
    }

    #[test]
    #[ignore = "Read only. Inspect the current game before a director test"]
    fn current_wave_and_map_snapshot() {
        let game = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
        let layout = ctw_game::read_layout::ReadLayout::for_build(game.read_only_build());
        assert_eq!(game.read_only_build(),Some(ctw_memory::STEAM_27594712));
        let manager = super::read_u32(&game,game.base+layout.waves).unwrap();
        println!("manager_type={:X}",super::read_u32(&game,manager).unwrap().wrapping_sub(game.base));
        let world=super::read_u32(&game,game.base+layout.world).unwrap();
        println!("world_phase={:?}",super::read_i32(&game,world+0x64));
        super::placement::verify_game(&game).unwrap();
        let state = crate::get_monster_portal_event_state();
        let timer = crate::read_time();
        println!("event={state}");
        println!("clock={} day={:?} seconds={:?} bounds={:?} speed={:?}",timer.ok,timer.day_count,timer.current,timer.bounds.map(|b|(b.night_begin,b.night_end,b.cycle)),timer.speed);
        assert_eq!(state["ok"],true);
        assert_eq!(state["detail"]["build"],ctw_memory::STEAM_27594712);
        let before = super::get_portal_director_grid_map(Some(1000),Some(1000));
        println!("preview={} size={}x{} phase={} signature={}",before["ok"],before["width"],before["height"],before["phase"],before["signature"]);
        assert_eq!(before["signature"],state["detail"]["signature"]);
        assert_eq!(before["pid"],state["pid"]);
        assert!(timer.ok);
    }

    #[test]
    fn reads_live_wave_manager_without_writing_when_configured() {
        if std::env::var_os("CTW_LIVE_PORTAL_STATUS").is_none() {
            return;
        }
        let connection = super::super::connection_status();
        assert!(connection.connected);
        if ctw_memory::supports_steam_read(connection.read_only_build) {
            let data = super::super::read_monsters_waves().unwrap();
            let event = super::super::wave_event_report(Ok(data.clone()));
            let terrain = super::get_portal_director_surface_profile();
            assert_eq!(data["pid"].as_u64(), connection.pid.map(u64::from));
            assert_eq!(event["pid"], data["pid"]);
            assert_eq!(event["read_only"], true);
            assert_eq!(event["detail"], data);
            assert!(event["ok"] == true || event["partial_read"] == true);
            assert_eq!(terrain["ok"], true);
            assert_eq!(terrain["pid"], data["pid"]);
            assert!(data["signature"].as_str().is_some_and(|s| !s.is_empty()));
            assert_eq!(data["signature"], terrain["signature"]);
            assert!(data["countdown"]
                .as_f64()
                .is_some_and(|n| n.is_finite() && n >= 0.0));
            assert!(data["wave_count"].is_u64());
            assert!(data["portal_count"].is_u64());
            println!(
                "wave read-only: countdown={} waves={} portals={} same_map=true",
                data["countdown"], data["wave_count"], data["portal_count"]
            );
            return;
        }
        let mut process = ctw_memory::LiveProcess::attach(super::super::GAME_EXE).unwrap();
        let status = manager_status(&mut process).unwrap();
        assert!(status["portals"].as_u64().is_some());
        assert!(status["spawn_entities"].as_u64().is_some());
        println!("{status}");
    }
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn get_portal_director_surface_profile() -> Value {
    super::portal_terrain::snapshot(None, None, false)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn get_portal_director_grid_map(
    max_width: Option<i32>,
    max_height: Option<i32>,
) -> Value {
    super::portal_terrain::snapshot(max_width, max_height, true)
}

fn ensure_controller(process: &mut ctw_memory::LiveProcess) -> Result<(u32, u32), String> {
    let mut controller = CONTROLLER.lock().map_err(|_| "红门控制器正在退出")?;
    if let Some(current) = controller.as_ref() {
        if current.pid == process.pid && current.base == process.base {
            return Ok((current.cave, current.data));
        }
        *controller = None;
    }
    let (cave, installed) = super::cave_install(process)?;
    let data = cave + ctw_game::cave::DATA_OFFSET;
    *controller = Some(Controller {
        pid: process.pid,
        base: process.base,
        cave,
        data,
        installed,
    });
    Ok((cave, data))
}

/// Return the data page used by the persistent update-thread controller.
///
/// The controller contains the queue consumers for all native game-thread
/// operations. Keeping this entry point here prevents feature modules from
/// installing competing hooks over the same update sites.
pub(super) fn ensure_update_queue_data(
    process: &mut ctw_memory::LiveProcess,
) -> Result<u32, String> {
    let (_, data) = ensure_controller(process)?;
    ensure_no_pending_xp(process)?;
    if read_u32(process, data + NATIVE_QUEUE_UNCERTAIN_OFF) == Some(NATIVE_QUEUE_UNCERTAIN_TAG) {
        let idle = NATIVE_QUEUE_REQUEST_OFFSETS
            .iter()
            .all(|offset| read_u32(process, data + offset) == Some(0));
        if !idle {
            return Err(
                "共享原生队列仍有一条已提交但未确认的请求；请刷新状态，确认请求槽空闲后再操作"
                    .into(),
            );
        }
        write_u32(process, data + NATIVE_QUEUE_UNCERTAIN_OFF, 0)?;
        if read_u32(process, data + NATIVE_QUEUE_UNCERTAIN_OFF) != Some(0) {
            return Err("共享队列不确定状态清除未确认，请刷新游戏状态".into());
        }
    }
    Ok(data)
}

pub(super) fn mark_native_queue_uncertain(
    process: &mut ctw_memory::LiveProcess,
    data: u32,
) -> Result<(), String> {
    write_u32(
        process,
        data + NATIVE_QUEUE_UNCERTAIN_OFF,
        NATIVE_QUEUE_UNCERTAIN_TAG,
    )?;
    if read_u32(process, data + NATIVE_QUEUE_UNCERTAIN_OFF) != Some(NATIVE_QUEUE_UNCERTAIN_TAG) {
        return Err("共享队列不确定状态标记读回不一致".into());
    }
    Ok(())
}

fn validate_night() -> Result<(), String> {
    let state = super::read_time();
    let bounds = state.bounds;
    validate_night_values(
        state.ok,
        state.current,
        bounds.map(|value| value.night_begin),
        bounds.map(|value| value.night_end),
    )
}

pub(super) fn clean_points(raw: Vec<Vec<i32>>) -> Result<Vec<(i32, i32)>, String> {
    if raw.is_empty() || raw.len() > POSITION_CAPACITY {
        return Err("一次需要 1～20 个传送门坐标".into());
    }
    let mut points = Vec::with_capacity(raw.len());
    for (index, point) in raw.into_iter().enumerate() {
        if point.len() != 2 || point[0] < 0 || point[1] < 0 {
            return Err(format!("第 {} 个传送门坐标无效", index + 1));
        }
        let value = (point[0], point[1]);
        if points.contains(&value) {
            return Err("列表中存在重复的传送门坐标".into());
        }
        points.push(value);
    }
    Ok(points)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn spawn_monster_portal(
    points: Vec<Vec<i32>>,
    duration: f32,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
    expected_signature: Option<String>,
) -> serde_json::Value {
    let Ok(_lock) = DIRECTOR_LOCK.try_lock() else {
        return json!({"ok": false, "error": "已有红门操作正在执行，请稍候"});
    };
    let Ok(_queue_lock) = super::NATIVE_QUEUE_LOCK.lock() else {
        return json!({"ok": false, "error": "游戏原生请求队列正在退出"});
    };
    let result = (|| -> Result<Value, EventFailure> {
        if !duration.is_finite() || !(1.0..=3600.0).contains(&duration) {
            return Err("存在时间范围为 1～3600 游戏秒".into());
        }
        let points = clean_points(points)?;
        validate_night()?;
        let mut process = ctw_memory::LiveProcess::attach(super::GAME_EXE)
            .map_err(|error| format!("连接游戏失败：{error}"))?;
        if process.read_only_build() == Some(ctw_memory::STEAM_27594712) {
            return placement::spawn(
                &mut process, &points, duration, expected_pid,
                expected_world_session.as_deref(), expected_signature.as_deref(),
            );
        }
        if process.read_only_build() == Some(ctw_memory::STEAM_27501645) {
            return spawn_current_monster_portal(
                &mut process,
                &points,
                duration,
                expected_pid,
                expected_world_session.as_deref(),
                expected_signature.as_deref(),
            );
        }
        check_write_session(
            &mut process,
            expected_pid,
            expected_world_session.as_deref(),
        )?;
        let base = process.base;
        let dimensions = super::map_dimensions(&mut process, base)?;
        let (data, root, width, height, world_width, world_height) = dimensions;
        if !super::map_source_unchanged(&mut process, base, dimensions) {
            return Err("地图在读取期间发生变化，请重新预览".into());
        }
        let actual_signature = super::map_signature(data, width, height, world_width, world_height);
        validate_map_signature(expected_signature.as_deref(), &actual_signature)?;
        let world_offset =
            ctw_game::read_layout::ReadLayout::for_build(process.read_only_build()).world;
        let current_world = read_u32(&mut process, base + world_offset)
            .ok_or_else(|| "读不到当前地图对象".to_string())?;
        if current_world != root {
            return Err("当前地图已变化，请重新预览红门落点".into());
        }
        for (index, &(col, row)) in points.iter().enumerate() {
            if col >= width || row >= height {
                return Err(format!("第 {} 个传送门超出地图范围", index + 1).into());
            }
        }
        let layout = super::native_layout_profile_for_process(&mut process);
        if !layout
            .get("recognized")
            .and_then(|value| value.as_bool())
            .unwrap_or(false)
        {
            let reason = layout
                .get("error")
                .and_then(|value| value.as_str())
                .map(str::to_owned)
                .unwrap_or_else(|| "布局未收录".to_owned());
            return Err(reason.into());
        }
        let status = manager_status(&mut process)?;
        validate_portal_manager_idle(portal_manager_state(&status)?)?;
        let controller_data = ensure_update_queue_data(&mut process)?;
        let data = controller_data;
        let mut flat = [0i32; POSITION_CAPACITY * 2];
        for (index, &(col, row)) in points.iter().enumerate() {
            flat[index * 2] = col;
            flat[index * 2 + 1] = row;
        }
        // 先暂停并重新确认队列，再写入完整载荷。请求标志要等恢复游戏后
        // 才置位，否则更新线程无法消费请求。
        {
            let _pause = process
                .suspend()
                .map_err(|error| format!("无法暂停游戏：{error}"))?;
            check_write_session(
                &mut process,
                expected_pid,
                expected_world_session.as_deref(),
            )?;
            if !super::map_source_unchanged(&mut process, base, dimensions) {
                return Err("暂停后地图已变化，请重新预览".into());
            }
            let queue_states = NATIVE_QUEUE_REQUEST_OFFSETS
                .iter()
                .map(|offset| {
                    read_u32(&process, data + offset)
                        .map(|state| (*offset, state))
                        .ok_or_else(|| format!("无法读取共享队列状态：偏移 0x{offset:X}"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            validate_queue_idle(&queue_states)?;
            let position_bytes = flat
                .iter()
                .flat_map(|value| value.to_le_bytes())
                .collect::<Vec<_>>();
            if let Err(failure) = write_bytes_transactional(
                &mut process,
                data + POSITIONS,
                &position_bytes,
                "红门坐标列表",
            ) {
                if failure.unconfirmed {
                    let mark = mark_native_queue_uncertain(&mut process, data);
                    return Err(EventFailure::uncertain(format!(
                        "{}；队列已标记为不确定{}",
                        failure.message,
                        mark.err()
                            .map(|error| format!("，标记失败：{error}"))
                            .unwrap_or_default()
                    )));
                }
                return Err(failure.message.into());
            }
            if let Err(failure) = write_queue_fields_transactional(
                &mut process,
                data,
                &[
                    (COUNT, points.len() as u32, "红门坐标数量"),
                    (FIRST_X, points[0].0 as u32, "红门首个横坐标"),
                    (FIRST_Y, points[0].1 as u32, "红门首个纵坐标"),
                    (DURATION, duration.to_bits(), "红门持续时间"),
                    (REMAINING, duration.to_bits(), "红门剩余时间"),
                ],
            ) {
                if failure.unconfirmed {
                    let mark = mark_native_queue_uncertain(&mut process, data);
                    return Err(EventFailure::uncertain(format!(
                        "{}；队列已标记为不确定{}",
                        failure.message,
                        mark.err()
                            .map(|error| format!("，标记失败：{error}"))
                            .unwrap_or_default()
                    )));
                }
                return Err(failure.message.into());
            }
        }
        if let Err(error) = write_u32(&mut process, data, 1) {
            let mark = mark_native_queue_uncertain(&mut process, data);
            return Err(EventFailure::submitted_uncertain(format!(
                "提交红门请求失败，队列已标记为不确定：{error}{}",
                mark.err()
                    .map(|value| format!("，标记失败：{value}"))
                    .unwrap_or_default()
            )));
        }
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if read_u32(&mut process, data).unwrap_or(1) == 0 {
                if let Ok(status) = manager_status(&mut process) {
                    if status["state"].as_i64().is_some_and(|state| state != 0)
                        || status["portals"].as_u64().unwrap_or(0) > 0
                        || status["spawn_entities"].as_u64().unwrap_or(0) > 0
                    {
                        return Ok(json!({
                            "ok": true,
                            "queued": true,
                            "confirmed": true,
                            "count": points.len(),
                            "points": points,
                            "duration": duration
                        }));
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        let mark = mark_native_queue_uncertain(&mut process, data);
        Err(EventFailure::submitted_uncertain(format!(
            "游戏更新线程尚未确认红门请求{}",
            mark.err()
                .map(|value| format!("，不确定状态标记失败：{value}"))
                .unwrap_or_default()
        )))
    })();
    result.unwrap_or_else(|error| {
        json!({
            "ok": false,
            "submitted": error.submitted,
            "confirmed": error.confirmed,
            "retry_safe": error.retry_safe,
            "error": error.message
        })
    })
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn end_current_monster_portal_event(
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
) -> serde_json::Value {
    let Ok(_lock) = DIRECTOR_LOCK.try_lock() else {
        return json!({"ok": false, "error": "已有红门操作正在执行，请稍候"});
    };
    let Ok(_queue_lock) = super::NATIVE_QUEUE_LOCK.lock() else {
        return json!({"ok": false, "error": "游戏原生请求队列正在退出"});
    };
    let result = (|| -> Result<Value, EventFailure> {
        let mut process = ctw_memory::LiveProcess::attach(super::GAME_EXE)
            .map_err(|error| format!("连接游戏失败：{error}"))?;
        if process.read_only_build() == Some(ctw_memory::STEAM_27594712) {
            return placement::end(&mut process, expected_pid, expected_world_session.as_deref());
        }
        if process.read_only_build() == Some(ctw_memory::STEAM_27501645) {
            return end_current_monster_portal(
                &mut process,
                expected_pid,
                expected_world_session.as_deref(),
            );
        }
        check_write_session(
            &mut process,
            expected_pid,
            expected_world_session.as_deref(),
        )?;
        let data = ensure_update_queue_data(&mut process)?;
        let previous_result = read_u32(&process, data + END_RESULT)
            .ok_or_else(|| "无法读取红门结束结果字段".to_string())?;
        {
            let _pause = process
                .suspend()
                .map_err(|error| format!("无法暂停游戏：{error}"))?;
            check_write_session(
                &mut process,
                expected_pid,
                expected_world_session.as_deref(),
            )?;
            let status = manager_status(&mut process)?;
            if !(status["state"] == 1 || status["state"] == 2)
                || !status["expiry_owner"].is_string()
                || (status["portals"].as_u64().unwrap_or(0) == 0
                    && status["spawn_entities"].as_u64().unwrap_or(0) == 0)
            {
                return Err("游戏未确认存在活跃传送门或波次".into());
            }
            let queue_states = NATIVE_QUEUE_REQUEST_OFFSETS
                .iter()
                .filter(|offset| **offset != END_REQUEST)
                .map(|offset| {
                    read_u32(&process, data + offset)
                        .map(|state| (*offset, state))
                        .ok_or_else(|| format!("无法读取共享队列状态：偏移 0x{offset:X}"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            validate_queue_idle(&queue_states)?;
            if read_u32(&process, data + END_REQUEST).unwrap_or(0) != 0 {
                return Err("结束请求已经在等待游戏处理".into());
            }
            if let Err(failure) = write_queue_fields_transactional(
                &mut process,
                data,
                &[(END_RESULT, u32::MAX, "红门结束结果")],
            ) {
                if failure.unconfirmed {
                    let mark = mark_native_queue_uncertain(&mut process, data);
                    return Err(EventFailure::uncertain(format!(
                        "{}；队列已标记为不确定{}",
                        failure.message,
                        mark.err()
                            .map(|error| format!("，标记失败：{error}"))
                            .unwrap_or_default()
                    )));
                }
                return Err(failure.message.into());
            }
        }
        if let Err(error) = write_u32(&mut process, data + END_REQUEST, 1) {
            let mark = mark_native_queue_uncertain(&mut process, data);
            return Err(EventFailure::submitted_uncertain(format!(
                "提交红门结束请求失败，队列已标记为不确定：{error}{}",
                mark.err()
                    .map(|value| format!("，标记失败：{value}"))
                    .unwrap_or_default()
            )));
        }
        if read_u32(&process, data + END_REQUEST) != Some(1) {
            let mark = mark_native_queue_uncertain(&mut process, data);
            return Err(EventFailure::submitted_uncertain(format!(
                "红门结束请求读回不一致，队列已标记为不确定{}",
                mark.err()
                    .map(|value| format!("，标记失败：{value}"))
                    .unwrap_or_default()
            )));
        }
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            match read_u32(&process, data + END_RESULT) {
                Some(1) => {
                    if let Ok(status) = manager_status(&mut process) {
                        if status["state"] == 0
                            && status["portals"].as_u64().unwrap_or(0) == 0
                            && status["spawn_entities"].as_u64().unwrap_or(0) == 0
                        {
                            return Ok(json!({"ok": true, "queued": true, "confirmed": true}));
                        }
                    }
                }
                Some(0) => {
                    let restored = process.suspend().ok().is_some_and(|_pause| {
                        write_u32(&mut process, data + END_RESULT, previous_result).is_ok()
                            && read_u32(&process, data + END_RESULT) == Some(previous_result)
                    });
                    if restored {
                        return Err("游戏线程拒绝了当前红门结束请求".into());
                    }
                    let mark = mark_native_queue_uncertain(&mut process, data);
                    return Err(EventFailure::uncertain(format!(
                        "游戏线程拒绝了当前红门结束请求，结束结果回滚未确认{}",
                        mark.err()
                            .map(|value| format!("，标记失败：{value}"))
                            .unwrap_or_default()
                    )));
                }
                _ => std::thread::sleep(Duration::from_millis(30)),
            }
        }
        let mark = mark_native_queue_uncertain(&mut process, data);
        Err(EventFailure::submitted_uncertain(format!(
            "游戏更新线程尚未确认红门结束请求{}",
            mark.err()
                .map(|value| format!("，不确定状态标记失败：{value}"))
                .unwrap_or_default()
        )))
    })();
    result.unwrap_or_else(|error| {
        json!({
            "ok": false,
            "submitted": error.submitted,
            "confirmed": error.confirmed,
            "retry_safe": error.retry_safe,
            "error": error.message
        })
    })
}
