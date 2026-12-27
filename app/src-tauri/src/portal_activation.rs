pub(crate) mod current;
use serde_json::json;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const PORTAL_VTABLE_RVA: u32 = 0xBB8504;
const NEW_PART_RVA: u32 = 0x4FDF60;
const ALLOW_ALL_RVA: u32 = 0x4FDBA0;
const PARTS_BEGIN: u32 = 0x1C4;
const PARTS_END: u32 = 0x1C8;
const ACTIVE_FLAG: u32 = 0x1C0;
const WORLD_X: u32 = 0x38;
const WORLD_Y: u32 = 0x3C;
const PART_SIZE: u32 = 0x20;
const REQUEST: u32 = 0x740;
const TARGET: u32 = 0x744;
const PART: u32 = 0x748;
const OPERATION: u32 = 0x74C;
const POINT_X: u32 = 0x750;
const POINT_Y: u32 = 0x754;
const RESULT: u32 = 0x758;
const STATUS: u32 = 0x75C;
const VTABLE: u32 = 0x760;
const NEW_PART_OP: u32 = 1;
const ALLOW_ALL_OP: u32 = 2;
const MAX_PORTAL_VECTOR_BYTES: u32 = 80_000;
static PORTAL_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug)]
struct ActivationFailure {
    message: String,
    preserve_controller: bool,
}

impl From<String> for ActivationFailure {
    fn from(message: String) -> Self {
        Self {
            message,
            preserve_controller: false,
        }
    }
}

impl From<&'static str> for ActivationFailure {
    fn from(message: &'static str) -> Self {
        Self::from(message.to_owned())
    }
}

fn preserve_controller(message: impl Into<String>) -> ActivationFailure {
    ActivationFailure {
        message: message.into(),
        preserve_controller: true,
    }
}

fn release_controller(
    process: &mut ctw_memory::LiveProcess,
    installed: &super::InstalledCaveSites,
    cave: Option<u32>,
) -> Result<(), String> {
    let restored = super::detach_cave_sites(process, installed);
    let released = match (restored, cave) {
        (true, Some(address)) => process.free(address).is_ok(),
        (true, None) => true,
        (false, _) => false,
    };
    if restored && released {
        Ok(())
    } else {
        Err("传送门控制器未能完整恢复，已保留现场供后续处理".into())
    }
}

fn recover_controller(
    process: &mut ctw_memory::LiveProcess,
    installed: &super::InstalledCaveSites,
    cave: Option<u32>,
    message: String,
) -> String {
    match release_controller(process, installed, cave) {
        Ok(()) => format!("{message}；已恢复传送门控制器"),
        Err(recovery) => format!("{message}；{recovery}"),
    }
}

fn normalize_mode(mode: Option<String>) -> Result<String, String> {
    let mode = mode
        .unwrap_or_else(|| "all".into())
        .trim()
        .to_ascii_lowercase();
    if mode == "all" || mode == "probe" {
        Ok(mode)
    } else {
        Err("激活模式只能是 probe 或 all".into())
    }
}

fn parse_portal_address(raw: &str) -> Result<u32, String> {
    let value = raw.trim();
    let digits = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
        .unwrap_or(value);
    if digits.is_empty() || digits.len() > 8 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err("传送门对象地址无效".into());
    }
    let address = u32::from_str_radix(digits, 16).map_err(|_| "传送门对象地址无效")?;
    if !valid(address) || address & 3 != 0 {
        return Err("传送门对象地址不在有效运行时范围内".into());
    }
    Ok(address)
}

fn checked_address(base: u32, offset: u32, label: &str) -> Result<u32, String> {
    base.checked_add(offset)
        .ok_or_else(|| format!("{label}地址溢出"))
}

fn expected_vtable(process: &ctw_memory::LiveProcess) -> Result<u32, String> {
    checked_address(process.base, PORTAL_VTABLE_RVA, "传送门虚表")
}

fn validate_part_table(begin: u32, end: u32) -> Result<(), String> {
    let expected_span = 5u32.checked_mul(PART_SIZE).ok_or("传送门部件表长度溢出")?;
    if !valid(begin)
        || !valid(end)
        || begin & 3 != 0
        || end & 3 != 0
        || end.checked_sub(begin) != Some(expected_span)
    {
        return Err("目标传送门的五个部件记录表不可读".into());
    }
    Ok(())
}

fn validate_part_records(ids: &[u32], flags: &[u32]) -> Result<(), String> {
    if ids.len() != 5 || flags.len() != 5 {
        return Err("传送门部件记录数量必须是五项".into());
    }
    if ids != [0x45, 0x46, 0x47, 0x48, 0x49] {
        return Err("目标部件 ID 与已验证传送门布局不一致".into());
    }
    if flags.iter().any(|flag| *flag > 1) {
        return Err("传送门部件状态只能是 0 或 1".into());
    }
    Ok(())
}

fn requested_parts(ids: &[u32], flags: &[u32], mode: &str) -> Result<Vec<u32>, String> {
    validate_part_records(ids, flags)?;
    match mode {
        "probe" => Ok(vec![ids[0]]),
        "all" => Ok(ids
            .iter()
            .zip(flags.iter())
            .filter_map(|(id, flag)| (*flag == 0).then_some(*id))
            .collect()),
        _ => Err("激活模式只能是 probe 或 all".into()),
    }
}

fn validate_portal_point(
    point_x: f32,
    point_y: f32,
    world_width: f32,
    world_height: f32,
) -> Result<(), String> {
    if !point_x.is_finite() || !point_y.is_finite() {
        return Err("传送门世界坐标不可读".into());
    }
    if !world_width.is_finite()
        || !world_height.is_finite()
        || world_width <= 0.0
        || world_height <= 0.0
        || point_x < 0.0
        || point_y < 0.0
        || point_x > world_width
        || point_y > world_height
    {
        return Err("传送门世界坐标超出当前地图范围".into());
    }
    Ok(())
}

fn resolve_cave_address(site: u32, displacement: i32) -> Result<u32, String> {
    let target = i64::from(site)
        .checked_add(5)
        .and_then(|value| value.checked_add(i64::from(displacement)))
        .ok_or("传送门控制器地址溢出")?;
    let address = u32::try_from(target).map_err(|_| "传送门控制器地址超出范围")?;
    valid(address)
        .then_some(address)
        .ok_or("传送门控制器地址不在有效运行时范围内".into())
}

fn read_u32(process: &mut ctw_memory::LiveProcess, address: u32) -> Option<u32> {
    let bytes = process.read_bytes(address, 4).ok()?;
    (bytes.len() == 4).then(|| u32::from_le_bytes(bytes.try_into().unwrap()))
}

fn world_objects(process: &mut ctw_memory::LiveProcess) -> Result<Vec<u32>, String> {
    let world_address =
        checked_address(process.base, ctw_game::item_offsets::V1_WORLD, "世界对象")?;
    let world = read_u32(process, world_address).unwrap_or(0);
    if !valid(world) {
        return Err("当前地图对象不可读".into());
    }
    let begin = read_u32(process, checked_address(world, 0x194, "世界对象数组")?).unwrap_or(0);
    let end = read_u32(process, checked_address(world, 0x198, "世界对象数组")?).unwrap_or(0);
    let span = end
        .checked_sub(begin)
        .filter(|value| *value % 4 == 0 && *value <= MAX_PORTAL_VECTOR_BYTES)
        .ok_or("世界对象向量范围无效")?;
    let mut objects = Vec::with_capacity((span / 4) as usize);
    for offset in (0..span).step_by(4) {
        let object = read_u32(
            process,
            begin.checked_add(offset).ok_or("世界对象向量地址溢出")?,
        )
        .unwrap_or(0);
        if valid(object) {
            objects.push(object);
        }
    }
    Ok(objects)
}

fn read_f32(process: &mut ctw_memory::LiveProcess, address: u32) -> Option<f32> {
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

fn write_f32(
    process: &mut ctw_memory::LiveProcess,
    address: u32,
    value: f32,
) -> Result<(), String> {
    write_u32(process, address, value.to_bits())
}

fn valid(value: u32) -> bool {
    ctw_game::valid_runtime_pointer(value as i32)
}

fn find_portal(
    process: &mut ctw_memory::LiveProcess,
    requested: Option<String>,
) -> Result<u32, String> {
    let expected = checked_address(process.base, PORTAL_VTABLE_RVA, "传送门虚表")?;
    if let Some(raw) = requested {
        let address = parse_portal_address(&raw)?;
        if read_u32(process, address) != Some(expected) {
            return Err("目标对象不是当前版本的 LevelPortal".into());
        }
        if !world_objects(process)?.contains(&address) {
            return Err("目标传送门不属于当前世界对象表".into());
        }
        return Ok(address);
    }
    let mut candidates = Vec::new();
    for object in world_objects(process)? {
        if read_u32(process, object) == Some(expected) {
            candidates.push(object);
        }
    }
    match candidates.as_slice() {
        [only] => Ok(*only),
        [] => Err("未找到可验证的主传送门对象".into()),
        _ => Err("当前地图有多个 LevelPortal，请显式选择对象地址".into()),
    }
}

#[tauri::command(rename_all = "snake_case")]
pub(super) fn activate_structure_portal(
    object_addr: Option<String>,
    mode: Option<String>,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
) -> serde_json::Value {
    let Ok(_lock) = PORTAL_LOCK.lock() else {
        return json!({"ok": false, "error": "结构传送门操作正在退出"});
    };
    let Ok(_queue_lock) = super::NATIVE_QUEUE_LOCK.lock() else {
        return json!({"ok": false, "error": "游戏原生请求队列正在退出"});
    };
    let result = (|| -> Result<serde_json::Value, String> {
        let mode = normalize_mode(mode)?;
        let mut process = ctw_memory::LiveProcess::attach(super::GAME_EXE)
            .map_err(|error| format!("连接游戏失败：{error}"))?;
        if process.read_only_build() == Some(ctw_memory::STEAM_27594712) {
            return Err("当前版本请从地图选择传送门并确认激活".into());
        }
        if !ctw_memory::supports_steam_write(process.read_only_build()) {
            return Err("当前游戏版本仅支持读取，不能激活结构传送门".into());
        }
        if expected_pid != Some(process.pid) {
            return Err("游戏进程已变化，请刷新地图后再试".into());
        }
        let actual_world_session = super::world_session::source(&mut process);
        if expected_world_session.is_none()
            || actual_world_session.as_deref() != expected_world_session.as_deref()
        {
            return Err("当前世界已变化，请刷新地图后再试".into());
        }
        let (_, _, _, _, world_width, world_height) = super::resolve_map_root()?;
        let layout = super::native_layout_profile_for_process(&mut process);
        if !layout
            .get("recognized")
            .and_then(|value| value.as_bool())
            .unwrap_or(false)
        {
            return Err(layout
                .get("error")
                .and_then(|value| value.as_str())
                .unwrap_or("布局未收录")
                .into());
        }
        let new_part_address = checked_address(process.base, NEW_PART_RVA, "新增部件入口")?;
        let allow_all_address = checked_address(process.base, ALLOW_ALL_RVA, "全部部件入口")?;
        if process.read_bytes(new_part_address, 5).is_err()
            || process.read_bytes(allow_all_address, 5).is_err()
        {
            return Err("传送门原生入口不可读".into());
        }
        let portal = find_portal(&mut process, object_addr)?;
        let begin = read_u32(
            &mut process,
            checked_address(portal, PARTS_BEGIN, "传送门部件表")?,
        )
        .unwrap_or(0);
        let end = read_u32(
            &mut process,
            checked_address(portal, PARTS_END, "传送门部件表")?,
        )
        .unwrap_or(0);
        validate_part_table(begin, end)?;
        let mut ids = Vec::with_capacity(5);
        let mut flags = Vec::with_capacity(5);
        for index in 0..5 {
            let record = begin
                .checked_add(index * PART_SIZE)
                .ok_or("传送门部件记录地址溢出")?;
            ids.push(
                read_u32(&mut process, checked_address(record, 0x18, "传送门部件")?).unwrap_or(0),
            );
            flags.push(
                read_u32(&mut process, checked_address(record, 0x1C, "传送门部件")?).unwrap_or(0)
                    & 0xFF,
            );
        }
        validate_part_records(&ids, &flags)?;
        let point_x = read_f32(
            &mut process,
            checked_address(portal, WORLD_X, "传送门坐标")?,
        )
        .ok_or("传送门世界 X 坐标不可读")?;
        let point_y = read_f32(
            &mut process,
            checked_address(portal, WORLD_Y, "传送门坐标")?,
        )
        .ok_or("传送门世界 Y 坐标不可读")?;
        validate_portal_point(point_x, point_y, world_width, world_height)?;
        let (allocated_cave, installed) =
            super::cave_install_sites(&mut process, None, &super::HOOK_SITE_BYTES[..1])?;
        let site = match installed.first() {
            Some(site) => site,
            None => {
                return Err(recover_controller(
                    &mut process,
                    &installed,
                    Some(allocated_cave),
                    "传送门控制器挂载点缺失".into(),
                ));
            }
        };
        let setup = (|| -> Result<(u32, u32), String> {
            let patch = process
                .read_bytes(site.1, 5)
                .map_err(|error| error.to_string())?;
            if patch.len() != 5 {
                return Err("传送门控制器挂载点指令长度无效".into());
            }
            let displacement = i32::from_le_bytes(patch[1..5].try_into().unwrap());
            let cave = resolve_cave_address(site.1, displacement)?;
            if cave != allocated_cave {
                return Err("传送门控制器地址与挂载点不一致".into());
            }
            let data = checked_address(cave, ctw_game::cave::DATA_OFFSET, "传送门控制器数据")?;
            Ok((cave, data))
        })();
        let (cave, data) = match setup {
            Ok(value) => value,
            Err(error) => {
                return Err(recover_controller(
                    &mut process,
                    &installed,
                    Some(allocated_cave),
                    error,
                ));
            }
        };
        let operation = (|| -> Result<(Vec<u32>, Vec<u32>, u32), ActivationFailure> {
            let requested = requested_parts(&ids, &flags, &mode)?;
            let vtable = expected_vtable(&process)?;
            let mut completed = Vec::new();
            for part_id in requested {
                let request_address = checked_address(data, REQUEST, "传送门请求")?;
                if read_u32(&mut process, request_address) != Some(0) {
                    return Err(preserve_controller(
                        "上一条传送门请求仍在等待处理，已保留控制器",
                    ));
                }
                for (offset, value) in [
                    (TARGET, portal),
                    (PART, part_id),
                    (OPERATION, NEW_PART_OP),
                    (VTABLE, vtable),
                    (RESULT, 0),
                    (STATUS, u32::MAX),
                ] {
                    write_u32(
                        &mut process,
                        checked_address(data, offset, "传送门请求")?,
                        value,
                    )?;
                }
                write_f32(
                    &mut process,
                    checked_address(data, POINT_X, "传送门请求")?,
                    point_x,
                )?;
                write_f32(
                    &mut process,
                    checked_address(data, POINT_Y, "传送门请求")?,
                    point_y,
                )?;
                write_u32(&mut process, request_address, 1)?;
                if read_u32(&mut process, request_address) != Some(1) {
                    return Err(preserve_controller(
                        "传送门请求标志写入未读回，已保留控制器",
                    ));
                }
                let deadline = Instant::now() + Duration::from_millis(2500);
                while Instant::now() < deadline
                    && read_u32(
                        &mut process,
                        checked_address(data, STATUS, "传送门请求").unwrap_or(u32::MAX),
                    )
                    .unwrap_or(u32::MAX)
                        == u32::MAX
                {
                    std::thread::sleep(Duration::from_millis(30));
                }
                let status = read_u32(&mut process, checked_address(data, STATUS, "传送门请求")?);
                if status == Some(u32::MAX) {
                    if let Err(error) =
                        super::portal_director::mark_native_queue_uncertain(&mut process, data)
                    {
                        return Err(preserve_controller(format!(
                            "部件 0x{part_id:X} 请求未确认，且无法标记队列状态：{error}"
                        )));
                    }
                    return Err(preserve_controller(format!(
                        "部件 0x{part_id:X} 请求已提交但未确认；保留控制器，暂不可安全重试"
                    )));
                }
                if status != Some(1)
                    || read_u32(&mut process, checked_address(data, RESULT, "传送门请求")?)
                        != Some(1)
                {
                    return Err(format!("部件 0x{part_id:X} 激活未被游戏确认").into());
                }
                if read_u32(&mut process, request_address) != Some(0) {
                    return Err(preserve_controller(format!(
                        "部件 0x{part_id:X} 请求完成后队列未清零，已保留控制器"
                    )));
                }
                completed.push(part_id);
            }
            if mode == "all" {
                let request_address = checked_address(data, REQUEST, "传送门请求")?;
                if read_u32(&mut process, request_address) != Some(0) {
                    return Err(preserve_controller(
                        "AllowAllParts 请求前队列未清零，已保留控制器",
                    ));
                }
                for (offset, value) in [
                    (TARGET, portal),
                    (OPERATION, ALLOW_ALL_OP),
                    (VTABLE, vtable),
                    (RESULT, 0),
                    (STATUS, u32::MAX),
                ] {
                    write_u32(
                        &mut process,
                        checked_address(data, offset, "传送门请求")?,
                        value,
                    )?;
                }
                write_u32(&mut process, request_address, 1)?;
                if read_u32(&mut process, request_address) != Some(1) {
                    return Err(preserve_controller(
                        "AllowAllParts 请求标志写入未读回，已保留控制器",
                    ));
                }
                let deadline = Instant::now() + Duration::from_millis(2500);
                while Instant::now() < deadline
                    && read_u32(
                        &mut process,
                        checked_address(data, STATUS, "传送门请求").unwrap_or(u32::MAX),
                    )
                    .unwrap_or(u32::MAX)
                        == u32::MAX
                {
                    std::thread::sleep(Duration::from_millis(30));
                }
                let status = read_u32(&mut process, checked_address(data, STATUS, "传送门请求")?);
                if status == Some(u32::MAX) {
                    if let Err(error) =
                        super::portal_director::mark_native_queue_uncertain(&mut process, data)
                    {
                        return Err(preserve_controller(format!(
                            "AllowAllParts 请求未确认，且无法标记队列状态：{error}"
                        )));
                    }
                    return Err(preserve_controller(
                        "AllowAllParts 请求已提交但未确认；保留控制器，暂不可安全重试",
                    ));
                }
                if status != Some(1)
                    || read_u32(&mut process, checked_address(data, RESULT, "传送门请求")?)
                        != Some(1)
                {
                    return Err("AllowAllParts 未被游戏确认".into());
                }
                if read_u32(&mut process, request_address) != Some(0) {
                    return Err(preserve_controller(
                        "AllowAllParts 完成后队列未清零，已保留控制器",
                    ));
                }
            }
            let mut final_flags = Vec::with_capacity(5);
            for index in 0..5 {
                let record = begin
                    .checked_add(index * PART_SIZE)
                    .ok_or("传送门部件记录地址溢出")?;
                let flag = read_u32(&mut process, checked_address(record, 0x1C, "传送门部件")?)
                    .ok_or("传送门部件状态读回失败")?
                    & 0xFF;
                final_flags.push(flag);
            }
            let active = read_u32(
                &mut process,
                checked_address(portal, ACTIVE_FLAG, "传送门状态")?,
            )
            .ok_or("传送门激活状态读回失败")?
                & 0xFF;
            if active > 1 || final_flags.iter().any(|flag| *flag > 1) {
                return Err("传送门最终状态包含无效标记".into());
            }
            Ok((completed, final_flags, active))
        })();
        let (completed, final_flags, active) = match operation {
            Ok(value) => value,
            Err(failure) if failure.preserve_controller => return Err(failure.message),
            Err(failure) => {
                return Err(recover_controller(
                    &mut process,
                    &installed,
                    Some(cave),
                    failure.message,
                ));
            }
        };
        release_controller(&mut process, &installed, Some(cave))
            .map_err(|error| format!("传送门激活入口未能确认恢复：{error}"))?;
        let verified = match mode.as_str() {
            "probe" => final_flags.first() == Some(&1),
            "all" => active == 1 && final_flags == [1; 5],
            _ => false,
        };
        Ok(json!({"ok": verified, "verified":verified,"submitted":true,
            "error":if verified{""}else{"游戏调用已返回，但传送门部件或激活状态未确认"},
            "pid": process.pid, "world_session": actual_world_session,
            "object": format!("0x{portal:X}"), "mode": mode,
            "completed_parts": completed, "part_flags": final_flags, "active_flag": active}))
    })();
    result.unwrap_or_else(|error| json!({"ok": false, "error": error}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_only_supported_activation_modes() {
        assert_eq!(normalize_mode(None).unwrap(), "all");
        assert_eq!(normalize_mode(Some(" PROBE ".into())).unwrap(), "probe");
        assert!(normalize_mode(Some("unknown".into())).is_err());
    }

    #[test]
    fn portal_address_parser_requires_aligned_runtime_addresses() {
        assert_eq!(parse_portal_address(" 0X10000 ").unwrap(), 0x10000);
        for raw in ["", "0x", "0x10001", "0xFFF00000", "0x100000000", "garbage"] {
            assert!(parse_portal_address(raw).is_err(), "{raw}");
        }
    }

    #[test]
    fn part_table_validation_requires_exact_five_record_span() {
        assert!(validate_part_table(0x20000, 0x20000 + 5 * PART_SIZE).is_ok());
        assert!(validate_part_table(0x20000, 0x20000 + 4 * PART_SIZE).is_err());
        assert!(validate_part_table(0x20001, 0x20001 + 5 * PART_SIZE).is_err());
        assert!(validate_part_table(0x1000, 0x1000 + 5 * PART_SIZE).is_err());
    }

    #[test]
    fn part_records_and_requests_reject_unknown_states_before_dispatch() {
        let ids = vec![0x45, 0x46, 0x47, 0x48, 0x49];
        assert_eq!(
            requested_parts(&ids, &[1, 0, 1, 0, 1], "all").unwrap(),
            vec![0x46, 0x48]
        );
        assert_eq!(
            requested_parts(&ids, &[1, 1, 1, 1, 1], "probe").unwrap(),
            vec![0x45]
        );
        assert!(requested_parts(&ids, &[0, 0, 0, 2, 0], "all").is_err());
        assert!(requested_parts(&[0x45, 0x46, 0x47, 0x48, 0x4A], &[0; 5], "all").is_err());
        assert!(requested_parts(&ids, &[0; 5], "other").is_err());
    }

    #[test]
    fn portal_point_must_be_finite_and_inside_the_current_world() {
        assert!(validate_portal_point(1.0, 2.0, 100.0, 100.0).is_ok());
        assert!(validate_portal_point(f32::NAN, 2.0, 100.0, 100.0).is_err());
        assert!(validate_portal_point(101.0, 2.0, 100.0, 100.0).is_err());
        assert!(validate_portal_point(1.0, -1.0, 100.0, 100.0).is_err());
        assert!(validate_portal_point(1.0, 2.0, 0.0, 100.0).is_err());
    }

    #[test]
    fn relative_controller_address_rejects_underflow_and_overflow() {
        assert_eq!(resolve_cave_address(0x20000, -5).unwrap(), 0x20000);
        assert!(resolve_cave_address(0x10000, -6).is_err());
        assert!(resolve_cave_address(u32::MAX, 0).is_err());
    }
}
