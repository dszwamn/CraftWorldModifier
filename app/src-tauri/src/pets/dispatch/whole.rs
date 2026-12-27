//! Reuse the existing Python export's putRoom argument layout. This branch
//! accepts a private, previously validated .map selection only. No script,
//! executable path or game pointer can be supplied in an IPC argument.
use super::*;
use crate::structure_sites::generation::whole::{RoomCall, RoomInputs};

const NAME: usize = 0x20;
const SOURCE: usize = 0x80;
const SHORT: usize = 15;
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
    let n = file.len();
    let mut out = [0u8; 0x100];
    let at = if n <= SHORT { NAME } else { SOURCE };
    out[at..at + n].copy_from_slice(file.as_bytes());
    for (pos, value) in [
        (ITEM_WORLD as usize, world),
        (NAME + 0x18, n as u32),
        (NAME + 0x1c, (col as f32).to_bits()),
        (NAME + 0x20, (row as f32).to_bits()),
        (NAME + 0x24, 1f32.to_bits()),
        (NAME + 0x28, 1f32.to_bits()),
    ] {
        out[pos..pos + 4].copy_from_slice(&value.to_le_bytes());
    }
    if n <= SHORT {
        out[NAME + 0x10] = n as u8;
        out[NAME + 0x14] = SHORT as u8;
    }
    Ok(out)
}

pub(super) fn prepare(
    code: &mut Vec<u8>,
    base: u32,
    data: u32,
    args: RoomInputs,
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
        // size+1 and the by-value argument is destroyed once by putRoom.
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
        serde_json::to_writer(vm.stdin.take().unwrap(), &cases()).unwrap();
        assert!(vm.wait().unwrap().success());
    }
}
