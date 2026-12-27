mod arrival;
pub(crate) mod reentry;
pub(super) use arrival::worker_serial;
pub(super) use reentry::compare_reentry;

use ctw_game::{dwarf_offsets, names, valid_runtime_pointer, Game};
use ctw_memory::LiveProcess;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const LEGACY_WAREHOUSE_VTABLE: u32 = 0xBBD258;
const CURRENT_WAREHOUSE_VTABLE: u32 = 0xC6C280;
// Steam 27501645 stores the main warehouse in the world's object vector.
// The previous vtable candidate was adjacent to the portaling strings and
// could select an unrelated heap object. Keep it only for cave-byte evidence.
const CURRENT_HOME_ID: &[u8] = b"home";
// The current loaded image exposes StartPortaling at this verified entry.
// It checks warehouse+0x328/+0x32A and consumes the inline state at +0x274.
const CURRENT_START_PORTALING_ENTRY_RVA: u32 = 0x586D50;
const CURRENT_START_PORTALING_PREFIX: &[u8] = &[0x55, 0x8B, 0xEC, 0x6A, 0xFF, 0x68];
const CURRENT_PERSONAL_TICK_RVA: u32 = 0x21A850;
const CURRENT_PERSONAL_TICK_PREFIX: &[u8] = &[0xD9, 0x41, 0x18, 0xC3, 0xCC];
const CURRENT_DWARF_UPDATE_SPAWNS_SECTION_OFFSET: u32 = 0xA85278;
const CURRENT_DWARF_ADD_SECTION_OFFSET: u32 = 0xB51BF4;
const CURRENT_DWARF_UPDATE_SECTION_OFFSET: u32 = 0xAF3300;
const CURRENT_DWARF_START_SECTION_OFFSET: u32 = 0x896A50;
const CURRENT_CAVE_VTABLE_PATCH_OFFSET: u32 = 1533;
// The relocation stores the rel32 operand at 1721. The E8 call opcode is at
// the preceding byte and must be included when validating or replacing it.
const CURRENT_CAVE_REQUEST_CALL_OFFSET: u32 = 1720;
const SPAWN_SUPPORTED_BUILD: u32 = ctw_memory::STEAM_27501645;
const WORKER_REQUEST: u32 = 0x380;
const WORKER_WAREHOUSE: u32 = 0x384;
const WORKER_GENDER: u32 = 0x388;
const WORKER_RESULT: u32 = 0x38C;
const WORKER_RETURN: u32 = 0x390;
const WORKER_CLASS: u32 = 0x3A0;
const CONTROLLER_OWNER: u32 = 0x1120;
const MAX_SKILLS: usize = ctw_game::skill_slots::MAX_SLOTS;

static CURRENT_DWARF_HOOK_SITES: [(&str, u32, &[u8]); 1] = [(
    "personal_tick",
    CURRENT_PERSONAL_TICK_RVA,
    CURRENT_PERSONAL_TICK_PREFIX,
)];

#[derive(Debug)]
struct SpawnController {
    pid: u32,
    base: u32,
    world: World,
    address: u32,
    owner: [u8; 16],
    pending: bool,
}

static CONTROLLER: Mutex<Option<SpawnController>> = Mutex::new(None);

/// 释放生成控制器在游戏进程中分配的 cave。
///
/// 生成操作结束后会恢复挂载点，但为了复用请求数据页，控制器本身会留在
/// 游戏进程里。应用退出时必须把这块内存释放掉，避免多次启动应用后在游戏
/// 进程中累积失效控制器。游戏已经退出时只清理本地记录即可。
pub(super) fn dispose_dwarf_spawn_controller_on_exit() {
    let Ok(mut slot) = CONTROLLER.lock() else {
        return;
    };
    let Some(controller) = slot.as_ref() else {
        return;
    };
    let Ok(process) = LiveProcess::attach(super::GAME_EXE) else {
        *slot = None;
        return;
    };
    if controller.pid != process.pid || controller.base != process.base {
        *slot = None;
        return;
    }
    let address = controller.address;
    let data = address + ctw_game::cave::DATA_OFFSET;
    let owner_matches = process
        .read_bytes(data + CONTROLLER_OWNER, controller.owner.len())
        .ok()
        .is_some_and(|bytes| bytes == controller.owner);
    if owner_matches {
        let _ = process.free(address);
    }
    *slot = None;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Gender {
    Male,
    Female,
}

impl Gender {
    fn from_input(input: &str) -> Result<Option<Self>, String> {
        match input.trim().to_ascii_lowercase().as_str() {
            "random" | "" | "随机" => Ok(None),
            "male" | "男" => Ok(Some(Self::Male)),
            "female" | "女" => Ok(Some(Self::Female)),
            _ => Err("性别选择无效".into()),
        }
    }

    fn code(self) -> u32 {
        match self {
            Self::Male => 1,
            Self::Female => 2,
        }
    }

    fn class(self) -> &'static str {
        match self {
            Self::Male => "worker",
            Self::Female => "worker_female",
        }
    }

    fn names(self) -> &'static [&'static str] {
        match self {
            Self::Male => &names::MALE_NAMES,
            Self::Female => &names::FEMALE_NAMES,
        }
    }
}

#[derive(Deserialize)]
pub(super) struct NameChoice {
    gender: String,
    index: usize,
}

#[derive(Clone, Deserialize)]
pub(super) struct SkillChoice {
    pub(super) id: String,
    #[serde(default = "default_skill_value")]
    pub(super) value: f64,
}

fn default_skill_value() -> f64 {
    10.0
}

#[derive(Clone)]
struct SpawnRequest {
    gender: Gender,
    name: Option<usize>,
    skills: Vec<SkillChoice>,
}

impl SpawnRequest {
    fn new(
        gender: Option<String>,
        name: Option<NameChoice>,
        mut skills: Vec<SkillChoice>,
        random: Gender,
    ) -> Result<Self, String> {
        let mut gender = Gender::from_input(gender.as_deref().unwrap_or("random"))?;
        let name = if let Some(name) = name {
            let pool = Gender::from_input(&name.gender)?.ok_or("请选择姓名所属的名字池")?;
            if gender.is_some_and(|selected| selected != pool) {
                return Err("所选姓名与性别不一致".into());
            }
            if name.index >= pool.names().len() {
                return Err("名字编号超出游戏名字池范围".into());
            }
            gender = Some(pool);
            Some(name.index)
        } else {
            None
        };
        let validated = crate::skill_slots::canonical(&skills)?;
        for (skill, checked) in skills.iter_mut().zip(validated) {
            skill.id = checked.id;
        }
        Ok(Self {
            gender: gender.unwrap_or(random),
            name,
            skills,
        })
    }
}

pub(super) fn candidate(name: NameChoice, skills: Vec<SkillChoice>) -> Result<Value, String> {
    let choice = SpawnRequest::new(None, Some(name), skills, Gender::Male)?;
    let index = choice.name.ok_or("请选择内置姓名")?;
    let entries = choice
        .skills
        .iter()
        .map(|s| json!({"id":s.id,"value":s.value}))
        .collect::<Vec<_>>();
    Ok(json!({"name":choice.gender.names()[index],"index":index,
        "gender":if choice.gender==Gender::Male {"男"} else {"女"},"skills":entries}))
}

fn read_word(process: &LiveProcess, address: u32) -> Result<u32, String> {
    let raw = process
        .read_bytes(address, 4)
        .map_err(|err| err.to_string())?;
    Ok(u32::from_le_bytes(
        raw.as_slice()
            .try_into()
            .map_err(|_| "运行时字段读取不完整")?,
    ))
}

fn write_word(process: &mut LiveProcess, address: u32, value: u32) -> Result<(), String> {
    process
        .write_bytes(address, &value.to_le_bytes())
        .map_err(|err| err.to_string())
}

fn resolve_start_portaling_entry(process: &LiveProcess) -> Result<u32, String> {
    let entry = process.base + CURRENT_START_PORTALING_ENTRY_RVA;
    let bytes = process
        .read_bytes(entry, CURRENT_START_PORTALING_PREFIX.len())
        .map_err(|err| format!("读取当前矮人生成入口失败：{err}"))?;
    if bytes != CURRENT_START_PORTALING_PREFIX {
        return Err("当前版本 StartPortaling 入口字节已变化，拒绝调用".into());
    }
    Ok(entry)
}

fn validate_current_dwarf_symbol_fragments(process: &LiveProcess) -> Result<(), String> {
    // These S_PUB32 values are section offsets. The .text section starts at
    // RVA 0x1000, so the adjusted RVAs are evidence locations only. The live
    // bytes are split-code fragments and are intentionally never called as
    // functions without a separately resolved prologue and signature.
    for (name, section_offset) in [
        ("UpdateSpawns", CURRENT_DWARF_UPDATE_SPAWNS_SECTION_OFFSET),
        ("Add", CURRENT_DWARF_ADD_SECTION_OFFSET),
        ("Update", CURRENT_DWARF_UPDATE_SECTION_OFFSET),
        ("Start", CURRENT_DWARF_START_SECTION_OFFSET),
    ] {
        let rva = section_offset + 0x1000;
        process
            .read_bytes(process.base + rva, 8)
            .map_err(|err| format!("PDB {name} 片段不可读：{err}"))?;
    }
    Ok(())
}

fn attach_supported() -> Result<LiveProcess, String> {
    let process =
        LiveProcess::attach(super::GAME_EXE).map_err(|err| format!("连接游戏失败：{err}"))?;
    native_write_gate(process.read_only_build())?;
    if process.read_only_build() == Some(ctw_memory::STEAM_27594712) {
        return Ok(process);
    }
    let _ = resolve_start_portaling_entry(&process)?;
    if process
        .read_bytes(
            process.base + CURRENT_PERSONAL_TICK_RVA,
            CURRENT_PERSONAL_TICK_PREFIX.len(),
        )
        .ok()
        .as_deref()
        != Some(CURRENT_PERSONAL_TICK_PREFIX)
    {
        return Err("当前版本个人 tick 挂载点与已验证字节不一致".into());
    }
    validate_current_dwarf_symbol_fragments(&process)?;
    Ok(process)
}

fn native_write_gate(read_only_build: Option<u32>) -> Result<(), String> {
    if !ctw_memory::supports_steam_write(read_only_build) {
        return Err(match read_only_build {
            Some(build) => format!("当前游戏版本 {build} 尚未开放矮人生成写入"),
            None => "无法确认游戏构建，已阻止矮人生成".to_owned(),
        });
    }
    if !matches!(
        read_only_build,
        Some(SPAWN_SUPPORTED_BUILD | ctw_memory::STEAM_27594712)
    ) {
        return Err("当前版本尚未接通矮人生成".into());
    }
    Ok(())
}

pub(super) fn options() -> Result<Value, String> {
    let mut process = attach_supported()?;
    let mut options = catalog_runtime(process.read_only_build());
    if process.read_only_build() == Some(ctw_memory::STEAM_27594712) {
        arrival::options(&mut process, &mut options)?;
    }
    Ok(options)
}

// These lists are static definitions. Reading them must never require
// an active world or imply that the running build supports creating units.
pub(super) fn catalog(only: bool) -> Value {
    catalog_response(only, "offline", None)
}

fn catalog_runtime(build: Option<u32>) -> Value {
    catalog_response(false, "verified", build)
}

fn catalog_response(only: bool, state: &str, build: Option<u32>) -> Value {
    let name_options = |list: &[&str]| {
        list.iter()
            .enumerate()
            .map(|(index, name)| json!({"index": index, "name": name}))
            .collect::<Vec<_>>()
    };
    let skills = crate::skill_slots::catalog();
    json!({
        "ok": true,
        "state": state,
        "catalog_only":only,
        "source":"embedded",
        "build": build,
        "generation_supported": !only && native_write_gate(build).is_ok(),
        "protocol": {
            "mode": if state == "offline" { "offline_catalog" } else { "runtime_capability" },
            "read_only": true,
            "requires_process": state != "offline",
            "supported_build": build.unwrap_or(SPAWN_SUPPORTED_BUILD),
            "supported_builds":[SPAWN_SUPPORTED_BUILD,ctw_memory::STEAM_27594712],
        },
        "note": "不指定名字或技能时，保留游戏原生的随机名称与随机个人技能。离线目录只提供可选项，不执行游戏写入。",
        "max_skills": MAX_SKILLS,
        "names": { "male": name_options(&names::MALE_NAMES), "female": name_options(&names::FEMALE_NAMES) },
        "skills": skills
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct World {
    address: u32,
    worker_manager: u32,
}

fn same_world(expected: World, current: World) -> bool {
    expected == current
}

fn controller_matches(
    controller: &SpawnController,
    pid: u32,
    base: u32,
    world: World,
    owner: &[u8],
) -> bool {
    controller.pid == pid
        && controller.base == base
        && controller.world == world
        && owner == controller.owner
}

fn expected_worker_count(before: usize) -> Result<usize, String> {
    before
        .checked_add(1)
        .ok_or_else(|| "生成前矮人数量已超出可核对范围".to_owned())
}

fn validate_worker_count_delta(before: usize, after: usize) -> Result<(), String> {
    let expected = expected_worker_count(before)?;
    // The native request is acknowledged before the new object is inserted
    // into the worker vector.  Keep polling while the count is unchanged, and
    // reject only an unrelated extra insertion.
    if after < before || after > expected {
        return Err(format!(
            "矮人数量变化无法归因于本次生成：生成前 {before}，生成后 {after}，允许范围 {before}～{expected}"
        ));
    }
    Ok(())
}

fn spawn_result_readback_matches(
    request: u32,
    result: u32,
    returned: u32,
    actual_gender: u32,
    actual_class: Option<&str>,
    expected: Gender,
) -> bool {
    request == 0
        && result == 1
        && returned == 1
        && gender_field_matches(actual_gender, expected)
        && actual_class == Some(expected.class())
}

fn pending_request_error(result: Result<u32, String>) -> &'static str {
    match result {
        Ok(1) => "上一条矮人生成请求已返回结果，但尚未完成对象核对，请先刷新矮人列表。",
        Ok(_) => "上一条矮人生成请求的结果还未确认，请核对游戏内的矮人列表。",
        Err(_) => "上一条矮人生成请求状态不可读，请先刷新游戏状态。",
    }
}

fn gender_field_matches(actual: u32, expected: Gender) -> bool {
    actual == expected.code()
}

fn request_metadata(
    published: bool,
    accepted: bool,
    cancelled: bool,
    pending: bool,
    success: bool,
) -> (&'static str, bool) {
    if success {
        ("completed", true)
    } else if pending || (published && accepted) || (published && !cancelled) {
        ("submitted_unconfirmed", false)
    } else if published {
        ("cancelled", true)
    } else {
        ("not_submitted", true)
    }
}

fn current_world(process: &LiveProcess) -> Result<World, String> {
    let layout = ctw_game::read_layout::ReadLayout::for_build(process.read_only_build());
    let address = read_word(process, process.base + layout.world)?;
    let worker_manager = read_word(process, process.base + layout.workers)?;
    if ![address, worker_manager]
        .iter()
        .all(|&pointer| valid_runtime_pointer(pointer as i32))
    {
        return Err("当前地图或矮人管理器尚未就绪".into());
    }
    Ok(World {
        address,
        worker_manager,
    })
}

impl World {
    fn check(self, process: &LiveProcess) -> Result<(), String> {
        let current = current_world(process)?;
        if !same_world(self, current) {
            return Err("游戏已切换地图，停止确认或配置矮人".into());
        }
        Ok(())
    }

    fn workers(self, process: &LiveProcess) -> Result<BTreeSet<u32>, String> {
        self.check(process)?;
        pointer_vector(
            process,
            self.worker_manager + dwarf_offsets::V1_VEC_START,
            256,
        )
    }
}

fn pointer_vector(process: &LiveProcess, header: u32, limit: u32) -> Result<BTreeSet<u32>, String> {
    let first = process
        .read_bytes(header, 8)
        .map_err(|err| err.to_string())?;
    let begin = u32::from_le_bytes(first[..4].try_into().unwrap());
    let end = u32::from_le_bytes(first[4..].try_into().unwrap());
    let span = end
        .checked_sub(begin)
        .filter(|span| span % 4 == 0 && span / 4 <= limit)
        .ok_or("游戏对象列表范围无效")?;
    if begin == 0 && end == 0 {
        return Ok(BTreeSet::new());
    }
    if !valid_runtime_pointer(begin as i32) || !valid_runtime_pointer(end as i32) {
        return Err("游戏对象列表暂不可读".into());
    }
    let entries = if span == 0 {
        Vec::new()
    } else {
        process
            .read_bytes(begin, span as usize)
            .map_err(|err| err.to_string())?
    };
    if process
        .read_bytes(header, 8)
        .map_err(|err| err.to_string())?
        != first
    {
        return Err("游戏对象列表正在变化".into());
    }
    Ok(entries
        .chunks_exact(4)
        .map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()))
        .filter(|&ptr| valid_runtime_pointer(ptr as i32))
        .collect())
}

fn find_warehouse(process: &LiveProcess, world: World) -> Result<u32, String> {
    world.check(process)?;
    if process.read_only_build() == Some(ctw_memory::STEAM_27501645) {
        let begin = read_word(process, world.address + 0x194)?;
        let end = read_word(process, world.address + 0x198)?;
        let span = end
            .checked_sub(begin)
            .filter(|span| *span % 4 == 0 && *span <= 20_000 * 4)
            .ok_or("当前世界对象列表范围无效")?;
        if span == 0 || !valid_runtime_pointer(begin as i32) {
            return Err("当前世界没有可确认的主仓库".into());
        }
        let objects = process
            .read_bytes(begin, span as usize)
            .map_err(|err| err.to_string())?;
        let mut matches = Vec::new();
        for chunk in objects.chunks_exact(4) {
            let object = u32::from_le_bytes(chunk.try_into().unwrap());
            if !valid_runtime_pointer(object as i32) {
                continue;
            }
            let Ok(raw) = process.read_bytes(object + 0x10, 32) else {
                continue;
            };
            let direct = raw.split(|byte| *byte == 0).next().unwrap_or(&[]);
            if direct == CURRENT_HOME_ID {
                matches.push(object);
            }
        }
        if process.read_bytes(begin, span as usize).ok().as_deref() != Some(objects.as_slice()) {
            return Err("当前世界对象列表正在变化，请刷新后重试".into());
        }
        return match matches.as_slice() {
            [warehouse] => Ok(*warehouse),
            [] => Err("当前世界没有可确认的主仓库".into()),
            _ => Err("当前世界有多个主仓库，请先恢复为唯一实例".into()),
        };
    }
    let expected_vtable = process.base
        + match process.read_only_build() {
            Some(ctw_memory::STEAM_27501645) => CURRENT_WAREHOUSE_VTABLE,
            _ => LEGACY_WAREHOUSE_VTABLE,
        };
    let mut warehouses = process
        .scan_u32(expected_vtable)
        .into_iter()
        .filter(|&address| {
            valid_runtime_pointer(address as i32)
                && read_word(process, address).ok() == Some(expected_vtable)
        });
    match (warehouses.next(), warehouses.next()) {
        (Some(address), None) => Ok(address),
        (None, _) => Err("当前世界没有可确认的主仓库".into()),
        _ => Err("当前世界有多个主仓库，请先恢复为唯一实例".into()),
    }
}

fn inline_class(raw: &[u8]) -> Option<&str> {
    if raw.len() != 24 {
        return None;
    }
    let length = u32::from_le_bytes(raw[16..20].try_into().ok()?) as usize;
    let capacity = u32::from_le_bytes(raw[20..24].try_into().ok()?);
    if capacity != 15 || length > 15 || raw[length] != 0 {
        return None;
    }
    std::str::from_utf8(&raw[..length]).ok()
}

fn inline_class_bytes(class: &str) -> Result<[u8; 24], String> {
    let bytes = class.as_bytes();
    if bytes.is_empty() || bytes.len() > 15 || bytes.contains(&0) {
        return Err("矮人类型字符串长度无效".into());
    }
    let mut result = [0u8; 24];
    result[..bytes.len()].copy_from_slice(bytes);
    result[bytes.len()] = 0;
    result[16..20].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
    result[20..24].copy_from_slice(&15u32.to_le_bytes());
    Ok(result)
}

fn write_inline_class(process: &mut LiveProcess, address: u32, class: &str) -> Result<(), String> {
    process
        .write_bytes(address, &inline_class_bytes(class)?)
        .map_err(|err| err.to_string())
}


/// Resident classes are independent of localized names and appearance.
/// Only reads the active roster. Long hero class names use the same checked
/// heap-string convention as other game-defined resource names.
pub(crate) fn resident_classes(
    p: &mut LiveProcess,
) -> Result<std::collections::BTreeMap<u32, (String, u32)>, String> {
    if p.read_only_build() != Some(ctw_memory::STEAM_27594712) {
        return Err("当前版本未验证英雄名册".into());
    }
    let world=current_world(p)?;
    let before=world.workers(p)?;
    let mut classes=std::collections::BTreeMap::new();
    let mut serials=BTreeSet::new();
    let base=p.base;
    let game=Game::new(p,base);
    for &worker in &before {
        let info=game.resident_class(worker).ok_or("居民类型不明确，请等地图加载完成后重试")?;
        if !serials.insert(info.1) || game.resident_class(worker).as_ref()!=Some(&info){
            return Err("居民编号或类型有变化，请重新读取".into());
        }
        classes.insert(worker,info);
    }
    if before!=world.workers(p)? {return Err("居民名单正在变化，请稍后重试".into())}
    Ok(classes)
}

fn new_worker(
    process: &LiveProcess,
    before: &BTreeSet<u32>,
    current: &BTreeSet<u32>,
    class: &str,
) -> Result<Option<u32>, String> {
    let mut matches = current.difference(before).copied().filter(|worker| {
        process
            .read_bytes(worker + 0x5C, 24)
            .ok()
            .and_then(|raw| inline_class(&raw).map(str::to_owned))
            .is_some_and(|actual| actual == class)
    });
    match (matches.next(), matches.next()) {
        (Some(worker), None) => Ok(Some(worker)),
        (None, _) => Ok(None),
        _ => Err("同时发现多个新增同类型矮人，无法确认本次生成对象".into()),
    }
}

fn warehouse_ready(process: &LiveProcess, warehouse: u32) -> Result<(), String> {
    let flags = process
        .read_bytes(warehouse + 0x328, 3)
        .map_err(|error| error.to_string())?;
    if flags[2] != 0 {
        return Err("主仓库已有正在处理的生成请求".into());
    }
    if flags[0] != 0 {
        let state = process
            .read_bytes(warehouse + 0x274, 24)
            .map_err(|error| error.to_string())?;
        if matches!(inline_class(&state), Some("portaling" | "portaling_biome")) {
            return Err("主仓库正在处理传送到达，请稍候".into());
        }
    }
    Ok(())
}

fn warehouse_pending(process: &LiveProcess, warehouse: u32) -> Result<u8, String> {
    process
        .read_bytes(warehouse + 0x32A, 1)
        .map(|bytes| bytes[0])
        .map_err(|error| format!("读取主仓库生成状态失败：{error}"))
}

fn patch_current_spawn_cave(
    process: &mut LiveProcess,
    cave: u32,
    warehouse: u32,
) -> Result<(), String> {
    let target = resolve_start_portaling_entry(process)?;
    let call_site = cave + CURRENT_CAVE_REQUEST_CALL_OFFSET;
    let vtable_immediate = cave + CURRENT_CAVE_VTABLE_PATCH_OFFSET;
    let current_type_tag = read_word(process, warehouse)
        .map_err(|error| format!("读取当前主仓库类型标记失败：{error}"))?;
    let _pause = process.suspend().map_err(|err| err.to_string())?;

    let old_call = process
        .read_bytes(call_site, 5)
        .map_err(|err| format!("读取矮人生成 cave 调度调用失败：{err}"))?;
    let old_vtable = process
        .read_bytes(vtable_immediate, 4)
        .map_err(|err| format!("读取矮人生成 cave 仓库类型失败：{err}"))?;
    if old_call.first().copied() != Some(0xE8) {
        return Err("矮人生成 cave 调度调用字节已变化，拒绝覆盖".into());
    }
    let expected_vtable = process.base + LEGACY_WAREHOUSE_VTABLE;
    if old_vtable.as_slice() != expected_vtable.to_le_bytes() {
        return Err("矮人生成 cave 仍不是预期旧布局，拒绝迁移".into());
    }

    let displacement = i64::from(target) - (i64::from(call_site) + 5);
    let displacement =
        i32::try_from(displacement).map_err(|_| "当前 StartPortaling 与 cave 超出相对调用范围")?;
    let mut new_call = vec![0xE8];
    new_call.extend_from_slice(&displacement.to_le_bytes());
    let new_vtable = current_type_tag.to_le_bytes();

    let write_ok = process.write_bytes(call_site, &new_call).is_ok()
        && process.write_bytes(vtable_immediate, &new_vtable).is_ok()
        && process.read_bytes(call_site, 5).ok() == Some(new_call.clone())
        && process.read_bytes(vtable_immediate, 4).ok() == Some(new_vtable.to_vec());
    if write_ok {
        return Ok(());
    }

    let restored = process.write_bytes(call_site, &old_call).is_ok()
        && process.write_bytes(vtable_immediate, &old_vtable).is_ok()
        && process.read_bytes(call_site, 5).ok() == Some(old_call)
        && process.read_bytes(vtable_immediate, 4).ok() == Some(old_vtable);
    if restored {
        Err("当前矮人生成 cave 迁移读回失败，已恢复原 cave 字节".into())
    } else {
        Err("当前矮人生成 cave 迁移失败，未确认 cave 字节已恢复".into())
    }
}

fn worker_class(process: &LiveProcess, worker: u32, gender: Gender) -> bool {
    process
        .read_bytes(worker + 0x5C, 24)
        .ok()
        .and_then(|raw| inline_class(&raw).map(str::to_owned))
        .is_some_and(|actual| actual == gender.class())
}

fn validate_worker(
    process: &LiveProcess,
    world: World,
    worker: u32,
    gender: Gender,
) -> Result<(), String> {
    if !world.workers(process)?.contains(&worker) || !worker_class(process, worker, gender) {
        return Err("新增矮人已经失效，请刷新列表".into());
    }
    Ok(())
}

fn unique_spawn_dwarf<'a>(
    dwarves: &'a [ctw_game::Dwarf],
    name: &str,
    gender: i32,
) -> Result<&'a ctw_game::Dwarf, String> {
    if name.trim().is_empty() {
        return Err("生成结果缺少居民姓名，无法建立重进复核记录".into());
    }
    let mut matches = dwarves
        .iter()
        .filter(|dwarf| dwarf.name == name && dwarf.gender == gender);
    let Some(dwarf) = matches.next() else {
        return Err(format!("当前名单中没有生成居民「{name}」"));
    };
    if matches.next().is_some() {
        return Err(format!(
            "当前名单有多位「{name}」，无法唯一建立重进复核记录"
        ));
    }
    Ok(dwarf)
}

fn skill_snapshot(skills: &[ctw_game::PersonalSkill]) -> Value {
    skills
        .iter()
        .map(|skill| json!({"id": skill.id, "value": f64::from(skill.value)}))
        .collect()
}

// The older build has no verified worker serial or progress layout.
fn legacy_spawn_target(process: &mut LiveProcess, world: World, worker: u32) -> Option<Value> {
    if process.read_only_build() != Some(SPAWN_SUPPORTED_BUILD) {
        return None;
    }
    world.check(process).ok()?;
    let save_key = super::structure_identity::current_save_key(process)?;
    let image = process.image_path();
    let mut game = Game::new(process, process.base);
    let dwarves = game.read_dwarves(image.as_deref()).ok()?;
    let dwarf = dwarves.iter().find(|dwarf| dwarf.address == worker)?;
    let dwarf = unique_spawn_dwarf(&dwarves, &dwarf.name, dwarf.gender).ok()?;
    let skills = game.read_personal_skills(worker).ok()?;
    world.check(process).ok()?;
    Some(json!({
        "kind": "dwarf_spawn",
        "save_key": save_key,
        "source_pid": process.pid,
        "source_base": process.base,
        "name": dwarf.name,
        "gender": dwarf.gender,
        "skills": skill_snapshot(&skills),
    }))
}

fn restore_skills(
    process: &mut LiveProcess,
    world: World,
    worker: u32,
    gender: Gender,
    original: &[ctw_game::PersonalSkill],
    nodes: &[(&str, u32)],
    data: u32,
) -> Result<(), String> {
    validate_worker(process, world, worker, gender)?;
    let base = process.base;
    let mut game = Game::new(process, base);
    let mut current = game.read_personal_skills(worker)?;

    // Remove every skill introduced by the failed configuration. Re-read
    // after each queue operation because the game compacts the vector.
    loop {
        let Some(index) = current
            .iter()
            .enumerate()
            .rev()
            .find(|(_, skill)| !original.iter().any(|old| old.id == skill.id))
            .map(|(index, _)| index)
        else {
            break;
        };
        if super::psk_queue(&mut game, data, worker, super::PSK_REMOVE, 0, index as i32)? != 1 {
            return Err("恢复失败配置时移除技能未被游戏确认".into());
        }
        current = game.read_personal_skills(worker)?;
    }

    // Restore existing values and add records that disappeared before the
    // failure. The final readback below verifies the complete original set.
    for old in original {
        if let Some(now) = current.iter().find(|skill| skill.id == old.id) {
            if (now.value - old.value).abs() > 0.05 {
                game.write_personal_skill(
                    worker,
                    &old.id,
                    old.value as f64,
                    Some(now.value as f64),
                )?;
            }
            continue;
        }
        let node = nodes
            .iter()
            .find(|(id, _)| *id == old.id)
            .ok_or_else(|| format!("恢复技能「{}」时未找到技能节点", old.id))?
            .1;
        if super::psk_queue(
            &mut game,
            data,
            worker,
            super::PSK_ADD,
            node,
            old.value.to_bits() as i32,
        )? != 1
        {
            return Err(format!("恢复技能「{}」未被游戏确认", old.id));
        }
        current = game.read_personal_skills(worker)?;
    }

    let restored = game.read_personal_skills(worker)?;
    if restored.len() != original.len()
        || original.iter().any(|old| {
            !restored
                .iter()
                .any(|now| now.id == old.id && (now.value - old.value).abs() <= 0.05)
        })
    {
        return Err("技能恢复读回与失败前快照不一致".into());
    }
    Ok(())
}

fn apply_options_inner(
    process: &mut LiveProcess,
    world: World,
    worker: u32,
    request: &SpawnRequest,
    nodes: &[(&str, u32)],
    data: u32,
) -> Result<(), String> {
    let base = process.base;
    if let Some(name) = request.name {
        let _pause = process.suspend().map_err(|err| err.to_string())?;
        validate_worker(process, world, worker, request.gender)?;
        let address = worker + dwarf_offsets::DWARF_NAME_INDEX;
        let previous = read_word(process, address)?;
        let wanted = name as u32;
        if write_word(process, address, wanted).is_err()
            || read_word(process, address).ok() != Some(wanted)
        {
            let restored = write_word(process, address, previous).is_ok()
                && read_word(process, address).ok() == Some(previous);
            return Err(if restored {
                "姓名读回失败，已恢复原名".into()
            } else {
                "姓名写入失败，暂未确认原名已恢复".into()
            });
        }
    }
    if request.skills.is_empty() {
        return Ok(());
    }
    let wanted = |id: &str| request.skills.iter().any(|skill| skill.id == id);
    validate_worker(process, world, worker, request.gender)?;
    let current = Game::new(process, base).read_personal_skills(worker)?;
    for (index, old) in current.iter().enumerate().rev() {
        if wanted(&old.id) {
            continue;
        }
        validate_worker(process, world, worker, request.gender)?;
        let mut game = Game::new(process, base);
        // Reverse order keeps smaller indices stable. Re-read the exact slot.
        let verified = game.read_personal_skills(worker)?;
        if !verified.get(index).is_some_and(|skill| skill.id == old.id) {
            return Err("技能槽已变化，请刷新矮人".into());
        }
        let result = super::psk_queue(&mut game, data, worker, super::PSK_REMOVE, 0, index as i32);
        if result != Ok(1) {
            return Err(result
                .err()
                .unwrap_or_else(|| format!("游戏未确认移除技能「{}」", old.id)));
        }
    }
    for skill in &request.skills {
        validate_worker(process, world, worker, request.gender)?;
        let mut game = Game::new(process, base);
        if let Some(existing) = game
            .read_personal_skills(worker)?
            .into_iter()
            .find(|existing| existing.id == skill.id)
        {
            let _pause = process.suspend().map_err(|err| err.to_string())?;
            validate_worker(process, world, worker, request.gender)?;
            Game::new(process, base).write_personal_skill(
                worker,
                &skill.id,
                skill.value,
                Some(f64::from(existing.value)),
            )?;
        } else {
            let node = nodes
                .iter()
                .find(|(id, _)| *id == skill.id)
                .ok_or("未找到技能节点")?
                .1;
            if super::psk_queue(
                &mut game,
                data,
                worker,
                super::PSK_ADD,
                node,
                (skill.value as f32).to_bits() as i32,
            )? != 1
            {
                return Err(format!("游戏未确认添加技能「{}」", skill.id));
            }
        }
    }
    validate_worker(process, world, worker, request.gender)?;
    let actual = Game::new(process, base).read_personal_skills(worker)?;
    if actual.len() != request.skills.len()
        || request.skills.iter().any(|skill| {
            !actual
                .iter()
                .any(|row| row.id == skill.id && (f64::from(row.value) - skill.value).abs() <= 0.05)
        })
    {
        return Err("技能槽读回与选择不一致".into());
    }
    Ok(())
}

fn apply_options(
    process: &mut LiveProcess,
    world: World,
    worker: u32,
    request: &SpawnRequest,
    nodes: &[(&str, u32)],
    data: u32,
) -> Result<(), String> {
    // Capture every field this operation may touch before the first write.
    // A generated resident must not be left half-configured after a later
    // name or skill write fails.
    validate_worker(process, world, worker, request.gender)?;
    let original_name = if request.name.is_some() {
        Some(read_word(
            process,
            worker + dwarf_offsets::DWARF_NAME_INDEX,
        )?)
    } else {
        None
    };
    let original_skills = if request.skills.is_empty() {
        None
    } else {
        Some(Game::new(process, process.base).read_personal_skills(worker)?)
    };

    match apply_options_inner(process, world, worker, request, nodes, data) {
        Ok(()) => Ok(()),
        Err(error) => {
            let mut rollback_errors = Vec::new();
            if let Some(skills) = original_skills.as_deref() {
                if let Err(rollback) =
                    restore_skills(process, world, worker, request.gender, skills, nodes, data)
                {
                    rollback_errors.push(rollback);
                }
            }
            if let Some(name) = original_name {
                let restored = (|| {
                    let _pause = process.suspend().map_err(|err| err.to_string())?;
                    validate_worker(process, world, worker, request.gender)?;
                    let address = worker + dwarf_offsets::DWARF_NAME_INDEX;
                    write_word(process, address, name)?;
                    if read_word(process, address) != Ok(name) {
                        return Err("姓名恢复读回不一致".to_string());
                    }
                    Ok::<(), String>(())
                })();
                if let Err(rollback) = restored {
                    rollback_errors.push(rollback);
                }
            }
            if rollback_errors.is_empty() {
                Err(format!("{error}，已恢复生成前配置"))
            } else {
                Err(format!(
                    "{error}，配置恢复失败：{}",
                    rollback_errors.join("；")
                ))
            }
        }
    }
}

fn cancel_unconsumed(process: &mut LiveProcess, data: u32) -> bool {
    let Ok(_pause) = process.suspend() else {
        return false;
    };
    // This handler clears request before loading the warehouse pointer.
    if read_word(process, data + WORKER_REQUEST) != Ok(1) {
        return false;
    }
    write_word(process, data + WORKER_WAREHOUSE, 0).is_ok()
        && write_word(process, data + WORKER_REQUEST, 0).is_ok()
        && read_word(process, data + WORKER_REQUEST) == Ok(0)
}

fn execute_spawn(process: &mut LiveProcess, request: SpawnRequest) -> Result<Value, String> {
    let _queue_lock = super::NATIVE_QUEUE_LOCK
        .lock()
        .map_err(|_| "游戏原生请求队列正在退出")?;
    let mut slot = CONTROLLER.lock().map_err(|_| "正在处理其它矮人生成操作")?;
    let world = current_world(process)?;
    let warehouse = find_warehouse(process, world)?;
    warehouse_ready(process, warehouse)?;
    let base = process.base;
    if !request.skills.is_empty() {
        return Err(
            "当前游戏版本在原生生成过程中写入个人技能可能导致崩溃。请先生成居民，再到居民列表选择该矮人并编辑技能槽".into(),
        );
    }
    let nodes = if request.skills.is_empty() {
        Vec::new()
    } else {
        if !process
            .read_bytes(base + super::PSK_ADD_RVA, super::PSK_ADD_PREFIX.len())
            .is_ok_and(|bytes| bytes == super::PSK_ADD_PREFIX)
        {
            return Err("当前游戏的个人技能入口未验证".into());
        }
        super::psk_resolve_nodes(&mut Game::new(process, base))?
    };
    if slot.as_ref().is_some_and(|owner| {
        let data = owner.address + ctw_game::cave::DATA_OFFSET;
        !process
            .read_bytes(data + CONTROLLER_OWNER, 16)
            .is_ok_and(|bytes| controller_matches(owner, process.pid, process.base, world, &bytes))
    }) {
        *slot = None;
    }
    if let Some(previous) = slot.as_ref().filter(|owner| owner.pending) {
        let data = previous.address + ctw_game::cave::DATA_OFFSET;
        return Err(pending_request_error(read_word(process, data + WORKER_RESULT)).into());
    }
    let installed = super::cave_install_sites(
        process,
        slot.as_ref().map(|s| s.address),
        &CURRENT_DWARF_HOOK_SITES,
    )?;
    let (cave, hooks) = installed;
    if let Err(error) = patch_current_spawn_cave(process, cave, warehouse) {
        let restored = super::detach_cave_sites(process, &hooks);
        return Err(if restored {
            error
        } else {
            format!("{error}，且未确认游戏挂载点已恢复")
        });
    }
    let data = cave + ctw_game::cave::DATA_OFFSET;
    let mut published = false;
    let mut accepted = false;
    let mut created = None;
    let mut reentry_target = None;
    let operation = (|| {
        if slot.is_none() {
            let owner = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|err| err.to_string())?
                .as_nanos()
                .to_le_bytes();
            process
                .write_bytes(data + CONTROLLER_OWNER, &owner)
                .map_err(|err| err.to_string())?;
            *slot = Some(SpawnController {
                pid: process.pid,
                base,
                world,
                address: cave,
                owner,
                pending: false,
            });
        }
        let before = {
            let _pause = process.suspend().map_err(|err| err.to_string())?;
            if find_warehouse(process, world)? != warehouse {
                return Err("主仓库已变化，请重新读取".to_string());
            }
            warehouse_ready(process, warehouse)?;
            let before = world.workers(process)?;
            for (offset, value) in [
                (WORKER_RESULT, u32::MAX),
                (WORKER_RETURN, u32::MAX),
                (WORKER_WAREHOUSE, warehouse),
                (WORKER_GENDER, request.gender.code()),
            ] {
                write_word(process, data + offset, value)?;
            }
            // StartPortaling 接收 const std::string&。控制器的数据区必须持有
            // 与游戏相同的 24 字节 MSVC 小字符串，空字符串会被游戏消费后
            // 直接拒绝，表现为仓库 pending 清零但没有新增 Worker。
            write_inline_class(process, data + WORKER_CLASS, request.gender.class())?;
            write_word(process, data + WORKER_REQUEST, 1)?;
            published = true;
            before
        };
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            world.check(process)?;
            if read_word(process, data + WORKER_RESULT)? == 1 {
                accepted = true;
                if let Some(cache) = slot.as_mut() {
                    // 结果到达只代表游戏接受了请求，直到新对象和配置都读回
                    // 前，仍然禁止再次提交，避免产生重复矮人。
                    cache.pending = true;
                }
                break;
            }
            if Instant::now() >= deadline {
                let cancelled = cancel_unconsumed(process, data);
                if let Some(cache) = slot.as_mut() {
                    cache.pending = !cancelled;
                }
                return Err(if cancelled {
                    "游戏还未消费生成请求，本次已取消。请恢复游戏运行后再试。".into()
                } else {
                    "游戏消费了生成请求，暂未确认仓库受理。请先刷新矮人列表。".into()
                });
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let request_flag = read_word(process, data + WORKER_REQUEST)?;
        let returned = read_word(process, data + WORKER_RETURN)?;
        if request_flag != 0 || read_word(process, data + WORKER_RESULT)? != 1 || returned != 1 {
            return Err("请求回读与已选择的矮人类型不一致，请刷新列表".into());
        }

        // RequestWorker only acknowledges the request first. The warehouse
        // completion path then clears +0x32A and registers the Worker in the
        // active vector. Match the previous implementation and wait for that
        // state transition before scanning, otherwise a slow game tick can
        // report a false failure even though the request was accepted.
        let pending_deadline = Instant::now() + Duration::from_secs(6);
        loop {
            world.check(process)?;
            if warehouse_pending(process, warehouse)? == 0 {
                break;
            }
            if Instant::now() >= pending_deadline {
                return Err(
                    "游戏已接受矮人生成请求，但主仓库仍在处理，请继续运行游戏后刷新列表".into(),
                );
            }
            std::thread::sleep(Duration::from_millis(30));
        }

        // The request buffer can still contain the previous inline class or
        // gender while the game is completing the warehouse update. Validate
        // those fields only after the state transition has finished. The new
        // Worker class is checked again below and is the authoritative result.
        let raw = process
            .read_bytes(data + WORKER_CLASS, 24)
            .map_err(|err| err.to_string())?;
        let actual_gender = read_word(process, data + WORKER_GENDER)?;
        if !spawn_result_readback_matches(
            request_flag,
            read_word(process, data + WORKER_RESULT)?,
            returned,
            actual_gender,
            inline_class(&raw),
            request.gender,
        ) {
            return Err("矮人生成结果与选择类型不一致，请刷新列表".into());
        }

        let deadline = Instant::now() + Duration::from_secs(8);
        let (worker, after_count) = loop {
            world.check(process)?;
            let current = world.workers(process)?;
            validate_worker_count_delta(before.len(), current.len())?;
            if let Some(worker) = new_worker(process, &before, &current, request.gender.class())? {
                break (worker, current.len());
            }
            if Instant::now() >= deadline {
                return Err("仓库已受理，暂未在矮人列表确认新增对象，请刷新列表".into());
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        created = Some(worker);

        // The native request is consumed once the new object is identified.
        // Configuration failures can then recover without permanently
        // blocking every later request on the controller's pending flag.
        if let Some(cache) = slot.as_mut() {
            cache.pending = false;
        }

        apply_options(process, world, worker, &request, &nodes, data)?;
        validate_worker(process, world, worker, request.gender)?;
        let name = Game::new(process, base)
            .read_dwarves(None)
            .ok()
            .and_then(|rows| rows.into_iter().find(|row| row.address == worker))
            .map(|row| row.name);
        reentry_target = legacy_spawn_target(process, world, worker);
        Ok::<Value, String>(json!({
            "ok": true, "created": true, "queued": true, "native_result": 1,
            "warehouse": format!("0x{warehouse:X}"), "address": format!("0x{worker:X}"),
            "before_count": before.len(), "after_count": after_count, "name": name,
        }))
    })();
    let mut cancelled = false;
    if published && !accepted && read_word(process, data + WORKER_REQUEST) == Ok(1) {
        cancelled = cancel_unconsumed(process, data);
        if let Some(cache) = slot.as_mut() {
            cache.pending = !cancelled;
        }
    }
    let restored = super::detach_cave_sites(process, &hooks);
    let mut result = operation.unwrap_or_else(|error| json!({
        "ok": false, "created": created.is_some(), "queued": accepted,
        "stage": if created.is_some() { "configure" } else if accepted { "register" } else { "request" },
        "error": error,
    }));
    result["restored_all"] = json!(restored);
    result["gender_code"] = json!(request.gender.code());
    if !restored {
        result["ok"] = json!(false);
        result["error"] = json!("未确认游戏更新入口已恢复，请先刷新游戏状态");
    }
    let success = result["ok"] == true;
    if success {
        reentry::record(&mut result, reentry_target.take(), None);
    }
    let pending = slot.as_ref().is_some_and(|owner| owner.pending);
    let (request_state, retry_safe) =
        request_metadata(published, accepted, cancelled, pending, success);
    result["request_state"] = json!(request_state);
    result["retry_safe"] = json!(retry_safe);
    Ok(result)
}

pub(super) fn spawn(
    gender: Option<String>,
    name: Option<NameChoice>,
    skills: Option<Vec<SkillChoice>>,
) -> Value {
    spawn_in_world(gender, name, skills, None)
}

pub(super) fn spawn_in_world(
    gender: Option<String>,
    name: Option<NameChoice>,
    skills: Option<Vec<SkillChoice>>,
    expected: Option<(u32, &str)>,
) -> Value {
    (|| -> Result<Value, String> {
        let mut process = attach_supported()?;
        let latest = process.read_only_build() == Some(ctw_memory::STEAM_27594712);
        let random = if latest
            && name.is_none()
            && Gender::from_input(gender.as_deref().unwrap_or(""))?.is_none()
            && current_world(&process)?
                .workers(&process)?
                .iter()
                .any(|w| worker_class(&process, *w, Gender::Female))
            && std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .subsec_micros()
                % 2
                != 0
        {
            Gender::Female
        } else {
            Gender::Male
        };
        let request = SpawnRequest::new(gender, name, skills.unwrap_or_default(), random)?;
        if latest {
            return arrival::spawn(&mut process, &request, expected);
        }
        if let Some((pid, token)) = expected {
            if process.pid != pid
                || crate::world_session::source(&mut process).as_deref() != Some(token)
            {
                return Err("当前存档已变化，请重新打开生成窗口".into());
            }
        }
        execute_spawn(&mut process, request)
    })()
    .unwrap_or_else(|error| json!({"ok":false,"error":error}))
}

pub(super) fn spawn_candidate(candidate: &Value) -> Value {
    let gender = match candidate["gender"].as_str() {
        Some("男") => "male",
        Some("女") => "female",
        _ => return json!({"ok": false, "error": "候选居民性别无效"}),
    };
    let index = match candidate["index"]
        .as_u64()
        .and_then(|value| usize::try_from(value).ok())
    {
        Some(value) => value,
        None => return json!({"ok": false, "error": "候选居民姓名编号无效"}),
    };
    let Some(raw_skills) = candidate["skills"].as_array() else {
        return json!({"ok": false, "error": "候选居民技能表无效"});
    };
    let mut skills = Vec::with_capacity(raw_skills.len());
    for raw in raw_skills {
        let Some(id) = raw["id"].as_str() else {
            return json!({"ok": false, "error": "候选居民技能标识无效"});
        };
        let Some(value) = raw["value"].as_f64() else {
            return json!({"ok": false, "error": "候选居民技能数值无效"});
        };
        skills.push(SkillChoice {
            id: id.to_owned(),
            value,
        });
    }
    spawn(
        Some(gender.to_owned()),
        Some(NameChoice {
            gender: gender.to_owned(),
            index,
        }),
        Some(skills),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "需要正在运行的 Steam 27501645 世界，仅用于现场回归"]
    fn current_steam_spawn_cave_resolves_and_restores_without_submitting() {
        let mut process = LiveProcess::attach(super::super::GAME_EXE).unwrap();
        assert_eq!(process.read_only_build(), Some(ctw_memory::STEAM_27501645));
        let world = current_world(&process).unwrap();
        let warehouse = find_warehouse(&process, world).unwrap();
        assert!(valid_runtime_pointer(warehouse as i32));
        let entry = resolve_start_portaling_entry(&process).unwrap();
        assert!(entry >= process.base);

        let (cave, hooks) =
            super::super::cave_install_sites(&mut process, None, &CURRENT_DWARF_HOOK_SITES)
                .unwrap();
        let migrated = patch_current_spawn_cave(&mut process, cave, warehouse);
        if let Err(error) = &migrated {
            assert!(super::super::detach_cave_sites(&mut process, &hooks));
            assert!(process.free(cave).is_ok());
            panic!("当前矮人生成 cave 迁移失败：{error}");
        }
        assert!(super::super::detach_cave_sites(&mut process, &hooks));
        assert!(process.free(cave).is_ok());
    }

    #[test]
    #[ignore = "需要正在运行的存档世界，仅用于现场读取生成目录"]
    fn current_steam_spawn_options_are_available() {
        let result = super::options().unwrap();
        eprintln!(
            "SPAWN_OPTIONS build={} count={} ready_note={} names={}/{} token={}",
            result["build"],
            result["resident_count"],
            result["ready_note"],
            result["names"]["male"].as_array().unwrap().len(),
            result["names"]["female"].as_array().unwrap().len(),
            result["world_session"]
        );
        assert_eq!(result["ok"], true);
        assert_eq!(result["generation_supported"], true);
    }

    #[test]
    #[ignore = "需要正在运行的 Steam 27501645 世界，仅用于现场读取连接权限"]
    fn current_steam_connection_status_reports_writable_generation() {
        let status = super::super::connection_status();
        eprintln!(
            "live connection status: connected={} writable={} build={:?}",
            status.connected, status.writable, status.build
        );
        assert!(status.connected);
        assert!(status.writable);
        assert_eq!(status.build, Some(ctw_memory::STEAM_27501645));
    }

    #[test]
    #[ignore = "需要正在运行的 Steam 27501645 世界，会新增 1 名居民"]
    fn current_steam_spawn_submits_once_and_confirms_new_worker() {
        let process = LiveProcess::attach(super::super::GAME_EXE).unwrap();
        assert_eq!(process.read_only_build(), Some(ctw_memory::STEAM_27501645));
        let before = current_world(&process).unwrap().workers(&process).unwrap();
        let result = super::spawn(None, None, None);
        eprintln!("live dwarf spawn: {result}");
        assert_eq!(result["ok"], true, "{}", result["error"]);
        assert_eq!(result["request_state"], "completed");
        assert_eq!(result["retry_safe"], true);
        let after_process = LiveProcess::attach(super::super::GAME_EXE).unwrap();
        let after = current_world(&after_process)
            .unwrap()
            .workers(&after_process)
            .unwrap();
        assert_eq!(after.len(), before.len() + 1);
        assert_eq!(result["after_count"].as_u64(), Some(after.len() as u64));
    }

    #[test]
    #[ignore = "需要正在运行的 Steam 27501645 世界，会新增 1 名带技能居民"]
    fn current_steam_spawn_with_skill_uses_live_definition_table() {
        let process = LiveProcess::attach(super::super::GAME_EXE).unwrap();
        assert_eq!(process.read_only_build(), Some(ctw_memory::STEAM_27501645));
        let before = current_world(&process).unwrap().workers(&process).unwrap();
        let result = super::spawn(
            Some("male".into()),
            None,
            Some(vec![SkillChoice {
                id: "logger".into(),
                value: 10.0,
            }]),
        );
        eprintln!("live dwarf spawn with skill: {result}");
        assert_eq!(result["ok"], true, "{}", result["error"]);
        let after_process = LiveProcess::attach(super::super::GAME_EXE).unwrap();
        let after = current_world(&after_process)
            .unwrap()
            .workers(&after_process)
            .unwrap();
        assert_eq!(after.len(), before.len() + 1);
    }

    #[test]
    fn embedded_options_preserve_name_indices_and_skill_ids() {
        let view = catalog(true);
        assert_eq!(view["catalog_only"], true);
        assert_eq!(view["source"], "embedded");
        assert_eq!(view["max_skills"], MAX_SKILLS);
        for (group, table) in [
            ("male", &names::MALE_NAMES[..]),
            ("female", &names::FEMALE_NAMES[..]),
        ] {
            let rows = view["names"][group].as_array().unwrap();
            assert_eq!(rows.len(), table.len());
            for (i, name) in table.iter().enumerate() {
                assert_eq!(rows[i]["index"], i);
                assert_eq!(rows[i]["name"], *name);
            }
        }
        let skills = view["skills"].as_array().unwrap();
        assert_eq!(skills.len(), super::super::PSK_ORDER.len());
        for (row, id) in skills.iter().zip(super::super::PSK_ORDER) {
            assert_eq!(row["id"], id);
            assert!(!row["name"].as_str().unwrap().is_empty());
        }
    }

    #[test]
    fn catalog_is_an_offline_read_only_definition() {
        let view = catalog(false);
        assert_eq!(view["ok"], true);
        assert_eq!(view["state"], "offline");
        assert_eq!(view["source"], "embedded");
        assert_eq!(view["catalog_only"], false);
        assert_eq!(view["protocol"]["mode"], "offline_catalog");
        assert_eq!(view["protocol"]["read_only"], true);
        assert_eq!(view["protocol"]["requires_process"], false);
        assert_eq!(view["protocol"]["supported_build"], SPAWN_SUPPORTED_BUILD);
        assert_eq!(view["generation_supported"], false);
        assert!(view["names"]["male"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty()));
        assert!(view["names"]["female"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty()));
        assert!(view["skills"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty()));
    }

    #[test]
    fn spawn_request_validates_name_gender_and_index() {
        let male_index = 0;
        let request = SpawnRequest::new(
            Some("male".into()),
            Some(NameChoice {
                gender: "男".into(),
                index: male_index,
            }),
            Vec::new(),
            Gender::Female,
        )
        .unwrap();
        assert_eq!(request.gender, Gender::Male);
        assert_eq!(request.name, Some(male_index));

        assert!(SpawnRequest::new(
            Some("male".into()),
            Some(NameChoice {
                gender: "female".into(),
                index: 0,
            }),
            Vec::new(),
            Gender::Male,
        )
        .is_err());
        assert!(SpawnRequest::new(
            None,
            Some(NameChoice {
                gender: "random".into(),
                index: 0,
            }),
            Vec::new(),
            Gender::Male,
        )
        .is_err());
        assert!(SpawnRequest::new(
            Some("female".into()),
            Some(NameChoice {
                gender: "female".into(),
                index: names::FEMALE_NAMES.len(),
            }),
            Vec::new(),
            Gender::Male,
        )
        .is_err());
    }

    #[test]
    fn spawn_request_normalizes_skills_and_rejects_duplicates_or_invalid_values() {
        let request = SpawnRequest::new(
            None,
            None,
            vec![SkillChoice {
                id: "  MINER ".into(),
                value: 25.5,
            }],
            Gender::Male,
        )
        .unwrap();
        assert_eq!(request.skills[0].id, "miner");
        assert_eq!(request.skills[0].value, 25.5);

        let duplicate = vec![
            SkillChoice {
                id: "miner".into(),
                value: 10.0,
            },
            SkillChoice {
                id: " MINER ".into(),
                value: 20.0,
            },
        ];
        assert!(SpawnRequest::new(None, None, duplicate, Gender::Male).is_err());

        for value in [f64::NAN, f64::INFINITY, -0.01, 100_000.01] {
            assert!(SpawnRequest::new(
                None,
                None,
                vec![SkillChoice {
                    id: "miner".into(),
                    value,
                }],
                Gender::Male,
            )
            .is_err());
        }
        assert!(SpawnRequest::new(
            None,
            None,
            (0..=MAX_SKILLS)
                .map(|index| SkillChoice {
                    id: super::super::PSK_ORDER[index].into(),
                    value: 10.0,
                })
                .collect(),
            Gender::Male,
        )
        .is_err());
    }

    #[test]
    fn spawn_reentry_identity_requires_one_name_and_gender_match() {
        let dwarf = ctw_game::Dwarf {
            hero: None,
            max_satiety: 10.,
            index: 3,
            address: 0x10000,
            name: "新居民".into(),
            gender: 1,
            x: 0.0,
            y: 0.0,
            hp: None,
            max_hp: None,
            satiety: None,
        };
        assert!(unique_spawn_dwarf(&[dwarf.clone()], "新居民", 1).is_ok());
        assert!(unique_spawn_dwarf(&[dwarf.clone(), dwarf.clone()], "新居民", 1).is_err());
        assert!(unique_spawn_dwarf(&[dwarf], "新居民", 2).is_err());
    }

    #[test]
    fn spawn_reentry_skill_snapshot_rejects_duplicates_and_tolerates_float_rounding() {
        let expected = json!([
            {"id": "miner", "value": 25.0},
            {"id": "builder", "value": 10.0}
        ]);
        let actual = vec![
            ctw_game::PersonalSkill {
                id: "MINER".into(),
                title: "矿工".into(),
                value: 25.04,
                record: 0,
            },
            ctw_game::PersonalSkill {
                id: "builder".into(),
                title: "建筑师".into(),
                value: 10.0,
                record: 1,
            },
        ];
        let resident = |skills: Value| json!({"name":"新居民","gender":1,"skills":skills});
        let compare = |expected: &Value, actual: &[ctw_game::PersonalSkill]| {
            reentry::details(
                &resident(expected.clone()),
                &resident(skill_snapshot(actual)),
            )
            .map(|rows| rows.iter().all(|r| r["matched"] == true))
        };
        assert!(compare(&expected, &actual).unwrap());

        let duplicate = json!([
            {"id": "miner", "value": 25.0},
            {"id": "miner", "value": 26.0}
        ]);
        assert!(compare(&duplicate, &actual).is_err());

        let missing = vec![ctw_game::PersonalSkill {
            id: "miner".into(),
            title: "矿工".into(),
            value: 25.0,
            record: 0,
        }];
        assert!(!compare(&expected, &missing).unwrap());
    }

    #[test]
    fn session_and_controller_identity_reject_stale_requests_offline() {
        let current = World {
            address: 0x10000,
            worker_manager: 0x20000,
        };
        assert!(same_world(current, current));
        assert!(!same_world(
            current,
            World {
                worker_manager: 0x30000,
                ..current
            }
        ));
        assert!(!same_world(
            current,
            World {
                address: 0x40000,
                ..current
            }
        ));

        let controller = SpawnController {
            pid: 123,
            base: 0x400000,
            world: World {
                address: 0x10000,
                worker_manager: 0x20000,
            },
            address: 0x500000,
            owner: [7; 16],
            pending: false,
        };
        let world = controller.world;
        assert!(controller_matches(
            &controller,
            123,
            0x400000,
            world,
            &[7; 16]
        ));
        assert!(!controller_matches(
            &controller,
            124,
            0x400000,
            world,
            &[7; 16]
        ));
        assert!(!controller_matches(
            &controller,
            123,
            0x500000,
            world,
            &[7; 16]
        ));
        assert!(!controller_matches(
            &controller,
            123,
            0x400000,
            World {
                worker_manager: 0x30000,
                ..world
            },
            &[7; 16]
        ));
        assert!(!controller_matches(
            &controller,
            123,
            0x400000,
            world,
            &[8; 16]
        ));
    }

    #[test]
    fn read_only_build_is_blocked_inside_spawn_module() {
        assert!(native_write_gate(Some(SPAWN_SUPPORTED_BUILD)).is_ok());
        assert!(native_write_gate(Some(ctw_memory::STEAM_27594712)).is_ok());
        assert_eq!(
            catalog_runtime(Some(ctw_memory::STEAM_27594712))["generation_supported"],
            true
        );
        let error = native_write_gate(Some(ctw_memory::STEAM_27408575)).unwrap_err();
        assert!(error.contains("27408575"));
        assert!(error.contains("尚未开放"));
        let unknown = native_write_gate(Some(1234)).unwrap_err();
        assert!(unknown.contains("尚未开放"));
        assert!(native_write_gate(None).is_err());
    }

    #[test]
    fn pending_request_always_blocks_duplicate_submission() {
        assert!(pending_request_error(Ok(1)).contains("已返回结果"));
        assert!(pending_request_error(Ok(0)).contains("还未确认"));
        assert!(pending_request_error(Err("read failed".into())).contains("状态不可读"));
    }

    #[test]
    fn gender_field_must_match_the_selected_gender() {
        assert!(gender_field_matches(1, Gender::Male));
        assert!(gender_field_matches(2, Gender::Female));
        assert!(!gender_field_matches(2, Gender::Male));
        assert!(!gender_field_matches(0, Gender::Female));
    }

    #[test]
    fn request_metadata_exposes_retry_safety() {
        assert_eq!(
            request_metadata(false, false, false, false, false),
            ("not_submitted", true)
        );
        assert_eq!(
            request_metadata(true, false, true, false, false),
            ("cancelled", true)
        );
        assert_eq!(
            request_metadata(true, true, false, true, false),
            ("submitted_unconfirmed", false)
        );
        assert_eq!(
            request_metadata(true, true, false, false, true),
            ("completed", true)
        );
    }

    #[test]
    fn worker_count_must_increase_by_exactly_one() {
        assert_eq!(expected_worker_count(0).unwrap(), 1);
        assert!(validate_worker_count_delta(4, 5).is_ok());
        assert!(validate_worker_count_delta(4, 4).is_ok());
        assert!(validate_worker_count_delta(4, 3).is_err());
        assert!(validate_worker_count_delta(4, 6).is_err());
        assert!(expected_worker_count(usize::MAX).is_err());
    }

    #[test]
    fn spawn_result_readback_requires_consumed_request_and_matching_fields() {
        assert!(spawn_result_readback_matches(
            0,
            1,
            1,
            Gender::Male.code(),
            Some("worker"),
            Gender::Male,
        ));
        assert!(!spawn_result_readback_matches(
            1,
            1,
            1,
            Gender::Male.code(),
            Some("worker"),
            Gender::Male,
        ));
        assert!(!spawn_result_readback_matches(
            0,
            1,
            1,
            Gender::Female.code(),
            Some("worker"),
            Gender::Male,
        ));
        assert!(!spawn_result_readback_matches(
            0,
            1,
            1,
            Gender::Male.code(),
            Some("worker_female"),
            Gender::Male,
        ));
    }

    #[test]
    fn worker_class_uses_msvc_inline_string_layout() {
        let raw = inline_class_bytes("worker_female").unwrap();
        assert_eq!(inline_class(&raw), Some("worker_female"));
        assert_eq!(u32::from_le_bytes(raw[16..20].try_into().unwrap()), 13);
        assert_eq!(u32::from_le_bytes(raw[20..24].try_into().unwrap()), 15);
    }

    #[test]
    fn worker_class_rejects_long_or_empty_values() {
        assert!(inline_class_bytes("").is_err());
        assert!(inline_class_bytes("abcdefghijklmnop").is_err());
    }

    #[test]
    fn worker_class_rejects_non_inline_or_truncated_runtime_strings() {
        let mut raw = inline_class_bytes("worker").unwrap();
        raw[20..24].copy_from_slice(&16u32.to_le_bytes());
        assert_eq!(inline_class(&raw), None);

        let mut truncated = inline_class_bytes("worker").unwrap();
        truncated[16..20].copy_from_slice(&7u32.to_le_bytes());
        truncated[7] = b'x';
        assert_eq!(inline_class(&truncated), None);
    }
}
