//! Only the game's typed ingredient array copy and disposal operations.
//! The target is always a short-lived, independent header owned by the
//! recipe operation. No dialog or IPC input supplies an address or method.
use super::*;
use crate::recipe_growth::native::{Action, Inputs, Step};

const TEMP: usize = 0x24;
const SOURCE: usize = 0x28;

fn payload(args: Inputs) -> [u8; 0x100] {
    let mut data = [0; 0x100];
    for (at, n) in [
        (ITEM_WORLD as usize, args.world),
        (TEMP, args.target),
        (SOURCE, args.source),
    ] {
        data[at..at + 4].copy_from_slice(&n.to_le_bytes());
    }
    data
}

// Use the same two typed argument slots the existing dispatcher already
// uses for the Python controller. Do not dispatch the old controller or
// rely on any of its game offsets. A copy receives the source by const ref.
pub(super) fn prepare(code: &mut Vec<u8>, data: u32, action: Action) -> Result<(), String> {
    let base = data
        .checked_add(0x20)
        .and_then(|v| v.checked_sub(ctw_game::cave::DATA_OFFSET + 0x740))
        .ok_or("配方请求位置无效")?;
    let template = ctw_game::cave::build_cave(0, base);
    let word = |at: usize| u32::from_le_bytes(template[at..at + 4].try_into().unwrap());
    if word(0x30c) != data + SOURCE as u32
        || word(0x312) != data + TEMP as u32
        || word(0x336) != data + TEMP as u32
    {
        return Err("九宫格材料参数与本版不匹配".into());
    }
    code.extend_from_slice(match action {
        Action::CopyNine => &template[0x30a..0x316],
        Action::Release => &template[0x334..0x33a],
    });
    Ok(())
}

pub(crate) fn run_ingredient_step(
    p: &mut LiveProcess,
    ticket: &Step<'_>,
) -> Result<(), (bool, String)> {
    let mut execute = || -> Result<(), SpawnFailure> {
        let session = writable_pet_session(p)?;
        let args = ticket.inputs(p)?;
        let daytime = crate::locate_time_objects(p)
            .0
            .ok_or("游戏时间未就绪，暂未提交配方")?;
        let _queue = crate::NATIVE_QUEUE_LOCK
            .lock()
            .map_err(|_| "游戏操作队列不可用")?;
        reconcile_pending_current_spawn(p)?;
        check_item_update(p)?;
        if args.action == Action::CopyNine && !wait_pet_updates(p, daytime) {
            return Err("请解除游戏暂停后再应用配方，草稿已保留".into());
        }
        let mut pending = PENDING_CURRENT_SPAWN
            .lock()
            .map_err(|_| "正在核对上一项游戏操作")?;
        if pending.is_some() {
            return Err("有其他游戏操作尚未完成，请稍后重试".into());
        }
        let site = checked_address(p.base, STEAM_27594712_PET_UPDATE_HOOK_RVA, "配方更新")?;
        let (status, output) = submit(
            p,
            &session,
            daytime,
            &mut pending,
            site,
            STEAM_27594712_PET_UPDATE_HOOK_PREFIX.to_vec(),
            payload(args),
            Order::Ingredients(ticket),
        )?;
        if status != 1 || (args.action == Action::CopyNine && output != args.target) {
            return Err(SpawnFailure::submitted(
                "游戏未确认材料容器操作，请刷新配方",
            ));
        }
        Ok(())
    };
    execute().map_err(|e| (e.submitted, e.message))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ingredient_array_calls_only_borrow_their_designated_payload_slots() {
        for action in [Action::CopyNine, Action::Release] {
            let args = Inputs {
                action,
                world_slot: 0xf01234,
                world: 0x12000000,
                function: 0x70c910,
                target: 0x22000000,
                source: 0x22000010,
            };
            let values = payload(args);
            assert_eq!(values[..12], [0; 12]);
            assert_eq!(&values[TEMP..TEMP + 4], &args.target.to_le_bytes());
            assert_eq!(&values[SOURCE..SOURCE + 4], &args.source.to_le_bytes());
            let base = 0x40000000;
            let data = base + CURRENT_PET_CAVE_DATA_OFFSET;
            let original = STEAM_27594712_PET_UPDATE_HOOK_PREFIX;
            let c = build(base, data, 0x85c193, original, Factory::Ingredients(args)).unwrap();
            let mut sequence = Vec::new();
            prepare(&mut sequence, data, action).unwrap();
            let off = c
                .windows(sequence.len())
                .position(|b| b == sequence)
                .unwrap();
            let call = off + sequence.len();
            assert_eq!(
                sequence.len(),
                if action == Action::CopyNine { 12 } else { 6 }
            );
            assert_eq!(
                u32::from_le_bytes(sequence[sequence.len() - 4..].try_into().unwrap()),
                data + TEMP as u32
            );
            if action == Action::CopyNine {
                assert_eq!(
                    u32::from_le_bytes(sequence[2..6].try_into().unwrap()),
                    data + SOURCE as u32
                );
            }
            assert_eq!(c[call], 0xe8);
            let at = base
                .wrapping_add(call as u32 + 5)
                .wrapping_add(u32::from_le_bytes(
                    c[call + 1..call + 5].try_into().unwrap(),
                ));
            assert_eq!(at, args.function);
            assert!(c.windows(original.len()).any(|bytes| bytes == original));
            assert!(build(base, data, 0x85c193, &[0; 6], Factory::Ingredients(args)).is_err());
        }
    }
}
