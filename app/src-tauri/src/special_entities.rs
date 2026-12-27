mod current;
pub(crate) use current::recruitment;
pub(crate) mod policy;
pub(crate) use current::{check_lifecycle as check_item_lifecycle,check_room_member, place_room_anchor, request_room_member};
pub(crate) use current::{placement_ready, placement_status, preflight_copies, ItemPlacement};

use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const REQUEST: u32 = 0x350;
const ITEM: u32 = 0x354;
const X: u32 = 0x358;
const Y: u32 = 0x35C;
const RESULT: u32 = 0x360;
const STATUS: u32 = 0x364;
const DELETE_REQUEST: u32 = 0x4A0;
const DELETE_TARGET: u32 = 0x4A4;
const DELETE_ITEM: u32 = 0x4A8;
const DELETE_VTABLE: u32 = 0x4AC;
const DELETE_RESULT: u32 = 0x4B0;
const DELETE_STATUS: u32 = 0x4B4;
const ITEM_VECTOR_BEGIN: u32 = 0x474;
const ITEM_VECTOR_END: u32 = 0x478;
const ITEM_NAME: u32 = 0x64;
const CURRENT_ITEM_NAME: u32 = 0x5C;
const CURRENT_ITEM_HASH: u32 = 0x58;
const CURRENT_ITEM_OBJECT_HASH: u32 = 0x60;
const CURRENT_RESOURCE_VECTOR_BEGIN: u32 = 0x1C;
const CURRENT_RESOURCE_VECTOR_END: u32 = 0x20;
// AddItemInstance 的调用方先通过 World::FindItemByName 查找这个对象表。
// 该表位于 World+0x4A0/0x4A4，和数量读取使用的资源表不是同一张表。
const CURRENT_WORLD_ITEMS_BEGIN: u32 = 0x4A0;
const CURRENT_WORLD_ITEMS_END: u32 = 0x4A4;
// The current build is selected by current::placement and checked against its exact ABI.
const ADD_ITEM_PREFIX: &[u8] = &[0x55, 0x8B, 0xEC, 0x6A, 0xFF, 0x68];
// Steam 27501645 的独立当前版本路径。直接入口会破坏游戏内部的
// Game::Update 栈，因此改挂在真实调用点，保留原调用上下文。
const CURRENT_GAME_UPDATE_RVA: u32 = 0x45C160;
const CURRENT_GAME_UPDATE_CALL_SITE_RVA: u32 = 0x5837DF;
const CURRENT_GAME_UPDATE_STOLEN_LEN: usize = 5;
const CURRENT_MAP_CELL_STRIDE: u32 = 32;
const CURRENT_MAP_FLAGS_OFFSET: u32 = 8;
const CURRENT_MAP_SPECIAL_PLACEMENT_FLAGS: u32 = 0x102;
const CURRENT_SPECIAL_DATA_OFFSET: u32 = 0x200;
const CURRENT_SPECIAL_ALLOC_SIZE: usize = 0x1000;
const CURRENT_SPECIAL_REQUEST: u32 = 0x00;
const CURRENT_SPECIAL_RESULT: u32 = 0x10;
const CURRENT_SPECIAL_STATUS: u32 = 0x14;
const CURRENT_SPECIAL_DELETE_TARGET: u32 = 0x04;
const CURRENT_SPECIAL_DELETE_ITEM: u32 = 0x08;
const CURRENT_SPECIAL_DELETE_VTABLE: u32 = 0x0C;
// Steam 27501645 ItemEntity::Kill is the 32nd virtual slot in the current
// ItemEntity vtable. Calling through the target vtable preserves derived
// special-object overrides and the native `this` pointer.
const CURRENT_ITEM_KILL_VTABLE_OFFSET: u32 = 0x7C;
// World::AddItemInstance takes an Item definition, cell reference, existing entity and value.
const CURRENT_ADD_ITEM_BODY_SIGNATURE: &[u8] = &[
    0x89, 0x8D, 0x64, 0xFF, 0xFF, 0xFF, 0x8B, 0x75, 0x08, 0x8B, 0x45, 0x0C, 0x8B, 0x7D, 0x10,
];
const CURRENT_ADD_ITEM_RETURN_SIGNATURE: &[u8] = &[0xC2, 0x10, 0x00];
// Historical 27501645 deletion remains separate from 27594712 lifecycle removal.
const LEGACY_27501645_DELETE_ENABLED: bool = false;
const WORLD_OBJECTS_BEGIN: u32 = 0x194;
const WORLD_OBJECTS_END: u32 = 0x198;
const OBJECT_ITEM: u32 = 0x164;
const OBJECT_VTABLE: u32 = 0x00;

pub(crate) static ENTITY_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, PartialEq, Eq)]
struct CurrentSpecialController {
    pid: u32,
    base: u32,
    cave: u32,
    data: u32,
    site: u32,
    original: Vec<u8>,
}

static CURRENT_SPECIAL_CONTROLLER: Mutex<Option<CurrentSpecialController>> = Mutex::new(None);

fn controller_matches_process(controller: &CurrentSpecialController, pid: u32, base: u32) -> bool {
    controller.pid == pid && controller.base == base
}

fn read_u32(process: &mut ctw_memory::LiveProcess, address: u32) -> Option<u32> {
    let bytes = process.read_bytes(address, 4).ok()?;
    (bytes.len() == 4).then(|| u32::from_le_bytes(bytes.try_into().unwrap()))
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

fn read_u32_required(
    process: &mut ctw_memory::LiveProcess,
    address: u32,
    label: &str,
) -> Result<u32, String> {
    read_u32(process, address).ok_or_else(|| format!("无法读取{label}"))
}

fn write_u32_fields_transactional(
    process: &mut ctw_memory::LiveProcess,
    fields: &[(u32, u32, &str)],
) -> Result<Vec<(u32, u32)>, String> {
    let original = fields
        .iter()
        .map(|(address, _, label)| {
            read_u32_required(process, *address, label).map(|value| (*address, value, *label))
        })
        .collect::<Result<Vec<_>, _>>()?;
    for (address, value, label) in fields {
        let result = write_u32(process, *address, *value).and_then(|()| {
            if read_u32(process, *address) == Some(*value) {
                Ok(())
            } else {
                Err(format!("{label}写入后读回不一致"))
            }
        });
        if let Err(error) = result {
            let restored = original.iter().all(|(old_address, old_value, _)| {
                write_u32(process, *old_address, *old_value).is_ok()
                    && read_u32(process, *old_address) == Some(*old_value)
            });
            return Err(if restored {
                error
            } else {
                format!("{error}，且删除请求字段回滚未确认")
            });
        }
    }
    Ok(original
        .into_iter()
        .map(|(address, value, _)| (address, value))
        .collect())
}

fn restore_u32_fields(process: &mut ctw_memory::LiveProcess, fields: &[(u32, u32)]) -> bool {
    fields.iter().all(|(address, value)| {
        write_u32(process, *address, *value).is_ok() && read_u32(process, *address) == Some(*value)
    })
}

fn valid(value: u32) -> bool {
    ctw_game::valid_runtime_pointer(value as i32)
}

fn checked_address(base: u32, offset: u32) -> Result<u32, String> {
    base.checked_add(offset)
        .ok_or_else(|| "运行时地址计算溢出".to_string())
}

fn validate_position(col: i32, row: i32, width: i32, height: i32) -> Result<(), String> {
    if width <= 0 || height <= 0 {
        return Err("当前地图尺寸无效".into());
    }
    if col < 0 || row < 0 || col >= width || row >= height {
        return Err("坐标超出当前地图范围".into());
    }
    Ok(())
}

fn validate_current_special_cell(
    process: &mut ctw_memory::LiveProcess,
    col: i32,
    row: i32,
) -> Result<(), String> {
    let base = process.base;
    let (map_data, _root, width, height, _world_width, _world_height) =
        super::map_dimensions(process, base)?;
    validate_position(col, row, width, height)?;
    let index = (row as u32)
        .checked_mul(width as u32)
        .and_then(|value| value.checked_add(col as u32))
        .ok_or_else(|| "特殊对象落点索引溢出".to_string())?;
    let address = map_data
        .checked_add(
            index
                .checked_mul(CURRENT_MAP_CELL_STRIDE)
                .ok_or_else(|| "特殊对象落点地址溢出".to_string())?,
        )
        .and_then(|value| value.checked_add(CURRENT_MAP_FLAGS_OFFSET))
        .ok_or_else(|| "特殊对象落点地址溢出".to_string())?;
    let flags = read_u32(process, address).ok_or_else(|| "特殊对象落点标志不可读".to_string())?;
    if flags & CURRENT_MAP_SPECIAL_PLACEMENT_FLAGS != CURRENT_MAP_SPECIAL_PLACEMENT_FLAGS {
        return Err(format!(
            "当前格不满足特殊对象原生生成标志（col={col}, row={row}, flags=0x{flags:X}）"
        ));
    }
    Ok(())
}

#[cfg(test)]
fn live_special_spawn_position() -> (i32, i32) {
    let mut process = ctw_memory::LiveProcess::attach(super::GAME_EXE).unwrap();
    let base = process.base;
    let (_map_data, _root, width, height, _world_width, _world_height) =
        super::map_dimensions(&mut process, base).unwrap();
    for row in 0..height {
        for col in 0..width {
            if validate_current_special_cell(&mut process, col, row).is_ok() {
                return (col, row);
            }
        }
    }
    panic!("当前地图没有可用于特殊对象现场验证的合法落点");
}

fn batch_retry_safe(created_count: usize, failed_retry_safe: bool) -> bool {
    created_count == 0 && failed_retry_safe
}

fn find_unique_prefix(bytes: &[u8], prefix: &[u8]) -> Option<usize> {
    if prefix.is_empty() || bytes.len() < prefix.len() {
        return None;
    }
    let mut found = None;
    for index in 0..=bytes.len() - prefix.len() {
        if &bytes[index..index + prefix.len()] == prefix {
            if found.is_some() {
                return None;
            }
            found = Some(index);
        }
    }
    found
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CurrentAddItemAbi {
    stack_cleanup: u16,
    uses_world_reference_slot: bool,
}

fn inspect_current_add_item_abi(function_bytes: &[u8]) -> Result<CurrentAddItemAbi, String> {
    let body = find_unique_prefix(function_bytes, CURRENT_ADD_ITEM_BODY_SIGNATURE)
        .ok_or_else(|| "当前 AddItemInstance 主体指纹不唯一".to_string())?;
    if body != 0x2D {
        return Err(format!(
            "当前 AddItemInstance 主体偏移异常（expected=0x2D, actual=0x{body:X}）"
        ));
    }
    let return_offset = find_unique_prefix(function_bytes, CURRENT_ADD_ITEM_RETURN_SIGNATURE)
        .ok_or_else(|| "当前 AddItemInstance 未找到唯一 ret 16 结尾".to_string())?;
    if return_offset <= body {
        return Err("当前 AddItemInstance 返回位置早于主体指令".into());
    }
    if !function_bytes
        .windows(CURRENT_ADD_ITEM_RETURN_SIGNATURE.len())
        .any(|window| window == CURRENT_ADD_ITEM_RETURN_SIGNATURE)
    {
        return Err("当前 AddItemInstance 未找到 ret 16 结尾".to_string());
    }
    Ok(CurrentAddItemAbi {
        stack_cleanup: 16,
        uses_world_reference_slot: false,
    })
}

#[cfg(test)]
fn current_add_item_abi_rejection(abi: CurrentAddItemAbi) -> String {
    format!(
        "Steam 27501645 的 AddItemInstance 已确认 ret {}、ECX=World* 以及 Item*、位置、existing、value 四个参数，当前仅以 World 对象表读回确认结果（stack_cleanup={}）",
        if abi.stack_cleanup == 16 { "16" } else { "未知" },
        abi.stack_cleanup
    )
}

// 当前 Rust 公共 cave 的分支表没有特殊对象请求消费者。保留这个显式
// 闸门，防止把请求写入共享数据页后永远无人消费。
fn ensure_special_queue_consumer() -> Result<(), String> {
    Err("当前公共游戏线程控制器没有特殊对象请求分支，暂不提交共享队列".into())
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
    let displacement =
        i32::try_from(displacement).map_err(|_| "特殊对象当前版本调用距离超出范围")?;
    code[offset..offset + 4].copy_from_slice(&displacement.to_le_bytes());
    Ok(())
}

fn current_game_update_matches(base: u32, bytes: &[u8]) -> bool {
    if bytes.len() != CURRENT_GAME_UPDATE_STOLEN_LEN || bytes.first() != Some(&0xE8) {
        return false;
    }
    let displacement = i32::from_le_bytes(bytes[1..5].try_into().unwrap());
    let target = i64::from(base)
        + i64::from(CURRENT_GAME_UPDATE_CALL_SITE_RVA)
        + 5
        + i64::from(displacement);
    target == i64::from(base) + i64::from(CURRENT_GAME_UPDATE_RVA)
}

fn restore_current_special_controller(
    process: &mut ctw_memory::LiveProcess,
    controller: CurrentSpecialController,
) -> Result<(), String> {
    let _pause = process
        .suspend()
        .map_err(|error| format!("挂起游戏线程失败：{error}"))?;
    let mut restored = super::write_cave_site(process, controller.site, &controller.original);
    let mut site_matches = process
        .read_bytes(controller.site, controller.original.len())
        .is_ok_and(|bytes| bytes == controller.original);
    if !site_matches {
        // 写入失败后仍再尝试一次恢复。失败时保留控制器，调用方可以在下一次
        // 刷新中继续恢复，不能先释放 cave 让跳转指令悬空。
        restored = super::write_cave_site(process, controller.site, &controller.original);
        site_matches = process
            .read_bytes(controller.site, controller.original.len())
            .is_ok_and(|bytes| bytes == controller.original);
    }
    if !restored || !site_matches {
        return Err("特殊对象当前版本更新钩子恢复读回未确认，已保留控制器".into());
    }
    if let Err(error) = process.free(controller.cave) {
        return Err(format!(
            "特殊对象当前版本更新钩子已恢复，但 cave 释放未确认：{error}"
        ));
    }
    Ok(())
}

fn restore_controller_for_process(
    process: &mut ctw_memory::LiveProcess,
    slot: &mut Option<CurrentSpecialController>,
) -> Result<(), String> {
    let Some(controller) = slot.take() else {
        return Ok(());
    };
    if !controller_matches_process(&controller, process.pid, process.base) {
        // 控制器只记录了旧进程的地址。新进程的句柄不能操作旧地址，旧进程
        // 若已退出则补丁随进程消失，直接丢弃本地记录才是安全行为。
        return Ok(());
    }
    if read_u32(process, controller.data + CURRENT_SPECIAL_REQUEST) != Some(0) {
        *slot = Some(controller);
        return Err("上一条特殊对象请求仍在等待处理".into());
    }
    if let Err(error) = restore_current_special_controller(process, controller.clone()) {
        *slot = Some(controller);
        return Err(error);
    }
    Ok(())
}

fn rollback_new_controller(
    process: &mut ctw_memory::LiveProcess,
    cave: u32,
    site: u32,
    original: &[u8],
) -> (bool, bool) {
    let Ok(_pause) = process.suspend() else {
        return (false, false);
    };
    let restored = super::write_cave_site(process, site, original)
        && process
            .read_bytes(site, original.len())
            .is_ok_and(|bytes| bytes == original);
    let freed = process.free(cave).is_ok();
    (restored, freed)
}

fn build_current_special_delete_cave(
    cave: u32,
    data: u32,
    site: u32,
    original: &[u8],
) -> Result<Vec<u8>, String> {
    let mut code = Vec::with_capacity(220);
    code.extend_from_slice(&[0x9C, 0x60]);
    code.extend_from_slice(&[0x83, 0x3D]);
    append_u32(&mut code, data + CURRENT_SPECIAL_REQUEST);
    code.push(1);
    code.extend_from_slice(&[0x0F, 0x85]);
    let request_skip = code.len();
    append_u32(&mut code, 0);
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + CURRENT_SPECIAL_REQUEST);
    append_u32(&mut code, 0);
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + CURRENT_SPECIAL_RESULT);
    append_u32(&mut code, 0);
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + CURRENT_SPECIAL_STATUS);
    append_u32(&mut code, 0);
    code.push(0xA1);
    append_u32(&mut code, data + CURRENT_SPECIAL_DELETE_TARGET);
    code.extend_from_slice(&[0x85, 0xC0, 0x0F, 0x84]);
    let missing_skip = code.len();
    append_u32(&mut code, 0);
    code.extend_from_slice(&[0x8B, 0x08, 0x3B, 0x0D]);
    append_u32(&mut code, data + CURRENT_SPECIAL_DELETE_VTABLE);
    code.extend_from_slice(&[0x0F, 0x85]);
    let vtable_skip = code.len();
    append_u32(&mut code, 0);
    code.extend_from_slice(&[0x8B, 0x88, 0x64, 0x01, 0x00, 0x00, 0x3B, 0x0D]);
    append_u32(&mut code, data + CURRENT_SPECIAL_DELETE_ITEM);
    code.extend_from_slice(&[0x0F, 0x85]);
    let item_skip = code.len();
    append_u32(&mut code, 0);

    // Call ItemEntity::Kill through the target's own vtable. The previous
    // direct address was in the middle of another function in this build and
    // could never be a valid standalone call target.
    code.extend_from_slice(&[0xA1]); // eax = target
    append_u32(&mut code, data + CURRENT_SPECIAL_DELETE_TARGET);
    code.extend_from_slice(&[0x8B, 0xD0]); // edx = target
    code.extend_from_slice(&[0x8B, 0x00]); // eax = target vtable
    code.extend_from_slice(&[0x8B, 0xCA]); // ecx = target
    code.extend_from_slice(&[0xFF, 0x50, CURRENT_ITEM_KILL_VTABLE_OFFSET as u8]);
    code.extend_from_slice(&[0x85, 0xC0, 0x0F, 0x84]);
    let kill_fail = code.len();
    append_u32(&mut code, 0);
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + CURRENT_SPECIAL_RESULT);
    append_u32(&mut code, 1);
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + CURRENT_SPECIAL_STATUS);
    append_u32(&mut code, 1);
    code.push(0xE9);
    let kill_done = code.len();
    append_u32(&mut code, 0);
    let kill_failed_label = cave + code.len() as u32;
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + CURRENT_SPECIAL_RESULT);
    append_u32(&mut code, 0);
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + CURRENT_SPECIAL_STATUS);
    append_u32(&mut code, 2);
    let restore = cave + code.len() as u32;
    for offset in [request_skip, missing_skip, vtable_skip, item_skip] {
        patch_rel32(&mut code, offset, cave + offset as u32 + 4, restore)?;
    }
    patch_rel32(
        &mut code,
        kill_fail,
        cave + kill_fail as u32 + 4,
        kill_failed_label,
    )?;
    patch_rel32(&mut code, kill_done, cave + kill_done as u32 + 4, restore)?;
    code.extend_from_slice(&[0x61, 0x9D]); // popad, popfd
    code.extend_from_slice(original); // original Game::Update call
    code.push(0xE9);
    let return_jump = code.len();
    append_u32(&mut code, 0);
    patch_rel32(
        &mut code,
        return_jump,
        cave + return_jump as u32 + 4,
        site + original.len() as u32,
    )?;
    Ok(code)
}

fn delete_current_item(
    process: &mut ctw_memory::LiveProcess,
    target: u32,
    item: u32,
    vtable: u32,
) -> Result<(), String> {
    let mut slot = CURRENT_SPECIAL_CONTROLLER
        .lock()
        .map_err(|_| "特殊对象当前版本控制器锁不可用")?;
    restore_controller_for_process(process, &mut slot)?;
    let site = process.base + CURRENT_GAME_UPDATE_CALL_SITE_RVA;
    let original = process
        .read_bytes(site, CURRENT_GAME_UPDATE_STOLEN_LEN)
        .map_err(|error| format!("读取当前版本 Game::Update 调用点失败：{error}"))?;
    if !current_game_update_matches(process.base, &original) {
        return Err("当前版本 Game::Update 调用点指纹不一致".into());
    }
    let cave = process
        .allocate_executable(CURRENT_SPECIAL_ALLOC_SIZE)
        .map_err(|error| format!("分配特殊对象删除 cave 失败：{error}"))?;
    let data = cave + CURRENT_SPECIAL_DATA_OFFSET;
    let mut code = build_current_special_delete_cave(cave, data, site, &original)?;
    code.resize(CURRENT_SPECIAL_DATA_OFFSET as usize, 0xCC);
    let mut data_bytes = vec![0u8; 0x40];
    data_bytes[CURRENT_SPECIAL_DELETE_TARGET as usize..CURRENT_SPECIAL_DELETE_TARGET as usize + 4]
        .copy_from_slice(&target.to_le_bytes());
    data_bytes[CURRENT_SPECIAL_DELETE_ITEM as usize..CURRENT_SPECIAL_DELETE_ITEM as usize + 4]
        .copy_from_slice(&item.to_le_bytes());
    data_bytes[CURRENT_SPECIAL_DELETE_VTABLE as usize..CURRENT_SPECIAL_DELETE_VTABLE as usize + 4]
        .copy_from_slice(&vtable.to_le_bytes());
    let displacement = i32::try_from(i64::from(cave) - i64::from(site + 5))
        .map_err(|_| "特殊对象删除 cave 与 Game::Update 距离超出范围")?;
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
        if process
            .read_bytes(data, data_bytes.len())
            .map_err(|error| error.to_string())?
            != data_bytes
        {
            return Err("特殊对象删除当前版本数据初始化读回不一致".into());
        }
        if !super::write_cave_site(process, site, &patch) {
            return Err("安装特殊对象删除 Game::Update 钩子失败".into());
        }
        Ok(())
    })();
    if let Err(error) = install {
        let (restored, freed) = rollback_new_controller(process, cave, site, &original);
        return Err(if restored && freed {
            error
        } else {
            format!(
                "{error}，且特殊对象删除钩子回滚未完全确认（restored={restored}, freed={freed}）"
            )
        });
    }
    *slot = Some(CurrentSpecialController {
        pid: process.pid,
        base: process.base,
        cave,
        data,
        site,
        original,
    });
    let request = data + CURRENT_SPECIAL_REQUEST;
    if let Err(error) = process.write_bytes(request, &1u32.to_le_bytes()) {
        let restore_error = restore_controller_for_process(process, &mut slot).err();
        return Err(match restore_error {
            Some(restore_error) => {
                format!("提交特殊对象删除请求失败：{error}；{restore_error}")
            }
            None => format!("提交特殊对象删除请求失败：{error}"),
        });
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if read_u32(process, request) == Some(0) {
            let status = read_u32(process, data + CURRENT_SPECIAL_STATUS).unwrap_or(0);
            restore_controller_for_process(process, &mut slot)?;
            if status == 1 {
                return Ok(());
            }
            return Err("游戏未确认特殊对象删除".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let request_value = read_u32(process, request).unwrap_or(u32::MAX);
    let result_value = read_u32(process, data + CURRENT_SPECIAL_RESULT).unwrap_or(0);
    let status_value = read_u32(process, data + CURRENT_SPECIAL_STATUS).unwrap_or(0);
    let restore = restore_controller_for_process(process, &mut slot);
    Err(format!(
        "特殊对象删除请求尚未确认（request={request_value}, status={status_value}, result=0x{result_value:X}），已恢复更新钩子（restore={restore:?}）"
    ))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RuntimeIdentity {
    pid: u32,
    signature: String,
    world_session: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct EntityIdentity {
    address: String,
    id: String,
    col: i64,
    row: i64,
    vtable: Option<String>,
    serial: Option<u32>,
}

#[derive(Clone, Debug)]
struct WorldSnapshot {
    runtime: RuntimeIdentity,
    rows: Vec<Value>,
}

fn canonical_pointer(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let digits = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    if digits.is_empty() {
        return Err("对象地址无效".into());
    }
    let value = u32::from_str_radix(digits, 16).map_err(|_| "对象地址无效".to_string())?;
    if !valid(value) {
        return Err("对象地址不是有效运行时指针".into());
    }
    Ok(format!("0x{value:08x}"))
}

fn runtime_identity(scan: &Value) -> Result<RuntimeIdentity, String> {
    if scan.get("ok").and_then(Value::as_bool) != Some(true)
        || scan.get("state").and_then(Value::as_str) != Some("verified")
        || scan.get("precise").and_then(Value::as_bool) != Some(false)
        || scan.get("transient_failures").and_then(Value::as_u64) != Some(0)
    {
        return Err("独立对象列表未达到稳定校验状态".into());
    }
    let pid = scan
        .get("pid")
        .and_then(Value::as_u64)
        .filter(|value| *value > 0 && *value <= u32::MAX as u64)
        .ok_or("当前游戏进程标识无效")? as u32;
    let signature = scan
        .get("signature")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or("缺少当前地图签名")?
        .to_owned();
    let world_session = scan
        .get("world_session")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or("缺少当前世界会话")?
        .to_owned();
    Ok(RuntimeIdentity {
        pid,
        signature,
        world_session,
    })
}

fn runtime_json(runtime: &RuntimeIdentity) -> Value {
    json!({
        "pid": runtime.pid,
        "signature": runtime.signature,
        "world_session": runtime.world_session,
    })
}

fn entity_identity(row: &Value) -> Result<EntityIdentity, String> {
    let address = canonical_pointer(
        row.get("address")
            .and_then(Value::as_str)
            .ok_or("对象缺少实例地址")?,
    )?;
    let id = row
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or("对象缺少类型标识")?
        .to_ascii_lowercase();
    let col = row
        .get("col")
        .and_then(Value::as_i64)
        .ok_or("对象横坐标无效")?;
    let row_index = row
        .get("row")
        .and_then(Value::as_i64)
        .ok_or("对象纵坐标无效")?;
    if !(0..=i32::MAX as i64).contains(&col) || !(0..=i32::MAX as i64).contains(&row_index) {
        return Err("对象坐标超出可用范围".into());
    }
    let vtable = row
        .get("vtable")
        .and_then(Value::as_str)
        .map(canonical_pointer)
        .transpose()?;
    Ok(EntityIdentity {
        address,
        id,
        col,
        row: row_index,
        vtable,
        serial: row["serial"]
            .as_u64()
            .and_then(|s| u32::try_from(s).ok())
            .filter(|n| *n != 0 && *n != u32::MAX),
    })
}

fn identity_map(rows: &[Value]) -> Result<BTreeMap<String, EntityIdentity>, String> {
    let mut result = BTreeMap::new();
    for row in rows {
        let identity = entity_identity(row)?;
        if result.insert(identity.address.clone(), identity).is_some() {
            return Err("独立对象列表含重复实例地址".into());
        }
    }
    Ok(result)
}

fn world_snapshot(process: &mut ctw_memory::LiveProcess) -> Result<WorldSnapshot, String> {
    let dims = super::map_dimensions(process, process.base)?;
    world_snapshot_for(process,dims,false)
}

fn world_snapshot_for(process: &mut ctw_memory::LiveProcess, dims: crate::MapDimensions, room:bool) -> Result<WorldSnapshot, String> {
    let scan = super::world_objects::scan_from(process, dims, Some(false), room)?;
    let runtime = runtime_identity(&scan)?;
    let rows = scan
        .get("entities")
        .and_then(Value::as_array)
        .ok_or("独立对象列表缺少实体数组")?
        .clone();
    identity_map(&rows)?;
    Ok(WorldSnapshot { runtime, rows })
}

fn require_same_runtime(
    expected: &RuntimeIdentity,
    actual: &RuntimeIdentity,
) -> Result<(), String> {
    if expected != actual {
        return Err("进程、地图签名或世界会话已变化，请刷新后再试".into());
    }
    Ok(())
}

fn spawn_state_map(
    baseline: &WorldSnapshot,
    created: &[EntityIdentity],
) -> Result<BTreeMap<String, EntityIdentity>, String> {
    let mut expected = identity_map(&baseline.rows)?;
    for identity in created {
        if expected
            .insert(identity.address.clone(), identity.clone())
            .is_some()
        {
            return Err("复制记录含重复实例地址".into());
        }
    }
    Ok(expected)
}

fn validate_spawn_state(
    baseline: &WorldSnapshot,
    current: &WorldSnapshot,
    created: &[EntityIdentity],
) -> Result<(), String> {
    require_same_runtime(&baseline.runtime, &current.runtime)?;
    let expected = spawn_state_map(baseline, created)?;
    let actual = identity_map(&current.rows)?;
    if expected != actual {
        return Err("复制期间已有对象、地图或世界会话发生变化".into());
    }
    Ok(())
}

fn validate_copy_transition(
    before: &WorldSnapshot,
    after: &WorldSnapshot,
    entity_id: &str,
    col: i32,
    row: i32,
    native_addr: u32,
) -> Result<(Value, EntityIdentity), String> {
    require_same_runtime(&before.runtime, &after.runtime)?;
    let before_map = identity_map(&before.rows)?;
    let after_map = identity_map(&after.rows)?;
    for (address, identity) in &before_map {
        if after_map.get(address) != Some(identity) {
            return Err("复制后已有对象的实例身份发生变化".into());
        }
    }
    let added: Vec<_> = after_map
        .keys()
        .filter(|address| !before_map.contains_key(*address))
        .cloned()
        .collect();
    if added.len() != 1 {
        return Err("复制结果未能确认恰好新增一个对象".into());
    }
    let added_address = &added[0];
    if valid(native_addr)
        && canonical_pointer(&format!("0x{native_addr:08x}"))
            .ok()
            .as_ref()
            != Some(added_address)
    {
        return Err("原生返回地址与新增对象身份不一致".into());
    }
    let identity = after_map
        .get(added_address)
        .cloned()
        .ok_or("新增对象身份缺失")?;
    if identity.id != entity_id.to_ascii_lowercase()
        || identity.col != i64::from(col)
        || identity.row != i64::from(row)
    {
        return Err("新增对象类型或坐标与请求不一致".into());
    }
    let row = after
        .rows
        .iter()
        .find(|value| {
            entity_identity(value)
                .map(|value| value.address == *added_address)
                .unwrap_or(false)
        })
        .cloned()
        .ok_or("新增对象记录缺失")?;
    Ok((row, identity))
}

fn validate_removal_progress(
    baseline: &WorldSnapshot,
    current: &WorldSnapshot,
    removed: &BTreeSet<String>,
) -> Result<(), String> {
    require_same_runtime(&baseline.runtime, &current.runtime)?;
    let baseline_map = identity_map(&baseline.rows)?;
    let current_map = identity_map(&current.rows)?;
    for (address, identity) in &baseline_map {
        if removed.contains(address) {
            if current_map.contains_key(address) {
                return Err("已提交删除的对象仍存在".into());
            }
        } else if current_map.get(address) != Some(identity) {
            return Err("删除期间保留对象的实例身份发生变化".into());
        }
    }
    if current_map
        .keys()
        .any(|address| !baseline_map.contains_key(address))
    {
        return Err("删除期间出现未授权的新对象".into());
    }
    Ok(())
}

fn confirm_removal_settled(
    process: &mut ctw_memory::LiveProcess,
    baseline: &WorldSnapshot,
    removed: &BTreeSet<String>,
) -> Result<WorldSnapshot, String> {
    let mut previous = None;
    for _ in 0..3 {
        let current = world_snapshot(process)?;
        validate_removal_progress(baseline, &current, removed)?;
        let current_map = identity_map(&current.rows)?;
        if previous.as_ref() == Some(&current_map) {
            return Ok(current);
        }
        previous = Some(current_map);
        std::thread::sleep(Duration::from_millis(30));
    }
    Err("实体已从一次扫描中消失，但连续读回仍未稳定确认，已停止后续删除".into())
}

fn retry_safe_after_failure(removed: usize, submitted: bool) -> bool {
    removed == 0 && !submitted
}

fn parse_target_addresses(wanted: &[String]) -> Result<Vec<u32>, String> {
    if wanted.is_empty() {
        return Err("实体删除要求先提供已确认的对象地址，避免按矩形误删周围对象".into());
    }
    let mut seen = BTreeSet::new();
    let mut targets = Vec::with_capacity(wanted.len());
    for raw in wanted {
        let canonical = canonical_pointer(raw)?;
        let address = u32::from_str_radix(canonical.trim_start_matches("0x"), 16)
            .map_err(|_| "对象地址无效")?;
        if !seen.insert(canonical) {
            return Err("删除目标含重复对象地址，请重新选择".into());
        }
        targets.push(address);
    }
    Ok(targets)
}

fn update_spawn_state(
    expected: &mut BTreeMap<String, EntityIdentity>,
    entity: &Value,
) -> Result<EntityIdentity, String> {
    let identity = entity_identity(entity)?;
    if expected
        .insert(identity.address.clone(), identity.clone())
        .is_some()
    {
        return Err("复制结果含重复实例地址".into());
    }
    Ok(identity)
}

fn target_identity<'a>(
    baseline: &'a BTreeMap<String, EntityIdentity>,
    address: u32,
) -> Result<&'a EntityIdentity, String> {
    let key = canonical_pointer(&format!("0x{address:08x}"))?;
    baseline
        .get(&key)
        .ok_or_else(|| "部分对象已失效，请重新选择".into())
}

fn native_string(process: &mut ctw_memory::LiveProcess, address: u32) -> Option<String> {
    address.checked_add(24)?;
    let header = process.read_bytes(address, 24).ok()?;
    let length = u32::from_le_bytes(header[16..20].try_into().unwrap()) as usize;
    let capacity = u32::from_le_bytes(header[20..24].try_into().unwrap());
    if length > 255 || capacity < length as u32 {
        return None;
    }
    let source = if length <= 15 {
        address
    } else {
        u32::from_le_bytes(header[..4].try_into().unwrap())
    };
    if !valid(source) || source.checked_add(length as u32).is_none() {
        return None;
    }
    let bytes = process.read_bytes(source, length).ok()?;
    String::from_utf8(bytes).ok()
}

fn current_resource_name(process: &mut ctw_memory::LiveProcess, address: u32) -> Option<String> {
    let bytes = process.read_bytes(address, 64).ok()?;
    let length = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    if length == 0 || length > 63 {
        return None;
    }
    String::from_utf8(bytes[..length].to_vec()).ok()
}

fn resolve_item(process: &mut ctw_memory::LiveProcess, entity_id: &str) -> Result<u32, String> {
    if process.read_only_build() == Some(ctw_memory::STEAM_27594712) {
        let dims = super::map_dimensions(process, process.base)?;
        return super::world_objects::registered_item(process, dims.1, entity_id)?
            .ok_or_else(|| format!("本局物品定义中没有 {entity_id}"));
    }
    let world_rva = ctw_game::read_layout::ReadLayout::for_build(process.read_only_build()).world;
    let world_address = checked_address(process.base, world_rva)?;
    let manager = read_u32(process, world_address).unwrap_or(0);
    if !valid(manager) {
        return Err("当前物品定义管理器不可读".into());
    }
    if process.read_only_build() == Some(ctw_memory::STEAM_27501645) {
        // AddItemInstance expects an Item* from World::FindItemByName. Resolve
        // the resource name to its native hash first, then resolve that hash
        // to the Item object table. The quantity record itself is never passed
        // as the native Item object.
        let resource_begin =
            read_u32(process, manager + CURRENT_RESOURCE_VECTOR_BEGIN).unwrap_or(0);
        let resource_end = read_u32(process, manager + CURRENT_RESOURCE_VECTOR_END).unwrap_or(0);
        let resource_span = resource_end
            .checked_sub(resource_begin)
            .filter(|value| {
                valid(resource_begin)
                    && valid(resource_end)
                    && *value % 0x298 == 0
                    && *value / 0x298 <= 4096
            })
            .ok_or_else(|| {
                format!(
                    "当前版本资源对象表范围无效（build={:?}, world=0x{manager:X}, begin=0x{resource_begin:X}, end=0x{resource_end:X}）",
                    process.read_only_build()
                )
            })?;
        let target_hash = (0..resource_span)
            .step_by(0x298)
            .find_map(|offset| {
                let resource = checked_address(resource_begin, offset).ok()?;
                let name = current_resource_name(
                    process,
                    checked_address(resource, CURRENT_ITEM_NAME).ok()?,
                )?;
                if !name.eq_ignore_ascii_case(entity_id) {
                    return None;
                }
                let hash = read_u32(process, checked_address(resource, CURRENT_ITEM_HASH).ok()?)?;
                (hash != 0).then_some(hash)
            })
            .ok_or_else(|| {
                let sample_resource = checked_address(resource_begin, 67 * 0x298)
                    .ok()
                    .and_then(|resource| {
                        current_resource_name(
                            process,
                            checked_address(resource, CURRENT_ITEM_NAME).ok()?,
                        )
                    })
                    .unwrap_or_else(|| "<unreadable>".into());
                format!(
                    "当前版本资源表中未找到 {entity_id} 的原生哈希（begin=0x{resource_begin:X}, end=0x{resource_end:X}, sample67={sample_resource}）"
                )
            })?;

        let begin = read_u32(process, manager + CURRENT_WORLD_ITEMS_BEGIN).unwrap_or(0);
        let end = read_u32(process, manager + CURRENT_WORLD_ITEMS_END).unwrap_or(0);
        let span = end
            .checked_sub(begin)
            .filter(|value| {
                valid(begin)
                    && valid(end)
                    && *value % 4 == 0
                    && *value / 4 <= 4096
            })
            .ok_or_else(|| {
                format!(
                    "当前版本 World Item 对象表范围无效（build={:?}, world=0x{manager:X}, begin=0x{begin:X}, end=0x{end:X}）",
                    process.read_only_build()
                )
            })?;
        for offset in (0..span).step_by(4) {
            let slot = checked_address(begin, offset)?;
            let item = read_u32(process, slot).unwrap_or(0);
            if !valid(item) {
                continue;
            }
            if read_u32(process, checked_address(item, CURRENT_ITEM_OBJECT_HASH)?)
                == Some(target_hash)
            {
                return Ok(item);
            }
        }
        return Err(format!(
            "World Item 对象表中未找到 {entity_id} 的原生 Item 对象（hash=0x{target_hash:08X}）"
        ));
    }
    let begin_address = checked_address(manager, ITEM_VECTOR_BEGIN)?;
    let end_address = checked_address(manager, ITEM_VECTOR_END)?;
    let begin = read_u32(process, begin_address).unwrap_or(0);
    let end = read_u32(process, end_address).unwrap_or(0);
    let span = end
        .checked_sub(begin)
        .filter(|value| valid(begin) && valid(end) && *value % 4 == 0 && *value <= 40_000)
        .ok_or_else(|| {
            format!(
                "Item 定义向量范围无效（build={:?}, manager=0x{manager:X}, begin=0x{begin:X}, end=0x{end:X}, offsets=0x{ITEM_VECTOR_BEGIN:X}/0x{ITEM_VECTOR_END:X}）",
                process.read_only_build()
            )
        })?;
    for offset in (0..span).step_by(4) {
        let item_address = checked_address(begin, offset)?;
        let item = read_u32(process, item_address).unwrap_or(0);
        if !valid(item) {
            continue;
        }
        let name_address = checked_address(item, ITEM_NAME)?;
        if native_string(process, name_address)
            .is_some_and(|name| name.eq_ignore_ascii_case(entity_id))
        {
            return Ok(item);
        }
    }
    Err(format!("游戏资源中未找到 {entity_id} 的原生 Item 定义"))
}

fn allowed(entity_id: &str) -> Result<&'static str, String> {
    super::SPECIAL_ENTITY_DEFINITIONS
        .iter()
        .find(|row| row.0.eq_ignore_ascii_case(entity_id))
        .filter(|row| row.3)
        .map(|row| row.0)
        .ok_or_else(|| "该特殊实体尚未通过原生生成验收".into())
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields, remote = "Self")]
pub(super) struct BatchPoint {
    col: i32,
    row: i32,
}

// 只接受具名坐标对象，避免结构体默认反序列化同时接受 [col, row]。
impl<'de> serde::Deserialize<'de> for BatchPoint {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let fields = serde::Deserialize::deserialize(deserializer)?;
        Self::deserialize(Value::Object(fields)).map_err(serde::de::Error::custom)
    }
}

fn batch_positions(
    entity_id: &str,
    (col, row): (i32, i32),
    count: i32,
    spacing: i32,
    (width, height): (i32, i32),
    horizontal: Option<bool>,
    points: Option<&[BatchPoint]>,
    current: bool,
) -> Result<Vec<(i32, i32)>, String> {
    let entity_id = allowed(entity_id.trim())?;
    if policy::rule(entity_id).is_some_and(|r|r.single_only) {
        return Err("该实体不允许批量生成".into());
    }
    if !(1..=16).contains(&count) || !(1..=12).contains(&spacing) {
        return Err("批量数量限 1～16，间距限 1～12".into());
    }
    if let Some(points) = points {
        if !current {
            return Err("仅 27594712 版本支持指定批量落点".into());
        }
        if horizontal.is_some() {
            return Err("指定 points 时请省略 horizontal".into());
        }
        let Some(first) = points.first() else {
            return Err("批量落点列表不能为空".into());
        };
        if points.len() != count as usize {
            return Err(format!("落点数 {} 与请求数量 {count} 不符", points.len()));
        }
        if (first.col, first.row) != (col, row) {
            return Err(format!(
                "首个落点 ({}, {}) 与请求起点 ({col}, {row}) 不符",
                first.col, first.row
            ));
        }
        let mut seen = HashSet::with_capacity(points.len());
        let mut positions = Vec::with_capacity(points.len());
        for (index, &BatchPoint { col, row }) in points.iter().enumerate() {
            let number = index + 1;
            validate_position(col, row, width, height)
                .map_err(|error| format!("第 {number} 号落点 ({col}, {row}) 无效，{error}"))?;
            if !seen.insert((col, row)) {
                return Err(format!(
                    "第 {number} 号落点 ({col}, {row}) 与前面的落点重复"
                ));
            }
            positions.push((col, row));
        }
        return Ok(positions);
    }
    let columns = if horizontal.unwrap_or(false) && current {
        count
    } else {
        f64::from(count).sqrt().ceil() as i32
    };
    (0..count)
        .map(|index| {
            let x = col.checked_add((index % columns) * spacing);
            let y = row.checked_add((index / columns) * spacing);
            match (x, y) {
                (Some(x), Some(y)) => validate_position(x, y, width, height)
                    .map(|()| (x, y))
                    .map_err(|_| "按当前数量和间距排布后会超出地图边界".to_string()),
                _ => Err("按当前数量和间距排布后会超出地图边界".to_string()),
            }
        })
        .collect()
}

fn world_bounds(process: &mut ctw_memory::LiveProcess) -> Result<(i32, i32), String> {
    if process.read_only_build() == Some(ctw_memory::STEAM_27594712) {
        let dim = crate::map_dimensions(process, process.base)?;
        return Ok((dim.2, dim.3));
    }
    let (_, _, width, height, _, _) = super::resolve_map_root()?;
    let world_rva = ctw_game::read_layout::ReadLayout::for_build(process.read_only_build()).world;
    let world_address = checked_address(process.base, world_rva)?;
    let world = read_u32(process, world_address).unwrap_or(0);
    if !valid(world) {
        return Err("当前地图对象已失效".into());
    }
    if width <= 0 || height <= 0 {
        return Err("当前地图尺寸无效".into());
    }
    Ok((width, height))
}

fn entity_snapshot(entity_id: &str) -> Result<Vec<Value>, String> {
    let result = super::world_objects::scan_map_world_objects(Some(false));
    if !result.get("ok").and_then(Value::as_bool).unwrap_or(false) {
        return Err(result
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("独立对象扫描失败")
            .to_string());
    }
    let rows = result
        .get("entities")
        .and_then(Value::as_array)
        .ok_or("独立对象扫描结果无效")?;
    Ok(rows
        .iter()
        .filter(|row| {
            row.get("id")
                .and_then(Value::as_str)
                .is_some_and(|id| id.eq_ignore_ascii_case(entity_id))
        })
        .cloned()
        .collect())
}

fn find_new_entity(before: &[Value], after: &[Value], native_addr: u32) -> Option<Value> {
    let previous: HashSet<String> = before
        .iter()
        .filter_map(|entry| {
            entry
                .get("address")
                .and_then(Value::as_str)
                .and_then(|address| canonical_pointer(address).ok())
        })
        .collect();
    let added: Vec<&Value> = after
        .iter()
        .filter(|entry| {
            entry
                .get("address")
                .and_then(Value::as_str)
                .and_then(|address| canonical_pointer(address).ok())
                .is_some_and(|address| !previous.contains(&address))
        })
        .collect();
    if valid(native_addr) {
        let native_address = canonical_pointer(&format!("0x{native_addr:08x}")).ok()?;
        if let Some(exact) = added.iter().find(|entry| {
            entry
                .get("address")
                .and_then(Value::as_str)
                .and_then(|address| canonical_pointer(address).ok())
                .as_deref()
                == Some(native_address.as_str())
        }) {
            return Some((*exact).clone());
        }
    }
    (added.len() == 1).then(|| added[0].clone())
}

fn queue_spawn(
    process: &mut ctw_memory::LiveProcess,
    item: u32,
    col: i32,
    row: i32,
) -> Result<u32, String> {
    let _queue_lock = super::NATIVE_QUEUE_LOCK
        .lock()
        .map_err(|_| "游戏原生请求队列正在退出")?;
    let data = super::portal_director::ensure_update_queue_data(process)?;
    let mut submitted = false;
    let result = (|| -> Result<u32, String> {
        let request_address = checked_address(data, REQUEST)?;
        let result_address = checked_address(data, RESULT)?;
        let status_address = checked_address(data, STATUS)?;
        let item_address = checked_address(data, ITEM)?;
        let x_address = checked_address(data, X)?;
        let y_address = checked_address(data, Y)?;
        if read_u32(process, request_address) != Some(0) {
            return Err("上一条特殊实体生成请求仍在等待处理".into());
        }
        let original_fields = write_u32_fields_transactional(
            process,
            &[
                (result_address, 0, "生成结果字段"),
                (status_address, 0, "生成状态字段"),
                (item_address, item, "生成物品字段"),
                (x_address, col as u32, "生成横坐标字段"),
                (y_address, row as u32, "生成纵坐标字段"),
            ],
        )?;
        if write_u32(process, request_address, 1).is_err()
            || read_u32(process, request_address) != Some(1)
        {
            let request_cleared = write_u32(process, request_address, 0).is_ok()
                && read_u32(process, request_address) == Some(0);
            if !request_cleared {
                super::portal_director::mark_native_queue_uncertain(process, data)?;
                return Err("特殊实体生成请求提交结果不确定，队列已标记为不确定".into());
            }
            if !restore_u32_fields(process, &original_fields) {
                return Err("特殊实体生成请求提交失败，且请求字段回滚未确认".into());
            }
            return Err("特殊实体生成请求提交失败，未确认已发布".into());
        }
        submitted = true;
        let deadline = Instant::now() + Duration::from_millis(2500);
        while Instant::now() < deadline {
            if read_u32(process, status_address).unwrap_or(0) == 1 {
                submitted = false;
                return Ok(read_u32(process, result_address).unwrap_or(0));
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        super::portal_director::mark_native_queue_uncertain(process, data)?;
        submitted = false;
        Err("游戏未确认特殊实体生成请求".into())
    })();
    match result {
        Ok(value) => Ok(value),
        Err(error) if submitted => {
            let _ = super::portal_director::mark_native_queue_uncertain(process, data);
            Err(format!("{error}；请求可能已提交，暂不可安全重试"))
        }
        Err(error) => Err(error),
    }
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn spawn_special_entity(
    entity_id: String,
    col: i32,
    row: i32,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
    expected_signature: Option<String>,
) -> serde_json::Value {
    if expected_pid.is_none() || expected_world_session.is_none() {
        return json!({"ok": false, "error": "缺少当前进程或本局会话，请刷新地图后再试"});
    }
    spawn_checked_with_contract(
        entity_id,
        col,
        row,
        None,
        expected_pid,
        expected_world_session.as_deref(),
        expected_signature.as_deref(),
        None,
    )
}

pub(super) fn spawn_checked(
    entity_id: String,
    col: i32,
    row: i32,
    expected: Option<&super::object_review::Scene>,
) -> Value {
    spawn_checked_with_contract(entity_id, col, row, expected, None, None, None, None)
}

pub(super) fn spawn_checked_with_session(
    entity_id: String,
    col: i32,
    row: i32,
    expected: Option<&super::object_review::Scene>,
    expected_pid: Option<u32>,
    expected_world_session: Option<&str>,
) -> Value {
    spawn_checked_with_contract(
        entity_id,
        col,
        row,
        expected,
        expected_pid,
        expected_world_session,
        None,
        None,
    )
}

fn spawn_checked_with_contract(
    entity_id: String,
    col: i32,
    row: i32,
    expected: Option<&super::object_review::Scene>,
    expected_pid: Option<u32>,
    expected_world_session: Option<&str>,
    expected_map_signature: Option<&str>,
    expected_state: Option<&BTreeMap<String, EntityIdentity>>,
) -> Value {
    let Ok(_lock) = ENTITY_LOCK.try_lock() else {
        return json!({"ok":false,"error":"有对象操作正在进行，请等待结果","retry_safe":false});
    };
    let result = (|| -> Result<serde_json::Value, String> {
        let entity_id = allowed(entity_id.trim().to_ascii_lowercase().as_str())?.to_string();
        let mut process = ctw_memory::LiveProcess::attach(super::GAME_EXE)
            .map_err(|error| format!("连接游戏失败：{error}"))?;
        if !ctw_memory::supports_steam_write(process.read_only_build()) {
            return Err("当前游戏版本仅支持读取，不能生成特殊实体".into());
        }
        if super::map_write_guard("地图编辑已关闭").is_some() {
            return Err("地图编辑已关闭".into());
        }
        let baseline = world_snapshot(&mut process)?;
        if expected_pid.is_some() && expected_pid != Some(baseline.runtime.pid) {
            return Err("游戏进程已变化，请刷新地图和实体目录".into());
        }
        if expected_world_session.is_some()
            && expected_world_session != Some(baseline.runtime.world_session.as_str())
        {
            return Err("当前世界已变化，请刷新地图和实体目录".into());
        }
        if expected_map_signature.is_some()
            && expected_map_signature != Some(baseline.runtime.signature.as_str())
        {
            return Err("当前地图签名已变化，请刷新地图和实体目录".into());
        }
        if let Some(expected_state) = expected_state {
            if identity_map(&baseline.rows)? != *expected_state {
                return Err("复制期间对象列表已变化，请刷新后再试".into());
            }
        }
        if process.read_only_build() == Some(ctw_memory::STEAM_27594712) {
            if expected_pid.is_none()
                || expected_world_session.is_none()
                || (expected.is_none() && expected_map_signature.is_none())
            {
                return Err("缺少本次放置的世界标识，请刷新地图".into());
            }
            if let Some(scene) = expected {
                scene.unchanged(&super::object_review::Scene::read(&mut process, None)?)?;
            }
            return current::place(&mut process, &baseline, &entity_id, col, row);
        }
        let (width, height) = world_bounds(&mut process)?;
        validate_position(col, row, width, height)?;
        if process.read_only_build() == Some(ctw_memory::STEAM_27501645) {
            validate_current_special_cell(&mut process, col, row)?;
        }
        let item = resolve_item(&mut process, &entity_id)?;
        if let Some(scene) = expected {
            scene.unchanged(&super::object_review::Scene::read(&mut process, None)?)?;
        }
        if process.read_only_build() == Some(ctw_memory::STEAM_27501645) {
            return Err("此历史版本未匹配直接创建入口".into());
        }
        ensure_special_queue_consumer()?;
        let address = match queue_spawn(&mut process, item, col, row) {
            Ok(address) => address,
            Err(error) if error.contains("游戏未确认") || error.contains("入口未能确认恢复") =>
            {
                return Ok(json!({"ok": false, "submitted": true, "retry_safe": false,
                    "error": format!("{error}；请先核对对象和控制器状态，勿直接重复提交")}));
            }
            Err(error) => return Err(error),
        };
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut last_verification_error = None;
        while Instant::now() < deadline {
            if let Ok(after) = world_snapshot(&mut process) {
                match validate_copy_transition(&baseline, &after, &entity_id, col, row, address) {
                    Ok((entity, _identity)) => {
                        return Ok(json!({"ok": true, "created": true, "state": "verified",
                            "runtime": runtime_json(&baseline.runtime),
                            "pid": baseline.runtime.pid,
                            "signature": baseline.runtime.signature,
                            "world_session": baseline.runtime.world_session,
                            "entity_id": entity_id, "col": col, "row": row, "entity": entity}));
                    }
                    Err(error) => last_verification_error = Some(error),
                }
            }
            std::thread::sleep(Duration::from_millis(60));
        }
        Ok(
            json!({"ok": false, "created": false, "submitted": true, "retry_safe": false,
            "native_address": format!("0x{address:08x}"),
            "error": last_verification_error.unwrap_or_else(||
                "原生调用已返回，但未在独立对象数组中确认新增对象，请先刷新地图核对".into())}),
        )
    })();
    result.unwrap_or_else(|error| json!({"ok": false, "retry_safe": true, "error": error}))
}

fn batch_interruption(completed: usize, (col, row): (i32, i32), failure: &Value) -> (String, bool) {
    let reason = failure
        .get("error")
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .unwrap_or("未返回具体失败原因");
    let retry_safe = failure.get("retry_safe").and_then(Value::as_bool) == Some(true)
        && failure.get("submitted").and_then(Value::as_bool) != Some(true)
        && failure.get("created").and_then(Value::as_bool) != Some(true);
    let number = completed + 1;
    let message = format!(
        "批量生成在第 {number} 号落点中断（请求坐标 col={col}, row={row}），{reason}。已完成 {completed} 个，请先核对已创建的对象"
    );
    (message, batch_retry_safe(completed, retry_safe))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn spawn_special_entity_batch(
    entity_id: String,
    col: i32,
    row: i32,
    count: i32,
    spacing: i32,
    horizontal: Option<bool>,
    expected_signature: Option<String>,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
    points: Option<Vec<BatchPoint>>,
) -> serde_json::Value {
    if expected_pid.is_none() || expected_world_session.is_none() {
        return json!({"ok": false, "error": "缺少当前进程或本局会话，请刷新地图后再试"});
    }
    let mut process = match ctw_memory::LiveProcess::attach(super::GAME_EXE) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": format!("连接游戏失败：{error}")}),
    };
    if !ctw_memory::supports_steam_write(process.read_only_build()) {
        return json!({"ok": false, "error": "当前游戏版本仅支持读取，不能生成特殊实体"});
    }
    if super::map_write_guard("地图编辑已关闭").is_some() {
        return json!({"ok": false, "error": "地图编辑已关闭"});
    }
    let baseline = match world_snapshot(&mut process) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    if expected_pid != Some(baseline.runtime.pid) {
        return json!({"ok": false, "error": "游戏进程已变化，请刷新地图和实体目录"});
    }
    if expected_world_session.as_deref() != Some(baseline.runtime.world_session.as_str()) {
        return json!({"ok": false, "error": "当前世界已变化，请刷新地图和实体目录"});
    }
    let (width, height) = match world_bounds(&mut process) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    let current = process.read_only_build() == Some(ctw_memory::STEAM_27594712);
    if current && expected_signature.as_deref() != Some(baseline.runtime.signature.as_str()) {
        return json!({"ok":false,"error":"地图已切换，请重新选择落点","created_count":0});
    }
    let positions = match batch_positions(
        &entity_id,
        (col, row),
        count,
        spacing,
        (width, height),
        horizontal,
        points.as_deref(),
        current,
    ) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error, "created_count": 0}),
    };
    if process.read_only_build() == Some(ctw_memory::STEAM_27594712) {
        if let Err(error) =
            current::preflight_batch(&mut process, &baseline, &entity_id, &positions)
        {
            return json!({"ok":false,"error":error,"created_count":0,"retry_safe":true});
        }
    }
    if process.read_only_build() != Some(ctw_memory::STEAM_27594712) {
        if let Err(error) = resolve_item(&mut process, &entity_id) {
            return json!({"ok":false,"error":error});
        }
    }
    let expected_pid = baseline.runtime.pid;
    let expected_world_session = baseline.runtime.world_session.clone();
    let expected_map_signature = baseline.runtime.signature.clone();
    let mut expected_state = match identity_map(&baseline.rows) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    drop(process);
    let mut created = Vec::new();
    let mut failures = Vec::new();
    for &(target_col, target_row) in &positions {
        let result = spawn_checked_with_contract(
            entity_id.clone(),
            target_col,
            target_row,
            None,
            Some(expected_pid),
            Some(expected_world_session.as_str()),
            Some(expected_map_signature.as_str()),
            Some(&expected_state),
        );
        if !result
            .get("ok")
            .and_then(|value| value.as_bool())
            .unwrap_or(false)
        {
            failures.push(result);
            break;
        }
        let Some(entity) = result.get("entity") else {
            failures.push(json!({"ok": false, "retry_safe": false,
                "error": "生成结果缺少对象身份"}));
            break;
        };
        if let Err(error) = update_spawn_state(&mut expected_state, entity) {
            failures.push(json!({"ok": false, "retry_safe": false, "error": error}));
            break;
        }
        created.push(result);
    }
    // 首次失败即停止，已确认的数量正好是失败点在原始点列中的下标。
    let (error, retry_safe) = match failures.first() {
        Some(failure) => batch_interruption(created.len(), positions[created.len()], failure),
        None => (String::new(), false),
    };
    json!({"ok": failures.is_empty(), "pid": expected_pid, "world_session": expected_world_session,
        "signature": expected_map_signature,
        "created": created, "failures": failures, "retry_safe": retry_safe,
        "count": created.len(), "created_count": created.len(), "requested_count": count,
        "error": error})
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn spawn_special_entities(
    entities: Vec<EntityPlacement>,
    expected_pid: Option<u32>,
    expected_signature: Option<String>,
    expected_world_session: Option<String>,
) -> serde_json::Value {
    if entities.is_empty() {
        return json!({"ok": true, "state": "empty", "created_count": 0, "created": []});
    }
    if entities.len() > 32 {
        return json!({"ok": false, "error": "一次复制最多包含 32 个特殊实体"});
    }
    let mut process = match ctw_memory::LiveProcess::attach(super::GAME_EXE) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": format!("连接游戏失败：{error}")}),
    };
    if !ctw_memory::supports_steam_write(process.read_only_build()) {
        return json!({"ok": false, "error": "当前游戏版本仅支持读取，不能生成特殊实体"});
    }
    if super::map_write_guard("地图编辑已关闭").is_some() {
        return json!({"ok": false, "error": "地图编辑已关闭"});
    }
    let baseline = match world_snapshot(&mut process) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    if process.read_only_build() == Some(ctw_memory::STEAM_27594712)
        && (expected_pid != Some(baseline.runtime.pid)
            || expected_signature.as_deref() != Some(baseline.runtime.signature.as_str())
            || expected_world_session.as_deref() != Some(baseline.runtime.world_session.as_str()))
    {
        return json!({"ok":false,"error":"复制目标所属世界已切换，请刷新地图","created_count":0});
    }
    let expected_pid = baseline.runtime.pid;
    let expected_world_session = baseline.runtime.world_session.clone();
    let expected_map_signature = baseline.runtime.signature.clone();
    let mut expected_state = match identity_map(&baseline.rows) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    let (width, height) = match world_bounds(&mut process) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    if process.read_only_build() == Some(ctw_memory::STEAM_27594712) {
        // Validate all positions first. Interactive copies also bind the source serial.
        if let Err(error) = current::preflight_placements(&mut process, &baseline, &entities) {
            return json!({"ok":false,"error":error,"created_count":0,"retry_safe":true});
        }
    } else {
        for placement in &entities {
            let id = match allowed(placement.id.trim()) {
                Ok(value) => value,
                Err(error) => return json!({"ok": false, "error": error}),
            };
            if let Err(error) = validate_position(placement.col, placement.row, width, height) {
                return json!({"ok": false, "error": error});
            }
            if let Err(error) = resolve_item(&mut process, id) {
                return json!({"ok": false, "error": error});
            }
        }
    }
    drop(process);
    let requested_count = entities.len();
    let mut created = Vec::new();
    for placement in entities {
        let result = spawn_checked_with_contract(
            placement.id,
            placement.col,
            placement.row,
            None,
            Some(expected_pid),
            Some(expected_world_session.as_str()),
            Some(expected_map_signature.as_str()),
            Some(&expected_state),
        );
        if !result.get("ok").and_then(Value::as_bool).unwrap_or(false) {
            let failed_retry_safe = result
                .get("retry_safe")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let retry_safe = batch_retry_safe(created.len(), failed_retry_safe);
            return json!({"ok": false, "state": "failed", "created_count": created.len(),
                "requested_count": requested_count, "created": created, "failed": [result],
                "retry_safe": retry_safe, "error": "实体复制中断，请核对已创建的对象"});
        }
        let Some(entity) = result.get("entity") else {
            return json!({"ok": false, "state": "failed", "created_count": created.len(),
                "requested_count": requested_count, "created": created, "failed": [result],
                "retry_safe": false, "error": "复制结果缺少对象身份，请刷新后核对"});
        };
        if let Err(error) = update_spawn_state(&mut expected_state, entity) {
            return json!({"ok": false, "state": "failed", "created_count": created.len(),
                "requested_count": requested_count, "created": created, "failed": [{"ok": false, "error": error}],
                "retry_safe": false, "error": "复制结果身份异常，请刷新后核对"});
        }
        created.push(entity.clone());
    }
    json!({"ok": true, "state": "verified", "pid": expected_pid,
        "world_session": expected_world_session, "signature": expected_map_signature,
        "created_count": created.len(),
        "requested_count": requested_count, "created": created, "failed": []})
}

#[derive(serde::Deserialize)]
pub(super) struct EntityPlacement {
    id: String,
    col: i32,
    row: i32,
}

#[cfg(test)]
mod tests {
    use super::{batch_interruption, BatchPoint, ADD_ITEM_PREFIX};
    use super::{
        batch_positions, batch_retry_safe, build_current_special_delete_cave, canonical_pointer,
        checked_address, controller_matches_process, current_add_item_abi_rejection,
        ensure_special_queue_consumer, entity_identity, find_new_entity, find_unique_prefix,
        identity_map, inspect_current_add_item_abi, parse_target_addresses,
        retry_safe_after_failure, spawn_special_entities, update_spawn_state,
        validate_copy_transition, validate_position, validate_removal_progress,
        validate_spawn_state, CurrentAddItemAbi, CurrentSpecialController, EntityIdentity,
        EntityPlacement, RuntimeIdentity, WorldSnapshot, CURRENT_ADD_ITEM_BODY_SIGNATURE,
        CURRENT_ADD_ITEM_RETURN_SIGNATURE, CURRENT_ITEM_KILL_VTABLE_OFFSET,
    };
    use serde_json::json;

    fn entity(address: &str, id: &str, col: i64, row: i64) -> serde_json::Value {
        json!({
            "address": address,
            "id": id,
            "col": col,
            "row": row,
            "vtable": "0x00110000"
        })
    }

    fn snapshot(rows: Vec<serde_json::Value>, world_session: &str) -> WorldSnapshot {
        WorldSnapshot {
            runtime: RuntimeIdentity {
                pid: 77,
                signature: "map-a".into(),
                world_session: world_session.into(),
            },
            rows,
        }
    }

    #[test]
    fn batch_respects_entity_restrictions_and_validates_every_position() {
        let legacy = |id: &str, start, count, spacing, bounds, horizontal| {
            batch_positions(id, start, count, spacing, bounds, horizontal, None, true)
        };
        for id in ["home", "PORTAL", "pyramid_spawner", "unsupported_id"] {
            assert!(legacy(id, (0, 0), 2, 1, (100, 100), None).is_err());
        }
        assert_eq!(
            legacy("dragon_egg", (3, 4), 4, 2, (10, 10), None).unwrap(),
            vec![(3, 4), (5, 4), (3, 6), (5, 6)]
        );
        assert!(legacy("dragon_egg", (9, 4), 2, 2, (10, 10), Some(false)).is_err());
        assert!(legacy("dragon_egg", (i32::MAX, 0), 2, 2, (i32::MAX, 10), None).is_err());
        assert!(legacy("dragon_egg", (0, 0), 17, 1, (100, 100), None).is_err());
        assert!(legacy("dragon_egg", (0, 0), 1, 1, (0, 100), None).is_err());
        assert!(legacy("dragon_egg", (0, 0), 1, 1, (100, 0), None).is_err());
        assert_eq!(
            legacy("scroll_chest", (3, 4), 4, 2, (10, 10), Some(true)).unwrap(),
            vec![(3, 4), (5, 4), (7, 4), (9, 4)]
        );
        assert!(legacy("dragon_egg", (4, 4), 4, 2, (10, 10), Some(true)).is_err());
        let older = batch_positions(
            "dragon_egg",
            (3, 4),
            4,
            2,
            (10, 10),
            Some(true),
            None,
            false,
        );
        assert_eq!(older.unwrap(), vec![(3, 4), (5, 4), (3, 6), (5, 6)]);
    }

    #[test]
    fn explicit_batch_preserves_discrete_vertical_and_unsorted_points() {
        for (spacing, expected) in [
            (1, vec![(19, 19), (0, 0), (3, 8), (1, 17)]),
            (3, vec![(7, 2), (7, 5), (7, 8), (7, 11)]),
            (12, vec![(18, 14), (6, 2), (18, 2), (6, 14)]),
            (1, (0..16).rev().map(|col| (col, 9)).collect()),
        ] {
            let points: Vec<_> = expected
                .iter()
                .map(|&(col, row)| BatchPoint { col, row })
                .collect();
            let actual = batch_positions(
                "dragon_egg",
                expected[0],
                points.len() as i32,
                spacing,
                (20, 20),
                None,
                Some(&points),
                true,
            );
            assert_eq!(actual.unwrap(), expected);
        }
    }

    #[test]
    fn explicit_batch_rejects_invalid_requests_without_falling_back() {
        let resolve = |points: &[BatchPoint], count, spacing, horizontal, current| {
            batch_positions(
                "dragon_egg",
                (1, 2),
                count,
                spacing,
                (20, 20),
                horizontal,
                Some(points),
                current,
            )
        };
        let points: Vec<_> = (1..=17).map(|col| BatchPoint { col, row: 2 }).collect();
        let one = &points[..1];
        assert_eq!(resolve(one, 1, 1, None, true).unwrap(), vec![(1, 2)]);
        for flag in [false, true] {
            assert!(resolve(one, 1, 1, Some(flag), true).is_err());
        }
        assert!(resolve(one, 1, 1, None, false).is_err());
        assert!(resolve(&[], 0, 1, None, true).is_err());
        assert!(resolve(&[], 1, 1, None, true).is_err());
        assert!(resolve(&points[1..2], 1, 1, None, true).is_err());
        assert!(resolve(&[BatchPoint { col: 1, row: 3 }], 1, 1, None, true).is_err());
        assert!(resolve(one, 2, 1, None, true).is_err());
        assert!(resolve(&points[..2], 1, 1, None, true).is_err());
        assert!(resolve(&points, 17, 1, None, true).is_err());
        assert!(resolve(&points, 16, 1, None, true).is_err());
        for spacing in [0, 13] {
            assert!(resolve(one, 1, spacing, None, true).is_err());
        }
        for (col, row) in [(-1, 2), (1, -1), (20, 2), (1, 20), (1, 2)] {
            let invalid = [
                BatchPoint { col: 1, row: 2 },
                BatchPoint { col: 3, row: 4 },
                BatchPoint { col, row },
            ];
            let error = resolve(&invalid, 3, 1, None, true).unwrap_err();
            assert!(error.contains("第 3 号") && error.contains(&format!("({col}, {row})")));
        }
        for id in ["home", "PORTAL", "pyramid_spawner", "unsupported_id"] {
            assert!(batch_positions(id, (1, 2), 1, 1, (20, 20), None, Some(one), true).is_err());
        }
    }

    #[test]
    fn batch_points_require_only_named_i32_coordinates() {
        let point: BatchPoint = serde_json::from_value(json!({"row": 2, "col": 1})).unwrap();
        assert_eq!((point.col, point.row), (1, 2));
        for invalid in [
            json!({"col": 1, "row": 2, "extra": 3}),
            json!({"col": 1}),
            json!({"row": 2}),
            json!({"col": "1", "row": 2}),
            json!({"col": 1, "row": 2.5}),
            json!({"col": true, "row": 2}),
            json!({"col": 1, "row": 2147483648_i64}),
            json!([1, 2]),
            json!(null),
        ] {
            assert!(serde_json::from_value::<Vec<BatchPoint>>(json!([invalid])).is_err());
        }
    }

    #[test]
    fn batch_interruption_reports_requested_point_and_preserves_retry_limits() {
        let failure = json!({"error": "对象列表已变化", "retry_safe": true});
        let (message, retry_safe) = batch_interruption(2, (17, 4), &failure);
        for detail in ["第 3 号", "col=17, row=4", "对象列表已变化", "已完成 2 个"] {
            assert!(message.contains(detail));
        }
        assert!(!retry_safe);
        assert!(batch_interruption(0, (1, 2), &failure).1);
        for failure in [
            json!({"retry_safe": false}),
            json!({"retry_safe": true, "submitted": true}),
            json!({"retry_safe": true, "created": true}),
            json!({}),
        ] {
            assert!(!batch_interruption(0, (1, 2), &failure).1);
        }
    }

    #[test]
    fn positions_and_runtime_addresses_reject_invalid_boundaries() {
        assert!(validate_position(0, 0, 10, 10).is_ok());
        assert!(validate_position(-1, 0, 10, 10).is_err());
        assert!(validate_position(0, -1, 10, 10).is_err());
        assert!(validate_position(10, 0, 10, 10).is_err());
        assert!(validate_position(0, 10, 10, 10).is_err());
        assert!(validate_position(0, 0, 0, 10).is_err());
        assert!(checked_address(0x0010_0000, 0x100).is_ok());
        assert!(checked_address(u32::MAX, 1).is_err());
    }

    #[test]
    fn canonical_identity_rejects_empty_values_and_normalizes_type() {
        assert_eq!(canonical_pointer(" 0X00100A0B ").unwrap(), "0x00100a0b");
        assert!(canonical_pointer("0x").is_err());
        assert!(canonical_pointer(" ").is_err());
        let normalized = entity_identity(&entity("0x00100000", " Dragon_Egg ", 2, 3)).unwrap();
        assert_eq!(normalized.id, "dragon_egg");
        assert!(entity_identity(&entity("0x00100000", "   ", 2, 3)).is_err());
    }

    #[test]
    fn creation_requires_new_object_and_disambiguates_using_native_result() {
        let before = vec![json!({"address": "0x00100000"})];
        assert!(find_new_entity(&before, &before, 0).is_none());
        let after = vec![
            before[0].clone(),
            json!({"address": "0x00100100"}),
            json!({"address": "0x00100200"}),
        ];
        assert!(find_new_entity(&before, &after, 0).is_none());
        assert_eq!(
            find_new_entity(&before, &after, 0x00100200).unwrap()["address"],
            "0x00100200"
        );
        assert_eq!(
            find_new_entity(&before, &after[..2], 0).unwrap()["address"],
            "0x00100100"
        );
        let mixed_case = vec![json!({"address": "0x00100A0B"})];
        let mixed_after = vec![mixed_case[0].clone(), json!({"address": "0x00100a1c"})];
        assert_eq!(
            find_new_entity(&mixed_case, &mixed_after, 0x00100A1C).unwrap()["address"],
            "0x00100a1c"
        );
    }

    #[test]
    fn copied_entities_accept_the_original_list_contract() {
        let entries: Vec<EntityPlacement> = serde_json::from_value(json!([
            {"id": "dragon_egg", "col": 10, "row": 20},
            {"id": "shop", "col": 12, "row": 20}
        ]))
        .unwrap();
        assert_eq!(entries[0].id, "dragon_egg");
        assert_eq!((entries[1].col, entries[1].row), (12, 20));
        let empty = spawn_special_entities(Vec::new(), None, None, None);
        assert_eq!(empty["ok"], true);
        assert_eq!(empty["created_count"], 0);
    }

    #[test]
    fn batch_transition_requires_exact_previous_objects_and_one_matching_addition() {
        let before = snapshot(vec![entity("0x00100000", "dragon_egg", 3, 4)], "world-a");
        let after = snapshot(
            vec![
                entity("0x00100000", "dragon_egg", 3, 4),
                entity("0x00100100", "dragon_egg", 5, 4),
            ],
            "world-a",
        );
        let (created, identity) =
            validate_copy_transition(&before, &after, "dragon_egg", 5, 4, 0x00100100).unwrap();
        assert_eq!(created["address"], "0x00100100");
        assert_eq!(identity.col, 5);

        let mut changed = after.clone();
        changed.rows[0]["row"] = json!(9);
        assert!(validate_copy_transition(&before, &changed, "dragon_egg", 5, 4, 0).is_err());

        let extra = snapshot(
            vec![
                entity("0x00100000", "dragon_egg", 3, 4),
                entity("0x00100100", "dragon_egg", 5, 4),
                entity("0x00100200", "dragon_egg", 3, 6),
            ],
            "world-a",
        );
        assert!(validate_copy_transition(&before, &extra, "dragon_egg", 5, 4, 0).is_err());
    }

    #[test]
    fn batch_state_rejects_unapproved_objects_or_world_changes() {
        let before = snapshot(vec![entity("0x00100000", "dragon_egg", 3, 4)], "world-a");
        let created = EntityIdentity {
            address: "0x00100100".into(),
            id: "dragon_egg".into(),
            col: 5,
            row: 4,
            vtable: Some("0x00110000".into()),
            serial: None,
        };
        let after = snapshot(
            vec![
                entity("0x00100000", "dragon_egg", 3, 4),
                entity("0x00100100", "dragon_egg", 5, 4),
            ],
            "world-a",
        );
        validate_spawn_state(&before, &after, &[created.clone()]).unwrap();
        assert!(validate_spawn_state(&before, &after, &[]).is_err());
        let other_world = snapshot(after.rows.clone(), "world-b");
        assert!(validate_spawn_state(&before, &other_world, &[created]).is_err());

        let mut state = identity_map(&before.rows).unwrap();
        update_spawn_state(&mut state, &after.rows[1]).unwrap();
        assert!(update_spawn_state(&mut state, &after.rows[1]).is_err());
    }

    #[test]
    fn deletion_progress_allows_only_the_declared_removals() {
        let before = snapshot(
            vec![
                entity("0x00100000", "dragon_egg", 3, 4),
                entity("0x00100100", "shop", 5, 4),
            ],
            "world-a",
        );
        let removed = ["0x00100000".to_string()].into_iter().collect();
        let after = snapshot(vec![entity("0x00100100", "shop", 5, 4)], "world-a");
        validate_removal_progress(&before, &after, &removed).unwrap();

        let mut changed = after.clone();
        changed.rows[0]["col"] = json!(8);
        assert!(validate_removal_progress(&before, &changed, &removed).is_err());
        let with_new = snapshot(
            vec![
                entity("0x00100100", "shop", 5, 4),
                entity("0x00100200", "shop", 8, 4),
            ],
            "world-a",
        );
        assert!(validate_removal_progress(&before, &with_new, &removed).is_err());
        let other_world = snapshot(after.rows, "world-b");
        assert!(validate_removal_progress(&before, &other_world, &removed).is_err());
    }

    #[test]
    fn deletion_targets_are_canonical_unique_valid_pointers() {
        let targets = parse_target_addresses(&["0X00100000".into(), "0x00100100".into()]).unwrap();
        assert_eq!(targets, vec![0x00100000, 0x00100100]);
        assert!(parse_target_addresses(&["0x00100000".into(), "00100000".into()]).is_err());
        assert!(parse_target_addresses(&["not-an-address".into()]).is_err());
        assert!(parse_target_addresses(&[]).is_err());
    }

    #[test]
    fn retry_safety_requires_no_prior_creation_or_submission() {
        assert!(batch_retry_safe(0, true));
        assert!(!batch_retry_safe(1, true));
        assert!(!batch_retry_safe(0, false));
        assert!(retry_safe_after_failure(0, false));
        assert!(!retry_safe_after_failure(1, false));
        assert!(!retry_safe_after_failure(0, true));
    }

    #[test]
    #[ignore = "需要当前 Steam 世界，使用显式环境变量执行一次生成与删除往返"]
    fn current_steam_special_spawn_and_delete_round_trip() {
        if std::env::var("CTW_SPECIAL_LIVE").as_deref() != Ok("1") {
            return;
        }
        let enabled = crate::set_map_write_enabled(true);
        assert_eq!(enabled["ok"], true, "地图编辑开关未能打开：{enabled}");
        // 27501645 requires the map cell's native placement flag (bit 1) to
        // be set. Select a legal cell from the current world instead of
        // carrying a coordinate across reloads.
        let (col, row) = super::live_special_spawn_position();
        let spawned = super::spawn_checked("dragon_egg".into(), col, row, None);
        let address = spawned["entity"]["address"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_default();
        if spawned["ok"] != true || address.is_empty() {
            let _ = crate::set_map_write_enabled(false);
            panic!("特殊对象生成未确认：{spawned}");
        }
        let deleted = super::delete_checked(vec![vec![col, row]], Some(vec![address]), None);
        let _ = crate::set_map_write_enabled(false);
        assert_eq!(deleted["ok"], true, "特殊对象删除未确认：{deleted}");
    }

    #[test]
    fn current_add_item_anchor_requires_one_unique_function_prefix() {
        let mut bytes = vec![0x90; 0x46];
        bytes[0x30..0x36].copy_from_slice(ADD_ITEM_PREFIX);
        assert_eq!(find_unique_prefix(&bytes, ADD_ITEM_PREFIX), Some(0x30));
        bytes[0x10..0x16].copy_from_slice(ADD_ITEM_PREFIX);
        assert_eq!(find_unique_prefix(&bytes, ADD_ITEM_PREFIX), None);
        assert_eq!(find_unique_prefix(&[0x90, 0x91], ADD_ITEM_PREFIX), None);
    }

    #[test]
    fn current_add_item_abi_records_the_four_parameter_contract() {
        let mut function = vec![0x90; 0x300];
        function[0x2D..0x2D + CURRENT_ADD_ITEM_BODY_SIGNATURE.len()]
            .copy_from_slice(CURRENT_ADD_ITEM_BODY_SIGNATURE);
        function[0x250..0x250 + CURRENT_ADD_ITEM_RETURN_SIGNATURE.len()]
            .copy_from_slice(CURRENT_ADD_ITEM_RETURN_SIGNATURE);
        let abi = inspect_current_add_item_abi(&function).unwrap();
        assert_eq!(
            abi,
            CurrentAddItemAbi {
                stack_cleanup: 16,
                uses_world_reference_slot: false,
            }
        );
        assert!(current_add_item_abi_rejection(abi).contains("四个参数"));
    }

    #[test]
    fn legacy_delete_retains_the_reserved_update_slot() {
        let original = [0xe8, 0x11, 0x22, 0x33, 0x44];
        let code =
            build_current_special_delete_cave(0x1000_0000, 0x1000_0200, 0x1400_0000, &original)
                .unwrap();
        assert_eq!(&code[..2], &[0x9C, 0x60]);
        assert!(code.windows(2).any(|window| window == [0x61, 0x9D]));
        assert_eq!(
            code.windows(original.len())
                .filter(|window| *window == original.as_slice())
                .count(),
            1
        );
    }

    #[test]
    fn current_delete_cave_calls_kill_through_the_target_vtable() {
        let original = vec![0xE8, 0x11, 0x22, 0x33, 0x44];
        let generated =
            build_current_special_delete_cave(0x1000_0000, 0x1000_0200, 0x1400_0000, &original)
                .unwrap();
        assert!(generated
            .windows(3)
            .any(|window| { window == [0xFF, 0x50, CURRENT_ITEM_KILL_VTABLE_OFFSET as u8] }));
        assert!(generated
            .windows(4)
            .any(|window| window == [0x85, 0xC0, 0x0F, 0x84]));
    }

    #[test]
    fn stale_special_controller_never_belongs_to_a_new_process() {
        let controller = CurrentSpecialController {
            pid: 77,
            base: 0x0040_0000,
            cave: 0x0050_0000,
            data: 0x0050_0200,
            site: 0x0090_0000,
            original: vec![0x55, 0x8B, 0xEC],
        };
        assert!(controller_matches_process(&controller, 77, 0x0040_0000));
        assert!(!controller_matches_process(&controller, 78, 0x0040_0000));
        assert!(!controller_matches_process(&controller, 77, 0x0050_0000));
    }

    #[test]
    fn special_queue_stays_fail_closed_until_a_game_thread_consumer_exists() {
        let error = ensure_special_queue_consumer().unwrap_err();
        assert!(error.contains("没有特殊对象请求分支"));
    }
}

fn object_candidates(
    process: &mut ctw_memory::LiveProcess,
    entity_id: &str,
) -> Result<Vec<u32>, String> {
    let world_rva = ctw_game::read_layout::ReadLayout::for_build(process.read_only_build()).world;
    let world_address = checked_address(process.base, world_rva)?;
    let world = read_u32(process, world_address).unwrap_or(0);
    if !valid(world) {
        return Err("当前地图对象不可读".into());
    }
    let begin_address = checked_address(world, WORLD_OBJECTS_BEGIN)?;
    let end_address = checked_address(world, WORLD_OBJECTS_END)?;
    let begin = read_u32(process, begin_address).unwrap_or(0);
    let end = read_u32(process, end_address).unwrap_or(0);
    let span = end
        .checked_sub(begin)
        .filter(|value| valid(begin) && valid(end) && *value % 4 == 0 && *value <= 80_000)
        .ok_or("世界对象向量范围无效")?;
    let mut result = Vec::new();
    let mut seen = BTreeSet::new();
    for offset in (0..span).step_by(4) {
        let slot_address = checked_address(begin, offset)?;
        let object = read_u32(process, slot_address).unwrap_or(0);
        if !valid(object) {
            continue;
        }
        if !seen.insert(object) {
            return Err("世界对象向量含重复实例地址".into());
        }
        let vtable_address = checked_address(object, OBJECT_VTABLE)?;
        if read_u32(process, vtable_address).is_none() {
            continue;
        }
        let item_address = checked_address(object, OBJECT_ITEM)?;
        let item = read_u32(process, item_address).unwrap_or(0);
        if valid(item)
            && (entity_id.is_empty()
                || native_string(process, checked_address(item, ITEM_NAME)?)
                    .is_some_and(|name| name.eq_ignore_ascii_case(entity_id)))
        {
            result.push(object);
        }
    }
    Ok(result)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn delete_special_entities_in_cells(
    cells: Vec<Vec<i32>>,
    target_addresses: Option<Vec<String>>,
) -> serde_json::Value {
    delete_checked(cells, target_addresses, None)
}

pub(super) fn delete_checked(
    cells: Vec<Vec<i32>>,
    target_addresses: Option<Vec<String>>,
    expected: Option<&super::object_review::Scene>,
) -> Value {
    if let Some(error) = super::map_write_guard("请先开启地图编辑") {
        return error;
    }
    let Ok(_lock) = ENTITY_LOCK.lock() else {
        return json!({"ok": false, "error": "特殊实体操作正在退出"});
    };
    let mut requested_count = 0usize;
    let mut removed = 0usize;
    let mut submitted = false;
    let result = (|| -> Result<serde_json::Value, String> {
        if cells.is_empty() {
            return Err("请提供至少一个选区格".into());
        }
        let mut process = ctw_memory::LiveProcess::attach(super::GAME_EXE)
            .map_err(|error| format!("连接游戏失败：{error}"))?;
        let wanted = target_addresses.unwrap_or_default();
        let targets = parse_target_addresses(&wanted)?;
        requested_count = targets.len();
        if !ctw_memory::supports_steam_write(process.read_only_build()) {
            return Err("当前版本只读".into());
        }
        if process.read_only_build() == Some(ctw_memory::STEAM_27594712) {
            let scene = expected.ok_or("请先选中具体对象并预览移除结果")?;
            return current::remove(&mut process, scene, &cells, &targets);
        }
        ensure_special_queue_consumer()?;
        let baseline = world_snapshot(&mut process)?;
        let baseline_map = identity_map(&baseline.rows)?;
        for target in &targets {
            target_identity(&baseline_map, *target)?;
        }
        let scene = super::object_review::Scene::read(&mut process, None)?;
        if let Some(previous) = expected {
            previous.unchanged(&scene)?;
        }
        scene.validate_removal(&cells, &targets)?;
        let mut removed_addresses = BTreeSet::new();
        for target in targets {
            if super::map_write_guard("地图编辑已关闭").is_some() {
                return Err("地图编辑已关闭".into());
            }
            let current = world_snapshot(&mut process)?;
            validate_removal_progress(&baseline, &current, &removed_addresses)?;
            let current_map = identity_map(&current.rows)?;
            let expected_identity = target_identity(&baseline_map, target)?;
            let current_identity = target_identity(&current_map, target)?;
            if current_identity != expected_identity {
                return Err("删除目标的对象身份已变化，请重新选择".into());
            }
            let item_address = checked_address(target, OBJECT_ITEM)?;
            let vtable_address = checked_address(target, OBJECT_VTABLE)?;
            let item = read_u32(&mut process, item_address).unwrap_or(0);
            let vtable = read_u32(&mut process, vtable_address).unwrap_or(0);
            if !valid(item) || !valid(vtable) {
                return Err("删除目标的原生对象信息不可读，请重新选择".into());
            }
            if let Some(expected_vtable) = expected_identity.vtable.as_deref() {
                if Some(expected_vtable)
                    != canonical_pointer(&format!("0x{vtable:08x}"))
                        .ok()
                        .as_deref()
                {
                    return Err("删除目标的虚表身份已变化，请重新选择".into());
                }
            }
            if process.read_only_build() == Some(ctw_memory::STEAM_27501645) {
                if !LEGACY_27501645_DELETE_ENABLED {
                    return Err(
                        "当前版本特殊对象删除入口仍需完成生成生命周期现场复核，已安全停用".into(),
                    );
                }
                delete_current_item(&mut process, target, item, vtable)?;
                removed += 1;
                let key = canonical_pointer(&format!("0x{target:08x}"))?;
                removed_addresses.insert(key);
                let _after = confirm_removal_settled(&mut process, &baseline, &removed_addresses)?;
                submitted = false;
                continue;
            }
            let _queue_lock = super::NATIVE_QUEUE_LOCK
                .lock()
                .map_err(|_| "游戏原生请求队列正在退出")?;
            let data = super::portal_director::ensure_update_queue_data(&mut process)?;
            let request_address = checked_address(data, DELETE_REQUEST)?;
            let target_address = checked_address(data, DELETE_TARGET)?;
            let item_queue_address = checked_address(data, DELETE_ITEM)?;
            let vtable_queue_address = checked_address(data, DELETE_VTABLE)?;
            let result_address = checked_address(data, DELETE_RESULT)?;
            let status_address = checked_address(data, DELETE_STATUS)?;
            if read_u32(&mut process, request_address) != Some(0) {
                return Err("上一条实体删除请求仍在等待处理".into());
            }
            submitted = false;
            let original_fields = write_u32_fields_transactional(
                &mut process,
                &[
                    (result_address, 0, "删除结果字段"),
                    (status_address, 0, "删除状态字段"),
                    (target_address, target, "删除目标字段"),
                    (item_queue_address, item, "删除对象字段"),
                    (vtable_queue_address, vtable, "删除类型字段"),
                ],
            )?;
            if write_u32(&mut process, request_address, 1).is_err()
                || read_u32(&mut process, request_address) != Some(1)
            {
                let request_cleared = write_u32(&mut process, request_address, 0).is_ok()
                    && read_u32(&mut process, request_address) == Some(0);
                if !request_cleared {
                    super::portal_director::mark_native_queue_uncertain(&mut process, data)?;
                    return Err("实体删除请求提交结果不确定，队列已标记为不确定".into());
                }
                if !restore_u32_fields(&mut process, &original_fields) {
                    return Err("实体删除请求提交失败，且请求字段回滚未确认".into());
                }
                return Err("实体删除请求提交失败，未确认已发布".into());
            }
            submitted = true;
            let deadline = Instant::now() + Duration::from_millis(2500);
            while Instant::now() < deadline
                && read_u32(&mut process, status_address).unwrap_or(0) != 1
            {
                std::thread::sleep(Duration::from_millis(30));
            }
            let confirmed = read_u32(&mut process, status_address) == Some(1);
            if !confirmed {
                super::portal_director::mark_native_queue_uncertain(&mut process, data)?;
                return Err("实体删除请求已提交但未确认；保留控制器，暂不可安全重试".into());
            }
            let success = read_u32(&mut process, status_address) == Some(1)
                && read_u32(&mut process, result_address) == Some(1);
            if success {
                removed += 1;
                let key = canonical_pointer(&format!("0x{target:08x}"))?;
                removed_addresses.insert(key);
                let _after = confirm_removal_settled(&mut process, &baseline, &removed_addresses)?;
                submitted = false;
            } else {
                return Err("游戏未确认实体已删除".into());
            }
        }
        Ok(json!({"ok": removed == requested_count, "removed": removed,
            "deleted_count": removed, "requested": requested_count,
            "pid": baseline.runtime.pid, "signature": baseline.runtime.signature,
            "world_session": baseline.runtime.world_session,
            "submitted": false, "retry_safe": true,
            "error": if removed == requested_count { "" } else { "部分目标已失效，未完成删除" }}))
    })();
    result.unwrap_or_else(|error| {
        json!({"ok": false, "removed": removed,
        "deleted_count": removed, "requested": requested_count, "submitted": submitted,
        "retry_safe": retry_safe_after_failure(removed, submitted), "error": error})
    })
}
