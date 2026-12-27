use serde_json::json;
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::thread;
use std::time::Duration;

#[derive(Clone, Copy)]
enum Mode {
    Resource,
    Capacity,
    FpuBefore,
    FpuAfter,
    Xmm0Before,
    Xmm1Before,
    Hunger,
    Spawn,
    FieldBefore,
    CallFlag,
    MarkerFlag,
    Xmm0After4,
}

struct Spec {
    key: &'static str,
    name: &'static str,
    rva: u32,
    original: &'static [u8],
    mode: Mode,
    default: f32,
}

struct Controller {
    pid: u32,
    base: u32,
    build: Option<u32>,
    world_session: String,
    site: u32,
    original: Vec<u8>,
    patch: Vec<u8>,
    cave: u32,
    data: u32,
    resource: bool,
}

static CONTROLLERS: Mutex<Option<HashMap<String, Controller>>> = Mutex::new(None);
static ENHANCEMENT_LOCK: Mutex<()> = Mutex::new(());
static RESOURCE_WORKER: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

struct ModuleScanCache {
    identity: (u32, u32, Option<u32>),
    hits: HashMap<&'static str, Vec<usize>>,
}

static MODULE_SCAN_CACHE: Mutex<Option<ModuleScanCache>> = Mutex::new(None);

fn invalidate_scan_cache() {
    if let Ok(mut cache) = MODULE_SCAN_CACHE.lock() {
        *cache = None;
    }
}

fn stop_resource_worker() {
    if let Ok(mut state) = RESOURCE_WORKER.lock() {
        if let Some(stop) = state.take() {
            stop.store(true, Ordering::Release);
        }
    }
}

fn resource_controller_context() -> Option<(u32, u32, String, u32)> {
    let state = CONTROLLERS.lock().ok()?;
    let controller = state.as_ref()?.get("resource_floor")?;
    Some((
        controller.pid,
        controller.base,
        controller.world_session.clone(),
        controller.data,
    ))
}

fn enforce_resource_floor_once() -> Result<bool, String> {
    let _lock = ENHANCEMENT_LOCK
        .lock()
        .map_err(|_| "资源保底控制器正在更新".to_string())?;
    let Some((pid, base, world, data)) = resource_controller_context() else {
        return Ok(false);
    };
    let mut process = ctw_memory::LiveProcess::attach(super::GAME_EXE)
        .map_err(|error| format!("资源保底后台读取失败：{error}"))?;
    if process.pid != pid
        || process.base != base
        || super::world_session::source(&mut process).as_deref() != Some(world.as_str())
    {
        return Err("游戏进程或当前存档已变化".into());
    }
    let values = process
        .read_bytes(data, 16)
        .map_err(|error| format!("资源保底参数读取失败：{error}"))
        .and_then(|raw| decode_resource_state(&raw))?;
    if values[0] == 0 && values[2] == 0 {
        return Ok(false);
    }

    let image = process.image_path();
    let mut game = ctw_game::Game::new(&mut process, base);
    let items = game.read_items(image.as_deref())?;
    let changes: Vec<(u32, i32)> = items
        .iter()
        .filter_map(|item| {
            let floor = if item.name_en.eq_ignore_ascii_case("money") {
                (values[2] != 0).then_some(values[3])
            } else {
                (values[0] != 0).then_some(values[1])
            }?;
            let floor = floor.clamp(0, 99_999);
            (item.qty < floor).then_some((item.slot, floor))
        })
        .collect();
    if changes.is_empty() {
        return Ok(false);
    }

    let _pause = process
        .suspend()
        .map_err(|error| format!("资源保底写入前无法暂停游戏：{error}"))?;
    ctw_game::Game::new(&mut process, base)
        .write_item_quantities_atomic(&changes)
        .map_err(|error| format!("资源保底写入失败：{error}"))?;
    let verify = ctw_game::Game::new(&mut process, base).read_items(image.as_deref())?;
    for (slot, target) in changes {
        let actual = verify
            .iter()
            .find(|item| item.slot == slot)
            .map(|item| item.qty)
            .ok_or("资源保底写入后找不到目标物品")?;
        if actual < target {
            return Err("资源保底写入后读回数量不足".into());
        }
    }
    Ok(true)
}

fn start_resource_worker() {
    stop_resource_worker();
    let stop = Arc::new(AtomicBool::new(false));
    if let Ok(mut state) = RESOURCE_WORKER.lock() {
        *state = Some(stop.clone());
    } else {
        return;
    }
    thread::spawn(move || {
        while !stop.load(Ordering::Acquire) {
            thread::sleep(Duration::from_secs(1));
            if stop.load(Ordering::Acquire) {
                break;
            }
            if enforce_resource_floor_once().is_err() {
                thread::sleep(Duration::from_secs(1));
            }
        }
    });
}

pub(super) fn dispose_ctw_enhancement_controllers() {
    stop_resource_worker();
    let Ok(_lock) = ENHANCEMENT_LOCK.lock() else {
        return;
    };
    invalidate_scan_cache();
    let has_controllers = CONTROLLERS
        .lock()
        .ok()
        .and_then(|value| value.as_ref().map(|items| !items.is_empty()))
        .unwrap_or(false);
    if !has_controllers {
        return;
    }
    let Ok(mut process) = ctw_memory::LiveProcess::attach(super::GAME_EXE) else {
        return;
    };
    let Ok(_pause) = process.suspend() else {
        return;
    };
    let controllers = CONTROLLERS
        .lock()
        .ok()
        .and_then(|mut value| value.take())
        .unwrap_or_default();
    let mut remaining = HashMap::new();
    for (key, controller) in controllers {
        if discard_controller_while_paused(&mut process, &controller).is_err() {
            remaining.insert(key, controller);
        }
    }
    if !remaining.is_empty() {
        if let Ok(mut state) = CONTROLLERS.lock() {
            *state = Some(remaining);
        }
    }
}

const SPECS: &[Spec] = &[
    Spec {
        key: "resource_floor",
        name: "资源与金币保底",
        rva: 0x33DC88,
        original: &[
            0x8B, 0x8E, 0xE4, 0x01, 0x00, 0x00, 0x33, 0xD2, 0x33, 0x8E, 0x8C, 0x00, 0x00, 0x00,
            0x8B, 0x86, 0xEC, 0x01, 0x00, 0x00, 0x33, 0x86, 0xE8, 0x01, 0x00, 0x00,
        ],
        mode: Mode::Resource,
        default: 1.0,
    },
    Spec {
        key: "carry_capacity_multiplier",
        name: "搬运容量倍率",
        // Steam 27501645 has no confirmed instruction site yet.  Keep the
        // legacy bytes out of the fixed-address path.  The dynamic signature
        // below is only a candidate diagnostic and must produce a unique
        // current-module hit before this feature can be installed.
        rva: 0,
        original: &[],
        mode: Mode::Capacity,
        default: 2.0,
    },
    Spec {
        key: "run_speed_multiplier",
        name: "移动速度倍率",
        rva: 0,
        original: &[],
        mode: Mode::FpuBefore,
        default: 2.0,
    },
    Spec {
        key: "climb_speed_multiplier",
        name: "攀爬速度倍率",
        rva: 0,
        original: &[],
        mode: Mode::Xmm0Before,
        default: 2.0,
    },
    Spec {
        key: "hunger_rate_multiplier",
        name: "饥饿速度倍率",
        rva: 0,
        original: &[],
        mode: Mode::Hunger,
        default: 1.0,
    },
    Spec {
        key: "worker_spawn_multiplier",
        name: "矮人生成速度倍率",
        rva: 0,
        original: &[],
        mode: Mode::Spawn,
        default: 1.0,
    },
    Spec {
        key: "build_time_multiplier",
        name: "建造时间倍率",
        rva: 0,
        original: &[],
        mode: Mode::Xmm1Before,
        default: 0.01,
    },
    Spec {
        key: "dig_time_multiplier",
        name: "挖掘时间倍率",
        rva: 0x80D649,
        original: &[0xD8, 0x8D, 0x50, 0xFF, 0xFF, 0xFF],
        mode: Mode::FpuAfter,
        default: 0.01,
    },
    Spec {
        key: "craft_speed_multiplier",
        name: "制作速度倍率",
        rva: 0,
        original: &[],
        mode: Mode::FieldBefore,
        default: 10.0,
    },
    Spec {
        key: "pyramid_spell_limit",
        name: "忽略金字塔法术限制",
        rva: 0x41E44C,
        original: &[0xE8, 0x0F, 0x18, 0x21, 0x00],
        mode: Mode::CallFlag,
        default: 1.0,
    },
    Spec {
        key: "explosion_radius_multiplier",
        name: "爆炸范围倍率",
        rva: 0x5741BD,
        original: &[0xD9, 0x5D, 0xDC, 0xF3, 0x0F, 0x2C, 0x75, 0xDC],
        mode: Mode::FpuBefore,
        default: 2.0,
    },
    Spec {
        key: "spawn_marker_spell_limit",
        name: "忽略召唤标记法术限制",
        rva: 0x41E3E0,
        original: &[0xE8, 0x7B, 0xA1, 0xDC, 0xFF],
        mode: Mode::MarkerFlag,
        default: 1.0,
    },
    Spec {
        key: "damage_multiplier",
        name: "伤害倍率",
        rva: 0x7DEFEA,
        original: &[0xF3, 0x0F, 0x58, 0xC1, 0xF3, 0x0F, 0x11, 0x45, 0x10],
        mode: Mode::Xmm0After4,
        default: 2.0,
    },
    Spec {
        key: "item_skill_gain_multiplier",
        name: "物品使用技能经验倍率",
        rva: 0x68FC1E,
        original: &[0xF3, 0x0F, 0x58, 0x45, 0xA8],
        mode: Mode::Xmm0Before,
        default: 2.0,
    },
];

fn spec(key: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|item| item.key == key)
}

// Keep the historical fixture independent of live actions.
#[cfg(test)]
pub(super) fn trial_parameters() -> impl Iterator<Item = (&'static str, &'static str, f64)> {
    SPECS
        .iter()
        .filter(|s| s.key.ends_with("_multiplier") || s.key.ends_with("_spell_limit"))
        .map(|s| (s.key, s.name, f64::from(s.default)))
}

fn dynamic_signature(key: &str) -> Option<(&'static str, usize)> {
    match key {
        "resource_floor" => Some((
            "8B 8E ?? ?? 00 00 33 D2 33 8E ?? ?? 00 00 8B 86 ?? ?? 00 00 33 86 ?? ?? 00 00",
            26,
        )),
        "carry_capacity_multiplier" => Some((
            "8B 99 ?? ?? 00 00 56 57 8D B1 ?? ?? 00 00",
            6,
        )),
        "run_speed_multiplier" => Some((
            // This is the value written to Worker::m_speed (+0x200). The
            // shorter nearby x87 sequence is a timer calculation and does
            // not affect movement, even though it has the same stack slot.
            "D8 8E ?? ?? 00 00 D9 9E ?? ?? 00 00 74 ?? F3 0F 10",
            6,
        )),
        "climb_speed_multiplier" => Some((
            // Scale the value immediately before Worker::m_speed is stored.
            // The nearby stack-local assignment is a state flag, not climb
            // speed.
            "F3 0F 11 87 ?? ?? 00 00 7E ?? F3 0F 58 05",
            8,
        )),
        "hunger_rate_multiplier" => Some((
            "D8 65 ?? 51 8D 8F ?? ?? 00 00 D9 1C 24 E8 ?? ?? ?? ?? 8D 8F ?? ?? 00 00 E8",
            10,
        )),
        "worker_spawn_multiplier" => Some((
            "F3 0F 5C 45 ?? F3 0F 11 47 ?? E8 ?? ?? ?? ?? 84 C0 0F 85 ?? ?? 00 00",
            5,
        )),
        "build_time_multiplier" => Some((
            "F3 0F 11 8E ?? ?? 00 00 76 ?? F3 0F 59 0D ?? ?? ?? ?? F3 0F 11 8E ?? ?? 00 00",
            10,
        )),
        "dig_time_multiplier" => Some((
            "D8 8D ?? ?? FF FF 85 F6",
            6,
        )),
        "craft_speed_multiplier" => Some((
            // Steam 27501645 keeps the arithmetic sequence but relocates the
            // singleton load at the end of the block.  Leave that address
            // wildcarded and retain the surrounding control-flow bytes so a
            // generic countdown site cannot be accepted accidentally.
            "0F 57 C9 F3 0F 5C 45 ?? 0F 2F C8 F3 0F 11 87 ?? ?? 00 00 0F 82 ?? ?? ?? ?? C7 87 ?? ?? 00 00 ?? ?? ?? ?? A1 ?? ?? ?? ??",
            8,
        )),
        "pyramid_spell_limit" => Some((
            "E8 ?? ?? ?? ?? 83 C4 08 84 C0 0F 84 9F 00 00 00 6A 00 6A 01 6A 01",
            5,
        )),
        "explosion_radius_multiplier" => Some((
            "D9 5D ?? F3 0F 2C 75 ?? C7 45 ?? 00 00 00 00",
            8,
        )),
        "spawn_marker_spell_limit" => Some((
            "E8 ?? ?? ?? ?? 80 BD ?? ?? FF FF 00 0F 85 ?? ?? 00 00 8B 0D",
            5,
        )),
        "damage_multiplier" => Some((
            "F3 0F 58 C1 F3 0F 11 45 ?? D9 45 ?? 8B 4D",
            9,
        )),
        "item_skill_gain_multiplier" => Some((
            "F3 0F 58 45 ?? F3 0F 2C 45 ?? F3 0F 11 45 ?? 8B 4D",
            5,
        )),
        _ => None,
    }
}

fn parse_signature(signature: &str) -> Result<(Vec<u8>, Vec<bool>), String> {
    let mut pattern = Vec::new();
    let mut mask = Vec::new();
    for token in signature.split_whitespace() {
        if token == "??" {
            pattern.push(0);
            mask.push(false);
        } else if token.len() == 2 {
            let value = u8::from_str_radix(token, 16)
                .map_err(|_| format!("倍率特征码包含无效字节：{token}"))?;
            pattern.push(value);
            mask.push(true);
        } else {
            return Err(format!("倍率特征码包含无效标记：{token}"));
        }
    }
    if pattern.is_empty() {
        return Err("倍率特征码为空".into());
    }
    Ok((pattern, mask))
}

// Verify every window against the complete masked signature. Use the longest
// contiguous fixed part as an index, then validate the complete masked window.
// The module is read once and the resulting hit list is cached. Searching the
// whole image byte by byte made the first page load take tens of seconds on the
// current executable.
fn signature_hits(image: &[u8], pattern: &[u8], mask: &[bool]) -> Vec<usize> {
    if mask.len() != pattern.len() || image.len() < pattern.len() {
        return Vec::new();
    }
    let mut best_start = None;
    let mut best_len = 0usize;
    let mut run_start = None;
    for (index, required) in mask.iter().copied().enumerate() {
        if required {
            run_start.get_or_insert(index);
        } else if let Some(start) = run_start.take() {
            if index - start > best_len {
                best_start = Some(start);
                best_len = index - start;
            }
        }
    }
    if let Some(start) = run_start {
        if mask.len() - start > best_len {
            best_start = Some(start);
            best_len = mask.len() - start;
        }
    }
    let Some(anchor_start) = best_start else {
        return image
            .windows(pattern.len())
            .enumerate()
            .filter_map(|(index, window)| {
                matches_signature(window, pattern, mask).then_some(index)
            })
            .collect();
    };
    let anchor_end = anchor_start + best_len;
    let finder = memchr::memmem::Finder::new(&pattern[anchor_start..anchor_end]);
    let mut hits = Vec::new();
    let mut search_from = 0usize;
    while search_from + best_len <= image.len() {
        let Some(anchor) = finder.find(&image[search_from..]) else {
            break;
        };
        let anchor = search_from + anchor;
        let Some(start) = anchor.checked_sub(anchor_start) else {
            search_from = anchor.saturating_add(1);
            continue;
        };
        if start + pattern.len() <= image.len()
            && matches_signature(&image[start..start + pattern.len()], pattern, mask)
        {
            hits.push(start);
        }
        // Advance by one so overlapping signatures remain visible.
        search_from = anchor.saturating_add(1);
    }
    hits
}

fn matches_signature(bytes: &[u8], pattern: &[u8], mask: &[bool]) -> bool {
    bytes.len() == pattern.len()
        && mask.len() == pattern.len()
        && bytes
            .iter()
            .zip(pattern)
            .zip(mask)
            .all(|((a, b), required)| !required || a == b)
}

// ENHANCEMENT_LOCK serializes the scan with application and teardown. Only
// offsets survive a scan. Keep module I/O outside the cache mutex.
fn cached_signature_hits(
    process: &ctw_memory::LiveProcess,
    key: &'static str,
) -> Result<(u32, Vec<usize>), String> {
    let (module_base, module_size) = ctw_memory::module_extent(process.pid, super::GAME_EXE)
        .ok_or("无法读取 CraftWorld.exe 模块范围")?;
    let identity = (process.pid, module_base, process.read_only_build());
    let cache = MODULE_SCAN_CACHE.lock().map_err(|_| "倍率特征缓存不可用")?;
    if let Some(current) = cache
        .as_ref()
        .filter(|current| current.identity == identity)
    {
        return current
            .hits
            .get(key)
            .cloned()
            .map(|hits| (module_base, hits))
            .ok_or_else(|| "未找到倍率项目".into());
    }
    drop(cache);
    let image = process
        .read_bytes(module_base, module_size as usize)
        .map_err(|error| format!("读取倍率特征所在模块失败：{error}"))?;
    let mut hits = HashMap::new();
    for spec in SPECS {
        if let Some((signature, _)) = dynamic_signature(spec.key) {
            let (pattern, mask) = parse_signature(signature)?;
            hits.insert(spec.key, signature_hits(&image, &pattern, &mask));
        }
    }
    let result = hits.get(key).cloned().ok_or("未找到倍率项目")?;
    *MODULE_SCAN_CACHE.lock().map_err(|_| "倍率特征缓存不可用")? =
        Some(ModuleScanCache { identity, hits });
    Ok((module_base, result))
}

fn locate_site(
    process: &mut ctw_memory::LiveProcess,
    item: &'static Spec,
) -> Result<(u32, Vec<u8>), String> {
    // Confirmed current-build RVAs are the primary contract. Some diagnostic
    // signatures intentionally describe nearby instruction context and may
    // stop matching after an instruction-tail change. Only unconfirmed
    // entries use the dynamic scan below.
    if item.rva != 0 && !item.original.is_empty() {
        let site = process
            .base
            .checked_add(item.rva)
            .ok_or_else(|| format!("{}位置溢出", item.name))?;
        if process
            .read_bytes(site, item.original.len())
            .is_ok_and(|bytes| bytes == item.original)
        {
            return Ok((site, item.original.to_vec()));
        }
        // A previously recorded RVA can move after a game update. Continue
        // into the uniquely verified dynamic signature instead of rejecting
        // a valid current site solely because the old anchor moved.
    }
    if let Some((signature, size)) = dynamic_signature(item.key) {
        let (pattern, mask) = parse_signature(signature)?;
        let (module_base, hits) = cached_signature_hits(process, item.key)?;
        if hits.len() != 1 {
            return Err(format!(
                "{}特征码{}：命中 {} 处",
                item.name,
                if hits.is_empty() {
                    "未命中"
                } else {
                    "不唯一"
                },
                hits.len()
            ));
        }
        let site = module_base
            .checked_add(hits[0] as u32)
            .ok_or("倍率位置溢出")?;
        let original = process
            .read_bytes(site, pattern.len())
            .map_err(|error| format!("{}原始指令读取失败：{error}", item.name))?;
        if original.len() < size || !matches_signature(&original, &pattern, &mask) {
            return Err(format!("{}原始指令校验失败", item.name));
        }
        return Ok((site, original[..size].to_vec()));
    }

    Err(format!("{}当前版本入口未确认，已保持关闭", item.name))
}

fn short_jump(code: &mut [u8], at: usize, target: usize) -> Result<(), String> {
    let displacement = target as isize - (at + 2) as isize;
    if !(i8::MIN as isize..=i8::MAX as isize).contains(&displacement) {
        return Err("增强控制器短跳转超出范围".into());
    }
    code[at + 1] = displacement as i8 as u8;
    Ok(())
}

fn guard<F: FnOnce(&mut Vec<u8>)>(code: &mut Vec<u8>, enable: u32, body: F) -> Result<(), String> {
    code.extend_from_slice(&[0x83, 0x3D]);
    code.extend_from_slice(&enable.to_le_bytes());
    code.extend_from_slice(&[0x01, 0x75, 0x00]);
    let jump = code.len() - 2;
    body(code);
    let end = code.len();
    short_jump(code, jump, end)
}

fn fmul(code: &mut Vec<u8>, factor: u32) {
    code.extend_from_slice(&[0xD8, 0x0D]);
    code.extend_from_slice(&factor.to_le_bytes());
}

fn mulss(code: &mut Vec<u8>, factor: u32, xmm1: bool) {
    code.extend_from_slice(if xmm1 {
        &[0xF3, 0x0F, 0x59, 0x0D]
    } else {
        &[0xF3, 0x0F, 0x59, 0x05]
    });
    code.extend_from_slice(&factor.to_le_bytes());
}

fn near_jump(source: u32, target: u32) -> Result<[u8; 5], String> {
    let displacement = i64::from(target) - (i64::from(source) + 5);
    let displacement =
        i32::try_from(displacement).map_err(|_| "增强控制器跳转超出 ±2GB".to_string())?;
    let mut bytes = [0u8; 5];
    bytes[0] = 0xE9;
    bytes[1..].copy_from_slice(&displacement.to_le_bytes());
    Ok(bytes)
}

fn build_code(
    spec: &Spec,
    original: &[u8],
    cave: u32,
    data: u32,
    site: u32,
    marker_disp: Option<i32>,
) -> Result<Vec<u8>, String> {
    let enable = data;
    let factor = data + 4;
    let mut code = Vec::new();
    match spec.mode {
        Mode::Resource => {
            let resource_value_one = original
                .get(2..6)
                .ok_or_else(|| "资源保底原始指令缺少第一数量字段偏移".to_string())?;
            let resource_key_one = original
                .get(10..14)
                .ok_or_else(|| "资源保底原始指令缺少第一混淆字段偏移".to_string())?;
            let resource_value_two = original
                .get(16..20)
                .ok_or_else(|| "资源保底原始指令缺少第二数量字段偏移".to_string())?;
            let resource_key_two = original
                .get(22..26)
                .ok_or_else(|| "资源保底原始指令缺少第二混淆字段偏移".to_string())?;
            code.push(0x57);
            code.extend_from_slice(original);

            // The two rules share the same getter.  The old branch sent a
            // disabled resource rule straight to the end of the cave, which
            // accidentally bypassed the coin rule as well.  Keep the generic
            // resource path and the money path as separate fall-throughs.
            code.extend_from_slice(&[0x83, 0x3D]);
            code.extend_from_slice(&enable.to_le_bytes());
            code.extend_from_slice(&[0x01, 0x75, 0]);
            let check_coins_from_resource = code.len() - 2;
            code.extend_from_slice(&[0x8B, 0x3D]);
            code.extend_from_slice(&(data + 4).to_le_bytes());
            code.extend_from_slice(&[0x83, 0xBE, 0x6C, 0x00, 0x00, 0x00, 0x05, 0x75, 0]);
            let check_coins_from_kind = code.len() - 2;
            code.extend_from_slice(&[
                0x81, 0xBE, 0x5C, 0x00, 0x00, 0x00, 0x6D, 0x6F, 0x6E, 0x65, 0x75, 0,
            ]);
            let check_coins_from_name = code.len() - 2;
            code.extend_from_slice(&[0xEB, 0]);
            let resource_to_apply = code.len() - 2;
            let check_coins = code.len();
            code.extend_from_slice(&[0x83, 0x3D]);
            code.extend_from_slice(&(data + 8).to_le_bytes());
            code.extend_from_slice(&[0x01, 0x75, 0]);
            let skip_coin = code.len() - 2;
            code.extend_from_slice(&[0x8B, 0x3D]);
            code.extend_from_slice(&(data + 12).to_le_bytes());
            code.extend_from_slice(&[
                0x81, 0xBE, 0x5C, 0x00, 0x00, 0x00, 0x6D, 0x6F, 0x6E, 0x65, 0x75, 0,
            ]);
            let skip_coin_name = code.len() - 2;
            let amount_start = code.len();
            code.extend_from_slice(&[0x85, 0xC0, 0x74, 0]);
            let skip_zero = code.len() - 2;
            code.extend_from_slice(&[0x3B, 0xC7, 0x7D, 0]);
            let skip_enough = code.len() - 2;
            // CraftResource stores the two copies as value XOR key. Writing the
            // plain floor here makes the next getter decode a wrong amount when
            // either key is non-zero.
            code.extend_from_slice(&[0x8B, 0xCF, 0x33, 0x8E]);
            code.extend_from_slice(resource_key_one);
            code.extend_from_slice(&[0x89, 0x8E]);
            code.extend_from_slice(resource_value_one);
            code.extend_from_slice(&[0x8B, 0xCF, 0x33, 0x8E]);
            code.extend_from_slice(resource_key_two);
            code.extend_from_slice(&[0x89, 0x86]);
            code.extend_from_slice(resource_value_two);
            // The hooked getter returns EAX to the caller.  Return the floor
            // during the same call so the first game-side read observes the
            // repaired amount instead of seeing the stale pre-repair value.
            code.extend_from_slice(&[0x89, 0xF8]);
            let end = code.len();
            short_jump(&mut code, check_coins_from_resource, check_coins)?;
            short_jump(&mut code, check_coins_from_kind, check_coins)?;
            short_jump(&mut code, check_coins_from_name, check_coins)?;
            short_jump(&mut code, resource_to_apply, amount_start)?;
            short_jump(&mut code, skip_coin, end)?;
            short_jump(&mut code, skip_coin_name, end)?;
            short_jump(&mut code, skip_zero, end)?;
            short_jump(&mut code, skip_enough, end)?;
            code.push(0x5F);
        }
        Mode::Capacity => {
            code.extend_from_slice(original);
            guard(&mut code, enable, |code| {
                code.extend_from_slice(&[0x53, 0xDB, 0x04, 0x24]);
                fmul(code, factor);
                code.extend_from_slice(&[0xDB, 0x1C, 0x24, 0x5B]);
            })?;
        }
        Mode::FpuBefore => {
            guard(&mut code, enable, |code| fmul(code, factor))?;
            code.extend_from_slice(original);
        }
        Mode::FpuAfter => {
            code.extend_from_slice(original);
            guard(&mut code, enable, |code| fmul(code, factor))?;
        }
        Mode::Xmm0Before => {
            guard(&mut code, enable, |code| mulss(code, factor, false))?;
            code.extend_from_slice(original);
        }
        Mode::Xmm1Before => {
            guard(&mut code, enable, |code| mulss(code, factor, true))?;
            code.extend_from_slice(original);
        }
        Mode::Hunger | Mode::Spawn | Mode::FieldBefore => {
            let displacement = if matches!(spec.mode, Mode::Hunger) {
                original[2]
            } else if matches!(spec.mode, Mode::FieldBefore) {
                original[7]
            } else {
                original[4]
            };
            guard(&mut code, enable, |code| {
                code.extend_from_slice(&[0xD9, 0x45, displacement]);
                fmul(code, factor);
                code.extend_from_slice(&[0xD9, 0x5D, displacement]);
            })?;
            code.extend_from_slice(original);
        }
        Mode::Xmm0After4 => {
            code.extend_from_slice(&original[..4]);
            guard(&mut code, enable, |code| mulss(code, factor, false))?;
            code.extend_from_slice(&original[4..]);
        }
        Mode::CallFlag => {
            let target =
                site as i64 + 5 + i64::from(i32::from_le_bytes(original[1..5].try_into().unwrap()));
            let call_source = cave + code.len() as u32;
            let call = near_jump(call_source, target as u32)?;
            code.extend_from_slice(&[0xE8]);
            code.extend_from_slice(&call[1..]);
            code.extend_from_slice(&[0x85, 0xC0, 0x74, 0x02, 0x31, 0xC0]);
        }
        Mode::MarkerFlag => {
            let target =
                site as i64 + 5 + i64::from(i32::from_le_bytes(original[1..5].try_into().unwrap()));
            let call_source = cave + code.len() as u32;
            let call = near_jump(call_source, target as u32)?;
            code.extend_from_slice(&[0xE8]);
            code.extend_from_slice(&call[1..]);
            let displacement =
                marker_disp.ok_or_else(|| "召唤标记法术限制的字段偏移读取失败".to_string())?;
            guard(&mut code, enable, |code| {
                code.extend_from_slice(&[0xC6, 0x85]);
                code.extend_from_slice(&displacement.to_le_bytes());
                code.push(0);
            })?;
        }
    }
    let continuation = near_jump(cave + code.len() as u32, site + original.len() as u32)?;
    code.extend_from_slice(&continuation);
    Ok(code)
}

fn write_site(process: &mut ctw_memory::LiveProcess, site: u32, bytes: &[u8]) -> bool {
    super::write_cave_site(process, site, bytes)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SiteState {
    Original,
    Patched,
    Foreign,
}

fn site_state(current: &[u8], original: &[u8], patch: &[u8]) -> SiteState {
    if current == original {
        SiteState::Original
    } else if current == patch {
        SiteState::Patched
    } else {
        SiteState::Foreign
    }
}

fn restore_site(
    process: &mut ctw_memory::LiveProcess,
    site: u32,
    original: &[u8],
    patch: &[u8],
) -> Result<(), String> {
    let current = process
        .read_bytes(site, original.len())
        .map_err(|error| format!("增强控制器挂载点读取失败：{error}"))?;
    match site_state(&current, original, patch) {
        SiteState::Original => Ok(()),
        SiteState::Foreign => Err("增强控制器挂载点已被外部改动".into()),
        SiteState::Patched => {
            if !write_site(process, site, original)
                || !process
                    .read_bytes(site, original.len())
                    .is_ok_and(|bytes| bytes == original)
            {
                Err("增强控制器原始指令恢复失败".into())
            } else {
                Ok(())
            }
        }
    }
}

fn install_site(
    process: &mut ctw_memory::LiveProcess,
    site: u32,
    original: &[u8],
    patch: &[u8],
) -> Result<(), String> {
    let current = process
        .read_bytes(site, original.len())
        .map_err(|error| format!("增强控制器挂载点读取失败：{error}"))?;
    if site_state(&current, original, patch) != SiteState::Original {
        return Err("增强控制器挂载点已变化，未安装".into());
    }
    if write_site(process, site, patch)
        && process
            .read_bytes(site, patch.len())
            .is_ok_and(|bytes| bytes == patch)
    {
        return Ok(());
    }
    match restore_site(process, site, original, patch) {
        Ok(()) => Err("增强控制器安装读回失败，已恢复原始指令".into()),
        Err(error) => Err(format!("增强控制器安装读回失败，且{error}")),
    }
}

fn controller_is_current(
    process: &mut ctw_memory::LiveProcess,
    controller: &Controller,
    world_session: Option<&str>,
) -> bool {
    controller.pid == process.pid
        && controller.base == process.base
        && controller.build == process.read_only_build()
        && controller_world_matches(controller, world_session)
        && process
            .read_bytes(controller.site, controller.patch.len())
            .is_ok_and(|bytes| bytes == controller.patch)
}

fn discard_controller_while_paused(
    process: &mut ctw_memory::LiveProcess,
    controller: &Controller,
) -> Result<(), String> {
    if controller.pid != process.pid || controller.base != process.base {
        return Err("增强控制器属于另一个游戏进程".into());
    }
    restore_site(
        process,
        controller.site,
        &controller.original,
        &controller.patch,
    )?;
    process
        .free(controller.cave)
        .map_err(|error| error.to_string())
}

fn discard_controller(
    process: &mut ctw_memory::LiveProcess,
    controller: Controller,
) -> Result<(), Controller> {
    let pause = match process.suspend() {
        Ok(value) => value,
        Err(_) => return Err(controller),
    };
    let result = discard_controller_while_paused(process, &controller);
    drop(pause);
    result.map_err(|_| controller)
}

/// Remove controllers that no longer belong to the attached process or world.
///
/// A world change used to leave an old controller in the local map until the
/// same feature was written again. That made a state-only refresh report the
/// new world while the old update hook was still installed. The current
/// process can safely restore a stale hook while paused. A controller owned by
/// another process is only local bookkeeping and is discarded without touching
/// the new process.
fn prune_stale_controllers(process: &mut ctw_memory::LiveProcess, world_session: Option<&str>) {
    let Ok(mut state) = CONTROLLERS.lock() else {
        return;
    };
    let Some(existing) = state.take() else {
        return;
    };
    let mut retained = HashMap::new();
    let mut stale = Vec::new();
    for (key, controller) in existing {
        if controller.pid == process.pid
            && controller.base == process.base
            && world_session.is_none()
        {
            retained.insert(key, controller);
            continue;
        }
        if controller_is_current(process, &controller, world_session) {
            retained.insert(key, controller);
        } else if controller.pid == process.pid && controller.base == process.base {
            stale.push((key, controller));
        }
        // A controller from another process cannot be safely touched through
        // the newly attached handle. Dropping its local record is intentional.
    }
    if stale.is_empty() {
        *state = Some(retained);
        return;
    }
    // A manual scan while a feature was active may have cached no match
    // for its original bytes. Discard that snapshot when leaving this world.
    invalidate_scan_cache();
    let Ok(_pause) = process.suspend() else {
        retained.extend(stale);
        *state = Some(retained);
        return;
    };
    for (key, controller) in stale {
        if discard_controller_while_paused(process, &controller).is_err() {
            retained.insert(key, controller);
        }
    }
    *state = (!retained.is_empty()).then_some(retained);
}

fn decode_resource_state(raw: &[u8]) -> Result<[i32; 4], String> {
    if raw.len() != 16 {
        return Err("资源保底参数长度错误".into());
    }
    let values: [i32; 4] = std::array::from_fn(|index| {
        i32::from_le_bytes(raw[index * 4..index * 4 + 4].try_into().unwrap())
    });
    if !matches!(values[0], 0 | 1)
        || !matches!(values[2], 0 | 1)
        || !(0..=1_000_000).contains(&values[1])
        || !(0..=1_000_000).contains(&values[3])
    {
        return Err("资源或金币保底参数超出有效范围".into());
    }
    Ok(values)
}

const RESOURCE_RULE_CONFIG_KEY: &str = "resource_floor_rule";

fn resource_floor_rule_from_json(value: &serde_json::Value) -> Option<[i32; 4]> {
    let values = [
        i32::from(value["resource_enabled"].as_bool()?),
        i32::try_from(value["resource_min"].as_i64()?).ok()?,
        i32::from(value["coins_enabled"].as_bool()?),
        i32::try_from(value["coins_min"].as_i64()?).ok()?,
    ];
    resource_floor_values(values[0] != 0, values[1], values[2] != 0, values[3]).ok()
}

fn resource_floor_world_from_json(value: &serde_json::Value) -> Option<String> {
    let value = value
        .get("world_session")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|value| {
            value.len() == 64
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        })?;
    Some(value.to_string())
}

fn persist_resource_floor_rule(values: [i32; 4], world_session: &str) -> Result<(), String> {
    let mut config = super::read_config_for_write()?;
    config[RESOURCE_RULE_CONFIG_KEY] = json!({
        "resource_enabled": values[0] != 0,
        "resource_min": values[1],
        "coins_enabled": values[2] != 0,
        "coins_min": values[3],
        "world_session": world_session,
    });
    super::write_config(&config)
}

const ENHANCEMENT_RULES_CONFIG_KEY: &str = "enhancement_rules";

fn enhancement_rule_from_json(
    key: &str,
    value: &serde_json::Value,
    world_session: &str,
) -> Option<(f64, bool)> {
    let item = spec(key)?;
    if matches!(item.mode, Mode::Resource) {
        return None;
    }
    let stored_world = value.get("world_session")?.as_str()?;
    if stored_world != world_session {
        return None;
    }
    let number = value.get("value")?.as_f64()?;
    let enabled = value.get("enabled").and_then(serde_json::Value::as_bool)?;
    enhancement_value(number).ok()?;
    Some((number, enabled))
}

fn saved_enhancement_values(world_session: &str) -> HashMap<String, (f64, bool)> {
    let config = super::read_config();
    let Some(object) = config[ENHANCEMENT_RULES_CONFIG_KEY].as_object() else {
        return HashMap::new();
    };
    object
        .iter()
        .filter_map(|(key, value)| {
            let (number, _) = enhancement_rule_from_json(key, value, world_session)?;
            let enabled = value.get("enabled").and_then(serde_json::Value::as_bool)?;
            Some((key.clone(), (number, enabled)))
        })
        .collect()
}

fn persist_enhancement_rule(
    key: &str,
    value: f64,
    enabled: bool,
    world_session: &str,
) -> Result<(), String> {
    let value = enhancement_value(value)?;
    let mut config = super::read_config_for_write()?;
    let object = config
        .as_object_mut()
        .ok_or_else(|| "配置格式异常，无法保存倍率规则".to_string())?;
    let rules = object
        .entry(ENHANCEMENT_RULES_CONFIG_KEY)
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(|| "倍率规则配置格式异常".to_string())?;
    rules.insert(
        key.to_string(),
        json!({"value": value, "enabled": enabled, "world_session": world_session}),
    );
    super::write_config(&config)
}

fn decode_enhancement_state(raw: &[u8]) -> Result<(bool, f32), String> {
    if raw.len() != 8 {
        return Err("倍率参数长度错误".into());
    }
    let enabled = u32::from_le_bytes(raw[..4].try_into().unwrap());
    if enabled > 1 {
        return Err("倍率开关状态无效".into());
    }
    let value = f32::from_le_bytes(raw[4..8].try_into().unwrap());
    if !value.is_finite() || !(0.01_f32..=1000.0).contains(&value) {
        return Err("倍率参数超出有效范围".into());
    }
    Ok((enabled != 0, value))
}

fn controller_world_matches(controller: &Controller, world_session: Option<&str>) -> bool {
    world_session.is_some_and(|value| value == controller.world_session)
}

/// 写入并校验控制器参数，同时返回写入前的字节，供上层事务失败时恢复现场。
///
/// 规则持久化属于第二阶段操作。如果持久化失败，调用方必须使用这里返回的
/// 快照恢复内存中的参数，避免界面显示失败但本局已经悄悄改变。
fn write_controller_data_with_previous(
    process: &mut ctw_memory::LiveProcess,
    controller: &Controller,
    bytes: &[u8],
) -> Result<Vec<u8>, String> {
    if !controller_is_current(process, controller, Some(controller.world_session.as_str())) {
        return Err("增强控制器已过期，请重新读取本局状态".into());
    }
    let previous = process
        .read_bytes(controller.data, bytes.len())
        .map_err(|error| format!("读取增强参数失败：{error}"))?;
    let restore = |process: &mut ctw_memory::LiveProcess| -> Result<(), String> {
        process
            .write_bytes(controller.data, &previous)
            .map_err(|error| format!("增强参数回滚失败：{error}"))?;
        if process
            .read_bytes(controller.data, previous.len())
            .is_ok_and(|readback| readback == previous)
        {
            Ok(())
        } else {
            Err("增强参数回滚后读回不一致".into())
        }
    };
    if let Err(error) = process.write_bytes(controller.data, bytes) {
        return match restore(process) {
            Ok(()) => Err(format!("增强参数写入失败，已恢复原值：{error}")),
            Err(rollback) => Err(format!("增强参数写入失败，且{rollback}：{error}")),
        };
    }
    let verified = process
        .read_bytes(controller.data, bytes.len())
        .is_ok_and(|readback| readback == bytes);
    if !verified {
        return match restore(process) {
            Ok(()) => Err("增强参数写入后读回不一致，已恢复原值".into()),
            Err(error) => Err(format!("增强参数写入后读回不一致，且{error}")),
        };
    }
    Ok(previous)
}

fn restore_controller_data(
    process: &mut ctw_memory::LiveProcess,
    controller: &Controller,
    previous: &[u8],
) -> Result<(), String> {
    if !controller_is_current(process, controller, Some(controller.world_session.as_str())) {
        return Err("增强控制器已过期，无法恢复原参数".into());
    }
    process
        .write_bytes(controller.data, previous)
        .map_err(|error| format!("增强参数回滚失败：{error}"))?;
    let readback = process
        .read_bytes(controller.data, previous.len())
        .map_err(|error| format!("增强参数回滚读回失败：{error}"))?;
    if readback != previous {
        return Err("增强参数回滚后读回不一致".into());
    }
    Ok(())
}

fn read_only_error(process: &ctw_memory::LiveProcess) -> Option<serde_json::Value> {
    (!ctw_memory::supports_steam_write(process.read_only_build())).then(|| {
        let build = process.read_only_build();
        json!({
            "ok": false,
            "read_only": true,
            "state": "read_only",
            "build": build,
            "error": "当前游戏构建尚未开放运行时增强写入"
        })
    })
}

fn check_enhancement_session(
    process: &mut ctw_memory::LiveProcess,
    expected_pid: Option<u32>,
    expected_world_session: Option<&str>,
) -> Result<(), String> {
    let expected_pid = expected_pid
        .filter(|value| *value != 0)
        .ok_or_else(|| "缺少本局进程标识，请刷新增强状态".to_string())?;
    let expected_world_session = expected_world_session
        .filter(|value| value.len() == 64)
        .filter(|value| {
            value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        })
        .ok_or_else(|| "缺少或无效的本局世界标识，请刷新增强状态".to_string())?;
    if process.pid != expected_pid {
        return Err("游戏进程已变化，请刷新增强状态".into());
    }
    if super::world_session::source(process).as_deref() != Some(expected_world_session) {
        return Err("当前世界已变化，请刷新增强状态".into());
    }
    Ok(())
}

fn resource_floor_values(
    resource_enabled: bool,
    resource_min: i32,
    coins_enabled: bool,
    coins_min: i32,
) -> Result<[i32; 4], String> {
    if !(0..=1_000_000).contains(&resource_min) || !(0..=1_000_000).contains(&coins_min) {
        return Err("资源和金币保底数量必须在 0～1000000 之间".into());
    }
    Ok([
        i32::from(resource_enabled),
        resource_min,
        i32::from(coins_enabled),
        coins_min,
    ])
}

fn enhancement_value(value: f64) -> Result<f32, String> {
    // 0.01f32 becomes 0.009999999776... in JSON. Accept exactly its
    // roundtrip representation without relaxing the bound for other inputs.
    if value == f64::from(0.01_f32) {
        return Ok(0.01);
    }
    if !value.is_finite() || !(0.01..=1000.0).contains(&value) {
        return Err("倍率必须在 0.01～1000 之间".into());
    }
    let value = value as f32;
    value
        .is_finite()
        .then_some(value)
        .ok_or_else(|| "倍率无法转换为游戏支持的数值".into())
}

fn controller_for(
    process: &mut ctw_memory::LiveProcess,
    item: &'static Spec,
    expected_world_session: &str,
) -> Result<Controller, String> {
    if let Some(error) = read_only_error(process) {
        return Err(error["error"]
            .as_str()
            .unwrap_or("当前游戏版本仅支持读取")
            .into());
    }
    let (site, original) = locate_site(process, item)?;
    let cave = process
        .allocate_executable(0x1000)
        .map_err(|error| format!("分配增强 cave 失败：{error}"))?;
    let result = (|| {
        let pause = process.suspend().map_err(|error| error.to_string())?;
        let world_session = super::world_session::source(process)
            .filter(|value| value == expected_world_session)
            .ok_or_else(|| "当前世界已变化，请重新读取增强状态".to_string())?;
        let data = cave + 0x300;
        let initial = if matches!(item.mode, Mode::Resource) {
            vec![0, 85, 0, 850]
                .into_iter()
                .flat_map(i32::to_le_bytes)
                .collect::<Vec<_>>()
        } else {
            [0u8; 8].to_vec()
        };
        process
            .write_bytes(data, &initial)
            .map_err(|error| error.to_string())?;
        if !matches!(item.mode, Mode::Resource) {
            process
                .write_bytes(data + 4, &item.default.to_le_bytes())
                .map_err(|error| error.to_string())?;
        }
        let marker_disp = if matches!(item.mode, Mode::MarkerFlag) {
            let bytes = process
                .read_bytes(site + 7, 4)
                .map_err(|error| format!("召唤标记法术限制的字段偏移读取失败: {error}"))?;
            Some(i32::from_le_bytes(
                bytes
                    .try_into()
                    .map_err(|_| "召唤标记法术限制的字段偏移长度错误")?,
            ))
        } else {
            None
        };
        let code = build_code(item, &original, cave, data, site, marker_disp)?;
        process
            .write_bytes(cave, &code)
            .map_err(|error| error.to_string())?;
        let patch = {
            let mut bytes = vec![0xE9];
            bytes.extend_from_slice(&near_jump(site, cave)?[1..]);
            bytes.resize(original.len(), 0x90);
            bytes
        };
        let installed = install_site(process, site, &original, &patch);
        drop(pause);
        if let Err(error) = installed {
            return Err(format!("{}：{error}", item.name));
        }
        Ok(Controller {
            pid: process.pid,
            base: process.base,
            build: process.read_only_build(),
            world_session,
            site,
            original,
            patch,
            cave,
            data,
            resource: matches!(item.mode, Mode::Resource),
        })
    })();
    if result.is_err() {
        let _ = process.free(cave);
    }
    result
}

#[tauri::command(rename_all = "snake_case")]
pub(super) async fn get_ctw_enhancement_state(refresh: Option<bool>) -> serde_json::Value {
    tauri::async_runtime::spawn_blocking(move || read_enhancement_state(refresh.unwrap_or(false)))
        .await
        .unwrap_or_else(|error| json!({"ok":false, "error":format!("读取倍率失败：{error}")}))
}

fn read_enhancement_state(refresh: bool) -> serde_json::Value {
    let Ok(_lock) = ENHANCEMENT_LOCK.lock() else {
        return json!({"ok":false,"error":"增强控制器正在退出"});
    };
    if refresh {
        invalidate_scan_cache();
    }
    let mut process = match ctw_memory::LiveProcess::attach(super::GAME_EXE) {
        Ok(value) => value,
        Err(error) => return json!({"ok":false,"error":format!("{error}")}),
    };
    let current_world_session = super::world_session::source(&mut process);
    prune_stale_controllers(&mut process, current_world_session.as_deref());
    // Saved values are input defaults only. Opening the page must not
    // reinstall a controller or rewrite a user's configuration.
    let saved = current_world_session
        .as_deref()
        .map(saved_enhancement_values)
        .unwrap_or_default();
    let guard = CONTROLLERS.lock().ok();
    let mut rows = Vec::new();
    for item in SPECS {
        let (value, saved_enabled) = saved
            .get(item.key)
            .copied()
            .unwrap_or((f64::from(item.default), false));
        let mut row = json!({"key":item.key,"name":item.name,"available":true,"enabled":false,"value":value,"saved_enabled":saved_enabled,"state":"available"});
        let mut installed = false;
        if let Some(map) = guard.as_ref().and_then(|value| value.as_ref()) {
            if let Some(controller) = map.get(item.key) {
                if controller_is_current(&mut process, controller, current_world_session.as_deref())
                {
                    installed = true;
                    if controller.resource {
                        match process
                            .read_bytes(controller.data, 16)
                            .map_err(|error| error.to_string())
                            .and_then(|raw| decode_resource_state(&raw))
                        {
                            Ok(values) => {
                                row = json!({"key":item.key,"name":item.name,"available":true,"resource_enabled":values[0]!=0,"resource_min":values[1],"coins_enabled":values[2]!=0,"coins_min":values[3],"state":"installed"});
                            }
                            Err(error) => {
                                row["state"] = json!("degraded");
                                row["error"] = json!(error);
                            }
                        }
                    } else {
                        match process
                            .read_bytes(controller.data, 8)
                            .map_err(|error| error.to_string())
                            .and_then(|raw| decode_enhancement_state(&raw))
                        {
                            Ok((enabled, value)) => {
                                row = json!({"key":item.key,"name":item.name,"available":true,"enabled":enabled,"value":value,"state":"installed"});
                            }
                            Err(error) => {
                                row["state"] = json!("degraded");
                                row["error"] = json!(error);
                            }
                        }
                    }
                }
            }
        }
        if !installed {
            if let Err(error) = locate_site(&mut process, item) {
                row = json!({"key":item.key,"name":item.name,"available":false,"enabled":false,"value":item.default,"state":"unsupported","error":error});
            }
        }
        rows.push(row);
    }
    if super::world_session::source(&mut process) != current_world_session {
        return json!({"ok":false,"error":"读取期间世界已切换，请重新定位倍率"});
    }
    json!({
        "ok":true,
        "pid":process.pid,
        "build":process.read_only_build(),
        "writable":ctw_memory::supports_steam_write(process.read_only_build()),
        "read_only":!ctw_memory::supports_steam_write(process.read_only_build()),
        "world_session":current_world_session,
        "features":rows
    })
}

#[tauri::command(rename_all = "snake_case")]
pub(super) async fn set_ctw_enhancement(
    key: String,
    value: f64,
    enabled: Option<bool>,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
) -> serde_json::Value {
    tauri::async_runtime::spawn_blocking(move || {
        apply_enhancement(key, value, enabled, expected_pid, expected_world_session)
    })
    .await
    .unwrap_or_else(|error| json!({"ok":false, "error":format!("应用倍率失败：{error}")}))
}

fn apply_enhancement(
    key: String,
    value: f64,
    enabled: Option<bool>,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
) -> serde_json::Value {
    let item = match spec(key.trim()) {
        Some(value) => value,
        None => return json!({"ok":false,"error":"未知的 CTW 辅助功能"}),
    };
    if matches!(item.mode, Mode::Resource) {
        return json!({"ok":false,"error":"资源保底请使用专用设置接口"});
    }
    let value = match enhancement_value(value) {
        Ok(value) => value,
        Err(error) => return json!({"ok":false,"error":error}),
    };
    let Ok(_lock) = ENHANCEMENT_LOCK.lock() else {
        return json!({"ok":false,"error":"增强控制器正在退出"});
    };
    let mut process = match ctw_memory::LiveProcess::attach(super::GAME_EXE) {
        Ok(value) => value,
        Err(error) => return json!({"ok":false,"error":format!("{error}")}),
    };
    if let Some(error) = read_only_error(&process) {
        return error;
    }
    if let Err(error) = check_enhancement_session(
        &mut process,
        expected_pid,
        expected_world_session.as_deref(),
    ) {
        return json!({"ok":false,"error":error});
    }
    prune_stale_controllers(&mut process, expected_world_session.as_deref());
    let mut map = match CONTROLLERS.lock() {
        Ok(value) => value,
        Err(_) => return json!({"ok":false,"error":"增强控制器状态不可用"}),
    };
    let existing_ok = map
        .as_ref()
        .and_then(|value| value.get(item.key))
        .is_some_and(|row| {
            controller_is_current(&mut process, row, expected_world_session.as_deref())
        });
    if !existing_ok {
        if let Some(stale) = map.as_mut().and_then(|items| items.remove(item.key)) {
            if let Err(stale) = discard_controller(&mut process, stale) {
                map.get_or_insert_with(HashMap::new)
                    .insert(item.key.into(), stale);
                return json!({"ok":false,"error":"旧增强控制器未能完整恢复，已保留现场"});
            }
        }
        let expected_world_session = expected_world_session.as_deref().unwrap();
        let new = match controller_for(&mut process, item, expected_world_session) {
            Ok(value) => value,
            Err(error) => return json!({"ok":false,"error":error}),
        };
        let enable = u32::from(enabled.unwrap_or(true));
        let mut bytes = Vec::with_capacity(8);
        bytes.extend_from_slice(&enable.to_le_bytes());
        bytes.extend_from_slice(&value.to_le_bytes());
        let _pause = match process.suspend() {
            Ok(value) => value,
            Err(error) => {
                if let Err(new) = discard_controller(&mut process, new) {
                    map.get_or_insert_with(HashMap::new)
                        .insert(item.key.into(), new);
                }
                return json!({"ok":false,"error":format!("无法暂停游戏：{error}")});
            }
        };
        let previous = match write_controller_data_with_previous(&mut process, &new, &bytes) {
            Ok(previous) => previous,
            Err(error) => {
                drop(_pause);
                if let Err(new) = discard_controller(&mut process, new) {
                    map.get_or_insert_with(HashMap::new)
                        .insert(item.key.into(), new);
                }
                return json!({"ok":false,"error":error});
            }
        };
        if let Err(error) = persist_enhancement_rule(
            item.key,
            f64::from(value),
            enable != 0,
            expected_world_session,
        ) {
            let rollback = restore_controller_data(&mut process, &new, &previous);
            drop(_pause);
            if let Err(new) = discard_controller(&mut process, new) {
                map.get_or_insert_with(HashMap::new)
                    .insert(item.key.into(), new);
            }
            return json!({"ok":false,"error":match rollback {
                Ok(()) => format!("倍率规则保存失败，已恢复本局参数：{error}"),
                Err(rollback) => format!("倍率规则保存失败，且{rollback}：{error}"),
            }});
        }
        map.get_or_insert_with(HashMap::new)
            .insert(item.key.into(), new);
        return json!({"ok":true,"key":item.key,"enabled":enable!=0,"value":value,"verified":true});
    }
    let controllers = map.as_mut().unwrap();
    let controller = controllers.get_mut(item.key).unwrap();
    let _pause = match process.suspend() {
        Ok(value) => value,
        Err(error) => return json!({"ok":false,"error":format!("无法暂停游戏：{error}")}),
    };
    let enable = u32::from(enabled.unwrap_or(true));
    let mut bytes = Vec::with_capacity(8);
    bytes.extend_from_slice(&enable.to_le_bytes());
    bytes.extend_from_slice(&value.to_le_bytes());
    let previous = match write_controller_data_with_previous(&mut process, controller, &bytes) {
        Ok(previous) => previous,
        Err(error) => return json!({"ok":false,"error":error}),
    };
    if let Err(error) = persist_enhancement_rule(
        item.key,
        f64::from(value),
        enable != 0,
        controller.world_session.as_str(),
    ) {
        let detail = match restore_controller_data(&mut process, controller, &previous) {
            Ok(()) => format!("倍率规则保存失败，已恢复本局参数：{error}"),
            Err(rollback) => format!("倍率规则保存失败，且{rollback}：{error}"),
        };
        return json!({"ok":false,"error":detail});
    }
    json!({"ok":true,"key":item.key,"enabled":enable!=0,"value":value,"verified":true})
}

#[tauri::command(rename_all = "snake_case")]
pub(super) fn set_ctw_resource_floor(
    resource_enabled: bool,
    resource_min: i32,
    coins_enabled: bool,
    coins_min: i32,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
) -> serde_json::Value {
    let values =
        match resource_floor_values(resource_enabled, resource_min, coins_enabled, coins_min) {
            Ok(values) => values,
            Err(error) => return json!({"ok":false,"error":error}),
        };
    let Ok(_lock) = ENHANCEMENT_LOCK.lock() else {
        return json!({"ok":false,"error":"增强控制器正在退出"});
    };
    let item = spec("resource_floor").unwrap();
    let mut process = match ctw_memory::LiveProcess::attach(super::GAME_EXE) {
        Ok(value) => value,
        Err(error) => return json!({"ok":false,"error":format!("{error}")}),
    };
    if let Some(error) = read_only_error(&process) {
        return error;
    }
    if let Err(error) = check_enhancement_session(
        &mut process,
        expected_pid,
        expected_world_session.as_deref(),
    ) {
        return json!({"ok":false,"error":error});
    }
    prune_stale_controllers(&mut process, expected_world_session.as_deref());
    let mut map = match CONTROLLERS.lock() {
        Ok(value) => value,
        Err(_) => return json!({"ok":false,"error":"增强控制器状态不可用"}),
    };
    let existing_ok = map
        .as_ref()
        .and_then(|value| value.get(item.key))
        .is_some_and(|row| {
            controller_is_current(&mut process, row, expected_world_session.as_deref())
        });
    if !existing_ok {
        if let Some(stale) = map.as_mut().and_then(|items| items.remove(item.key)) {
            if let Err(stale) = discard_controller(&mut process, stale) {
                map.get_or_insert_with(HashMap::new)
                    .insert(item.key.into(), stale);
                return json!({"ok":false,"error":"旧资源保底控制器未能完整恢复，已保留现场"});
            }
        }
        let expected_world_session = expected_world_session.as_deref().unwrap();
        let new = match controller_for(&mut process, item, expected_world_session) {
            Ok(value) => value,
            Err(error) => return json!({"ok":false,"error":error}),
        };
        let _pause = match process.suspend() {
            Ok(value) => value,
            Err(error) => {
                if let Err(new) = discard_controller(&mut process, new) {
                    map.get_or_insert_with(HashMap::new)
                        .insert(item.key.into(), new);
                }
                return json!({"ok":false,"error":format!("无法暂停游戏：{error}")});
            }
        };
        let bytes: Vec<u8> = values.into_iter().flat_map(i32::to_le_bytes).collect();
        let previous = match write_controller_data_with_previous(&mut process, &new, &bytes) {
            Ok(previous) => previous,
            Err(error) => {
                drop(_pause);
                if let Err(new) = discard_controller(&mut process, new) {
                    map.get_or_insert_with(HashMap::new)
                        .insert(item.key.into(), new);
                }
                return json!({"ok":false,"error":error});
            }
        };
        if let Err(error) = persist_resource_floor_rule(values, expected_world_session) {
            let rollback = restore_controller_data(&mut process, &new, &previous);
            drop(_pause);
            let discard = discard_controller(&mut process, new);
            if let Err(new) = discard {
                map.get_or_insert_with(HashMap::new)
                    .insert(item.key.into(), new);
            }
            let detail = match rollback {
                Ok(()) => format!("规则保存失败，已恢复本局参数：{error}"),
                Err(rollback) => format!("规则保存失败，且参数回滚失败：{error}；{rollback}"),
            };
            return json!({"ok":false,"error":detail});
        }
        map.get_or_insert_with(HashMap::new)
            .insert(item.key.into(), new);
        if resource_enabled || coins_enabled {
            start_resource_worker();
        } else {
            stop_resource_worker();
        }
        return json!({"ok":true,"resource_enabled":resource_enabled,"resource_min":resource_min,"coins_enabled":coins_enabled,"coins_min":coins_min,"verified":true});
    }
    let controllers = map.as_mut().unwrap();
    let controller = controllers.get_mut(item.key).unwrap();
    let _pause = match process.suspend() {
        Ok(value) => value,
        Err(error) => return json!({"ok":false,"error":format!("无法暂停游戏：{error}")}),
    };
    let bytes: Vec<u8> = values.into_iter().flat_map(i32::to_le_bytes).collect();
    let previous = match write_controller_data_with_previous(&mut process, controller, &bytes) {
        Ok(previous) => previous,
        Err(error) => return json!({"ok":false,"error":error}),
    };
    if let Err(error) =
        persist_resource_floor_rule(values, expected_world_session.as_deref().unwrap())
    {
        let detail = match restore_controller_data(&mut process, controller, &previous) {
            Ok(()) => format!("规则保存失败，已恢复本局参数：{error}"),
            Err(rollback) => format!("规则保存失败，且参数回滚失败：{error}；{rollback}"),
        };
        return json!({"ok":false,"error":detail});
    }
    if resource_enabled || coins_enabled {
        start_resource_worker();
    } else {
        stop_resource_worker();
    }
    json!({"ok":true,"resource_enabled":resource_enabled,"resource_min":resource_min,"coins_enabled":coins_enabled,"coins_min":coins_min,"verified":true})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optimized_lookup_matches_full_mask_including_overlaps_and_edges() {
        for spec in SPECS {
            let (signature, _) = dynamic_signature(spec.key).unwrap();
            let (pattern, mask) = parse_signature(signature).unwrap();
            let mut example = pattern.clone();
            for (byte, &required) in example.iter_mut().zip(&mask) {
                if !required {
                    *byte = 0xAB;
                }
            }
            let image = [&example[..], &[0; 31], &example[..]].concat();
            let expected = image
                .windows(pattern.len())
                .enumerate()
                .filter_map(|(i, window)| matches_signature(window, &pattern, &mask).then_some(i))
                .collect::<Vec<_>>();
            assert_eq!(
                signature_hits(&image, &pattern, &mask),
                expected,
                "{}",
                spec.key
            );
            assert_eq!(signature_hits(&example, &pattern, &mask), vec![0]);
            assert!(signature_hits(&example[1..], &pattern, &mask).is_empty());
        }
        assert_eq!(signature_hits(b"aaaa", b"aaa", &[true; 3]), vec![0, 1]);
        let (pattern, mask) = parse_signature("?? 62 63 ??").unwrap();
        assert_eq!(signature_hits(b"bcabcdxbc", &pattern, &mask), vec![2]);
    }

    #[test]
    fn minimum_rate_round_trips_through_input_config_and_controller() {
        let value = enhancement_value(0.01).unwrap();
        let wire = json!(value).as_f64().unwrap();
        assert_eq!(enhancement_value(wire).unwrap(), value);
        assert!(enhancement_value(0.0099999999).is_err());
        let raw = [1u32.to_le_bytes(), value.to_le_bytes()].concat();
        assert_eq!(decode_enhancement_state(&raw), Ok((true, value)));
        let world = "c".repeat(64);
        assert_eq!(
            enhancement_rule_from_json(
                "dig_time_multiplier",
                &json!({"value":wire,"enabled":true,"world_session":world}),
                &world
            ),
            Some((wire, true))
        );
    }

    #[test]
    fn dynamic_signatures_keep_instruction_lengths() {
        let expected = [
            ("resource_floor", 26, 26),
            ("carry_capacity_multiplier", 14, 6),
            ("run_speed_multiplier", 17, 6),
            ("climb_speed_multiplier", 14, 8),
            ("hunger_rate_multiplier", 25, 10),
            ("worker_spawn_multiplier", 23, 5),
            ("build_time_multiplier", 26, 10),
            ("dig_time_multiplier", 8, 6),
            ("craft_speed_multiplier", 40, 8),
            ("pyramid_spell_limit", 22, 5),
            ("explosion_radius_multiplier", 15, 8),
            ("spawn_marker_spell_limit", 20, 5),
            ("damage_multiplier", 14, 9),
            ("item_skill_gain_multiplier", 17, 5),
        ];
        for (key, pattern_len, site_size) in expected {
            let (signature, size) = dynamic_signature(key).unwrap();
            let (pattern, mask) = parse_signature(signature).unwrap();
            assert_eq!(pattern.len(), pattern_len, "{key}");
            assert_eq!(pattern.len(), mask.len(), "{key}");
            assert_eq!(size, site_size, "{key}");
        }
    }

    #[test]
    fn field_before_uses_the_x87_field_displacement_at_byte_seven() {
        let original = [0x0F, 0x57, 0xC9, 0xF3, 0x0F, 0x5C, 0x45, 0xA8];
        let spec = Spec {
            key: "test",
            name: "test",
            rva: 0,
            original: &[],
            mode: Mode::FieldBefore,
            default: 1.0,
        };
        let code = build_code(&spec, &original, 0x1000, 0x2000, 0x3000, None).unwrap();
        assert!(code.windows(3).any(|window| window == [0xD9, 0x45, 0xA8]));
        assert!(code.windows(3).any(|window| window == [0xD9, 0x5D, 0xA8]));
    }

    #[test]
    fn resource_floor_writes_both_xor_encoded_copies() {
        let code = build_code(&SPECS[0], SPECS[0].original, 0x1000, 0x2000, 0x3000, None).unwrap();
        let first = [
            0x8B, 0xCF, 0x33, 0x8E, 0x8C, 0x00, 0x00, 0x00, 0x89, 0x8E, 0xE4, 0x01, 0x00, 0x00,
        ];
        let second = [
            0x8B, 0xCF, 0x33, 0x8E, 0xE8, 0x01, 0x00, 0x00, 0x89, 0x86, 0xEC, 0x01, 0x00, 0x00,
        ];
        assert!(code.windows(first.len()).any(|window| window == first));
        assert!(code.windows(second.len()).any(|window| window == second));
        assert!(code.windows(2).any(|window| window == [0x89, 0xF8]));
        assert!(!code
            .windows(6)
            .any(|window| window == [0x8B, 0xCF, 0x89, 0x8E, 0xE4, 0x01]));
    }

    #[test]
    fn resource_floor_validation_keeps_disabled_values_and_rejects_overflow() {
        assert_eq!(
            resource_floor_values(false, 0, true, 1_000_000).unwrap(),
            [0, 0, 1, 1_000_000]
        );
        assert!(resource_floor_values(true, -1, true, 0).is_err());
        assert!(resource_floor_values(true, 0, true, 1_000_001).is_err());
    }

    #[test]
    fn enhancement_value_rejects_non_finite_and_preserves_float32_readback() {
        assert_eq!(enhancement_value(2.0).unwrap(), 2.0_f32);
        assert!(enhancement_value(f64::NAN).is_err());
        assert!(enhancement_value(f64::INFINITY).is_err());
        assert!(enhancement_value(0.009).is_err());
        assert!(enhancement_value(1000.1).is_err());
    }

    #[test]
    fn resource_state_decoder_rejects_corrupt_switches_and_floor_values() {
        let valid = [1_i32, 85, 1, 850]
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect::<Vec<_>>();
        assert_eq!(decode_resource_state(&valid).unwrap(), [1, 85, 1, 850]);

        let invalid_switch = [2_i32, 85, 1, 850]
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect::<Vec<_>>();
        assert!(decode_resource_state(&invalid_switch).is_err());

        let invalid_floor = [1_i32, 1_000_001, 1, 850]
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect::<Vec<_>>();
        assert!(decode_resource_state(&invalid_floor).is_err());
        assert!(decode_resource_state(&valid[..12]).is_err());
    }

    #[test]
    fn persisted_resource_rule_requires_all_four_valid_fields() {
        let value = json!({
            "resource_enabled": true,
            "resource_min": 85,
            "coins_enabled": false,
            "coins_min": 850
        });
        assert_eq!(resource_floor_rule_from_json(&value), Some([1, 85, 0, 850]));
        assert!(resource_floor_rule_from_json(&json!({"resource_enabled":true})).is_none());
        assert!(resource_floor_rule_from_json(&json!({
            "resource_enabled": true,
            "resource_min": -1,
            "coins_enabled": false,
            "coins_min": 0
        }))
        .is_none());
    }

    #[test]
    fn persisted_resource_rule_is_scoped_to_a_valid_world_session() {
        let world = "a".repeat(64);
        assert_eq!(
            resource_floor_world_from_json(&json!({"world_session": world})),
            Some("a".repeat(64))
        );
        assert!(resource_floor_world_from_json(&json!({"world_session": "old"})).is_none());
        assert!(resource_floor_world_from_json(&json!({"resource_min": 85})).is_none());
        assert!(resource_floor_world_from_json(&json!({
            "world_session": "A".repeat(64)
        }))
        .is_none());
    }

    #[test]
    fn persisted_multiplier_rule_is_scoped_and_validated() {
        let world = "b".repeat(64);
        assert_eq!(
            enhancement_rule_from_json(
                "craft_speed_multiplier",
                &json!({"value": 2.0, "enabled": true, "world_session": world}),
                &"b".repeat(64),
            ),
            Some((2.0, true))
        );
        assert!(enhancement_rule_from_json(
            "craft_speed_multiplier",
            &json!({"value": 2.0, "enabled": true, "world_session": "a".repeat(64)}),
            &"b".repeat(64),
        )
        .is_none());
        assert!(enhancement_rule_from_json(
            "resource_floor",
            &json!({"value": 2.0, "enabled": true, "world_session": "b".repeat(64)}),
            &"b".repeat(64),
        )
        .is_none());
        assert!(enhancement_rule_from_json(
            "craft_speed_multiplier",
            &json!({"value": 0.0, "enabled": true, "world_session": "b".repeat(64)}),
            &"b".repeat(64),
        )
        .is_none());
    }

    #[test]
    fn enhancement_state_decoder_rejects_invalid_switches_values_and_lengths() {
        let valid = [
            1_u32.to_le_bytes().as_slice(),
            2.0_f32.to_le_bytes().as_slice(),
        ]
        .concat();
        assert_eq!(decode_enhancement_state(&valid).unwrap(), (true, 2.0));

        let invalid_switch = [
            2_u32.to_le_bytes().as_slice(),
            2.0_f32.to_le_bytes().as_slice(),
        ]
        .concat();
        assert!(decode_enhancement_state(&invalid_switch).is_err());

        let invalid_value = [
            1_u32.to_le_bytes().as_slice(),
            f32::NAN.to_le_bytes().as_slice(),
        ]
        .concat();
        assert!(decode_enhancement_state(&invalid_value).is_err());
        assert!(decode_enhancement_state(&valid[..4]).is_err());
    }

    #[test]
    fn controller_requires_the_same_world_session() {
        let controller = Controller {
            pid: 42,
            base: 0x400000,
            build: Some(ctw_memory::STEAM_27501645),
            world_session: "a".repeat(64),
            site: 0,
            original: Vec::new(),
            patch: Vec::new(),
            cave: 0,
            data: 0,
            resource: false,
        };
        assert!(controller_world_matches(
            &controller,
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        ));
        assert!(!controller_world_matches(
            &controller,
            Some("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb")
        ));
        assert!(!controller_world_matches(&controller, None));
    }

    #[test]
    fn current_build_unconfirmed_specs_have_no_fixed_address_fallback() {
        for key in [
            "carry_capacity_multiplier",
            "run_speed_multiplier",
            "climb_speed_multiplier",
            "hunger_rate_multiplier",
            "worker_spawn_multiplier",
            "build_time_multiplier",
            "craft_speed_multiplier",
        ] {
            let item = spec(key).unwrap();
            assert_eq!(item.rva, 0, "{key} 不能回退到旧固定地址");
            assert!(item.original.is_empty(), "{key} 不能保留旧原字节");
            assert!(dynamic_signature(key).is_some(), "{key} 缺少候选诊断特征码");
        }
    }

    #[test]
    #[ignore = "需要正在运行的 Steam 27501645，仅做只读入口诊断"]
    fn current_steam_unconfirmed_multiplier_entries_emit_pdb_and_signature_diagnostics() {
        let mut process = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
        assert_eq!(process.read_only_build(), Some(ctw_memory::STEAM_27501645));
        let (module_base, module_size) =
            ctw_memory::module_extent(process.pid, crate::GAME_EXE).unwrap();
        let image = process
            .read_bytes(module_base, module_size as usize)
            .unwrap();

        // `pdb_publics.txt` stores section-1 offsets.  The current PE text
        // section begins at RVA 0x1000.  These are diagnostic anchors only.
        let anchors = [
            ("carry_capacity_multiplier", "Worker::Update", 0x95F000u32),
            ("run_speed_multiplier", "Worker::Update", 0x95F000u32),
            ("climb_speed_multiplier", "Worker::Update", 0x95F000u32),
            (
                "hunger_rate_multiplier",
                "Worker::UpdateHealtSatiety",
                0x9DD110u32,
            ),
            (
                "worker_spawn_multiplier",
                "DwarfSpawner::UpdateSpawns",
                0xA84278u32,
            ),
            (
                "build_time_multiplier",
                "AIManager::CheckBuildTask",
                0x7E12C4u32,
            ),
            (
                "craft_speed_multiplier",
                "CraftTablePanel::ApplyCraft",
                0x97C03Cu32,
            ),
        ];
        for (key, symbol, section_offset) in anchors {
            let item = spec(key).unwrap();
            let (signature, _) = dynamic_signature(key).unwrap();
            let (pattern, mask) = parse_signature(signature).unwrap();
            let hits = image
                .windows(pattern.len())
                .enumerate()
                .filter(|(_, window)| {
                    window
                        .iter()
                        .zip(pattern.iter().zip(mask.iter()))
                        .all(|(actual, (expected, required))| !*required || actual == expected)
                })
                .map(|(index, _)| module_base + index as u32)
                .collect::<Vec<_>>();
            let anchor = process
                .read_bytes(module_base + section_offset + 0x1000, 24)
                .unwrap();
            println!(
                "{key}: {symbol}, candidate_hits={}, candidates={hits:?}, optimized={:?}, anchor_bytes={anchor:?}",
                hits.len(),
                cached_signature_hits(&process, key).ok(),
            );
            assert_eq!(item.rva, 0);
        }
    }

    #[test]
    #[ignore = "需要正在运行的 Steam 27501645 世界，仅用于现场恢复验收"]
    fn current_steam_climb_speed_unique_hit_writes_reads_back_and_restores() {
        dispose_ctw_enhancement_controllers();
        let mut process = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
        assert_eq!(process.read_only_build(), Some(ctw_memory::STEAM_27501645));
        let world_session = crate::world_session::source(&mut process).unwrap();
        let item = spec("climb_speed_multiplier").unwrap();
        let (site, original) = locate_site(&mut process, item).unwrap();
        assert_eq!(site, process.base + 0x85FD5E);
        assert_eq!(original.len(), 8);
        assert_eq!(original[..4], [0xF3, 0x0F, 0x11, 0x87]);

        let result = apply_enhancement(
            "climb_speed_multiplier".into(),
            1.0,
            Some(true),
            Some(process.pid),
            Some(world_session),
        );
        dispose_ctw_enhancement_controllers();
        assert_eq!(result["ok"], true, "攀爬速度倍率现场写入失败：{result}");
        assert_eq!(result["verified"], true, "攀爬速度倍率读回未确认：{result}");

        let mut restored = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
        assert_eq!(
            restored.read_bytes(site, original.len()).unwrap(),
            original,
            "攀爬速度倍率关闭后未恢复原字节"
        );
        let (_, reread_original) = locate_site(&mut restored, item).unwrap();
        assert_eq!(reread_original, original);
    }

    #[test]
    #[ignore = "需要正在运行的 Steam 27501645 世界，仅用于现场恢复验收"]
    fn current_steam_carry_capacity_unique_hit_writes_reads_back_and_restores() {
        dispose_ctw_enhancement_controllers();
        let mut process = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
        assert_eq!(process.read_only_build(), Some(ctw_memory::STEAM_27501645));
        let world_session = crate::world_session::source(&mut process).unwrap();
        let item = spec("carry_capacity_multiplier").unwrap();
        let (site, original) = locate_site(&mut process, item).unwrap();
        assert_eq!(original.len(), 6);
        let result = apply_enhancement(
            "carry_capacity_multiplier".into(),
            1.0,
            Some(true),
            Some(process.pid),
            Some(world_session),
        );
        dispose_ctw_enhancement_controllers();
        assert_eq!(result["ok"], true, "搬运容量倍率现场写入失败：{result}");
        assert_eq!(result["verified"], true, "搬运容量倍率读回未确认：{result}");

        let mut restored = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
        assert_eq!(
            restored.read_bytes(site, original.len()).unwrap(),
            original,
            "搬运容量倍率关闭后未恢复原字节"
        );
        let (_, reread_original) = locate_site(&mut restored, item).unwrap();
        assert_eq!(reread_original, original);
    }

    #[test]
    #[ignore = "需要正在运行的 Steam 27501645 世界，仅用于现场恢复验收"]
    fn current_steam_craft_speed_unique_hit_writes_reads_back_and_restores() {
        dispose_ctw_enhancement_controllers();
        let mut process = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
        assert_eq!(process.read_only_build(), Some(ctw_memory::STEAM_27501645));
        let world_session = crate::world_session::source(&mut process).unwrap();
        let item = spec("craft_speed_multiplier").unwrap();
        let (site, original) = locate_site(&mut process, item).unwrap();
        assert_eq!(original.len(), 8);
        let result = apply_enhancement(
            "craft_speed_multiplier".into(),
            1.0,
            Some(true),
            Some(process.pid),
            Some(world_session),
        );
        dispose_ctw_enhancement_controllers();
        assert_eq!(result["ok"], true, "制作速度倍率现场写入失败：{result}");
        assert_eq!(result["verified"], true, "制作速度倍率读回未确认：{result}");

        let mut restored = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
        assert_eq!(
            restored.read_bytes(site, original.len()).unwrap(),
            original,
            "制作速度倍率关闭后未恢复原字节"
        );
        let (_, reread_original) = locate_site(&mut restored, item).unwrap();
        assert_eq!(reread_original, original);
    }

    #[test]
    #[ignore = "需要正在运行的 Steam 27501645 世界，仅用于现场恢复验收"]
    fn current_steam_other_unique_multiplier_hits_write_read_back_and_restore() {
        dispose_ctw_enhancement_controllers();
        let mut process = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
        assert_eq!(process.read_only_build(), Some(ctw_memory::STEAM_27501645));
        let world_session = crate::world_session::source(&mut process).unwrap();
        let pid = process.pid;
        let keys = [
            "run_speed_multiplier",
            "hunger_rate_multiplier",
            "worker_spawn_multiplier",
            "build_time_multiplier",
        ];
        let mut sites = Vec::new();
        for key in keys {
            let item = spec(key).unwrap();
            let (site, original) = locate_site(&mut process, item).unwrap();
            if key == "run_speed_multiplier" {
                assert_eq!(site, process.base + 0x85FC2F);
                assert_eq!(original.len(), 6);
            }
            let result = apply_enhancement(
                key.into(),
                1.0,
                Some(true),
                Some(pid),
                Some(world_session.clone()),
            );
            assert_eq!(result["ok"], true, "{key} 现场写入失败：{result}");
            assert_eq!(result["verified"], true, "{key} 读回未确认：{result}");
            sites.push((key, site, original));
        }

        dispose_ctw_enhancement_controllers();
        let mut restored = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
        for (key, site, original) in sites {
            assert_eq!(
                restored.read_bytes(site, original.len()).unwrap(),
                original,
                "{key} 关闭后未恢复原字节"
            );
            let (_, reread_original) = locate_site(&mut restored, spec(key).unwrap()).unwrap();
            assert_eq!(reread_original, original, "{key} 恢复后特征码不一致");
        }
    }

    #[test]
    #[ignore = "需要正在运行的 Steam 27501645 世界，仅用于读取当前倍率入口"]
    fn current_steam_relocated_enhancement_state_report() {
        let start = std::time::Instant::now();
        let state = read_enhancement_state(true);
        let cold = start.elapsed();
        assert_eq!(state["ok"], true, "{state}");
        let warm_start = std::time::Instant::now();
        let warm = read_enhancement_state(false);
        let warm_time = warm_start.elapsed();
        assert_eq!(state["features"], warm["features"]);
        let rows = state["features"].as_array().unwrap();
        eprintln!(
            "rates cold={cold:?} warm={warm_time:?} available={}/{}",
            rows.iter().filter(|row| row["available"] == true).count(),
            rows.len()
        );
        for key in [
            "run_speed_multiplier",
            "climb_speed_multiplier",
            "hunger_rate_multiplier",
            "worker_spawn_multiplier",
            "build_time_multiplier",
        ] {
            let row = state["features"]
                .as_array()
                .and_then(|rows| rows.iter().find(|row| row["key"] == key))
                .unwrap_or_else(|| panic!("缺少现场功能行 {key}"));
            eprintln!("{key}: {row}");
        }
    }

    #[test]
    #[ignore = "需要当前 Steam 世界，验证一个倍率开关实际安装并恢复"]
    fn current_steam_enhancement_enable_readback_round_trip() {
        struct Cleanup;
        impl Drop for Cleanup {
            fn drop(&mut self) {
                dispose_ctw_enhancement_controllers();
            }
        }
        let _cleanup = Cleanup;
        let mut process = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
        assert_eq!(process.read_only_build(), Some(ctw_memory::STEAM_27501645));
        let pid = process.pid;
        let world = crate::world_session::source(&mut process).unwrap();
        let applied = apply_enhancement(
            "damage_multiplier".into(),
            2.0,
            Some(true),
            Some(pid),
            Some(world.clone()),
        );
        assert_eq!(applied["ok"], true, "{applied}");
        assert_eq!(applied["enabled"], true, "{applied}");
        let state = read_enhancement_state(false);
        let row = state["features"]
            .as_array()
            .and_then(|rows| rows.iter().find(|row| row["key"] == "damage_multiplier"))
            .unwrap();
        assert_eq!(row["state"], "installed", "{state}");
        assert_eq!(row["enabled"], true, "{state}");
        assert!((row["value"].as_f64().unwrap() - 2.0).abs() < 0.000001);
        let disabled = apply_enhancement(
            "damage_multiplier".into(),
            2.0,
            Some(false),
            Some(pid),
            Some(world),
        );
        assert_eq!(disabled["ok"], true, "{disabled}");
        dispose_ctw_enhancement_controllers();
        eprintln!("enhancement enable readback: applied={applied} row={row} disabled={disabled}");
    }

    #[test]
    #[ignore = "恢复异常退出后遗留的挖掘倍率挂载点"]
    fn current_steam_recover_orphaned_dig_hook() {
        let mut process = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
        assert_eq!(process.read_only_build(), Some(ctw_memory::STEAM_27501645));
        let site = process.base + 0x80D649;
        let current = process.read_bytes(site, 6).unwrap();
        if current.first() != Some(&0xE9) {
            return;
        }
        let displacement = i32::from_le_bytes(current[1..5].try_into().unwrap());
        let cave = ((site + 5) as i64 + i64::from(displacement)) as u32;
        let _pause = process.suspend().unwrap();
        let original = [0xD8, 0x8D, 0x50, 0xFF, 0xFF, 0xFF];
        assert!(super::super::write_cave_site(&mut process, site, &original));
        assert_eq!(process.read_bytes(site, original.len()).unwrap(), original);
        let _ = process.free(cave);
    }

    #[test]
    #[ignore = "需要正在运行的 Steam 27501645 世界，仅用于现场回归"]
    fn current_steam_enhancements_install_read_back_and_dispose() {
        let mut process = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
        assert_eq!(process.read_only_build(), Some(ctw_memory::STEAM_27501645));
        let world_session = crate::world_session::source(&mut process).unwrap();
        let pid = process.pid;

        let state = read_enhancement_state(false);
        assert_eq!(state["ok"], true);
        for key in [
            "resource_floor",
            "carry_capacity_multiplier",
            "dig_time_multiplier",
            "run_speed_multiplier",
            "climb_speed_multiplier",
            "hunger_rate_multiplier",
            "worker_spawn_multiplier",
            "build_time_multiplier",
            "craft_speed_multiplier",
            "pyramid_spell_limit",
            "explosion_radius_multiplier",
            "spawn_marker_spell_limit",
            "damage_multiplier",
            "item_skill_gain_multiplier",
        ] {
            let row = state["features"]
                .as_array()
                .and_then(|rows| rows.iter().find(|row| row["key"] == key))
                .unwrap_or_else(|| panic!("缺少现场功能行 {key}"));
            assert_eq!(row["available"], true, "{key}");
        }

        let keys = [
            "carry_capacity_multiplier",
            "dig_time_multiplier",
            "run_speed_multiplier",
            "climb_speed_multiplier",
            "hunger_rate_multiplier",
            "worker_spawn_multiplier",
            "build_time_multiplier",
            "craft_speed_multiplier",
            "pyramid_spell_limit",
            "explosion_radius_multiplier",
            "spawn_marker_spell_limit",
            "damage_multiplier",
            "item_skill_gain_multiplier",
        ];
        let mut multipliers = Vec::new();
        let mut failures = Vec::new();
        for key in keys {
            let result = apply_enhancement(
                key.into(),
                1.0,
                Some(true),
                Some(pid),
                Some(world_session.clone()),
            );
            if result["ok"] == true && result["verified"] == true {
                multipliers.push(result);
            } else {
                failures.push(format!("{key}: {result}"));
            }
        }
        let resource =
            set_ctw_resource_floor(false, 111, false, 777, Some(pid), Some(world_session));
        let after = read_enhancement_state(false);
        dispose_ctw_enhancement_controllers();

        assert!(failures.is_empty(), "倍率现场失败：{}", failures.join("；"));
        assert_eq!(multipliers.len(), 13);
        assert_eq!(resource["ok"], true);
        assert_eq!(resource["verified"], true);
        let rows = after["features"].as_array().unwrap();
        let speed = rows
            .iter()
            .find(|row| row["key"] == "dig_time_multiplier")
            .unwrap();
        assert_eq!(speed["state"], "installed");
        assert_eq!(speed["enabled"], true);
        assert_eq!(speed["value"], 1.0);
        let floor = rows
            .iter()
            .find(|row| row["key"] == "resource_floor")
            .unwrap();
        assert_eq!(floor["state"], "installed");
        assert_eq!(floor["resource_min"], 111);
        assert_eq!(floor["coins_min"], 777);
    }

    #[test]
    #[ignore = "需要正在运行的 Steam 27501645 世界，仅用于现场触发后恢复资源保底"]
    fn current_steam_resource_floor_effect_round_trip_restores_all_changed_items() {
        if std::env::var_os("CTW_RESOURCE_LIVE_EFFECT").is_none() {
            return;
        }
        let mut process = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
        assert_eq!(process.read_only_build(), Some(ctw_memory::STEAM_27501645));
        let pid = process.pid;
        let base = process.base;
        let world_session = crate::world_session::source(&mut process).unwrap();
        let image = process.image_path();
        let before = ctw_game::Game::new(&mut process, base)
            .read_items(image.as_deref())
            .unwrap();
        let Some(target) = before
            .iter()
            .find(|item| item.name_en.eq_ignore_ascii_case("money"))
            .or_else(|| {
                before
                    .iter()
                    .find(|item| !item.name_en.eq_ignore_ascii_case("money"))
            })
            .filter(|item| (0..=99_899).contains(&item.qty))
        else {
            println!("RESOURCE_LIVE_EFFECT_SKIPPED=no suitable resource slot");
            return;
        };
        let target_slot = target.slot;
        let target_before = target.qty;
        let floor = target_before.saturating_add(100).min(99_999);
        let is_money = target.name_en.eq_ignore_ascii_case("money");
        let armed = set_ctw_resource_floor(
            !is_money,
            if is_money { 0 } else { floor },
            is_money,
            if is_money { floor } else { 0 },
            Some(pid),
            Some(world_session.clone()),
        );
        assert_eq!(armed["ok"], true, "{armed}");

        std::thread::sleep(std::time::Duration::from_secs(5));
        let after = ctw_game::Game::new(&mut process, base)
            .read_items(image.as_deref())
            .unwrap();
        let target_after = after
            .iter()
            .find(|item| item.slot == target_slot)
            .map(|item| item.qty)
            .unwrap_or_default();
        let triggered = target_after >= floor;
        let changed: Vec<_> = before
            .iter()
            .filter_map(|old| {
                after
                    .iter()
                    .find(|current| current.slot == old.slot)
                    .filter(|current| current.qty != old.qty)
                    .map(|_| (old.slot, old.qty))
            })
            .collect();

        // Reading the page again must not restart a retired resource rule.
        dispose_ctw_enhancement_controllers();
        drop(process);
        let reentered = read_enhancement_state(false);
        let reentered_floor = reentered["features"]
            .as_array()
            .and_then(|rows| rows.iter().find(|row| row["key"] == "resource_floor"))
            .unwrap();
        let auto_restarted = reentered_floor["state"] == "installed";

        let mut reattached = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
        assert_eq!(reattached.pid, pid);
        assert_eq!(
            reattached.read_only_build(),
            Some(ctw_memory::STEAM_27501645)
        );
        let reattached_base = reattached.base;
        let reattached_image = reattached.image_path();
        let disable = set_ctw_resource_floor(
            false,
            0,
            false,
            0,
            Some(reattached.pid),
            Some(world_session),
        );
        assert_eq!(disable["ok"], true, "{disable}");
        let restore_result = {
            let _pause = reattached.suspend().unwrap();
            ctw_game::Game::new(&mut reattached, reattached_base)
                .write_item_quantities_atomic(&changed)
        };
        dispose_ctw_enhancement_controllers();
        restore_result.unwrap();
        assert!(!auto_restarted, "查看倍率页意外重新开启了保底");
        eprintln!(
            "resource floor live effect: target_before={target_before} floor={floor} target_after={target_after} changed_slots={}",
            changed.len()
        );
        assert!(triggered, "游戏线程没有把目标资源提升到保底值");
        assert_eq!(
            ctw_game::Game::new(&mut reattached, reattached_base)
                .read_items(reattached_image.as_deref())
                .unwrap()
                .iter()
                .find(|item| item.slot == target_slot)
                .map(|item| item.qty),
            Some(target_before)
        );
    }
}
