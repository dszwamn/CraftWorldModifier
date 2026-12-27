use ctw_game::recipes::{uses_steam_275_recipe_layout, RecipeGrid, GRID_SIZE};
use ctw_game::Game;
use ctw_memory::LiveProcess;

pub(crate) mod native;

const EMPLACE_RVA: u32 = 0x342480;
const EMPLACE_PREFIX: &[u8] = &[
    0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x0C, 0x8B, 0x45, 0x08, 0x56, 0x8B, 0xF1,
];
const REQUEST: u32 = 0x120;
const TARGET: u32 = 0x124;
const COUNT: u32 = 0x128;
const ENTRIES: u32 = 0x130;
const RESULT: u32 = 0x178;

// Separate from the Python controller's 0x1000-byte protocol area.
const STAGING_RECIPE: u32 = 0x1000;
const STAGING_VECTOR: u32 = STAGING_RECIPE + 0x4C;
const OWNER: u32 = 0x1100;
const QUEUE_RESULT_PENDING: u32 = u32::MAX;
const DIRECT_STAGE_SIZE: usize = 0x1000;
const DIRECT_STAGE_VECTOR: u32 = 0x100;
const DIRECT_STAGE_CAPACITY: usize = GRID_SIZE;

fn read_u32(process: &LiveProcess, address: u32) -> Result<u32, String> {
    process
        .read_bytes(address, 4)
        .map_err(|err| err.to_string())?
        .as_slice()
        .try_into()
        .map(u32::from_le_bytes)
        .map_err(|_| "配方队列字段长度无效".into())
}

fn write_verified(process: &mut LiveProcess, address: u32, bytes: &[u8]) -> Result<(), String> {
    process
        .write_bytes(address, bytes)
        .map_err(|err| err.to_string())?;
    if process.read_bytes(address, bytes.len()).ok().as_deref() != Some(bytes) {
        return Err(format!("配方队列字段回读不一致：0x{address:X}"));
    }
    Ok(())
}

fn ensure_queue_idle(request: u32) -> Result<(), String> {
    if request == 0 {
        Ok(())
    } else {
        Err("上一条配方请求仍在等待游戏处理，请先等待它完成".into())
    }
}

fn queue_result_error(result: u32) -> Option<String> {
    match result {
        1 | QUEUE_RESULT_PENDING => None,
        code => Some(format!("游戏拒绝配方扩容请求，返回码 {code}")),
    }
}

#[derive(Clone)]
struct RecipeQueueSnapshot {
    target: [u8; 4],
    count: [u8; 4],
    entries: [u8; GRID_SIZE * 8],
    result: [u8; 4],
}

impl RecipeQueueSnapshot {
    fn capture(process: &LiveProcess, data: u32) -> Result<Self, String> {
        let bytes = |address, length| {
            process
                .read_bytes(address, length)
                .map_err(|err| err.to_string())
        };
        Ok(Self {
            target: bytes(data + TARGET, 4)?
                .try_into()
                .map_err(|_| "配方队列目标字段长度无效")?,
            count: bytes(data + COUNT, 4)?
                .try_into()
                .map_err(|_| "配方队列数量字段长度无效")?,
            entries: bytes(data + ENTRIES, GRID_SIZE * 8)?
                .try_into()
                .map_err(|_| "配方队列材料字段长度无效")?,
            result: bytes(data + RESULT, 4)?
                .try_into()
                .map_err(|_| "配方队列结果字段长度无效")?,
        })
    }

    fn restore(&self, process: &mut LiveProcess, data: u32) -> bool {
        [
            (data + TARGET, self.target.as_slice()),
            (data + COUNT, self.count.as_slice()),
            (data + ENTRIES, self.entries.as_slice()),
            (data + RESULT, self.result.as_slice()),
        ]
        .into_iter()
        .all(|(address, bytes)| write_verified(process, address, bytes).is_ok())
    }
}

pub(super) struct RecipeStaging {
    pid: u32,
    base: u32,
    world: String,
    cave: u32,
    owner: [u8; 16],
    pending: bool,
}

impl RecipeStaging {
    fn data(&self) -> u32 {
        self.cave + ctw_game::cave::DATA_OFFSET
    }

    fn matches(&self, process: &LiveProcess, world: &str) -> bool {
        self.pid == process.pid
            && self.base == process.base
            && self.world == world
            && process
                .read_bytes(self.data() + OWNER, self.owner.len())
                .is_ok_and(|bytes| bytes == self.owner)
    }
}

fn world_token(revision: &str) -> Option<&str> {
    let mut parts = revision.splitn(3, ':');
    let _pid = parts.next()?;
    let world = parts.next()?;
    (!world.is_empty()).then_some(world)
}

fn validate_growth_input(
    capacity: usize,
    current: &[String; GRID_SIZE],
    grid: &[String; GRID_SIZE],
    entries: &[(u32, u32)],
) -> Result<(), String> {
    if entries.is_empty() || entries.len() > GRID_SIZE {
        return Err("扩容材料数超出九宫格范围".into());
    }
    if entries.len() <= capacity {
        return Err(format!("当前配方已有空间为 {capacity} 格，无需扩容"));
    }
    if current.iter().filter(|value| !value.is_empty()).count() > capacity {
        return Err("当前配方材料数量超过已记录容量".into());
    }
    let mut represented = [false; GRID_SIZE];
    for &(resource, slot) in entries {
        let _ = resource;
        let Some(index) = slot.checked_sub(1).map(|value| value as usize) else {
            return Err("材料格位无效".into());
        };
        if index >= GRID_SIZE || represented[index] || grid[index].is_empty() {
            return Err("材料格位无效或与九宫格不一致".into());
        }
        represented[index] = true;
    }
    if grid
        .iter()
        .enumerate()
        .any(|(index, value)| !value.is_empty() != represented[index])
    {
        return Err("扩容材料与九宫格不一致".into());
    }
    Ok(())
}

fn wait_for_recipe(process: &LiveProcess, data: u32) -> Result<(), String> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        let result = read_u32(process, data + RESULT)?;
        if let Some(error) = queue_result_error(result) {
            return Err(error);
        }
        if result == 1 {
            // A completed request must also clear the request flag. If the
            // flag remains set, the result belongs to an unfinished or
            // concurrent request and the staging vector cannot be reused.
            if read_u32(process, data + REQUEST)? == 0 {
                return Ok(());
            }
        }
        if std::time::Instant::now() >= deadline {
            return Err(
                "游戏尚未确认配方扩容完成，暂存请求状态不确定，请重新进入存档后再试".into(),
            );
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
}

fn stage_recipe(
    process: &mut LiveProcess,
    staging: &mut RecipeStaging,
    entries: &[(u32, u32)],
) -> Result<(), String> {
    let data = staging.data();
    if staging.pending {
        wait_for_recipe(process, data)?;
        staging.pending = false;
    }
    let mut payload = [0u8; GRID_SIZE * 8];
    for (entry, &(resource, slot)) in payload.chunks_exact_mut(8).zip(entries) {
        entry[..4].copy_from_slice(&resource.to_le_bytes());
        entry[4..].copy_from_slice(&slot.to_le_bytes());
    }
    {
        let _pause = process.suspend().map_err(|err| err.to_string())?;
        let base = process.base;
        Game::new(process, base).validate_staging_material_buffer(data + STAGING_VECTOR)?;
        ensure_queue_idle(read_u32(process, data + REQUEST)?)?;
        let snapshot = RecipeQueueSnapshot::capture(process, data)?;
        let field = |offset, value: u32| (data + offset, value.to_le_bytes());
        let setup = (|| {
            for (address, bytes) in [
                field(TARGET, data + STAGING_RECIPE),
                field(COUNT, entries.len() as u32),
                field(RESULT, QUEUE_RESULT_PENDING),
            ] {
                write_verified(process, address, &bytes)?;
            }
            write_verified(process, data + ENTRIES, &payload)?;
            write_verified(process, data + REQUEST, &1u32.to_le_bytes())
        })();
        if let Err(error) = setup {
            let request = read_u32(process, data + REQUEST).ok();
            if request == Some(0) {
                staging.pending = false;
                if !snapshot.restore(process, data) {
                    return Err(format!("{error}，且配方队列字段回滚未确认"));
                }
            } else {
                staging.pending = true;
                return Err(format!("{error}，配方队列状态不确定，请重新进入存档后再试"));
            }
            return Err(error);
        }
        staging.pending = true;
    }
    wait_for_recipe(process, data)?;
    staging.pending = false;
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
enum GrowthPath {
    LegacyQueue,
    DirectStage,
    GameArray,
}

fn growth_path(build: Option<u32>) -> Result<GrowthPath, String> {
    match build {
        None => Ok(GrowthPath::LegacyQueue),
        Some(ctw_memory::STEAM_27594712) => Ok(GrowthPath::GameArray),
        Some(ctw_memory::STEAM_27501645) if uses_steam_275_recipe_layout(build) => {
            Ok(GrowthPath::DirectStage)
        }
        Some(version) => Err(format!("Steam {version} 尚未核对配方扩容，原配方未改动")),
    }
}

pub(super) fn growth_support(p: &LiveProcess) -> Result<&'static str, String> {
    Ok(match growth_path(p.read_only_build())? {
        GrowthPath::GameArray => {
            native::available(p)?;
            "native"
        }
        GrowthPath::DirectStage => "direct",
        GrowthPath::LegacyQueue => "legacy",
    })
}

pub(crate) fn commit_reserved<M: ctw_memory::MemorySource>(
    game: &mut Game<'_, M>,
    stage: &crate::slot_storage::Stage,
    before: &RecipeGrid,
    grid: &[String; GRID_SIZE],
    entries: &[(u32, u32)],
) -> Result<RecipeGrid, String> {
    validate_growth_input(before.capacity(), &before.grid, grid, entries)?;
    if game.read_recipe_grid(&before.name)? != *before {
        return Err("配方已更改，请重新打开".into());
    }
    game.validate_recipe_reservation(before, stage.header, stage.data)?;
    crate::slot_storage::prepare_recipe(game, stage, entries)?;
    game.commit_grown_recipe(before, grid, stage.header)
        .map_err(|e| {
            if e.staging_reusable {
                if let Err(message) = crate::slot_storage::release_recipe(game, stage) {
                    return format!("{}，{message}", e.message);
                }
            }
            e.message
        })
}

pub(super) fn grow_and_save(
    process: &mut LiveProcess,
    slot: &mut Option<RecipeStaging>,
    before: &RecipeGrid,
    grid: &[String; GRID_SIZE],
    entries: &[(u32, u32)],
    output_count: Option<u32>,
    world_session: Option<&str>,
) -> Result<(RecipeGrid, Option<String>), String> {
    validate_growth_input(before.capacity(), &before.grid, grid, entries)?;
    match growth_path(process.read_only_build())? {
        GrowthPath::GameArray => native::save(
            process,
            before,
            grid,
            entries,
            output_count,
            world_session
                .filter(|s| !s.is_empty())
                .ok_or("请先进入已加载的世界")?,
        ),
        other => grow_legacy(process, slot, before, grid, entries, other).map(|r| (r, None)),
    }
}

fn grow_legacy(
    process: &mut LiveProcess,
    slot: &mut Option<RecipeStaging>,
    before: &RecipeGrid,
    grid: &[String; GRID_SIZE],
    entries: &[(u32, u32)],
    path: GrowthPath,
) -> Result<RecipeGrid, String> {
    if path == GrowthPath::GameArray
        || process.read_only_build() == Some(ctw_memory::STEAM_27594712)
    {
        return Err("当前版本不能使用旧配方队列".to_owned());
    }
    if path == GrowthPath::DirectStage {
        let cave = process
            .allocate_executable(DIRECT_STAGE_SIZE)
            .map_err(|error| format!("无法分配配方材料暂存区：{error}"))?;
        let buffer = cave + DIRECT_STAGE_VECTOR;
        let data: Vec<u8> = entries
            .iter()
            .flat_map(|(resource, slot)| [resource.to_le_bytes(), slot.to_le_bytes()])
            .flatten()
            .collect();
        let end = buffer.checked_add(data.len() as u32).ok_or_else(|| {
            let _ = process.free(cave);
            "配方材料暂存区地址溢出".to_string()
        })?;
        let capacity_end = buffer
            .checked_add((DIRECT_STAGE_CAPACITY * 8) as u32)
            .ok_or_else(|| {
                let _ = process.free(cave);
                "配方材料暂存容量地址溢出".to_string()
            })?;
        let header = [buffer, end, capacity_end]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>();
        let mut can_release_stage = true;
        let result = (|| -> Result<RecipeGrid, String> {
            let _pause = process
                .suspend()
                .map_err(|error| format!("无法暂停游戏：{error}"))?;
            write_verified(process, buffer, &data)?;
            write_verified(process, cave, &header)?;
            let base = process.base;
            let mut game = Game::new(process, base);
            game.commit_grown_recipe(before, grid, cave)
                .map_err(|error| {
                    // An unconfirmed rollback may leave the recipe pointing here.
                    can_release_stage = error.staging_reusable;
                    error.message
                })
        })();
        if result.is_err() && can_release_stage {
            let _ = process.free(cave);
        }
        return result;
    }

    let _queue_lock = super::NATIVE_QUEUE_LOCK
        .lock()
        .map_err(|_| "游戏原生请求队列正在退出")?;
    let base = process.base;
    if !process
        .read_bytes(base + EMPLACE_RVA, EMPLACE_PREFIX.len())
        .is_ok_and(|bytes| bytes == EMPLACE_PREFIX)
    {
        return Err("当前游戏的配方扩容入口未通过验证，原配方未写入".into());
    }
    let world = world_token(&before.revision(process.pid))
        .ok_or("当前配方版本缺少世界标识，请重新读取九宫格")?
        .to_owned();
    if slot
        .as_ref()
        .is_some_and(|staging| !staging.matches(process, &world))
    {
        *slot = None;
    }
    let retained = slot.as_ref().map(|staging| staging.cave);
    let (cave, installed) =
        super::cave_install_sites(process, retained, &super::HOOK_SITE_BYTES[..1])?;
    let staged = (|| {
        if slot.is_none() {
            let owner = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|err| err.to_string())?
                .as_nanos()
                .to_le_bytes();
            let new_staging = RecipeStaging {
                pid: process.pid,
                base,
                world: world.clone(),
                cave,
                owner,
                pending: false,
            };
            process
                .write_bytes(new_staging.data() + STAGING_VECTOR, &[0; 12])
                .map_err(|err| err.to_string())?;
            process
                .write_bytes(new_staging.data() + OWNER, &owner)
                .map_err(|err| err.to_string())?;
            *slot = Some(new_staging);
        }
        let staging = slot.as_mut().ok_or("暂存向量未准备好")?;
        stage_recipe(process, staging, entries)?;
        Ok::<_, String>(staging.data() + STAGING_VECTOR)
    })();
    // The result can be written before the game thread returns to original
    // code. Restore the entry but retain the allocation for this process.
    if !super::detach_cave_sites(process, &installed) {
        *slot = None;
        return Err("未能确认游戏更新入口已恢复，原配方未写入".into());
    }
    let stage_header = match staged {
        Ok(value) => value,
        Err(error) => {
            // A timed-out native request has an unknown completion state. Keep
            // the pending marker so a later call resolves it before reuse.
            if !slot.as_ref().is_some_and(|staging| staging.pending) {
                *slot = None;
            }
            return Err(error);
        }
    };
    let _pause = match process.suspend() {
        Ok(value) => value,
        Err(error) => {
            *slot = None;
            return Err(error.to_string());
        }
    };
    let mut game = Game::new(process, base);
    game.commit_grown_recipe(before, grid, stage_header)
        .map_err(|error| {
            if !error.staging_reusable {
                *slot = None;
            }
            error.message
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_grid() -> [String; GRID_SIZE] {
        Default::default()
    }

    #[test]
    fn steam_27594712_never_falls_back_to_legacy_growth() {
        assert_eq!(
            growth_path(Some(ctw_memory::STEAM_27594712)),
            Ok(GrowthPath::GameArray)
        );
    }

    #[test]
    fn growth_keeps_existing_paths_separate_from_unverified_steam_builds() {
        assert_eq!(
            growth_path(Some(ctw_memory::STEAM_27501645)),
            Ok(GrowthPath::DirectStage)
        );
        assert_eq!(growth_path(None), Ok(GrowthPath::LegacyQueue));
        assert!(growth_path(Some(ctw_memory::STEAM_27408575)).is_err());
        assert!(growth_path(Some(u32::MAX)).is_err());
    }

    #[test]
    fn growth_input_requires_exact_nonempty_slots_and_real_growth() {
        let current = empty_grid();
        let mut target = empty_grid();
        target[0] = "wood".into();
        target[8] = "stone".into();
        assert!(validate_growth_input(1, &current, &target, &[(1, 1), (2, 9)]).is_ok());
        assert!(validate_growth_input(2, &current, &target, &[(1, 1), (2, 9)]).is_err());
        assert!(validate_growth_input(1, &current, &target, &[(1, 1), (2, 1)]).is_err());
        assert!(validate_growth_input(1, &current, &target, &[(1, 1)]).is_err());

        let mut incomplete = target.clone();
        incomplete[8].clear();
        assert!(validate_growth_input(1, &current, &incomplete, &[(1, 1), (2, 9)]).is_err());
    }

    #[test]
    fn staging_world_token_is_bound_to_the_revision() {
        assert_eq!(world_token("42:abc123:recipe"), Some("abc123"));
        assert_eq!(world_token("42::recipe"), None);
        assert_eq!(world_token("bad"), None);
        assert_ne!(
            world_token("42:world-a:recipe"),
            world_token("42:world-b:recipe")
        );
    }

    #[test]
    fn queue_rejects_busy_requests_and_explicit_failure_codes() {
        assert!(ensure_queue_idle(0).is_ok());
        assert!(ensure_queue_idle(1).is_err());
        assert!(queue_result_error(QUEUE_RESULT_PENDING).is_none());
        assert!(queue_result_error(1).is_none());
        assert!(queue_result_error(0).is_some());
        assert!(queue_result_error(2).is_some());
    }
}
