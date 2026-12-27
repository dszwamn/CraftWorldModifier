// 桌面外壳和 IPC 命令。兼容性检查分别报告实时读取和原生调用的支持范围。
// Steam 27313933 和 27408575 仅支持读取当前世界，不沿用旧版的写入能力。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backpack_read;
mod clock_session;
mod copy_output;
mod dwarf_alias;
mod dwarf_details;
mod dwarf_review;
mod dwarf_spawn;
mod dwarf_training;
mod enhancements;
mod equipment_resources;
mod folder_picker;
mod gold_session;
mod hidden_catalog;
mod active_profile;
mod history_review;
mod inventory_copy;
mod live_quests;
mod local_data;
mod magic_collect;
mod magic_copy;
mod mana_session;
mod map_copy;
mod map_pins;
mod map_session;
mod map_edit;
mod map_labels;
mod map_textures;
mod object_layout;
mod object_review;
mod pandora_file;
mod pandora_queue;
mod pandora_timer;
mod pets;
#[cfg(windows)]
mod single_instance;
mod population_plan;
mod portal_activation;
mod portal_director;
mod portal_duration;
mod portal_objects;
mod portal_room;
mod portal_terrain;
mod procurement;
mod quests;
mod rate_copy;
mod recipe_files;
mod recipe_growth;
mod skill_slots;
mod slot_storage;
#[cfg(windows)]
mod reports;
mod resident_plan;
mod resource_catalog;
mod room_history;
mod room_templates;
#[cfg(test)]
mod rule_trial;
mod runtime_checks;
mod save_map;
mod save_project;
mod save_quests;
mod save_snapshots;
mod save_structures;
mod save_tables;
mod play_record;
mod resident_edits;
mod saved_chronicle;
mod saved_drops;
mod scene_review;
mod shop_copy;
mod special_entities;
mod stock_session;
mod structure_identity;
mod structure_native;
mod structure_sites;
mod tech_catalog;
mod tech_session;
#[cfg(test)]
mod test_saves;
mod timer_session;
mod translations;
mod updates;
mod visibility_session;
mod vital_session;
mod wave_catalog;
#[cfg(windows)]
mod webview_runtime;
mod world_activity;
mod world_objects;
mod world_components;
mod world_effects;
mod world_session;
mod xml_bundle;
mod xml_copy;
mod xp_control;
mod xp_session;

use serde::Serialize;

/// The same user-facing catalog is embedded in the interface by build.ps1.
const PLAYER_FEATURES: &str = include_str!("../../player-features.json");

#[cfg(test)]
const FEATURES_JSON: &str = include_str!("data/features.json");

const GAME_EXE: &str = "CraftWorld.exe";

/// 物品英文 ID → 中文名。来自项目根目录的 `item_translations.txt`（3066 条）。
/// 编译期内嵌，exe 自包含，不依赖运行目录。
const ITEM_TRANSLATIONS: &str = include_str!("data/item_translations.txt");

fn embedded_catalogs() -> &'static serde_json::Value {
    static DATA: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("data/embedded_catalogs.json"))
            .unwrap_or(serde_json::Value::Null)
    })
}

/// 历史方法和本版可用范围分别取自 PROGRESS.md 和功能取舍清单。
/// 本版说明用于查询和导出，不能改变运行权限。
#[cfg(test)]
const PORT_STATUS: &str = include_str!("data/port_status.json");

/// `get_port_status` —— 71 个功能组的接入状态。
#[cfg(test)]
fn get_port_status() -> serde_json::Value {
    match serde_json::from_str::<serde_json::Value>(PORT_STATUS) {
        Ok(value) => value,
        Err(error) => {
            serde_json::json!({"ok": false, "error": format!("端口状态表解析失败: {error}")})
        }
    }
}

fn item_name_map() -> &'static std::collections::HashMap<String, String> {
    static MAP: std::sync::OnceLock<std::collections::HashMap<String, String>> =
        std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = std::collections::HashMap::new();
        // The supplemental file is maintained separately from build.ps1's generated copy.
        for line in ITEM_TRANSLATIONS
            .lines()
            .chain(include_str!("data/item_labels_zh.txt").lines())
        {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                map.insert(key.trim().to_lowercase(), value.trim().to_string());
            }
        }
        map
    })
}

/// Merge embedded names, the current game's localized resource files and
/// user overrides so every item-related view uses the same display name.
fn item_display_names(config: &serde_json::Value) -> std::collections::HashMap<String, String> {
    item_display_names_in(local_data::file_root().as_deref(), config)
}

fn item_display_names_in(
    root: Option<&std::path::Path>,
    config: &serde_json::Value,
) -> std::collections::HashMap<String, String> {
    let mut names = item_name_map().clone();
    names.extend(resource_catalog::localized_names(root));
    names.extend(translations::custom(config));
    names
}

#[derive(Serialize)]
struct AppInfo {
    name: &'static str,
    version: &'static str,
    profile: &'static str,
    commands: Vec<&'static str>,
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        name: env!("CARGO_PKG_NAME"),
        version: env!("CARGO_PKG_VERSION"),
        profile: if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        commands: vec![
            "app_info",
            "connection_status",
            "read_gold",
        ],
    }
}

#[derive(Serialize)]
struct ConnectionStatus {
    connected: bool,
    play_records: bool,
    reason: String,
    issue: &'static str,
    world_session: Option<String>,
    pid: Option<u32>,
    writable: bool,
    build: Option<u32>,
    read_only_build: Option<u32>,
    base: Option<u32>,
    module: Option<String>,
}

fn connection_failure(reason: &str) -> &'static str {
    if reason.starts_with("未找到进程") {
        "not_running"
    } else if reason.contains("主模块基址") {
        "module_pending"
    } else if reason.contains("拒绝访问") || reason.contains("(os error 5)") {
        "permission"
    } else if reason.contains("OpenProcess") {
        "process_open"
    } else {
        "attach_failed"
    }
}

#[tauri::command(async)]
fn connection_status() -> ConnectionStatus {
    match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(mut process) => {
            let path = process.image_path();
            let base = process.base;
            let readable = base != 0;
            let build = process.read_only_build();
            let writable = ctw_memory::supports_steam_write(build);
            if let Some(exe) = path.as_deref().filter(|_| readable) {
                local_data::remember_running(std::path::Path::new(exe));
            }
            // A running process may be at the main menu or switching saves.
            // Only the small world header is read here, never the tile array.
            let (issue, reason, world_session) = if !readable {
                ("module_pending", "主模块尚未就绪".to_string(), None)
            } else if !ctw_memory::supports_steam_read(build) {
                ("unrecognized", "未识别当前正在运行的游戏版本".to_string(), None)
            } else {
                match map_dimensions(&mut process, base) {
                    Ok(dims) if map_source_unchanged(&mut process, base, dims) => (
                        if writable { "" } else { "read_only" },
                        format!("已连接 · PID {}", process.pid),
                        Some(world_session::identity(process.pid, base, dims)),
                    ),
                    Ok(_) => ("world_pending", "正在切换世界".to_string(), None),
                    Err(e) => {
                        let issue = if e.contains("未读取到世界") || e.contains("没有载入")
                            || e.contains("未加载") || e.contains("已变化") {
                            "world_pending"
                        } else {
                            "world_unavailable"
                        };
                        (issue, e, None)
                    }
                }
            };
            ConnectionStatus {
                connected: readable,
                play_records: readable,
                issue, reason, world_session,
                pid: Some(process.pid),
                writable,
                build,
                read_only_build: build,
                base: Some(base),
                module: path.map(|p| p.rsplit('\\').next().unwrap_or(&p).to_string()),
            }
        }
        Err(error) => {
            let reason = error.to_string();
            ConnectionStatus {
                connected: false,
                play_records: false,
                issue: connection_failure(&reason),
                reason,
                world_session: None,
                pid: None,
                writable: false,
                build: None,
                read_only_build: None,
                base: None,
                module: None,
            }
        }
    }
}

#[test]
fn attach_failures_report_the_observed_cause() {
    assert_eq!(connection_failure("未找到进程 CraftWorld.exe"), "not_running");
    assert_eq!(connection_failure("PID 1 存在，但读不到主模块基址"), "module_pending");
    assert_eq!(connection_failure("OpenProcess 失败：Access is denied. (os error 5)"), "permission");
    assert_eq!(connection_failure("OpenProcess 失败 (os error 87)"), "process_open");
    assert_eq!(connection_failure("快照失败"), "attach_failed");
}

/// 预热进程缓存：启动时跑一次 attach，让 `module_base` 的快照结果进缓存。
///
/// 那次快照对 WOW64 目标约 2 秒 —— 提前付掉，用户第一次翻页就不用等。
#[tauri::command]
fn warm_up_process_cache() -> serde_json::Value {
    match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(process) => serde_json::json!({
            "ok": true,
            "pid": process.pid,
            "base": format!("0x{:X}", process.base),
        }),
        Err(error) => serde_json::json!({
            "ok": false,
            "error": format!("{error}"),
        }),
    }
}

#[derive(Serialize)]
struct GoldReading {
    ok: bool,
    world_session: Option<String>,
    value: Option<u32>,
    layout: Option<String>,
    base: Option<u32>,
    pid: Option<u32>,
    error: Option<String>,
    /// 读失败时说明卡在哪一步，方便和 Python 对照。
    detail: String,
}

/// `read_gold` —— 第一条真正读游戏内存的命令。
///
/// 返回 `ok:false` 而不是 `value:0`：0 是合法的金币数，不能当哨兵。
#[tauri::command(async)]
fn read_gold() -> GoldReading {
    gold_session::snapshot(read_gold_raw, |r| (r.world_session.as_deref(), r.value)).0
}

fn read_gold_raw() -> GoldReading {
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(process) => process,
        Err(error) => {
            return GoldReading {
                ok: false,
                world_session: None,
                value: None,
                layout: None,
                base: None,
                pid: None,
                error: Some(error.to_string()),
                detail: "附加进程失败".to_string(),
            }
        }
    };

    let base = process.base;
    let pid = process.pid;
    let image = process.image_path();
    let world = world_session::source(&mut process);
    let mut game = ctw_game::Game::new(&mut process, base);
    let value = game.read_gold(image.as_deref());
    let layout = match game.layout.v2 {
        Some(_) if game.reads.steam.is_some() => game.reads.steam.map(|id| {
            if ctw_memory::supports_steam_write(Some(id)) {
                format!("Steam {id} · 可编辑")
            } else {
                format!("Steam {id} · 只读")
            }
        }),
        Some(true) => Some("v2".to_string()),
        Some(false) => Some("v1".to_string()),
        None => None,
    };

    GoldReading {
        ok: value.is_some(),
        world_session: world.filter(|id| world_session::source(&mut process).as_ref() == Some(id)),
        value,
        layout,
        base: Some(base),
        pid: Some(pid),
        error: None,
        detail: if value.is_some() {
            "读取成功".to_string()
        } else {
            "指针链在某一环断了（管理器/对象/字段读不到）".to_string()
        },
    }
}

#[cfg(test)]
#[derive(Serialize)]
struct CapabilitySummary {
    groups: usize,
    features: usize,
    methods: usize,
    removed: Vec<String>,
    by_page: Vec<(String, usize)>,
}

#[cfg(test)]
fn capability_summary() -> Result<CapabilitySummary, String> {
    let parsed: serde_json::Value =
        serde_json::from_str(FEATURES_JSON).map_err(|e| format!("功能清单解析失败: {e}"))?;

    let features = parsed
        .get("features")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "功能清单缺少 features".to_string())?;

    let mut methods: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut groups: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut by_page: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();

    for feature in features {
        if let Some(group) = feature.get("group").and_then(|v| v.as_str()) {
            groups.insert(group.to_string());
        }
        if let Some(page) = feature.get("page").and_then(|v| v.as_str()) {
            *by_page.entry(page.to_string()).or_insert(0) += 1;
        }
        if let Some(list) = feature.get("methods").and_then(|v| v.as_array()) {
            for method in list {
                if let Some(name) = method.as_str() {
                    methods.insert(name.to_string());
                }
            }
        }
    }

    let removed = parsed
        .get("meta")
        .and_then(|m| m.get("removed_after_definition"))
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();

    Ok(CapabilitySummary {
        groups: groups.len(),
        features: features.len(),
        methods: methods.len(),
        removed,
        by_page: by_page.into_iter().collect(),
    })
}

/// 用已验证的 `ctw-structure` 跑一遍固定样本。
#[tauri::command]
fn structure_selftest() -> Result<serde_json::Value, String> {
    let records = serde_json::json!([
        {
            "record_index": 0, "col": 100, "row": 80, "width": 4, "height": 3,
            "native_anchor_col": 100, "native_anchor_row": 80,
            "mask": ["1111", "1111", "1111"],
            "mask_source": "placement-readback", "mask_confidence": "exact"
        },
        {
            "record_index": 1, "col": 200, "row": 120, "width": 2, "height": 2,
            "native_anchor_col": 200, "native_anchor_row": 120
        }
    ]);
    let objects = serde_json::json!([
        {"id": "portal", "name": "传送门", "col": 101, "row": 81},
        {"id": "warehouse", "name": "仓库", "col": 102, "row": 82}
    ]);

    let record_list = records.as_array().cloned().unwrap_or_default();
    let object_list = objects.as_array().cloned().unwrap_or_default();

    let (items, empty) = ctw_structure::display_regions(&record_list, &object_list, &[])
        .map_err(|e| e.to_string())?;

    let first = items.first().cloned().unwrap_or(serde_json::Value::Null);
    Ok(serde_json::json!({
        "records": record_list.len(),
        "objects": object_list.len(),
        "items": items.len(),
        "empty": empty.len(),
        "first": {
            "name": first.get("name"),
            "occupancy_state": first.get("occupancy_state"),
            "can_delete": first.get("can_delete"),
            "occupied_cells": first.get("occupied_cells"),
        },
    }))
}

/// 时间/速度对象地址的会话缓存：(pid, daytime, game)。
/// 虚表扫描约 350ms，两个对象一次扫完并缓存，不能每次刷新都扫。
type TimeCache = Option<(u32, Option<u32>, Option<u32>)>;
type ClockCache = Option<(String, TimeCache)>;
static TIME_CACHE: std::sync::Mutex<ClockCache> = std::sync::Mutex::new(None);

#[derive(Debug, Clone, Copy, PartialEq, Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct TimeBounds {
    day_end: f32,
    sunset_mid: f32,
    night_begin: f32,
    night_end: f32,
    sunrise_mid: f32,
    cycle: f32,
}

#[derive(Serialize)]
struct TimeReading {
    ok: bool,
    world_session: Option<String>,
    pid: Option<u32>,
    day_count: Option<u32>,
    current: Option<f32>,
    cycle: Option<f32>,
    phase: Option<String>,
    bounds: Option<TimeBounds>,
    /// 玩家设定速度（+0x158）
    speed: Option<f32>,
    /// 当前生效速度（+0x148，帧缓存）
    active_speed: Option<f32>,
    error: Option<String>,
}

fn time_error(reason: impl Into<String>) -> TimeReading {
    TimeReading {
        ok: false,
        world_session: None,
        pid: None,
        day_count: None,
        current: None,
        cycle: None,
        phase: None,
        bounds: None,
        speed: None,
        active_speed: None,
        error: Some(reason.into()),
    }
}

/// 先核对本局缓存。本版从已登记组件中选取唯一的昼夜时钟。
fn locate_time_objects(process: &mut ctw_memory::LiveProcess) -> (Option<u32>, Option<u32>) {
    let pid = process.pid;
    let base = process.base;

    let world = world_session::source(process);
    let cached = TIME_CACHE.lock().ok().and_then(|cache| {
        cache
            .as_ref()
            .filter(|(id, _)| Some(id) == world.as_ref())
            .and_then(|(_, c)| *c)
    });
    let layout = ctw_game::read_layout::ReadLayout::for_build(process.read_only_build());
    // Recognized read-only builds can still have an unverified layout. The
    // layout module uses a high sentinel for those fields. Never pass that
    // sentinel to scan_u32, which would enumerate the entire game heap and
    // make the desktop window appear frozen.
    if layout.steam.is_some() && layout.daytime >= 0x7000_0000 {
        return (None, None);
    }
    let (daytime, speed) = runtime_checks::cached_time_sources(process, base, pid, cached);
    let daytime = daytime.or_else(|| {
        if layout.steam == Some(ctw_memory::STEAM_27594712) {
            return world.as_ref().and_then(|_| world_components::clock(process, base));
        }
        let candidates = process.scan_u32(base.wrapping_add(layout.daytime));
        let game = ctw_game::Game::new(process, base);
        candidates
            .into_iter()
            .find(|address| game.read_time_state(*address).is_some())
    });
    let game_address = if layout.steam.is_some() {
        speed
    } else {
        speed.or_else(|| {
            let candidates =
                process.scan_u32(base.wrapping_add(ctw_game::game_offsets::V1_GAME_VTABLE_RVA));
            let game = ctw_game::Game::new(process, base);
            candidates
                .into_iter()
                .find(|address| game.read_game_speed(*address).is_some())
        })
    };

    if let Ok(mut cache) = TIME_CACHE.lock() {
        *cache = world.map(|id| (id, Some((pid, daytime, game_address))));
    }
    (daytime, game_address)
}

/// `get_game_time_state` —— 当前昼夜时刻、相位与全局速度。
#[tauri::command(async)]
fn read_time() -> TimeReading {
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(process) => process,
        Err(error) => return time_error(format!("附加失败: {error}")),
    };
    // Never enter the heap scan while the current Steam build still has no
    // verified DayTime vtable. Returning a settled error keeps the shared IPC
    // queue usable for the other overview reads.
    let layout = ctw_game::read_layout::ReadLayout::for_build(process.read_only_build());
    if layout.steam.is_some() && layout.daytime >= 0x7000_0000 {
        return time_error("当前版本的游戏时间入口尚未确认");
    }
    let world = world_session::source(&mut process);
    let mut result = read_time_from(&mut process);
    result.world_session =
        world.filter(|id| world_session::source(&mut process).as_ref() == Some(id));
    result
}

fn read_time_from(process: &mut ctw_memory::LiveProcess) -> TimeReading {
    let pid = process.pid;
    let base = process.base;
    let (daytime, game_address) = locate_time_objects(process);
    let Some(address) = daytime else {
        return time_error("未找到游戏时间对象（可能还没进入地图）");
    };
    let game = ctw_game::Game::new(process, base);
    let speed = game_address.and_then(|a| game.read_game_speed(a));
    match game.read_time_state(address) {
        Some(state) => clock_session::reading(pid, None, &state, speed),
        None => time_error("时间对象读取校验失败"),
    }
}

/// F009 only accepts a target on the day and cycle the user reviewed.
#[tauri::command(async, rename_all = "snake_case")]
fn write_time(
    pid: u32,
    world_session: String,
    expected_day: u32,
    expected_bounds: TimeBounds,
    seconds: f32,
) -> TimeReading {
    clock_session::apply(
        pid,
        world_session,
        clock_session::Request::Time {
            day: expected_day,
            bounds: expected_bounds,
            seconds,
        },
    )
    .unwrap_or_else(time_error)
}

/// Changes only the selected speed. A paused world stays paused.
#[tauri::command(async, rename_all = "snake_case")]
fn write_speed(
    pid: u32,
    world_session: String,
    expected_speed: f32,
    expected_paused: bool,
    speed: f32,
) -> TimeReading {
    clock_session::apply(
        pid,
        world_session,
        clock_session::Request::Speed {
            expected: expected_speed,
            paused: expected_paused,
            speed,
        },
    )
    .unwrap_or_else(time_error)
}

// All four timer controls are bound to the loaded world.
const LOCK_KINDS: [&str; 4] = ["countdown", "game_time", "game_speed", "pandora"];
const LOCK_INTERVAL_MS: u64 = 350;

fn lock_range(kind: &str) -> Option<(f32, f32)> {
    Some(match kind {
        "countdown" => (0.0, f32::MAX),
        "game_time" => (0.0, 36000.0),
        "game_speed" => (
            ctw_game::game_offsets::MIN_SPEED,
            ctw_game::game_offsets::MAX_SPEED,
        ),
        "pandora" => (0.1, 604800.0),
        _ => return None,
    })
}

/// The process and map are checked for every step, including the first one.
fn apply_lock_target(
    process: &mut ctw_memory::LiveProcess,
    world: &world_session::World,
    kind: &str,
    target: f32,
) -> Result<(), String> {
    let base = process.base;
    match kind {
        "countdown" => {
            let image = process.image_path();
            let mut game = ctw_game::Game::new(process, base);
            let value = game
                .read_timer_seconds(image.as_deref())
                .ok_or("红门倒计时不可读")?;
            if game.layout.v2 != Some(false) || value <= 0.0 || value > target + 0.05 {
                return Err("倒计时已结束、重置或布局不匹配，锁定已停止".into());
            }
            if (value - target).abs() <= 0.001 {
                return Ok(());
            }
            world.check(process)?;
            ctw_game::Game::new(process, base)
                .write_timer_seconds(target)
                .map(|_| ())
                .ok_or_else(|| "红门倒计时写入未确认".into())
        }
        "game_time" | "game_speed" => clock_session::hold(process, world, kind, target),
        _ => Err("未知计时类型".into()),
    }
}

/// Session state and version eligibility only. This never scans for generators.
#[tauri::command(async)]
fn get_timer_locks() -> serde_json::Value {
    let (world, pandora_supported) = timer_session::context();
    let mut locks = serde_json::Map::new();
    for kind in LOCK_KINDS {
        locks.insert(kind.into(), timer_session::status(kind, world.as_ref()));
    }
    let quick = gold_session::quick_target(world.as_ref());
    locks.insert(
        "gold".to_string(),
        serde_json::json!({"enabled":quick.is_some(),"target":quick}),
    );
    locks.insert("xp".into(), xp_session::status(world.as_ref()));
    let (current, maximum, reserve) = mana_session::status(world.as_ref());
    locks.insert("mana".into(), current);
    locks.insert("mana_max".into(), maximum);
    serde_json::json!({
        "ok":true, "locks":locks, "pandora_supported":pandora_supported, "mana_reserve":reserve,
        "pid":world.as_ref().map(|w|w.pid), "world_session":world.as_ref().map(|w|&w.token)
    })
}

#[tauri::command(async, rename_all = "snake_case")]
fn set_timer_lock(
    pid: u32,
    world_session: String,
    kind: String,
    enabled: bool,
    target: Option<f32>,
) -> serde_json::Value {
    world_session::World::new(pid, world_session)
        .and_then(|owner| timer_session::set(owner, kind, enabled, target))
        .unwrap_or_else(|error| serde_json::json!({"ok":false,"error":error}))
}

/// ── 本地配置 ─────────────────────────────────────────────────────────────
///
/// 位置与 Python 版一致：`%LOCALAPPDATA%\CraftWorldModifier\config\user_data.json`。
/// 这个文件里有 22 个键是用户已经配好的，写回时必须**只改自己那一块**，
/// 其余原样保留，且用「临时文件 + 改名」保证不会写坏。
fn config_path() -> Option<std::path::PathBuf> {
    #[cfg(test)]
    if let Some(dir) = reports::TEST_REPORT_DIR.get() {
        return Some(dir.join("config").join("user_data.json"));
    }
    let base = std::env::var("LOCALAPPDATA").ok()?;
    Some(
        std::path::PathBuf::from(base)
            .join("CraftWorldModifier")
            .join("config")
            .join("user_data.json"),
    )
}

/// 读配置。解析失败时返回 `{}` —— 只用于**只读**场景。
fn read_config() -> serde_json::Value {
    config_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

/// 写之前用这个读：文件存在但解析不了就报错，**绝不拿空对象覆盖**。
///
/// 这个文件里有用户配好的二十多个键（分类、翻译、标记、方案…），
/// 一旦解析失败又照写，等于把配置清空。
fn read_config_for_write() -> Result<serde_json::Value, String> {
    let path = config_path().ok_or_else(|| "找不到 LOCALAPPDATA".to_string())?;
    if !path.exists() {
        return Ok(serde_json::json!({}));
    }
    let text = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
    serde_json::from_str(&text).map_err(|error| format!("配置文件解析失败，已拒绝覆盖：{error}"))
}

fn write_config(value: &serde_json::Value) -> Result<(), String> {
    let path = config_path().ok_or_else(|| "找不到 LOCALAPPDATA".to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    }
    let temp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
    std::fs::write(&temp, text).map_err(|error| error.to_string())?;
    std::fs::rename(&temp, &path).map_err(|error| error.to_string())?;
    Ok(())
}

const GOLD_ECONOMY_MAX: i64 = 2_000_000_000;

#[derive(Serialize, serde::Deserialize, Clone, Debug)]
struct GoldRule {
    mode: String,
    floor: Option<i64>,
    ceiling: Option<i64>,
    fixed: Option<i64>,
}

fn clean_gold_rule(
    mode: &str,
    floor: Option<i64>,
    ceiling: Option<i64>,
    fixed: Option<i64>,
) -> Result<GoldRule, String> {
    let (mode, floor, fixed) = match mode.to_ascii_lowercase().as_str() {
        "floor" if floor.is_some() => ("floor", floor, None),
        "fixed" if fixed.is_some() => ("fixed", None, fixed),
        _ => return Err("规则模式无效或未设置金币目标".into()),
    };
    let ceiling = if mode == "floor" { ceiling } else { None };
    let target = floor.or(fixed).ok_or("缺少金币目标")?;
    if !(0..=GOLD_ECONOMY_MAX).contains(&target)
        || ceiling.is_some_and(|high| !(target..=GOLD_ECONOMY_MAX).contains(&high))
    {
        return Err("金币需为 0 到 20 亿的整数，上限不能低于目标".into());
    }
    Ok(GoldRule {
        mode: mode.to_string(),
        floor,
        ceiling,
        fixed,
    })
}

/// 按规则算一次目标值：低于保底补到保底，高于上限压到上限，固定档直接写固定值。
fn gold_target(rule: &GoldRule, current: u32) -> Option<u32> {
    let current = current as i64;
    let target = match rule.mode.as_str() {
        "fixed" => rule.fixed?,
        _ => {
            let floor = rule.floor?;
            if current < floor {
                floor
            } else if let Some(ceiling) = rule.ceiling {
                if current > ceiling {
                    ceiling
                } else {
                    return None;
                }
            } else {
                return None;
            }
        }
    };
    (target != current).then_some(target.max(0) as u32)
}

/// `get_gold_economy_state` —— 当前金币、规则、预设与内置档位。
#[tauri::command(async)]
fn get_gold_economy_state() -> serde_json::Value {
    let (gold, rule, _) =
        gold_session::snapshot(read_gold_raw, |r| (r.world_session.as_deref(), r.value));
    let config = match read_config_for_write() {
        Ok(config)
            if config.is_object()
                && config
                    .get("gold_economy_presets")
                    .is_none_or(|v| v.is_object()) =>
        {
            config
        }
        Ok(_) => return serde_json::json!({"ok":false,"error":"金币预设格式异常"}),
        Err(error) => return serde_json::json!({"ok":false,"error":error}),
    };
    let presets = config
        .get("gold_economy_presets")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));
    serde_json::json!({
        "ok": true,
        "pid": gold.pid,
        "current": gold.value,
        "world_session": gold.world_session,
        "rule": rule,
        "presets": presets,
        "builtins": {
            "生存档": {"mode": "floor", "floor": 5000, "ceiling": null, "fixed": null},
            "建造档": {"mode": "floor", "floor": 100000, "ceiling": null, "fixed": null},
            "测试档": {"mode": "fixed", "floor": null, "ceiling": null, "fixed": 999999}
        }
    })
}

fn validate_gold_preset(value: &serde_json::Value) -> Result<(), String> {
    let rule: GoldRule = serde_json::from_value(value.clone()).map_err(|_| "金币预设格式异常")?;
    if !matches!(rule.mode.as_str(), "fixed" | "floor")
        || (rule.mode == "fixed" && rule.floor.is_some())
        || (rule.mode == "floor" && rule.fixed.is_some())
        || rule
            .ceiling
            .is_some_and(|n| !(0..=GOLD_ECONOMY_MAX).contains(&n))
    {
        return Err("金币预设包含无效的模式或数值".into());
    }
    clean_gold_rule(&rule.mode, rule.floor, rule.ceiling, rule.fixed).map(|_| ())
}

fn store_gold_preset(
    config: &mut serde_json::Value,
    name: &str,
    rule: serde_json::Value,
    remove: Option<&str>,
) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 40 || name.chars().any(char::is_control) {
        return Err("预设名称需为 1 到 40 个可见字符".into());
    }
    validate_gold_preset(&rule)?;
    let presets = config
        .as_object_mut()
        .ok_or("配置格式异常")?
        .entry("gold_economy_presets")
        .or_insert_with(|| serde_json::json!({}))
        .as_object_mut()
        .ok_or("金币预设格式异常")?;
    if presets.contains_key(name) {
        return Err("预设名称已存在，请换一个名称".into());
    }
    if let Some(from) = remove {
        if presets.get(from) != Some(&rule) {
            return Err("原预设不存在或内容已变化".into());
        }
        presets.remove(from);
    }
    presets.insert(name.into(), rule);
    Ok(name.to_owned())
}

fn change_gold_preset(
    target: &str,
    source: Option<(&str, bool)>,
    rule: Option<GoldRule>,
) -> serde_json::Value {
    use serde_json::json;
    static PRESET_FILE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let result = (|| -> Result<_, String> {
        let _guard = PRESET_FILE.lock().map_err(|_| "预设状态异常")?;
        let mut config = read_config_for_write()?;
        let (value, remove) = match source {
            Some((from, rename)) => {
                let value = config["gold_economy_presets"]
                    .get(from)
                    .filter(|v| v.is_object())
                    .ok_or("原预设不存在或格式异常")?;
                (value.clone(), rename.then_some(from))
            }
            None => (json!(rule.ok_or("未提供规则")?), None),
        };
        let name = store_gold_preset(&mut config, target, value.clone(), remove)?;
        write_config(&config)?;
        Ok(json!({"ok":true,"name":name,"rule":value}))
    })();
    result.unwrap_or_else(|error| json!({"ok":false,"error":error}))
}

#[tauri::command]
fn save_gold_economy_preset(
    name: String,
    mode: String,
    floor: Option<i64>,
    ceiling: Option<i64>,
    fixed: Option<i64>,
) -> serde_json::Value {
    match clean_gold_rule(&mode, floor, ceiling, fixed) {
        Ok(rule) => change_gold_preset(&name, None, Some(rule)),
        Err(error) => serde_json::json!({"ok":false,"error":error}),
    }
}

#[cfg(test)]
mod gold_preset_tests {
    use super::{clean_gold_rule, store_gold_preset};
    use serde_json::json;

    #[test]
    fn preserve_other_settings_and_reject_conflicts() {
        let mut config = json!({"unrelated":42});
        let rule = json!(clean_gold_rule("floor", Some(0), Some(900), None).unwrap());
        store_gold_preset(&mut config, " 甲 ", rule.clone(), None).unwrap();
        store_gold_preset(&mut config, "乙", rule.clone(), None).unwrap();
        let before = config.clone();
        for bad in [" ", "乙", "甲", &"田".repeat(41)] {
            assert!(store_gold_preset(&mut config, bad, rule.clone(), Some("甲")).is_err());
            assert_eq!(before, config);
        }
        store_gold_preset(&mut config, "丙", rule.clone(), Some("甲")).unwrap();
        assert_eq!(
            config,
            json!({"unrelated":42,"gold_economy_presets":{"乙":rule,"丙":rule}})
        );
        let mut damaged = json!({"gold_economy_presets":[]});
        assert!(store_gold_preset(&mut damaged, "新", rule, None).is_err());
        assert_eq!(damaged, json!({"gold_economy_presets":[]}));
    }

    #[test]
    fn quick_and_gold_command_round_trip() {
        use std::fs;
        if let Some(base) = std::env::var_os("CTW_PRESET_TEMP") {
            let root = std::path::PathBuf::from(base);
            let file = super::config_path().unwrap();
            assert!(file.starts_with(&root) && root.starts_with(std::env::temp_dir()));
            assert_eq!(fs::read(root.join("marker")).unwrap(), b"presets");
            assert!(!file.exists());
            super::write_config(&json!({"unrelated":123})).unwrap();
            let save =
                |id: &str, qty| super::save_item_quick_setting(id.into(), qty, true, "木头".into());
            assert_eq!(save("wood", Some(0))["ok"], true);
            let original = fs::read(&file).unwrap();
            for invalid in [None, Some(-1), Some(100000)] {
                assert_eq!(save("wood", invalid)["ok"], false);
            }
            assert_eq!(save("WOOD", Some(1))["ok"], false);
            assert_eq!(fs::read(&file).unwrap(), original);
            let gold = super::save_gold_economy_preset(
                "甲".into(),
                "floor".into(),
                Some(0),
                Some(200),
                None,
            );
            assert_eq!(gold["ok"], true);
            assert_eq!(
                super::copy_gold_economy_preset("甲".into(), "乙".into())["ok"],
                true
            );
            assert_eq!(
                super::rename_gold_economy_preset("乙".into(), "甲".into())["ok"],
                false
            );
            assert_eq!(
                super::rename_gold_economy_preset("乙".into(), "丙".into())["ok"],
                true
            );
            let data = super::read_config_for_write().unwrap();
            assert_eq!(
                data["gold_economy_presets"],
                json!({"甲":gold["rule"],"丙":gold["rule"]})
            );
            assert_eq!(
                data["item_quick_settings"]["wood"],
                json!({"qty":0,"lock":true,"title":"木头"})
            );
            assert_eq!(super::remove_item_quick_setting("wood".into())["ok"], true);
            let data = super::read_config_for_write().unwrap();
            assert_eq!(data["item_quick_settings"], json!({}));
            assert_eq!(data["unrelated"], 123);
            for corrupt in [
                json!({}),
                json!({"mode":"fixed","fixed":"50"}),
                json!({"mode":"floor","floor":100,"ceiling":99}),
                json!({"mode":"floor","floor":-1}),
                json!({"mode":"fixed","fixed":2000000001_i64}),
                json!({"mode":"fixed","fixed":5,"floor":1}),
            ] {
                let mut damaged = data.clone();
                damaged["gold_economy_presets"]["损坏"] = corrupt;
                super::write_config(&damaged).unwrap();
                let bytes = fs::read(&file).unwrap();
                assert_eq!(
                    super::copy_gold_economy_preset("损坏".into(), "新".into())["ok"],
                    false
                );
                assert_eq!(
                    super::rename_gold_economy_preset("损坏".into(), "新".into())["ok"],
                    false
                );
                assert_eq!(fs::read(&file).unwrap(), bytes);
            }
            fs::write(&file, b"{").unwrap();
            assert_eq!(save("new", Some(5))["ok"], false);
            assert_eq!(
                super::copy_gold_economy_preset("甲".into(), "丁".into())["ok"],
                false
            );
            assert_eq!(fs::read(&file).unwrap(), b"{");
            fs::write(root.join("passed"), b"ok").unwrap();
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("marker"), b"presets").unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .env("LOCALAPPDATA", dir.path())
            .env("CTW_PRESET_TEMP", dir.path())
            .args([
                "--exact",
                "gold_preset_tests::quick_and_gold_command_round_trip",
            ])
            .status()
            .unwrap();
        assert!(status.success() && dir.path().join("passed").is_file());
    }

    #[test]
    fn validate_mode_and_bounds() {
        assert!(clean_gold_rule("fixed", None, None, Some(0)).is_ok());
        assert!(clean_gold_rule("typo", Some(1), None, None).is_err());
        for cap in [-1, 99, 2_000_000_001] {
            assert!(clean_gold_rule("floor", Some(100), Some(cap), None).is_err());
        }
    }
}

#[tauri::command]
fn rename_gold_economy_preset(from: String, to: String) -> serde_json::Value {
    change_gold_preset(&to, Some((&from, true)), None)
}

#[tauri::command]
fn copy_gold_economy_preset(from: String, to: String) -> serde_json::Value {
    change_gold_preset(&to, Some((&from, false)), None)
}

/// `set_gold_economy_rule` —— 启用时先按规则写一次，成功后再起后台循环。
#[tauri::command(rename_all = "snake_case")]
fn set_gold_economy_rule(
    pid: u32,
    world_session: String,
    enabled: bool,
    mode: String,
    floor: Option<i64>,
    ceiling: Option<i64>,
    fixed: Option<i64>,
) -> serde_json::Value {
    enabled
        .then(|| clean_gold_rule(&mode, floor, ceiling, fixed))
        .transpose()
        .and_then(|rule| gold_session::set_rule(pid, world_session, rule, false, enabled))
        .unwrap_or_else(|error| serde_json::json!({"ok": false, "error": error}))
}

#[tauri::command(async, rename_all = "snake_case")]
fn read_dwarf_skills(address: String) -> serde_json::Value {
    dwarf_details::by_address(&address, skill_slots::details)
}

#[tauri::command(async, rename_all = "snake_case")]
fn save_dwarf_personal_skill_slots(
    address: String,
    owner: resident_edits::Owner,
    expected: Vec<dwarf_spawn::SkillChoice>,
    skills: Vec<dwarf_spawn::SkillChoice>,
    revision: String,
) -> serde_json::Value {
    resident_edits::personal_slots(owner, address, expected, skills, revision)
}

/// 仅调整已存在的个人技能。确认时重新核对世界和名单。
#[tauri::command(async, rename_all = "snake_case")]
fn save_dwarf_skills(
    address: String,
    skills: Vec<serde_json::Value>,
    owner: resident_edits::Owner,
) -> serde_json::Value {
    resident_edits::skills(owner, address, skills)
}

#[derive(Serialize)]
struct EquipRow {
    key: String,
    title: String,
    /// -1 表示空槽
    value: i32,
}

fn parse_address(address: &str) -> Result<u32, String> {
    let raw = address.trim_start_matches("0x").trim_start_matches("0X");
    let value = u32::from_str_radix(raw, 16).map_err(|_| "矮人地址无效".to_string())?;
    if !ctw_game::valid_runtime_pointer(value as i32) {
        return Err("矮人地址不在合法范围".to_string());
    }
    Ok(value)
}

/// `get_dwarf_equipment_catalog`：物品编号 → 装备名与可装备分类。
#[tauri::command(async, rename_all = "snake_case")]
fn get_dwarf_equipment_catalog() -> serde_json::Value {
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(process) => process,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("附加失败: {error}")})
        }
    };
    equipment_catalog_for(&mut process)
}

fn equipment_catalog_for(process: &mut ctw_memory::LiveProcess) -> serde_json::Value {
    let pid = process.pid;
    let read_only = !ctw_memory::supports_steam_write(process.read_only_build());
    let base = process.base;
    let image = process.image_path();
    let root = image
        .as_deref()
        .and_then(|path| std::path::Path::new(path).parent())
        .map(|path| path.to_path_buf());

    let classes = root
        .as_deref()
        .map(equipment_resources::load_classes)
        .unwrap_or_default();
    if classes.is_empty() {
        return serde_json::json!({"ok": false, "error": "未读取到游戏装备定义"});
    }

    let mut game = ctw_game::Game::new(process, base);
    let items = match game.read_items(image.as_deref()) {
        Ok(items) => items,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    group_equipment(
        pid,
        read_only,
        &classes,
        items
            .iter()
            .map(|item| (item.index, item.name_en.as_str(), Some(item.qty))),
    )
}

fn group_equipment<'a>(
    pid: u32,
    read_only: bool,
    classes: &std::collections::HashMap<String, String>,
    items: impl ExactSizeIterator<Item = (i32, &'a str, Option<i32>)>,
) -> serde_json::Value {
    let item_count = items.len();
    let config = read_config();
    let names = item_display_names(&config);
    let mut by_class: std::collections::HashMap<String, Vec<serde_json::Value>> =
        std::collections::HashMap::new();
    let mut by_index: std::collections::HashMap<i32, serde_json::Value> =
        std::collections::HashMap::new();
    for (index, name_en, quantity) in items {
        let id = name_en.to_lowercase();
        let Some(class) = classes.get(&id) else {
            continue;
        };
        let name = names.get(&id).cloned().unwrap_or_else(|| id.clone());
        let entry = serde_json::json!({
            "value": index, "id": id, "name": name, "class": class
        });
        by_class
            .entry(class.clone())
            .or_default()
            .push(entry.clone());
        let mut indexed = entry;
        indexed["quantity"] = serde_json::json!(quantity.filter(|n| *n >= 0));
        if by_index.insert(index, indexed).is_some() {
            return serde_json::json!({"ok": false, "error": "同一装备编号对应多个物品"});
        }
    }
    // A local file may define equipment excluded from the active world.
    // Match by name, not by the difference of two possibly duplicated counts.
    let present: std::collections::HashSet<_> = by_index
        .values()
        .filter_map(|entry| entry["id"].as_str())
        .collect();
    let mut file_only = classes
        .iter()
        .filter(|(id, _)| !present.contains(id.as_str()))
        .map(|(id, class)| {
            serde_json::json!({
                "id": id, "name": names.get(id).unwrap_or(id), "class": class
            })
        })
        .collect::<Vec<_>>();
    file_only.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    for list in by_class.values_mut() {
        list.sort_by(|left, right| {
            let key = |value: &serde_json::Value| {
                value
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_lowercase()
            };
            key(left).cmp(&key(right))
        });
    }
    serde_json::json!({
        "ok": true,
        "pid": pid, "read_only": read_only,
        "by_class": by_class,
        "by_index": by_index,
        "class_count": classes.len(),
        "matched_definitions": present.len(),
        "file_only": file_only,
        "item_count": item_count
    })
}

/// `get_dwarf_equipment` 的槽位部分：八个槽的原始编号。
#[tauri::command(async, rename_all = "snake_case")]
fn read_dwarf_equipment(address: String) -> serde_json::Value {
    dwarf_details::by_address(&address, |game, worker| {
        let slots: Vec<EquipRow> = game
            .read_equipment_checked(worker)?
            .into_iter()
            .map(|slot| EquipRow {
                key: slot.key.to_string(),
                title: slot.title.to_string(),
                value: slot.value,
            })
            .collect();
        Ok(serde_json::json!({"ok": true, "slots": slots}))
    })
}

/// 只提交有变化的装备，八个原值全部一致时才保存。
#[tauri::command(async, rename_all = "snake_case")]
fn write_dwarf_equipment(
    address: String,
    slots: Vec<(String, i32)>,
    expected: Vec<(String, i32)>,
    owner: resident_edits::Owner,
) -> serde_json::Value {
    resident_edits::equipment(owner, address, slots, expected)
}

/// Local-only display alias, bound to a fresh roster and the previously seen value.
#[tauri::command]
fn set_dwarf_name(
    index: i32,
    name: String,
    identity: String,
    expected: String,
) -> serde_json::Value {
    dwarf_alias::update(index, &identity, &expected, &name, true)
        .unwrap_or_else(|error| serde_json::json!({"ok":false,"error":error}))
}

/// F012 resolves the selected index in the reviewed roster.
#[tauri::command(rename_all = "snake_case")]
fn write_dwarf_fields(
    pid: u32,
    world_session: String,
    roster_key: String,
    index: i32,
    x: Option<f32>,
    y: Option<f32>,
    hp: Option<f32>,
    sat: Option<f32>,
) -> serde_json::Value {
    vital_session::one(
        pid,
        world_session,
        roster_key,
        index,
        vital_session::Fields::from_options(x, y, hp, sat),
    )
    .unwrap_or_else(|error| serde_json::json!({"ok": false, "error": error}))
}

#[tauri::command(rename_all = "snake_case")]
fn heal_all_dwarves(
    pid: u32,
    world_session: String,
    roster_key: String,
    mode: String,
) -> serde_json::Value {
    let fill = match mode.as_str() {
        "hp" => vital_session::Fill::Health,
        "sat" => vital_session::Fill::Satiety,
        _ => return serde_json::json!({"ok": false, "error": "恢复类型无效"}),
    };
    vital_session::all(pid, world_session, roster_key, fill)
        .unwrap_or_else(|error| serde_json::json!({"ok": false, "error": error}))
}

/// ── 物品数量与锁定（F025）────────────────────────────────────────────
///
/// 锁定沿用「金币规则」那套：一个后台线程每 500ms 把被锁物品补回目标数量。
#[derive(Default)]
struct ItemLocks {
    pid: Option<u32>,
    source: Option<stock_session::Source>,
    generation: u64,
    targets: std::collections::HashMap<String, i32>,
}

impl ItemLocks {
    fn sync(&mut self, current: Option<u32>) {
        if self.pid != current {
            self.stop();
            self.pid = current;
        }
    }

    fn check(&self, id: &str, qty: i32) -> Result<(), String> {
        if id.eq_ignore_ascii_case("money") {
            gold_session::inventory_check()?;
        }
        if self
            .targets
            .get(&id.to_ascii_lowercase())
            .is_some_and(|value| *value != qty)
        {
            return Err(format!("{id} 已锁定到其它数量，请先解除锁定"));
        }
        Ok(())
    }
}

fn item_locks() -> &'static std::sync::Mutex<ItemLocks> {
    static LOCKS: std::sync::OnceLock<std::sync::Mutex<ItemLocks>> = std::sync::OnceLock::new();
    LOCKS.get_or_init(|| std::sync::Mutex::new(ItemLocks::default()))
}

fn checked_locks(pid: u32) -> Result<std::sync::MutexGuard<'static, ItemLocks>, String> {
    let mut locks = item_locks().lock().map_err(|_| "锁定状态不可用")?;
    let live = ctw_memory::find_pid(GAME_EXE);
    locks.sync(live);
    if live != Some(pid) || pid == 0 {
        return Err("游戏会话已变化，请刷新后重试".into());
    }
    Ok(locks)
}

#[test]
fn item_locks_are_scoped_and_detect_history_conflicts() {
    let mut locks = ItemLocks::default();
    locks.sync(Some(101));
    locks.targets.insert("wood".into(), 0);
    locks.sync(Some(101));
    assert!(locks.check("Wood", 0).is_ok());
    assert!(locks.check("WOOD", 2).is_err());
    locks.sync(Some(202));
    assert!(locks.targets.is_empty());
    locks.targets.insert("iron".into(), 1);
    locks.sync(None);
    assert!(locks.targets.is_empty());
}

#[cfg(test)]
fn item_slot(items: &[ctw_game::Item], name_en: &str) -> Option<(u32, i32)> {
    items
        .iter()
        .find(|item| item.name_en.eq_ignore_ascii_case(name_en))
        .map(|item| (item.slot, item.qty))
}

fn parse_item_batch(payload: &serde_json::Value) -> Result<Vec<(String, i32)>, String> {
    parse_item_batch_with_limit(payload, ITEM_QUICK_LIMIT)
}

fn parse_item_batch_with_limit(
    payload: &serde_json::Value,
    max_rows: usize,
) -> Result<Vec<(String, i32)>, String> {
    let rows = payload
        .get("items")
        .and_then(serde_json::Value::as_array)
        .filter(|rows| !rows.is_empty() && rows.len() <= max_rows)
        .ok_or("批量物品历史载荷无效")?;
    let mut names = std::collections::HashSet::new();
    let mut parsed = Vec::with_capacity(rows.len());
    for row in rows {
        let name = row
            .get("name_en")
            .and_then(serde_json::Value::as_str)
            .filter(|name| !name.trim().is_empty() && name.chars().count() <= 160)
            .ok_or("批量物品历史包含无效物品 ID")?;
        let qty = row
            .get("qty")
            .and_then(serde_json::Value::as_i64)
            .and_then(|qty| i32::try_from(qty).ok())
            .filter(|qty| (0..=99999).contains(qty))
            .ok_or("批量物品历史包含无效数量")?;
        if !names.insert(name.to_ascii_lowercase()) {
            return Err("批量物品历史包含重复物品 ID".to_string());
        }
        parsed.push((name.to_string(), qty));
    }
    Ok(parsed)
}

/// Confirm the current inventory row and quantity before updating it.
#[tauri::command(async,rename_all = "snake_case")]
fn modify_item_qty(
    pid: u32,
    world_session: String,
    catalog_token: String,
    name_en: String,
    slot: String,
    before: i32,
    qty: i32,
) -> serde_json::Value {
    let source = stock_session::Source::new(pid, world_session, catalog_token);
    let request = stock_session::single(&source, name_en, slot, before, qty, false);
    stock_session::response(request.and_then(|r| stock_session::run(source, r)))
}

/// ── 方块收藏（F062 的配置部分）──────────────────────────────────────
fn clean_block_ids(values: &[serde_json::Value]) -> Vec<u16> {
    let mut ids: Vec<u16> = Vec::new();
    for value in values {
        let Some(number) = value.as_i64() else {
            continue;
        };
        if !(0..=0xFFFF).contains(&number) {
            continue;
        }
        let id = number as u16;
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

/// `get_map_favorite_blocks` —— 用户收藏的常用方块 id。
#[tauri::command]
fn get_map_favorite_blocks() -> serde_json::Value {
    let config = match read_config_for_write() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    if config
        .get("map_favorite_blocks")
        .is_some_and(|value| !value.is_array())
    {
        return serde_json::json!({"ok": false, "error": "方块收藏格式错误"});
    }
    let values = config
        .get("map_favorite_blocks")
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    let ids = clean_block_ids(&values);
    serde_json::json!({"ok": true, "ids": ids, "count": ids.len()})
}

/// `save_map_favorite_blocks` —— 保存收藏列表（去重、只留 0..0xFFFF）。
#[tauri::command(rename_all = "snake_case")]
fn save_map_favorite_blocks(values: Vec<serde_json::Value>) -> serde_json::Value {
    let ids = clean_block_ids(&values);
    let mut config = match read_config_for_write() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let Some(object) = config.as_object_mut() else {
        return serde_json::json!({"ok": false, "error": "配置格式异常"});
    };
    object.insert("map_favorite_blocks".to_string(), serde_json::json!(ids));
    match write_config(&config) {
        Ok(()) => serde_json::json!({"ok": true, "ids": ids, "count": ids.len()}),
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

fn map_markers(
    dwarves: &DwarfScan,
    pid: u32,
    width: u32,
    height: u32,
    cell_w: f32,
    cell_h: f32,
) -> Vec<serde_json::Value> {
    if dwarves.ok && dwarves.pid == Some(pid) {
        dwarves
            .dwarves
            .iter()
            .filter_map(|dwarf| {
                let col = (dwarf.x / cell_w).floor() as i64;
                let row = (dwarf.y / cell_h).floor() as i64;
                if !(0..width as i64).contains(&col) || !(0..height as i64).contains(&row) {
                    return None;
                }
                Some(serde_json::json!({
                    "name": dwarf.name, "address": dwarf.address, "row": row, "col": col,
                    "x": dwarf.x, "y": dwarf.y
                }))
            })
            .collect()
    } else {
        Vec::new()
    }
}

/// `map_dwarf_markers` —— 矮人在格坐标里的位置。
#[tauri::command]
fn map_dwarf_markers() -> serde_json::Value {
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(process) => process,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("附加失败: {error}")})
        }
    };
    let base = process.base;
    let initial = match map_dimensions(&mut process, base) {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "state": "empty", "error": error}),
    };
    let (data, _root, width, height, world_w, world_h) = initial;
    let dwarves = read_dwarves_from(&mut process);
    if !dwarves.ok {
        return serde_json::json!({
            "ok": false,
            "error": dwarves.error.unwrap_or_else(|| "读不到矮人".to_string())
        });
    }
    let cell_w = if width > 0 {
        world_w / width as f32
    } else {
        60.0
    };
    let cell_h = if height > 0 {
        world_h / height as f32
    } else {
        60.0
    };
    let markers = map_markers(
        &dwarves,
        process.pid,
        width as u32,
        height as u32,
        cell_w,
        cell_h,
    );
    if !map_source_unchanged(&mut process, base, initial) {
        return serde_json::json!({"ok":false,"state":"stale","error":"读取期间地图已变化，请刷新"});
    }
    serde_json::json!({
        "ok": true,
        "count": markers.len(),
        "confirmed": dwarves.count,
        "skipped": dwarves.skipped,
        "outside_map": dwarves.count.saturating_sub(markers.len()),
        "pid": dwarves.pid,
        "dwarves_warning": dwarves.warning,
        "signature": map_signature(data, width, height, world_w, world_h),
        "dwarves": markers,
        "cell_px": {"w": cell_w, "h": cell_h}
    })
}

/// `map_find_resource` —— 在地图里找某个区块 id 出现的位置（只读）。
///
/// 原实现特意做成「按需全扫」，正常渲染和定时刷新都不调用它。
#[tauri::command(rename_all = "snake_case")]
fn map_find_resource(resource_id: i64, limit: Option<i64>) -> serde_json::Value {
    if !(0..=0xFFFF).contains(&resource_id) {
        return serde_json::json!({"ok": false, "error": "资源 ID 超出地图字段范围"});
    }
    let cap = limit.unwrap_or(30).clamp(1, 100) as usize;
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(process) => process,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("附加失败: {error}")})
        }
    };
    let base = process.base;
    let initial = match map_dimensions(&mut process, base) {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "state": "empty", "error": error}),
    };
    let (data, _root, width, height, world_w, world_h) = initial;
    let game = ctw_game::Game::new(&mut process, base);
    let stride = width as u32 * 32;
    let target = resource_id as u16;
    let mut found: Vec<serde_json::Value> = Vec::new();
    let mut scanned = 0usize;
    'outer: for row in 0..height as u32 {
        let row_addr = data.wrapping_add(row * stride);
        let Some(payload) = game
            .peek_bytes(row_addr, width as usize * 32)
            .filter(|bytes| bytes.len() == width as usize * 32)
        else {
            return serde_json::json!({"ok": false, "error": format!("地图第 {row} 行未读到，请刷新后重试")});
        };
        for col in 0..width as usize {
            scanned += 1;
            let off = col * 32;
            // outer = d0 低 16 位，inner = +2 处的 u16；两个都要查，并标出命中的层次
            let outer = u16::from_le_bytes([payload[off], payload[off + 1]]);
            let inner = u16::from_le_bytes([payload[off + 2], payload[off + 3]]);
            if inner == target {
                found.push(serde_json::json!({"row": row, "col": col, "layer": "inner"}));
                if found.len() >= cap {
                    break 'outer;
                }
            }
            if outer == target {
                found.push(serde_json::json!({"row": row, "col": col, "layer": "outer"}));
                if found.len() >= cap {
                    break 'outer;
                }
            }
        }
    }
    if !map_source_unchanged(&mut process, base, initial) {
        return serde_json::json!({"ok":false,"state":"stale","error":"读取期间地图已变化，请刷新"});
    }
    serde_json::json!({
        "ok": true,
        "resource_id": resource_id,
        "pid": process.pid,
        "signature": map_signature(data, width, height, world_w, world_h),
        "count": found.len(),
        "limit": cap,
        "truncated": found.len() >= cap,
        "scanned": scanned,
        "cells": found
    })
}

/// ── 地图元数据（F054 的读取部分）────────────────────────────────────
///
/// 地图和资源表共享 World。按加载的版本选择字段，避免将旧版尺寸字段误作当前坐标。
/// 只读元数据，不搬 32 字节/格的负载。
type MapDimensions = (u32, u32, i32, i32, f32, f32);

fn resolve_map_root() -> Result<MapDimensions, String> {
    let mut process =
        ctw_memory::LiveProcess::attach(GAME_EXE).map_err(|error| format!("附加失败: {error}"))?;
    let base = process.base;
    map_dimensions(&mut process, base)
}

fn map_dimensions<M: ctw_memory::MemorySource>(
    process: &mut M,
    base: u32,
) -> Result<MapDimensions, String> {
    let game = ctw_game::Game::new(process, base);
    let Some(root) = game.peek_i32(base.wrapping_add(game.reads.world)) else {
        return Err("找不到世界根对象".to_string());
    };
    if root == 0 {
        return Err("当前未读取到世界，请先进入存档地图".to_string());
    }
    if !ctw_game::valid_runtime_pointer(root) {
        return Err("世界根对象地址无效".to_string());
    }
    let root = root as u32;
    let data = game
        .peek_i32(root.wrapping_add(game.reads.blocks))
        .unwrap_or(0);
    let width = game
        .peek_i32(root.wrapping_add(game.reads.size))
        .unwrap_or(0);
    let height = game
        .peek_i32(root.wrapping_add(game.reads.size + 4))
        .unwrap_or(0);

    if !ctw_game::valid_runtime_pointer(data)
        || !(1..=1000).contains(&width)
        || !(1..=1000).contains(&height)
    {
        return Err("当前没有载入可读取的存档地图".to_string());
    }
    if (data as u32)
        .checked_add((width as u32) * (height as u32) * 32)
        .is_none()
    {
        return Err("地图范围超出可读地址".into());
    }
    if game.reads.steam.is_some() {
        let game_object = game
            .peek_i32(base.wrapping_add(game.reads.game))
            .filter(|p| ctw_game::valid_runtime_pointer(*p))
            .ok_or("游戏对象未加载")? as u32;
        if game.peek_i32(game_object + 0x30) != Some(root as i32) {
            return Err("世界对象已变化，请重新读取地图".into());
        }
        let cell = game
            .peek_i32(root + 0x488)
            .filter(|v| (1..=1024).contains(v))
            .ok_or("地图格子尺寸无效")?;
        return Ok((
            data as u32,
            root,
            width,
            height,
            (width * cell) as f32,
            (height * cell) as f32,
        ));
    }
    let world_w = game.peek_f32(root.wrapping_add(0x1C0)).unwrap_or(0.0);
    let world_h = game.peek_f32(root.wrapping_add(0x1C4)).unwrap_or(0.0);
    let (world_w, world_h) =
        if !world_w.is_finite() || !world_h.is_finite() || world_w <= 0.0 || world_h <= 0.0 {
            ((width * 60) as f32, (height * 60) as f32)
        } else {
            (world_w, world_h)
        };
    Ok((data as u32, root, width, height, world_w, world_h))
}

fn map_source_unchanged<M: ctw_memory::MemorySource>(
    process: &mut M,
    base: u32,
    expected: MapDimensions,
) -> bool {
    map_dimensions(process, base).is_ok_and(|actual| actual == expected)
}

#[cfg(test)]
mod map_snapshot_tests {
    use super::{map_dimensions, map_signature, map_source_unchanged, validate_map_write_session};
    use ctw_memory::{MemorySource, MockMemory, STEAM_27313933};
    const BASE: u32 = 0x400000;
    const WORLD: u32 = 0x240000;
    const CONTEXT: u32 = 0x350000;
    struct MapSample(MockMemory);

    impl MemorySource for MapSample {
        fn read_build(&self) -> Option<u32> {
            Some(STEAM_27313933)
        }
        fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
            self.0.read(addr, len)
        }
        fn write(&mut self, _: u32, _: &[u8]) -> ctw_memory::Result<()> {
            panic!("snapshot read must not write")
        }
    }

    fn fixture() -> MapSample {
        let layout = ctw_game::read_layout::ReadLayout::for_build(Some(STEAM_27313933));
        let mut memory = MockMemory::new();
        for (address, value) in [
            (BASE + layout.world, WORLD),
            (BASE + layout.game, CONTEXT),
            (CONTEXT + 0x30, WORLD),
            (WORLD + layout.blocks, 0x9000_0000),
            (WORLD + layout.size, 230),
            (WORLD + layout.size + 4, 100),
            (WORLD + 0x488, 60),
        ] {
            memory.map(address, value.to_le_bytes().to_vec());
        }
        MapSample(memory)
    }

    #[test]
    fn map_reload_size_or_buffer_change_invalidates_the_result() {
        let layout = ctw_game::read_layout::ReadLayout::for_build(Some(STEAM_27313933));
        for (address, value) in [
            (WORLD + layout.blocks, 0x9100_0000_u32),
            (WORLD + layout.size, 231),
            (WORLD + layout.size + 4, 101),
            (WORLD + 0x488, 32),
            (CONTEXT + 0x30, WORLD + 0x1000),
        ] {
            let mut sample = fixture();
            let before = map_dimensions(&mut sample, BASE).unwrap();
            assert_eq!(before, (0x9000_0000, WORLD, 230, 100, 13800.0, 6000.0));
            assert!(map_source_unchanged(&mut sample, BASE, before));
            sample.0.write(address, &value.to_le_bytes()).unwrap();
            assert!(!map_source_unchanged(&mut sample, BASE, before));
        }
    }
    #[test]
    fn map_buffer_cannot_wrap_around_the_address_space() {
        let mut sample = fixture();
        let layout = ctw_game::read_layout::ReadLayout::for_build(Some(STEAM_27313933));
        sample
            .0
            .write(WORLD + layout.size, &1000_u32.to_le_bytes())
            .unwrap();
        sample
            .0
            .write(WORLD + layout.blocks, &0xffe0_0000_u32.to_le_bytes())
            .unwrap();
        assert!(map_dimensions(&mut sample, BASE)
            .unwrap_err()
            .contains("范围超出"));
    }

    #[test]
    fn whole_map_writes_require_the_same_process_signature_and_world() {
        let current = (0x9000_0000, WORLD, 230, 100, 13_800.0, 6_000.0);
        let signature = map_signature(current.0, current.2, current.3, current.4, current.5);
        assert!(validate_map_write_session(
            123,
            current,
            Some("world-a"),
            Some(123),
            Some(signature.as_str()),
            Some("world-a"),
        )
        .is_ok());
        assert!(validate_map_write_session(
            456,
            current,
            Some("world-a"),
            Some(123),
            Some(signature.as_str()),
            Some("world-a"),
        )
        .unwrap_err()
        .contains("进程"));
        assert!(validate_map_write_session(
            123,
            current,
            Some("world-a"),
            Some(123),
            Some("stale"),
            Some("world-a"),
        )
        .unwrap_err()
        .contains("签名"));
        assert!(validate_map_write_session(
            123,
            current,
            Some("world-b"),
            Some(123),
            Some(signature.as_str()),
            Some("world-a"),
        )
        .unwrap_err()
        .contains("世界"));
        assert!(validate_map_write_session(
            123,
            current,
            None,
            Some(123),
            Some(signature.as_str()),
            None,
        )
        .unwrap_err()
        .contains("世界"));
    }
}

/// 只用作当前地图读数的快速对照，不能用来确认存档身份。
fn map_signature(data: u32, width: i32, height: i32, world_w: f32, world_h: f32) -> String {
    format!("{data:X}:{width}x{height}:{world_w:.1}x{world_h:.1}")
}

static MAP_LAST_SIGNATURE: std::sync::OnceLock<std::sync::Mutex<String>> =
    std::sync::OnceLock::new();

fn map_last_signature() -> &'static std::sync::Mutex<String> {
    MAP_LAST_SIGNATURE.get_or_init(|| std::sync::Mutex::new(String::new()))
}

/// `map_scan` —— 一次读完整张地图（前景区块/背景/水/迷雾）。
///
/// 返回 5 个扁平数组，下标 = `row * width + col`。地图画布直接按这个上色。
#[tauri::command(async)]
fn map_scan() -> serde_json::Value {
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(process) => process,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("附加失败: {error}")})
        }
    };
    let base = process.base;
    let world_session = world_session::source(&mut process);
    let initial = match map_dimensions(&mut process, base) {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "state": "empty", "error": error}),
    };
    let (data, _root, width_i, height_i, world_w, world_h) = initial;
    let width = width_i as u32;
    let height = height_i as u32;
    let runtime_checks::Layers {
        front,
        w2,
        bg,
        water,
        explored,
    } = match runtime_checks::read_layers(&mut process, base, initial) {
        Ok(layers) => layers,
        Err(error) => return serde_json::json!({"ok":false,"state":"stale","error":error}),
    };
    let total = front.len();
    // 用的最多的几个前线区块，方便画布先上色再逐步细化
    let mut histogram: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
    for id in &front {
        if *id != 0xFFFF {
            *histogram.entry(*id).or_insert(0) += 1;
        }
    }
    let mut hint: Vec<(i64, i64)> = histogram.into_iter().collect();
    hint.sort_by(|a, b| b.1.cmp(&a.1));
    hint.truncate(24);
    let bg_hint: Vec<serde_json::Value> = hint
        .into_iter()
        .map(|(id, count)| serde_json::json!({"id": id, "count": count}))
        .collect();
    let signature = map_signature(data, width_i, height_i, world_w, world_h);
    let dwarves = read_dwarves_from(&mut process);
    let cell_w = if width > 0 {
        world_w / width as f32
    } else {
        60.0
    };
    let cell_h = if height > 0 {
        world_h / height as f32
    } else {
        60.0
    };
    let markers = map_markers(&dwarves, process.pid, width, height, cell_w, cell_h);
    if !map_source_unchanged(&mut process, base, initial) {
        return serde_json::json!({"ok":false,"state":"stale","error":"读取期间地图已变化，请刷新"});
    }
    if let Ok(mut guard) = map_last_signature().lock() {
        *guard = signature.clone();
    }
    structure_sites::observe_map(&mut process, &signature, world_session.as_deref(), width as usize, &front, &w2);
    let editor = map_edit::observe(process.pid, &signature, world_session.as_deref(), &front, &w2);
    serde_json::json!({
        "ok": true,
        "state": "verified",
        "front_edits": editor["edits"],
        "inner_edits": editor["inner_edits"],
        "front_palette": editor["palette"],
        "inner_palette": editor["inner"],
        "area_undo": editor["undo"],
        "write_enabled": editor["enabled"],
        "width": width_i,
        "pid": process.pid,
        "world_session": world_session,
        "height": height_i,
        "world_width": world_w,
        "world_height": world_h,
        "signature": signature,
        "cells": total,
        "front": front,
        "w2": w2,
        "water": water,
        "bg": bg,
        "explored": explored,
        "bg_hint": bg_hint,
        "dwarves_warning": dwarves.warning.or(dwarves.error),
        "dwarves": markers,
        "cell_px": {"w": cell_w, "h": cell_h}
    })
}

/// 地图直写开关。原实现里是硬编码 False —— 注释写明「避免破坏寻路/碰撞等
/// 游戏内部状态」。这里保持同样的默认值，必须显式打开才能写。
static MAP_WRITE_ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const MAP_SAFE_EDIT_LIMIT: usize = 128;

// Older opt-in integration tests also acquire a fresh world identity.
#[cfg(test)]
fn set_map_write_enabled(enabled: bool) -> serde_json::Value {
    let map = if enabled { map_scan() } else { serde_json::Value::Null };
    map_edit::set_map_write_enabled(
        enabled,
        map["pid"].as_u64().map(|id| id as u32),
        map["signature"].as_str().map(str::to_owned),
        map["world_session"].as_str().map(str::to_owned),
    )
}

/// 写操作统一的前置检查：闸门 + 地图解析 + 坐标。
fn map_write_guard(gate_message: &str) -> Option<serde_json::Value> {
    if !MAP_WRITE_ENABLED.load(std::sync::atomic::Ordering::SeqCst) {
        return Some(serde_json::json!({"ok": false, "error": gate_message}));
    }
    None
}

fn validate_map_write_session(
    process_pid: u32,
    current: MapDimensions,
    current_world_session: Option<&str>,
    expected_pid: Option<u32>,
    expected_signature: Option<&str>,
    expected_world_session: Option<&str>,
) -> Result<(), String> {
    if expected_pid != Some(process_pid) {
        return Err("游戏进程已变化，请刷新地图".into());
    }
    let signature = map_signature(current.0, current.2, current.3, current.4, current.5);
    if expected_signature != Some(signature.as_str()) {
        return Err("地图签名已变化，请刷新地图".into());
    }
    if expected_world_session.is_none() || current_world_session != expected_world_session {
        return Err("当前世界已变化，请刷新地图".into());
    }
    Ok(())
}

/// Whole-world fill uses the previewed, reversible layer plan.
#[tauri::command(async,rename_all = "snake_case")]
fn map_fill(
    plan: map_edit::area::Plan,
    expected_pid: u32,
    expected_signature: String,
    expected_world_session: String,
) -> serde_json::Value {
    map_edit::area::apply_whole(map_edit::area::Whole::Fill, plan, expected_pid, expected_signature, expected_world_session)
}

/// Whole-world clear uses the previewed, reversible layer plan.
#[tauri::command(async,rename_all = "snake_case")]
fn map_clear(
    plan: map_edit::area::Plan,
    expected_pid: u32,
    expected_signature: String,
    expected_world_session: String,
) -> serde_json::Value {
    map_edit::area::apply_whole(map_edit::area::Whole::Clear, plan, expected_pid, expected_signature, expected_world_session)
}

/// `map_replace` —— 单个格子：低 16 位置空、高 16 位写 `word`，同时改背景和水位。
#[tauri::command(rename_all = "snake_case")]
fn map_replace(row: i64, col: i64, bg: i64, word: i64, water: Option<i64>) -> serde_json::Value {
    if let Some(error) =
        map_write_guard("安全模式：地图方块写入已暂停，避免破坏寻路/碰撞等游戏内部状态")
    {
        return error;
    }
    let (data, _root, width, height, _ww, _wh) = match resolve_map_root() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    if !(0..height as i64).contains(&row) || !(0..width as i64).contains(&col) {
        return serde_json::json!({"ok": false, "error": "坐标越界"});
    }
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(process) => process,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("附加失败: {error}")})
        }
    };
    let base = process.base;
    let mut game = ctw_game::Game::new(&mut process, base);
    let cell = data
        .wrapping_add(row as u32 * (width as u32 * 32))
        .wrapping_add(col as u32 * 32);
    let d0: u32 = (((word as u32) & 0xFFFF) << 16) | 0xFFFF;
    let water_byte = 0x80u8 | ((water.unwrap_or(0) as u8) & 0x1F);
    if game.poke_bytes(cell, &d0.to_le_bytes()).is_err() {
        return serde_json::json!({"ok": false, "error": "写 d0 失败"});
    }
    if game
        .poke_bytes(cell + 8, &(bg as i32).to_le_bytes())
        .is_err()
    {
        return serde_json::json!({"ok": false, "error": "写背景失败"});
    }
    if game.poke_bytes(cell + 12, &[water_byte]).is_err() {
        return serde_json::json!({"ok": false, "error": "写水位失败"});
    }
    let readback_d0 = game.peek_bytes(cell, 4).unwrap_or_default();
    let readback_bg = game.peek_bytes(cell + 8, 4).unwrap_or_default();
    let got_d0 = if readback_d0.len() == 4 {
        u32::from_le_bytes([
            readback_d0[0],
            readback_d0[1],
            readback_d0[2],
            readback_d0[3],
        ])
    } else {
        0
    };
    let got_bg = if readback_bg.len() == 4 {
        i32::from_le_bytes([
            readback_bg[0],
            readback_bg[1],
            readback_bg[2],
            readback_bg[3],
        ])
    } else {
        0
    };
    serde_json::json!({
        "ok": got_d0 == d0 && got_bg == bg as i32,
        "row": row, "col": col,
        "bg": got_bg,
        "word": ((got_d0 >> 16) & 0xFFFF) as u16,
        "verified": got_d0 == d0 && got_bg == bg as i32
    })
}

/// `map_set_water` —— 单格水位（`0x80 | (level & 0x1F)`）。
#[tauri::command(rename_all = "snake_case")]
fn map_set_water(row: i64, col: i64, level: i64) -> serde_json::Value {
    if let Some(error) =
        map_write_guard("安全模式：地图水位写入已暂停，避免破坏寻路/碰撞等游戏内部状态")
    {
        return error;
    }
    let (data, _root, width, height, _ww, _wh) = match resolve_map_root() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    if !(0..height as i64).contains(&row) || !(0..width as i64).contains(&col) {
        return serde_json::json!({"ok": false, "error": "坐标越界"});
    }
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(process) => process,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("附加失败: {error}")})
        }
    };
    let base = process.base;
    let mut game = ctw_game::Game::new(&mut process, base);
    let cell = data
        .wrapping_add(row as u32 * (width as u32 * 32))
        .wrapping_add(col as u32 * 32);
    let value = 0x80u8 | ((level as u8) & 0x1F);
    if game.poke_bytes(cell + 12, &[value]).is_err() {
        return serde_json::json!({"ok": false, "error": "写入失败"});
    }
    let got = game.peek_bytes(cell + 12, 1).unwrap_or_default();
    serde_json::json!({
        "ok": got.first() == Some(&value),
        "row": row, "col": col, "level": level,
        "verified": got.first() == Some(&value)
    })
}

/// `map_set_explored` —— 批量设置/清除迷雾标志（flags 的 bit1）。
#[tauri::command(rename_all = "snake_case")]
fn map_set_explored(cells: Vec<serde_json::Value>, explored: Option<bool>) -> serde_json::Value {
    if let Some(error) =
        map_write_guard("安全模式：探索标志写入已暂停，避免破坏寻路/碰撞等游戏内部状态")
    {
        return error;
    }
    if cells.is_empty() {
        return serde_json::json!({"ok": false, "error": "没有可写入的格子"});
    }
    if cells.len() > MAP_SAFE_EDIT_LIMIT {
        return serde_json::json!({
            "ok": false,
            "error": format!("安全模式下单次最多修改 {MAP_SAFE_EDIT_LIMIT} 格；请分批操作")
        });
    }
    let (data, _root, width, height, _ww, _wh) = match resolve_map_root() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(process) => process,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("附加失败: {error}")})
        }
    };
    let base = process.base;
    let mut game = ctw_game::Game::new(&mut process, base);
    let want = explored.unwrap_or(true);
    let mut written = 0usize;
    for cell in &cells {
        let Some(row) = cell.get("row").and_then(|v| v.as_i64()) else {
            continue;
        };
        let Some(col) = cell.get("col").and_then(|v| v.as_i64()) else {
            continue;
        };
        if !(0..height as i64).contains(&row) || !(0..width as i64).contains(&col) {
            return serde_json::json!({"ok": false, "error": "坐标越界"});
        }
        let address = data
            .wrapping_add(row as u32 * (width as u32 * 32))
            .wrapping_add(col as u32 * 32)
            .wrapping_add(8);
        let Some(current) = game.peek_bytes(address, 4) else {
            continue;
        };
        let flags = i32::from_le_bytes([current[0], current[1], current[2], current[3]]);
        // bit1 置位表示「未探索」，所以设成已探索就是清掉这一位
        let new_flags = if want { flags & !0x02 } else { flags | 0x02 };
        if game.poke_bytes(address, &new_flags.to_le_bytes()).is_ok() {
            written += 1;
        }
    }
    serde_json::json!({"ok": true, "cells": written, "explored": want})
}

/// Whole-world explore uses the previewed, reversible layer plan.
#[tauri::command(async,rename_all = "snake_case")]
fn map_explore_all(
    plan: map_edit::area::Plan,
    expected_pid: u32,
    expected_signature: String,
    expected_world_session: String,
) -> serde_json::Value {
    map_edit::area::apply_whole(map_edit::area::Whole::Explore, plan, expected_pid, expected_signature, expected_world_session)
}

/// `map_read_regions` —— 读指定的矩形区域（含闭区间坐标）。
///
/// 每个格子 32 字节：`+0` 前景区块（低 16 位，0xFFFF=空）、`+2` 背景、
/// `+8` 标志位（bit1 = 迷雾）、`+12` 水位。只读。
#[tauri::command(rename_all = "snake_case")]
fn map_read_regions(regions: Vec<serde_json::Value>) -> serde_json::Value {
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(process) => process,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("附加失败: {error}")})
        }
    };
    let base = process.base;
    let world_session = world_session::source(&mut process);
    let initial = match map_dimensions(&mut process, base) {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "state": "empty", "error": error}),
    };
    let (data, _root, width, height, world_w, world_h) = initial;
    let regions =
        match map_session::normalize(&regions, width, height, map_session::MAX_REGION_CELLS) {
            Ok(regions) => regions,
            Err(error) => return serde_json::json!({"ok": false, "error": error}),
        };
    let game = ctw_game::Game::new(&mut process, base);
    let stride = width as u32 * 32;
    let mut out: Vec<serde_json::Value> = Vec::new();
    for region in &regions {
        let r0 = region.r0;
        let c0 = region.c0;
        let r1 = region.r1;
        let rows = region.rows();
        let cols = region.cols();
        let mut front: Vec<i64> = Vec::new();
        let mut w2: Vec<i64> = Vec::new();
        let mut bg: Vec<i64> = Vec::new();
        let mut water: Vec<i64> = Vec::new();
        let mut explored: Vec<i64> = Vec::new();
        for row in r0..=r1 {
            let row_addr = data
                .wrapping_add(row as u32 * stride)
                .wrapping_add(c0 as u32 * 32);
            let Some(payload) = game
                .peek_bytes(row_addr, cols as usize * 32)
                .filter(|bytes| bytes.len() == cols as usize * 32)
            else {
                return serde_json::json!({
                    "ok": false, "state": "stale",
                    "error": "地图区域读取不完整；地图缓冲区可能已重建"
                });
            };
            for col in 0..cols as usize {
                let off = col * 32;
                let d0 = u32::from_le_bytes([
                    payload[off],
                    payload[off + 1],
                    payload[off + 2],
                    payload[off + 3],
                ]);
                let low = (d0 & 0xFFFF) as i64;
                front.push(if low == 0xFFFF { 0xFFFF } else { low });
                w2.push(u16::from_le_bytes([payload[off + 2], payload[off + 3]]) as i64);
                let flags = i32::from_le_bytes([
                    payload[off + 8],
                    payload[off + 9],
                    payload[off + 10],
                    payload[off + 11],
                ]);
                bg.push(flags as i64);
                explored.push(if flags & 0x02 != 0 { 0 } else { 1 });
                water.push(payload[off + 12] as i64);
            }
        }
        out.push(serde_json::json!({
            "r0": r0, "c0": c0, "rows": rows, "cols": cols,
            "front": front, "w2": w2, "bg": bg, "water": water, "explored": explored
        }));
    }
    // 矮人在地图上的位置（世界坐标 → 格坐标）
    let dwarves = read_dwarves_from(&mut process);
    let cell_w = if width > 0 {
        world_w / width as f32
    } else {
        60.0
    };
    let cell_h = if height > 0 {
        world_h / height as f32
    } else {
        60.0
    };
    let markers: Vec<serde_json::Value> = if dwarves.ok && dwarves.pid == Some(process.pid) {
        dwarves
            .dwarves
            .iter()
            .filter_map(|dwarf| {
                let col = (dwarf.x / cell_w).floor() as i64;
                let row = (dwarf.y / cell_h).floor() as i64;
                if !(0..width as i64).contains(&col) || !(0..height as i64).contains(&row) {
                    return None;
                }
                Some(serde_json::json!({
                    "name": dwarf.name, "address": dwarf.address, "row": row, "col": col,
                    "x": dwarf.x, "y": dwarf.y
                }))
            })
            .collect()
    } else {
        Vec::new()
    };
    if !map_source_unchanged(&mut process, base, initial) {
        return serde_json::json!({"ok":false,"state":"stale","error":"读取期间地图已变化，请刷新"});
    }
    serde_json::json!({
        "ok": true,
        "state": "verified",
        "changed": false,
        "signature": map_signature(data, width, height, world_w, world_h),
        "width": width,
        "height": height,
        "regions": out,
        "pid": process.pid,
        "world_session": world_session,
        "dwarves_warning": dwarves.warning.or(dwarves.error),
        "dwarves": markers,
        "cell_px": {"w": cell_w, "h": cell_h}
    })
}

/// `map_metadata` —— 地图尺寸与标识（不传瓦片负载）。
#[tauri::command]
fn map_metadata() -> serde_json::Value {
    match resolve_map_root() {
        Ok((data, root, width, height, world_w, world_h)) => {
            let signature = map_signature(data, width, height, world_w, world_h);
            if let Ok(mut guard) = map_last_signature().lock() {
                *guard = signature.clone();
            }
            serde_json::json!({
                "ok": true,
                "state": "verified",
                "root": format!("0x{root:X}"),
                "data_pointer": format!("0x{data:X}"),
                "width": width,
                "height": height,
                "world_width": world_w,
                "world_height": world_h,
                "signature": signature,
                "note": "只读元数据；瓦片负载需要 map_read_regions"
            })
        }
        Err(error) => serde_json::json!({"ok": false, "state": "empty", "error": error}),
    }
}

/// `map_status` —— 轻量心跳：地图换没换。
#[tauri::command]
fn map_status() -> serde_json::Value {
    match resolve_map_root() {
        Ok((data, _root, width, height, world_w, world_h)) => {
            let signature = map_signature(data, width, height, world_w, world_h);
            let changed = map_last_signature()
                .lock()
                .map(|guard| !guard.is_empty() && *guard != signature)
                .unwrap_or(false);
            if let Ok(mut guard) = map_last_signature().lock() {
                *guard = signature.clone();
            }
            serde_json::json!({
                "ok": true,
                "state": "verified",
                "changed": changed,
                "signature": signature,
                "width": width,
                "height": height
            })
        }
        Err(error) => serde_json::json!({"ok": false, "state": "empty", "error": error}),
    }
}

/// ── 离线存档读取（F065）─────────────────────────────────────────────
///
/// 存档格式（V1）：文件头 8 字节是 `<u32 magic><u32 version>`，
/// 已核对两种 V1 头。库存和科技每条 ID 后分别有 14 和 22 字节。
const SAVE_MAGICS: [u32; 3] = ctw_structure::save_map::MAGICS;
const SAVE_VERSION: u32 = ctw_structure::save_map::VERSION;

fn read_u32_at(data: &[u8], offset: usize) -> Option<u32> {
    if offset + 4 > data.len() {
        return None;
    }
    Some(u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ]))
}

fn read_i32_at(data: &[u8], offset: usize) -> Option<i32> {
    if offset + 4 > data.len() {
        return None;
    }
    Some(i32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ]))
}

/// 读一条「长度前缀 + UTF-8 id + NUL」记录。
fn save_id_record(data: &[u8], offset: usize) -> Option<(String, usize)> {
    let length = read_u32_at(data, offset)? as usize;
    if length < 2 || length > 512 {
        return None;
    }
    let end = offset.checked_add(4)?.checked_add(length)?;
    if end > data.len() || data[end - 1] != 0 {
        return None;
    }
    let raw = &data[offset + 4..end - 1];
    let value = std::str::from_utf8(raw).ok()?;
    let valid = !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | ':' | '-'));
    if !valid {
        return None;
    }
    Some((value.to_string(), end))
}

/// 读一条科技记录：`<f 进度><u32 状态><u32 前状态><u32 节点序><u32 组序><u16 标志>`。
/// 返回 (进度, 状态, 前状态, 节点序, 组序, 标志)。
fn save_tech_payload(data: &[u8], payload: usize) -> Option<(f32, u32, u32, u32, u32, u16)> {
    if payload + 22 > data.len() {
        return None;
    }
    let progress = f32::from_le_bytes([
        data[payload],
        data[payload + 1],
        data[payload + 2],
        data[payload + 3],
    ]);
    let read_u32 = |offset: usize| -> u32 {
        u32::from_le_bytes([
            data[payload + offset],
            data[payload + offset + 1],
            data[payload + offset + 2],
            data[payload + offset + 3],
        ])
    };
    let state = read_u32(4);
    let previous = read_u32(8);
    let node_index = read_u32(12);
    let group_index = read_u32(16);
    let flags = u16::from_le_bytes([data[payload + 20], data[payload + 21]]);
    // 字段全部在合理范围内才认，防止把别的数据当成科技链
    if !progress.is_finite() || !(-0.001..=1.001).contains(&progress) {
        return None;
    }
    if state > 2 || previous > 1024 || node_index >= 512 || group_index >= 64 {
        return None;
    }
    Some((progress, state, previous, node_index, group_index, flags))
}

type EditTokens = std::sync::Mutex<std::collections::HashMap<String, save_snapshots::Candidate>>;
static OFFLINE_EDIT_TOKENS: std::sync::LazyLock<EditTokens> =
    std::sync::LazyLock::new(Default::default);

struct SaveRecord {
    id: String,
    value: i64,
    progress: f32,
    payload: usize,
}

/// Both V1 variants prefix each table with a little-endian count. Never use a
/// partial chain, a matching ID in another section, or a tied candidate.
fn save_table(data: &[u8], technology: bool) -> Result<Vec<SaveRecord>, String> {
    let mut table = None;
    let (min, max) = if technology { (2, 2048) } else { (50, 10000) };
    for start in 12..data.len().saturating_sub(8) {
        if data[start + 2] != 0
            || data[start + 3] != 0
            || data[start - 1] != 0
            || data[start - 2] != 0
        {
            continue;
        }
        let count = read_u32_at(data, start - 4).unwrap_or_default() as usize;
        if !(min..=max).contains(&count) {
            continue;
        }
        let Some((first, _)) = save_id_record(data, start) else {
            continue;
        };
        if !technology
            && !matches!(
                first.as_str(),
                "dirt" | "sand" | "stone" | "wood" | "coal" | "iron" | "water"
            )
        {
            continue;
        }
        let mut rows = Vec::new();
        let mut cursor = start;
        for _ in 0..count {
            let Some((id, payload)) = save_id_record(data, cursor) else {
                break;
            };
            let (value, progress) = if technology {
                let Some((progress, state, ..)) = save_tech_payload(data, payload) else {
                    break;
                };
                cursor = payload + 22;
                (i64::from(state), progress)
            } else {
                let Some(quantity) = read_i32_at(data, payload) else {
                    break;
                };
                cursor = payload + 14;
                if cursor > data.len() || !(0..=2_000_000_000).contains(&quantity) {
                    break;
                }
                (i64::from(quantity), 0.0)
            };
            rows.push(SaveRecord {
                id,
                value,
                progress,
                payload,
            });
        }
        if rows.len() != count {
            continue;
        }
        // A shorter count followed by another valid record is inconsistent.
        if let Some((_, payload)) = save_id_record(data, cursor) {
            let continues = if technology {
                save_tech_payload(data, payload).is_some()
            } else {
                read_i32_at(data, payload).is_some_and(|q| (0..=2_000_000_000).contains(&q))
                    && payload + 14 <= data.len()
            };
            if continues {
                continue;
            }
        }
        if table.is_some() {
            return Err("存档内有多份匹配的表，无法唯一确认".into());
        }
        table = Some(rows);
    }
    table.ok_or_else(|| {
        if technology {
            "科技表不存在或记录数校验失败"
        } else {
            "库存表不存在或记录数校验失败"
        }
        .into()
    })
}

fn offline_find_target(data: &[u8], kind: &str, target_id: &str) -> Result<(usize, i64), String> {
    let table = save_table(data, kind == "technology")?;
    let mut found = table
        .iter()
        .filter(|row| row.id.eq_ignore_ascii_case(target_id.trim()));
    let row = found.next().ok_or("未找到目标条目")?;
    if found.next().is_some() {
        return Err("存在同名条目，未生成候选".into());
    }
    Ok((row.payload, row.value))
}

/// `prepare_offline_inventory_edit` —— 把物品数量写进候选副本（不动真存档）。
#[tauri::command(rename_all = "snake_case")]
fn prepare_offline_inventory_edit(
    slot: String,
    item_id: String,
    quantity: i64,
    profile: Option<String>,
    expected_sha256: Option<String>,
) -> serde_json::Value {
    prepare_offline_edit(
        slot,
        "inventory",
        item_id,
        quantity,
        profile,
        expected_sha256,
        false,
    )
}

#[tauri::command(rename_all = "snake_case")]
fn prepare_offline_inventory_grant(
    slot: String,
    item_id: String,
    add_quantity: i64,
    profile: Option<String>,
    expected_sha256: Option<String>,
) -> serde_json::Value {
    prepare_offline_edit(
        slot,
        "inventory",
        item_id,
        add_quantity,
        profile,
        expected_sha256,
        true,
    )
}

#[tauri::command(rename_all = "snake_case")]
fn prepare_offline_technology_edit(
    slot: String,
    tech_id: String,
    state: i64,
    profile: Option<String>,
    expected_sha256: Option<String>,
) -> serde_json::Value {
    prepare_offline_edit(
        slot,
        "technology",
        tech_id,
        state,
        profile,
        expected_sha256,
        false,
    )
}

fn prepare_offline_edit(
    slot: String,
    kind: &str,
    target_id: String,
    value: i64,
    profile: Option<String>,
    expected_sha256: Option<String>,
    increment: bool,
) -> serde_json::Value {
    if let Err(error) = save_snapshots::offline() {
        return serde_json::json!({"ok":false,"error":error});
    }
    let source = match save_snapshots::folder(&slot, profile.as_deref())
        .and_then(|folder| save_snapshots::game_file(&folder))
    {
        Ok(path) => path,
        Err(error) => return serde_json::json!({"ok":false,"error":error}),
    };
    let Some(backup_root) = save_backup_root() else {
        return serde_json::json!({"ok": false, "error": "找不到备份目录"});
    };
    stage_offline_candidate(
        source,
        &backup_root,
        slot,
        kind,
        target_id,
        value,
        expected_sha256,
        increment,
    )
}

fn stage_offline_candidate(
    source: std::path::PathBuf,
    backup_root: &std::path::Path,
    slot: String,
    kind: &str,
    target_id: String,
    value: i64,
    expected_sha256: Option<String>,
    increment: bool,
) -> serde_json::Value {
    let Ok(mut data) = std::fs::read(&source) else {
        return serde_json::json!({"ok": false, "error": "读不到存档文件"});
    };
    let magic = read_u32_at(&data, 0).unwrap_or(0);
    let version = read_u32_at(&data, 4).unwrap_or(0);
    if !SAVE_MAGICS.contains(&magic) || version != SAVE_VERSION {
        return serde_json::json!({"ok": false, "error": "存档魔数或版本不支持"});
    }
    let (offset, original) = match offline_find_target(&data, kind, &target_id) {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let original_sha = save_snapshots::digest(&data);
    if expected_sha256.as_ref().is_some_and(|v| v != &original_sha) {
        return serde_json::json!({"ok":false,"error":"显示的存档已变化，请重新读取"});
    }
    let add = value;
    if increment && add <= 0 {
        return serde_json::json!({"ok":false,"error":"增量必须是正整数"});
    }
    let value = if increment {
        original.saturating_add(add)
    } else {
        value
    };
    let limit = if kind == "inventory" {
        2_000_000_000
    } else {
        2
    };
    if !(0..=limit).contains(&value) {
        return serde_json::json!({"ok":false,"error":format!("目标值必须在 0 到 {limit} 之间")});
    }
    let progress = if kind == "technology" {
        match save_project::transition(&mut data, offset, original, value) {
            Ok(pair) => Some(pair),
            Err(error) => return serde_json::json!({"ok":false,"error":error}),
        }
    } else {
        let Some(field) = data.get_mut(offset..offset + 4) else {
            return serde_json::json!({"ok":false,"error":"目标记录不完整"});
        };
        field.copy_from_slice(&(value as u32).to_le_bytes());
        None
    };
    if offline_find_target(&data, kind, &target_id) != Ok((offset, value))
        || progress.is_some_and(|(_, next)| {
            save_tech_payload(&data, offset).map(|record| record.0.to_bits())
                != Some(next.to_bits())
        })
    {
        return serde_json::json!({"ok":false,"error":"候选记录回读不一致"});
    }
    let candidate_dir = backup_root.join("candidates");
    if std::fs::create_dir_all(&candidate_dir).is_err() {
        return serde_json::json!({"ok": false, "error": "创建候选目录失败"});
    }
    let token = save_snapshots::unique_id();
    let candidate = candidate_dir.join(format!("{token}.sav"));
    let Ok(mut guard) = OFFLINE_EDIT_TOKENS.lock() else {
        return serde_json::json!({"ok":false,"error":"无法保存候选预览"});
    };
    let written = std::fs::File::create_new(&candidate)
        .and_then(|mut file| std::io::Write::write_all(&mut file, &data));
    if written.is_err() || std::fs::read(&candidate).ok().as_ref() != Some(&data) {
        return serde_json::json!({"ok":false,"error":"候选文件写入或回读失败"});
    }
    let now = now_ms();
    guard.retain(|_, old| {
        if old.expires <= now {
            let _ = std::fs::remove_file(&old.path);
        }
        old.expires > now
    });
    guard.insert(
        token.clone(),
        save_snapshots::Candidate {
            source: source.clone(),
            original: original_sha,
            staged: save_snapshots::digest(&data),
            slot: slot.clone(),
            path: candidate.clone(),
            expires: now + 600_000,
        },
    );
    serde_json::json!({
        "ok": true,
        "token": token,
        "slot": slot,
        "kind": kind,
        "target_id": target_id,
        "original": original,
        "candidate": value,
        "original_progress": progress.map(|p| p.0),
        "candidate_progress": progress.map(|p| p.1),
        "grant": increment.then(|| serde_json::json!({"add":add,"current":original,"target":value})),
        "source": source.display().to_string(),
        "candidate_file": candidate.display().to_string(),
        "expires_in_ms": 600_000,
        "warning": "确认时才会写进真存档，并先生成恢复前快照；确认短语是 APPLY"
    })
}

/// `confirm_offline_save_edit` —— 把候选副本提升为真存档。
#[tauri::command(rename_all = "snake_case")]
fn confirm_offline_save_edit(slot: String, token: String, phrase: String) -> serde_json::Value {
    save_snapshots::answer((|| {
        let _guard = save_snapshots::WRITE
            .try_lock()
            .map_err(|_| "正在处理另一项存档操作")?;
        let candidate = OFFLINE_EDIT_TOKENS
            .lock()
            .map_err(|_| "无法核对预览")?
            .remove(&token)
            .ok_or("候选已失效，请重新预览")?;
        let result = if candidate.slot != slot || candidate.expires <= now_ms() || phrase != "APPLY"
        {
            Err("确认无效、槽位不符或候选已过期".to_string())
        } else if let Some(root) = save_backup_root() {
            save_snapshots::commit_edit(&root, &save_roots(), &candidate, save_snapshots::offline)
        } else {
            Err("找不到备份目录".into())
        };
        let _ = std::fs::remove_file(&candidate.path);
        result
    })())
}

/// `get_offline_save_data` —— 不开游戏、只读存档里的物品表。
#[tauri::command(rename_all = "snake_case")]
fn get_offline_save_data(
    slot: String,
    include_zero: Option<bool>,
    root_index: Option<usize>,
    profile: Option<String>,
    file: Option<String>,
) -> serde_json::Value {
    let roots = save_roots();
    let selected = match root_index {
        Some(index) => match roots.get(index).and_then(|p| p.to_str()) {
            Some(root) if profile.as_deref().is_none_or(|p| p == root) => Some(root),
            _ => return serde_json::json!({"ok":false,"error":"存档来源已变化"}),
        },
        None => profile.as_deref(),
    };
    let folder = match save_snapshots::folder(&slot, selected) {
        Ok(folder) => folder,
        Err(error) => return serde_json::json!({"ok":false,"error":error}),
    };
    let root_index = roots
        .iter()
        .position(|root| Some(root.as_path()) == folder.parent());
    let target = match file.as_deref() {
        Some(name) => folder
            .parent()
            .and_then(|p| p.to_str())
            .ok_or_else(|| "无法确定存档目录".to_string())
            .and_then(|root| save_map::grid_file(&roots, root, &slot, name)),
        None => save_snapshots::game_file(&folder),
    };
    let path = match target {
        Ok(path) => path,
        Err(error) => return serde_json::json!({"ok":false,"error":error}),
    };
    read_offline_file(&path, slot, root_index, include_zero)
}

fn read_offline_file(
    path: &std::path::Path,
    slot: String,
    root_index: Option<usize>,
    include_zero: Option<bool>,
) -> serde_json::Value {
    let Some(data) = save_map::stable_file(path) else {
        return serde_json::json!({"ok": false, "error": "无法稳定读取存档文件"});
    };
    let magic = read_u32_at(&data, 0).unwrap_or(0);
    let version = read_u32_at(&data, 4).unwrap_or(0);
    let file = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("");
    if let Err(error) = save_tables::check(&data, Some(file)) {
        return serde_json::json!({
            "ok": false,
            "error": error,
            "header": {
                "magic_hex": format!("0x{magic:08X}"),
                "version": version
            }
        });
    }
    let best = match save_table(&data, false) {
        Ok(rows) => rows,
        Err(error) => return serde_json::json!({"ok":false,"error":error}),
    };
    let tech = save_table(&data, true);
    let technology_error = tech.as_ref().err().cloned();
    let technology: Vec<serde_json::Value> = tech
        .unwrap_or_default()
        .into_iter()
        .map(|row| {
            serde_json::json!({
                "id":row.id, "title":tech_catalog::embedded_title(&row.id), "progress":row.progress, "state":row.value,
                "state_text":match row.value { 0 => "锁定", 1 => "可研究", _ => "已完成" }
            })
        })
        .collect();
    let include_zero = include_zero.unwrap_or(false);
    let display_names = item_display_names(&read_config());
    let total = best.len();
    let entries: Vec<serde_json::Value> = best
        .into_iter()
        .filter(|row| include_zero || row.value != 0)
        .map(|row| {
            serde_json::json!({
                "id":row.id, "quantity":row.value,
                "title":display_names.get(&row.id.to_ascii_lowercase()).unwrap_or(&row.id)
            })
        })
        .collect();
    serde_json::json!({
        "ok": true,
        "slot": slot,
        "root_index": root_index,
        "sha256": save_snapshots::digest(&data),
        "size": data.len(),
        "path": path.display().to_string(),
        "file": file,
        "copy_only": version != SAVE_VERSION || !file.eq_ignore_ascii_case("game1.sav"),
        "header": {
            "magic_hex": format!("0x{magic:08X}"),
            "version": version
        },
        "chain_length": total,
        "display_count": entries.len(),
        "entries": entries,
        "technology_error": technology_error,
        "technology_count": technology.len(),
        "technology": technology,
        "note": "只读存档文件；物品表与技术树都来自存档本身"
    })
}

/// ── 特殊实体目录（F060 的读取部分）──────────────────────────────────/// 特殊实体目录（源码 `SPECIAL_ENTITY_DEFINITIONS`，57 项）。
/// 只是「可以用原生 AddItemInstance 放置的候选」，不是「当前地图上有什么」。
const SPECIAL_ENTITY_DEFINITIONS: [(&str, &str, &str, bool, &str); 57] = [
    (
        "dragon_egg",
        "龙蛋",
        "龙类 / 孵化",
        true,
        "通过游戏原生 AddItemInstance 放置；孵化行为由游戏自身管理。",
    ),
    (
        "beetle_nest",
        "甲虫巢",
        "生物巢穴",
        true,
        "原生实体候选；游戏可能自行处理动画与生物行为。",
    ),
    (
        "beetle_egg",
        "甲虫卵",
        "生物巢穴",
        true,
        "原生实体候选；生成后可能进入游戏的孵化或事件流程。",
    ),
    (
        "octopus_nest",
        "章鱼巢穴",
        "生物巢穴",
        true,
        "原生实体候选；可能产生敌对生物，请在空旷位置测试。",
    ),
    (
        "rat_nest",
        "鼠巢",
        "生物巢穴",
        true,
        "原生巢穴实体候选；生物生成逻辑由游戏自行管理。",
    ),
    (
        "animal_trap",
        "动物陷阱",
        "交互装置",
        true,
        "通过游戏原生 ItemEntity 放置；捕获逻辑由游戏管理。",
    ),
    (
        "wooden_trap",
        "木制陷阱",
        "交互装置",
        true,
        "原生陷阱实体候选；触发逻辑由游戏管理。",
    ),
    (
        "iron_trap",
        "铁制陷阱",
        "交互装置",
        true,
        "原生陷阱实体候选；触发逻辑由游戏管理。",
    ),
    (
        "slime_trap",
        "史莱姆陷阱",
        "交互装置",
        true,
        "原生陷阱实体候选；请在空旷位置测试。",
    ),
    (
        "snow_globe",
        "雪景球",
        "装饰 / 交互",
        true,
        "原生装饰实体候选。",
    ),
    (
        "ice_tree",
        "冰树",
        "装饰 / 植物",
        true,
        "原生装饰实体候选。",
    ),
    (
        "new_year_tree",
        "新年树",
        "装饰 / 植物",
        true,
        "原生节日装饰实体候选。",
    ),
    (
        "boost_chest",
        "增益宝箱",
        "交互容器",
        true,
        "原生宝箱实体候选；奖励内容由游戏自行初始化。",
    ),
    (
        "goblin_chest",
        "哥布林宝箱",
        "交互容器",
        true,
        "原生宝箱实体候选；奖励内容由游戏自行初始化。",
    ),
    (
        "chest_lev1_coop",
        "一级合作宝箱",
        "交互容器",
        true,
        "原生宝箱实体候选；内容由游戏自身初始化。",
    ),
    (
        "scroll_chest",
        "卷轴宝箱",
        "交互容器",
        true,
        "原生宝箱实体候选；内容由游戏自身初始化。",
    ),
    (
        "evil_chest",
        "邪恶宝箱",
        "交互容器",
        true,
        "原生宝箱实体候选；可能带有事件或敌对逻辑。",
    ),
    (
        "wine_barrel_dlc",
        "酒桶（DLC）",
        "装饰 / 容器",
        true,
        "原生 DLC 装饰实体候选；未安装对应内容时游戏可能不加载该资源。",
    ),
    (
        "exploding_barrel",
        "爆炸桶",
        "交互装置",
        true,
        "原生交互实体候选；可能爆炸，请在空旷位置测试。",
    ),
    (
        "biome1_crystal",
        "生物群系水晶",
        "特殊装饰",
        true,
        "原生水晶实体候选。",
    ),
    (
        "dig_machine_crystal",
        "挖掘机水晶",
        "特殊装饰",
        true,
        "原生水晶实体候选；效果由游戏自身处理。",
    ),
    (
        "large_crystal_of_the_main_hall",
        "大厅大型水晶",
        "特殊装饰",
        true,
        "原生大型水晶实体候选。",
    ),
    (
        "melting_plant_01",
        "熔融植物一型",
        "装饰 / 植物",
        true,
        "原生环境植物实体候选。",
    ),
    (
        "melting_plant_02",
        "熔融植物二型",
        "装饰 / 植物",
        true,
        "原生环境植物实体候选。",
    ),
    (
        "home",
        "主仓库",
        "功能建筑",
        true,
        "使用游戏原生实体生成；生成后请保存并重进当前存档，仓库关联由游戏加载流程完成。",
    ),
    (
        "portal",
        "主传送门",
        "功能传送门",
        true,
        "使用游戏原生实体生成；生成后请保存并重进当前存档，传送门关联由游戏加载流程完成。",
    ),
    (
        "alien_capsule_broken",
        "异星破损舱",
        "功能实体",
        true,
        "原生实体；删除时会走游戏对象管理器的完整移除流程。",
    ),
    (
        "elf_mine_table",
        "精灵矿井石桌",
        "功能实体",
        true,
        "原生实体；请在空旷位置测试。",
    ),
    (
        "service_sand_temple",
        "沙漠神庙服务对象",
        "功能实体",
        true,
        "原生服务实体；请在空旷位置测试。",
    ),
    (
        "shop",
        "哥布林商店",
        "功能建筑",
        true,
        "已通过原生生成验证；生成后请重进当前存档，商店交互会由游戏完成初始化。",
    ),
    (
        "lighthouse",
        "灯塔",
        "功能建筑",
        true,
        "已通过原生生成验证；生成后重进存档以完成游戏功能初始化。",
    ),
    (
        "goblin_camp",
        "哥布林营地",
        "功能据点",
        true,
        "已验证；生成后重进存档，营地逻辑由游戏接管。",
    ),
    (
        "totem",
        "图腾",
        "功能据点",
        true,
        "已验证；生成后重进存档以完成初始化。",
    ),
    (
        "god_altar",
        "神坛",
        "功能据点",
        true,
        "已验证；生成后重进存档以完成初始化。",
    ),
    (
        "frostling_camp",
        "冰霜营地",
        "功能据点",
        true,
        "已验证；生成后重进存档，营地逻辑由游戏接管。",
    ),
    (
        "cave_goblins_camp",
        "洞穴哥布林营地",
        "功能据点",
        true,
        "已验证；生成后重进存档，营地逻辑由游戏接管。",
    ),
    (
        "home_add",
        "附加仓库",
        "功能建筑",
        true,
        "已验证；作为附加仓库生成，重进存档后由游戏完成初始化。",
    ),
    (
        "mana_generator",
        "法力发生器",
        "功能建筑",
        true,
        "已验证；生成后重进存档以完成游戏功能初始化。",
    ),
    (
        "static_portal",
        "静态传送门",
        "功能传送门",
        true,
        "已验证；生成后重进存档以完成游戏功能初始化。",
    ),
    (
        "prison_door",
        "监狱门",
        "功能门",
        true,
        "已验证；生成后重进存档以完成游戏功能初始化。",
    ),
    (
        "ancient_door",
        "远古门",
        "功能门",
        true,
        "已验证；生成后重进存档以完成游戏功能初始化。",
    ),
    (
        "sand_room_door",
        "沙漠房间门",
        "功能门",
        true,
        "已验证；生成后重进存档以完成游戏功能初始化。",
    ),
    (
        "sand_rune_door",
        "沙漠符文门",
        "功能门",
        true,
        "已验证；生成后重进存档以完成游戏功能初始化。",
    ),
    (
        "alien_door",
        "异星门",
        "功能门",
        true,
        "已验证；生成后重进存档以完成游戏功能初始化。",
    ),
    (
        "pandora_chest",
        "潘多拉盒子",
        "事件实体",
        true,
        "已验证；事件派发由游戏处理，生成后重进存档再使用。",
    ),
    (
        "portal_shard",
        "传送门碎片",
        "任务 / 传送门",
        true,
        "已验证；生成后重进存档以完成游戏功能初始化。",
    ),
    (
        "pirate_ship",
        "海盗船",
        "功能建筑",
        true,
        "已验证；生成后重进存档以完成游戏功能初始化。",
    ),
    (
        "pirate_cannon",
        "海盗炮",
        "功能建筑",
        true,
        "已验证；生成后重进存档以完成游戏功能初始化。",
    ),
    (
        "shop_elf",
        "精灵商店",
        "功能建筑",
        true,
        "已验证；生成后重进存档，商店交互会由游戏完成初始化。",
    ),
    (
        "ww_elf_merchant",
        "精灵商人",
        "功能建筑",
        true,
        "已验证；生成后重进存档以完成游戏功能初始化。",
    ),
    (
        "dark_elfs_altar",
        "暗精灵祭坛",
        "功能据点",
        true,
        "已验证；生成后重进存档以完成游戏功能初始化。",
    ),
    (
        "dark_elfs_portal",
        "暗精灵传送门",
        "功能传送门",
        true,
        "已验证；生成后重进存档以完成游戏功能初始化。",
    ),
    (
        "dwarf_kind_portal",
        "矮人王国传送门",
        "功能传送门",
        true,
        "已验证；生成后重进存档以完成游戏功能初始化。",
    ),
    (
        "tf_elf_portal",
        "双堡垒精灵传送门",
        "功能传送门",
        true,
        "已验证；生成后重进存档以完成游戏功能初始化。",
    ),
    (
        "tf_dwarf_portal",
        "双堡垒矮人传送门",
        "功能传送门",
        true,
        "已验证；生成后重进存档以完成游戏功能初始化。",
    ),
    (
        "tf_level_portal",
        "双堡垒关卡传送门",
        "功能传送门",
        true,
        "已验证；生成后重进存档以完成游戏功能初始化。",
    ),
    (
        "pyramid_spawner",
        "金字塔生成器",
        "敌对据点",
        true,
        "慎用：已验证，但会持续产生大量怪物并可能显著影响性能和存档。",
    ),
];
/// The catalog stays available even when a world scan is incomplete.
#[tauri::command(async)]
fn get_special_entity_catalog() -> serde_json::Value {
    let live = world_objects::scan_map_world_objects(Some(false));
    let mut live_counts: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
    let entities = live["signature"].as_str().and_then(|signature| {
        let pid = u32::try_from(live["pid"].as_u64()?).ok()?;
        world_objects::complete_scan(&live, pid, signature)
    });
    let live_ok = entities.is_some();
    let mut connected = ctw_memory::LiveProcess::attach(GAME_EXE).ok();
    let current = connected
        .as_ref()
        .is_some_and(|p| p.read_only_build() == Some(ctw_memory::STEAM_27594712));
    let ready = live_ok
        && connected.as_ref().is_some_and(|p| live["pid"] == p.pid)
        && live["world_session"]
            .as_str()
            .is_some_and(|s| s.len() == 64);
    let placement = special_entities::placement_status(connected.as_ref(), ready);
    // Read all registered item kinds once, including types with no live
    // instances. Keep missing, ambiguous and temporarily unreadable distinct.
    let definitions=connected.as_mut().filter(|_|current && ready).and_then(|p|{
        let base=p.base;
        let dim=map_dimensions(p,base).ok()?;
        let defs=world_objects::catalog_items(p,dim.1,SPECIAL_ENTITY_DEFINITIONS.iter().map(|v| v.0)).ok()?;
        (map_source_unchanged(p,base,dim) &&
            live["world_session"]==world_session::identity(p.pid,base,dim)).then_some(defs)
    });
    let can_place=ready && placement["ready"]==true && definitions.is_some();
    for entity in entities.unwrap_or_default(){
        if let Some(id)=entity["id"].as_str(){*live_counts.entry(id.to_string()).or_insert(0)+=1;}
    }
    let rows: Vec<serde_json::Value> = SPECIAL_ENTITY_DEFINITIONS.iter()
        .map(|&(id,name,category,supported,note)|{
            let rule=special_entities::policy::rule(id);
            let typed=current && supported && rule.is_some();
            let single=rule.is_some_and(|r|r.single_only);
            let available=definitions.as_ref().map(|all| matches!(all.get(id),Some(Some(_))));
            let conflict=definitions.as_ref().is_some_and(|all|matches!(all.get(id),Some(None)));
            let protected=special_entities::policy::protected_reason(id,entities.unwrap_or_default());
            let reason=if !current {""} else if !typed {"该类型尚未接入当前版本。"}
                else if !ready {"请先加载当前世界。"}
                else if conflict {"本局有多份同名定义，请核对启用的内容。"}
                else if available==Some(false) {"本局没有加载此对象定义。"}
                else if definitions.is_none() {"暂时无法核对本局对象定义，请刷新。"}
                else if let Some(s)=protected {s}
                else if !can_place {placement["message"].as_str().unwrap_or("放置入口暂不可用。")}
                else {""};
            let spawn=typed && can_place && available==Some(true) && protected.is_none();
            let remove=typed && ready && available==Some(true) && special_entities::policy::removable(id)
                && entities.unwrap_or_default().iter().any(|o|o["id"]==id && o["removable"]==true);
            serde_json::json!({
                "id":id,"name":name,"category":category,"supported":supported,
                "group":rule.map_or(category,|r|r.group),
                "single_only":single,"batch_allowed":!single,
                "live_type":typed, "live_spawn":spawn,"live_remove":remove,
                "live_copy":spawn && special_entities::policy::copyable(id),
                "provenance":typed.then_some("游戏内直接放置"),
                "note":if current{rule.map_or("保留本局定位与存档排布。",|r|r.note)}else{note},
                "warning":rule.map_or("",|r|r.warning),"disabled_reason":reason,
                "can_fall":rule.is_some_and(|r|r.can_fall),
                "breaks_on_fall":rule.is_some_and(|r|r.breaks_on_fall),
                "available":available,
                "live_count": if live_ok {Some(live_counts.get(id).copied().unwrap_or(0))}else{None},
            })
        }).collect();
    let mut categories: std::collections::HashMap<&str, i64> = std::collections::HashMap::new();
    for (_, _, category, _, _) in SPECIAL_ENTITY_DEFINITIONS.iter() {
        *categories.entry(category).or_insert(0) += 1;
    }
    let mut by_category: Vec<serde_json::Value> = categories
        .into_iter()
        .map(|(key, count)| serde_json::json!({"category": key, "count": count}))
        .collect();
    by_category.sort_by(|left, right| {
        right["count"]
            .as_i64()
            .unwrap_or(0)
            .cmp(&left["count"].as_i64().unwrap_or(0))
    });
    serde_json::json!({
        "ok": true,
        "count": rows.len(),
        "categories": by_category,
        "rows": rows,
        "pid":live["pid"],
        "build":connected.as_ref().and_then(|p|p.read_only_build()),
        "world_session":live["world_session"],
        "signature":live["signature"],
        "placement":placement,
        // Reuse the same world sample as the per-type counts. The preview
        // does not need object addresses or a second scan of the map.
        "occupied_cells":entities.map(|rows| rows.iter().map(|v| {
            [&v["col"], &v["row"]]
        }).collect::<Vec<_>>()),
        "live_scan_ok": live_ok,
        "live_scan_error": if live_ok { None } else { Some(live["error"].as_str().unwrap_or("对象数据不完整")) },
        "note": "目录来自内嵌实体表，live_count 来自当前 World 独立对象扫描"
    })
}

/// ── 结构目录（F057 的读取部分）──────────────────────────────────────
///
/// 结构目录来自 Python 版随程序内嵌的资源快照，不依赖游戏目录。
/// 放置时仍由游戏读取 `Levels/` 下的 `.map` 文件。

/// 实时资料跟随当前进程，手动指定的目录只用于独立文件。
fn find_game_directory() -> Option<std::path::PathBuf> {
    local_data::runtime_root()
}

#[tauri::command]
fn get_structure_catalog() -> serde_json::Value {
    let Ok(entries) = serde_json::from_str::<
        Vec<(
            String,
            u32,
            u32,
            bool,
            u64,
            String,
            String,
            String,
            [u32; 4],
            u32,
        )>,
    >(include_str!("data/structure_templates.json")) else {
        return serde_json::json!({"ok": false, "error": "内嵌结构目录无法解析"});
    };
    let mut rows: Vec<serde_json::Value> = Vec::new();
    let mut categories: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
    for (name, width, height, header_ok, size, label, category, category_id, bounds, version) in
        entries
    {
        if !name.to_lowercase().ends_with(".map") {
            continue;
        }
        // 可放置：纯 ASCII 且不超过 0x200 字节
        let placeable = name.is_ascii() && name.len() <= 0x200;
        *categories.entry(category_id.clone()).or_insert(0) += 1;
        rows.push(serde_json::json!({
            "file": name,
            "category": category,
            "category_id": category_id,
            "name": label,
            "placeable": placeable,
            "preview_only": !placeable,
            "width": width,
            "height": height,
            "header_ok": header_ok,
            "bounds": bounds,
            "template_version": version,
            "fixture_terms": structure_sites::generation::fixture_lookup(&name),
            "fixture_group": structure_sites::generation::fixture_group(&name),
            "size": size,
            "source": "modifier-embedded",
            "game_file_available": null
        }));
    }
    rows.sort_by(|left, right| {
        left["file"]
            .as_str()
            .unwrap_or("")
            .to_lowercase()
            .cmp(&right["file"].as_str().unwrap_or("").to_lowercase())
    });
    let mut by_category: Vec<serde_json::Value> = categories
        .into_iter()
        .map(|(key, count)| serde_json::json!({"category_id": key, "count": count}))
        .collect();
    by_category.sort_by(|left, right| {
        right["count"]
            .as_i64()
            .unwrap_or(0)
            .cmp(&left["count"].as_i64().unwrap_or(0))
    });
    serde_json::json!({
        "ok": true,
        "count": rows.len(),
        "categories": by_category,
        "rows": rows,
        "source": "modifier-embedded",
        "note": "模板网格来自内嵌目录，不代表地图上的逐格归属。放置前仍需确认游戏资源。"
    })
}

#[cfg(test)]
mod structure_catalog_tests {
    #[test]
    fn embedded_catalog_has_dimensions_and_does_not_need_game_directory() {
        let result = super::get_structure_catalog();
        assert_eq!(result["ok"], true);
        assert_eq!(result["source"], "modifier-embedded");
        let rows = result["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 1367);
        let portal = rows
            .iter()
            .find(|row| row["file"] == "primal_portal.map")
            .unwrap();
        assert_eq!(portal["width"], 56);
        assert_eq!(portal["height"], 21);
        assert_eq!(portal["bounds"], serde_json::json!([3, 5, 52, 17]));
        assert_eq!(portal["template_version"], 629);
        let thin = rows
            .iter()
            .find(|row| row["file"] == "mnt_ceiling_1x6_01.map")
            .unwrap();
        assert_eq!(thin["width"], 1);
        assert_eq!(thin["height"], 6);
        let room = rows
            .iter()
            .find(|row| row["file"] == "aliens_room_1.map")
            .unwrap();
        assert_eq!(
            (room["width"].as_u64(), room["height"].as_u64()),
            (Some(30), Some(30))
        );
        assert_eq!(room["name"], "异星房间 · 1");
        assert_eq!(room["category"], "异星房间");
        let test_room = rows.iter().find(|row| row["file"] == "t.map").unwrap();
        assert_eq!(test_room["category_id"], "test");
        assert_eq!(room["game_file_available"], serde_json::Value::Null);
    }
}

/// ── 地图标记点（F054 的配置部分）────────────────────────────────────
///
/// 按明确选择的槽位分组，保存时核对用户上次读到的列表。
#[tauri::command(rename_all = "snake_case")]
fn get_map_pins(map_key: String) -> serde_json::Value {
    match map_pins::read(&map_key) {
        Ok(pins) => {
            serde_json::json!({"ok": true, "map_key": map_key, "count": pins.len(), "pins": pins})
        }
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

#[tauri::command(rename_all = "snake_case")]
fn save_map_pins(
    map_key: String,
    pins: Vec<serde_json::Value>,
    expected: Vec<serde_json::Value>,
) -> serde_json::Value {
    match map_pins::save(&map_key, &expected, &pins) {
        Ok(saved) => {
            serde_json::json!({"ok": true, "map_key": map_key, "count": saved.len(), "pins": saved})
        }
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

// F044. Names and toggle values are shared with the local trial page.
const OTHER_FEATURE_PATCHES: [world_effects::Effect; 9] = [
    (
        "infinite_items",
        "无限物品",
        &[(0x829CE7, &[0x4F], &[0x4E])],
    ),
    ("mega_xp", "超级经验", &[(0x31CFFB, &[0x8C], &[0x8D])]),
    (
        "portal_mana",
        "传送门法力不减",
        &[(0x5C3CC7, &[0x76], &[0x77])],
    ),
    (
        "infinite_health",
        "矮人无敌",
        &[(
            0x8134F6,
            &[0x0F, 0x86, 0xC8, 0x00, 0x00, 0x00],
            &[0x90, 0x90, 0x90, 0x90, 0x90, 0x90],
        )],
    ),
    // Scene visibility uses the native render setting, never an instruction patch.
    (world_effects::visibility::KEY, "全图可见", &[]),
    (
        "instant_tech",
        "科技瞬间完成",
        &[(0x65110E, &[0x72, 0x0E], &[0x90, 0x90])],
    ),
    ("no_hunger", "不会饥饿", &[(0x8133FC, &[0x5E], &[0x5C])]),
    ("infinite_mana", "法力不减", &[(0x43E5ED, &[0x82], &[0x83])]),
    (
        "fast_climb",
        "快速攀爬",
        &[(0x804B7E, &[0x87], &[0x8F]), (0x804B90, &[0x87], &[0x8F])],
    ),
];

#[tauri::command(async)]
fn relocate_other_feature_offsets() -> serde_json::Value {
    world_effects::refresh()
}

#[tauri::command(async, rename_all = "snake_case")]
fn toggle_other_feature(
    key: String,
    enabled: bool,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
) -> serde_json::Value {
    world_effects::toggle(key, enabled, expected_pid, expected_world_session)
        .unwrap_or_else(|error| serde_json::json!({"ok":false,"error":error}))
}

#[tauri::command(async)]
fn get_other_features() -> serde_json::Value {
    world_effects::catalog()
}

/// ── 法术参数（F039 的定义表部分）────────────────────────────────────
///
/// 定义与默认值用于离线展示。get_magic_items 逐字段补充本局读数。
/// 未能定位的字段保留 located=false，避免混淆默认值和实机值。
const MAGIC_DEFS: [(&str, &str, &[(&str, &str, &str, f64)]); 12] = [
    (
        "magic_portal",
        "魔法传送门",
        &[
            ("time", "持续时间", "int", 240.0),
            ("use_mana", "法力消耗", "int", 2.0),
            ("radius", "放置范围", "int", 1.0),
        ],
    ),
    (
        "magic_light",
        "魔法之光",
        &[
            ("time", "持续时间", "int", 180.0),
            ("radius", "放置范围", "int", 1.0),
            ("use_mana", "法力消耗", "int", 1.0),
        ],
    ),
    (
        "magic_forest",
        "魔法森林",
        &[
            ("count", "生成数量", "int", 5.0),
            ("use_mana", "法力消耗", "int", 4.0),
        ],
    ),
    (
        "magic_compas",
        "魔法罗盘",
        &[
            ("time", "持续时间", "int", 180.0),
            ("use_mana", "法力消耗", "int", 10.0),
        ],
    ),
    (
        "magic_horn",
        "魔法号角",
        &[
            ("time", "持续时间", "int", 180.0),
            ("use_mana", "法力消耗", "int", 0.0),
        ],
    ),
    (
        "magic_imp",
        "召唤小鬼",
        &[
            ("use_mana", "法力消耗", "int", 3.0),
            ("count", "召唤数量", "int", 10.0),
            ("max_count", "最大数量", "int", 20.0),
        ],
    ),
    (
        "magic_fireball",
        "火球术",
        &[
            ("healt", "伤害", "float", -1.8),
            ("radius", "爆炸半径", "int", 2.0),
            ("count", "火球数量", "int", 5.0),
            ("use_mana", "法力消耗", "int", 5.0),
        ],
    ),
    (
        "magic_icearrow",
        "冰箭术",
        &[
            ("radius", "作用半径", "int", 2.0),
            ("count", "箭矢数量", "int", 5.0),
            ("healt", "伤害", "int", 15.0),
            ("use_mana", "法力消耗", "int", 5.0),
            ("time", "持续时间", "int", 5.0),
        ],
    ),
    (
        "magic_transform",
        "变形魔法",
        &[
            ("healt", "效果强度", "int", 6.0),
            ("radius", "作用半径", "int", 2.0),
        ],
    ),
    (
        "magic_rain",
        "降雨魔法",
        &[("use_mana", "法力消耗", "int", 3.0)],
    ),
    (
        "magic_collect",
        "收集魔法",
        &[
            ("use_mana", "法力消耗", "int", 3.0),
            ("time", "持续时间", "int", 6.0),
            ("radius", "收集半径", "int", 5.0),
        ],
    ),
    (
        "magic_explosion",
        "爆炸魔法",
        &[
            ("use_mana", "法力消耗", "int", 20.0),
            ("radius", "爆炸半径", "int", 2.0),
            ("attack", "攻击力", "int", 10.0),
        ],
    ),
];

/// `get_magic_items` —— 法术目录（定义表 + 默认值）。
///
/// `ok: false` + `state: "unsupported"` 是如实反映「地址还没定位」，
/// 不把默认值冒充成运行时读数。
#[tauri::command(async)]
fn get_magic_items() -> serde_json::Value {
    // 并行扫描：内部自己 attach，不在这里建 Game。
    // 实测 8 线程 236ms，串行要 529ms —— 比 Python 的 314ms 还快。
    let mut owner = ctw_memory::LiveProcess::attach(GAME_EXE).ok();
    let initial = owner.as_mut().and_then(world_session::source);
    let scan_error = match ctw_game::scan_magic_items_parallel(GAME_EXE, 8) {
        Ok(items) => {
            let by_id: std::collections::HashMap<&str, &ctw_game::MagicItem> =
                items.iter().map(|item| (item.id, item)).collect();
            let list: Vec<serde_json::Value> = MAGIC_DEFS
                .iter()
                .map(|(id, title, fields)| {
                    let located = by_id.get(id);
                    let field_rows: Vec<serde_json::Value> = fields
                        .iter()
                        .map(|(name, label, kind, default)| {
                            // 找到就填真实值，找不到明确标 located=false
                            let hit = located.and_then(|item| {
                                item.fields.iter().find(|field| field.name == *name)
                            });
                            match hit {
                                Some(field) => serde_json::json!({
                                    "name": name,
                                    "label": label,
                                    "type": kind,
                                    "default": default,
                                    "value": field.value,
                                    "address": format!("0x{:X}", field.address),
                                    "located": true
                                }),
                                None => serde_json::json!({
                                    "name": name,
                                    "label": label,
                                    "type": kind,
                                    "default": default,
                                    "value": serde_json::Value::Null,
                                    "address": serde_json::Value::Null,
                                    "located": false
                                }),
                            }
                        })
                        .collect();
                    serde_json::json!({
                        "id": id,
                        "title": title,
                        "located": located.is_some(),
                        "record": located
                            .map(|item| format!("0x{:X}", item.record))
                            .unwrap_or_default(),
                        "score": located.map(|item| item.score).unwrap_or(0),
                        "fields": field_rows
                    })
                })
                .collect();
            let located_count = list.iter().filter(|row| row["located"] == true).count();
            let pid = owner.as_ref().map(|p| p.pid);
            let world_session = owner.as_mut().and_then(world_session::source);
            if world_session != initial || pid.is_none() {
                return serde_json::json!({"ok":false,"state":"stale","error":"读取期间存档变化，请刷新法术列表"});
            }
            if let (Some(pid), Some(world), Some(item)) =
                (pid, world_session.as_deref(), by_id.get("magic_collect"))
            {
                magic_collect::remember_collect(pid, world, item.record);
            }
            return serde_json::json!({
                "ok": located_count > 0,
                "state": if located_count == MAGIC_DEFS.len() { "ready" } else { "partial" },
                "count": list.len(),
                "located_count": located_count,
                "items": list,
                "pid": pid,
                "world_session": world_session,
                "error": if located_count == 0 {
                    serde_json::Value::String("没有定位到法术参数（可能未进入存档）".to_string())
                } else {
                    serde_json::Value::Null
                }
            });
        }
        Err(error) => error,
    };
    serde_json::json!({
        "ok": false,
        "state": "unsupported",
        "count": MAGIC_DEFS.len(),
        "located_count": 0,
        "items": static_magic_items(),
        "error": scan_error
    })
}

/// 静态定义表（扫描失败时的兜底，明确标注未定位）。
fn static_magic_items() -> Vec<serde_json::Value> {
    MAGIC_DEFS
        .iter()
        .map(|(id, title, fields)| {
            let list: Vec<serde_json::Value> = fields
                .iter()
                .map(|(name, label, kind, default)| {
                    serde_json::json!({
                        "name": name,
                        "label": label,
                        "type": kind,
                        "default": default,
                        "value": serde_json::Value::Null,
                        "address": serde_json::Value::Null,
                        "located": false
                    })
                })
                .collect();
            serde_json::json!({
                "id": id,
                "title": title,
                "located": false,
                "fields": list
            })
        })
        .collect()
}

/// 改一个法术字段。
///
/// **不接受前端给的地址** —— 每次都重新扫描定位，再按定义算出字段地址。
#[tauri::command(async, rename_all = "snake_case")]
fn set_magic_value(
    magic_id: String,
    field: String,
    value: f64,
    expected_pid: u32,
    expected_world_session: String,
) -> serde_json::Value {
    let owner = match world_session::World::new(expected_pid, expected_world_session) {
        Ok(owner) => owner,
        Err(error) => return serde_json::json!({"ok":false, "error":error}),
    };
    if !value.is_finite() || value.abs() > 100000.0 {
        return serde_json::json!({"ok":false,"error":"法术参数超出范围"});
    }
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(handle) => handle,
        Err(error) => return serde_json::json!({"ok":false,"error":error.to_string()}),
    };
    if let Err(error) = owner.check(&mut process) {
        return serde_json::json!({"ok":false,"state":"stale","error":error});
    }
    let base = process.base;
    let mut game = ctw_game::Game::new(&mut process, base);
    let items = match game.scan_magic_items() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let Some(item) = items.iter().find(|entry| entry.id == magic_id) else {
        return serde_json::json!({
            "ok": false,
            "error": format!("没有定位到 {magic_id}，请先刷新法术列表")
        });
    };
    let record = item.record;
    // Scanning can outlive the selected world. Revalidate before using its result.
    if let Err(error) = owner.check(&mut process) {
        return serde_json::json!({"ok":false,"state":"stale","error":error});
    }
    let mut game = ctw_game::Game::new(&mut process, base);
    match game.write_magic_field(record, &magic_id, &field, value) {
        Ok(_) if owner.check(&mut process).is_err() => serde_json::json!({
            "ok":false,"state":"uncertain","error":"法术应用时存档已切换，请刷新后核对"
        }),
        Ok((before, after)) => serde_json::json!({
            "ok": true,
            "pid": owner.pid, "world_session":owner.token, "verified": true,
            "magic_id": magic_id,
            "field": field,
            "before": before,
            "after": after,
            "record": format!("0x{record:X}")
        }),
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

/// ── 技能等级（F020 的读取部分）──────────────────────────────────────
///
/// 原实现按 vtable 模式扫描定位技能对象：在内存里搜 `base + 0xBB87A8` 这个
/// 32 位值，命中的地址就是对象起点，再读 +0x10C/0x110/0x114/0x118 四个 int
/// （生产率 / 硬化 / 法力 / 可教育性），全部落在 0..9999 才算找到。
const SKILL_VTABLE_OFF: u32 = 0xBB87A8;
const SKILL_FIELD_OFFSETS: [u32; 4] = [0x10C, 0x110, 0x114, 0x118];
const LIBRARY_BEHAVIOUR_VTABLE_OFF: u32 = 0xBB8768;
const LIBRARY_UPGRADE_RVA: u32 = 0x5034E0;
const LIBRARY_QUEUE_REQUEST_OFF: u32 = 0xE0;
const LIBRARY_QUEUE_THIS_OFF: u32 = 0xE4;
const LIBRARY_QUEUE_NODE_OFF: u32 = 0xE8;
const LIBRARY_QUEUE_RESULT_OFF: u32 = 0xEC;
static LIBRARY_UPGRADE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
pub(crate) static NATIVE_QUEUE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct LibraryFrame {
    pid: u32,
    world_session: String,
    address: u32,
    levels: [i32; 4],
}

fn read_library_state() -> Result<LibraryFrame, String> {
    let mut process = ctw_memory::LiveProcess::attach(GAME_EXE).map_err(|e| e.to_string())?;
    let world_session = world_session::source(&mut process).ok_or("请先载入游戏世界")?;
    let (address, levels) = locate_skill_object_in_process(&mut process)?;
    if world_session::source(&mut process).as_deref() != Some(&world_session) {
        return Err("读取全局技能期间世界已切换".into());
    }
    Ok(LibraryFrame {
        pid: process.pid,
        world_session,
        address,
        levels,
    })
}

#[tauri::command(async)]
fn get_skills() -> serde_json::Value {
    match read_library_state() {
        Ok(frame) => serde_json::json!({
            "ok":true, "pid": frame.pid, "world_session":frame.world_session,
            "state": "verified", "base": format!("0x{:X}",frame.address),
            "prod": frame.levels[0], "harden": frame.levels[1],
            "mana": frame.levels[2], "educ": frame.levels[3], "expected":frame
        }),
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

fn find_live_tech_node(
    game: &ctw_game::Game<'_, ctw_memory::LiveProcess>,
    base: u32,
    wanted: &str,
) -> Option<(u32, i32)> {
    let reciper = game.peek_i32(base.wrapping_add(game.reads.reciper))?;
    if !(0x10000..0x7FFF_FFFF).contains(&reciper) {
        return None;
    }
    let reciper = reciper as u32;
    for group in 0..tech_offsets::GROUP_COUNT {
        let vector = reciper
            .wrapping_add(tech_offsets::GROUPS)
            .wrapping_add(group.wrapping_mul(tech_offsets::GROUP_STRIDE));
        let (Some(start), Some(end)) =
            (game.peek_i32(vector), game.peek_i32(vector.wrapping_add(4)))
        else {
            continue;
        };
        if start <= 0 || end <= start {
            continue;
        }
        let span = (end - start) as u32;
        if span % tech_offsets::NODE_SIZE != 0 {
            continue;
        }
        let count = (span / tech_offsets::NODE_SIZE).min(96);
        for index in 0..count {
            let address = (start as u32).wrapping_add(index * tech_offsets::NODE_SIZE);
            if tech_node_key(game, address).eq_ignore_ascii_case(wanted) {
                let state = game.peek_i32(address.wrapping_add(tech_offsets::NODE_STATE))?;
                return Some((address, state));
            }
        }
    }
    None
}

fn locate_skill_object_in_process(
    process: &mut ctw_memory::LiveProcess,
) -> Result<(u32, [i32; 4]), String> {
    let layout = ctw_game::read_layout::ReadLayout::for_build(process.read_only_build());
    if layout.steam == Some(ctw_memory::STEAM_27594712) {
        let base = process.base;
        return world_components::library(process, base)
            .ok_or_else(|| "当前世界尚未登记唯一的图书馆技能数据，请刷新".into());
    }
    if let Some((primary, _)) = layout.library_types {
        let base = process.base;
        let candidates = process.scan_u32(base + primary);
        let game = ctw_game::Game::new(process, base);
        let mut matches = candidates.into_iter().filter_map(|address| {
            game.read_library_levels(address)
                .map(|levels| (address, levels))
        });
        let first = matches.next().ok_or("本局未读到有效的全局技能等级")?;
        if matches.any(|(_, levels)| levels != first.1) {
            return Err("全局技能数据不一致，请刷新后重试".into());
        }
        return Ok(first);
    }
    let base = process.base;
    let vtable = base.wrapping_add(SKILL_VTABLE_OFF);
    let hits = process.scan_u32(vtable);
    if hits.is_empty() {
        return Err("未定位技能数据（没有找到 vtable 引用）".to_string());
    }
    let mut game = ctw_game::Game::new(process, base);
    let mut tried = 0usize;
    for address in hits {
        if address < 0x10000 || (base..base.wrapping_add(0x0200_0000)).contains(&address) {
            continue;
        }
        tried += 1;
        let mut values = [0; 4];
        if SKILL_FIELD_OFFSETS
            .iter()
            .enumerate()
            .all(
                |(slot, offset)| match game.peek_i32(address.wrapping_add(*offset)) {
                    Some(value) if (0..9999).contains(&value) => {
                        values[slot] = value;
                        true
                    }
                    _ => false,
                },
            )
        {
            return Ok((address, values));
        }
    }
    Err(format!(
        "找到 vtable 引用但没有一个通过数值校验（试了 {tried} 个）"
    ))
}

fn write_library_targets(
    process: &mut ctw_memory::LiveProcess,
    expected: &LibraryFrame,
    address: u32,
    current: [i32; 4],
    targets: [i32; 4],
) -> Result<[i32; 4], String> {
    if targets
        .iter()
        .zip(expected.levels)
        .any(|(&level, old)| level != old && !(1..=9_999).contains(&level))
    {
        return Err("技能目标等级必须在 1 到 9999 之间".into());
    }
    if expected.address != address || expected.levels != current {
        return Err("全局技能已变化，请重新打开技能窗口".into());
    }
    let owner = world_session::World::new(expected.pid, expected.world_session.clone())?;
    let _pause = process
        .suspend()
        .map_err(|error| format!("无法暂停游戏：{error}"))?;
    owner.check(process)?;
    let base = process.base;
    let layout = ctw_game::read_layout::ReadLayout::for_build(process.read_only_build());
    let offsets = if layout.library_types.is_some() {
        [548u32, 552, 556, 560]
    } else {
        SKILL_FIELD_OFFSETS
    };
    let mut game = ctw_game::Game::new(process, base);
    if layout.library_types.is_some() && game.read_library_levels(address) != Some(current) {
        return Err("全局技能记录已切换，请重新读取".into());
    }
    let actual: [i32; 4] = offsets.map(|offset| {
        game.peek_i32(address.wrapping_add(offset))
            .unwrap_or(i32::MIN)
    });
    if actual != current {
        return Err("技能等级在提交前已变化，请刷新后重试".into());
    }
    let mut written = Vec::new();
    for (index, offset) in offsets.iter().enumerate() {
        if targets[index] == current[index] {
            continue;
        }
        if let Err(error) = game.write_i32(address.wrapping_add(*offset), targets[index]) {
            let restored = written.iter().all(|slot: &usize| {
                game.write_i32(address.wrapping_add(offsets[*slot]), current[*slot])
                    .is_ok()
                    && game.peek_i32(address.wrapping_add(offsets[*slot])) == Some(current[*slot])
            });
            return Err(if restored {
                format!("技能写入失败，已回滚：{error}")
            } else {
                format!("技能写入失败，回滚未确认：{error}")
            });
        }
        written.push(index);
    }
    let after = offsets.map(|offset| {
        game.peek_i32(address.wrapping_add(offset))
            .unwrap_or(i32::MIN)
    });
    if after != targets {
        let restored = written.iter().all(|slot: &usize| {
            game.write_i32(address.wrapping_add(offsets[*slot]), current[*slot])
                .is_ok()
                && game.peek_i32(address.wrapping_add(offsets[*slot])) == Some(current[*slot])
        });
        return Err(if restored {
            "技能写后读回不一致，已回滚".into()
        } else {
            "技能写后读回不一致，回滚未确认，请刷新".into()
        });
    }
    Ok(after)
}

/// `native_skill_upgrade` —— 让游戏更新线程完整处理一本图书馆百科全书。
///
/// 请求只携带经过 vtable 和节点状态校验的对象指针，进度写入、
/// `LibraryBehaviour::ProcessTechnology` 调用和副作用都在 cave 的更新线程完成。
#[tauri::command(async, rename_all = "snake_case")]
fn native_skill_upgrade(skill_key: String, expected: LibraryFrame) -> serde_json::Value {
    let specs = [
        ("craft", "library_craft", "生产率", "生产率百科全书", 0usize),
        ("harden", "library_healt", "硬化", "力量与健康百科全书", 1),
        ("mana", "library_mana", "法力", "魔法百科全书", 2),
        ("educ", "library_skill", "可教育性", "技能百科全书", 3),
    ];
    let wanted = skill_key.trim().to_ascii_lowercase();
    let Some((_, node_id, title, book, index)) = specs.iter().find(|row| row.0 == wanted) else {
        return serde_json::json!({"ok": false, "error": "未知的技能分支"});
    };
    let Ok(_operation_lock) = LIBRARY_UPGRADE_LOCK.lock() else {
        return serde_json::json!({"ok": false, "error": "原生升级操作正在退出"});
    };
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "stage": "attach", "error": format!("{error}")})
        }
    };
    if !ctw_memory::supports_steam_write(process.read_only_build()) {
        let build = process
            .read_only_build()
            .map(|value| value.to_string())
            .unwrap_or_else(|| "未知".to_owned());
        return serde_json::json!({
            "ok": false,
            "read_only": true,
            "stage": "write_policy",
            "build": build,
            "error": "当前游戏版本仅支持读取，技能升级未执行"
        });
    }
    let base = process.base;
    if ctw_memory::supports_steam_write(process.read_only_build()) {
        let (skill_base, current) = match locate_skill_object_in_process(&mut process) {
            Ok(value) => value,
            Err(error) => return serde_json::json!({"ok": false, "stage": "skill", "error": error}),
        };
        let node_state = {
            let game = ctw_game::Game::new(&mut process, base);
            find_live_tech_node(&game, base, node_id).map(|(_, state)| state)
        };
        if node_state != Some(1) {
            return serde_json::json!({
                "ok": false,
                "stage": "technology",
                "error": format!("“{title}”当前不可研究或已完成")
            });
        }
        let old_level = current[*index];
        if old_level >= 9_999 {
            return serde_json::json!({"ok": false, "stage": "skill", "error": "技能已达到当前上限"});
        }
        let mut targets = current;
        targets[*index] += 1;
        return match write_library_targets(&mut process, &expected, skill_base, current, targets) {
            Ok(levels) => serde_json::json!({
                "ok": true,
                "native": false,
                "name": title,
                "book": book,
                "old_level": old_level,
                "level": levels[*index], "levels":levels, "verified":true,
                "pid":expected.pid,"world_session":expected.world_session,
                "current": current,
                "message": "当前版本已直接写入并读回确认"
            }),
            Err(error) => serde_json::json!({"ok": false, "stage": "skill", "error": error}),
        };
    }
    let layout = native_layout_profile_for_process(&mut process);
    if !layout
        .get("recognized")
        .and_then(|value| value.as_bool())
        .unwrap_or(false)
    {
        return serde_json::json!({"ok": false, "stage": "layout", "error": layout.get("error").and_then(|v| v.as_str()).unwrap_or("布局未收录")});
    }
    if process.read_bytes(base + LIBRARY_UPGRADE_RVA, 5).is_err() {
        return serde_json::json!({"ok": false, "stage": "native", "error": "图书馆原生升级入口不可读"});
    }
    let (skill_base, current) = match locate_skill_object_in_process(&mut process) {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "stage": "skill", "error": error}),
    };
    let behaviour = skill_base.wrapping_sub(0x118);
    let behaviour_vtable = read_process_u32(&mut process, behaviour);
    if skill_base < 0x118 || behaviour_vtable != Some(base + LIBRARY_BEHAVIOUR_VTABLE_OFF) {
        return serde_json::json!({"ok": false, "stage": "skill", "error": "图书馆原生对象校验失败"});
    }
    let (node, node_state) = {
        let game = ctw_game::Game::new(&mut process, base);
        let Some((node, state)) = find_live_tech_node(&game, base, node_id) else {
            return serde_json::json!({"ok": false, "stage": "technology", "error": format!("当前地图找不到“{title}”节点")});
        };
        (node, state)
    };
    if node_state != 1 {
        return serde_json::json!({"ok": false, "stage": "technology", "error": format!("“{title}”当前不可研究或已完成（状态 {node_state}）")});
    }
    let level_addr = skill_base + SKILL_FIELD_OFFSETS[*index];
    let old_level = match read_process_u32(&mut process, level_addr) {
        Some(value) if value <= 0x7FFF_FFFE => value as i32,
        _ => {
            return serde_json::json!({"ok": false, "stage": "skill", "error": "当前技能等级字段无效"})
        }
    };
    let Ok(_queue_lock) = NATIVE_QUEUE_LOCK.lock() else {
        return serde_json::json!({"ok": false, "error": "游戏原生请求队列正在退出"});
    };
    let data = match portal_director::ensure_update_queue_data(&mut process) {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "stage": "install", "error": error}),
    };
    let request = data + LIBRARY_QUEUE_REQUEST_OFF;
    let result = data + LIBRARY_QUEUE_RESULT_OFF;
    let mut submitted = false;
    let operation = (|| -> Result<i32, String> {
        for (offset, label) in [
            (0x00, "红门请求"),
            (0x04, "原生操作"),
            (0xD0, "红门结束请求"),
            (0xF0, "收集魔法请求"),
            (LIBRARY_QUEUE_REQUEST_OFF, "技能升级请求"),
            (PSK_REQ_OFF, "个人技能请求"),
            (RECIPE_UNLOCK_REQ_OFF, "配方解锁请求"),
            (XP_NATIVE_REQUEST, "经验结算请求"),
        ] {
            let state = read_process_u32(&mut process, data + offset)
                .ok_or_else(|| format!("无法读取共享队列状态：{label}"))?;
            if state != 0 {
                return Err(format!("{label}正在等待或执行，请完成后重试"));
            }
        }
        let previous = write_process_u32_fields_transactional(
            &mut process,
            &[
                (data + LIBRARY_QUEUE_THIS_OFF, behaviour, "技能升级对象"),
                (data + LIBRARY_QUEUE_NODE_OFF, node, "技能升级节点"),
                (result, 0xFFFF_FFFF, "技能升级结果"),
            ],
        )?;
        if let Err(error) = write_process_u32(&mut process, request, 1) {
            if read_process_u32(&mut process, request).unwrap_or(1) != 0 {
                let _ = portal_director::mark_native_queue_uncertain(&mut process, data);
                return Err(format!("技能升级请求提交状态不确定：{error}"));
            }
            return match restore_process_u32_fields(&mut process, &previous) {
                Ok(()) => Err(format!("技能升级请求提交失败，已回滚：{error}")),
                Err(rollback) => Err(format!(
                    "技能升级请求提交失败，回滚失败：{rollback}：{error}"
                )),
            };
        }
        submitted = true;
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(1200);
        loop {
            let value = read_process_u32(&mut process, result).unwrap_or(0xFFFF_FFFF);
            if value != 0xFFFF_FFFF {
                return Ok(value as i32);
            }
            if std::time::Instant::now() >= deadline {
                return Err("游戏更新线程没有确认原生升级".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
    })();
    if submitted
        && operation
            .as_ref()
            .err()
            .is_some_and(|error| error.contains("没有确认原生升级"))
    {
        let _ = write_process_u32(
            &mut process,
            data + NATIVE_QUEUE_UNCERTAIN_OFF,
            NATIVE_QUEUE_UNCERTAIN_TAG as u32,
        );
    }
    let level = read_process_u32(&mut process, level_addr).map(|value| value as i32);
    let native_result = operation.as_ref().ok().copied();
    let operation_error = operation.as_ref().err().cloned();
    match (native_result, level) {
        (Some(1), Some(level)) if level > old_level => serde_json::json!({
            "ok": true, "native": true, "name": title, "book": book,
            "old_level": old_level, "level": level, "current": current,
            "message": "游戏原生升级已完成"
        }),
        (Some(code), Some(level)) => serde_json::json!({
            "ok": false, "native_result": code, "old_level": old_level, "level": level,
            "error": "游戏处理器已返回，但技能等级没有增加"
        }),
        (None, level) if submitted => serde_json::json!({
            "ok": false, "queued": true, "submitted": true, "confirmed": false,
            "retry_safe": false, "native": true, "name": title, "book": book,
            "old_level": old_level, "level": level,
            "error": operation_error.unwrap_or_else(|| "请求已提交，但尚未确认；请先刷新状态，不要直接重试".into())
        }),
        _ => {
            serde_json::json!({"ok": false, "stage": "queue", "error": operation_error.unwrap_or_else(|| "未读到技能等级".into())})
        }
    }
}

/// `apply_skill_targets` —— 设置四个技能等级。
///
/// 原实现的技巧：目标 > 1 时先写 `target - 1`，让游戏自己的 LibraryBehaviour
/// 处理器补最后 +1 —— 这样才是「真升级」，只写最终值只会改显示。
/// 写之前必须确认对应科技节点处于「可研究」状态，否则拒绝（避免半写）。
#[tauri::command(async)]
fn apply_skill_targets(prod: i32, harden: i32, mana: i32, educ: i32, expected: LibraryFrame) -> serde_json::Value {
    let targets = [prod, harden, mana, educ];
    if targets.iter().zip(expected.levels).any(|(&level,old)| level!=old && !(1..=9_999).contains(&level)) {
        return serde_json::json!({"ok": false, "error": "技能目标等级必须在 1 到 9999 之间"});
    }
    let Ok(_operation_lock) = LIBRARY_UPGRADE_LOCK.lock() else {
        return serde_json::json!({"ok": false, "error": "技能升级操作正在退出"});
    };
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(process) => process,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("附加失败: {error}")})
        }
    };
    if !ctw_memory::supports_steam_write(process.read_only_build()) {
        let build = process
            .read_only_build()
            .map(|value| value.to_string())
            .unwrap_or_else(|| "未知".to_owned());
        return serde_json::json!({
            "ok": false,
            "read_only": true,
            "stage": "write_policy",
            "build": build,
            "error": "当前游戏版本仅支持读取，技能目标未执行"
        });
    }
    let (address, current) = match locate_skill_object_in_process(&mut process) {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    if ctw_memory::supports_steam_write(process.read_only_build()) {
        return match write_library_targets(&mut process, &expected, address, current, targets) {
            Ok(levels) => {
                let changed_names: Vec<&str> = ["生产率", "硬化", "法力", "可教育性"]
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| targets[*index] != current[*index])
                    .map(|(_, name)| *name)
                    .collect();
                serde_json::json!({
                    "ok": true,
                    "changed": changed_names,
                    "pid":expected.pid,"world_session":expected.world_session,
                    "levels": levels, "verified":true,
                    "message": "当前版本已直接写入并读回确认"
                })
            }
            Err(error) => serde_json::json!({"ok": false, "error": error}),
        };
    }
    let native: Vec<usize> = (0..4)
        .filter(|index| targets[*index] != current[*index] && targets[*index] > 1)
        .collect();
    let base = process.base;
    if native.is_empty() {
        // 只差 1 级或者没变：直接写
        if targets == current {
            return serde_json::json!({
                "ok": true, "changed": [], "levels": current,
                "message": "目标等级与当前等级一致"
            });
        }
        let Some(_frame) = process.suspend().ok() else {
            return serde_json::json!({"ok": false, "error": "无法暂停游戏，技能目标未执行"});
        };
        let mut game = ctw_game::Game::new(&mut process, base);
        if !SKILL_FIELD_OFFSETS
            .iter()
            .enumerate()
            .all(|(index, offset)| {
                game.peek_i32(address.wrapping_add(*offset)) == Some(current[index])
            })
        {
            return serde_json::json!({"ok": false, "error": "技能等级在提交前已变化，请刷新后重试"});
        }
        let snapshot = current;
        let mut written = Vec::new();
        for (index, offset) in SKILL_FIELD_OFFSETS.iter().enumerate() {
            if targets[index] == current[index] {
                continue;
            }
            if game
                .write_i32(address.wrapping_add(*offset), targets[index])
                .is_err()
            {
                let restored = written.iter().all(|slot: &usize| {
                    game.write_i32(
                        address.wrapping_add(SKILL_FIELD_OFFSETS[*slot]),
                        snapshot[*slot],
                    )
                    .is_ok()
                        && game.peek_i32(address.wrapping_add(SKILL_FIELD_OFFSETS[*slot]))
                            == Some(snapshot[*slot])
                });
                return serde_json::json!({"ok": false, "rolled_back": restored,
                    "error": if restored { "写入失败，已回滚" } else { "写入失败，回滚未确认，请刷新" }});
            }
            written.push(index);
        }
        let after: Vec<i32> = SKILL_FIELD_OFFSETS
            .iter()
            .map(|offset| game.peek_i32(address.wrapping_add(*offset)).unwrap_or(-1))
            .collect();
        if after != targets.to_vec() {
            let restored = written.iter().all(|slot: &usize| {
                game.write_i32(
                    address.wrapping_add(SKILL_FIELD_OFFSETS[*slot]),
                    snapshot[*slot],
                )
                .is_ok()
                    && game.peek_i32(address.wrapping_add(SKILL_FIELD_OFFSETS[*slot]))
                        == Some(snapshot[*slot])
            });
            return serde_json::json!({"ok": false, "rolled_back": restored,
                "error": if restored { "写后读回不一致，已回滚" } else { "写后读回不一致，回滚未确认，请刷新" }});
        }
        let changed_names: Vec<&str> = ["生产率", "硬化", "法力", "可教育性"]
            .iter()
            .enumerate()
            .filter(|(index, _)| targets[*index] != current[*index])
            .map(|(_, name)| *name)
            .collect();
        return serde_json::json!({
            "ok": true, "changed": changed_names,
            "levels": targets, "message": "已直接写入"
        });
    }
    // 走原生路径：先校验科技节点
    const NODE_IDS: [&str; 4] = [
        "library_craft",
        "library_healt",
        "library_mana",
        "library_skill",
    ];
    let tree = get_tech_tree();
    let nodes = tree
        .get("nodes")
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    for index in &native {
        let wanted = NODE_IDS[*index];
        let state = nodes
            .iter()
            .find(|node| node["id"].as_str().unwrap_or("") == wanted)
            .and_then(|node| node["state"].as_i64());
        match state {
            Some(1) => {}
            Some(other) => {
                return serde_json::json!({
                    "ok": false,
                    "error": format!("“{}”当前不可研究（状态 {other}）", ["生产率", "硬化", "法力", "可教育性"][*index])
                })
            }
            None => {
                return serde_json::json!({
                    "ok": false,
                    "error": format!("找不到科技节点 {wanted}")
                })
            }
        }
    }
    let mut game = ctw_game::Game::new(&mut process, base);
    if !SKILL_FIELD_OFFSETS
        .iter()
        .enumerate()
        .all(|(index, offset)| game.peek_i32(address.wrapping_add(*offset)) == Some(current[index]))
    {
        return serde_json::json!({"ok": false, "error": "技能等级在提交前已变化，请刷新后重试"});
    }
    // 写 target - 1，等游戏自己补 +1。所有字段先完成预检查，写入中途失败时恢复已写字段。
    let snapshot = current;
    let mut written = Vec::new();
    for index in &native {
        let offset = SKILL_FIELD_OFFSETS[*index];
        if game
            .write_i32(address.wrapping_add(offset), targets[*index] - 1)
            .is_err()
        {
            let restored = written.iter().all(|slot: &usize| {
                game.write_i32(
                    address.wrapping_add(SKILL_FIELD_OFFSETS[*slot]),
                    snapshot[*slot],
                )
                .is_ok()
                    && game.peek_i32(address.wrapping_add(SKILL_FIELD_OFFSETS[*slot]))
                        == Some(snapshot[*slot])
            });
            return serde_json::json!({"ok": false, "rolled_back": restored,
                "error": if restored { "写入 target-1 失败，已回滚" } else { "写入 target-1 失败，回滚未确认，请刷新" }});
        }
        written.push(*index);
    }
    let mut levels: Vec<i32> = current.to_vec();
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        let now: Vec<i32> = SKILL_FIELD_OFFSETS
            .iter()
            .map(|offset| game.peek_i32(address.wrapping_add(*offset)).unwrap_or(-1))
            .collect();
        levels = now.clone();
        if native.iter().all(|index| now[*index] == targets[*index]) {
            break;
        }
    }
    let reached: Vec<bool> = (0..4)
        .map(|index| levels[index] == targets[index])
        .collect();
    let changed_names: Vec<&str> = ["生产率", "硬化", "法力", "可教育性"]
        .iter()
        .enumerate()
        .filter(|(index, _)| targets[*index] != current[*index])
        .map(|(_, name)| *name)
        .collect();
    serde_json::json!({
        "ok": reached.iter().all(|value| *value),
        "changed": changed_names,
        "levels": levels,
        "targets": targets,
        "message": if reached.iter().all(|value| *value) {
            "游戏已补上最后一级，等级生效".to_string()
        } else {
            "已写入 target-1，但游戏还没补最后一级；再刷一次或进游戏触发".to_string()
        }
    })
}

/// ── 矮人培养预设（F016）──────────────────────────────────────────────
///
/// 预设表是原实现里写死的五套（源码 2958 行），技能中文名走
/// `V1_PERSONAL_SKILL_TITLES`。应用预设要写技能槽，那需要 hook 子系统，
/// 这里只做「读目录 + 预览所需的数据」。
const TRAINING_PROFILES: [(&str, &str, &[&str]); 5] = [
    ("miner", "矿工", &["miner"]),
    ("warrior", "战士", &["swordsman"]),
    ("builder", "建筑师", &["carpenter", "stonecutter", "smith"]),
    ("farmer", "农夫", &["logger", "hunter", "fisher", "cook"]),
    ("mage", "法师", &["mage"]),
];

/// 八个装备槽的类别与图标（源码 `V1_DWARF_EQUIPMENT_SLOTS`）。
const EQUIPMENT_SLOT_META: [(&str, &str, &str, &str); 8] = [
    ("item_1", "饰品 1", "item", "🎒"),
    ("helmet", "头盔", "helmet", "⛑️"),
    ("pick", "镐", "pick", "⛏️"),
    ("armor", "盔甲", "armor", "🛡️"),
    ("weapon", "武器", "weapon", "⚔️"),
    ("boots", "鞋子", "boots", "🥾"),
    ("item_2", "饰品 2", "item", "✨"),
    ("axe", "斧", "axe", "🪓"),
];

/// `get_dwarf_training_profiles` —— 培养预设目录 + 八个装备槽的可选项。
#[tauri::command(async)]
fn get_dwarf_training_profiles() -> serde_json::Value {
    training_profiles_from_catalog(&get_dwarf_equipment_catalog())
}

fn training_profiles_from_catalog(catalog: &serde_json::Value) -> serde_json::Value {
    let titles: std::collections::HashMap<&str, &str> =
        ctw_game::PERSONAL_SKILL_TITLES.iter().copied().collect();
    let profiles: Vec<serde_json::Value> = TRAINING_PROFILES
        .iter()
        .map(|(id, name, skills)| {
            let list: Vec<serde_json::Value> = skills
                .iter()
                .map(|skill| {
                    serde_json::json!({
                        "id": skill,
                        "name": titles.get(skill).copied().unwrap_or(skill)
                    })
                })
                .collect();
            serde_json::json!({"id": id, "name": name, "skills": list})
        })
        .collect();
    if catalog.get("ok") != Some(&serde_json::Value::Bool(true)) {
        return serde_json::json!({
            "ok": true, "profiles": profiles, "equipment_slots": [],
            "state": "skills_only",
            "equipment_error": catalog
                .get("error")
                .and_then(|value| value.as_str())
                .unwrap_or("装备目录定位失败")
        });
    }
    let by_class = &catalog["by_class"];
    let mode = if catalog["read_only"] == true {
        "read_only"
    } else {
        "verified"
    };
    let slots: Vec<serde_json::Value> = EQUIPMENT_SLOT_META
        .iter()
        .map(|(key, title, class, icon)| {
            let options = by_class
                .get(*class)
                .cloned()
                .unwrap_or_else(|| serde_json::json!([]));
            serde_json::json!({
                "key": key, "title": title, "icon": icon,
                "class": class, "options": options, "write_state": mode
            })
        })
        .collect();
    serde_json::json!({
        "ok": true,
        "state": mode, "pid": catalog["pid"],
        "profiles": profiles,
        "equipment_slots": slots,
        "note": "可选择 8 个装备槽，未选择的槽位保持原样"
    })
}

/// ── 矮人背包（F018）──────────────────────────────────────────────────
///
/// Worker::m_resources 是 +0x780 的 iqArray<int>（begin/end/capacity 三个指针），
/// 基础容量在 +0x1E8（1～256）。数组本身只读 —— 改 end/capacity 会绕过游戏的
/// 分配器和集合逻辑，原实现也只写 +0x1E8。
const BACKPACK_BEGIN: u32 = 0x780;
const BACKPACK_BASE_CAPACITY: u32 = 0x1E8;

/// 以单次连接核对本局名单、背包内容及物品名。
#[tauri::command(async, rename_all = "snake_case")]
fn get_dwarf_backpack(idx: i32) -> serde_json::Value {
    backpack_read::read(idx)
        .unwrap_or_else(|error| serde_json::json!({"ok": false, "error": error}))
}

#[tauri::command(async, rename_all = "snake_case")]
fn set_dwarf_backpack_capacity(
    idx: i32,
    target: i32,
    address: String,
    expected: i32,
    owner: resident_edits::Owner,
) -> serde_json::Value {
    resident_edits::packs(owner, target, Some((idx, address, expected)))
}

#[tauri::command(async, rename_all = "snake_case")]
fn set_all_dwarf_backpack_capacity(target: i32, owner: resident_edits::Owner) -> serde_json::Value {
    resident_edits::packs(owner, target, None)
}

/// ── 商店条目读写（F037）──────────────────────────────────────────────
// Kept only for the original-layout test fixture.
#[cfg(test)]
const SHOP_PRICE_OFF: u32 = 0x198;
#[cfg(test)]
const SHOP_QTY_OFF: u32 = 0x194;

#[derive(serde::Deserialize)]
struct ShopExpectation {
    pid:u32,
    world_session:String,
    price:i32,
    qty:i32,
}

/// 按物品 id 找到槽位地址。
fn find_shop_item(name_en: &str) -> Result<(u32, ctw_game::Item), String> {
    let wanted = name_en.trim().to_lowercase();
    if wanted.is_empty() {
        return Err("物品 ID 不能为空".to_string());
    }
    let mut process =
        ctw_memory::LiveProcess::attach(GAME_EXE).map_err(|error| format!("附加失败: {error}"))?;
    let base = process.base;
    let image = process.image_path();
    let mut game = ctw_game::Game::new(&mut process, base);
    let items = game.read_items(image.as_deref())?;
    let mut matches = items
        .into_iter()
        .filter(|row| row.name_en.to_lowercase() == wanted);
    let item = matches.next().ok_or("商品目录里没有这一项")?;
    if matches.next().is_some() {
        return Err("本局有多个同名条目，无法核对单项标价".into());
    }
    Ok((process.pid, item))
}

fn parse_shop_history(payload: &serde_json::Value) -> Result<(String, i32, i32), String> {
    let name_en = payload
        .get("name_en")
        .and_then(serde_json::Value::as_str)
        .filter(|name| !name.trim().is_empty() && name.chars().count() <= 160)
        .ok_or("商店历史记录里的物品 ID 无效")?
        .to_string();
    let price = payload
        .get("price")
        .and_then(serde_json::Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
        .filter(|value| (0..=100_000_000).contains(value))
        .ok_or("商店历史记录里的价格无效")?;
    let qty = payload
        .get("qty")
        .and_then(serde_json::Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
        .filter(|value| (0..=1_000_000).contains(value))
        .ok_or("商店历史记录里的包数量无效")?;
    Ok((name_en, price, qty))
}

fn compare_shop_reentry(
    target: &serde_json::Value,
    live_items: &[ctw_game::Item],
) -> Result<(bool, serde_json::Value, serde_json::Value), String> {
    let (name_en, price, qty) = parse_shop_history(target)?;
    let item = history_review::lookup(&history_review::item_index(live_items), &name_en)?
        .ok_or("重进后找不到该商品，无法复核")?;
    let expected = serde_json::json!({"price": price, "qty": qty});
    let live = serde_json::json!({
        "price": item.shop_price,
        "qty": item.shop_qty
    });
    Ok((expected == live, expected, live))
}

fn rollback_shop_values<M: ctw_memory::MemorySource>(
    game: &mut ctw_game::Game<'_, M>,
    slot: u32,
    price: i32,
    qty: i32,
) -> bool {
    let qty_field = slot + game.reads.shop;
    let price_field = qty_field + 4;
    let price_ok = game.write_i32(price_field, price).is_ok();
    let qty_ok = game.write_i32(qty_field, qty).is_ok();
    price_ok
        && qty_ok
        && game.peek_i32(price_field) == Some(price)
        && game.peek_i32(qty_field) == Some(qty)
}

fn write_shop_values<M: ctw_memory::MemorySource>(
    game: &mut ctw_game::Game<'_, M>,
    slot: u32,
    price: Option<i32>,
    qty: Option<i32>,
) -> Result<((i32, i32), (i32, i32)), String> {
    if price.is_some_and(|value| !(0..=100_000_000).contains(&value))
        || qty.is_some_and(|value| !(0..=1_000_000).contains(&value))
    {
        return Err("历史记录里的商店值超出范围".to_string());
    }
    let qty_field = slot.checked_add(game.reads.shop).ok_or("商品位置无效")?;
    let price_field = qty_field.checked_add(4).ok_or("商品价格位置无效")?;
    let before_price = game
        .peek_i32(price_field)
        .ok_or_else(|| "读不到商店价格，未写入".to_string())?;
    let before_qty = game
        .peek_i32(qty_field)
        .ok_or_else(|| "读不到商店包数量，未写入".to_string())?;
    let price = price.unwrap_or(before_price);
    let qty = qty.unwrap_or(before_qty);
    if before_price == price && before_qty == qty {
        return Ok(((before_price, before_qty), (price, qty)));
    }
    let price_write_failed = price != before_price && game.write_i32(price_field, price).is_err();
    let qty_write_failed =
        !price_write_failed && qty != before_qty && game.write_i32(qty_field, qty).is_err();
    if price_write_failed || qty_write_failed {
        return if rollback_shop_values(game, slot, before_price, before_qty) {
            Err("商店条目写入失败，已回滚".to_string())
        } else {
            Err("商店条目写入失败，且回滚未能完整确认".to_string())
        };
    }
    let after_price = game.peek_i32(price_field);
    let after_qty = game.peek_i32(qty_field);
    if after_price != Some(price) || after_qty != Some(qty) {
        return if rollback_shop_values(game, slot, before_price, before_qty) {
            Err(format!(
                "商店条目写后读回不一致（价格 {:?}，包数量 {:?}），已回滚",
                after_price, after_qty
            ))
        } else {
            Err(format!(
                "商店条目写后读回不一致（价格 {:?}，包数量 {:?}），且回滚未能完整确认",
                after_price, after_qty
            ))
        };
    }
    Ok(((before_price, before_qty), (price, qty)))
}

/// `get_shop_entry` —— 读一个商店条目的价格和包数量。
#[tauri::command(async, rename_all = "snake_case")]
fn get_shop_entry(name_en: String) -> serde_json::Value {
    match find_shop_item(&name_en) {
        Ok((pid, item)) => serde_json::json!({
            "ok": true, "exists": true, "id": name_en.trim().to_lowercase(), "pid":pid,
            "price": item.shop_price, "qty": item.shop_qty, "stock":item.qty
        }),
        Err(error) => serde_json::json!({
            "ok": false, "exists": false, "error": error
        }),
    }
}

/// `modify_shop_entry` —— 改价格和/或包数量。
///
/// 原实现是裸写两个 int。这里加了快照和读回校验：任何一个字段没落地就整体回滚，
/// 不会出现「价格改了、包数量没改」的半写状态。
#[tauri::command(async, rename_all = "snake_case")]
fn modify_shop_entry(
    name_en: String,
    price: Option<i32>,
    qty: Option<i32>,
    expected: ShopExpectation,
) -> serde_json::Value {
    if let Some(value) = price {
        if !(0..=100_000_000).contains(&value) {
            return serde_json::json!({"ok": false, "error": "价格必须在 0 到 100000000 之间"});
        }
    }
    if let Some(value) = qty {
        if !(0..=1_000_000).contains(&value) {
            return serde_json::json!({"ok": false, "error": "包数量必须在 0 到 1000000 之间"});
        }
    }
    if price.is_none() && qty.is_none() {
        return serde_json::json!({"ok": false, "error": "价格和包数量至少要改一个"});
    }
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(process) => process,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("附加失败: {error}")})
        }
    };
    if !ctw_memory::supports_steam_write(process.read_only_build()) {
        return serde_json::json!({
            "ok": false,
            "read_only": true,
            "error": "当前游戏版本仅支持读取商店数据"
        });
    }
    let base = process.base;
    let source_pid = process.pid;
    let source_world_session = match world_session::source(&mut process) {
        Some(value) => value,
        None => return serde_json::json!({"ok": false, "error": "当前世界身份不可读"}),
    };
    let image = process.image_path();
    let mut game = ctw_game::Game::new(&mut process, base);
    let items = match game.read_items(image.as_deref()) {
        Ok(items) => items,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let mut same_name = items
        .iter()
        .filter(|item| item.name_en.eq_ignore_ascii_case(name_en.trim()));
    let Some(item) = same_name.next() else {
        return serde_json::json!({"ok":false,"error":"商品目录里没有这一项"});
    };
    if same_name.next().is_some() {
        return serde_json::json!({"ok":false,"error":"本局存在多个同名商品，未更改"});
    }
    if expected.pid != source_pid
        || expected.world_session != source_world_session
        || expected.price != item.shop_price
        || expected.qty != item.shop_qty
    {
        return serde_json::json!({"ok":false,"error":"本局或商品标价已变化，请刷新商店"});
    }
    let id = item.name_en.clone();
    let updated = (|| -> Result<_, String> {
        let _pause = process.suspend().map_err(|e| e.to_string())?;
        if world_session::source(&mut process) != Some(source_world_session.clone()) {
            return Err("世界已切换，请刷新商店".into());
        }
        let mut checked = ctw_game::Game::new(&mut process, base);
        let slot = item.slot;
        if checked.resource_name(slot) != id
            || checked.peek_i32(slot + ctw_game::item_offsets::RESOURCE_ID)
                != Some(item.index as i32)
            || checked.peek_i32(slot + checked.reads.shop) != Some(expected.qty)
            || checked.peek_i32(slot + checked.reads.shop + 4) != Some(expected.price)
        {
            return Err("商品数量、价格或编号已变化，请刷新".into());
        }
        write_shop_values(&mut checked, slot, price, qty)
    })();
    match updated {
        Ok(((before_price, before_qty), (after_price, after_qty))) => {
            if before_price != after_price || before_qty != after_qty {
                let make_payload = |target_price, target_qty| {
                    serde_json::json!({
                        "kind": "shop",
                        "name_en": id,
                        "price": target_price,
                        "qty": target_qty,
                    })
                };
                push_history_verifiable(
                    "shop",
                    format!("商店条目 {id}"),
                    format!("价格 {before_price} / 包 {before_qty}"),
                    format!("价格 {after_price} / 包 {after_qty}"),
                    Some(make_payload(before_price, before_qty)),
                    Some(make_payload(after_price, after_qty)),
                    serde_json::json!({
                        "kind": "shop",
                        "name_en": id,
                        "price": after_price,
                        "qty": after_qty,
                        "source_pid": source_pid,
                        "source_base": base,
                        "world_session": source_world_session,
                    }),
                );
            }
            serde_json::json!({
                "ok": true,
                "id": id.to_lowercase(), "verified":true, "pid":source_pid,
                "world_session": source_world_session,
                "before": {"price": before_price, "qty": before_qty},
                "after": {"price": after_price, "qty": after_qty},
                "changed": before_price != after_price || before_qty != after_qty
            })
        }
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

/// 商店目录和可编辑价量来自同一次读取，包含当前没有标价的商品。
fn procurement_snapshot() -> Result<procurement::Catalog, String> {
    let mut process =
        ctw_memory::LiveProcess::attach(GAME_EXE).map_err(|error| format!("附加失败: {error}"))?;
    let (pid, base, image) = (process.pid, process.base, process.image_path());
    let session = world_session::source(&mut process);
    let mut game = ctw_game::Game::new(&mut process, base);
    let items = game.read_items(image.as_deref())?;
    let config = read_config();
    let root = local_data::runtime_root();
    let names = item_display_names_in(root.as_deref(), &config);
    let categories = read_string_map(&config, "category_overrides");
    let resource_metadata = resource_catalog::cached(root.as_deref());
    if world_session::source(&mut process) != session {
        return Err("读取商品期间世界已切换".into());
    }
    let mut catalog =
        procurement::Catalog::new(pid, items, &names, &categories, &resource_metadata);
    catalog.world_session = session;
    Ok(catalog)
}

/// `get_procurement_catalog` 默认返回一页，桌面端整批获取后在本地筛选。
#[tauri::command(async, rename_all = "snake_case")]
fn get_procurement_catalog(
    query: Option<String>,
    category: Option<String>,
    page: Option<i32>,
    page_size: Option<i32>,
    include_all: Option<bool>,
) -> serde_json::Value {
    match procurement_snapshot() {
        Ok(data) => data.page(
            query,
            category,
            page,
            page_size,
            include_all.unwrap_or(false),
        ),
        Err(error) => serde_json::json!({"ok":false,"error":error}),
    }
}

/// ── 科技树（F035）────────────────────────────────────────────────────
///
/// 节点从 Reciper 里读：base+0xDC2428 是指针，+0x48 起 4 组，每组 0x0C 的
/// vector（start/end），每个节点 0x8C 字节。节点名在 +0x04（内联或指针）。
/// 状态在 +0x68（0 锁定 / 1 可研究 / 2 已完成），进度在 +0x64（float）。
mod tech_offsets {
    pub const GROUPS: u32 = 0x48;
    pub const GROUP_COUNT: u32 = 4;
    pub const GROUP_STRIDE: u32 = 0x0C;
    pub const NODE_SIZE: u32 = 0x8C;
    pub const NODE_NAME: u32 = 0x04;
    pub const NODE_PROGRESS: u32 = 0x64;
    pub const NODE_STATE: u32 = 0x68;
    /// 写入前的旧状态，原生流程会保留一份。
    pub const NODE_PREVIOUS_STATE: u32 = 0x6C;
}

// A queued request from older builds can still be present during another
// operation. The supported Steam schemas use verified in-place flags.
const RECIPE_UNLOCK_REQ_OFF: u32 = 0x1A0;
const NATIVE_QUEUE_UNCERTAIN_OFF: u32 = 0x300;
const NATIVE_QUEUE_UNCERTAIN_TAG: i32 = 0x4354_5755;

fn restore_recipe_flags(
    process: &mut impl ctw_memory::MemorySource,
    changes: &[(u32, bool)],
) -> bool {
    let mut restored = true;
    for &(field, original) in changes.iter().rev() {
        let value = [u8::from(original)];
        if process.read(field, 1).as_deref() != Ok(value.as_slice()) {
            let _ = process.write(field, &value);
            restored &= process.read(field, 1).as_deref() == Ok(value.as_slice());
        }
    }
    restored
}

fn update_recipe_flags(
    process: &mut impl ctw_memory::MemorySource,
    changes: &[(u32, bool)],
    enable: bool,
) -> Result<(), (String, bool)> {
    let value = [u8::from(enable)];
    for (i, &(field, before)) in changes.iter().enumerate() {
        if process.read(field, 1).as_deref() != Ok([u8::from(before)].as_slice()) {
            let restored = restore_recipe_flags(process, &changes[..i]);
            return Err((
                if restored {
                    "配方状态已变化，请刷新后重试"
                } else {
                    "配方状态已变化，恢复未确认，请先刷新"
                }
                .into(),
                restored,
            ));
        }
        if process.write(field, &value).is_err()
            || process.read(field, 1).as_deref() != Ok(value.as_slice())
        {
            let restored = restore_recipe_flags(process, &changes[..=i]);
            return Err((
                if restored {
                    "配方状态同步失败，已回滚"
                } else {
                    "配方状态同步失败，回滚未确认，请刷新"
                }
                .into(),
                restored,
            ));
        }
    }
    Ok(())
}

fn tech_read_ascii(game: &ctw_game::Game<'_, ctw_memory::LiveProcess>, address: u32) -> String {
    if address < 0x10000 || address >= 0x7FFF_FFFF {
        return String::new();
    }
    let Some(raw) = game.peek_bytes(address, 80) else {
        return String::new();
    };
    let end = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
    let text: String = raw[..end].iter().map(|byte| *byte as char).collect();
    let valid = !text.is_empty()
        && text.len() <= 80
        && text.starts_with(|c: char| c.is_ascii_alphabetic())
        && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if valid {
        text
    } else {
        String::new()
    }
}

fn tech_node_key(game: &ctw_game::Game<'_, ctw_memory::LiveProcess>, address: u32) -> String {
    let inline = tech_read_ascii(game, address.wrapping_add(tech_offsets::NODE_NAME));
    if !inline.is_empty() {
        return inline;
    }
    match game.peek_i32(address.wrapping_add(tech_offsets::NODE_NAME)) {
        Some(pointer) if pointer > 0 => tech_read_ascii(game, pointer as u32),
        _ => String::new(),
    }
}

/// `get_tech_tree` —— 当前地图实际加载的科技节点。
#[tauri::command(async)]
fn get_tech_tree() -> serde_json::Value {
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(process) => process,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("附加失败: {error}")})
        }
    };
    let base = process.base;
    let world_session = world_session::source(&mut process);
    let mut game = ctw_game::Game::new(&mut process, base);
    let Some(reciper) = game.peek_i32(base.wrapping_add(game.reads.reciper)) else {
        return serde_json::json!({"ok": false, "error": "未找到科技树管理器，请先进入已载入的游戏地图"});
    };
    if !ctw_game::valid_runtime_pointer(reciper) {
        return serde_json::json!({"ok": false, "error": "未找到科技树管理器，请先进入已载入的游戏地图"});
    }
    let reciper = reciper as u32;
    let titles = embedded_catalogs()
        .get("tech_titles")
        .and_then(serde_json::Value::as_object);
    let mut nodes: Vec<serde_json::Value> = Vec::new();
    let mut links = Vec::new();
    for group in 0..tech_offsets::GROUP_COUNT {
        let vector = reciper
            .wrapping_add(tech_offsets::GROUPS)
            .wrapping_add(group * tech_offsets::GROUP_STRIDE);
        let (Some(start), Some(end)) = (game.peek_i32(vector), game.peek_i32(vector + 4)) else {
            continue;
        };
        if start <= 0 || end <= start {
            continue;
        }
        let span = (end - start) as u32;
        if span % tech_offsets::NODE_SIZE != 0 {
            continue;
        }
        let count = (span / tech_offsets::NODE_SIZE).min(96);
        for index in 0..count {
            let address = (start as u32).wrapping_add(index * tech_offsets::NODE_SIZE);
            let key = tech_node_key(&game, address);
            if key.is_empty() {
                continue;
            }
            let Some(state) = game.peek_i32(address.wrapping_add(tech_offsets::NODE_STATE)) else {
                continue;
            };
            if !(0..=2).contains(&state) {
                continue;
            }
            let progress = game
                .peek_f32(address.wrapping_add(tech_offsets::NODE_PROGRESS))
                .map(|value| value.clamp(0.0, 1.0))
                .unwrap_or(0.0);
            links.push(tech_catalog::graph::read(&game, address));
            nodes.push(serde_json::json!({
                "id": key,
                "title": titles.and_then(|items| items.get(&key.to_lowercase()))
                    .and_then(serde_json::Value::as_str).unwrap_or(&key),
                "address": format!("0x{address:X}"),
                "group": group,
                "index": index,
                "state": state,
                "state_text": match state { 0 => "锁定", 1 => "可研究", _ => "已完成" },
                "progress": progress
            }));
        }
    }
    let graph_known = tech_catalog::graph::attach(&mut nodes, links);
    let completed = nodes.iter().filter(|node| node["state"] == 2).count();
    let tree_key = tech_session::tree_key(process.pid, world_session.as_deref(), &nodes).ok();
    serde_json::json!({
        "ok": true,
        "count": nodes.len(),
        "pid": process.pid,
        "world_session": world_session,
        "tree_key": tree_key,
        "completed": completed,
        "nodes": nodes,
        "graph_known":graph_known,
        "group_titles": ["路线 1", "路线 2", "路线 3", "路线 4"],
        "note": "节点标题来自内嵌翻译；状态来自当前游戏"
    })
}

/// ── 物品标记与备注（F030）────────────────────────────────────────────
///
/// 四个标记都存在本地配置：`fav_items` / `world_specific` / `scrapped_items`
/// 是字符串数组，`proof_text` 是 物品→备注 的对象。全部不碰游戏内存。
fn item_flag_list(config: &serde_json::Value, key: &str) -> Result<Vec<String>, String> {
    let object = config.as_object().ok_or("物品配置应为对象")?;
    let value = object.get(key).or_else(|| {
        if key == "fav_items" {
            object.get("favorite_items")
        } else {
            None
        }
    });
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let mut list = Vec::new();
    for row in value.as_array().ok_or("物品标记列表格式错误")? {
        let id = row
            .as_str()
            .ok_or("物品标记 ID 格式错误")?
            .trim()
            .to_lowercase();
        if !id.is_empty() {
            list.push(id);
        }
    }
    list.sort();
    list.dedup();
    Ok(list)
}

fn item_notes(
    config: &serde_json::Value,
) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let object = config.as_object().ok_or("物品配置应为对象")?;
    let Some(value) = object
        .get("proof_text")
        .or_else(|| object.get("verified_notes"))
    else {
        return Ok(Default::default());
    };
    let mut notes = serde_json::Map::new();
    for (key, text) in value.as_object().ok_or("物品备注格式错误")? {
        let id = key.trim().to_lowercase();
        if id.is_empty() || !text.is_string() || notes.insert(id, text.clone()).is_some() {
            return Err("物品备注中有无效或重复的条目".into());
        }
    }
    Ok(notes)
}

fn toggle_flag(key: &str, name_en: &str) -> serde_json::Value {
    let name = name_en.trim().to_lowercase();
    if name.is_empty() {
        return serde_json::json!({"ok": false, "error": "物品 ID 不能为空"});
    }
    let mut config = match read_config_for_write() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let mut list = match item_flag_list(&config, key) {
        Ok(list) => list,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let enabled = if let Some(index) = list.iter().position(|item| *item == name) {
        list.remove(index);
        false
    } else {
        list.push(name.clone());
        list.sort();
        true
    };
    if let Some(object) = config.as_object_mut() {
        object.insert(key.to_string(), serde_json::json!(list));
    }
    match write_config(&config) {
        Ok(()) => {
            serde_json::json!({"ok": true, "id": name, "enabled": enabled, "state": if enabled { "on" } else { "off" }})
        }
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

/// `toggle_fav` —— 收藏。
#[tauri::command(rename_all = "snake_case")]
fn toggle_fav(name_en: String) -> serde_json::Value {
    toggle_flag("fav_items", &name_en)
}

/// `toggle_world` —— 世界专属标记。
#[tauri::command(rename_all = "snake_case")]
fn toggle_world(name_en: String) -> serde_json::Value {
    toggle_flag("world_specific", &name_en)
}

/// `toggle_scrap` —— 报废标记。
#[tauri::command(rename_all = "snake_case")]
fn toggle_scrap(name_en: String) -> serde_json::Value {
    toggle_flag("scrapped_items", &name_en)
}

/// `set_proof` —— 设置或清除一条备注。
#[tauri::command(rename_all = "snake_case")]
fn set_proof(name_en: String, text: String) -> serde_json::Value {
    let name = name_en.trim().to_lowercase();
    if name.is_empty() {
        return serde_json::json!({"ok": false, "error": "物品 ID 不能为空"});
    }
    let mut config = match read_config_for_write() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let mut notes = match item_notes(&config) {
        Ok(notes) => notes,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let value = text.trim().to_string();
    if value.is_empty() {
        notes.remove(&name);
    } else {
        notes.insert(name.clone(), serde_json::json!(value));
    }
    if let Some(object) = config.as_object_mut() {
        object.insert("proof_text".to_string(), serde_json::Value::Object(notes));
    }
    match write_config(&config) {
        Ok(()) => serde_json::json!({"ok": true, "id": name, "text": value}),
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

/// `get_proof` —— 读一条备注（没有就返回空串）。
#[tauri::command(rename_all = "snake_case")]
fn get_proof(name_en: String) -> serde_json::Value {
    let name = name_en.trim().to_lowercase();
    match read_config_for_write().and_then(|config| item_notes(&config)) {
        Ok(notes) => {
            let text = notes
                .get(&name)
                .and_then(|value| value.as_str())
                .unwrap_or("");
            serde_json::json!({"ok": true, "id": name, "text": text})
        }
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

fn item_states(config: &serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(serde_json::json!({
        "ok": true,
        "fav": item_flag_list(config, "fav_items")?,
        "world": item_flag_list(config, "world_specific")?,
        "scrap": item_flag_list(config, "scrapped_items")?,
        "proof": item_notes(config)?
    }))
}

#[tauri::command(async)]
fn get_item_states() -> serde_json::Value {
    read_config_for_write()
        .and_then(|config| item_states(&config))
        .unwrap_or_else(|error| serde_json::json!({"ok": false, "error": error}))
}

/// ── 分类与翻译（F029）────────────────────────────────────────────────
///
/// 全部是本地配置：`category_overrides`（物品→分类）、`categories`（自定义分类名）、
/// `custom_translations`（物品→中文名）。不碰游戏内存。
const AUTOMATIC_CATEGORIES: [&str; 19] = [
    "半成品",
    "装备/物品",
    "货币",
    "技能书",
    "种子/农业",
    "食物/饮品",
    "药水/消耗",
    "弹药",
    "魔法/符文",
    "武器",
    "工具",
    "防具/装备",
    "配件/饰品",
    "家具/装饰",
    "建筑/设施",
    "资源/材料",
    "金属/锭",
    "任务/特殊",
    "其它",
];

fn read_string_map(
    config: &serde_json::Value,
    key: &str,
) -> std::collections::HashMap<String, String> {
    config
        .get(key)
        .and_then(|value| value.as_object())
        .map(|map| {
            map.iter()
                .filter_map(|(name, value)| {
                    let text = value.as_str()?.trim();
                    if name.trim().is_empty() || text.is_empty() {
                        return None;
                    }
                    Some((
                        name.trim().to_lowercase(),
                        text.chars().take(48).collect::<String>(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn read_string_list(config: &serde_json::Value, key: &str) -> Vec<String> {
    config
        .get(key)
        .and_then(|value| value.as_array())
        .map(|list| {
            let mut out: Vec<String> = Vec::new();
            for row in list {
                let Some(text) = row.as_str() else { continue };
                let text = text.trim().chars().take(48).collect::<String>();
                if !text.is_empty() && !out.contains(&text) {
                    out.push(text);
                }
            }
            out
        })
        .unwrap_or_default()
}

/// `get_category_catalog` —— 自动分类（含实时计数）+ 自定义分类 + 翻译条数。
#[tauri::command(async)]
fn get_category_catalog() -> serde_json::Value {
    let config = read_config();
    let overrides = read_string_map(&config, "category_overrides");
    let mut custom = read_string_list(&config, "categories");
    custom.retain(|name| !AUTOMATIC_CATEGORIES.contains(&name.as_str()));
    // 旧的手工分类即使已从列表里删掉也要显示出来
    for value in overrides.values() {
        if !AUTOMATIC_CATEGORIES.contains(&value.as_str()) && !custom.contains(value) {
            custom.push(value.clone());
        }
    }
    let translations = translations::custom(&config);
    let root = local_data::runtime_root();
    let metadata = resource_catalog::cached(root.as_deref());
    let display_names = item_display_names_in(root.as_deref(), &config);
    let mut counted = false;
    let mut counts: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
    let mut total = 0i64;
    if let Ok(mut process) = ctw_memory::LiveProcess::attach(GAME_EXE) {
        let base = process.base;
        let image = process.image_path();
        let mut game = ctw_game::Game::new(&mut process, base);
        if let Ok(items) = game.read_items(image.as_deref()) {
            counted = !items.is_empty();
            for item in items {
                let key = item.name_en.to_lowercase();
                let label = display_names.get(&key).unwrap_or(&item.name_en);
                let category = resource_catalog::display_category(&key, label, &overrides, &metadata);
                *counts.entry(category).or_insert(0) += 1;
                total += 1;
            }
        }
    }
    let automatic: Vec<serde_json::Value> = AUTOMATIC_CATEGORIES
        .iter()
        .map(|name| {
            serde_json::json!({
                "name": name,
                "count": counts.get(*name).copied().unwrap_or(0)
            })
        })
        .collect();

    serde_json::json!({
        "ok": true,
        "automatic": automatic,
        "custom": custom,
        "overrides": overrides,
        "item_total": total,
        "counts_available": counted,
        "counts": counts,
        "translation_count": translations.len(),
        "note": "手工分类优先，其余先使用游戏物品分类，再按名称推断。"
    })
}

/// `save_item_categories` —— 一次给多个物品设置同一个分类（空分类=清除）。
#[tauri::command(rename_all = "snake_case")]
fn save_item_categories(item_ids: Vec<String>, category: String) -> serde_json::Value {
    let target = category.trim().chars().take(48).collect::<String>();
    let mut clean: Vec<String> = Vec::new();
    for id in item_ids {
        let id = id.trim().to_lowercase();
        if !id.is_empty() && !clean.contains(&id) {
            clean.push(id);
        }
    }
    if clean.is_empty() {
        return serde_json::json!({"ok": false, "count": 0, "error": "没有有效的物品 ID"});
    }
    let mut config = match read_config_for_write() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "count": 0, "error": error}),
    };
    if !config.is_object() {
        return serde_json::json!({"ok": false, "error":"本地配置格式无效，未更改分类"});
    }
    if !target.is_empty() && !AUTOMATIC_CATEGORIES.contains(&target.as_str()) {
        let mut custom = read_string_list(&config, "categories");
        if !custom.contains(&target) {
            custom.push(target.clone());
            config["categories"] = serde_json::json!(custom);
        }
    }
    let mut overrides = read_string_map(&config, "category_overrides");
    for id in &clean {
        if target.is_empty() {
            overrides.remove(id);
        } else {
            overrides.insert(id.clone(), target.clone());
        }
    }
    if let Some(object) = config.as_object_mut() {
        object.insert(
            "category_overrides".to_string(),
            serde_json::json!(overrides),
        );
    }
    match write_config(&config) {
        Ok(()) => serde_json::json!({"ok": true, "count": clean.len(), "category": target}),
        Err(error) => serde_json::json!({"ok": false, "count": 0, "error": error}),
    }
}

/// 自定义分类列表的三个操作共用一个读写。
fn mutate_categories<F>(apply: F) -> serde_json::Value
where
    F: FnOnce(&mut Vec<String>) -> Result<(), String>,
{
    let mut config = match read_config_for_write() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let mut list = read_string_list(&config, "categories");
    if let Err(error) = apply(&mut list) {
        return serde_json::json!({"ok": false, "error": error});
    }
    if let Some(object) = config.as_object_mut() {
        object.insert("categories".to_string(), serde_json::json!(list));
    }
    match write_config(&config) {
        Ok(()) => serde_json::json!({"ok": true, "categories": list}),
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

/// `add_category` —— 新增一个自定义分类。
#[tauri::command]
fn add_category(name: String) -> serde_json::Value {
    let name = name.trim().chars().take(48).collect::<String>();
    if name.is_empty() {
        return serde_json::json!({"ok": false, "error": "分类名不能为空"});
    }
    mutate_categories(|list| {
        if list.contains(&name) || AUTOMATIC_CATEGORIES.contains(&name.as_str()) {
            return Err("分类已存在".to_string());
        }
        list.push(name);
        Ok(())
    })
}

/// `rename_category` —— 改名，并同步已用这个分类的物品。
#[tauri::command(rename_all = "snake_case")]
fn rename_category(old_name: String, new_name: String) -> serde_json::Value {
    let old = old_name.trim().to_string();
    let new = new_name.trim().chars().take(48).collect::<String>();
    if old.is_empty() || new.is_empty() {
        return serde_json::json!({"ok": false, "error": "分类名不能为空"});
    }
    // 先把用到旧名的物品改过来
    let mut config = match read_config_for_write() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let mut overrides = read_string_map(&config, "category_overrides");
    if AUTOMATIC_CATEGORIES.contains(&old.as_str()) || AUTOMATIC_CATEGORIES.contains(&new.as_str())
        || read_string_list(&config, "categories").contains(&new)
        || overrides.values().any(|value| *value == new)
    {
        return serde_json::json!({"ok":false,"error":"分类名已存在或属于内置分类"});
    }
    let mut moved = 0usize;
    for value in overrides.values_mut() {
        if *value == old {
            *value = new.clone();
            moved += 1;
        }
    }
    let mut list = read_string_list(&config, "categories");
    if let Some(index) = list.iter().position(|name| *name == old) {
        list[index] = new.clone();
    } else {
        list.push(new.clone());
    }
    if let Some(object) = config.as_object_mut() {
        object.insert(
            "category_overrides".to_string(),
            serde_json::json!(overrides),
        );
        object.insert("categories".to_string(), serde_json::json!(list));
    }
    match write_config(&config) {
        Ok(()) => serde_json::json!({
            "ok": true, "from": old, "to": new, "moved": moved, "categories": list
        }),
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

/// `delete_category` —— 删掉自定义分类，并恢复这些物品的自动分类。
#[tauri::command]
fn delete_category(name: String) -> serde_json::Value {
    let target = name.trim().to_string();
    if AUTOMATIC_CATEGORIES.contains(&target.as_str()) {
        return serde_json::json!({"ok":false,"error":"内置分类不支持删除"});
    }
    let mut config = match read_config_for_write() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let mut overrides = read_string_map(&config, "category_overrides");
    let before = overrides.len();
    overrides.retain(|_, value| *value != target);
    let cleared = before - overrides.len();
    let mut list = read_string_list(&config, "categories");
    list.retain(|item| *item != target);
    if let Some(object) = config.as_object_mut() {
        object.insert(
            "category_overrides".to_string(),
            serde_json::json!(overrides),
        );
        object.insert("categories".to_string(), serde_json::json!(list));
    }
    match write_config(&config) {
        Ok(()) => serde_json::json!({
            "ok": true, "removed": target, "cleared": cleared, "categories": list
        }),
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

/// `save_translation` —— 保存一条自定义中文名。
#[tauri::command(rename_all = "snake_case")]
fn save_translation(name_en: String, name_cn: String) -> serde_json::Value {
    translations::save(&name_en, &name_cn)
        .unwrap_or_else(|error| serde_json::json!({"ok":false,"error":error}))
}

fn translation_file() -> Option<std::path::PathBuf> {
    let base = std::env::var("LOCALAPPDATA").ok()?;
    Some(
        std::path::PathBuf::from(base)
            .join("CraftWorldModifier")
            .join("item_translations_custom.txt"),
    )
}

/// 省略 expected_revision 时只预览，确认时核对文件与当前译名。
#[tauri::command(rename_all = "snake_case")]
fn export_translations(expected_revision: Option<String>) -> serde_json::Value {
    translations::exchange(false, expected_revision)
        .unwrap_or_else(|error| serde_json::json!({"ok":false,"error":error}))
}

#[tauri::command(rename_all = "snake_case")]
fn import_translations(expected_revision: Option<String>) -> serde_json::Value {
    translations::exchange(true, expected_revision)
        .unwrap_or_else(|error| serde_json::json!({"ok":false,"error":error}))
}

/// ── 配方编辑器（F034 的文件侧）──────────────────────────────────────
///
/// `save_recipe_grid` 保存当前世界的配方，
/// `sync_recipe_grid_to_local` 直接改 `recipes*.xml`，
/// 游戏重进存档后生效。两者在原实现里就是分开的两个方法。

/// 把 `ingredients="wood-2,wood-5"` 解析成 9 格（下标 0 对应第 1 格）。
fn grid_from_ingredients(raw: &str) -> Vec<String> {
    let mut grid: Vec<String> = vec![String::new(); 9];
    for (name, slot) in parse_ingredients(raw) {
        if (1..=9).contains(&slot) {
            grid[(slot - 1) as usize] = name;
        }
    }
    grid
}

/// 9 格 → `ingredients="wood-1,wood-3"`，跳过空格。
fn ingredients_from_grid(grid: &[String]) -> String {
    grid.iter()
        .enumerate()
        .filter(|(_, name)| !name.trim().is_empty())
        .map(|(index, name)| format!("{}-{}", name.trim(), index + 1))
        .collect::<Vec<_>>()
        .join(",")
}

fn is_recipe_file_name(name: &str) -> bool {
    let stem = name
        .strip_suffix(".xml")
        .or_else(|| name.strip_suffix(".XML"));
    let Some(stem) = stem else {
        return false;
    };
    let stem = stem.to_ascii_lowercase();
    if stem == "recipes" {
        return true;
    }
    stem.strip_prefix("recipes_").is_some_and(|suffix| {
        !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
    })
}

/// 找到官方和 mods 中命名符合游戏规则的 recipes XML 文件。
fn recipe_files() -> Vec<std::path::PathBuf> {
    local_data::file_root()
        .as_deref()
        .map(recipe_files_in)
        .unwrap_or_default()
}

fn recipe_files_in(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    fn collect(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_lowercase();
            if is_recipe_file_name(&name) {
                out.push(path);
            }
        }
    }
    collect(&root.join("data"), &mut files);
    if let Ok(mods) = std::fs::read_dir(root.join("mods")) {
        for entry in mods.flatten() {
            collect(&entry.path().join("data"), &mut files);
        }
    }
    files.sort();
    files
}

#[cfg(test)]
mod recipe_xml_tests {
    use super::{get_live_recipe_grid, is_recipe_file_name};

    #[test]
    fn accepts_only_game_recipe_file_names() {
        assert!(is_recipe_file_name("recipes.xml"));
        assert!(is_recipe_file_name("recipes_1.xml"));
        assert!(is_recipe_file_name("RECIPES_15.XML"));
        assert!(!is_recipe_file_name("recipes_backup.xml"));
        assert!(!is_recipe_file_name("recipes_.xml"));
        assert!(!is_recipe_file_name("recipes_1.txt"));
    }

    #[test]
    fn live_recipe_readback_when_configured() {
        if std::env::var_os("CTW_LIVE_RECIPE_READBACK").is_none() {
            return;
        }
        let result = get_live_recipe_grid("ladder".to_string());
        eprintln!(
            "compat: ladder read={} grid={} error={}",
            result["ok"], result["grid"], result["error"]
        );
        assert_eq!(result["ok"], true, "{result}");
        assert_eq!(result["id"], "ladder");
        assert_eq!(result["grid"].as_array().map(Vec::len), Some(9));
        assert!(result["revision"].as_str().is_some());
    }
}

fn recipe_start_tag_end(xml: &str, start: usize, end: usize) -> Result<usize, String> {
    let bytes = xml.as_bytes();
    let mut quote = None;
    for (offset, byte) in bytes.iter().enumerate().take(end).skip(start) {
        match (quote, *byte) {
            (Some(active), value) if value == active => quote = None,
            (None, b'\'' | b'"') => quote = Some(*byte),
            (None, b'>') => return Ok(offset),
            _ => {}
        }
    }
    Err("配方 XML 起始标签不完整".to_string())
}

fn recipe_attribute_value_range(
    xml: &str,
    start: usize,
    tag_end: usize,
    wanted_attribute: &str,
) -> Result<Option<std::ops::Range<usize>>, String> {
    let bytes = xml.as_bytes();
    let mut cursor = start + 1;
    while cursor < tag_end && !bytes[cursor].is_ascii_whitespace() {
        cursor += 1;
    }
    while cursor < tag_end {
        while cursor < tag_end && (bytes[cursor].is_ascii_whitespace() || bytes[cursor] == b'/') {
            cursor += 1;
        }
        let name_start = cursor;
        while cursor < tag_end
            && !bytes[cursor].is_ascii_whitespace()
            && !matches!(bytes[cursor], b'=' | b'/')
        {
            cursor += 1;
        }
        if cursor == name_start {
            break;
        }
        let name_end = cursor;
        while cursor < tag_end && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= tag_end || bytes[cursor] != b'=' {
            return Err("配方 XML 属性格式无效".to_string());
        }
        cursor += 1;
        while cursor < tag_end && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= tag_end || !matches!(bytes[cursor], b'\'' | b'"') {
            return Err("配方 XML 属性缺少引号".to_string());
        }
        let quote = bytes[cursor];
        cursor += 1;
        let value_start = cursor;
        while cursor < tag_end && bytes[cursor] != quote {
            cursor += 1;
        }
        if cursor >= tag_end {
            return Err("配方 XML 属性未闭合".to_string());
        }
        let value_end = cursor;
        let name = &xml[name_start..name_end];
        if name.eq_ignore_ascii_case(wanted_attribute) {
            return Ok(Some(value_start..value_end));
        }
        cursor += 1;
    }
    Ok(None)
}

/// 读取来源文件中的指定条目。只传名称时须唯一。
#[tauri::command(async, rename_all = "snake_case")]
fn get_recipe_editor_recipe(recipe_name: String, recipe_key: Option<String>) -> serde_json::Value {
    recipe_files::editor_detail(&recipe_files(), recipe_name.trim(), recipe_key.as_deref())
        .unwrap_or_else(|error| serde_json::json!({"ok": false, "error": error}))
}

/// 只提交用户选择的文件、序号和已核对的文件版本。
#[tauri::command(async, rename_all = "snake_case")]
fn sync_recipe_grid_to_local(
    recipe_name: String,
    recipe_key: String,
    expected_file_revision: String,
    grid: Vec<String>,
    output_count: Option<u32>,
) -> serde_json::Value {
    recipe_files::sync_with_output(
        &recipe_files(),
        &recipe_name,
        &recipe_key,
        &expected_file_revision,
        &grid,
        output_count,
    )
    .unwrap_or_else(|error| serde_json::json!({"ok": false, "error": error}))
}

fn attach_recipe_process(_read_only: bool) -> Result<ctw_memory::LiveProcess, String> {
    let mut process = ctw_memory::LiveProcess::attach(GAME_EXE)
        .map_err(|error| format!("无法连接游戏：{error}"))?;
    if ctw_memory::supports_steam_read(process.read_only_build()) {
        return Ok(process);
    }
    let profile = native_layout_profile_for_process(&mut process);
    if profile["recognized"] != true {
        return Err(profile["error"]
            .as_str()
            .unwrap_or("配方布局未验证")
            .to_string());
    }
    Ok(process)
}

#[tauri::command(async, rename_all = "snake_case")]
fn get_live_recipe_grid(recipe_name: String) -> serde_json::Value {
    let result = (|| {
        let mut process = attach_recipe_process(true)?;
        let build = process.read_only_build();
        let read_only = !ctw_memory::supports_steam_write(build);
        let (base, pid) = (process.base, process.pid);
        let world_session = world_session::source(&mut process);
        let game = ctw_game::Game::new(&mut process, base);
        let recipe = game.read_recipe_grid(&recipe_name)?;
        let support = if read_only {
            Err("当前游戏版本仅读取配方".to_owned())
        } else {
            recipe_growth::growth_support(&process)
        };
        Ok::<_, String>(serde_json::json!({
            "ok": true,
            "id": recipe.name,
            "pid": pid,
            "world_session": world_session,
            "read_only": read_only,
            "grid": recipe.grid,
            "output": recipe.output.as_ref().map(|o| &o.item),
            "output_count": recipe.output.as_ref().map(|o| o.count),
            "capacity": recipe.capacity(),
            "can_grow": support.is_ok(),
            "growth_mode": support.as_ref().ok(),
            "growth_error": support.as_ref().err(),
            "slot_storage": false,
            "revision": recipe.revision(pid)
        }))
    })();
    result.unwrap_or_else(|error| serde_json::json!({"ok": false, "error": error}))
}

static RECIPE_STAGING: std::sync::Mutex<Option<recipe_growth::RecipeStaging>> =
    std::sync::Mutex::new(None);

#[tauri::command(async, rename_all = "snake_case")]
fn save_recipe_grid(
    recipe_name: String,
    grid: Vec<String>,
    output_count: Option<u32>,
    expected_revision: Option<String>,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
) -> serde_json::Value {
    let result = (|| {
        let mut grid: [String; ctw_game::recipes::GRID_SIZE] = grid
            .try_into()
            .map_err(|_| "配方必须包含完整的 3×3 九宫格")?;
        if expected_pid.is_none() || expected_world_session.as_deref().is_none_or(str::is_empty)
            || expected_revision.as_deref().is_none_or(str::is_empty)
        {
            return Err("未读取本局配方，请先刷新九宫格".into());
        }
        let mut staging = RECIPE_STAGING.lock().map_err(|_| "配方写入未就绪")?;
        let mut process = attach_recipe_process(false)?;
        let (base, pid) = (process.base, process.pid);
        if !ctw_memory::supports_steam_write(process.read_only_build()) {
            let build = process
                .read_only_build()
                .map(|value| value.to_string())
                .unwrap_or_else(|| "未知".to_owned());
            return Err(format!(
                "当前游戏版本仅支持读取配方，九宫格保存未执行（Steam {build}）"
            ));
        }
        if expected_pid.is_some_and(|expected| expected != pid) {
            return Err("游戏进程已变化，请重新读取九宫格".to_string());
        }
        let actual_world_session = world_session::source(&mut process);
        if expected_world_session.is_some() && actual_world_session != expected_world_session {
            return Err("当前世界已变化，请重新读取九宫格".to_string());
        }
        let image = process.image_path();
        let mut game = ctw_game::Game::new(&mut process, base);
        let before = game.read_recipe_grid(&recipe_name)?;
        if expected_revision
            .as_deref()
            .is_some_and(|revision| revision != before.revision(pid))
        {
            return Err("配方或存档已变化，请重新读取九宫格".to_string());
        }
        for name in &mut grid {
            *name = name.trim().to_ascii_lowercase();
        }
        let count = grid.iter().filter(|name| !name.is_empty()).count();
        let mut entries = Vec::with_capacity(count);
        if grid != before.grid && count > 0 {
            let items = game.read_items(image.as_deref())?;
            for (slot, name) in grid.iter_mut().enumerate() {
                if name.is_empty() {
                    continue;
                }
                let mut matches = items
                    .iter()
                    .filter(|item| item.name_en.eq_ignore_ascii_case(name));
                let item = matches.next().ok_or_else(|| {
                    format!("第 {} 格的材料「{}」未在当前世界登记", slot + 1, name)
                })?;
                if matches.next().is_some() {
                    return Err(format!("第 {} 格的材料「{}」有多个资源 ID", slot + 1, name));
                }
                *name = item.name_en.clone();
                entries.push((item.index as u32, (slot + 1) as u32));
            }
        }
        let materials_changed = grid != before.grid;
        let yield_changed = match output_count {
            None => false,
            Some(n) if (1..=ctw_game::recipes::MAX_OUTPUT_COUNT).contains(&n) =>
                n != before.output.as_ref().ok_or("当前配方产出数量未确认，请刷新")?.count,
            _ => return Err("每次产出须为 1 至 1,000,000 的整数".into()),
        };
        let changed = materials_changed || yield_changed;
        let grew = materials_changed && count > before.capacity();
        let (after, cleanup_warning) = if grew {
            recipe_growth::grow_and_save(
                &mut process,
                &mut staging,
                &before,
                &grid,
                &entries,
                output_count,
                actual_world_session.as_deref(),
            )?
        } else if changed {
            let _pause = process
                .suspend()
                .map_err(|error| format!("无法暂停游戏：{error}"))?;
            if world_session::source(&mut process) != actual_world_session {
                return Err("提交前存档已切换，未保存配方".into());
            }
            let mut game = ctw_game::Game::new(&mut process, base);
            let updated = game.save_recipe_with_output(&before, output_count, |game, staged| {
                if materials_changed {
                    game.save_recipe_grid_in_place(staged, &grid, &entries)
                } else {
                    Ok(staged.clone())
                }
            })?;
            (updated, None)
        } else {
            (before, None)
        };
        if world_session::source(&mut process) != actual_world_session {
            return Err("保存期间存档已切换，请刷新并核对配方".into());
        }
        Ok::<_, String>(serde_json::json!({
            "ok": true,
            "changed": changed,
            "readback_ok": true,
            "recipe": after.name,
            "pid":pid,
            "world_session":actual_world_session,
            "grid": after.grid,
            "output": after.output.as_ref().map(|o| &o.item),
            "output_count": after.output.as_ref().map(|o| o.count),
            "capacity": after.capacity(),
            "revision": after.revision(pid),
            "expanded": grew,
            "cleanup_warning": cleanup_warning,
            "message": if cleanup_warning.is_some() {
                "配方已应用。旧材料清理尚未确认，请刷新核对，不要重复提交。"
            } else if grew {
                "已应用本局，材料位已扩至 9 格。重新打开制作界面即可查看。"
            } else if changed {
                "已保存到本局。若制作界面已打开，请关闭后重新打开。"
            } else {
                "本局配方和产出数量均未变化"
            }
        }))
    })();
    result.unwrap_or_else(|error| serde_json::json!({"ok": false, "error": error}))
}

/// `get_recipe_edit_log` —— 最近的配方编辑记录（最多 100 条）。
#[tauri::command]
fn get_recipe_edit_log() -> serde_json::Value {
    match read_config_for_write() {
        Err(error) => serde_json::json!({"ok":false, "error":error}),
        Ok(config) => match config.get("recipe_edit_log") {
            Some(serde_json::Value::Array(rows)) => {
                serde_json::json!({"ok":true,"log":&rows[..rows.len().min(100)]})
            }
            None if config.is_object() => serde_json::json!({"ok":true,"log":[]}),
            _ => serde_json::json!({"ok":false,"error":"配方记录格式异常"}),
        },
    }
}

/// `get_recipe_browser_catalog` —— 配方浏览目录（含来源文件）。
#[tauri::command]
fn get_recipe_browser_catalog() -> serde_json::Value {
    match load_recipes() {
        Ok((recipes, files)) => {
            let mut by_source: std::collections::HashMap<String, i64> =
                std::collections::HashMap::new();
            for recipe in &recipes {
                let source = recipe["file"].as_str().unwrap_or("").to_string();
                *by_source.entry(source).or_insert(0) += 1;
            }
            let sources: Vec<serde_json::Value> = {
                let mut rows: Vec<(String, i64)> = by_source.into_iter().collect();
                rows.sort_by(|left, right| left.0.cmp(&right.0));
                rows.into_iter()
                    .map(|(file, count)| serde_json::json!({"file": file, "count": count}))
                    .collect()
            };
            serde_json::json!({
                "ok": true,
                "count": recipes.len(),
                "files": files,
                "sources": sources,
                "recipes": recipes
            })
        }
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

/// `get_recipe_browser_detail` —— 单条配方详情，附带同产物的其它配方。
///
/// 数据来自本地游戏/模组定义文件，**不是**当前存档的运行时状态。
#[tauri::command(rename_all = "snake_case")]
fn get_recipe_browser_detail(recipe_name: String) -> serde_json::Value {
    let wanted = recipe_name.trim().to_lowercase();
    if wanted.is_empty() {
        return serde_json::json!({"ok": false, "error": "配方名为空"});
    }
    let Some(root) = local_data::file_root() else {
        return serde_json::json!({"ok":false,"error":"找不到游戏目录"});
    };
    let (recipes, _files) = match recipe_files::catalog(&recipe_files_in(&root)) {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let recipe = match recipe_files::resolve(&recipes, &wanted) {
        Ok(row) => row,
        Err(error) => return serde_json::json!({"ok":false, "error":error}),
    };
    // 同产物 / 同材料的配方，方便对照
    let output = recipe["output"].as_str().unwrap_or("");
    let mut siblings: Vec<serde_json::Value> = Vec::new();
    for other in &recipes {
        if other["key"] == recipe["key"] {
            continue;
        }
        let same_output = other["output"].as_str().unwrap_or("") == output;
        if same_output {
            siblings.push(serde_json::json!({
                "id": other["id"], "name": other["name"], "file": other["file"]
            }));
            if siblings.len() >= 12 {
                break;
            }
        }
    }
    serde_json::json!({
        "ok": true,
        "recipe": recipe,
        "same_output": siblings,
        "tech_nodes": recipe_files::tech_index(&tech_tree_files_in(&root))
            .get(recipe["id"].as_str().unwrap_or("").to_lowercase())
            .cloned().unwrap_or_else(||serde_json::json!([])),
        "note": "按配方 ID 汇总文件定义，未判断当前世界的解锁状态"
    })
}

/// 同一连接取得三组数据。某一组不可读时保留其他组和各自的错误。
#[tauri::command(async)]
fn get_creature_list() -> serde_json::Value {
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(handle) => handle,
        Err(error) => return serde_json::json!({"ok":false, "error":error.to_string()}),
    };
    let pid = process.pid;
    let world = world_session::source(&mut process);
    let scan = read_dwarves_from(&mut process);
    let (dwarves, count, ok, error) = match scan.ok {
        true => (Some(scan.dwarves), Some(scan.count), true, None),
        false => (None, None, false, scan.error),
    };
    let base = process.base;
    let mut unknown_count = None;
    let (creatures, creatures_error) =
        match ctw_game::Game::new(&mut process, base).scan_creatures() {
            Ok((rows, unknown)) => {
                unknown_count = Some(unknown);
                let mut named: Vec<serde_json::Value> = rows
                    .iter()
                    .map(|row| {
                        serde_json::json!({
                            "entry": format!("0x{:X}",row.entry),
                            "object": format!("0x{:X}",row.object),
                            "vtable": format!("0x{:X}",row.vtable_rva),
                            "id": row.id, "name": row.name, "category": row.category,
                            "hp": row.hp, "secure": row.secure, "serial": row.serial,
                            "editable": row.editable,
                            "x": row.position.map(|p| p.x), "y": row.position.map(|p| p.y),
                            "col": row.position.map(|p| p.col), "row": row.position.map(|p| p.row),
                            "creature_token": ctw_game::creatures::creature_token(row),
                        })
                    })
                    .collect();
                pets::animals::named_roster(&mut process, &rows, &mut named);
                (serde_json::Value::Array(named), serde_json::Value::Null)
            }
            Err(error) => (serde_json::Value::Null, serde_json::Value::String(error)),
        };
    let (pets, pets_error) = match pets::scan_pets(&mut process) {
        Ok((list, _)) => (Some(list), None),
        Err(error) => (None, Some(error)),
    };
    let pets_count = pets.as_ref().map(Vec::len);
    let pets_state = if pets.is_some() { "verified" } else { "failed" };
    let world_session =
        world.filter(|token| world_session::source(&mut process).as_ref() == Some(token));
    serde_json::json!({
        "pid": pid,
        "world_session": world_session,
        "ok": ok,
        "error": error,
        "dwarves": dwarves,
        "dwarves_skipped": scan.skipped,
        "dwarves_warning": scan.warning,
        "pets": pets,
        "creatures": creatures,
        "creatures_error": creatures_error,
        "unclassified_count":unknown_count,
        "pets_error": pets_error,
        "categories": [
            {
                "key": "dwarves",
                "label": "矮人",
                "count": count,
                "state": if !ok { "failed" } else if scan.skipped>0 { "partial" } else { "verified" }
            },
            {
                "key": "pets",
                "label": "宠物",
                "count": pets_count,
                "state": pets_state
            },
            {
                "key": "creatures",
                "label": "怪物",
                "count": creatures.as_array().map(Vec::len),
                "state": if creatures.is_array() { "verified" } else { "failed" }
            }
        ]
    })
}

/// ── 配方目录（F034 的读取部分）──────────────────────────────────────
///
/// 配方来自游戏目录的 `recipes*.xml`，每行一条 `<recipe ... />`：
///   name="ladder" ingredients="wood-2,wood-5" produce="ladder" group="5"
///   require="wood-2" save="true" craft_need=""
/// ingredients 里 `资源-格位`，produce 里 `物品=数量`（省略数量就是 1）。
fn parse_ingredients(raw: &str) -> Vec<(String, i32)> {
    raw.split(',')
        .filter_map(|part| {
            let part = part.trim();
            if part.is_empty() {
                return None;
            }
            match part.rsplit_once('-') {
                Some((name, position)) => position
                    .parse::<i32>()
                    .ok()
                    .map(|slot| (name.trim().to_string(), slot)),
                None => Some((part.to_string(), 0)),
            }
        })
        .collect()
}

fn parse_produce(raw: &str) -> (String, i32) {
    let raw = raw.trim();
    match raw.split_once('=') {
        Some((name, count)) => (
            name.trim().to_string(),
            count.trim().parse::<i32>().unwrap_or(1),
        ),
        None => (raw.to_string(), 1),
    }
}

/// 加载全部配方（`data/` 加 `mods/<mod>/data/`），跳过注释块里的。
fn load_recipes() -> Result<(Vec<serde_json::Value>, usize), String> {
    recipe_files::catalog(&recipe_files())
}

/// `get_recipe_editor_catalog` —— 返回可编辑的配方清单。
#[tauri::command(async)]
fn get_recipe_editor_catalog() -> serde_json::Value {
    let Some(root) = local_data::file_root() else {
        return serde_json::json!({"ok":false,"error":"找不到游戏目录"});
    };
    let names = recipe_files::display_names(Some(&root));
    match recipe_files::catalog_with_names(&recipe_files_in(&root), &names) {
        Ok((recipes, files)) => serde_json::json!({
            "ok": true, "count": recipes.len(), "files": files, "recipes": recipes,
            "game_root": root, "different_installation": local_data::different_installation(&root),
            "materials": recipe_files::materials(&root, &names),
            "tech_index": recipe_files::tech_index(&tech_tree_files_in(&root))
        }),
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

/// `get_item_detail` —— 物品详情，含「生产 / 消耗」两类配方关联。
#[tauri::command(rename_all = "snake_case")]
fn get_item_detail(item_id: String) -> serde_json::Value {
    let wanted = item_id.trim().to_lowercase();
    if wanted.is_empty() {
        return serde_json::json!({"ok": false, "error": "物品 ID 为空"});
    }
    let (recipes, _files) = match load_recipes() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    // 实时库存
    let mut qty: Option<i64> = None;
    let mut available = false;
    if let Ok(mut process) = ctw_memory::LiveProcess::attach(GAME_EXE) {
        let base = process.base;
        let image = process.image_path();
        let mut game = ctw_game::Game::new(&mut process, base);
        if let Ok(items) = game.read_items(image.as_deref()) {
            let rows: Vec<i32> = items
                .iter()
                .filter(|row| row.name_en.to_lowercase() == wanted)
                .map(|row| row.qty.max(0))
                .collect();
            if !rows.is_empty() {
                available = true;
                qty = Some(rows.iter().copied().map(i64::from).sum());
            }
        }
    }
    let (produced_by, used_in) = recipe_files::item_links(&recipes, &wanted);
    let names = item_display_names(&read_config());
    serde_json::json!({
        "ok": true,
        "id": wanted,
        "name": names.get(&wanted).cloned().unwrap_or_else(|| wanted.clone()),
        "available": available,
        "qty": qty,
        "produced_by": produced_by,
        "used_in": used_in
    })
}
/// ── 常用物资清单（F028）──────────────────────────────────────────────
///
/// 存在配置的 `item_quick_settings` 里：{ 物品id: {qty, lock, title} }。
/// 保存只改配置，不改游戏；「一键应用」才写内存。
const ITEM_QUICK_LIMIT: usize = 200;
const ITEM_BATCH_HISTORY_LIMIT: usize = 10_000;

fn read_quick_settings(config: &serde_json::Value) -> Vec<(String, Option<i64>, bool, String)> {
    let mut rows: Vec<(String, Option<i64>, bool, String)> = Vec::new();
    let Some(map) = config
        .get("item_quick_settings")
        .and_then(|value| value.as_object())
    else {
        return rows;
    };
    for (name, entry) in map {
        if name.is_empty() || name.chars().count() > 160 {
            continue;
        }
        let qty = entry
            .get("qty")
            .and_then(|value| value.as_i64())
            .filter(|value| (0..=2_147_483_647).contains(value));
        let lock = entry
            .get("lock")
            .and_then(|value| value.as_bool())
            .unwrap_or(false);
        let title = entry
            .get("title")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .chars()
            .take(80)
            .collect::<String>();
        rows.push((name.clone(), qty, lock, title));
        if rows.len() >= ITEM_QUICK_LIMIT {
            break;
        }
    }
    rows.sort_by(|left, right| left.0.cmp(&right.0));
    rows
}

fn quick_rows(
    config: &serde_json::Value,
    items: &[ctw_game::Item],
    pid: Option<u32>,
) -> serde_json::Value {
    use serde_json::json;
    let settings = read_quick_settings(config);
    if !config.is_object()
        || config.get("item_quick_settings").is_some_and(|v| {
            v.as_object().is_none_or(|map| {
                map.len() != settings.len() || map.values().any(|v| !v.is_object())
            })
        })
    {
        return json!({"ok":false,"error":"常用清单格式或数量异常，未加载不完整清单"});
    }
    let display_names = item_display_names(config);
    let mut current = std::collections::HashMap::new();
    let mut choices = std::collections::BTreeMap::new();
    for (key, name) in &display_names {
        choices.insert(key.clone(), name.clone());
    }
    for item in items {
        let key = item.name_en.to_ascii_lowercase();
        choices
            .entry(key.clone())
            .or_insert_with(|| item.name_en.clone());
        current
            .entry(key)
            .and_modify(|value| *value = None)
            .or_insert(Some(item));
    }
    let mut seen = std::collections::HashSet::new();
    let mut rows = Vec::new();
    for (name, qty, lock, title) in settings {
        let key = name.to_ascii_lowercase();
        if !seen.insert(key.clone()) {
            return json!({"ok":false,"error":"常用清单存在重复物品 ID，请核对配置"});
        }
        let item = current.get(&key).copied().flatten();
        let display = display_names
            .get(&key)
            .or_else(|| (!title.is_empty()).then_some(&title))
            .or_else(|| choices.get(&key))
            .unwrap_or(&name);
        rows.push(json!({
            "id":name,"title":display,"saved_title":title,"qty":qty,"lock":lock,
            "current_qty":item.map(|v|v.qty),"slot":item.map(|v|format!("0x{:X}",v.slot)),
            "available":item.is_some()
        }));
    }
    json!({"ok":true,"pid":pid,"items":rows,"limit":ITEM_QUICK_LIMIT,"choices":choices})
}

/// 本地数据独立读取。没有本局结果时仍可编辑清单，但不能应用。
#[tauri::command(async)]
fn get_item_quick_settings() -> serde_json::Value {
    let config = match read_config_for_write() {
        Ok(config) => config,
        Err(error) => return serde_json::json!({"ok":false,"error":error}),
    };
    if let Ok(mut process) = ctw_memory::LiveProcess::attach(GAME_EXE) {
        let (base, pid) = (process.base, process.pid);
        let image = process.image_path();
        let world = world_session::source(&mut process);
        let mut game = ctw_game::Game::new(&mut process, base);
        if let Ok(items) = game.read_items(image.as_deref()) {
            let mut data = quick_rows(&config, &items, Some(pid));
            data["world_session"] =
                serde_json::json!(world
                    .filter(|token| world_session::source(&mut process).as_ref() == Some(token)));
            data["catalog_token"] = serde_json::json!(hidden_catalog::catalog_token(pid, &items));
            return data;
        }
    }
    quick_rows(&config, &[], None)
}

/// `save_item_quick_setting` —— 加一条或改一条（只写配置）。
#[tauri::command(rename_all = "snake_case")]
fn save_item_quick_setting(
    name_en: String,
    qty: Option<i64>,
    lock: bool,
    title: String,
) -> serde_json::Value {
    let name = name_en.trim().to_string();
    if name.is_empty() || name.chars().count() > 160 {
        return serde_json::json!({"ok": false, "error": "物品 ID 无效"});
    }
    if !qty.is_some_and(|n| (0..=99999).contains(&n)) {
        return serde_json::json!({"ok": false, "error": "目标数量应为 0 至 99999 的整数"});
    }
    let mut config = match read_config_for_write() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let Some(map) = config
        .as_object_mut()
        .map(|object| {
            object
                .entry("item_quick_settings")
                .or_insert_with(|| serde_json::json!({}))
        })
        .and_then(|value| value.as_object_mut())
    else {
        return serde_json::json!({"ok": false, "error": "配置格式异常"});
    };
    if map
        .keys()
        .any(|key| key != &name && key.eq_ignore_ascii_case(&name))
    {
        return serde_json::json!({"ok":false,"error":"清单中已有同名物品，请在原条目上编辑"});
    }
    if !map.contains_key(&name) && map.len() >= ITEM_QUICK_LIMIT {
        return serde_json::json!({"ok": false, "error": format!("清单最多 {ITEM_QUICK_LIMIT} 项")});
    }
    map.insert(
        name.clone(),
        serde_json::json!({
            "qty": qty,
            "lock": lock,
            "title": title.trim().chars().take(80).collect::<String>()
        }),
    );
    match write_config(&config) {
        Ok(()) => serde_json::json!({"ok": true, "id": name}),
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

/// `remove_item_quick_setting` —— 只删清单项，不动游戏里的物品。
#[tauri::command(rename_all = "snake_case")]
fn remove_item_quick_setting(name_en: String) -> serde_json::Value {
    let name = name_en.trim().to_string();
    let mut config = match read_config_for_write() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let removed = config
        .get_mut("item_quick_settings")
        .and_then(|value| value.as_object_mut())
        .map(|map| map.remove(&name).is_some())
        .unwrap_or(false);
    if !removed {
        return serde_json::json!({"ok": false, "error": "清单里没有这一项"});
    }
    match write_config(&config) {
        Ok(()) => serde_json::json!({"ok": true, "id": name}),
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

// 批量确认绑定到界面上看到的每个条目，不沿用常用清单的截断逻辑。
struct InventorySelection {
    pid: u32,
    rows: Vec<(String, i32)>,
    expected: std::collections::HashMap<String, (u32, i32)>,
}

impl InventorySelection {
    fn parse(pid: u32, settings: &serde_json::Value) -> Result<Self, String> {
        let map = settings.as_object().ok_or("选中物品格式错误")?;
        if pid == 0 || map.is_empty() || map.len() > ITEM_BATCH_HISTORY_LIMIT {
            return Err("请重新连接并检查勾选数量".into());
        }
        let mut expected = std::collections::HashMap::new();
        let mut slots = std::collections::HashSet::new();
        let mut rows = Vec::with_capacity(map.len());
        for (id, row) in map {
            if id.is_empty() || id.trim() != id || id.chars().count() > 160 {
                return Err("请检查勾选物品的 ID".into());
            }
            let slot = row["slot"]
                .as_str()
                .and_then(|value| value.strip_prefix("0x"))
                .and_then(|value| u32::from_str_radix(value, 16).ok())
                .filter(|value| *value != 0)
                .ok_or("选中物品的槽位无效")?;
            let before = row["before"]
                .as_i64()
                .and_then(|v| i32::try_from(v).ok())
                .filter(|v| (0..=99999).contains(v))
                .ok_or("原数量超出可撤销范围")?;
            let qty = row["qty"]
                .as_i64()
                .filter(|v| (0..=99999).contains(v))
                .ok_or("目标数量应为 0 至 99999 的整数")?;
            if !slots.insert(slot)
                || expected
                    .insert(id.to_ascii_lowercase(), (slot, before))
                    .is_some()
            {
                return Err("勾选物品的 ID 或槽位重复".into());
            }
            rows.push((id.clone(), qty as i32));
        }
        Ok(Self {
            pid,
            rows,
            expected,
        })
    }

    fn validate(&self, pid: u32, items: &[ctw_game::Item]) -> Result<(), String> {
        if self.pid != pid {
            return Err("游戏会话已变化，请重新勾选".into());
        }
        let mut seen = std::collections::HashSet::new();
        for item in items {
            let id = item.name_en.to_ascii_lowercase();
            if let Some(&expected) = self.expected.get(&id) {
                if expected != (item.slot, item.qty) || !seen.insert(id) {
                    return Err("选中物品已变化或有重名，请刷新后重新确认".into());
                }
            }
        }
        if seen.len() != self.rows.len() {
            return Err("选中物品已缺失，请刷新后重新确认".into());
        }
        Ok(())
    }
}

fn parse_quick_request(
    config: &serde_json::Value,
    pid: u32,
    settings: &serde_json::Value,
    all: bool,
) -> Result<(InventorySelection, Vec<(String, i32)>), String> {
    let selection = InventorySelection::parse(pid, settings)?;
    let stored = config["item_quick_settings"]
        .as_object()
        .ok_or("未找到常用清单")?;
    if stored.len() > ITEM_QUICK_LIMIT || (all && stored.len() != selection.rows.len()) {
        return Err("清单已变化，请刷新再确认".into());
    }
    let mut locks = Vec::new();
    for (id, qty) in &selection.rows {
        let row = stored.get(id).ok_or("物品已从清单移除")?;
        let lock = row["lock"].as_bool().unwrap_or(false);
        if row["qty"] != *qty || settings[id]["lock"] != lock {
            return Err(format!("{id} 的目标或锁定设置已变化，请刷新后重新确认"));
        }
        if lock {
            locks.push((id.clone(), *qty));
        }
    }
    Ok((selection, locks))
}

/// Apply the exact confirmed list, preserving other locks in this world.
#[tauri::command(async,rename_all = "snake_case")]
fn apply_item_quick_settings(
    pid: u32,
    world_session: String,
    catalog_token: String,
    settings: serde_json::Value,
    all: bool,
    top_up: Option<bool>,
) -> serde_json::Value {
    stock_session::response((|| {
        let (selection, locks) =
            parse_quick_request(&read_config_for_write()?, pid, &settings, all)?;
        let source = stock_session::Source::new(pid, world_session, catalog_token);
        let request = if top_up.unwrap_or(false) {
            stock_session::Request::Rows(selection, stock_session::Scope::TopUp, Vec::new())
        } else {
            stock_session::Request::Rows(selection, stock_session::Scope::Quick, locks)
        };
        stock_session::run(source, request)
    })())
}

#[tauri::command(async,rename_all = "snake_case")]
fn apply_item_quick_selection(
    pid: u32,
    world_session: String,
    catalog_token: String,
    settings: serde_json::Value,
) -> serde_json::Value {
    let source = stock_session::Source::new(pid, world_session, catalog_token);
    stock_session::response(
        InventorySelection::parse(pid, &settings).and_then(|selection| {
            stock_session::run(
                source,
                stock_session::Request::Rows(selection, stock_session::Scope::Selected, vec![]),
            )
        }),
    )
}

#[tauri::command(async,rename_all = "snake_case")]
fn preview_all_item_quantities(
    pid: u32,
    world_session: String,
    catalog_token: String,
    quantity: i32,
) -> serde_json::Value {
    let source = stock_session::Source::new(pid, world_session, catalog_token);
    stock_session::response(stock_session::run(
        source,
        stock_session::Request::Whole {
            quantity,
            snapshot: None,
        },
    ))
}

#[tauri::command(async,rename_all = "snake_case")]
fn set_all_item_quantities(
    pid: u32,
    world_session: String,
    catalog_token: String,
    quantity: i32,
    snapshot: String,
) -> serde_json::Value {
    let source = stock_session::Source::new(pid, world_session, catalog_token);
    stock_session::response(stock_session::run(
        source,
        stock_session::Request::Whole {
            quantity,
            snapshot: Some(snapshot),
        },
    ))
}

#[tauri::command(async,rename_all = "snake_case")]
fn toggle_item_lock(
    pid: u32,
    world_session: String,
    catalog_token: String,
    name_en: String,
    slot: Option<String>,
    before: Option<i32>,
    qty: i32,
    enabled: bool,
) -> serde_json::Value {
    let source = stock_session::Source::new(pid, world_session, catalog_token);
    if !enabled {
        return stock_session::response(stock_session::unlock(source, name_en, qty));
    }
    stock_session::response((|| {
        let request = stock_session::single(
            &source,
            name_en,
            slot.ok_or("缺少库存位置")?,
            before.ok_or("缺少原数量")?,
            qty,
            true,
        )?;
        stock_session::run(source, request)
    })())
}

#[tauri::command(async)]
fn get_locked_items() -> serde_json::Value {
    let Ok(mut locks) = item_locks().lock() else {
        return serde_json::json!({"ok":false,"error":"锁定状态不可用"});
    };
    locks.sync(ctw_memory::find_pid(GAME_EXE));
    locks.report()
}

// Use the same SHA-256 implementation as snapshot verification. Hash the
// current file on every explicit check so a disk update cannot go unnoticed.
use crate::save_snapshots::digest as sha256_hex;

const NATIVE_LAYOUT_PROFILES: [(&str, &str, &str, u32); 2] = [
    (
        "steam-v1-build-21776357",
        "9ed44877dbc1b7ee59bbcbc5eaa15e8bd168c432ee8e422030d2245f4e0f8fbd",
        "Steam 构建 21776357",
        0,
    ),
    (
        "steam-v1-local-20260202",
        "9adfdd40816e8a820a1cbc3967401e3fa0eb59c85e6c7475b30227b0d956ab6c",
        "原生调用可用",
        18,
    ),
];

#[tauri::command(async)]
fn get_native_layout_profile() -> serde_json::Value {
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({
                "ok": false,
                "recognized": false,
                "error": format!("附加失败: {error}"),
            });
        }
    };
    native_layout_profile_for_process(&mut process)
}

// A preview never grants edit access. Recheck the actual process, including
// its existing version policy, independently of any renderer state.
fn reviewed_process(pid: u32) -> Result<ctw_memory::LiveProcess, String> {
    let mut process = ctw_memory::LiveProcess::attach(GAME_EXE).map_err(|e| e.to_string())?;
    if process.pid != pid || !ctw_memory::supports_steam_write(process.read_only_build()) {
        return Err("当前版本只读或游戏已切换，请重新读取".into());
    }
    // These direct field transactions use the matching read layout and their
    // own expected-value and read-back checks. They do not depend on the old
    // native fingerprint table.
    if matches!(
        ctw_game::read_layout::ReadLayout::for_build(process.read_only_build()).steam,
        Some(ctw_memory::STEAM_27501645) | Some(ctw_memory::STEAM_27594712)
    ) {
        return Ok(process);
    }
    let profile = native_layout_profile_for_process(&mut process);
    if profile["ok"] != true || profile["recognized"] != true {
        return Err("游戏版本尚未通过本局应用校验".into());
    }
    Ok(process)
}

fn native_layout_profile_for_process(process: &mut ctw_memory::LiveProcess) -> serde_json::Value {
    let Some(path) = process.image_path() else {
        return serde_json::json!({
            "ok": false,
            "recognized": false,
            "error": "拿不到游戏 exe 路径",
        });
    };
    let bytes = match std::fs::read(&path) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({
                "ok": false,
                "recognized": false,
                "error": format!("读 exe 失败: {error}"),
            });
        }
    };
    let digest = sha256_hex(&bytes);
    if !ctw_memory::supports_steam_write(process.read_only_build()) {
        let build = process.read_only_build();
        let build_label = build
            .map(|value| value.to_string())
            .unwrap_or_else(|| "未知".to_owned());
        let matched = matches_steam_read_build(build, &digest);
        return serde_json::json!({
            "ok":false, "recognized":false, "read_recognized":matched, "read_only":true,
            "key":if matched {format!("steam-{build_label}-read")} else {"unknown".to_owned()},
            "label":if matched {format!("Steam {build_label} · 只读")} else {"运行版本与磁盘文件不一致".to_owned()},
            "sha256":digest,"exe_path":path,"delta_count":0,"deltas":0,
            "error":"当前运行版本仅支持读取，原生调用未验证"
        });
    }
    for (key, sha, label, deltas) in NATIVE_LAYOUT_PROFILES {
        if sha.eq_ignore_ascii_case(&digest) {
            return serde_json::json!({
                "ok": true,
                "recognized": true,
                "key": key,
                "label": label,
                "sha256": digest,
                "exe_path": path.clone(),
                "delta_count": deltas,
                "deltas": deltas,
                "error": "",
                "note": "指纹已匹配；code cave 安装尚未移植"
            });
        }
    }
    serde_json::json!({
        // 原实现的 ok 就等于 recognized：没命中不算成功，只是如实报告未收录。
        "ok": false,
        "recognized": false,
        "key": "unknown",
        "label": "未收录版本",
        "sha256": digest,
        "exe_path": path.clone(),
        "delta_count": 0,
        "deltas": 0,
        "error": "没有匹配的原生调用布局；原生调度功能保持保护",
        "note": "这个 exe 不在已验证版本表里；不会猜测地址"
    })
}

/// 9 个 code cave 挂载点的原始字节（RVA 相对模块基址）。
///
/// 来源是 Python 的 `WAVE_PORTAL_HOOKS`。这里只**读取比对**，
/// 不写任何字节 —— 先确认「这个 exe 的这 9 处确实是预期指令」，
/// 才谈得上安装。任何一处不匹配就整体拒绝，绝不猜。
const HOOK_SITE_BYTES: [(&str, u32, &[u8]); 9] = [
    (
        "portal_update",
        0x5B98C5,
        &[0x33, 0xC0, 0x89, 0x85, 0x70, 0xFF, 0xFF, 0xFF],
    ),
    ("personal_tick", 0x1FFBC0, &[0xD9, 0x41, 0x18, 0xC3, 0xCC]),
    (
        "day_close",
        0x5B990B,
        &[0x8B, 0xCF, 0xE8, 0x7E, 0xC8, 0xFF, 0xFF],
    ),
    (
        "close_post",
        0x5B6446,
        &[0x8B, 0x4E, 0x3C, 0x8D, 0x7E, 0x38],
    ),
    (
        "portal_slow",
        0x852BD5,
        &[0x83, 0x78, 0x64, 0x00, 0x75, 0x07],
    ),
    (
        "portal_count",
        0x5B6AAD,
        &[0x39, 0x5D, 0xF0, 0x0F, 0x8E, 0xEC, 0x00, 0x00, 0x00],
    ),
    (
        "portal_delay",
        0x5B6B3E,
        &[
            0xF3, 0x0F, 0x11, 0x09, 0x89, 0x71, 0x0C, 0x89, 0x41, 0x10, 0xC6, 0x41, 0x14, 0x00,
        ],
    ),
    (
        "portal_ready",
        0x5B9F83,
        &[0xF3, 0x0F, 0x10, 0x04, 0x31, 0xF3, 0x0F, 0x5C, 0xC2],
    ),
    ("position", 0x5B6AE5, &[0x8B, 0x08, 0x8B, 0x40, 0x04]),
];

/// 校验 9 个挂载点的原始字节是否和已验证版本一致（只读）。
#[tauri::command]
fn verify_hook_sites() -> serde_json::Value {
    let process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("附加失败: {error}")});
        }
    };
    let base = process.base;
    let memory = ctw_memory::Memory::new(process);
    let mut sites: Vec<serde_json::Value> = Vec::new();
    let mut matched = 0u32;
    for (name, rva, expected) in HOOK_SITE_BYTES {
        let address = base.wrapping_add(rva);
        match memory.read_bytes(address, expected.len()) {
            Ok(actual) => {
                let same = actual.as_slice() == expected;
                if same {
                    matched += 1;
                }
                sites.push(serde_json::json!({
                    "name": name,
                    "rva": format!("0x{rva:X}"),
                    "address": format!("0x{address:X}"),
                    "match": same,
                    "expected": expected.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" "),
                    "actual": actual.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" "),
                }));
            }
            Err(error) => sites.push(serde_json::json!({
                "name": name,
                "rva": format!("0x{rva:X}"),
                "match": false,
                "error": format!("{error}"),
            })),
        }
    }
    serde_json::json!({
        "ok": true,
        "base": format!("0x{base:X}"),
        "total": HOOK_SITE_BYTES.len(),
        "matched": matched,
        "all_match": matched as usize == HOOK_SITE_BYTES.len(),
        "sites": sites,
        "note": "只读校验；未写入任何字节",
    })
}

/// code cave 探测：分配 → 写入 → 读回 → 释放，全程**不改游戏代码**。
///
/// 这一步验证的是「能不能安全操作目标进程的内存」。
/// 通过之后才谈得上真的 patch 挂载点。
#[tauri::command]
fn probe_code_cave() -> serde_json::Value {
    const SIZE: usize = 256;
    const MARKER: &[u8] = b"CTW-CAVE-PROBE-0123456789";
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "stage": "attach", "error": format!("{error}")});
        }
    };
    let address = match process.allocate_executable(SIZE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "stage": "allocate", "error": format!("{error}")});
        }
    };
    let write = process.write_bytes(address, MARKER);
    let readback = process.read_bytes(address, MARKER.len());
    let freed = process.free(address);
    let verified = match (&write, &readback) {
        (Ok(()), Ok(bytes)) => bytes.as_slice() == MARKER,
        _ => false,
    };
    serde_json::json!({
        "ok": write.is_ok() && verified && freed.is_ok(),
        "address": format!("0x{address:X}"),
        "size": SIZE,
        "write": write.is_ok(),
        "readback_match": verified,
        "freed": freed.is_ok(),
        "write_error": write.err().map(|e| format!("{e}")),
        "free_error": freed.err().map(|e| format!("{e}")),
        "note": "只操作自己分配的内存；游戏代码未改动",
    })
}

/// 把真实的 5,242 字节控制器写进目标进程再读回比对（**不执行、不挂钩子**）。
///
/// 这一步验证的是「数据路径」：按实际 (模块基址, cave 基址) 生成的机器码，
/// 能不能原样落进游戏进程。写入后立即释放，游戏代码一个字节都没动。
///
/// 前置条件照旧：布局必须被收录，9 个挂载点必须全部匹配，否则直接拒绝。
#[tauri::command]
fn stage_code_cave() -> serde_json::Value {
    let layout = get_native_layout_profile();
    if !layout
        .get("recognized")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return serde_json::json!({
            "ok": false, "stage": "layout",
            "error": layout.get("error").and_then(|v| v.as_str()).unwrap_or("布局未收录")
        });
    }
    let hooks = verify_hook_sites();
    if !hooks
        .get("all_match")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return serde_json::json!({
            "ok": false, "stage": "hooks",
            "error": "挂载点字节不匹配，拒绝写入控制器"
        });
    }
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "stage": "attach", "error": format!("{error}")});
        }
    };
    let base = process.base;
    // 数据区在 cave + 0x1800，留出 0x400 字节够放队列字段
    let size = ctw_game::cave::CAVE_LEN + ctw_game::cave::DATA_OFFSET as usize + 0x400;
    let address = match process.allocate_executable(size) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "stage": "allocate", "error": format!("{error}")});
        }
    };
    let code = ctw_game::cave::build_cave(base, address);
    let write = process.write_bytes(address, &code);
    let readback = process.read_bytes(address, code.len());
    let freed = process.free(address);
    let verified = match (&write, &readback) {
        (Ok(()), Ok(bytes)) => bytes.as_slice() == code.as_slice(),
        _ => false,
    };
    let labels: Vec<serde_json::Value> = ctw_game::cave::CAVE_LABELS
        .iter()
        .map(|(name, offset)| {
            serde_json::json!({
                "name": name,
                "offset": format!("0x{offset:X}"),
                "address": format!("0x{:X}", address.wrapping_add(*offset)),
            })
        })
        .collect();
    serde_json::json!({
        "ok": write.is_ok() && verified && freed.is_ok(),
        "stage": "done",
        "module_base": format!("0x{base:X}"),
        "cave_address": format!("0x{address:X}"),
        "cave_len": ctw_game::cave::CAVE_LEN,
        "data_address": format!("0x{:X}", address.wrapping_add(ctw_game::cave::DATA_OFFSET)),
        "write": write.is_ok(),
        "readback_match": verified,
        "freed": freed.is_ok(),
        "write_error": write.err().map(|e| format!("{e}")),
        "free_error": freed.err().map(|e| format!("{e}")),
        "labels": labels,
        "note": "只写自己分配的内存并立即释放；没有执行、没有挂钩子、游戏代码未改动",
    })
}

/// 挂载点名 → cave 标签名。原实现里第一个点叫 `update`，其余同名。
const HOOK_LABEL_ALIAS: [(&str, &str); 9] = [
    ("portal_update", "update"),
    ("personal_tick", "personal_tick"),
    ("day_close", "day_close"),
    ("close_post", "close_post"),
    ("portal_slow", "portal_slow"),
    ("portal_count", "portal_count"),
    ("portal_delay", "portal_delay"),
    ("portal_ready", "portal_ready"),
    ("position", "position"),
];

const PAGE_EXECUTE_READWRITE: u32 = 0x40;

/// 控制器标签，必须写在数据区里 —— 控制器代码会校验它。
/// 来源：`WAVE_PORTAL_CONTROLLER_TAG` / `_TAG_OFF`（craft_web_v1.0.py 12825/12850 行）。
const CAVE_TAG: &[u8] = b"CWVPCTL38\x00";
const CAVE_TAG_OFF: u32 = 0x1F0;
/// 原实现分配的 cave 总大小。
const CAVE_ALLOC_SIZE: usize = 0x3000;

/// 装上 9 个挂载点、停留一小段时间、然后全部还原并逐点校验。
///
/// **这是本工程唯一会临时改动游戏代码的命令。** 做成原子操作：
///   * 前置：布局必须被收录、9 个挂载点必须全部匹配，否则直接拒绝；
///   * 安装/还原全程挂起游戏线程（`ProcessPause` 是 RAII，panic 也会恢复）；
///   * 任何一步失败立刻还原已经装上的点，不留半装状态；
///   * 结束前重新跑 `verify_hook_sites`，9 个点必须逐字节回到原样。
///
/// 停留时间默认 250 ms，上限 2000 ms —— 够游戏跑若干帧，又不至于长时间带补丁。
#[tauri::command(rename_all = "snake_case")]
fn install_code_cave_probe(dwell_ms: Option<u64>) -> serde_json::Value {
    let Ok(_lock) = CAVE_CODE_LOCK.lock() else {
        return serde_json::json!({"ok": false, "error": "游戏控制器写入锁不可用"});
    };
    let dwell = dwell_ms.unwrap_or(250).min(2000);

    let layout = get_native_layout_profile();
    if !layout
        .get("recognized")
        .and_then(|value| value.as_bool())
        .unwrap_or(false)
    {
        return serde_json::json!({
            "ok": false, "stage": "layout",
            "error": layout.get("error").and_then(|v| v.as_str()).unwrap_or("布局未收录")
        });
    }
    let before = verify_hook_sites();
    if !before
        .get("all_match")
        .and_then(|value| value.as_bool())
        .unwrap_or(false)
    {
        return serde_json::json!({
            "ok": false, "stage": "hooks",
            "error": "挂载点字节不匹配，拒绝安装"
        });
    }

    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "stage": "attach", "error": format!("{error}")});
        }
    };
    let base = process.base;
    let cave = match process.allocate_executable(CAVE_ALLOC_SIZE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "stage": "allocate", "error": format!("{error}")});
        }
    };

    // 生成控制器并写进去，读回必须一致。
    let code = ctw_game::cave::build_cave(base, cave);
    let staged = process
        .write_bytes(cave, &code)
        .and_then(|()| process.read_bytes(cave, code.len()))
        .map(|bytes| bytes == code);
    // 数据区清零（原实现写 0x1000 字节），再补上控制器标签 —— 少了标签控制器不会干活。
    let data = cave.wrapping_add(ctw_game::cave::DATA_OFFSET);
    let cleared = process.write_bytes(data, &vec![0u8; 0x1000]).is_ok();
    let tagged = process
        .write_bytes(data.wrapping_add(CAVE_TAG_OFF), CAVE_TAG)
        .is_ok();
    if !matches!(staged, Ok(true)) || !cleared || !tagged {
        let _ = process.free(cave);
        return serde_json::json!({
            "ok": false, "stage": "stage",
            "error": "控制器写入 / 数据区初始化失败，未安装任何钩子"
        });
    }

    // 预先算好 9 条跳转，任何一条超出 ±2GB 就整体放弃。
    let mut patches: Vec<(&'static str, u32, &'static [u8], Vec<u8>)> = Vec::new();
    for (name, rva, original) in HOOK_SITE_BYTES {
        let label = HOOK_LABEL_ALIAS
            .iter()
            .find(|(hook, _)| *hook == name)
            .map(|(_, label)| *label)
            .unwrap_or(name);
        let Some(target) = ctw_game::cave::label_address(cave, label) else {
            let _ = process.free(cave);
            return serde_json::json!({
                "ok": false, "stage": "label",
                "error": format!("cave 里没有标签 {label}")
            });
        };
        let site = base.wrapping_add(rva);
        let displacement = target as i64 - (site as i64 + 5);
        if displacement < i32::MIN as i64 || displacement > i32::MAX as i64 {
            let _ = process.free(cave);
            return serde_json::json!({
                "ok": false, "stage": "range",
                "error": format!("{name} 的跳转超出 ±2GB")
            });
        }
        if original.len() < 5 {
            let _ = process.free(cave);
            return serde_json::json!({
                "ok": false, "stage": "range",
                "error": format!("{name} 只有 {} 字节，放不下 5 字节跳转", original.len())
            });
        }
        let mut bytes = vec![0xE9u8];
        bytes.extend_from_slice(&(displacement as i32).to_le_bytes());
        bytes.extend(std::iter::repeat(0x90).take(original.len() - 5));
        patches.push((name, site, original, bytes));
    }

    let mut rows: Vec<serde_json::Value> = Vec::new();
    let mut installed: Vec<(&'static str, u32, &'static [u8])> = Vec::new();
    let mut install_ok = true;
    {
        // 挂起期间不做任何其它事；守卫离开作用域自动恢复。
        let pause = match process.suspend() {
            Ok(value) => value,
            Err(error) => {
                let _ = process.free(cave);
                return serde_json::json!({
                    "ok": false, "stage": "suspend", "error": format!("{error}")
                });
            }
        };
        for (name, site, original, jmp) in &patches {
            let old_protect = match process.protect(*site, jmp.len(), PAGE_EXECUTE_READWRITE) {
                Ok(value) => value,
                Err(error) => {
                    rows.push(serde_json::json!({
                        "name": name, "stage": "protect", "error": format!("{error}")
                    }));
                    install_ok = false;
                    break;
                }
            };
            let wrote = process.write_bytes(*site, jmp).is_ok();
            let readback = process
                .read_bytes(*site, jmp.len())
                .map(|bytes| &bytes == jmp)
                .unwrap_or(false);
            let _ = process.protect(*site, jmp.len(), old_protect);
            if !(wrote && readback) {
                rows.push(serde_json::json!({
                    "name": name, "stage": "install",
                    "wrote": wrote, "readback": readback
                }));
                install_ok = false;
                break;
            }
            installed.push((name, *site, original));
            rows.push(serde_json::json!({
                "name": name,
                "site": format!("0x{site:X}"),
                "target": format!("0x{:X}", cave.wrapping_add(
                    ctw_game::cave::label_address(cave, HOOK_LABEL_ALIAS
                        .iter().find(|(hook, _)| hook == name).map(|(_, l)| *l).unwrap_or(name))
                        .map(|addr| addr - cave).unwrap_or(0))),
                "installed": true,
                "original": original.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" "),
            }));
        }
        if install_ok {
            std::thread::sleep(std::time::Duration::from_millis(dwell));
        }
        // 无论成功与否，逆序还原已经装上的点。
        for (name, site, original) in installed.iter().rev() {
            let old_protect = process.protect(*site, original.len(), PAGE_EXECUTE_READWRITE);
            let wrote = process.write_bytes(*site, original).is_ok();
            let back = process
                .read_bytes(*site, original.len())
                .map(|bytes| bytes.as_slice() == *original)
                .unwrap_or(false);
            if let Ok(value) = old_protect {
                let _ = process.protect(*site, original.len(), value);
            }
            rows.push(serde_json::json!({
                "name": name, "stage": "restore",
                "wrote": wrote, "restored": back
            }));
        }
        drop(pause);
    }
    let freed = process.free(cave).is_ok();

    // 最终校验：9 个点必须回到原始字节。
    let after = verify_hook_sites();
    let restored_all = after
        .get("all_match")
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    serde_json::json!({
        "ok": install_ok && restored_all && freed,
        "stage": "done",
        "module_base": format!("0x{base:X}"),
        "cave_address": format!("0x{cave:X}"),
        "cave_len": ctw_game::cave::CAVE_LEN,
        "dwell_ms": dwell,
        "installed_count": installed.len(),
        "install_ok": install_ok,
        "restored_all": restored_all,
        "freed": freed,
        "rows": rows,
        "note": "装完立即卸载；结束前逐点校验回到原始字节",
    })
}

// ── 个人技能定义节点（F017 增删的前置）────────────────────────────────
//
// 原实现 `_resolve_v1_personal_skill_nodes`：从任意一个带技能的矮人记录里
// 取 `node = *(record)`，按该技能在固定顺序里的下标反推出整张表的基址，
// 再把 14 个节点逐个读回定义 id 校验。**任何一步不对就整体放弃**，不猜。
const PSK_ORDER: [&str; 14] = [
    "logger",
    "miner",
    "fisher",
    "swordsman",
    "archer",
    "cook",
    "smith",
    "carpenter",
    "mage",
    "miller",
    "hunter",
    "climber",
    "swimmer",
    "stonecutter",
];
const PSK_NODE_STRIDE: u32 = 0x88;
const PSK_DEF_ID_OFF: u32 = 0x58;
const PSK_RECORD_SIZE: u32 = 0x2C;
const PSK_VECTOR_OFF: u32 = 0x888;
const PSK_MAX_PER_DWARF: u32 = 32;
/// 队列字段（相对控制器数据区）。
const PSK_REQ_OFF: u32 = 0x180;
const PSK_WORKER_OFF: u32 = 0x184;
const PSK_NODE_OFF: u32 = 0x188;
const PSK_OP_OFF: u32 = 0x18C;
const PSK_INDEX_OFF: u32 = 0x190;
const PSK_RESULT_OFF: u32 = 0x194;
const PSK_ADD: i32 = 1;
const PSK_REMOVE: i32 = 2;
/// 原生添加函数的入口与指纹（原实现每次 ADD 前都要核对）。
const PSK_ADD_RVA: u32 = 0x68F8B0;
const PSK_ADD_PREFIX: [u8; 9] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x10, 0x8B, 0x51, 0x0C];

/// 读一个定义节点持有的技能 id（`node -> definition -> +0x58 ASCII`）。
fn psk_node_id<M: ctw_memory::MemorySource>(
    game: &ctw_game::Game<'_, M>,
    node: u32,
) -> Option<String> {
    if !(0x10000..0xFFF0_0000).contains(&node) {
        return None;
    }
    let definition = game.peek_i32(node)? as u32;
    if !(0x10000..0xFFF0_0000).contains(&definition) {
        return None;
    }
    let bytes = game.peek_bytes(definition.wrapping_add(PSK_DEF_ID_OFF), 32)?;
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    let text = String::from_utf8_lossy(&bytes[..end]).trim().to_lowercase();
    PSK_ORDER.contains(&text.as_str()).then_some(text)
}

/// 从任意一个带技能的矮人反推整张 14 节点表；全表校验通过才返回。
fn psk_resolve_nodes<M: ctw_memory::MemorySource>(
    game: &mut ctw_game::Game<'_, M>,
) -> Result<Vec<(&'static str, u32)>, String> {
    let dwarves = game
        .read_dwarves(None)
        .map_err(|error| format!("读矮人失败: {error}"))?;
    for dwarf in &dwarves {
        let vector = dwarf.address.wrapping_add(PSK_VECTOR_OFF);
        let begin = game.peek_i32(vector).unwrap_or(0) as u32;
        let end = game.peek_i32(vector.wrapping_add(4)).unwrap_or(0) as u32;
        let cap = game.peek_i32(vector.wrapping_add(8)).unwrap_or(0) as u32;
        if begin == 0 || end < begin || cap < end {
            continue;
        }
        let span = end - begin;
        if span % PSK_RECORD_SIZE != 0 {
            continue;
        }
        let count = span / PSK_RECORD_SIZE;
        if count == 0 || count > PSK_MAX_PER_DWARF {
            continue;
        }
        for step in 0..count {
            let record = begin + step * PSK_RECORD_SIZE;
            // 指针链是 record -> node -> definition -> id，少一层就会读错。
            let node = game.peek_i32(record).unwrap_or(0) as u32;
            let Some(skill_id) = psk_node_id(game, node) else {
                continue;
            };
            let index = PSK_ORDER
                .iter()
                .position(|known| *known == skill_id.as_str())
                .unwrap_or(0) as u32;
            let table = match node.checked_sub(index.wrapping_mul(PSK_NODE_STRIDE)) {
                Some(value) if value >= 0x10000 => value,
                _ => continue,
            };
            let mut nodes: Vec<(&'static str, u32)> = Vec::with_capacity(PSK_ORDER.len());
            let mut all_ok = true;
            for (known_index, known_id) in PSK_ORDER.iter().enumerate() {
                let address = table.wrapping_add(known_index as u32 * PSK_NODE_STRIDE);
                match psk_node_id(game, address) {
                    Some(found) if found == *known_id => nodes.push((known_id, address)),
                    _ => {
                        all_ok = false;
                        break;
                    }
                }
            }
            if all_ok && nodes.len() == PSK_ORDER.len() {
                return Ok(nodes);
            }
        }
    }
    Err("没有找到可校验的个人技能定义表".to_string())
}

type InstalledCaveSites = Vec<(&'static str, u32, &'static [u8])>;

static CAVE_CODE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn cave_install(
    process: &mut ctw_memory::LiveProcess,
) -> Result<(u32, InstalledCaveSites), String> {
    cave_install_sites(process, None, &HOOK_SITE_BYTES)
}

fn cave_install_sites(
    process: &mut ctw_memory::LiveProcess,
    retained: Option<u32>,
    sites: &[(&'static str, u32, &'static [u8])],
) -> Result<(u32, InstalledCaveSites), String> {
    let _lock = CAVE_CODE_LOCK
        .lock()
        .map_err(|_| "游戏控制器写入锁不可用")?;
    let base = process.base;
    let cave = match retained {
        Some(value) => value,
        None => process
            .allocate_executable(CAVE_ALLOC_SIZE)
            .map_err(|error| format!("分配 cave 失败: {error}"))?,
    };
    let install_error = |process: &mut ctw_memory::LiveProcess, error| {
        if retained.is_none() {
            let _ = process.free(cave);
        }
        Err(error)
    };
    let code = ctw_game::cave::build_cave(base, cave);
    if retained.is_none() {
        let data = cave + ctw_game::cave::DATA_OFFSET;
        if process.write_bytes(cave, &code).is_err()
            || process.write_bytes(data, &vec![0u8; 0x1000]).is_err()
            || process.write_bytes(data + CAVE_TAG_OFF, CAVE_TAG).is_err()
        {
            return install_error(process, "控制器写入 / 数据区初始化失败".to_string());
        }
    }
    if !process
        .read_bytes(cave, code.len())
        .is_ok_and(|bytes| bytes == code)
    {
        return install_error(process, "控制器代码读回不一致".to_string());
    }

    let mut patches = Vec::with_capacity(sites.len());
    for &(name, rva, original) in sites {
        let label = HOOK_LABEL_ALIAS
            .iter()
            .find(|(hook, _)| *hook == name)
            .map(|(_, label)| *label)
            .unwrap_or(name);
        let Some(target) = ctw_game::cave::label_address(cave, label) else {
            return install_error(process, format!("cave 里没有标签 {label}"));
        };
        let site = base.wrapping_add(rva);
        let displacement = i64::from(target) - (i64::from(site) + 5);
        let Ok(displacement) = i32::try_from(displacement) else {
            return install_error(process, format!("{name} 的跳转超出 ±2GB"));
        };
        if original.len() < 5 {
            return install_error(process, format!("{name} 放不下 5 字节跳转"));
        }
        let mut bytes = vec![0xE9u8];
        bytes.extend_from_slice(&displacement.to_le_bytes());
        bytes.resize(original.len(), 0x90);
        patches.push((name, site, original, bytes));
    }

    let pause = match process.suspend() {
        Ok(value) => value,
        Err(error) => return install_error(process, format!("挂起失败: {error}")),
    };
    for (name, site, original, _) in &patches {
        if !process
            .read_bytes(*site, original.len())
            .is_ok_and(|actual| actual == *original)
        {
            return install_error(process, format!("{name} 已变化，无法接入本次游戏操作"));
        }
    }
    let mut installed = Vec::with_capacity(patches.len());
    for (name, site, original, bytes) in patches {
        installed.push((name, site, original));
        if !write_cave_site(process, site, &bytes) {
            if restore_cave_sites_while_paused(process, &installed) {
                return install_error(process, format!("{name} 安装失败，已恢复游戏指令"));
            }
            return Err(format!(
                "{name} 安装失败，未确认游戏指令恢复，已保留控制器内存"
            ));
        }
    }
    drop(pause);
    Ok((cave, installed))
}

fn write_cave_site(process: &mut ctw_memory::LiveProcess, site: u32, bytes: &[u8]) -> bool {
    let Ok(protection) = process.protect(site, bytes.len(), PAGE_EXECUTE_READWRITE) else {
        return false;
    };
    let wrote = process.write_bytes(site, bytes).is_ok();
    let flushed = wrote && process.flush_instruction_cache(site, bytes.len()).is_ok();
    let restored_protection = process.protect(site, bytes.len(), protection).is_ok();
    wrote
        && flushed
        && restored_protection
        && process
            .read_bytes(site, bytes.len())
            .is_ok_and(|read| read == bytes)
}

fn restore_cave_sites_while_paused(
    process: &mut ctw_memory::LiveProcess,
    installed: &[(&'static str, u32, &'static [u8])],
) -> bool {
    let mut restored = true;
    for &(_, site, original) in installed.iter().rev() {
        restored &= write_cave_site(process, site, original);
    }
    restored
}

fn detach_cave_sites(
    process: &mut ctw_memory::LiveProcess,
    installed: &[(&'static str, u32, &'static [u8])],
) -> bool {
    let Ok(_lock) = CAVE_CODE_LOCK.lock() else {
        return false;
    };
    let Ok(_pause) = process.suspend() else {
        return false;
    };
    restore_cave_sites_while_paused(process, installed)
}

/// 往队列里投一次个人技能操作，等游戏线程确认。
///
/// 顺序照原实现：先写 `result = -1`，再写四个参数，**最后**才写 `request = 1`。
/// 这样游戏线程要么看到一份完整的请求，要么什么都看不到。
fn psk_queue<M: ctw_memory::MemorySource>(
    game: &mut ctw_game::Game<'_, M>,
    data: u32,
    worker: u32,
    operation: i32,
    node: u32,
    index_value: i32,
) -> Result<i32, String> {
    let request = data.wrapping_add(PSK_REQ_OFF);
    let result = data.wrapping_add(PSK_RESULT_OFF);
    if game.peek_i32(request).unwrap_or(0) != 0 {
        return Err("上一条个人技能操作仍在等待游戏处理".to_string());
    }
    game.write_i32(result, -1)
        .map_err(|_| "写结果槽失败".to_string())?;
    game.write_i32(data.wrapping_add(PSK_WORKER_OFF), worker as i32)
        .map_err(|_| "写 worker 失败".to_string())?;
    game.write_i32(data.wrapping_add(PSK_NODE_OFF), node as i32)
        .map_err(|_| "写 node 失败".to_string())?;
    game.write_i32(data.wrapping_add(PSK_OP_OFF), operation)
        .map_err(|_| "写操作码失败".to_string())?;
    game.write_i32(data.wrapping_add(PSK_INDEX_OFF), index_value)
        .map_err(|_| "写索引失败".to_string())?;
    game.write_i32(request, 1)
        .map_err(|_| "写请求标志失败".to_string())?;

    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(1500);
    loop {
        let value = game.peek_i32(result).unwrap_or(-1);
        if value != -1 {
            return Ok(value);
        }
        if std::time::Instant::now() >= deadline {
            let _ = game.write_i32(
                data.wrapping_add(NATIVE_QUEUE_UNCERTAIN_OFF),
                NATIVE_QUEUE_UNCERTAIN_TAG,
            );
            return Err("游戏没有确认个人技能操作（1.5 秒超时）".to_string());
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
}

/// `hook_personal_skill_add` —— 给一个矮人加一个他还没有的个人技能槽。
///
/// **纯增量**：失败什么都不丢；成功后矮人多一个技能（数值默认 10）。
/// 全程「装控制器 → 投请求 → 等确认 → 卸控制器」，钩子不会留到调用之外。
#[tauri::command(rename_all = "snake_case")]
fn hook_personal_skill_add(
    worker: String,
    skill_id: String,
    value: Option<f64>,
) -> serde_json::Value {
    let layout = get_native_layout_profile();
    if !layout
        .get("recognized")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return serde_json::json!({"ok": false, "stage": "layout", "error": "布局未收录"});
    }
    let before = verify_hook_sites();
    if !before
        .get("all_match")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return serde_json::json!({"ok": false, "stage": "hooks", "error": "挂载点不匹配"});
    }
    let Ok(worker_address) = parse_address(&worker) else {
        return serde_json::json!({"ok": false, "stage": "worker", "error": "矮人地址无效"});
    };
    let wanted = skill_id.trim().to_lowercase();
    if !wanted.is_empty() && !PSK_ORDER.contains(&wanted.as_str()) {
        return serde_json::json!({"ok": false, "stage": "skill", "error": "未知技能 id"});
    }
    let initial = value.unwrap_or(10.0);
    if !initial.is_finite() || !(0.0..=100000.0).contains(&initial) {
        return serde_json::json!({"ok": false, "stage": "value", "error": "技能数值无效"});
    }

    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "stage": "attach", "error": format!("{error}")});
        }
    };
    if !ctw_memory::supports_steam_write(process.read_only_build()) {
        let build = process
            .read_only_build()
            .map(|value| value.to_string())
            .unwrap_or_else(|| "未知".to_owned());
        return serde_json::json!({
            "ok": false,
            "read_only": true,
            "stage": "write_policy",
            "build": build,
            "error": "当前游戏版本仅支持读取个人技能，未执行新增"
        });
    }
    let base = process.base;
    // ADD 之前先核对原生添加函数的指纹，和原实现一致。
    match process.read_bytes(base.wrapping_add(PSK_ADD_RVA), PSK_ADD_PREFIX.len()) {
        Ok(bytes) if bytes == PSK_ADD_PREFIX => {}
        Ok(_) => {
            return serde_json::json!({
                "ok": false, "stage": "native",
                "error": "个人技能原生添加函数与当前游戏版本不匹配"
            });
        }
        Err(error) => {
            return serde_json::json!({
                "ok": false, "stage": "native", "error": format!("读原生函数失败: {error}")
            });
        }
    }
    // 已经有的技能不重复加；skill_id 传空则自动挑一个这个矮人还没有的。
    let mut wanted = wanted;
    {
        let mut game = ctw_game::Game::new(&mut process, base);
        match game.read_personal_skills(worker_address) {
            Ok(skills) => {
                if wanted.is_empty() {
                    match PSK_ORDER
                        .iter()
                        .find(|id| !skills.iter().any(|skill| skill.id == **id))
                    {
                        Some(pick) => wanted = (*pick).to_string(),
                        None => {
                            return serde_json::json!({
                                "ok": true, "changed": false,
                                "message": "这个矮人已经拥有全部 14 个技能槽"
                            });
                        }
                    }
                } else if skills.iter().any(|skill| skill.id == wanted) {
                    return serde_json::json!({
                        "ok": true, "changed": false,
                        "message": format!("这个矮人已经有「{wanted}」技能槽")
                    });
                }
            }
            Err(error) => {
                return serde_json::json!({
                    "ok": false, "stage": "read", "error": format!("读技能槽失败: {error}")
                });
            }
        }
    }

    let Ok(_queue_lock) = NATIVE_QUEUE_LOCK.lock() else {
        return serde_json::json!({"ok": false, "error": "游戏原生请求队列正在退出"});
    };
    let data = match portal_director::ensure_update_queue_data(&mut process) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "stage": "install", "error": error});
        }
    };
    for (offset, label) in [
        (0x00, "红门请求"),
        (0x04, "原生操作"),
        (0xD0, "红门结束请求"),
        (0xE0, "技能升级请求"),
        (0xF0, "收集魔法请求"),
        (PSK_REQ_OFF, "个人技能请求"),
        (RECIPE_UNLOCK_REQ_OFF, "配方解锁请求"),
        (XP_NATIVE_REQUEST, "经验结算请求"),
    ] {
        if read_process_u32(&mut process, data + offset) != Some(0) {
            return serde_json::json!({
                "ok": false,
                "error": format!("{label}正在等待或执行，请完成后重试")
            });
        }
    }

    let mut queued: Result<i32, String> = Err("未执行".to_string());
    let mut node_used = 0u32;
    {
        let mut game = ctw_game::Game::new(&mut process, base);
        match psk_resolve_nodes(&mut game) {
            Ok(nodes) => {
                if let Some((_, node)) = nodes.iter().find(|(id, _)| *id == wanted.as_str()) {
                    node_used = *node;
                    let bits = (initial as f32).to_bits() as i32;
                    queued = psk_queue(&mut game, data, worker_address, PSK_ADD, *node, bits);
                } else {
                    queued = Err(format!("没有解析到「{wanted}」的定义节点"));
                }
            }
            Err(error) => queued = Err(error),
        }
    }

    let queue_timeout = queued
        .as_ref()
        .err()
        .is_some_and(|error| error.contains("游戏没有确认个人技能操作"));
    let mut out = match queued {
        Ok(code) if code == 1 => serde_json::json!({
            "ok": true, "changed": true, "native_result": code,
            "skill": wanted, "node": format!("0x{node_used:X}")
        }),
        Ok(code) => serde_json::json!({
            "ok": false, "stage": "native",
            "error": format!("游戏返回 {code}，未确认成功")
        }),
        Err(error) => serde_json::json!({"ok": false, "stage": "queue", "error": error}),
    };
    if queue_timeout {
        out["submitted"] = serde_json::json!(true);
        out["confirmed"] = serde_json::json!(false);
        out["retry_safe"] = serde_json::json!(false);
    }
    out["controller_shared"] = serde_json::json!(true);
    out
}

/// `hook_personal_skill_remove` —— 删掉一个矮人的某个个人技能槽。
///
/// 和 ADD 同一个队列，只是操作码换成 2、索引换成槽位下标。
/// 原实现按**从后往前**的顺序删，避免删完下标失效；这里只删一个，不需要。
#[tauri::command(rename_all = "snake_case")]
fn hook_personal_skill_remove(worker: String, skill_id: String) -> serde_json::Value {
    let layout = get_native_layout_profile();
    if !layout
        .get("recognized")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return serde_json::json!({"ok": false, "stage": "layout", "error": "布局未收录"});
    }
    let before = verify_hook_sites();
    if !before
        .get("all_match")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return serde_json::json!({"ok": false, "stage": "hooks", "error": "挂载点不匹配"});
    }
    let Ok(worker_address) = parse_address(&worker) else {
        return serde_json::json!({"ok": false, "stage": "worker", "error": "矮人地址无效"});
    };
    let wanted = skill_id.trim().to_lowercase();
    if wanted.is_empty() {
        return serde_json::json!({"ok": false, "stage": "skill", "error": "必须指定要删的技能"});
    }

    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "stage": "attach", "error": format!("{error}")});
        }
    };
    if !ctw_memory::supports_steam_write(process.read_only_build()) {
        let build = process
            .read_only_build()
            .map(|value| value.to_string())
            .unwrap_or_else(|| "未知".to_owned());
        return serde_json::json!({
            "ok": false,
            "read_only": true,
            "stage": "write_policy",
            "build": build,
            "error": "当前游戏版本仅支持读取个人技能，未执行删除"
        });
    }
    let base = process.base;
    // 先定位槽位下标；删一个不存在的技能应当直接说清楚，而不是发一个空请求。
    let index = {
        let mut game = ctw_game::Game::new(&mut process, base);
        match game.read_personal_skills(worker_address) {
            Ok(skills) => match skills.iter().position(|skill| skill.id == wanted) {
                Some(position) => position as i32,
                None => {
                    return serde_json::json!({
                        "ok": true, "changed": false,
                        "message": format!("这个矮人没有「{wanted}」技能槽")
                    });
                }
            },
            Err(error) => {
                return serde_json::json!({
                    "ok": false, "stage": "read", "error": format!("读技能槽失败: {error}")
                });
            }
        }
    };

    let Ok(_queue_lock) = NATIVE_QUEUE_LOCK.lock() else {
        return serde_json::json!({"ok": false, "error": "游戏原生请求队列正在退出"});
    };
    let data = match portal_director::ensure_update_queue_data(&mut process) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "stage": "install", "error": error});
        }
    };
    for (offset, label) in [
        (0x00, "红门请求"),
        (0x04, "原生操作"),
        (0xD0, "红门结束请求"),
        (0xE0, "技能升级请求"),
        (0xF0, "收集魔法请求"),
        (PSK_REQ_OFF, "个人技能请求"),
        (RECIPE_UNLOCK_REQ_OFF, "配方解锁请求"),
        (XP_NATIVE_REQUEST, "经验结算请求"),
    ] {
        if read_process_u32(&mut process, data + offset) != Some(0) {
            return serde_json::json!({
                "ok": false,
                "error": format!("{label}正在等待或执行，请完成后重试")
            });
        }
    }
    let mut queued: Result<i32, String>;
    {
        let mut game = ctw_game::Game::new(&mut process, base);
        queued = psk_queue(&mut game, data, worker_address, PSK_REMOVE, 0, index);
    }
    // 回读确认：这个技能确实不在了。
    let remaining = {
        let mut game = ctw_game::Game::new(&mut process, base);
        game.read_personal_skills(worker_address)
            .map(|skills| {
                skills
                    .iter()
                    .map(|skill| skill.id.clone())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };
    let gone = !remaining.iter().any(|id| *id == wanted);

    let queue_timeout = queued
        .as_ref()
        .err()
        .is_some_and(|error| error.contains("游戏没有确认个人技能操作"));
    let mut out = match queued {
        Ok(code) if code == 1 => serde_json::json!({
            "ok": gone, "changed": true, "native_result": code,
            "skill": wanted, "removed_index": index, "remaining": remaining,
            "error": if gone { serde_json::Value::Null }
                     else { serde_json::json!("游戏返回成功，但回读里技能还在") }
        }),
        Ok(code) => serde_json::json!({
            "ok": false, "stage": "native",
            "error": format!("游戏返回 {code}，未确认成功")
        }),
        Err(error) => serde_json::json!({"ok": false, "stage": "queue", "error": error}),
    };
    if queue_timeout {
        out["submitted"] = serde_json::json!(true);
        out["confirmed"] = serde_json::json!(false);
        out["retry_safe"] = serde_json::json!(false);
    }
    out["controller_shared"] = serde_json::json!(true);
    out
}

// F014 姓名与技能目录可离线查看，生成能力单独核验。
#[tauri::command(async, rename_all = "snake_case")]
fn hook_spawn_dwarf(gender: Option<String>) -> serde_json::Value {
    dwarf_spawn::spawn(gender, None, None)
}

#[tauri::command(async, rename_all = "snake_case")]
fn get_dwarf_spawn_options(catalog_only: Option<bool>) -> serde_json::Value {
    if catalog_only == Some(true) {
        return dwarf_spawn::catalog(true);
    }
    dwarf_spawn::options().unwrap_or_else(|error| {
        serde_json::json!({
            "ok": false,
            "error": error,
        })
    })
}

#[tauri::command(async, rename_all = "snake_case")]
fn spawn_native_dwarf(
    gender: Option<String>,
    name: Option<dwarf_spawn::NameChoice>,
    skills: Option<Vec<dwarf_spawn::SkillChoice>>,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
) -> serde_json::Value {
    let expected = match (expected_pid, expected_world_session.as_deref()) {
        (Some(pid), Some(token)) if pid != 0 && !token.is_empty() => Some((pid, token)),
        (None, None) => None,
        _ => return serde_json::json!({"ok":false,"error":"请重新打开生成窗口读取当前世界"}),
    };
    if expected.is_none() && skills.as_ref().is_some_and(|s| !s.is_empty()) {
        return serde_json::json!({"ok":false,"error":"指定技能前请重新读取生成选项"});
    }
    dwarf_spawn::spawn_in_world(gender, name, skills, expected)
}

/// `get_write_safety_status` —— 每个写入入口的安全等级与理由。
///
/// 界面用它解释「为什么这个操作不能用」，而不是笼统地藏掉按钮。
/// 表来自 Python 的 `_WRITE_SAFETY_POLICY`，由生成器导出，没有手抄。
#[tauri::command(async)]
fn get_write_safety_status() -> serde_json::Value {
    let rows = ctw_game::write_policy::sorted_rows();
    let entries: Vec<serde_json::Value> = rows
        .iter()
        .map(|row| {
            serde_json::json!({
                "endpoint": row.endpoint,
                "feature": row.feature,
                "state": row.level.as_str(),
                "reason": row.reason,
            })
        })
        .collect();
    let count_of = |level| rows.iter().filter(|row| row.level == level).count();
    // The entries remain historical classifications, while the top-level state
    // must describe the process that is actually connected right now.  Keeping
    // this dynamic prevents the diagnostic panel from turning every write
    // control off merely because the historical table was created in a read
    // only session.
    let current = ctw_memory::LiveProcess::attach(GAME_EXE).ok();
    let current_build = current
        .as_ref()
        .and_then(|process| process.read_only_build());
    let current_writable =
        current_build.is_some_and(|build| ctw_memory::supports_steam_write(Some(build)));
    let current_label = current_build.map(|build| {
        if current_writable {
            format!("Steam {build} · 可编辑")
        } else {
            format!("Steam {build} · 只读")
        }
    });
    serde_json::json!({
        "ok": true,
        "read_only": !current_writable,
        "writable": current_writable,
        "current_build": current_build,
        "current_label": current_label,
        "scope": if current_writable {
            "entries 为跨版本历史记录，顶部状态反映当前会话"
        } else {
            "跨版本历史记录，当前会话未开放写入"
        },
        "safe_state": ctw_game::write_policy::SafetyLevel::Verified.as_str(),
        "user_tested_state": ctw_game::write_policy::SafetyLevel::UserTested.as_str(),
        "experimental_state": ctw_game::write_policy::SafetyLevel::Experimental.as_str(),
        "disabled_state": ctw_game::write_policy::SafetyLevel::Disabled.as_str(),
        "safe_count": count_of(ctw_game::write_policy::SafetyLevel::Verified),
        "user_tested_count": count_of(ctw_game::write_policy::SafetyLevel::UserTested),
        "experimental_count": count_of(ctw_game::write_policy::SafetyLevel::Experimental),
        "disabled_count": count_of(ctw_game::write_policy::SafetyLevel::Disabled),
        "entries": entries,
    })
}

/// 把毫秒时间戳格式化成 UTC ISO-8601（`1970-01-01T00:00:00Z` 风格）。
///
/// 不引第三方日期库：civil-from-days 的换算够用，且明确标 `Z` 不假装本地时区。
fn format_utc_iso(ms: u64) -> String {
    let total_seconds = ms / 1000;
    let days = (total_seconds / 86_400) as i64;
    let seconds_of_day = total_seconds % 86_400;
    let (hour, minute, second) = (
        seconds_of_day / 3_600,
        (seconds_of_day % 3_600) / 60,
        seconds_of_day % 60,
    );
    // Howard Hinnant 的 civil_from_days
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// 读取当前安装目录的 Steam 清单，不能从其他游戏库借用构建号。
fn steam_build(executable: &str) -> Option<String> {
    local_data::steam_build(std::path::Path::new(executable))
}

use ctw_memory::matches_steam_read_build;

fn preflight_fingerprint(
    source: Result<&ctw_memory::LiveProcess, &ctw_memory::MemError>,
) -> serde_json::Value {
    let process = match source {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({
                "state": "读取失败", "edition": "未识别", "exe_path": "", "exe_name": "",
                "exe_size": 0, "exe_sha256": "", "pe_timestamp": "", "module_base": "0x0",
                "module_size": 0, "signatures": [],
                "error": format!("未连接游戏进程: {error}")
            });
        }
    };
    let base = process.base;
    let (_, module_size) = ctw_memory::module_extent(process.pid, GAME_EXE).unwrap_or((base, 0));
    let path = process.image_path().unwrap_or_default();
    let (bytes, file_error) = match std::fs::read(&path) {
        Ok(v) => (Some(v), None),
        Err(_) if path.is_empty() => (None, Some("无法取得当前游戏的 EXE 路径".to_owned())),
        Err(e) => (None, Some(format!("无法读取当前游戏的 EXE 文件 · {e}"))),
    };
    let exe_size = bytes.as_ref().map(|value| value.len()).unwrap_or(0);
    let sha = bytes
        .as_ref()
        .map(|value| sha256_hex(value))
        .unwrap_or_default();
    let name = std::path::Path::new(&path)
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_default();
    let profile = NATIVE_LAYOUT_PROFILES
        .iter()
        .find(|(_, hash, _, _)| hash.eq_ignore_ascii_case(&sha));
    let read_only = !ctw_memory::supports_steam_write(process.read_only_build());
    let matched = matches_steam_read_build(process.read_only_build(), &sha);
    let recognized = matched || (!read_only && profile.is_some());
    let writable = ctw_memory::supports_steam_write(process.read_only_build());
    let label = match process.read_only_build() {
        _ if file_error.is_some() => "无法读取版本文件".to_owned(),
        Some(id) if matched && writable => format!("Steam {id} · 可编辑"),
        Some(id) if matched => format!("Steam {id} · 只读"),
        Some(_) => "运行版本与磁盘文件不一致".to_owned(),
        None => profile
            .map(|(key, _, _, _)| *key)
            .unwrap_or("未收录版本")
            .to_owned(),
    };
    let signatures: Vec<serde_json::Value> = vec![serde_json::json!({
        "label": if matched { "游戏数据版本" } else { "原生调用布局" },
        "state": if recognized { "可用" } else { "读取失败" },
        "detail": label,
        "expected": "已收录版本",
        "actual": sha,
    })];
    serde_json::json!({
        "state": if recognized { "可用" } else { "读取失败" },
        "edition": label,
        "native_recognized": !read_only && profile.is_some(),
        "runtime_read_only": read_only,
        "runtime_writable": writable,
        "build_id": steam_build(&path),
        "pid": process.pid,
        "recognized": recognized,
        "exe_path": path,
        "exe_name": name,
        "exe_size": exe_size,
        "exe_sha256": sha,
        // 没解析 PE 头，就不编一个时间戳出来。
        "pe_timestamp": "",
        "module_base": format!("0x{base:X}"),
        "module_size": module_size,
        "signatures": signatures,
        "error": file_error.as_deref().unwrap_or(if recognized { "" }
            else if read_only { "运行版本与磁盘文件不一致" } else { "该文件指纹尚未收录" })
    })
}

fn preflight_sections(
    doctor: &serde_json::Value,
    catalog: &serde_json::Value,
    same_session: bool,
    recognized: bool,
) -> serde_json::Value {
    use serde_json::json;
    let checks = doctor["checks"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let state = |keys: &[&str]| {
        if !same_session {
            return "未确认";
        }
        match checks
            .iter()
            .find(|c| c["key"].as_str().is_some_and(|k| keys.contains(&k)))
        {
            Some(c) if c["state"] == "ok" => "可读",
            Some(_) => "读取失败",
            None => "未检查",
        }
    };
    let resources = state(&["resource_manager", "resource_vector"]);
    let dwarves = state(&["dwarf_vector"]);
    let map = state(&["map"]);
    let basics = state(&["basics"]);
    let verified = [resources, dwarves, map, basics]
        .iter()
        .filter(|s| **s == "可读")
        .count();
    let guidance = match (same_session, recognized, verified) {
        (false, _, _) => "未连接或会话已变化，无法确认实时数据。",
        (true, false, 0..=3) => {
            "当前构建未收录。若已进入存档世界，请按版本兼容问题排查。文件功能可单独使用。"
        }
        (true, false, _) => "本次只读检查通过，当前构建仍待版本验证。",
        (true, true, 4) => "库存、矮人、地图图层和基础数值可读。",
        _ => "部分检查未通过，请在世界加载完成后复核版本和读取结果。",
    };
    let slots = catalog["slots"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let sources = slots
        .iter()
        .filter_map(|s| s["profile"].as_str())
        .collect::<std::collections::HashSet<_>>()
        .len();
    let available = catalog["ok"] == true && catalog["slots"].is_array();
    json!({
        "runtime_capabilities": {"resources": resources, "dwarves": dwarves, "map": map, "basics": basics, "guidance": guidance},
        "runtime_capabilities_state": if same_session { format!("{verified} / 4 项可读") } else { "未确认".to_string() },
        "save": {"catalog_ok": available, "slot_count": slots.len(), "source_count": sources},
        "save_state": if !available { "目录读取失败".to_owned() }
            else if slots.is_empty() { "未找到存档".to_owned() }
            else { format!("{} 个来源 · {} 个槽位", sources, slots.len()) }
    })
}

/// `get_connection_preflight_report` —— 连接前体检报告。
///
/// 分开报告连接、版本和只读检查，不能用进程存在代替兼容性。
#[tauri::command(async)]
fn get_connection_preflight_report() -> serde_json::Value {
    let mut source = ctw_memory::LiveProcess::attach(GAME_EXE);
    let fingerprint = preflight_fingerprint(source.as_ref());
    let pid = fingerprint["pid"].as_u64().unwrap_or(0);
    let connected = pid > 0
        && fingerprint["exe_name"]
            .as_str()
            .is_some_and(|name| name.eq_ignore_ascii_case(GAME_EXE));
    let policy = get_write_safety_status();
    let doctor = runtime_checks::inspect(source.as_mut());
    let doctor_ok = doctor.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
    let process_ok = connected && doctor["checked_pid"].as_u64() == Some(pid);
    let recognized = fingerprint["recognized"] == true;
    let mut sections =
        preflight_sections(&doctor, &get_save_manager_catalog(), process_ok, recognized);
    if pid > 0 && fingerprint["exe_sha256"] == "" {
        sections["runtime_capabilities"]["guidance"] = fingerprint["error"].clone();
    } else if process_ok && recognized && doctor_ok && fingerprint["runtime_read_only"] == true {
        sections["runtime_capabilities"]["guidance"] =
            serde_json::json!("库存、矮人、地图图层和基础数值可读。此版本仅支持读取，未验证写入。");
    } else if process_ok && recognized && doctor_ok && fingerprint["runtime_writable"] == true {
        sections["runtime_capabilities"]["guidance"] =
            serde_json::json!("库存、矮人、地图图层和基础数值可读，当前版本已开放可编辑写入。");
    }
    let summary = format!(
        "{}，{}，{}",
        if process_ok {
            "已连接游戏"
        } else {
            "未连接或游戏会话已变化"
        },
        if recognized && fingerprint["runtime_read_only"] == true {
            "已匹配只读版本"
        } else if recognized {
            if fingerprint["runtime_writable"] == true {
                "已匹配可编辑版本"
            } else {
                "版本已收录"
            }
        } else {
            "版本未确认"
        },
        doctor["summary"].as_str().unwrap_or("检查未完成")
    );
    serde_json::json!({
        "ok": process_ok && recognized && doctor_ok,
        "read_only": fingerprint["runtime_read_only"].clone(),
        "report_version": 2,
        "created_at": format_utc_iso(now_ms()),
        "summary": summary,
        "connection": {
            "connected": connected,
            "pid": pid,
            "target_process": fingerprint.get("exe_name").cloned().unwrap_or(serde_json::json!("未连接")),
            "target_path": fingerprint.get("exe_path").cloned().unwrap_or(serde_json::json!("")),
            "state": if process_ok { "可用" } else { "读取失败" },
            "detail": if process_ok {
                format!("工具已连接到 {GAME_EXE}（PID {pid}）")
            } else {
                format!("工具尚未连接到正确的 {GAME_EXE}")
            },
        },
        "fingerprint": fingerprint,
        "doctor": doctor,
        "doctor_state": if doctor_ok { "可用" } else { "读取失败" },
        "runtime_capabilities": sections["runtime_capabilities"],
        "runtime_capabilities_state": sections["runtime_capabilities_state"],
        "write_policy": policy,
        "save": sections["save"],
        "save_state": sections["save_state"],
    })
}

/// 把报告渲染成可附带的纯文本。
fn preflight_report_text(report: &serde_json::Value) -> String {
    let get = |path: &[&str]| -> String {
        let mut node = report;
        for key in path {
            node = match node.get(*key) {
                Some(value) => value,
                None => return String::new(),
            };
        }
        match node {
            serde_json::Value::String(text) => text.clone(),
            serde_json::Value::Null => String::new(),
            other => other.to_string(),
        }
    };
    let mut lines: Vec<String> = Vec::new();
    lines.push("Craft The World Mod — 连接前体检报告".to_string());
    lines.push(format!("生成时间：{}", get(&["created_at"])));
    lines.push(format!("摘要：{}", get(&["summary"])));
    lines.push(String::new());
    lines.push("[连接]".to_string());
    lines.push(format!("状态：{}", get(&["connection", "state"])));
    lines.push(format!("PID：{}", get(&["connection", "pid"])));
    lines.push(format!("目标：{}", get(&["connection", "target_path"])));
    lines.push(String::new());
    lines.push("[主程序指纹]".to_string());
    lines.push(format!("版本：{}", get(&["fingerprint", "edition"])));
    lines.push(format!("Steam 构建：{}", get(&["fingerprint", "build_id"])));
    lines.push(format!("大小：{}", get(&["fingerprint", "exe_size"])));
    lines.push(format!("SHA-256：{}", get(&["fingerprint", "exe_sha256"])));
    lines.push(format!(
        "模块基址：{}",
        get(&["fingerprint", "module_base"])
    ));
    if let Some(rows) = report
        .get("fingerprint")
        .and_then(|v| v.get("signatures"))
        .and_then(|v| v.as_array())
    {
        for row in rows {
            lines.push(format!(
                "- [{}] {}：{}（期望 {}，实际 {}）",
                row.get("state").and_then(|v| v.as_str()).unwrap_or("?"),
                row.get("label").and_then(|v| v.as_str()).unwrap_or("?"),
                row.get("detail").and_then(|v| v.as_str()).unwrap_or(""),
                row.get("expected").and_then(|v| v.as_str()).unwrap_or(""),
                row.get("actual").and_then(|v| v.as_str()).unwrap_or(""),
            ));
        }
    }
    lines.push(String::new());
    lines.push("[兼容性体检]".to_string());
    if let Some(rows) = report
        .get("doctor")
        .and_then(|v| v.get("checks"))
        .and_then(|v| v.as_array())
    {
        for row in rows {
            lines.push(format!(
                "- [{}] {}：{}",
                row.get("state").and_then(|v| v.as_str()).unwrap_or("?"),
                row.get("label").and_then(|v| v.as_str()).unwrap_or("?"),
                row.get("detail").and_then(|v| v.as_str()).unwrap_or(""),
            ));
        }
    } else {
        lines.push("未接入".to_string());
    }
    lines.push(String::new());
    lines.push(format!(
        "实时数据：{}",
        get(&["runtime_capabilities_state"])
    ));
    lines.push(get(&["runtime_capabilities", "guidance"]));
    lines.push(format!(
        "本地存档目录：{}（未判断当前世界）",
        get(&["save_state"])
    ));
    lines.push(String::new());
    if let Some(basics) = report["doctor"]["basics"].as_object() {
        let field = |name: &str| {
            basics
                .get(name)
                .filter(|value| value.is_number())
                .map(ToString::to_string)
                .unwrap_or_else(|| "未读取".to_string())
        };
        let timer = if basics.get("timer_seconds").is_some_and(|v| v.is_number()) {
            format!("{} 秒", field("timer_seconds"))
        } else {
            "未读取".to_string()
        };
        lines.push("[基础数值]".into());
        lines.push(format!(
            "金币 {} · 法力 {} / {} · 等级 {} · 经验 {} · 波次倒计时 {}",
            field("gold"),
            field("mana_current"),
            field("mana_max"),
            field("level"),
            field("xp"),
            timer
        ));
        lines.push(String::new());
    }
    lines.push("[跨版本历史验证记录]".to_string());
    if report["fingerprint"]["runtime_read_only"] == true {
        lines.push("本局只读，以下历史记录不代表当前版本支持写入。".into());
    } else {
        lines.push("本次只检查读取结果，未验证写入。".into());
    }
    let entry_count = report
        .get("write_policy")
        .and_then(|v| v.get("entries"))
        .and_then(|v| v.as_array())
        .map(|rows| rows.len())
        .unwrap_or(0);
    lines.push(format!(
        "共 {entry_count} 个入口 · 已验证 {} · 用户已测 {} · 实验性 {} · 明确禁用 {}",
        get(&["write_policy", "safe_count"]),
        get(&["write_policy", "user_tested_count"]),
        get(&["write_policy", "experimental_count"]),
        get(&["write_policy", "disabled_count"]),
    ));
    lines.join("\n")
}

/// `export_connection_preflight_report` —— 把报告写成 JSON + TXT 两个文件。
///
/// 同一次采样生成两个同名文件。已有报告不会被替换。
#[tauri::command]
fn export_connection_preflight_report() -> serde_json::Value {
    let report = get_connection_preflight_report();
    reports::export_preflight(&report)
        .unwrap_or_else(|error| serde_json::json!({"ok":false,"error":error,"report":report}))
}

/// 用同一连接核对库存、名单、地图图层及基础数值。
#[tauri::command]
fn get_compatibility_doctor() -> serde_json::Value {
    runtime_checks::inspect(ctw_memory::LiveProcess::attach(GAME_EXE).as_mut())
}

// ── F069 本地数据目录与内嵌数据 ──────────────────────────────────────
//
#[tauri::command]
fn sync_local_data() -> serde_json::Value {
    local_data::sync()
}

#[tauri::command]
async fn choose_local_game_dir(
    window: tauri::Window,
    automatic: Option<bool>,
) -> serde_json::Value {
    if automatic == Some(true) {
        return tauri::async_runtime::spawn_blocking(local_data::use_automatic)
            .await
            .unwrap_or_else(|e| serde_json::json!({"ok":false,"error":e.to_string()}));
    }
    #[cfg(windows)]
    {
        let owner = match window.hwnd() {
            Ok(handle) => handle.0 as usize,
            Err(error) => return serde_json::json!({"ok":false,"error":error.to_string()}),
        };
        // Keep the UI responsive while the modal dialog runs on its own STA.
        return tauri::async_runtime::spawn_blocking(move || {
            local_data::pick(owner, local_data::file_root())
        })
        .await
        .unwrap_or_else(|e| serde_json::json!({"ok":false,"error":e.to_string()}));
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        serde_json::json!({"ok":false,"error":"当前平台不支持 Windows 目录选择"})
    }
}

/// `read_embedded_data` —— 汇报编译期内嵌的数据快照。
///
#[tauri::command(async)]
fn read_embedded_data() -> serde_json::Value {
    let feature_count = serde_json::from_str::<serde_json::Value>(PLAYER_FEATURES)
        .ok()
        .and_then(|value| {
            value
                .get("features")
                .and_then(|rows| rows.as_array())
                .map(|rows| rows.len())
        })
        .unwrap_or(0);
    let translation_count = ITEM_TRANSLATIONS
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count();
    let structures = get_structure_catalog();
    let structure_rows = structures.get("rows").and_then(serde_json::Value::as_array);
    let structure_count = structure_rows.map(|rows| rows.len());
    let valid_structures = structure_rows.map(|rows| {
        rows.iter()
            .filter(|row| row.get("header_ok").and_then(serde_json::Value::as_bool) == Some(true))
            .count()
    });
    let catalogs = embedded_catalogs();
    let pandora = catalogs
        .get("pandora_events")
        .and_then(serde_json::Value::as_str)
        .map(|text| !text.is_empty());
    let trees = catalogs
        .get("tech_trees")
        .and_then(serde_json::Value::as_object)
        .map(|items| items.len());
    serde_json::json!({
        "ok": feature_count > 0 && translation_count > 0 && structure_count.is_some()
            && pandora == Some(true) && trees.is_some_and(|count| count > 0),
        "features": feature_count,
        "translations": translation_count,
        "structures": structure_count,
        "valid_structures": valid_structures,
        "pandora_events": pandora,
        "tech_trees": trees,
        "message": format!(
            "工具内嵌数据已读取：功能清单 {feature_count} 条、物品翻译 {translation_count} 条"
        ),
    })
}

// ── F007 经验进度 ────────────────────────────────────────────────────
//
// 原实现：`next` / `level` / `add_levels` / `max_level` 这几个**向上**的动作
// 必须走游戏自己的 CharLevels::AddExp（要 code cave 队列），
// 只有「本级进度 / 差 1 点 / 归零」这类才直接写经验存储值。
const XP_NATIVE_REQUEST: u32 = 0x1D0;
const XP_NATIVE_THIS: u32 = 0x1D4;
const XP_NATIVE_AMOUNT: u32 = 0x1D8;
const XP_NATIVE_RESULT: u32 = 0x1DC;
const XP_NATIVE_BEFORE: u32 = 0x1E0;
const XP_NATIVE_AFTER: u32 = 0x1E4;
const XP_LEVELS_PTR_RVA: u32 = 0xDC3618;
const XP_LEVELS_VTABLE_RVA: u32 = 0xBA2DA0;
const XP_ADD_EXP_RVA: u32 = 0x31CEE0;
const XP_ADD_EXP_PREFIX: &[u8] = &[0x55, 0x8B, 0xEC, 0x6A, 0xFF, 0x68];

fn xp_native_to_target(
    mut process: ctw_memory::LiveProcess,
    owner: &world_session::World,
    target_xp: i32,
    state: &xp_control::XpState,
) -> serde_json::Value {
    let old_xp = state.xp;
    let before = xp_session::Expected::from(state);
    if target_xp <= old_xp || owner.check(&mut process).is_err() {
        return serde_json::json!({"ok":false,"error":"世界已变化或升级目标无效"});
    }
    let base = process.base;
    let levels = read_u32_at_process(&mut process, base + XP_LEVELS_PTR_RVA).unwrap_or(0);
    let expected_vtable = base + XP_LEVELS_VTABLE_RVA;
    if !ctw_game::valid_runtime_pointer(levels as i32)
        || read_u32_at_process(&mut process, levels).unwrap_or(0) != expected_vtable
    {
        return serde_json::json!({"ok": false, "error": "等级对象校验失败，请重新连接游戏"});
    }
    if process
        .read_bytes(base + XP_ADD_EXP_RVA, XP_ADD_EXP_PREFIX.len())
        .ok()
        != Some(XP_ADD_EXP_PREFIX.to_vec())
    {
        return serde_json::json!({"ok": false, "error": "原生经验结算函数签名不匹配，当前版本不会执行"});
    }
    // xp_session::execute holds the queue guard for this request.
    let data = match portal_director::ensure_update_queue_data(&mut process) {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    for (offset, label) in [
        (0x00, "红门请求"),
        (0x04, "原生操作"),
        (0xD0, "红门结束请求"),
        (0xE0, "技能升级请求"),
        (0xF0, "收集魔法请求"),
        (PSK_REQ_OFF, "个人技能请求"),
        (RECIPE_UNLOCK_REQ_OFF, "配方解锁请求"),
        (XP_NATIVE_REQUEST, "经验结算请求"),
    ] {
        if read_u32_at_process(&mut process, data + offset) != Some(0) {
            return serde_json::json!({
                "ok": false,
                "error": format!("{label}正在等待或执行，请完成后重试")
            });
        }
    }
    let image = process.image_path();
    let mut game = ctw_game::Game::new(&mut process, base);
    if game.detect_v2(image.as_deref())
        || game.read_xp(image.as_deref()) != Some((old_xp, state.level, state.next))
    {
        return serde_json::json!({"ok": false, "state": "stale",
            "error": "经验或游戏版本已变化，请重新读取后再试"});
    }
    if owner.check(&mut process).is_err()
        || xp_state_from(&mut process).as_ref().ok() != Some(state)
    {
        return serde_json::json!({"ok":false,"state":"stale","error":"世界或等级表已变化，请重新读取"});
    }
    let amount = target_xp - old_xp;
    let writes = [
        (data + XP_NATIVE_THIS, levels),
        (data + XP_NATIVE_AMOUNT, amount as u32),
        (data + XP_NATIVE_BEFORE, old_xp as u32),
        (data + XP_NATIVE_AFTER, 0),
        (data + XP_NATIVE_RESULT, 0),
    ];
    for (address, value) in writes {
        if process.write_bytes(address, &value.to_le_bytes()).is_err() {
            return serde_json::json!({"ok": false, "error": "提交原生经验结算请求失败"});
        }
    }
    if let Err(error) = portal_director::mark_xp_in_flight(&process, data) {
        return serde_json::json!({"ok": false, "error": error});
    }
    if process
        .write_bytes(data + XP_NATIVE_REQUEST, &1u32.to_le_bytes())
        .is_err()
    {
        return serde_json::json!({"ok": false, "submitted": true, "confirmed": false,
            "retry_safe": false, "error": "经验请求发布结果不确定；请核对游戏，勿重复提交"});
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(1200);
    while std::time::Instant::now() < deadline {
        if read_u32_at_process(&mut process, data + XP_NATIVE_RESULT) == Some(1) {
            let mut game = ctw_game::Game::new(&mut process, base);
            match xp_control::read(&mut game, image.as_deref()) {
                Ok(after)
                    if xp_session::confirmed_level(state, &after, target_xp)
                        && owner.check(&mut process).is_ok() =>
                {
                    let mut receipt = xp_session::promotion_receipt(
                        before, xp_session::Expected::from(&after), target_xp, true,
                    );
                    receipt["raw_amount"] = amount.into();
                    return receipt;
                }
                Ok(_) => {
                    return serde_json::json!({"ok": false, "submitted": true, "retry_safe": false,
                        "error": "升级结果与目标等级或经验不符，请先核对游戏"})
                }
                Err(error) => {
                    return serde_json::json!({"ok": false, "submitted": true, "retry_safe": false,
                        "error": format!("原生经验处理已返回，但读回失败：{error}")})
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    let _ = write_process_u32(
        &mut process,
        data + NATIVE_QUEUE_UNCERTAIN_OFF,
        NATIVE_QUEUE_UNCERTAIN_TAG as u32,
    );
    serde_json::json!({
        "ok": false,
        "changed": false,
        "queued": true,
        "submitted": true,
        "confirmed": false,
        "retry_safe": false,
        "native": true,
        "before": before,
        "requested_xp": target_xp,
        "raw_amount": amount,
        "error": "原生经验结算已提交，但尚未确认；请先核对游戏，若持续无法确认请重启游戏"
    })
}

fn read_u32_at_process(process: &mut ctw_memory::LiveProcess, address: u32) -> Option<u32> {
    let bytes = process.read_bytes(address, 4).ok()?;
    (bytes.len() == 4).then(|| u32::from_le_bytes(bytes.try_into().unwrap()))
}

fn xp_state_from(process: &mut ctw_memory::LiveProcess) -> Result<xp_control::XpState, String> {
    let base = process.base;
    let image = process.image_path();
    let mut game = ctw_game::Game::new(process, base);
    xp_control::read(&mut game, image.as_deref())
}

fn xp_control_state() -> Result<xp_control::XpState, String> {
    let mut process =
        ctw_memory::LiveProcess::attach(GAME_EXE).map_err(|error| format!("附加失败: {error}"))?;
    xp_state_from(&mut process)
}

fn xp_state_report(
    state: &xp_control::XpState,
    pid: u32,
    pending: Option<bool>,
) -> serde_json::Value {
    serde_json::json!({
        "ok": true, "pid": pid, "state": "已验证",
        "xp": state.xp, "level": state.level, "next_xp": state.next,
        "level_start_xp": state.start,
        "progress_percent": ((state.xp - state.start) as f64 * 100.0 /
            (state.next - state.start) as f64).clamp(0.0, 100.0),
        "remaining": (state.next - state.xp).max(0),
        "target_supported": state.target_supported,
        "max_level": if state.target_supported { Some(state.thresholds.len() - 1) } else { None },
        "thresholds": state.thresholds,
        "native_pending": pending,
    })
}

/// `get_xp_control_state` —— 等级目标与本级经验进度。
#[tauri::command(async)]
fn get_xp_control_state() -> serde_json::Value {
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(process) => process,
        Err(error) => return serde_json::json!({"ok":false, "error":format!("附加失败: {error}")}),
    };
    let world = world_session::source(&mut process);
    match xp_state_from(&mut process) {
        Ok(state) => {
            let pending = if !ctw_memory::supports_steam_write(process.read_only_build()) {
                None
            } else {
                portal_director::xp_request_pending(&mut process).ok()
            };
            let mut result = xp_state_report(&state, process.pid, pending);
            result["world_session"] =
                serde_json::json!(
                    world.filter(|id| world_session::source(&mut process).as_ref() == Some(id))
                );
            result
        }
        Err(error) => serde_json::json!({"ok": false, "state": "定位失效", "error": error}),
    }
}

/// F007 checks the level window captured by the page before dispatch.
#[tauri::command(async, rename_all = "snake_case")]
fn xp_apply_progress(
    pid: u32,
    world_session: String,
    expected: xp_session::Expected,
    action: String,
    value: Option<f64>,
) -> serde_json::Value {
    world_session::World::new(pid, world_session)
        .and_then(|owner| xp_session::execute(owner, expected, &action.to_ascii_lowercase(), value))
        .unwrap_or_else(|error| serde_json::json!({"ok":false,"error":error}))
}

/// `toggle_gold_lock` —— 切换金币锁定。
#[tauri::command(rename_all = "snake_case")]
fn toggle_gold_lock(pid: u32, world_session: String, enabled: bool) -> serde_json::Value {
    gold_session::set_rule(pid, world_session, None, true, enabled)
        .unwrap_or_else(|error| serde_json::json!({"ok": false, "error": error}))
}

#[tauri::command(rename_all = "snake_case")]
fn toggle_mana_lock(pid: u32, world_session: String, enabled: bool) -> serde_json::Value {
    set_mana_rule(pid, world_session, mana_session::Switch::Current, enabled)
}

/// F008 only holds progress within the current level.
#[tauri::command(rename_all = "snake_case")]
fn toggle_xp_lock(
    pid: u32,
    world_session: String,
    enabled: bool,
    expected: Option<xp_session::Expected>,
) -> serde_json::Value {
    world_session::World::new(pid, world_session)
        .and_then(|owner| xp_session::configure(owner, enabled, expected))
        .unwrap_or_else(|error| serde_json::json!({"ok":false,"error":error}))
}

// F006
#[tauri::command(rename_all = "snake_case")]
fn set_mana_reserve_rule(
    pid: u32,
    world_session: String,
    enabled: bool,
    low_percent: Option<f64>,
    restore_percent: Option<f64>,
) -> serde_json::Value {
    set_mana_rule(
        pid,
        world_session,
        mana_session::Switch::Reserve(low_percent, restore_percent),
        enabled,
    )
}

// F031. Each action must name the catalog and the exact indices reviewed.
#[tauri::command(rename_all = "snake_case")]
fn unlock_selected_resources(
    source: stock_session::Source,
    resource_ids: Vec<u32>,
) -> serde_json::Value {
    visibility_session::run(source, resource_ids, visibility_session::Mode::Show)
}

#[tauri::command(rename_all = "snake_case")]
fn unlock_map_resources(
    source: stock_session::Source,
    resource_ids: Vec<u32>,
    include_special: Option<bool>,
) -> serde_json::Value {
    if include_special == Some(true) {
        return serde_json::json!({"ok":false,"error":"当前范围仅包含有整包数量的隐藏资源"});
    }
    visibility_session::run(source, resource_ids, visibility_session::Mode::ShowAll)
}

#[tauri::command(rename_all = "snake_case")]
fn restore_map_resource_visibility(
    source: stock_session::Source,
    indices: Vec<u32>,
) -> serde_json::Value {
    visibility_session::run(source, indices, visibility_session::Mode::Restore)
}

/// `get_resource_tech_control_state` —— 隐藏资源列表 + 科技完成数。
///
/// 原实现就是 `_resource_visibility_state()` 再补 `tech_count` / `tech_done`，
/// 这里照做：隐藏列表复用 `get_hidden_resources`，科技数复用 `get_tech_tree`。
#[tauri::command(async)]
fn get_resource_tech_control_state() -> serde_json::Value {
    let state = hidden_resource_view(true);
    if state["ok"] != true {
        return state;
    }
    resource_tech_summary(state, &get_tech_tree())
}

fn resource_tech_summary(
    mut state: serde_json::Value,
    tech: &serde_json::Value,
) -> serde_json::Value {
    use serde_json::{json, Value};
    let Some(pid) = state["pid"].as_u64() else {
        return state;
    };
    let invalid = |mut data: Value, message: &str| {
        data["tech_count"] = Value::Null;
        data["tech_done"] = Value::Null;
        data["tech_state_histogram"] = Value::Null;
        data["tech_error"] = json!(message);
        data
    };
    if tech["ok"] != true {
        return invalid(state, tech["error"].as_str().unwrap_or("科技树未读取"));
    }
    if tech["pid"].as_u64() != Some(pid) {
        return invalid(state, "科技和资源来自不同游戏进程，请刷新");
    }
    let Some(rows) = tech["nodes"]
        .as_array()
        .filter(|v| !v.is_empty() && tech["count"] == v.len())
    else {
        return invalid(state, "科技节点未读取完整");
    };
    let mut histogram = [0usize; 3];
    for node in rows {
        let Some(n) = node["state"].as_u64().filter(|v| *v <= 2) else {
            return invalid(state, "科技状态未能核实");
        };
        histogram[n as usize] += 1;
    }
    if tech["completed"] != histogram[2] {
        return invalid(state, "科技节点与完成数不一致");
    }
    state["tech_count"] = json!(rows.len());
    state["tech_done"] = json!(histogram[2]);
    state["tech_state_histogram"] = json!({"0":histogram[0],"1":histogram[1],"2":histogram[2]});
    state
}

#[test]
fn hidden_resources_keep_valid_rows_when_a_technology_summary_is_unavailable() {
    use serde_json::json;
    let data = json!({"pid":14,"ok":true,"rows":[{"id":"wood"}]});
    let tech =
        json!({"ok":true,"pid":14,"completed":1,"count":2,"nodes":[{"state":1},{"state":2}]});
    let result = resource_tech_summary(data.clone(), &tech);
    assert_eq!(result["tech_state_histogram"], json!({"0":0,"1":1,"2":1}));
    for (key, value) in [
        ("pid", json!(13)),
        ("ok", json!(false)),
        ("count", json!(3)),
        ("completed", json!(0)),
        ("nodes", json!([{"state":3},{"state":2}])),
    ] {
        let mut altered = tech.clone();
        altered[key] = value;
        let result = resource_tech_summary(data.clone(), &altered);
        assert_eq!(result["rows"], data["rows"]);
        assert_eq!(result["ok"], true);
        assert!(result["tech_done"].is_null() && result["tech_error"].is_string());
    }
}

// ── F071 稳定基线状态与回归入口 ──────────────────────────────────────
//
// 原实现检查「当前跑的 .py 和 ui html 是不是稳定版那一对」。
// Rust 版没有这两个文件，等价的检查对象是：工具 exe 自身、原生布局是否已收录、
// 写入策略状态、以及连接的游戏进程。
// 回归入口只做**只读**检查，不写游戏任何数值。

fn baseline_row(key: &str, label: &str, status: &str, detail: &str) -> serde_json::Value {
    serde_json::json!({"key": key, "label": label, "status": status, "detail": detail})
}

/// `get_stable_baseline_status` —— 当前运行来源与写入策略。
#[tauri::command(async)]
fn get_stable_baseline_status() -> serde_json::Value {
    baseline_source(ctw_memory::LiveProcess::attach(GAME_EXE).as_mut())
}

fn baseline_source(
    source: Result<&mut ctw_memory::LiveProcess, &mut ctw_memory::MemError>,
) -> serde_json::Value {
    let exe = std::env::current_exe()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "未知".to_string());
    // Baseline readiness and the header use the same loaded/disk identity.
    // The older native dispatcher has a separate allow-list and is not a
    // prerequisite for the game's current typed data commands.
    let layout = match source {
        Ok(process) => preflight_fingerprint(Ok(process)),
        Err(error) => preflight_fingerprint(Err(error)),
    };
    let pid = layout["pid"].as_u64().unwrap_or_default();
    let recognized = layout["recognized"] == true && pid > 0;
    let layout_key = layout["edition"].as_str().unwrap_or("未收录");
    let source_status = if recognized { "可用" } else { "读取失败" };
    let source_detail = if recognized {
        format!("实际运行：{exe} | 布局 {layout_key}")
    } else {
        format!(
            "无法确认当前游戏版本 · {}",
            layout
                .get("error")
                .and_then(|value| value.as_str())
                .unwrap_or("未识别")
        )
    };

    let policy = get_write_safety_status();
    let verified = policy["safe_count"].as_u64().unwrap_or(0);
    let total = policy["entries"].as_array().map_or(0, Vec::len);

    let checks = vec![
        baseline_row("runtime_source", "运行来源", source_status, &source_detail),
        baseline_row(
            "write_policy",
            "写入策略",
            "可用",
            &format!("已登记 {total} 项，历史验证 {verified} 项。本次只读检查不验证写入"),
        ),
        baseline_row(
            "save_readback",
            "保存与读回",
            "语义未验证",
            "只读检查未执行保存或写后读回。",
        ),
    ];
    serde_json::json!({
        "ok": recognized,
        "checked_at": format_utc_iso(now_ms()),
        "exe": exe,
        "layout": layout_key,
        "connected_pid": pid,
        "checks": checks,
    })
}

/// `run_stable_baseline_regression` —— 只读真机回归。
#[tauri::command(async)]
fn run_stable_baseline_regression() -> serde_json::Value {
    let mut source = ctw_memory::LiveProcess::attach(GAME_EXE);
    let report = baseline_source(source.as_mut());
    let doctor = runtime_checks::inspect(source.as_mut());
    let current = ctw_memory::find_pid(GAME_EXE);
    baseline_from_checks(report, &doctor, current)
}

fn baseline_from_checks(
    report: serde_json::Value,
    doctor: &serde_json::Value,
    current: Option<u32>,
) -> serde_json::Value {
    let mut checks = report["checks"].as_array().cloned().unwrap_or_default();
    let pid = report["connected_pid"].as_u64().unwrap_or(0) as u32;
    let same = pid != 0 && current == Some(pid) && doctor["checked_pid"] == pid;
    let rows = doctor["checks"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    for (key, label, source) in [
        ("compatibility", "游戏模块", "module"),
        ("dwarf_refresh", "矮人名单", "dwarf_vector"),
        ("map_local_refresh", "地图图层", "map"),
        ("item_filter", "库存读取", "resource_vector"),
        ("basics", "基础数值", "basics"),
    ] {
        let row = rows.iter().find(|row| row["key"] == source);
        let (status, detail) = if !same {
            ("未执行", "未连接游戏或会话已变化")
        } else if let Some(row) = row {
            (
                if row["state"] == "ok" {
                    "可用"
                } else {
                    "读取失败"
                },
                row["detail"].as_str().unwrap_or("缺少检查明细"),
            )
        } else {
            ("未执行", "缺少检查结果")
        };
        checks.push(baseline_row(key, label, status, detail));
    }
    checks.push(baseline_row(
        "session",
        "同一进程",
        if same { "可用" } else { "读取失败" },
        &if pid == 0 {
            "未连接游戏".into()
        } else {
            format!("检查开始时 PID {pid}")
        },
    ));
    let mut result = finish_baseline(report, checks);
    if same && doctor["sample"].is_object() {
        result["sample"] = doctor["sample"].clone();
    }
    result
}

fn finish_baseline(
    mut report: serde_json::Value,
    checks: Vec<serde_json::Value>,
) -> serde_json::Value {
    use serde_json::json;
    let verified = checks.iter().filter(|row| row["status"] == "可用").count();
    let pending = checks
        .iter()
        .filter(|row| row["status"] == "语义未验证")
        .count();
    let failed = checks.len() - verified - pending;
    report["checks"] = json!(checks);
    report["ok"] = json!(failed == 0 && verified > 0);
    report["read_only"] = json!(true);
    report["summary"] = json!(format!(
        "只读检查通过 {verified} 项，失败或未执行 {failed} 项，未验证 {pending} 项。未执行写入。"
    ));
    report
}

#[cfg(test)]
mod baseline_checks {
    use super::*;
    #[test]
    fn baseline_reuses_checked_values_and_discards_other_sessions() {
        use serde_json::json;
        let source = json!({"connected_pid":7,"checks":[
            baseline_row("save_readback", "保存", "语义未验证", "仅核对读取")]});
        let mut doctor = json!({"checked_pid":7, "sample":{"roster":{"confirmed":5}}, "checks":[
            {"key":"module","state":"ok"},{"key":"map","state":"ok"},
            {"key":"dwarf_vector","state":"ok"},{"key":"basics","state":"ok"},
            {"key":"resource_vector","state":"ok","detail":"3 个资源槽，0 项有库存"}]});
        let report = baseline_from_checks(source.clone(), &doctor, Some(7));
        assert_eq!(report["ok"], true);
        assert!(report["summary"].as_str().unwrap().contains("未验证 1 项"));
        assert!(report.to_string().contains("0 项有库存"));
        assert_eq!(report["sample"], doctor["sample"]);
        let stale = baseline_from_checks(source.clone(), &doctor, Some(8));
        assert!(stale.get("sample").is_none());
        assert_eq!(stale["ok"], false);
        assert!(!stale.to_string().contains("0 项有库存"));
        doctor["checks"][4] =
            json!({"key":"resource_vector","state":"error","detail":"资源目录尚未加载"});
        let failed = baseline_from_checks(source.clone(), &doctor, Some(7));
        assert_eq!(failed["ok"], false);
        assert!(failed.to_string().contains("资源目录尚未加载"));
        doctor["checks"].as_array_mut().unwrap().pop();
        assert_eq!(baseline_from_checks(source, &doctor, Some(7))["ok"], false);
    }
}

/// `get_structure_resource_status` —— 核对单个结构文件在本机是否存在。
///
/// 原实现先查「在不在内嵌结构目录中」，再查 `GAME_ROOT/Levels/<name>` 是否真的存在。
/// 目录来源是内嵌索引，资源可用性单独检查游戏目录。
#[tauri::command(rename_all = "snake_case")]
fn get_structure_resource_status(filename: String) -> serde_json::Value {
    read_structure_template(&filename, false)
}

#[tauri::command]
fn get_structure_preview(filename: String) -> serde_json::Value {
    read_structure_template(&filename, true)
}

fn read_structure_template(filename: &str, preview: bool) -> serde_json::Value {
    let raw = filename.trim();
    // 只接受文件名本身，防止传进来一个带路径的字符串去探测别处。
    let name = std::path::Path::new(raw)
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_string();
    if name.is_empty() || name != raw {
        return serde_json::json!({
            "ok": false, "state": "不支持", "error": "结构文件名为空"
        });
    }
    let catalog = get_structure_catalog();
    let listed = catalog["rows"].as_array().and_then(|rows| {
        rows.iter().find(|row| {
            row["file"]
                .as_str()
                .is_some_and(|file| file.eq_ignore_ascii_case(&name))
        })
    });
    let Some(listed) = listed else {
        return serde_json::json!({
            "ok": false, "state": "不支持",
            "error": "该结构不在内嵌目录中",
            "file": name
        });
    };
    let Some(root) = local_data::file_root() else {
        return serde_json::json!({
            "ok": false, "state": "失败",
            "error": "找不到游戏目录：请确认游戏已安装，或在设置里指定目录"
        });
    };
    let file = root.join("Levels").join(&name);
    let bytes = match std::fs::read(&file) {
        Ok(bytes) => bytes,
        Err(error) => {
            return serde_json::json!({
                "ok": false, "state": "读取失败", "file": name, "game_file_available": false,
                "error": format!("本机结构文件读取失败：{error}")
            })
        }
    };
    let template = match ctw_structure::template::decode(&bytes) {
        Ok(template) => template,
        Err(error) => {
            return serde_json::json!({
                "ok": false, "state": "无效", "file": name, "game_file_available": true,
                "error": error
            })
        }
    };
    let grid = &template.grid;
    let matches = room_templates::catalog_matches(&template, bytes.len(), listed);
    let mut result = serde_json::json!({
        "ok": true, "state": if matches { "网格与目录一致" } else { "本机模板与目录不同" },
        "file": name, "game_file_available": true, "matches_catalog": matches,
        "game_root": root, "different_installation": local_data::different_installation(&root),
        "width": grid.width, "height": grid.height, "bounds": grid.bounds,
        "template_version": grid.version, "size": bytes.len()
    });
    if preview {
        // Local file IDs are scoped to this dictionary. Never compare their numeric
        // values with runtime IDs, or infer live ownership from a template.
        let display_names = item_display_names_in(Some(&root), &read_config());
        let labels: std::collections::BTreeMap<_, _> = template
            .names
            .iter()
            .map(|(id, name)| {
                let title = display_names.get(&name.to_ascii_lowercase()).unwrap_or(name);
                (*id, serde_json::json!({"id": name, "title": title}))
            })
            .collect();
        result["resources"] = serde_json::json!(labels);
        result["cells"] = serde_json::json!(template.cells);
        room_templates::add_markers(&mut result, &template, &bytes);
        if name.eq_ignore_ascii_case("portal.map") || name.eq_ignore_ascii_case("primal_portal.map")
        {
            if let Some(room) =
                ctw_structure::portal_room::PortalRoom::from_template(&template, &bytes)
            {
                result["segment_previews"] = serde_json::json!(room.previews());
            }
        }
    }
    result
}

// ── F035 本地科技树定义（techtree.csv）──────────────────────────────
//
// 原实现解析 `*techtree.csv`：每行是按 `;` 分列的视觉树，
// 单元格形如 `level:2|basic_timber_works,ladder,timbered_bridge`，
// 第一个 token 是节点 id，其余是它解锁的配方。
// 行对应视觉横坐标，分号分隔各条路线。保留跨路线与停止向前的标记。

struct TechNodeDef {
    id: String,
    directions: tech_catalog::graph::Directions,
    recipes: Vec<String>,
    column: usize,
    row: usize,
    level: Option<i64>,
}

#[tauri::command(async)]
fn get_tech_definitions() -> serde_json::Value {
    let root = local_data::file_root();
    tech_catalog::read(
        root.as_deref(),
        &locale_titles_in(root.as_deref(), "tech_locale.csv"),
    )
}

fn tech_tree_files_in(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let mut push_from = |dir: std::path::PathBuf| {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let name = path
                    .file_name()
                    .and_then(|value| value.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if name.ends_with("techtree.csv") {
                    out.push(path);
                }
            }
        }
    };
    push_from(root.join("data"));
    if let Ok(mods) = std::fs::read_dir(root.join("mods")) {
        for entry in mods.flatten() {
            if entry.path().is_dir() {
                push_from(entry.path().join("data"));
            }
        }
    }
    out.sort();
    out
}

fn parse_tech_file(path: &std::path::Path) -> Vec<TechNodeDef> {
    let Ok(raw) = std::fs::read(path) else {
        return Vec::new();
    };
    parse_tech_text(&String::from_utf8_lossy(&raw))
}

fn parse_tech_text(text: &str) -> Vec<TechNodeDef> {
    static TOKEN: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let token = TOKEN.get_or_init(|| regex::Regex::new(r"[A-Za-z][A-Za-z0-9_]*").unwrap());
    let mut nodes = Vec::new();
    for (row, line) in text
        .trim_start_matches('\u{feff}')
        .replace('\r', "")
        .split('\n')
        .enumerate()
    {
        for (column, segment) in line.split(';').enumerate() {
            let directions = tech_catalog::graph::Directions::from_cell(segment);
            let segment = segment.trim_start_matches(|ch: char| {
                ch.is_whitespace() || matches!(ch, '<' | '>' | '!' | '|')
            });
            if segment.is_empty() {
                continue;
            }
            let mut level = None;
            let mut rest = segment;
            if let Some(pipe) = segment.find('|') {
                let prefix = &segment[..pipe];
                if let Some(at) = prefix.to_lowercase().find("level:") {
                    let digits: String = prefix[at + 6..]
                        .chars()
                        .take_while(|ch| ch.is_ascii_digit())
                        .collect();
                    if !digits.is_empty() {
                        level = digits.parse::<i64>().ok();
                        rest = &segment[pipe + 1..];
                    }
                }
            }
            let tokens: Vec<String> = token
                .find_iter(rest)
                .map(|item| item.as_str().to_string())
                .collect();
            if tokens.is_empty() {
                continue;
            }
            let mut recipes: Vec<String> = Vec::new();
            for recipe in tokens.iter().skip(1) {
                if !recipes.contains(recipe) {
                    recipes.push(recipe.clone());
                }
            }
            nodes.push(TechNodeDef {
                directions,
                id: tokens[0].clone(),
                recipes,
                column,
                row,
                level,
            });
        }
    }
    nodes
}

type TechModel = std::collections::HashMap<String, TechNodeDef>;

fn build_tech_model(rows: &[serde_json::Value]) -> TechModel {
    let live_keys: std::collections::HashSet<String> = rows
        .iter()
        .filter_map(|node| node["id"].as_str())
        .map(str::to_ascii_lowercase)
        .collect();
    // 选和当前存档节点重合最多的文件，避免把 mod 的树当成主树。
    let mut best: Option<(usize, Vec<TechNodeDef>)> = None;
    for path in find_game_directory()
        .as_deref()
        .map(tech_tree_files_in)
        .unwrap_or_default()
    {
        let parsed = parse_tech_file(&path);
        if parsed.is_empty() {
            continue;
        }
        let score = parsed
            .iter()
            .filter(|node| live_keys.contains(&node.id.to_lowercase()))
            .count();
        if best.as_ref().map(|(top, _)| score > *top).unwrap_or(true) {
            best = Some((score, parsed));
        }
    }
    if let Some(trees) = embedded_catalogs()
        .get("tech_trees")
        .and_then(serde_json::Value::as_object)
    {
        for text in trees.values().filter_map(serde_json::Value::as_str) {
            let parsed = parse_tech_text(text);
            if parsed.is_empty() {
                continue;
            }
            let score = parsed
                .iter()
                .filter(|node| live_keys.contains(&node.id.to_lowercase()))
                .count();
            if best.as_ref().map(|(top, _)| score > *top).unwrap_or(true) {
                best = Some((score, parsed));
            }
        }
    }
    let Some((_, parsed)) = best else {
        return TechModel::new();
    };
    let mut model = TechModel::new();
    // Only recipe membership is used by state changes. Never infer dependencies from order.
    for node in parsed {
        let key = node.id.to_lowercase();
        if let Some(def) = model.get_mut(&key) {
            for recipe in node.recipes {
                if !def.recipes.contains(&recipe) {
                    def.recipes.push(recipe);
                }
            }
        } else {
            model.insert(key, node);
        }
    }
    model
}

/// 关系来自本局双向核对的数据，关联配方只采用完整匹配的定义。
#[tauri::command(async, rename_all = "snake_case")]
fn get_tech_node_detail(node_key: String) -> serde_json::Value {
    let live = get_tech_tree();
    if live["ok"] != true {
        return live;
    }
    tech_catalog::detail::inspect(&live, &get_tech_definitions(), &node_key)
}

// ── F053 世界诊断（任务定义部分）──────────────────────────────────────
//
// 原实现只读本地 quests.xml 的**任务定义**，并明确声明「定义存在」不等于
// 「当前存档里任务已激活或已完成」。其余字段原实现本身也返回未接入，
// 这里保持一致，不用 0 或空数组冒充「读到了但没有」。

/// 从一段 XML 文本里取 `key="value"` 形式的属性。
fn xml_attributes(text: &str) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    let chars: Vec<char> = text.chars().collect();
    let mut index = 0usize;
    while index < chars.len() {
        while index < chars.len() && !chars[index].is_ascii_alphabetic() && chars[index] != '_' {
            index += 1;
        }
        let key_start = index;
        while index < chars.len()
            && (chars[index].is_ascii_alphanumeric()
                || chars[index] == '_'
                || chars[index] == ':'
                || chars[index] == '-')
        {
            index += 1;
        }
        if key_start == index {
            index += 1;
            continue;
        }
        let key: String = chars[key_start..index].iter().collect();
        while index < chars.len() && chars[index].is_whitespace() {
            index += 1;
        }
        if index >= chars.len() || chars[index] != '=' {
            continue;
        }
        index += 1;
        while index < chars.len() && chars[index].is_whitespace() {
            index += 1;
        }
        if index >= chars.len() || (chars[index] != '"' && chars[index] != '\'') {
            continue;
        }
        let quote = chars[index];
        index += 1;
        let value_start = index;
        while index < chars.len() && chars[index] != quote {
            index += 1;
        }
        out.insert(key, chars[value_start..index].iter().collect());
        index += 1;
    }
    out
}

/// 仅枚举文件定义，存档进度与其他模块的状态不由此命令推断。
#[tauri::command]
fn get_world_diagnostics() -> serde_json::Value {
    let root = local_data::file_root();
    let tasks = quests::catalog(root.as_deref());
    let connected = ctw_memory::find_pid(GAME_EXE).is_some();
    let unavailable = |state: &str, reason: &str| serde_json::json!({"verification": "未验证", "state": state, "reason": reason});
    serde_json::json!({
        "ok": true,
        "read_only": true,
        "created_at": format_utc_iso(now_ms()),
        "connection": if connected { "已连接" } else { "未连接" },
        "tasks": tasks,
        "high_risk_assessment": {
            "verification": "未验证",
            "feature": "任务完成 / 重置",
            "state": "未开放",
            "reason": "任务定义、本局队列和存档记录分开读取。完成回调及奖励发放尚未逐项核对。",
        },
        "weather": unavailable("单独读取", "请在世界与辅助页面查看本局天气。"),
        "blackboard": unavailable("单独读取", "请在世界记录查看本局字段，或在存档任务中对照备份。"),
        "kills": unavailable("按来源查看", "矮人档案显示个人击败数，红门页面显示波次死亡数。世界累计数尚未确认。"),
        "pandora": unavailable("未读取", "请在潘多拉页面核对事件状态。"),
        "waves": unavailable("单独读取", "请在红门事件导演查看本局状态、计时和波次记录。"),
    })
}

// ── F053 Weather 单例（只读）────────────────────────────────────────
//
// 依据 `docs/rust-port/原理答复与落地检查.md` 的 F053 一节：
//   单例指针  [module+0xDC3F60]  u32
//   双 vtable [Weather+0x00] == module+0xBD7AC4
//             [Weather+0x08] == module+0xBD7ACC
//   降水      Weather+0x14       u32（0 无 / 1 普通 / 2 中等 / 3 强）
//   雷击状态  module+0xDE1070    u8（只接受 0/1）
//   雷击计时  module+0xDE1074    f32
//
// Python 把雷击 timer 读偏了 3 字节（从 0xDE1070 取 5 字节再在偏移 1 解包）。
// 这里按文档建议分开读，不重复那个错误。

fn read_process_u32(process: &mut ctw_memory::LiveProcess, address: u32) -> Option<u32> {
    let bytes = process.read_bytes(address, 4).ok()?;
    if bytes.len() < 4 {
        return None;
    }
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn write_process_u32(
    process: &mut ctw_memory::LiveProcess,
    address: u32,
    value: u32,
) -> Result<(), String> {
    process
        .write_bytes(address, &value.to_le_bytes())
        .map_err(|error| error.to_string())
}

fn read_process_i32<M: ctw_memory::MemorySource>(process: &mut M, address: u32) -> Option<i32> {
    let bytes = process.read(address, 4).ok()?;
    if bytes.len() < 4 {
        return None;
    }
    Some(i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn write_process_i32<M: ctw_memory::MemorySource>(
    process: &mut M,
    address: u32,
    value: i32,
) -> Result<(), String> {
    process
        .write(address, &value.to_le_bytes())
        .map_err(|error| error.to_string())
}

fn restore_tech_node_fields<M: ctw_memory::MemorySource>(
    process: &mut M,
    previous: &[(u32, i32, &'static str)],
) -> Result<(), String> {
    let mut failures = Vec::new();
    for &(address, value, label) in previous.iter().rev() {
        if let Err(error) = write_process_i32(process, address, value) {
            failures.push(format!("{label}回滚失败：{error}"));
        } else if read_process_i32(process, address) != Some(value) {
            failures.push(format!("{label}回滚读回不一致"));
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("；"))
    }
}

fn read_tech_node_fields_snapshot<M: ctw_memory::MemorySource>(
    process: &mut M,
    address: u32,
) -> Result<Vec<(u32, i32, &'static str)>, String> {
    [
        (
            address.wrapping_add(tech_offsets::NODE_PREVIOUS_STATE),
            "科技旧状态",
        ),
        (
            address.wrapping_add(tech_offsets::NODE_PROGRESS),
            "科技进度",
        ),
        (address.wrapping_add(tech_offsets::NODE_STATE), "科技状态"),
    ]
    .into_iter()
    .map(|(field, label)| {
        read_process_i32(process, field)
            .map(|value| (field, value, label))
            .ok_or_else(|| format!("无法读取{label}，未执行写入"))
    })
    .collect()
}

fn read_tech_node_fields_snapshot_game(
    game: &ctw_game::Game<'_, ctw_memory::LiveProcess>,
    address: u32,
) -> Result<Vec<(u32, i32, &'static str)>, String> {
    [
        (
            address.wrapping_add(tech_offsets::NODE_PREVIOUS_STATE),
            "科技旧状态",
        ),
        (
            address.wrapping_add(tech_offsets::NODE_PROGRESS),
            "科技进度",
        ),
        (address.wrapping_add(tech_offsets::NODE_STATE), "科技状态"),
    ]
    .into_iter()
    .map(|(field, label)| {
        game.peek_i32(field)
            .map(|value| (field, value, label))
            .ok_or_else(|| format!("无法读取{label}，未执行写入"))
    })
    .collect()
}

/// Write the three runtime fields as one verified transaction.
///
/// The node's previous state, progress and current state must move together.
/// A failed write or read-back restores every field already touched, including
/// fields written before the failure became visible.
fn write_tech_node_fields_transactional<M: ctw_memory::MemorySource>(
    process: &mut M,
    address: u32,
    before: i32,
    state: i32,
) -> Result<(), String> {
    let progress_bits = if state == 2 {
        1.0f32.to_bits() as i32
    } else {
        0
    };
    let fields = [
        (
            address.wrapping_add(tech_offsets::NODE_PREVIOUS_STATE),
            before,
            "科技旧状态",
        ),
        (
            address.wrapping_add(tech_offsets::NODE_PROGRESS),
            progress_bits,
            "科技进度",
        ),
        (
            address.wrapping_add(tech_offsets::NODE_STATE),
            state,
            "科技状态",
        ),
    ];
    let previous = read_tech_node_fields_snapshot(process, address)?;
    if previous[2].1 != before {
        return Err("节点在提交前已变化，请刷新科技树".into());
    }
    for (index, &(field, value, label)) in fields.iter().enumerate() {
        let failure = write_process_i32(process, field, value).err().or_else(|| {
            (read_process_i32(process, field) != Some(value)).then_some("读回不一致".into())
        });
        if let Some(error) = failure {
            return match restore_tech_node_fields(process, &previous) {
                Ok(()) => Err(format!("{label}写入失败：{error}，已回滚")),
                Err(rollback) => Err(format!("{label}写入失败：{error}，回滚失败：{rollback}")),
            };
        }
        debug_assert!(index < fields.len());
    }
    Ok(())
}

fn restore_process_u32_fields(
    process: &mut ctw_memory::LiveProcess,
    previous: &[(u32, u32, &'static str)],
) -> Result<(), String> {
    let mut failures = Vec::new();
    for &(address, value, label) in previous.iter().rev() {
        if let Err(error) = write_process_u32(process, address, value) {
            failures.push(format!("{label}回滚失败：{error}"));
        } else if read_process_u32(process, address) != Some(value) {
            failures.push(format!("{label}回滚读回不一致"));
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("；"))
    }
}

fn write_process_u32_fields_transactional(
    process: &mut ctw_memory::LiveProcess,
    fields: &[(u32, u32, &'static str)],
) -> Result<Vec<(u32, u32, &'static str)>, String> {
    if fields.is_empty() {
        return Err("原生队列字段为空".into());
    }
    let mut previous = Vec::with_capacity(fields.len());
    for &(address, _, label) in fields {
        let value = read_process_u32(process, address)
            .ok_or_else(|| format!("无法读取原生队列字段：{label}"))?;
        previous.push((address, value, label));
    }
    for (index, &(address, value, label)) in fields.iter().enumerate() {
        if let Err(error) = write_process_u32(process, address, value) {
            return match restore_process_u32_fields(process, &previous) {
                Ok(()) => Err(format!("写入原生队列字段失败：{label}：{error}，已回滚")),
                Err(rollback) => Err(format!(
                    "写入原生队列字段失败：{label}：{error}，回滚失败：{rollback}"
                )),
            };
        }
        if read_process_u32(process, address) != Some(value) {
            return match restore_process_u32_fields(process, &previous[..=index]) {
                Ok(()) => Err(format!("原生队列字段读回不一致：{label}，已回滚")),
                Err(rollback) => Err(format!(
                    "原生队列字段读回不一致：{label}，回滚失败：{rollback}"
                )),
            };
        }
    }
    Ok(previous)
}

/// `get_environment_state` —— Weather 单例的降水与雷击状态（只读）。
#[tauri::command]
fn get_environment_state() -> serde_json::Value {
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({
                "ok": false, "read_only": true,
                "weather": {
                    "verification": "未验证", "state": "未连接游戏",
                    "reason": format!("附加失败: {error}")
                }
            });
        }
    };
    let base = process.base;
    let mut game = ctw_game::Game::new(&mut process, base);
    let Some(weather) = game.read_weather_state() else {
        return serde_json::json!({
            "ok": false, "read_only": true,
            "weather": {"verification": "未验证", "state": "天气模块未定位",
                        "reason": "未能读取 Weather 单例指针"}
        });
    };
    let (precip_text, precip_value) = match weather.precipitation {
        0 => ("无降水", 0),
        1 => ("普通", 1),
        2 => ("中等", 2),
        3 => ("强", 3),
        // 未知枚举保留原值，不硬翻译成「无降水」。
        other => ("未知枚举", other as i64),
    };
    serde_json::json!({
        "ok": precip_value >= 0,
        "read_only": true,
        "weather": {
            "verification": if precip_value >= 0 { "已验证" } else { "未验证" },
            "state": if precip_value >= 0 {
                format!("降水：{precip_text}")
            } else {
                "降水读取失败".to_string()
            },
            "reason": "数值直接来自 Weather 单例；双 vtable 已校验",
            "singleton": format!("0x{:X}", weather.object),
            "precipitation": precip_value,
            "precipitation_label": precip_text,
            "lightning_state": weather.lightning_state,
            "lightning_timer": weather.lightning_timer,
            "timer_note": "计时字段的 UI 语义尚未验证，先只显示雷击状态",
        }
    })
}

/// `set_tech_node_state` —— 改一个科技节点的状态。
///
/// 依据 `原理答复与落地检查.md` 的 F035 一节：
///   节点写 `+0x6C` 旧状态、`+0x64` 进度（完成为 1.0，其余 0.0）、`+0x68` 新状态
///   状态 1、2 必须**同时**同步关联配方
///   状态 0 同步关闭关联配方，避免节点与配方状态分离
///
/// 当前版本直接写入配方开关并逐字段读回，原生队列仅作为旧构建的兼容路径。
#[tauri::command(async, rename_all = "snake_case")]
fn set_tech_node_state(
    node_id: String,
    state: i32,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
    expected_tree_key: Option<String>,
) -> serde_json::Value {
    set_tech_state_with_model(
        node_id,
        state,
        expected_pid,
        expected_world_session,
        expected_tree_key,
        None,
    )
}

fn set_tech_state_with_model(
    node_id: String,
    state: i32,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
    expected_tree_key: Option<String>,
    batch_model: Option<&TechModel>,
) -> serde_json::Value {
    if !(0..=2).contains(&state) {
        return serde_json::json!({
            "ok": false, "error": "状态只能是 0（锁定）/ 1（可研究）/ 2（已完成）"
        });
    }
    let wanted = node_id.trim().to_lowercase();
    if wanted.is_empty() {
        return serde_json::json!({"ok": false, "error": "节点 id 为空"});
    }
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("附加失败: {error}")});
        }
    };
    if !ctw_memory::supports_steam_write(process.read_only_build()) {
        let build = process
            .read_only_build()
            .map(|value| value.to_string())
            .unwrap_or_else(|| "未知".to_owned());
        return serde_json::json!({
            "ok": false,
            "read_only": true,
            "stage": "write_policy",
            "build": build,
            "error": "当前游戏版本仅支持读取科技树，未执行节点修改"
        });
    }
    let base = process.base;
    let process_pid = process.pid;
    if expected_pid.is_some_and(|pid| pid != process_pid) {
        return serde_json::json!({"ok": false, "error": "游戏进程已变化，请刷新科技树"});
    }
    let actual_world_session = world_session::source(&mut process);
    if expected_world_session.is_some() && actual_world_session != expected_world_session {
        return serde_json::json!({"ok": false, "error": "当前世界已变化，请刷新科技树"});
    }
    let mut game = ctw_game::Game::new(&mut process, base);
    let Some(reciper) = game.peek_i32(base.wrapping_add(game.reads.reciper)) else {
        return serde_json::json!({"ok": false, "error": "未找到科技树管理器，请先进入已载入的游戏地图"});
    };
    if !(0x10000..0x7FFF_FFFF).contains(&reciper) {
        return serde_json::json!({"ok": false, "error": "科技树管理器指针无效"});
    }
    let reciper = reciper as u32;
    let mut target: Option<(u32, i32)> = None;
    let mut snapshot_nodes = Vec::new();
    for group in 0..tech_offsets::GROUP_COUNT {
        let vector = reciper
            .wrapping_add(tech_offsets::GROUPS)
            .wrapping_add(group.wrapping_mul(tech_offsets::GROUP_STRIDE));
        let (Some(start), Some(end)) =
            (game.peek_i32(vector), game.peek_i32(vector.wrapping_add(4)))
        else {
            continue;
        };
        if start <= 0 || end <= start {
            continue;
        }
        let span = (end - start) as u32;
        if span % tech_offsets::NODE_SIZE != 0 {
            continue;
        }
        let count = (span / tech_offsets::NODE_SIZE).min(96);
        for index in 0..count {
            let address = (start as u32).wrapping_add(index.wrapping_mul(tech_offsets::NODE_SIZE));
            let key = tech_node_key(&game, address);
            if key.is_empty() {
                continue;
            }
            let Some(current) = game.peek_i32(address.wrapping_add(tech_offsets::NODE_STATE))
            else {
                continue;
            };
            if !(0..=2).contains(&current) {
                continue;
            }
            let progress = game
                .peek_f32(address.wrapping_add(tech_offsets::NODE_PROGRESS))
                .map(|value| value.clamp(0.0, 1.0))
                .unwrap_or(0.0);
            snapshot_nodes.push(serde_json::json!({
                "id": key,
                "group": group,
                "index": index,
                "state": current,
                "progress": progress
            }));
            if key.to_lowercase() == wanted && target.is_none() {
                target = Some((address, current));
            }
        }
    }
    if let Some(expected) = expected_tree_key.as_deref() {
        let check = match tech_session::verify_reentry(
            process_pid,
            expected_world_session.as_deref(),
            expected,
            process_pid,
            actual_world_session.as_deref(),
            &snapshot_nodes,
        ) {
            Ok(value) => value,
            Err(error) => {
                return serde_json::json!({
                    "ok": false,
                    "stage": "tree_identity",
                    "error": error
                });
            }
        };
        if !check.matches {
            return serde_json::json!({
                "ok": false,
                "stage": "tree_identity",
                "error": check.reason,
                "process_matches": check.process_matches,
                "world_matches": check.world_matches,
                "tree_matches": check.tree_matches,
                "actual_tree_key": check.actual_tree_key
            });
        }
    }
    let Some((address, before)) = target else {
        return serde_json::json!({"ok": false, "error": "当前地图中找不到该节点"});
    };
    let node_snapshot = match read_tech_node_fields_snapshot_game(&game, address) {
        Ok(snapshot) => snapshot,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    drop(game);
    if before == state {
        return serde_json::json!({
            "ok": true, "changed": false, "state_changed": false, "state": state,
            "message": "节点已经是目标状态"
        });
    }
    let local_model;
    let model = match batch_model {
        Some(cached) => cached,
        None => {
            local_model = build_tech_model(&snapshot_nodes);
            &local_model
        }
    };
    let declared = model
        .get(&wanted)
        .map(|def| def.recipes.clone())
        .unwrap_or_default();
    let targets = match ctw_game::Game::new(&mut process, base).technology_recipes(&declared) {
        Ok(rows) => rows,
        Err(error) => return serde_json::json!({"ok":false,"stage":"recipes","error":error}),
    };
    // Do all catalog I/O before this short critical section. Recheck the
    // owner, the node and the exact recipe rows together before changing them.
    let _frame = match process.suspend() {
        Ok(frame) => frame,
        Err(e) => {
            return serde_json::json!({"ok":false,"error":format!("科技状态核对失败，未更改：{e}")})
        }
    };
    if actual_world_session.is_none()
        || world_session::source(&mut process) != actual_world_session
        || read_tech_node_fields_snapshot(&mut process, address).as_ref() != Ok(&node_snapshot)
    {
        return serde_json::json!({"ok":false,"error":"当前世界或科技节点已经变化，请刷新科技树"});
    }
    let check = {
        let game = ctw_game::Game::new(&mut process, base);
        if !tech_node_key(&game, address).eq_ignore_ascii_case(&wanted) {
            return serde_json::json!({"ok":false,"error":"当前科技节点已变化，请刷新科技树"});
        }
        game.verify_technology_recipes(&targets)
    };
    if let Err(error) = check {
        return serde_json::json!({"ok":false,"stage":"recipes","error":error});
    }
    let enable = state >= 1;
    let enabled_recipe_changes: Vec<(u32, bool)> = targets
        .iter()
        .filter(|t| t.enabled != enable)
        .map(|t| (t.field(), t.enabled))
        .collect();
    let mut unlocked_recipes = Vec::new();
    let mut disabled_recipes = Vec::new();
    for row in &targets {
        if enable {
            unlocked_recipes.push(row.name.as_str());
        } else if row.enabled {
            disabled_recipes.push(row.name.as_str());
        }
    }
    if let Err((error, restored)) =
        update_recipe_flags(&mut process, &enabled_recipe_changes, enable)
    {
        return serde_json::json!({"ok":false,"stage":"recipes","rolled_back":restored,"error":error});
    }
    if let Err(error) = write_tech_node_fields_transactional(&mut process, address, before, state) {
        let recipes_restored = !ctw_memory::supports_steam_write(process.read_only_build())
            || restore_recipe_flags(&mut process, &enabled_recipe_changes);
        return serde_json::json!({
            "ok": false,
            "rolled_back": recipes_restored,
            "error": if recipes_restored { error } else { format!("{error}，配方回滚未确认，请刷新") }
        });
    }
    let mut game = ctw_game::Game::new(&mut process, base);
    let after = game
        .peek_i32(address.wrapping_add(tech_offsets::NODE_STATE))
        .unwrap_or(-1);
    if after != state {
        drop(game);
        let node_restored = restore_tech_node_fields(&mut process, &node_snapshot).is_ok();
        let recipes_restored = !ctw_memory::supports_steam_write(process.read_only_build())
            || restore_recipe_flags(&mut process, &enabled_recipe_changes);
        return serde_json::json!({
            "ok": false,
            "rolled_back": node_restored && recipes_restored,
            "error": if node_restored && recipes_restored {
                format!("写后读回不一致（读到 {after}，期望 {state}），已回滚")
            } else {
                format!("写后读回不一致（读到 {after}，期望 {state}），完整回滚未确认，请刷新")
            }
        });
    }
    serde_json::json!({
        "ok": true, "changed": true, "state_changed": true,
        "node": wanted, "before": before, "after": after,
        "address": format!("0x{address:X}"),
        "recipes_unlocked": unlocked_recipes,
        "recipes_disabled": disabled_recipes,
        "controller_shared": false,
        "note": if state == 0 {
            "节点已锁定，关联配方已同步关闭"
        } else {
            "已核对科技节点和本局关联配方的启用状态"
        }
    })
}

/// `unlock_all_technology` —— 逐节点完成全部科技。
///
/// 原实现也是逐节点调用单项流程，保留部分结果；
/// 已经完成的节点跳过。这里照做，不用「一次性盲写」那种做法。
#[tauri::command(async, rename_all = "snake_case")]
fn unlock_all_technology(
    expected_pid: u32,
    expected_world_session: String,
    expected_tree_key: String,
) -> serde_json::Value {
    let tree = get_tech_tree();
    let Some(rows) = tree.get("nodes").and_then(|value| value.as_array()) else {
        return serde_json::json!({
            "ok": false,
            "error": "读不到科技树，请先进入已载入的游戏地图"
        });
    };
    let pid = tree
        .get("pid")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0) as u32;
    let world = tree
        .get("world_session")
        .and_then(serde_json::Value::as_str);
    match tech_session::verify_reentry(
        expected_pid,
        Some(&expected_world_session),
        &expected_tree_key,
        pid,
        world,
        rows,
    ) {
        Ok(check) if check.matches => {}
        Ok(check) => return serde_json::json!({"ok":false,"stage":"stale","error":check.reason}),
        Err(error) => return serde_json::json!({"ok":false,"stage":"identity","error":error}),
    }
    let plan = match tech_session::completion_plan(pid, world, rows) {
        Ok(plan) => plan,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let mut completed: Vec<String> = Vec::new();
    let mut failed: Vec<serde_json::Value> = Vec::new();
    let mut identity_rows = rows.clone();
    let mut current_tree_key = plan.tree_key.clone();
    // The immutable recipe declarations are shared by this batch only.
    // Each node still rechecks the live tree, world and recipe flags.
    let model=build_tech_model(rows);
    for id in &plan.pending {
        let result = set_tech_state_with_model(
            id.clone(),
            2,
            Some(pid),
            world.map(str::to_owned),
            Some(current_tree_key.clone()),
            Some(&model),
        );
        if result
            .get("ok")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
        {
            // 节点提交前 set_tech_node_state 已重新读取并核对整棵树。
            // 成功后只更新本地身份摘要，避免每个节点再附加一次进程并
            // 完整扫描科技树。下一节点仍会用这个新摘要做严格复核。
            let Some(row) = identity_rows.iter_mut().find(|row| {
                row.get("id")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|value| value.eq_ignore_ascii_case(id))
            }) else {
                failed.push(serde_json::json!({
                    "id": id,
                    "stage": "identity",
                    "error": "已完成节点不在原始科技树身份中，已停止后续节点",
                }));
                break;
            };
            row["state"] = serde_json::json!(2);
            row["progress"] = serde_json::json!(1.0);
            current_tree_key = match tech_session::tree_key(pid, world, &identity_rows) {
                Ok(key) => key,
                Err(error) => {
                    failed.push(serde_json::json!({
                        "id": id,
                        "stage": "identity",
                        "error": error,
                    }));
                    break;
                }
            };
            completed.push(id.clone());
        } else {
            failed.push(serde_json::json!({
                "id": id,
                "stage": result.get("stage").cloned().unwrap_or(serde_json::Value::Null),
                "error": result.get("error").cloned().unwrap_or(serde_json::Value::Null),
            }));
            // 一旦单节点状态无法确认，停止后续节点，避免跨世界或旧树继续处理。
            break;
        }
    }
    let mut reply = tech_session::completion_reply(&plan, &completed, &failed);
    let no_unprocessed = reply
        .get("unprocessed")
        .and_then(serde_json::Value::as_array)
        .is_some_and(Vec::is_empty);
    reply["ok"] = serde_json::json!(failed.is_empty() && no_unprocessed && reply["protocol_error"] != true);
    reply["pid"] = serde_json::json!(pid);
    reply["world_session"] = serde_json::json!(world);
    reply["note"] =
        serde_json::json!("按本次读取的科技树身份逐项执行；失败或状态无法确认时停止后续节点");
    reply
}

// ── F050 红门（MonstersWaves）只读状态 ───────────────────────────────
//
// 依据 `原理答复与落地检查.md` 的 F050 一节：
//   单例   [module+0xDC8858]
//   +0x1C  u8  enabled
//   +0x20  i32 状态
//   +0x24  f32 波次阶段倒计时（游戏秒）
//   +0x38/+0x3C  可见门记录 begin/end，步长 0x18
//   +0x48/+0x4C  波次实体 begin/end，步长 4
//   +0x44        旧版字段。Steam 27408575 为所属世界，另见 world_activity。
// 这里只读，不做「结束整场」那种写操作。

const MONSTERS_WAVES_PTR_RVA: u32 = 0xDC8858;
const MW_ENABLED_OFF: u32 = 0x1C;
const MW_STATE_OFF: u32 = 0x20;
const MW_COUNTDOWN_OFF: u32 = 0x24;
const MW_EXPIRY_PTR_OFF: u32 = 0x44;
const MW_PORTAL_BEGIN_OFF: u32 = 0x38;
const MW_PORTAL_END_OFF: u32 = 0x3C;
const MW_PORTAL_STRIDE: u32 = 0x18;
const MW_WAVE_BEGIN_OFF: u32 = 0x48;
const MW_WAVE_END_OFF: u32 = 0x4C;
const MW_WAVE_STRIDE: u32 = 4;

fn read_monsters_waves() -> Result<serde_json::Value, String> {
    let mut process =
        ctw_memory::LiveProcess::attach(GAME_EXE).map_err(|error| format!("附加失败: {error}"))?;
    let base = process.base;
    let dims = map_dimensions(&mut process, base).ok();
    let mut result = read_waves_from(&mut process, base)?;
    if let Some(initial) = dims {
        if !map_source_unchanged(&mut process, base, initial) {
            return Err("读取期间地图已变化，请刷新".into());
        }
        let (data, _, width, height, world_w, world_h) = initial;
        result["signature"] =
            serde_json::json!(map_signature(data, width, height, world_w, world_h));
        result["world_session"] =
            serde_json::json!(world_session::identity(process.pid, base, initial));
    }
    result["pid"] = serde_json::json!(process.pid);
    Ok(result)
}

fn read_waves_from<M: ctw_memory::MemorySource>(
    process: &mut M,
    base: u32,
) -> Result<serde_json::Value, String> {
    let game = ctw_game::Game::new(process, base);
    let pointer = game
        .peek_i32(base.wrapping_add(game.reads.waves))
        .ok_or_else(|| "读不到红门管理器指针".to_string())?;
    if !ctw_game::valid_runtime_pointer(pointer) {
        return Err(format!("红门管理器指针不像有效地址：0x{pointer:X}"));
    }
    let manager = pointer as u32;
    match game.reads.steam {
        Some(ctw_memory::STEAM_27408575) => return world_activity::waves(&game, manager),
        Some(ctw_memory::STEAM_27501645 | ctw_memory::STEAM_27594712) => return world_activity::waves_new_build(&game, manager),
        _ => {}
    }
    let enabled = game
        .peek_bytes(manager.wrapping_add(MW_ENABLED_OFF), 1)
        .and_then(|bytes| bytes.first().copied());
    let state = game.peek_i32(manager.wrapping_add(MW_STATE_OFF));
    let countdown = game.peek_f32(manager.wrapping_add(MW_COUNTDOWN_OFF));
    let count_of = |begin_off: u32, end_off: u32, stride: u32| -> Option<u32> {
        let begin = game.peek_i32(manager.wrapping_add(begin_off))?;
        let end = game.peek_i32(manager.wrapping_add(end_off))?;
        if !ctw_game::valid_runtime_pointer(begin)
            || !ctw_game::valid_runtime_pointer(end)
            || stride == 0
        {
            return None;
        }
        let span = (end as u32).checked_sub(begin as u32)?;
        if span % stride != 0 {
            return None;
        }
        Some(span / stride)
    };
    let portal_count = count_of(MW_PORTAL_BEGIN_OFF, MW_PORTAL_END_OFF, MW_PORTAL_STRIDE);
    let wave_count = count_of(MW_WAVE_BEGIN_OFF, MW_WAVE_END_OFF, MW_WAVE_STRIDE);
    let expiry = game.peek_i32(manager.wrapping_add(MW_EXPIRY_PTR_OFF));
    if game.peek_i32(base.wrapping_add(game.reads.waves)) != Some(pointer) {
        return Err("波次对象已变化，请重新读取".into());
    }
    Ok(serde_json::json!({
        "manager": format!("0x{manager:X}"),
        "enabled": enabled,
        "state": state,
        "countdown": countdown.filter(|value| value.is_finite() && *value >= 0.0),
        "portal_count": portal_count,
        "wave_count": wave_count,
        "expiry_object": expiry
            .filter(|value| ctw_game::valid_runtime_pointer(*value))
            .map(|value| format!("0x{value:X}")),
    }))
}

/// `get_monster_portal_event_state` —— 红门事件只读状态。
#[tauri::command(async)]
fn get_monster_portal_event_state() -> serde_json::Value {
    let mut event = wave_event_report(read_monsters_waves());
    if let (Some(pid), Some(token)) = (event["pid"].as_u64(), event["world_session"].as_str()) {
        let owner = world_session::World { pid: pid as u32, token: token.to_owned() };
        event["timer_lock"] = timer_session::status("countdown", Some(&owner));
    }
    event
}

fn wave_event_report(result: Result<serde_json::Value, String>) -> serde_json::Value {
    match result {
        Ok(state) => world_activity::event(state),
        Err(error) => serde_json::json!({
            "ok": false, "read_only": true,
            "verification": "未验证", "state": "未读取", "error": error
        }),
    }
}

/// `get_wave_countdown_state` —— 波次阶段倒计时（只读）。
#[tauri::command(async)]
fn get_wave_countdown_state() -> serde_json::Value {
    match read_monsters_waves() {
        Ok(state) => {
            let countdown = state
                .get("countdown")
                .cloned()
                .unwrap_or(serde_json::Value::Null);
            let waves = state
                .get("wave_count")
                .cloned()
                .unwrap_or(serde_json::Value::Null);
            serde_json::json!({
                "ok": countdown.is_number(), "pid":state["pid"], "world_session":state["world_session"],
                "read_only": true,
                "verification": "未验证",
                "countdown_seconds": countdown,
                "wave_entities": waves,
                "manager": state.get("manager").cloned().unwrap_or(serde_json::Value::Null),
                "reason": "倒计时单位按文档是游戏秒；与界面显示的对应关系尚未核对",
            })
        }
        Err(error) => serde_json::json!({
            "ok": false, "read_only": true, "verification": "未验证",
            "countdown_seconds": serde_json::Value::Null, "error": error
        }),
    }
}

/// `write_timer` —— 改红门的下一波倒计时（可逆）。
///
/// 依据 `原理答复与落地检查.md` F050：管理器 `+0x24` 是 f32 游戏秒，
/// 文档说「清零用于改变下一波触发时机」。写后立即回读，不一致就写回原值。
#[tauri::command(async, rename_all = "snake_case")]
fn write_timer(
    seconds: f64,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
) -> serde_json::Value {
    let _manual = match timer_session::manual("countdown") {
        Ok(guard) => guard,
        Err(error) => return serde_json::json!({"ok":false,"error":error}),
    };
    // 文档没给写入范围，这里按「一天以内」做保守限制，避免写进离谱的值。
    if !seconds.is_finite() || !(0.0..=86400.0).contains(&seconds) {
        return serde_json::json!({"ok": false, "error": "倒计时需在 0 ～ 86400 秒之间"});
    }
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("附加失败: {error}")});
        }
    };
    if !ctw_memory::supports_steam_write(process.read_only_build()) {
        return serde_json::json!({"ok": false, "read_only": true, "error": "当前游戏版本仅支持读取红门倒计时"});
    }
    if expected_pid.is_some_and(|expected| expected != process.pid) {
        return serde_json::json!({"ok": false, "error": "游戏进程已变化，请刷新红门状态"});
    }
    let actual_world_session = world_session::source(&mut process);
    if expected_world_session.is_some() && actual_world_session != expected_world_session {
        return serde_json::json!({"ok": false, "error": "当前世界已变化，请刷新红门状态"});
    }
    let base = process.base;
    let mut game = ctw_game::Game::new(&mut process, base);
    let pointer = match game.peek_i32(base.wrapping_add(game.reads.waves)) {
        Some(value) if (0x10000..0x7FFF_FFFF).contains(&value) => value as u32,
        _ => return serde_json::json!({"ok": false, "error": "读不到红门管理器"}),
    };
    let address = pointer.wrapping_add(MW_COUNTDOWN_OFF);
    let Some(before) = game.peek_f32(address) else {
        return serde_json::json!({"ok": false, "error": "读不到当前倒计时"});
    };
    if !before.is_finite() {
        return serde_json::json!({"ok": false, "error": "当前倒计时不是有限值，拒绝写入"});
    }
    let target = seconds as f32;
    if game.write_i32(address, target.to_bits() as i32).is_err() {
        return serde_json::json!({"ok": false, "error": "写入失败"});
    }
    let after = game.peek_f32(address).unwrap_or(f32::NAN);
    if !(after - target).abs().lt(&0.05) {
        let _ = game.write_i32(address, before.to_bits() as i32);
        return serde_json::json!({
            "ok": false,
            "error": format!("写后读回不一致（读到 {after}，期望 {target}），已回滚到 {before}")
        });
    }
    serde_json::json!({
        "ok": true, "changed": true,
        "manager": format!("0x{pointer:X}"),
        "before": before, "after": after,
        "note": "写后已回读确认；需要改回时再调用一次即可"
    })
}

// ── F049 潘多拉倒计时（只读）──────────────────────────────────────────
//
// 依据 `原理答复与落地检查.md` 的 F049 一节：
//   PandoraChestSpawner 的 vtable = module+0xBC46E4
//   生成器对象 +0x118 是 f32 游戏秒，读值范围 -1..=604800
// 对象从「首字段等于该 vtable」的可读对象里筛，且应唯一。
//
// 只做倒计时读取。「下一事件 / 队列位置」原实现也没有已验证的内存偏移，
// 那是前端状态，这里不编造。

const PANDORA_SPAWNER_VTABLE_RVA: u32 = 0xBC46E4;
const PANDORA_CHEST_VTABLE_RVA: u32 = 0xBC4540;

fn ensure_pandora_layout(process: &mut ctw_memory::LiveProcess) -> Result<(), String> {
    if ctw_memory::supports_steam_write(process.read_only_build()) {
        return Ok(());
    }
    let layout = native_layout_profile_for_process(process);
    if layout["recognized"] == true
        && layout["key"]
            .as_str()
            .is_some_and(|key| key.starts_with("steam-v1-"))
    {
        Ok(())
    } else {
        Err("当前游戏版本未通过潘多拉对象布局校验".into())
    }
}

/// `get_pandora_status` —— 潘多拉生成器的倒计时（只读）。
#[tauri::command(async, rename_all = "snake_case")]
fn get_pandora_status() -> serde_json::Value {
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({
                "ok": false, "read_only": true, "verification": "未验证",
                "error": format!("附加失败: {error}")
            });
        }
    };
    read_pandora_status(&mut process)
}

fn read_pandora_status(process: &mut ctw_memory::LiveProcess) -> serde_json::Value {
    let pid = process.pid;
    let world_session = world_session::source(process);
    let build = process.read_only_build();
    if build == Some(ctw_memory::STEAM_27594712) {
        let Some(token) = world_session.as_deref() else {
            return serde_json::json!({"ok":false,"state":"unloaded","error":"请先进入存档世界"});
        };
        let started = std::time::Instant::now();
        return match pandora_timer::runtime::capture(process, Some(token)) {
            Ok(frame) => {
                let mut status = frame.status(pid, token);
                status["read_ms"] = serde_json::json!(started.elapsed().as_millis());
                status
            }
            Err(error) => serde_json::json!({"ok":false,"executed":false,"pid":pid,"error":error}),
        };
    }
    let current = ctw_memory::supports_steam_read(build);
    let writable = ctw_memory::supports_steam_write(build);
    if !current {
        if let Err(error) = ensure_pandora_layout(process) {
            return serde_json::json!({"ok": false, "read_only": !writable, "verification": "未验证", "error": error});
        }
    }
    let base = process.base;
    let (vtable, chest_vtable) = match pandora_timer::runtime::tables(base, build) {
        Ok(tables) => tables,
        Err(error) => return serde_json::json!({"ok":false,"error":error,"read_only":true}),
    };
    let hits = process.scan_u32(vtable);
    if hits.is_empty() {
        return serde_json::json!({
            "ok": false, "read_only": !writable, "verification": "未验证",
            "state": "没有找到潘多拉生成器",
            "reason": format!("按 vtable 0x{vtable:X} 扫描不到对象；可能还没生成过潘多拉")
        });
    }
    let candidates: Vec<_> = pandora_timer::candidates(process, &hits, vtable)
        .into_iter()
        .map(|(address, countdown)| {
            serde_json::json!({
                "address": format!("0x{address:X}"),
                "countdown_seconds": countdown,
            })
        })
        .collect();
    if candidates.len() != 1 {
        return serde_json::json!({
            "ok": false, "read_only": !writable, "verification": "未验证",
            "state": if candidates.is_empty() { "候选都被排除" } else { "候选不唯一" },
            "reason": format!(
                "vtable 命中 {} 个，通过倒计时校验的 {} 个；不唯一时不猜哪个是生成器",
                hits.len(), candidates.len()
            ),
            "candidates": candidates,
        });
    }
    let chest_hits = process.scan_u32(chest_vtable);
    let chest_addresses = pandora_timer::chests(process, &chest_hits, chest_vtable);
    let event_keys = get_pandora_events()
        .get("events")
        .and_then(serde_json::Value::as_array)
        .map(|events| {
            events
                .iter()
                .filter_map(|event| event.get("id").and_then(serde_json::Value::as_str))
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let event_candidates = chest_addresses
        .iter()
        .map(|address| {
            serde_json::json!({
                "address": format!("0x{address:X}"),
                "keys": pandora_timer::event_key_candidates(process, *address, &event_keys),
            })
        })
        .collect::<Vec<_>>();
    let chest_count = chest_addresses.len();
    serde_json::json!({
        "ok": true, "read_only": !writable, "verification": "未验证",
        "state": "已读取", "pid": pid, "world_session": world_session,
        "executed":false, "build":build, "restart_required":!pandora_timer::runtime::immediate(build),
        "countdown_seconds": candidates[0]["countdown_seconds"].clone(),
        "spawner": candidates[0]["address"].clone(),
        "chest_count": chest_count,
        "chest_exists": chest_count > 0,
        "event_candidates": event_candidates,
        "reason": "倒计时按文档是游戏秒；与界面的对应关系尚未核对",
        "queue_note": "「下一事件 / 队列位置」没有已验证的内存偏移，不显示",
    })
}

/// `set_pandora_spawn_timer` —— 改潘多拉生成器的倒计时（可逆）。
///
/// 依据 `原理答复与落地检查.md` F049：生成器 `+0x118` 是 f32 游戏秒，
/// **写入**范围 0.1..=604800（读取范围更宽，含 -1）。
/// 写后立即回读校验，不一致就写回原值。
#[tauri::command(async, rename_all = "snake_case")]
fn set_pandora_spawn_timer(
    seconds: f64,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
) -> serde_json::Value {
    if let Err(error) = portal_director::validate_event_request_session(
        expected_pid,
        expected_world_session.as_deref(),
    ) {
        return serde_json::json!({"ok":false,"error":error,"unconfirmed":false});
    }
    let _manual = match timer_session::manual("pandora") {
        Ok(guard) => guard,
        Err(error) => return serde_json::json!({"ok":false,"error":error}),
    };
    if !seconds.is_finite() || !(0.1..=604800.0).contains(&seconds) {
        return serde_json::json!({
            "ok": false, "error": "倒计时需在 0.1 ～ 604800 秒之间"
        });
    }
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("附加失败: {error}")});
        }
    };
    if !ctw_memory::supports_steam_write(process.read_only_build()) {
        return serde_json::json!({
            "ok": false,
            "read_only": true,
            "error": "当前游戏版本仅支持读取潘多拉状态"
        });
    }
    if expected_pid.is_some_and(|expected| expected != process.pid) {
        return serde_json::json!({"ok": false, "error": "游戏进程已变化，请刷新潘多拉状态"});
    }
    let actual_world_session = world_session::source(&mut process);
    if expected_world_session.is_some() && actual_world_session != expected_world_session {
        return serde_json::json!({"ok": false, "error": "当前世界已变化，请刷新潘多拉状态"});
    }
    if let Err(error) = ensure_pandora_layout(&mut process) {
        return serde_json::json!({"ok": false, "error": error});
    }
    let base = process.base;
    let build = process.read_only_build();
    let latest = build == Some(ctw_memory::STEAM_27594712);
    let (vtable, _) = match pandora_timer::runtime::tables(base, build) {
        Ok(tables) => tables,
        Err(error) => return serde_json::json!({"ok":false,"error":error,"unconfirmed":false}),
    };
    let initial = if latest {
        match pandora_timer::runtime::capture(&mut process, actual_world_session.as_deref()) {
            Ok(frame) => Some(frame),
            Err(error) => return serde_json::json!({"ok":false,"error":error,"unconfirmed":false}),
        }
    } else {
        None
    };
    let spawner = if let Some(frame) = &initial {
        if let Err(error) = frame.countdown() {
            return serde_json::json!({"ok":false,"error":error,"state":frame.phase(),"unconfirmed":false});
        }
        frame.address
    } else {
        let candidates = pandora_timer::candidates(&process, &process.scan_u32(vtable), vtable);
        if candidates.len() != 1 {
            return serde_json::json!({"ok":false,"error":format!("生成器候选不唯一（{} 个），未提交",candidates.len()),"unconfirmed":false});
        }
        candidates[0].0
    };
    let target = seconds as f32;
    let _pause = match process.suspend() {
        Ok(guard) => guard,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("无法暂停游戏：{error}")})
        }
    };
    if let Some(before) = initial {
        let confirmed =
            pandora_timer::runtime::capture(&mut process, actual_world_session.as_deref())
                .and_then(|frame| before.confirm_countdown(&frame));
        if let Err(error) = confirmed {
            return serde_json::json!({"ok":false,"error":error,"unconfirmed":false});
        }
    } else if world_session::source(&mut process) != actual_world_session {
        return serde_json::json!({"ok":false,"error":"当前世界已变化，请刷新","unconfirmed":false});
    }
    match pandora_timer::write_paused(&mut process, spawner, vtable, target) {
        Ok((before, after)) => serde_json::json!({
            "ok": true, "changed": before != after,
            "spawner": format!("0x{spawner:X}"), "before": before, "after": after,
            "pid":process.pid,"world_session":actual_world_session,"readback_ok":true,
            "note": "已核对生成器并读回倒计时"
        }),
        Err(error) => serde_json::json!({
            "ok": false, "error": error.message, "unconfirmed": error.unconfirmed,
            "retry_safe": !error.unconfirmed
        }),
    }
}

/// `get_pandora_events` —— 潘多拉事件目录（纯文件解析，不读游戏内存）。
///
/// 目录使用内嵌的 XML 快照；实际修改仍单独检查本地游戏文件。
#[tauri::command(async, rename_all = "snake_case")]
fn get_pandora_events() -> serde_json::Value {
    let Some(text) = embedded_catalogs()
        .get("pandora_events")
        .and_then(serde_json::Value::as_str)
        .filter(|text| !text.is_empty())
    else {
        return serde_json::json!({"ok": false, "error": "内嵌潘多拉事件目录不可读"});
    };
    // 顶层子元素就是事件；注释与 <root> 本身跳过。
    let mut events: Vec<serde_json::Value> = Vec::new();
    let mut occurrence: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        let after = &rest[at + 1..];
        if after.starts_with('!') || after.starts_with('?') || after.starts_with('/') {
            // 注释 / 声明 / 结束标签：跳到下一个 '<'
            rest = after;
            continue;
        }
        let name_end = after
            .find(|ch: char| ch.is_whitespace() || ch == '>' || ch == '/')
            .unwrap_or(after.len());
        let tag = after[..name_end].trim();
        let Some(tag_end) = after.find('>') else {
            break;
        };
        let attrs = xml_attributes(&after[..tag_end]);
        // <root> 只跳过它自己这一个标签，不能把 body 一起消费掉 ——
        // 否则里面的所有子元素都被吃掉，解析结果恒为 0 条。
        if tag == "root" || tag.is_empty() {
            rest = &after[tag_end + 1..];
            continue;
        }
        let body_all = &after[tag_end..];
        let close = format!("</{tag}>");
        let body_end = body_all.find(&close).unwrap_or(body_all.len());
        let body = &body_all[..body_end];
        rest = &body_all[body_end.min(body_all.len())..];

        let Some(weight_raw) = attrs.get("weight") else {
            continue;
        };
        let Ok(weight) = weight_raw.trim().parse::<f64>() else {
            continue;
        };
        let count = occurrence.entry(tag.to_string()).or_insert(0);
        *count += 1;
        let key = if *count == 1 {
            tag.to_string()
        } else {
            format!("{tag}#{count}")
        };
        let mut conditions: Vec<String> = Vec::new();
        if let Some(include) = attrs.get("include") {
            conditions.push(format!("仅 {include}"));
        }
        if let Some(exclude) = attrs.get("exclude") {
            conditions.push(format!("排除 {exclude}"));
        }
        let place = attrs
            .get("place")
            .cloned()
            .unwrap_or_else(|| "all".to_string());
        let polarity = attrs
            .get("polarity")
            .cloned()
            .unwrap_or_else(|| "+".to_string());
        // 分类按原实现的 token 规则（id + 标签一起看）。
        let probe = format!("{tag} {body}").to_lowercase();
        let (category, risk) = if [
            "evil",
            "fire",
            "trap",
            "dragon",
            "dead",
            "rat",
            "enemy",
            "assault",
            "explosion",
        ]
        .iter()
        .any(|token| probe.contains(token))
        {
            ("敌对与挑战", "高")
        } else if [
            "camp",
            "nest",
            "lighthouse",
            "beacon",
            "building",
            "landmark",
            "hole",
        ]
        .iter()
        .any(|token| probe.contains(token))
        {
            ("世界建筑与地标", "中")
        } else if [
            "warming", "frost", "season", "water", "weather", "glacial", "thaw", "rain",
        ]
        .iter()
        .any(|token| probe.contains(token))
        {
            ("环境与世界状态", "中")
        } else if [
            "treasure", "deposit", "stock", "gift", "reward", "map_", "luck",
        ]
        .iter()
        .any(|token| probe.contains(token))
        {
            ("宝藏与资源", "低")
        } else if ["reinforcement", "prodigal", "neighbor", "npc", "son"]
            .iter()
            .any(|token| probe.contains(token))
        {
            ("NPC 与援助", "低")
        } else if polarity == "-" {
            ("其它潘多拉事件", "中")
        } else {
            ("其它潘多拉事件", "低")
        };
        let placement = match place.as_str() {
            "ground" => "游戏自动地面选址",
            "air" => "游戏自动空中选址",
            _ => "游戏自动选址",
        };
        events.push(serde_json::json!({
            "key": key,
            "id": tag,
            "title": embedded_catalogs().get("pandora_titles").and_then(|titles| titles.get(tag))
                .and_then(serde_json::Value::as_str).unwrap_or(tag),
            "weight": weight,
            "original_weight": weight,
            "place": place,
            "polarity": polarity,
            "conditions": conditions,
            "category": category,
            "risk": risk,
            "placement": placement,
            "source": "本体",
        }));
    }
    serde_json::json!({
        "ok": !events.is_empty(),
        "verification": "未验证",
        "count": events.len(),
        "events": events,
        "source": "modifier-embedded",
        "note": "目录来自内嵌快照；实际修改仍需核对本机游戏文件",
    })
}

#[cfg(test)]
mod embedded_catalog_tests {
    use super::pandora_file::rewrite;
    use super::{embedded_catalogs, get_pandora_events, parse_tech_text, read_embedded_data};

    #[test]
    fn reports_original_embedded_snapshots() {
        let info = read_embedded_data();
        assert_eq!(info["ok"], true);
        assert_eq!(info["structures"], 1367);
        assert_eq!(info["tech_trees"], 6);
        assert_eq!(info["pandora_events"], true);
        assert!(info["valid_structures"].as_u64().unwrap() > 0);
    }

    #[test]
    fn pandora_directory_matches_embedded_xml_order_and_duplicates() {
        let text = embedded_catalogs()["pandora_events"].as_str().unwrap();
        let document = roxmltree::Document::parse(text).unwrap();
        let original: Vec<_> = document
            .root_element()
            .children()
            .filter(|node| node.is_element())
            .map(|node| {
                (
                    node.tag_name().name().to_string(),
                    node.attribute("weight").unwrap().parse::<f64>().unwrap(),
                )
            })
            .collect();
        let result = get_pandora_events();
        assert_eq!(result["ok"], true);
        assert_eq!(result["source"], "modifier-embedded");
        let rows = result["events"].as_array().unwrap();
        assert_eq!(rows.len(), 44);
        assert_eq!(rows.len(), original.len());
        for (row, (id, weight)) in rows.iter().zip(original) {
            assert_eq!(row["id"], id);
            assert_eq!(row["weight"].as_f64(), Some(weight));
        }
        assert_eq!(
            rows.iter().filter(|row| row["id"] == "miner_luck").count(),
            2
        );
        assert_ne!(rows[0]["title"], rows[0]["id"]);
    }

    #[test]
    fn pandora_override_selects_exactly_one_duplicate() {
        let xml = r#"<root><miner_luck weight="2"></miner_luck><miner_luck weight="3"></miner_luck><other weight="4"></other></root>"#;
        for (key, expected) in [
            ("miner_luck", ["1", "0", "0"]),
            ("miner_luck#2", ["0", "1", "0"]),
        ] {
            let (rewritten, _) = rewrite(xml, key).unwrap();
            let doc = roxmltree::Document::parse(&rewritten).unwrap();
            let weights: Vec<_> = doc
                .root_element()
                .children()
                .filter(|node| node.is_element())
                .map(|node| node.attribute("weight").unwrap())
                .collect();
            assert_eq!(weights, expected);
        }
        assert!(rewrite(xml, "miner_luck#3").is_err());
    }

    #[test]
    fn tech_trees_strip_layout_markers_before_parsing_ids() {
        let nodes = parse_tech_text("level:2|basic_timber_works,ladder;<>|advanced_iron_works,smithy\n<level:3|basic_illuminating,torch");
        assert_eq!(nodes.len(), 3);
        assert_eq!(nodes[0].id, "basic_timber_works");
        assert_eq!(nodes[0].level, Some(2));
        assert_eq!(nodes[1].id, "advanced_iron_works");
        assert_eq!(nodes[2].id, "basic_illuminating");
        assert_eq!(nodes[2].level, Some(3));
        let trees = embedded_catalogs()["tech_trees"].as_object().unwrap();
        assert_eq!(trees.len(), 6);
        for (name, text) in trees {
            let parsed = parse_tech_text(text.as_str().unwrap());
            assert!(!parsed.is_empty(), "{name}");
            assert!(
                parsed
                    .iter()
                    .all(|node| node.id.as_bytes()[0].is_ascii_alphabetic()),
                "{name}"
            );
        }
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn hex_decode(text: &str) -> Result<Vec<u8>, String> {
    if !text.is_ascii() || text.len() % 2 != 0 {
        return Err("十六进制备份长度无效".into());
    }
    (0..text.len())
        .step_by(2)
        .map(|index| {
            u8::from_str_radix(&text[index..index + 2], 16)
                .map_err(|_| "十六进制备份内容无效".to_string())
        })
        .collect()
}

fn pandora_journal_path() -> Result<std::path::PathBuf, String> {
    Ok(config_path()
        .ok_or("找不到 LOCALAPPDATA")?
        .with_file_name("pandora_override_v1.json"))
}

fn pandora_file_lock() -> &'static std::sync::Mutex<()> {
    static LOCK: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    LOCK.get_or_init(|| std::sync::Mutex::new(()))
}

#[tauri::command(async, rename_all = "snake_case")]
fn get_pandora_override_status() -> serde_json::Value {
    let Ok(_guard) = pandora_file_lock().lock() else {
        return serde_json::json!({"ok": false, "error": "潘多拉文件操作锁不可用"});
    };
    let config = match read_config_for_write() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let journal = match pandora_journal_path() {
        Ok(path) => path,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    if config
        .get("pandora_override")
        .is_some_and(|value| !value.as_object().is_some_and(|object| object.is_empty()))
    {
        return serde_json::json!({"ok": true, "state": if journal.exists() { "conflict" } else { "legacy" }});
    }
    if config.get("pandora_override").is_some() {
        return serde_json::json!({"ok": true, "state": "stale"});
    }
    match pandora_file::inspect(&journal) {
        Ok((state, key)) => serde_json::json!({"ok": true, "state": state, "target_key": key}),
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

#[tauri::command(async, rename_all = "snake_case")]
fn force_pandora_event(
    event_key: String,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
    expected_round: Option<pandora_timer::runtime::Countdown>,
) -> serde_json::Value {
    let Ok(_guard) = pandora_file_lock().lock() else {
        return serde_json::json!({"ok": false, "error": "潘多拉文件操作锁不可用"});
    };
    // Validate the snapshot before touching the local configuration or
    // attaching to the process.  The queue path uses the same contract, so a
    // direct call cannot bypass the event-session boundary.
    if let Err(error) = portal_director::validate_event_request_session(
        expected_pid,
        expected_world_session.as_deref(),
    ) {
        return serde_json::json!({"ok": false, "error": error});
    }
    let config = match read_config_for_write() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    if let Some(legacy) = config.get("pandora_override") {
        if legacy.as_object().is_some_and(|object| object.is_empty()) {
            let mut clean = config.clone();
            let Some(object) = clean.as_object_mut() else {
                return serde_json::json!({"ok": false, "error": "配置格式异常，无法清理旧版潘多拉标记"});
            };
            object.remove("pandora_override");
            if let Err(error) = write_config(&clean) {
                return serde_json::json!({"ok": false, "error": error});
            }
        } else {
            return serde_json::json!({"ok": false, "error": "旧版潘多拉备份仍在，请先恢复"});
        }
    }
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(process) => process,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("请先进入游戏地图：{error}")})
        }
    };
    if !ctw_memory::supports_steam_write(process.read_only_build()) {
        return serde_json::json!({
            "ok": false,
            "read_only": true,
            "error": "当前游戏版本仅支持读取潘多拉事件"
        });
    }
    if expected_pid.is_some_and(|expected| expected != process.pid) {
        return serde_json::json!({"ok": false, "error": "游戏进程已变化，请刷新潘多拉状态"});
    }
    let actual_world_session = world_session::source(&mut process);
    if expected_world_session.is_some() && actual_world_session != expected_world_session {
        return serde_json::json!({"ok": false, "error": "当前世界已变化，请刷新潘多拉状态"});
    }
    if let Err(error) = ensure_pandora_layout(&mut process) {
        return serde_json::json!({"ok": false, "error": error});
    }
    let build = process.read_only_build();
    let current_build = pandora_timer::runtime::immediate(build);
    let registered = if build == Some(ctw_memory::STEAM_27594712) {
        match pandora_timer::runtime::capture(&mut process, expected_world_session.as_deref()) {
            Ok(frame) => {
                if let Err(error) = frame.check_selection(expected_round) {
                    return serde_json::json!({"ok":false,"error":error,"state":frame.phase(),"changed":false});
                }
                Some(frame)
            }
            Err(error) => return serde_json::json!({"ok":false,"error":error}),
        }
    } else {
        let (spawner_vtable, chest_vtable) =
            match pandora_timer::runtime::tables(process.base, build) {
                Ok(tables) => tables,
                Err(error) => return serde_json::json!({"ok":false,"error":error}),
            };
        let spawners =
            pandora_timer::candidates(&process, &process.scan_u32(spawner_vtable), spawner_vtable);
        if spawners.len() != 1 {
            return serde_json::json!({"ok":false,"error":"未能唯一确认当前地图的潘多拉生成器，未修改文件"});
        }
        if !pandora_timer::chests(&process, &process.scan_u32(chest_vtable), chest_vtable)
            .is_empty()
        {
            return serde_json::json!({"ok":false,"error":"地图中已有潘多拉盒子，当前事件已经确定，请先开盒"});
        }
        if pandora_timer::inspect(&process, spawners[0].0, spawner_vtable).is_none()
            || world_session::source(&mut process) != actual_world_session
        {
            return serde_json::json!({"ok":false,"error":"扫描期间生成器已失效，未修改文件"});
        }
        None
    };
    let Some(exe) = process.image_path() else {
        return serde_json::json!({"ok": false, "error": "无法确定当前游戏的安装目录"});
    };
    let Some(root) = std::path::Path::new(&exe).parent() else {
        return serde_json::json!({"ok": false, "error": "无法确定当前游戏的安装目录"});
    };
    let path = root.join("data").join("pandora_events.xml");
    let target = event_key.trim();
    if target.is_empty() {
        return serde_json::json!({"ok": false, "error": "请选择有效的潘多拉事件"});
    }
    let journal = match pandora_journal_path() {
        Ok(path) => path,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let preset = pandora_file::apply_checked(&path, &journal, target, || {
        if let Some(previous) = registered {
            let frame =
                pandora_timer::runtime::capture(&mut process, expected_world_session.as_deref())?;
            previous.confirm_countdown(&frame)?;
        } else if world_session::source(&mut process) != actual_world_session {
            return Err("世界已切换，未提交事件".into());
        }
        Ok(())
    });
    match preset {
        Ok(changed) => {
            serde_json::json!({"ok": true, "target_key": target, "changed": changed,
                "pid":process.pid,"world_session":actual_world_session,"restart_required": !current_build,
                "generator_serial":expected_round.map(|snapshot|snapshot.generator),
                "message": if current_build { "已备份并设置下次事件。下一个盒子生成时使用，恢复随机前持续有效" } else { "已保存备份并写入潘多拉事件预设；重启游戏后生效" }})
        }
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

#[tauri::command(async, rename_all = "snake_case")]
fn restore_pandora_events() -> serde_json::Value {
    let Ok(_guard) = pandora_file_lock().lock() else {
        return serde_json::json!({"ok": false, "error": "潘多拉文件操作锁不可用"});
    };
    let config = match read_config_for_write() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let journal = match pandora_journal_path() {
        Ok(path) => path,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let live_current = ctw_memory::LiveProcess::attach(GAME_EXE)
        .ok()
        .is_some_and(|process| pandora_timer::runtime::immediate(process.read_only_build()));
    if let Some(state) = config.get("pandora_override") {
        if state.as_object().is_some_and(|object| object.is_empty()) {
            let mut next = config.clone();
            let Some(object) = next.as_object_mut() else {
                return serde_json::json!({"ok": false, "error": "配置格式异常，未清理旧版潘多拉标记"});
            };
            object.remove("pandora_override");
            return match write_config(&next) {
                Ok(()) => {
                    serde_json::json!({"ok": true, "count": 0, "restart_required": false, "message": "已清理空的旧版潘多拉标记"})
                }
                Err(error) => serde_json::json!({"ok": false, "error": error}),
            };
        }
        if journal.exists() {
            return serde_json::json!({"ok": false, "error": "同时存在新旧恢复记录，请先核对，未修改游戏文件"});
        }
        if let Err(error) = pandora_file::restore_legacy(state) {
            return serde_json::json!({"ok": false, "error": error});
        }
        let mut next = match read_config_for_write() {
            Ok(value) => value,
            Err(error) => {
                return serde_json::json!({"ok": false, "error": format!("文件已恢复，但配置未清理：{error}")})
            }
        };
        if next.get("pandora_override") != Some(state) {
            return serde_json::json!({"ok": false, "error": "文件已恢复，但旧版备份状态发生变化，未清理配置"});
        }
        let Some(object) = next.as_object_mut() else {
            return serde_json::json!({"ok": false, "error": "文件已恢复，但配置格式异常"});
        };
        object.remove("pandora_override");
        return match write_config(&next) {
            Ok(()) => {
                serde_json::json!({"ok": true, "count": 1, "restart_required": !live_current,
                    "message": if live_current { "已恢复旧版潘多拉备份，当前游戏继续使用后续自然事件" } else { "已恢复旧版潘多拉备份，重启游戏后生效" }})
            }
            Err(error) => {
                serde_json::json!({"ok": false, "error": format!("文件已恢复，但配置未清理：{error}")})
            }
        };
    }
    match pandora_file::restore(&journal) {
        Ok(restored) => {
            serde_json::json!({"ok": true, "count": usize::from(restored),
                "restart_required": restored && !live_current,
                "message": if restored && live_current { "已恢复潘多拉文件，当前版本后续事件继续按游戏文件读取" } else if restored { "已恢复潘多拉文件，重启游戏后生效" } else { "没有待恢复的预设" }})
        }
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

/// 科技节点的中文标题表：`lang/tech_locale.csv`，第 11 列是中文。
///
/// 优先使用内嵌科技翻译，本地文件可补充和覆盖条目。
fn locale_titles(file_name: &str) -> std::collections::HashMap<String, String> {
    locale_titles_in(find_game_directory().as_deref(), file_name)
}

fn locale_titles_in(
    root: Option<&std::path::Path>,
    file_name: &str,
) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    if file_name.eq_ignore_ascii_case("tech_locale.csv") {
        if let Some(titles) = embedded_catalogs()
            .get("tech_titles")
            .and_then(serde_json::Value::as_object)
        {
            out.extend(titles.iter().filter_map(|(key, value)| {
                value.as_str().map(|title| (key.clone(), title.to_string()))
            }));
        }
    }
    let Some(root) = root else {
        return out;
    };
    out.extend(read_locale_file(&root.join("lang").join(file_name)));
    out
}

fn read_locale_file(path: &std::path::Path) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    let Ok(raw) = std::fs::read(path) else {
        return out;
    };
    let text = String::from_utf8_lossy(&raw);
    for (index, line) in text.replace('\r', "").split('\n').enumerate() {
        if index == 0 || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split(';').collect();
        if cols.len() < 3 {
            continue;
        }
        let key = cols[0].trim().to_lowercase();
        if key.is_empty() {
            continue;
        }
        let chinese = cols.get(10).map(|value| value.trim()).unwrap_or("");
        let english = cols.get(2).map(|value| value.trim()).unwrap_or("");
        let title = if !chinese.is_empty() {
            chinese
        } else if !english.is_empty() {
            english
        } else {
            continue;
        };
        out.insert(key, title.to_string());
    }
    out
}

// ── F052 红门导演方案（纯配置文件，不碰游戏内存）──────────────────────
//
// 原实现把方案存在 config 的 `portal_director_presets` 里，
// 导出/导入用 `config/portal_director_presets.export.json`。

/// 校验并规范化一个场景方案（照原实现 `_clean_portal_director_plan`）。
fn clean_portal_director_plan(value: &serde_json::Value) -> Result<serde_json::Value, String> {
    let Some(object) = value.as_object() else {
        return Err("场景方案无效".to_string());
    };
    let duration = object
        .get("duration")
        .and_then(|value| value.as_f64())
        .unwrap_or(60.0);
    if !duration.is_finite() || !(1.0..=3600.0).contains(&duration) {
        return Err("存在时间范围为 1～3600 秒".to_string());
    }
    let Some(raw_points) = object.get("points").and_then(|value| value.as_array()) else {
        return Err("场景需包含 1～20 个坐标".to_string());
    };
    if raw_points.is_empty() || raw_points.len() > 20 {
        return Err("场景需包含 1～20 个坐标".to_string());
    }
    let mut points: Vec<(i64, i64)> = Vec::new();
    for (index, raw) in raw_points.iter().enumerate() {
        let Some(pair) = raw.as_array() else {
            return Err(format!("第 {} 个坐标无效", index + 1));
        };
        let (Some(col), Some(row)) = (
            pair.first().and_then(|value| value.as_i64()),
            pair.get(1).and_then(|value| value.as_i64()),
        ) else {
            return Err(format!("第 {} 个坐标无效", index + 1));
        };
        if col < 0 || row < 0 {
            return Err(format!("第 {} 个坐标不能为负数", index + 1));
        }
        points.push((col, row));
    }
    let unique: std::collections::HashSet<(i64, i64)> = points.iter().copied().collect();
    if unique.len() != points.len() {
        return Err("场景中存在重复坐标".to_string());
    }
    let strategy = object
        .get("strategy")
        .and_then(|value| value.as_str())
        .filter(|text| !text.is_empty())
        .unwrap_or("指定坐标");
    let strategy: String = strategy.chars().take(40).collect();
    let options = match object.get("options") {
        Some(serde_json::Value::Object(map)) => serde_json::Value::Object(map.clone()),
        _ => serde_json::json!({}),
    };
    Ok(serde_json::json!({
        "strategy": strategy,
        "duration": duration,
        "points": points
            .iter()
            .map(|(col, row)| serde_json::json!([col, row]))
            .collect::<Vec<_>>(),
        "options": options,
    }))
}

fn portal_presets_from_config() -> serde_json::Map<String, serde_json::Value> {
    let config = read_config();
    let mut out = serde_json::Map::new();
    if let Some(map) = config
        .get("portal_director_presets")
        .and_then(|value| value.as_object())
    {
        for (name, value) in map {
            if let Ok(clean) = clean_portal_director_plan(value) {
                out.insert(name.clone(), clean);
            }
        }
    }
    out
}

/// `get_portal_director_presets` —— 已保存的红门场景方案。
#[tauri::command(async)]
fn get_portal_director_presets() -> serde_json::Value {
    let presets = portal_presets_from_config();
    serde_json::json!({"ok": true, "count": presets.len(), "presets": presets})
}

/// `save_portal_director_preset` —— 保存一个场景方案。
#[tauri::command(rename_all = "snake_case")]
fn save_portal_director_preset(name: String, plan: serde_json::Value) -> serde_json::Value {
    let title = name.trim().to_string();
    if title.is_empty() || title.chars().count() > 40 {
        return serde_json::json!({"ok": false, "error": "预设名称需为 1 到 40 个字符"});
    }
    let clean = match clean_portal_director_plan(&plan) {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let mut config = match read_config_for_write() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let Some(object) = config.as_object_mut() else {
        return serde_json::json!({"ok": false, "error": "配置格式异常"});
    };
    let entry = object
        .entry("portal_director_presets")
        .or_insert_with(|| serde_json::json!({}));
    if !entry.is_object() {
        *entry = serde_json::json!({});
    }
    if let Some(map) = entry.as_object_mut() {
        map.insert(title.clone(), clean.clone());
    }
    if let Err(error) = write_config(&config) {
        return serde_json::json!({"ok": false, "error": format!("无法保存红门场景预设: {error}")});
    }
    serde_json::json!({"ok": true, "name": title, "plan": clean})
}

// JSON round-trips through the WebView turn integral seconds (60.0) into 60.
// Normalize both sides, keeping the complete point sequence and plan options.
fn check_portal_preset_removal(
    stored: &serde_json::Value, expected: &serde_json::Value,
) -> Result<(), String> {
    if !expected["duration"].is_number() || !expected["strategy"].is_string()
        || !expected["options"].is_object()
        || clean_portal_director_plan(stored)? != clean_portal_director_plan(expected)? {
        return Err("此方案已变化，请刷新并重新选择".into());
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn saved_portal_points_accept_integer_seconds_but_never_a_different_plan() {
    let mut draft = serde_json::json!({"strategy":"手动选点","points":[[18, 20]],"duration":60,"options":{}});
    let saved = clean_portal_director_plan(&draft).unwrap();
    check_portal_preset_removal(&saved, &draft).unwrap();
    draft["points"][0][0] = serde_json::json!(19);
    assert!(check_portal_preset_removal(&saved, &draft).is_err());
    draft["points"][0][0] = serde_json::json!(18);
    draft["duration"] = serde_json::json!(60.5);
    assert!(check_portal_preset_removal(&saved, &draft).is_err());
    draft.as_object_mut().unwrap().remove("duration");
    assert!(check_portal_preset_removal(&saved, &draft).is_err());
}

#[tauri::command(async, rename_all = "snake_case")]
fn remove_portal_director_preset(name: String, expected: serde_json::Value) -> serde_json::Value {
    let run = || -> Result<(), String> {
        let mut config = read_config_for_write()?;
        let presets = config.get_mut("portal_director_presets")
            .and_then(serde_json::Value::as_object_mut).ok_or("请重新读取落点方案")?;
        let stored = presets.get(&name).ok_or("此方案已删除，请刷新")?;
        if name.trim().is_empty() { return Err("请选择要删除的方案".into()); }
        check_portal_preset_removal(stored, &expected)?;
        presets.remove(&name);
        write_config(&config)
    };
    match run() {
        Ok(()) => serde_json::json!({"ok":true,"removed":name}),
        Err(error) => serde_json::json!({"ok":false,"error":error}),
    }
}

/// `rename_portal_director_preset` —— 重命名。
#[tauri::command(rename_all = "snake_case")]
fn rename_portal_director_preset(old_name: String, new_name: String) -> serde_json::Value {
    let old_name = old_name.trim().to_string();
    let new_name = new_name.trim().to_string();
    if old_name.is_empty() || new_name.is_empty() || new_name.chars().count() > 40 {
        return serde_json::json!({"ok": false, "error": "请输入有效的新预设名称"});
    }
    let mut config = match read_config_for_write() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let Some(object) = config.as_object_mut() else {
        return serde_json::json!({"ok": false, "error": "配置格式异常"});
    };
    let Some(map) = object
        .get_mut("portal_director_presets")
        .and_then(|value| value.as_object_mut())
    else {
        return serde_json::json!({"ok": false, "error": "未找到红门场景预设"});
    };
    if !map.contains_key(&old_name) {
        return serde_json::json!({"ok": false, "error": "未找到红门场景预设"});
    }
    if new_name != old_name && map.contains_key(&new_name) {
        return serde_json::json!({"ok": false, "error": "已有同名红门场景预设"});
    }
    if let Some(plan) = map.remove(&old_name) {
        map.insert(new_name.clone(), plan);
    }
    if let Err(error) = write_config(&config) {
        return serde_json::json!({"ok": false, "error": format!("保存失败: {error}")});
    }
    serde_json::json!({"ok": true, "name": new_name})
}

/// `copy_portal_director_preset` —— 复制一个方案到新名字。
#[tauri::command(rename_all = "snake_case")]
fn copy_portal_director_preset(source_name: String, new_name: String) -> serde_json::Value {
    let presets = portal_presets_from_config();
    let Some(plan) = presets.get(source_name.trim()) else {
        return serde_json::json!({"ok": false, "error": "未找到要复制的红门场景预设"});
    };
    let plan = plan.clone();
    save_portal_director_preset(new_name, plan)
}

/// `export_portal_director_presets` —— 导出到 config 目录下的交换文件。
#[tauri::command]
fn export_portal_director_presets() -> serde_json::Value {
    let Some(path) = config_path() else {
        return serde_json::json!({"ok": false, "error": "找不到配置目录"});
    };
    let Some(dir) = path.parent() else {
        return serde_json::json!({"ok": false, "error": "配置目录无效"});
    };
    if let Err(error) = std::fs::create_dir_all(dir) {
        return serde_json::json!({"ok": false, "error": format!("创建目录失败: {error}")});
    }
    let target = dir.join("portal_director_presets.export.json");
    let presets = portal_presets_from_config();
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(presets))
        .unwrap_or_else(|_| "{}".to_string());
    if let Err(error) = std::fs::write(&target, text) {
        return serde_json::json!({"ok": false, "error": format!("导出失败: {error}")});
    }
    serde_json::json!({
        "ok": true,
        "file": target.display().to_string(),
        "note": "导出文件只是交换用；运行期状态仍以 user_data.json 为准"
    })
}

/// `import_portal_director_presets` —— 从交换文件导入（合并）。
#[tauri::command]
fn import_portal_director_presets() -> serde_json::Value {
    let Some(path) = config_path() else {
        return serde_json::json!({"ok": false, "error": "找不到配置目录"});
    };
    let Some(dir) = path.parent() else {
        return serde_json::json!({"ok": false, "error": "配置目录无效"});
    };
    let target = dir.join("portal_director_presets.export.json");
    let Ok(raw) = std::fs::read_to_string(&target) else {
        return serde_json::json!({
            "ok": false,
            "error": format!("读不到导入文件：{}", target.display())
        });
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return serde_json::json!({"ok": false, "error": "导入文件格式无效"});
    };
    let Some(map) = value.as_object() else {
        return serde_json::json!({"ok": false, "error": "导入文件格式无效"});
    };
    let mut clean = serde_json::Map::new();
    for (name, plan) in map {
        let title = name.trim();
        if title.is_empty() || title.chars().count() > 40 {
            continue;
        }
        if let Ok(checked) = clean_portal_director_plan(plan) {
            clean.insert(title.to_string(), checked);
        }
    }
    if clean.is_empty() {
        return serde_json::json!({"ok": false, "error": "导入文件中没有有效红门场景预设"});
    }
    let imported = clean.len();
    let mut config = match read_config_for_write() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let Some(object) = config.as_object_mut() else {
        return serde_json::json!({"ok": false, "error": "配置格式异常"});
    };
    let entry = object
        .entry("portal_director_presets")
        .or_insert_with(|| serde_json::json!({}));
    if !entry.is_object() {
        *entry = serde_json::json!({});
    }
    if let Some(existing) = entry.as_object_mut() {
        for (name, plan) in clean {
            existing.insert(name, plan);
        }
    }
    if let Err(error) = write_config(&config) {
        return serde_json::json!({"ok": false, "error": format!("保存失败: {error}")});
    }
    serde_json::json!({"ok": true, "imported": imported})
}

/// `resolve_personal_skill_nodes` —— 只读：解析 14 个技能定义节点。
///
/// 这是增删技能槽的前置条件。原实现要求 14 个节点逐个读回 id 全部匹配，
/// 这里同样：全对才返回 `ok`，否则如实说找不到，绝不返回猜的地址。
#[tauri::command]
fn resolve_personal_skill_nodes() -> serde_json::Value {
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("附加失败: {error}")});
        }
    };
    let base = process.base;
    let mut game = ctw_game::Game::new(&mut process, base);
    match psk_resolve_nodes(&mut game) {
        Ok(nodes) => serde_json::json!({
            "ok": true,
            "count": nodes.len(),
            "nodes": nodes
                .iter()
                .map(|(id, address)| serde_json::json!({
                    "id": id,
                    "node": format!("0x{address:X}")
                }))
                .collect::<Vec<_>>(),
            "note": "14 个节点逐个读回定义 id 全部匹配才返回",
        }),
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

/// patch 机制的完整性演练。
///
/// 分两段，都不改游戏指令：
/// ① 对 `.text` 页试 `VirtualProtectEx`，拿到写权限后**立刻还原**，只读不写；
/// ② 在自己分配的 cave 里做「写入 → 改字节 → 读回 → 还原 → 读回」完整循环。
///
/// 为什么不在真实挂载点上演练：那些位置游戏每帧都在跑，
/// 哪怕几微秒的空窗也可能让游戏跳到 Invalid 地址崩掉。
/// 真正的安装要配合 trampoline（cave 里放原指令 + 跳回），
/// 那是调度器阶段的事。
#[tauri::command]
fn probe_code_patch() -> serde_json::Value {
    const SITE_RVA: u32 = 0x5B6AE5; // position: 8B 08 8B 40 04
    const ORIGINAL: &[u8] = &[0x8B, 0x08, 0x8B, 0x40, 0x04];
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "stage": "attach", "error": format!("{error}")});
        }
    };
    let base = process.base;
    let site = base.wrapping_add(SITE_RVA);
    // ① 原始字节核对
    let before = match process.read_bytes(site, ORIGINAL.len()) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "stage": "read_site", "error": format!("{error}")});
        }
    };
    let site_matches = before.as_slice() == ORIGINAL;
    // ② 试拿 .text 写权限（RWX = 0x40），立刻还原
    let old_protect = match process.protect(site, ORIGINAL.len(), 0x40) {
        Ok(value) => Some(value),
        Err(_) => None,
    };
    let still_readable = process.read_bytes(site, ORIGINAL.len()).is_ok();
    let restored = match old_protect {
        Some(old) => process.protect(site, ORIGINAL.len(), old).is_ok(),
        None => false,
    };
    // ③ 在 cave 里演练 patch / restore
    let cave = process.allocate_executable(64).ok();
    let mut drill = serde_json::json!({"skipped": true});
    if let Some(address) = cave {
        let wrote = process.write_bytes(address, ORIGINAL).is_ok();
        let patched_ok = process
            .write_bytes(address, &[0xE9, 0x00, 0x00, 0x00, 0x00])
            .is_ok();
        let patched = process
            .read_bytes(address, ORIGINAL.len())
            .map(|bytes| bytes[0] == 0xE9)
            .unwrap_or(false);
        let back_ok = process.write_bytes(address, ORIGINAL).is_ok();
        let back = process
            .read_bytes(address, ORIGINAL.len())
            .map(|bytes| bytes.as_slice() == ORIGINAL)
            .unwrap_or(false);
        let freed = process.free(address).is_ok();
        drill = serde_json::json!({
            "address": format!("0x{address:X}"),
            "wrote": wrote,
            "patched": patched_ok && patched,
            "restored": back_ok && back,
            "freed": freed,
        });
    }
    let ok = site_matches
        && old_protect.is_some()
        && still_readable
        && restored
        && drill
            .get("patched")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        && drill
            .get("restored")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
    serde_json::json!({
        "ok": ok,
        "site": format!("0x{site:X}"),
        "site_matches": site_matches,
        "protect_acquired": old_protect.is_some(),
        "protect_restored": restored,
        "still_readable": still_readable,
        "drill": drill,
        "note": "游戏指令未改动；patch/还原在自分配的 cave 内演练",
    })
}

/// 构造一个真正的 trampoline，但**不安装**到游戏代码上。
///
/// 以 `position` 挂载点为例（5 字节 `8B 08 8B 40 04`，无控制流指令）：
///
/// ```text
///   site S:   E9 rel32            ; rel32 = C - (S + 5)   ← 安装时才写
///   cave   C: 8B 08               ; 原指令 1
///             8B 40 04            ; 原指令 2
///              E9 rel322          ; rel32 = (S + 5) - (C + 10)
/// ```
///
/// 这里只把 trampoline 写进 cave 并读回校验，site 上一个字节都不改。
#[tauri::command]
fn build_trampoline() -> serde_json::Value {
    const SITE_RVA: u32 = 0x5B6AE5;
    const ORIGINAL: &[u8] = &[0x8B, 0x08, 0x8B, 0x40, 0x04];
    let process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "stage": "attach", "error": format!("{error}")});
        }
    };
    let base = process.base;
    let site = base.wrapping_add(SITE_RVA);
    let original = match process.read_bytes(site, ORIGINAL.len()) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "stage": "read_site", "error": format!("{error}")});
        }
    };
    if original.as_slice() != ORIGINAL {
        return serde_json::json!({
            "ok": false,
            "stage": "verify",
            "error": "挂载点字节和已验证版本不一致，拒绝构造",
        });
    }
    let mut process = process;
    let cave = match process.allocate_executable(64) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "stage": "allocate", "error": format!("{error}")});
        }
    };
    // rel32 以「跳转指令的下一条」为基准
    let site_next = site.wrapping_add(ORIGINAL.len() as u32);
    let jump_to_cave: i32 = (cave as i64 - site_next as i64) as i32;
    let cave_next = cave.wrapping_add(ORIGINAL.len() as u32).wrapping_add(5);
    let jump_back: i32 = (site_next as i64 - cave_next as i64) as i32;
    let mut trampoline: Vec<u8> = Vec::with_capacity(10);
    trampoline.extend_from_slice(ORIGINAL);
    trampoline.push(0xE9);
    trampoline.extend_from_slice(&jump_back.to_le_bytes());
    let wrote = process.write_bytes(cave, &trampoline).is_ok();
    let readback = process
        .read_bytes(cave, trampoline.len())
        .unwrap_or_default();
    let bytes_match = readback.as_slice() == trampoline.as_slice();
    let freed = process.free(cave).is_ok();
    serde_json::json!({
        "ok": wrote && bytes_match,
        "site": format!("0x{site:X}"),
        "cave": format!("0x{cave:X}"),
        "jump_to_cave_rel32": jump_to_cave,
        "jump_back_rel32": jump_back,
        "trampoline_hex": trampoline.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" "),
        "readback_hex": readback.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" "),
        "bytes_match": bytes_match,
        "freed": freed,
        "installed": false,
        "note": "trampoline 已构造并读回校验；游戏代码未改动",
    })
}

fn is_save_file(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let base = name.strip_suffix(".bak").unwrap_or(&name);
    base == "info"
        || base
            .strip_prefix("game")
            .and_then(|s| s.strip_suffix(".sav"))
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as i64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// `20261117T161230Z` —— 和原实现的目录命名一致（UTC）。
fn format_utc_compact(ms: u64) -> String {
    let secs = ms / 1000;
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

fn save_backup_root() -> Option<std::path::PathBuf> {
    let base = std::env::var("LOCALAPPDATA").ok()?;
    Some(
        std::path::PathBuf::from(base)
            .join("CraftWorldModifier")
            .join("save_backups"),
    )
}

/// ── 存档目录（F064 的读取部分）─────────────────────────────────────────
///
/// 原实现先找 Steam userdata 的云镜像，再退回用户目录。这台机器上存档实际在
/// `%APPDATA%\dekovir\CraftTheWorld\saves`，两条路径都试。
fn save_roots() -> Vec<std::path::PathBuf> {
    #[cfg(test)]
    if let Some(roots) = test_saves::current() {
        return roots;
    }
    #[cfg(all(test, windows))]
    if let Some(roots) = desktop_read_test::ISOLATED_SAVES.get() {
        return roots.clone();
    }
    let mut roots: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        roots.push(
            std::path::PathBuf::from(appdata)
                .join("dekovir")
                .join("CraftTheWorld")
                .join("saves"),
        );
    }
    // Steam 云镜像：userdata/<账号>/248390/ac/WinAppDataRoaming/dekovir/CraftTheWorld/saves
    for steam in local_data::steam_clients() {
        let userdata = steam.join("userdata");
        let Ok(accounts) = std::fs::read_dir(&userdata) else {
            continue;
        };
        for account in accounts.flatten() {
            let folder = account
                .path()
                .join("248390")
                .join("ac")
                .join("WinAppDataRoaming")
                .join("dekovir")
                .join("CraftTheWorld")
                .join("saves");
            if folder.is_dir()
                && !roots
                    .iter()
                    .any(|other| local_data::same_directory(other, &folder))
            {
                roots.push(folder);
            }
        }
    }
    roots
}

/// 从 `info` 里抽出可打印字符串：第一个是难度，其余是模组 / DLC 标识。
fn save_info_strings(path: &std::path::Path) -> Vec<String> {
    let Ok(bytes) = std::fs::read(path) else {
        return Vec::new();
    };
    // info 头部是二进制，直接抽可打印串会混进 `w5G`、`rP7G` 这类噪声。
    // 真正的字段都是「小写字母 + 下划线」的标识符（usual_medium / small /
    // checkmate / dlc_invasion …），按这个形状过滤才稳。
    fn looks_like_identifier(text: &str) -> bool {
        text.len() >= 4
            && text.starts_with(|c: char| c.is_ascii_lowercase())
            && text.chars().all(|c| c.is_ascii_lowercase() || c == '_')
    }
    let mut rows: Vec<String> = Vec::new();
    let mut current = String::new();
    for byte in bytes {
        if byte.is_ascii_graphic() {
            current.push(byte as char);
        } else {
            if looks_like_identifier(&current) {
                rows.push(current.clone());
            }
            current.clear();
        }
    }
    if looks_like_identifier(&current) {
        rows.push(current);
    }
    rows
}

fn file_modified_ms(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|value| value.as_millis() as u64)
        .unwrap_or(0)
}

/// 游戏是否在跑 —— 存档写操作都要求它退出。
fn game_is_running() -> Result<bool, String> {
    ctw_memory::live::checked_pid(GAME_EXE)
        .map(|pid| pid.is_some())
        .map_err(|e| format!("无法确认游戏是否已退出：{e}"))
}

/// `open_save_slot_folder` —— 在资源管理器里打开某个存档槽位目录。
#[tauri::command(rename_all = "snake_case")]
fn open_save_slot_folder(slot: String, profile: Option<String>) -> serde_json::Value {
    let folder = match save_snapshots::folder(&slot, profile.as_deref()) {
        Ok(folder) => folder,
        Err(error) => return serde_json::json!({"ok":false,"error":error}),
    };
    match std::process::Command::new("explorer").arg(&folder).spawn() {
        Ok(_) => serde_json::json!({
            "ok": true,
            "slot": slot,
            "path": folder.display().to_string()
        }),
        Err(error) => serde_json::json!({
            "ok": false,
            "path": folder.display().to_string(),
            "error": format!("打不开资源管理器: {error}")
        }),
    }
}

/// `get_save_manager_catalog` 的读取部分：列出槽位、文件与元数据。
#[tauri::command(async)]
fn get_save_manager_catalog() -> serde_json::Value {
    let mut slots: Vec<serde_json::Value> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for root in save_roots() {
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if !save_snapshots::valid_slot(&name) {
                continue;
            }
            let key = format!("{}|{}", root.display(), name);
            if !seen.insert(key) {
                continue;
            }
            let mut files: Vec<serde_json::Value> = Vec::new();
            let mut total: u64 = 0;
            let mut modified: u64 = 0;
            if let Ok(children) = std::fs::read_dir(&path) {
                for child in children.flatten() {
                    let Ok(meta) = child.metadata() else { continue };
                    if !meta.is_file() {
                        continue;
                    }
                    let size = meta.len();
                    let at = file_modified_ms(&meta);
                    total += size;
                    modified = modified.max(at);
                    files.push(serde_json::json!({
                        "name": child.file_name().to_string_lossy(),
                        "size": size,
                        "modified_ms": at
                    }));
                }
            }
            // 空槽位直接忽略，和原实现一致
            if files.is_empty() {
                continue;
            }
            files.sort_by(|left, right| {
                left["name"]
                    .as_str()
                    .unwrap_or("")
                    .cmp(right["name"].as_str().unwrap_or(""))
            });
            let info = save_info_strings(&path.join("info"));
            let difficulty = info.first().cloned();
            let mods: Vec<String> = info.iter().skip(1).cloned().collect();
            slots.push(serde_json::json!({
                "slot": name,
                "pin_key": map_pins::slot_key(&path),
                "folder": path.display().to_string(),
                "profile": root.display().to_string(),
                "files": files,
                "total_bytes": total,
                "modified_ms": modified,
                "difficulty": difficulty,
                "mods": mods
            }));
        }
    }
    slots.sort_by_key(|row| {
        row["slot"]
            .as_str()
            .and_then(|name| name[4..].parse::<u32>().ok())
            .unwrap_or(u32::MAX)
    });
    let recent = slots
        .iter()
        .max_by_key(|row| row["modified_ms"].as_u64().unwrap_or(0));
    let current = recent.and_then(|row| row["slot"].as_str());
    let current_profile = recent.and_then(|row| row["profile"].as_str());
    serde_json::json!({
        "ok": true,
        "slots": slots,
        "current": current,
        "current_profile": current_profile,
        "game_running": game_is_running().ok(),
        "roots": save_roots().iter().map(|p| p.display().to_string()).collect::<Vec<_>>()
    })
}

/// ── 操作历史（F067 的核心）─────────────────────────────────────────────
///
/// 每次写入记一条：标题、前后值、时间、以及「撤销/重做要用什么载荷」。
/// 载荷不进前端，只留在进程内；前端拿到的是可显示的快照。
#[derive(Serialize, serde::Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct HistoryEntry {
    id: u64,
    kind: String,
    title: String,
    before: String,
    after: String,
    /// 毫秒时间戳，前端用 `new Date(ms)` 本地化
    at_ms: u64,
    undoable: bool,
    redoable: bool,
    /// 运行时写入需要重进存档复核。`scope` 为 `runtime` 才有意义。
    /// 三个字段默认不出现，避免把不需要复核的操作也标成待复核。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scope: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    verification_state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    review: Option<serde_json::Value>,
    #[serde(skip)]
    target: Option<serde_json::Value>,
}

struct HistoryRecord {
    view: HistoryEntry,
    details: Vec<serde_json::Value>,
    undo: Option<serde_json::Value>,
    redo: Option<serde_json::Value>,
}

static HISTORY: std::sync::OnceLock<std::sync::Mutex<Vec<HistoryRecord>>> =
    std::sync::OnceLock::new();
static HISTORY_NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
static HISTORY_OPERATION_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn history() -> &'static std::sync::Mutex<Vec<HistoryRecord>> {
    HISTORY.get_or_init(|| {
        let rows = history_review::journal::load();
        let next = rows.iter().map(|row| row.view.id).max().unwrap_or(0) + 1;
        HISTORY_NEXT_ID.store(next, std::sync::atomic::Ordering::SeqCst);
        std::sync::Mutex::new(rows)
    })
}

fn next_history_id() -> u64 {
    let _ = history();
    HISTORY_NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_millis() as u64)
        .unwrap_or(0)
}

/// 记一条「需要重进存档复核」的运行时写入。
///
/// 只有真正需要复核的写入才用这个入口；普通写入继续用 `push_history`，
/// 免得把不需要复核的操作也标成待复核。
fn push_history_verifiable(
    kind: &str,
    title: String,
    before: String,
    after: String,
    undo: Option<serde_json::Value>,
    redo: Option<serde_json::Value>,
    target: serde_json::Value,
) {
    let id = next_history_id();
    let (undoable, redoable) = initial_history_availability(undo.is_some());
    let entry = HistoryRecord {
        details: Vec::new(),
        view: HistoryEntry {
            id,
            kind: kind.to_string(),
            title,
            before,
            after,
            at_ms: now_ms(),
            undoable,
            redoable,
            scope: Some("runtime".to_string()),
            review: None,
            verification_state: Some(
                if target.is_null() {
                    "unverified"
                } else {
                    "pending_reentry"
                }
                .to_owned(),
            ),
            target: (!target.is_null()).then_some(target),
        },
        undo,
        redo,
    };
    if let Ok(mut stack) = history().lock() {
        clear_history_redo(&mut stack);
        stack.push(entry);
        while stack.len() > 40 {
            stack.remove(0);
        }
        history_review::journal::save(&stack);
    }
}

/// `confirm_runtime_operation_reentry` —— 重进存档后复核一条运行时写入。
///
/// 这是**只读**确认：重新解析当前值，和操作快照比对后才改审计状态。
/// 不把会话内写入当成已持久化。
#[tauri::command(async, rename_all = "snake_case")]
fn confirm_runtime_operation_reentry(operation_id: u64) -> serde_json::Value {
    let Ok(_operation_lock) = HISTORY_OPERATION_LOCK.lock() else {
        return serde_json::json!({"ok": false, "state": "stale", "error": "历史操作正在退出"});
    };
    let entry = history().lock().ok().and_then(|stack| {
        stack
            .iter()
            .find(|record| record.view.id == operation_id)
            .map(|record| record.view.clone())
    });
    let Some(entry) = entry else {
        return serde_json::json!({"ok": false, "error": "未找到操作记录"});
    };
    let was_undo = match history_review::review_direction(&entry) {
        Ok(undo) => undo,
        Err(error) => return serde_json::json!({"ok":false,"state":"unverified","error":error}),
    };
    let Some(target) = entry.target.as_ref() else {
        return serde_json::json!({"ok": false, "error": "操作记录缺少复核目标"});
    };
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("附加失败: {error}")});
        }
    };
    let same_source = match history_review::journal::same_source(target, process.pid, process.base)
    {
        Ok(same) => same,
        Err(error) => return serde_json::json!({"ok":false,"state":"unverified","error":error}),
    };
    let current_world_session = world_session::source(&mut process);
    if same_source && !dwarf_spawn::reentry::reloaded_in_process(&entry.kind,target,current_world_session.as_deref()) {
        return serde_json::json!({
            "ok": false,
            "state": "awaiting_reentry",
            "error": "检测到仍是操作时的游戏进程；请退出并重新进入存档后再复核"
        });
    }
    if let Err(error) =
        validate_runtime_reentry_identity(target, &entry.kind, current_world_session.as_deref())
    {
        return serde_json::json!({
            "ok": false,
            "state": if error.contains("世界已变化") { "stale" } else { "unverified" },
            "error": error
        });
    }
    let base = process.base;
    let dims = match map_dimensions(&mut process, base) {
        Ok(dims) => dims,
        Err(error) => return serde_json::json!({"ok":false, "state":"unverified","error":error}),
    };
    let (expected, live, matched) = match entry.kind.as_str() {
        "gold" => {
            let expected = match history_review::target_number(&entry, "value", was_undo) {
                Ok(value) => value,
                Err(error) => {
                    return serde_json::json!({"ok":false,"state":"unverified","error":error})
                }
            };
            let base = process.base;
            let image = process.image_path();
            let mut game = ctw_game::Game::new(&mut process, base);
            let Some(live) = game.read_gold(image.as_deref()).map(|value| value as f64) else {
                return serde_json::json!({"ok": false, "error": "读不到当前金币，无法复核"});
            };
            if game.read_money().map(f64::from) != Some(live) {
                return serde_json::json!({"ok":false,"state":"unverified","error":"库存金币与当前余额未能同时确认"});
            }
            (
                serde_json::json!(expected),
                serde_json::json!(live),
                reentry_values_match(live, expected),
            )
        }
        "item" => {
            let expected = match history_review::target_number(&entry, "qty", was_undo) {
                Ok(value) => value,
                Err(error) => {
                    return serde_json::json!({"ok":false,"state":"unverified","error":error})
                }
            };
            let Some(name) = target.get("name_en").and_then(serde_json::Value::as_str) else {
                return serde_json::json!({"ok": false, "error": "物品复核记录缺少物品 ID"});
            };
            let base = process.base;
            let image = process.image_path();
            let mut game = ctw_game::Game::new(&mut process, base);
            let items = match game.read_items(image.as_deref()) {
                Ok(items) => items,
                Err(error) => {
                    return serde_json::json!({"ok": false, "error": format!("读取物品失败：{error}")});
                }
            };
            let live = match history_review::lookup(&history_review::item_index(&items), name) {
                Ok(Some(item)) => f64::from(item.qty),
                Ok(None) => {
                    return serde_json::json!({"ok":false,"error":"本局没有该物品，无法复核"})
                }
                Err(error) => return serde_json::json!({"ok":false,"error":error}),
            };
            (
                serde_json::json!(expected),
                serde_json::json!(live),
                reentry_values_match(live, expected),
            )
        }
        "item_quick" => {
            let base = process.base;
            let image = process.image_path();
            let mut game = ctw_game::Game::new(&mut process, base);
            let items = match game.read_items(image.as_deref()) {
                Ok(items) => items,
                Err(error) => {
                    return serde_json::json!({"ok": false, "error": format!("读取物品失败：{error}")});
                }
            };
            let (matched, expected, live) = match compare_item_batch(target, &items) {
                Ok(value) => value,
                Err(error) => return serde_json::json!({"ok": false, "error": error}),
            };
            (expected, live, matched)
        }
        "item_all" | "item_selection" => {
            let base = process.base;
            let image = process.image_path();
            let mut game = ctw_game::Game::new(&mut process, base);
            let items = match game.read_items(image.as_deref()) {
                Ok(items) => items,
                Err(error) => {
                    return serde_json::json!({"ok": false, "error": format!("读取物品失败：{error}")});
                }
            };
            let (matched, expected, live) =
                match compare_item_batch_with_limit(target, &items, ITEM_BATCH_HISTORY_LIMIT) {
                    Ok(value) => value,
                    Err(error) => return serde_json::json!({"ok": false, "error": error}),
                };
            (expected, live, matched)
        }
        "shop" => {
            let base = process.base;
            let image = process.image_path();
            let mut game = ctw_game::Game::new(&mut process, base);
            let items = match game.read_items(image.as_deref()) {
                Ok(items) => items,
                Err(error) => {
                    return serde_json::json!({"ok": false, "error": format!("读取商品失败：{error}")});
                }
            };
            let (matched, expected, live) = match compare_shop_reentry(target, &items) {
                Ok(value) => value,
                Err(error) => return serde_json::json!({"ok": false, "error": error}),
            };
            (expected, live, matched)
        }
        "dwarf" | "heal" | "backpack" => {
            match dwarf_review::compare_reentry(&mut process, target, was_undo) {
                Ok((matched, expected, live)) => (expected, live, matched),
                Err(error) => {
                    return serde_json::json!({"ok":false,"state":"unverified","error":error})
                }
            }
        }
        "dwarf_training" => match dwarf_training::compare_reentry(&mut process, target) {
            Ok((matched, expected, live)) => (expected, live, matched),
            Err(error) => {
                return serde_json::json!({"ok": false, "state": "unverified", "error": error})
            }
        },
        "dwarf_spawn" | "dwarf_personal_skill" => match dwarf_spawn::compare_reentry(&mut process, target) {
            Ok((matched, expected, live)) => (expected, live, matched),
            Err(error) => {
                return serde_json::json!({"ok": false, "state": "unverified", "error": error})
            }
        },
        other => {
            return serde_json::json!({
                "ok": false,
                "error": format!("「{other}」类型的重进复核尚未接入")
            });
        }
    };
    if !map_source_unchanged(&mut process, base, dims) {
        return serde_json::json!({"ok":false,"state":"stale","error":"复核期间地图已变化，请重新读取"});
    }
    let Ok(mut stack) = history().lock() else {
        return serde_json::json!({"ok": false, "state": "stale", "error": "历史记录不可用"});
    };
    let Some(record) = stack
        .iter_mut()
        .find(|record| record.view.id == operation_id)
    else {
        return serde_json::json!({"ok": false, "state": "stale", "error": "操作记录已被清理"});
    };
    let review =
        match history_review::record_review(record, &entry, &expected, &live, matched, was_undo) {
            Ok(summary) => summary,
            Err(error) => return serde_json::json!({"ok":false, "state":"stale","error":error}),
        };
    history_review::journal::save(&stack);
    serde_json::json!({
        "ok": matched,
        "operation_id": operation_id,
        "review": review,
        "kind": entry.kind,
        "expected": expected,
        "live": live,
        "state": if matched { "reentry_confirmed" } else { "reentry_mismatch" },
        "message": if matched && live["skill_state"]=="grown" {
            "同一居民的技能已保留，数值继续增长"
        } else if matched && live["skill_state"]=="retained" {
            "已在同一存档核对居民和个人技能"
        } else if live["skill_state"]=="changed" {
            "个人技能或原有进度有变化，请查看明细"
        } else if matched {
            "重进后数值与操作快照一致；请确认使用的是原存档"
        } else {
            "重进后数值与操作快照不一致；可能未保存或之后被修改"
        },
    })
}

fn reentry_values_match(live: f64, expected: f64) -> bool {
    live.is_finite() && expected.is_finite() && (live - expected).abs() < 0.5
}

fn validate_runtime_reentry_identity(
    target: &serde_json::Value,
    kind: &str,
    current_world_session: Option<&str>,
) -> Result<(), String> {
    if let Some(expected_world) = target
        .get("world_session")
        .and_then(serde_json::Value::as_str)
    {
        if current_world_session != Some(expected_world) {
            return Err("当前世界已变化，不能复核旧操作".into());
        }
        return Ok(());
    }
    if target.get("save_key").is_none()
        && matches!(
            kind,
            "gold" | "item" | "item_quick" | "item_all" | "item_selection" | "shop"
        )
    {
        return Err("操作记录缺少世界身份，不能安全复核".into());
    }
    Ok(())
}

fn compare_item_batch(
    target: &serde_json::Value,
    live_items: &[ctw_game::Item],
) -> Result<(bool, serde_json::Value, serde_json::Value), String> {
    compare_item_batch_with_limit(target, live_items, ITEM_QUICK_LIMIT)
}

fn compare_item_batch_with_limit(
    target: &serde_json::Value,
    live_items: &[ctw_game::Item],
    max_rows: usize,
) -> Result<(bool, serde_json::Value, serde_json::Value), String> {
    let expected_rows = parse_item_batch_with_limit(target, max_rows)?;
    let mut matched = true;
    let mut expected = Vec::with_capacity(expected_rows.len());
    let mut live = Vec::with_capacity(expected_rows.len());
    let index = history_review::item_index(live_items);
    for (name, qty) in expected_rows {
        expected.push(serde_json::json!({"name_en": name, "qty": qty}));
        match history_review::lookup(&index, &name)? {
            Some(item) => {
                let actual = item.qty;
                matched &= actual == qty;
                live.push(serde_json::json!({"name_en": name, "qty": actual}));
            }
            None => {
                matched = false;
                live.push(serde_json::json!({"name_en": name, "qty": null}));
            }
        }
    }
    Ok((
        matched,
        serde_json::json!(expected),
        serde_json::json!(live),
    ))
}

fn same_game_process(source_pid: u64, source_base: u64, live_pid: u32, live_base: u32) -> bool {
    source_pid == u64::from(live_pid) && source_base == u64::from(live_base)
}

#[cfg(test)]
mod history_reentry_tests {
    use super::{
        clear_history_redo, compare_item_batch, compare_item_batch_with_limit,
        compare_shop_reentry, history_availability_after, initial_history_availability, item_slot,
        next_redo_entry, parse_item_batch, parse_item_batch_with_limit, parse_shop_history,
        reentry_values_match, same_game_process, update_history_reentry_target,
        validate_runtime_reentry_identity, write_shop_values, HistoryEntry, HistoryRecord,
        ITEM_BATCH_HISTORY_LIMIT, ITEM_QUICK_LIMIT, SHOP_PRICE_OFF, SHOP_QTY_OFF,
    };
    use ctw_game::Item;
    use ctw_memory::{MemError, MemorySource, MockMemory};

    fn item(name_en: &str, slot: u32, qty: i32) -> Item {
        Item {
            index: 0,
            slot,
            name_en: name_en.to_string(),
            qty,
            dec: 0,
            enc: 0,
            shop_qty: 0,
            shop_price: 0,
        }
    }

    #[test]
    fn item_flags_use_legacy_only_until_an_explicit_list_is_saved() {
        let mut config = serde_json::json!({
            "favorite_items": [" Iron ", "IRON", "wood"],
            "verified_notes": {"Iron": "矿石", "Wood": "木材"}
        });
        let states = super::item_states(&config).unwrap();
        assert_eq!(states["fav"], serde_json::json!(["iron", "wood"]));
        assert_eq!(states["proof"]["iron"], "矿石");
        config["fav_items"] = serde_json::json!([]);
        config["proof_text"] = serde_json::json!({});
        let states = super::item_states(&config).unwrap();
        assert_eq!(states["fav"], serde_json::json!([]));
        assert_eq!(states["proof"], serde_json::json!({}));
        config["fav_items"] = serde_json::json!([null]);
        assert!(super::item_states(&config).is_err());
        assert!(super::item_notes(&serde_json::json!({"proof_text": []})).is_err());
    }

    #[test]
    fn quick_selection_checks_saved_scope_and_ambiguous_stock() {
        use serde_json::json;
        let mut cfg = json!({"item_quick_settings":{"iron":{"qty":0,"lock":true},"wood":{"qty":30,"lock":false}},
            "custom_translations":{"iron":"铁矿测试"}});
        let state = super::quick_rows(&cfg, &[item("Iron", 18, 9), item("wood", 19, 0)], Some(123));
        assert_eq!(state["items"][0]["slot"], "0x12");
        assert_eq!(state["items"][0]["title"], "铁矿测试");
        assert_eq!(state["items"][1]["current_qty"], 0);
        let offline = super::quick_rows(&cfg, &[], None);
        assert!(offline["items"][0]["current_qty"].is_null());
        let ambiguous =
            super::quick_rows(&cfg, &[item("Iron", 18, 9), item("iron", 19, 8)], Some(123));
        assert_eq!(ambiguous["items"][0]["available"], false);
        let mut rows = json!({"iron":{"qty":0,"slot":"0x12","before":9,"lock":true}});
        assert!(super::parse_quick_request(&cfg, 123, &rows, true).is_err());
        let (_, locks) = super::parse_quick_request(&cfg, 123, &rows, false).unwrap();
        assert_eq!(locks, vec![("iron".to_string(), 0)]);
        rows["wood"] = json!({"qty":30,"slot":"0x13","before":0,"lock":false});
        assert!(super::parse_quick_request(&cfg, 123, &rows, true).is_ok());
        cfg["item_quick_settings"]["wood"]["qty"] = json!(31);
        assert!(super::parse_quick_request(&cfg, 123, &rows, true).is_err());
        cfg["item_quick_settings"]["iron"]["lock"] = json!(false);
        assert!(super::parse_quick_request(&cfg, 123, &rows, false).is_err());
        cfg["item_quick_settings"]["Iron"] = json!({"qty":32});
        assert_eq!(super::quick_rows(&cfg, &[], None)["ok"], false);
    }

    #[test]
    fn inventory_selection_refuses_stale_ambiguous_or_incomplete_rows() {
        use super::InventorySelection;
        let mut rows = serde_json::json!({"iron": {"qty": 0, "slot": "0x12", "before": 9}});
        let request = InventorySelection::parse(123, &rows).unwrap();
        let live = [item("Iron", 18, 9), item("wood", 19, 15)];
        assert!(request.validate(123, &live).is_ok());
        assert!(request.validate(456, &live).is_err());
        assert!(request.validate(123, &live[1..]).is_err());
        assert!(request.validate(123, &[item("iron", 18, 8)]).is_err());
        assert!(request.validate(123, &[item("iron", 19, 9)]).is_err());
        assert!(request
            .validate(123, &[item("iron", 18, 9), item("IRON", 19, 9)])
            .is_err());
        rows["IRON"] = serde_json::json!({"qty": 5, "slot": "0x14", "before": 6});
        assert!(InventorySelection::parse(123, &rows).is_err());
        for value in [
            serde_json::json!(-1),
            serde_json::json!(0.5),
            serde_json::json!(100000),
        ] {
            rows["iron"]["qty"] = value;
            assert!(
                InventorySelection::parse(123, &serde_json::json!({"iron": rows["iron"]})).is_err()
            );
        }
    }

    #[test]
    fn inventory_selection_never_truncates_to_quick_list_size() {
        let mut rows = serde_json::json!({});
        for i in 1..=ITEM_QUICK_LIMIT + 1 {
            rows[format!("item{i}")] =
                serde_json::json!({"qty": 7, "before": 2, "slot": format!("0x{i:X}")});
        }
        let selection = super::InventorySelection::parse(10, &rows).unwrap();
        assert_eq!(selection.rows.len(), ITEM_QUICK_LIMIT + 1);
        rows[format!("item{}", ITEM_QUICK_LIMIT + 1)]["qty"] = serde_json::json!(100000);
        assert!(super::InventorySelection::parse(10, &rows).is_err());
    }

    #[test]
    fn map_catalog_keeps_unique_valid_ids_in_order() {
        let values = serde_json::json!([0, 1, 65535, -1, 65536, "1", null, 1, 8, 0]);
        assert_eq!(
            super::clean_block_ids(values.as_array().unwrap()),
            vec![0, 1, 65535, 8]
        );
    }

    #[test]
    #[ignore = "需要已加载的兼容存档世界，使用 --ignored 单独运行"]
    fn map_read_only_catalog_and_markers() {
        let map = super::map_scan();
        assert_eq!(map["ok"], true, "map scan: {}", map["error"]);
        let count = map["cells"].as_u64().unwrap() as usize;
        for field in ["front", "w2", "bg", "water", "explored"] {
            assert_eq!(map[field].as_array().unwrap().len(), count);
        }
        let markers = super::map_dwarf_markers();
        assert_eq!(markers["ok"], true, "markers: {}", markers["error"]);
        assert_eq!(map["signature"], markers["signature"]);
        for marker in markers["dwarves"].as_array().unwrap() {
            assert!(marker["address"].as_str().is_some());
            assert!(marker["col"].as_u64().unwrap() < map["width"].as_u64().unwrap());
            assert!(marker["row"].as_u64().unwrap() < map["height"].as_u64().unwrap());
        }
        let id = map["bg_hint"][0]["id"].as_i64().unwrap();
        let hits = super::map_find_resource(id, Some(30));
        assert_eq!(hits["ok"], true);
        assert!(map["pid"].as_u64().is_some());
        assert_eq!(markers["pid"], map["pid"]);
        assert_eq!(hits["pid"], map["pid"]);
        assert_eq!(hits["signature"], map["signature"]);
        let cells = hits["cells"].as_array().unwrap();
        assert!(!cells.is_empty());
        for cell in cells {
            let index = cell["row"].as_u64().unwrap() * map["width"].as_u64().unwrap()
                + cell["col"].as_u64().unwrap();
            let layer = if cell["layer"] == "outer" {
                "front"
            } else {
                "w2"
            };
            assert_eq!(map[layer][index as usize], id);
        }
        eprintln!(
            "real map: {}x{}, {} cells, {} markers, block {} matched {} results",
            map["width"],
            map["height"],
            count,
            markers["count"],
            id,
            cells.len()
        );
    }

    #[test]
    fn read_build_matches_loaded_and_on_disk_images_only() {
        let hash = "F6B406A698AF6C00AAC1BEE742FA74ADDB8ABFF95D6A0DE600076E4B827DFA09";
        assert!(super::matches_steam_read_build(
            Some(ctw_memory::STEAM_27313933),
            hash
        ));
        let next = "C1B833BFAFBE8CB1D910FBC5DE746E439E11DE9EB7301E698E9348867FB79FB8";
        assert!(super::matches_steam_read_build(
            Some(ctw_memory::STEAM_27408575),
            next
        ));
        assert!(!super::matches_steam_read_build(
            Some(ctw_memory::STEAM_27408575),
            hash
        ));
        assert!(!super::matches_steam_read_build(
            Some(ctw_memory::STEAM_27313933),
            next
        ));
        assert!(!super::NATIVE_LAYOUT_PROFILES
            .iter()
            .any(|(_, sha, _, _)| sha.eq_ignore_ascii_case(next)));
        assert!(!super::matches_steam_read_build(None, hash));
        assert!(!super::matches_steam_read_build(
            Some(ctw_memory::STEAM_27313933),
            ""
        ));
        assert!(!super::NATIVE_LAYOUT_PROFILES
            .iter()
            .any(|(_, sha, _, _)| sha.eq_ignore_ascii_case(hash)));
    }

    // Pin the installed file to the read-only acceptance sample without starting the game.
    #[test]
    fn configured_install_matches_steam_read_baseline() {
        let Some(root) = std::env::var_os("CTW_STEAM_READ_BASELINE") else {
            return;
        };
        let exe = std::path::Path::new(&root).join("CraftWorld.exe");
        let build = super::steam_build(exe.to_str().unwrap()).unwrap();
        let hash = super::sha256_hex(&std::fs::read(&exe).unwrap());
        assert!(
            ctw_memory::supports_steam_read(build.parse().ok()),
            "Steam {build}"
        );
        assert!(super::matches_steam_read_build(build.parse().ok(), &hash));
        eprintln!("installed baseline: Steam {build}, SHA-256 {hash}");
    }

    #[test]
    fn preflight_distinguishes_disk_catalog_from_runtime_world() {
        use serde_json::json;
        let doctor = json!({"checks":[{"key":"resource_vector","state":"ok"},
            {"key":"dwarf_vector","state":"error"},{"key":"map","state":"error"}]});
        let saves = json!({"ok":true,"slots":[{"profile":"local","slot":"slot2"},
            {"profile":"other","slot":"slot2"}]});
        let data = super::preflight_sections(&doctor, &saves, true, false);
        assert_eq!(data["runtime_capabilities_state"], "1 / 4 项可读");
        assert_eq!(data["runtime_capabilities"]["basics"], "未检查");
        assert_eq!(data["save_state"], "2 个来源 · 2 个槽位");
        assert!(!data.to_string().contains("slot2"));
        let stale = super::preflight_sections(&doctor, &json!({}), false, true);
        assert_eq!(stale["runtime_capabilities"]["resources"], "未确认");
        assert_eq!(stale["save_state"], "目录读取失败");
        let no_saves =
            super::preflight_sections(&doctor, &json!({"ok":true,"slots":[]}), true, true);
        assert_eq!(no_saves["save_state"], "未找到存档");
    }

    #[test]
    #[ignore = "需要运行中的游戏，使用 --ignored 单独运行"]
    fn compatibility_read_only_snapshot() {
        let report = super::get_connection_preflight_report();
        let baseline = super::run_stable_baseline_regression();
        let tech = super::get_tech_tree();
        let catalog = super::get_tech_definitions();
        eprintln!(
            "compat: tech runtime={} nodes={} file trees={} error={}",
            tech["ok"],
            tech["count"],
            catalog["trees"].as_array().unwrap().len(),
            tech["error"]
        );
        eprintln!(
            "compat: baseline={} {}",
            baseline["ok"], baseline["summary"]
        );
        assert_eq!(baseline["read_only"], true);
        assert_eq!(baseline["connected_pid"], report["connection"]["pid"]);
        let policy = super::get_write_safety_status();
        let count = policy["entries"].as_array().unwrap().len();
        assert!(count > 0);
        assert!(baseline["checks"][1]["detail"]
            .as_str()
            .unwrap()
            .contains(&format!("已登记 {count} 项")));
        if report["fingerprint"]["recognized"] != true {
            assert_eq!(baseline["ok"], false);
        }
        let basics = super::read_basics();
        let time = super::read_time();
        if report["fingerprint"]["runtime_read_only"] == true {
            assert_eq!(report["fingerprint"]["native_recognized"], false);
            assert_eq!(report["fingerprint"]["recognized"], true);
            assert_eq!(super::get_native_layout_profile()["recognized"], false);
            let creatures = super::get_creature_list();
            let pets = super::pets::get_pet_list();
            let portals = super::portal_objects::get_portals();
            let pandora = super::get_pandora_status();
            eprintln!(
                "compat: mobs={:?} unmapped={} pets={} houses={} portals={} pandora={} timer={}",
                creatures["creatures"].as_array().map(Vec::len),
                creatures["unclassified_count"],
                pets["pet_count"],
                pets["house_count"],
                portals["portals"].as_array().map_or(0, Vec::len),
                pandora["state"],
                pandora["countdown_seconds"]
            );
            assert!(
                creatures["creatures"].is_array(),
                "{}",
                creatures["creatures_error"]
            );
            assert_eq!(pets["ok"], true, "{}", pets["error"]);
            assert_eq!(portals["ok"], true, "{}", portals["error"]);
            let hidden = super::get_hidden_resources();
            let shop = super::get_procurement_catalog(None, None, None, None, Some(true));
            eprintln!(
                "compat: resource_table={} hidden={} shop={} checked={}",
                hidden["total"], hidden["hidden_count"], shop["total"], shop["ok"]
            );
            assert_eq!(hidden["ok"], true, "{}", hidden["error"]);
            assert_eq!(shop["ok"], true, "{}", shop["error"]);
            let xp = super::xp_control_state().unwrap();
            let items = super::read_items();
            assert_eq!(hidden["total"], items.slots, "未完整识别物品名称");
            let dwarves = super::read_dwarves();
            let weather = super::get_environment_state();
            let waves = super::read_monsters_waves().unwrap();
            let spells = super::get_magic_items();
            let backpack = dwarves
                .dwarves
                .first()
                .map(|d| super::get_dwarf_backpack(d.index))
                .unwrap_or_default();
            let skills = super::get_skills();
            eprintln!("compat: speed={:?}/{:?} spells={}/{} pack={}/{} error={} global_skills={} error={}",
                time.speed,time.active_speed,spells["located_count"],spells["count"],
                backpack["count"],backpack["capacity"],backpack["error"],skills["ok"],skills["error"]);
            eprintln!(
                "compat: global skill levels {:?}",
                ["prod", "harden", "mana", "educ"].map(|key| skills[key].as_i64())
            );
            assert_eq!(skills["ok"], true, "{}", skills["error"]);
            assert_eq!(spells["ok"], true, "{}", spells["error"]);
            if dwarves.count > 0 {
                assert_eq!(backpack["ok"], true, "{}", backpack["error"]);
            }
            let objects = super::world_objects::scan_map_world_objects(Some(false));
            eprintln!(
                "compat: {} stocked, gold={:?} mana={:?}/{:?} xp={} lv={} range={}..{} levels={}",
                items.stocked,
                basics.gold,
                basics.mana_current,
                basics.mana_max,
                xp.xp,
                xp.level,
                xp.start,
                xp.next,
                xp.thresholds.len().saturating_sub(1)
            );
            eprintln!("compat: clock day={:?} elapsed={:?} wave={:?}/{} weather={} objects={} transient={}",
                time.day_count,time.current,basics.timer_seconds,waves["countdown"],weather["weather"]["state"],objects["count"],objects["transient_failures"]);
            eprintln!(
                "compat: workers={} health={} satiety={} names={} skills={:?} equipment={:?}",
                dwarves.count,
                dwarves
                    .dwarves
                    .iter()
                    .filter(|d| d.hp.is_some() && d.max_hp.is_some())
                    .count(),
                dwarves
                    .dwarves
                    .iter()
                    .filter(|d| d.satiety.is_some())
                    .count(),
                dwarves
                    .dwarves
                    .iter()
                    .filter(|d| !d.native_name.is_empty())
                    .count(),
                dwarves
                    .dwarves
                    .first()
                    .map(|d| super::read_dwarf_skills(d.address.clone())["ok"].clone()),
                dwarves
                    .dwarves
                    .first()
                    .map(|d| super::read_dwarf_equipment(d.address.clone())["ok"].clone())
            );
            assert_eq!(
                items
                    .items
                    .iter()
                    .find(|v| v.name_en == "money")
                    .map_or(0, |v| v.qty as u32),
                basics.gold.unwrap()
            );
            assert_eq!(basics.level, Some(xp.level));
            assert!(xp.xp >= xp.start && (xp.next == 0 || xp.xp < xp.next));
            assert!(basics.ok && time.ok && items.ok && dwarves.ok);
            for pid in [basics.pid, time.pid, items.pid, dwarves.pid] {
                assert_eq!(pid.map(u64::from), report["connection"]["pid"].as_u64());
            }
            assert_eq!(tech["pid"], report["connection"]["pid"]);
            assert_eq!(weather["ok"], true, "{weather}");
            assert_eq!(objects["ok"], true);
            assert_eq!(report["ok"], true);
            assert_eq!(baseline["ok"], true);
            if std::env::var_os("CTW_UI_FIXTURES").is_some() {
                let first = dwarves
                    .dwarves
                    .first()
                    .expect("回放矮人详情需要至少一名矮人");
                let node = tech["nodes"][0]["id"]
                    .as_str()
                    .expect("回放科技详情需要本局节点");
                let mut data = serde_json::json!({
                    "connection_status":super::connection_status(),"get_connection_preflight_report":report,
                    "get_stable_baseline_status":super::get_stable_baseline_status(),
                    "run_stable_baseline_regression":baseline,"get_write_safety_status":policy,
                    "warm_up_process_cache":super::warm_up_process_cache(),
                    "get_operation_history":super::get_operation_history(),
                    "get_operation_history_state":super::get_operation_history_state(),
                    "get_timer_locks":super::get_timer_locks(),
                    "get_magic_items":spells,"get_dwarf_backpack":backpack,"get_skills":skills,
                    "get_locked_items":super::get_locked_items(),
                    "get_item_states":super::get_item_states(),
                    "get_category_catalog":super::get_category_catalog(),
                    "get_save_manager_catalog":super::get_save_manager_catalog(),
                    "get_map_favorite_blocks":super::get_map_favorite_blocks(),
                    "get_gold_economy_state":super::get_gold_economy_state(),
                });
                let mut views = serde_json::json!({
                    "read_dwarf_skills":super::read_dwarf_skills(first.address.clone()),
                    "read_dwarf_equipment":super::read_dwarf_equipment(first.address.clone()),
                    "get_dwarf_equipment_catalog":super::get_dwarf_equipment_catalog(),
                    "get_pet_houses":pets,
                    "get_monster_portal_event_state":super::wave_event_report(Ok(waves.clone())),
                    "get_portal_director_grid_map":super::portal_director::get_portal_director_grid_map(Some(1000),Some(1000)),
                    "get_dwarf_training_profiles":super::get_dwarf_training_profiles(),
                    "get_tech_node_detail":super::get_tech_node_detail(node.to_owned()),
                    "get_tech_tree":tech,"get_tech_definitions":catalog,"read_time":time,
                    "read_gold":super::read_gold(),"read_basics":basics,"read_items":items,"get_creature_list":creatures,
                    "map_metadata":super::map_metadata(),"get_special_entity_catalog":super::get_special_entity_catalog(),
                    "read_dwarves":dwarves,"get_hidden_resources":hidden,"get_procurement_catalog":shop,
                    "map_scan":super::map_scan(),"map_dwarf_markers":super::map_dwarf_markers(),
                    "get_xp_control_state":super::get_xp_control_state(),
                    "get_world_diagnostics":super::get_world_diagnostics(),"sync_local_data":super::sync_local_data(),
                    "get_environment_state":weather,"get_portals":portals,"get_pandora_status":pandora,
                    "read_embedded_data":super::read_embedded_data()
                });
                if matches!(
                    report["fingerprint"]["build_id"].as_str(),
                    Some("27408575" | "27501645")
                ) {
                    views["get_live_quest_log"] = super::live_quests::get_live_quest_log();
                    views["get_live_world_fields"] =
                        super::world_activity::fields::get_live_world_fields();
                }
                let rooms = super::scan_map_structures();
                assert_eq!(rooms["ok"], true, "{}", rooms["error"]);
                assert_eq!(rooms["signature"], views["map_scan"]["signature"]);
                assert_eq!(rooms["pid"], views["map_scan"]["pid"]);
                // Read-only previews. Replay uses the precise index list and
                // per-slot choices, with independent skill and equipment reads.
                let mut previews = Vec::new();
                let indices: Vec<_> = dwarves.dwarves.iter().take(40).map(|d| d.index).collect();
                let level = 100.0;
                for (id, _, _) in super::TRAINING_PROFILES {
                    let preview = super::dwarf_training::preview_dwarf_training_preset(
                        indices.clone(),
                        id.to_owned(),
                        level,
                        None,
                    );
                    assert_eq!(preview["ok"], true, "{}", preview["error"]);
                    assert_eq!(preview["pid"], report["connection"]["pid"]);
                    assert_eq!(
                        preview["rows"].as_array().unwrap().len()
                            + preview["skipped"].as_array().unwrap().len(),
                        indices.len()
                    );
                    previews.push(serde_json::json!({"args":{"indices":indices,"profile_id":id,"level":level,"equipment":{}},
                        "result":preview}));
                }
                let mut choices = serde_json::json!({});
                let equipped = views["read_dwarf_equipment"]["slots"].as_array().unwrap();
                for slot in views["get_dwarf_training_profiles"]["equipment_slots"]
                    .as_array()
                    .unwrap()
                {
                    let key = slot["key"].as_str().unwrap();
                    let current = equipped.iter().find(|e| e["key"] == key).unwrap();
                    if let Some(other) = slot["options"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|o| o["value"] != current["value"])
                    {
                        choices[key] = other["value"].clone();
                    }
                }
                let skills = views["read_dwarf_skills"]["skills"].as_array().unwrap();
                let profile = super::TRAINING_PROFILES
                    .iter()
                    .find(|(_, _, names)| {
                        skills
                            .iter()
                            .any(|s| names.iter().any(|name| s["id"] == *name))
                    })
                    .unwrap_or(&super::TRAINING_PROFILES[0])
                    .0;
                let plan = super::dwarf_training::preview_dwarf_training_preset(
                    vec![first.index],
                    profile.to_string(),
                    level,
                    Some(choices.clone()),
                );
                assert_eq!(plan["ok"], true, "{}", plan["error"]);
                assert_eq!(plan["pid"], report["connection"]["pid"]);
                previews.push(serde_json::json!({"args":{"indices":[first.index],"profile_id":profile,"level":level,"equipment":choices},
                    "result":plan}));
                views["training_previews"] = serde_json::json!(previews);
                views["get_dwarf_spawn_options"] = super::get_dwarf_spawn_options(Some(true));
                let map = &views["map_scan"];
                views["compare_map_materials"] = super::save_map::compare_map_materials(
                    map["width"].as_u64().unwrap() as usize,
                    map["height"].as_u64().unwrap() as usize,
                    serde_json::from_value(map["front"].clone()).unwrap(),
                    serde_json::from_value(map["w2"].clone()).unwrap(),
                );
                views["scan_map_structures"] = rooms;
                views["scan_map_world_objects"] = objects;
                views["get_update_info"] = super::updates::get_update_info_snapshot();
                views["get_port_status"] = super::get_port_status();
                views["get_pandora_events"] = super::get_pandora_events();
                views["get_pandora_override_status"] = super::get_pandora_override_status();
                views["get_pandora_queue"] = super::pandora_queue::get_pandora_queue();
                views["get_structure_catalog"] = super::get_structure_catalog();
                let quick = super::get_item_quick_settings();
                assert_eq!(quick["ok"], true, "{}", quick["error"]);
                assert_eq!(quick["pid"], report["connection"]["pid"]);
                views["get_item_quick_settings"] = quick;
                let offers = views["get_procurement_catalog"]["rows"].as_array().unwrap();
                assert_eq!(Some(offers.len() as u64), shop["total"].as_u64());
                let product = offers.last().expect("商店回放需要可编辑商品");
                let id = product["id"].as_str().unwrap().to_owned();
                let detail = super::get_shop_entry(id.clone());
                assert_eq!(detail["id"], id.to_lowercase());
                assert_eq!(detail["price"], product["price"]);
                assert_eq!(detail["qty"], product["pack"]);
                let note = super::get_proof(id);
                views["get_shop_entry"] = detail;
                views["get_proof"] = note;
                let combined = super::get_resource_tech_control_state();
                assert_eq!(combined["pid"], hidden["pid"]);
                assert_eq!(combined["tech_count"], tech["count"]);
                assert_eq!(combined["tech_done"], tech["completed"]);
                views["get_resource_tech_control_state"] = combined;
                let recipes = super::get_recipe_editor_catalog();
                assert_eq!(recipes["ok"], true, "{}", recipes["error"]);
                let list = recipes["recipes"].as_array().unwrap();
                let ladder = list
                    .iter()
                    .find(|row| row["id"] == "ladder" && row["duplicates"] == 1)
                    .expect("回放需要唯一的梯子配方");
                let mut samples = serde_json::Map::new();
                for recipe in [&list[0], ladder] {
                    let key = recipe["key"].as_str().unwrap();
                    let id = recipe["id"].as_str().unwrap();
                    let disk = super::get_recipe_editor_recipe(id.to_owned(), Some(key.to_owned()));
                    let live = super::get_live_recipe_grid(id.to_owned());
                    assert_eq!(disk["ok"], true, "{}", disk["error"]);
                    if id == "ladder" {
                        assert_eq!(live["ok"], true, "{}", live["error"]);
                        assert_eq!(live["read_only"], true);
                    }
                    samples.insert(key.into(), serde_json::json!({"file":disk,"runtime":live}));
                }
                views["grid_samples"] = serde_json::Value::Object(samples);
                views["get_recipe_editor_catalog"] = recipes;

                let saves = &data["get_save_manager_catalog"];
                if let (Some(slot), Some(profile)) =
                    (saves["current"].as_str(), saves["current_profile"].as_str())
                {
                    let snapshots = super::save_snapshots::list_save_snapshots(
                        slot.to_owned(),
                        Some(profile.to_owned()),
                    );
                    let offline = super::get_offline_save_data(
                        slot.to_owned(),
                        Some(true),
                        None,
                        Some(profile.to_owned()),
                        None,
                    );
                    views["list_save_snapshots"] = snapshots;
                    views["get_offline_save_data"] = offline;
                }
                data.as_object_mut()
                    .unwrap()
                    .append(views.as_object_mut().unwrap());
                println!("CTW_LIVE_READ={data}");
            }
        }
        eprintln!("compat: build={} connected={} recognized={} passed={} basics(gold,mana,xp,timer)={:?} clock={}",
            report["fingerprint"]["build_id"], report["connection"]["connected"],
            report["fingerprint"]["recognized"], report["ok"],
            [basics.gold.is_some(), basics.mana_current.is_some(), basics.xp.is_some(), basics.timer_seconds.is_some()], time.ok);
        for row in report["doctor"]["checks"].as_array().unwrap() {
            eprintln!(
                "compat: {} {} {}",
                row["label"], row["state"], row["detail"]
            );
        }
        assert_eq!(
            report["read_only"],
            report["fingerprint"]["runtime_read_only"]
        );
        assert_eq!(report["connection"]["connected"], true);
        assert_eq!(report["doctor"]["checked_pid"], report["connection"]["pid"]);
        if report["doctor"]["ok"] != true || report["fingerprint"]["recognized"] != true {
            assert_eq!(report["ok"], false);
        }
        let text = super::preflight_report_text(&report);
        assert!(text.contains("Steam 构建"));
        assert!(text.contains("本地存档目录") && text.contains("实时数据"));
        eprintln!(
            "compat: runtime={} saves={}",
            report["runtime_capabilities_state"], report["save_state"]
        );
        let path = std::path::Path::new(report["fingerprint"]["exe_path"].as_str().unwrap());
        let catalog = super::local_data::summary(path.parent().unwrap()).unwrap();
        let embedded = super::read_embedded_data();
        eprintln!("compat: local resources={} recipes={} other_xml={} embedded structures={} tech_trees={}",
            catalog["resource_files"], catalog["recipe_files"], catalog["other_xml_files"],
            embedded["valid_structures"], embedded["tech_trees"]);
        assert!(catalog["resource_files"].as_u64().unwrap() > 0);
        assert!(catalog["recipe_files"].as_u64().unwrap() > 0);
        assert_eq!(embedded["structures"], 1367);
        assert_eq!(embedded["valid_structures"], embedded["structures"]);
        let portal = super::get_structure_resource_status("primal_portal.map".into());
        assert_eq!(portal["matches_catalog"], true, "{portal}");
        assert_eq!(portal["width"], 56);
        assert_eq!(portal["height"], 21);
        assert!(portal.get("cells").is_none());
        let preview = super::get_structure_preview("primal_portal.map".into());
        let tiles = preview["cells"].as_array().unwrap();
        assert_eq!(tiles.len(), 335);
        assert_eq!(tiles.iter().filter(|row| row[1].is_number()).count(), 185);
        assert_eq!(tiles.iter().filter(|row| row[2].is_number()).count(), 335);
        assert_eq!(preview["resources"]["40"]["id"], "door_ancient");
        for file in ["portal.map", "primal_portal.map"] {
            let views = super::get_structure_preview(file.to_string());
            assert_eq!(views["segment_previews"].as_array().unwrap().len(), 24);
        }
        assert_eq!(
            super::get_structure_preview("../portal.map".into())["ok"],
            false
        );
        eprintln!(
            "compat: template preview {}x{} cells={} resources={}",
            preview["width"],
            preview["height"],
            tiles.len(),
            preview["resources"].as_object().unwrap().len()
        );
        assert_eq!(
            super::get_structure_resource_status("../portal.map".into())["ok"],
            false
        );
        assert_eq!(embedded["tech_trees"], 6);
    }

    fn history_record(id: u64, redoable: bool) -> HistoryRecord {
        HistoryRecord {
            details: Vec::new(),
            view: HistoryEntry {
                id,
                kind: "test".to_string(),
                title: "test".to_string(),
                before: "0".to_string(),
                after: "1".to_string(),
                at_ms: 0,
                undoable: true,
                redoable,
                scope: None,
                review: None,
                verification_state: None,
                target: None,
            },
            undo: Some(serde_json::json!({"kind": "gold", "value": 0})),
            redo: redoable.then(|| serde_json::json!({"kind": "gold", "value": 1})),
        }
    }

    #[test]
    fn compares_finite_numeric_snapshots_with_integer_tolerance() {
        assert!(reentry_values_match(100.0, 100.0));
        assert!(reentry_values_match(100.49, 100.0));
        assert!(!reentry_values_match(100.5, 100.0));
        assert!(!reentry_values_match(f64::NAN, 100.0));
        assert!(!reentry_values_match(100.0, f64::INFINITY));
    }

    #[test]
    fn requires_game_process_identity_to_change_before_reentry_check() {
        assert!(same_game_process(100, 0x400000, 100, 0x400000));
        assert!(!same_game_process(100, 0x400000, 101, 0x400000));
        assert!(!same_game_process(100, 0x400000, 100, 0x500000));
    }

    #[test]
    fn runtime_reentry_requires_the_same_world_for_world_bound_records() {
        let target = serde_json::json!({"world_session":"a".repeat(64)});
        assert!(validate_runtime_reentry_identity(&target, "gold", Some(&"a".repeat(64))).is_ok());
        assert_eq!(
            validate_runtime_reentry_identity(&target, "gold", Some(&"b".repeat(64))),
            Err("当前世界已变化，不能复核旧操作".into())
        );
        assert_eq!(
            validate_runtime_reentry_identity(
                &serde_json::json!({}),
                "item",
                Some(&"a".repeat(64))
            ),
            Err("操作记录缺少世界身份，不能安全复核".into())
        );
        let save_bound = serde_json::json!({"save_key":"world-abcdef012345abcdef012345"});
        assert!(validate_runtime_reentry_identity(&save_bound, "dwarf", None).is_ok());
    }

    #[test]
    fn item_slot_matches_ids_case_insensitively_and_returns_quantity() {
        let items = [item("Wood", 0x1234, 18)];
        assert_eq!(item_slot(&items, "wood"), Some((0x1234, 18)));
        assert_eq!(item_slot(&items, "Stone"), None);
    }

    #[test]
    fn shop_history_validates_stable_item_id_and_both_values() {
        let payload = serde_json::json!({
            "name_en": "market_wood",
            "price": 25,
            "qty": 8
        });
        assert_eq!(
            parse_shop_history(&payload).unwrap(),
            ("market_wood".to_string(), 25, 8)
        );
        assert!(parse_shop_history(&serde_json::json!({
            "name_en": "market_wood",
            "price": -1,
            "qty": 8
        }))
        .is_err());
        assert!(parse_shop_history(&serde_json::json!({
            "name_en": " ",
            "price": 25,
            "qty": 8
        }))
        .is_err());
    }

    #[test]
    fn shop_reentry_compares_price_and_pack_quantity_by_item_id() {
        let target = serde_json::json!({
            "name_en": "Market_Wood",
            "price": 25,
            "qty": 8
        });
        let mut live = item("market_wood", 0x1234, 0);
        live.shop_price = 25;
        live.shop_qty = 8;
        let (matched, expected, actual) = compare_shop_reentry(&target, &[live.clone()]).unwrap();
        assert!(matched);
        assert_eq!(expected, actual);

        live.shop_qty = 7;
        let (matched, expected, actual) = compare_shop_reentry(&target, &[live]).unwrap();
        assert!(!matched);
        assert_eq!(expected["price"], actual["price"]);
        assert_ne!(expected["qty"], actual["qty"]);
        assert!(compare_shop_reentry(&target, &[]).is_err());
    }


    #[test]
    fn steam_shop_update_follows_the_read_layout_and_preserves_earlier_fields() {
        let slot = 0x520000;
        let mut bytes = vec![0x5a; 0x298];
        bytes[0x19c..0x1a0].copy_from_slice(&8i32.to_le_bytes());
        bytes[0x1a0..0x1a4].copy_from_slice(&12i32.to_le_bytes());
        let mut mem = ctw_memory::MockMemory::new();
        mem.map(slot, bytes.clone());
        let mut g = ctw_game::Game::new(&mut mem, 0x400000);
        g.reads = ctw_game::read_layout::ReadLayout::for_build(Some(ctw_memory::STEAM_27594712));
        assert_eq!(
            write_shop_values(&mut g, slot, Some(99), Some(2)).unwrap(),
            ((12, 8), (99, 2))
        );
        assert_eq!(g.peek_i32(slot + g.reads.shop), Some(2));
        assert_eq!(g.peek_i32(slot + g.reads.shop + 4), Some(99));
        assert_eq!(g.peek_bytes(slot + 0x194, 8).unwrap(), [0x5a; 8]);
        write_shop_values(&mut g, slot, Some(12), Some(8)).unwrap();
        assert_eq!(g.peek_bytes(slot, 0x298).unwrap(), bytes);
    }

    #[test]
    #[ignore = "Read real offers and round-trip the price and pack size in isolated item copies."]
    fn live_shop_fields_in_snapshot() {
        let mut p = ctw_memory::LiveProcess::attach(super::GAME_EXE).unwrap();
        let image = p.image_path();
        let base = p.base;
        assert_eq!(p.read_only_build(), Some(ctw_memory::STEAM_27594712));
        let mut g = ctw_game::Game::new(&mut p, base);
        let items = g.read_items(image.as_deref()).unwrap();
        let offers: Vec<_> = items
            .iter()
            .filter(|i| i.shop_qty > 0 && i.shop_price > 0)
            .collect();
        assert!(offers.len() > 80);
        for &item in &[offers[0], offers[80], *offers.last().unwrap()] {
            let buf = g.peek_bytes(item.slot, 0x298).unwrap();
            let mut mem = ctw_memory::MockMemory::new();
            mem.map(item.slot, buf.clone());
            let mut copy = ctw_game::Game::new(&mut mem, base);
            copy.reads = ctw_game::read_layout::ReadLayout::for_build(Some(ctw_memory::STEAM_27594712));
            let original = (item.shop_price, item.shop_qty);
            let after = (item.shop_price + 1, item.shop_qty + 1);
            assert_eq!(
                write_shop_values(&mut copy, item.slot, Some(after.0), Some(after.1)).unwrap(),
                (original, after)
            );
            write_shop_values(&mut copy, item.slot, Some(original.0), Some(original.1)).unwrap();
            assert_eq!(copy.peek_bytes(item.slot, 0x298).unwrap(), buf);
            assert_eq!(
                g.peek_i32(item.slot + g.reads.shop + 4),
                Some(item.shop_price)
            );
            assert_eq!(g.peek_i32(item.slot + g.reads.shop), Some(item.shop_qty));
        }
        eprintln!(
            "shop {} offers; first, 81st and last byte-verified in isolated copies",
            offers.len()
        );
    }

    #[test]
    fn shop_value_write_updates_and_reads_back_both_fields() {
        let slot = 0x1000;
        let mut bytes = vec![0; (SHOP_PRICE_OFF + 4) as usize];
        bytes[SHOP_PRICE_OFF as usize..SHOP_PRICE_OFF as usize + 4]
            .copy_from_slice(&10i32.to_le_bytes());
        bytes[SHOP_QTY_OFF as usize..SHOP_QTY_OFF as usize + 4]
            .copy_from_slice(&2i32.to_le_bytes());
        let mut memory = MockMemory::new();
        memory.map(slot, bytes);
        let mut game = ctw_game::Game::new(&mut memory, 0);

        assert_eq!(
            write_shop_values(&mut game, slot, Some(25), Some(8)).unwrap(),
            ((10, 2), (25, 8))
        );
        assert_eq!(game.peek_i32(slot + SHOP_PRICE_OFF), Some(25));
        assert_eq!(game.peek_i32(slot + SHOP_QTY_OFF), Some(8));
        assert_eq!(
            write_shop_values(&mut game, slot, Some(35), None).unwrap(),
            ((25, 8), (35, 8))
        );
        assert_eq!(game.peek_i32(slot + SHOP_PRICE_OFF), Some(35));
        assert_eq!(game.peek_i32(slot + SHOP_QTY_OFF), Some(8));
        assert!(write_shop_values(&mut game, slot, Some(100_000_001), None).is_err());
        assert_eq!(game.peek_i32(slot + SHOP_PRICE_OFF), Some(35));
        assert_eq!(game.peek_i32(slot + SHOP_QTY_OFF), Some(8));
    }

    #[test]
    fn shop_value_write_rolls_back_the_first_field_if_the_second_write_fails() {
        struct FailOnceMemory {
            base: u32,
            bytes: Vec<u8>,
            fail_address: u32,
            failed: bool,
        }

        impl MemorySource for FailOnceMemory {
            fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
                let start = addr
                    .checked_sub(self.base)
                    .ok_or(MemError::Unmapped { addr, len })? as usize;
                if start + len > self.bytes.len() {
                    return Err(MemError::Unmapped { addr, len });
                }
                Ok(self.bytes[start..start + len].to_vec())
            }

            fn write(&mut self, addr: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
                if addr == self.fail_address && !self.failed {
                    self.failed = true;
                    return Err(MemError::Io("injected write failure".to_string()));
                }
                let start = addr.checked_sub(self.base).ok_or(MemError::Unmapped {
                    addr,
                    len: bytes.len(),
                })? as usize;
                if start + bytes.len() > self.bytes.len() {
                    return Err(MemError::Unmapped {
                        addr,
                        len: bytes.len(),
                    });
                }
                self.bytes[start..start + bytes.len()].copy_from_slice(bytes);
                Ok(())
            }
        }

        let slot = 0x1000;
        let mut bytes = vec![0; (SHOP_PRICE_OFF + 4) as usize];
        bytes[SHOP_PRICE_OFF as usize..SHOP_PRICE_OFF as usize + 4]
            .copy_from_slice(&10i32.to_le_bytes());
        bytes[SHOP_QTY_OFF as usize..SHOP_QTY_OFF as usize + 4]
            .copy_from_slice(&2i32.to_le_bytes());
        let mut memory = FailOnceMemory {
            base: slot,
            bytes,
            fail_address: slot + SHOP_QTY_OFF,
            failed: false,
        };
        let mut game = ctw_game::Game::new(&mut memory, 0);

        let error = write_shop_values(&mut game, slot, Some(25), Some(8)).unwrap_err();
        assert!(error.contains("已回滚"));
        assert_eq!(game.peek_i32(slot + SHOP_PRICE_OFF), Some(10));
        assert_eq!(game.peek_i32(slot + SHOP_QTY_OFF), Some(2));
    }

    #[test]
    fn batch_history_rejects_invalid_and_duplicate_targets() {
        let duplicate = serde_json::json!({
            "items": [
                {"name_en": "Wood", "qty": 1},
                {"name_en": "wood", "qty": 2}
            ]
        });
        let invalid_qty = serde_json::json!({
            "items": [{"name_en": "Wood", "qty": 100000}]
        });
        assert!(parse_item_batch(&duplicate).is_err());
        assert!(parse_item_batch(&invalid_qty).is_err());
    }

    #[test]
    fn all_items_history_accepts_full_inventory_but_quick_history_stays_bounded() {
        let rows: Vec<serde_json::Value> = (0..=ITEM_QUICK_LIMIT)
            .map(|index| {
                serde_json::json!({
                    "name_en": format!("item_{index}"),
                    "qty": index
                })
            })
            .collect();
        let payload = serde_json::json!({"items": rows});

        assert!(parse_item_batch(&payload).is_err());
        assert_eq!(
            parse_item_batch_with_limit(&payload, ITEM_BATCH_HISTORY_LIMIT)
                .unwrap()
                .len(),
            ITEM_QUICK_LIMIT + 1
        );
        let mut live_items: Vec<Item> = (0..=ITEM_QUICK_LIMIT)
            .map(|index| item(&format!("item_{index}"), index as u32, index as i32))
            .collect();
        let (matched, expected, live) =
            compare_item_batch_with_limit(&payload, &live_items, ITEM_BATCH_HISTORY_LIMIT).unwrap();
        assert!(matched);
        assert_eq!(expected, live);

        live_items[ITEM_QUICK_LIMIT].qty -= 1;
        let (matched, _, _) =
            compare_item_batch_with_limit(&payload, &live_items, ITEM_BATCH_HISTORY_LIMIT).unwrap();
        assert!(!matched);
    }

    #[test]
    fn batch_reentry_compares_each_item_and_reports_missing_entries() {
        let target = serde_json::json!({
            "items": [
                {"name_en": "Wood", "qty": 18},
                {"name_en": "Stone", "qty": 0}
            ]
        });
        let matching = [item("wood", 0x1234, 18), item("STONE", 0x5678, 0)];
        let (matched, expected, live) = compare_item_batch(&target, &matching).unwrap();
        assert!(matched);
        assert_eq!(expected, live);

        let duplicate = [item("Wood", 0x1234, 18), item("WOOD", 0x6789, 18)];
        assert!(compare_item_batch(&target, &duplicate).is_err());
        let changed = [item("Wood", 0x1234, 17)];
        let (matched, _, live) = compare_item_batch(&target, &changed).unwrap();
        assert!(!matched);
        assert_eq!(live[1]["qty"], serde_json::Value::Null);
    }

    #[test]
    fn undo_and_redo_are_mutually_exclusive_and_respect_available_payloads() {
        assert_eq!(initial_history_availability(true), (true, false));
        assert_eq!(initial_history_availability(false), (false, false));
        assert_eq!(history_availability_after(true, true, true), (false, true));
        assert_eq!(history_availability_after(false, true, true), (true, false));
        assert_eq!(
            history_availability_after(true, true, false),
            (false, false)
        );
    }

    #[test]
    fn redo_uses_oldest_undone_entry_and_new_history_clears_redo() {
        let mut stack = vec![history_record(1, true), history_record(2, true)];
        assert_eq!(
            next_redo_entry(&stack).map(|record| record.view.id),
            Some(1)
        );
        clear_history_redo(&mut stack);
        assert!(stack
            .iter()
            .all(|record| !record.view.redoable && record.redo.is_none()));
    }

    #[test]
    fn reentry_target_update_is_transactional_and_requires_matching_payload_kind() {
        use serde_json::json;

        let mut target = serde_json::Map::from_iter([
            ("value".into(), json!(9)),
            ("source_pid".into(), json!(123)),
        ]);
        let before = target.clone();
        assert!(update_history_reentry_target(
            &mut target,
            "gold",
            &json!({"kind":"item","qty":4})
        )
        .is_err());
        assert_eq!(target, before);

        update_history_reentry_target(&mut target, "gold", &json!({"kind":"gold","value":4}))
            .unwrap();
        assert_eq!(target["value"], 4);

        let mut batch = serde_json::Map::new();
        assert!(update_history_reentry_target(
            &mut batch,
            "item_all",
            &json!({"kind":"item_all","items":[{"name_en":"wood","qty":5}]}),
        )
        .is_ok());
        assert!(batch.contains_key("items"));
        assert!(update_history_reentry_target(
            &mut batch,
            "item_all",
            &json!({"kind":"item_all","items":[{"name_en":"wood","qty":100_001}]}),
        )
        .is_err());
    }
}

fn refresh_history_reentry_source(
    id: u64,
    state: &str,
    payload: &serde_json::Value,
    was_undo: bool,
) -> Result<bool, String> {
    // Determine whether this is a re-entry record without mutating it.  A
    // failed attach or malformed replay payload must leave both the in-memory
    // history and its journal untouched.
    let is_runtime = {
        let stack = history().lock().map_err(|_| "历史记录不可用")?;
        let record = stack
            .iter()
            .find(|record| record.view.id == id)
            .ok_or("操作记录已被清理")?;
        record.view.scope.as_deref() == Some("runtime") && record.view.target.is_some()
    };
    if !is_runtime {
        return Ok(false);
    }
    let process = ctw_memory::LiveProcess::attach(GAME_EXE)
        .map_err(|error| format!("获取当前游戏进程标识失败：{error}"))?;
    let pid = process.pid;
    let base = process.base;
    let mut stack = history().lock().map_err(|_| "历史记录不可用")?;
    let Some(record) = stack.iter_mut().find(|record| record.view.id == id) else {
        return Err("操作记录已被清理".into());
    };
    let record_kind = record.view.kind.clone();
    let target = record
        .view
        .target
        .as_mut()
        .and_then(serde_json::Value::as_object_mut)
        .ok_or("操作记录缺少复核目标")?;
    update_history_reentry_target(target, &record_kind, payload)?;
    let (undoable, redoable) =
        history_availability_after(was_undo, record.undo.is_some(), record.redo.is_some());
    record.view.undoable = undoable;
    record.view.redoable = redoable;
    record.view.review = None;
    record.details.clear();
    record.view.verification_state = Some(state.to_string());
    target.insert("source_pid".into(), serde_json::json!(pid));
    target.insert("source_base".into(), serde_json::json!(base));
    history_review::journal::save(&stack);
    Ok(true)
}

/// Update only the public re-entry snapshot after an undo/redo operation.
/// The execution payload itself stays private and is validated by its replay
/// module before this function is called.
fn update_history_reentry_target(
    target: &mut serde_json::Map<String, serde_json::Value>,
    record_kind: &str,
    payload: &serde_json::Value,
) -> Result<(), String> {
    let payload_kind = payload
        .get("kind")
        .and_then(serde_json::Value::as_str)
        .ok_or("历史载荷缺少类型")?;
    // Quick presets and top-ups share the validated item_batch payload.
    // Keep the user-visible record kind so existing history remains usable.
    if payload_kind != record_kind && (record_kind, payload_kind) != ("item_quick", "item_batch") {
        return Err("历史载荷类型与操作记录不一致".into());
    }
    match payload_kind {
        "gold" => {
            let value = payload.get("value").ok_or("金币历史载荷缺少目标值")?;
            target.insert("value".into(), value.clone());
        }
        "item" => {
            let qty = payload.get("qty").ok_or("物品历史载荷缺少目标数量")?;
            target.insert("qty".into(), qty.clone());
        }
        "item_batch" => {
            let items = payload.get("items").ok_or("批量物品历史载荷缺少目标列表")?;
            parse_item_batch(payload)?;
            target.insert("items".into(), items.clone());
        }
        "item_all" | "item_selection" => {
            let items = payload.get("items").ok_or("全库物品历史载荷缺少目标列表")?;
            parse_item_batch_with_limit(payload, ITEM_BATCH_HISTORY_LIMIT)?;
            target.insert("items".into(), items.clone());
        }
        "shop" => {
            let (name_en, price, qty) = parse_shop_history(payload)?;
            target.insert("name_en".into(), serde_json::json!(name_en));
            target.insert("price".into(), serde_json::json!(price));
            target.insert("qty".into(), serde_json::json!(qty));
        }
        "dwarf_training" => {
            let rows = payload.get("rows").ok_or("培养历史缺少快照")?;
            target.insert("rows".into(), rows.clone());
        }
        "dwarf_spawn" => {}
        // These snapshots are composed of a stable roster/save identity and
        // are rebuilt by their dedicated comparison module.  They still need
        // the kind match above so a wrong payload cannot advance the record.
        "dwarf" | "heal" | "backpack" => {}
        other => return Err(format!("未知的历史载荷类型：{other}")),
    }
    Ok(())
}

fn history_availability_after(
    was_undo: bool,
    has_undo_payload: bool,
    has_redo_payload: bool,
) -> (bool, bool) {
    if was_undo {
        (false, has_redo_payload)
    } else {
        (has_undo_payload, false)
    }
}

fn initial_history_availability(has_undo_payload: bool) -> (bool, bool) {
    (has_undo_payload, false)
}

fn push_history(
    kind: &str,
    title: String,
    before: String,
    after: String,
    undo: Option<serde_json::Value>,
    redo: Option<serde_json::Value>,
) {
    let id = next_history_id();
    let (undoable, redoable) = initial_history_availability(undo.is_some());
    let entry = HistoryRecord {
        details: Vec::new(),
        view: HistoryEntry {
            id,
            kind: kind.to_string(),
            title,
            before,
            after,
            at_ms: now_ms(),
            undoable,
            redoable,
            scope: None,
            review: None,
            verification_state: None,
            target: None,
        },
        undo,
        redo,
    };
    if let Ok(mut stack) = history().lock() {
        clear_history_redo(&mut stack);
        stack.push(entry);
        // 只保留最近 40 条，和原实现的上限一致
        while stack.len() > 40 {
            if stack.remove(0).view.target.is_some() {
                history_review::journal::save(&stack);
            }
        }
    }
}

/// 把一份历史载荷重新应用回游戏。载荷是当初写入用的同一组参数。
fn clear_history_redo(stack: &mut [HistoryRecord]) {
    for record in stack {
        record.view.redoable = false;
        record.redo = None;
    }
}

fn next_redo_entry(stack: &[HistoryRecord]) -> Option<&HistoryRecord> {
    stack.iter().find(|record| record.view.redoable)
}

fn apply_history_payload(payload: &serde_json::Value) -> Result<(), String> {
    let kind = payload
        .get("kind")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    match kind {
        "gold" => gold_session::replay(payload),
        "item" | "item_batch" | "item_all" | "item_selection" => stock_session::replay(payload),
        "shop" => {
            let (name_en, price, qty) = parse_shop_history(payload)?;
            let mut process = ctw_memory::LiveProcess::attach(GAME_EXE)
                .map_err(|error| format!("附加失败: {error}"))?;
            let base = process.base;
            let image = process.image_path();
            let mut game = ctw_game::Game::new(&mut process, base);
            let items = game.read_items(image.as_deref())?;
            let slot = items
                .iter()
                .find(|item| item.name_en.eq_ignore_ascii_case(&name_en))
                .map(|item| item.slot)
                .ok_or("商品不在当前扫描结果中，请重新扫描")?;
            write_shop_values(&mut game, slot, Some(price), Some(qty)).map(|_| ())
        }
        "dwarf_training" => dwarf_training::apply_history(payload),
        "dwarf" | "heal" => vital_session::replay(payload),
        "name" => dwarf_alias::replay(payload),
        _ => Err(format!("未知的历史载荷类型：{kind}")),
    }
}

/// Commit the direction change after a successful replay for records that do
/// not need a re-entry read. The payload is compared again while holding the
/// history lock so a concurrent edit cannot silently advance a different row.
fn commit_history_direction(
    id: u64,
    payload: &serde_json::Value,
    was_undo: bool,
) -> Result<(), String> {
    let mut stack = history().lock().map_err(|_| "历史记录不可用")?;
    let record = stack
        .iter_mut()
        .find(|record| record.view.id == id)
        .ok_or("操作记录已被清理")?;
    let current = if was_undo {
        record.undo.as_ref()
    } else {
        record.redo.as_ref()
    };
    if current != Some(payload) {
        return Err("历史载荷已变化，拒绝提交回退方向".into());
    }
    let (undoable, redoable) =
        history_availability_after(was_undo, record.undo.is_some(), record.redo.is_some());
    record.view.undoable = undoable;
    record.view.redoable = redoable;
    history_review::journal::save(&stack);
    Ok(())
}

/// If the replay succeeded but the optional re-entry identity read failed,
/// keep the history direction correct and leave the row explicitly pending.
/// This avoids reporting a clean success while allowing the same payload to
/// be applied again.
fn commit_history_after_reentry_error(
    id: u64,
    payload: &serde_json::Value,
    was_undo: bool,
    state: &str,
) -> Result<(), String> {
    let mut stack = history().lock().map_err(|_| "历史记录不可用")?;
    let record = stack
        .iter_mut()
        .find(|record| record.view.id == id)
        .ok_or("操作记录已被清理")?;
    let current = if was_undo {
        record.undo.as_ref()
    } else {
        record.redo.as_ref()
    };
    if current != Some(payload) {
        return Err("历史载荷已变化，拒绝提交回退方向".into());
    }
    if record.view.scope.as_deref() == Some("runtime") {
        let kind = record.view.kind.clone();
        let target = record
            .view
            .target
            .as_mut()
            .and_then(serde_json::Value::as_object_mut)
            .ok_or("操作记录缺少复核目标")?;
        update_history_reentry_target(target, &kind, payload)?;
        record.view.review = None;
        record.details.clear();
        record.view.verification_state = Some(state.to_string());
    }
    let (undoable, redoable) =
        history_availability_after(was_undo, record.undo.is_some(), record.redo.is_some());
    record.view.undoable = undoable;
    record.view.redoable = redoable;
    history_review::journal::save(&stack);
    Ok(())
}

/// `get_operation_history` —— 最新在前。
#[tauri::command(async)]
fn get_operation_history() -> serde_json::Value {
    match history_review::list() {
        Ok(list) => {
            serde_json::json!({"ok":true,"history":list,"journal_warning":history_review::journal::warning()})
        }
        Err(error) => serde_json::json!({"ok":false,"error":error}),
    }
}

/// `get_operation_history_state` —— 最近一条可撤销/可重做。
#[tauri::command(async)]
fn get_operation_history_state() -> serde_json::Value {
    let guard = match history().lock() {
        Ok(guard) => guard,
        Err(_) => return serde_json::json!({"ok": false, "error": "历史记录不可用"}),
    };
    let undo = guard
        .iter()
        .rev()
        .find(|row| row.view.undoable)
        .map(|row| row.view.clone());
    let redo = next_redo_entry(&guard).map(|row| row.view.clone());
    serde_json::json!({
        "ok": true,
        "undo": undo,
        "redo": redo,
        "history_count": guard.len()
    })
}

/// `undo_operation` —— 用记录的「前值」载荷还原。
#[tauri::command]
fn undo_operation(id: u64) -> serde_json::Value {
    let Ok(_operation_lock) = HISTORY_OPERATION_LOCK.lock() else {
        return serde_json::json!({"ok": false, "error": "历史操作正在退出"});
    };
    let payload = {
        let guard = match history().lock() {
            Ok(guard) => guard,
            Err(_) => return serde_json::json!({"ok": false, "error": "历史记录不可用"}),
        };
        match guard.iter().find(|row| row.view.id == id) {
            Some(row) if row.view.undoable => row.undo.clone(),
            Some(_) => return serde_json::json!({"ok": false, "error": "该操作当前不可撤销"}),
            None => return serde_json::json!({"ok": false, "error": "未找到操作记录"}),
        }
    };
    let Some(payload) = payload else {
        return serde_json::json!({"ok": false, "error": "该操作不可撤销"});
    };
    match apply_history_payload(&payload) {
        Ok(()) => {
            match refresh_history_reentry_source(id, "undo_pending_reentry", &payload, true) {
                Ok(true) => serde_json::json!({
                    "ok": true,
                    "verification_state": "undo_pending_reentry"
                }),
                Ok(false) => match commit_history_direction(id, &payload, true) {
                    Ok(()) => serde_json::json!({"ok": true}),
                    Err(error) => serde_json::json!({"ok": false, "applied": true, "error": error}),
                },
                Err(error) => serde_json::json!({
                    "ok": commit_history_after_reentry_error(
                        id, &payload, true, "undo_pending_reentry"
                    )
                    .is_ok(),
                    "applied": true,
                    "verification_warning": error
                }),
            }
        }
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

/// `redo_operation` —— 用记录的「后值」载荷重放。
#[tauri::command]
fn redo_operation(id: u64) -> serde_json::Value {
    let Ok(_operation_lock) = HISTORY_OPERATION_LOCK.lock() else {
        return serde_json::json!({"ok": false, "error": "历史操作正在退出"});
    };
    let payload = {
        let guard = match history().lock() {
            Ok(guard) => guard,
            Err(_) => return serde_json::json!({"ok": false, "error": "历史记录不可用"}),
        };
        match guard.iter().find(|row| row.view.id == id) {
            Some(row) if row.view.redoable => row.redo.clone(),
            Some(_) => return serde_json::json!({"ok": false, "error": "该操作当前不可重做"}),
            None => return serde_json::json!({"ok": false, "error": "未找到操作记录"}),
        }
    };
    let Some(payload) = payload else {
        return serde_json::json!({"ok": false, "error": "该操作不可重做"});
    };
    match apply_history_payload(&payload) {
        Ok(()) => match refresh_history_reentry_source(id, "pending_reentry", &payload, false) {
            Ok(true) => serde_json::json!({
                "ok": true,
                "verification_state": "pending_reentry"
            }),
            Ok(false) => match commit_history_direction(id, &payload, false) {
                Ok(()) => serde_json::json!({"ok": true}),
                Err(error) => serde_json::json!({"ok": false, "applied": true, "error": error}),
            },
            Err(error) => serde_json::json!({
                "ok": commit_history_after_reentry_error(
                    id, &payload, false, "pending_reentry"
                )
                .is_ok(),
                "applied": true,
                "verification_warning": error
            }),
        },
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

/// A manual edit has to match both the loaded world and the balance that
/// was shown when the edit was prepared.
#[tauri::command(rename_all = "snake_case")]
fn gold_apply_operation(
    pid: u32,
    world_session: String,
    expected: u32,
    operation: String,
    value: Option<f64>,
) -> serde_json::Value {
    gold_session::edit(
        pid,
        &world_session,
        &operation.to_ascii_lowercase(),
        value,
        Some(expected),
        true,
    )
    .unwrap_or_else(|error| serde_json::json!({"ok":false,"error":error}))
}

/// Quick addition intentionally uses the current balance of the same world.
#[tauri::command(rename_all = "snake_case")]
fn add_gold(pid: u32, world_session: String, delta: i64) -> serde_json::Value {
    if delta == 0 || delta.unsigned_abs() > 2_000_000_000 {
        return serde_json::json!({"ok": false, "error": "金币增量无效"});
    }
    gold_session::edit(pid, &world_session, "add", Some(delta as f64), None, true)
        .unwrap_or_else(|error| serde_json::json!({"ok":false,"error":error}))
}

#[derive(Serialize)]
struct ItemRow {
    name_en: String,
    name_cn: String,
    qty: i32,
    slot: String,
    /// CraftResource::ShopCost；0 表示这个物品没有标价
    shop_price: i32,
    /// CraftResource::ShopCount（一包多少个）
    shop_qty: i32,
    /// 配置里的手工分类优先，否则用 `categorize_item` 的启发式
    category: String,
}

#[derive(Serialize)]
struct ItemScan {
    ok: bool,
    pid: Option<u32>,
    world_session: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    catalog_token: Option<String>,
    /// 数组里一共有多少个槽
    slots: usize,
    /// 其中数量 > 0 的（界面上「N 项有库存」用这个）
    stocked: usize,
    error: Option<String>,
    items: Vec<ItemRow>,
}

/// `_categorize_item` —— 按用途优先、材料其次给物品分类。
///
/// 原实现用「token 集合 + 子串」两级匹配，26 条规则按顺序短路。
/// token 是把 id 按非字母数字切开的集合；`contains` 是整串子串匹配。
fn categorize_item(name_en: &str, display_name: &str) -> &'static str {
    let item_id = name_en.trim().to_lowercase();
    let tokens: std::collections::HashSet<&str> = item_id
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect();
    let has = |words: &[&str]| words.iter().any(|word| tokens.contains(*word));
    let contains = |parts: &[&str]| parts.iter().any(|part| item_id.contains(*part));
    let label_has = |words: &[&str]| words.iter().any(|word| display_name.contains(*word));

    if item_id.starts_with("ach_")
        || item_id.starts_with("m_")
        || [
            "mcompas",
            "mportal",
            "mlight",
            "mfire",
            "mforest",
            "mhorn",
            "mrain",
            "mcollect",
            "mexplosion",
            "mimp",
            "point_click",
        ]
        .contains(&item_id.as_str())
    {
        return "任务/特殊";
    }
    if item_id.ends_with("_skill") || has(&["skillbook", "skill"]) {
        return "技能书";
    }
    if item_id == "seed" || item_id.starts_with("seed_") || has(&["seed", "sapling"]) {
        return "种子/农业";
    }
    if has(&[
        "sword",
        "dagger",
        "club",
        "spear",
        "staff",
        "bow",
        "gun",
        "rifle",
        "pistol",
        "cannon",
        "flamethrower",
        "mace",
        "crossbow",
    ]) || item_id.ends_with("_axe")
        || contains(&["mstaff"])
    {
        return "武器";
    }
    if item_id.starts_with("axe_")
        || item_id.starts_with("pick_")
        || item_id.starts_with("chopper")
        || has(&[
            "tool",
            "bucket",
            "scissors",
            "saw",
            "fishing",
            "sieve",
            "grinding",
            "parachute",
            "ladder",
            "climbing",
            "shovel",
            "hoe",
            "trap",
        ])
    {
        return "工具";
    }
    if has(&[
        "helm", "helmet", "boots", "boot", "shield", "armor", "armour", "hat", "cloak", "shirt",
        "apron", "glove", "backpack", "bag",
    ]) {
        return "防具/装备";
    }
    if has(&["ring", "amulet", "talisman", "brooch", "belt"]) {
        return "配件/饰品";
    }
    if has(&["ammo", "arrow", "bolt", "bullet"])
        || item_id.starts_with("ammo")
        || contains(&["_ammo", "ammoh"])
        || item_id.ends_with("_arrow")
        || item_id.ends_with("_bolt")
    {
        return "弹药";
    }
    if has(&["potion", "elixir", "elexir", "scroll", "bandage"])
        || item_id.ends_with("_potion")
        || item_id.ends_with("_elixir")
        || item_id.ends_with("_elexir")
        || item_id.ends_with("_scroll")
        || item_id.starts_with("regen_")
        || item_id.starts_with("health_")
        || item_id.starts_with("healt_")
    {
        return "药水/消耗";
    }
    if item_id.starts_with("mana_")
        && !["mana_pylon", "mana_generator", "mana_expander"].contains(&item_id.as_str())
    {
        return "药水/消耗";
    }
    if has(&[
        "pylon",
        "generator",
        "expander",
        "portal",
        "rune",
        "spell",
        "crystal",
        "spark",
        "flame",
        "tunder",
        "magic",
    ]) {
        return "魔法/符文";
    }
    if has(&[
        "bed",
        "chair",
        "table",
        "sofa",
        "carpet",
        "lamp",
        "clock",
        "mirror",
        "vase",
        "bookshelf",
        "picture",
        "cushion",
        "curtain",
        "shelf",
        "garland",
        "flower",
        "decorative",
        "firework",
        "skin",
    ]) || contains(&["plant_pot"])
    {
        return "家具/装饰";
    }
    if has(&[
        "wall",
        "block",
        "door",
        "window",
        "torch",
        "barrel",
        "locker",
        "staging",
        "fence",
        "gate",
        "stair",
        "roof",
        "floor",
        "foundation",
        "workbench",
        "workshop",
        "warehouse",
        "storage",
        "platform",
        "pipe",
    ]) {
        return "建筑/设施";
    }
    if has(&["plant", "tree", "bush", "shrub"]) {
        return "家具/装饰";
    }
    if has(&[
        "apple",
        "berry",
        "berries",
        "tomato",
        "potato",
        "carrot",
        "beer",
        "wine",
        "tea",
        "coffee",
        "sugar",
        "bread",
        "flour",
        "egg",
        "milk",
        "cheese",
        "pumpkin",
        "mushroom",
        "soup",
        "cake",
        "pie",
        "jam",
        "juice",
        "salad",
        "fish",
        "cone",
        "tangerine",
        "blueberries",
        "cucumber",
        "rice",
    ]) {
        return "食物/饮品";
    }
    if has(&["ingot", "alloy"]) {
        return "金属/锭";
    }
    if has(&[
        "dirt",
        "sand",
        "stone",
        "coal",
        "iron",
        "silver",
        "gold",
        "mithril",
        "wood",
        "water",
        "steel",
        "cable",
        "cabel",
        "brick",
        "glass",
        "clay",
        "wool",
        "silk",
        "leather",
        "bone",
        "shell",
        "fur",
        "feather",
        "essence",
        "ink",
        "ore",
        "metal",
        "plastic",
        "wire",
        "board",
        "screw",
        "battery",
        "fuel",
        "reactor",
        "processor",
        "resonator",
    ]) {
        return "资源/材料";
    }
    if contains(&[
        "sword", "saber", "dagger", "spear", "mace", "club", "giantaxe", "catapult",
    ]) {
        return "武器";
    }
    if contains(&["compass", "trap", "fishingrod"]) {
        return "工具";
    }
    if contains(&[
        "wall",
        "door",
        "window",
        "arch",
        "bridge",
        "column",
        "collumn",
        "corrid",
        "ceiling",
        "facade",
        "tower",
        "camp",
        "hatch",
        "forge",
        "furnace",
        "kitchen",
        "laboratory",
        "smithy",
        "boiler",
        "station",
        "railway",
        "building",
        "blockage",
    ]) {
        return "建筑/设施";
    }
    if contains(&[
        "statue",
        "candle",
        "chandelier",
        "relief",
        "pennant",
        "aquarium",
        "bookcase",
        "clock",
        "wreath",
        "garland",
        "picture",
    ]) {
        return "家具/装饰";
    }
    if contains(&[
        "chitin", "claw", "horn", "slime", "soul", "brain", "bee", "beetle",
    ]) {
        return "资源/材料";
    }
    if label_has(&[
        "头盔", "护甲", "靴", "盾", "披风", "斗篷", "手套", "背包", "帽",
    ]) {
        return "防具/装备";
    }
    if label_has(&["戒指", "项链", "护符", "徽章"]) {
        return "配件/饰品";
    }
    if label_has(&[
        "弓", "剑", "匕首", "长矛", "矛", "法杖", "魔杖", "步枪", "手枪", "火炮", "锤", "木棒",
        "军刀", "巨斧", "弩炮",
    ]) {
        return "武器";
    }
    "其它"
}

/// `scan_all_items()`（v1 路径）—— 物品与配方页的数据源。
///
/// 返回游戏当前目录里的完整物品槽位。界面默认隐藏数量为零的项目，
/// 但完整目录必须由后端返回，才能让用户主动显示并编辑零库存物品。
#[tauri::command(async)]
fn read_items() -> ItemScan {
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(process) => process,
        Err(error) => {
            return ItemScan {
                ok: false,
                pid: None,
                world_session: None,
                catalog_token: None,
                slots: 0,
                stocked: 0,
                error: Some(format!("附加失败: {error}")),
                items: Vec::new(),
            }
        }
    };
    let pid = process.pid;
    let base = process.base;
    let image = process.image_path();
    let world = world_session::source(&mut process);
    let mut game = ctw_game::Game::new(&mut process, base);
    match game.read_items(image.as_deref()) {
        Ok(list) => {
            let world_session =
                world.filter(|token| world_session::source(&mut process).as_ref() == Some(token));
            let slots = list.len();
            let catalog_token = hidden_catalog::catalog_token(pid, &list);
            let config = read_config();
            let overrides = read_string_map(&config, "category_overrides");
            let file_root = local_data::runtime_root();
            let display_names = item_display_names_in(file_root.as_deref(), &config);
            let resource_metadata = resource_catalog::cached(file_root.as_deref());
            let stocked = list.iter().filter(|item| item.qty > 0).count();
            let mut ordered = list;
            ordered.sort_by_key(|item| {
                let key = item.name_en.to_ascii_lowercase();
                resource_metadata
                    .get(&key)
                    .map(|meta| (meta.order, meta.sequence))
                    .unwrap_or((i64::MAX, usize::MAX))
            });
            let items: Vec<ItemRow> = ordered
                .into_iter()
                .map(|item| {
                    let key_lower = item.name_en.to_lowercase();
                    let name_cn = display_names
                        .get(&key_lower)
                        .cloned()
                        .unwrap_or_else(|| item.name_en.clone());
                    let category = resource_catalog::display_category(
                        &key_lower, &name_cn, &overrides, &resource_metadata,
                    );
                    ItemRow {
                        name_en: item.name_en,
                        name_cn,
                        qty: item.qty,
                        slot: format!("0x{:X}", item.slot),
                        shop_price: item.shop_price,
                        shop_qty: item.shop_qty,
                        category,
                    }
                })
                .collect();
            ItemScan {
                ok: true,
                pid: Some(pid),
                world_session,
                catalog_token,
                slots,
                stocked,
                error: None,
                items,
            }
        }
        Err(reason) => ItemScan {
            ok: false,
            pid: Some(pid),
            world_session: None,
            catalog_token: None,
            slots: 0,
            stocked: 0,
            error: Some(reason),
            items: Vec::new(),
        },
    }
}

#[derive(Serialize)]
struct DwarfRow {
    #[serde(skip_serializing_if = "Option::is_none")]
    hero: Option<serde_json::Value>,
    max_satiety: f32,
    index: i32,
    address: String,
    /// 本地显示名优先，没有就用游戏原生名
    name: String,
    native_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    name_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name_hint: Option<serde_json::Value>,
    #[serde(skip)]
    gender_id: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    kill_count: Option<u32>,
    x: f32,
    y: f32,
    hp: Option<f32>,
    max_hp: Option<f32>,
    satiety: Option<f32>,
    gender: String,
}

#[derive(Serialize)]
struct DwarfScan {
    ok: bool,
    pid: Option<u32>,
    world_session: Option<String>,
    roster_key: Option<String>,
    count: usize,
    skipped: usize,
    warning: Option<String>,
    /// 管理器/vector 读不到时的原因；和"列表为空"是两回事。
    error: Option<String>,
    dwarves: Vec<DwarfRow>,
}

/// `scan_dwarves()`（v1 路径）—— 生物管理页的列表数据源。
#[tauri::command(async)]
fn read_dwarves() -> DwarfScan {
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(process) => process,
        Err(error) => {
            return DwarfScan {
                ok: false,
                pid: None,
                world_session: None,
                roster_key: None,
                count: 0,
                skipped: 0,
                warning: None,
                error: Some(format!("附加失败: {error}")),
                dwarves: Vec::new(),
            }
        }
    };
    read_dwarves_from(&mut process)
}

fn read_dwarves_from(process: &mut ctw_memory::LiveProcess) -> DwarfScan {
    let pid = process.pid;
    let base = process.base;
    let layout = ctw_game::read_layout::ReadLayout::for_build(process.read_only_build());
    if layout.steam.is_some() && layout.workers >= 0x7000_0000 {
        return DwarfScan {
            ok: false,
            pid: Some(pid),
            world_session: None,
            roster_key: None,
            count: 0,
            skipped: 0,
            warning: None,
            error: Some("当前版本居民管理器入口尚未确认".into()),
            dwarves: Vec::new(),
        };
    }
    let image = process.image_path();
    let world = map_dimensions(process, base).ok();
    let mut game = ctw_game::Game::new(process, base);
    match game.read_dwarf_roster(image.as_deref()) {
        Ok(roster) => {
            let skipped = roster.skipped();
            let mut warning = (skipped > 0).then(|| roster.summary());
            if skipped > 0 && roster.rows.is_empty() {
                return DwarfScan {
                    ok: false,
                    pid: Some(pid),
                    count: 0,
                    skipped,
                    error: warning,
                    world_session: None,
                    roster_key: None,
                    warning: None,
                    dwarves: Vec::new(),
                };
            }
            let kills = world_activity::personal_counts(&mut game, &roster, image.as_deref());
            let stable =
                world.filter(|&dims| skipped == 0 && map_source_unchanged(process, base, dims));
            let world_session = stable.map(|dims| world_session::identity(pid, base, dims));
            let roster_key = world_session
                .as_deref()
                .and_then(|token| vital_session::roster_key(token, &roster.rows));
            let mut rows = roster
                .rows
                .into_iter()
                .map(|dwarf| DwarfRow {
                    hero: dwarf.hero.map(|v|serde_json::json!({"id":v.id,"serial":v.serial,"title":v.title})),
                    max_satiety: dwarf.max_satiety,
                    index: dwarf.index,
                    address: format!("0x{:X}", dwarf.address),
                    name: dwarf.name.clone(),
                    name_key: None,
                    name_hint: None,
                    native_name: dwarf.name,
                    gender_id: dwarf.gender,
                    kill_count: kills.get(&dwarf.address).copied(),
                    x: dwarf.x,
                    y: dwarf.y,
                    hp: dwarf.hp,
                    max_hp: dwarf.max_hp,
                    satiety: dwarf.satiety,
                    gender: if dwarf.gender == 0 {
                        "男".to_string()
                    } else {
                        "女".to_string()
                    },
                })
                .collect::<Vec<_>>();
            if skipped == 0 {
                if let Some(dims) = stable {
                    if let Err(error) = dwarf_alias::apply(&mut rows, pid, dims) {
                        warning = Some(error);
                    }
                } else {
                    for row in &mut rows {
                        row.kill_count = None;
                    }
                    warning = Some("本次未确认稳定的地图来源，暂不使用本地昵称和个人计数".into());
                }
            }
            DwarfScan {
                ok: true,
                pid: Some(pid),
                world_session,
                roster_key,
                count: rows.len(),
                skipped,
                warning,
                error: None,
                dwarves: rows,
            }
        }
        Err(reason) => DwarfScan {
            ok: false,
            pid: Some(pid),
            world_session: None,
            roster_key: None,
            count: 0,
            skipped: 0,
            warning: None,
            error: Some(reason),
            dwarves: Vec::new(),
        },
    }
}

#[derive(Default, Serialize)]
struct Basics {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    world_session: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gold_restore: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mana_restore: Option<mana_session::Pair>,
    pid: Option<u32>,
    base: Option<u32>,
    layout: Option<String>,
    gold: Option<u32>,
    mana_current: Option<f32>,
    mana_max: Option<f32>,
    xp: Option<i32>,
    level: Option<i32>,
    xp_next: Option<i32>,
    level_start_xp: Option<i32>,
    timer_seconds: Option<f32>,
    /// 每个读失败的值都留一条原因，不用 0 冒充。
    errors: Vec<String>,
}

/// 基础功能页的四个值，一次附加全读完。
///
/// 对应 Python 的 `get_basic_state`：它把四个读取分别包在 try 里，
/// 一个失败不影响其它三个。这里同样分开收集错误。
#[tauri::command(async)]
fn read_basics() -> Basics {
    let (mut basics, _, restore) = gold_session::snapshot(
        || mana_session::snapshot(read_basics_raw),
        |r| (r.world_session.as_deref(), r.gold),
    );
    basics.gold_restore = restore;
    basics
}

fn read_basics_raw() -> Basics {
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(process) => process,
        Err(error) => return Basics::unavailable(None, format!("附加失败: {error}")),
    };
    let (base, pid, image) = (process.base, process.pid, process.image_path());
    let layout = ctw_game::read_layout::ReadLayout::for_build(process.read_only_build());
    if layout.steam.is_some() && layout.world >= 0x7000_0000 {
        return Basics::unavailable(Some(pid), "当前版本世界入口尚未确认".into());
    }
    let world = world_session::source(&mut process);
    let mut result = runtime_checks::read_basics_from(&mut process, base, pid, image.as_deref());
    result.world_session =
        world.filter(|id| world_session::source(&mut process).as_ref() == Some(id));
    result
}

// F004 / F005
const MANA_CONTROL_MAX: f64 = 100_000_000.0;
const MANA_MAX_LOCK_LIMIT: f64 = 10_000_000.0;

#[tauri::command]
fn get_mana_control_state() -> serde_json::Value {
    mana_session::read()
        .unwrap_or_else(|error| serde_json::json!({"ok":false,"state":"stale","error":error}))
}

#[tauri::command(rename_all = "snake_case")]
fn mana_apply_operation(
    pid: u32,
    world_session: String,
    expected_current: f32,
    expected_max: f32,
    operation: String,
    value: Option<f64>,
    restore_max: Option<f32>,
) -> serde_json::Value {
    world_session::World::new(pid, world_session)
        .and_then(|owner| {
            let expected = mana_session::Pair::new(expected_current, expected_max)?;
            mana_session::edit(
                owner,
                expected,
                &operation.to_ascii_lowercase(),
                value,
                None,
                restore_max,
            )
        })
        .unwrap_or_else(|error| serde_json::json!({"ok":false,"error":error}))
}

#[tauri::command(rename_all = "snake_case")]
fn mana_apply_max_operation(
    pid: u32,
    world_session: String,
    expected_current: f32,
    expected_max: f32,
    operation: String,
    value: Option<f64>,
    sync_current: Option<bool>,
) -> serde_json::Value {
    world_session::World::new(pid, world_session)
        .and_then(|owner| {
            let expected = mana_session::Pair::new(expected_current, expected_max)?;
            mana_session::edit(
                owner,
                expected,
                &operation.to_ascii_lowercase(),
                value,
                Some(sync_current.unwrap_or(false)),
                None,
            )
        })
        .unwrap_or_else(|error| serde_json::json!({"ok":false,"error":error}))
}

#[tauri::command]
fn get_mana_max_lock() -> serde_json::Value {
    let (world, _) = timer_session::context();
    let (_, mut maximum, _) = mana_session::status(world.as_ref());
    if !maximum.is_object() {
        return serde_json::json!({"ok":false,"error":"法力上限状态不可用"});
    }
    maximum["ok"] = true.into();
    maximum["pid"] = serde_json::json!(world.as_ref().map(|w| w.pid));
    maximum["world_session"] = serde_json::json!(world.as_ref().map(|w| &w.token));
    maximum
}

fn set_mana_rule(
    pid: u32,
    token: String,
    which: mana_session::Switch,
    enabled: bool,
) -> serde_json::Value {
    world_session::World::new(pid, token)
        .and_then(|owner| mana_session::configure(owner, which, enabled))
        .unwrap_or_else(|error| serde_json::json!({"ok":false,"error":error}))
}

#[tauri::command(rename_all = "snake_case")]
fn set_mana_max_lock(
    pid: u32,
    world_session: String,
    enabled: bool,
    target: Option<f64>,
) -> serde_json::Value {
    set_mana_rule(
        pid,
        world_session,
        mana_session::Switch::Maximum(target),
        enabled,
    )
}

/// 无边框窗口没有系统标题栏，拖动和缩放必须自己发起。///
/// 走 `#[tauri::command]` 而不是 JS 里的 `window.__TAURI__.window`：
/// 全局 API 里那个对象不一定存在，而 `invoke` 这条链路已经验证过。
#[tauri::command]
fn minimize_window(window: tauri::Window) -> Result<(), String> {
    window.minimize().map_err(|e| e.to_string())
}

/// 最小化/最大化/关闭都走命令，不走 JS 的 `window.__TAURI__.window` ——
/// 那个全局对象在无边框窗口下不一定存在，之前最小化和最大化点了没反应就是这个原因。
#[tauri::command]
fn toggle_maximize_window(window: tauri::Window) -> Result<bool, String> {
    let maximized = window.is_maximized().map_err(|e| e.to_string())?;
    if maximized {
        window.unmaximize().map_err(|e| e.to_string())?;
    } else {
        window.maximize().map_err(|e| e.to_string())?;
    }
    Ok(!maximized)
}

/// These commands use fixed project URLs, never a URL supplied by the WebView.
#[tauri::command]
fn open_project_repository() -> Result<(),String> {
    open_project_page("https://github.com/dszwamn/CraftWorldModifier")
}

#[tauri::command]
fn open_project_releases() -> Result<(),String> {
    open_project_page("https://github.com/dszwamn/CraftWorldModifier/releases/latest")
}

fn open_project_page(url: &'static str) -> Result<(),String> {
    #[cfg(windows)]
    {
        use windows::core::{w, HSTRING, PCWSTR};
        use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        let address=HSTRING::from(url);
        // SAFETY: both supported targets above are static HTTPS links.
        let result=unsafe {ShellExecuteW(None,w!("open"),&address,PCWSTR::null(),PCWSTR::null(),SW_SHOWNORMAL)};
        if result.0 as usize > 32 {return Ok(());}
    }
    Err("无法打开默认浏览器，请复制项目地址。".into())
}

#[tauri::command]
fn close_window(window: tauri::Window) -> Result<(), String> {
    window.close().map_err(|e| e.to_string())
}

#[tauri::command]
fn start_drag(window: tauri::Window) -> Result<(), String> {
    window.start_dragging().map_err(|e| e.to_string())
}

#[tauri::command]
fn start_resize(window: tauri::Window, direction: String) -> Result<(), String> {
    use tauri_runtime::ResizeDirection;
    let dir = match direction.as_str() {
        "North" => ResizeDirection::North,
        "South" => ResizeDirection::South,
        "East" => ResizeDirection::East,
        "West" => ResizeDirection::West,
        "NorthEast" => ResizeDirection::NorthEast,
        "NorthWest" => ResizeDirection::NorthWest,
        "SouthEast" => ResizeDirection::SouthEast,
        "SouthWest" => ResizeDirection::SouthWest,
        other => return Err(format!("未知方向 {other}")),
    };
    window.start_resize_dragging(dir).map_err(|e| e.to_string())
}

// ── F031 资源隐藏与恢复 ──────────────────────────────────────────────
// 交接文档：Game = [base+0xDC3628]，World = [Game+0x30]，
// 资源向量首尾在 World+0x1C/+0x20，元素步长 0x290。
// 隐藏条件：Allow(+0x190)==0 且 ShopCount(+0x194)>0。恢复只改 Allow 一个字节。

/// 定位当前世界的资源表，返回 (begin, end, count)。
fn resolve_resource_table<M: ctw_memory::MemorySource>(
    game: &mut ctw_game::Game<'_, M>,
) -> Result<(u32, u32, u32), String> {
    let base = game.base;
    let game_ptr = game
        .peek_i32(base.wrapping_add(game.reads.game))
        .unwrap_or(0) as u32;
    if !(0x10000..0xFFF0_0000).contains(&game_ptr) {
        return Err("游戏对象指针无效（可能未进入存档）".to_string());
    }
    let world = game.peek_i32(game_ptr.wrapping_add(0x30)).unwrap_or(0) as u32;
    if !(0x10000..0xFFF0_0000).contains(&world) {
        return Err("世界对象指针无效".to_string());
    }
    let begin = game.peek_i32(world.wrapping_add(0x1C)).unwrap_or(0) as u32;
    let end = game.peek_i32(world.wrapping_add(0x20)).unwrap_or(0) as u32;
    if begin == 0 || end <= begin {
        return Err("资源向量结构无效".to_string());
    }
    if (end - begin) % game.reads.resource_size != 0 {
        return Err("当前构建的资源表长度不匹配".into());
    }
    let count = (end - begin) / game.reads.resource_size;
    if game.reads.steam.is_some() && game.peek_i32(base + game.reads.world) != Some(world as i32) {
        return Err("资源所属世界已变化，请刷新".into());
    }
    if count == 0 || count > ctw_game::item_offsets::MAX_SLOTS {
        return Err(format!("资源数量异常：{count} 项"));
    }
    Ok((begin, end, count))
}

/// 列出被隐藏的资源（Allow==0 且 ShopCount>0）。
#[tauri::command]
fn get_hidden_resources() -> serde_json::Value {
    hidden_resource_view(false)
}

fn hidden_resource_view(with_inventory: bool) -> serde_json::Value {
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("附加失败: {error}")});
        }
    };
    let (base, pid) = (process.base, process.pid);
    let image = process.image_path();
    let world = world_session::source(&mut process);
    let mut game = ctw_game::Game::new(&mut process, base);
    let (begin, end, count) = match resolve_resource_table(&mut game) {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let config = read_config();
    let names = item_display_names_in(local_data::runtime_root().as_deref(), &config);
    let mut rows: Vec<serde_json::Value> = Vec::new();
    let mut mismatched = 0u32;
    for index in 0..count {
        let slot = begin.wrapping_add(index.wrapping_mul(game.reads.resource_size));
        let id = game
            .peek_i32(slot.wrapping_add(ctw_game::item_offsets::RESOURCE_ID))
            .unwrap_or(-1);
        if id != index as i32 {
            mismatched += 1;
            continue;
        }
        let Some(allow) = game
            .peek_bytes(slot + game.reads.shop - 4, 1)
            .and_then(|v| v.first().copied())
        else {
            return serde_json::json!({"ok":false,"error":"无法完整读取资源可见性，请刷新"});
        };
        let Some(shop_count) = game.peek_i32(slot.wrapping_add(game.reads.shop)) else {
            return serde_json::json!({"ok":false,"error":"无法完整读取资源包量，请刷新"});
        };
        if allow != 0 || shop_count <= 0 {
            continue;
        }
        let name_en = game.resource_name(slot);
        let key = name_en.to_lowercase();
        let name_cn = names.get(&key).cloned().unwrap_or_else(|| name_en.clone());
        rows.push(serde_json::json!({
            "index": index,
            "id": name_en,
            "name": name_cn,
            "shop_count": shop_count,
        }));
    }
    if mismatched > 0 {
        return serde_json::json!({
            "ok": false,
            "error": format!("资源表里有 {mismatched} 项 ID 与下标不符，定位可能失效"),
            "mismatched": mismatched,
        });
    }
    let mut view = serde_json::json!({
        "ok": true,
        "total": count,
        "hidden_count": rows.len(),
        "pid": pid,
        "rows": rows,
        "note": "显示本局标记为隐藏且有每包数量的资源。标价不能证明商店当前有货。",
    });
    if with_inventory {
        let items = game.read_items(image.as_deref());
        hidden_catalog::enrich(&mut view, items, begin, game.reads.resource_size);
    }
    if resolve_resource_table(&mut game) != Ok((begin, end, count)) {
        return serde_json::json!({"ok":false,"error":"读取期间本局资源目录发生变化，请刷新"});
    }
    if let Some(token) = world {
        if world_session::source(&mut process).as_ref() != Some(&token) {
            return serde_json::json!({"ok":false,"error":"读取期间已切换世界，请刷新"});
        }
        view["world_session"] = serde_json::json!(token);
        if let Some(catalog) = view["catalog_token"].as_str() {
            let source = stock_session::Source::new(pid, token, catalog.to_string());
            view["shown"] = visibility_session::shown(&source);
        }
    }
    view
}

#[tauri::command(rename_all = "snake_case")]
fn set_resource_visibility(
    source: stock_session::Source,
    indices: Vec<u32>,
    visible: bool,
) -> serde_json::Value {
    let mode = if visible {
        visibility_session::Mode::Show
    } else {
        visibility_session::Mode::Restore
    };
    visibility_session::run(source, indices, mode)
}

// ── F023 生物扫描与批量生命归零 ──────────────────────────────────────
// 交接文档：EnemyManager 在 [base+0xDC3604]，向量首尾 +0x24/+0x28，
// 每条 4 字节指针。标准生物健康在「完整对象」+0x190/+0x1C0（SecureFloat），
// 熊/树人/兽人首领/巨魔是子对象，健康在 entry-0x44/-0x40（普通 float）。

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CreatureSelection {
    entry: String,
    object: String,
    vtable: String,
    id: String,
    category: String,
    creature_token: String,
}

#[derive(Debug, Clone)]
struct PreparedCreatureTarget {
    entry: String,
    hp_addr: u32,
    secure: bool,
    // 只保存实际会变动的字节。第二份生命写入失败时也能恢复第一份。
    before_bytes: Vec<u8>,
}

fn restore_creature_targets<M: ctw_memory::MemorySource>(
    game: &mut ctw_game::Game<'_, M>,
    targets: &[PreparedCreatureTarget],
) -> bool {
    let mut restored = true;
    for target in targets.iter().rev() {
        let bytes = target.before_bytes.as_slice();
        if game.peek_bytes(target.hp_addr, bytes.len()).as_deref() != Some(bytes)
            && (game.poke_bytes(target.hp_addr, bytes).is_err()
                || game.peek_bytes(target.hp_addr, bytes.len()).as_deref() != Some(bytes))
        {
            restored = false;
        }
    }
    restored
}

fn parse_creature_address(raw: &str, field: &str) -> Result<u32, String> {
    let text = raw.trim();
    let text = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    let value = u32::from_str_radix(text, 16).map_err(|_| format!("{field} 地址格式无效"))?;
    if !ctw_game::valid_runtime_pointer(value as i32) {
        return Err(format!("{field} 地址不在合法范围"));
    }
    Ok(value)
}

/// 把选中生物的生命写为 0。先绑定同一世界和同一批对象，再一次性写入。
/// 任一目标预检查失败或写后读回失败，整批恢复到写入前的值。
#[tauri::command(async, rename_all = "snake_case")]
fn set_creature_health_batch(
    pid: u32,
    world_session: String,
    creatures: Vec<CreatureSelection>,
) -> serde_json::Value {
    if creatures.is_empty() {
        return serde_json::json!({"ok": false, "error": "没有选中生物"});
    }
    if creatures.len() > ctw_game::creatures::creature_offsets::ENEMY_MAX_ENTRIES as usize {
        return serde_json::json!({"ok": false, "error": "选中的生物数量异常"});
    }
    let owner = match world_session::World::new(pid, world_session) {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error}),
    };
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("附加失败: {error}")});
        }
    };
    if process.pid != owner.pid {
        return serde_json::json!({"ok": false, "error": "游戏进程已变化，请刷新生物列表"});
    }
    if !ctw_memory::supports_steam_write(process.read_only_build()) {
        return serde_json::json!({
            "ok": false,
            "read_only": true,
            "error": "当前游戏版本仅支持读取生物数据"
        });
    }
    if let Err(error) = owner.check(&mut process) {
        return serde_json::json!({"ok": false, "error": error});
    }

    let _frame = match process.suspend() {
        Ok(frame) => frame,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("无法暂停游戏帧: {error}"), "rolled_back": true})
        }
    };
    let base = process.base;
    let registry = if creatures.iter().any(|row| row.entry.starts_with("observed-")) {
        match pets::animals::batch_roster(&mut process) {
            Ok(rows) => rows,
            Err(error) => return serde_json::json!({"ok":false,"error":error,"rolled_back":true}),
        }
    } else {
        Default::default()
    };
    commit_creature_batch(&mut process, base, &owner, &creatures, &registry, |p| owner.check(p))
}

// 正式入口在同一暂停帧内完成两次本局检查、身份扫描、快照和写后核对。
// 测试时允许使用只保留本地差异的内存副本，避免清除玩家世界中的生物。
fn commit_creature_batch<M: ctw_memory::MemorySource>(
    process: &mut M,
    base: u32,
    owner: &world_session::World,
    creatures: &[CreatureSelection],
    registry: &pets::animals::RegistryTargets,
    check: impl Fn(&mut M) -> Result<(), String>,
) -> serde_json::Value {
    if let Err(error) = check(process) {
        return serde_json::json!({"ok": false, "error": error, "rolled_back": true});
    }
    let mut game = ctw_game::Game::new(process, base);
    let (current_rows, _unknown) = match game.scan_creatures_with_diagnostics() {
        Ok(value) => value,
        Err(error) => return serde_json::json!({"ok": false, "error": error, "rolled_back": true}),
    };
    let mut seen = std::collections::HashSet::new();
    let mut targets = Vec::with_capacity(creatures.len());
    let mut health_addresses = std::collections::HashSet::new();
    let by_entry: std::collections::HashMap<_, _> =
        current_rows.iter().map(|row| (row.entry, row)).collect();
    for selected in creatures {
        if selected.entry.starts_with("observed-") {
            let Some(member) = registry.get(&selected.entry).filter(|m| &m.pick == selected) else {
                return serde_json::json!({"ok":false,"error":"生物不在本局名单中或身份已变化，请刷新列表","rolled_back":true});
            };
            let hp_addr = member.hp_addr;
            if !matches!(selected.category.as_str(), "monster" | "other")
                || !health_addresses.insert(hp_addr)
                || !game.read_secure_float(hp_addr, 0., 10_000., 0.05).is_some_and(|v| v > 0.)
            {
                return serde_json::json!({"ok":false,"error":"目标重复或生命值已变化，请刷新列表","rolled_back":true});
            }
            let Some(before_bytes) = game.peek_bytes(hp_addr, 8) else {
                return serde_json::json!({"ok":false,"error":"无法保存生命快照，未执行","rolled_back":true});
            };
            targets.push(PreparedCreatureTarget {
                entry: selected.entry.clone(),
                hp_addr,
                secure: true,
                before_bytes,
            });
            continue;
        }
        let entry = match parse_creature_address(&selected.entry, "条目") {
            Ok(value) => value,
            Err(error) => {
                return serde_json::json!({"ok": false, "error": error, "rolled_back": true})
            }
        };
        if !seen.insert(entry) {
            return serde_json::json!({"ok": false, "error": "选中的生物条目重复", "rolled_back": true});
        }
        let expected_object = match parse_creature_address(&selected.object, "对象") {
            Ok(value) => value,
            Err(error) => {
                return serde_json::json!({"ok": false, "error": error, "rolled_back": true})
            }
        };
        let expected_vtable = match parse_creature_address(&selected.vtable, "vtable") {
            Ok(value) => value,
            Err(error) => {
                return serde_json::json!({"ok": false, "error": error, "rolled_back": true})
            }
        };
        let Some(row) = by_entry.get(&entry).copied() else {
            return serde_json::json!({"ok": false, "error": "生物条目已离开或列表已变化，请刷新", "rolled_back": true});
        };
        if row.object != expected_object
            || row.vtable_rva != expected_vtable
            || row.id != selected.id
            || row.category != selected.category
            || ctw_game::creatures::creature_token(row) != selected.creature_token
        {
            return serde_json::json!({"ok": false, "error": "生物身份已变化，请刷新列表", "rolled_back": true});
        }
        if row.category != "monster" && row.category != "other" {
            return serde_json::json!({"ok": false, "error": "选中的类别不允许归零", "rolled_back": true});
        }
        if !row.editable {
            return serde_json::json!({"ok": false, "error": "生物位置或生命值未确认，请刷新列表", "rolled_back": true});
        }
        let (hp_addr, secure) = match game.creature_health_target(entry) {
            Ok(value) => value,
            Err(error) => {
                return serde_json::json!({"ok": false, "error": error, "rolled_back": true})
            }
        };
        if !health_addresses.insert(hp_addr) {
            return serde_json::json!({"ok":false,"error":"多个目标指向同一个生物，请刷新列表","rolled_back":true});
        }
        let Some(before_bytes) = game.peek_bytes(hp_addr, if secure { 8 } else { 4 }) else {
            return serde_json::json!({"ok":false,"error":"无法保存生命快照，未执行","rolled_back":true});
        };
        targets.push(PreparedCreatureTarget {
            entry: format!("0x{entry:X}"),
            hp_addr,
            secure,
            before_bytes,
        });
    }
    for (index, target) in targets.iter().enumerate() {
        let written = if target.secure {
            game.write_secure_float(target.hp_addr, 0.0).is_some()
        } else {
            game.poke_bytes(target.hp_addr, &0.0f32.to_le_bytes())
                .is_ok()
        };
        if !written {
            let rolled_back = restore_creature_targets(&mut game, &targets[..=index]);
            return serde_json::json!({"ok": false, "zeros": 0, "failures": [{"entry": target.entry, "error": "写入失败"}], "rolled_back": rolled_back});
        }
    }
    for target in &targets {
        let verified = if target.secure {
            game.read_secure_float(target.hp_addr, -1.0, 1.0e7, 0.05) == Some(0.0)
        } else {
            game.peek_bytes(target.hp_addr, 4)
                .is_some_and(|bytes| bytes == 0.0f32.to_le_bytes())
        };
        if !verified {
            let rolled_back = restore_creature_targets(&mut game, &targets);
            return serde_json::json!({"ok": false, "zeros": 0, "failures": [{"entry": target.entry, "error": "读回不一致"}], "rolled_back": rolled_back});
        }
    }
    drop(game);
    if let Err(error) = check(process) {
        let mut game = ctw_game::Game::new(process, base);
        let rolled_back = restore_creature_targets(&mut game, &targets);
        return serde_json::json!({"ok": false, "zeros": 0, "failures": [{"error": error}], "rolled_back": rolled_back});
    }
    serde_json::json!({
        "ok": true,
        "pid": owner.pid,
        "world_session": owner.token,
        "zeros": targets.len(),
        "verified": true,
        "failures": [],
        "note": "写前核对进程、本局与生物身份；写后整批读回校验"
    })
}

#[cfg(test)]
mod creature_batch_tests;

/// 扫描当前存档里真实存在的房间（World::UnderRoom 向量）。
///
/// 读取同一世界的登记区域、前景、内层和独立对象，仅返回定位参考。
#[tauri::command(async)]
fn scan_map_structures() -> serde_json::Value {
    scan_rooms_with_frame(None)
}

fn scan_rooms_with_frame(frame: Option<&mut Option<room_history::Frame>>) -> serde_json::Value {
    use serde_json::{json, Value};
    let mut process = match ctw_memory::LiveProcess::attach(GAME_EXE) {
        Ok(handle) => handle,
        Err(error) => {
            return serde_json::json!({"ok": false, "error": format!("附加失败: {error}")});
        }
    };
    let base = process.base;
    let dims = match map_dimensions(&mut process, base) {
        Ok(dims) => dims,
        Err(error) => return json!({"ok":false,"state":"stale","error":error}),
    };
    let (map_data, _, width, height, world_width, world_height) = dims;
    let mut game = ctw_game::Game::new(&mut process, base);
    match game.scan_rooms(width, height) {
        Ok(rows) => {
            let materials = |p: &mut ctw_memory::LiveProcess| {
                runtime_checks::read_layers(p, base, dims).map(|layers| {
                    layers
                        .front
                        .into_iter()
                        .zip(layers.w2)
                        .map(|(front, inner)| (front as u16, inner as u16))
                        .collect::<Vec<_>>()
                })
            };
            let tiles = match materials(&mut process) {
                Ok(data) => data,
                Err(error) => return json!({"ok":false,"state":"stale","error":error}),
            };
            let object_scan = match world_objects::scan_from(&mut process, dims, Some(false), true)
            {
                Ok(data) => data,
                Err(error) => return json!({"ok":false,"state":"stale","error":error}),
            };
            let signature = map_signature(map_data, width, height, world_width, world_height);
            let world_id = object_scan
                .get("world_session")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let Some(objects) = world_objects::complete_scan(&object_scan, process.pid, &signature)
            else {
                return json!({"ok":false, "state":"stale",
                    "error":"独立对象扫描不完整或地图已变化，请重新扫描"});
            };
            let list: Vec<serde_json::Value> = rows
                .iter()
                .map(|room| {
                    let (col, row, span_width, span_height) = ctw_structure::span_bounds(
                        room.anchor_col as f64,
                        room.anchor_row as f64,
                        room.span_width as f64,
                        room.span_height as f64,
                        width as i64,
                        height as i64,
                    )
                    .unwrap_or((
                        room.col as i64,
                        room.row as i64,
                        room.width as i64,
                        room.height as i64,
                    ));
                    let candidate =
                        json!({"col": col, "row": row, "width": span_width, "height": span_height});
                    let mut value = serde_json::json!({
                        "col": room.col,
                        "row": room.row,
                        "width": room.width,
                        "height": room.height,
                        "center_col": room.center_col,
                        "center_row": room.center_row,
                        "opened": room.opened,
                        "record_index": room.record_index,
                        "native_record_index": room.record_index,
                        "native_type": room.native_type,
                        "native_anchor_col": room.center_col,
                        "native_anchor_row": room.center_row,
                        "native_span_width": room.width,
                        "native_span_height": room.height,
                        "source": "native-room-container",
                        "name": format!("原生登记区域 {}", room.record_index + 1),
                        "candidate_bounds": candidate,
                        "bounds_source": room.bounds_source,
                        "address": format!("0x{:X}", room.address),
                    });
                    if let Ok(Value::Object(occupancy)) = ctw_structure::estimate_native_occupancy(
                        &tiles,
                        width as usize,
                        height as usize,
                        col as usize,
                        row as usize,
                        span_width as usize,
                        span_height as usize,
                    ) {
                        if let Some(object) = value.as_object_mut() {
                            object.extend(occupancy);
                        }
                    }
                    value
                })
                .collect();
            let config = read_config();
            let groups = config
                .get("map_structure_observations")
                .and_then(Value::as_object);
            let map_key = if groups.is_some_and(|value| !value.is_empty()) {
                structure_identity::unique_save_key(
                    &process,
                    width,
                    height,
                    world_width,
                    world_height,
                )
            } else {
                None
            };
            let (verified, stale_count) = structure_identity::verified_observations(
                groups,
                map_key.as_deref(),
                &list,
                objects,
                &tiles,
                width,
                height,
            );
            let (mut structures, empty_records) =
                match ctw_structure::display_regions(&list, objects, &verified) {
                    Ok(result) => result,
                    Err(error) => {
                        return json!({"ok": false, "state": "failed", "error": error.to_string()})
                    }
                };
            world_objects::bind_room_anchors(&mut structures, objects, process.pid, &signature);
            let reference = save_map::lookup(&tiles, width as usize);
            let matches = portal_room::match_templates(
                &mut structures,
                &list,
                &tiles,
                width as usize,
                &process,
                &reference,
            );
            world_objects::classify_structure_ownership(&mut structures);
            for item in &mut structures {
                if let Some(key) = room_history::key(item, process.pid, &signature) {
                    item["review_key"] = json!(key);
                }
                if let Some(object) = item.as_object_mut() {
                    object.insert("can_delete".into(), json!(false));
                }
            }
            let current_rooms = ctw_game::Game::new(&mut process, base).scan_rooms(width, height);
            let current_objects = world_objects::scan_from(&mut process, dims, Some(false), true);
            let consistent = current_objects
                .as_ref()
                .ok()
                .and_then(|s| world_objects::complete_scan(s, process.pid, &signature))
                .is_some_and(|now| world_objects::same_anchors(objects, now));
            if current_rooms.as_ref().ok() != Some(&rows)
                || !consistent
                || world_session::source(&mut process) != world_id
                || !materials(&mut process).is_ok_and(|now| {
                    // Whole-map observations also compare changes outside registered rooms.
                    if frame.is_some() {
                        tiles == now
                    } else {
                        room_templates::unchanged_regions(&list, &tiles, &now, width as usize)
                    }
                })
                || !map_source_unchanged(&mut process, base, dims)
            {
                return json!({"ok": false, "state": "stale",
                    "error": "扫描期间地图、房间图层或对象已变化，请重新扫描"});
            }
            if let Some(target) = frame {
                *target = room_history::snapshot(
                    width as usize,
                    height as usize,
                    &tiles,
                    &reference.names,
                    objects,
                    &signature,
                    process.pid,
                );
            }
            serde_json::json!({
                "ok": true,
                "count": list.len(),
                "map_width": width,
                "map_height": height,
                "rooms": list.iter().map(|entry| {
                    let mut item = entry.clone();
                    if let Some(object) = item.as_object_mut() { object.remove("_live_cells"); }
                    item
                }).collect::<Vec<_>>(),
                "structures": structures,
                "empty_records": empty_records,
                "pid":process.pid,
                "world_session":world_id,
                "signature":signature,
                "template_match_count":structures.iter().filter(|row|row["occupancy_state"]=="template").count(),
                "object_candidate_count":structures.iter().filter(|row|row["object_candidate"].is_object()).count(),
                "layer_candidate_count":structures.iter().filter(|r|r["layer_candidates"].is_array()).count(),
                "template_error":matches.err(),
                "material_source":reference.summary(),
                "verified_instance_count": verified.len(),
                "stale_observation_count": stale_count,
                "save_identity_state": if map_key.is_some() { "unique_path" } else { "unavailable" },
                "note": "房间登记仅用于对照，删除范围通过本局逐层与附属对象核对确定",
            })
        }
        Err(error) => serde_json::json!({"ok": false, "error": error}),
    }
}

#[cfg(test)]
mod live_structure_scan_tests {
    #[test]
    fn read_live_structures_when_requested() {
        if std::env::var_os("CTW_LIVE_STRUCTURE_SCAN").is_none() {
            return;
        }
        let connection = super::connection_status();
        assert!(ctw_memory::supports_steam_read(connection.read_only_build));
        let result = super::scan_map_structures();
        assert_eq!(result["ok"], true, "{}", result["error"]);
        assert_eq!(result["pid"].as_u64(), connection.pid.map(u64::from));
        assert_eq!(result["count"], result["rooms"].as_array().unwrap().len());
        if std::env::var_os("CTW_UI_FIXTURES").is_some() {
            println!("CTW_ROOMS={result}");
        }
        eprintln!("report: material source = {}", result["material_source"]);
        eprintln!(
            "structure: registered={} displayed={} template={} candidate={} empty={} error={}",
            result["count"],
            result["structures"].as_array().unwrap().len(),
            result["template_match_count"],
            result["object_candidate_count"],
            result["empty_records"].as_array().unwrap().len(),
            result["template_error"]
        );
        for row in result["structures"].as_array().unwrap() {
            let objects: Vec<_> = row["linked_objects"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|obj| (&obj["id"], &obj["col"], &obj["row"]))
                .collect();
            if let Some(candidates) = row["layer_candidates"].as_array() {
                assert!(row["template_match"].is_null());
                for candidate in candidates {
                    eprintln!(
                        "report: candidate record={} file={} variant={} layers={}/{} diff={}",
                        candidate["record_index"],
                        candidate["file"],
                        candidate["variant"],
                        candidate["matched"],
                        candidate["total"],
                        candidate["differences"].as_array().unwrap().len()
                    );
                }
            }
            if let Some(m) = row["template_match"].as_object() {
                eprintln!(
                    "report: record={} variant={} front={} inner={} both={} other={}",
                    m["record_index"],
                    m.get("variant").unwrap_or(&serde_json::Value::Null),
                    m["front_only"],
                    m["inner_only"],
                    m["both"],
                    m["other_layers"]
                );
            }
            eprintln!(
                "region: {} type={} bounds={} {} cells={} objects={} match={} candidate={}",
                row["record_index"],
                row["native_type"],
                row["candidate_bounds"],
                row["occupancy_state"],
                row["occupied_cells"],
                serde_json::json!(objects),
                row["template_match"]["file"],
                row["object_candidate"]["file"]
            );
        }
        println!(
            "房间登记 {}，结构区域 {}，已复核 {}，存档身份 {}",
            result["count"],
            result["structures"].as_array().unwrap().len(),
            result["verified_instance_count"],
            result["save_identity_state"]
        );
        assert!(result["structures"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["can_delete"] == false));
        assert!(result["structures"].as_array().unwrap().iter().all(|row| {
            row["session_anchors"] == true
                && row["anchor_binding_basis"] == "id+anchor+unique-address"
                && row["anchor_binding_count"].as_u64().is_some()
                && row["anchor_ambiguous_count"].as_u64().is_some()
                && row["anchor_unmatched_count"].as_u64().is_some()
                && row["ownership_state"].as_str().is_some()
                && row["ownership_basis"].as_str().is_some()
                && row["expected_object_count"].as_u64().is_some()
                && row["matched_expected_object_count"].as_u64().is_some()
                && row["extra_linked_object_count"].as_u64().is_some()
                && row["deletion_ready"] == false
                && matches!(
                    row["anchor_binding_state"].as_str(),
                    Some("unique")
                        | Some("partial")
                        | Some("unconfirmed")
                        | Some("no-linked-objects")
                )
        }));
    }
}

#[cfg(test)]
mod current_core_live_tests {
    /// 在当前 Steam 版本上验证一条完整的技能升级闭环。
    ///
    /// 测试只在显式设置 CTW_LIVE_CORE_TESTS 时运行，成功后把四项全局技能
    /// 恢复到调用前的快照，避免给测试存档留下变化。
    #[test]
    #[ignore = "需要正在运行的 Steam 27501645 世界，成功后恢复技能快照"]
    fn current_steam_skill_upgrade_round_trip() {
        if std::env::var_os("CTW_LIVE_CORE_TESTS").is_none() {
            return;
        }
        let before = super::get_skills();
        assert_eq!(before["ok"], true, "读取技能失败：{before}");
        let snapshot = [
            before["prod"].as_i64().unwrap() as i32,
            before["harden"].as_i64().unwrap() as i32,
            before["mana"].as_i64().unwrap() as i32,
            before["educ"].as_i64().unwrap() as i32,
        ];

        let target = [snapshot[0] + 1, snapshot[1], snapshot[2], snapshot[3]];
        let result = super::apply_skill_targets(target[0], target[1], target[2], target[3],super::read_library_state().unwrap());
        assert_eq!(result["ok"], true, "当前版本技能写入失败：{result}");
        assert_eq!(
            result["levels"].as_array().map(|rows| rows
                .iter()
                .map(|v| v.as_i64().unwrap() as i32)
                .collect::<Vec<_>>()),
            Some(target.to_vec()),
            "技能写入读回失败：{result}"
        );

        let restore =
            super::apply_skill_targets(snapshot[0], snapshot[1], snapshot[2], snapshot[3],super::read_library_state().unwrap());
        assert_eq!(restore["ok"], true, "技能快照恢复失败：{restore}");
        let after = super::get_skills();
        assert_eq!(after["ok"], true, "恢复后读取技能失败：{after}");
        assert_eq!(
            [
                after["prod"].as_i64().unwrap() as i32,
                after["harden"].as_i64().unwrap() as i32,
                after["mana"].as_i64().unwrap() as i32,
                after["educ"].as_i64().unwrap() as i32,
            ],
            snapshot,
            "恢复后技能快照不一致，结果：{result}"
        );
    }

    #[test]
    #[ignore = "需要正在运行的 Steam 27501645 世界，成功后恢复技能与科技节点快照"]
    fn current_steam_native_skill_upgrade_all_branches_round_trip() {
        if std::env::var_os("CTW_LIVE_CORE_TESTS").is_none() {
            return;
        }
        let before = super::get_skills();
        assert_eq!(before["ok"], true, "读取技能失败：{before}");
        let snapshot = [
            before["prod"].as_i64().unwrap() as i32,
            before["harden"].as_i64().unwrap() as i32,
            before["mana"].as_i64().unwrap() as i32,
            before["educ"].as_i64().unwrap() as i32,
        ];
        let tree = super::get_tech_tree();
        assert_eq!(tree["ok"], true, "读取科技树失败：{tree}");
        let pid = tree["pid"].as_u64().unwrap() as u32;
        let world = tree["world_session"].as_str().map(str::to_owned);
        let branches = [
            ("craft", "library_craft", 0usize),
            ("harden", "library_healt", 1usize),
            ("mana", "library_mana", 2usize),
            ("educ", "library_skill", 3usize),
        ];
        let mut failures = Vec::new();
        for (skill, node_id, index) in branches {
            let Some(node) = tree["nodes"].as_array().and_then(|rows| {
                rows.iter().find(|row| {
                    row["id"]
                        .as_str()
                        .is_some_and(|id| id.eq_ignore_ascii_case(node_id))
                })
            }) else {
                failures.push(format!("{skill}: 缺少节点 {node_id}"));
                continue;
            };
            let original_state = node["state"].as_i64().unwrap_or(-1) as i32;
            if original_state != 2 {
                failures.push(format!(
                    "{skill}: 节点当前状态为 {original_state}，无法安全临时切换"
                ));
                continue;
            }
            let opened =
                super::set_tech_node_state(node_id.to_owned(), 1, Some(pid), world.clone(), None);
            if opened["ok"] != true {
                failures.push(format!("{skill}: 临时开启节点失败 {opened}"));
                continue;
            }
            let result = super::native_skill_upgrade(skill.to_owned(),super::read_library_state().unwrap());
            let level_ok = result["ok"] == true
                && result["level"].as_i64() == Some(i64::from(snapshot[index] + 1));
            if !level_ok {
                failures.push(format!("{skill}: 原生升级失败 {result}"));
            }

            let restore_skills =
                super::apply_skill_targets(snapshot[0], snapshot[1], snapshot[2], snapshot[3],super::read_library_state().unwrap());
            if restore_skills["ok"] != true {
                failures.push(format!("{skill}: 技能快照恢复失败 {restore_skills}"));
            }
            let restored_node = super::set_tech_node_state(
                node_id.to_owned(),
                original_state,
                Some(pid),
                world.clone(),
                None,
            );
            if restored_node["ok"] != true {
                failures.push(format!("{skill}: 科技节点恢复失败 {restored_node}"));
            }
        }

        let after = super::get_skills();
        assert_eq!(after["ok"], true, "恢复后读取技能失败：{after}");
        assert_eq!(
            [
                after["prod"].as_i64().unwrap() as i32,
                after["harden"].as_i64().unwrap() as i32,
                after["mana"].as_i64().unwrap() as i32,
                after["educ"].as_i64().unwrap() as i32,
            ],
            snapshot,
            "恢复后技能快照不一致：{after}"
        );
        assert!(
            failures.is_empty(),
            "原生技能升级现场失败：{}",
            failures.join("；")
        );
    }

    #[test]
    #[ignore = "需要正在运行的 Steam 27501645 世界，成功后恢复科技节点快照"]
    fn current_steam_technology_node_round_trip() {
        if std::env::var_os("CTW_LIVE_TECH_TESTS").is_none() {
            return;
        }
        let tree = super::get_tech_tree();
        assert_eq!(tree["ok"], true, "读取科技树失败：{tree}");
        let pid = tree["pid"].as_u64().unwrap() as u32;
        let world = tree["world_session"].as_str().map(str::to_owned);
        let Some(node) = tree["nodes"].as_array().and_then(|rows| {
            rows.iter()
                .find(|row| matches!(row["state"].as_i64(), Some(0 | 1)))
        }) else {
            eprintln!("当前科技树没有可安全往返的锁定或可研究节点，跳过现场写入");
            return;
        };
        let id = node["id"].as_str().unwrap().to_owned();
        let original = node["state"].as_i64().unwrap() as i32;
        let target = if original == 0 { 1 } else { 0 };
        let changed =
            super::set_tech_node_state(id.clone(), target, Some(pid), world.clone(), None);
        assert_eq!(changed["ok"], true, "科技节点写入失败：{changed}");
        let restored = super::set_tech_node_state(id.clone(), original, Some(pid), world, None);
        assert_eq!(restored["ok"], true, "科技节点恢复失败：{restored}");
        let after = super::get_tech_tree();
        let actual = after["nodes"]
            .as_array()
            .and_then(|rows| rows.iter().find(|row| row["id"] == id))
            .and_then(|row| row["state"].as_i64());
        assert_eq!(
            actual,
            Some(i64::from(original)),
            "科技节点恢复读回不一致：{after}"
        );
    }

    #[test]
    #[ignore = "需要在同一存档重启游戏后运行，用于现场确认培养历史"]
    fn current_steam_reentry_confirms_persisted_training_history() {
        let history = super::get_operation_history();
        assert_eq!(history["ok"], true, "读取历史失败：{history}");
        let Some(row) = history["history"].as_array().and_then(|rows| {
            rows.iter().find(|row| {
                row["kind"] == "dwarf_training"
                    && matches!(
                        row["verification_state"].as_str(),
                        Some("pending_reentry") | Some("undo_pending_reentry")
                    )
            })
        }) else {
            eprintln!("当前正式历史文件没有待重进复核的培养记录：{history}");
            return;
        };
        let id = row["id"].as_u64().expect("培养历史缺少操作编号");
        let result = super::confirm_runtime_operation_reentry(id);
        eprintln!("training reentry: {result}");
        assert_ne!(
            result["state"], "awaiting_reentry",
            "游戏进程仍被识别为旧进程"
        );
        assert_eq!(result["ok"], true, "培养记录重进复核失败：{result}");
        assert_eq!(result["state"], "reentry_confirmed");

        let state = super::get_operation_history_state();
        assert_eq!(state["ok"], true, "读取历史方向失败：{state}");
        assert!(state["redo"].is_object() || state["undo"].is_object());
    }
}

#[cfg(test)]
mod technology_node_transaction_tests {
    use super::{tech_offsets, tech_session, write_tech_node_fields_transactional};
    use ctw_memory::{MemError, MemorySource, MockMemory};
    use serde_json::json;

    const NODE: u32 = 0x10000;

    #[test]
    fn two_recipe_flags_restore_on_stale_second_row_or_write_failure() {
        let fields = [(NODE + 0x57, false), (NODE + 0x10c + 0x57, false)];
        let mut m = MockMemory::new();
        m.map(NODE, vec![0; 0x218]);
        m.write(NODE + 0x20, &[154, 0, 70, 1]).unwrap();
        let original = m.snapshot();
        let mut fail = FailOnce {
            memory: m,
            address: fields[1].0,
            failed: false,
        };
        assert!(
            super::update_recipe_flags(&mut fail, &fields, true)
                .unwrap_err()
                .1
        );
        assert_eq!(fail.memory.snapshot(), original);
        let mut corrupt = CorruptOnce {
            memory: fail.memory,
            address: fields[1].0,
            corrupted: false,
        };
        assert!(
            super::update_recipe_flags(&mut corrupt, &fields, true)
                .unwrap_err()
                .1
        );
        assert_eq!(corrupt.memory.snapshot(), original);
        let mut m = corrupt.memory;
        m.write(fields[1].0, &[1]).unwrap();
        let other = m.snapshot();
        assert!(
            super::update_recipe_flags(&mut m, &fields, true)
                .unwrap_err()
                .1
        );
        assert_eq!(m.snapshot(), other);
        m.write(fields[1].0, &[0]).unwrap();
        super::update_recipe_flags(&mut m, &fields, true).unwrap();
        assert_eq!(m.read(NODE + 0x20, 4).unwrap(), [154, 0, 70, 1]);
        assert!(super::restore_recipe_flags(&mut m, &fields));
        assert_eq!(m.snapshot(), original);
    }

    #[test]
    #[ignore = "Read a loaded Steam world, simulate flag changes on separate fixtures."]
    fn live_tech_recipe_bindings() {
        let tree = super::get_tech_tree();
        let nodes = tree["nodes"].as_array().expect("loaded technology tree");
        let mut p = ctw_memory::LiveProcess::attach(super::GAME_EXE).unwrap();
        assert_eq!(p.read_only_build(), Some(ctw_memory::STEAM_27594712));
        assert_eq!(tree["pid"], p.pid);
        let session = super::world_session::source(&mut p).unwrap();
        assert_eq!(tree["world_session"], session);
        let base = p.base;
        let g = ctw_game::Game::new(&mut p, base);
        let model = super::build_tech_model(nodes);
        let mut failed = vec![];
        let (mut count, mut flags, mut selected, mut missing) = (0, 0, 0, 0);
        for row in nodes {
            let name = row["id"].as_str().unwrap().to_ascii_lowercase();
            let Some(definition) = model.get(&name) else {
                if !matches!(
                    name.as_str(),
                    "library_craft" | "library_healt" | "library_mana" | "library_skill"
                ) {
                    missing += 1;
                }
                continue;
            };
            if definition.recipes.is_empty() {
                continue;
            }
            count += 1;
            match g.technology_recipes(&definition.recipes) {
                Ok(targets) => {
                    g.verify_technology_recipes(&targets).unwrap();
                    let mut fixture = MockMemory::new();
                    for item in &targets {
                        let value = u8::from(item.enabled);
                        assert_eq!(g.peek_bytes(item.field(), 1).unwrap(), [value]);
                        fixture.map(item.field(), vec![value]);
                        flags += 1;
                        if item.enabled {
                            selected += 1;
                        }
                    }
                    let snapshot = fixture.snapshot();
                    for desired in [true, false] {
                        let changes: Vec<_> = targets
                            .iter()
                            .filter(|item| item.enabled != desired)
                            .map(|item| (item.field(), item.enabled))
                            .collect();
                        super::update_recipe_flags(&mut fixture, &changes, desired).unwrap();
                        assert!(super::restore_recipe_flags(&mut fixture, &changes));
                        assert_eq!(fixture.snapshot(), snapshot);
                    }
                }
                Err(e) => failed.push((name, e)),
            }
        }
        assert_eq!(super::world_session::source(&mut p), Some(session));
        eprintln!("tech nodes={} missing-model={missing} with-recipes={count} flags={flags} active={selected}, unmapped={failed:?}",nodes.len());
        assert!(count > 0 && flags > 0 && failed.is_empty() && missing == 0);
    }

    fn node_memory(previous: i32, progress: f32, state: i32) -> MockMemory {
        let mut memory = MockMemory::new();
        let mut fields = vec![0u8; 0x10];
        fields[4..8].copy_from_slice(&progress.to_bits().to_le_bytes());
        fields[8..12].copy_from_slice(&state.to_le_bytes());
        fields[12..16].copy_from_slice(&previous.to_le_bytes());
        memory.map(NODE + 0x60, fields);
        memory
    }

    struct FailOnce {
        memory: MockMemory,
        address: u32,
        failed: bool,
    }

    impl MemorySource for FailOnce {
        fn read(&self, address: u32, length: usize) -> ctw_memory::Result<Vec<u8>> {
            self.memory.read(address, length)
        }

        fn write(&mut self, address: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
            if address == self.address && !self.failed {
                self.failed = true;
                return Err(MemError::Io("模拟节点字段写入失败".into()));
            }
            self.memory.write(address, bytes)
        }
    }

    struct CorruptOnce {
        memory: MockMemory,
        address: u32,
        corrupted: bool,
    }

    impl MemorySource for CorruptOnce {
        fn read(&self, address: u32, length: usize) -> ctw_memory::Result<Vec<u8>> {
            self.memory.read(address, length)
        }

        fn write(&mut self, address: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
            if address == self.address && !self.corrupted {
                self.corrupted = true;
                return self.memory.write(address, &vec![0; bytes.len()]);
            }
            self.memory.write(address, bytes)
        }
    }

    #[test]
    fn technology_transaction_writes_all_three_fields_and_reads_back_each_one() {
        let mut memory = node_memory(1, 0.5, 1);
        write_tech_node_fields_transactional(&mut memory, NODE, 1, 2).unwrap();
        let progress = memory.read(NODE + tech_offsets::NODE_PROGRESS, 4).unwrap();
        let state = memory.read(NODE + tech_offsets::NODE_STATE, 4).unwrap();
        let previous = memory
            .read(NODE + tech_offsets::NODE_PREVIOUS_STATE, 4)
            .unwrap();
        assert_eq!(
            f32::from_bits(u32::from_le_bytes(progress.try_into().unwrap())),
            1.0
        );
        assert_eq!(i32::from_le_bytes(state.try_into().unwrap()), 2);
        assert_eq!(i32::from_le_bytes(previous.try_into().unwrap()), 1);
    }

    #[test]
    fn technology_transaction_rejects_a_stale_current_state_without_writing() {
        let mut memory = node_memory(1, 0.5, 1);
        let original = memory.snapshot();
        let error = write_tech_node_fields_transactional(&mut memory, NODE, 0, 2).unwrap_err();
        assert!(error.contains("提交前已变化"), "{error}");
        assert_eq!(memory.snapshot(), original);
    }

    #[test]
    fn technology_transaction_restores_every_field_after_a_late_write_failure() {
        let original = node_memory(7, 0.5, 1).snapshot();
        let mut source = FailOnce {
            memory: node_memory(7, 0.5, 1),
            address: NODE + tech_offsets::NODE_STATE,
            failed: false,
        };
        let error = write_tech_node_fields_transactional(&mut source, NODE, 1, 2).unwrap_err();
        assert!(error.contains("已回滚"), "{error}");
        assert_eq!(source.memory.snapshot(), original);
    }

    #[test]
    fn technology_transaction_restores_after_readback_mismatch() {
        let original = node_memory(7, 0.5, 1).snapshot();
        let mut source = CorruptOnce {
            memory: node_memory(7, 0.5, 1),
            address: NODE + tech_offsets::NODE_PROGRESS,
            corrupted: false,
        };
        let error = write_tech_node_fields_transactional(&mut source, NODE, 1, 2).unwrap_err();
        assert!(error.contains("已回滚"), "{error}");
        assert_eq!(source.memory.snapshot(), original);
    }

    fn technology_nodes(states: &[i64]) -> Vec<serde_json::Value> {
        states
            .iter()
            .enumerate()
            .map(|(index, state)| {
                json!({
                    "id": format!("node_{index}"),
                    "group": index % 2,
                    "index": index,
                    "state": state,
                    "progress": if *state == 2 { 1.0 } else { 0.0 }
                })
            })
            .collect()
    }

    #[test]
    fn technology_reentry_requires_same_process_world_and_tree_snapshot() {
        let world = "a".repeat(64);
        let nodes = technology_nodes(&[0, 2]);
        let expected = tech_session::tree_key(321, Some(&world), &nodes).unwrap();

        let same =
            tech_session::verify_reentry(321, Some(&world), &expected, 321, Some(&world), &nodes)
                .unwrap();
        assert!(same.matches);
        assert!(same.process_matches && same.world_matches && same.tree_matches);

        let changed_process =
            tech_session::verify_reentry(321, Some(&world), &expected, 322, Some(&world), &nodes)
                .unwrap();
        assert!(!changed_process.matches);
        assert!(!changed_process.process_matches);

        let changed_world = tech_session::verify_reentry(
            321,
            Some(&world),
            &expected,
            321,
            Some(&"b".repeat(64)),
            &nodes,
        )
        .unwrap();
        assert!(!changed_world.matches);
        assert!(!changed_world.world_matches);

        let mut changed_nodes = nodes.clone();
        changed_nodes[0]["state"] = json!(2);
        changed_nodes[0]["progress"] = json!(1.0);
        let changed_tree = tech_session::verify_reentry(
            321,
            Some(&world),
            &expected,
            321,
            Some(&world),
            &changed_nodes,
        )
        .unwrap();
        assert!(!changed_tree.matches);
        assert!(!changed_tree.tree_matches);
    }

    #[test]
    fn technology_batch_summary_keeps_failed_and_unprocessed_nodes_separate() {
        let plan = tech_session::completion_plan(321, None, &technology_nodes(&[0, 2, 0])).unwrap();
        let reply = tech_session::completion_reply(
            &plan,
            &["node_0".into()],
            &[json!({"id":"node_2","error":"节点写入失败"})],
        );
        assert_eq!(reply["ok"], false);
        assert_eq!(reply["completed"], json!(["node_0"]));
        assert_eq!(reply["failed"][0]["id"], "node_2");
        assert_eq!(reply["unprocessed"], json!([]));
        assert_eq!(reply["stopped_after_failure"], true);
    }
}

/// ── 原实现主动禁用的三个功能 ──────────────────────────────────
///
/// Python 在 v1.0 里把这三个入口改成了无条件返回错误，理由分别是
/// 「等单目标验收完成」「未向游戏发送伤害或死亡调用」「历史试验崩溃过」。
/// Rust 移植版保持同样的行为 —— 不假装实现，也不静默缺失。

#[tauri::command]
fn apply_dwarf_equipment_preset() -> serde_json::Value {
    serde_json::json!({
        "ok": false,
        "state": "disabled",
        "error": "V1.0 已暂停旧版全体装备预设；请先完成单目标装备槽的完整验收。",
        "note": "单目标装备槽已经可用（编辑装备…），全体预设需要等验收完成"
    })
}

#[tauri::command]
fn native_shop_purchase_one() -> serde_json::Value {
    serde_json::json!({
        "ok": false,
        "state": "locked",
        "error": "哥布林商店原生购买已锁定",
        "note": "历史试验中合成购买事件曾导致游戏崩溃，保持锁定"
    })
}

fn desktop_builder() -> tauri::Builder<tauri::Wry> {
    tauri::Builder::default().invoke_handler(tauri::generate_handler![
        app_info,
        get_native_layout_profile,
        resolve_personal_skill_nodes,
        get_dwarf_spawn_options,
        spawn_native_dwarf,
        enhancements::get_ctw_enhancement_state,
        enhancements::set_ctw_enhancement,
        enhancements::set_ctw_resource_floor,
        get_connection_preflight_report,
        export_connection_preflight_report,
        get_compatibility_doctor,
        sync_local_data,
        choose_local_game_dir,
        read_embedded_data,
        unlock_selected_resources,
        unlock_map_resources,
        restore_map_resource_visibility,
        get_resource_tech_control_state,
        get_structure_resource_status,
        get_structure_preview,
        get_tech_node_detail,
        get_tech_definitions,
        get_world_diagnostics,
        save_quests::get_save_quest_log,
        live_quests::get_live_quest_log,
        live_quests::comparison::compare_live_save_quests,
        world_activity::fields::get_live_world_fields,
        get_environment_state,
        set_tech_node_state,
        unlock_all_technology,
        get_monster_portal_event_state,
        wave_catalog::get_wave_catalog,
        wave_catalog::copy::preview_wave_copy,
        get_wave_countdown_state,
        write_timer,
        get_portal_director_presets,
        save_portal_director_preset,
        rename_portal_director_preset,
        remove_portal_director_preset,
        copy_portal_director_preset,
        export_portal_director_presets,
        import_portal_director_presets,
        get_pandora_status,
        pandora_timer::review::review_pandora_timer,
        pandora_timer::disk::compare_saved_pandora,
        get_pandora_override_status,
        pandora_queue::get_pandora_queue,
        pandora_queue::rehearse_pandora_events,
        pandora_queue::save_pandora_queue,
        pandora_queue::apply_pandora_queue_head,
        force_pandora_event,
        restore_pandora_events,
        pets::get_pet_list,
        pets::get_pet_houses,
        play_record::get_recent_play_record,
        pets::get_pet_spawn_map,
        pets::spawn_direct_pet,
        pets::spawn_direct_pets,
        pets::animals::get_ground_animal_map,
        pets::animals::preview_ground_animal,
        pets::animals::spawn_ground_animal,
        pets::set_pet_replenish,
        pets::get_pet_limit_state,
        pets::set_pet_limit_override,
        pets::clear_pet_limit_override,
        pets::pet_house,
        pets::pet_infinite,
        pets::pet_spawn,
        pets::set_pet_health,
        pets::heal_all_pets,
        get_pandora_events,
        set_pandora_spawn_timer,
        confirm_runtime_operation_reentry,
        get_xp_control_state,
        xp_apply_progress,
        connection_status,
        warm_up_process_cache,
        get_hidden_resources,
        set_resource_visibility,
        read_gold,
        read_basics,
        read_dwarves,
        read_items,
        read_time,
        write_time,
        write_speed,
        get_timer_locks,
        set_timer_lock,
        toggle_gold_lock,
        toggle_mana_lock,
        toggle_xp_lock,
        set_mana_reserve_rule,
        get_gold_economy_state,
        save_gold_economy_preset,
        rename_gold_economy_preset,
        copy_gold_economy_preset,
        write_dwarf_fields,
        add_gold,
        gold_apply_operation,
        get_save_manager_catalog,
        save_snapshots::prepare_save_restore,
        save_snapshots::restore_save_snapshot,
        open_save_slot_folder,
        save_snapshots::backup_save_slot,
        save_snapshots::verify_save_snapshot,
        save_snapshots::review::compare_save_snapshot,
        save_snapshots::review::rehearse_save_snapshot,
        save_snapshots::review::retained::review_retained_snapshot,
        save_snapshots::list_save_snapshots,
        modify_item_qty,
        stock_session::dismantle::preview_inventory_dismantle,
        stock_session::dismantle::dismantle_inventory_chunk,
        preview_all_item_quantities,
        set_all_item_quantities,
        get_item_quick_settings,
        save_item_quick_setting,
        remove_item_quick_setting,
        apply_item_quick_settings,
        apply_item_quick_selection,
        get_recipe_editor_catalog,
        get_recipe_browser_catalog,
        get_recipe_browser_detail,
        get_creature_list,
        set_creature_health_batch,
        map_scan,
        get_map_favorite_blocks,
        save_map_favorite_blocks,
        map_dwarf_markers,
        map_find_resource,
        map_fill,
        map_clear,
        map_replace,
        map_edit::map_replace_front,
        map_edit::map_replace_inner,
        map_edit::map_block_catalog,
        map_textures::map_block_tiles,
        map_textures::scenery::map_scenery,
        map_textures::item_icons,
        map_set_water,
        map_set_explored,
        map_explore_all,
        map_edit::map_apply_cells,
        map_edit::area::map_apply_selection,
        map_edit::area::map_undo_selection,
        map_edit::set_map_write_enabled,
        map_read_regions,
        map_metadata,
        map_status,
        prepare_offline_inventory_grant,
        prepare_offline_inventory_edit,
        prepare_offline_technology_edit,
        confirm_offline_save_edit,
        get_offline_save_data,
        save_map::get_offline_save_map,
        save_structures::get_save_structure_review,
        save_structures::history::adjacent::review_save_room_changes,
        save_structures::history::survey::scan_save_room_changes,
        save_structures::gate::review_saved_gate,
        object_layout::plan_saved_objects,
        save_structures::gate::export_saved_gate_copy,
        save_structures::area::review_saved_object_area,
        save_project::room::preview_picked_room,
        save_structures::generation::review_save_room_pair,
        save_structures::generation::added::preview_added_room_copy,
        save_structures::generation::added::export_added_room_copy,
        save_structures::generation::rehearse_save_objects,
        save_structures::layers::preview_room_layer_copy,
        save_structures::plan::export_save_object_plan,
        save_structures::plan::read_save_object_plan,
        save_structures::plan::copy::export_save_object_copy,
        save_structures::plan::copy::verify_save_object_copy,
        save_structures::generation::export_save_world_baseline,
        inventory_copy::preview_inventory_copy,
        inventory_copy::export_inventory_copy,
        save_project::order::review_technology_order,
        save_project::preview_save_project,
        save_project::basics::plan_save_basics,
        save_project::basics::vitals::plan_saved_health,
        saved_drops::read_saved_drops,
        saved_chronicle::read_saved_chronicle,
        saved_drops::compare_saved_drops,
        saved_drops::preview_saved_collection,
        saved_drops::archive::export_saved_collection,
        saved_drops::archive::open_saved_collection,
        scene_review::read_scene_review,
        scene_review::plan_scene_review,
        save_project::export_save_project,
        save_project::follow_up::review_saved_project,
        save_project::archive::open_retained_project,
        save_project::archive::review_retained_changes,
        save_project::archive::review_retained_gate,
        save_project::archive::rehearse_retained_project,
        save_project::archive::slot::preview_project_slots,
        save_project::archive::slot::rehearse_project_slot,
        save_project::archive::slot::session::create_slot_session,
        save_project::archive::slot::session::list_slot_sessions,
        save_project::archive::slot::session::open_slot_session,
        save_project::archive::slot::session::inspect_slot_session,
        save_project::archive::slot::session::compare_slot_session,
        save_project::archive::slot::session::directory::compare_session_directory,
        save_project::archive::slot::session::export_slot_session,
        save_project::archive::slot::session::placement::preview_slot_placement,
        save_project::archive::slot::session::placement::export_slot_placement,
        save_project::archive::slot::session::placement::removal::remove_placed_objects,
        save_project::archive::slot::session::placement::open_saved_placement,
        save_project::archive::slot::session::change_slot_session,
        map_copy::preview_save_map_copy,
        map_copy::preview_generation_copy,
        map_copy::template::get_template_copy_options,
        map_copy::template::preview_template_copy,
        map_copy::export_save_map_copy,
        save_map::compare_map_materials,
        get_special_entity_catalog,
        get_structure_catalog,
        scan_map_structures,
        structure_sites::generation::get_structure_layout,
        structure_sites::generation::preview_structure_generation,
        structure_sites::generation::apply_structure_generation,
        structure_sites::scan_structure_sites,
        structure_sites::preview_structure_removal,
        structure_sites::apply_structure_removal,
        apply_dwarf_equipment_preset,
        pets::remove_pet,
        native_shop_purchase_one,
        get_map_pins,
        save_map_pins,
        get_other_features,
        relocate_other_feature_offsets,
        toggle_other_feature,
        get_magic_items,
        magic_copy::get_magic_copy_catalog,
        magic_copy::duration::prepare_portal_duration_copy,
        rate_copy::get_rate_copy_catalog,
        rate_copy::preview_rate_copy,
        magic_copy::preview_magic_copy,
        magic_copy::export_magic_copy,
        magic_copy::verify_magic_copy,
        xml_bundle::preview_xml_bundle,
        xml_bundle::export_xml_bundle,
        xml_bundle::open_xml_bundle,
        set_magic_value,
        get_skills,
        native_skill_upgrade,
        apply_skill_targets,
        magic_collect::cast_magic_collect,
        magic_collect::cast_magic_collect_full_map,
        portal_duration::get_magic_portal_duration_multiplier,
        portal_duration::set_magic_portal_duration_multiplier,
        portal_objects::get_portals,
        portal_objects::set_portal_timer,
        portal_objects::add_portal_time,
        portal_objects::close_portal,
        portal_objects::toggle_portal_lock,
        portal_director::get_portal_director_grid_map,
        portal_director::get_portal_director_surface_profile,
        portal_director::spawn_monster_portal,
        portal_director::end_current_monster_portal_event,
        portal_activation::activate_structure_portal,
        portal_activation::current::scan_structure_portals,
        portal_activation::current::preview_structure_activation,
        portal_activation::current::apply_structure_activation,
        structure_native::place_structure,
        structure_native::delete_structure_cell_native,
        structure_native::delete_structure_complete,
        world_objects::scan_map_world_objects,
        object_review::preview_object_selection,
        object_review::recheck_object_selection,
        object_review::apply::apply_object_selection,
        object_review::archive::compare_object_archive,
        room_history::export_room_baseline,
        room_history::compare_room_baseline,
        room_history::generation::export_world_baseline,
        room_history::generation::compare_room_generation,
        room_history::generation::export_room_generation,
        room_history::generation::read_room_generation,
        room_history::generation::review_room_follow_up,
        updates::get_update_info,
        updates::update_window_ready,
        updates::check_for_update,
        updates::save_update_source_config,
        updates::reset_update_source,
        open_project_releases,
        updates::stage_update,
        updates::apply_staged_update,
        special_entities::spawn_special_entity,
        special_entities::spawn_special_entity_batch,
        special_entities::spawn_special_entities,
        special_entities::delete_special_entities_in_cells,
        population_plan::get_arrival_roster,
        population_plan::arrivals::preview_arrival,
        population_plan::arrivals::compare_arrival,
        population_plan::arrivals::apply_arrival,
        resident_plan::read_resident_plan,
        resident_plan::preview_resident_plan,
        resident_plan::prepare_resident_transfer,
        resident_plan::apply::apply_resident_plan,
        resident_plan::export_resident_plan,
        resident_plan::disk::read_saved_residents,
        resident_plan::disk::adjacent::compare_saved_residents,
        resident_plan::disk::adjacent::draft_saved_resident_fields,
        resident_plan::disk::arrival::review_saved_arrival,
        resident_plan::disk::inhabitants::read_saved_inhabitants,
        resident_plan::disk::training::read_saved_training,
        resident_plan::disk::training::preview_saved_training,
        resident_plan::disk::read_saved_resident_plan,
        resident_plan::disk::preview_saved_resident_plan,
        resident_plan::disk::export_saved_resident_plan,
        resident_plan::disk::copy::export_saved_resident_copy,
        resident_plan::disk::copy::verify_saved_resident_copy,
        get_dwarf_training_profiles,
        dwarf_training::preview_equipment_loadout,
        dwarf_training::apply_equipment_loadout,
        get_dwarf_backpack,
        set_dwarf_backpack_capacity,
        set_all_dwarf_backpack_capacity,
        get_mana_control_state,
        mana_apply_operation,
        mana_apply_max_operation,
        get_mana_max_lock,
        set_mana_max_lock,
        get_shop_entry,
        modify_shop_entry,
        get_procurement_catalog,
        get_tech_tree,
        get_item_states,
        toggle_fav,
        toggle_world,
        toggle_scrap,
        set_proof,
        get_proof,
        get_category_catalog,
        save_item_categories,
        add_category,
        rename_category,
        delete_category,
        save_translation,
        export_translations,
        import_translations,
        get_recipe_editor_recipe,
        get_live_recipe_grid,
        save_recipe_grid,
        sync_recipe_grid_to_local,
        shop_copy::get_shop_copy_catalog,
        shop_copy::preview_shop_copy,
        shop_copy::export_shop_copy,
        shop_copy::verify_shop_copy,
        recipe_files::copy::preview_recipe_copy,
        recipe_files::copy::export_recipe_copy,
        recipe_files::copy::verify::verify_recipe_copy,
        get_recipe_edit_log,
        get_item_detail,
        toggle_item_lock,
        get_locked_items,
        get_operation_history,
        get_operation_history_state,
        history_review::get_operation_review,
        history_review::export_operation_history,
        undo_operation,
        redo_operation,
        heal_all_dwarves,
        vital_session::get_vital_locks,
        vital_session::set_vital_lock,
        set_dwarf_name,
        read_dwarf_skills,
        save_dwarf_skills,
        save_dwarf_personal_skill_slots,
        get_dwarf_equipment_catalog,
        read_dwarf_equipment,
        write_dwarf_equipment,
        set_gold_economy_rule,
        minimize_window,
        toggle_maximize_window,
        close_window,
        open_project_repository,
        start_drag,
        start_resize
    ])
}

#[cfg(all(test, windows))]
mod desktop_read_test;

fn main() {
    // 某些桌面程序会给所有 WebView2 子进程注入同一个远程调试端口。
    // 端口被占用时 WebView2 可能持续占用外壳主线程，表现为窗口卡死。
    // 本程序不依赖该全局调试参数，启动前移除它，避免继承外部冲突。
    std::env::remove_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS");
    let args: Vec<String> = std::env::args().collect();
    if args
        .get(1)
        .is_some_and(|value| value == updates::UPDATE_HELPER_FLAG)
    {
        std::process::exit(updates::run_update_helper(&args[1..]));
    }
    // The updater is headless. Only interactive launches need WebView2.
    #[cfg(windows)]
    let instance = match single_instance::Owner::acquire() {
        Ok(Some(owner)) => owner,
        Ok(None) => return,
        Err(error) => {
            eprintln!("无法确认工具箱实例: {error}");
            return;
        }
    };
    #[cfg(windows)]
    if !webview_runtime::ensure() {
        return;
    }
    let mut context = tauri::generate_context!();
    match updates::prepare_window() {
        Ok(true) => {
            for window in &mut context.config_mut().app.windows {
                window.visible = false;
            }
        }
        Ok(false) => {}
        Err(error) => {
            eprintln!("更新启动失败: {error}");
            return;
        }
    }
    let app = match desktop_builder().build(context) {
        Ok(app) => app,
        Err(error) => {
            eprintln!("启动失败: {error}");
            #[cfg(windows)]
            webview_runtime::startup_error();
            return;
        }
    };
    #[cfg(windows)]
    instance.listen(app.handle().clone());
    app.run(|_, event| {
        if matches!(event, tauri::RunEvent::ExitRequested { .. }) {
            world_effects::visibility::on_exit();
            enhancements::dispose_ctw_enhancement_controllers();
            portal_duration::dispose_portal_duration_controller();
            magic_collect::dispose_magic_collect_controller_on_exit();
            dwarf_spawn::dispose_dwarf_spawn_controller_on_exit();
            portal_director::dispose_placement_on_exit();
            pets::dispose_pet_spawn_controller_on_exit();
        }
    });
}
