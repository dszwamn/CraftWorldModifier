use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

mod placement;
pub(crate) mod animals;
mod dispatch;
pub(crate) use dispatch::run_dismantle_step;
pub(crate) use dispatch::{apply_gate_step,check_item_update,load_room,place_world_item,run_ingredient_step,run_skill_step};
#[cfg(test)]
use dispatch::build_current_new_pet_cave;
mod lifecycle;
mod replenish;
pub(crate) use placement::PetCell;

const ENEMY_BEGIN: u32 = 0x24;
const ENEMY_END: u32 = 0x28;
const PET_COMPONENT_OFFSET: u32 = 0x568;
const PET_TYPE_OFFSET: u32 = 0x5C;
const PET_TRANSFORM_OFFSET: u32 = 0x74;
const TRANSFORM_X_OFFSET: u32 = 0x1C;
const TRANSFORM_Y_OFFSET: u32 = 0x20;
const PET_WORLD_OFFSET: u32 = 0x220;
const PET_CELL_X: u32 = 0x410;
const PET_CELL_Y: u32 = 0x414;
const PET_HEALTH_OFFSET: u32 = 0x190;
const PET_MAX_HEALTH_OFFSET: u32 = 0x1C0;

const PET_HOUSE_STATE_OFFSET: u32 = 0x1CC;
const PET_HOUSE_X_OFFSET: u32 = 0x120;
const PET_HOUSE_Y_OFFSET: u32 = 0x130;

// Steam 27501645: EntityFactory::create is called by the native PetHouse
// update path, but it does not require a PetHouse object as its input. The
// direct request below uses the same factory ABI and only supplies a verified
// species string plus a map point.
const LEGACY_PET_FACTORY_RVA: u32 = 0x5AC950;
const LEGACY_PET_FACTORY_MANAGER_PTR_RVA: u32 = 0xDC3D00;
const LEGACY_PET_FACTORY_ANCHOR_PTR_RVA: u32 = 0xDE3BB0;
const STEAM_275_PET_FACTORY_RVA: u32 = 0x5D97D0;
const PET_FACTORY_PREFIX: &[u8] = &[0x55, 0x8B, 0xEC, 0x6A, 0xFF, 0x68];
// Current Steam 27501645 uses the GameObjectFactory singleton consumed by
// the native factory call sites. The old 0xDC3D00 / 0xDE3BB0 pair belongs to
// the earlier build and must not be reused here.
const STEAM_275_PET_FACTORY_MANAGER_RVA: u32 = 0xE8FD20;
const STEAM_275_PET_FACTORY_VTABLE_RVA: u32 = 0xC70178;
// Used only by the older native removal path.
const STEAM_275_PET_POST_SPAWN_RVA: u32 = 0x424B50;
const PET_POST_SPAWN_PREFIX: &[u8] = &[0x55, 0x8B, 0xEC, 0x51, 0xF3, 0x0F, 0x10, 0x45, 0x08];
const CURRENT_PET_GAME_UPDATE_RVA: u32 = 0x97FDB0;
const CURRENT_PET_GAME_UPDATE_PREFIX: &[u8] = &[
    0x55, 0x8B, 0xEC, 0x51, 0x56, 0x8B, 0x35, 0xC0, 0x21, 0x01, 0x01,
];
const CURRENT_PET_GAME_UPDATE_MASK: &[u8] = &[1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0];
// Python direct spawning delegates creation and placement to AddCreature.
const STEAM_27594712_PET_UPDATE_HOOK_RVA: u32 = 0x45C193;
const STEAM_27594712_PET_UPDATE_HOOK_PREFIX: &[u8] = &[0x89, 0xBD, 0x5C, 0xFF, 0xFF, 0xFF];
const STEAM_27594712_MONSTERS_MANAGER_RVA: u32 = 0xE90D18;
const STEAM_27594712_MONSTERS_ADD_CREATURE_RVA: u32 = 0x5D9BC0;
const STEAM_27594712_MONSTERS_ADD_CREATURE_PREFIX: &[u8] =
    &[0x55, 0x8B, 0xEC, 0x6A, 0xFF, 0x68];
const STEAM_27594712_MONSTERS_BEGIN: u32 = 0x0C;
const STEAM_27594712_MONSTERS_END: u32 = 0x10;
const CURRENT_DIRECT_PET_COORDS: u32 = 0x50;
const CURRENT_DIRECT_PET_STATUS: u32 = 0x08;
const STEAM_275_PET_GLOBAL_SPAWN_TIMER_RVA: u32 = 0xE1F684;
const CURRENT_PET_UPDATE_HOOK_RVA: u32 = 0x21A850;
const CURRENT_PET_UPDATE_HOOK_BYTES: &[u8] = &[0xD9, 0x41, 0x18, 0xC3, 0xCC];
const CURRENT_PET_CAVE_SIZE: usize = 0x1000;
const CURRENT_PET_CAVE_DATA_OFFSET: u32 = 0x800;
const CURRENT_PET_REQUEST: u32 = 0x00;
const CURRENT_PET_RESULT: u32 = 0x04;
const CURRENT_PET_KIND: u32 = 0x10;
const CURRENT_PET_KIND_LENGTH: u32 = 0x20;
const CURRENT_PET_TARGET: u32 = 0x50;
const LEGACY_PET_KILL_RVA: u32 = 0x5FE6A0;
const PET_KILL_PREFIX: &[u8] = &[0x56, 0x57, 0x8B, 0xF9];

const LEGACY_PET_LIMIT_GETTER_RVA: u32 = 0x6020C0;
const PET_LIMIT_GETTER_PREFIX: &[u8] = &[0x55, 0x8B, 0xEC, 0x6A, 0xFF, 0x68];
const PET_LIMIT_MIN: u32 = 1;
const PET_LIMIT_MAX: u32 = 999;

const LEGACY_PET_TIMER_RVA: u32 = 0xD5A1FC;
// Steam 27501645 PDB-confirmed native locations.  These are kept here because
// the pet module has a direct, independently guarded write path.  They must not
// be reused by the older cave-based rules below.
const STEAM_275_PET_KILL_RVA: u32 = 0x62C980;
const STEAM_275_PET_LIMIT_GETTER_RVA: u32 = 0x630390;
// The current build keeps ImpPet on its concrete GameObject vtable while
// basilisk and catowl use the shared pet vtable. Both are present in the
// validated EnemyManager component list.
const STEAM_275_IMP_PET_VTABLE_RVA: u32 = 0xC629A4;
const STEAM_27594712_IMP_PET_VTABLE_RVA: u32 = 0xC639A4;
const STEAM_27594712_IMP_COMPONENT_RVA: u32 = 0xC63BB4;
const PET_HOUSE_PATCH_RVA: u32 = 0x602C8A;
const PET_INFINITE_PATCHES: &[(u32, usize)] = &[
    (0x602C8A, 2),
    (0x602C8F, 4),
    (0x602E07, 6),
    (0x602FEC, 6),
    (0x602FF4, 6),
    (0x602630, 2),
    (0x602640, 2),
];
const CURRENT_PET_INFINITE_SITES: &[(u32, &[u8], &[u8])] = &[
    // Skip `current_count >= max_count` inside PetHouseEntity::Update.
    (0x630900, &[0x7D, 0x60], &[0x90, 0x90]),
    // Skip the 300-second timer reset that follows the cap branch.
    (0x630BF5, &[0x7C, 0x0A], &[0xEB, 0x0A]),
];
const CURRENT_PET_HOUSE_SITE: (u32, &[u8], &[u8]) =
    (0x630D4C, &[0x0F, 0x85, 0x5B, 0x03, 0x00, 0x00], &[0x90; 6]);

const DIRECT_REQUEST: u32 = 0x220;
const DIRECT_NAME: u32 = 0x224;
const DIRECT_LENGTH: u32 = 0x234;
const DIRECT_RESULT: u32 = 0x238;
const REMOVE_REQUEST: u32 = 0x240;
const REMOVE_TARGET: u32 = 0x244;
const REMOVE_RESULT: u32 = 0x248;
const LIMIT_REQUEST: u32 = 0x250;
const LIMIT_TARGET: u32 = 0x254;
const LIMIT_RESULT: u32 = 0x258;
const LIMIT_STATUS: u32 = 0x25C;

const ASSOCIATION_UNVERIFIED: &str = "unverified";
const ASSOCIATION_VERIFIED: &str = "verified";
const ASSOCIATION_AMBIGUOUS: &str = "ambiguous";

pub(super) const PET_TYPES: &[&str] = &["basilisk_pet", "catowl_pet", "crip_catowl_pet", "imp_pet"];

static PET_LOCK: Mutex<()> = Mutex::new(());
static LIMIT_OVERRIDE: Mutex<Option<LimitOverride>> = Mutex::new(None);
static PATCHES: Mutex<PatchState> = Mutex::new(PatchState {
    house_original: None,
    house_session: None,
    infinite_original: None,
    infinite_session: None,
    timer_original: None,
});

fn same_process(left: &PetSession, right: &PetSession) -> bool {
    left.pid == right.pid && left.base == right.base
}

#[derive(Clone)]
struct LimitOverride {
    session: PetSession,
    pid: u32,
    base: u32,
    original: Vec<u8>,
    value: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PetSession {
    pid: u32,
    base: u32,
    world_session: String,
}

struct PatchState {
    house_original: Option<Vec<u8>>,
    house_session: Option<PetSession>,
    infinite_original: Option<Vec<(u32, Vec<u8>)>>,
    infinite_session: Option<PetSession>,
    timer_original: Option<f32>,
}

struct PendingCurrentSpawn {
    session: PetSession,
    cave: u32,
    data: u32,
    site: u32,
    original: Vec<u8>,
    patch: Vec<u8>,
    hook_restored: bool,
    daytime: u32,
    cancelled: bool,
}

static PENDING_CURRENT_SPAWN: Mutex<Option<PendingCurrentSpawn>> = Mutex::new(None);

fn toggle_current_auto_replenish(session: PetSession, target_count: usize, kind: String) -> Value {
    let _ = (session, target_count, kind);
    return json!({"ok": false, "state": "unsupported",
        "error": "自动补足目前未启用，请使用主门直接生成"});
}

pub(super) fn dispose_pet_spawn_controller_on_exit() {
    replenish::shutdown();
    // Never release a request that can still be executing in a game update.
    let Ok(_lock) = PET_LOCK.lock() else {
        return;
    };
    if !PENDING_CURRENT_SPAWN.lock().is_ok_and(|p| p.is_some()) {
        return;
    }
    if let Ok(mut process) = attach() {
        let _ = reconcile_pending_current_spawn(&mut process);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SpawnFailure {
    message: String,
    submitted: bool,
    rolled_back: bool,
    retry_safe: bool,
    rollback_safe: bool,
}

impl SpawnFailure {
    fn rejected(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            submitted: false,
            rolled_back: false,
            retry_safe: true,
            rollback_safe: true,
        }
    }

    fn submitted(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            submitted: true,
            rolled_back: false,
            retry_safe: false,
            rollback_safe: false,
        }
    }

    fn submitted_with_confirmed_queue(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            submitted: true,
            rolled_back: false,
            retry_safe: false,
            rollback_safe: true,
        }
    }

    fn rolled_back(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            submitted: true,
            rolled_back: true,
            retry_safe: true,
            rollback_safe: true,
        }
    }
}

impl From<String> for SpawnFailure {
    fn from(message: String) -> Self {
        Self::rejected(message)
    }
}

impl From<&'static str> for SpawnFailure {
    fn from(message: &'static str) -> Self {
        Self::rejected(message)
    }
}

fn checked_address(address: u32, offset: u32, label: &str) -> Result<u32, String> {
    address
        .checked_add(offset)
        .ok_or_else(|| format!("{label}地址溢出"))
}

fn pet_kill_rva_for_build(build: Option<u32>) -> Result<u32, String> {
    match build {
        Some(ctw_memory::STEAM_27501645) => Ok(STEAM_275_PET_KILL_RVA),
        None => Ok(LEGACY_PET_KILL_RVA),
        Some(build) => Err(format!("当前 Steam 构建 {build} 尚未确认宠物移除入口")),
    }
}

fn pet_limit_getter_rva_for_build(build: Option<u32>) -> Result<u32, String> {
    match build {
        Some(ctw_memory::STEAM_27501645) => Ok(STEAM_275_PET_LIMIT_GETTER_RVA),
        None => Ok(LEGACY_PET_LIMIT_GETTER_RVA),
        Some(build) => Err(format!("当前 Steam 构建 {build} 尚未确认宠物上限入口")),
    }
}

fn pet_timer_rva_for_build(build: Option<u32>) -> Result<u32, String> {
    match build {
        Some(ctw_memory::STEAM_27501645) => {
            Err("当前版本宠物生成计时器地址尚未确认，拒绝写入".into())
        }
        None => Ok(LEGACY_PET_TIMER_RVA),
        Some(build) => Err(format!("当前 Steam 构建 {build} 尚未确认宠物生成计时器")),
    }
}

fn pet_factory_rva_for_build(build: Option<u32>) -> Result<u32, String> {
    match build {
        Some(ctw_memory::STEAM_27501645) => Ok(STEAM_275_PET_FACTORY_RVA),
        None => Ok(LEGACY_PET_FACTORY_RVA),
        Some(build) => Err(format!("当前 Steam 构建 {build} 尚未确认宠物生成工厂")),
    }
}

fn spawn_failure_json(error: SpawnFailure) -> Value {
    json!({
        "ok": false,
        "state": if error.rolled_back { "rolled_back" } else { "failed" },
        "submitted": error.submitted,
        "request_state": if error.submitted { "submitted" } else { "not_submitted" },
        "rolled_back": error.rolled_back,
        "retry_safe": error.retry_safe,
        "error": error.message,
    })
}

fn read_u32<M: ctw_memory::MemorySource>(process: &M, address: u32) -> Option<u32> {
    let bytes = ctw_memory::MemorySource::read(process, address, 4).ok()?;
    (bytes.len() == 4).then(|| u32::from_le_bytes(bytes.try_into().unwrap()))
}

fn read_i32<M: ctw_memory::MemorySource>(process: &M, address: u32) -> Option<i32> {
    read_u32(process, address).map(|value| value as i32)
}

fn read_f32<M: ctw_memory::MemorySource>(process: &M, address: u32) -> Option<f32> {
    read_u32(process, address).map(f32::from_bits)
}

fn write_u32(
    process: &mut ctw_memory::LiveProcess,
    address: u32,
    value: u32,
) -> Result<(), String> {
    process
        .write_bytes(address, &value.to_le_bytes())
        .map_err(|error| error.to_string())
}

fn valid_pointer(value: u32) -> bool {
    ctw_game::valid_runtime_pointer(value as i32)
}

fn valid_world_session(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn catalog_identity_state(pid: u32, base: u32, world_session: Option<&str>) -> &'static str {
    if pid != 0 && base != 0 && world_session.is_some_and(valid_world_session) {
        "verified"
    } else {
        "unverified"
    }
}

fn read_pet_session(process: &mut ctw_memory::LiveProcess) -> Result<PetSession, String> {
    if process.pid == 0 || process.base == 0 {
        return Err("当前游戏进程身份无效，请重新读取宠物状态".into());
    }
    let world_session = super::world_session::source(process)
        .filter(|value| valid_world_session(value))
        .ok_or_else(|| "当前世界标识不可用，请先重新读取宠物状态".to_string())?;
    Ok(PetSession {
        pid: process.pid,
        base: process.base,
        world_session,
    })
}

fn writable_pet_session(process: &mut ctw_memory::LiveProcess) -> Result<PetSession, String> {
    if !ctw_memory::supports_steam_write(process.read_only_build()) {
        return Err("当前游戏版本仅支持读取宠物状态，暂不执行写入".into());
    }
    read_pet_session(process)
}

fn same_pet_session(left: &PetSession, right: &PetSession) -> bool {
    left == right
}

fn validate_restore_session(expected: &PetSession, current: &PetSession) -> Result<(), String> {
    same_pet_session(expected, current)
        .then_some(())
        .ok_or_else(|| "当前游戏或世界已经变化，拒绝恢复宠物状态".to_string())
}

fn prune_stale_current_pet_patches(
    process: &mut ctw_memory::LiveProcess,
    patches: &mut PatchState,
    session: &PetSession,
) -> Result<(), String> {
    let saved_sessions = [
        patches.house_session.as_ref(),
        patches.infinite_session.as_ref(),
    ];
    if !saved_sessions.into_iter().flatten().next().is_some() {
        return Ok(());
    }
    let process_changed = saved_sessions
        .into_iter()
        .flatten()
        .any(|value| !same_process(value, session));
    if process_changed {
        // The old process image is gone. Its local bookkeeping cannot safely
        // be applied to the new process and must not block the new world.
        patches.house_original = None;
        patches.house_session = None;
        patches.infinite_original = None;
        patches.infinite_session = None;
        patches.timer_original = None;
        return Ok(());
    }
    let world_changed = saved_sessions
        .into_iter()
        .flatten()
        .any(|value| value.world_session != session.world_session);
    if !world_changed {
        return Ok(());
    }
    let _pause = process
        .suspend()
        .map_err(|error| format!("无法暂停游戏清理旧宠物规则：{error}"))?;
    if let Some(original) = patches.house_original.as_ref().cloned() {
        let (rva, _, replacement) = CURRENT_PET_HOUSE_SITE;
        let site = process.base + rva;
        if process.read_bytes(site, replacement.len()).ok().as_deref() != Some(replacement) {
            return Err("旧宠物屋规则挂载点已被外部改动，拒绝覆盖".into());
        }
        if !super::write_cave_site(process, site, &original)
            || process.read_bytes(site, original.len()).ok() != Some(original)
        {
            return Err("旧宠物屋规则恢复失败".into());
        }
    }
    if let Some(originals) = patches.infinite_original.as_ref().cloned() {
        restore_current_pet_infinite_with_timer(process, &originals, patches.timer_original)?;
    }
    patches.house_original = None;
    patches.house_session = None;
    patches.infinite_original = None;
    patches.infinite_session = None;
    patches.timer_original = None;
    Ok(())
}

fn restore_limit_override(
    process: &mut ctw_memory::LiveProcess,
    existing: &LimitOverride,
) -> Result<(), String> {
    let getter_rva = pet_limit_getter_rva_for_build(process.read_only_build())?;
    let site = checked_address(process.base, getter_rva, "宠物上限函数")?;
    let patch = limit_patch(existing.value);
    if process.read_bytes(site, patch.len()).ok() != Some(patch) {
        return Err("宠物上限当前字节已变化，拒绝覆盖".into());
    }
    let _pause = process
        .suspend()
        .map_err(|error| format!("无法暂停游戏恢复宠物上限：{error}"))?;
    if !super::write_cave_site(process, site, &existing.original)
        || process.read_bytes(site, existing.original.len()).ok() != Some(existing.original.clone())
    {
        return Err("恢复宠物上限函数失败".into());
    }
    Ok(())
}

fn prune_stale_limit_override(
    process: &mut ctw_memory::LiveProcess,
    state: &mut Option<LimitOverride>,
    session: &PetSession,
) -> Result<bool, String> {
    let Some(existing) = state.as_ref().cloned() else {
        return Ok(false);
    };
    if same_pet_session(&existing.session, session)
        && existing.pid == process.pid
        && existing.base == process.base
    {
        return Ok(false);
    }
    if !same_process(&existing.session, session) {
        // The previous process image no longer exists. Its bookkeeping must
        // be discarded instead of being reported as an active override.
        *state = None;
        return Ok(true);
    }
    restore_limit_override(process, &existing)?;
    *state = None;
    Ok(true)
}

fn normalize_pet_type(value: &str) -> Result<String, String> {
    let kind = value.trim().to_lowercase();
    PET_TYPES
        .contains(&kind.as_str())
        .then_some(kind)
        .ok_or_else(|| "请选择已确认的宠物类型".to_string())
}

fn validate_spawn_count(count: u32) -> Result<(), String> {
    (1..=20)
        .contains(&count)
        .then_some(())
        .ok_or_else(|| "单次生成数量范围为 1～20".to_string())
}

fn validate_pet_limit(value: i32) -> Result<u32, String> {
    (PET_LIMIT_MIN as i32..=PET_LIMIT_MAX as i32)
        .contains(&value)
        .then_some(value as u32)
        .ok_or_else(|| "宠物上限范围为 1～999".to_string())
}

fn validate_pet_address(address: u32) -> Result<u32, String> {
    if !valid_pointer(address) || address % 4 != 0 {
        return Err("宠物地址不在合法的活动实体范围内".into());
    }
    Ok(address)
}

fn read_sso(process: &impl ctw_memory::MemorySource, address: u32) -> Option<String> {
    let raw = process.read(address, 24).ok()?;
    if raw.len() != 24 {
        return None;
    }
    let length = u32::from_le_bytes(raw[16..20].try_into().unwrap()) as usize;
    // A short name can still occupy a heap buffer after reassignment.
    // The 27594712 string layout uses capacity to select inline storage.
    let capacity = u32::from_le_bytes(raw[20..24].try_into().unwrap()) as usize;
    let current = process.read_build() == Some(ctw_memory::STEAM_27594712);
    if length > 0x1000 || (current && capacity < length) {
        return None;
    }
    let inline = if current { capacity <= 15 } else { length <= 15 };
    let bytes = if inline {
        raw[..length].to_vec()
    } else {
        let pointer = u32::from_le_bytes(raw[..4].try_into().unwrap());
        if !valid_pointer(pointer) {
            return None;
        }
        process.read(pointer, length).ok()?
    };
    String::from_utf8(bytes).ok()
}

fn read_secure_pair<M: ctw_memory::MemorySource>(
    process: &M,
    address: u32,
    min: f32,
    max: f32,
) -> Option<f32> {
    let raw = ctw_memory::MemorySource::read(process, address, 16).ok()?;
    if raw.len() != 16 {
        return None;
    }
    let a = u32::from_le_bytes(raw[0..4].try_into().unwrap());
    let b = u32::from_le_bytes(raw[4..8].try_into().unwrap());
    let key_a = u32::from_le_bytes(raw[8..12].try_into().unwrap());
    let key_b = u32::from_le_bytes(raw[12..16].try_into().unwrap());
    let first = f32::from_bits(a ^ key_a);
    let second = f32::from_bits(b ^ key_b);
    if !first.is_finite()
        || !second.is_finite()
        || first < min
        || second < min
        || first > max
        || second > max
        || (first - second).abs() > 0.05
    {
        return None;
    }
    Some((first + second) * 0.5)
}

fn write_secure_pair<M: ctw_memory::MemorySource>(
    process: &mut M,
    address: u32,
    value: f32,
) -> Result<(), String> {
    let key_a_address = checked_address(address, 8, "宠物生命加密键")?;
    let key_b_address = checked_address(address, 12, "宠物生命加密键")?;
    let second_address = checked_address(address, 4, "宠物生命副本")?;
    let key_a = read_u32(process, key_a_address).ok_or("读不到宠物生命加密键")?;
    let key_b = read_u32(process, key_b_address).ok_or("读不到宠物生命加密键")?;
    let bits = value.to_bits();
    ctw_memory::MemorySource::write(process, address, &(bits ^ key_a).to_le_bytes())
        .and_then(|_| {
            ctw_memory::MemorySource::write(process, second_address, &(bits ^ key_b).to_le_bytes())
        })
        .map_err(|error| error.to_string())
}

fn rollback_secure_pair<M: ctw_memory::MemorySource>(
    process: &mut M,
    address: u32,
    original: f32,
) -> bool {
    write_secure_pair(process, address, original).is_ok()
        && read_secure_pair(process, address, 0.0, 10_000.0)
            .is_some_and(|value| (value - original).abs() <= 0.05)
}

fn set_secure_health<M: ctw_memory::MemorySource>(
    process: &mut M,
    address: u32,
    original: f32,
    target: f32,
) -> Result<f32, String> {
    if let Err(error) = write_secure_pair(process, address, target) {
        if rollback_secure_pair(process, address, original) {
            return Err(format!("宠物生命写入失败，已回滚：{error}"));
        }
        return Err(format!("宠物生命写入失败，且回滚失败：{error}"));
    }
    let Some(after) = read_secure_pair(process, address, 0.0, 10_000.0) else {
        if rollback_secure_pair(process, address, original) {
            return Err("宠物生命写入后无法读回，已回滚".into());
        }
        return Err("宠物生命写入后无法读回，且回滚失败".into());
    };
    if (after - target).abs() <= 0.05 {
        return Ok(after);
    }
    if rollback_secure_pair(process, address, original) {
        Err("宠物生命写入后读回不一致，已回滚".into())
    } else {
        Err("宠物生命写入后读回不一致，且回滚失败".into())
    }
}

fn active_pet_addresses(
    process: &mut ctw_memory::LiveProcess,
) -> Result<(HashSet<u32>, u32), String> {
    if process.read_only_build() == Some(ctw_memory::STEAM_27594712) {
        return active_pet_addresses_current_build(process);
    }
    let base = process.base;
    let layout = ctw_game::read_layout::ReadLayout::for_build(process.read_only_build());
    let manager_address = checked_address(base, layout.enemies, "敌人管理器")?;
    let manager = read_u32(process, manager_address).unwrap_or(0);
    if !valid_pointer(manager) {
        return Err("EnemyManager 尚未准备好".into());
    }
    let begin_address = checked_address(manager, ENEMY_BEGIN, "活动列表起点")?;
    let end_address = checked_address(manager, ENEMY_END, "活动列表终点")?;
    let begin = read_u32(process, begin_address).ok_or("活动列表起点不可读")?;
    let end = read_u32(process, end_address).ok_or("活动列表终点不可读")?;
    if begin == 0 && end == 0 {
        return Ok((HashSet::new(), 0));
    }
    if !valid_pointer(begin) || !valid_pointer(end) {
        return Err("活动列表范围无效".into());
    }
    let span = end
        .checked_sub(begin)
        .filter(|value| *value % 4 == 0)
        .ok_or("EnemyManager 向量边界无效")?;
    let count = span / 4;
    if count > 20_000 {
        return Err(format!("EnemyManager 条目数异常：{count}"));
    }
    let raw = process
        .read_bytes(begin, span as usize)
        .map_err(|error| error.to_string())?;
    let component_vtable = checked_address(base, layout.pet_component, "宠物组件虚表")?;
    let main_vtable = checked_address(base, layout.pet, "宠物主对象虚表")?;
    let mut parent_vtables = HashSet::from([main_vtable]);
    if process.read_only_build() == Some(ctw_memory::STEAM_27501645) {
        parent_vtables.insert(checked_address(
            base,
            STEAM_275_IMP_PET_VTABLE_RVA,
            "当前小鬼宠物虚表",
        )?);
    }
    let mut addresses = HashSet::new();
    for chunk in raw.chunks_exact(4) {
        let component = u32::from_le_bytes(chunk.try_into().unwrap());
        if !valid_pointer(component)
            || read_u32(process, component).unwrap_or(0) != component_vtable
        {
            continue;
        }
        let Some(parent) = component.checked_sub(PET_COMPONENT_OFFSET) else {
            continue;
        };
        if valid_pointer(parent) && parent_vtables.contains(&read_u32(process, parent).unwrap_or(0))
        {
            addresses.insert(parent);
        }
    }
    Ok((addresses, count))
}

// The manager owns creatures. EnemyManager lists the embedded components of
// active creatures. Read both snapshots; never call IsAvailable on a live pet.
fn manager_members(
    process: &ctw_memory::LiveProcess,
    rva: u32,
    begin_offset: u32,
    end_offset: u32,
) -> Result<HashSet<u32>, String> {
    let slot = checked_address(process.base, rva, "活动列表管理器")?;
    let manager = read_u32(process, slot)
        .filter(|p| valid_pointer(*p))
        .ok_or("活动列表尚未就绪")?;
    let first = checked_address(manager, begin_offset, "活动列表起点")?;
    let last = checked_address(manager, end_offset, "活动列表终点")?;
    for _ in 0..2 {
        let begin = read_u32(process, first).ok_or("活动列表起点不可读")?;
        let end = read_u32(process, last).ok_or("活动列表终点不可读")?;
        let span = end
            .checked_sub(begin)
            .filter(|n| *n <= 20_000 * 4 && *n % 4 == 0)
            .ok_or("活动列表边界无效")?;
        if !(begin == 0 && end == 0) && !(valid_pointer(begin) && valid_pointer(end)) {
            return Err("活动列表地址无效".into());
        }
        let raw = if span == 0 {
            Vec::new()
        } else {
            process
                .read_bytes(begin, span as usize)
                .map_err(|e| e.to_string())?
        };
        if raw.len() == span as usize
            && read_u32(process, first) == Some(begin)
            && read_u32(process, last) == Some(end)
            && read_u32(process, slot) == Some(manager)
        {
            return Ok(raw
                .chunks_exact(4)
                .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
                .filter(|p| valid_pointer(*p))
                .collect());
        }
    }
    Err("活动列表正在切换，请刷新宠物".into())
}

fn current_pet_identity(
    process: &mut ctw_memory::LiveProcess,
    address: u32,
    world: u32,
) -> Option<String> {
    let layout = ctw_game::read_layout::ReadLayout::for_build(process.read_only_build());
    let main = read_u32(process, address)?.checked_sub(process.base)?;
    if main != layout.pet && main != STEAM_27594712_IMP_PET_VTABLE_RVA {
        return None;
    }
    let component =
        read_u32(process, address.checked_add(PET_COMPONENT_OFFSET)?)?.checked_sub(process.base)?;
    let ordinary = main == layout.pet && component == layout.pet_component;
    let imp =
        main == STEAM_27594712_IMP_PET_VTABLE_RVA && component == STEAM_27594712_IMP_COMPONENT_RVA;
    if !(ordinary || imp)
        || read_u32(process, address.checked_add(PET_WORLD_OFFSET)?) != Some(world)
    {
        return None;
    }
    let kind=registered_name(process,address)?;
    (animals::companion(&kind) && imp==(kind=="imp_pet")).then_some(kind)
}

// Both the world registry and the active list must contain the individual.
// Shared read-only directory. The pet-specific checks below stay unchanged.
fn creature_registry(process: &ctw_memory::LiveProcess) -> Result<HashSet<u32>, String> {
    manager_members(
        process,
        STEAM_27594712_MONSTERS_MANAGER_RVA,
        STEAM_27594712_MONSTERS_BEGIN,
        STEAM_27594712_MONSTERS_END,
    )
}

fn registered_actors(process: &ctw_memory::LiveProcess) -> Result<(HashSet<u32>, u32), String> {
    let layout = ctw_game::read_layout::ReadLayout::for_build(process.read_only_build());
    let creatures = creature_registry(process)?;
    let components = manager_members(process, layout.enemies, ENEMY_BEGIN, ENEMY_END)?;
    let addresses = creatures
        .iter()
        .copied()
        .filter(|address| {
            address
                .checked_add(PET_COMPONENT_OFFSET)
                .is_some_and(|c| components.contains(&c))
        })
        .collect();
    Ok((addresses, creatures.len() as u32))
}

fn active_pet_addresses_current_build(
    process: &mut ctw_memory::LiveProcess,
) -> Result<(HashSet<u32>, u32), String> {
    let base = process.base;
    let dims = super::map_dimensions(process, base)?;
    let (active, count) = registered_actors(process)?;
    let addresses = active.into_iter()
        .filter(|address| {
            current_pet_identity(process, *address, dims.1).is_some()
                && lifecycle::not_leaving(process, *address)
                && verified_pet_health(process, *address).is_some_and(|(current, _)| current > 0.)
        })
        .collect();
    if !super::map_source_unchanged(process, base, dims) {
        return Err("读取宠物时世界已切换，请刷新".into());
    }
    Ok((addresses, count))
}

fn verified_pet_health(process: &ctw_memory::LiveProcess, address: u32) -> Option<(f32, f32)> {
    let hp = read_secure_pair(
        process,
        address.checked_add(PET_HEALTH_OFFSET)?,
        0.,
        10_000.,
    )?;
    let max = read_secure_pair(
        process,
        address.checked_add(PET_MAX_HEALTH_OFFSET)?,
        0.01,
        10_000.,
    )?;
    (hp <= max + 0.05).then_some((hp, max))
}

fn pet_position(
    dims: super::MapDimensions,
    cell: (i32, i32),
    pixel: (f32, f32),
) -> Option<(f32, f32)> {
    let (_, _, w, h, width, height) = dims;
    let (x, y) = pixel;
    if !(0..w).contains(&cell.0)
        || !(0..h).contains(&cell.1)
        || !(0.0..width).contains(&x)
        || !(0.0..height).contains(&y)
    {
        return None;
    }
    let col = x / (width / w as f32);
    let row = y / (height / h as f32);
    // A moving creature can straddle a boundary between the two reads.
    ((col.floor() as i32 - cell.0).abs() <= 1 && (row.floor() as i32 - cell.1).abs() <= 1)
        .then_some((col, row))
}

fn explored_cell(
    process: &ctw_memory::LiveProcess,
    dims: super::MapDimensions,
    x: i32,
    y: i32,
) -> Option<bool> {
    let (data, _, w, h, _, _) = dims;
    if !(0..w).contains(&x) || !(0..h).contains(&y) {
        return None;
    }
    let flags = data.checked_add((y * w + x) as u32 * 32 + 8)?;
    Some(read_u32(process, flags)? & 2 == 0)
}

fn rounded(value: f32) -> f64 {
    (f64::from(value) * 100.).round() / 100.
}

fn registered_name(process: &mut ctw_memory::LiveProcess, address: u32) -> Option<String> {
    let type_address = checked_address(address, PET_TYPE_OFFSET, "宠物类型").ok()?;
    let value = read_sso(process, type_address)?.trim().to_lowercase();
    Some(value)
}

fn pet_type(process: &mut ctw_memory::LiveProcess, address: u32) -> Option<String> {
    let value = registered_name(process, address)?;
    PET_TYPES.contains(&value.as_str()).then_some(value)
}

fn registered_location(process: &ctw_memory::LiveProcess, address: u32, dims: super::MapDimensions)
    -> Option<(i32, i32, f32, f32, f32, f32)> {
        for _ in 0..2 {
            let Some(transform) = read_u32(process, address.checked_add(PET_TRANSFORM_OFFSET)?)
                .filter(|p| valid_pointer(*p))
            else {
                break;
            };
            let col = read_i32(process, address.checked_add(PET_CELL_X)?)?;
            let line = read_i32(process, address.checked_add(PET_CELL_Y)?)?;
            let x = read_f32(process, transform.checked_add(TRANSFORM_X_OFFSET)?)?;
            let y = read_f32(process, transform.checked_add(TRANSFORM_Y_OFFSET)?)?;
            let Some((world_x, world_y)) = pet_position(dims, (col, line), (x, y)) else {
                continue;
            };
            return Some((col, line, x, y, world_x, world_y));
        }
    None
}

fn pet_row(process: &mut ctw_memory::LiveProcess, address: u32) -> Option<Value> {
    let current = process.read_only_build() == Some(ctw_memory::STEAM_27594712);
    let component = address.checked_add(PET_COMPONENT_OFFSET)?;
    let dims = super::map_dimensions(process, process.base).ok();
    let serial = if current { Some(lifecycle::serial_for(process, address, dims?.1)?) } else { None };
    let kind = if current {
        Some(current_pet_identity(process, address, dims?.1)?)
    } else {
        let layout = ctw_game::read_layout::ReadLayout::for_build(process.read_only_build());
        if read_u32(process, component)? != process.base.checked_add(layout.pet_component)? {
            return None;
        }
        pet_type(process, address)
    };
    let mut row = json!({
        "address": format!("0x{address:X}"),
        "pet_type": kind.clone().unwrap_or_else(|| "unknown".to_string()),
        "serial": serial,
        "identity_state": "verified",
        "type_state": if kind.is_some() { "verified" } else { "unverified" },
        "component": format!("0x{component:X}"),
        "hp": Value::Null,
        "hp_max": Value::Null,
        "hp_state": "unverified",
        "x": Value::Null,
        "y": Value::Null,
        "world_x": Value::Null,
        "world_y": Value::Null,
        "coords_state": "unverified",
        "map_col": Value::Null,
        "map_row": Value::Null,
        "map_coords_state": "unverified",
        "spawn_x": Value::Null,
        "spawn_y": Value::Null,
        "spawn_coords_state": "unverified",
    });
    if let Some((hp, maximum)) = verified_pet_health(process, address) {
        if current && hp <= 0.0 {
            return None;
        }
        row["hp"] = json!(rounded(hp));
        row["hp_max"] = json!(rounded(maximum));
        row["hp_state"] = json!("verified");
    } else if current {
        return None;
    }
    row["explored"] = Value::Null;
    if let Some(dims) = dims {
        if let Some((col, line, x, y, world_x, world_y)) = registered_location(process, address, dims) {
            row["x"] = json!(rounded(x));
            row["y"] = json!(rounded(y));
            row["world_x"] = json!(rounded(world_x));
            row["world_y"] = json!(rounded(world_y));
            row["coords_state"] = json!("verified");
            row["map_col"] = json!(col);
            row["map_row"] = json!(line);
            row["map_coords_state"] = json!("verified");
            row["explored"] = json!(explored_cell(process, dims, col, line));
        }
    }
    if current && lifecycle::serial_for(process,address,dims?.1)!=serial { return None; }
    Some(row)
}

fn unidentified_pet(address: u32) -> Value {
    json!({"address":format!("0x{address:X}"), "pet_type":"unknown",
        "identity_state":"unverified", "type_state":"unverified",
        "hp":null, "hp_max":null,
        "world_x":null, "world_y":null,
        "hp_state":"unverified", "coords_state":"unverified",
        "map_col":null, "map_row":null, "map_coords_state":"unverified",
        "spawn_x":null, "spawn_y":null, "spawn_coords_state":"unverified"})
}

pub(super) fn scan_pets(
    process: &mut ctw_memory::LiveProcess,
) -> Result<(Vec<Value>, u32), String> {
    let (addresses, entries) = active_pet_addresses(process)?;
    let mut rows = addresses
        .into_iter()
        .filter_map(|address| {
            pet_row(process, address).or_else(|| {
                (process.read_only_build() != Some(ctw_memory::STEAM_27594712))
                    .then(|| unidentified_pet(address))
            })
        })
        .collect::<Vec<_>>();
    rows.sort_by_key(|row| {
        (
            row.get("pet_type")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            row.get("address")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        )
    });
    Ok((rows, entries))
}

fn scan_houses(process: &mut ctw_memory::LiveProcess) -> Vec<Value> {
    if process.read_only_build() == Some(ctw_memory::STEAM_27594712) {
        // Direct generation in the current build is owned by
        // MonstersManager::AddCreature and does not depend on PetHouseEntity.
        // Until the current PetHouse vtable is independently mapped, keep the
        // house panel empty instead of scanning a guessed address range.
        return Vec::new();
    }
    let Some(vtable) = process.base.checked_add(
        ctw_game::read_layout::ReadLayout::for_build(process.read_only_build()).pet_house,
    ) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    process
        .scan_u32(vtable)
        .into_iter()
        .filter_map(|address| {
            if !valid_pointer(address)
                || !seen.insert(address)
                || read_u32(process, address) != Some(vtable)
            {
                return None;
            }
            let x_address = checked_address(address, PET_HOUSE_X_OFFSET, "宠物屋横坐标").ok()?;
            let y_address = checked_address(address, PET_HOUSE_Y_OFFSET, "宠物屋纵坐标").ok()?;
            let state_address =
                checked_address(address, PET_HOUSE_STATE_OFFSET, "宠物屋状态").ok()?;
            let payload_end = checked_address(address, 0x400, "宠物屋数据").ok()?;
            if !valid_pointer(payload_end) {
                return None;
            }
            let x = read_f32(process, x_address)?;
            let y = read_f32(process, y_address)?;
            if !x.is_finite() || !y.is_finite() || x.abs() >= 100_000.0 || y.abs() >= 100_000.0 {
                return None;
            }
            let raw_state = read_sso(process, state_address);
            let (state, has_generated, state_status) = classify_house_state(raw_state.as_deref());
            let payload = process.read_bytes(address, 0x400).ok()?;
            let kind = PET_TYPES
                .iter()
                .find(|value| {
                    payload
                        .windows(value.len())
                        .any(|window| window == value.as_bytes())
                })
                .copied()
                .unwrap_or("unknown");
            Some(json!({
                "address": format!("0x{address:X}"),
                "identity_state": "verified",
                "state": state,
                "state_status": state_status,
                "pet_type": kind,
                "type_state": if kind == "unknown" { "unverified" } else { "verified" },
                "x": x,
                "y": y,
                "has_generated": has_generated,
                "association_state": ASSOCIATION_UNVERIFIED,
                "association_reason": "未读取到宠物与宠物屋的双向关联标记",
                "pet_address": Value::Null,
            }))
        })
        .collect()
}

fn runtime_pointer_candidates(
    process: &mut ctw_memory::LiveProcess,
    object: u32,
    targets: &HashSet<u32>,
) -> Vec<u32> {
    let Ok(payload) = process.read_bytes(object, 0x400) else {
        return Vec::new();
    };
    let mut found = HashSet::new();
    for chunk in payload.chunks_exact(4) {
        let value = u32::from_le_bytes(chunk.try_into().unwrap());
        if targets.contains(&value) {
            found.insert(value);
        }
    }
    let mut values = found.into_iter().collect::<Vec<_>>();
    values.sort_unstable();
    values
}

fn discover_runtime_pet_house_links(
    process: &mut ctw_memory::LiveProcess,
    pets: &mut [Value],
    houses: &mut [Value],
) {
    let pet_addresses = pets
        .iter()
        .filter_map(row_runtime_address)
        .collect::<HashSet<_>>();
    let house_addresses = houses
        .iter()
        .filter_map(row_runtime_address)
        .collect::<HashSet<_>>();
    if pet_addresses.is_empty() || house_addresses.is_empty() {
        return;
    }
    for row in pets.iter_mut() {
        let Some(address) = row_runtime_address(row) else {
            continue;
        };
        let candidates = runtime_pointer_candidates(process, address, &house_addresses)
            .into_iter()
            .map(|value| json!(format!("0x{value:X}")))
            .collect::<Vec<_>>();
        row["runtime_house_candidates"] = Value::Array(candidates);
    }
    for row in houses.iter_mut() {
        let Some(address) = row_runtime_address(row) else {
            continue;
        };
        let candidates = runtime_pointer_candidates(process, address, &pet_addresses)
            .into_iter()
            .map(|value| json!(format!("0x{value:X}")))
            .collect::<Vec<_>>();
        row["runtime_pet_candidates"] = Value::Array(candidates);
    }
}

fn house_address(row: &Value) -> Option<u32> {
    let text = row.get("address")?.as_str()?.trim();
    let address =
        u32::from_str_radix(text.trim_start_matches("0x").trim_start_matches("0X"), 16).ok()?;
    validate_pet_address(address).ok()
}

fn first_valid_house_address(houses: &[Value]) -> Option<u32> {
    houses.iter().find_map(house_address)
}

fn classify_house_state(value: Option<&str>) -> (String, Option<bool>, &'static str) {
    let state = value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_lowercase)
        .unwrap_or_else(|| "unknown".to_string());
    match state.as_str() {
        "empty" => (state, Some(false), "verified"),
        "idle" => (state, Some(true), "verified"),
        _ => (state, None, "unverified"),
    }
}

fn row_runtime_address(row: &Value) -> Option<u32> {
    match row.get("address")? {
        Value::String(text) => {
            let text = text.trim();
            u32::from_str_radix(text.trim_start_matches("0x").trim_start_matches("0X"), 16).ok()
        }
        Value::Number(value) => value.as_u64().and_then(|value| u32::try_from(value).ok()),
        _ => None,
    }
    .filter(|value| valid_pointer(*value) && value % 4 == 0)
}

fn explicit_link(row: &Value, keys: &[&str]) -> Result<Option<u32>, ()> {
    let mut found = false;
    let mut link = None;
    for key in keys {
        let Some(value) = row.get(*key) else {
            continue;
        };
        found = true;
        if value.is_null() {
            continue;
        }
        let parse = |value: &Value| match value {
            Value::String(text) => {
                let text = text.trim();
                u32::from_str_radix(text.trim_start_matches("0x").trim_start_matches("0X"), 16).ok()
            }
            Value::Number(value) => value.as_u64().and_then(|value| u32::try_from(value).ok()),
            _ => None,
        };
        let values = match value {
            Value::Array(values) => values.iter().map(parse).collect::<Vec<_>>(),
            _ => vec![parse(value)],
        };
        if values.iter().any(Option::is_none) {
            return Err(());
        }
        for parsed in values.into_iter().flatten() {
            if !valid_pointer(parsed) || parsed % 4 != 0 {
                return Err(());
            }
            if link
                .replace(parsed)
                .is_some_and(|previous| previous != parsed)
            {
                return Err(());
            }
        }
    }
    if found {
        Ok(link)
    } else {
        Ok(None)
    }
}

fn known_pet_type(row: &Value) -> Option<&str> {
    let value = row.get("pet_type")?.as_str()?.trim();
    PET_TYPES.contains(&value).then_some(value)
}

fn annotate_pet_house_associations(pets: &mut [Value], houses: &mut [Value]) -> Value {
    let pet_addresses = pets.iter().map(row_runtime_address).collect::<Vec<_>>();
    let house_addresses = houses.iter().map(row_runtime_address).collect::<Vec<_>>();
    let pet_links = pets
        .iter()
        .map(|row| {
            explicit_link(
                row,
                &[
                    "house_address",
                    "pet_house_address",
                    "runtime_house_candidates",
                ],
            )
        })
        .collect::<Vec<_>>();
    let house_links = houses
        .iter()
        .map(|row| {
            explicit_link(
                row,
                &[
                    "pet_address",
                    "pet_runtime_address",
                    "runtime_pet_candidates",
                ],
            )
        })
        .collect::<Vec<_>>();

    for row in pets.iter_mut() {
        row["association_state"] = json!(ASSOCIATION_UNVERIFIED);
        row["association_reason"] = json!("未读取到宠物与宠物屋的双向关联标记");
        row["house_address"] = Value::Null;
    }
    for row in houses.iter_mut() {
        row["association_state"] = json!(ASSOCIATION_UNVERIFIED);
        row["association_reason"] = json!("未读取到宠物与宠物屋的双向关联标记");
        row["pet_address"] = Value::Null;
    }

    let mut pet_link_count = HashMap::<u32, usize>::new();
    let mut house_link_count = HashMap::<u32, usize>::new();
    for link in pet_links
        .iter()
        .filter_map(|value| value.as_ref().ok().copied().flatten())
    {
        *pet_link_count.entry(link).or_default() += 1;
    }
    for link in house_links
        .iter()
        .filter_map(|value| value.as_ref().ok().copied().flatten())
    {
        *house_link_count.entry(link).or_default() += 1;
    }

    let mut verified = 0usize;
    let mut ambiguous = 0usize;
    for (pet_index, pet_link) in pet_links.iter().enumerate() {
        let Ok(Some(house_address)) = pet_link else {
            if pet_link.is_err() {
                pets[pet_index]["association_state"] = json!(ASSOCIATION_AMBIGUOUS);
                pets[pet_index]["association_reason"] = json!("宠物屋关联标记无效或互相矛盾");
                ambiguous += 1;
            }
            continue;
        };
        let Some(house_index) = house_addresses
            .iter()
            .position(|address| *address == Some(*house_address))
        else {
            pets[pet_index]["association_reason"] = json!("宠物屋关联标记指向当前名单之外");
            continue;
        };
        let Some(pet_address) = pet_addresses[pet_index] else {
            pets[pet_index]["association_reason"] = json!("宠物地址无法确认");
            continue;
        };
        let reciprocal = house_links[house_index] == Ok(Some(pet_address));
        let unique = pet_link_count.get(&house_address) == Some(&1)
            && house_link_count.get(&pet_address) == Some(&1);
        let species_match = match (
            known_pet_type(&pets[pet_index]),
            known_pet_type(&houses[house_index]),
        ) {
            (Some(left), Some(right)) => left == right,
            _ => false,
        };
        if reciprocal && unique && species_match {
            let pet_text = format!("0x{pet_address:X}");
            let house_text = format!("0x{house_address:X}");
            pets[pet_index]["association_state"] = json!(ASSOCIATION_VERIFIED);
            pets[pet_index]["association_reason"] = json!("宠物与宠物屋的双向关联已确认");
            pets[pet_index]["house_address"] = json!(house_text);
            houses[house_index]["association_state"] = json!(ASSOCIATION_VERIFIED);
            houses[house_index]["association_reason"] = json!("宠物与宠物屋的双向关联已确认");
            houses[house_index]["pet_address"] = json!(pet_text);
            verified += 1;
        } else {
            pets[pet_index]["association_state"] = json!(ASSOCIATION_AMBIGUOUS);
            pets[pet_index]["association_reason"] = json!(if !species_match {
                "宠物与宠物屋类型不一致或类型未知"
            } else if !reciprocal {
                "缺少宠物屋到宠物的反向关联标记"
            } else {
                "关联标记重复，无法唯一配对"
            });
            houses[house_index]["association_state"] = json!(ASSOCIATION_AMBIGUOUS);
            houses[house_index]["association_reason"] = json!("关联标记未通过唯一双向校验");
            ambiguous += 1;
        }
    }
    json!({
        "verified": verified,
        "ambiguous": ambiguous,
        "unverified": pets.len().saturating_sub(verified + ambiguous)
            + houses.len().saturating_sub(verified + ambiguous),
        "state": if ambiguous > 0 { ASSOCIATION_AMBIGUOUS } else if verified > 0 { ASSOCIATION_VERIFIED } else { ASSOCIATION_UNVERIFIED },
        "method": "仅接受宠物到宠物屋和宠物屋到宠物的唯一双向运行时标记，不按坐标或种类猜测",
    })
}

fn first_queryable_house_address(houses: &[Value]) -> Option<u32> {
    houses.iter().find_map(|row| {
        (row.get("identity_state").and_then(Value::as_str) == Some("verified"))
            .then(|| {
                row.get("state_status").and_then(Value::as_str) == Some("verified")
                    && row.get("type_state").and_then(Value::as_str) == Some("verified")
            })
            .filter(|verified| *verified)
            .and_then(|_| house_address(row))
    })
}

/// Build a deterministic plan before submitting a current-build batch.
///
/// The current native entry consumes a concrete PetHouseEntity pointer. A
/// batch must therefore reserve one verified empty house per request instead
/// of discovering a house after an earlier request has already changed the
/// world. Unknown states and duplicate addresses are rejected at this stage.
fn plan_current_pet_house_spawns(
    houses: &[Value],
    kind: &str,
    count: u32,
) -> Result<Vec<u32>, String> {
    let kind = normalize_pet_type(kind)?;
    validate_spawn_count(count)?;
    let mut addresses = Vec::new();
    for row in houses {
        if row.get("identity_state").and_then(Value::as_str) != Some("verified")
            || row.get("state_status").and_then(Value::as_str) != Some("verified")
            || row.get("type_state").and_then(Value::as_str) != Some("verified")
            || row.get("state").and_then(Value::as_str) != Some("empty")
            || row.get("pet_type").and_then(Value::as_str) != Some(kind.as_str())
        {
            continue;
        }
        let address = house_address(row).ok_or_else(|| "已确认空屋缺少合法地址".to_string())?;
        if addresses.contains(&address) {
            return Err(format!("宠物屋地址重复：0x{address:X}"));
        }
        addresses.push(address);
        if addresses.len() == count as usize {
            return Ok(addresses);
        }
    }
    let available = addresses.len();
    Err(format!(
        "当前版本需要 {count} 座类型为 {kind} 的已确认可用宠物屋，实际只有 {available} 座"
    ))
}

fn current_pet_house_for_spawn(
    houses: &[Value],
    kind: &str,
    preferred: Option<u32>,
) -> Result<u32, SpawnFailure> {
    let kind = normalize_pet_type(kind)?;
    let matches = |row: &Value| {
        row.get("identity_state").and_then(Value::as_str) == Some("verified")
            && row.get("state_status").and_then(Value::as_str) == Some("verified")
            && row.get("type_state").and_then(Value::as_str) == Some("verified")
            && row.get("state").and_then(Value::as_str) == Some("empty")
            && row.get("pet_type").and_then(Value::as_str) == Some(kind.as_str())
    };
    let selected = match preferred {
        Some(address) => houses
            .iter()
            .find(|row| matches(row) && house_address(row) == Some(address)),
        None => houses.iter().find(|row| matches(row)),
    };
    let Some(row) = selected else {
        let has_idle = houses.iter().any(|row| {
            row.get("state").and_then(Value::as_str) == Some("idle")
                && row.get("pet_type").and_then(Value::as_str) == Some(kind.as_str())
        });
        return Err(if has_idle {
            SpawnFailure::rejected(
                "当前版本只允许原生状态为 empty 的宠物屋生成，现有目标宠物屋均为 idle，已拒绝提交",
            )
        } else if preferred.is_some() {
            SpawnFailure::rejected("批量生成计划中的宠物屋已变化，请刷新宠物状态后重试")
        } else {
            SpawnFailure::rejected(format!("没有找到类型为 {kind} 的已确认空宠物屋"))
        });
    };
    house_address(row).ok_or_else(|| SpawnFailure::rejected("空闲宠物屋地址无法确认"))
}

fn pet_rule_conflicts(build: Option<u32>, house_enabled: bool, infinite_enabled: bool) -> bool {
    house_enabled && infinite_enabled && build != Some(ctw_memory::STEAM_27501645)
}

fn parse_address(value: Value) -> Result<u32, String> {
    match value {
        Value::String(text) => validate_pet_address(super::parse_address(text.trim())?),
        Value::Number(number) => validate_pet_address(
            number
                .as_u64()
                .and_then(|value| u32::try_from(value).ok())
                .ok_or_else(|| "地址无效".to_string())?,
        ),
        _ => Err("地址必须是十进制或十六进制字符串".into()),
    }
}

fn queue_data(process: &mut ctw_memory::LiveProcess) -> Result<u32, String> {
    super::portal_director::ensure_update_queue_data(process)
}

type QueueBytesSnapshot = (u32, Vec<u8>, &'static str);

fn restore_queue_bytes<M: ctw_memory::MemorySource>(
    process: &mut M,
    previous: &[QueueBytesSnapshot],
) -> Result<(), String> {
    let mut failures = Vec::new();
    for &(address, ref bytes, label) in previous.iter().rev() {
        if let Err(error) = process.write(address, bytes) {
            failures.push(format!("{label}回滚失败：{error}"));
        } else if process.read(address, bytes.len()).ok().as_deref() != Some(bytes.as_slice()) {
            failures.push(format!("{label}回滚读回不一致"));
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("；"))
    }
}

fn write_queue_bytes_transactional<M: ctw_memory::MemorySource>(
    process: &mut M,
    fields: &[(u32, Vec<u8>, &'static str)],
) -> Result<Vec<QueueBytesSnapshot>, String> {
    if fields.is_empty() {
        return Err("宠物原生请求字段为空".into());
    }
    let mut addresses = HashSet::new();
    let mut previous = Vec::with_capacity(fields.len());
    for &(address, ref bytes, label) in fields {
        if bytes.is_empty() || !addresses.insert(address) {
            return Err(format!("宠物原生请求字段无效：{label}"));
        }
        let old = process
            .read(address, bytes.len())
            .map_err(|error| format!("无法读取宠物原生请求字段：{label}：{error}"))?;
        previous.push((address, old, label));
    }
    for &(address, ref bytes, label) in fields {
        if let Err(error) = process.write(address, bytes) {
            return match restore_queue_bytes(process, &previous) {
                Ok(()) => Err(format!(
                    "写入宠物原生请求字段失败：{label}：{error}，已回滚"
                )),
                Err(rollback) => Err(format!(
                    "写入宠物原生请求字段失败：{label}：{error}，回滚失败：{rollback}"
                )),
            };
        }
        if process.read(address, bytes.len()).ok().as_deref() != Some(bytes.as_slice()) {
            return match restore_queue_bytes(process, &previous) {
                Ok(()) => Err(format!("宠物原生请求字段读回不一致：{label}，已回滚")),
                Err(rollback) => Err(format!(
                    "宠物原生请求字段读回不一致：{label}，回滚失败：{rollback}"
                )),
            };
        }
    }
    Ok(previous)
}

fn restore_queue_bytes_if_idle(
    process: &mut ctw_memory::LiveProcess,
    request: u32,
    previous: &[QueueBytesSnapshot],
) -> Result<(), String> {
    if read_u32(process, request).unwrap_or(1) != 0 {
        return Err("宠物原生请求仍在队列中，保留当前队列状态".into());
    }
    restore_queue_bytes(process, previous)
}

fn queue_is_idle(process: &mut ctw_memory::LiveProcess, data: u32, offsets: &[u32]) -> bool {
    offsets
        .iter()
        .all(|offset| read_u32(process, data + offset).unwrap_or(1) == 0)
}

fn wait_request_clear(
    process: &mut ctw_memory::LiveProcess,
    address: u32,
    timeout: Duration,
) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if read_u32(process, address).unwrap_or(1) == 0 {
            return true;
        }
        thread::sleep(Duration::from_millis(15));
    }
    false
}

fn rollback_spawned_pet(
    process: &mut ctw_memory::LiveProcess,
    data: u32,
    address: u32,
    kind: &str,
    expected_session: &PetSession,
) -> Result<(), String> {
    let current_session = read_pet_session(process)?;
    validate_restore_session(expected_session, &current_session)?;
    let (active, _) = active_pet_addresses(process)?;
    if !active.contains(&address) {
        return Ok(());
    }
    if pet_type(process, address).as_deref() != Some(kind) {
        return Err("待回滚对象的宠物类型已变化".into());
    }
    let kill_rva = pet_kill_rva_for_build(process.read_only_build())?;
    if process
        .read_bytes(
            checked_address(process.base, kill_rva, "宠物移除入口")?,
            PET_KILL_PREFIX.len(),
        )
        .ok()
        != Some(PET_KILL_PREFIX.to_vec())
    {
        return Err("宠物移除入口与当前版本不一致".into());
    }
    let target = checked_address(data, REMOVE_TARGET, "宠物移除目标")?;
    let result = checked_address(data, REMOVE_RESULT, "宠物移除结果")?;
    let request = checked_address(data, REMOVE_REQUEST, "宠物移除请求")?;
    if !queue_is_idle(
        process,
        data,
        &[
            0xD0,
            0xE0,
            0xF0,
            0x120,
            0x180,
            DIRECT_REQUEST,
            REMOVE_REQUEST,
            LIMIT_REQUEST,
        ],
    ) {
        return Err("游戏主线程仍有其它请求，无法回滚宠物生成".into());
    }
    let previous = write_queue_bytes_transactional(
        process,
        &[
            (target, address.to_le_bytes().to_vec(), "宠物移除目标"),
            (result, 0u32.to_le_bytes().to_vec(), "宠物移除结果"),
            (request, 1u32.to_le_bytes().to_vec(), "宠物移除请求"),
        ],
    )?;
    if !wait_request_clear(process, request, Duration::from_secs(2)) {
        let _ = super::portal_director::mark_native_queue_uncertain(process, data);
        return Err("宠物回滚请求没有得到响应".into());
    }
    let result_code = read_u32(process, result);
    restore_queue_bytes_if_idle(process, request, &previous)
        .map_err(|error| format!("宠物回滚请求已处理，但队列字段恢复失败：{error}"))?;
    if result_code != Some(1) {
        return Err("游戏线程拒绝了宠物回滚请求".into());
    }
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        let (after, _) = active_pet_addresses(process)?;
        if !after.contains(&address) {
            validate_restore_session(expected_session, &read_pet_session(process)?)?;
            return Ok(());
        }
        thread::sleep(Duration::from_millis(30));
    }
    Err("宠物回滚请求已处理，但对象仍在活动列表中".into())
}

fn result_pet_address(row: &Value) -> Result<u32, String> {
    let value = row
        .get("address")
        .cloned()
        .ok_or_else(|| "生成结果缺少宠物地址".to_string())?;
    parse_address(value)
}

fn rollback_spawn_batch(
    process: &mut ctw_memory::LiveProcess,
    kind: &str,
    expected_session: &PetSession,
    results: &[Value],
) -> Result<usize, String> {
    if results.is_empty() {
        return Ok(0);
    }
    let _queue_lock = super::NATIVE_QUEUE_LOCK
        .lock()
        .map_err(|_| "游戏原生请求队列正在退出")?;
    let data = queue_data(process)?;
    let mut rolled_back = 0usize;
    let mut first_error = None;
    for row in results.iter().rev() {
        let outcome = result_pet_address(row).and_then(|address| {
            rollback_spawned_pet(process, data, address, kind, expected_session)
        });
        match outcome {
            Ok(()) => rolled_back += 1,
            Err(error) if first_error.is_none() => first_error = Some(error),
            Err(_) => {}
        }
    }
    if let Some(error) = first_error {
        Err(format!(
            "已回滚 {rolled_back} 只宠物，仍有对象无法回滚：{error}"
        ))
    } else {
        Ok(rolled_back)
    }
}

fn attach() -> Result<ctw_memory::LiveProcess, String> {
    ctw_memory::LiveProcess::attach(super::GAME_EXE)
        .map_err(|error| format!("连接游戏失败：{error}"))
}

fn append_u32(code: &mut Vec<u8>, value: u32) {
    code.extend_from_slice(&value.to_le_bytes());
}

fn patch_rel32(
    code: &mut [u8],
    displacement_offset: usize,
    source_after: u32,
    target: u32,
) -> Result<(), String> {
    let displacement = i64::from(target) - i64::from(source_after);
    let displacement =
        i32::try_from(displacement).map_err(|_| "宠物当前版本调用超出相对跳转范围")?;
    code[displacement_offset..displacement_offset + 4].copy_from_slice(&displacement.to_le_bytes());
    Ok(())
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

fn direct_pet_patch(site: u32, cave: u32, original: &[u8]) -> Result<Vec<u8>, String> {
    let displacement = i64::from(cave) - (i64::from(site) + 5);
    let displacement = i32::try_from(displacement).map_err(|_| "宠物更新钩子跳转超出范围")?;
    let mut patch = vec![0xE9];
    patch.extend_from_slice(&displacement.to_le_bytes());
    patch.resize(original.len(), 0x90);
    Ok(patch)
}

pub(super) fn resolve_creature_position(p:&mut ctw_memory::LiveProcess,target:Option<PetCell>,water:bool)
->Result<(i32,i32,&'static str),String>{
    if !water {return resolve_spawn_point(p,target);}
    let cell=target.ok_or("请在水域选点")?;
    if p.read_only_build()!=Some(ctw_memory::STEAM_27594712) {return Err("本版本无法核实水域".into());}
    let base=p.base;
    let dims=super::map_dimensions(p,base)?;
    cell.validate_pool(p,dims)?;
    Ok((cell.col,cell.row,"pool"))
}

fn resolve_spawn_point(
    process: &mut ctw_memory::LiveProcess,
    target: Option<PetCell>,
) -> Result<(i32, i32, &'static str), String> {
    let dims = super::map_dimensions(process, process.base)?;
    if let Some(cell) = target {
        if process.read_only_build() != Some(ctw_memory::STEAM_27594712) {
            return Err("当前版本未匹配地图选点，不会改用主门".into());
        }
        cell.validate(process, dims)?;
        return Ok((cell.col, cell.row, "map_cell"));
    }
    let gate = current_pet_spawn_point(process)?;
    if explored_cell(process, dims, gate.0, gate.1) != Some(true) {
        return Err("主门所在格尚未确认已探索，未提交生成".into());
    }
    Ok(gate)
}

fn current_pet_spawn_point(
    process: &mut ctw_memory::LiveProcess,
) -> Result<(i32, i32, &'static str), String> {
    // The native PetHouse path reads the world-owned dwarf-gate anchor at
    // World+0x38/+0x3C.  Taking the first creature from a manager vector is
    // not a location source and was the reason generated rows appeared far
    // away from the actual map.
    let (_, world, width, height, _, _) = super::map_dimensions(process, process.base)?;
    let x = read_i32(process, world + 0x38).ok_or("当前世界主传送门横坐标不可读")?;
    let y = read_i32(process, world + 0x3C).ok_or("当前世界主传送门纵坐标不可读")?;
    if !(0..width).contains(&x) || !(0..height).contains(&y) {
        return Err(format!(
            "当前世界主传送门坐标无效：{x},{y}，地图范围为 {width}x{height}"
        ));
    }
    Ok((x, y, "world_main_gate"))
}

fn direct_pet_payload(kind: &str, x: i32, y: i32) -> Result<[u8; 0x100], String> {
    let kind = normalize_pet_type(kind)?;
    pack_named_creature(&kind, x, y)
}

// Only the validated pet name or a typed ground animal can reach this serializer.
fn pack_named_creature(kind: &str, x: i32, y: i32) -> Result<[u8; 0x100], String> {
    if kind.len() > 15 || x < 0 || y < 0 {
        return Err("宠物类型或出生点坐标无效".into());
    }
    let mut bytes = [0u8; 0x100];
    let start = CURRENT_PET_KIND as usize;
    bytes[start..start + kind.len()].copy_from_slice(kind.as_bytes());
    for (offset, value) in [
        (CURRENT_PET_KIND_LENGTH, kind.len() as u32),
        (CURRENT_PET_KIND_LENGTH + 4, 15),
        (CURRENT_DIRECT_PET_COORDS, x as u32),
        (CURRENT_DIRECT_PET_COORDS + 4, y as u32),
    ] {
        bytes[offset as usize..offset as usize + 4].copy_from_slice(&value.to_le_bytes());
    }
    Ok(bytes)
}

fn verified_new_pet(
    row: &Value,
    before: &HashSet<u32>,
    returned: u32,
    kind: &str,
    point: (i32, i32),
) -> bool {
    !before.contains(&returned)
        && row_runtime_address(row) == Some(returned)
        && row["pet_type"] == kind
        && row["identity_state"] == "verified"
        && row["hp_state"] == "verified"
        && row["hp"].as_f64().is_some_and(|hp| hp > 0.)
        && row["map_coords_state"] == "verified"
        && row["coords_state"] == "verified"
        && row["explored"] == true
        && row["map_col"]
            .as_i64()
            .is_some_and(|v| v.abs_diff(i64::from(point.0)) <= 3)
        && row["map_row"]
            .as_i64()
            .is_some_and(|v| v.abs_diff(i64::from(point.1)) <= 3)
}

fn spawn_one_current_direct(
    process: &mut ctw_memory::LiveProcess,
    kind: &str,
    expected: Option<&PetSession>,
    target: Option<PetCell>,
    refill: Option<&replenish::Order>,
) -> Result<Value, SpawnFailure> {
    let kind = normalize_pet_type(kind)?;
    spawn_selected_current(process, Subject::Pet(&kind), expected, target, refill)
}

enum Subject<'a> {
    Pet(&'a str),
    Animal(animals::Species, Option<animals::Guest>),
}

fn spawn_selected_current(
    process: &mut ctw_memory::LiveProcess,
    subject: Subject<'_>,
    expected: Option<&PetSession>,
    target: Option<PetCell>,
    refill: Option<&replenish::Order>,
) -> Result<Value, SpawnFailure> {
    let kind = match subject {
        Subject::Pet(name) => name,
        Subject::Animal(species, _) => {
            if process.read_only_build() != Some(ctw_memory::STEAM_27594712)
                || expected.is_none() || target.is_none() || refill.is_some()
            {
                return Err("每只生物都需要本局已验证的地图落点".into());
            }
            species.id()
        }
    };
    let session = writable_pet_session(process)?;
    if expected.is_some_and(|previous| previous != &session) {
        return Err("生成前世界已切换，请刷新宠物列表".into());
    }
    let base = process.base;
    let latest = process.read_only_build() == Some(ctw_memory::STEAM_27594712);
    let (site_rva, expected, manager_rva, factory_rva) = match process.read_only_build() {
        Some(ctw_memory::STEAM_27594712) => (
            STEAM_27594712_PET_UPDATE_HOOK_RVA,
            STEAM_27594712_PET_UPDATE_HOOK_PREFIX,
            STEAM_27594712_MONSTERS_MANAGER_RVA,
            STEAM_27594712_MONSTERS_ADD_CREATURE_RVA,
        ),
        Some(ctw_memory::STEAM_27501645) => (
            CURRENT_PET_GAME_UPDATE_RVA,
            CURRENT_PET_GAME_UPDATE_PREFIX,
            STEAM_275_PET_FACTORY_MANAGER_RVA,
            STEAM_275_PET_FACTORY_RVA,
        ),
        _ => return Err("当前游戏版本未匹配宠物生成入口".into()),
    };
    let daytime = super::locate_time_objects(process)
        .0
        .ok_or("当前游戏时间尚未就绪")?;
    if !wait_pet_updates(process, daytime) {
        return Err("游戏时间没有推进，请解除暂停后再生成宠物".into());
    }
    let _queue_lock = super::NATIVE_QUEUE_LOCK
        .lock()
        .map_err(|_| "游戏原生请求队列正在退出")?;
    reconcile_pending_current_spawn(process)?;
    let mut pending = PENDING_CURRENT_SPAWN
        .lock()
        .map_err(|_| "宠物生成状态不可用")?;
    if pending.is_some() {
        return Err("上次宠物生成正在确认".into());
    }
    let site = checked_address(base, site_rva, "宠物游戏更新入口")?;
    let original = process
        .read_bytes(site, expected.len())
        .map_err(|e| e.to_string())?;
    if (latest && original != expected)
        || (!latest && !matches_masked_bytes(&original, expected, CURRENT_PET_GAME_UPDATE_MASK))
    {
        return Err("游戏更新入口已变化，未提交宠物生成".into());
    }
    let manager_slot = checked_address(base, manager_rva, "宠物管理器")?;
    let manager = read_u32(process, manager_slot)
        .filter(|p| valid_pointer(*p))
        .ok_or("宠物管理器未就绪")?;
    if !latest && read_u32(process, manager) != base.checked_add(STEAM_275_PET_FACTORY_VTABLE_RVA) {
        return Err("宠物管理器身份校验失败".into());
    }
    let factory = checked_address(base, factory_rva, "宠物创建入口")?;
    let prefix = if latest {
        STEAM_27594712_MONSTERS_ADD_CREATURE_PREFIX
    } else {
        PET_FACTORY_PREFIX
    };
    if process.read_bytes(factory, prefix.len()).ok().as_deref() != Some(prefix) {
        return Err("游戏原生宠物创建入口字节不匹配".into());
    }
    let (x, y, spawn_source) = match subject {
        Subject::Animal(s, g) if s.needs_site() => animals::verify_site(process, s, g, target)?,
        Subject::Animal(s, _) => resolve_creature_position(process, target, s.wet())?,
        Subject::Pet(_) => resolve_creature_position(process, target, false)?,
    };
    let (payload, before, animal, name) = match subject {
        Subject::Pet(_) => (
            direct_pet_payload(kind, x, y)?,
            active_pet_addresses(process)?.0,
            None,
            None,
        ),
        Subject::Animal(species, expected_guest) => {
            let cell = target.ok_or("请选择动物落点")?;
            let baseline = animals::preflight(process, &session, species, cell)?;
            if baseline.guest != expected_guest {
                return Err("本次选点的世界生物配置已变化，请重新核对".into());
            }
            let (payload, name) = dispatch::creature_argument(species, x, y, baseline.name_scope)?;
            (payload, HashSet::new(), Some(baseline), name)
        }
    };
    let (status,address) = dispatch::submit(
        process,&session,daytime,&mut pending,site,original,payload,
        dispatch::Order::Pet{manager_slot,manager,factory,prefix,target,position:(x,y,spawn_source),refill,name,
            kind:animal.as_ref().map(|b|b.subject()),guest:animal.as_ref().and_then(|b|b.guest)}
    )?;
    drop(pending);
    drop(_queue_lock);
    if let Some(baseline) = animal {
        return animals::confirm(process, &session, baseline, status == 1, address, daytime);
    }
    if status != 1 || !valid_pointer(address) || before.contains(&address) {
        return Err(SpawnFailure::submitted(
            "未确认新增宠物，请刷新列表，不会自动重试",
        ));
    }
    // Re-read the exact returned identity on two game updates. Pets may be idle.
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut observed_at = None;
    while Instant::now() < deadline {
        if read_pet_session(process).as_ref() != Ok(&session) {
            return Err(SpawnFailure::submitted("世界已变化，无法确认这次生成"));
        }
        if let Some(row) = active_pet_addresses(process)
            .ok()
            .filter(|(active, _)| active.contains(&address))
            .and_then(|_| pet_row(process, address))
            .filter(|row| verified_new_pet(row, &before, address, kind, (x, y)))
        {
            if let Some(now) = pet_clock(process, daytime) {
                let serial = row["serial"].as_u64();
                if observed_at.is_some_and(|(first,id)| first!=now && id==serial) && (!latest || serial.is_some()) {
                    return Ok(json!({
                        "ok":true, "state":"verified", "pet_type":kind, "serial":serial, "pid":session.pid,
                        "address":row["address"], "native_result":row["address"],
                        "world_session":session.world_session, "spawn_x":x,"spawn_y":y,
                        "spawn_source":spawn_source,"map_col":row["map_col"], "map_row":row["map_row"],
                        "spawn_path":"current_monsters_manager_add_creature",
                    }));
                }
                observed_at = Some((now,serial));
            }
        } else {
            observed_at = None;
        }
        thread::sleep(Duration::from_millis(35));
    }
    Err(SpawnFailure::submitted(
        "游戏已返回对象，出生点附近尚未核实新增活动宠物，请刷新列表，勿重复生成",
    ))
}

fn build_current_pet_kill_cave(
    cave: u32,
    data: u32,
    site: u32,
    original: &[u8],
    kill: u32,
    post_spawn: Option<u32>,
    enemy_manager_slot: Option<u32>,
) -> Result<Vec<u8>, String> {
    if original.len() != 5 {
        return Err("宠物移除钩子长度不符合当前协议".into());
    }
    let mut code = Vec::with_capacity(80);
    code.extend_from_slice(&[0x9C, 0x60]);
    code.extend_from_slice(&[0x83, 0x3D]);
    append_u32(&mut code, data + CURRENT_PET_REQUEST);
    code.push(1);
    code.extend_from_slice(&[0x0F, 0x85]);
    let request_skip = code.len();
    append_u32(&mut code, 0);
    if let Some(post_spawn) = post_spawn {
        code.extend_from_slice(&[0x8B, 0x0D]); // ecx = target pet
        append_u32(&mut code, data + CURRENT_PET_TARGET);
        code.extend_from_slice(&[0x68, 0x00, 0x00, 0x80, 0x3F]); // 1.0f
        code.push(0xE8);
        let initialize_call = code.len();
        append_u32(&mut code, 0);
        patch_rel32(
            &mut code,
            initialize_call,
            cave + initialize_call as u32 + 4,
            post_spawn,
        )?;
    }
    code.extend_from_slice(&[0x8B, 0x0D]); // ecx = target pet
    append_u32(&mut code, data + CURRENT_PET_TARGET);
    code.push(0xE8);
    let kill_call = code.len();
    append_u32(&mut code, 0);

    if let Some(enemy_manager_slot) = enemy_manager_slot {
        // The old static objects can be present in EnemyManager's component
        // vector without the auxiliary native record that Pet::Kill expects.
        // Remove only the matching component pointer, on the game thread, and
        // shrink the vector end exactly as std::vector::erase would.
        code.extend_from_slice(&[0xA1]);
        append_u32(&mut code, enemy_manager_slot); // eax = EnemyManager*
        code.extend_from_slice(&[0x85, 0xC0, 0x0F, 0x84]);
        let no_manager = code.len();
        append_u32(&mut code, 0);
        code.extend_from_slice(&[0x8B, 0x50, 0x24]); // edx = begin
        code.extend_from_slice(&[0x8B, 0x78, 0x28]); // edi = end
        code.extend_from_slice(&[0x39, 0xFA, 0x0F, 0x84]);
        let empty_vector = code.len();
        append_u32(&mut code, 0);
        code.extend_from_slice(&[0x8B, 0x35]);
        append_u32(&mut code, data + CURRENT_PET_TARGET);
        code.extend_from_slice(&[0x81, 0xC6]);
        append_u32(&mut code, PET_COMPONENT_OFFSET);
        let find_loop = cave + code.len() as u32;
        code.extend_from_slice(&[0x39, 0x32, 0x0F, 0x84]);
        let found = code.len();
        append_u32(&mut code, 0);
        code.extend_from_slice(&[0x83, 0xC2, 0x04, 0x39, 0xFA, 0x0F, 0x82]);
        let continue_find = code.len();
        append_u32(&mut code, 0);
        let finish = code.len();
        code.extend_from_slice(&[0xE9]);
        let finish_jump = code.len();
        append_u32(&mut code, 0);

        let shift_loop = cave + code.len() as u32;
        code.extend_from_slice(&[0x39, 0xFA, 0x0F, 0x83]);
        let shift_done = code.len();
        append_u32(&mut code, 0);
        code.extend_from_slice(&[0x8B, 0x0A, 0x89, 0x4A, 0xFC, 0x83, 0xC2, 0x04, 0xE9]);
        let shift_again = code.len();
        append_u32(&mut code, 0);

        let shrink = cave + code.len() as u32;
        code.extend_from_slice(&[0x83, 0xEF, 0x04, 0xA1]);
        append_u32(&mut code, enemy_manager_slot);
        code.extend_from_slice(&[0x89, 0x78, 0x28]);

        let done = cave + code.len() as u32;
        patch_rel32(&mut code, no_manager, cave + no_manager as u32 + 4, done)?;
        patch_rel32(&mut code, empty_vector, cave + empty_vector as u32 + 4, done)?;
        patch_rel32(&mut code, found, cave + found as u32 + 4, shift_loop)?;
        patch_rel32(&mut code, continue_find, cave + continue_find as u32 + 4, find_loop)?;
        patch_rel32(&mut code, finish_jump, cave + finish_jump as u32 + 4, done)?;
        patch_rel32(&mut code, shift_done, cave + shift_done as u32 + 4, shrink)?;
        patch_rel32(&mut code, shift_again, cave + shift_again as u32 + 4, shift_loop)?;
        let _ = finish;
    }
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + CURRENT_PET_RESULT);
    append_u32(&mut code, 1);
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + CURRENT_PET_REQUEST);
    append_u32(&mut code, 0);

    let normal = cave + code.len() as u32;
    patch_rel32(
        &mut code,
        request_skip,
        cave + request_skip as u32 + 4,
        normal,
    )?;
    patch_rel32(&mut code, kill_call, cave + kill_call as u32 + 4, kill)?;
    code.extend_from_slice(&[0x61, 0x9D]);
    code.extend_from_slice(original);
    code.push(0xE9);
    let resume_displacement = code.len();
    append_u32(&mut code, 0);
    patch_rel32(
        &mut code,
        resume_displacement,
        cave + resume_displacement as u32 + 4,
        site + original.len() as u32,
    )?;
    Ok(code)
}

fn write_current_pet_hook(
    process: &mut ctw_memory::LiveProcess,
    site: u32,
    cave: u32,
    original: &[u8],
) -> Result<(), String> {
    let displacement = i64::from(cave) - (i64::from(site) + 5);
    let displacement = i32::try_from(displacement).map_err(|_| "宠物更新钩子跳转超出范围")?;
    let mut patch = vec![0xE9];
    patch.extend_from_slice(&displacement.to_le_bytes());
    let protection = process
        .protect(site, original.len(), 0x40)
        .map_err(|error| format!("修改宠物更新钩子保护失败：{error}"))?;
    let result = process.write_bytes(site, &patch).and_then(|_| {
        process
            .read_bytes(site, patch.len())
            .ok()
            .filter(|bytes| bytes == &patch)
            .map(|_| ())
            .ok_or_else(|| ctw_memory::MemError::Io("宠物更新钩子读回不一致".into()))
    });
    let _ = process.protect(site, original.len(), protection);
    result.map_err(|error| format!("安装宠物更新钩子失败：{error}"))
}

fn restore_current_pet_hook(
    process: &mut ctw_memory::LiveProcess,
    site: u32,
    original: &[u8],
) -> bool {
    let Ok(protection) = process.protect(site, original.len(), 0x40) else {
        return false;
    };
    let result = process.write_bytes(site, original).is_ok()
        && process.read_bytes(site, original.len()).ok().as_deref() == Some(original);
    let restored_protection = process.protect(site, original.len(), protection).is_ok();
    result && restored_protection
}

fn pet_clock(process: &mut ctw_memory::LiveProcess, daytime: u32) -> Option<(u32, u32)> {
    let base = process.base;
    let game = ctw_game::Game::new(process, base);
    if game.peek_i32(daytime)? as u32 != base.checked_add(game.reads.daytime)? {
        return None;
    }
    let clock = game.read_time_state(daytime)?;
    Some((clock.day_count, clock.current.to_bits()))
}

// Wait for real simulation progress. Sleeping a fixed number of milliseconds
// cannot establish that the game thread has left the previous update.
fn wait_pet_updates(process: &mut ctw_memory::LiveProcess, daytime: u32) -> bool {
    let Some(mut last) = pet_clock(process, daytime) else {
        return false;
    };
    let deadline = Instant::now() + Duration::from_millis(1200);
    let mut changes = 0;
    while Instant::now() < deadline {
        thread::sleep(Duration::from_millis(12));
        let Some(now) = pet_clock(process, daytime) else {
            return false;
        };
        if now != last {
            changes += 1;
            if changes == 2 {
                return true;
            }
            last = now;
        }
    }
    false
}

fn pet_request_complete(request: Option<u32>, status: Option<u32>) -> bool {
    request == Some(0) && matches!(status, Some(1 | 2))
}

fn finish_current_spawn(
    process: &mut ctw_memory::LiveProcess,
    slot: &mut Option<PendingCurrentSpawn>,
) -> Result<(u32, u32), String> {
    let pending = slot.as_mut().ok_or("没有待核对的生成请求")?;
    if process.pid != pending.session.pid || process.base != pending.session.base {
        *slot = None;
        return Err("游戏进程已更换，已丢弃旧请求".into());
    }
    let request = pending.data + CURRENT_PET_REQUEST;
    let status = pending.data + CURRENT_DIRECT_PET_STATUS;
    if !pending.hook_restored {
        let _pause = process
            .suspend()
            .map_err(|e| format!("生成请求暂不能清理：{e}"))?;
        let bytes = process
            .read_bytes(pending.site, pending.original.len())
            .map_err(|_| "游戏更新入口暂不可读")?;
        if bytes != pending.original {
            if bytes != pending.patch {
                return Err("游戏更新入口已变化，保留请求并停止写入".into());
            }
            if !super::write_cave_site(process, pending.site, &pending.original) {
                return Err("游戏更新入口尚未恢复，保留请求等待清理".into());
            }
        }
        pending.hook_restored = true;
        if read_u32(process, request) == Some(1) {
            // No further updates can enter the request after detaching.
            write_u32(process, request, 0)?;
            pending.cancelled = true;
        }
    }
    // A cleared request is only an acknowledgement. The callback can still
    // be inside the creature or item factory or its return sequence.
    if !pending.cancelled
        && !pet_request_complete(read_u32(process, request), read_u32(process, status))
    {
        return Err("生成请求仍在处理，已停止后续生成，请稍后刷新".into());
    }
    if pet_clock(process, pending.daytime).is_none() {
        pending.daytime = super::locate_time_objects(process)
            .0
            .ok_or("无法确认游戏更新，请恢复游戏后刷新")?;
    }
    if !wait_pet_updates(process, pending.daytime) {
        return Err("游戏已暂停或世界正在切换，请恢复游戏后刷新。请勿重复生成".into());
    }
    let native = read_u32(process, status).ok_or("生成状态不可读")?;
    let result =
        read_u32(process, pending.data + CURRENT_PET_RESULT).ok_or("生成结果不可读")?;
    if (!pending.cancelled && !pet_request_complete(read_u32(process, request), Some(native)))
        || process
            .read_bytes(pending.site, pending.original.len())
            .ok()
            .as_ref()
            != Some(&pending.original)
    {
        return Err("生成请求清理条件已变化，暂不释放".into());
    }
    process
        .free(pending.cave)
        .map_err(|e| format!("生成请求待清理：{e}"))?;
    *slot = None;
    Ok((native, result))
}

fn reconcile_pending_current_spawn(process: &mut ctw_memory::LiveProcess) -> Result<(), String> {
    let mut slot = PENDING_CURRENT_SPAWN
        .lock()
        .map_err(|_| "宠物请求状态不可用")?;
    if let Some(pending) = slot.as_ref() {
        if pending.session.pid != process.pid || pending.session.base != process.base {
            *slot = None;
        } else {
            finish_current_spawn(process, &mut slot)?;
        }
    }
    Ok(())
}

fn restore_current_pet_infinite_sites(
    process: &mut ctw_memory::LiveProcess,
    originals: &[(u32, Vec<u8>)],
) -> Result<(), String> {
    for (rva, _) in originals {
        let Some((_, _, patch)) = CURRENT_PET_INFINITE_SITES
            .iter()
            .find(|(candidate, _, _)| candidate == rva)
        else {
            return Err(format!("当前宠物无限规则入口 0x{rva:X} 不在已确认清单"));
        };
        let site = process.base + *rva;
        if process.read_bytes(site, patch.len()).ok().as_deref() != Some(*patch) {
            return Err(format!(
                "当前宠物无限规则入口 0x{rva:X} 字节已变化，拒绝恢复"
            ));
        }
    }

    let mut changed = Vec::new();
    for (rva, original) in originals {
        let site = process.base + *rva;
        changed.push(*rva);
        if !super::write_cave_site(process, site, original)
            || process.read_bytes(site, original.len()).ok() != Some(original.clone())
        {
            let mut rolled_back = true;
            for changed_rva in &changed {
                let Some((_, _, patch)) = CURRENT_PET_INFINITE_SITES
                    .iter()
                    .find(|(candidate, _, _)| candidate == changed_rva)
                else {
                    rolled_back = false;
                    continue;
                };
                let changed_site = process.base + *changed_rva;
                rolled_back &= super::write_cave_site(process, changed_site, patch)
                    && process
                        .read_bytes(changed_site, patch.len())
                        .ok()
                        .as_deref()
                        == Some(*patch);
            }
            return Err(if rolled_back {
                "恢复当前宠物无限规则失败，已恢复为启用状态".into()
            } else {
                "恢复当前宠物无限规则失败，且启用状态回滚失败".into()
            });
        }
    }
    Ok(())
}

fn reenable_current_pet_infinite_sites(
    process: &mut ctw_memory::LiveProcess,
    originals: &[(u32, Vec<u8>)],
) -> bool {
    originals.iter().all(|(rva, _)| {
        let Some((_, _, patch)) = CURRENT_PET_INFINITE_SITES
            .iter()
            .find(|(candidate, _, _)| candidate == rva)
        else {
            return false;
        };
        let site = process.base + *rva;
        super::write_cave_site(process, site, patch)
            && process.read_bytes(site, patch.len()).ok().as_deref() == Some(*patch)
    })
}

fn restore_current_pet_infinite_with_timer(
    process: &mut ctw_memory::LiveProcess,
    originals: &[(u32, Vec<u8>)],
    timer_original: Option<f32>,
) -> Result<(), String> {
    restore_current_pet_infinite_sites(process, originals)?;
    let Some(timer) = timer_original else {
        return Ok(());
    };
    let address = process.base + STEAM_275_PET_GLOBAL_SPAWN_TIMER_RVA;
    if process
        .write_bytes(address, &timer.to_bits().to_le_bytes())
        .is_ok()
        && read_f32(process, address) == Some(timer)
    {
        return Ok(());
    }
    let reenabled = reenable_current_pet_infinite_sites(process, originals);
    Err(if reenabled {
        "宠物无限规则计时器恢复失败，已保持启用状态".into()
    } else {
        "宠物无限规则计时器恢复失败，且规则重新启用失败".into()
    })
}

fn spawn_one(
    process: &mut ctw_memory::LiveProcess,
    kind: &str,
    expected: Option<&PetSession>,
    target: Option<PetCell>,
) -> Result<Value, SpawnFailure> {
    if ctw_memory::supports_steam_write(process.read_only_build()) {
        return spawn_one_current_direct(process, kind, expected, target, None);
    }
    if target.is_some() {
        return Err("当前版本不支持自定义出生点".into());
    }
    let _queue_lock = super::NATIVE_QUEUE_LOCK
        .lock()
        .map_err(|_| "游戏原生请求队列正在退出")?;
    let kind = normalize_pet_type(kind)?;
    let session = writable_pet_session(process)?;
    let factory_rva = pet_factory_rva_for_build(process.read_only_build())?;
    if process
        .read_bytes(
            checked_address(process.base, factory_rva, "宠物生成入口")?,
            PET_FACTORY_PREFIX.len(),
        )
        .ok()
        != Some(PET_FACTORY_PREFIX.to_vec())
    {
        return Err("宠物原生工厂入口与当前版本不一致".into());
    }
    let manager_ptr = checked_address(
        process.base,
        LEGACY_PET_FACTORY_MANAGER_PTR_RVA,
        "宠物管理器指针",
    )?;
    let anchor_ptr = checked_address(
        process.base,
        LEGACY_PET_FACTORY_ANCHOR_PTR_RVA,
        "宠物出生锚点指针",
    )?;
    let manager = read_u32(process, manager_ptr).unwrap_or(0);
    let anchor = read_u32(process, anchor_ptr).unwrap_or(0);
    if !valid_pointer(manager) || !valid_pointer(anchor) {
        return Err("未找到宠物生成所需的实体管理器或出生锚点".into());
    }
    let x = read_i32(process, anchor + 0x38).unwrap_or(0);
    let y = read_i32(process, anchor + 0x3C).unwrap_or(0);
    if !(-100_000..100_000).contains(&x) || !(-100_000..100_000).contains(&y) {
        return Err("宠物出生锚点坐标无效".into());
    }
    let (before, _) = active_pet_addresses(process)?;
    let data = queue_data(process)?;
    if !queue_is_idle(
        process,
        data,
        &[
            0xD0,
            0xE0,
            0xF0,
            0x120,
            0x180,
            DIRECT_REQUEST,
            REMOVE_REQUEST,
            LIMIT_REQUEST,
        ],
    ) {
        return Err("游戏主线程仍有其它请求，稍后再试".into());
    }
    let bytes = kind.as_bytes();
    let mut name = [0u8; 16];
    name[..bytes.len()].copy_from_slice(bytes);
    let direct_name = checked_address(data, DIRECT_NAME, "宠物生成名称")?;
    let direct_length = checked_address(data, DIRECT_LENGTH, "宠物生成名称长度")?;
    let direct_result = checked_address(data, DIRECT_RESULT, "宠物生成结果")?;
    let direct_request = checked_address(data, DIRECT_REQUEST, "宠物生成请求")?;
    let previous = write_queue_bytes_transactional(
        process,
        &[
            (direct_name, name.to_vec(), "宠物生成名称"),
            (
                direct_length,
                (bytes.len() as u32).to_le_bytes().to_vec(),
                "宠物生成名称长度",
            ),
            (direct_result, 0u32.to_le_bytes().to_vec(), "宠物生成结果"),
            (direct_request, 1u32.to_le_bytes().to_vec(), "宠物生成请求"),
        ],
    )?;
    if !wait_request_clear(process, direct_request, Duration::from_secs(2)) {
        let _ = super::portal_director::mark_native_queue_uncertain(process, data);
        return Err(SpawnFailure::submitted("游戏更新线程没有响应宠物生成请求"));
    }
    let result_address = read_u32(process, direct_result).unwrap_or(0);
    if let Err(error) = restore_queue_bytes_if_idle(process, direct_request, &previous) {
        return Err(SpawnFailure::submitted(format!(
            "宠物生成请求已处理，但队列字段恢复失败：{error}"
        )));
    }
    let deadline = Instant::now() + Duration::from_secs(1);
    let candidates = loop {
        let current_session = match read_pet_session(process) {
            Ok(value) => value,
            Err(error) => return Err(SpawnFailure::submitted(error)),
        };
        if let Err(error) = validate_restore_session(&session, &current_session) {
            return Err(SpawnFailure::submitted(error));
        }
        let (after, _) = match active_pet_addresses(process) {
            Ok(value) => value,
            Err(error) => return Err(SpawnFailure::submitted(error)),
        };
        let candidates = after
            .difference(&before)
            .copied()
            .filter(|address| pet_type(process, *address).as_deref() == Some(kind.as_str()))
            .collect::<Vec<_>>();
        if candidates.len() == 1 {
            return Ok(json!({
                "ok": true,
                "state": "verified",
                "pet_type": kind,
                "address": format!("0x{:X}", candidates[0]),
                "spawn_x": x,
                "spawn_y": y,
                "native_result": if result_address != 0 { json!(format!("0x{result_address:X}")) } else { Value::Null },
            }));
        }
        if Instant::now() >= deadline {
            break candidates;
        }
        thread::sleep(Duration::from_millis(20));
    };
    let rollback_target = if valid_pointer(result_address) && candidates.contains(&result_address) {
        Some(result_address)
    } else if candidates.len() == 1 {
        candidates.first().copied()
    } else {
        None
    };
    if let Some(address) = rollback_target {
        return match rollback_spawned_pet(process, data, address, &kind, &session) {
            Ok(()) => Err(SpawnFailure::rolled_back(
                "原生请求未能唯一确认新增宠物，已回滚已识别对象",
            )),
            Err(error) => Err(SpawnFailure::submitted(format!(
                "原生请求已处理，但确认失败且回滚失败：{error}"
            ))),
        };
    }
    Err(SpawnFailure::submitted_with_confirmed_queue(
        "原生请求已处理，但活动宠物列表没有确认新增对象，暂不可安全重试",
    ))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn get_pet_spawn_map(pid: u32, world_session: String) -> Value {
    let result = (|| -> Result<Value, String> {
        let mut process = attach()?;
        let base = process.base;
        let session = read_pet_session(&mut process)?;
        if process.read_only_build() != Some(ctw_memory::STEAM_27594712) {
            return Err("当前游戏版本不支持地图选点".into());
        }
        if pid != session.pid || world_session != session.world_session {
            return Err("当前世界已经切换，请刷新宠物列表".into());
        }
        let dims = super::map_dimensions(&mut process, base)?;
        let layers = super::runtime_checks::read_layers(&mut process, base, dims)?;
        let (terrain, available) = placement::preview(&layers, dims.2, dims.3);
        if read_pet_session(&mut process)? != session {
            return Err("选点期间世界已切换，请重新打开地图".into());
        }
        Ok(json!({"ok":true, "pid":pid, "world_session":world_session,
            "width":dims.2, "height":dims.3, "terrain":terrain, "available":available}))
    })();
    result.unwrap_or_else(|e| json!({"ok":false, "error":e}))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn get_pet_list() -> Value {
    get_pet_houses()
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn get_pet_houses() -> Value {
    let _lock = match PET_LOCK.lock() {
        Ok(value) => value,
        Err(_) => return json!({"ok": false, "error": "宠物操作锁不可用"}),
    };
    let mut process = match attach() {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "disconnected", "error": error}),
    };
    let cleanup = reconcile_pending_current_spawn(&mut process);
    let mut houses = scan_houses(&mut process);
    let world_session = super::world_session::source(&mut process);
    let mut scan = scan_pets(&mut process);
    if let Ok((pets, _)) = &mut scan {
        discover_runtime_pet_house_links(&mut process, pets, &mut houses);
    }
    let current = process.read_only_build() == Some(ctw_memory::STEAM_27594712);
    let gate = if current {
        current_pet_spawn_point(&mut process).ok().map(|(x, y, _)| {
            let base = process.base;
            let explored = super::map_dimensions(&mut process, base)
                .ok()
                .and_then(|dims| explored_cell(&process, dims, x, y));
            json!({"col":x, "row":y, "explored":explored})
        })
    } else {
        None
    };
    if current
        && (world_session.is_none() || super::world_session::source(&mut process) != world_session)
    {
        return json!({"ok":false,"error":"宠物列表读取期间世界已切换，请刷新","houses":[],"house_count":0});
    }
    let mut catalog = pet_catalog(process.pid, process.base, world_session, houses, scan);
    catalog["spawn_gate"] = json!(gate);
    catalog["direct_only"] = json!(current);
    catalog["pending_error"] = json!(cleanup.err());
    if current {
        catalog["auto_replenish"] = replenish::status(process.pid, catalog["world_session"].as_str());
    }
    catalog
}

fn pet_catalog(
    pid: u32,
    base: u32,
    world_session: Option<String>,
    houses: Vec<Value>,
    scan: Result<(Vec<Value>, u32), String>,
) -> Value {
    let mut houses = houses;
    let identity_state = catalog_identity_state(pid, base, world_session.as_deref());
    let house_count = houses.len();
    let generated_house_count = houses
        .iter()
        .filter(|row| row["has_generated"] == true)
        .count();
    let unverified_house_count = houses
        .iter()
        .filter(|row| row["state_status"] == "unverified")
        .count();
    match scan {
        Ok((mut pets, entries)) => {
            let association = annotate_pet_house_associations(&mut pets, &mut houses);
            json!({
                "pid":pid,
                "base":base,
                "world_session":world_session,
                "identity_state":identity_state,
                "house_count":house_count,
                "generated_house_count":generated_house_count,
                "unverified_house_count":unverified_house_count,
                "houses":houses,
                "ok":true,
                "state": if identity_state == "verified" { "verified" } else { "unverified" },
                "manager_entries":entries,
                "pet_count":pets.len(),
                "count":pets.len(),
                "pets":pets,
                "pet_count_state":"已按活动实体、主对象和内部组件校验",
                "association":association,
            })
        }
        Err(error) => json!({
            "pid":pid,
            "base":base,
            "world_session":world_session,
            "identity_state":identity_state,
            "house_count":house_count,
            "generated_house_count":generated_house_count,
            "unverified_house_count":unverified_house_count,
            "houses":houses,
            "ok":false,
            "state":"failed",
            "error":error,
        }),
    }
}

#[cfg(test)]
mod pet_read_tests {
    use super::*;

    #[test]
    fn direct_creation_has_no_pet_writes_after_factory_return() {
        let cave = 0x7000_0000;
        let site = 0x4100_0000;
        let data = cave + CURRENT_PET_CAVE_DATA_OFFSET;
        let original = STEAM_27594712_PET_UPDATE_HOOK_PREFIX;
        let code = build_current_new_pet_cave(cave, data, site, original, 0x5300_0000, 0x5400_0000)
            .expect("直接生成应只调用一次原生创建");
        let calls: Vec<_> = code.iter().enumerate().filter(|(_,b)| **b == 0xE8).collect();
        assert_eq!(calls.len(), 1);
        let tail = &code[calls[0].0 + 5..];
        // result address, null check, terminal status, restore caller and resume.
        assert_eq!(tail.len(), 5 + 8 + 10 + 5 + 10 + 2 + original.len() + 5);
        assert_eq!(tail[0], 0xA3);
        assert_eq!(tail[1..5], (data + CURRENT_PET_RESULT).to_le_bytes());
        assert_eq!(tail[5..9], [0x85, 0xC0, 0x0F, 0x84]);
        assert_eq!(tail[9..13], 15i32.to_le_bytes());
        for (at, value) in [(13, 1u32), (28, 2u32)] {
            assert_eq!(tail[at..at+2], [0xC7, 0x05]);
            assert_eq!(tail[at+2..at+6], (data + CURRENT_DIRECT_PET_STATUS).to_le_bytes());
            assert_eq!(tail[at+6..at+10], value.to_le_bytes());
        }
        assert_eq!(tail[23..28], [0xE9, 10, 0, 0, 0]);
        assert_eq!(tail[38..40], [0x61, 0x9D]);
        assert_eq!(&tail[40..40+original.len()], original);
        assert!(code.len() < CURRENT_PET_CAVE_DATA_OFFSET as usize);
    }

    #[test]
    fn known_house_states_have_explicit_generation_meaning() {
        assert_eq!(
            classify_house_state(Some(" EMPTY ")),
            ("empty".to_string(), Some(false), "verified")
        );
        assert_eq!(
            classify_house_state(Some("idle")),
            ("idle".to_string(), Some(true), "verified")
        );
    }

    #[test]
    fn unknown_house_state_is_retained_without_calling_it_empty_or_generated() {
        assert_eq!(
            classify_house_state(Some("occupied")),
            ("occupied".to_string(), None, "unverified")
        );
        assert_eq!(
            classify_house_state(None),
            ("unknown".to_string(), None, "unverified")
        );
    }

    #[test]
    fn catalog_counts_unverified_houses_separately() {
        let data = pet_catalog(
            123,
            0x400000,
            Some("a".repeat(64)),
            vec![
                json!({"has_generated": false, "state_status": "verified"}),
                json!({"has_generated": null, "state_status": "unverified"}),
                json!({"has_generated": true, "state_status": "verified"}),
            ],
            Ok((vec![], 0)),
        );
        assert_eq!(data["house_count"], 3);
        assert_eq!(data["generated_house_count"], 1);
        assert_eq!(data["unverified_house_count"], 1);
    }

    #[test]
    fn unavailable_pets_keep_houses_and_unknown_count() {
        let data = pet_catalog(
            123,
            0x400000,
            None,
            vec![json!({"has_generated":true})],
            Err("样本不完整".into()),
        );
        assert_eq!(data["pid"], 123);
        assert_eq!(data["generated_house_count"], 1);
        assert_eq!(data["house_count"], 1);
        assert_eq!(data["ok"], false);
        assert!(data["pet_count"].is_null() && data["pets"].is_null());
    }
    #[test]
    fn unknown_details_preserve_activity_and_empty_remains_distinct() {
        let row = unidentified_pet(0x30000);
        let data = pet_catalog(123, 0x400000, None, vec![], Ok((vec![row], 3)));
        assert_eq!(data["pet_count"], 1);
        assert_eq!(data["count"], 1);
        assert_eq!(data["pets"][0]["address"], "0x30000");
        assert!(data["pets"][0]["hp"].is_null());
        let empty = pet_catalog(123, 0x400000, None, vec![], Ok((vec![], 0)));
        assert_eq!(empty["pet_count"], 0);
        assert_eq!(empty["pets"], json!([]));
    }

    #[test]
    fn pet_inputs_are_normalized_and_bounded_before_attach() {
        assert_eq!(normalize_pet_type("  CATOWL_PET ").unwrap(), "catowl_pet");
        assert!(normalize_pet_type("unknown_pet").is_err());
        assert!(validate_spawn_count(0).is_err());
        assert!(validate_spawn_count(21).is_err());
        assert!(validate_spawn_count(20).is_ok());
        assert_eq!(validate_pet_limit(1).unwrap(), 1);
        assert_eq!(validate_pet_limit(999).unwrap(), 999);
        assert!(validate_pet_limit(0).is_err());
        assert!(validate_pet_limit(1000).is_err());
    }

    #[test]
    fn pet_and_house_addresses_require_aligned_runtime_pointers() {
        assert_eq!(validate_pet_address(0x30000).unwrap(), 0x30000);
        assert!(validate_pet_address(0).is_err());
        assert!(validate_pet_address(0x30001).is_err());
        assert!(validate_pet_address(0xFFF00000).is_err());

        let houses = vec![
            json!({"address":"0x1", "state_status":"verified"}),
            json!({"address":"0x30000", "state_status":"unverified"}),
        ];
        assert_eq!(first_valid_house_address(&houses), Some(0x30000));
    }

    #[test]
    fn restoration_refuses_a_different_process_or_world() {
        let base = PetSession {
            pid: 123,
            base: 0x400000,
            world_session: "a".repeat(64),
        };
        let same = base.clone();
        let changed_world = PetSession {
            world_session: "b".repeat(64),
            ..base.clone()
        };
        let changed_process = PetSession {
            pid: 124,
            ..base.clone()
        };
        assert!(validate_restore_session(&base, &same).is_ok());
        assert!(validate_restore_session(&base, &changed_world).is_err());
        assert!(validate_restore_session(&base, &changed_process).is_err());
    }

    #[test]
    fn pet_catalog_exposes_the_read_identity_for_follow_up_requests() {
        let data = pet_catalog(
            123,
            0x400000,
            Some("a".repeat(64)),
            vec![],
            Ok((vec![unidentified_pet(0x30000)], 1)),
        );
        assert_eq!(data["pid"], 123);
        assert_eq!(data["base"], 0x400000);
        assert_eq!(data["world_session"], "a".repeat(64));
        assert_eq!(data["pets"][0]["identity_state"], "unverified");
    }

    #[test]
    fn catalog_identity_requires_a_valid_world_session() {
        assert_eq!(
            catalog_identity_state(123, 0x400000, Some(&"a".repeat(64))),
            "verified"
        );
        assert_eq!(catalog_identity_state(123, 0x400000, None), "unverified");
        assert_eq!(
            catalog_identity_state(123, 0x400000, Some("not-a-world")),
            "unverified"
        );
        assert_eq!(
            catalog_identity_state(0, 0x400000, Some(&"a".repeat(64))),
            "unverified"
        );
    }

    #[test]
    fn pet_house_pairing_requires_unique_reciprocal_links_and_matching_type() {
        let mut pets = vec![json!({
            "address":"0x30000",
            "pet_type":"imp_pet",
            "house_address":"0x40000",
            "x":1.0,
            "y":1.0
        })];
        let mut houses = vec![json!({
            "address":"0x40000",
            "pet_type":"imp_pet",
            "pet_address":"0x30000",
            "state_status":"verified",
            "identity_state":"verified",
            "x":100.0,
            "y":100.0
        })];
        let summary = annotate_pet_house_associations(&mut pets, &mut houses);
        assert_eq!(summary["verified"], 1);
        assert_eq!(pets[0]["association_state"], ASSOCIATION_VERIFIED);
        assert_eq!(pets[0]["house_address"], "0x40000");
        assert_eq!(houses[0]["pet_address"], "0x30000");

        let mut pets = vec![json!({
            "address":"0x30000",
            "pet_type":"imp_pet",
            "house_address":"0x40000",
            "x":100.0,
            "y":100.0
        })];
        let mut houses = vec![json!({
            "address":"0x40000",
            "pet_type":"basilisk_pet",
            "pet_address":"0x30000",
            "state_status":"verified",
            "identity_state":"verified",
            "x":100.0,
            "y":100.0
        })];
        let summary = annotate_pet_house_associations(&mut pets, &mut houses);
        assert_eq!(summary["ambiguous"], 1);
        assert_eq!(pets[0]["association_state"], ASSOCIATION_AMBIGUOUS);
        assert!(pets[0]["house_address"].is_null());
    }

    #[test]
    fn pairing_does_not_fall_back_to_proximity_or_one_sided_links() {
        let mut pets = vec![json!({
            "address":"0x30000",
            "pet_type":"imp_pet",
            "x":10.0,
            "y":10.0
        })];
        let mut houses = vec![json!({
            "address":"0x40000",
            "pet_type":"imp_pet",
            "state_status":"verified",
            "identity_state":"verified",
            "x":10.0,
            "y":10.0
        })];
        let summary = annotate_pet_house_associations(&mut pets, &mut houses);
        assert_eq!(summary["verified"], 0);
        assert_eq!(summary["state"], ASSOCIATION_UNVERIFIED);
        assert_eq!(pets[0]["association_state"], ASSOCIATION_UNVERIFIED);
        assert!(pets[0]["house_address"].is_null());

        pets[0]["house_address"] = json!("0x40000");
        let summary = annotate_pet_house_associations(&mut pets, &mut houses);
        assert_eq!(summary["verified"], 0);
        assert_eq!(pets[0]["association_state"], ASSOCIATION_AMBIGUOUS);
    }

    #[test]
    fn unknown_house_state_is_never_a_limit_query_candidate() {
        let houses = vec![
            json!({"address":"0x30000", "identity_state":"verified", "type_state":"verified", "state_status":"unverified"}),
            json!({"address":"0x40000", "identity_state":"verified", "type_state":"verified", "state_status":"verified"}),
        ];
        assert_eq!(first_queryable_house_address(&houses), Some(0x40000));
        let unknown_only = vec![
            json!({"address":"0x30000", "identity_state":"verified", "type_state":"verified", "state_status":"unknown"}),
        ];
        assert_eq!(first_queryable_house_address(&unknown_only), None);
    }

    #[test]
    fn submitted_and_rolled_back_failures_are_distinguishable() {
        let failure = spawn_failure_json(SpawnFailure::rolled_back("test"));
        assert_eq!(failure["state"], "rolled_back");
        assert_eq!(failure["submitted"], true);
        assert_eq!(failure["request_state"], "submitted");
        assert_eq!(failure["retry_safe"], true);
        let failure = spawn_failure_json(SpawnFailure::submitted("test"));
        assert_eq!(failure["state"], "failed");
        assert_eq!(failure["request_state"], "submitted");
        assert_eq!(failure["retry_safe"], false);
    }

    #[test]
    fn batch_failures_distinguish_uncertain_queue_from_confirmed_queue() {
        let timeout = SpawnFailure::submitted("请求超时");
        assert!(timeout.submitted);
        assert!(!timeout.rollback_safe);
        assert!(!timeout.retry_safe);

        let confirmed = SpawnFailure::submitted_with_confirmed_queue("结果未唯一确认");
        assert!(confirmed.submitted);
        assert!(confirmed.rollback_safe);
        assert!(!confirmed.retry_safe);

        let safe = SpawnFailure::rejected("提交前失败");
        assert!(!safe.submitted);
        assert!(safe.rollback_safe);
        assert!(safe.retry_safe);
    }

    #[test]
    fn session_cleanup_keeps_same_process_world_changes_distinct_from_restart() {
        let base = PetSession {
            pid: 123,
            base: 0x400000,
            world_session: "a".repeat(64),
        };
        let changed_world = PetSession {
            world_session: "b".repeat(64),
            ..base.clone()
        };
        let changed_process = PetSession {
            pid: 124,
            ..base.clone()
        };
        assert!(same_process(&base, &changed_world));
        assert!(!same_process(&base, &changed_process));
        assert!(validate_restore_session(&base, &changed_world).is_err());
        assert!(validate_restore_session(&base, &changed_process).is_err());
    }
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn set_pet_replenish(
    enabled: bool,
    pid: u32,
    world_session: String,
    pet_type: Option<String>,
    target_count: Option<u32>,
    target: Option<PetCell>,
) -> Value {
    replenish::set(enabled, pid, world_session, pet_type, target_count, target)
        .unwrap_or_else(|error| json!({"ok":false,"error":error}))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn spawn_direct_pet(pet_type: String) -> Value {
    let _lock = match PET_LOCK.try_lock() {
        Ok(value) => value,
        Err(_) => return json!({"ok": false, "error": "宠物操作仍在进行中，请稍后再试"}),
    };
    let kind = match normalize_pet_type(&pet_type) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "failed", "error": error}),
    };
    let mut process = match attach() {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "disconnected", "error": error}),
    };
    spawn_one(&mut process, &kind, None, None).unwrap_or_else(spawn_failure_json)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn spawn_direct_pets(
    pet_type: String,
    count: u32,
    pid: Option<u32>,
    world_session: Option<String>,
    target: Option<PetCell>,
) -> Value {
    if target.is_some()
        && (pid.is_none()
            || world_session
                .as_deref()
                .is_none_or(|id| !valid_world_session(id)))
    {
        return json!({"ok":false,"state":"stale","error":"指定出生点需要本局地图，请重新选点"});
    }
    let _lock = match PET_LOCK.try_lock() {
        Ok(value) => value,
        Err(_) => return json!({"ok": false, "error": "宠物操作仍在进行中，请稍后再试"}),
    };
    if let Err(error) = validate_spawn_count(count) {
        return json!({"ok": false, "state": "failed", "error": error});
    }
    let kind = match normalize_pet_type(&pet_type) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "failed", "error": error}),
    };
    let mut process = match attach() {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "disconnected", "error": error}),
    };
    let batch_session = match writable_pet_session(&mut process) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "read_only", "error": error}),
    };
    if pid.is_some_and(|id| id != batch_session.pid)
        || world_session
            .as_ref()
            .is_some_and(|id| id != &batch_session.world_session)
    {
        return json!({"ok":false,"state":"stale","error":"宠物列表来自其他世界，请刷新后再生成"});
    }
    if process.read_only_build() == Some(ctw_memory::STEAM_27594712) {
        if let Err(error) = lifecycle::match_session(&batch_session, pid, world_session.as_deref())
        {
            return json!({"ok":false,"state":"stale","error":error,"generated":0});
        }
        return lifecycle::direct_batch(&mut process, &batch_session, &kind, count, target);
    }
    // Older builds retain their original rollback policy.
    let mut results = Vec::new();
    for index in 0..count {
        if read_pet_session(&mut process).as_ref() != Ok(&batch_session) {
            return json!({"ok":false, "state":"stale", "requested":count, "generated":index,
                "results":results, "retry_safe":false, "error":"世界已切换，已停止生成其余宠物"});
        }
        match spawn_one(&mut process, &kind, Some(&batch_session), target) {
            Ok(row) => results.push(row),
            Err(error) => {
                if error.rollback_safe && !results.is_empty() {
                    match rollback_spawn_batch(&mut process, &kind, &batch_session, &results) {
                        Ok(rolled_back) => {
                            if error.submitted && !error.rolled_back {
                                let mut failure = spawn_failure_json(error);
                                failure["state"] = json!("partial_rollback");
                                failure["requested"] = json!(count);
                                failure["generated"] = json!(index);
                                failure["rolled_back"] = json!(false);
                                failure["rolled_back_count"] = json!(rolled_back);
                                failure["retry_safe"] = json!(false);
                                failure["results"] = Value::Array(results);
                                failure["error"] = json!(format!(
                                    "第 {} 只宠物的原生请求已提交但结果未能唯一确认，已回滚此前确认的 {} 只，当前请求仍需重新读取宠物列表：{}",
                                    index + 1,
                                    rolled_back,
                                    failure["error"].as_str().unwrap_or_default()
                                ));
                                return failure;
                            }
                            return json!({
                                "ok": false,
                                "state": "rolled_back",
                                "submitted": error.submitted,
                                "rolled_back": true,
                                "retry_safe": true,
                                "requested": count,
                                "generated": index,
                                "rolled_back_count": rolled_back,
                                "results": results,
                                "error": format!("第 {} 只宠物生成失败，已回滚本批次已确认对象：{}", index + 1, error.message),
                            });
                        }
                        Err(rollback_error) => {
                            let mut failure = spawn_failure_json(error);
                            failure["requested"] = json!(count);
                            failure["generated"] = json!(index);
                            failure["rolled_back"] = json!(false);
                            failure["retry_safe"] = json!(false);
                            failure["rollback_error"] = json!(rollback_error);
                            failure["results"] = Value::Array(results);
                            return failure;
                        }
                    }
                }
                let mut failure = spawn_failure_json(error);
                failure["requested"] = json!(count);
                failure["generated"] = json!(index);
                failure["results"] = Value::Array(results);
                return failure;
            }
        }
    }
    let spawn_x = results
        .first()
        .and_then(|row| row.get("spawn_x"))
        .cloned()
        .unwrap_or(Value::Null);
    let spawn_y = results
        .first()
        .and_then(|row| row.get("spawn_y"))
        .cloned()
        .unwrap_or(Value::Null);
    json!({
        "ok": true,
        "state": "verified",
        "pet_type": kind,
        "requested": count,
        "generated": count,
        "spawn_x": spawn_x,
        "spawn_y": spawn_y,
        "spawn_source": results.first().and_then(|row| row.get("spawn_source")),
        "house_plan": null,
        "results": results
    })
}

fn query_limit(process: &mut ctw_memory::LiveProcess, house: u32) -> Result<u32, String> {
    let _queue_lock = super::NATIVE_QUEUE_LOCK
        .lock()
        .map_err(|_| "游戏原生请求队列正在退出")?;
    let data = queue_data(process)?;
    if !queue_is_idle(
        process,
        data,
        &[
            0xD0,
            0xE0,
            0xF0,
            0x120,
            0x180,
            DIRECT_REQUEST,
            REMOVE_REQUEST,
            LIMIT_REQUEST,
        ],
    ) {
        return Err("游戏主线程仍有其它请求，稍后再试".into());
    }
    let request = data + LIMIT_REQUEST;
    let previous = write_queue_bytes_transactional(
        process,
        &[
            (
                data + LIMIT_TARGET,
                house.to_le_bytes().to_vec(),
                "宠物上限目标",
            ),
            (
                data + LIMIT_RESULT,
                0u32.to_le_bytes().to_vec(),
                "宠物上限结果",
            ),
            (
                data + LIMIT_STATUS,
                0u32.to_le_bytes().to_vec(),
                "宠物上限状态",
            ),
            (request, 1u32.to_le_bytes().to_vec(), "宠物上限请求"),
        ],
    )?;
    if !wait_request_clear(process, request, Duration::from_secs(2)) {
        super::portal_director::mark_native_queue_uncertain(process, data)?;
        return Err("游戏更新线程没有响应宠物上限请求".into());
    }
    let status = read_u32(process, data + LIMIT_STATUS);
    let value = read_u32(process, data + LIMIT_RESULT).unwrap_or(0);
    restore_queue_bytes_if_idle(process, request, &previous)
        .map_err(|error| format!("宠物上限请求已完成，但队列字段恢复失败：{error}"))?;
    if status != Some(1) {
        return Err("PetHouseEntity::GetMaxPetCount 没有返回有效结果".into());
    }
    (PET_LIMIT_MIN..=PET_LIMIT_MAX)
        .contains(&value)
        .then_some(value)
        .ok_or_else(|| format!("读取到的宠物上限无效：{value}"))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn get_pet_limit_state() -> Value {
    let _lock = match PET_LOCK.lock() {
        Ok(value) => value,
        Err(_) => return json!({"ok": false, "error": "宠物操作锁不可用"}),
    };
    let mut process = match attach() {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "disconnected", "error": error}),
    };
    if process.read_only_build() == Some(ctw_memory::STEAM_27501645) {
        let session = match read_pet_session(&mut process) {
            Ok(value) => value,
            Err(error) => {
                return json!({"pid": process.pid, "ok": false, "state": "unverified", "error": error})
            }
        };
        let mut limit_state = match LIMIT_OVERRIDE.lock() {
            Ok(value) => value,
            Err(_) => {
                return json!({"pid": process.pid, "ok": false, "state": "failed", "error": "宠物上限状态不可用"})
            }
        };
        if let Err(error) = prune_stale_limit_override(&mut process, &mut limit_state, &session) {
            return json!({"pid": process.pid, "ok": false, "state": "stale", "error": error});
        }
        let override_value = limit_state.as_ref().and_then(|row| {
            (same_pet_session(&row.session, &session)
                && row.pid == process.pid
                && row.base == process.base)
                .then_some(row.value)
        });
        if let Some(value) = override_value {
            let active_count = active_pet_addresses(&mut process)
                .map(|(values, _)| values.len())
                .unwrap_or(0);
            let house_count = scan_houses(&mut process).len();
            return json!({
                "ok": true,
                "pid": process.pid,
                "world_session": session.world_session,
                "identity_state": "verified",
                "state": "verified",
                "current_limit": value,
                "active_count": active_count,
                "house_count": house_count,
                "override_enabled": true,
                "override_value": value,
                "override_state": "verified"
            });
        }
        let site = match checked_address(
            process.base,
            STEAM_275_PET_LIMIT_GETTER_RVA,
            "当前宠物上限函数",
        ) {
            Ok(value) => value,
            Err(error) => {
                return json!({"pid": process.pid, "ok": false, "state": "failed", "error": error})
            }
        };
        let bytes = match process.read_bytes(site, 6) {
            Ok(value) => value,
            Err(error) => {
                return json!({"pid": process.pid, "ok": false, "state": "failed", "error": error.to_string()})
            }
        };
        let patched = (bytes.len() == 6 && bytes[0] == 0xB8 && bytes[5] == 0xC3)
            .then(|| u32::from_le_bytes(bytes[1..5].try_into().unwrap()));
        let active_count = active_pet_addresses(&mut process)
            .map(|(values, _)| values.len())
            .unwrap_or(0);
        let house_count = scan_houses(&mut process).len();
        return json!({
            "ok": true,
            "pid": process.pid,
            "world_session": session.world_session,
            "identity_state": "verified",
            "state": if patched.is_some() { "verified" } else { "unverified" },
            "current_limit": patched,
            "active_count": active_count,
            "house_count": house_count,
            "override_enabled": patched.is_some(),
            "override_value": patched,
            "override_state": if patched.is_some() { "verified" } else { "none" },
            "error": if patched.is_none() { "当前版本原始上限尚未通过原生调用读回，仅能确认覆盖补丁状态" } else { "" },
        });
    }
    if !ctw_memory::supports_steam_write(process.read_only_build()) {
        return json!({"pid":process.pid,"ok":false,"state":"read_only","error":"当前版本未核实宠物上限"});
    }
    let session = match read_pet_session(&mut process) {
        Ok(value) => value,
        Err(error) => {
            return json!({"pid":process.pid,"ok":false,"state":"unverified","error":error})
        }
    };
    let mut limit_state = match LIMIT_OVERRIDE.lock() {
        Ok(value) => value,
        Err(_) => {
            return json!({"pid": process.pid, "ok": false, "state": "failed", "error": "宠物上限状态不可用"})
        }
    };
    if let Err(error) = prune_stale_limit_override(&mut process, &mut limit_state, &session) {
        return json!({"pid": process.pid, "ok": false, "state": "stale", "error": error});
    }
    let houses = scan_houses(&mut process);
    let pets = match active_pet_addresses(&mut process) {
        Ok((values, _)) => values.len(),
        Err(error) => return json!({"ok": false, "state": "failed", "error": error}),
    };
    let Some(address) = first_queryable_house_address(&houses) else {
        let state = if houses.is_empty() {
            "empty"
        } else if houses.iter().any(|row| row["state_status"] == "unverified") {
            "unverified"
        } else {
            "failed"
        };
        let error = if houses.is_empty() {
            "当前存档没有可用于读取宠物上限的宠物屋"
        } else if state == "unverified" {
            "宠物屋状态未核实，拒绝把未知状态当作可用宠物屋"
        } else {
            "宠物屋扫描结果没有合法地址，拒绝读取宠物上限"
        };
        return json!({"ok": false, "state": state, "pid":process.pid, "world_session":session.world_session,
            "identity_state":"verified", "active_count": pets, "house_count": houses.len(), "error": error});
    };
    match query_limit(&mut process, address) {
        Ok(value) => {
            let override_value = limit_state
                .as_ref()
                .filter(|row| {
                    same_pet_session(&row.session, &session)
                        && row.pid == process.pid
                        && row.base == process.base
                })
                .map(|row| row.value);
            let override_state = limit_state
                .as_ref()
                .map(|row| {
                    if same_pet_session(&row.session, &session)
                        && row.pid == process.pid
                        && row.base == process.base
                    {
                        "verified"
                    } else {
                        "stale"
                    }
                })
                .unwrap_or("none");
            json!({"ok": true, "pid":process.pid, "world_session":session.world_session, "identity_state":"verified",
                "state": "verified", "current_limit": value, "active_count": pets, "house_count": houses.len(),
                "override_enabled": override_value.is_some(), "override_value": override_value, "override_state":override_state})
        }
        Err(error) => {
            json!({"ok": false, "state": "failed", "active_count": pets, "house_count": houses.len(), "error": error})
        }
    }
}

#[tauri::command(rename_all = "snake_case")]
pub(super) fn set_pet_limit_override(value: i32) -> Value {
    let _lock = match PET_LOCK.lock() {
        Ok(value) => value,
        Err(_) => return json!({"ok": false, "error": "宠物操作锁不可用"}),
    };
    let value = match validate_pet_limit(value) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "failed", "error": error}),
    };
    let mut process = match attach() {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "disconnected", "error": error}),
    };
    if let Err(error) = reconcile_pending_current_spawn(&mut process) {
        return json!({"ok": false, "state": "uncertain", "submitted": true,
            "retry_safe": false, "error": error});
    }
    let session = match writable_pet_session(&mut process) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "read_only", "error": error}),
    };
    let getter_rva = match pet_limit_getter_rva_for_build(process.read_only_build()) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "unsupported", "error": error}),
    };
    let site = match checked_address(process.base, getter_rva, "宠物上限函数") {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "failed", "error": error}),
    };
    let Ok(mut state) = LIMIT_OVERRIDE.lock() else {
        return json!({"ok": false, "error": "宠物上限状态不可用"});
    };
    if let Err(error) = prune_stale_limit_override(&mut process, &mut state, &session) {
        return json!({"ok": false, "state": "stale", "error": error});
    }
    let current = match process.read_bytes(site, 6) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "failed", "error": error.to_string()}),
    };
    let previous = current.clone();
    let original = if state.is_none() {
        if current != PET_LIMIT_GETTER_PREFIX {
            return json!({"ok": false, "state": "unsupported", "error": "宠物上限函数入口字节不匹配"});
        }
        current.clone()
    } else if let Some(existing) = state.as_ref() {
        if !same_pet_session(&existing.session, &session)
            || existing.pid != process.pid
            || existing.base != process.base
        {
            return json!({"ok": false, "state": "stale", "error": "当前游戏或世界已经变化，请重新读取宠物状态"});
        } else if current != existing.original && current != limit_patch(existing.value) {
            return json!({"ok": false, "state": "stale", "error": "宠物上限函数已被其它补丁修改"});
        }
        existing.original.clone()
    } else {
        return json!({"ok": false, "state": "failed", "error": "宠物上限状态已失效，请重试"});
    };
    let patch = limit_patch(value);
    let _pause = match process.suspend() {
        Ok(value) => value,
        Err(error) => {
            return json!({"ok": false, "state": "failed", "error": format!("无法暂停游戏：{error}")})
        }
    };
    if !super::write_cave_site(&mut process, site, &patch)
        || process.read_bytes(site, 6).ok() != Some(patch.clone())
    {
        let rolled_back = super::write_cave_site(&mut process, site, &previous)
            && process.read_bytes(site, previous.len()).ok() == Some(previous.clone());
        return json!({"ok": false, "state": "failed", "rolled_back": rolled_back,
            "error": if rolled_back { "宠物上限写入或读回失败，已回滚" } else { "宠物上限写入或读回失败，且回滚失败" }});
    }
    let current_session = match read_pet_session(&mut process) {
        Ok(value) => value,
        Err(error) => {
            let rolled_back = super::write_cave_site(&mut process, site, &previous)
                && process.read_bytes(site, previous.len()).ok() == Some(previous.clone());
            return json!({"ok": false, "state": "stale", "rolled_back": rolled_back, "error": error});
        }
    };
    if validate_restore_session(&session, &current_session).is_err() {
        let rolled_back = super::write_cave_site(&mut process, site, &previous)
            && process.read_bytes(site, previous.len()).ok() == Some(previous.clone());
        return json!({"ok": false, "state": "stale", "rolled_back": rolled_back, "error": "写入期间游戏或世界已经变化"});
    }
    if let Some(existing) = state.as_mut() {
        existing.value = value;
    } else {
        *state = Some(LimitOverride {
            session,
            pid: process.pid,
            base: process.base,
            original,
            value,
        });
    }
    json!({"ok": true, "state": "verified", "current_limit": value, "override_enabled": true, "override_value": value})
}

fn limit_patch(value: u32) -> Vec<u8> {
    let mut patch = vec![0xB8];
    patch.extend_from_slice(&value.to_le_bytes());
    patch.push(0xC3);
    patch
}

#[tauri::command(rename_all = "snake_case")]
pub(super) fn clear_pet_limit_override() -> Value {
    let _lock = match PET_LOCK.lock() {
        Ok(value) => value,
        Err(_) => return json!({"ok": false, "error": "宠物操作锁不可用"}),
    };
    let mut process = match attach() {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "disconnected", "error": error}),
    };
    if let Err(error) = reconcile_pending_current_spawn(&mut process) {
        return json!({"ok": false, "state": "uncertain", "submitted": true,
            "retry_safe": false, "error": error});
    }
    let session = match writable_pet_session(&mut process) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "read_only", "error": error}),
    };
    let Ok(mut state) = LIMIT_OVERRIDE.lock() else {
        return json!({"ok": false, "error": "宠物上限状态不可用"});
    };
    let Some(existing) = state.as_ref().cloned() else {
        return json!({"ok": true, "state": "verified", "override_enabled": false});
    };
    if !same_process(&existing.session, &session) {
        // The old process image is gone, so there is no live patch to restore.
        *state = None;
        return json!({"ok": true, "state": "verified", "override_enabled": false,
            "cleaned_stale": true, "message": "旧游戏进程已结束，已清理旧宠物上限状态"});
    }
    let world_changed = existing.session.world_session != session.world_session;
    if let Err(error) = restore_limit_override(&mut process, &existing) {
        return json!({"ok": false, "state": if world_changed { "stale" } else { "failed" },
            "restored": false, "error": error});
    }
    *state = None;
    let current_session = read_pet_session(&mut process).ok();
    if world_changed || current_session.as_ref() != Some(&session) {
        return json!({"ok": true, "state": "verified", "override_enabled": false,
            "cleaned_stale": true, "message": "已恢复并清理旧世界的宠物上限覆盖"});
    }
    json!({"ok": true, "state": "verified", "override_enabled": false})
}

#[tauri::command(rename_all = "snake_case")]
pub(super) fn pet_house() -> Value {
    toggle_pet_patch(true)
}

#[tauri::command(rename_all = "snake_case")]
pub(super) fn pet_infinite() -> Value {
    toggle_pet_patch(false)
}

fn toggle_current_pet_infinite(
    process: &mut ctw_memory::LiveProcess,
    patches: &mut PatchState,
    session: PetSession,
) -> Value {
    if let Some(originals) = patches.infinite_original.as_ref().cloned() {
        let Some(expected) = patches.infinite_session.as_ref() else {
            return json!({"ok": false, "state": "stale", "error": "当前宠物无限规则缺少会话身份，拒绝恢复"});
        };
        if validate_restore_session(expected, &session).is_err() {
            return json!({"ok": false, "state": "stale", "error": "当前游戏或世界已经变化，拒绝恢复宠物无限规则"});
        }
        let _pause = match process.suspend() {
            Ok(value) => value,
            Err(error) => {
                return json!({"ok": false, "state": "failed", "error": format!("无法暂停游戏：{error}")})
            }
        };
        if let Err(error) =
            restore_current_pet_infinite_with_timer(process, &originals, patches.timer_original)
        {
            return json!({"ok": false, "state": if error.contains("字节已变化") { "stale" } else { "failed" }, "error": error});
        }
        patches.infinite_original = None;
        patches.infinite_session = None;
        patches.timer_original = None;
        return json!({"ok": true, "state": "verified", "enabled": false});
    }

    let _pause = match process.suspend() {
        Ok(value) => value,
        Err(error) => {
            return json!({"ok": false, "state": "failed", "error": format!("无法暂停游戏：{error}")})
        }
    };
    let mut originals = Vec::new();
    for (rva, expected, patch) in CURRENT_PET_INFINITE_SITES {
        let site = process.base + *rva;
        let actual = match process.read_bytes(site, expected.len()) {
            Ok(value) => value,
            Err(error) => {
                return json!({"ok": false, "state": "failed", "error": error.to_string()})
            }
        };
        if actual != *expected {
            return json!({"ok": false, "state": "stale", "error": format!("当前宠物无限规则入口 0x{rva:X} 字节不匹配，拒绝写入")});
        }
        originals.push((*rva, actual));
        if !super::write_cave_site(process, site, patch)
            || process.read_bytes(site, patch.len()).ok().as_deref() != Some(*patch)
        {
            let mut rolled_back = true;
            for (restore_rva, original) in &originals {
                rolled_back &=
                    super::write_cave_site(process, process.base + *restore_rva, original)
                        && process
                            .read_bytes(process.base + *restore_rva, original.len())
                            .ok()
                            == Some(original.clone());
            }
            return json!({"ok": false, "state": "failed", "rolled_back": rolled_back,
                "error": if rolled_back { "启用当前宠物无限规则失败，已回滚" } else { "启用当前宠物无限规则失败，且回滚失败" }});
        }
    }
    patches.infinite_original = Some(originals);
    patches.infinite_session = Some(session);
    patches.timer_original = None;
    json!({"ok": true, "state": "verified", "enabled": true})
}

fn toggle_current_pet_house(
    process: &mut ctw_memory::LiveProcess,
    patches: &mut PatchState,
    session: PetSession,
) -> Value {
    let (rva, expected, replacement) = CURRENT_PET_HOUSE_SITE;
    let site = process.base + rva;
    if let Some(original) = patches.house_original.as_ref().cloned() {
        let Some(saved_session) = patches.house_session.as_ref() else {
            return json!({"ok": false, "state": "stale", "error": "当前按屋规则缺少会话身份，拒绝恢复"});
        };
        if validate_restore_session(saved_session, &session).is_err() {
            return json!({"ok": false, "state": "stale", "error": "当前游戏或世界已经变化，拒绝恢复按屋规则"});
        }
        let _pause = match process.suspend() {
            Ok(value) => value,
            Err(error) => {
                return json!({"ok": false, "state": "failed", "error": format!("无法暂停游戏：{error}")})
            }
        };
        if process.read_bytes(site, replacement.len()).ok().as_deref() != Some(replacement) {
            return json!({"ok": false, "state": "stale", "error": "当前按屋规则字节已变化，拒绝覆盖"});
        }
        let restored = super::write_cave_site(process, site, &original)
            && process.read_bytes(site, original.len()).ok() == Some(original.clone());
        if !restored {
            return json!({"ok": false, "state": "failed", "error": "恢复当前按屋规则失败"});
        }
        patches.house_original = None;
        patches.house_session = None;
        return json!({"ok": true, "state": "verified", "enabled": false});
    }

    let _pause = match process.suspend() {
        Ok(value) => value,
        Err(error) => {
            return json!({"ok": false, "state": "failed", "error": format!("无法暂停游戏：{error}")})
        }
    };
    let original = match process.read_bytes(site, expected.len()) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "failed", "error": error.to_string()}),
    };
    if original != expected {
        return json!({"ok": false, "state": "stale", "error": format!("当前按屋规则入口 0x{rva:X} 字节不匹配，拒绝写入")});
    }
    if !super::write_cave_site(process, site, replacement)
        || process.read_bytes(site, replacement.len()).ok().as_deref() != Some(replacement)
    {
        let rolled_back = super::write_cave_site(process, site, &original)
            && process.read_bytes(site, original.len()).ok() == Some(original.clone());
        return json!({"ok": false, "state": "failed", "rolled_back": rolled_back,
            "error": if rolled_back { "启用当前按屋规则失败，已回滚" } else { "启用当前按屋规则失败，且回滚失败" }});
    }
    patches.house_original = Some(original);
    patches.house_session = Some(session);
    json!({"ok": true, "state": "verified", "enabled": true})
}

fn toggle_pet_patch(house_only: bool) -> Value {
    let _lock = match PET_LOCK.lock() {
        Ok(value) => value,
        Err(_) => return json!({"ok": false, "error": "宠物操作锁不可用"}),
    };
    let Ok(mut patches) = PATCHES.lock() else {
        return json!({"ok": false, "error": "宠物补丁状态不可用"});
    };
    let mut process = match attach() {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "disconnected", "error": error}),
    };
    if let Err(error) = reconcile_pending_current_spawn(&mut process) {
        return json!({"ok": false, "state": "uncertain", "submitted": true,
            "retry_safe": false, "error": error});
    }
    let session = match writable_pet_session(&mut process) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "read_only", "error": error}),
    };
    if pet_rule_conflicts(
        process.read_only_build(),
        patches.house_original.is_some(),
        patches.infinite_original.is_some(),
    ) {
        return json!({"ok": false, "state": "conflict", "error": "当前旧构建的宠物规则入口存在重叠，请先关闭另一个规则"});
    }
    if process.read_only_build() == Some(ctw_memory::STEAM_27501645) {
        if let Err(error) = prune_stale_current_pet_patches(&mut process, &mut patches, &session) {
            return json!({"ok": false, "state": "stale", "error": error});
        }
        return if house_only {
            json!({"ok": false, "state": "unsupported",
                "error": "当前版本不再使用按屋生成规则，宠物生成统一走直接实体工厂"})
        } else {
            let Ok((active, _)) = active_pet_addresses(&mut process) else {
                return json!({"ok": false, "state": "failed", "error": "无法读取当前活动宠物数量，未启动自动补足"});
            };
            let Ok((pets, _)) = scan_pets(&mut process) else {
                return json!({"ok": false, "state": "failed", "error": "无法读取当前宠物类型，未启动自动补足"});
            };
            let Some(kind) = pets.iter().find_map(|row| row["pet_type"].as_str()) else {
                return json!({"ok": false, "state": "failed", "error": "当前没有可作为补足模板的宠物"});
            };
            toggle_current_auto_replenish(session, active.len(), kind.to_owned())
        };
    }
    let base = session.base;
    let timer_rva = match pet_timer_rva_for_build(process.read_only_build()) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "unsupported", "error": error}),
    };
    if house_only {
        match (&patches.house_original, &patches.house_session) {
            (Some(_), Some(expected)) if validate_restore_session(expected, &session).is_err() => {
                return json!({"ok": false, "state": "stale", "error": "当前游戏或世界已经变化，拒绝恢复宠物屋规则"});
            }
            (Some(_), None) => {
                return json!({"ok": false, "state": "stale", "error": "宠物屋规则缺少会话身份，拒绝恢复"});
            }
            _ => {}
        }
    } else {
        match (&patches.infinite_original, &patches.infinite_session) {
            (Some(_), Some(expected)) if validate_restore_session(expected, &session).is_err() => {
                return json!({"ok": false, "state": "stale", "error": "当前游戏或世界已经变化，拒绝恢复宠物无限召唤规则"});
            }
            (Some(_), None) => {
                return json!({"ok": false, "state": "stale", "error": "宠物无限召唤规则缺少会话身份，拒绝恢复"});
            }
            _ => {}
        }
    }
    let _pause = match process.suspend() {
        Ok(value) => value,
        Err(error) => {
            return json!({"ok": false, "state": "failed", "error": format!("无法暂停游戏：{error}")})
        }
    };
    if house_only {
        if let Some(original) = patches.house_original.as_ref().cloned() {
            let Some(expected) = patches.house_session.as_ref() else {
                return json!({"ok": false, "state": "stale", "error": "宠物屋规则缺少会话身份，拒绝恢复"});
            };
            if validate_restore_session(expected, &session).is_err() {
                return json!({"ok": false, "state": "stale", "error": "当前游戏或世界已经变化，拒绝恢复宠物屋规则"});
            }
            let site = match checked_address(base, PET_HOUSE_PATCH_RVA, "宠物屋规则") {
                Ok(value) => value,
                Err(error) => return json!({"ok": false, "state": "failed", "error": error}),
            };
            if process.read_bytes(site, 2).ok() != Some(vec![0x90, 0x90]) {
                return json!({"ok": false, "state": "stale", "error": "宠物屋规则当前字节已变化，拒绝覆盖"});
            }
            if !super::write_cave_site(&mut process, site, &original)
                || process.read_bytes(site, original.len()).ok() != Some(original.clone())
            {
                return json!({"ok": false, "state": "failed", "error": "恢复宠物屋规则失败"});
            }
            patches.house_original = None;
            patches.house_session = None;
            return json!({"ok": true, "state": "verified", "enabled": false});
        }
        let site = match checked_address(base, PET_HOUSE_PATCH_RVA, "宠物屋规则") {
            Ok(value) => value,
            Err(error) => return json!({"ok": false, "state": "failed", "error": error}),
        };
        let original = match process.read_bytes(site, 2) {
            Ok(value) => value,
            Err(error) => {
                return json!({"ok": false, "state": "failed", "error": error.to_string()})
            }
        };
        if original == [0x90, 0x90] {
            return json!({"ok": false, "state": "stale", "error": "宠物屋规则已经被其它补丁占用"});
        }
        if !super::write_cave_site(&mut process, site, &[0x90, 0x90])
            || process.read_bytes(site, 2).ok() != Some(vec![0x90, 0x90])
        {
            let rolled_back = super::write_cave_site(&mut process, site, &original)
                && process.read_bytes(site, original.len()).ok() == Some(original.clone());
            return json!({"ok": false, "state": "failed", "rolled_back": rolled_back,
                "error": if rolled_back { "启用宠物屋规则失败，已回滚" } else { "启用宠物屋规则失败，且回滚失败" }});
        }
        patches.house_original = Some(original);
        patches.house_session = Some(session);
        json!({"ok": true, "state": "verified", "enabled": true})
    } else {
        if let Some(originals) = patches.infinite_original.as_ref().cloned() {
            let Some(expected) = patches.infinite_session.as_ref() else {
                return json!({"ok": false, "state": "stale", "error": "宠物无限召唤规则缺少会话身份，拒绝恢复"});
            };
            if validate_restore_session(expected, &session).is_err() {
                return json!({"ok": false, "state": "stale", "error": "当前游戏或世界已经变化，拒绝恢复宠物无限召唤规则"});
            }
            let mut restored = true;
            for (rva, original) in &originals {
                restored &= super::write_cave_site(&mut process, base + *rva, original)
                    && process.read_bytes(base + *rva, original.len()).ok()
                        == Some(original.clone());
            }
            if let Some(timer) = patches.timer_original {
                restored &= process
                    .write_bytes(base + timer_rva, &timer.to_bits().to_le_bytes())
                    .is_ok()
                    && read_f32(&mut process, base + timer_rva) == Some(timer);
            }
            if !restored {
                return json!({"ok": false, "state": "failed", "error": "恢复宠物无限召唤规则失败"});
            }
            patches.infinite_original = None;
            patches.infinite_session = None;
            patches.timer_original = None;
            return json!({"ok": true, "state": "verified", "enabled": false});
        }
        let mut originals = Vec::new();
        for (rva, size) in PET_INFINITE_PATCHES {
            let original = match process.read_bytes(base + *rva, *size) {
                Ok(value) => value,
                Err(error) => {
                    return json!({"ok": false, "state": "failed", "error": error.to_string()})
                }
            };
            if original.iter().all(|value| *value == 0x90) {
                return json!({"ok": false, "state": "stale", "error": "宠物无限召唤规则已经被其它补丁占用"});
            }
            originals.push((*rva, original));
        }
        let Some(timer) =
            read_f32(&mut process, base + timer_rva).filter(|value| value.is_finite())
        else {
            return json!({"ok": false, "state": "failed", "error": "宠物刷新计时器不可读，拒绝启用无限召唤规则"});
        };
        for (_index, (rva, size)) in PET_INFINITE_PATCHES.iter().enumerate() {
            if !super::write_cave_site(&mut process, base + *rva, &vec![0x90; *size]) {
                let mut restored = true;
                for (restore_rva, original) in &originals {
                    restored &= super::write_cave_site(&mut process, base + *restore_rva, original)
                        && process.read_bytes(base + *restore_rva, original.len()).ok()
                            == Some(original.clone());
                }
                return json!({"ok": false, "state": "failed", "rolled_back": restored,
                    "error": if restored { "启用宠物无限召唤规则失败，已回滚" } else { "启用宠物无限召唤规则失败，且回滚失败" }});
            }
        }
        if process
            .write_bytes(base + timer_rva, &0f32.to_le_bytes())
            .is_err()
            || read_f32(&mut process, base + timer_rva) != Some(0.0)
        {
            let mut restored = true;
            for (rva, original) in &originals {
                restored &= super::write_cave_site(&mut process, base + *rva, original)
                    && process.read_bytes(base + *rva, original.len()).ok()
                        == Some(original.clone());
            }
            restored &= process
                .write_bytes(base + timer_rva, &timer.to_bits().to_le_bytes())
                .is_ok()
                && read_f32(&mut process, base + timer_rva) == Some(timer);
            return json!({"ok": false, "state": "failed", "rolled_back": restored,
                "error": if restored { "宠物刷新计时器写入失败，已回滚" } else { "宠物刷新计时器写入失败，且回滚失败" }});
        }
        patches.infinite_original = Some(originals);
        patches.infinite_session = Some(session);
        patches.timer_original = Some(timer);
        json!({"ok": true, "state": "verified", "enabled": true})
    }
}

#[tauri::command(rename_all = "snake_case")]
pub(super) fn pet_spawn() -> Value {
    let _lock = match PET_LOCK.lock() {
        Ok(value) => value,
        Err(_) => return json!({"ok": false, "error": "宠物操作锁不可用"}),
    };
    let mut process = match attach() {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "disconnected", "error": error}),
    };
    if process.read_only_build() == Some(ctw_memory::STEAM_27501645) {
        return json!({
            "ok": false,
            "state": "unsupported",
            "error": "当前版本宠物生成计时器尚未迁移，拒绝写入旧地址"
        });
    }
    let session = match writable_pet_session(&mut process) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "read_only", "error": error}),
    };
    let timer_rva = match pet_timer_rva_for_build(process.read_only_build()) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "unsupported", "error": error}),
    };
    let address = match checked_address(process.base, timer_rva, "宠物刷新计时器") {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "failed", "error": error}),
    };
    let before = read_f32(&mut process, address);
    let Some(before) = before.filter(|value| value.is_finite()) else {
        return json!({"ok": false, "state": "failed", "error": "宠物刷新计时器原值不可读"});
    };
    let _pause = match process.suspend() {
        Ok(value) => value,
        Err(error) => {
            return json!({"ok": false, "state": "failed", "error": format!("无法暂停游戏：{error}")})
        }
    };
    if read_pet_session(&mut process)
        .ok()
        .is_none_or(|current| validate_restore_session(&session, &current).is_err())
    {
        return json!({"ok": false, "state": "stale", "error": "写入前游戏或世界已经变化"});
    }
    if process.write_bytes(address, &0f32.to_le_bytes()).is_err() {
        return json!({"ok": false, "state": "failed", "error": "宠物刷新计时器写入失败"});
    }
    let after = read_f32(&mut process, address);
    if after == Some(0.0) {
        if read_pet_session(&mut process)
            .ok()
            .is_none_or(|current| validate_restore_session(&session, &current).is_err())
        {
            let rolled_back = process
                .write_bytes(address, &before.to_bits().to_le_bytes())
                .is_ok()
                && read_f32(&mut process, address) == Some(before);
            return json!({"ok": false, "state": "stale", "rolled_back": rolled_back, "error": "写入期间世界已经变化"});
        }
    }
    if after != Some(0.0) {
        let rolled_back = process
            .write_bytes(address, &before.to_bits().to_le_bytes())
            .is_ok()
            && read_f32(&mut process, address) == Some(before);
        return json!({"ok": false, "state": "failed", "rolled_back": rolled_back, "before": before, "after": after, "error": "宠物刷新计时器写入后读回不一致"});
    }
    json!({"ok": true, "state": "verified", "before": before, "after": after})
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn set_pet_health(
    address: Value,
    value: f64,
    serial: Option<u32>,
    pet_type: Option<String>,
    pid: Option<u32>,
    world_session: Option<String>,
) -> Value {
    let address = match parse_address(address) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    if !value.is_finite() || value < 0.0 {
        return json!({"ok": false, "error": "宠物生命值必须是大于等于 0 的有限数"});
    }
    let _lock = match PET_LOCK.lock() {
        Ok(value) => value,
        Err(_) => return json!({"ok": false, "error": "宠物操作锁不可用"}),
    };
    let mut process = match attach() {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    let session = match writable_pet_session(&mut process) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "read_only", "error": error}),
    };
    if process.read_only_build() == Some(ctw_memory::STEAM_27594712) {
        let result = (|| -> Result<Value, String> {
            lifecycle::match_session(&session, pid, world_session.as_deref())?;
            let pet = lifecycle::PetId::from_inputs(address, serial, pet_type.as_deref())?;
            let _pause = process.suspend().map_err(|e| e.to_string())?;
            let (before, maximum) = lifecycle::require_pet(&mut process, &session, &pet)?;
            let target = lifecycle::health_target(value, maximum)?;
            let slot = address + PET_HEALTH_OFFSET;
            let after = set_secure_health(&mut process, slot, before, target)?;
            if read_pet_session(&mut process).as_ref() != Ok(&session) {
                let restored = rollback_secure_pair(&mut process, slot, before);
                return Err(if restored {
                    "当前世界已变化，本次宠物生命已恢复"
                } else {
                    "生命恢复未确认，请重新核对本局"
                }
                .into());
            }
            Ok(
                json!({"ok":true,"readback_ok":true,"changed":after!=before,"serial":pet.serial,
                "pet_type":pet.kind,"pid":session.pid,"address":format!("0x{address:X}"),
                "world_session":session.world_session,"before":before,"after":after,"maximum":maximum}),
            )
        })();
        return result.unwrap_or_else(|e| json!({"ok":false,"error":e}));
    }
    let (active, _) = match active_pet_addresses(&mut process) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    if !active.contains(&address) || self::pet_type(&mut process, address).is_none() {
        return json!({"ok": false, "error": "目标宠物不在当前活动实体列表中"});
    }
    let health_address = match checked_address(address, PET_HEALTH_OFFSET, "宠物生命") {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    let max_health_address = match checked_address(address, PET_MAX_HEALTH_OFFSET, "宠物最大生命")
    {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    let current = read_secure_pair(&mut process, health_address, 0.0, 10_000.0);
    let maximum = read_secure_pair(&mut process, max_health_address, 0.01, 10_000.0);
    let (Some(before), Some(maximum)) = (current, maximum) else {
        return json!({"ok": false, "error": "目标宠物生命双副本读取不一致"});
    };
    let target = value as f32;
    if !target.is_finite() {
        return json!({"ok": false, "error": "宠物生命值超出可写入范围"});
    }
    if target > maximum + 0.0001 {
        return json!({"ok": false, "error": format!("当前生命值不能超过最大生命值 {maximum:.2}")});
    }
    let _pause = match process.suspend() {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": format!("无法暂停游戏：{error}")}),
    };
    let current_session = match read_pet_session(&mut process) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "stale", "error": error}),
    };
    if validate_restore_session(&session, &current_session).is_err() {
        return json!({"ok": false, "state": "stale", "error": "当前世界已经变化，拒绝写入宠物生命"});
    }
    let after = match set_secure_health(&mut process, health_address, before, target) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    let current_session = match read_pet_session(&mut process) {
        Ok(value) => value,
        Err(error) => {
            let rolled_back = rollback_secure_pair(&mut process, health_address, before);
            return json!({"ok": false, "state": "stale", "rolled_back": rolled_back, "error": error});
        }
    };
    if validate_restore_session(&session, &current_session).is_err() {
        let rolled_back = rollback_secure_pair(&mut process, health_address, before);
        return json!({"ok": false, "state": "stale", "rolled_back": rolled_back, "error": "写入期间世界已经变化，已拒绝保留本次结果"});
    }
    json!({"ok": true, "changed": true, "readback_ok": true, "address": format!("0x{address:X}"), "before": before, "after": after, "maximum": maximum})
}

fn rollback_health_batch(
    process: &mut ctw_memory::LiveProcess,
    expected_session: &PetSession,
    changes: &[(u32, u32, f32)],
) -> bool {
    let Ok(current_session) = read_pet_session(process) else {
        return false;
    };
    if validate_restore_session(expected_session, &current_session).is_err() {
        return false;
    }
    changes
        .iter()
        .rev()
        .all(|(_, address, original)| rollback_secure_pair(process, *address, *original))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn heal_all_pets(pid: Option<u32>, world_session: Option<String>) -> Value {
    let _lock = match PET_LOCK.lock() {
        Ok(value) => value,
        Err(_) => return json!({"ok": false, "error": "宠物操作锁不可用"}),
    };
    let mut process = match attach() {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    let session = match writable_pet_session(&mut process) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "read_only", "error": error}),
    };
    let latest = process.read_only_build() == Some(ctw_memory::STEAM_27594712);
    if latest {
        if let Err(error) = lifecycle::match_session(&session, pid, world_session.as_deref()) {
            return json!({"ok":false,"error":error,"state":"stale"});
        }
    }
    let _pause = match process.suspend() {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": format!("无法暂停游戏：{error}")}),
    };
    if read_pet_session(&mut process).as_ref() != Ok(&session) {
        return json!({"ok":false,"error":"世界已切换，请重新读取宠物","state":"stale"});
    }
    let mut addresses: Vec<u32> = if latest {
        match lifecycle::roster(&mut process, &session) {
            Ok(rows) => rows.into_iter().map(|row| row.address).collect(),
            Err(error) => return json!({"ok":false,"error":error}),
        }
    } else {
        match active_pet_addresses(&mut process) {
            Ok((active, _)) => active.into_iter().collect(),
            Err(error) => return json!({"ok":false,"error":error}),
        }
    };
    addresses.sort_unstable();
    let mut changed = 0usize;
    let mut skipped = 0usize;
    let mut changes = Vec::<(u32, u32, f32)>::new();
    for address in addresses {
        let current_session = match read_pet_session(&mut process) {
            Ok(value) => value,
            Err(error) => {
                let rolled_back = rollback_health_batch(&mut process, &session, &changes);
                return json!({"ok": false, "state": "stale", "count": changed, "skipped": skipped,
                    "rolled_back": rolled_back, "error": error});
            }
        };
        if validate_restore_session(&session, &current_session).is_err() {
            let rolled_back = rollback_health_batch(&mut process, &session, &changes);
            return json!({"ok": false, "state": "stale", "count": changed, "skipped": skipped,
                "rolled_back": rolled_back, "error": "恢复期间世界已经变化，已停止后续宠物写入"});
        }
        if pet_type(&mut process, address).is_none() {
            skipped += 1;
            continue;
        }
        let Ok(health_address) = checked_address(address, PET_HEALTH_OFFSET, "宠物生命") else {
            skipped += 1;
            continue;
        };
        let Ok(max_health_address) =
            checked_address(address, PET_MAX_HEALTH_OFFSET, "宠物最大生命")
        else {
            skipped += 1;
            continue;
        };
        let (Some(before), Some(maximum)) = (
            read_secure_pair(&mut process, health_address, 0.0, 10_000.0),
            read_secure_pair(&mut process, max_health_address, 0.01, 10_000.0),
        ) else {
            skipped += 1;
            continue;
        };
        if before + 0.05 >= maximum {
            continue;
        }
        if set_secure_health(&mut process, health_address, before, maximum).is_err() {
            skipped += 1;
        } else {
            changed += 1;
            changes.push((address, health_address, before));
        }
    }
    let current_session = match read_pet_session(&mut process) {
        Ok(value) => value,
        Err(error) => {
            let rolled_back = rollback_health_batch(&mut process, &session, &changes);
            return json!({"ok": false, "state": "stale", "count": changed, "skipped": skipped,
                "rolled_back": rolled_back, "error": error});
        }
    };
    if validate_restore_session(&session, &current_session).is_err() {
        let rolled_back = rollback_health_batch(&mut process, &session, &changes);
        return json!({"ok": false, "state": "stale", "count": changed, "skipped": skipped,
            "rolled_back": rolled_back, "error": "恢复期间世界已经变化，已拒绝保留批量恢复结果"});
    }
    json!({"ok":true,"pid":session.pid,"world_session":session.world_session,
        "count": changed, "skipped": skipped, "readback_ok": skipped == 0,
        "rolled_back": false})
}

#[cfg(test)]
pub(super) fn check_direct_pet_entry_for_test() {
    let mut process = attach().unwrap();
    assert_eq!(process.read_only_build(), Some(ctw_memory::STEAM_27594712));
    assert!(PENDING_CURRENT_SPAWN.lock().unwrap().is_none());
    let base = process.base;
    for (rva, bytes) in [
        (
            STEAM_27594712_PET_UPDATE_HOOK_RVA,
            STEAM_27594712_PET_UPDATE_HOOK_PREFIX,
        ),
        (
            STEAM_27594712_MONSTERS_ADD_CREATURE_RVA,
            STEAM_27594712_MONSTERS_ADD_CREATURE_PREFIX,
        ),
    ] {
        assert_eq!(process.read_bytes(base + rva, bytes.len()).unwrap(), bytes);
    }
    let clock = super::locate_time_objects(&mut process).0.unwrap();
    assert!(
        wait_pet_updates(&mut process, clock),
        "游戏未推进，不提交生成"
    );
}

#[cfg(test)]
mod live_tests {
    #[test]
    #[ignore = "requires an explicitly selected live game"]
    fn current_steam_pet_snapshot_when_explicitly_requested() {
        if std::env::var_os("CTW_PET_LIVE_READ").is_none() {
            return;
        }
        let snapshot = super::get_pet_houses();
        assert_eq!(snapshot["ok"], true, "{snapshot}");
        println!("PET_LIVE_SNAPSHOT={snapshot}");
    }

    #[test]
    #[ignore = "requires an explicitly selected live game"]
    fn current_steam_pet_health_round_trip_when_explicitly_requested() {
        if std::env::var_os("CTW_PET_LIVE_HEALTH").is_none() {
            return;
        }
        let before = super::get_pet_houses();
        assert_eq!(before["ok"], true, "{before}");
        let target = before["pets"]
            .as_array()
            .and_then(|pets| pets.first())
            .and_then(|pet| {
                Some((
                    pet["address"].clone(),
                    pet["hp_max"].as_f64().filter(|value| *value > 0.0)?,
                ))
            })
            .expect("测试前需要至少一只可读取最大生命的宠物");
        let lowered = super::set_pet_health(target.0.clone(),target.1 * 0.5,
            before["pets"][0]["serial"].as_u64().map(|x|x as u32),
            before["pets"][0]["pet_type"].as_str().map(str::to_owned),
            before["pid"].as_u64().map(|x|x as u32),before["world_session"].as_str().map(str::to_owned));
        println!("PET_LIVE_HEALTH_LOWERED={lowered}");
        assert_eq!(lowered["ok"], true, "{lowered}");
        let wounded = super::get_pet_houses();
        assert_eq!(wounded["ok"], true, "{wounded}");
        let wounded_row = wounded["pets"]
            .as_array()
            .and_then(|pets| pets.iter().find(|pet| pet["address"] == target.0))
            .expect("降低生命后目标宠物仍应可读");
        assert!(
            wounded_row["hp"].as_f64().unwrap_or(target.1) < target.1,
            "降低生命后读回未变化：{wounded_row}"
        );
        let healed = super::heal_all_pets(before["pid"].as_u64().map(|x|x as u32),before["world_session"].as_str().map(str::to_owned));
        println!("PET_LIVE_HEALTH_HEALED={healed}");
        assert_eq!(healed["ok"], true, "{healed}");
        let after = super::get_pet_houses();
        println!("PET_LIVE_AFTER={after}");
        assert_eq!(after["ok"], true, "{after}");
        let after_row = after["pets"]
            .as_array()
            .and_then(|pets| pets.iter().find(|pet| pet["address"] == target.0))
            .expect("恢复后目标宠物仍应可读");
        let hp = after_row["hp"].as_f64().unwrap_or_default();
        assert!(
            (hp - target.1).abs() < 0.05,
            "恢复后生命未达到上限：{after_row}"
        );
    }

    #[test]
    #[ignore = "requires an explicitly selected live game"]
    fn current_steam_pet_spawn_and_cleanup_when_explicitly_requested() {
        if std::env::var_os("CTW_PET_LIVE_SPAWN").is_none() {
            return;
        }
        let process = super::attach().expect("需要连接游戏");
        super::pet_kill_rva_for_build(process.read_only_build()).expect("当前版本无原生移除，禁止运行清理测试");
        let before = super::get_pet_houses();
        assert_eq!(before["ok"], true, "{before}");
        let before_count = before["pet_count"].as_u64().unwrap_or(0);
        let kind = before["pets"]
            .as_array()
            .and_then(|pets| {
                pets.iter()
                    .find_map(|pet| pet["pet_type"].as_str().map(str::to_owned))
            })
            .filter(|kind| !kind.is_empty())
            .unwrap_or_else(|| "basilisk_pet".to_string());
        let generated = super::spawn_direct_pet(kind);
        println!("PET_LIVE_GENERATED={generated}");
        assert_eq!(generated["ok"], true, "{generated}");
        let address = generated["address"].clone();
        let after = super::get_pet_houses();
        println!("PET_LIVE_AFTER={after}");
        assert_eq!(after["ok"], true, "{after}");
        assert_eq!(
            after["pet_count"].as_u64().unwrap_or(0),
            before_count + 1,
            "生成后活动宠物数量没有增加：{after}"
        );
        std::thread::sleep(std::time::Duration::from_secs(2));
        let later = super::get_pet_houses();
        println!("PET_LIVE_LATER={later}");
        let removed = super::remove_pet(address.clone(),None,None,None,None);
        println!("PET_LIVE_REMOVED={removed}");
        assert_eq!(removed["ok"], true, "{removed}");
        let restored = super::get_pet_houses();
        assert_eq!(restored["ok"], true, "{restored}");
        assert_eq!(
            restored["pet_count"].as_u64().unwrap_or(0),
            before_count,
            "清理后活动宠物数量没有恢复：{restored}"
        );
    }

    #[test]
    #[ignore = "requires an explicitly selected live game"]
    fn current_steam_pet_batch_spawn_and_cleanup_when_explicitly_requested() {
        if std::env::var_os("CTW_PET_LIVE_BATCH").is_none() {
            return;
        }
        let process = super::attach().expect("需要连接游戏");
        super::pet_kill_rva_for_build(process.read_only_build()).expect("当前版本无原生移除，禁止运行清理测试");
        let before = super::get_pet_houses();
        assert_eq!(before["ok"], true, "{before}");
        let kind = before["pets"]
            .as_array()
            .and_then(|pets| pets.iter().find_map(|pet| pet["pet_type"].as_str()))
            .filter(|value| !value.is_empty())
            .expect("测试前需要至少一只已识别的宠物")
            .to_owned();
        let before_count = before["pet_count"].as_u64().unwrap_or(0);
        let generated = super::spawn_direct_pets(kind.clone(), 2, Some(process.pid), before["world_session"].as_str().map(str::to_owned), None);
        println!("PET_LIVE_BATCH_GENERATED={generated}");
        assert_eq!(generated["ok"], true, "{generated}");
        assert_eq!(generated["generated"], 2);
        let addresses: Vec<_> = generated["results"]
            .as_array()
            .expect("批量生成应返回逐项结果")
            .iter()
            .map(|row| row["address"].clone())
            .collect();
        assert_eq!(addresses.len(), 2);
        let after = super::get_pet_houses();
        assert_eq!(after["ok"], true, "{after}");
        assert_eq!(after["pet_count"].as_u64().unwrap_or(0), before_count + 2);
        for address in addresses {
            let removed = super::remove_pet(address,None,None,None,None);
            assert_eq!(removed["ok"], true, "{removed}");
        }
        let restored = super::get_pet_houses();
        assert_eq!(restored["ok"], true, "{restored}");
        assert_eq!(
            restored["pet_count"].as_u64().unwrap_or(0),
            before_count,
            "批量清理后活动宠物数量没有恢复：{restored}"
        );
    }

    #[test]
    #[ignore = "requires an explicitly selected live game"]
    fn current_steam_pet_auto_replenish_when_explicitly_requested() {
        if std::env::var_os("CTW_PET_LIVE_AUTOFILL").is_none() {
            return;
        }
        let before = super::get_pet_houses();
        assert_eq!(before["ok"], true, "{before}");
        let before_count = before["pet_count"].as_u64().unwrap_or(0);
        let before_addresses: std::collections::BTreeSet<String> = before["pets"]
            .as_array()
            .map(|rows| {
                rows.iter()
                    .filter_map(|row| row["address"].as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let infinite_enabled = super::pet_infinite();
        assert_eq!(infinite_enabled["ok"], true, "{infinite_enabled}");
        let target = before["pets"]
            .as_array()
            .and_then(|pets| pets.first())
            .and_then(|pet| pet["address"].as_str())
            .expect("测试前需要一只可移除的宠物")
            .to_owned();
        let removed = super::remove_pet(serde_json::Value::String(target),None,None,None,None);
        println!("PET_LIVE_AUTOFILL_TRIGGER_REMOVED={removed}");
        assert_eq!(removed["ok"], true, "{removed}");
        let observed = (|| {
            std::thread::sleep(std::time::Duration::from_secs(12));
            super::get_pet_houses()
        })();
        let disabled_infinite = super::pet_infinite();
        assert_eq!(disabled_infinite["ok"], true, "{disabled_infinite}");
        assert_eq!(observed["ok"], true, "{observed}");
        assert_eq!(
            observed["pet_count"].as_u64(),
            Some(before_count),
            "自动补足没有恢复目标数量：{observed}"
        );
        let new_addresses: Vec<_> = observed["pets"]
            .as_array()
            .map(|rows| {
                rows.iter()
                    .filter_map(|row| row["address"].as_str())
                    .filter(|address| !before_addresses.contains(*address))
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        println!("PET_LIVE_AUTOFILL_BEFORE={before}");
        println!("PET_LIVE_AUTOFILL_AFTER={observed}");
        println!("PET_LIVE_AUTOFILL_NEW={new_addresses:?}");
    }

    #[test]
    #[ignore = "requires an explicitly selected live game"]
    fn current_steam_pet_remove_when_explicitly_requested() {
        if std::env::var_os("CTW_PET_LIVE_REMOVE").is_none() {
            return;
        }
        let before = super::get_pet_houses();
        assert_eq!(before["ok"], true, "{before}");
        let before_count = before["pet_count"].as_u64().unwrap_or(0);
        let address = before["pets"]
            .as_array()
            .and_then(|pets| {
                pets.iter().find_map(|pet| {
                    (pet["pet_type"] == "basilisk_pet").then(|| pet["address"].clone())
                })
            })
            .expect("测试前需要一只青蛙人");
        let removed = super::remove_pet(address,None,None,None,None);
        println!("PET_LIVE_REMOVED_CURRENT={removed}");
        assert_eq!(removed["ok"], true, "{removed}");
        let after = super::get_pet_houses();
        assert_eq!(after["ok"], true, "{after}");
        assert_eq!(
            after["pet_count"].as_u64().unwrap_or(0),
            before_count.saturating_sub(1),
            "移除后活动宠物数量没有减少：{after}"
        );
    }

    #[test]
    #[ignore = "requires an explicitly selected live game"]
    fn current_steam_pet_limit_override_round_trip_when_explicitly_requested() {
        if std::env::var_os("CTW_PET_LIVE_LIMIT").is_none() {
            return;
        }
        let applied = super::set_pet_limit_override(7);
        println!("PET_LIVE_LIMIT_SET={applied}");
        assert_eq!(applied["ok"], true, "{applied}");
        assert_eq!(applied["current_limit"], 7);
        let observed = super::get_pet_limit_state();
        assert_eq!(observed["ok"], true, "{observed}");
        assert_eq!(observed["override_value"], 7);
        let cleared = super::clear_pet_limit_override();
        println!("PET_LIVE_LIMIT_CLEAR={cleared}");
        assert_eq!(cleared["ok"], true, "{cleared}");
    }

    #[test]
    #[ignore = "requires an explicitly selected live game"]
    fn current_steam_pet_infinite_toggle_round_trip_when_explicitly_requested() {
        if std::env::var_os("CTW_PET_LIVE_INFINITE_TOGGLE").is_none() {
            return;
        }
        let before = super::get_pet_houses();
        assert_eq!(before["ok"], true, "{before}");
        let enabled = super::pet_infinite();
        println!("PET_LIVE_INFINITE_ENABLED={enabled}");
        assert_eq!(enabled["ok"], true, "{enabled}");
        assert_eq!(enabled["enabled"], true);
        let disabled = super::pet_infinite();
        println!("PET_LIVE_INFINITE_DISABLED={disabled}");
        assert_eq!(disabled["ok"], true, "{disabled}");
        assert_eq!(disabled["enabled"], false);
    }

    #[test]
    #[ignore = "requires an explicitly selected live game"]
    fn current_steam_pet_house_toggle_round_trip_when_explicitly_requested() {
        if std::env::var_os("CTW_PET_LIVE_HOUSE_TOGGLE").is_none() {
            return;
        }
        let enabled = super::pet_house();
        println!("PET_LIVE_HOUSE_ENABLED={enabled}");
        assert_eq!(enabled["ok"], true, "{enabled}");
        assert_eq!(enabled["enabled"], true);
        let disabled = super::pet_house();
        println!("PET_LIVE_HOUSE_DISABLED={disabled}");
        assert_eq!(disabled["ok"], true, "{disabled}");
        assert_eq!(disabled["enabled"], false);
    }

    #[test]
    #[ignore = "requires an explicitly selected live game"]
    fn previous_steam_pet_generation_hook_recovery_when_explicitly_requested() {
        if std::env::var_os("CTW_PET_LIVE_RECOVER_SPAWN").is_none() {
            return;
        }
        let mut process = super::attach().expect("需要连接当前游戏");
        assert_eq!(process.read_only_build(), Some(ctw_memory::STEAM_27501645));
        let site = super::checked_address(
            process.base,
            super::CURRENT_PET_UPDATE_HOOK_RVA,
            "当前宠物更新钩子",
        )
        .expect("当前宠物更新钩子地址无效");
        let current = process
            .read_bytes(site, super::CURRENT_PET_UPDATE_HOOK_BYTES.len())
            .expect("当前宠物更新钩子不可读");
        println!("PET_LIVE_HOOK_BEFORE={current:02X?}");
        if current != super::CURRENT_PET_UPDATE_HOOK_BYTES {
            let _pause = process.suspend().expect("无法暂停游戏恢复宠物钩子");
            assert!(super::restore_current_pet_hook(
                &mut process,
                site,
                super::CURRENT_PET_UPDATE_HOOK_BYTES,
            ));
        }
        assert_eq!(
            process
                .read_bytes(site, super::CURRENT_PET_UPDATE_HOOK_BYTES.len())
                .unwrap(),
            super::CURRENT_PET_UPDATE_HOOK_BYTES
        );
    }

}

fn remove_pet_current(process: &mut ctw_memory::LiveProcess, address: u32) -> Value {
    remove_pet_current_inner(process, address, false)
}

fn remove_pet_current_inner(
    process: &mut ctw_memory::LiveProcess,
    address: u32,
    initialize_static: bool,
) -> Value {
    let session = match writable_pet_session(process) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "read_only", "error": error}),
    };
    let (active, _) = match active_pet_addresses(process) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    if !active.contains(&address) || pet_type(process, address).is_none() {
        return json!({"ok": false, "error": "目标宠物不在当前活动实体列表中"});
    }
    let site = match checked_address(process.base, CURRENT_PET_UPDATE_HOOK_RVA, "宠物更新钩子")
    {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    let kill = match checked_address(process.base, STEAM_275_PET_KILL_RVA, "当前宠物移除入口")
    {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    let post_spawn = if initialize_static {
        let value = match checked_address(
            process.base,
            STEAM_275_PET_POST_SPAWN_RVA,
            "当前宠物可见初始化入口",
        ) {
            Ok(value) => value,
            Err(error) => return json!({"ok": false, "error": error}),
        };
        if process
            .read_bytes(value, PET_POST_SPAWN_PREFIX.len())
            .ok()
            .as_deref()
            != Some(PET_POST_SPAWN_PREFIX)
        {
            return json!({"ok": false, "state": "unsupported", "error": "当前宠物可见初始化入口与已确认字节不一致"});
        }
        Some(value)
    } else {
        None
    };
    let enemy_manager_slot = if initialize_static {
        match checked_address(
            process.base,
            ctw_game::read_layout::ReadLayout::for_build(process.read_only_build()).enemies,
            "当前敌人管理器槽位",
        ) {
            Ok(value) => Some(value),
            Err(error) => return json!({"ok": false, "error": error}),
        }
    } else {
        None
    };
    let original = match process.read_bytes(site, CURRENT_PET_UPDATE_HOOK_BYTES.len()) {
        Ok(value) => value,
        Err(error) => {
            return json!({"ok": false, "error": format!("读取宠物更新钩子失败：{error}")})
        }
    };
    if original.as_slice() != CURRENT_PET_UPDATE_HOOK_BYTES {
        return json!({"ok": false, "state": "unsupported", "error": "当前宠物更新钩子与已确认字节不一致"});
    }
    if process
        .read_bytes(kill, PET_KILL_PREFIX.len())
        .ok()
        .as_deref()
        != Some(PET_KILL_PREFIX)
    {
        return json!({"ok": false, "state": "unsupported", "error": "当前 Pet::Kill 入口与已确认字节不一致"});
    }
    let cave = match process.allocate_executable(CURRENT_PET_CAVE_SIZE) {
        Ok(value) => value,
        Err(error) => {
            return json!({"ok": false, "error": format!("分配宠物移除 cave 失败：{error}")})
        }
    };
    let data = cave + CURRENT_PET_CAVE_DATA_OFFSET;
    let mut cave_code = match build_current_pet_kill_cave(
        cave,
        data,
        site,
        &original,
        kill,
        post_spawn,
        enemy_manager_slot,
    ) {
        Ok(value) => value,
        Err(error) => {
            let _ = process.free(cave);
            return json!({"ok": false, "error": error});
        }
    };
    cave_code.resize(CURRENT_PET_CAVE_DATA_OFFSET as usize, 0xCC);
    let mut data_bytes = vec![0u8; 0x100];
    data_bytes[CURRENT_PET_TARGET as usize..CURRENT_PET_TARGET as usize + 4]
        .copy_from_slice(&address.to_le_bytes());
    let install = (|| -> Result<(), String> {
        let _pause = process.suspend().map_err(|error| error.to_string())?;
        process
            .write_bytes(cave, &cave_code)
            .map_err(|error| format!("写入宠物移除 cave 失败：{error}"))?;
        process
            .write_bytes(data, &data_bytes)
            .map_err(|error| format!("初始化宠物移除数据失败：{error}"))?;
        write_current_pet_hook(process, site, cave, &original)
    })();
    if let Err(error) = install {
        let _ = process.free(cave);
        return json!({"ok": false, "error": error});
    }
    let request = data + CURRENT_PET_REQUEST;
    if let Err(error) = process.write_bytes(request, &1u32.to_le_bytes()) {
        let _pause = process.suspend().ok();
        let _ = restore_current_pet_hook(process, site, &original);
        let _ = process.free(cave);
        return json!({"ok": false, "state": "failed", "retry_safe": true,
            "error": format!("提交宠物移除请求失败：{error}")});
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline && read_u32(process, request) != Some(0) {
        thread::sleep(Duration::from_millis(20));
    }
    if read_u32(process, request) != Some(0) {
        return json!({"ok": false, "state": "uncertain", "submitted": true,
            "retry_safe": false, "error": "游戏更新线程没有响应当前宠物移除请求"});
    }
    thread::sleep(Duration::from_millis(150));
    let _pause = match process.suspend() {
        Ok(value) => value,
        Err(error) => {
            return json!({"ok": false, "state": "submitted", "retry_safe": false, "error": error.to_string()})
        }
    };
    let restored = restore_current_pet_hook(process, site, &original);
    let _ = process.free(cave);
    drop(_pause);
    if !restored {
        return json!({"ok": false, "state": "submitted", "retry_safe": false,
            "error": "宠物移除完成，但更新钩子恢复未确认"});
    }
    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        if let Ok((after, _)) = active_pet_addresses(process) {
            if !after.contains(&address) {
                if let Ok(current) = read_pet_session(process) {
                    if validate_restore_session(&session, &current).is_ok() {
                        return json!({"ok": true, "state": "verified",
                            "address": format!("0x{address:X}"),
                            "message": "已通过当前版本原生死亡与清理链移除宠物"});
                    }
                }
                return json!({"ok": false, "state": "stale", "submitted": true,
                    "retry_safe": false, "error": "宠物已消失，但游戏世界会话发生变化"});
            }
        }
        thread::sleep(Duration::from_millis(120));
    }
    json!({"ok": false, "state": "failed", "submitted": true, "retry_safe": false,
        "error": "当前版本原生移除回调已执行，但目标仍在活动宠物列表中"})
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn remove_pet(
    address: Value,
    serial: Option<u32>,
    pet_type: Option<String>,
    pid: Option<u32>,
    world_session: Option<String>,
) -> Value {
    let address = match parse_address(address) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    let _lock = match PET_LOCK.lock() {
        Ok(value) => value,
        Err(_) => return json!({"ok": false, "error": "宠物操作锁不可用"}),
    };
    let mut process = match attach() {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    if process.read_only_build() == Some(ctw_memory::STEAM_27594712) {
        let result = (|| -> Result<Value, String> {
            let session = writable_pet_session(&mut process)?;
            lifecycle::match_session(&session, pid, world_session.as_deref())?;
            let expected = lifecycle::PetId::from_inputs(address, serial, pet_type.as_deref())?;
            lifecycle::remove(&mut process, &session, &expected)
        })();
        return result.unwrap_or_else(|error| json!({"ok":false,"error":error}));
    }
    let _queue_lock = match super::NATIVE_QUEUE_LOCK.lock() {
        Ok(value) => value,
        Err(_) => return json!({"ok": false, "error": "游戏原生请求队列正在退出"}),
    };
    if process.read_only_build() == Some(ctw_memory::STEAM_27501645) {
        return remove_pet_current(&mut process, address);
    }
    let session = match writable_pet_session(&mut process) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "read_only", "error": error}),
    };
    let kill_rva = match pet_kill_rva_for_build(process.read_only_build()) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "unsupported", "error": error}),
    };
    if process
        .read_bytes(process.base + kill_rva, PET_KILL_PREFIX.len())
        .ok()
        != Some(PET_KILL_PREFIX.to_vec())
    {
        return json!({"ok": false, "state": "unsupported", "error": "Pet::Kill 原生入口与当前版本不一致"});
    }
    let (active, _) = match active_pet_addresses(&mut process) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    if !active.contains(&address) || self::pet_type(&mut process, address).is_none() {
        return json!({"ok": false, "error": "目标宠物不在当前活动实体列表中"});
    }
    let data = match queue_data(&mut process) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    if !queue_is_idle(
        &mut process,
        data,
        &[
            0xD0,
            0xE0,
            0xF0,
            0x120,
            0x180,
            DIRECT_REQUEST,
            REMOVE_REQUEST,
            LIMIT_REQUEST,
        ],
    ) {
        return json!({"ok": false, "error": "游戏主线程仍有其它请求，稍后再试"});
    }
    let request = data + REMOVE_REQUEST;
    let previous = match write_queue_bytes_transactional(
        &mut process,
        &[
            (
                data + REMOVE_TARGET,
                address.to_le_bytes().to_vec(),
                "宠物移除目标",
            ),
            (
                data + REMOVE_RESULT,
                0u32.to_le_bytes().to_vec(),
                "宠物移除结果",
            ),
            (request, 1u32.to_le_bytes().to_vec(), "宠物移除请求"),
        ],
    ) {
        Ok(previous) => previous,
        Err(error) => {
            return json!({"ok": false, "state": "failed", "submitted": false,
                "rolled_back": true, "retry_safe": true, "error": error});
        }
    };
    if !wait_request_clear(&mut process, request, Duration::from_secs(2)) {
        let _ = super::portal_director::mark_native_queue_uncertain(&mut process, data);
        return json!({"ok": false, "state": "uncertain", "submitted": true,
            "rolled_back": false, "retry_safe": false,
            "error": "游戏更新线程没有响应宠物移除请求，当前结果需要重新读取确认"});
    }
    let result_code = read_u32(&mut process, data + REMOVE_RESULT);
    if let Err(error) = restore_queue_bytes_if_idle(&mut process, request, &previous) {
        return json!({"ok": false, "state": "failed", "submitted": true,
            "rolled_back": false, "retry_safe": false,
            "error": format!("宠物移除请求已处理，但队列字段恢复失败：{error}")});
    }
    if result_code != Some(1) {
        return json!({"ok": false, "state": "failed", "submitted": true,
            "rolled_back": false, "retry_safe": true, "error": "游戏线程拒绝了宠物移除请求"});
    }
    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        let current_session = match read_pet_session(&mut process) {
            Ok(value) => value,
            Err(error) => {
                return json!({"ok": false, "state": "stale", "submitted": true,
                    "rolled_back": false, "retry_safe": false, "error": error})
            }
        };
        if validate_restore_session(&session, &current_session).is_err() {
            return json!({"ok": false, "state": "stale", "submitted": true,
                "rolled_back": false, "retry_safe": false,
                "error": "宠物移除请求执行期间游戏或世界已经变化，拒绝判定结果"});
        }
        if let Ok((after, _)) = active_pet_addresses(&mut process) {
            if !after.contains(&address) {
                return json!({"ok": true, "state": "verified", "address": format!("0x{address:X}"), "message": "已通过游戏原生死亡与清理链移除宠物"});
            }
        }
        thread::sleep(Duration::from_millis(120));
    }
    json!({"ok": false, "state": "failed", "submitted": true, "rolled_back": false,
        "retry_safe": false, "error": "原生死亡回调已执行，但目标仍在活动宠物列表中，暂不可安全重试"})
}

#[cfg(test)]
#[path = "pets/tests.rs"]
mod external_tests;
