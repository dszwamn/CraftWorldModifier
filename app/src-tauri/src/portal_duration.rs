use serde_json::{json, Value};
use std::sync::Mutex;

const FLOAT_PATTERN: &[u8] = &[
    0xD9, 0x9F, 0, 0, 0x00, 0x00, 0xC6, 0x45, 0, 0x00, 0x68, 0, 0, 0, 0, 0x8D, 0x4D, 0, 0xC7, 0, 0,
    0, 0x00, 0x00, 0x00, 0x00,
];
const FLOAT_MASK: &[u8] = &[
    1, 1, 0, 0, 1, 1, 1, 1, 0, 1, 1, 0, 0, 0, 0, 1, 1, 0, 1, 0, 0, 1, 1, 1, 1,
];
const SSE_PATTERN: &[u8] = &[
    0xF3, 0x0F, 0x59, 0xCC, 0xF3, 0x0F, 0x58, 0xCB, 0x0F, 0x2F, 0xD1,
];
const SSE_MASK: &[u8] = &[1; 11];
const MIN_DURATION_MULTIPLIER: f64 = 0.01;
const MAX_DURATION_MULTIPLIER: f64 = 1000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SiteKind {
    X87,
    Sse,
}

struct Site {
    address: u32,
    original: Vec<u8>,
    size: usize,
    kind: SiteKind,
}

struct Controller {
    pid: u32,
    base: u32,
    world_session: String,
    cave: u32,
    data: u32,
    sites: Vec<Site>,
    patches: Vec<Vec<u8>>,
}

static CONTROLLER: Mutex<Option<Controller>> = Mutex::new(None);
static LOCK: Mutex<()> = Mutex::new(());

/// Restore the two instruction sites before the desktop process exits.  The
/// game can stay open after the tool closes, so leaving an installed cave in
/// place would outlive the controller that owns it.
pub(super) fn dispose_portal_duration_controller() {
    let Ok(_lock) = LOCK.lock() else {
        return;
    };
    let Ok(mut process) = ctw_memory::LiveProcess::attach(super::GAME_EXE) else {
        return;
    };
    let Ok(mut current) = CONTROLLER.lock() else {
        return;
    };
    let Some(controller) = current.take() else {
        return;
    };
    if let Err(controller) = discard_controller(&mut process, controller) {
        *current = Some(controller);
    }
}

fn duration_profile_supported(profile: &Value) -> bool {
    (profile["ok"] == true && profile["recognized"] == true)
        || (profile["read_only"] == true && profile["read_recognized"] == true)
}

fn validate_duration_multiplier(value: f64) -> Result<f32, String> {
    if !value.is_finite() || !(MIN_DURATION_MULTIPLIER..=MAX_DURATION_MULTIPLIER).contains(&value) {
        return Err("倍率必须在 0.01～1000 之间".into());
    }
    let factor = value as f32;
    if !factor.is_finite()
        || !(MIN_DURATION_MULTIPLIER as f32..=MAX_DURATION_MULTIPLIER as f32).contains(&factor)
    {
        return Err("倍率转换为游戏数值后无效".into());
    }
    Ok(factor)
}

fn validate_duration_session(
    expected_pid: Option<u32>,
    actual_pid: u32,
    expected_world_session: Option<&str>,
    actual_world_session: Option<&str>,
) -> Result<(), String> {
    if expected_pid != Some(actual_pid) {
        return Err("游戏进程已变化，请刷新魔法门倍率".into());
    }
    let Some(expected) = expected_world_session.filter(|value| !value.trim().is_empty()) else {
        return Err("缺少世界会话标识，请刷新魔法门倍率".into());
    };
    if actual_world_session != Some(expected) {
        return Err("当前世界已变化，请刷新魔法门倍率".into());
    }
    Ok(())
}

fn duration_version(process: &mut ctw_memory::LiveProcess) -> Result<(bool, Option<u32>), String> {
    if ctw_memory::supports_steam_write(process.read_only_build()) {
        return Ok((false, process.read_only_build()));
    }
    let profile = super::native_layout_profile_for_process(process);
    if !duration_profile_supported(&profile) {
        return Err(profile["error"]
            .as_str()
            .unwrap_or("当前游戏版本未通过魔法门倍率布局校验")
            .to_string());
    }
    Ok((profile["read_only"] == true, process.read_only_build()))
}

fn read_u32(process: &mut ctw_memory::LiveProcess, address: u32) -> Option<u32> {
    let bytes = process.read_bytes(address, 4).ok()?;
    (bytes.len() == 4).then(|| u32::from_le_bytes(bytes.try_into().unwrap()))
}

fn near_jump(source: u32, target: u32) -> Result<[u8; 5], String> {
    let displacement = i64::from(target) - (i64::from(source) + 5);
    let displacement =
        i32::try_from(displacement).map_err(|_| "跳转距离超出 rel32 范围".to_string())?;
    let mut bytes = [0u8; 5];
    bytes[0] = 0xE9;
    bytes[1..].copy_from_slice(&displacement.to_le_bytes());
    Ok(bytes)
}

fn find_pattern(haystack: &[u8], pattern: &[u8], mask: &[u8]) -> Vec<usize> {
    haystack
        .windows(pattern.len())
        .enumerate()
        .filter_map(|(index, window)| {
            window
                .iter()
                .zip(pattern.iter().zip(mask.iter()))
                .all(|(actual, (expected, enabled))| *enabled == 0 || actual == expected)
                .then_some(index)
        })
        .collect()
}

fn locate_sites(process: &mut ctw_memory::LiveProcess) -> Result<Vec<Site>, String> {
    // MPortal::Init / MPortal::Update in the identified Steam image. Check
    // the timer field as well as both instruction sequences. No full-image
    // scan on each status refresh and no fallback to a different routine.
    if process.read_only_build() == Some(ctw_memory::STEAM_27594712) {
        let mut sites = Vec::with_capacity(2);
        for (rva, pattern, mask, size, kind) in [
            (0x5EC705, FLOAT_PATTERN, FLOAT_MASK, 6, SiteKind::X87),
            (0x5ED347, SSE_PATTERN, SSE_MASK, 8, SiteKind::Sse),
        ] {
            let address = process.base.checked_add(rva).ok_or("魔法门计时位置无效")?;
            let bytes = process
                .read_bytes(address, pattern.len())
                .map_err(|e| e.to_string())?;
            if !matches_pattern(&bytes, pattern, mask)
                || (size == 6 && bytes[2..6] != 0x1C0u32.to_le_bytes())
            {
                return Err("魔法门计时逻辑与当前游戏不一致，请重新读取".into());
            }
            sites.push(Site {
                address,
                original: bytes[..size].to_vec(),
                size,
                kind,
            });
        }
        return Ok(sites);
    }
    let (module_base, module_size) = ctw_memory::module_extent(process.pid, super::GAME_EXE)
        .ok_or("无法读取 CraftWorld.exe 模块范围")?;
    let image = process
        .read_bytes(module_base, module_size as usize)
        .map_err(|error| format!("读取模块失败：{error}"))?;
    let float_hits = find_pattern(&image, FLOAT_PATTERN, FLOAT_MASK);
    let sse_hits = find_pattern(&image, SSE_PATTERN, SSE_MASK);
    if float_hits.len() > 1 || sse_hits.len() > 1 || (float_hits.is_empty() && sse_hits.is_empty())
    {
        return Err(format!(
            "魔法传送门倍率特征不唯一：float={}，sse={}",
            float_hits.len(),
            sse_hits.len()
        ));
    }
    let mut sites = Vec::with_capacity(2);
    if let Some(&hit) = float_hits.first() {
        let address = module_base + hit as u32;
        let original = process
            .read_bytes(address, 6)
            .map_err(|error| error.to_string())?;
        if !matches_pattern(&original, &FLOAT_PATTERN[..6], &FLOAT_MASK[..6]) {
            return Err("魔法传送门倍率 x87 原始指令校验失败".into());
        }
        sites.push(Site {
            address,
            original,
            size: 6,
            kind: SiteKind::X87,
        });
    }
    if let Some(&hit) = sse_hits.first() {
        let address = module_base + hit as u32;
        let original = process
            .read_bytes(address, 8)
            .map_err(|error| error.to_string())?;
        if !matches_pattern(&original, &SSE_PATTERN[..8], &SSE_MASK[..8]) {
            return Err("魔法传送门倍率 SSE 原始指令校验失败".into());
        }
        sites.push(Site {
            address,
            original,
            size: 8,
            kind: SiteKind::Sse,
        });
    }
    Ok(sites)
}

fn matches_pattern(bytes: &[u8], pattern: &[u8], mask: &[u8]) -> bool {
    bytes.len() == pattern.len()
        && bytes
            .iter()
            .zip(pattern.iter().zip(mask.iter()))
            .all(|(actual, (expected, enabled))| *enabled == 0 || actual == expected)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DurationState {
    enabled: u32,
    factor_bits: u32,
}

trait DurationStateIo {
    fn write_u32(&mut self, offset: u32, value: u32) -> bool;
    fn read_u32(&mut self, offset: u32) -> Option<u32>;
}

struct ProcessDurationStateIo<'a> {
    process: &'a mut ctw_memory::LiveProcess,
    data: u32,
}

impl DurationStateIo for ProcessDurationStateIo<'_> {
    fn write_u32(&mut self, offset: u32, value: u32) -> bool {
        self.process
            .write_bytes(self.data + offset, &value.to_le_bytes())
            .is_ok()
    }

    fn read_u32(&mut self, offset: u32) -> Option<u32> {
        read_u32(self.process, self.data + offset)
    }
}

fn read_duration_state<I: DurationStateIo>(io: &mut I) -> Option<DurationState> {
    Some(DurationState {
        enabled: io.read_u32(0)?,
        factor_bits: io.read_u32(4)?,
    })
}

fn validate_duration_state(state: DurationState) -> Result<f32, String> {
    if state.enabled > 1 {
        return Err("魔法传送门倍率启用标志已损坏".into());
    }
    let factor = f32::from_bits(state.factor_bits);
    if !factor.is_finite()
        || !(MIN_DURATION_MULTIPLIER as f32..=MAX_DURATION_MULTIPLIER as f32).contains(&factor)
    {
        return Err("魔法传送门倍率当前值已损坏".into());
    }
    Ok(factor)
}

fn restore_duration_state<I: DurationStateIo>(io: &mut I, before: DurationState) -> bool {
    let factor_restored = io.write_u32(4, before.factor_bits);
    let enabled_restored = io.write_u32(0, before.enabled);
    factor_restored && enabled_restored && read_duration_state(io) == Some(before)
}

fn apply_duration_state<I: DurationStateIo>(
    io: &mut I,
    before: DurationState,
    target: DurationState,
) -> Result<DurationState, String> {
    if !io.write_u32(0, target.enabled) {
        let restored = restore_duration_state(io, before);
        return Err(if restored {
            "魔法传送门倍率写入失败，已恢复原值".into()
        } else {
            "魔法传送门倍率写入失败且恢复失败，请重新读取状态".into()
        });
    }
    if !io.write_u32(4, target.factor_bits) {
        let restored = restore_duration_state(io, before);
        return Err(if restored {
            "魔法传送门倍率写入失败，已恢复原值".into()
        } else {
            "魔法传送门倍率写入失败且恢复失败，请重新读取状态".into()
        });
    }
    if let Some(actual) = read_duration_state(io) {
        if actual == target {
            return Ok(actual);
        }
    }
    let restored = restore_duration_state(io, before);
    Err(if restored {
        "魔法传送门倍率校验失败，已恢复原值".into()
    } else {
        "魔法传送门倍率校验失败且恢复失败，请重新读取状态".into()
    })
}

fn build_code(cave: u32, data: u32, sites: &[Site]) -> Result<(Vec<u8>, Vec<u32>), String> {
    let mut code = Vec::new();
    let mut entries = Vec::with_capacity(sites.len());
    for site in sites {
        entries.push(cave + code.len() as u32);
        code.extend_from_slice(&[0x83, 0x3D]);
        code.extend_from_slice(&data.to_le_bytes());
        code.extend_from_slice(&[0x01, 0x75, 0]);
        let skip = code.len() - 1;
        match site.kind {
            SiteKind::X87 => code.extend_from_slice(&[0xD8, 0x0D]),
            SiteKind::Sse => code.extend_from_slice(&[0xF3, 0x0F, 0x59, 0x0D]),
        }
        code.extend_from_slice(&(data + 4).to_le_bytes());
        let skip_target = code.len();
        let displacement = i8::try_from(skip_target as isize - (skip + 1) as isize)
            .map_err(|_| "魔法传送门倍率条件跳转超出范围")?;
        code[skip] = displacement as u8;
        code.extend_from_slice(&site.original);
        let return_address = site.address + site.size as u32;
        let jump = near_jump(cave + code.len() as u32, return_address)?;
        code.extend_from_slice(&jump);
    }
    Ok((code, entries))
}

fn patch_site(address: u32, target: u32, size: usize) -> Result<Vec<u8>, String> {
    if size < 5 {
        return Err("魔法传送门倍率挂载点短于 5 字节".into());
    }
    let jump = near_jump(address, target)?;
    let mut patch = jump.to_vec();
    patch.resize(size, 0x90);
    Ok(patch)
}

fn restore_site(process: &mut ctw_memory::LiveProcess, site: &Site, patch: &[u8]) -> bool {
    let Ok(current) = process.read_bytes(site.address, patch.len()) else {
        return false;
    };
    if current == site.original {
        return true;
    }
    if current != patch {
        return false;
    }
    super::write_cave_site(process, site.address, &site.original)
        && process
            .read_bytes(site.address, site.original.len())
            .is_ok_and(|bytes| bytes == site.original)
}

fn discard_controller(
    process: &mut ctw_memory::LiveProcess,
    controller: Controller,
) -> Result<(), Controller> {
    // A controller belongs to one module image.  Only touch its cave and
    // patch sites when the currently attached process is that same image.
    // This prevents a newly started game from receiving addresses from the
    // previous process while still cleaning a stale controller in-place.
    if controller.pid != process.pid || controller.base != process.base {
        return Err(controller);
    }
    let Ok(_pause) = process.suspend() else {
        return Err(controller);
    };
    let mut restored = true;
    for (site, patch) in controller.sites.iter().zip(controller.patches.iter()) {
        restored &= restore_site(process, site, patch);
    }
    if !restored || process.free(controller.cave).is_err() {
        return Err(controller);
    }
    Ok(())
}

fn ensure_controller(
    process: &mut ctw_memory::LiveProcess,
    world_session: &str,
) -> Result<(), String> {
    let mut current = CONTROLLER.lock().map_err(|_| "魔法传送门倍率状态不可用")?;
    if let Some(controller) = current.as_ref() {
        if controller.pid == process.pid
            && controller.base == process.base
            && controller.world_session == world_session
            && controller
                .sites
                .iter()
                .zip(controller.patches.iter())
                .all(|(site, patch)| {
                    process.read_bytes(site.address, patch.len()).ok() == Some(patch.clone())
                })
        {
            return Ok(());
        }
        if let Some(stale) = current.take() {
            if let Err(stale) = discard_controller(process, stale) {
                *current = Some(stale);
                return Err("魔法传送门倍率旧控制器未能完整恢复，已保留现场".into());
            }
        }
    }
    let sites = locate_sites(process)?;
    let cave = process
        .allocate_executable(0x1000)
        .map_err(|error| error.to_string())?;
    let data = cave + 0x300;
    let (code, entries) = match build_code(cave, data, &sites) {
        Ok(value) => value,
        Err(error) => {
            let _ = process.free(cave);
            return Err(error);
        }
    };
    let mut initial = Vec::new();
    initial.extend_from_slice(&0u32.to_le_bytes());
    initial.extend_from_slice(&1.0f32.to_le_bytes());
    let staged = process.write_bytes(cave, &code).is_ok()
        && process.write_bytes(data, &initial).is_ok()
        && process.read_bytes(cave, code.len()).ok() == Some(code);
    if !staged {
        let _ = process.free(cave);
        return Err("魔法传送门倍率 cave 写入失败".into());
    }
    let patches = match sites
        .iter()
        .zip(entries.iter())
        .map(|(site, entry)| patch_site(site.address, *entry, site.size))
        .collect::<Result<Vec<_>, _>>()
    {
        Ok(patches) => patches,
        Err(error) => {
            let _ = process.free(cave);
            return Err(error);
        }
    };
    let _pause = match process.suspend() {
        Ok(value) => value,
        Err(error) => {
            let _ = process.free(cave);
            return Err(error.to_string());
        }
    };
    let mut attempted = Vec::new();
    for index in 0..sites.len() {
        attempted.push(index);
        if process
            .read_bytes(sites[index].address, sites[index].size)
            .ok()
            != Some(sites[index].original.clone())
            || !super::write_cave_site(process, sites[index].address, &patches[index])
            || process
                .read_bytes(sites[index].address, patches[index].len())
                .ok()
                != Some(patches[index].clone())
        {
            let mut restored = true;
            for rollback in attempted.iter().rev() {
                restored &= restore_site(process, &sites[*rollback], &patches[*rollback]);
            }
            if restored {
                let _ = process.free(cave);
                return Err("魔法传送门倍率控制器安装失败，已回滚".into());
            }
            *current = Some(Controller {
                pid: process.pid,
                base: process.base,
                world_session: world_session.to_string(),
                cave,
                data,
                sites,
                patches,
            });
            return Err("魔法传送门倍率控制器安装失败，未能完整回滚，已保留现场".into());
        }
    }
    *current = Some(Controller {
        pid: process.pid,
        base: process.base,
        world_session: world_session.to_string(),
        cave,
        data,
        sites,
        patches,
    });
    Ok(())
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn get_magic_portal_duration_multiplier() -> Value {
    let Ok(_lock) = LOCK.lock() else {
        return json!({
            "ok": false,
            "state": "failed",
            "installed": false,
            "available": false,
            "error": "魔法传送门倍率状态不可用"
        });
    };
    let mut process = match ctw_memory::LiveProcess::attach(super::GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return json!({"ok": false, "state": "disconnected", "error": error.to_string()})
        }
    };
    let pid = process.pid;
    let world_session = super::world_session::source(&mut process);
    let (read_only, build) = match duration_version(&mut process) {
        Ok(value) => value,
        Err(error) => {
            return json!({
                "ok": false,
                "state": "unsupported",
                "installed": false,
                "available": false,
                "read_only": !ctw_memory::supports_steam_write(process.read_only_build()),
                "build": process.read_only_build(),
                "pid": pid,
                "world_session": world_session,
                "error": error
            })
        }
    };
    let mut state = CONTROLLER.lock().ok();
    let current_session = world_session.as_deref().unwrap_or_default();
    if let Some(controller) = state.as_ref().and_then(|value| value.as_ref()) {
        let identity_matches = controller.pid == process.pid
            && controller.base == process.base
            && controller.world_session == current_session;
        let sites_intact = identity_matches
            && controller
                .sites
                .iter()
                .zip(controller.patches.iter())
                .all(|(site, patch)| {
                    process.read_bytes(site.address, patch.len()).ok() == Some(patch.clone())
                });
        if sites_intact {
            if let (Some(enabled), Some(factor)) = (
                read_u32(&mut process, controller.data),
                read_u32(&mut process, controller.data + 4),
            ) {
                let current = DurationState {
                    enabled,
                    factor_bits: factor,
                };
                return match validate_duration_state(current) {
                    Ok(value) => {
                        json!({"ok": true, "state": "verified", "installed": true, "enabled": current.enabled != 0, "value": value, "verified": true, "read_only": read_only, "build": build, "pid": pid, "world_session": world_session})
                    }
                    Err(error) => {
                        json!({"ok": false, "state": "failed", "installed": true, "available": false, "read_only": read_only, "build": build, "pid": pid, "world_session": world_session, "error": error})
                    }
                };
            }
        }
    }
    let stale = state.as_mut().and_then(|guard| guard.take());
    drop(state);
    if let Some(stale) = stale {
        if let Err(stale) = discard_controller(&mut process, stale) {
            if let Ok(mut state) = CONTROLLER.lock() {
                *state = Some(stale);
            }
            return json!({
                "ok": false,
                "state": "failed",
                "installed": true,
                "available": false,
                "read_only": read_only,
                "build": build,
                "pid": pid,
                "world_session": world_session,
                "error": "魔法传送门倍率控制器未能完整恢复，已保留现场"
            });
        }
    }
    match locate_sites(&mut process) {
        Ok(_) => {
            json!({"ok": true, "state": "verified", "installed": false, "enabled": false, "value": 1.0, "available": true, "read_only": read_only, "build": build, "pid": pid, "world_session": world_session})
        }
        Err(error) => {
            json!({"ok": false, "state": "unsupported", "installed": false, "available": false, "read_only": read_only, "build": build, "pid": pid, "world_session": world_session, "error": error})
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        apply_duration_state, build_code, dispose_portal_duration_controller,
        duration_profile_supported, find_pattern, get_magic_portal_duration_multiplier,
        matches_pattern, set_magic_portal_duration_multiplier, validate_duration_multiplier,
        validate_duration_session, validate_duration_state, DurationState, DurationStateIo, Site,
        SiteKind, SSE_MASK, SSE_PATTERN,
    };
    use serde_json::json;

    struct FakeDurationState {
        state: DurationState,
        fail_on_write: Option<usize>,
        writes: usize,
    }

    impl DurationStateIo for FakeDurationState {
        fn write_u32(&mut self, offset: u32, value: u32) -> bool {
            self.writes += 1;
            if self.fail_on_write == Some(self.writes) {
                return false;
            }
            match offset {
                0 => self.state.enabled = value,
                4 => self.state.factor_bits = value,
                _ => return false,
            }
            true
        }

        fn read_u32(&mut self, offset: u32) -> Option<u32> {
            match offset {
                0 => Some(self.state.enabled),
                4 => Some(self.state.factor_bits),
                _ => None,
            }
        }
    }

    #[test]
    fn version_gate_accepts_only_recognized_read_or_native_profiles() {
        assert!(duration_profile_supported(&json!({
            "ok": false,
            "read_only": true,
            "read_recognized": true,
            "recognized": false
        })));
        assert!(duration_profile_supported(&json!({
            "ok": true,
            "recognized": true
        })));
        assert!(!duration_profile_supported(&json!({"recognized": true})));
        assert!(!duration_profile_supported(&json!({
            "ok": false,
            "read_only": true,
            "read_recognized": false,
            "recognized": false
        })));
        assert!(!duration_profile_supported(&json!({
            "ok": false,
            "read_only": false,
            "recognized": false
        })));
    }

    #[test]
    fn rejects_invalid_multiplier_before_f32_conversion() {
        assert_eq!(validate_duration_multiplier(2.5).unwrap(), 2.5f32);
        for value in [
            0.0,
            0.009,
            1000.01,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ] {
            assert!(
                validate_duration_multiplier(value).is_err(),
                "value={value:?}"
            );
        }
    }

    #[test]
    fn rejects_missing_or_stale_duration_session() {
        let session = "a".repeat(64);
        assert!(validate_duration_session(None, 789, Some(&session), Some(&session)).is_err());
        assert!(validate_duration_session(Some(789), 789, None, Some(&session)).is_err());
        assert!(
            validate_duration_session(Some(789), 789, Some(&session), Some(&"b".repeat(64)))
                .is_err()
        );
        assert!(validate_duration_session(Some(789), 789, Some(&session), Some(&session)).is_ok());
    }

    #[test]
    fn failed_duration_write_restores_previous_state() {
        let before = DurationState {
            enabled: 0,
            factor_bits: 1.0f32.to_bits(),
        };
        let target = DurationState {
            enabled: 1,
            factor_bits: 2.5f32.to_bits(),
        };
        let mut io = FakeDurationState {
            state: before,
            fail_on_write: Some(2),
            writes: 0,
        };
        let error = apply_duration_state(&mut io, before, target).unwrap_err();
        assert!(error.contains("已恢复原值"));
        assert_eq!(io.state, before);
    }

    #[test]
    fn rejects_corrupted_duration_state_before_reporting_or_preserving_it() {
        assert!(validate_duration_state(DurationState {
            enabled: 2,
            factor_bits: 1.0f32.to_bits(),
        })
        .is_err());
        assert!(validate_duration_state(DurationState {
            enabled: 0,
            factor_bits: f32::NAN.to_bits(),
        })
        .is_err());
        assert!(validate_duration_state(DurationState {
            enabled: 1,
            factor_bits: 2.5f32.to_bits(),
        })
        .is_ok());
    }

    #[test]
    fn current_sse_signature_can_be_used_without_the_removed_x87_site() {
        let bytes = [
            0xF3, 0x0F, 0x59, 0xCC, 0xF3, 0x0F, 0x58, 0xCB, 0x0F, 0x2F, 0xD1,
        ];
        assert_eq!(find_pattern(&bytes, SSE_PATTERN, SSE_MASK), vec![0]);
        assert!(matches_pattern(
            &bytes[..8],
            &SSE_PATTERN[..8],
            &SSE_MASK[..8]
        ));
        assert!(!matches_pattern(
            &bytes[..7],
            &SSE_PATTERN[..8],
            &SSE_MASK[..8]
        ));
    }

    #[test]
    fn sse_only_controller_code_contains_factor_multiply_and_original_bytes() {
        let original = vec![0xF3, 0x0F, 0x59, 0xCC, 0xF3, 0x0F, 0x58, 0xCB];
        let sites = vec![Site {
            address: 0x1000,
            original: original.clone(),
            size: 8,
            kind: SiteKind::Sse,
        }];
        let (code, entries) = build_code(0x2000, 0x2300, &sites).unwrap();
        assert_eq!(entries.len(), 1);
        assert!(code
            .windows(4)
            .any(|window| window == [0xF3, 0x0F, 0x59, 0x0D]));
        assert!(code
            .windows(original.len())
            .any(|window| window == original));
    }

    #[test]
    #[ignore = "需要正在运行的 Steam 27501645 世界，仅用于现场回归"]
    fn current_sse_duration_controller_writes_reads_back_and_disposes() {
        let mut process = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
        assert_eq!(process.read_only_build(), Some(ctw_memory::STEAM_27501645));
        let pid = process.pid;
        let world_session = crate::world_session::source(&mut process).unwrap();
        let state = get_magic_portal_duration_multiplier();
        assert_eq!(state["ok"], true, "{state}");
        assert_eq!(state["read_only"], false, "{state}");
        let changed =
            set_magic_portal_duration_multiplier(1.25, Some(false), Some(pid), Some(world_session));
        assert_eq!(changed["ok"], true, "{changed}");
        assert_eq!(changed["verified"], true, "{changed}");
        let after = get_magic_portal_duration_multiplier();
        assert_eq!(after["ok"], true, "{after}");
        assert_eq!(after["enabled"], false, "{after}");
        assert_eq!(after["value"], 1.25);
        dispose_portal_duration_controller();
    }

    #[test]
    #[ignore = "读取当前存档的活动门和倍率，不要求存在魔法门"]
    fn current_steam_portal_duration_live_sample() {
        let mut process = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
        let base = process.base;
        let started = std::time::Instant::now();
        let direct = ctw_game::Game::new(&mut process, base)
            .scan_magic_portals()
            .unwrap();
        let portals = crate::portal_objects::get_portals();
        let duration = get_magic_portal_duration_multiplier();
        println!("PORTALS={portals}");
        println!(
            "MULTIPLIER={duration} elapsed_ms={}",
            started.elapsed().as_millis()
        );
        assert_eq!(portals["ok"], true, "{portals}");
        assert_eq!(
            portals["portal_count"].as_u64().unwrap()
                + portals["return_endpoints"].as_u64().unwrap(),
            direct.len() as u64
        );
        assert_eq!(duration["ok"], true, "{duration}");
        assert_eq!(duration["read_only"], false);
        assert_eq!(duration["world_session"], portals["world_session"]);
    }

    #[test]
    #[ignore = "需要正在运行的 Steam 27501645 世界和活动魔法门，用于倒计时速率对照"]
    fn current_steam_portal_duration_effect_round_trip() {
        let mut process = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
        assert_eq!(process.read_only_build(), Some(ctw_memory::STEAM_27501645));
        let base = process.base;
        let world_session = crate::world_session::source(&mut process).unwrap();
        let before = ctw_game::Game::new(&mut process, base)
            .scan_magic_portals()
            .unwrap();
        assert!(!before.is_empty(), "当前存档没有活动魔法门");
        let initial = before[0].timer;

        std::thread::sleep(std::time::Duration::from_secs(2));
        let baseline_after = ctw_game::Game::new(&mut process, base)
            .scan_magic_portals()
            .unwrap()
            .into_iter()
            .find(|row| row.object == before[0].object)
            .map(|row| row.timer)
            .expect("活动魔法门在基线采样期间消失");
        let baseline_delta = initial - baseline_after;

        let changed = set_magic_portal_duration_multiplier(
            2.0,
            Some(true),
            Some(process.pid),
            Some(world_session),
        );
        assert_eq!(changed["ok"], true, "魔法门倍率启用失败：{changed}");
        std::thread::sleep(std::time::Duration::from_secs(2));
        let scaled_after = ctw_game::Game::new(&mut process, base)
            .scan_magic_portals()
            .unwrap()
            .into_iter()
            .find(|row| row.object == before[0].object)
            .map(|row| row.timer)
            .expect("活动魔法门在倍率采样期间消失");
        let scaled_delta = baseline_after - scaled_after;
        dispose_portal_duration_controller();
        println!(
            "portal duration effect: initial={initial:.3}, baseline_after={baseline_after:.3}, scaled_after={scaled_after:.3}, baseline_delta={baseline_delta:.3}, scaled_delta={scaled_delta:.3}"
        );
        assert!(baseline_delta > 0.1, "基线倒计时没有变化");
        assert!(scaled_delta > 0.1, "启用倍率后倒计时没有变化");
        assert!(
            scaled_delta > baseline_delta * 1.4,
            "2 倍倍率没有形成明显的倒计时变化"
        );
    }
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn set_magic_portal_duration_multiplier(
    value: f64,
    enabled: Option<bool>,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
) -> Value {
    let factor = match validate_duration_multiplier(value) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "failed", "error": error}),
    };
    let Ok(_lock) = LOCK.lock() else {
        return json!({"ok": false, "state": "failed", "error": "魔法传送门倍率状态不可用"});
    };
    let mut process = match ctw_memory::LiveProcess::attach(super::GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return json!({"ok": false, "state": "disconnected", "error": error.to_string()})
        }
    };
    let pid = process.pid;
    let (read_only, build) = match duration_version(&mut process) {
        Ok(value) => value,
        Err(error) => {
            return json!({
                "ok": false,
                "state": "unsupported",
                "read_only": !ctw_memory::supports_steam_write(process.read_only_build()),
                "build": process.read_only_build(),
                "pid": pid,
                "error": error
            })
        }
    };
    if read_only {
        return json!({
            "ok": false,
            "state": "read_only",
            "read_only": true,
            "build": build,
            "pid": pid,
            "error": "当前游戏版本仅支持读取魔法门倍率"
        });
    }
    let actual_world_session = super::world_session::source(&mut process);
    if let Err(error) = validate_duration_session(
        expected_pid,
        process.pid,
        expected_world_session.as_deref(),
        actual_world_session.as_deref(),
    ) {
        return json!({
            "ok": false,
            "state": "stale",
            "pid": pid,
            "world_session": actual_world_session,
            "error": error
        });
    }
    if let Err(error) = ensure_controller(
        &mut process,
        actual_world_session.as_deref().unwrap_or_default(),
    ) {
        return json!({"ok": false, "state": "unsupported", "error": error});
    }
    let Ok(state) = CONTROLLER.lock() else {
        return json!({"ok": false, "state": "failed", "error": "魔法传送门倍率状态不可用"});
    };
    let Some(controller) = state.as_ref() else {
        return json!({"ok": false, "state": "failed", "error": "魔法传送门倍率控制器未安装"});
    };
    let _pause = match process.suspend() {
        Ok(value) => value,
        Err(error) => {
            return json!({"ok": false, "state": "failed", "error": format!("无法暂停游戏：{error}")})
        }
    };
    let before = match (
        read_u32(&mut process, controller.data),
        read_u32(&mut process, controller.data + 4),
    ) {
        (Some(enabled), Some(factor_bits)) => DurationState {
            enabled,
            factor_bits,
        },
        _ => {
            return json!({
                "ok": false,
                "state": "failed",
                "error": "无法读取魔法传送门倍率当前状态"
            })
        }
    };
    if let Err(error) = validate_duration_state(before) {
        return json!({
            "ok": false,
            "state": "failed",
            "installed": true,
            "pid": pid,
            "build": build,
            "world_session": actual_world_session,
            "error": error
        });
    }
    let target = DurationState {
        enabled: u32::from(enabled.unwrap_or(true)),
        factor_bits: factor.to_bits(),
    };
    let mut io = ProcessDurationStateIo {
        process: &mut process,
        data: controller.data,
    };
    let actual = match apply_duration_state(&mut io, before, target) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "failed", "error": error}),
    };
    let actual_value = f32::from_bits(actual.factor_bits);
    json!({"ok": true, "state": "verified", "installed": true, "enabled": actual.enabled != 0, "value": actual_value, "verified": true, "pid": pid, "build": build, "world_session": actual_world_session})
}
