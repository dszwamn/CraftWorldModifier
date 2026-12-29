//! Weather state reading and native-fade-based control for Craft The World Steam 27594712.
//!
//! All offsets verified against live PID 23832 (image base 0x390000, PE timestamp 0x6b2a3b46)
//! and by disassembling the native Weather methods:
//! - Global `Weather` (precipitation controller) slot: `[base + 0xE91074]` -> `Weather*` (size 0x9C).
//! - `Weather::IsRain()` (RVA 0x7FF6F0): `cmp dword ptr [ecx+0x14], 0; setne al; ret`.
//! - `Weather+0x14`: precipitation state (0 = clear, 1 = light rain, 2 = medium rain, 3 = heavy rain / storm).
//! - `Weather+0x0C` (f32): next-rain countdown when clear (~150-290s natural range); phase countdown while raining.
//! - `Weather+0x10` (f32): current phase duration timer; when it crosses <= 0 native Update enters fade-out phase.
//! - `Weather+0x98` (i32): native forced precipitation-level override. Native Update code:
//!     `mov eax, [esi+0x98]; test eax, eax; je skip; mov [esi+0x14], eax`.
//!   Setting 0 restores natural weighted random level; 1/2/3 forces light/medium/heavy.
//! - `Weather+0x64..0x6C`: `iqArray<Precipitation*>` (begin/end/cap) of active precipitation emitters.
//! - Native `Precipitation::Fade()` sets byte `[+0x49] = 1` and `float [+0x5C] = 1.0`. In `Precipitation::Update`,
//!   while `+0x49 != 0` it subtracts `delta / fade_const` from `+0x5C`; once `+0x5C <= 0` it writes
//!   `word ptr [+0x48] = 0` (clearing both `+0x48` active and `+0x49` fading flags), upon which Weather's own
//!   update loop removes/frees the emitter and resets `Weather+0x14 = 0` and next-rain timer `+0x0C`.
//!   We accelerate the native fade by marking `+0x49 = 1` and setting `+0x5C = 0.001` so game logic cleans
//!   up all particles, sound effects and timers itself on its own game thread.

use serde::{Deserialize, Serialize};

use crate::layout_consts::*;
use crate::mem::LiveProcess;

pub const EXPECTED_BUILD: u32 = 27594712;
pub const W_SLOT_RVA: u32 = 0xE91074;
/// World singleton slot RVA (verified in bag-to-warehouse and weather experiments).
pub const WORLD_SLOT_RVA: u32 = 0xEB2650;
/// Climate / planet settings object slot RVA (discovered via disasm of Weather BeginRain: `[0x1290E7C]` with image base 0x400000).
pub const CLIMATE_PTR_RVA: u32 = 0x1290E7C - 0x400000; // = 0xE90E7C
/// Climate type field offset inside climate object: 0 = cold (snow), 1 = normal (rain), 2 = hot.
pub const OFF_CLIMATE_TYPE: u32 = 0x260;
/// World planet/region name std::string offset inside World* (verified reading 'usual_medium' on live process).
pub const WORLD_PLANET_NAME_OFF: u32 = 0x3FC;

/// Live vtable RVAs identified via RTTI TypeDescriptor on build 27594712:
/// Rain = .?AVRain@@ at RVA 0xC7A6AC, Snow = .?AVSnow@@ at RVA 0xC7E8D8.
const VT_RAIN_RVA: u32 = 0xC7A6AC;
const VT_SNOW_RVA: u32 = 0xC7E8D8;

/// Function head signature of `luaWorld::putRoom` (RVA 0x55FAE0) verifying build 27594712.
const BUILD_SIG_RVA: u32 = 0x55FAE0;
const BUILD_SIG_BYTES: [u8; 8] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF, 0x68, 0xCF, 0x1D];

const OFF_TIMER_C: u32 = 0x0C;
const OFF_PHASE_DUR: u32 = 0x10;
const OFF_STATE: u32 = 0x14;
const OFF_PARTICLES_VEC: u32 = 0x64;
const OFF_LEVEL_OVERRIDE: u32 = 0x98;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeatherStatus {
    pub pid: u32,
    pub weather_object: u32,
    pub is_raining: bool,
    pub state_code: i32,
    pub state_label: String,
    pub precip_kind: String,
    pub planet_name: String,
    pub climate_code: i32,
    pub climate_label: String,
    pub next_rain_timer_s: f32,
    pub phase_timer_s: f32,
    pub active_particles: i32,
    pub level_override: i32,
}

pub fn climate_label_of(code: i32) -> String {
    match code {
        0 => "寒冷气候 (cold，自然降水为下雪)".to_string(),
        1 => "温带气候 (normal，自然降水为下雨)".to_string(),
        2 => "炎热气候 (hot)".to_string(),
        other => format!("未知气候类型 ({other})"),
    }
}

pub fn state_label_of(code: i32) -> String {
    match code {
        0 => "晴天（无降水）".to_string(),
        1 => "小雨（强度 1）".to_string(),
        2 => "中雨（强度 2）".to_string(),
        3 => "暴雨/雷雨（强度 3，可能伴随雷击）".to_string(),
        other => format!("未知降水状态 ({other})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_labels_cover_known_and_unknown_codes() {
        assert_eq!(state_label_of(0), "晴天（无降水）");
        assert!(state_label_of(3).contains("暴雨"));
        assert!(state_label_of(99).contains("99"));
    }

    #[test]
    fn natural_next_timer_stays_in_expected_bounds() {
        for _ in 0..50 {
            let v = natural_next_timer();
            assert!((150.0..300.0).contains(&v), "value out of range: {v}");
        }
    }

    #[test]
    fn pointer_validator_rejects_null_and_kernel_space() {
        assert!(!valid_ptr(0));
        assert!(valid_ptr(0x340EBD90));
        assert!(!valid_ptr(0xFFF0_0000));
    }
}

pub fn valid_ptr(p: u32) -> bool {
    (0x10000..0xFFF0_0000).contains(&p)
}

pub fn connect_game() -> Result<LiveProcess, String> {
    let pid = crate::mem::find_process_by_name("CraftWorld.exe")
        .ok_or("未找到正在运行的 CraftWorld.exe，请先启动游戏并进入地图")?;
    let proc = LiveProcess::attach(pid)?;
    let sig = proc.read_bytes(proc.base.wrapping_add(BUILD_SIG_RVA), 8)?;
    if sig.as_slice() != BUILD_SIG_BYTES {
        return Err(format!(
            "当前游戏不是已验证的 Steam 构建 {EXPECTED_BUILD}（函数头签名不符），已拒绝执行"
        ));
    }
    // Confirm weather singleton exists and looks valid
    let wp = proc.read_u32(proc.base.wrapping_add(W_SLOT_RVA))?;
    if !valid_ptr(wp) {
        return Err("Weather 单例尚未创建（请确认已经进入游戏存档地图）".into());
    }
    Ok(proc)
}

fn weather_ptr(proc: &LiveProcess) -> Result<u32, String> {
    let wp = proc.read_u32(proc.base.wrapping_add(W_SLOT_RVA))?;
    if !valid_ptr(wp) {
        return Err("Weather 单例指针无效（游戏可能正在切档或退出）".into());
    }
    Ok(wp)
}

pub fn particle_ptrs(proc: &LiveProcess, wp: u32) -> Result<Vec<u32>, String> {
    let b = proc.read_u32(wp + OFF_PARTICLES_VEC)?;
    let e = proc.read_u32(wp + OFF_PARTICLES_VEC + 4)?;
    if b == 0 && e == 0 {
        return Ok(Vec::new());
    }
    if !valid_ptr(b) || !valid_ptr(e) || e < b || (e - b) > 1024 * 4 || (e - b) % 4 != 0 {
        return Err("天气粒子列表 vector 结构异常".into());
    }
    let count = ((e - b) / 4) as usize;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let p = proc.read_u32(b + (i as u32) * 4)?;
        if valid_ptr(p) {
            out.push(p);
        }
    }
    Ok(out)
}

fn read_std_string(proc: &LiveProcess, addr: u32) -> String {
    let Ok(h) = proc.read_bytes(addr, 24) else { return String::new() };
    let size = i32::from_le_bytes(h[16..20].try_into().unwrap());
    let cap = i32::from_le_bytes(h[20..24].try_into().unwrap());
    if size < 0 || size as usize > 128 || cap < size {
        return String::new();
    }
    let ptr = if cap <= 15 {
        addr
    } else {
        match proc.read_u32(addr) {
            Ok(p) if valid_ptr(p) => p,
            _ => return String::new(),
        }
    };
    let Ok(raw) = proc.read_bytes(ptr, size.max(1) as usize) else { return String::new() };
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    String::from_utf8_lossy(&raw[..end]).into_owned()
}

fn climate_object(proc: &LiveProcess) -> Result<u32, String> {
    let cp = proc.read_u32(proc.base.wrapping_add(CLIMATE_PTR_RVA))?;
    if !valid_ptr(cp) {
        return Err("气候/世界配置对象指针无效（尚未进入地图？）".into());
    }
    Ok(cp)
}

pub fn read_climate_type(proc: &LiveProcess) -> Result<i32, String> {
    let cp = climate_object(proc)?;
    proc.read_i32(cp + OFF_CLIMATE_TYPE)
}

pub fn write_climate_type(proc: &LiveProcess, climate: i32) -> Result<(), String> {
    if !(0..=2).contains(&climate) {
        return Err("地区气候类型只能是 0(cold 寒冷下雪) / 1(normal 温带下雨) / 2(hot 炎热)".into());
    }
    let cp = climate_object(proc)?;
    proc.write_i32(cp + OFF_CLIMATE_TYPE, climate)
}

pub fn read_planet_name(proc: &LiveProcess) -> String {
    if let Ok(wp) = proc.read_u32(proc.base.wrapping_add(WORLD_SLOT_RVA)) {
        if valid_ptr(wp) {
            return read_std_string(proc, wp + WORLD_PLANET_NAME_OFF);
        }
    }
    String::new()
}

pub fn detect_particle_kind(proc: &LiveProcess, ptrs: &[u32]) -> String {
    if ptrs.is_empty() {
        return "无".to_string();
    }
    let mut kinds = Vec::new();
    for &p in ptrs {
        if let Some(rva) = verified_emitter_vtable(proc, p) {
            let label = if rva == VT_RAIN_RVA { "Rain(雨)" } else { "Snow(雪)" };
            if !kinds.contains(&label) {
                kinds.push(label);
            }
        }
    }
    if kinds.is_empty() { "无".to_string() } else { kinds.join("+") }
}

/// Return Some(rva) only if pointer p currently points to a genuine Rain or Snow Precipitation instance.
/// This filters out stale pool pointers left in +0x64 after native fade.
pub fn verified_emitter_vtable(proc: &LiveProcess, p: u32) -> Option<u32> {
    if !valid_ptr(p) {
        return None;
    }
    let vt = proc.read_u32(p).ok()?;
    let rva = vt.wrapping_sub(proc.base);
    if rva == VT_RAIN_RVA || rva == VT_SNOW_RVA {
        Some(rva)
    } else {
        None
    }
}

/// Find the live active emitter pointer for rain or snow (returns None if state14==0 or emitter not yet live).
pub fn live_emitter_ptr(proc: &LiveProcess) -> Result<Option<u32>, String> {
    let wp = weather_ptr(proc)?;
    let state = proc.read_i32(wp + OFF_STATE)?;
    if state == 0 {
        return Ok(None);
    }
    let parts = particle_ptrs(proc, wp)?;
    for p in parts {
        if verified_emitter_vtable(proc, p).is_some() {
            return Ok(Some(p));
        }
    }
    Ok(None)
}

pub fn read_status(proc: &LiveProcess) -> Result<WeatherStatus, String> {
    let wp = weather_ptr(proc)?;
    let state = proc.read_i32(wp + OFF_STATE)?;
    let timer_c = proc.read_f32(wp + OFF_TIMER_C)?;
    let phase = proc.read_f32(wp + OFF_PHASE_DUR)?;
    let over = proc.read_i32(wp + OFF_LEVEL_OVERRIDE)?;
    let parts = particle_ptrs(proc, wp)?;
    // Only trust particle type classification when IsRain() state is non-zero AND the particle pointer
    // actually points to a known Rain/Snow vtable (the +0x64 vector may retain stale pool pointers after cleanup).
    let kind = if state == 0 { "无".to_string() } else { detect_particle_kind(proc, &parts) };
    let climate_code = read_climate_type(proc).unwrap_or(-1);
    let label = if state == 0 {
        state_label_of(0)
    } else if kind.contains("Snow") {
        format!("降雪（雪强 {}）", state)
    } else if kind.contains("Rain") {
        match state {
            1 => "小雨（强度 1）".to_string(),
            2 => "中雨（强度 2）".to_string(),
            3 => "暴雨/雷雨（强度 3，可能伴随雷击）".to_string(),
            _ => state_label_of(state),
        }
    } else {
        state_label_of(state)
    };
    Ok(WeatherStatus {
        pid: proc.pid,
        weather_object: wp,
        is_raining: state != 0,
        state_code: state,
        state_label: label,
        precip_kind: kind,
        planet_name: read_planet_name(proc),
        climate_code,
        climate_label: climate_label_of(climate_code),
        next_rain_timer_s: (timer_c * 100.0).round() / 100.0,
        phase_timer_s: (phase * 100.0).round() / 100.0,
        active_particles: if state == 0 { 0 } else { parts.len() as i32 },
        level_override: over,
    })
}

/// Accelerate native precipitation fade ONLY on verified active Rain/Snow emitter objects.
/// Never touches stale pool pointers, preventing writes into reused memory.
pub fn accelerate_fade(proc: &LiveProcess) -> Result<usize, String> {
    let wp = weather_ptr(proc)?;
    proc.write_f32(wp + OFF_PHASE_DUR, 0.0)?;
    let ptrs = particle_ptrs(proc, wp)?;
    let mut signaled = 0usize;
    for p in ptrs {
        if verified_emitter_vtable(proc, p).is_some() {
            proc.write_bytes(p + 0x49, &[1])?;
            proc.write_f32(p + 0x5C, 0.001)?;
            proc.write_f32(p + 0x4C, 0.001)?;
            signaled += 1;
        }
    }
    Ok(signaled)
}

/// Clear weather to clean sunny state and restore natural next-rain timer.
/// Clears forced level override first so rain cannot immediately re-trigger.
pub fn clear_sky(proc: &LiveProcess, timeout_ms: u64) -> Result<WeatherStatus, String> {
    proc.write_i32(weather_ptr(proc)? + OFF_LEVEL_OVERRIDE, 0)?;
    accelerate_fade(proc)?;

    let start = std::time::Instant::now();
    let mut last = read_status(proc)?;
    let mut fade_ticks = 0u32;
    while start.elapsed().as_millis() < timeout_ms as u128 {
        std::thread::sleep(std::time::Duration::from_millis(80));
        last = read_status(proc)?;
        // Native IsRain() (RVA 0x7FF6F0) only checks [wp+0x14] == 0. The +0x64 list is a reused
        // object pool whose entries persist across weather events, so length is NOT a clear-sky condition.
        if last.state_code == 0 {
            let natural_next = natural_next_timer();
            proc.write_f32(weather_ptr(proc)? + OFF_TIMER_C, natural_next)?;
            return read_status(proc);
        }
        // Push native fade flags only during the first ~1.5s of the stop attempt.
        fade_ticks += 1;
        if fade_ticks <= 18 {
            let _ = accelerate_fade(proc);
        }
    }
    // If native phase fade did not flip state to 0 in time (Snow transition can linger on phase timer),
    // clear the authoritative IsRain state dword and next-rain timer directly while native emitters fade.
    let wp = weather_ptr(proc)?;
    proc.write_i32(wp + OFF_LEVEL_OVERRIDE, 0)?;
    proc.write_i32(wp + OFF_STATE, 0)?;
    proc.write_f32(wp + OFF_TIMER_C, natural_next_timer())?;
    let st = read_status(proc)?;
    if st.state_code == 0 {
        return Ok(st);
    }
    Err(format!("在 {timeout_ms}ms 内未能恢复晴天（当前 {}）", last.state_label))
}

/// Deterministic pseudo-random natural next-rain interval (in seconds) from system clock bits.
pub fn natural_next_timer() -> f32 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64 ^ (d.as_secs() & 0xFFFF))
        .unwrap_or(12345);
    let spread = (nanos % 150) as f32;
    150.0 + spread
}

pub fn hold_sunny_tick(proc: &LiveProcess) -> Result<(), String> {
    let wp = weather_ptr(proc)?;
    // ALWAYS clear level override first, otherwise forced rain re-creates emitters and list never empties.
    proc.write_i32(wp + OFF_LEVEL_OVERRIDE, 0)?;
    let cur = proc.read_f32(wp + OFF_TIMER_C)?;
    let state = proc.read_i32(wp + OFF_STATE)?;
    if state == 0 {
        if cur < 500.0 {
            proc.write_f32(wp + OFF_TIMER_C, 600.0)?;
        }
    } else {
        // Rain already active when lock engaged -> accelerate native fade until game cleans particles itself.
        let _ = accelerate_fade(proc)?;
    }
    Ok(())
}

/// Trigger precipitation of given intensity. `snow_mode`:
/// - Some(true): force cold climate (0) so native logic spawns Snow; caller responsible for climate restore.
/// - Some(false): force normal climate (1) for Rain.
/// - None: keep current region climate (natural behavior).
pub fn start_precipitation(proc: &LiveProcess, level: i32, snow_mode: Option<bool>) -> Result<WeatherStatus, String> {
    if !(1..=3).contains(&level) {
        return Err("强度等级必须是 1（小）、2（中）或 3（强/暴雨）".into());
    }
    if let Some(want_snow) = snow_mode {
        write_climate_type(proc, if want_snow { 0 } else { 1 })?;
    }
    let wp = weather_ptr(proc)?;
    proc.write_i32(wp + OFF_LEVEL_OVERRIDE, level)?;
    proc.write_f32(wp + OFF_TIMER_C, 0.0)?;

    let want_kind = match snow_mode {
        Some(true) => "Snow",
        Some(false) => "Rain",
        None => "",
    };

    let start = std::time::Instant::now();
    while start.elapsed().as_millis() < 4000 {
        std::thread::sleep(std::time::Duration::from_millis(80));
        proc.write_i32(weather_ptr(proc)? + OFF_LEVEL_OVERRIDE, level)?;
        if let Some(want_snow) = snow_mode {
            // Keep climate during spawn window (only relevant until emitter is created)
            if start.elapsed().as_millis() < 1500 {
                write_climate_type(proc, if want_snow { 0 } else { 1 })?;
            }
        }
        let st = read_status(proc)?;
        if st.is_raining {
            if want_kind.is_empty() || st.precip_kind.contains(want_kind) {
                if st.state_code == level {
                    std::thread::sleep(std::time::Duration::from_millis(150));
                    proc.write_i32(weather_ptr(proc)? + OFF_LEVEL_OVERRIDE, level)?;
                    return read_status(proc);
                }
            }
        }
    }
    read_status(proc)
}

pub fn start_rain(proc: &LiveProcess, level: i32) -> Result<WeatherStatus, String> {
    start_precipitation(proc, level, Some(false))
}

pub fn hold_rain_tick(proc: &LiveProcess, level: i32, keep_climate: Option<i32>) -> Result<(), String> {
    if let Some(c) = keep_climate {
        write_climate_type(proc, c)?;
    }
    let wp = weather_ptr(proc)?;
    proc.write_i32(wp + OFF_LEVEL_OVERRIDE, level)?;
    let state = proc.read_i32(wp + OFF_STATE)?;
    let cur_c = proc.read_f32(wp + OFF_TIMER_C)?;
    // If clear and countdown negative or small, trigger timerC = 0 to start precipitation.
    // Only write timerC when clearly idle to avoid disturbing fade transitions.
    if state == 0 && cur_c < 0.0 {
        proc.write_f32(wp + OFF_TIMER_C, 0.0)?;
    } else if state == 0 {
        proc.write_f32(wp + OFF_TIMER_C, 0.0)?;
    }
    Ok(())
}

/// Unlock forced level and cleanly stop any rain that was started by our override, leaving natural clear sky.
/// Compute the active camera-center X in tiles by reading the current natural emission band center
/// (when a full rain is active, its [left,right] center follows the camera viewport).
pub fn camera_center_x_tiles(proc: &LiveProcess) -> Option<f32> {
    // Trigger-free approach: read camera X from the rain/snow emitter default range OR from Camera singleton.
    // Since Weather emission range centers on camera + offset, we read Weather+0x20 (base X offset) or
    // simply return the average X of living dwarves with a hint. Even better: check current emitter bounds if raining.
    if let Ok(Some(em)) = live_emitter_ptr(proc) {
        let l = proc.read_f32(em + PRECIP_LEFT_X).ok()?;
        let r = proc.read_f32(em + PRECIP_RIGHT_X).ok()?;
        if r > l && (r - l) > 200.0 {
            return Some(((l + r) * 0.5) / TILE_PX);
        }
    }
    None
}

pub fn average_dwarf_x_tiles(proc: &LiveProcess) -> Option<f32> {
    // Workers manager slot RVA = 0xE9054C, vector of Worker* at mgr+0x40..0x44, X float at worker+0x428
    let mgr = proc.read_u32(proc.base.wrapping_add(0xE9054C)).ok()?;
    if !valid_ptr(mgr) {
        return None;
    }
    let b = proc.read_u32(mgr + 0x40).ok()?;
    let e = proc.read_u32(mgr + 0x44).ok()?;
    if !valid_ptr(b) || e <= b || (e - b) > 1024 * 4 || (e - b) % 4 != 0 {
        return None;
    }
    let raw = proc.read_bytes(b, (e - b) as usize).ok()?;
    let mut sum = 0.0f32;
    let mut n = 0usize;
    for chunk in raw.chunks_exact(4) {
        let w = u32::from_le_bytes(chunk.try_into().ok()?);
        if !valid_ptr(w) {
            continue;
        }
        if let Ok(xb) = proc.read_bytes(w + 0x428, 4) {
            let x = f32::from_le_bytes(xb.try_into().unwrap());
            if x.is_finite() && x > 16.0 && x < 100_000.0 {
                sum += x;
                n += 1;
            }
        }
    }
    if n == 0 { None } else { Some((sum / n as f32) / TILE_PX) }
}

pub fn unlock_natural(proc: &LiveProcess) -> Result<WeatherStatus, String> {
    let wp = weather_ptr(proc)?;
    proc.write_i32(wp + OFF_LEVEL_OVERRIDE, 0)?;
    if proc.read_i32(wp + OFF_STATE)? != 0 {
        // Snow fade takes ~4-6 seconds in native Update, so allow up to 15s for native cleanup.
        return clear_sky(proc, 15000);
    }
    // If currently raining and user wants natural random weather, we leave current precipitation to finish naturally
    // OR only reset override; timer C will re-roll on next precipitation end. Ensure timerC is positive if clear.
    let state = proc.read_i32(wp + OFF_STATE)?;
    if state == 0 {
        let cur_c = proc.read_f32(wp + OFF_TIMER_C)?;
        if !(20.0..=900.0).contains(&cur_c) {
            proc.write_f32(wp + OFF_TIMER_C, natural_next_timer())?;
        }
    }
    read_status(proc)
}
