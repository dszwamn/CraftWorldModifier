//! One completion protocol for pets, world items, structure doors and skill/recipe lists.
use crate::stock_session::dismantle::{native as disassembly, Job as DismantleJob};
mod skills;
use crate::skill_slots::native::{Inputs as SkillInputs, Step as SkillStep};
pub(crate) use skills::run_skill_step;
mod ingredients;
use crate::recipe_growth::native::{
    Action as IngredientAction, Inputs as IngredientInputs, Step as IngredientStep,
};
pub(crate) use ingredients::run_ingredient_step;
mod level_gate;
mod whole;
use super::*;
use crate::portal_activation::current::{Inputs as PortalInputs, Step as PortalStep};
use crate::special_entities::ItemPlacement;
use crate::structure_sites::generation::whole::{RoomCall, RoomInputs};
use ctw_memory::{LiveProcess, STEAM_27594712};
pub(crate) use level_gate::apply_gate_step;
pub(crate) use whole::load_room;

const ITEM_WORLD: u32 = 0x0c;
const ITEM_DEFINITION: u32 = 0x10;

#[derive(Clone, Copy)]
enum Factory {
    Pet { manager_slot: u32, factory: u32, long: Option<RoomInputs>, guest: Option<animals::Guest>, scene_actor: bool },
    Item { world_slot: u32, factory: u32 },
    Portal(PortalInputs),
    Room(RoomInputs),
    Ingredients(IngredientInputs),
    Skills(SkillInputs),
    Dismantle(disassembly::Inputs),
}

pub(super) enum Order<'a> {
    Pet {
        manager_slot: u32,
        manager: u32,
        factory: u32,
        prefix: &'a [u8],
        target: Option<PetCell>,
        position: (i32, i32, &'static str),
        refill: Option<&'a replenish::Order>,
        name: Option<CreatureName>,
        kind: Option<animals::Species>,
        guest: Option<animals::Guest>,
    },
    Item(&'a ItemPlacement<'a>),
    Portal(&'a PortalStep<'a>),
    Room(&'a RoomCall<'a>),
    Ingredients(&'a IngredientStep<'a>),
    Skills(&'a SkillStep<'a>),
    Dismantle(&'a DismantleJob<'a>),
}

// The scope comes only from the current supported world. No raw name or
// native argument is ever accepted from a placement request.
#[derive(Clone, Copy)]
pub(super) struct CreatureName {
    kind: animals::Species,
    scope: RoomInputs,
}

pub(super) fn creature_argument(
    kind: animals::Species, x: i32, y: i32, scope: Option<RoomInputs>,
) -> Result<([u8; 0x100], Option<CreatureName>), String> {
    if kind.id().len() <= whole::SHORT {
        return Ok((pack_named_creature(kind.id(), x, y)?, None));
    }
    let scope = scope.ok_or("本局未核实长名称支持，未提交生成")?;
    let value = whole::species_value(scope, kind, x, y)?;
    Ok((value, Some(CreatureName { kind, scope })))
}

pub(crate) fn check_item_update(p: &LiveProcess) -> Result<(), String> {
    if p.read_only_build() != Some(STEAM_27594712) {
        return Err("游戏版本未匹配特殊对象放置".into());
    }
    let site = checked_address(p.base, STEAM_27594712_PET_UPDATE_HOOK_RVA, "对象放置")?;
    let expected = STEAM_27594712_PET_UPDATE_HOOK_PREFIX;
    if p.read_bytes(site, expected.len()).ok().as_deref() != Some(expected) {
        return Err("游戏更新入口正在使用或已变化，暂未提交".into());
    }
    Ok(())
}

fn checked_world(code: &mut Vec<u8>, world_slot: u32, data: u32) -> usize {
    code.extend_from_slice(&[0x8b, 0x0d]);
    append_u32(code, world_slot);
    code.extend_from_slice(&[0x3b, 0x0d]);
    append_u32(code, data + ITEM_WORLD);
    code.extend_from_slice(&[0x0f, 0x85]);
    let wrong_world = code.len();
    append_u32(code, 0);
    wrong_world
}

fn build(
    cave: u32,
    data: u32,
    site: u32,
    original: &[u8],
    action: Factory,
) -> Result<Vec<u8>, String> {
    if matches!(
        action,
        Factory::Item { .. }
            | Factory::Pet { long: Some(_), .. }
            | Factory::Pet { guest: Some(_), .. }
            | Factory::Pet { scene_actor: true, .. }
            | Factory::Portal(_)
            | Factory::Ingredients(_)
            | Factory::Skills(_)
            | Factory::Dismantle(_)
            | Factory::Room(_)
    ) && original != STEAM_27594712_PET_UPDATE_HOOK_PREFIX
    {
        return Err("当前游戏更新入口与对象放置不匹配".into());
    }
    if original != STEAM_27594712_PET_UPDATE_HOOK_PREFIX
        && !matches_masked_bytes(
            original,
            CURRENT_PET_GAME_UPDATE_PREFIX,
            CURRENT_PET_GAME_UPDATE_MASK,
        )
    {
        return Err("当前版本宠物更新钩子长度不符合协议".into());
    }
    let mut code = Vec::with_capacity(240);
    code.extend_from_slice(&[0x9C, 0x60]);
    code.extend_from_slice(&[0x83, 0x3D]);
    append_u32(&mut code, data + CURRENT_PET_REQUEST);
    code.push(1);
    code.extend_from_slice(&[0x0F, 0x85]);
    let no_request = code.len();
    append_u32(&mut code, 0);

    for offset in [
        CURRENT_PET_REQUEST,
        CURRENT_PET_RESULT,
        CURRENT_DIRECT_PET_STATUS,
    ] {
        code.extend_from_slice(&[0xC7, 0x05]);
        append_u32(&mut code, data + offset);
        append_u32(&mut code, 0);
    }

    let mut checked_gate = None;
    let mut room_failures = Vec::new();
    let (missing_manager, factory) = match action {
        Factory::Pet {
            manager_slot,
            factory,
            long,
            guest,
            scene_actor,
        } => {
            // The native PetHouse path calls MonstersManager::AddCreature with the
            // same four arguments.  The species is a 24-byte by-value MSVC string.
            code.extend_from_slice(&[0x8B, 0x0D]);
            append_u32(&mut code, manager_slot);
            code.extend_from_slice(&[0x85, 0xC9, 0x0F, 0x84]);
            let missing_manager = code.len();
            append_u32(&mut code, 0);
            // Only a validated, missing catalog species can be a guest.
            // Fail before constructing the name or touching game state if
            // the selected manager, its world, or its default has changed.
            if let Some(g) = guest {
                code.extend_from_slice(&[0x81,0xf9]); // exact MonstersManager
                append_u32(&mut code, g.manager);
                code.extend_from_slice(&[0x0f,0x85]);
                room_failures.push(code.len());
                append_u32(&mut code,0);
                code.extend_from_slice(&[0x81,0x79,animals::WORLD_FIELD]);
                append_u32(&mut code,g.world);
                code.extend_from_slice(&[0x0f,0x85]);
                room_failures.push(code.len());
                append_u32(&mut code,0);
                code.extend_from_slice(&[0x80,0x79,animals::FAUNA_DEFAULT,0,0x0f,0x85]);
                room_failures.push(code.len());
                append_u32(&mut code,0);
            }
            let name = if let Some(scope) = long {
                room_failures.push(checked_world(&mut code, scope.world_slot, data));
                room_failures.extend(whole::prepare(&mut code, cave, data, scope, whole::NamedArgument::Creature)?);
                whole::NAME as u32
            } else {
                CURRENT_PET_KIND
            };
            // changeNameByTemplate is independent of the fauna check.
            // Preserve the exact requested variant on a guest call.
            let by_template = u8::from(guest.is_none());
            // AddCreature's last parameter is an optional GameObject**.
            // Only the named scene classes use it. Their normal Creature*
            // return value can be null even on a successful spawn.
            if scene_actor {
                code.push(0x68);
                append_u32(&mut code, data + CURRENT_PET_RESULT);
            } else {
                code.extend_from_slice(&[0x6A, 0x00]);
            }
            code.extend_from_slice(&[0x6A, by_template, 0x8D, 0x05]);
            append_u32(&mut code, data + CURRENT_DIRECT_PET_COORDS);
            code.extend_from_slice(&[0x50, 0x83, 0xEC, 0x18]);
            for (offset, stack_offset) in [(0, 0u8), (4, 4), (8, 8), (12, 12), (16, 16), (20, 20)] {
                code.extend_from_slice(&[0xA1]);
                append_u32(&mut code, data + name + offset);
                code.extend_from_slice(&[0x89, 0x44, 0x24, stack_offset]);
            }
            code.extend_from_slice(&[0x8B, 0x0D]);
            append_u32(&mut code, manager_slot);
            // The game must see the same default before and after this
            // ONE AddCreature, even for a null result or closed toolbox.
            // Never toggle enableAll from the UI or across a frame boundary.
            if guest.is_some() {
                code.extend_from_slice(&[0xC6,0x41,animals::FAUNA_DEFAULT,1]);
            }
            (missing_manager, Some(factory))
        }
        Factory::Dismantle(job) => {
            let wrong = checked_world(&mut code, job.world_slot, data);
            disassembly::prepare(&mut code, cave, data, job)?;
            (wrong, None)
        }
        Factory::Item {
            world_slot,
            factory,
        }
        | Factory::Room(RoomInputs {
            world_slot,
            function: factory,
            ..
        })
        | Factory::Skills(SkillInputs {
            world_slot,
            function: factory,
            ..
        })
        | Factory::Ingredients(IngredientInputs {
            world_slot,
            function: factory,
            ..
        })
        | Factory::Portal(PortalInputs {
            world_slot,
            function: factory,
            ..
        }) => {
            // Resolve World again on the simulation thread. The request is
            // tied to the original world, even if the process did not change.
            let wrong_world = checked_world(&mut code, world_slot, data);
            if let Factory::Room(job) = action {
                room_failures = whole::prepare(&mut code, cave, data, job, whole::NamedArgument::Room)?;
            } else if let Factory::Skills(job) = action {
                skills::prepare(&mut code, cave, job)?;
            } else if let Factory::Ingredients(job) = action {
                ingredients::prepare(&mut code, data, job.action)?;
            } else if let Factory::Portal(gate) = action {
                checked_gate = Some(level_gate::prepare(&mut code, data, gate.action)?);
            } else {
                // Same World::AddItemInstance arguments as the Python implementation:
                // current Item definition, &cell (column, row), no existing item, -1.
                code.extend_from_slice(&[0x6a, 0xff, 0x6a, 0x00, 0x68]);
                append_u32(&mut code, data + CURRENT_DIRECT_PET_COORDS);
                code.extend_from_slice(&[0xff, 0x35]);
                append_u32(&mut code, data + ITEM_DEFINITION);
            }
            (wrong_world, Some(factory))
        }
    };
    if let Some(factory) = factory {
        code.push(0xe8);
        let add_call = code.len();
        append_u32(&mut code, 0);
        patch_rel32(&mut code, add_call, cave + add_call as u32 + 4, factory)?;
    }
    if let Factory::Pet { guest:Some(g), .. }=action {
        // This precedes every result branch. ECX is caller-saved; use
        // the already checked manager and preserve the returned actor.
        code.extend_from_slice(&[0xC6,0x05]);
        append_u32(&mut code,g.manager.checked_add(u32::from(animals::FAUNA_DEFAULT)).ok_or("生物表范围无效")?);
        code.push(0);
    }
    // LevelPortal methods return void. Only the game-owned flags read by
    // the activation driver can establish whether a requested change occurred.
    let missing_result = if checked_gate.is_some()
        || matches!(action, Factory::Room(_))
        || matches!(action, Factory::Skills(_))
        || matches!(
            action,
            Factory::Ingredients(IngredientInputs {
                action: IngredientAction::Release,
                ..
            })
        ) {
        None
    } else {
        // Consume only the selected receipt. Never reinterpret the fallback
        // return as a scene object when the out parameter was left empty.
        code.push(if matches!(action,Factory::Pet{scene_actor:true,..}) {0xA1} else {0xA3});
        append_u32(&mut code, data + CURRENT_PET_RESULT);
        code.extend_from_slice(&[0x85, 0xC0, 0x0F, 0x84]);
        let missing = code.len();
        append_u32(&mut code, 0);
        Some(missing)
    };

    // The native result is an identity only. Do not set
    // coordinates on the returned object or replay any visual effects here.
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + CURRENT_DIRECT_PET_STATUS);
    append_u32(&mut code, 1);
    code.extend_from_slice(&[0xE9]);
    let success = code.len();
    append_u32(&mut code, 0);

    let failed = cave + code.len() as u32;
    code.extend_from_slice(&[0xC7, 0x05]);
    append_u32(&mut code, data + CURRENT_DIRECT_PET_STATUS);
    append_u32(&mut code, 2);
    let restore = cave + code.len() as u32;

    patch_rel32(&mut code, no_request, cave + no_request as u32 + 4, restore)?;
    for offset in std::iter::once(missing_manager)
        .chain(missing_result)
        .chain(checked_gate.into_iter().flatten())
        .chain(room_failures)
    {
        patch_rel32(&mut code, offset, cave + offset as u32 + 4, failed)?;
    }
    patch_rel32(&mut code, success, cave + success as u32 + 4, restore)?;
    code.extend_from_slice(&[0x61, 0x9D]);
    code.extend_from_slice(original);
    code.extend_from_slice(&[0xE9]);
    let resume = code.len();
    append_u32(&mut code, 0);
    patch_rel32(
        &mut code,
        resume,
        cave + resume as u32 + 4,
        site + original.len() as u32,
    )?;
    Ok(code)
}

pub(super) fn submit(
    process: &mut LiveProcess,
    session: &PetSession,
    daytime: u32,
    pending: &mut Option<PendingCurrentSpawn>,
    site: u32,
    original: Vec<u8>,
    payload: [u8; 0x100],
    order: Order<'_>,
) -> Result<(u32, u32), SpawnFailure> {
    let receipt = match &order {
        Order::Dismantle(job) => Some(*job),
        _ => None,
    };
    let action = match &order {
        Order::Dismantle(ticket) => Factory::Dismantle(ticket.inputs(process)?),
        Order::Pet {
            manager_slot,
            factory,
            name,
            guest,
            kind,
            ..
        } => Factory::Pet {
            scene_actor: kind.is_some_and(|s|s.scene_actor()),
            guest: *guest,
            long: name.map(|n| n.scope),
            manager_slot: *manager_slot,
            factory: *factory,
        },
        Order::Portal(ticket) => Factory::Portal(ticket.inputs(process)?),
        Order::Room(ticket) => Factory::Room(ticket.inputs()),
        Order::Ingredients(ticket) => Factory::Ingredients(ticket.inputs(process)?),
        Order::Skills(ticket) => Factory::Skills(ticket.inputs(process)?),
        Order::Item(ticket) => {
            let args = ticket.inputs();
            Factory::Item {
                world_slot: args.world_slot,
                factory: args.factory,
            }
        }
    };
    let cave = process
        .allocate_executable(CURRENT_PET_CAVE_SIZE)
        .map_err(|e| e.to_string())?;
    let install = (|| -> Result<(), String> {
        let data = checked_address(cave, CURRENT_PET_CAVE_DATA_OFFSET, "生成请求")?;
        let code = build(cave, data, site, &original, action)?;
        let patch = direct_pet_patch(site, cave, &original)?;
        if code.len() > CURRENT_PET_CAVE_DATA_OFFSET as usize {
            return Err("生成请求超过预留空间".into());
        }
        process
            .write_bytes(cave, &code)
            .map_err(|e| e.to_string())?;
        process
            .write_bytes(data, &payload)
            .map_err(|e| e.to_string())?;
        process
            .flush_instruction_cache(cave, code.len())
            .map_err(|e| e.to_string())?;
        if process.read_bytes(cave, code.len()).ok().as_ref() != Some(&code)
            || process.read_bytes(data, payload.len()).ok().as_deref() != Some(&payload[..])
        {
            return Err("生成参数回读不一致".into());
        }
        let _pause = process.suspend().map_err(|e| e.to_string())?;

        if read_pet_session(process)? != *session
            || process.read_bytes(site, original.len()).ok().as_ref() != Some(&original)
        {
            return Err("游戏世界或更新入口已经变化，未提交".into());
        }
        let _reservation = match order {
            Order::Pet {
                manager_slot,
                manager,
                factory,
                prefix,
                target,
                position,
                refill,
                name,
                guest,
                kind,
            } => {
                if let Some(s)=kind {
                    if target.is_none() || refill.is_some()
                        || prefix!=STEAM_27594712_MONSTERS_ADD_CREATURE_PREFIX
                        || name.is_some_and(|n|n.kind!=s) || guest.is_some_and(|g|g.species!=s)
                        || creature_argument(s,position.0,position.1,name.map(|n|n.scope))?.0!=payload {
                        return Err("本次物种、世界或选点已变化，请重新核对".into())
                    }
                }else if name.is_some() || guest.is_some(){
                    return Err("缺少已核对的物种".into())
                }
                if let Some(g)=guest {
                    if manager!=g.manager || target.is_none() || refill.is_some()
                        || prefix!=STEAM_27594712_MONSTERS_ADD_CREATURE_PREFIX
                        || name.is_some_and(|n|n.kind!=g.species)
                        || creature_argument(g.species,position.0,position.1,name.map(|n|n.scope))?.0!=payload {
                        return Err("生物或本局配置发生变化，请重新核对".into());
                    }
                    g.verify(process)?;
                }
                if let Some(n) = name {
                    let d = crate::map_dimensions(process, process.base)?;
                    let checked = crate::structure_sites::generation::whole::creature_name_scope(process, d.1)?;
                    if n.scope != checked || refill.is_some() || target.is_none()
                        || whole::species_value(checked, n.kind, position.0, position.1)? != payload
                    {
                        return Err("物种或游戏版本已变化，未提交生成".into());
                    }
                }
                if read_u32(process, manager_slot) != Some(manager)
                    || (if let Some(s)=kind.filter(|s|s.needs_site()) {animals::verify_site(process,s,guest,target)?}
                        else {resolve_creature_position(process, target, position.2 == "pool")?}) != position
                    || process.read_bytes(factory, prefix.len()).ok().as_deref() != Some(prefix)
                {
                    return Err("世界、出生点或游戏入口已经变化，未提交生成".into());
                }
                refill
                    .map(|entry| replenish::reserve(process, entry))
                    .transpose()?
            }
            Order::Dismantle(ticket) => {
                ticket.recheck(process)?;
                None
            }
            Order::Room(ticket) => {
                ticket.recheck(process)?;
                None
            }
            Order::Skills(ticket) => {
                ticket.recheck(process)?;
                None
            }
            Order::Ingredients(ticket) => {
                ticket.recheck(process)?;
                None
            }
            Order::Portal(ticket) => {
                ticket.recheck(process)?;
                None
            }
            Order::Item(ticket) => {
                ticket.recheck(process)?;
                None
            }
        };
        *pending = Some(PendingCurrentSpawn {
            session: session.clone(),
            cave,
            data,
            site,
            original: original.clone(),
            patch: patch.clone(),
            hook_restored: false,
            daytime,
            cancelled: false,
        });
        if !crate::write_cave_site(process, site, &patch)
            || write_u32(process, data + CURRENT_PET_REQUEST, 1).is_err()
            || read_u32(process, data + CURRENT_PET_REQUEST) != Some(1)
        {
            // The process is still paused. Nobody could have entered our callback.
            if crate::write_cave_site(process, site, &original) {
                *pending = None;
            }
            return Err("生成请求提交未确认，请刷新列表".into());
        }
        Ok(())
    })();
    if let Err(error) = install {
        if pending.is_some() {
            return Err(SpawnFailure::submitted(error));
        }
        let _ = process.free(cave);
        return Err(error.into());
    }
    let data = cave + CURRENT_PET_CAVE_DATA_OFFSET;
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline
        && !pet_request_complete(
            read_u32(process, data + CURRENT_PET_REQUEST),
            read_u32(process, data + CURRENT_DIRECT_PET_STATUS),
        )
    {
        thread::sleep(Duration::from_millis(12));
    }
    if let Some(job) = receipt {
        if read_u32(process, data + CURRENT_DIRECT_PET_STATUS) == Some(1) {
            job.capture(process, data);
        }
    }
    let (status, address) =
        finish_current_spawn(process, pending).map_err(SpawnFailure::submitted)?;

    if let Factory::Pet { guest:Some(g), .. }=action {
        g.verify(process).map_err(|_|SpawnFailure::submitted("无法核实本局生物表已恢复，请核对游戏，已停止后续操作"))?;
    }
    Ok((status, address))
}

pub(crate) fn run_dismantle_step(
    p: &mut LiveProcess,
    job: &DismantleJob<'_>,
) -> Result<(), (bool, String)> {
    let mut execute = || -> Result<(), SpawnFailure> {
        let session = writable_pet_session(p)?;
        let args = job.inputs(p)?;
        let daytime = crate::locate_time_objects(p).0.ok_or("请先进入游戏世界")?;
        let _queue = crate::NATIVE_QUEUE_LOCK
            .try_lock()
            .map_err(|_| "游戏正忙，请稍后再分解")?;
        reconcile_pending_current_spawn(p)?;
        check_item_update(p)?;
        if !wait_pet_updates(p, daytime) {
            return Err("请先解除游戏暂停，尚未扣减物品".into());
        }
        let mut pending = PENDING_CURRENT_SPAWN
            .lock()
            .map_err(|_| "正在核对上一项游戏操作")?;
        if pending.is_some() {
            return Err("还有游戏操作尚未完成".into());
        }
        let site = checked_address(p.base, STEAM_27594712_PET_UPDATE_HOOK_RVA, "库存分解")?;
        let mut payload = [0u8; 0x100];
        payload[ITEM_WORLD as usize..ITEM_WORLD as usize + 4]
            .copy_from_slice(&args.world.to_le_bytes());
        let (status, result) = submit(
            p,
            &session,
            daytime,
            &mut pending,
            site,
            STEAM_27594712_PET_UPDATE_HOOK_PREFIX.to_vec(),
            payload,
            Order::Dismantle(job),
        )?;
        if status != 1 || result != 1 {
            return Err(SpawnFailure::submitted("分解未收到有效的游戏回执"));
        }
        Ok(())
    };
    execute().map_err(|e| (e.submitted, e.message))
}

fn item_payload(world: u32, item: u32, col: i32, row: i32) -> Result<[u8; 0x100], String> {
    if !valid_pointer(world) || !valid_pointer(item) || world == item || col < 0 || row < 0 {
        return Err("无效的本局物品定义或位置".into());
    }
    let mut bytes = [0u8; 0x100];
    for (offset, value) in [
        (ITEM_WORLD, world),
        (ITEM_DEFINITION, item),
        (CURRENT_DIRECT_PET_COORDS, col as u32),
        (CURRENT_DIRECT_PET_COORDS + 4, row as u32),
    ] {
        bytes[offset as usize..offset as usize + 4].copy_from_slice(&value.to_le_bytes());
    }
    Ok(bytes)
}

fn place(p: &mut LiveProcess, ticket: &ItemPlacement<'_>) -> Result<u32, SpawnFailure> {
    let session = writable_pet_session(p)?;
    let daytime = crate::locate_time_objects(p)
        .0
        .ok_or("当前游戏时间尚未就绪")?;
    if !wait_pet_updates(p, daytime) {
        return Err("请先解除暂停，等待游戏时间正常推进再放置".into());
    }
    let _guard = crate::NATIVE_QUEUE_LOCK
        .lock()
        .map_err(|_| "游戏生成队列不可用")?;
    reconcile_pending_current_spawn(p)?;
    let mut pending = PENDING_CURRENT_SPAWN
        .lock()
        .map_err(|_| "上一条生成请求尚未结束")?;
    if pending.is_some() {
        return Err("正在核对上次生成结果，请稍后刷新".into());
    }
    check_item_update(p)?;
    let site = checked_address(p.base, STEAM_27594712_PET_UPDATE_HOOK_RVA, "游戏更新入口")?;
    let args = ticket.inputs();
    let payload = item_payload(args.world, args.definition, args.col, args.row)?;
    let (status, address) = submit(
        p,
        &session,
        daytime,
        &mut pending,
        site,
        STEAM_27594712_PET_UPDATE_HOOK_PREFIX.to_vec(),
        payload,
        Order::Item(ticket),
    )?;
    if status != 1 || !valid_pointer(address) || address == args.world || address == args.definition
    {
        return Err(SpawnFailure::submitted(
            "游戏没有返回新建的独立对象，请核对地图",
        ));
    }
    Ok(address)
}

pub(crate) fn place_world_item(
    p: &mut LiveProcess,
    ticket: &ItemPlacement<'_>,
) -> Result<u32, (bool, String)> {
    place(p, ticket).map_err(|e| (e.submitted, e.message))
}

#[cfg(test)]
pub(super) fn build_current_new_pet_cave(
    cave: u32,
    data: u32,
    site: u32,
    original: &[u8],
    manager_slot: u32,
    factory: u32,
) -> Result<Vec<u8>, String> {
    build(
        cave,
        data,
        site,
        original,
        Factory::Pet {
            manager_slot,
            factory,
            long: None,
            guest: None,
            scene_actor: false,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    const SLOT: u32 = 0x3200_0000;
    const ORIGIN: u32 = 0x2200_0000;
    const FACTORY: u32 = 0x3300_0000;
    const WORLD: u32 = 0x1200_0000;
    const ITEM: u32 = 0x1300_0000;
    const ORIGINAL: &[u8] = STEAM_27594712_PET_UPDATE_HOOK_PREFIX;

    fn item_code(at: u32) -> Vec<u8> {
        build(
            at,
            at + CURRENT_PET_CAVE_DATA_OFFSET,
            ORIGIN,
            ORIGINAL,
            Factory::Item {
                world_slot: SLOT,
                factory: FACTORY,
            },
        )
        .unwrap()
    }
    fn target(at: u32, bytes: &[u8], pos: usize) -> u32 {
        (at + pos as u32 + 5).wrapping_add(u32::from_le_bytes(
            bytes[pos + 1..pos + 5].try_into().unwrap(),
        ))
    }

    #[test]
    fn item_dispatch_is_a_single_checked_factory_call_with_four_arguments() {
        for base in [0x1100_0000, 0x5500_0000] {
            let code = item_code(base);
            let data = base + CURRENT_PET_CAVE_DATA_OFFSET;
            let mut arguments = vec![0x6a, 0xff, 0x6a, 0x00, 0x68];
            arguments.extend((data + CURRENT_DIRECT_PET_COORDS).to_le_bytes());
            arguments.extend([0xff, 0x35]);
            arguments.extend((data + ITEM_DEFINITION).to_le_bytes());
            let start = code
                .windows(arguments.len())
                .position(|window| window == arguments)
                .unwrap();
            let call = start + arguments.len();
            assert_eq!(code[call], 0xe8);
            assert_eq!(target(base, &code, call), FACTORY);
            assert_eq!(code[call + 5], 0xa3);
            assert_eq!(
                target(base, &code, code.len() - 5),
                ORIGIN + ORIGINAL.len() as u32
            );
            let resume = code.len() - 5 - ORIGINAL.len();
            assert_eq!(&code[resume..resume + ORIGINAL.len()], ORIGINAL);
            assert_eq!(&code[resume - 2..resume], &[0x61, 0x9d]);
        }
        let mut foreign = ORIGINAL.to_vec();
        foreign[0] ^= 1;
        assert!(build(
            0x1100_0000,
            0x1100_0800,
            ORIGIN,
            &foreign,
            Factory::Item {
                world_slot: SLOT,
                factory: FACTORY
            }
        )
        .is_err());
    }

    #[test]
    fn item_payload_binds_the_definition_and_uses_grid_coordinates() {
        let bytes = item_payload(WORLD, ITEM, 114, 39).unwrap();
        assert_eq!(bytes[0..12], [0; 12]);
        assert_eq!(bytes[12..16], WORLD.to_le_bytes());
        assert_eq!(bytes[16..20], ITEM.to_le_bytes());
        assert_eq!(bytes[0x50..0x58], [114, 0, 0, 0, 39, 0, 0, 0]);
        for invalid in [
            (0, ITEM, 1, 1),
            (WORLD, 0, 1, 1),
            (WORLD, WORLD, 1, 1),
            (WORLD, ITEM, -1, 1),
            (WORLD, ITEM, 1, -1),
        ] {
            assert!(item_payload(invalid.0, invalid.1, invalid.2, invalid.3).is_err());
        }
    }

    #[test]
    #[ignore = "Offline emulated game updates. Requires Unicorn 2.1.4 installed in test Python."]
    fn emulated_dispatch_contract() {
        use std::process::{Command, Stdio};
        let mut rows = vec![];
        for address in [0x1100_0000u32, 0x5500_0000] {
            let pet = build_current_new_pet_cave(
                address,
                address + CURRENT_PET_CAVE_DATA_OFFSET,
                ORIGIN,
                ORIGINAL,
                SLOT,
                FACTORY,
            )
            .unwrap();
            use crate::skill_slots::native::Action;
            for n in 0..=3 {
                let action = if n == 0 {
                    Action::Release
                } else {
                    Action::Build {
                        constructor: FACTORY + 0x100,
                        count: n,
                        rows: [
                            (ITEM, 0.0_f32.to_bits()),
                            (ITEM + 0x88, 75.25_f32.to_bits()),
                            (ITEM + 0x110, 100000.0_f32.to_bits()),
                        ],
                    }
                };
                let job = SkillInputs {
                    world: WORLD,
                    world_slot: SLOT,
                    function: FACTORY,
                    target: ITEM + 0x1000,
                    action,
                };
                let mut payload = [0u8; 0x100];
                payload[12..16].copy_from_slice(&WORLD.to_le_bytes());
                let code = build(
                    address,
                    address + CURRENT_PET_CAVE_DATA_OFFSET,
                    ORIGIN,
                    ORIGINAL,
                    Factory::Skills(job),
                )
                .unwrap();
                rows.push(json!({"address":address,"original":ORIGINAL,"payload":payload.as_slice(),"code":code,"kind":format!("skills{n}")}));
            }
            for (kind, code, payload) in [
                (
                    "item",
                    item_code(address),
                    item_payload(WORLD, ITEM, 114, 39).unwrap(),
                ),
                (
                    "pet",
                    pet,
                    direct_pet_payload("catowl_pet", 114, 39).unwrap(),
                ),
            ] {
                rows.push(json!({"address":address,"original":ORIGINAL,"payload":payload.as_slice(),"code":code,"kind":kind}));
            }
        }
        let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tests/verify_placement_abi.py");
        let mut vm = Command::new("python")
            .args(["-B", "-X", "utf8"])
            .arg(script)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        serde_json::to_writer(vm.stdin.take().unwrap(), &rows).unwrap();
        assert!(vm.wait().unwrap().success());
    }
}
