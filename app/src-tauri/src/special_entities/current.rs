//! Steam 27594712. Both placement and projected copies use World::AddItemInstance.
//! Removal uses the game's pending state and never unlinks an object manually.
mod placement;
pub(crate) mod recruitment;
use super::*;
use crate::{
    world_objects::{registered_item, registered_serial},
    MapDimensions,
};
use ctw_memory::{LiveProcess, MemorySource, STEAM_27594712};
pub(crate) use placement::{placement_ready, placement_status, ItemPlacement};

type Checked<T> = std::result::Result<T, String>;
const SWITCHED: &str = "世界或目标对象已变化，请刷新地图后重新选择";
const REMOVING: u32 = 0xdc;

fn kind(id: &str) -> Checked<()> {
    policy::known(id)
        .then_some(())
        .ok_or_else(|| "该类型未列入当前游戏版本的独立对象目录".into())
}
fn check_single(before: &WorldSnapshot, id: &str) -> Checked<()> {
    kind(id)?;
    if let Some(e) = policy::protected_reason(id, &before.rows) {
        return Err(e.into());
    }
    Ok(())
}
fn world(p: &mut LiveProcess, before: &WorldSnapshot) -> Checked<MapDimensions> {
    if p.read_only_build() != Some(STEAM_27594712) || p.pid != before.runtime.pid {
        return Err(SWITCHED.into());
    }
    let dim = crate::map_dimensions(p, p.base)?;
    crate::validate_map_write_session(
        p.pid,
        dim,
        Some(&crate::world_session::identity(p.pid, p.base, dim)),
        Some(before.runtime.pid),
        Some(&before.runtime.signature),
        Some(&before.runtime.world_session),
    )?;
    Ok(dim)
}

fn layers(p: &impl MemorySource, dim: MapDimensions, col: i32, row: i32) -> Checked<[u8; 4]> {
    validate_position(col, row, dim.2, dim.3)?;
    let i = (row as u32)
        .checked_mul(dim.2 as u32)
        .and_then(|n| n.checked_add(col as u32))
        .and_then(|n| n.checked_mul(32))
        .and_then(|n| dim.0.checked_add(n))
        .ok_or(SWITCHED)?;
    p.read(i, 4)
        .map_err(|e| e.to_string())?
        .try_into()
        .map_err(|_| SWITCHED.into())
}

fn occupies(r: &Value, x: i32, y: i32) -> bool {
    (r["col"] == x && r["row"] == y)
        || (r["occupancy_state"] == "native-cell-hit"
            && r["cells"]
                .as_array()
                .is_some_and(|cells| cells.iter().any(|c| c["col"] == x && c["row"] == y)))
}
fn free(
    p: &impl MemorySource,
    dim: MapDimensions,
    before: &WorldSnapshot,
    col: i32,
    row: i32,
) -> Checked<[u8; 4]> {
    let data = layers(p, dim, col, row)?;
    if data[..2] != [255, 255] {
        return Err(format!("落点 ({col}, {row}) 有前景方块，请选择空格"));
    }
    if before.rows.iter().any(|r| occupies(r, col, row)) {
        return Err(format!("落点 ({col}, {row}) 已有独立对象，请重新选择"));
    }
    Ok(data)
}

pub(super) fn preflight_batch(
    p: &mut LiveProcess,
    before: &WorldSnapshot,
    id: &str,
    points: &[(i32, i32)],
) -> Checked<()> {
    if !policy::copyable(id) {
        return Err("该类型不支持批量放置".into());
    }
    placement_ready(p)?;
    let dim = world(p, before)?;
    registered_item(p, dim.1, id)?.ok_or("本局未读取到这种物品的唯一定义")?;
    check_free_cells(p, dim, before, points.iter().map(|&(x, y)| (id, x, y)))
}

/// Check every projected destination, including mixed-type selections,
/// before the first game request. Each individual request checks again.
pub(crate) fn preflight_copies(
    p: &mut LiveProcess,
    scene: &crate::object_review::Scene,
    copies: &[ctw_structure::object_plan::Anchor],
) -> Checked<()> {
    scene.unchanged(&crate::object_review::Scene::read(p, None)?)?;
    let before = world_snapshot(p)?;
    let placements = copies
        .iter()
        .map(|o| {
            Ok(EntityPlacement {
                id: o.id.clone(),
                col: i32::try_from(o.col).map_err(|_| SWITCHED)?,
                row: i32::try_from(o.row).map_err(|_| SWITCHED)?,
            })
        })
        .collect::<Checked<Vec<_>>>()?;
    preflight_placements(p, &before, &placements)
}

pub(super) fn preflight_placements(
    p: &mut LiveProcess,
    before: &WorldSnapshot,
    placements: &[EntityPlacement],
) -> Checked<()> {
    placement_ready(p)?;
    let dim = world(p, before)?;
    let types = placements
        .iter()
        .map(|v| v.id.as_str())
        .collect::<BTreeSet<_>>();
    for &id in &types {
        if !policy::copyable(id) {
            return Err(format!(
                "{} 不支持批量生成或复制",
                crate::world_objects::display_name(id)
            ));
        }
    }
    let definitions = crate::world_objects::registered_items(p, dim.1, types.iter().copied())?;
    if let Some(id) = types.iter().find(|&&id| !definitions.contains_key(id)) {
        return Err(format!(
            "本局缺少 {} 的唯一定义",
            crate::world_objects::display_name(id)
        ));
    }
    check_free_cells(
        p,
        dim,
        before,
        placements.iter().map(|t| (t.id.as_str(), t.col, t.row)),
    )
}

fn check_free_cells<'a>(
    p: &impl MemorySource,
    dim: MapDimensions,
    before: &WorldSnapshot,
    points: impl IntoIterator<Item = (&'a str, i32, i32)>,
) -> Checked<()> {
    // Check every source column up to the actual landing. Stationary
    // decorations may share a column but not a falling item's trajectory.
    let mut reserved = BTreeMap::new();
    for (i, (id, x, y)) in points.into_iter().enumerate() {
        let check = || -> Checked<i32> {
            kind(id)?;
            free(p, dim, before, x, y)?;
            Ok(landing(p, dim, before, id, x, y)?.map_or(y, |path| path.bottom))
        };
        let dest = check().map_err(|e| {
            format!(
                "第 {} 项（{}）{e}",
                i + 1,
                crate::world_objects::display_name(id)
            )
        })?;
        for row in y..=dest {
            if let Some(first) = reserved.insert((x, row), i + 1) {
                return Err(format!(
                    "第 {} 项与第 {first} 项的落点或下落路径在 ({x}, {row}) 重叠，请分开放置",
                    i + 1
                ));
            }
        }
    }
    Ok(())
}

fn landing(
    p: &impl MemorySource,
    dim: MapDimensions,
    before: &WorldSnapshot,
    id: &str,
    x: i32,
    y: i32,
) -> Checked<Option<DropPath>> {
    if recruitment::is_statue(id) {
        return Ok(None);
    }
    let Some(spec) = policy::rule(id) else {
        // Other template-only fixtures keep their own layout preflight.
        return drop_path(p, dim, before, x, y);
    };
    if !spec.can_fall {
        return Ok(None);
    }
    if spec.breaks_on_fall && (y + 1 >= dim.3 || layers(p, dim, x, y + 1)?[..2] == [255, 255]) {
        return Err(format!(
            "陷阱下落会损坏，({x}, {y}) 下方没有支撑，请贴地放置"
        ));
    }
    drop_path(p, dim, before, x, y)
}

// Only accept the first supported cell in the same validated column.
// An occupied anchor, open bottom or changed layer invalidates that route.
#[derive(Clone, Debug, PartialEq, Eq)]
struct DropPath {
    bottom: i32,
    tiles: Vec<[u8; 4]>,
}

fn drop_path(
    p: &impl MemorySource,
    dim: MapDimensions,
    before: &WorldSnapshot,
    x: i32,
    y: i32,
) -> Checked<Option<DropPath>> {
    validate_position(x, y, dim.2, dim.3)?;
    let mut tiles = Vec::new();
    for row in y + 1..dim.3 {
        if before.rows.iter().any(|o| occupies(o, x, row)) {
            return Ok(None);
        }
        let tile = layers(p, dim, x, row)?;
        tiles.push(tile);
        if tile[..2] != [255, 255] {
            return Ok((row > y + 1).then_some(DropPath {
                bottom: row - 1,
                tiles,
            }));
        }
    }
    Ok(None)
}

// A native return alone is not proof of a live item. Require the matching
// new serial in both lists and observe one exact delta twice.
fn addition(
    before: &WorldSnapshot,
    now: &WorldSnapshot,
    id: &str,
    x: i32,
    y: i32,
) -> Checked<(Value, u32, u32)> {
    let (object, identity) = validate_copy_transition(before, now, id, x, y, 0)?;
    let serial = identity.serial.ok_or(SWITCHED)?;
    if before.rows.iter().any(|r| r["serial"] == serial)
        || object["registered"] != true
        || object["item_id"] != id
    {
        return Err("新增对象的定义、编号或双重登记尚未确认".into());
    }
    let addr =
        u32::from_str_radix(identity.address.trim_start_matches("0x"), 16).map_err(|_| SWITCHED)?;
    Ok((object, addr, serial))
}

fn confirmed_drop(
    p: &impl MemorySource,
    dim: MapDimensions,
    before: &WorldSnapshot,
    now: &WorldSnapshot,
    id: &str,
    x: i32,
    y: i32,
    path: Option<&DropPath>,
) -> Checked<(Value, u32, u32)> {
    match addition(before, now, id, x, y) {
        Ok(value) => Ok(value),
        Err(e) => {
            if !policy::rule(id).is_some_and(|r| r.can_fall && !r.breaks_on_fall) {
                return Err(e);
            }
            let Some(expected) = path else { return Err(e) };
            let landed = addition(before, now, id, x, expected.bottom).map_err(|_| e)?;
            if drop_path(p, dim, before, x, y)?.as_ref() != Some(expected) {
                return Err("放置后下落路径已变化，请核对地图".into());
            }
            Ok(landed)
        }
    }
}

fn check_spawn(p: &mut LiveProcess, request: &ItemPlacement<'_>, created: u32) -> Checked<Value> {
    let (before, id, x, y) = (request.before, request.id, request.col, request.row);
    let original = request.original;
    let path = request.path.as_ref();
    let start = Instant::now();
    let mut seen = None;
    let mut detail = None;
    while start.elapsed() < Duration::from_millis(3600) {
        let dim = world(p, before)?;
        if layers(p, dim, x, y)? != original {
            return Err("放置期间该格图层发生变化，请检查本局地图".into());
        }
        let sample = request.snapshot(p, dim).and_then(|now| {
            let (o, address, serial) = confirmed_drop(p, dim, before, &now, id, x, y, path)?;
            if address != created || registered_serial(p, p.base, dim.1, address)? != Some(serial) {
                return Err(SWITCHED.into());
            }
            Ok((o, address, serial))
        });
        match sample {
            Ok((o, address, serial)) => {
                let actual = o["row"].as_i64().ok_or(SWITCHED)?;
                let key = (address, serial, actual);
                // Give a possible fall time to start before accepting a stationary spawn.
                if seen == Some(key)
                    && (path.is_none()
                        || actual != i64::from(y)
                        || start.elapsed() >= Duration::from_millis(250))
                {
                    return Ok(o);
                }
                seen = Some(key);
            }
            Err(e) => {
                detail = Some(e);
                seen = None;
            }
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    Err(format!(
        "游戏未确认新增的对象，请检查游戏是否暂停或切换世界。{}",
        detail.unwrap_or_default()
    ))
}

/// Use the existing in-game item creation path. The placement receipt is
/// checked by the room planner, which also includes normally hidden cave parts.
pub(crate) fn place_room_anchor(
    p: &mut LiveProcess,
    anchor: &crate::structure_sites::generation::Fixture,
) -> Result<u32, (bool, String)> {
    let dim = crate::map_dimensions(p, p.base).map_err(|e| (false, e))?;
    let before = world_snapshot_for(p, dim, true).map_err(|e| (false, e))?;
    let request = ItemPlacement::room_anchor(p, &before, anchor).map_err(|e| (false, e))?;
    crate::pets::place_world_item(p, &request)
}

pub(super) fn place(
    p: &mut LiveProcess,
    before: &WorldSnapshot,
    id: &str,
    col: i32,
    row: i32,
) -> Checked<Value> {
    let request = ItemPlacement::prepare(p, before, id, col, row)?;
    let common = &before.runtime;
    let result = match crate::pets::place_world_item(p, &request) {
        Ok(created) => check_spawn(p, &request, created),
        Err((false, error)) => return Err(error),
        Err((true, error)) => Err(error),
    };
    Ok(match result {
        Ok(o) => json!({"ok":true,"created":true,"state":"verified","submitted":true,
            "pid":common.pid,"world_session":common.world_session,"signature":common.signature,
            "runtime":runtime_json(common),"entity_id":id,"col":col,"row":row,
            "landed":o["row"]!=row,"entity":o}),
        Err(error) => json!({"ok":false,"created":false,"submitted":true,"retry_safe":false,
            "created_count":0,"pid":common.pid,"world_session":common.world_session,
            "signature":common.signature,"state":"unconfirmed","error":error}),
    })
}

fn stable_target<'a>(
    scene: &crate::object_review::Scene,
    before: &'a WorldSnapshot,
    address: u32,
) -> Checked<(&'a Value, u32)> {
    let key = canonical_pointer(&format!("0x{address:08x}"))?;
    let serial = scene
        .approved_serial(&key)
        .ok_or("所选对象缺少可移除的本局登记，请刷新")?;
    let row = before
        .rows
        .iter()
        .find(|v| {
            v["address"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case(&key))
        })
        .ok_or(SWITCHED)?;
    let id = row["id"].as_str().ok_or(SWITCHED)?;
    if !policy::removable(id) {
        return Err("主仓库、主传送门及未识别类型不能独立删除".into());
    }
    if row["serial"] != serial
        || row["registered"] != true
        || row["removable"] != true
        || row["item_id"] != id
    {
        return Err(SWITCHED.into());
    }
    Ok((row, serial))
}

pub(crate) fn check_lifecycle(p: &impl MemorySource, object: u32, item: u32) -> Checked<()> {
    if !valid(object) || !valid(item) {
        return Err(SWITCHED.into());
    }
    let raw = p.read(object, 0x1a5).map_err(|e| e.to_string())?;
    if raw.len() != 0x1a5 {
        return Err(SWITCHED.into());
    }
    let word = |offset: usize| u32::from_le_bytes(raw[offset..offset + 4].try_into().unwrap());
    // Enabled, owned, no destruction request, no bound construction block,
    // no delayed timer or outstanding fade effect. Never alter other flags.
    if raw[0x78..0x7e] != [1, 1, 0, 0, 1, 1]
        || raw[0xa6..0xa8] != [0, 0]
        || raw[0xdc] != 0
        || word(0xe0) != 0
        || word(0x108) != u32::MAX
        || word(0x164) != item
        || word(0x160) != 0
        || raw[0x1a4] != 0
    {
        return Err("对象正在离开、关联系统方块或具有活动效果，未移除".into());
    }
    Ok(())
}

fn submit_removal(p: &mut impl MemorySource, address: u32, item: u32) -> Checked<()> {
    check_lifecycle(p, address, item)?;
    mark_pending(p, address)
}

// A registered room fixture need not be a dropped Item. It uses the same
// World lifecycle, but is identified by its template, owner and instance
// serial, not by guessing an Item payload in a different concrete type.
pub(crate) fn check_room_member(p: &impl MemorySource, object: u32) -> Checked<()> {
    if !valid(object) || p.read_build() != Some(STEAM_27594712) {
        return Err(SWITCHED.into());
    }
    let common = p
        .read(object, (REMOVING + 1) as usize)
        .map_err(|e| e.to_string())?;
    if common.len() != (REMOVING + 1) as usize
        || common[0xa6] != 0
        || common[REMOVING as usize] != 0
    {
        return Err("附属对象已在移除中，未重复提交".into());
    }
    Ok(())
}

// Only a checked, game-owned template fixture can cross this boundary.
// Never forward a caller-supplied address through the general item UI.
pub(crate) fn request_room_member(
    p: &mut LiveProcess,
    member: &crate::structure_sites::Member,
) -> Checked<()> {
    let address = member.address();
    check_room_member(p, address)?;
    mark_pending(p, address)
}

fn mark_pending(p: &mut impl MemorySource, address: u32) -> Checked<()> {
    let flag = address.checked_add(REMOVING).ok_or(SWITCHED)?;
    // World::Update processes m_needRemove, unregisters the entity and
    // releases its World reference. This is the sole data change requested.
    p.write(flag, &[1]).map_err(|e| e.to_string())?;
    if p.read(flag, 1).map_err(|e| e.to_string())? != [1] {
        return Err("游戏尚未受理移除请求".into());
    }
    Ok(())
}

pub(super) fn remove(
    p: &mut LiveProcess,
    scene: &crate::object_review::Scene,
    cells: &[Vec<i32>],
    targets: &[u32],
) -> Checked<Value> {
    scene.validate_removal(cells, targets)?;
    scene.unchanged(&crate::object_review::Scene::read(p, None)?)?;
    let before = world_snapshot(p)?;
    let dim = world(p, &before)?;
    let mut plan = Vec::new();
    let mut kinds = BTreeSet::new();
    for &target in targets {
        let (o, _) = stable_target(scene, &before, target)?;
        kinds.insert(o["id"].as_str().ok_or(SWITCHED)?);
    }
    let definitions = crate::world_objects::registered_items(p, dim.1, kinds)?;
    for &target in targets {
        let (o, serial) = stable_target(scene, &before, target)?;
        let id = o["id"].as_str().ok_or(SWITCHED)?;
        let item = *definitions.get(id).ok_or(SWITCHED)?;
        check_lifecycle(p, target, item)?;
        let x = o["col"].as_i64().ok_or(SWITCHED)? as i32;
        let y = o["row"].as_i64().ok_or(SWITCHED)? as i32;
        let tile = layers(p, dim, x, y)?;
        plan.push((target, serial, item, x, y, tile));
    }
    let mut removed = BTreeSet::new();
    let mut requested = false;
    let result = (|| -> Checked<()> {
        for (target, serial, item, x, y, tile) in plan {
            if crate::map_write_guard("地图编辑已关闭").is_some() {
                return Err("地图编辑已关闭".into());
            }
            {
                let _pause = p.suspend().map_err(|e| e.to_string())?;
                if world(p, &before)? != dim
                    || layers(p, dim, x, y)? != tile
                    || registered_serial(p, p.base, dim.1, target)? != Some(serial)
                {
                    return Err(SWITCHED.into());
                }
                let current = world_snapshot(p)?;
                validate_removal_progress(&before, &current, &removed)?;
                stable_target(scene, &current, target)?;
                if crate::map_write_guard("地图编辑已关闭").is_some() {
                    return Err("地图编辑已关闭".into());
                }
                check_lifecycle(p, target, item)?;
                requested = true;
                submit_removal(p, target, item)?;
            }
            let mut expected = removed.clone();
            expected.insert(format!("0x{target:08x}"));
            let start = Instant::now();
            let mut stable = 0;
            while start.elapsed() < Duration::from_secs(3) {
                if world(p, &before)? != dim || layers(p, dim, x, y)? != tile {
                    return Err("移除后地图或同格图层发生变化，请重新核对".into());
                }
                if matches!(registered_serial(p, p.base, dim.1, target), Ok(None))
                    && world_snapshot(p)
                        .and_then(|s| validate_removal_progress(&before, &s, &expected))
                        .is_ok()
                {
                    stable += 1;
                    if stable == 2 {
                        break;
                    }
                } else {
                    stable = 0;
                }
                std::thread::sleep(Duration::from_millis(45));
            }
            if stable != 2 {
                return Err("移除已提交，尚未确认两处登记均已清理。请恢复游戏运行并刷新。".into());
            }
            removed = expected;
            requested = false;
        }
        Ok(())
    })();
    Ok(
        json!({"ok":result.is_ok(),"error":result.err(),"deleted_count":removed.len(),
        "requested_count":targets.len(),"submitted":requested || !removed.is_empty(),
        "retry_safe":retry_safe_after_failure(removed.len(),requested),
        "pid":before.runtime.pid,"world_session":before.runtime.world_session,
        "signature":before.runtime.signature,"addresses":removed}),
    )
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod catalog_tests;
