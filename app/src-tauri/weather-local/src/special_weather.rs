//! High-level special weather controllers using verified native game factory calls.
//!
//! Uses ONLY the reference project's byte-identical queue protocol (`native_call.rs`)
//! and runs strictly when the game simulation is confirmed advancing.

use crate::mem::LiveProcess;
use crate::native_call;
use crate::weather::valid_ptr;

const WORLD_SLOT_RVA: u32 = 0xEB2650;
const ITEMS_LIST_OFF: u32 = 0x4A0;
const ITEM_NAME_OFF: u32 = 0x64;

fn read_sso_string(proc: &LiveProcess, addr: u32) -> String {
    let Ok(h) = proc.read_bytes(addr, 24) else { return String::new() };
    let sz = i32::from_le_bytes(h[16..20].try_into().unwrap());
    let cap = i32::from_le_bytes(h[20..24].try_into().unwrap());
    if sz < 0 || sz > 128 || cap < sz {
        return String::new();
    }
    let p = if cap <= 15 {
        addr
    } else {
        match proc.read_u32(addr) {
            Ok(v) if valid_ptr(v) => v,
            _ => return String::new(),
        }
    };
    proc.read_bytes(p, sz as usize)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default()
}

pub fn find_item_definition(proc: &LiveProcess, item_name: &str) -> Result<u32, String> {
    let world = proc.read_u32(proc.base.wrapping_add(WORLD_SLOT_RVA))?;
    if !valid_ptr(world) {
        return Err("World 指针无效".into());
    }
    let start = proc.read_u32(world + ITEMS_LIST_OFF)?;
    let end = proc.read_u32(world + ITEMS_LIST_OFF + 4)?;
    if !valid_ptr(start) || end < start || (end - start) % 4 != 0 || (end - start) > 4096 * 4 {
        return Err("物品定义表结构异常".into());
    }
    let count = (end - start) / 4;
    let raw = proc.read_bytes(start, (count * 4) as usize)?;
    let mut found = None;
    for ch in raw.chunks_exact(4) {
        let item = u32::from_le_bytes(ch.try_into().unwrap());
        if read_sso_string(proc, item + ITEM_NAME_OFF).eq_ignore_ascii_case(item_name) {
            if found.is_some() {
                return Err(format!("物品 {item_name} 定义不唯一"));
            }
            found = Some(item);
        }
    }
    found.ok_or_else(|| format!("未找到物品定义 {item_name}（需确认当前世界已加载该物品）"))
}

/// Spawn a native tornado item directly at a specific map grid coordinate via the game's own AddItemInstance factory.
pub fn spawn_tornado_at(proc: &LiveProcess, col: i32, row: i32) -> Result<u32, String> {
    let def = find_item_definition(proc, "tornado")?;
    native_call::call_add_item(proc, def, col, row)
}

/// Move an already-spawned TornadoEntity (vtable RVA 0xC8677C) to the requested grid position
/// so it appears right in front of the player instead of a far-off default spawn point.
pub fn place_tornado_at_position(proc: &LiveProcess, obj_ptr: u32, col: i32, row: i32) -> Result<(), String> {
    if !valid_ptr(obj_ptr) {
        return Err("龙卷风对象地址无效".into());
    }
    let vt = proc.read_u32(obj_ptr)?;
    if vt.wrapping_sub(proc.base) != 0xC8677C {
        return Err(format!("对象 0x{obj_ptr:X} 不是 TornadoEntity（虚表 RVA {:#X}）", vt.wrapping_sub(proc.base)));
    }
    let trans = proc.read_u32(obj_ptr + 0x28)?;
    if !valid_ptr(trans) {
        return Err("龙卷风 Transform 指针无效".into());
    }
    let tx = col as f32 * 16.0;
    let ty = row as f32 * 16.0;
    proc.write_f32(trans + 0x1C, tx)?;
    proc.write_f32(trans + 0x20, ty)?;
    // Sync internal cached position fields observed in live TornadoEntity layout
    proc.write_f32(obj_ptr + 0x38, tx - 30.0)?;
    proc.write_f32(obj_ptr + 0x3C, ty)?;
    proc.write_f32(obj_ptr + 0x48, tx - 60.0)?;
    proc.write_f32(obj_ptr + 0x4C, ty - 10.0)?;
    Ok(())
}
