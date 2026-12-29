//! Faithful port of the reference project's proven native one-shot queue
//! (app/src-tauri/src/pets/dispatch.rs + pets.rs `finish_current_spawn`).
//!
//! Safety invariants (identical to the production queue):
//! 1. Verify exact 6-byte prefix at hook site RVA 0x45C193 and exact function prefix of target factory.
//! 2. Verify game simulation is advancing (Weather timer changes over 3 consecutive samples) BEFORE hooking.
//! 3. Build code cave with identical byte layout to reference `build()` (pushfd/pushad, cmp [req],1,
//!    checked world slot equality, zero req/result/status, push args, `call factory`, store eax -> result,
//!    status=1 / status=2, popad/popfd, original 6 bytes, `jmp site+6`).
//! 4. Allocate + write code & payload -> verify readback -> suspend process -> re-verify site and world
//!    -> write jump patch at site (original bytes saved) -> resume -> write request=1.
//! 5. Poll for completion (req==0 && status in {1,2}). Timeout: do NOT force free; detach hook under pause first.
//! 6. Detach: suspend -> restore `site` original bytes and verify -> resume -> verify `req==0` & `status` terminal
//!    (proves any thread that entered cave has exited) -> verify `site` STILL equals original -> free cave.

use std::thread;
use std::time::{Duration, Instant};

use crate::mem::LiveProcess;

pub const UPDATE_HOOK_RVA: u32 = 0x45C193;
pub const UPDATE_HOOK_PREFIX: [u8; 6] = [0x89, 0xBD, 0x5C, 0xFF, 0xFF, 0xFF];
pub const WORLD_SLOT_RVA: u32 = 0xEB2650;
pub const ADD_ITEM_INSTANCE_RVA: u32 = 0x8810F0;

const CAVE_SIZE: usize = 0x1000;
const DATA_OFFSET: u32 = 0x800;
const REQ: u32 = 0x00;
const RESULT: u32 = 0x04;
const STATUS: u32 = 0x08;
const WORLD: u32 = 0x0C;
const DEF_OR_FUNC: u32 = 0x10;
const COORDS: u32 = 0x50;

fn append_u32(code: &mut Vec<u8>, v: u32) {
    code.extend_from_slice(&v.to_le_bytes());
}

fn patch_rel32(code: &mut [u8], at: usize, from: u32, to: u32) -> Result<(), String> {
    let rel = i64::from(to) - i64::from(from);
    let rel = i32::try_from(rel).map_err(|_| "rel32 超出范围".to_string())?;
    code[at..at + 4].copy_from_slice(&rel.to_le_bytes());
    Ok(())
}

use crate::flight::Flight;
/// Existing single-player item order. Its ordinary item branch remains byte-identical.
pub fn build_item_code(cave: u32, data: u32, site: u32, original: &[u8], world_slot: u32, factory: u32) -> Result<Vec<u8>, String> {
    weather_item_code(cave, data, site, original, world_slot, factory, false)
}

fn weather_item_code(cave: u32, data: u32, site: u32, original: &[u8], world_slot: u32, factory: u32, fire_rain: bool) -> Result<Vec<u8>, String> {
    if original != UPDATE_HOOK_PREFIX {
        return Err("钩子挂载点原始字节不匹配".into());
    }
    let mut code = Vec::with_capacity(240);
    code.extend_from_slice(&[0x9C, 0x60]);
    code.extend_from_slice(&[0x83, 0x3D]);
    append_u32(&mut code, data + REQ);
    code.push(1);
    code.extend_from_slice(&[0x0F, 0x85]);
    let no_request = code.len();
    append_u32(&mut code, 0);

    for offset in [REQ, RESULT, STATUS] {
        code.extend_from_slice(&[0xC7, 0x05]);
        append_u32(&mut code, data + offset);
        append_u32(&mut code, 0);
    }

    // checked_world: verify [world_slot] == [data + WORLD]
    code.extend_from_slice(&[0x8B, 0x0D]);
    append_u32(&mut code, world_slot);
    code.extend_from_slice(&[0x3B, 0x0D]);
    append_u32(&mut code, data + WORLD);
    code.extend_from_slice(&[0x0F, 0x85]);
    let wrong_world = code.len();
    append_u32(&mut code, 0);

    if fire_rain {
        // CraftWorld 27594712: MFlyMagicBase::Cast<MFireball>(start, end,
        // lava_golem_fireball, nullptr, 1.f, 0.f, flight_seconds).
        // No owner, default damage, straight fall. The game owns the lifetime.
        code.extend_from_slice(&[0xff,0x35]);
        append_u32(&mut code, data + COORDS + 16);
        code.extend_from_slice(&[0x6a,0,0x68]);
        append_u32(&mut code, 1f32.to_bits());
        code.extend_from_slice(&[0x6a,0,0xff,0x35]);
        append_u32(&mut code, data + DEF_OR_FUNC);
        code.push(0x68);
        append_u32(&mut code, data + COORDS + 8);
        code.push(0x68);
        append_u32(&mut code, data + COORDS);
    } else {
        // World::AddItemInstance(def, &coord, 0, -1)
        code.extend_from_slice(&[0x6A, 0xFF, 0x6A, 0x00, 0x68]);
        append_u32(&mut code, data + COORDS);
        code.extend_from_slice(&[0xFF, 0x35]);
        append_u32(&mut code, data + DEF_OR_FUNC);
    }

    // call factory
    code.push(0xE8);
    let add_call = code.len();
    append_u32(&mut code, 0);
    patch_rel32(&mut code, add_call, cave + add_call as u32 + 4, factory)?;

    if fire_rain {
        // The game spell returns bool and the caller owns its seven arguments.
        code.extend_from_slice(&[0x83,0xc4,0x1c,0x0f,0xb6,0xc0]);
    }
    // store result, test eax
    code.extend_from_slice(&[0xA3]);
    append_u32(&mut code, data + RESULT);
    code.extend_from_slice(&[0x85, 0xC0, 0x0F, 0x84]);
    let missing = code.len();
    append_u32(&mut code, 0);

    // status = 1, jmp restore
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + STATUS);
    append_u32(&mut code, 1);
    code.extend_from_slice(&[0xE9]);
    let success = code.len();
    append_u32(&mut code, 0);

    let failed = cave + code.len() as u32;
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + STATUS);
    append_u32(&mut code, 2);
    let restore = cave + code.len() as u32;

    patch_rel32(&mut code, no_request, cave + no_request as u32 + 4, restore)?;
    for offset in [wrong_world, missing] {
        patch_rel32(&mut code, offset, cave + offset as u32 + 4, failed)?;
    }
    patch_rel32(&mut code, success, cave + success as u32 + 4, restore)?;
    code.extend_from_slice(&[0x61, 0x9D]);
    code.extend_from_slice(original);
    code.extend_from_slice(&[0xE9]);
    let resume = code.len();
    append_u32(&mut code, 0);
    patch_rel32(&mut code, resume, cave + resume as u32 + 4, site + original.len() as u32)?;
    Ok(code)
}

pub fn build_jump_patch(site: u32, cave: u32) -> Vec<u8> {
    let disp = i32::try_from(i64::from(cave) - i64::from(site) - 5).expect("disp");
    let mut v = vec![0xE9];
    v.extend_from_slice(&disp.to_le_bytes());
    v.resize(6, 0x90);
    v
}

fn simulation_advancing(proc: &LiveProcess) -> bool {
    let Ok(wp) = proc.read_u32(proc.base.wrapping_add(crate::weather::W_SLOT_RVA)) else { return false };
    if wp == 0 {
        return false;
    }
    let sample = || -> Option<crate::WeatherClock> {
        if proc.read_u32(proc.base.checked_add(crate::weather::W_SLOT_RVA)?).ok()? != wp {
            return None;
        }
        let fields=proc.read_bytes(wp.checked_add(0xc)?, 12).ok()?;
        let word=|i:usize| u32::from_le_bytes(fields[i..i+4].try_into().unwrap());
        Some(crate::WeatherClock{timer:f32::from_bits(word(0)), phase:f32::from_bits(word(4)), level:word(8) as i32})
    };
    let Some(mut last) = sample() else { return false };
    let mut changes = 0;
    for _ in 0..40 {
        thread::sleep(Duration::from_millis(12));
        let Some(cur) = sample() else { return false };
        if cur.changed_since(last) {
            changes += 1;
            if changes >= 2 {
                return true;
            }
        }
        last=cur;
    }
    false
}

pub fn call_add_item(proc: &LiveProcess, item_def: u32, col: i32, row: i32) -> Result<u32, String> {
    rain_or_item(proc, item_def, col, row, None)
}

pub(super) fn cast_rain_ball(proc: &LiveProcess, world: u32, item: u32, path: Flight) -> Result<(), String> {
    rain_or_item(proc, item, 0, 0, Some((world, path))).map(|_| ())
}

fn fill_rain_path(payload: &mut [u8; 0x100], path: Flight) {
    let fields = [path.from[0], path.from[1], path.to[0], path.to[1], path.duration];
    for (cell, value) in payload[COORDS as usize..].chunks_exact_mut(4).zip(fields) {
        cell.copy_from_slice(&value.to_le_bytes());
    }
}

fn rain_or_item(proc: &LiveProcess, item_def: u32, col: i32, row: i32, flight: Option<(u32, Flight)>) -> Result<u32, String> {
    if col < 0 || row < 0 {
        return Err("坐标不能为负".into());
    }
    if !simulation_advancing(proc) {
        return Err("游戏当前处于暂停或菜单状态（模拟时间未推进），请先恢复游戏到正在游玩的地图状态再执行特殊天气".into());
    }

    let world_slot = proc.base.wrapping_add(WORLD_SLOT_RVA);
    let world = proc.read_u32(world_slot)?;
    if world == 0 {
        return Err("World 指针为空".into());
    }

    let site = proc.base.wrapping_add(UPDATE_HOOK_RVA);
    if proc.read_bytes(site, 6)? != UPDATE_HOOK_PREFIX {
        return Err("游戏更新入口字节已被占用或变化，拒绝挂载".into());
    }
    let factory = if let Some((expected, _)) = flight {
        if expected != world || crate::special_weather::find_item_definition(proc, "primal_lava_golem_fireball")? != item_def {
            return Err("火雨所属世界或原版火球定义已变化。".into());
        }
        proc.base.checked_add(crate::flight::CAST_RVA).ok_or("火雨不可用")?
    } else {
        proc.base.wrapping_add(ADD_ITEM_INSTANCE_RVA)
    };
    let fac_head = proc.read_bytes(factory, 6)?;
    if fac_head != [0x55, 0x8B, 0xEC, 0x6A, 0xFF, 0x68] {
        return Err("原生 AddItemInstance 函数头签名不符".into());
    }

    let cave = proc.allocate_executable(CAVE_SIZE)?;
    let data = cave.wrapping_add(DATA_OFFSET);
    let code = match weather_item_code(cave, data, site, &UPDATE_HOOK_PREFIX, world_slot, factory, flight.is_some()) {
        Ok(c) => c,
        Err(e) => {
            let _ = proc.free(cave);
            return Err(e);
        }
    };
    if code.len() > DATA_OFFSET as usize {
        let _ = proc.free(cave);
        return Err("代码洞尺寸超限".into());
    }

    let mut payload = [0u8; 0x100];
    for (off, val) in [(WORLD, world), (DEF_OR_FUNC, item_def), (COORDS, col as u32), (COORDS + 4, row as u32)] {
        payload[off as usize..off as usize + 4].copy_from_slice(&val.to_le_bytes());
    }

    if let Some((_, route)) = flight {
        fill_rain_path(&mut payload, route);
    }
    // Install code and data BEFORE attaching jump patch
    proc.write_bytes(cave, &code)?;
    proc.write_bytes(data, &payload)?;
    proc.flush(cave)?;
    if proc.read_bytes(cave, code.len())? != code {
        let _ = proc.free(cave);
        return Err("代码洞回读不一致".into());
    }

    let patch = build_jump_patch(site, cave);
    // Suspend all threads, patch site, resume
    {
        let _pause = proc.pause()?;
        if proc.read_bytes(site, 6)? != UPDATE_HOOK_PREFIX {
            drop(_pause);
            let _ = proc.free(cave);
            return Err("挂起期间挂载点发生变化".into());
        }
        proc.write_protected_bytes(site, &patch)?;
        // Resume happens when _pause drops here
    }

    // Now request starts (atomic 4-byte write)
    proc.write_u32(data + REQ, 1)?;

    // Poll completion up to 5s
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        let req = proc.read_u32(data + REQ)?;
        let st = proc.read_u32(data + STATUS)?;
        if req == 0 && (st == 1 || st == 2) {
            break;
        }
        thread::sleep(Duration::from_millis(12));
    }

    // Detach hook under full process suspend (faithful to reference finish_current_spawn)
    {
        let _pause = proc.pause()?;
        let bytes = proc.read_bytes(site, 6)?;
        if bytes != UPDATE_HOOK_PREFIX {
            if bytes != patch {
                // Never free if site is in unknown state!
                return Err("挂载点处于未知状态，为安全起见保留内存不释放".into());
            }
            proc.write_protected_bytes(site, &UPDATE_HOOK_PREFIX)?;
        }
        // Cancel request if still pending (site already detached, no new threads can enter)
        if proc.read_u32(data + REQ)? == 1 {
            proc.write_u32(data + REQ, 0)?;
        }
    }

    // Verify request==0 and terminal status AFTER resume (proves executing threads have exited cave)
    let req_after = proc.read_u32(data + REQ)?;
    let st_after = proc.read_u32(data + STATUS)?;
    if proc.read_bytes(site, 6)? != UPDATE_HOOK_PREFIX {
        return Err("挂载点字节未恢复".into());
    }
    if req_after != 0 || !(st_after == 1 || st_after == 2) {
        // Thread might still be inside factory; do NOT free cave while a thread could be executing it!
        // Leave cave allocated (4KB one-off leak is infinitely safer than freeing running code)
        return Err(format!("请求超时且可能仍有线程在函数内，已摘除钩子但暂不释放 cave（req={req_after}, status={st_after}）"));
    }

    let result_ptr = proc.read_u32(data + RESULT)?;
    // Give one extra 50ms grace window after full verification, then free
    thread::sleep(Duration::from_millis(50));
    if proc.read_bytes(site, 6)? == UPDATE_HOOK_PREFIX && proc.read_u32(data + REQ)? == 0 {
        proc.free(cave)?;
    }
    if flight.is_some() {
        return if st_after == 1 && result_ptr == 1 { Ok(1) } else { Err("游戏未接受本次火雨施法。".into()) };
    }
    if st_after != 1 || result_ptr == 0 || result_ptr == world || result_ptr == item_def {
        return Err("原生 AddItemInstance 未返回有效的独立新对象（目标格可能已有重叠对象或条件不满足）".into());
    }
    Ok(result_ptr)
}

/// Build a code cave identical to reference `build()` but invoking `thiscall void func(ecx=this_ptr)`
/// with no stack arguments (e.g. Weather::AddLightingStrike(Weather*)).
pub fn build_thiscall_void_code(cave: u32, data: u32, site: u32, original: &[u8], world_slot: u32, factory: u32) -> Result<Vec<u8>, String> {
    if original != UPDATE_HOOK_PREFIX {
        return Err("钩子挂载点原始字节不匹配".into());
    }
    let mut code = Vec::with_capacity(240);
    code.extend_from_slice(&[0x9C, 0x60]);
    code.extend_from_slice(&[0x83, 0x3D]);
    append_u32(&mut code, data + REQ);
    code.push(1);
    code.extend_from_slice(&[0x0F, 0x85]);
    let no_request = code.len();
    append_u32(&mut code, 0);

    for offset in [REQ, RESULT, STATUS] {
        code.extend_from_slice(&[0xC7, 0x05]);
        append_u32(&mut code, data + offset);
        append_u32(&mut code, 0);
    }

    code.extend_from_slice(&[0x8B, 0x0D]);
    append_u32(&mut code, world_slot);
    code.extend_from_slice(&[0x3B, 0x0D]);
    append_u32(&mut code, data + WORLD);
    code.extend_from_slice(&[0x0F, 0x85]);
    let wrong_world = code.len();
    append_u32(&mut code, 0);

    // mov ecx, [data + DEF_OR_FUNC] (this pointer); call thiscall fn; mov result, eax (eax volatile -> mark status=1)
    code.extend_from_slice(&[0x8B, 0x0D]);
    append_u32(&mut code, data + DEF_OR_FUNC);
    code.push(0xE8);
    let call_at = code.len();
    append_u32(&mut code, 0);
    patch_rel32(&mut code, call_at, cave + call_at as u32 + 4, factory)?;
    // Set RESULT = 1 constant (void methods have no reliable return value)
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + RESULT);
    append_u32(&mut code, 1);

    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + STATUS);
    append_u32(&mut code, 1);
    code.extend_from_slice(&[0xE9]);
    let success = code.len();
    append_u32(&mut code, 0);

    let failed = cave + code.len() as u32;
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + STATUS);
    append_u32(&mut code, 2);
    let restore = cave + code.len() as u32;

    patch_rel32(&mut code, no_request, cave + no_request as u32 + 4, restore)?;
    patch_rel32(&mut code, wrong_world, cave + wrong_world as u32 + 4, failed)?;
    patch_rel32(&mut code, success, cave + success as u32 + 4, restore)?;
    code.extend_from_slice(&[0x61, 0x9D]);
    code.extend_from_slice(original);
    code.extend_from_slice(&[0xE9]);
    let resume = code.len();
    append_u32(&mut code, 0);
    patch_rel32(&mut code, resume, cave + resume as u32 + 4, site + original.len() as u32)?;
    Ok(code)
}

/// Only the built-in single-player weather flash is accepted here.
pub(super) fn trigger_sky_flash(local: &crate::LocalWeather) -> Result<(), String> {
    let proc=&local.proc;
    let weather_this=local.binding.weather;
    let func_va=proc.base.checked_add(0x7fe770).ok_or(crate::STALE)?;
    if !simulation_advancing(proc) {
        return Err("游戏当前暂停或不在地图模拟中，请先恢复游戏运行".into());
    }
    local.check()?;
    let world_slot = proc.base.wrapping_add(WORLD_SLOT_RVA);
    let world = local.binding.world;
    if proc.read_bytes(func_va,6)? != [0x55,0x8b,0xec,0x6a,0xff,0x68]
        || crate::weather::read_climate_type(proc)? == 0 {
        return Err("本局未能核实天空闪光条件。".into());
    }
    let site = proc.base.wrapping_add(UPDATE_HOOK_RVA);
    if proc.read_bytes(site, 6)? != UPDATE_HOOK_PREFIX {
        return Err("游戏更新入口已被占用".into());
    }
    let cave = proc.allocate_executable(CAVE_SIZE)?;
    let data = cave.wrapping_add(DATA_OFFSET);
    let code = match build_thiscall_void_code(cave, data, site, &UPDATE_HOOK_PREFIX, world_slot, func_va) {
        Ok(c) => c,
        Err(e) => { let _ = proc.free(cave); return Err(e); }
    };
    let mut payload = [0u8; 0x100];
    payload[WORLD as usize..WORLD as usize + 4].copy_from_slice(&world.to_le_bytes());
    payload[DEF_OR_FUNC as usize..DEF_OR_FUNC as usize + 4].copy_from_slice(&weather_this.to_le_bytes());

    proc.write_bytes(cave, &code)?;
    proc.write_bytes(data, &payload)?;
    proc.flush(cave)?;
    let patch = build_jump_patch(site, cave);
    {
        let _p = proc.pause()?;
        proc.write_protected_bytes(site, &patch)?;
    }
    proc.write_u32(data + REQ, 1)?;

    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        let req = proc.read_u32(data + REQ)?;
        let st = proc.read_u32(data + STATUS)?;
        if req == 0 && (st == 1 || st == 2) { break; }
        thread::sleep(Duration::from_millis(12));
    }

    {
        let _p = proc.pause()?;
        let b = proc.read_bytes(site, 6)?;
        if b != UPDATE_HOOK_PREFIX {
            if b != patch {
                return Err("挂载点异常，保留内存".into());
            }
            proc.write_protected_bytes(site, &UPDATE_HOOK_PREFIX)?;
        }
        if proc.read_u32(data + REQ)? == 1 {
            proc.write_u32(data + REQ, 0)?;
        }
    }
    let req_a = proc.read_u32(data + REQ)?;
    let st_a = proc.read_u32(data + STATUS)?;
    if req_a == 0 && (st_a == 1 || st_a == 2) && proc.read_bytes(site, 6)? == UPDATE_HOOK_PREFIX {
        thread::sleep(Duration::from_millis(50));
        let _ = proc.free(cave);
    }
    if st_a != 1 {
        return Err(format!("原生方法执行回执异常 status={st_a}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fire_rain_pack_preserves_the_origin_target_and_duration() {
        let f = Flight { from: [9030., 1110.], to: [9030., 1590.], duration: 1.6 };
        let mut b=[0u8; 0x100];
        fill_rain_path(&mut b, f);
        let start=COORDS as usize;
        let numbers=b[start..start+20].chunks_exact(4)
            .map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect::<Vec<_>>();
        assert_eq!(numbers, vec![9030.,1110.,9030.,1590.,1.6]);
        assert!(b[..start].iter().chain(b[start+20..].iter()).all(|&c|c==0));
    }

    #[test]
    fn item_code_matches_reference_layout_and_call_offsets() {
        let code = build_item_code(0x1100_0000, 0x1100_0800, 0x2200_0000, &UPDATE_HOOK_PREFIX, 0x3200_0000, 0x3300_0000).unwrap();
        // Reference test from pets/dispatch.rs asserts:
        // - arguments bytes `[0x6a,0xff,0x6a,0x00,0x68] + (data+0x50) + [0xff,0x35] + (data+0x10)`
        // - followed by 0xE8 rel32 to FACTORY (0x3300_0000), then 0xA3
        // - ends with [0x61,0x9D] + ORIGINAL + 0xE9 rel32 to ORIGIN+6
        let mut args = vec![0x6A, 0xFF, 0x6A, 0x00, 0x68];
        args.extend((0x1100_0800u32 + 0x50).to_le_bytes());
        args.extend([0xFF, 0x35]);
        args.extend((0x1100_0800u32 + 0x10).to_le_bytes());
        let start = code.windows(args.len()).position(|w| w == args).expect("args sequence missing");
        let call = start + args.len();
        assert_eq!(code[call], 0xE8);
        let target = ((0x1100_0000 + call as u32 + 5) as i64 + i32::from_le_bytes(code[call + 1..call + 5].try_into().unwrap()) as i64) as u32;
        assert_eq!(target, 0x3300_0000);
        assert_eq!(code[call + 5], 0xA3);

        let last_jmp = code.len() - 5;
        assert_eq!(code[last_jmp - 8], 0x61);
        assert_eq!(code[last_jmp - 7], 0x9D);
        assert_eq!(&code[last_jmp - 6..last_jmp], &UPDATE_HOOK_PREFIX);
        assert_eq!(code[last_jmp], 0xE9);
        let jump_target = ((0x1100_0000 + last_jmp as u32 + 5) as i64 + i32::from_le_bytes(code[last_jmp + 1..last_jmp + 5].try_into().unwrap()) as i64) as u32;
        assert_eq!(jump_target, 0x2200_0000 + 6);
    }
}
