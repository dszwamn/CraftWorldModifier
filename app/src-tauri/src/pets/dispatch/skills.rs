//! The same bounded Skills::AddSkill overload used by the Python editor.
//! The game builds a private list from the catalog; only the owning editor
//! may publish verified rows. No UI argument can select a method or target.
use super::*;
use crate::skill_slots::native::{Action, Inputs, Step};
use ctw_game::skill_slots::MAX_SLOTS;

pub(super) fn prepare(code: &mut Vec<u8>, cave: u32, job: Inputs) -> Result<(), String> {
    let select = |code: &mut Vec<u8>| {
        code.push(0xb9);
        append_u32(code, job.target);
    };
    if let Action::Build {
        constructor,
        rows,
        count,
    } = job.action
    {
        if !(1..=MAX_SLOTS).contains(&count)
            || rows[..count].iter().any(|&(key, value)| {
                !valid_pointer(key) || !(0.0..=100_000.0).contains(&f32::from_bits(value))
            })
        {
            return Err("个人技能参数不符合游戏要求".into());
        }
        code.extend_from_slice(&[0x6a, MAX_SLOTS as u8]);
        select(code);
        code.push(0xe8);
        let ctor = code.len();
        append_u32(code, 0);
        patch_rel32(code, ctor, cave + ctor as u32 + 4, constructor)?;
        for (i, &(name, value)) in rows[..count].iter().enumerate() {
            // Skills::AddSkill(const BaseString<char>&, float). Both arguments
            // are callee-cleaned. Check all native rows after the final call.
            if i != 0 {
                code.push(0xe8);
                let add = code.len();
                append_u32(code, 0);
                patch_rel32(code, add, cave + add as u32 + 4, job.function)?;
            }
            code.push(0x68);
            append_u32(code, value);
            code.push(0x68);
            append_u32(code, name);
            select(code);
        }
    } else {
        select(code);
    }
    // The enclosing dispatcher issues the final AddSkill or ~Skills.
    Ok(())
}

pub(crate) fn run_skill_step(
    p: &mut LiveProcess,
    step: &Step<'_>,
    _locked: &std::sync::MutexGuard<'_, ()>,
) -> Result<(), (bool, String)> {
    let mut run = || -> Result<(), SpawnFailure> {
        let session = writable_pet_session(p)?;
        let args = step.inputs(p)?;
        let daytime = crate::locate_time_objects(p)
            .0
            .ok_or("游戏时间未就绪，请重新打开居民")?;
        reconcile_pending_current_spawn(p)?;
        check_item_update(p)?;
        if matches!(args.action, Action::Build { .. }) && !wait_pet_updates(p, daytime) {
            return Err("请恢复游戏运行后再保存个人技能，原技能没有改变".into());
        }
        let mut pending = PENDING_CURRENT_SPAWN
            .lock()
            .map_err(|_| "正在核对上一项游戏操作")?;
        if pending.is_some() {
            return Err("有其他游戏操作尚未完成，请稍后重试".into());
        }
        let site = checked_address(p.base, STEAM_27594712_PET_UPDATE_HOOK_RVA, "技能更新")?;
        let mut data = [0u8; 0x100];
        data[ITEM_WORLD as usize..ITEM_WORLD as usize + 4]
            .copy_from_slice(&args.world.to_le_bytes());
        let (status, _) = submit(
            p,
            &session,
            daytime,
            &mut pending,
            site,
            STEAM_27594712_PET_UPDATE_HOOK_PREFIX.to_vec(),
            data,
            Order::Skills(step),
        )?;
        if status != 1 {
            return Err(SpawnFailure::submitted(
                "个人技能请求未得到游戏确认，请刷新名单",
            ));
        }
        Ok(())
    };
    run().map_err(|e| (e.submitted, e.message))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_partial_dispatch_for_bad_skill_count_or_value() {
        for (count, amount) in [(0, 0.), (4, 1.), (3, f32::NAN), (2, -1.), (1, 100001.)] {
            let mut emitted = vec![];
            let input = Inputs {
                world_slot: 0x20000,
                world: 0x21000,
                function: 0x10000,
                target: 0x11000,
                action: Action::Build {
                    constructor: 0x12000,
                    count,
                    rows: [(0x50000, amount.to_bits()); 3],
                },
            };
            assert!(prepare(&mut emitted, 0x100000, input).is_err());
            assert!(emitted.is_empty());
        }
    }
}
