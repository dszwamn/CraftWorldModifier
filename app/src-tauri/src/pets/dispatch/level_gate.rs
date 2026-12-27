//! Reuse the two LevelPortal operations exported by the Python edition.
//! The target, coordinates and resource ID are supplied by Step::recheck,
//! not by IPC. The existing game update dispatcher owns the lifetime.
use super::*;
use crate::portal_activation::current::{Action, Inputs, Step};

const SLOT: usize = 0x20;
const TARGET: usize = SLOT + 4;
const PART: usize = SLOT + 8;
const POINT: usize = SLOT + 0x10;
const CLASS: usize = SLOT + 0x20;
const OLD_REQUEST: u32 = ctw_game::cave::DATA_OFFSET + 0x740;

pub(super) fn payload(g: Inputs) -> [u8; 0x100] {
    let mut data = [0; 0x100];
    let part = match g.action {
        Action::NewPart(id) => id,
        Action::AllowAll => 0,
    };
    for (i, v) in [
        (ITEM_WORLD as usize, g.world),
        (TARGET, g.portal),
        (PART, part),
        (POINT, g.pos[0]),
        (POINT + 4, g.pos[1]),
        (CLASS, g.class),
    ] {
        data[i..i + 4].copy_from_slice(&v.to_le_bytes());
    }
    data
}

/// Take only the existing, typed LevelPortal target checks and argument
/// sequences. In particular none of the old build's entry points, other
/// operations, or shared-controller setup are included in the new request.
pub(super) fn prepare(code: &mut Vec<u8>, data: u32, action: Action) -> Result<[usize; 2], String> {
    let request = data
        .checked_add(SLOT as u32)
        .and_then(|v| v.checked_sub(OLD_REQUEST))
        .ok_or("结构门操作参数无效")?;
    let old = ctw_game::cave::build_cave(0, request);
    let field = |offset: usize| u32::from_le_bytes(old[offset..offset + 4].try_into().unwrap());
    if field(0x2bd) != data + TARGET as u32
        || field(0x2cd) != data + CLASS as u32
        || field(0x306) != data + POINT as u32
        || field(0x30c) != data + PART as u32
        || field(0x312) != data + TARGET as u32
        || field(0x336) != data + TARGET as u32
    {
        return Err("结构门参数与已验证的五部件流程不符".into());
    }
    let begin = code.len();
    code.extend_from_slice(&old[0x2bc..0x2d7]);
    code.extend_from_slice(match action {
        Action::NewPart(_) => &old[0x305..0x316],
        Action::AllowAll => &old[0x334..0x33a],
    });
    Ok([begin + (0x2c5 - 0x2bc), begin + (0x2d3 - 0x2bc)])
}

pub(crate) fn apply_gate_step(
    p: &mut LiveProcess,
    ticket: &Step<'_>,
) -> Result<(), (bool, String)> {
    let mut run = || -> Result<(), SpawnFailure> {
        let session = writable_pet_session(p)?;
        let daytime = crate::locate_time_objects(p)
            .0
            .ok_or("当前游戏时间尚未就绪")?;
        if !wait_pet_updates(p, daytime) {
            return Err("请先解除游戏暂停，再选择传送门激活".into());
        }
        let _queue = crate::NATIVE_QUEUE_LOCK
            .try_lock()
            .map_err(|_| "游戏正在处理其他操作，请稍后重试")?;
        reconcile_pending_current_spawn(p)?;
        let mut pending = PENDING_CURRENT_SPAWN
            .lock()
            .map_err(|_| "上一条操作尚未完成")?;
        if pending.is_some() {
            return Err("上一条操作尚未结束，请勿重复提交".into());
        }
        check_item_update(p)?;
        let args = ticket.inputs(p)?;
        let site = checked_address(p.base, STEAM_27594712_PET_UPDATE_HOOK_RVA, "结构门更新")?;
        let (status, _) = submit(
            p,
            &session,
            daytime,
            &mut pending,
            site,
            STEAM_27594712_PET_UPDATE_HOOK_PREFIX.to_vec(),
            payload(args),
            Order::Portal(ticket),
        )?;
        if status != 1 {
            return Err(SpawnFailure::submitted(
                "世界或目标门已变化，未确认此次部件操作",
            ));
        }
        Ok(())
    };
    run().map_err(|e| (e.submitted, e.message))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn inputs(action: Action) -> Inputs {
        Inputs {
            world_slot: 0x21000000,
            world: 0x27000000,
            portal: 0x31700010,
            class: 0x01100000,
            pos: [11850.0f32.to_bits(), 4710.0f32.to_bits()],
            action,
            function: match action {
                Action::NewPart(_) => 0x009281a0,
                Action::AllowAll => 0x00927b40,
            },
        }
    }
    fn word(data: &[u8], i: usize) -> u32 {
        u32::from_le_bytes(data[i..i + 4].try_into().unwrap())
    }
    #[test]
    fn new_part_carries_native_world_position_and_one_missing_id_only() {
        for action in [Action::NewPart(69), Action::NewPart(1999), Action::AllowAll] {
            let g = inputs(action);
            let b = payload(g);
            assert_eq!(word(&b, TARGET), g.portal);
            assert_eq!(word(&b, CLASS), g.class);
            assert_eq!(word(&b, ITEM_WORLD as usize), g.world);
            assert_eq!(word(&b, POINT), g.pos[0]);
            assert_eq!(word(&b, POINT + 4), g.pos[1]);
            assert_eq!(
                word(&b, PART),
                if let Action::NewPart(id) = action {
                    id
                } else {
                    0
                }
            );
            assert_eq!(b[..12], [0; 12]);
        }
    }
    #[test]
    fn level_portal_actions_use_the_original_python_arguments_and_no_void_return_as_pointer() {
        for action in [Action::NewPart(69), Action::AllowAll] {
            let g = inputs(action);
            for base in [0x10000000u32, 0x23200000, 0x61000000] {
                let data = base + CURRENT_PET_CAVE_DATA_OFFSET;
                let original = STEAM_27594712_PET_UPDATE_HOOK_PREFIX;
                let code = build(base, data, 0x0085c193, original, Factory::Portal(g)).unwrap();
                let mut typed = vec![];
                let guards = prepare(&mut typed, data, action).unwrap();
                let i = code.windows(9).position(|v| v == &typed[..9]).unwrap();
                let call = i + typed.len();
                let next = call + 5;
                let dest = base
                    .wrapping_add(next as u32)
                    .wrapping_add(word(&code, call + 1));
                assert_eq!(dest, g.function);
                assert_eq!(code[call], 0xe8);
                assert_eq!(&code[next..next + 2], &[0xc7, 0x05]);
                assert_eq!(word(&code, next + 2), data + CURRENT_DIRECT_PET_STATUS);
                assert_eq!(word(&code, next + 6), 1);
                for guard in guards {
                    let target = (i + guard + 4) as u32;
                    let failure = target.wrapping_add(word(&code, i + guard)) as usize;
                    assert_eq!(word(&code, failure + 2), data + CURRENT_DIRECT_PET_STATUS);
                    assert_eq!(word(&code, failure + 6), 2);
                }
                let args = &code[i + 27..call];
                if matches!(action, Action::NewPart(_)) {
                    assert_eq!(args.len(), 17);
                    assert_eq!(word(args, 1), data + POINT as u32);
                    assert_eq!(word(args, 7), data + PART as u32);
                } else {
                    assert_eq!(args.len(), 6);
                }
                assert_eq!(word(args, args.len() - 4), data + TARGET as u32);
            }
        }
    }
}
