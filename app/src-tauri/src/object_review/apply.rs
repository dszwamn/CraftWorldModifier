//! An explicit confirmation consumes the existing review. No actor IDs,
//! replacement coordinates or new area are accepted from the confirmation.
use super::{Action, Anchor, Arc, Mutex, Result, Review, Scene, Value, LAST};
use crate::special_entities::{delete_checked, spawn_checked_with_session};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::atomic::Ordering,
};

static APPLY: Mutex<()> = Mutex::new(());

fn enabled() -> bool {
    crate::MAP_WRITE_ENABLED.load(Ordering::SeqCst)
}

fn item_error(review: &Review, index: usize, reason: &str) -> String {
    let source = &review.projection.source[index];
    let name = crate::world_objects::display_name(&source.id);
    let serial = review.scene.serials.get(&review.selected[index]);
    let number = match serial {
        Some(n) => format!("，源编号 #{n}"),
        None if review.scene.current_build => "，源编号缺失".to_owned(),
        None => String::new(),
    };
    let destination = review
        .projection
        .copies
        .get(index)
        .map_or_else(String::new, |to| format!("，目标 ({}, {})", to.col, to.row));
    format!(
        "第 {} 项（{name}{number}，来源 ({}, {}){destination}）未确认。{reason}",
        index + 1,
        source.col,
        source.row
    )
}

// The placement preflight reports occupied cells by their requested position.
// A shared landing or session error cannot be attributed to one selection.
fn copy_preflight_error(review: &Review, reason: String) -> String {
    for (i, to) in review.projection.copies.iter().enumerate() {
        let prefix = format!("落点 ({}, {}) ", to.col, to.row);
        if let Some(detail) = reason.strip_prefix(prefix.as_str()) {
            return item_error(review, i, &format!("目标格{detail}"));
        }
    }
    reason
}

// The scene's anchor and serial maps do not encode permission to remove.
// Check every pending selection before allowing the next submission.
fn check_sources(review: &Review, scene: &Scene, first: usize) -> Result<()> {
    let mut owners = BTreeMap::new();
    for (i, address) in review.selected.iter().enumerate().skip(first) {
        let fail = |why| item_error(review, i, why);
        if scene.rows.get(address) != Some(&review.projection.source[i]) {
            return Err(fail("源对象已离开、被替换或位置已变化"));
        }
        if !scene.current_build {
            continue;
        }
        let Some(&serial) = scene.serials.get(address) else {
            return Err(fail("源对象缺少登记编号"));
        };
        if serial == 0 || serial == u32::MAX || review.scene.serials.get(address) != Some(&serial) {
            return Err(fail("源对象登记编号无效或已变化"));
        }
        if owners.insert(serial, i).is_some() {
            return Err(fail("所选对象登记编号重复"));
        }
        if !scene.bound_items.contains(address) || !review.scene.bound_items.contains(address) {
            return Err(fail("源对象与本局定义不符，请刷新后再选择"));
        }
        if matches!(review.projection.action, Action::Remove)
            && scene.approved_serial(address) != Some(serial)
        {
            return Err(fail("源对象已不具备删除资格，请刷新后重新选择"));
        }
    }
    // Include unselected neighbours. Later scans must preserve every survivor's
    // serial and can introduce only one newly registered serial per copy.
    if first == 0 && scene.current_build {
        for (address, id) in &scene.serials {
            let Some(&i) = owners.get(id) else { continue };
            if &review.selected[i] != address {
                return Err(item_error(review, i, "登记编号与其他对象重复"));
            }
        }
    }
    Ok(())
}

fn occupied(scene: &Scene, point: &Anchor) -> bool {
    scene
        .rows
        .values()
        .any(|a| (a.col, a.row) == (point.col, point.row))
}

fn validate(review: &Review) -> Result<()> {
    let p = &review.projection;
    if !(1..=32).contains(&p.source.len()) || p.source.len() != review.selected.len() {
        return Err("一次仅能应用 1 至 32 条已核对的对象记录".into());
    }
    let copying = matches!(p.action, Action::Copy { .. });
    if (!copying && !p.copies.is_empty()) || p.copies.len() > p.source.len() {
        return Err("已核对的落点数量与操作不符".into());
    }
    check_sources(review, &review.scene, 0)?;
    let mut selected = BTreeSet::new();
    let mut destinations = BTreeSet::new();
    // Current builds use the same per-type rules for preview and submission.
    for (i, (address, source)) in review.selected.iter().zip(&p.source).enumerate() {
        let fail = |why| item_error(review, i, why);
        if !selected.insert(address) {
            return Err(fail("重复选择了同一源对象"));
        }
        let allowed = if review.scene.current_build {
            if copying {
                crate::special_entities::policy::copyable(&source.id)
            } else {
                if crate::special_entities::policy::map_target(&source.id).is_some() {
                    let a = p.area;
                    if review.selected.len() != 1
                        || (a.left, a.top, a.right, a.bottom)
                            != (source.col, source.row, source.col, source.row)
                    {
                        return Err(fail("请在地图上单独核对这座雕像或传送门"));
                    }
                }
                crate::special_entities::policy::map_removable(&source.id)
            }
        } else {
            matches!(source.id.as_str(), "dragon_egg" | "scroll_chest")
        };
        if !allowed {
            return Err(fail("该类型不允许本次操作，请使用目录中的可用操作"));
        }
        if copying {
            let to = p
                .copies
                .get(i)
                .ok_or_else(|| fail("缺少已核对的复制落点"))?;
            if to.id != source.id || to.col >= review.scene.width || to.row >= review.scene.height {
                return Err(fail("复制类型与来源不符或落点越界"));
            }
            if !destinations.insert((to.col, to.row)) || occupied(&review.scene, to) {
                return Err(fail("复制落点与其他目标或已有对象重叠"));
            }
        }
    }
    Ok(())
}

pub(super) fn available(review: &Review) -> bool {
    if !enabled() || validate(review).is_err() {
        return false;
    }
    let Ok(process) = crate::reviewed_process(review.scene.pid) else {
        return false;
    };
    if review.scene.current_build {
        return process.read_only_build() == Some(ctw_memory::STEAM_27594712)
            && (matches!(review.projection.action, Action::Remove)
                || crate::special_entities::placement_ready(&process).is_ok());
    }
    process.read_only_build() != Some(ctw_memory::STEAM_27594712)
}

fn take(
    last: &Mutex<Option<Arc<Review>>>,
    key: &str,
    action: Action,
    count: usize,
) -> Result<Arc<Review>> {
    let mut current = last.lock().map_err(|_| "对象预览不可用")?;
    if current
        .as_ref()
        .is_some_and(|r| r.key == key && r.projection.action == action && r.selected.len() == count)
    {
        return Ok(current.take().unwrap());
    }
    Err("请先重新核对对象、操作和数量".into())
}

fn same_world(a: &Scene, b: &Scene) -> bool {
    a.pid == b.pid
        && a.signature == b.signature
        && a.world_session == b.world_session
        && a.width == b.width
        && a.height == b.height
        && a.current_build == b.current_build
}

// The current placement receipt describes both the requested cell and the
// actual cell after a possible fall. Bind the fresh scan to the same instance.
struct Placed {
    actual: Anchor,
    address: String,
    serial: u32,
}

fn placed(to: &Anchor, reply: &Value) -> Result<Placed> {
    let entity = &reply["entity"];
    let address = entity["address"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("复制结果缺少新对象的实例标识")?
        .to_ascii_lowercase();
    let serial = entity["serial"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|&n| n > 0 && n < u32::MAX)
        .ok_or("复制结果缺少有效的新对象编号")?;
    let row = entity["row"]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or("缺少对象落点")?;
    if reply["entity_id"] != to.id
        || reply["col"] != to.col
        || reply["row"] != to.row
        || entity["id"] != to.id
        || entity["col"] != to.col
        || entity["registered"] != true
        || entity["item_id"] != to.id
        || row < to.row
        || (row != to.row
            && !crate::special_entities::policy::rule(&to.id)
                .is_some_and(|r| r.can_fall && !r.breaks_on_fall))
        || reply["landed"] != (row != to.row)
    {
        return Err("复制回执与已核对的类型或落点不符".into());
    }
    Ok(Placed {
        actual: Anchor { row, ..to.clone() },
        address,
        serial,
    })
}

fn checked_reply(
    previous: &Scene,
    address: &str,
    target: Option<&Anchor>,
    reply: &Value,
) -> Result<Option<Placed>> {
    let reason = reply["error"].as_str().filter(|s| !s.trim().is_empty());
    if reply["ok"] != true || reason.is_some() {
        return Err(reason
            .unwrap_or("未收到明确的操作结果，请刷新核对")
            .to_owned());
    }
    if previous.current_build
        && (reply["submitted"] != true
            || reply["pid"] != previous.pid
            || reply["signature"] != previous.signature
            || previous.world_session.is_none()
            || reply["world_session"].as_str() != previous.world_session.as_deref())
    {
        return Err("提交回执与当前进程、地图或世界会话不符".into());
    }
    if let Some(to) = target {
        if reply["created"] != true || reply["state"] != "verified" {
            return Err("游戏未确认创建新对象".into());
        }
        if previous.current_build {
            return placed(to, reply).map(Some);
        }
    } else {
        if reply["deleted_count"] != 1 {
            return Err("删除回执未确认恰好移除一个对象".into());
        }
        // Current removal returns the exact address set, not a serial or an entity.
        if previous.current_build
            && (reply["requested_count"] != 1
                || !reply["addresses"].as_array().is_some_and(|ids| {
                    ids.len() == 1
                        && ids[0]
                            .as_str()
                            .is_some_and(|id| id.eq_ignore_ascii_case(address))
                }))
        {
            return Err("删除回执与所选编号对应的对象不符".into());
        }
    }
    Ok(None)
}

// A receipt counts only after one exact scene delta. A pending selection
// losing eligibility stops the next request without losing a proven receipt.
fn verify_step(
    review: &Review,
    i: usize,
    previous: &Scene,
    next: &Scene,
    placed: Option<Placed>,
) -> Result<Value> {
    if !same_world(previous, next) {
        return Err("执行期间地图已切换".into());
    }
    let address = &review.selected[i];
    let target = review.projection.copies.get(i);
    let retained = previous.rows.iter().all(|(k, a)| {
        if target.is_none() && k == address {
            !next.rows.contains_key(k) && !next.serials.contains_key(k)
        } else {
            next.rows.get(k) == Some(a)
                && next.serials.get(k) == previous.serials.get(k)
                && next.bound_items.contains(k) == previous.bound_items.contains(k)
                && (previous.removable.contains(k) == next.removable.contains(k)
                    || (target.is_none() && review.selected[i + 1..].contains(k)))
        }
    });
    if !retained {
        return Err("回读时所选对象或应保留的对象与预期不符，已停止后续操作".into());
    }

    if let Some(to) = target {
        if next.rows.len() != previous.rows.len() + 1 {
            return Err("回读未确认恰好新增一个对象".into());
        }
        if previous.current_build {
            let o = placed.ok_or("复制结果缺少对象身份")?;
            if o.actual.row >= previous.height || occupied(previous, &o.actual) {
                return Err(format!(
                    "新对象 #{} 的回读落点 ({}, {}) 越界或与已有对象重叠",
                    o.serial, o.actual.col, o.actual.row
                ));
            }
            if previous.rows.contains_key(&o.address)
                || previous.serials.values().any(|&n| n == o.serial)
                || next.serials.len() != previous.serials.len() + 1
                || next.rows.get(&o.address) != Some(&o.actual)
                || next.serials.get(&o.address) != Some(&o.serial)
                || !next.bound_items.contains(&o.address)
            {
                return Err(format!("复制回读与新对象 #{} 的身份或落点不一致", o.serial));
            }
            return Ok(
                json!({"serial":o.serial,"id":o.actual.id,"col":o.actual.col,"row":o.actual.row,
                "source_serial":previous.serials[address]}),
            );
        }
        if !next
            .rows
            .iter()
            .any(|(k, a)| !previous.rows.contains_key(k) && a == to)
        {
            return Err("复制回读与已核对的落点不符".into());
        }
        return Ok(json!(to));
    }
    if next.rows.len() + 1 != previous.rows.len()
        || (previous.current_build && next.serials.len() + 1 != previous.serials.len())
    {
        return Err("回读未确认只删除了所选对象".into());
    }
    let mut object = json!(review.projection.source[i]);
    if previous.current_build {
        object["serial"] = json!(previous.serials[address]);
    }
    Ok(object)
}

fn apply(
    review: &Review,
    mut read: impl FnMut() -> Result<Scene>,
    preflight_copies: impl FnOnce(&Scene, &[Anchor]) -> Result<()>,
    mut submit: impl FnMut(&Scene, &str, &Anchor, Option<&Anchor>) -> Result<Value>,
) -> Value {
    let mut receipts = Vec::new();
    let mut attempted = 0;
    let result = (|| -> Result<()> {
        validate(review)?;
        let mut previous = read()?;
        if !same_world(&previous, &review.scene) {
            return Err("预览后地图已切换，请刷新再选择".into());
        }
        check_sources(review, &previous, 0)?;
        review.scene.unchanged(&previous)?;
        let p = &review.projection;
        if previous.current_build && matches!(p.action, Action::Copy { .. }) {
            preflight_copies(&previous, &p.copies)
                .map_err(|reason| copy_preflight_error(review, reason))?;
        }
        for (i, address) in review.selected.iter().enumerate() {
            if i > 0 && matches!(p.action, Action::Remove) {
                check_sources(review, &previous, i)?;
            }
            let fail = |why: String| item_error(review, i, &why);
            let target = match p.action {
                Action::Remove => None,
                Action::Copy { .. } => Some(&p.copies[i]),
            };
            if i > 0 && target.is_some_and(|to| occupied(&previous, to)) {
                return Err(item_error(review, i, "目标格已被先前的副本占用，未提交"));
            }
            attempted += 1;
            let reply = submit(&previous, address, &p.source[i], target).map_err(fail)?;
            let placed = checked_reply(&previous, address, target, &reply).map_err(fail)?;
            let after = read().map_err(fail)?;
            let object = verify_step(review, i, &previous, &after, placed).map_err(fail)?;
            receipts.push(object);
            previous = after;
        }
        Ok(())
    })();
    json!({"ok":result.is_ok(),"key":review.key,"pid":review.scene.pid,"signature":review.scene.signature,
        "world_session":review.scene.world_session,
        "action":review.projection.action,"requested":review.selected.len(),"attempted":attempted,
        "verified":receipts.len(),"objects":receipts,"error":result.err(),"retry_safe":false})
}

// A bulk/legacy confirmation must never authorize a map-only target. The
// confirmed number comes from the specific row displayed in the map dialog.
fn check_confirmation(r: &Review, serial: Option<u32>) -> Result<()> {
    let special = r
        .projection
        .source
        .iter()
        .any(|s| crate::special_entities::policy::map_target(&s.id).is_some());
    if !special && serial.is_none() {
        return Ok(());
    }
    let [key] = r.selected.as_slice() else {
        return Err("只能单独确认一个地图物件".into());
    };
    if !r.scene.current_build
        || r.projection.action != Action::Remove
        || serial.is_none()
        || r.scene.approved_serial(key) != serial
    {
        return Err("物件编号未确认或与预览不一致，请重新选取".into());
    }
    Ok(())
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn apply_object_selection(
    key: String,
    action: Action,
    count: usize,
    confirmed_serial: Option<u32>,
) -> Value {
    (|| -> Result<Value> {
        let _lock = APPLY.try_lock().map_err(|_| "上一批对象仍在处理中")?;
        if !enabled() {
            return Err("请先开启地图编辑，当前只读版本不支持本局应用".into());
        }
        let r = take(&LAST, &key, action, count)?;
        check_confirmation(&r, confirmed_serial)?;
        let mut session = crate::reviewed_process(r.scene.pid)?;
        Ok(apply(
            &r,
            || {
                Scene::live(
                    r.scene.pid,
                    &r.scene.signature,
                    r.scene.world_session.as_deref(),
                )
            },
            |scene, copies| crate::special_entities::preflight_copies(&mut session, scene, copies),
            |prior, address, source, target| {
                if !enabled() {
                    return Err("地图编辑已关闭".into());
                }
                Ok(if let Some(to) = target {
                    spawn_checked_with_session(
                        to.id.clone(),
                        to.col as i32,
                        to.row as i32,
                        Some(prior),
                        Some(prior.pid),
                        prior.world_session.as_deref(),
                    )
                } else {
                    delete_checked(
                        vec![vec![source.col as i32, source.row as i32]],
                        Some(vec![address.to_owned()]),
                        Some(prior),
                    )
                })
            },
        ))
    })()
    .unwrap_or_else(|error| {
        json!({"ok":false,"error":error,"requested":count,"attempted":0,"verified":0,
            "objects":[],"retry_safe":false})
    })
}

#[cfg(test)]
mod tests;
