use super::{
    build_magic_collect_code, collect_failure_reply, collect_result_status, current_magic_build,
    full_map_radius, map_cell_empty, queue_address, require_idle_queue_request,
    rollback_queue_fields_if_idle, validate_collect_coordinates, validate_collect_queue_request,
    validate_collect_request_session, validate_full_map_dimensions, validate_map_dimensions,
    validate_queue_field_specs, QueueFieldSpec, GAME_UPDATE_MASK, GAME_UPDATE_PREFIX,
    MAX_FULL_MAP_RADIUS, NO_MANA, QUEUE_REQUEST, RADIUS_OVERRIDE,
};
use ctw_memory::{MemError, MemorySource, MockMemory};

#[test]
fn rejects_empty_or_unrepresentable_map_dimensions() {
    assert_eq!(
        validate_map_dimensions(0, 10),
        Err("当前地图尺寸无效，无法选择收集魔法目标".to_string())
    );
    assert_eq!(
        validate_map_dimensions(10, 0),
        Err("当前地图尺寸无效，无法选择收集魔法目标".to_string())
    );
    assert_eq!(
        validate_map_dimensions(i32::MAX as usize + 1, 10),
        Err("当前地图尺寸超出坐标范围".to_string())
    );
    assert_eq!(
        validate_map_dimensions(10, i32::MAX as usize + 1),
        Err("当前地图尺寸超出坐标范围".to_string())
    );
    assert!(validate_map_dimensions(1, 1).is_ok());
}

#[test]
fn game_update_signature_allows_only_the_moved_absolute_operand() {
    assert!(super::matches_masked_prefix(
        GAME_UPDATE_PREFIX,
        GAME_UPDATE_PREFIX,
        GAME_UPDATE_MASK
    ));
    let mut current = GAME_UPDATE_PREFIX.to_vec();
    current[7..11].copy_from_slice(&[0xC0, 0x21, 0xDE, 0x01]);
    assert!(super::matches_masked_prefix(
        &current,
        GAME_UPDATE_PREFIX,
        GAME_UPDATE_MASK
    ));
    current[6] ^= 0x01;
    assert!(!super::matches_masked_prefix(
        &current,
        GAME_UPDATE_PREFIX,
        GAME_UPDATE_MASK
    ));
}

#[test]
fn collect_coordinates_are_checked_before_any_queue_write() {
    assert!(validate_collect_coordinates(0, 0, 1, 1).is_ok());
    assert!(validate_collect_coordinates(-1, 0, 10, 10).is_err());
    assert!(validate_collect_coordinates(0, -1, 10, 10).is_err());
    assert!(validate_collect_coordinates(10, 0, 10, 10).is_err());
    assert!(validate_collect_coordinates(0, 10, 10, 10).is_err());
    assert!(validate_collect_coordinates(0, 0, 0, 10).is_err());
}

#[test]
fn full_map_radius_matches_corner_and_center_cases() {
    assert_eq!(full_map_radius(0, 0, 1, 1), Ok(2));
    assert_eq!(full_map_radius(4, 4, 9, 9), Ok(8));
    assert_eq!(full_map_radius(0, 0, 3, 5), Ok(7));
    assert_eq!(full_map_radius(4, 2, 9, 5), Ok(7));
    assert!(full_map_radius(-1, 0, 9, 5).is_err());
    assert!(full_map_radius(9, 0, 9, 5).is_err());
}

#[test]
fn full_map_radius_enforces_the_native_safety_limit() {
    assert_eq!(full_map_radius(0, 0, 361, 361), Ok(512));
    assert!(full_map_radius(0, 0, 362, 362).is_err());
    assert!(full_map_radius(0, 0, 361, 361).unwrap() <= MAX_FULL_MAP_RADIUS);
}

#[test]
fn full_map_dimensions_are_rejected_before_a_large_map_read() {
    assert!(validate_full_map_dimensions(1, 1).is_ok());
    assert!(validate_full_map_dimensions(1021, 1).is_ok());
    assert!(validate_full_map_dimensions(1022, 1).is_err());
    assert!(validate_full_map_dimensions(1021, 1021).is_err());
    assert!(validate_full_map_dimensions(0, 1).is_err());
}

#[test]
fn collect_queue_request_rejects_unknown_flags_and_invalid_overrides() {
    assert!(validate_collect_queue_request(0, 0x1000, 0, 0).is_ok());
    assert!(validate_collect_queue_request(NO_MANA, 0, 0, 0).is_err());
    assert!(validate_collect_queue_request(NO_MANA | RADIUS_OVERRIDE, 0, 0x2000, 512).is_err());
    assert!(validate_collect_queue_request(NO_MANA | RADIUS_OVERRIDE, 0x1000, 0x2000, 512).is_ok());
    assert!(validate_collect_queue_request(0x80, 0x1000, 0, 0).is_err());
    assert!(validate_collect_queue_request(RADIUS_OVERRIDE, 0, 0, 512).is_err());
    assert!(validate_collect_queue_request(RADIUS_OVERRIDE, 0, 0x2000, 0).is_err());
    assert!(
        validate_collect_queue_request(RADIUS_OVERRIDE, 0, 0x2000, MAX_FULL_MAP_RADIUS + 1)
            .is_err()
    );
    assert!(validate_collect_queue_request(0, 0, 0, 0).is_ok());
}

#[test]
fn collect_result_readback_waits_for_completion_and_requires_idle_request() {
    assert_eq!(collect_result_status(Some(u32::MAX), Some(1)), Ok(None));
    assert_eq!(collect_result_status(None, Some(0)), Ok(None));
    assert_eq!(collect_result_status(Some(1), Some(0)), Ok(Some(true)));
    assert_eq!(collect_result_status(Some(0), Some(0)), Ok(Some(false)));
    assert!(collect_result_status(Some(1), Some(1)).is_err());
    assert!(collect_result_status(Some(1), None).is_err());
}

#[test]
fn collect_failure_protocol_distinguishes_rollback_and_unknown_submission() {
    let rolled_back =
        collect_failure_reply("游戏拒绝了该位置的收集魔法，已回滚队列字段".to_string());
    assert_eq!(rolled_back["submitted"], true);
    assert_eq!(rolled_back["confirmed"], false);
    assert_eq!(rolled_back["rolled_back"], true);
    assert_eq!(rolled_back["retry_safe"], true);

    let unknown = collect_failure_reply("游戏更新线程没有确认收集魔法请求".to_string());
    assert_eq!(unknown["submitted"], true);
    assert_eq!(unknown["rolled_back"], false);
    assert_eq!(unknown["retry_safe"], false);

    let rejected_before_submit = collect_failure_reply("坐标超出当前地图范围".to_string());
    assert_eq!(rejected_before_submit["submitted"], false);
    assert_eq!(rejected_before_submit["retry_safe"], true);

    let previous_pending =
        collect_failure_reply("上一条收集魔法请求仍在等待游戏线程处理，请稍后重试".to_string());
    assert_eq!(previous_pending["submitted"], false);
    assert_eq!(previous_pending["retry_safe"], false);
}

#[test]
fn collect_failure_protocol_marks_result_without_idle_request_as_uncertain() {
    let rolled_back =
        collect_failure_reply("收集魔法结果已出现，但请求标志仍未清零，已回滚队列字段".into());
    assert_eq!(rolled_back["submitted"], true);
    assert_eq!(rolled_back["rolled_back"], true);
    assert_eq!(rolled_back["retry_safe"], true);

    let pending = collect_failure_reply(
        "收集魔法结果已出现，但请求标志仍未清零，收集魔法请求仍在等待游戏线程处理".into(),
    );
    assert_eq!(pending["submitted"], true);
    assert_eq!(pending["rolled_back"], false);
    assert_eq!(pending["retry_safe"], false);
}

#[test]
fn collect_failure_protocol_marks_world_switch_as_not_retry_safe() {
    let reply = collect_failure_reply(
        "收集魔法请求处理期间当前世界已变化，结果不确定，未执行队列回滚".into(),
    );
    assert_eq!(reply["submitted"], true);
    assert_eq!(reply["confirmed"], false);
    assert_eq!(reply["rolled_back"], false);
    assert_eq!(reply["retry_safe"], false);

    let after_success = collect_failure_reply(
        "收集魔法请求完成后世界已变化，结果不确定：当前世界已变化，请刷新地图状态".into(),
    );
    assert_eq!(after_success["submitted"], true);
    assert_eq!(after_success["retry_safe"], false);
}

#[test]
fn queue_request_must_be_idle_and_readable_before_reuse() {
    assert!(require_idle_queue_request(Some(0)).is_ok());
    let pending = require_idle_queue_request(Some(1)).unwrap_err();
    assert!(pending.contains("上一条收集魔法请求仍在等待"));
    let unreadable = require_idle_queue_request(None).unwrap_err();
    assert!(unreadable.contains("状态无法读取"));
}

#[test]
fn rollback_refuses_to_touch_fields_when_request_state_is_unreadable() {
    let mut memory = MockMemory::new();
    let error = rollback_queue_fields_if_idle(&mut memory, 0x1000, &[]).unwrap_err();
    assert!(error.contains("状态无法读取"), "{error}");
}

#[test]
fn map_cell_empty_handles_short_payload_and_arithmetic_overflow() {
    assert!(!map_cell_empty(&[0; 32], 32, 0, 1));
    assert!(!map_cell_empty(&[0; 32], usize::MAX, 0, 1));
    assert!(!map_cell_empty(&[0; 32], 32, usize::MAX, 0));

    let mut payload = vec![0u8; 32];
    payload[0..4].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
    payload[8..12].copy_from_slice(&0u32.to_le_bytes());
    assert!(map_cell_empty(&payload, 32, 0, 0));
}

#[test]
fn native_queue_addressing_fails_closed_on_u32_overflow() {
    assert_eq!(queue_address(0x1000, 0x20, "测试"), Ok(0x1020));
    assert!(queue_address(u32::MAX, 1, "测试").is_err());
}

#[test]
fn collect_request_requires_a_nonzero_pid_and_lower_hex_world_token() {
    let token = "a1".repeat(32);
    assert_eq!(
        validate_collect_request_session(None, Some(&token)),
        Err("缺少收集魔法请求进程标识，请刷新当前地图状态".to_string())
    );
    assert_eq!(
        validate_collect_request_session(Some(0), Some(&token)),
        Err("缺少收集魔法请求进程标识，请刷新当前地图状态".to_string())
    );
    assert!(validate_collect_request_session(Some(42), Some(&token)).is_ok());
    assert!(validate_collect_request_session(Some(42), Some(&token.to_uppercase())).is_err());
    assert!(validate_collect_request_session(Some(42), Some("abcd")).is_err());
}

#[test]
fn current_steam_build_enables_the_symbol_based_collect_path() {
    assert!(current_magic_build(Some(ctw_memory::STEAM_27501645)));
    assert!(current_magic_build(Some(ctw_memory::STEAM_27594712)));
    assert!(!current_magic_build(Some(ctw_memory::STEAM_27594712 + 1)));
    let build = Some(ctw_memory::STEAM_27594712);
    let mut bytes = GAME_UPDATE_PREFIX.to_vec();
    let base = 0x00400000u32;
    bytes[7..].copy_from_slice(&(base + 0xeb3970).to_le_bytes());
    assert!(super::valid_update(build, base, &bytes));
    assert!(!super::valid_update(build, base, &bytes[..10]));
    assert!(!super::valid_update(build, base + 0x1000, &bytes));
    assert!(!super::valid_update(build, base, GAME_UPDATE_PREFIX));
    assert!(!current_magic_build(Some(ctw_memory::STEAM_27408575)));
    assert!(!current_magic_build(None));
}

#[test]
fn current_collect_code_cave_contains_the_native_call_and_trampoline() {
    let cave = 0x1000_0000;
    let data = cave + 0x300;
    let dispatcher = 0x2000_0000;
    let game_pointer = 0x2100_0000;
    let return_address = 0x3000_0000;
    let code = build_magic_collect_code(
        cave,
        data,
        dispatcher,
        game_pointer,
        return_address,
        GAME_UPDATE_PREFIX,
    )
    .unwrap();
    assert!(code.len() < 0x300);
    assert!(code
        .windows(4)
        .any(|window| window == [0x83, 0xEC, 0x08, 0xA1]));
    assert!(code
        .windows(4)
        .any(|window| window == [0x8B, 0x0D, 0x00, 0x00]));
    assert!(code.windows(10).any(|window| {
        window[0..2] == [0xC7, 0x05]
            && u32::from_le_bytes(window[2..6].try_into().unwrap()) == data + super::QUEUE_RESULT
            && u32::from_le_bytes(window[6..10].try_into().unwrap()) == 1
    }));
    let original_start = code.len() - GAME_UPDATE_PREFIX.len() - 5;
    assert_eq!(
        &code[original_start..original_start + GAME_UPDATE_PREFIX.len()],
        GAME_UPDATE_PREFIX
    );
    assert_eq!(code[original_start + GAME_UPDATE_PREFIX.len()], 0xE9);
    let jump_start = original_start + GAME_UPDATE_PREFIX.len();
    let displacement = i32::from_le_bytes(code[jump_start + 1..jump_start + 5].try_into().unwrap());
    let actual_return = (cave + code.len() as u32) as i64 + i64::from(displacement);
    assert_eq!(actual_return, i64::from(return_address));
}

#[test]
fn queue_transaction_rejects_empty_duplicate_and_request_flag_fields() {
    let empty: &[QueueFieldSpec] = &[];
    assert!(validate_queue_field_specs(empty).is_err());

    let duplicate = [(0x100, 1, "结果"), (0x100, 2, "重复结果")];
    assert!(validate_queue_field_specs(&duplicate).is_err());

    let request_flag = [(QUEUE_REQUEST, 1, "请求")];
    assert!(validate_queue_field_specs(&request_flag).is_err());

    let valid = [(0x100, u32::MAX, "结果"), (0x104, 1, "标志")];
    assert!(validate_queue_field_specs(&valid).is_ok());
}

struct FailOnceMemory {
    inner: MockMemory,
    fail_address: u32,
}

impl MemorySource for FailOnceMemory {
    fn read(&self, address: u32, length: usize) -> ctw_memory::Result<Vec<u8>> {
        self.inner.read(address, length)
    }

    fn write(&mut self, address: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
        if address == self.fail_address {
            self.fail_address = 0;
            return Err(MemError::Io("模拟队列字段写入失败".into()));
        }
        self.inner.write(address, bytes)
    }
}

#[test]
fn queue_transaction_rolls_back_fields_after_a_late_write_failure() {
    let data = 0x1000;
    let mut bytes = vec![0u8; 0x20];
    bytes.fill(0);
    let mut memory = FailOnceMemory {
        inner: MockMemory::new(),
        fail_address: data + 0x108,
    };
    memory.inner.map(data + 0x100, std::mem::take(&mut bytes));

    let fields: [QueueFieldSpec; 3] = [
        (0x100, 0xAAAA_AAAA, "字段一"),
        (0x104, 0xBBBB_BBBB, "字段二"),
        (0x108, 0xCCCC_CCCC, "字段三"),
    ];
    let error = super::write_queue_fields_transactional(&mut memory, data, &fields).unwrap_err();
    assert!(error.contains("已回滚"), "{error}");
    assert_eq!(memory.inner.read(data + 0x100, 4).unwrap(), vec![0; 4]);
    assert_eq!(memory.inner.read(data + 0x104, 4).unwrap(), vec![0; 4]);
    assert_eq!(memory.inner.read(data + 0x108, 4).unwrap(), vec![0; 4]);
}

#[test]
#[ignore = "需要正在运行的 Steam 27501645 存档，仅用于现场回归"]
fn current_steam_magic_update_hook_executes_and_restores_without_submit() {
    let mut process = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
    assert_eq!(process.read_only_build(), Some(ctw_memory::STEAM_27501645));
    let (data, _) = super::install_magic_collect_controller(&mut process, 0).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(800));
    let tick = super::read_u32(&process, data + super::QUEUE_TICK).unwrap_or(0);
    super::dispose_magic_collect_controller(&mut process).unwrap();
    assert!(tick > 0, "当前版本应用更新入口未执行，tick={tick}");
}

#[test]
#[ignore = "需要正在运行的 Steam 27501645 存档，仅用于现场回归"]
fn current_steam_collect_dispatch_uses_game_update_and_restores_the_hook() {
    let mut process = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
    assert_eq!(process.read_only_build(), Some(ctw_memory::STEAM_27501645));
    let pid = process.pid;
    let world_session = crate::world_session::source(&mut process).unwrap();
    let (map_data, _, width, height, _, _) = crate::resolve_map_root().unwrap();
    let (col, row) =
        super::find_empty_target(&mut process, map_data, width as usize, height as usize).unwrap();
    drop(process);

    let reply = super::cast_magic_collect(col, row, Some(pid), Some(world_session.clone()));
    let second_reply = super::cast_magic_collect(col, row, Some(pid), Some(world_session.clone()));
    let mut process = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
    let queued = super::MAGIC_COLLECT_CONTROLLER
        .lock()
        .ok()
        .and_then(|state| state.as_ref().map(|controller| controller.data));
    if let Some(data) = queued {
        eprintln!(
            "collect reply={reply} request={:?} result={:?} item={:?} flags={:?} x={:?} y={:?} tick={:?}",
            super::read_u32(&process, data + super::QUEUE_REQUEST),
            super::read_u32(&process, data + super::QUEUE_RESULT),
            super::read_u32(&process, data + super::QUEUE_ITEM),
            super::read_u32(&process, data + super::QUEUE_FLAGS),
            super::read_u32(&process, data + super::QUEUE_X),
            super::read_u32(&process, data + super::QUEUE_Y),
            super::read_u32(&process, data + super::QUEUE_TICK)
        );
    }
    super::dispose_magic_collect_controller(&mut process).unwrap();
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(
        second_reply["ok"], true,
        "连续第二次收集失败：{second_reply}"
    );
}

#[test]
#[ignore = "仅用于清理异常退出后遗留的收集魔法临时挂载"]
fn current_steam_recover_orphaned_magic_collect_hook() {
    let mut process = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
    assert_eq!(process.read_only_build(), Some(ctw_memory::STEAM_27501645));
    let site = process.base + super::GAME_UPDATE_RVA;
    let current = process
        .read_bytes(site, super::GAME_UPDATE_PREFIX.len())
        .unwrap();
    if super::matches_masked_prefix(&current, super::GAME_UPDATE_PREFIX, super::GAME_UPDATE_MASK) {
        return;
    }
    assert_eq!(current.first(), Some(&0xE9), "当前入口不是可识别的临时跳转");
    let displacement = i32::from_le_bytes(current[1..5].try_into().unwrap());
    let cave = ((site + 5) as i64 + i64::from(displacement)) as u32;
    let _lock = crate::CAVE_CODE_LOCK.lock().unwrap();
    let _pause = process.suspend().unwrap();
    assert!(crate::write_cave_site(
        &mut process,
        site,
        super::GAME_UPDATE_PREFIX
    ));
    assert_eq!(
        process
            .read_bytes(site, super::GAME_UPDATE_PREFIX.len())
            .unwrap(),
        super::GAME_UPDATE_PREFIX
    );
    let _ = process.free(cave);
}

#[test]
#[ignore = "Read the current Steam workshop without changing the world"]
fn current_workshop_sources() {
    let mut p = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
    let base = p.base;
    let token = crate::world_session::source(&mut p).unwrap();
    let pid = p.pid;
    let (data, _root, width, height, _, _) = crate::map_dimensions(&mut p, base).unwrap();
    println!("session={pid}/{token}, {}x{}", width, height);
    super::validate_current_magic_entry(&p).unwrap();
    let start = std::time::Instant::now();
    let mut game = ctw_game::Game::new(&mut p, base);
    let mana = game.read_mana(None);
    let inventory = game.read_items(None).unwrap();
    let spells: Vec<_> = inventory
        .iter()
        .filter(|i| {
            i.name_en.to_ascii_lowercase().starts_with("mportal")
                || i.name_en.eq_ignore_ascii_case("mcollect")
        })
        .map(|v| (&v.name_en, v.index, v.qty))
        .collect();
    println!(
        "INVENTORY={} spells={spells:?} mana={mana:?} elapsed={:?}",
        inventory.len(),
        start.elapsed()
    );
    let current = game.scan_magic_portals().unwrap();
    println!("PORTALS={current:?}");
    if let Some(before) = super::receipt::Sample::read(&mut p, _root, &inventory) {
        println!("DROPS={:?}", before.finish(&mut p, _root));
    }
    let start = std::time::Instant::now();
    let item = super::resource_slot(&inventory).unwrap();
    assert!(inventory
        .iter()
        .any(|v| v.slot == item && v.name_en.eq_ignore_ascii_case("mcollect")));
    let (mana, range) = super::collect_fields(&mut p).unwrap();
    println!(
        "COLLECT_COST={:?} radius={:?} elapsed={:?}",
        super::read_u32(&p, mana),
        super::read_u32(&p, range),
        start.elapsed()
    );
    let (x, y) = super::find_empty_target(&mut p, data, width as usize, height as usize).unwrap();
    println!(
        "FULL_MAP=({x},{y}) radius={:?}",
        full_map_radius(x, y, width as usize, height as usize)
    );
    assert_eq!(
        crate::world_session::source(&mut p).as_deref(),
        Some(token.as_str())
    );
}

#[cfg(windows)]
fn trial_world() -> (ctw_memory::LiveProcess, String, crate::MapDimensions) {
    let mut p = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
    assert_eq!(p.read_only_build(), Some(ctw_memory::STEAM_27594712));
    let base = p.base;
    let dims = crate::map_dimensions(&mut p, base).unwrap();
    let token = crate::world_session::identity(p.pid, p.base, dims);
    assert_eq!(
        std::env::var("CTW_MAGIC_TRIAL_WORLD").as_deref(),
        Ok(format!("{}/{}", p.pid, token).as_str())
    );
    let initial = crate::read_time_from(&mut p);
    std::thread::sleep(std::time::Duration::from_millis(85));
    let next = crate::read_time_from(&mut p);
    assert!(initial.ok && next.ok && next.current > initial.current && next.speed.unwrap() <= 1.);
    let mana = ctw_game::Game::new(&mut p, base).read_mana(None).unwrap();
    assert!(mana.0 >= 25.);
    super::validate_current_magic_entry(&p).unwrap();
    (p, token, dims)
}

#[cfg(windows)]
fn trial_point(p: &mut ctw_memory::LiveProcess, dims: crate::MapDimensions, point: (i32, i32)) {
    let (x, y) = point;
    let (_, _, w, h, _, _) = dims;
    assert!((1..w - 1).contains(&x) && (1..h - 1).contains(&y));
    let base = p.base;
    let terrain = crate::runtime_checks::read_layers(p, base, dims).unwrap();
    let at = (y * w + x) as usize;
    assert_eq!(terrain.front[at], 65535);
    assert_eq!(terrain.w2[at], 65535);
    assert_eq!(terrain.explored[at], 1);
    assert_eq!(terrain.water[at] & 31, 0);
}

#[cfg(windows)]
#[test]
#[ignore = "Single targeted collection. Requires an explicit current world, point and visible drops"]
fn one_local_collection() {
    let (mut p, session, dims) = trial_world();
    let base = p.base;
    let (x, y) = serde_json::from_str(&std::env::var("CTW_MAGIC_TRIAL_COLLECT").unwrap()).unwrap();
    trial_point(&mut p, dims, (x, y));
    let dropped = super::receipt::drops(&p, base, dims.1).unwrap();
    let count = dropped
        .keys()
        .filter(|&&o| {
            let t = super::read_u32(&p, o + 0x28).unwrap();
            let col = super::read_u32(&p, t + 0x24).unwrap() as i32;
            let row = super::read_u32(&p, t + 0x28).unwrap() as i32;
            (x - col).pow(2) + (y - row).pow(2) <= 25
        })
        .count();
    assert!(count > 0);
    let stamp = std::time::Instant::now();
    let result = super::cast_magic_collect(x, y, Some(p.pid), Some(session.clone()));
    println!(
        "LOCAL_COLLECT={result} local_targets={count} ms={}",
        stamp.elapsed().as_millis()
    );
    std::thread::sleep(std::time::Duration::from_millis(140));
    super::dispose_magic_collect_controller(&mut p).unwrap();
    super::validate_current_magic_entry(&p).unwrap();
    assert_eq!(crate::world_session::source(&mut p).unwrap(), session);
    assert_eq!(result["ok"], true);
    assert_eq!(result["receipt"]["effect_confirmed"], true);
    assert!(result["receipt"]["matched"].as_u64().unwrap() > 0);
}

// Inspect both sides of a cast. New portals may include an automatically
// created home endpoint. Never choose a row just because its timer is short.
#[cfg(windows)]
fn inspect_portal_pairs(p: &ctw_memory::LiveProcess) -> Vec<(u32, (i32, i32), f32)> {
    let owner = super::read_u32(p, p.base + 0xe90548).unwrap();
    assert_eq!(super::read_u32(p, owner), Some(p.base + 0xc5eb74));
    let start = super::read_u32(p, owner + 24).unwrap();
    let end = super::read_u32(p, owner + 28).unwrap();
    assert!(end >= start && end - start <= 4 * 50000);
    let rows = p.read(start, (end - start) as usize).unwrap();
    let mut out = Vec::new();
    for raw in rows.chunks_exact(4) {
        let obj = u32::from_le_bytes(raw.try_into().unwrap());
        if !ctw_game::valid_runtime_pointer(obj as i32)
            || super::read_u32(p, obj) != Some(p.base + 0xc71690)
        {
            continue;
        }
        let b = p.read(obj, 0x1f8).unwrap();
        let u = |off: usize| u32::from_le_bytes(b[off..off + 4].try_into().unwrap());
        let f = |off: usize| f32::from_bits(u(off));
        let tr = u(0x28);
        let point = (
            super::read_u32(p, tr + 0x24).unwrap() as i32,
            super::read_u32(p, tr + 0x28).unwrap() as i32,
        );
        let t = f(0x1c0);
        let links = (u(0x1d8) - u(0x1d4)) / 4;
        let peers = (0..links.min(20))
            .map(|n| super::read_u32(p, u(0x1d4) + n * 4))
            .collect::<Vec<_>>();
        println!("GATE object={obj:x} pos={point:?} timer={t:.2} tr={tr:x} serial={:?} owner={:?} world={:x} warehouse={} ignore={} used={} guid={:x} peers={peers:?} flags={:?}",
            super::read_u32(p,tr+0x7c),super::read_u32(p,tr+4),u(0x6c),b[0x1f0],b[0x1e0],b[0x1c8],u(0x74),[b[0x7a],b[0xa6],b[0xdc],b[0x1c4],b[0x18c]]);
        out.push((obj, point, t));
    }
    out
}
#[cfg(windows)]
fn cast_trial_gate(
    p: &mut ctw_memory::LiveProcess,
    token: &str,
    dims: crate::MapDimensions,
    point: (i32, i32),
) -> u32 {
    trial_point(p, dims, point);
    let base = p.base;
    let prior = inspect_portal_pairs(p);
    assert!(prior.iter().all(|r| r.1 != point));
    let mut g = ctw_game::Game::new(p, base);
    let inventory = g.read_items(None).unwrap();
    let spell = inventory
        .iter()
        .find(|v| v.name_en.eq_ignore_ascii_case("mportal"))
        .unwrap();
    assert!(g.read_mana(None).unwrap().0 >= 15.);
    super::queue_collect(p, spell.slot, point.0, point.1, 0, 0, 0, 0, token, dims.1).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(180));
    super::ensure_map_session(p, token, dims.1).unwrap();
    let after = inspect_portal_pairs(p);
    let list = crate::portal_objects::get_portals();
    println!("GATE_LIST={list}");
    let target = after
        .iter()
        .filter(|r| r.1 == point && r.2 > 0. && !prior.iter().any(|old| old.0 == r.0))
        .collect::<Vec<_>>();
    assert_eq!(target.len(), 1, "未确认目标坐标上的唯一新门");
    target[0].0
}

#[cfg(windows)]
#[test]
#[ignore = "Two explicitly positioned temporary ordinary portals. Requires initial empty list and explicit opt-in."]
fn paired_portal_trial() {
    use crate::{portal_duration as duration, portal_objects as commands};
    let (mut p, token, dims) = trial_world();
    let name = std::env::var("CTW_MAGIC_TRIAL_PORTALS").unwrap();
    let points: [(i32, i32); 2] = serde_json::from_str(&name).unwrap();
    assert!(points[0] != points[1]);
    for point in points {
        trial_point(&mut p, dims, point);
    }
    let pid = Some(p.pid);
    assert!(inspect_portal_pairs(&p).is_empty());
    let empty = commands::get_portals();
    assert_eq!(empty["empty"], true, "{empty}");
    let initial = duration::get_magic_portal_duration_multiplier();
    assert_eq!(initial["installed"], false, "{initial}");
    assert_eq!(initial["world_session"], token);
    assert_eq!(
        p.read(p.base + 0x440050 + 0x75a, 5).unwrap(),
        vec![0xe8, 0xb1, 0x91, 0x1a, 0]
    );
    let mut created = Vec::new();
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let first = cast_trial_gate(&mut p, &token, dims, points[0]);
        created.push((first, points[0]));
        let snap = commands::get_portals();
        let first_timer = snap["portals"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["object"] == first)
            .unwrap()["timer"]
            .as_f64()
            .unwrap();
        let scaled = duration::set_magic_portal_duration_multiplier(
            2.,
            Some(true),
            pid,
            Some(token.clone()),
        );
        assert_eq!(scaled["ok"], true, "{scaled}");
        let second = cast_trial_gate(&mut p, &token, dims, points[1]);
        created.push((second, points[1]));
        let pair = commands::get_portals();
        let second_timer = pair["portals"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["object"] == second)
            .unwrap()["timer"]
            .as_f64()
            .unwrap();
        duration::dispose_portal_duration_controller();
        println!("MULTIPLIER first={first_timer:.3} second={second_timer:.3}");
        assert!(second_timer > first_timer * 1.75 && second_timer < first_timer * 2.25);
        assert_eq!(snap["portal_count"], 1, "first cast: {snap}");
        assert_eq!(pair["portal_count"], 2, "pair: {pair}");
        if std::env::var("CTW_MAGIC_TRIAL_GATE_UI").as_deref() == Ok("close-test-pair") {
            super::dispose_magic_collect_controller(&mut p).unwrap();
            super::validate_current_magic_entry(&p).unwrap();
            crate::desktop_read_test::run_workshop_trial(&pair, true);
            return;
        }
        let session = Some(token.clone());
        let set = commands::set_portal_timer(first, 125., pid, session.clone());
        let added = commands::add_portal_time(first, Some(60.), pid, session.clone());
        let lock = commands::toggle_portal_lock(first, pid, session.clone());
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let held = commands::get_portals();
        let unlock = commands::toggle_portal_lock(first, pid, session.clone());
        println!("PORTAL_SET={set} ADD={added} LOCK={lock} HELD={held} UNLOCK={unlock}");
        assert_eq!(set["timer"], 125.);
        assert!((added["timer"].as_f64().unwrap() - 185.).abs() < 1.);
        let held_t = held["portals"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["object"] == first)
            .unwrap();
        assert_eq!(held_t["locked"], true);
        assert!((held_t["timer"].as_f64().unwrap() - lock["timer"].as_f64().unwrap()).abs() < 0.8);
        assert_eq!(unlock["locked"], false);
        assert!(held["portals"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["object"] == second
                && (v["timer"].as_f64().unwrap() - second_timer).abs() < 3.));
    }));
    duration::dispose_portal_duration_controller();
    std::thread::sleep(std::time::Duration::from_millis(120));
    super::dispose_magic_collect_controller(&mut p).unwrap();
    super::validate_current_magic_entry(&p).unwrap();
    for (id, at) in created {
        if crate::world_session::source(&mut p).as_deref() != Some(&token) {
            break;
        }
        if !inspect_portal_pairs(&p)
            .iter()
            .any(|r| r.0 == id && r.1 == at)
        {
            continue;
        }
        let snap = commands::get_portals();
        if snap["portals"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|r| r["object"] == id))
        {
            let closed = commands::close_portal(id, pid, Some(token.clone()));
            println!("CLOSED={closed}");
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(700));
    let after = commands::get_portals();
    println!("AFTER={after}");
    if let Err(err) = run {
        std::panic::resume_unwind(err);
    }
    let remaining = inspect_portal_pairs(&p);
    assert!(points
        .iter()
        .all(|pos| remaining.iter().all(|row| row.1 != *pos || row.2 <= 0.0)));
    assert_eq!(after["empty"], true);
    assert_eq!(
        duration::get_magic_portal_duration_multiplier()["installed"],
        false
    );
}

#[cfg(windows)]
#[test]
#[ignore = "Explicit world and point. One local cast and one whole-world cast via WebView2"]
fn desktop_collect_both() {
    let (mut p, token, dims) = trial_world();
    let (x, y) = serde_json::from_str(&std::env::var("CTW_MAGIC_TRIAL_BOTH").unwrap()).unwrap();
    trial_point(&mut p, dims, (x, y));
    let base = p.base;
    let ground = super::receipt::drops(&p, base, dims.1).unwrap();
    let near = ground
        .keys()
        .filter(|&&o| {
            let t = super::read_u32(&p, o + 0x28).unwrap();
            let col = super::read_u32(&p, t + 0x24).unwrap() as i32;
            let row = super::read_u32(&p, t + 0x28).unwrap() as i32;
            (col - x).pow(2) + (row - y).pow(2) <= 25
        })
        .count();
    assert!(near > 0 && near < ground.len());
    let (mana, radius) = super::collect_fields(&mut p).unwrap();
    let params = || (super::read_u32(&p, mana), super::read_u32(&p, radius));
    let first = params();
    assert_eq!(first.1, Some(5));
    let stock = ctw_game::Game::new(&mut p, base).read_items(None).unwrap();
    let before = super::receipt::Sample::read(&mut p, dims.1, &stock).unwrap();
    let args = serde_json::json!({"pid":p.pid,"token":token,"x":x,"y":y});
    let result =
        std::panic::catch_unwind(|| crate::desktop_read_test::run_workshop_trial(&args, false));
    std::thread::sleep(std::time::Duration::from_millis(160));
    super::dispose_magic_collect_controller(&mut p).unwrap();
    super::validate_current_magic_entry(&p).unwrap();
    assert_eq!(crate::world_session::source(&mut p).unwrap(), token);
    let combined = before.finish(&mut p, dims.1).unwrap();
    let final_params = (super::read_u32(&p, mana), super::read_u32(&p, radius));
    println!("COLLECTION_TOTAL={combined} params {first:?} -> {final_params:?}");
    if let Err(err) = result {
        std::panic::resume_unwind(err);
    }
    assert_eq!(final_params, first);
    assert_eq!(combined["effect_confirmed"], true);
    assert_eq!(combined["unexplored"], combined["ground_after"]);
    assert_eq!(
        combined["removed"].as_u64().unwrap() + combined["unexplored"].as_u64().unwrap(),
        combined["ground_before"].as_u64().unwrap()
    );
}
