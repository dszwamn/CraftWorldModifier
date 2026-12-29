pub(crate) mod receipt;
use ctw_game::Game;
use ctw_memory::LiveProcess;
use serde_json::json;
use std::sync::Mutex;
use std::time::{Duration, Instant};

// Steam symbols _app_update@engGameApp and CastMagic@Game. The game and
// world globals come from the same ReadLayout as inventory and the map.
const GAME_UPDATE_RVA: u32 = 0x97FDB0;
fn magic_entries(build: Option<u32>) -> Option<(u32, u32)> {
    match build {
        Some(ctw_memory::STEAM_27501645) => Some((GAME_UPDATE_RVA, 0x440080)),
        Some(ctw_memory::STEAM_27594712) => Some((0x981500, 0x440050)),
        _ => None,
    }
}

const GAME_UPDATE_PREFIX: &[u8] = &[
    0x55, 0x8B, 0xEC, 0x51, 0x56, 0x8B, 0x35, 0xC0, 0x21, 0x01, 0x01,
];
// The absolute data address in `mov esi, [imm32]` moved after the game update.
// Keep the opcode and ModRM bytes strict, while allowing the four-byte address
// operand to vary. The live bytes are still copied in full and restored exactly.
const GAME_UPDATE_MASK: &[u8] = &[1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0];
// Game::CastMagic resolves CraftResource to Item and selects the spell.
const RESOURCE_DISPATCH_PREFIX: &[u8] = &[0x55, 0x8B, 0xEC, 0x6A, 0xFF, 0x68];

// Private data owned by the current-version Game::Update hook.  This queue
// is intentionally independent from the old multi-feature controller queue.
const QUEUE_REQUEST: u32 = 0x00;
const QUEUE_RESULT: u32 = 0x04;
const QUEUE_ITEM: u32 = 0x08;
const QUEUE_X: u32 = 0x0C;
const QUEUE_Y: u32 = 0x10;
const QUEUE_FLAGS: u32 = 0x14;
const QUEUE_MANA_ADDRESS: u32 = 0x18;
const QUEUE_MANA_SAVED: u32 = 0x1C;
const QUEUE_RADIUS_ADDRESS: u32 = 0x20;
const QUEUE_RADIUS_VALUE: u32 = 0x24;
const QUEUE_RADIUS_SAVED: u32 = 0x28;
const QUEUE_TICK: u32 = 0x2C;
const CONTROLLER_DATA_OFFSET: u32 = 0x300;
const CONTROLLER_ALLOC_SIZE: usize = 0x1000;
const NO_MANA: u32 = 0x01;
const RADIUS_OVERRIDE: u32 = 0x02;
pub(super) const MAX_FULL_MAP_RADIUS: i32 = 512;
const MAP_CELL_SIZE: usize = 32;

static MAGIC_COLLECT_LOCK: Mutex<()> = Mutex::new(());
static MAGIC_COLLECT_CONTROLLER: Mutex<Option<MagicCollectController>> = Mutex::new(None);

struct MagicCollectController {
    pid: u32,
    base: u32,
    world_session: String,
    cave: u32,
    data: u32,
    site: u32,
    original: Vec<u8>,
    patch: Vec<u8>,
}

fn current_magic_build(build: Option<u32>) -> bool {
    magic_entries(build).is_some()
}

fn current_world_root(process: &mut LiveProcess) -> Option<u32> {
    let world_rva = ctw_game::read_layout::ReadLayout::for_build(process.read_only_build()).world;
    read_u32(process, process.base.checked_add(world_rva)?)
}

fn matches_masked_prefix(actual: &[u8], pattern: &[u8], mask: &[u8]) -> bool {
    actual.len() == pattern.len()
        && pattern.len() == mask.len()
        && actual
            .iter()
            .zip(pattern.iter().zip(mask.iter()))
            .all(|(value, (expected, enabled))| *enabled == 0 || value == expected)
}

struct CodeWriter {
    origin: u32,
    code: Vec<u8>,
    labels: std::collections::HashMap<&'static str, usize>,
    fixups: Vec<(usize, &'static str)>,
}

impl CodeWriter {
    fn new(origin: u32) -> Self {
        Self {
            origin,
            code: Vec::new(),
            labels: std::collections::HashMap::new(),
            fixups: Vec::new(),
        }
    }

    fn address(&self) -> u32 {
        self.origin.wrapping_add(self.code.len() as u32)
    }

    fn bytes(&mut self, bytes: &[u8]) {
        self.code.extend_from_slice(bytes);
    }

    fn byte(&mut self, byte: u8) {
        self.code.push(byte);
    }

    fn u32(&mut self, value: u32) {
        self.bytes(&value.to_le_bytes());
    }

    fn label(&mut self, name: &'static str) {
        self.labels.insert(name, self.code.len());
    }

    fn branch(&mut self, opcode: &[u8], label: &'static str) {
        self.bytes(opcode);
        let position = self.code.len();
        self.code.extend_from_slice(&0i32.to_le_bytes());
        self.fixups.push((position, label));
    }

    fn relative_call(&mut self, target: u32) -> Result<(), String> {
        self.byte(0xE8);
        let next = self.address().wrapping_add(4);
        let displacement = i64::from(target) - i64::from(next);
        let displacement = i32::try_from(displacement)
            .map_err(|_| "收集魔法入口距离 code cave 超出跳转范围".to_string())?;
        self.bytes(&displacement.to_le_bytes());
        Ok(())
    }

    fn jump(&mut self, target: u32) -> Result<(), String> {
        self.byte(0xE9);
        let next = self.address().wrapping_add(4);
        let displacement = i64::from(target) - i64::from(next);
        let displacement =
            i32::try_from(displacement).map_err(|_| "收集魔法返回地址超出跳转范围".to_string())?;
        self.bytes(&displacement.to_le_bytes());
        Ok(())
    }

    fn finish(mut self) -> Result<Vec<u8>, String> {
        for (position, label) in self.fixups {
            let Some(&target_position) = self.labels.get(label) else {
                return Err(format!("收集魔法 code cave 缺少标签：{label}"));
            };
            let next = position + 4;
            let displacement = i64::try_from(target_position)
                .ok()
                .and_then(|target| i64::try_from(next).ok().map(|next| target - next))
                .ok_or_else(|| "收集魔法 code cave 分支距离溢出".to_string())?;
            let displacement = i32::try_from(displacement)
                .map_err(|_| "收集魔法 code cave 分支距离溢出".to_string())?;
            self.code[position..position + 4].copy_from_slice(&displacement.to_le_bytes());
        }
        Ok(self.code)
    }
}

fn build_magic_collect_code(
    cave: u32,
    data: u32,
    dispatcher_target: u32,
    game_pointer_address: u32,
    return_address: u32,
    original: &[u8],
) -> Result<Vec<u8>, String> {
    let request = data + QUEUE_REQUEST;
    let result = data + QUEUE_RESULT;
    let item = data + QUEUE_ITEM;
    let x = data + QUEUE_X;
    let y = data + QUEUE_Y;
    let flags = data + QUEUE_FLAGS;
    let mana_address = data + QUEUE_MANA_ADDRESS;
    let mana_saved = data + QUEUE_MANA_SAVED;
    let radius_address = data + QUEUE_RADIUS_ADDRESS;
    let radius_value = data + QUEUE_RADIUS_VALUE;
    let radius_saved = data + QUEUE_RADIUS_SAVED;
    let tick = data + QUEUE_TICK;

    let mut writer = CodeWriter::new(cave);
    writer.label("handler");
    writer.bytes(&[0xFF, 0x05]);
    writer.u32(tick);
    writer.bytes(&[0x83, 0x3D]);
    writer.u32(request);
    writer.byte(0x01);
    writer.branch(&[0x0F, 0x85], "continue_original");
    writer.bytes(&[0xC7, 0x05]);
    writer.u32(request);
    writer.u32(0);
    writer.bytes(&[0xC7, 0x05]);
    writer.u32(result);
    writer.u32(u32::MAX);
    writer.bytes(&[0x9C, 0x60, 0x83, 0xEC, 0x08]);

    writer.bytes(&[0xA1]);
    writer.u32(x);
    writer.bytes(&[0x89, 0x04, 0x24]);
    writer.bytes(&[0xA1]);
    writer.u32(y);
    writer.bytes(&[0x89, 0x44, 0x24, 0x04]);
    writer.bytes(&[0xA1]);
    writer.u32(item);
    writer.bytes(&[0x85, 0xC0]);
    writer.branch(&[0x0F, 0x84], "no_item");

    // Full-map mode temporarily changes the two values consumed by the
    // native MCollect::Cast -> CreateCollect path.  Both values are restored
    // on this same game thread before the request is acknowledged.
    writer.bytes(&[0xA1]);
    writer.u32(flags);
    writer.bytes(&[0xA9]);
    writer.u32(NO_MANA);
    writer.branch(&[0x0F, 0x84], "apply_radius");
    writer.bytes(&[0xA1]);
    writer.u32(mana_address);
    writer.bytes(&[0x85, 0xC0]);
    writer.branch(&[0x0F, 0x84], "apply_radius");
    writer.bytes(&[0x8B, 0x08]);
    writer.bytes(&[0x89, 0x0D]);
    writer.u32(mana_saved);
    writer.bytes(&[0xC7, 0x00]);
    writer.u32(0);

    writer.label("apply_radius");
    writer.bytes(&[0xA1]);
    writer.u32(flags);
    writer.bytes(&[0xA9]);
    writer.u32(RADIUS_OVERRIDE);
    writer.branch(&[0x0F, 0x84], "dispatch");
    writer.bytes(&[0xA1]);
    writer.u32(radius_address);
    writer.bytes(&[0x85, 0xC0]);
    writer.branch(&[0x0F, 0x84], "dispatch");
    writer.bytes(&[0x8B, 0x08]);
    writer.bytes(&[0x89, 0x0D]);
    writer.u32(radius_saved);
    writer.bytes(&[0x8B, 0x0D]);
    writer.u32(radius_value);
    writer.bytes(&[0x89, 0x08]);

    writer.label("dispatch");
    // The dispatcher is __thiscall and cleans its two stack arguments with
    // ret 8.  The local point remains on the stack until cleanup below.
    writer.bytes(&[0x8B, 0x0D]);
    writer.u32(game_pointer_address);
    writer.bytes(&[0xA1]);
    writer.u32(item);
    writer.byte(0x50);
    writer.bytes(&[0x8D, 0x44, 0x24, 0x04]);
    writer.byte(0x50);
    writer.relative_call(dispatcher_target)?;
    writer.branch(&[0xE9], "restore_values");

    writer.label("no_item");
    writer.bytes(&[0xC7, 0x05]);
    writer.u32(result);
    writer.u32(0);
    writer.branch(&[0xE9], "cleanup");

    writer.label("restore_values");
    writer.bytes(&[0xA1]);
    writer.u32(flags);
    writer.bytes(&[0xA9]);
    writer.u32(RADIUS_OVERRIDE);
    writer.branch(&[0x0F, 0x84], "restore_mana");
    writer.bytes(&[0xA1]);
    writer.u32(radius_address);
    writer.bytes(&[0x85, 0xC0]);
    writer.branch(&[0x0F, 0x84], "restore_mana");
    writer.bytes(&[0x8B, 0x0D]);
    writer.u32(radius_saved);
    writer.bytes(&[0x89, 0x08]);

    writer.label("restore_mana");
    writer.bytes(&[0xA1]);
    writer.u32(flags);
    writer.bytes(&[0xA9]);
    writer.u32(NO_MANA);
    writer.branch(&[0x0F, 0x84], "completed");
    writer.bytes(&[0xA1]);
    writer.u32(mana_address);
    writer.bytes(&[0x85, 0xC0]);
    writer.branch(&[0x0F, 0x84], "completed");
    writer.bytes(&[0x8B, 0x0D]);
    writer.u32(mana_saved);
    writer.bytes(&[0x89, 0x08]);

    // Publish completion only after the full-map overrides are restored.
    writer.label("completed");
    writer.bytes(&[0xC7, 0x05]);
    writer.u32(result);
    writer.u32(1);
    writer.label("cleanup");
    writer.bytes(&[0x83, 0xC4, 0x08, 0x61, 0x9D]);
    writer.label("continue_original");
    writer.bytes(original);
    writer.jump(return_address)?;
    writer.finish()
}

fn magic_context(process: &LiveProcess) -> Result<(u32, u32), String> {
    let build = process.read_only_build();
    let (update_rva, dispatch_rva) =
        magic_entries(build).ok_or("当前版本没有匹配的收集魔法入口")?;
    let base = process.base;
    let update = base.checked_add(update_rva).ok_or("更新位置无效")?;
    let dispatcher = base.checked_add(dispatch_rva).ok_or("施法位置无效")?;
    if process
        .read_bytes(dispatcher, RESOURCE_DISPATCH_PREFIX.len())
        .ok()
        .as_deref()
        != Some(RESOURCE_DISPATCH_PREFIX)
    {
        return Err("收集魔法与本局施法入口不一致".into());
    }
    if build == Some(ctw_memory::STEAM_27594712) {
        // Match the call to MCollect::Cast and the two-argument return, not
        // just a compiler prologue shared by other game methods.
        if process.read_bytes(dispatcher + 0x878, 5).ok().as_deref()
            != Some(&[0xe8, 0x23, 0x7e, 0x14, 0])
            || process.read_bytes(dispatcher + 0xe2c, 3).ok().as_deref() != Some(&[0xc2, 8, 0])
        {
            return Err("本局施法入口未匹配收集魔法，请核对游戏版本".into());
        }
    }
    let layout = ctw_game::read_layout::ReadLayout::for_build(build);
    let world = read_u32(process, base + layout.world)
        .filter(|w| ctw_game::valid_runtime_pointer(*w as i32))
        .ok_or("当前世界未就绪")?;
    let game = read_u32(process, base + layout.game)
        .filter(|g| ctw_game::valid_runtime_pointer(*g as i32))
        .ok_or("当前游戏未就绪")?;
    if read_u32(process, game.wrapping_add(0x30)) != Some(world) {
        return Err("游戏和世界不匹配，请重新读取".into());
    }
    Ok((update, dispatcher))
}

fn valid_update(build: Option<u32>, base: u32, bytes: &[u8]) -> bool {
    current_magic_build(build)
        && matches_masked_prefix(bytes, GAME_UPDATE_PREFIX, GAME_UPDATE_MASK)
        && (build != Some(ctw_memory::STEAM_27594712)
            || Some(u32::from_le_bytes(bytes[7..11].try_into().unwrap()))
                == base.checked_add(0xeb3970))
}

fn validate_current_magic_entry(process: &LiveProcess) -> Result<(u32, u32), String> {
    let (update, dispatcher) = magic_context(process)?;
    let bytes = process
        .read_bytes(update, GAME_UPDATE_PREFIX.len())
        .map_err(|e| e.to_string())?;
    if !valid_update(process.read_only_build(), process.base, &bytes) {
        return Err("本局收集魔法更新入口正被占用或版本不符".into());
    }
    Ok((update, dispatcher))
}

fn validate_magic_entry_for_request(process: &LiveProcess) -> Result<(), String> {
    let (update, _) = magic_context(process)?;
    let bytes = process
        .read_bytes(update, GAME_UPDATE_PREFIX.len())
        .map_err(|e| e.to_string())?;
    if valid_update(process.read_only_build(), process.base, &bytes) {
        return Ok(());
    }
    let state = MAGIC_COLLECT_CONTROLLER
        .lock()
        .map_err(|_| "收集魔法状态不可用")?;
    if state.as_ref().is_some_and(|c| {
        c.pid == process.pid
            && c.base == process.base
            && c.site == update
            && c.patch == bytes
            && valid_update(process.read_only_build(), process.base, &c.original)
    }) {
        return Ok(());
    }
    Err("收集魔法入口已变化，未提交施法".into())
}

fn install_magic_collect_controller(
    process: &mut LiveProcess,
    item: u32,
) -> Result<(u32, u32), String> {
    let pid = process.pid;
    let base = process.base;
    let world_session = super::world_session::source(process)
        .ok_or_else(|| "当前世界身份不可读，拒绝接入收集魔法".to_string())?;
    let mut state = MAGIC_COLLECT_CONTROLLER
        .lock()
        .map_err(|_| "收集魔法控制器锁不可用")?;
    if state
        .as_ref()
        .is_some_and(|current| current.pid == pid && current.base == base)
    {
        let (site, patch, controller_world) = state
            .as_ref()
            .map(|current| {
                (
                    current.site,
                    current.patch.clone(),
                    current.world_session.clone(),
                )
            })
            .expect("收集魔法控制器已确认存在");
        let actual = process
            .read_bytes(site, patch.len())
            .map_err(|error| format!("收集魔法挂载点读取失败：{error}"))?;
        if actual != patch {
            return Err("收集魔法控制器挂载点已变化，请重启游戏后重试".into());
        }
        if controller_world != world_session {
            dispose_magic_collect_controller_locked(process, &mut state)?;
        } else if let Some(current) = state.as_mut() {
            let request = queue_address(current.data, QUEUE_REQUEST, "收集魔法请求")?;
            require_idle_queue_request(read_u32(process, request))?;
            if !matches!(read_u32(process, current.data + QUEUE_RESULT), Some(0 | 1)) {
                return Err("上一条收集魔法请求仍在等待游戏确认，请勿重复提交".into());
            }
            return Ok((current.data, current.cave));
        }
    } else if state.is_some() {
        // The old process is gone. Its remote allocation cannot be safely
        // touched from the new process, so only discard local bookkeeping.
        *state = None;
    }

    // The first request leaves the Game::Update hook installed so subsequent
    // requests can reuse the same queue. Validate the original entry only
    // after the reuse path has had a chance to return. Otherwise the second
    // request sees our own JMP patch and is incorrectly rejected as a version
    // mismatch.
    let (site, dispatcher) = validate_current_magic_entry(process)?;

    let original = process
        .read_bytes(site, GAME_UPDATE_PREFIX.len())
        .map_err(|error| format!("读取 Game::Update 入口失败：{error}"))?;
    if !valid_update(process.read_only_build(), base, &original) {
        return Err("Game::Update 入口在接入前发生变化".into());
    }
    let cave = process
        .allocate_executable(CONTROLLER_ALLOC_SIZE)
        .map_err(|error| format!("分配收集魔法 code cave 失败：{error}"))?;
    let data = cave
        .checked_add(CONTROLLER_DATA_OFFSET)
        .ok_or_else(|| "收集魔法控制器数据地址溢出".to_string())?;
    let code = match build_magic_collect_code(
        cave,
        data,
        dispatcher,
        base + ctw_game::read_layout::ReadLayout::for_build(process.read_only_build()).game,
        site + original.len() as u32,
        &original,
    ) {
        Ok(code) => code,
        Err(error) => {
            let _ = process.free(cave);
            return Err(error);
        }
    };
    if code.len() >= CONTROLLER_DATA_OFFSET as usize {
        let _ = process.free(cave);
        return Err("收集魔法 code cave 代码区超过数据区边界".into());
    }
    if process.write_bytes(cave, &code).is_err()
        || process
            .write_bytes(
                data,
                &vec![0u8; CONTROLLER_ALLOC_SIZE - CONTROLLER_DATA_OFFSET as usize],
            )
            .is_err()
        || process.read_bytes(cave, code.len()).ok().as_deref() != Some(code.as_slice())
    {
        let _ = process.free(cave);
        return Err("收集魔法 code cave 写入或读回失败".into());
    }
    if let Err(error) = write_u32(process, data + QUEUE_ITEM, item) {
        let _ = process.free(cave);
        return Err(format!("收集魔法资源槽写入失败：{error}"));
    }

    let displacement = match i32::try_from(i64::from(cave) - i64::from(site + 5)) {
        Ok(value) => value,
        Err(_) => {
            let _ = process.free(cave);
            return Err("收集魔法 code cave 与 Game::Update 距离超出范围".into());
        }
    };
    let mut patch = vec![0xE9];
    patch.extend_from_slice(&displacement.to_le_bytes());
    patch.extend(std::iter::repeat_n(0x90, original.len() - 5));

    let _cave_lock = super::CAVE_CODE_LOCK
        .lock()
        .map_err(|_| "游戏 code cave 写入锁不可用")?;
    let pause = match process.suspend() {
        Ok(pause) => pause,
        Err(error) => {
            let _ = process.free(cave);
            return Err(format!("挂起游戏线程失败：{error}"));
        }
    };
    let actual = process.read_bytes(site, original.len()).ok();
    if actual.as_deref() != Some(original.as_slice()) {
        drop(pause);
        let _ = process.free(cave);
        return Err("收集魔法 Game::Update 入口在挂载前已变化，未执行写入".into());
    }
    let patched = super::write_cave_site(process, site, &patch)
        && process.read_bytes(site, patch.len()).ok() == Some(patch.clone());
    if !patched {
        let restored = restore_magic_collect_site(process, site, &original, &patch).is_ok();
        drop(pause);
        if restored && process.free(cave).is_ok() {
            return Err("收集魔法 Game::Update 挂载失败，已恢复原指令".into());
        }
        *state = Some(MagicCollectController {
            pid,
            base,
            world_session,
            cave,
            data,
            site,
            original,
            patch,
        });
        return Err("收集魔法 Game::Update 挂载失败，未能完整恢复，已保留现场".into());
    }
    drop(pause);
    *state = Some(MagicCollectController {
        pid,
        base,
        world_session,
        cave,
        data,
        site,
        original,
        patch,
    });
    Ok((data, cave))
}

fn restore_magic_collect_site(
    process: &mut LiveProcess,
    site: u32,
    original: &[u8],
    patch: &[u8],
) -> Result<(), String> {
    let current = process
        .read_bytes(site, original.len())
        .map_err(|error| format!("读取收集魔法挂载点失败：{error}"))?;
    if current == original {
        return Ok(());
    }
    if current != patch {
        return Err("收集魔法挂载点已被其他代码改变，拒绝覆盖".into());
    }
    if !super::write_cave_site(process, site, original) {
        return Err("收集魔法 Game::Update 原指令写回失败".into());
    }
    let restored = process
        .read_bytes(site, original.len())
        .map_err(|error| format!("读取收集魔法恢复结果失败：{error}"))?;
    if restored == original {
        Ok(())
    } else {
        Err("收集魔法 Game::Update 原指令读回不一致".into())
    }
}

fn dispose_magic_collect_controller_locked(
    process: &mut LiveProcess,
    state: &mut Option<MagicCollectController>,
) -> Result<(), String> {
    let Some(controller) = state.as_ref() else {
        return Ok(());
    };
    if controller.pid != process.pid || controller.base != process.base {
        *state = None;
        return Ok(());
    }
    let _cave_lock = super::CAVE_CODE_LOCK
        .lock()
        .map_err(|_| "游戏 code cave 写入锁不可用")?;
    let pause = process
        .suspend()
        .map_err(|error| format!("挂起游戏线程失败：{error}"))?;
    let restored = restore_magic_collect_site(
        process,
        controller.site,
        &controller.original,
        &controller.patch,
    );
    drop(pause);
    if let Err(error) = restored {
        return Err(format!("收集魔法 Game::Update 原指令恢复失败：{error}"));
    }
    if let Err(error) = process.free(controller.cave) {
        return Err(format!("释放收集魔法 code cave 失败：{error}"));
    }
    *state = None;
    Ok(())
}

fn dispose_magic_collect_controller(process: &mut LiveProcess) -> Result<(), String> {
    let mut state = MAGIC_COLLECT_CONTROLLER
        .lock()
        .map_err(|_| "收集魔法控制器锁不可用")?;
    dispose_magic_collect_controller_locked(process, &mut state)
}

/// Restore a live game-thread hook before the desktop process exits.
///
/// The controller is reused between casts in one world and released on exit.
pub(super) fn dispose_magic_collect_controller_on_exit() {
    let Ok(_operation_lock) = MAGIC_COLLECT_LOCK.lock() else {
        return;
    };
    let Ok(mut process) = LiveProcess::attach(super::GAME_EXE) else {
        return;
    };
    let _ = dispose_magic_collect_controller(&mut process);
}

fn validate_map_dimensions(width: usize, height: usize) -> Result<(), String> {
    if width == 0 || height == 0 {
        return Err("当前地图尺寸无效，无法选择收集魔法目标".into());
    }
    if width > i32::MAX as usize || height > i32::MAX as usize {
        return Err("当前地图尺寸超出坐标范围".into());
    }
    width
        .checked_mul(MAP_CELL_SIZE)
        .and_then(|stride| stride.checked_mul(height))
        .ok_or_else(|| "地图读取范围溢出".to_string())?;
    Ok(())
}

fn validate_collect_coordinates(
    col: i32,
    row: i32,
    width: usize,
    height: usize,
) -> Result<(), String> {
    validate_map_dimensions(width, height)?;
    if col < 0 || row < 0 || col as usize >= width || row as usize >= height {
        return Err("坐标超出当前地图范围".into());
    }
    Ok(())
}

fn validate_full_map_dimensions(width: usize, height: usize) -> Result<(), String> {
    validate_map_dimensions(width, height)?;
    let center_col =
        i32::try_from((width - 1) / 2).map_err(|_| "地图中心坐标超出范围".to_string())?;
    let center_row =
        i32::try_from((height - 1) / 2).map_err(|_| "地图中心坐标超出范围".to_string())?;
    // The center minimizes the radius needed to cover the whole map. Do this
    // before reading the map payload so an unsafe request fails early.
    full_map_radius(center_col, center_row, width, height).map(|_| ())
}

fn read_u32<M: ctw_memory::MemorySource>(process: &M, address: u32) -> Option<u32> {
    let bytes = process.read(address, 4).ok()?;
    (bytes.len() == 4).then(|| u32::from_le_bytes(bytes.try_into().unwrap()))
}

fn write_u32<M: ctw_memory::MemorySource>(
    process: &mut M,
    address: u32,
    value: u32,
) -> Result<(), String> {
    process
        .write(address, &value.to_le_bytes())
        .map_err(|error| error.to_string())
}

fn queue_address(data: u32, offset: u32, label: &str) -> Result<u32, String> {
    data.checked_add(offset)
        .ok_or_else(|| format!("共享队列地址溢出：{label}"))
}

fn require_idle_queue_request(request: Option<u32>) -> Result<(), String> {
    match request {
        Some(0) => Ok(()),
        Some(_) => Err("上一条收集魔法请求仍在等待游戏线程处理，请稍后重试".into()),
        None => Err("收集魔法请求状态无法读取，请刷新当前地图状态".into()),
    }
}

fn validate_collect_request_session(
    expected_pid: Option<u32>,
    expected_world_session: Option<&str>,
) -> Result<(u32, &str), String> {
    let pid = expected_pid
        .filter(|value| *value != 0)
        .ok_or_else(|| "缺少收集魔法请求进程标识，请刷新当前地图状态".to_string())?;
    let token = expected_world_session
        .filter(|value| value.len() == 64)
        .filter(|value| {
            value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        })
        .ok_or_else(|| "缺少或无效的收集魔法请求世界标识，请刷新当前地图状态".to_string())?;
    Ok((pid, token))
}

fn resource_slot(items: &[ctw_game::Item]) -> Result<u32, String> {
    items
        .iter()
        .find(|item| item.name_en.eq_ignore_ascii_case("mcollect"))
        .map(|item| item.slot)
        .ok_or_else(|| "当前世界没有找到游戏原生 mcollect 资源槽".into())
}

// Cache only the record identity. Re-check the keys and offsets each time.
static COLLECT_RECORD: Mutex<Option<(u32, String, u32)>> = Mutex::new(None);
pub(super) fn remember_collect(pid: u32, world: &str, record: u32) {
    if let Ok(mut saved) = COLLECT_RECORD.lock() {
        *saved = Some((pid, world.to_owned(), record));
    }
}

fn collect_fields(process: &mut LiveProcess) -> Result<(u32, u32), String> {
    let token = super::world_session::source(process).ok_or("请先进入存档")?;
    let cached = COLLECT_RECORD.lock().ok().and_then(|s| {
        s.as_ref()
            .filter(|(pid, world, _)| *pid == process.pid && *world == token)
            .map(|t| t.2)
    });
    let base = process.base;
    let item = if let Some(found) =
        cached.and_then(|r| Game::new(process, base).magic_item_at("magic_collect", r))
    {
        found
    } else {
        let record = ctw_game::scan_magic_items_parallel(super::GAME_EXE, 8)?
            .into_iter()
            .find(|item| item.id == "magic_collect")
            .ok_or("没有定位到收集魔法参数")?
            .record;
        if super::world_session::source(process).as_deref() != Some(&token) {
            return Err("当前世界已切换，请刷新法术目录".into());
        }
        let checked = Game::new(process, base)
            .magic_item_at("magic_collect", record)
            .ok_or("收集魔法参数已变化")?;
        remember_collect(process.pid, &token, checked.record);
        checked
    };
    let mana = item
        .fields
        .iter()
        .find(|field| field.name == "use_mana" && field.kind == "int")
        .map(|field| field.address)
        .ok_or_else(|| "收集魔法的 use_mana 参数未定位".to_string())?;
    let radius = item
        .fields
        .iter()
        .find(|field| field.name == "radius" && field.kind == "int")
        .map(|field| field.address)
        .ok_or_else(|| "收集魔法的 radius 参数未定位".to_string())?;
    Ok((mana, radius))
}

fn map_cell_empty(payload: &[u8], stride: usize, col: usize, row: usize) -> bool {
    let Some(row_offset) = row.checked_mul(stride) else {
        return false;
    };
    let Some(cell_offset) = col.checked_mul(MAP_CELL_SIZE) else {
        return false;
    };
    let Some(offset) = row_offset.checked_add(cell_offset) else {
        return false;
    };
    let Some(end) = offset.checked_add(MAP_CELL_SIZE) else {
        return false;
    };
    if end > payload.len() {
        return false;
    }
    let front = u32::from_le_bytes(payload[offset..offset + 4].try_into().unwrap()) & 0xFFFF;
    let inner = u16::from_le_bytes(payload[offset + 2..offset + 4].try_into().unwrap());
    let flags = u32::from_le_bytes(payload[offset + 8..offset + 12].try_into().unwrap());
    front == 0xFFFF && inner == 0xFFFF && flags & 0x10002 == 0
}

fn find_empty_target(
    process: &mut LiveProcess,
    data: u32,
    width: usize,
    height: usize,
) -> Result<(i32, i32), String> {
    validate_map_dimensions(width, height)?;
    let stride = width
        .checked_mul(MAP_CELL_SIZE)
        .ok_or_else(|| "地图行长度溢出".to_string())?;
    let size = stride
        .checked_mul(height)
        .ok_or_else(|| "地图读取范围溢出".to_string())?;
    let payload = process
        .read_bytes(data, size)
        .map_err(|error| format!("读取地图目标区域失败：{error}"))?;
    let center_col = (width - 1) / 2;
    let center_row = (height - 1) / 2;
    if map_cell_empty(&payload, stride, center_col, center_row) {
        return Ok((center_col as i32, center_row as i32));
    }
    for distance in 1..width.max(height) {
        let left = center_col.saturating_sub(distance);
        let right = (center_col + distance).min(width - 1);
        let top = center_row.saturating_sub(distance);
        let bottom = (center_row + distance).min(height - 1);
        for col in left..=right {
            if map_cell_empty(&payload, stride, col, top) {
                return Ok((col as i32, top as i32));
            }
            if bottom != top && map_cell_empty(&payload, stride, col, bottom) {
                return Ok((col as i32, bottom as i32));
            }
        }
        for row in (top + 1)..bottom {
            if map_cell_empty(&payload, stride, left, row) {
                return Ok((left as i32, row as i32));
            }
            if right != left && map_cell_empty(&payload, stride, right, row) {
                return Ok((right as i32, row as i32));
            }
        }
    }
    Err("地图中没有可用于施放收集魔法的空格".into())
}

fn ceil_sqrt(value: u64) -> u64 {
    let mut low = 0u64;
    let mut high = 1u64 << 32;
    while low < high {
        let middle = low + (high - low) / 2;
        if u128::from(middle) * u128::from(middle) >= u128::from(value) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    low
}

/// Compute the minimum radius that covers every map cell from one target.
/// Kept separate from the native request path so the full-map operation can
/// be tested without connecting to the game process.
fn full_map_radius(col: i32, row: i32, width: usize, height: usize) -> Result<i32, String> {
    validate_map_dimensions(width, height)?;
    if col < 0 || row < 0 {
        return Err("当前地图尺寸或目标坐标无效".into());
    }
    if col as usize >= width || row as usize >= height {
        return Err("收集魔法目标超出当前地图范围".into());
    }
    let far_x = i64::from(col).max(width as i64 - 1 - i64::from(col));
    let far_y = i64::from(row).max(height as i64 - 1 - i64::from(row));
    let squared = far_x
        .checked_mul(far_x)
        .and_then(|value| value.checked_add(far_y.checked_mul(far_y)?))
        .ok_or_else(|| "全图收集半径计算溢出".to_string())?;
    // ceil(sqrt(squared)) with integer arithmetic, avoiding rounding at large maps.
    let root =
        i64::try_from(ceil_sqrt(squared as u64)).map_err(|_| "全图收集半径计算溢出".to_string())?;
    let radius = root
        .checked_add(2)
        .ok_or_else(|| "全图收集半径计算溢出".to_string())?;
    let radius = i32::try_from(radius).map_err(|_| "全图收集半径超出坐标范围".to_string())?;
    if radius > MAX_FULL_MAP_RADIUS {
        return Err(format!(
            "当前地图需要半径 {radius}，超过安全上限 {MAX_FULL_MAP_RADIUS}"
        ));
    }
    Ok(radius)
}

type QueueFieldSpec = (u32, u32, &'static str);
type QueueFieldSnapshot = (u32, u32, &'static str);

fn validate_queue_field_specs(fields: &[QueueFieldSpec]) -> Result<(), String> {
    if fields.is_empty() {
        return Err("收集魔法队列字段为空".into());
    }
    let mut offsets = Vec::with_capacity(fields.len());
    for &(offset, _, label) in fields {
        if offset == QUEUE_REQUEST {
            return Err(format!("收集魔法队列字段不能覆盖请求标志：{label}"));
        }
        if offsets.contains(&offset) {
            return Err(format!("收集魔法队列字段重复：{label}"));
        }
        offsets.push(offset);
    }
    Ok(())
}

fn validate_collect_queue_request(
    flags: u32,
    mana_address: u32,
    radius_address: u32,
    radius_value: i32,
) -> Result<(), String> {
    let supported_flags = NO_MANA | RADIUS_OVERRIDE;
    if flags & !supported_flags != 0 {
        return Err("收集魔法请求包含未知标志".into());
    }
    if flags & RADIUS_OVERRIDE != 0 {
        if radius_address == 0 {
            return Err("全图收集魔法半径地址无效".into());
        }
        if radius_value <= 0 || radius_value > MAX_FULL_MAP_RADIUS {
            return Err("全图收集魔法半径超出安全范围".into());
        }
    }
    if flags & NO_MANA != 0 && mana_address == 0 {
        return Err("收集魔法法力地址无效".into());
    }
    Ok(())
}

fn collect_result_status(
    result: Option<u32>,
    request: Option<u32>,
) -> Result<Option<bool>, String> {
    let Some(value) = result else {
        return Ok(None);
    };
    if value == u32::MAX {
        return Ok(None);
    }
    if request != Some(0) {
        return Err("收集魔法结果已出现，但请求标志仍未清零".into());
    }
    Ok(Some(value & 0xFF != 0))
}

fn restore_queue_fields<M: ctw_memory::MemorySource>(
    process: &mut M,
    previous: &[QueueFieldSnapshot],
) -> Result<(), String> {
    let mut failures = Vec::new();
    for &(address, value, label) in previous.iter().rev() {
        if let Err(error) = write_u32(process, address, value) {
            failures.push(format!("{label}写入失败：{error}"));
            continue;
        }
        if read_u32(process, address) != Some(value) {
            failures.push(format!("{label}读回不一致"));
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("；"))
    }
}

fn write_queue_fields_transactional<M: ctw_memory::MemorySource>(
    process: &mut M,
    data: u32,
    fields: &[QueueFieldSpec],
) -> Result<Vec<QueueFieldSnapshot>, String> {
    validate_queue_field_specs(fields)?;
    let mut previous = Vec::with_capacity(fields.len());
    for &(offset, _, label) in fields {
        let address = queue_address(data, offset, label)?;
        let value =
            read_u32(process, address).ok_or_else(|| format!("无法读取共享队列字段：{label}"))?;
        previous.push((address, value, label));
    }

    for (index, &(address, _, label)) in previous.iter().enumerate() {
        let value = fields[index].1;
        let write_error = write_u32(process, address, value).err();
        let readback_ok = read_u32(process, address) == Some(value);
        if let Some(error) = write_error {
            let rollback = restore_queue_fields(process, &previous);
            return Err(match rollback {
                Ok(()) => format!("写入共享队列字段失败：{label}：{error}，已回滚"),
                Err(rollback) => {
                    format!("写入共享队列字段失败：{label}：{error}，回滚失败：{rollback}")
                }
            });
        }
        if !readback_ok {
            let rollback = restore_queue_fields(process, &previous);
            return Err(match rollback {
                Ok(()) => format!("共享队列字段读回不一致：{label}，已回滚"),
                Err(rollback) => format!("共享队列字段读回不一致：{label}，回滚失败：{rollback}"),
            });
        }
    }
    Ok(previous)
}

fn rollback_queue_fields_if_idle<M: ctw_memory::MemorySource>(
    process: &mut M,
    data: u32,
    previous: &[QueueFieldSnapshot],
) -> Result<(), String> {
    let request = queue_address(data, QUEUE_REQUEST, "收集魔法请求")?;
    match read_u32(process, request) {
        Some(0) => {}
        Some(_) => return Err("收集魔法请求仍在等待游戏线程处理，暂不回滚队列字段".into()),
        None => return Err("收集魔法请求状态无法读取，暂不回滚队列字段".into()),
    }
    restore_queue_fields(process, previous)
}

fn report_unsubmitted_queue_failure(
    process: &mut LiveProcess,
    data: u32,
    previous: &[QueueFieldSnapshot],
    error: String,
) -> String {
    match rollback_queue_fields_if_idle(process, data, previous) {
        Ok(()) => format!("{error}，已回滚队列字段"),
        Err(rollback) => format!("{error}，{rollback}"),
    }
}

fn collect_failure_reply(error: String) -> serde_json::Value {
    let pending_previous = error.contains("上一条收集魔法请求仍在等待");
    let result_uncertain = error.contains("结果不确定")
        || error.contains("处理期间当前世界已变化")
        || error.contains("完成后世界已变化");
    let request_pending = !pending_previous
        && (error.contains("请求标志仍未清零")
            || error.contains("收集魔法请求仍在等待游戏线程处理"));
    let submitted = request_pending
        || result_uncertain
        || error.contains("游戏更新线程没有确认")
        || error.contains("游戏拒绝了该位置的收集魔法");
    let rolled_back = error.contains("已回滚");
    json!({
        "ok": false,
        "submitted": submitted,
        "confirmed": false,
        "rolled_back": rolled_back,
        "retry_safe": !pending_previous && !result_uncertain && (!submitted || rolled_back),
        "error": error
    })
}

fn ensure_map_session(
    process: &mut LiveProcess,
    expected_world_session: &str,
    expected_root: u32,
) -> Result<(), String> {
    if super::world_session::source(process).as_deref() != Some(expected_world_session) {
        return Err("当前世界已变化，请刷新地图状态".into());
    }
    if current_world_root(process) != Some(expected_root) {
        return Err("地图根对象已变化，请刷新地图状态".into());
    }
    Ok(())
}

fn queue_collect(
    process: &mut LiveProcess,
    item: u32,
    col: i32,
    row: i32,
    flags: u32,
    mana_address: u32,
    radius_address: u32,
    radius_value: i32,
    expected_world_session: &str,
    expected_root: u32,
) -> Result<(), String> {
    validate_collect_queue_request(flags, mana_address, radius_address, radius_value)?;
    ensure_map_session(process, expected_world_session, expected_root)?;
    validate_magic_entry_for_request(process)?;
    let (data, _) = install_magic_collect_controller(process, item)?;
    ensure_map_session(process, expected_world_session, expected_root)?;
    let request = queue_address(data, QUEUE_REQUEST, "收集魔法请求")?;
    let result = queue_address(data, QUEUE_RESULT, "收集魔法结果")?;
    let operation = (|| -> Result<(), String> {
        require_idle_queue_request(read_u32(process, request))?;
        let fields = [
            (QUEUE_RESULT, u32::MAX, "收集魔法结果"),
            (QUEUE_ITEM, item, "收集魔法物品"),
            (QUEUE_X, col as u32, "收集魔法横坐标"),
            (QUEUE_Y, row as u32, "收集魔法纵坐标"),
            (QUEUE_FLAGS, flags, "收集魔法标志"),
            (QUEUE_MANA_ADDRESS, mana_address, "收集魔法法力地址"),
            (QUEUE_RADIUS_ADDRESS, radius_address, "收集魔法半径地址"),
            (QUEUE_RADIUS_VALUE, radius_value as u32, "收集魔法半径"),
            (QUEUE_MANA_SAVED, 0, "收集魔法法力备份"),
            (QUEUE_RADIUS_SAVED, 0, "收集魔法半径备份"),
        ];
        let previous = write_queue_fields_transactional(process, data, &fields)?;
        if let Err(error) = ensure_map_session(process, expected_world_session, expected_root) {
            return Err(report_unsubmitted_queue_failure(
                process,
                data,
                &previous,
                format!("当前世界在收集魔法提交前已变化：{error}"),
            ));
        }
        if let Err(error) = write_u32(process, request, 1) {
            return Err(report_unsubmitted_queue_failure(
                process, data, &previous, error,
            ));
        }
        // A fast frame can consume the request before our first read. Never
        // overwrite the saved spell values while the game is processing them.
        if !matches!(read_u32(process, request), Some(0 | 1)) {
            return Err("收集魔法提交结果不确定，请核对后再操作".into());
        }
        let deadline = Instant::now() + Duration::from_millis(1500);
        loop {
            if ensure_map_session(process, expected_world_session, expected_root).is_err() {
                return Err(
                    "收集魔法请求处理期间当前世界已变化，结果不确定，未执行队列回滚".into(),
                );
            }
            match collect_result_status(read_u32(process, result), read_u32(process, request)) {
                Ok(Some(true)) => return Ok(()),
                Ok(Some(false)) => {
                    return match rollback_queue_fields_if_idle(process, data, &previous) {
                        Ok(()) => Err("游戏拒绝了该位置的收集魔法，已回滚队列字段".into()),
                        Err(error) => Err(format!("游戏拒绝了该位置的收集魔法，回滚失败：{error}")),
                    };
                }
                Ok(None) => {}
                Err(error) => {
                    return match rollback_queue_fields_if_idle(process, data, &previous) {
                        Ok(()) => Err(format!("{error}，已回滚队列字段")),
                        Err(rollback) => Err(format!("{error}，{rollback}")),
                    };
                }
            }
            if Instant::now() >= deadline {
                return Err(
                    "游戏更新线程没有确认收集魔法请求，结果不确定，请先查看游戏内效果".into(),
                );
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    })();
    operation
}

fn prepare_process(
    expected_pid: Option<u32>,
    expected_world_session: Option<&str>,
) -> Result<(LiveProcess, u32, u32, usize, usize), String> {
    let (expected_pid, expected_world_session) =
        validate_collect_request_session(expected_pid, expected_world_session)?;
    let mut process =
        LiveProcess::attach(super::GAME_EXE).map_err(|error| format!("连接游戏失败：{error}"))?;
    if expected_pid != process.pid {
        return Err("游戏进程已变化，请刷新法术目录".into());
    }
    let actual_world_session = super::world_session::source(&mut process);
    if actual_world_session.as_deref() != Some(expected_world_session) {
        return Err("当前世界已变化，请刷新法术目录".into());
    }
    validate_magic_entry_for_request(&process)?;
    let base = process.base;
    let (data, root, width, height, _, _) = super::map_dimensions(&mut process, base)?;
    if current_world_root(&mut process) != Some(root) {
        return Err("地图在读取期间发生切换，请重试".into());
    }
    Ok((process, data, root, width as usize, height as usize))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn cast_magic_collect(
    col: i32,
    row: i32,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
) -> serde_json::Value {
    let Ok(_lock) = MAGIC_COLLECT_LOCK.try_lock() else {
        return json!({"ok": false, "submitted": false, "error": "上一条收集魔法仍在处理，请稍后再试"});
    };
    let result = (|| -> Result<serde_json::Value, String> {
        let (mut process, _data, root, width, height) =
            prepare_process(expected_pid, expected_world_session.as_deref())?;
        validate_collect_coordinates(col, row, width, height)?;
        let expected_world_session = expected_world_session
            .as_deref()
            .ok_or_else(|| "缺少收集魔法请求世界标识，请刷新当前地图状态".to_string())?;
        ensure_map_session(&mut process, expected_world_session, root)?;
        let base = process.base;
        let inventory = Game::new(&mut process, base).read_items(None)?;
        let item = resource_slot(&inventory)?;
        let before = receipt::Sample::read(&mut process, root, &inventory);
        queue_collect(
            &mut process,
            item,
            col,
            row,
            0,
            0,
            0,
            0,
            expected_world_session,
            root,
        )?;
        let receipt = before.and_then(|sample| sample.finish(&mut process, root));
        ensure_map_session(&mut process, expected_world_session, root)
            .map_err(|error| format!("收集魔法请求完成后世界已变化，结果不确定：{error}"))?;
        Ok(json!({
            "ok": true,
            "col": col,
            "row": row,
            "resource": "mcollect", "receipt":receipt,
            "pid": process.pid,
            "world_session": expected_world_session,
            "submitted": true,
            "confirmed": true,
            "rolled_back": false,
            "retry_safe": true
        }))
    })();
    result.unwrap_or_else(collect_failure_reply)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn cast_magic_collect_full_map(
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
) -> serde_json::Value {
    let Ok(_lock) = MAGIC_COLLECT_LOCK.try_lock() else {
        return json!({"ok": false, "submitted": false, "error": "上一条收集魔法仍在处理，请稍后再试"});
    };
    let result = (|| -> Result<serde_json::Value, String> {
        let (mut process, data, root, width, height) =
            prepare_process(expected_pid, expected_world_session.as_deref())?;
        validate_full_map_dimensions(width, height)?;
        let (col, row) = find_empty_target(&mut process, data, width, height)?;
        let radius = full_map_radius(col, row, width, height)?;
        let (mana, radius_address) = collect_fields(&mut process)?;
        let expected_world_session = expected_world_session
            .as_deref()
            .ok_or_else(|| "缺少收集魔法请求世界标识，请刷新当前地图状态".to_string())?;
        ensure_map_session(&mut process, expected_world_session, root)?;
        let base = process.base;
        let inventory = Game::new(&mut process, base).read_items(None)?;
        let item = resource_slot(&inventory)?;
        let before = receipt::Sample::read(&mut process, root, &inventory);
        queue_collect(
            &mut process,
            item,
            col,
            row,
            NO_MANA | RADIUS_OVERRIDE,
            mana,
            radius_address,
            radius,
            expected_world_session,
            root,
        )?;
        let receipt = before.and_then(|sample| sample.finish(&mut process, root));
        ensure_map_session(&mut process, expected_world_session, root)
            .map_err(|error| format!("收集魔法请求完成后世界已变化，结果不确定：{error}"))?;
        Ok(json!({
            "ok": true,
            "col": col,
            "row": row,
            "radius": radius,
            "resource": "mcollect", "receipt":receipt,
            "pid": process.pid,
            "world_session": expected_world_session,
            "submitted": true,
            "confirmed": true,
            "rolled_back": false,
            "retry_safe": true
        }))
    })();
    result.unwrap_or_else(collect_failure_reply)
}

#[cfg(test)]
#[path = "magic_collect_tests.rs"]
mod tests;
