use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const REQUEST: u32 = 0x3C0;
const RESULT: u32 = 0x3C4;
const STATUS: u32 = 0x3C8;
const NAME: u32 = 0x3CC;
const LENGTH: u32 = 0x3E4;
const X: u32 = 0x3E8;
const Y: u32 = 0x3EC;
const MIRROR_X: u32 = 0x3F0;
const MIRROR_Y: u32 = 0x3F4;
const FORCE: u32 = 0x3F8;
const STRING_BUFFER: u32 = 0x500;
const DELETE_REQUEST: u32 = 0x420;
const DELETE_RESULT: u32 = 0x424;
const DELETE_STATUS: u32 = 0x428;
const DELETE_X: u32 = 0x42C;
const DELETE_Y: u32 = 0x430;
const DELETE_BLOCK: u32 = 0x434;
const DELETE_ARG14: u32 = 0x438;
const DELETE_ARG18: u32 = 0x43C;
const DELETE_ARG1C: u32 = 0x440;
const DELETE_ARG20: u32 = 0x444;
const DELETE_ARG24: u32 = 0x448;
const DELETE_ARG28: u32 = 0x44C;
const CRASH_BLOCK_RVA: u32 = 0x82ABE0;
const CRASH_BLOCK_PREFIX: &[u8] = &[0x55, 0x8B, 0xEC, 0x6A, 0xFF, 0x68];

static STRUCTURE_LOCK: Mutex<()> = Mutex::new(());
static NEXT_OBSERVATION: AtomicU64 = AtomicU64::new(1);
static OBSERVATIONS: OnceLock<Mutex<HashMap<String, StructureObservation>>> = OnceLock::new();
const MAX_LIVE_OBSERVATIONS: usize = 64;
const MAX_STRUCTURE_DIMENSION: usize = 400;

#[derive(Clone)]
struct ObservedCell {
    col: i32,
    row: i32,
    front: u16,
    ground: u16,
}

#[derive(Clone)]
struct StructureObservation {
    pid: u32,
    base: u32,
    world_session: Option<String>,
    map_signature: String,
    map_data: u32,
    root: u32,
    width: i32,
    height: i32,
    region_c0: i32,
    region_r0: i32,
    region_cols: usize,
    region_rows: usize,
    region_digest: String,
    cells: Vec<ObservedCell>,
    objects: Vec<Value>,
}

fn observations() -> &'static Mutex<HashMap<String, StructureObservation>> {
    OBSERVATIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn validate_structure_filename(raw: &str) -> Result<String, String> {
    let raw = raw.trim();
    let filename = Path::new(raw)
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| "结构文件名无效".to_string())?
        .to_string();
    if filename != raw
        || filename.is_empty()
        || !filename.is_ascii()
        || filename.len() > 0x200
        || !filename.to_ascii_lowercase().ends_with(".map")
    {
        return Err("结构文件名必须是 ASCII 的 .map 文件，且长度不超过 512 字节".into());
    }
    Ok(filename)
}

fn validate_structure_extent(
    col: i32,
    row: i32,
    structure_width: usize,
    structure_height: usize,
    map_width: i32,
    map_height: i32,
) -> Result<(), String> {
    if structure_width == 0 || structure_height == 0 {
        return Err("结构模板尺寸不能为空".into());
    }
    if structure_width > MAX_STRUCTURE_DIMENSION || structure_height > MAX_STRUCTURE_DIMENSION {
        return Err("结构模板尺寸超过安全上限".into());
    }
    if col < 0 || row < 0 {
        return Err("结构坐标不能为负数".into());
    }
    let right = col
        .checked_add(i32::try_from(structure_width).map_err(|_| "结构宽度溢出")?)
        .ok_or("结构横向范围溢出")?;
    let bottom = row
        .checked_add(i32::try_from(structure_height).map_err(|_| "结构高度溢出")?)
        .ok_or("结构纵向范围溢出")?;
    if right > map_width || bottom > map_height {
        return Err(format!(
            "结构范围超出地图：({}, {}) - ({}, {}) / 地图 {} × {}",
            col, row, right, bottom, map_width, map_height
        ));
    }
    Ok(())
}

fn prune_stale_observations(
    process: &ctw_memory::LiveProcess,
    world_session: Option<&str>,
    map_signature: &str,
) -> usize {
    let Ok(mut records) = observations().lock() else {
        return 0;
    };
    let before = records.len();
    records.retain(|_, record| {
        record.pid == process.pid
            && record.base == process.base
            && record.world_session.as_deref() == world_session
            && record.map_signature == map_signature
    });
    while records.len() > MAX_LIVE_OBSERVATIONS {
        let Some(key) = records.keys().next().cloned() else {
            break;
        };
        records.remove(&key);
    }
    before.saturating_sub(records.len())
}

/// Validate the exact changed cells recorded after placement.
///
/// The caller must provide the same set of cells, with no duplicates and no
/// extra rectangle corners. Keeping this as a pure check makes the deletion
/// boundary testable without attaching to the game process.
fn validate_delete_cells(
    expected: &[ObservedCell],
    supplied: &[Vec<i32>],
    width: i32,
    height: i32,
) -> Result<Vec<(i32, i32)>, String> {
    let supplied: Vec<(i32, i32)> = supplied
        .iter()
        .map(|cell| {
            if cell.len() != 2 {
                return Err("删除坐标必须正好包含列和行".to_string());
            }
            let pair = (cell[0], cell[1]);
            if !(0..width).contains(&pair.0) || !(0..height).contains(&pair.1) {
                return Err(format!("删除坐标超出当前地图：({}, {})", pair.0, pair.1));
            }
            Ok(pair)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let expected: Vec<(i32, i32)> = expected.iter().map(|cell| (cell.col, cell.row)).collect();
    if expected.len() != supplied.len()
        || expected.iter().any(|cell| !supplied.contains(cell))
        || supplied
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len()
            != supplied.len()
    {
        return Err("删除坐标与放置后观察记录不一致".into());
    }
    Ok(supplied)
}

fn write_u32(
    process: &mut ctw_memory::LiveProcess,
    address: u32,
    value: u32,
) -> Result<(), String> {
    process
        .write_bytes(address, &value.to_le_bytes())
        .map_err(|error| error.to_string())
}

fn write_f32(
    process: &mut ctw_memory::LiveProcess,
    address: u32,
    value: f32,
) -> Result<(), String> {
    write_u32(process, address, value.to_bits())
}

fn read_u32(process: &mut ctw_memory::LiveProcess, address: u32) -> Option<u32> {
    let bytes = process.read_bytes(address, 4).ok()?;
    (bytes.len() == 4).then(|| u32::from_le_bytes(bytes.try_into().unwrap()))
}

fn structure_dimensions(root: &Path, filename: &str) -> Result<(usize, usize), String> {
    let bytes = std::fs::read(root.join("Levels").join(filename))
        .map_err(|error| format!("结构模板读取失败：{error}"))?;
    let grid = ctw_structure::template::parse(&bytes)?;
    Ok((grid.width as usize, grid.height as usize))
}

fn read_structure_region(
    process: &mut ctw_memory::LiveProcess,
    data: u32,
    map_width: i32,
    map_height: i32,
    col: i32,
    row: i32,
    width: usize,
    height: usize,
) -> Result<Value, String> {
    let c0 = col.max(0).min(map_width - 1) as usize;
    let r0 = row.max(0).min(map_height - 1) as usize;
    let c1 = (col + width as i32).min(map_width).max(c0 as i32) as usize;
    let r1 = (row + height as i32).min(map_height).max(r0 as i32) as usize;
    let cols = c1.saturating_sub(c0);
    let rows = r1.saturating_sub(r0);
    if cols == 0 || rows == 0 {
        return Err("结构差分区域为空".into());
    }
    let stride = map_width as u32 * 32;
    let mut front = Vec::with_capacity(cols * rows);
    let mut w2 = Vec::with_capacity(cols * rows);
    let mut bg = Vec::with_capacity(cols * rows);
    let mut water = Vec::with_capacity(cols * rows);
    for source_row in r0..r1 {
        let address = data + source_row as u32 * stride + c0 as u32 * 32;
        let payload = process
            .read_bytes(address, cols * 32)
            .map_err(|error| format!("读取结构差分区域失败：{error}"))?;
        for cell in 0..cols {
            let offset = cell * 32;
            let d0 = u32::from_le_bytes(payload[offset..offset + 4].try_into().unwrap());
            front.push((d0 & 0xFFFF) as i64);
            w2.push(u16::from_le_bytes(payload[offset + 2..offset + 4].try_into().unwrap()) as i64);
            bg.push(
                i32::from_le_bytes(payload[offset + 8..offset + 12].try_into().unwrap()) as i64,
            );
            water.push((payload[offset + 12] & 31) as i64);
        }
    }
    Ok(json!({
        "r0": r0, "c0": c0, "rows": rows, "cols": cols,
        "front": front, "w2": w2, "bg": bg, "water": water
    }))
}

fn placement_mask(
    before: &Value,
    after: &Value,
    width: usize,
    height: usize,
) -> Option<Vec<String>> {
    let fields = ["w2", "front", "bg", "water"];
    let cols = before.get("cols")?.as_u64()? as usize;
    let rows = before.get("rows")?.as_u64()? as usize;
    if cols == 0 || rows == 0 || cols > width || rows > height {
        return None;
    }
    let mut values = Vec::with_capacity(fields.len());
    for field in fields {
        let before_values = before.get(field)?.as_array()?;
        let after_values = after.get(field)?.as_array()?;
        if before_values.len() != cols * rows || after_values.len() != cols * rows {
            return None;
        }
        values.push((before_values, after_values));
    }
    let mut changed = false;
    let mut result = Vec::with_capacity(height);
    for row in 0..height {
        let mut line = String::with_capacity(width);
        for col in 0..width {
            let inside = row < rows && col < cols;
            let changed_cell = inside
                && values
                    .iter()
                    .any(|(old, new)| old[row * cols + col] != new[row * cols + col]);
            changed |= changed_cell;
            line.push(if changed_cell { '1' } else { '0' });
        }
        result.push(line);
    }
    changed.then_some(result)
}

fn map_session_is_current(
    process: &ctw_memory::LiveProcess,
    map_data: u32,
    root: u32,
    width: i32,
    height: i32,
    world_width: f32,
    world_height: f32,
    expected_world_session: Option<&str>,
) -> bool {
    let Ok(mut current_process) = ctw_memory::LiveProcess::attach(super::GAME_EXE) else {
        return false;
    };
    current_process.pid == process.pid
        && current_process.base == process.base
        && super::world_session::source(&mut current_process).as_deref() == expected_world_session
        && matches!(super::resolve_map_root(), Ok((data, current_root, w, h, ww, wh))
            if (data, current_root, w, h, ww.to_bits(), wh.to_bits())
                == (map_data, root, width, height, world_width.to_bits(), world_height.to_bits()))
}

fn observed_cells(before: &Value, after: &Value) -> Result<Vec<ObservedCell>, String> {
    let cols = before
        .get("cols")
        .and_then(Value::as_u64)
        .ok_or("缺少结构宽度")? as usize;
    let rows = before
        .get("rows")
        .and_then(Value::as_u64)
        .ok_or("缺少结构高度")? as usize;
    let c0 = before
        .get("c0")
        .and_then(Value::as_i64)
        .ok_or("缺少结构列坐标")? as i32;
    let r0 = before
        .get("r0")
        .and_then(Value::as_i64)
        .ok_or("缺少结构行坐标")? as i32;
    if after.get("cols") != before.get("cols")
        || after.get("rows") != before.get("rows")
        || after.get("c0") != before.get("c0")
        || after.get("r0") != before.get("r0")
    {
        return Err("结构前后快照范围不一致".into());
    }
    let get = |region: &Value, field: &str| -> Result<Vec<u16>, String> {
        let array = region
            .get(field)
            .and_then(Value::as_array)
            .ok_or("结构快照字段缺失")?;
        if array.len() != rows.checked_mul(cols).ok_or("结构快照范围溢出")? {
            return Err("结构快照字段长度不一致".into());
        }
        array
            .iter()
            .map(|value| {
                value
                    .as_u64()
                    .and_then(|x| u16::try_from(x).ok())
                    .ok_or_else(|| "结构快照方块无效".into())
            })
            .collect()
    };
    let before_front = get(before, "front")?;
    let before_ground = get(before, "w2")?;
    let after_front = get(after, "front")?;
    let after_ground = get(after, "w2")?;
    let mut cells = Vec::new();
    for index in 0..rows * cols {
        if before_front[index] == after_front[index] && before_ground[index] == after_ground[index]
        {
            continue;
        }
        // CrashBlock cannot target an individual layer. A changed cell is
        // safe only when every nonempty layer was introduced by placement.
        if (after_front[index] != 0xffff && before_front[index] != 0xffff)
            || (after_ground[index] != 0xffff && before_ground[index] != 0xffff)
            || after_front[index] == 1388
            || after_ground[index] == 1388
        {
            return Err(format!(
                "结构格 ({}, {}) 包含原有方块或服务标记，无法定向安全删除",
                c0 + (index % cols) as i32,
                r0 + (index / cols) as i32
            ));
        }
        if after_front[index] == 0xffff && after_ground[index] == 0xffff {
            return Err("放置过程清除了原有方块，不能按结构格删除".into());
        }
        cells.push(ObservedCell {
            col: c0 + (index % cols) as i32,
            row: r0 + (index / cols) as i32,
            front: after_front[index],
            ground: after_ground[index],
        });
    }
    Ok(cells)
}

fn structure_object_snapshot() -> Result<Vec<Value>, String> {
    let scan = super::world_objects::scan_map_world_objects(Some(false));
    if scan.get("ok").and_then(Value::as_bool) != Some(true)
        || scan
            .get("transient_failures")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            != 0
    {
        return Err("独立对象扫描未完成".into());
    }
    scan.get("entities")
        .and_then(Value::as_array)
        .cloned()
        .ok_or_else(|| "独立对象扫描结果无效".into())
}

fn value_digest(value: &Value) -> Result<String, String> {
    let bytes = serde_json::to_vec(value).map_err(|error| format!("结构观察摘要失败：{error}"))?;
    Ok(super::save_snapshots::digest(&bytes))
}

fn region_metadata(value: &Value) -> Result<(i32, i32, usize, usize, String), String> {
    let c0 = value
        .get("c0")
        .and_then(Value::as_u64)
        .ok_or("缺少区域列坐标")? as i32;
    let r0 = value
        .get("r0")
        .and_then(Value::as_u64)
        .ok_or("缺少区域行坐标")? as i32;
    let cols = value
        .get("cols")
        .and_then(Value::as_u64)
        .ok_or("缺少区域宽度")? as usize;
    let rows = value
        .get("rows")
        .and_then(Value::as_u64)
        .ok_or("缺少区域高度")? as usize;
    if cols == 0 || rows == 0 {
        return Err("结构观察区域为空".into());
    }
    Ok((c0, r0, cols, rows, value_digest(value)?))
}

fn added_objects(before: &[Value], after: &[Value]) -> Result<Vec<Value>, String> {
    let addresses: std::collections::HashSet<&str> = before
        .iter()
        .map(|value| {
            value
                .get("address")
                .and_then(Value::as_str)
                .ok_or("原对象缺少地址")
        })
        .collect::<Result<_, _>>()?;
    let mut result = Vec::new();
    for object in after {
        let address = object
            .get("address")
            .and_then(Value::as_str)
            .ok_or("新增对象缺少地址")?;
        if !addresses.contains(address) {
            result.push(object.clone());
        }
    }
    Ok(result)
}

fn matching_object_addresses(observed: &[Value], live: &[Value]) -> Result<Vec<String>, String> {
    let mut seen = std::collections::HashSet::new();
    let mut addresses = Vec::with_capacity(observed.len());
    for object in observed {
        let address = object
            .get("address")
            .and_then(Value::as_str)
            .ok_or("观察对象缺少地址")?;
        if !seen.insert(address) {
            return Err("观察对象地址重复".into());
        }
        let current = live
            .iter()
            .find(|value| value.get("address").and_then(Value::as_str) == Some(address))
            .ok_or_else(|| format!("观察对象已消失：{address}"))?;
        for key in ["id", "col", "row", "vtable"] {
            if object.get(key) != current.get(key) {
                return Err(format!("观察对象字段已变化：{address} / {key}"));
            }
        }
        addresses.push(address.to_string());
    }
    Ok(addresses)
}

fn observed_object_targets(objects: &[Value]) -> Result<(Vec<Vec<i32>>, Vec<String>), String> {
    let mut cells = Vec::with_capacity(objects.len());
    let mut addresses = Vec::with_capacity(objects.len());
    let mut seen = std::collections::HashSet::new();
    for object in objects {
        let raw = object
            .get("address")
            .and_then(Value::as_str)
            .ok_or("结构关联对象缺少地址")?;
        let trimmed = raw.trim();
        let digits = trimmed
            .strip_prefix("0x")
            .or_else(|| trimmed.strip_prefix("0X"))
            .unwrap_or(trimmed);
        let address =
            u32::from_str_radix(digits, 16).map_err(|_| "结构关联对象地址无效".to_string())?;
        if !ctw_game::valid_runtime_pointer(address as i32) || !seen.insert(address) {
            return Err("结构关联对象地址无效或重复".into());
        }
        let col = object
            .get("col")
            .and_then(Value::as_i64)
            .and_then(|value| i32::try_from(value).ok())
            .ok_or("结构关联对象列坐标无效")?;
        let row = object
            .get("row")
            .and_then(Value::as_i64)
            .and_then(|value| i32::try_from(value).ok())
            .ok_or("结构关联对象行坐标无效")?;
        cells.push(vec![col, row]);
        addresses.push(format!("0x{address:08x}"));
    }
    Ok((cells, addresses))
}

fn delete_observed_cell(
    process: &mut ctw_memory::LiveProcess,
    cell: &ObservedCell,
) -> Result<usize, String> {
    let mut requests = 0usize;
    for _ in 0..2 {
        let (data, _root, width, _height, _, _) = super::resolve_map_root()?;
        let before = read_tile_pair(process, data, width, cell.col, cell.row)?;
        if requests == 0 && before != (cell.front, cell.ground) {
            return Err(format!(
                "结构格 ({}, {}) 已变化，已停止删除",
                cell.col, cell.row
            ));
        }
        if before == (0xFFFF, 0xFFFF) {
            break;
        }
        let result = delete_one_cell(process, cell.col, cell.row, -1)?;
        if result.get("ok").and_then(Value::as_bool) != Some(true) {
            return Err(result
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("游戏未确认结构格已删除")
                .to_string());
        }
        let after = read_tile_pair(process, data, width, cell.col, cell.row)?;
        if after == before {
            return Err(format!("结构格 ({}, {}) 删除后未变化", cell.col, cell.row));
        }
        requests += 1;
    }
    let (data, _root, width, _height, _, _) = super::resolve_map_root()?;
    if read_tile_pair(process, data, width, cell.col, cell.row)? != (0xFFFF, 0xFFFF) {
        return Err(format!(
            "结构格 ({}, {}) 仍有方块，已停止后续删除",
            cell.col, cell.row
        ));
    }
    Ok(requests)
}

fn read_tile_pair(
    process: &mut ctw_memory::LiveProcess,
    data: u32,
    width: i32,
    col: i32,
    row: i32,
) -> Result<(u16, u16), String> {
    let address = data + row as u32 * width as u32 * 32 + col as u32 * 32;
    let raw = process
        .read_bytes(address, 4)
        .map_err(|error| error.to_string())?;
    Ok((
        u16::from_le_bytes([raw[0], raw[1]]),
        u16::from_le_bytes([raw[2], raw[3]]),
    ))
}

fn delete_one_cell(
    process: &mut ctw_memory::LiveProcess,
    col: i32,
    row: i32,
    block_id: i32,
) -> Result<Value, String> {
    let _queue_lock = super::NATIVE_QUEUE_LOCK
        .lock()
        .map_err(|_| "游戏原生请求队列正在退出")?;
    let (data, _root, width, height, _, _) = super::resolve_map_root()?;
    if !(0..width).contains(&col) || !(0..height).contains(&row) {
        return Err("结构单元坐标超出当前地图范围".into());
    }
    let before = read_tile_pair(process, data, width, col, row)?;
    if before.0 == 0xFFFF && before.1 == 0xFFFF {
        return Err("目标格为空，拒绝调用原生破坏流程".into());
    }
    if before.0 == 1388 || before.1 == 1388 {
        return Err("目标格是 service_block 结构标记，需要走结构实体清理流程".into());
    }
    if process
        .read_bytes(process.base + CRASH_BLOCK_RVA, CRASH_BLOCK_PREFIX.len())
        .ok()
        != Some(CRASH_BLOCK_PREFIX.to_vec())
    {
        return Err("当前版本的原生 CrashBlock 入口未通过校验".into());
    }
    let queue = super::portal_director::ensure_update_queue_data(process)?;
    if read_u32(process, queue + DELETE_REQUEST).unwrap_or(1) != 0 {
        return Err("上一条结构删除请求仍在等待处理".into());
    }
    write_u32(process, queue + DELETE_X, col as u32)?;
    write_u32(process, queue + DELETE_Y, row as u32)?;
    write_u32(process, queue + DELETE_BLOCK, block_id as u32)?;
    for offset in [
        DELETE_ARG14,
        DELETE_ARG18,
        DELETE_ARG1C,
        DELETE_ARG20,
        DELETE_ARG24,
    ] {
        write_u32(process, queue + offset, 0)?;
    }
    write_u32(process, queue + DELETE_ARG28, 1)?;
    write_u32(process, queue + DELETE_RESULT, u32::MAX)?;
    write_u32(process, queue + DELETE_STATUS, u32::MAX)?;
    write_u32(process, queue + DELETE_REQUEST, 1)?;
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        let status = read_u32(process, queue + DELETE_STATUS).unwrap_or(u32::MAX);
        if status != u32::MAX {
            let after = read_tile_pair(process, data, width, col, row).unwrap_or(before);
            let changed = after != before;
            return Ok(json!({
                "ok": status == 1 && changed,
                "state": if status == 1 && changed { "verified" } else { "failed" },
                "col": col, "row": row,
                "before": {"front": before.0, "ground": before.1},
                "after": {"front": after.0, "ground": after.1},
                "native": read_u32(process, queue + DELETE_RESULT).unwrap_or(0),
                "changed": changed,
                "error": if status != 1 { "游戏拒绝原生破坏请求" } else if !changed { "原生流程返回但目标格未变化" } else { "" }
            }));
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    super::portal_director::mark_native_queue_uncertain(process, queue)?;
    Err("原生结构删除请求未在游戏主线程确认".into())
}

#[tauri::command(rename_all = "snake_case")]
pub(super) fn place_structure(
    filename: String,
    col: i32,
    row: i32,
    mirror_x: f32,
    mirror_y: f32,
    force: bool,
    expected_pid: Option<u32>,
    expected_signature: Option<String>,
    expected_world_session: Option<String>,
) -> serde_json::Value {
    let Ok(_lock) = STRUCTURE_LOCK.lock() else {
        return json!({"ok": false, "error": "结构操作正在退出"});
    };
    let Ok(_queue_lock) = super::NATIVE_QUEUE_LOCK.lock() else {
        return json!({"ok": false, "error": "游戏原生请求队列正在退出"});
    };
    let result = (|| -> Result<serde_json::Value, String> {
        if let Some(error) = super::map_write_guard("请先开启地图编辑") {
            return Ok(error);
        }
        let filename = validate_structure_filename(&filename)?;
        if !mirror_x.is_finite()
            || !mirror_y.is_finite()
            || ![-1.0, 1.0].contains(&mirror_x)
            || ![-1.0, 1.0].contains(&mirror_y)
        {
            return Err("镜像参数只能为 1 或 -1".into());
        }
        let (map_data, root, width, height, world_width, world_height) = super::resolve_map_root()?;
        let game_root = super::find_game_directory().ok_or_else(|| "找不到游戏目录".to_string())?;
        if !super::local_data::file_root()
            .is_some_and(|root| super::local_data::same_directory(&root, &game_root))
        {
            return Err("模板目录与当前游戏目录不同，请在本地数据中选择当前安装目录".to_string());
        }
        if !game_root.join("Levels").join(&filename).is_file() {
            return Err(format!("结构文件不存在：{filename}"));
        }
        let (display_width, display_height) = structure_dimensions(&game_root, &filename)?;
        validate_structure_extent(col, row, display_width, display_height, width, height)?;
        let mut process = ctw_memory::LiveProcess::attach(super::GAME_EXE)
            .map_err(|error| format!("连接游戏失败：{error}"))?;
        if !ctw_memory::supports_steam_write(process.read_only_build()) {
            return Err("当前游戏版本仅支持读取，不能提交结构放置".into());
        }
        let base = process.base;
        let current = super::map_dimensions(&mut process, base)?;
        let current_world = super::world_session::source(&mut process);
        super::validate_map_write_session(
            process.pid,
            current,
            current_world.as_deref(),
            expected_pid,
            expected_signature.as_deref(),
            expected_world_session.as_deref(),
        )?;
        if current != (map_data, root, width, height, world_width, world_height) {
            return Err("放置前地图缓冲区已变化，请重新读取地图".into());
        }
        let signature = super::map_signature(map_data, width, height, world_width, world_height);
        prune_stale_observations(&process, current_world.as_deref(), &signature);
        let before_region = if display_width > 0 && display_height > 0 {
            read_structure_region(
                &mut process,
                map_data,
                width,
                height,
                col,
                row,
                display_width,
                display_height,
            )
            .ok()
        } else {
            None
        };
        // Placement evidence is a safety prerequisite. Do not submit a native
        // request if the independent-object baseline cannot be captured.
        let before_objects = structure_object_snapshot()?;
        let template_targets = super::structure_identity::read_template_object_targets(
            &game_root, &filename, col, row, mirror_x, mirror_y,
        );
        let layout = super::native_layout_profile_for_process(&mut process);
        if !layout
            .get("recognized")
            .and_then(|value| value.as_bool())
            .unwrap_or(false)
        {
            return Err(layout
                .get("error")
                .and_then(|value| value.as_str())
                .unwrap_or("布局未收录")
                .into());
        }
        let data = super::portal_director::ensure_update_queue_data(&mut process)?;
        let payload = filename.as_bytes();
        if read_u32(&mut process, data + REQUEST) != Some(0) {
            return Err("上一条结构请求仍在等待游戏处理".into());
        }
        process
            .write_bytes(data + NAME, &[0; 24])
            .map_err(|error| error.to_string())?;
        if payload.len() <= 15 {
            let mut inline = [0u8; 16];
            inline[..payload.len()].copy_from_slice(payload);
            process
                .write_bytes(data + NAME, &inline)
                .map_err(|error| error.to_string())?;
            write_u32(&mut process, data + NAME + 0x10, payload.len() as u32)?;
            write_u32(&mut process, data + NAME + 0x14, 15)?;
        } else {
            process
                .write_bytes(data + STRING_BUFFER, &[payload, &[0]].concat())
                .map_err(|error| error.to_string())?;
        }
        write_u32(&mut process, data + LENGTH, payload.len() as u32)?;
        write_f32(&mut process, data + X, col as f32)?;
        write_f32(&mut process, data + Y, row as f32)?;
        write_f32(&mut process, data + MIRROR_X, mirror_x)?;
        write_f32(&mut process, data + MIRROR_Y, mirror_y)?;
        write_u32(&mut process, data + FORCE, u32::from(force))?;
        write_u32(&mut process, data + RESULT, u32::MAX)?;
        write_u32(&mut process, data + STATUS, u32::MAX)?;
        if !map_session_is_current(
            &process,
            map_data,
            root,
            width,
            height,
            world_width,
            world_height,
            current_world.as_deref(),
        ) {
            return Err("放置前游戏或地图已变化，请重新读取后再试".into());
        }
        write_u32(&mut process, data + REQUEST, 1)?;
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut response = None;
        while Instant::now() < deadline {
            let status = read_u32(&mut process, data + STATUS).unwrap_or(u32::MAX);
            if status != u32::MAX {
                response = Some((status, read_u32(&mut process, data + RESULT).unwrap_or(0)));
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        let Some((status, native)) = response else {
            super::portal_director::mark_native_queue_uncertain(&mut process, data)?;
            return Ok(
                json!({"ok": false, "state": "unconfirmed", "submitted": true,
                "retry_safe": false,
                "error": "游戏更新线程尚未确认结构放置请求，请先刷新地图核对，勿重复提交"}),
            );
        };
        if status != 1 || native == 0 {
            return Err("游戏拒绝了结构放置请求".into());
        }
        if !map_session_is_current(
            &process,
            map_data,
            root,
            width,
            height,
            world_width,
            world_height,
            current_world.as_deref(),
        ) {
            return Ok(
                json!({"ok": false, "state": "unconfirmed", "submitted": true,
                "retry_safe": false,
                "error": "放置请求已提交，但游戏或地图已变化，无法确认结果；请先核对地图，勿重复提交"}),
            );
        }
        let after_region = before_region.as_ref().and_then(|_| {
            read_structure_region(
                &mut process,
                map_data,
                width,
                height,
                col,
                row,
                display_width,
                display_height,
            )
            .ok()
        });
        if !map_session_is_current(
            &process,
            map_data,
            root,
            width,
            height,
            world_width,
            world_height,
            current_world.as_deref(),
        ) {
            return Ok(
                json!({"ok": false, "state": "unconfirmed", "submitted": true,
                "retry_safe": false,
                "error": "读取放置结果时游戏或地图已变化；请先核对地图，勿重复提交"}),
            );
        }
        let mask = before_region
            .as_ref()
            .zip(after_region.as_ref())
            .and_then(|(before, after)| {
                placement_mask(before, after, display_width, display_height)
            });
        let readback_ok = mask.is_some();
        if !readback_ok {
            return Ok(
                json!({"ok": false, "state": "unconfirmed", "submitted": true,
                "retry_safe": false, "readback_ok": false,
                "error": "游戏已接受结构请求，但未能确认目标区域变化；请先核对地图和独立对象，勿重复提交"}),
            );
        }
        let evidence = before_region
            .as_ref()
            .zip(after_region.as_ref())
            .ok_or_else(|| "无法读取结构放置前后地图快照".to_string())
            .and_then(|(before, after)| {
                if before.get("bg") != after.get("bg") || before.get("water") != after.get("water")
                {
                    return Err("结构放置改变了背景或水，当前无法确认逐层删除".into());
                }
                observed_cells(before, after)
            })
            .and_then(|cells| {
                let before = &before_objects;
                let after = structure_object_snapshot()?;
                let added = added_objects(before, &after)?;
                let attribution = match &template_targets {
                    Ok(targets) => {
                        super::structure_identity::attribute_added_objects(before, &added, targets)?
                    }
                    Err(error) => super::structure_identity::ObjectAttribution {
                        confirmed: Vec::new(),
                        unconfirmed: added,
                        state: "unconfirmed",
                        reason: Some(error.clone()),
                    },
                };
                if cells.is_empty()
                    && attribution.confirmed.is_empty()
                    && attribution.unconfirmed.is_empty()
                {
                    return Err("放置后未识别出可删除的方块或独立对象".into());
                }
                Ok((cells, attribution))
            });
        let (
            observation_id,
            delete_error,
            object_count,
            unconfirmed_objects,
            attribution_state,
            attribution_error,
            delete_ready,
        ) = match evidence {
            Ok((cells, attribution)) => {
                let objects = attribution.confirmed;
                let unconfirmed_objects = attribution.unconfirmed;
                let attribution_state = attribution.state;
                let attribution_error = attribution.reason.clone();
                let object_count = objects.len();
                let delete_ready = !cells.is_empty()
                    && unconfirmed_objects.is_empty()
                    && attribution_state == "confirmed"
                    && (object_count == 0
                        || process.read_only_build() != Some(ctw_memory::STEAM_27501645));
                let delete_error = (!delete_ready).then(|| {
                    attribution_error.clone().unwrap_or_else(|| {
                        if object_count > 0
                            && process.read_only_build() == Some(ctw_memory::STEAM_27501645)
                        {
                            "当前版本的结构关联对象删除入口仍关闭，已保留精确观察记录".to_string()
                        } else if cells.is_empty() {
                            "未观察到可删除的结构方块".to_string()
                        } else {
                            "已保存精确观察记录，但删除前仍需完成对象归属核对".to_string()
                        }
                    })
                });
                let Some(after_region) = after_region.as_ref() else {
                    return Err("无法保存结构放置后的地图区域".into());
                };
                let (region_c0, region_r0, region_cols, region_rows, region_digest) =
                    region_metadata(after_region)?;
                let id = format!(
                    "{}-{}",
                    process.pid,
                    NEXT_OBSERVATION.fetch_add(1, Ordering::Relaxed)
                );
                let observation = StructureObservation {
                    pid: process.pid,
                    base: process.base,
                    world_session: current_world.clone(),
                    map_signature: super::map_signature(
                        map_data,
                        width,
                        height,
                        world_width,
                        world_height,
                    ),
                    map_data,
                    root,
                    width,
                    height,
                    region_c0,
                    region_r0,
                    region_cols,
                    region_rows,
                    region_digest,
                    cells,
                    objects,
                };
                match observations().lock() {
                    Ok(mut records) => {
                        // Only an observation with a complete object attribution
                        // may authorize the legacy placement rollback.
                        if delete_ready {
                            records.insert(id.clone(), observation);
                        }
                        (
                            delete_ready.then_some(id),
                            delete_error,
                            object_count,
                            unconfirmed_objects,
                            attribution_state,
                            attribution_error,
                            delete_ready,
                        )
                    }
                    Err(_) => (
                        None,
                        Some("无法保存结构观察记录".to_string()),
                        0,
                        unconfirmed_objects,
                        attribution_state,
                        attribution_error,
                        false,
                    ),
                }
            }
            Err(error) => (
                None,
                Some(error),
                0,
                Vec::new(),
                "unconfirmed",
                template_targets.as_ref().err().cloned(),
                false,
            ),
        };
        Ok(json!({
            "ok": true, "queued": true, "file": filename, "col": col, "row": row,
            "mirror_x": mirror_x, "mirror_y": mirror_y, "force": force,
            "world": format!("0x{root:X}"), "readback_ok": readback_ok,
            "mask": mask, "mask_origin_col": col, "mask_origin_row": row,
            "mask_width": display_width, "mask_height": display_height,
            "mask_source": if readback_ok { "placement-readback" } else { "unavailable" },
            "mask_confidence": if readback_ok { "exact" } else { "unverified" },
            "observation_id": observation_id, "delete_ready": delete_ready,
            "delete_error": delete_error, "observed_objects": object_count,
            "object_attribution": attribution_state,
            "expected_object_targets": template_targets.as_ref().ok().map(Vec::len),
            "unconfirmed_object_count": unconfirmed_objects.len(),
            "unconfirmed_objects": unconfirmed_objects,
            "object_attribution_error": attribution_error,
            "world_session": current_world,
            "signature": super::map_signature(map_data, width, height, world_width, world_height)
        }))
    })();
    result.unwrap_or_else(|error| json!({"ok": false, "error": error}))
}

#[tauri::command(rename_all = "snake_case")]
pub(super) fn delete_structure_cell_native(col: i32, row: i32, block_id: Option<i32>) -> Value {
    let Ok(_lock) = STRUCTURE_LOCK.lock() else {
        return json!({"ok": false, "error": "结构操作正在退出"});
    };
    if let Some(error) = super::map_write_guard("请先开启地图编辑") {
        return error;
    }
    let mut process = match ctw_memory::LiveProcess::attach(super::GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return json!({"ok": false, "state": "disconnected", "error": error.to_string()})
        }
    };
    if !ctw_memory::supports_steam_write(process.read_only_build()) {
        return json!({"ok": false, "state": "read_only", "error": "当前游戏版本仅支持读取，不能执行结构格删除"});
    }
    delete_one_cell(&mut process, col, row, block_id.unwrap_or(-1))
        .unwrap_or_else(|error| json!({"ok": false, "state": "failed", "error": error}))
}

#[tauri::command(rename_all = "snake_case")]
pub(super) fn delete_structure_complete(
    cells: Vec<Vec<i32>>,
    observation_id: Option<String>,
) -> Value {
    let Ok(_lock) = STRUCTURE_LOCK.lock() else {
        return json!({"ok": false, "error": "结构操作正在退出"});
    };
    if cells.is_empty() || observation_id.is_none() {
        return json!({"ok": false, "state": "unverified", "error": "必须提供放置后差分得到的精确结构格列表，拒绝按矩形删除"});
    }
    let mut process = match ctw_memory::LiveProcess::attach(super::GAME_EXE) {
        Ok(value) => value,
        Err(error) => {
            return json!({"ok": false, "state": "disconnected", "error": error.to_string()})
        }
    };
    let id = observation_id.unwrap();
    let observation = match observations().lock() {
        // Keep the record until a future implementation has completed and
        // verified deletion. A stale or rejected attempt must remain
        // inspectable for a safe retry or for evidence review.
        Ok(records) => records.get(&id).cloned(),
        Err(_) => None,
    };
    let Some(observation) = observation else {
        return json!({"ok": false, "state": "stale", "error": "结构观察记录已失效，请重新扫描结构"});
    };
    if observation.pid != process.pid || observation.base != process.base {
        return json!({"ok": false, "state": "stale", "error": "游戏进程已变化，请重新读取结构"});
    }
    let (map_data, root, width, height, world_width, world_height) = match super::resolve_map_root()
    {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "stale", "error": error}),
    };
    if (map_data, root, width, height)
        != (
            observation.map_data,
            observation.root,
            observation.width,
            observation.height,
        )
    {
        return json!({"ok": false, "state": "stale", "error": "当前地图已变化，请重新读取结构"});
    }
    let current_world = super::world_session::source(&mut process);
    if observation.world_session.is_none() || current_world != observation.world_session {
        return json!({"ok": false, "state": "stale", "error": "当前世界会话已变化或无法确认，请重新读取结构"});
    }
    let current_signature =
        super::map_signature(map_data, width, height, world_width, world_height);
    if current_signature != observation.map_signature {
        return json!({"ok": false, "state": "stale", "error": "当前地图签名已变化，请重新读取结构"});
    }
    prune_stale_observations(&process, current_world.as_deref(), &current_signature);
    let current_region = match read_structure_region(
        &mut process,
        map_data,
        width,
        height,
        observation.region_c0,
        observation.region_r0,
        observation.region_cols,
        observation.region_rows,
    ) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "stale", "error": error}),
    };
    match value_digest(&current_region) {
        Ok(digest) if digest == observation.region_digest => {}
        _ => {
            return json!({"ok": false, "state": "stale", "error": "结构观察区域已变化，已停止删除"})
        }
    }
    if let Err(error) = validate_delete_cells(&observation.cells, &cells, width, height) {
        return json!({"ok": false, "state": "unverified", "error": error});
    }
    for cell in &observation.cells {
        if read_tile_pair(&mut process, map_data, width, cell.col, cell.row)
            != Ok((cell.front, cell.ground))
        {
            return json!({"ok": false, "state": "stale",
                "error": format!("结构格 ({}, {}) 已变化，已停止删除", cell.col, cell.row)});
        }
    }
    let live_objects = match super::world_objects::scan_map_world_objects(Some(false)) {
        value
            if value.get("ok").and_then(Value::as_bool) == Some(true)
                && value
                    .get("transient_failures")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    == 0 =>
        {
            value
        }
        _ => {
            return json!({"ok": false, "state": "stale", "error": "独立对象扫描未完成，已停止结构删除"})
        }
    };
    let live_entities = match live_objects.get("entities").and_then(Value::as_array) {
        Some(value) => value,
        None => {
            return json!({"ok": false, "state": "stale", "error": "独立对象列表无效，已停止结构删除"})
        }
    };
    if let Err(error) = matching_object_addresses(&observation.objects, live_entities) {
        return json!({"ok": false, "state": "stale", "error": format!("结构关联对象已变化，已停止删除：{error}")});
    }
    if let Some(error) = super::map_write_guard("请先开启地图编辑") {
        return error;
    }
    if !ctw_memory::supports_steam_write(process.read_only_build()) {
        return json!({"ok": false, "state": "read_only", "error": "当前游戏版本仅支持读取，不能执行结构删除"});
    }
    if !observation.objects.is_empty()
        && process.read_only_build() == Some(ctw_memory::STEAM_27501645)
    {
        return json!({
            "ok": false,
            "state": "unsupported",
            "retry_safe": true,
            "error": "当前版本的结构关联对象删除入口仍关闭，已保留精确方块观察记录"
        });
    }

    let (object_cells, object_addresses) = match observed_object_targets(&observation.objects) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "unverified", "error": error}),
    };
    if !object_addresses.is_empty() {
        let mut object_selection = Vec::with_capacity(observation.cells.len() + object_cells.len());
        object_selection.extend(
            observation
                .cells
                .iter()
                .map(|cell| vec![cell.col, cell.row]),
        );
        object_selection.extend(object_cells);
        let result =
            super::special_entities::delete_checked(object_selection, Some(object_addresses), None);
        if result.get("ok").and_then(Value::as_bool) != Some(true) {
            return json!({"ok": false, "state": "failed", "objects": result,
                "error": result.get("error").and_then(Value::as_str)
                    .unwrap_or("结构关联对象未完成删除")});
        }
    }

    let mut native_requests = 0usize;
    for cell in &observation.cells {
        match delete_observed_cell(&mut process, cell) {
            Ok(count) => native_requests += count,
            Err(error) => {
                return json!({"ok": false, "state": "failed",
                    "deleted_cells": 0, "native_requests": native_requests,
                    "error": error});
            }
        }
    }

    let final_objects = match super::world_objects::scan_map_world_objects(Some(false)) {
        value
            if value.get("ok").and_then(Value::as_bool) == Some(true)
                && value
                    .get("transient_failures")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    == 0 =>
        {
            value
        }
        _ => {
            return json!({"ok": false, "state": "unconfirmed",
                "deleted_cells": observation.cells.len(), "native_requests": native_requests,
                "error": "方块已提交，但删除后独立对象复核失败，请刷新后核对"})
        }
    };
    let Some(final_rows) = final_objects.get("entities").and_then(Value::as_array) else {
        return json!({"ok": false, "state": "unconfirmed",
            "deleted_cells": observation.cells.len(), "native_requests": native_requests,
            "error": "方块已提交，但删除后独立对象列表缺失，请刷新后核对"});
    };
    if observation.objects.iter().any(|object| {
        let address = object.get("address").and_then(Value::as_str);
        final_rows
            .iter()
            .any(|current| current.get("address").and_then(Value::as_str) == address)
    }) {
        return json!({"ok": false, "state": "unconfirmed",
            "deleted_cells": observation.cells.len(), "native_requests": native_requests,
            "error": "方块已删除，但仍发现结构关联对象，请刷新后核对"});
    }

    if let Ok(mut records) = observations().lock() {
        records.remove(&id);
    }
    json!({"ok": true, "state": "verified",
        "deleted_count": observation.cells.len(), "deleted_cells": observation.cells.len(),
        "deleted_objects": observation.objects.len(),
        "native_requests": native_requests,
        "message": "已按精确占位删除结构方块，并核对删除独立对象"})
}

#[cfg(test)]
mod tests {
    use super::{
        added_objects, matching_object_addresses, observed_cells, observed_object_targets,
        placement_mask, region_metadata, validate_delete_cells, validate_structure_extent,
        validate_structure_filename, value_digest, ObservedCell,
    };
    use serde_json::json;

    #[test]
    fn observation_rejects_existing_layers_and_service_markers() {
        let before = json!({"c0": 2, "r0": 3, "cols": 2, "rows": 1,
            "front": [65535, 65535], "w2": [65535, 5]});
        let after = json!({"c0": 2, "r0": 3, "cols": 2, "rows": 1,
            "front": [12, 65535], "w2": [65535, 5]});
        let cells = observed_cells(&before, &after).unwrap();
        assert_eq!((cells[0].col, cells[0].row, cells[0].front), (2, 3, 12));
        let replaced = json!({"c0": 2, "r0": 3, "cols": 2, "rows": 1,
            "front": [12, 4], "w2": [65535, 5]});
        assert!(observed_cells(&before, &replaced).is_err());
        let marker = json!({"c0": 2, "r0": 3, "cols": 2, "rows": 1,
            "front": [1388, 65535], "w2": [65535, 5]});
        assert!(observed_cells(&before, &marker).is_err());
    }

    #[test]
    fn object_diff_keeps_only_new_addresses() {
        let before = vec![json!({"address": "0x10000"})];
        let after = vec![before[0].clone(), json!({"address": "0x20000"})];
        assert_eq!(
            added_objects(&before, &after).unwrap(),
            vec![after[1].clone()]
        );
        assert!(added_objects(&before, &[json!({})]).is_err());
    }

    #[test]
    fn object_identity_requires_address_type_coordinates_and_vtable() {
        let observed = vec![json!({
            "address": "0x20000",
            "id": "portal",
            "col": 4,
            "row": 8,
            "vtable": "0x1234"
        })];
        assert_eq!(
            matching_object_addresses(&observed, &observed).unwrap(),
            vec!["0x20000"]
        );

        for key in ["id", "col", "row", "vtable"] {
            let mut replaced = observed[0].clone();
            replaced[key] = match key {
                "id" => json!("other"),
                "col" | "row" => json!(99),
                _ => json!("0x9999"),
            };
            assert!(matching_object_addresses(&observed, &[replaced]).is_err());
        }
        assert!(matching_object_addresses(&observed, &[]).is_err());
        assert!(
            matching_object_addresses(&[observed[0].clone(), observed[0].clone()], &observed)
                .is_err()
        );
    }

    #[test]
    fn deletion_targets_normalize_and_reject_invalid_object_addresses() {
        let objects = vec![json!({
            "address": "0x00123456",
            "id": "portal",
            "col": 4,
            "row": 8
        })];
        let (cells, addresses) = observed_object_targets(&objects).unwrap();
        assert_eq!(cells, vec![vec![4, 8]]);
        assert_eq!(addresses, vec!["0x00123456"]);

        let mut duplicate = objects.clone();
        duplicate.push(objects[0].clone());
        assert!(observed_object_targets(&duplicate).is_err());
        assert!(observed_object_targets(&[json!({
            "address": "0x10",
            "col": 1,
            "row": 2
        })])
        .is_err());
    }

    #[test]
    fn placement_requires_a_complete_changed_snapshot() {
        let before = json!({"cols": 1, "rows": 1, "front": [65535], "w2": [65535],
            "bg": [0], "water": [0]});
        assert!(placement_mask(&before, &before, 1, 1).is_none());
        let mut changed = before.clone();
        changed["front"][0] = json!(12);
        assert_eq!(
            placement_mask(&before, &changed, 1, 1),
            Some(vec!["1".into()])
        );
        changed["w2"] = json!([]);
        assert!(placement_mask(&before, &changed, 1, 1).is_none());
    }

    #[test]
    fn observation_region_has_a_stable_content_digest() {
        let region = json!({
            "c0": 3,
            "r0": 4,
            "cols": 2,
            "rows": 1,
            "front": [12, 65535],
            "w2": [65535, 8],
            "bg": [0, 0],
            "water": [0, 0]
        });
        let metadata = region_metadata(&region).unwrap();
        assert_eq!(
            (metadata.0, metadata.1, metadata.2, metadata.3),
            (3, 4, 2, 1)
        );
        assert_eq!(metadata.4, value_digest(&region).unwrap());

        let mut changed = region.clone();
        changed["front"][1] = json!(14);
        assert_ne!(metadata.4, value_digest(&changed).unwrap());
    }

    #[test]
    fn deletion_accepts_only_the_observed_sparse_cells() {
        let expected = vec![
            ObservedCell {
                col: 2,
                row: 3,
                front: 10,
                ground: 20,
            },
            ObservedCell {
                col: 4,
                row: 3,
                front: 11,
                ground: 21,
            },
        ];
        assert_eq!(
            validate_delete_cells(&expected, &[vec![4, 3], vec![2, 3]], 10, 10).unwrap(),
            vec![(4, 3), (2, 3)]
        );
        assert!(validate_delete_cells(&expected, &[vec![2, 3]], 10, 10).is_err());
        assert!(
            validate_delete_cells(&expected, &[vec![2, 3], vec![3, 3], vec![4, 3]], 10, 10)
                .is_err()
        );
        assert!(validate_delete_cells(&expected, &[vec![2, 3], vec![2, 3]], 10, 10).is_err());
    }

    #[test]
    fn placement_filename_and_extent_are_strict_before_native_dispatch() {
        assert_eq!(
            validate_structure_filename("  portal.map ").unwrap(),
            "portal.map"
        );
        for value in ["", "../portal.map", "portal", "中文.map", "portal.map.bak"] {
            assert!(validate_structure_filename(value).is_err(), "{value}");
        }
        assert!(validate_structure_extent(10, 20, 5, 4, 20, 30).is_ok());
        assert!(validate_structure_extent(16, 20, 5, 4, 20, 30)
            .unwrap_err()
            .contains("超出地图"));
        assert!(validate_structure_extent(10, 28, 5, 4, 20, 30).is_err());
        assert!(validate_structure_extent(-1, 0, 1, 1, 20, 30).is_err());
        assert!(validate_structure_extent(0, 0, 401, 1, 500, 500).is_err());
    }
}
