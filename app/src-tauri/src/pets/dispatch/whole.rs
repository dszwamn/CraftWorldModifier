//! Reuse the existing Python export's putRoom argument layout. This branch
//! accepts a private, previously validated .map selection only. No script,
//! executable path or game pointer can be supplied in an IPC argument.
use super::*;
use crate::structure_sites::generation::whole::{RoomCall, RoomInputs};

pub(super) const NAME: usize = 0x20;
const SOURCE: usize = 0x80;
pub(super) const SHORT: usize = 15;
const LEGACY_NAME: u32 = ctw_game::cave::DATA_OFFSET + 0x3cc;
const BAD: &str = "游戏整座加载的文件名或参数不完整";

fn values(world: u32, file: &str, col: u32, row: u32) -> Result<[u8; 0x100], String> {
    let stem = file.strip_suffix(".map").ok_or(BAD)?;
    if !valid_pointer(world)
        || stem.is_empty()
        || file.len() > 63
        || col >= 1000
        || row >= 1000
        || !stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return Err(BAD.into());
    }
    let mut out = named_value(world, file);
    for (offset, value) in [col as f32, row as f32, 1., 1.].into_iter().enumerate() {
        let pos = NAME + 0x1c + 4 * offset;
        out[pos..pos + 4].copy_from_slice(&value.to_le_bytes());
    }
    Ok(out)
}

// Only previously validated room names or fixed catalog IDs reach this code.
// Long values have a separate original, byte count and owned game string.
fn named_value(world: u32, text: &str) -> [u8; 0x100] {
    let n = text.len();
    let mut out = [0u8; 0x100];
    let at = if n <= SHORT { NAME } else { SOURCE };
    out[at..at + n].copy_from_slice(text.as_bytes());
    for (pos, value) in [(ITEM_WORLD as usize, world), (NAME + 0x18, n as u32)] {
        out[pos..pos + 4].copy_from_slice(&value.to_le_bytes());
    }
    if n <= SHORT {
        out[NAME + 0x10] = n as u8;
        out[NAME + 0x14] = SHORT as u8;
    }
    out
}

pub(super) fn species_value(
    scope: RoomInputs,
    species: animals::Species,
    x: i32,
    y: i32,
) -> Result<[u8; 0x100], String> {
    let name = species.id();
    if !scope.long
        || !valid_pointer(scope.world)
        || !(SHORT + 1..=32).contains(&name.len())
        || x < 0
        || y < 0
    {
        return Err("生物名称或选点无效".into());
    }
    let mut out = named_value(scope.world, name);
    let start = CURRENT_DIRECT_PET_COORDS as usize;
    out[start..start + 4].copy_from_slice(&x.to_le_bytes());
    out[start + 4..start + 8].copy_from_slice(&y.to_le_bytes());
    Ok(out)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum NamedArgument {
    Room,
    Creature,
}

pub(super) fn prepare(
    code: &mut Vec<u8>,
    base: u32,
    data: u32,
    args: RoomInputs,
    purpose: NamedArgument,
) -> Result<Vec<usize>, String> {
    let template = ctw_game::cave::build_cave(
        0,
        data.checked_add(NAME as u32)
            .and_then(|v| v.checked_sub(LEGACY_NAME))
            .ok_or(BAD)?,
    );
    let value = |i| u32::from_le_bytes(template[i..i + 4].try_into().unwrap());
    // Check all 11 parameters of the immutable generated Python export.
    // The coordinates are the top-left anchor (1,1,false) in grid units.
    // +0x18 is the local length scratch field. It is NOT a twelfth
    // argument between the six-word string and the five room parameters.
    let fields = [0x2c, 0x28, 0x24, 0x20, 0x1c, 0x14, 0x10, 0x0c, 8, 4, 0];
    for (i, field) in fields.into_iter().enumerate() {
        if value(0x9a8 + i * 6) != data + NAME as u32 + field {
            return Err(BAD.into());
        }
    }
    let mut failed = vec![];
    // Recheck the exact script root used when resolving the room.
    for (i, word) in args.script_words.iter().copied().enumerate() {
        let offset = i as u32 * 4;
        code.extend_from_slice(&[0x81, 0x3d]);
        append_u32(code, args.script_mod.checked_add(offset).ok_or(BAD)?);
        append_u32(code, word);
        code.extend_from_slice(&[0x0f, 0x85]);
        failed.push(code.len());
        append_u32(code, 0);
    }
    if args.long {
        // Same long-string block as craft_web_v1.0.py. The game allocates
        // size+1 and the callee consumes the by-value argument once.
        // The original exported buffer is larger than the modern dispatcher:
        // bind only the verified name and the installed game's operator new.
        if value(0x924) != data + NAME as u32 + 0x18
            || value(0x957) != data + NAME as u32
            || value(0x942) != data + NAME as u32 + 0x500 - 0x3cc
        {
            return Err(BAD.into());
        }
        let start = code.len();
        code.extend_from_slice(&template[0x923..0x988]);
        let alloc = start + 0x92b - 0x923;
        patch_rel32(code, alloc, base + alloc as u32 + 4, args.allocator)?;
        let source = start + 0x942 - 0x923;
        code[source..source + 4].copy_from_slice(&(data + SOURCE as u32).to_le_bytes());
        failed.push(start + 0x936 - 0x923);
    }
    if purpose == NamedArgument::Creature {
        if !args.long {
            return Err("短名称应使用普通生成流程".into());
        }
        return Ok(failed);
    }
    // luaWorld's first field is World*. The receiver must be the address of
    // the already checked WorldInstance slot, not a dereferenced World*.
    code.extend_from_slice(&template[0x9a6..0x9e9]);
    append_u32(code, args.world_slot);
    Ok(failed)
}

pub(crate) fn load_room(p: &mut LiveProcess, ticket: &RoomCall<'_>) -> Result<(), (bool, String)> {
    let mut once = || -> Result<(), SpawnFailure> {
        let session = writable_pet_session(p)?;
        let daytime = crate::locate_time_objects(p).0.ok_or("游戏时间尚未就绪")?;
        if !wait_pet_updates(p, daytime) {
            return Err("请先解除游戏暂停再加载整座结构".into());
        }
        let _queue = crate::NATIVE_QUEUE_LOCK
            .try_lock()
            .map_err(|_| "游戏正在提交其他操作，请稍后重试")?;
        reconcile_pending_current_spawn(p)?;
        let mut pending = PENDING_CURRENT_SPAWN
            .lock()
            .map_err(|_| "上一项操作尚未结束")?;
        if pending.is_some() {
            return Err("等待上一项游戏操作完成".into());
        }
        check_item_update(p)?;
        let args = ticket.inputs();
        let (name, col, row) = ticket.arguments()?;
        if args.long != (name.len() > SHORT) {
            return Err(BAD.into());
        }
        let site = checked_address(p.base, STEAM_27594712_PET_UPDATE_HOOK_RVA, "整座结构更新")?;
        let (status, _) = submit(
            p,
            &session,
            daytime,
            &mut pending,
            site,
            STEAM_27594712_PET_UPDATE_HOOK_PREFIX.to_vec(),
            values(args.world, name, col, row)?,
            Order::Room(ticket),
        )?;
        if status != 1 {
            return Err(SpawnFailure::submitted(
                "房间加载未确认，游戏世界或脚本目录发生变化",
            ));
        }
        Ok(())
    };
    once().map_err(|e| (e.submitted, e.message))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};
    const WORLD: u32 = 0x1200_0000;
    fn cases() -> Vec<serde_json::Value> {
        let mut rows = vec![];
        for address in [0x1100_0000u32, 0x5500_0000] {
            for file in [
                "t.map",
                "12345678901.map",
                "123456789012.map",
                "l1_coop_castle.map",
                "l1_coop_castle_old.map",
                "primal_golem_room_17.map",
                "ctwr_abcdefghijklmnopqrst.map",
            ] {
                let original = STEAM_27594712_PET_UPDATE_HOOK_PREFIX;
                let script_words = [1u32, 2, 3, 4, 20, 31];
                let job = RoomInputs {
                    world_slot: 0x3200_0000,
                    world: WORLD,
                    function: 0x3300_0000,
                    allocator: 0x3300_0100,
                    script_mod: 0x3200_0100,
                    script_words,
                    long: file.len() > SHORT,
                };
                let payload = values(WORLD, file, 114, 39).unwrap();
                let code = build(
                    address,
                    address + CURRENT_PET_CAVE_DATA_OFFSET,
                    0x2200_0000,
                    original,
                    Factory::Room(job),
                )
                .unwrap();
                assert!(code.len() < CURRENT_PET_CAVE_DATA_OFFSET as usize);
                rows.push(serde_json::json!({"address":address,"original":original,"script_words":script_words,
                    "payload":payload.as_slice(),"code":code,"file":file}));
            }
        }
        rows
    }
    // The same offline fixture covers the full closed list. It does not
    // connect to a game. The original room tests keep their original inputs.
    fn creature_cases() -> Vec<serde_json::Value> {
        let original = STEAM_27594712_PET_UPDATE_HOOK_PREFIX;
        let mut result = Vec::new();
        let script_words = [1u32, 2, 3, 4, 20, 31];
        let scope = RoomInputs {
            world_slot: 0x3200_0000,
            world: WORLD,
            function: 0x3300_0000,
            allocator: 0x3300_0100,
            script_mod: 0x3200_0100,
            script_words,
            long: true,
        };
        for kind in animals::test_species() {
            let name = kind.id();
            let (payload, param) = creature_argument(kind, 114, 39, Some(scope)).unwrap();
            assert_eq!(name.len() > SHORT, param.is_some());
            assert_eq!(
                creature_argument(kind, 114, 39, None).is_err(),
                name.len() > SHORT
            );
            assert!(creature_argument(kind, -1, 39, Some(scope)).is_err());
            if name.len() > SHORT {
                assert_eq!(&payload[SOURCE..SOURCE + name.len()], name.as_bytes());
                assert_eq!(payload[SOURCE + name.len()], 0);
                assert!(species_value(
                    RoomInputs {
                        long: false,
                        ..scope
                    },
                    kind,
                    114,
                    39
                )
                .is_err());
            }
            for address in [0x1100_0000u32, 0x5500_0000] {
                for guest in [None, Some(animals::Guest::sample(kind, WORLD))] {
                    let code = build(
                        address,
                        address + CURRENT_PET_CAVE_DATA_OFFSET,
                        0x2200_0000,
                        original,
                        Factory::Pet {
                            manager_slot: scope.world_slot + 512,
                            factory: scope.function,
                            scene_actor: kind.scene_actor(),
                            long: param.map(|n| n.scope),
                            guest,
                        },
                    )
                    .unwrap();
                    assert!(code.len() < CURRENT_PET_CAVE_DATA_OFFSET as usize);
                    result.push(serde_json::json!({"address":address,"original":original,
                    "script_words":script_words,"payload":payload.as_slice(),"code":code,"file":name,"animal":true,"guest":guest.is_some(),"scene":kind.scene_actor()}));
                }
            }
        }
        result
    }
    #[test]
    fn names_cover_inline_and_owned_variants() {
        let cases = creature_cases();
        for length in [15, 16, 28] {
            assert!(cases
                .iter()
                .any(|v| v["file"].as_str().unwrap().len() == length));
        }
    }
    #[test]
    fn fixed_contract_and_filenames() {
        assert_eq!(cases().len(), 14);
        for file in [
            "",
            "/a.map",
            "..\\x.map",
            ".map",
            "x.map\0",
            "a/b.map",
            "a.map.map",
            "t.lua",
        ] {
            assert!(values(WORLD, file, 10, 9).is_err());
        }
        assert!(values(WORLD, &format!("{}.map", "x".repeat(60)), 0, 0).is_err());
        assert!(values(WORLD, "t.map", 0, 1000).is_err());
        assert!(values(0, "t.map", 0, 0).is_err());
    }
    #[test]
    #[ignore = "Offline synthetic world only, requires the test Python Unicorn package"]
    fn emulate_rooms() {
        let mut vm = Command::new("python")
            .args(["-B", "-X", "utf8"])
            .arg(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../tests/verify_room_abi.py"),
            )
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let mut rows = cases();
        rows.extend(creature_cases());
        serde_json::to_writer(vm.stdin.take().unwrap(), &rows).unwrap();
        assert!(vm.wait().unwrap().success());
    }
}
