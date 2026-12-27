use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct TrainingRow {
    index: i32,
    name: String,
    address: u32,
    gender: i32,
    skills_before: BTreeMap<String, f64>,
    skills_after: BTreeMap<String, f64>,
    equipment_before: BTreeMap<String, i32>,
    equipment_after: BTreeMap<String, i32>,
}

struct TrainingPlan {
    profile_id: String,
    profile_name: String,
    level: f64,
    requested_indices: Vec<i32>,
    rows: Vec<TrainingRow>,
    skipped: Vec<serde_json::Value>,
}

#[derive(Clone, Copy, serde::Serialize)]
struct TrainingSource {
    pid: u32,
    base: u32,
    build: Option<u32>,
    world: u32,
}

#[derive(Debug, PartialEq)]
struct TrainingRequest {
    indices: Vec<i32>,
    profile_id: String,
    level: f64,
    equipment: BTreeMap<String, i32>,
    outfit: Option<Outfit>,
}

const EQUIPMENT_ONLY: &str = "equipment_only";
// Missing = keep, null = explicitly take off, string = stable resource name.
// Numeric indices are only valid in the resource table of the current world.
type Outfit = BTreeMap<String, Option<String>>;

fn parse_outfit(value: Option<&serde_json::Value>) -> Result<Outfit, String> {
    let Some(object) = value.and_then(|v| v.as_object()).filter(|o| !o.is_empty()) else {
        return Err("请至少设置一个装备槽".into());
    };
    let mut items = Outfit::new();
    for (key, raw) in object {
        if !super::EQUIPMENT_SLOT_META.iter().any(|(slot, ..)| *slot == key) {
            return Err(format!("未知装备槽 {key}"));
        }
        let id = if raw.is_null() { None } else {
            let id = raw.as_str().map(str::trim).filter(|s| !s.is_empty() && s.len() <= 512
                && !s.chars().any(char::is_control)).ok_or("请使用物品编号选择装备")?;
            Some(id.to_lowercase())
        };
        items.insert(key.clone(), id);
    }
    Ok(items)
}

fn resolve_outfit(items: &Outfit, catalog: &serde_json::Value) -> Result<BTreeMap<String, i32>, String> {
    let rows = catalog["by_index"].as_object().ok_or("读取装备目录失败")?;
    let mut result = BTreeMap::new();
    for (key, id) in items {
        let number = if let Some(id) = id {
            let mut matches = rows.iter().filter(|(_, entry)| entry["id"].as_str() == Some(id.as_str()));
            let (idx, row) = matches.next().ok_or_else(|| format!("本局找不到装备 {id}，请重新选择"))?;
            let index = idx.parse::<i32>().map_err(|_| "无效的装备编号")?;
            if index < 0 || row["value"] != index || matches.next().is_some() {
                return Err(format!("装备 {id} 的目录编号不唯一或已改变，请刷新"));
            }
            index
        } else {
            -1
        };
        result.insert(key.clone(), number);
    }
    validate_equipment(&result, catalog)?;
    Ok(result)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn preview_equipment_loadout(
    indices: Vec<i32>, equipment: serde_json::Value,
) -> serde_json::Value {
    preview_dwarf_training_preset(indices, EQUIPMENT_ONLY.into(), 0.0, Some(equipment))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn apply_equipment_loadout(
    indices: Vec<i32>, equipment: serde_json::Value, expected_revision: String,
) -> serde_json::Value {
    if expected_revision.len() != 64 || !expected_revision.bytes().all(|n| n.is_ascii_hexdigit()) {
        return json!({"ok":false,"state":"stale","error":"请先核对装备与居民名单"});
    }
    apply_dwarf_training_preset(indices, EQUIPMENT_ONLY.into(), 0.0, Some(equipment), Some(expected_revision))
}

const MAX_TRAINING_ROWS: usize = 40;
const MAX_TRAINING_SKILLS: usize = 32;
const MAX_TRAINING_NAME_BYTES: usize = 128;
const MAX_TRAINING_SKILL_ID_BYTES: usize = 64;
const MAX_TRAINING_SAVE_KEY_BYTES: usize = 512;

static TRAINING_OPERATION_LOCK: Mutex<()> = Mutex::new(());

struct TrainingHistoryPayload {
    pid: u32,
    base: u32,
    world: u32,
    save_key: Option<String>,
    rows: Vec<TrainingRow>,
}

fn history_row_matches_dwarf(row: &TrainingRow, dwarf: &ctw_game::Dwarf) -> bool {
    row.index == dwarf.index
        && row.address == dwarf.address
        && row.name == dwarf.name
        && row.gender == dwarf.gender
}

fn profile(profile_id: &str) -> Option<(&'static str, &'static [&'static str])> {
    if profile_id == EQUIPMENT_ONLY {
        return Some(("装备方案", &[]));
    }
    super::TRAINING_PROFILES
        .iter()
        .find(|(id, _, _)| *id == profile_id)
        .map(|(_, name, skills)| (*name, *skills))
}

fn clean_indices(indices: &[i32]) -> Vec<i32> {
    let mut result = Vec::new();
    for index in indices {
        if !(0..=255).contains(index) || result.contains(index) {
            continue;
        }
        result.push(*index);
        if result.len() == MAX_TRAINING_ROWS {
            break;
        }
    }
    result
}

/// Validate the part of F016 that is independent from a running game.
///
/// Item class validation still belongs to the live catalog check. This
/// function only checks the request shape, so malformed calls are rejected
/// before the application attaches to or suspends the game.
fn offline_training_request(
    indices: &[i32],
    profile_id: &str,
    level: f64,
    equipment: Option<&serde_json::Value>,
) -> Result<TrainingRequest, String> {
    let selected = indices;
    let indices = clean_indices(indices);
    if profile_id == EQUIPMENT_ONLY && selected != indices {
        return Err("所选矮人有重复、无效编号或超过 40 人，请重新勾选".into());
    }
    if indices.is_empty() {
        return Err("请至少选择一名矮人".to_string());
    }
    if !level.is_finite() || !(0.0..=100_000.0).contains(&level) {
        return Err("技能目标值必须在 0 到 100000 之间".to_string());
    }
    let profile_id = profile_id.trim().to_lowercase();
    if profile(&profile_id).is_none() {
        return Err("未知培养预设".to_string());
    }
    let outfit = if profile_id == EQUIPMENT_ONLY { Some(parse_outfit(equipment)?) } else { None };
    Ok(TrainingRequest {
        indices,
        profile_id,
        level,
        equipment: if outfit.is_some() { BTreeMap::new() } else { parse_equipment(equipment)? },
        outfit,
    })
}

fn parse_equipment(value: Option<&serde_json::Value>) -> Result<BTreeMap<String, i32>, String> {
    let Some(value) = value else {
        return Ok(BTreeMap::new());
    };
    let Some(object) = value.as_object() else {
        return Err("装备选择必须是对象".to_string());
    };
    let mut result = BTreeMap::new();
    for (key, raw) in object {
        if !super::EQUIPMENT_SLOT_META
            .iter()
            .any(|(slot, _, _, _)| *slot == key)
        {
            return Err("培养预设包含未知装备槽位".to_string());
        }
        let Some(value) = raw.as_i64() else {
            return Err("装备编号无效".to_string());
        };
        if value < -1 || value > i32::MAX as i64 {
            return Err("装备编号无效".to_string());
        }
        result.insert(key.clone(), value as i32);
    }
    Ok(result)
}

fn valid_training_skill_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_TRAINING_SKILL_ID_BYTES
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        && super::PSK_ORDER.contains(&id)
}

fn validate_training_row(row: &TrainingRow) -> Result<(), String> {
    if !(0..=255).contains(&row.index) {
        return Err("培养历史包含无效矮人编号".into());
    }
    if !ctw_game::valid_runtime_pointer(row.address as i32) {
        return Err("培养历史包含无效矮人地址".into());
    }
    if row.name.trim().is_empty()
        || row.name.len() > MAX_TRAINING_NAME_BYTES
        || row.name.contains('\0')
    {
        return Err("培养历史包含无效矮人姓名".into());
    }
    if !(0..=255).contains(&row.gender) {
        return Err("培养历史包含无效性别编号".into());
    }
    if row.skills_before.len() > MAX_TRAINING_SKILLS
        || row.skills_after.len() > MAX_TRAINING_SKILLS
        || row.skills_before.keys().ne(row.skills_after.keys())
    {
        return Err("培养历史技能快照不一致".into());
    }
    if row.equipment_before.keys().ne(row.equipment_after.keys()) {
        return Err("培养历史装备快照不一致".into());
    }

    for (skill_id, before) in &row.skills_before {
        if !valid_training_skill_id(skill_id)
            || !before.is_finite()
            || !row.skills_after[skill_id].is_finite()
            || !(0.0..=100_000.0).contains(before)
            || !(0.0..=100_000.0).contains(&row.skills_after[skill_id])
        {
            return Err("培养历史包含无效技能快照".into());
        }
    }
    for (key, before) in &row.equipment_before {
        if !super::EQUIPMENT_SLOT_META
            .iter()
            .any(|(slot, _, _, _)| *slot == key)
            || *before < -1
            || row.equipment_after[key] < -1
        {
            return Err("培养历史包含无效装备快照".into());
        }
    }
    if row.skills_before.is_empty() && row.equipment_before.is_empty() {
        return Err("培养历史不包含可恢复的字段".into());
    }
    Ok(())
}

fn validate_training_rows(rows: &[TrainingRow]) -> Result<(), String> {
    if rows.is_empty() || rows.len() > MAX_TRAINING_ROWS {
        return Err("培养历史快照数量无效".into());
    }
    for row in rows {
        validate_training_row(row)?;
    }
    for (position, row) in rows.iter().enumerate() {
        if rows[position + 1..]
            .iter()
            .any(|other| other.index == row.index || other.address == row.address)
        {
            return Err("培养历史包含重复的矮人对象".into());
        }
    }
    Ok(())
}

fn parse_history_payload(payload: &serde_json::Value) -> Result<TrainingHistoryPayload, String> {
    if payload.get("kind").and_then(serde_json::Value::as_str) != Some("dwarf_training") {
        return Err("培养历史类型无效".into());
    }
    let pid = payload
        .get("pid")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .filter(|value| *value != 0)
        .ok_or("培养历史缺少有效进程标识")?;
    let base = payload
        .get("base")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .filter(|value| ctw_game::valid_runtime_pointer(*value as i32))
        .ok_or("培养历史缺少有效模块标识")?;
    let world = payload
        .get("world")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .filter(|value| ctw_game::valid_runtime_pointer(*value as i32))
        .ok_or("培养历史缺少有效世界标识")?;
    let save_key = match payload.get("save_key") {
        None | Some(serde_json::Value::Null) => None,
        Some(value) => {
            let key = value
                .as_str()
                .filter(|value| !value.trim().is_empty())
                .ok_or("培养历史存档身份无效")?;
            if key.len() > MAX_TRAINING_SAVE_KEY_BYTES || key.contains('\0') {
                return Err("培养历史存档身份无效".into());
            }
            Some(key.to_string())
        }
    };
    let rows: Vec<TrainingRow> =
        serde_json::from_value(payload.get("rows").cloned().ok_or("培养历史缺少快照")?)
            .map_err(|_| "培养历史快照无效")?;
    validate_training_rows(&rows)?;
    Ok(TrainingHistoryPayload {
        pid,
        base,
        world,
        save_key,
        rows,
    })
}

fn require_writable_build(build: Option<u32>) -> Result<(), String> {
    // Both reviewed Worker layouts use the existing skill and equipment readers.
    // Keep future generic write support separate from this feature's review.
    if !ctw_memory::supports_steam_write(build)
        || !matches!(
            build,
            Some(ctw_memory::STEAM_27501645 | ctw_memory::STEAM_27594712)
        )
    {
        return Err(match build {
            Some(build) => format!("Steam 构建 {build} 尚未开放培养计划写入"),
            None => "无法确认游戏构建，已阻止培养计划写入".into(),
        });
    }
    Ok(())
}

pub(super) fn validate_equipment(
    requested: &BTreeMap<String, i32>,
    catalog: &serde_json::Value,
) -> Result<(), String> {
    for (key, value) in requested {
        if *value < 0 {
            continue;
        }
        let Some((_, title, expected_class, _)) = super::EQUIPMENT_SLOT_META
            .iter()
            .find(|(slot, _, _, _)| *slot == key)
        else {
            return Err("培养预设包含未知装备槽位".to_string());
        };
        let candidate = catalog
            .get("by_index")
            .and_then(|items| items.get(value.to_string()))
            .ok_or_else(|| format!("装备编号 {value} 不在当前物品目录中"))?;
        let actual_class = candidate
            .get("class")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        if actual_class != *expected_class {
            return Err(format!("装备不能放入{title}槽位"));
        }
    }
    Ok(())
}

fn plan_json(plan: &TrainingPlan, source: TrainingSource) -> serde_json::Value {
    let rows: Vec<serde_json::Value> = plan
        .rows
        .iter()
        .map(|row| {
            let skill_changes: Vec<serde_json::Value> = row
                .skills_after
                .iter()
                .filter_map(|(id, after)| {
                    row.skills_before.get(id).map(|before| {
                        let name = ctw_game::PERSONAL_SKILL_TITLES
                            .iter()
                            .find(|(key, _)| *key == id)
                            .map(|(_, title)| *title)
                            .unwrap_or(id);
                        json!({"id": id, "name": name, "before": before, "after": after})
                    })
                })
                .collect();
            let equipment_changes: Vec<serde_json::Value> = row
                .equipment_after
                .iter()
                .filter_map(|(key, after)| {
                    row.equipment_before.get(key).map(|before| {
                        let name = super::EQUIPMENT_SLOT_META
                            .iter()
                            .find(|(slot, _, _, _)| *slot == key)
                            .map(|(_, title, _, _)| *title)
                            .unwrap_or(key.as_str());
                        json!({"key": key, "name": name, "before": before, "after": after})
                    })
                })
                .collect();
            json!({
                "idx": row.index,
                "name": row.name,
                "address": format!("0x{:X}", row.address),
                "skills_before": row.skills_before,
                "skills_after": row.skills_after,
                "equipment_before": row.equipment_before,
                "equipment_after": row.equipment_after,
                "skill_changes": skill_changes,
                "equipment_changes": equipment_changes,
            })
        })
        .collect();
    json!({
        "ok": true,
        "pid": source.pid,
        "revision": plan_revision(plan, source),
        "profile": {"id": plan.profile_id, "name": plan.profile_name},
        "level": plan.level,
        "requested_indices": plan.requested_indices,
        "rows": rows,
        "skipped": plan.skipped,
        "changed": plan.rows.len(),
    })
}

fn plan_revision(plan: &TrainingPlan, source: TrainingSource) -> String {
    let rows: Vec<serde_json::Value> = plan
        .rows
        .iter()
        .map(|row| {
            json!({
                "idx": row.index,
                "address": row.address,
                "name": row.name, "gender": row.gender,
                "skills_before": row.skills_before,
                "skills_after": row.skills_after,
                "equipment_before": row.equipment_before,
                "equipment_after": row.equipment_after,
            })
        })
        .collect();
    let payload = json!({
        "profile_id": plan.profile_id,
        "source": source,
        "level": plan.level,
        "requested_indices": plan.requested_indices,
        "skipped": plan.skipped,
        "rows": rows,
    });
    super::sha256_hex(payload.to_string().as_bytes())
}

fn build_plan<M: ctw_memory::MemorySource>(
    game: &mut ctw_game::Game<'_, M>,
    exe_path: Option<&str>,
    request: &TrainingRequest,
) -> Result<TrainingPlan, String> {
    let dwarves = game.read_dwarves(exe_path)?;
    plan_for_roster(
        game,
        &dwarves,
        &request.indices,
        &request.profile_id,
        request.level,
        &request.equipment,
    )
}

fn plan_for_roster<M: ctw_memory::MemorySource>(
    game: &mut ctw_game::Game<'_, M>,
    dwarves: &[ctw_game::Dwarf],
    indices: &[i32],
    profile_id: &str,
    level: f64,
    requested_equipment: &BTreeMap<String, i32>,
) -> Result<TrainingPlan, String> {
    if indices.is_empty() {
        return Err("请至少选择一名矮人".to_string());
    }
    if !level.is_finite() || !(0.0..=100_000.0).contains(&level) {
        return Err("技能目标值必须在 0 到 100000 之间".to_string());
    }
    let profile_id = profile_id.trim().to_lowercase();
    let Some((profile_name, profile_skills)) = profile(&profile_id) else {
        return Err("未知培养预设".to_string());
    };
    let mut rows = Vec::new();
    let mut skipped = Vec::new();
    'target: for index in indices {
        let Some(dwarf) = dwarves.iter().find(|row| row.index == *index) else {
            skipped.push(json!({"idx": index, "reason": "矮人已离开或列表已刷新"}));
            continue;
        };
        if dwarf.name.trim().is_empty() {
            skipped.push(
                json!({"idx": index, "address": format!("0x{:X}", dwarf.address),
                "reason": "未能确认矮人姓名，请刷新名单"}),
            );
            continue;
        }
        let skills = if profile_skills.is_empty() {
            Vec::new()
        } else { match game.read_personal_skills(dwarf.address) {
            Ok(value) => value,
            Err(error) => {
                skipped.push(json!({"idx": index, "name": dwarf.name, "address":format!("0x{:X}",dwarf.address), "reason": error}));
                continue;
            }
        }};
        let mut skills_before = BTreeMap::new();
        let mut skills_after = BTreeMap::new();
        for skill_id in profile_skills {
            let Some(skill) = skills.iter().find(|skill| skill.id == *skill_id) else {
                continue;
            };
            if (skill.value as f64 - level).abs() > 0.05 {
                skills_before.insert((*skill_id).to_string(), skill.value as f64);
                skills_after.insert((*skill_id).to_string(), level);
            }
        }
        let current_equipment = if requested_equipment.is_empty() {
            Vec::new()
        } else {
            match game.read_equipment_checked(dwarf.address) {
                Ok(value) => value,
                Err(error) => {
                    skipped.push(json!({"idx": index, "name": dwarf.name, "address":format!("0x{:X}",dwarf.address), "reason": error}));
                    continue;
                }
            }
        };
        let mut equipment_before = BTreeMap::new();
        let mut equipment_after = BTreeMap::new();
        for (key, value) in requested_equipment {
            let Some(current) = current_equipment.iter().find(|slot| slot.key == key) else {
                skipped.push(json!({"idx": index, "name": dwarf.name, "address":format!("0x{:X}",dwarf.address), "reason": "装备槽读取失败"}));
                continue 'target;
            };
            if current.value != *value {
                equipment_before.insert(key.clone(), current.value);
                equipment_after.insert(key.clone(), *value);
            }
        }
        if skills_before.is_empty() && equipment_before.is_empty() {
            let reason = if profile_id == EQUIPMENT_ONLY {
                "装备已符合方案"
            } else if profile_skills
                .iter()
                .any(|id| skills.iter().any(|skill| skill.id == *id))
            {
                "当前值已符合预设"
            } else {
                "没有可修改的已拥有技能或目标装备槽"
            };
            skipped.push(json!({"idx": index, "name": dwarf.name, "address":format!("0x{:X}",dwarf.address), "reason": reason}));
            continue;
        }
        rows.push(TrainingRow {
            index: *index,
            name: dwarf.name.clone(),
            address: dwarf.address,
            gender: dwarf.gender,
            skills_before,
            skills_after,
            equipment_before,
            equipment_after,
        });
    }
    Ok(TrainingPlan {
        profile_id,
        profile_name: profile_name.to_string(),
        level,
        requested_indices: indices.to_vec(),
        rows,
        skipped,
    })
}

fn rollback_row<M: ctw_memory::MemorySource>(
    game: &mut ctw_game::Game<'_, M>,
    row: &TrainingRow,
) -> Result<(), String> {
    let mut errors = Vec::new();
    if !row.equipment_after.is_empty() {
        match game.read_equipment_checked(row.address) {
            Ok(current) => {
                let mut pairs = Vec::new();
                for (key, target) in &row.equipment_before {
                    let Some(slot) = current.iter().find(|slot| slot.key == key) else {
                        errors.push(format!("{} 装备槽读取失败", row.name));
                        continue;
                    };
                    let expected = row.equipment_after.get(key).copied().unwrap_or(slot.value);
                    if slot.value == *target {
                        continue;
                    }
                    if slot.value != expected {
                        errors.push(format!("{} 的装备已被其他操作修改，拒绝回滚", row.name));
                        continue;
                    }
                    pairs.push((key.as_str(), *target));
                }
                if !pairs.is_empty() {
                    if let Err(error) = game.write_equipment(row.address, &pairs) {
                        errors.push(format!("{} 装备回滚失败：{error}", row.name));
                    }
                }
            }
            Err(error) => errors.push(format!("{} 装备槽读取失败：{error}", row.name)),
        }
    }
    if !row.skills_after.is_empty() {
        match game.read_personal_skills(row.address) {
            Ok(current) => {
                for (skill_id, target) in &row.skills_before {
                    let Some(skill) = current.iter().find(|skill| skill.id == *skill_id) else {
                        errors.push(format!("{} 缺少技能槽，拒绝回滚", row.name));
                        continue;
                    };
                    let expected = row
                        .skills_after
                        .get(skill_id)
                        .copied()
                        .unwrap_or(skill.value as f64);
                    if (skill.value as f64 - *target).abs() <= 0.05 {
                        continue;
                    }
                    if (skill.value as f64 - expected).abs() > 0.05 {
                        errors.push(format!("{} 的技能已被其他操作修改，拒绝回滚", row.name));
                        continue;
                    }
                    if let Err(error) =
                        game.write_personal_skill(row.address, skill_id, *target, Some(expected))
                    {
                        errors.push(format!("{} 技能回滚失败：{error}", row.name));
                    }
                }
            }
            Err(error) => errors.push(format!("{} 技能读取失败：{error}", row.name)),
        }
    }
    // A successful write call is not enough for a rollback. Verify the full
    // pre-operation snapshot as the final step so a silent/no-op write cannot
    // be reported as recovered.
    if let Err(error) = verify_row_state(game, row, false) {
        errors.push(format!("{} 回滚读回失败：{error}", row.name));
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("；"))
    }
}

fn apply_row<M: ctw_memory::MemorySource>(
    game: &mut ctw_game::Game<'_, M>,
    row: &TrainingRow,
) -> Result<(), (String, bool)> {
    if !row.equipment_after.is_empty() {
        let current = game
            .read_equipment_checked(row.address)
            .map_err(|error| (error, false))?;
        for (key, expected) in &row.equipment_before {
            let actual = current
                .iter()
                .find(|slot| slot.key == key)
                .ok_or_else(|| (format!("{} 的装备槽不存在", row.name), false))?;
            if actual.value != *expected {
                return Err((format!("{} 的装备已变化，请重新预览", row.name), false));
            }
        }
    }
    for (skill_id, target) in &row.skills_after {
        if let Err(error) = game.write_personal_skill(
            row.address,
            skill_id,
            *target,
            row.skills_before.get(skill_id).copied(),
        ) {
            return Err((error, true));
        }
    }
    if !row.equipment_after.is_empty() {
        let pairs: Vec<(&str, i32)> = row
            .equipment_after
            .iter()
            .map(|(key, value)| (key.as_str(), *value))
            .collect();
        if let Err(error) = game.write_equipment(row.address, &pairs) {
            return Err((error, true));
        }
    }
    Ok(())
}

fn rollback_rows<M: ctw_memory::MemorySource>(
    game: &mut ctw_game::Game<'_, M>,
    rows: &[TrainingRow],
) -> Vec<String> {
    let mut errors = Vec::new();
    for row in rows.iter().rev() {
        if let Err(error) = rollback_row(game, row) {
            errors.push(error);
        }
    }
    errors
}

fn training_source<M: ctw_memory::MemorySource>(
    memory: &mut M,
    pid: u32,
    base: u32,
) -> Result<TrainingSource, String> {
    let mut game = ctw_game::Game::new(memory, base);
    Ok(TrainingSource {
        pid,
        base,
        build: game.reads.steam,
        world: current_training_world(&mut game, base)?,
    })
}

fn current_training_world<M: ctw_memory::MemorySource>(
    game: &mut ctw_game::Game<'_, M>,
    base: u32,
) -> Result<u32, String> {
    let address = base.checked_add(game.reads.world).ok_or("模块地址溢出")?;
    game.peek_i32(address)
        .map(|value| value as u32)
        .filter(|value| ctw_game::valid_runtime_pointer(*value as i32))
        .ok_or("当前世界不可读".into())
}

fn ensure_training_world<M: ctw_memory::MemorySource>(
    game: &mut ctw_game::Game<'_, M>,
    base: u32,
    expected: u32,
) -> Result<(), String> {
    if current_training_world(game, base)? != expected {
        return Err("游戏世界已变化，请重新生成培养预览".into());
    }
    Ok(())
}

fn rollback_rows_for_session<M: ctw_memory::MemorySource>(
    game: &mut ctw_game::Game<'_, M>,
    base: u32,
    world: u32,
    rows: &[TrainingRow],
) -> Vec<String> {
    let mut errors = Vec::new();
    for row in rows.iter().rev() {
        if let Err(error) = ensure_training_world(game, base, world) {
            errors.push(format!("拒绝继续回滚：{error}"));
            break;
        }
        if let Err(error) = rollback_row(game, row) {
            errors.push(error);
        }
    }
    if let Err(error) = ensure_training_world(game, base, world) {
        errors.push(format!("回滚后会话校验失败：{error}"));
    }
    errors
}

fn verify_row_state<M: ctw_memory::MemorySource>(
    game: &mut ctw_game::Game<'_, M>,
    row: &TrainingRow,
    after: bool,
) -> Result<(), String> {
    let expected_skills = if after {
        &row.skills_after
    } else {
        &row.skills_before
    };
    if !expected_skills.is_empty() {
        let skills = game.read_personal_skills(row.address)?;
        for (id, expected) in expected_skills {
            let value = skills
                .iter()
                .find(|skill| &skill.id == id)
                .ok_or_else(|| format!("{} 的技能槽已变化", row.name))?
                .value as f64;
            if !value.is_finite() || !expected.is_finite() || (value - expected).abs() > 0.05 {
                return Err(format!("{} 的技能已变化", row.name));
            }
        }
    }
    let expected_equipment = if after {
        &row.equipment_after
    } else {
        &row.equipment_before
    };
    if !expected_equipment.is_empty() {
        let equipment = game.read_equipment_checked(row.address)?;
        for (key, expected) in expected_equipment {
            if equipment
                .iter()
                .find(|slot| slot.key == key)
                .map(|slot| slot.value)
                != Some(*expected)
            {
                return Err(format!("{} 的装备已变化", row.name));
            }
        }
    }
    Ok(())
}

fn apply_history_rows<M: ctw_memory::MemorySource>(
    game: &mut ctw_game::Game<'_, M>,
    rows: &[TrainingRow],
) -> Result<(), String> {
    validate_training_rows(rows)?;
    for row in rows {
        verify_row_state(game, row, false)?;
    }
    let mut completed = Vec::new();
    for row in rows {
        if let Err((error, attempted)) = apply_row(game, row) {
            if attempted {
                completed.push(row.clone());
            }
            let failures = rollback_rows(game, &completed);
            return Err(if failures.is_empty() {
                format!("{error}；已恢复本次修改")
            } else {
                format!("{error}；回滚失败：{}", failures.join("; "))
            });
        }
        completed.push(row.clone());
    }
    for row in &completed {
        if let Err(error) = verify_row_state(game, row, true) {
            let failures = rollback_rows(game, &completed);
            return Err(if failures.is_empty() {
                format!("{error}；已恢复本次修改")
            } else {
                format!("{error}；回滚失败：{}", failures.join("; "))
            });
        }
    }
    Ok(())
}

fn reversed_row(row: &TrainingRow) -> TrainingRow {
    let mut result = row.clone();
    std::mem::swap(&mut result.skills_before, &mut result.skills_after);
    std::mem::swap(&mut result.equipment_before, &mut result.equipment_after);
    result
}

pub(super) fn apply_history(payload: &serde_json::Value) -> Result<(), String> {
    let _operation_lock = TRAINING_OPERATION_LOCK
        .lock()
        .map_err(|_| "培养操作正在退出")?;
    let history = parse_history_payload(payload)?;
    let mut process = ctw_memory::LiveProcess::attach(super::GAME_EXE)
        .map_err(|error| format!("附加失败: {error}"))?;
    require_writable_build(process.read_only_build())?;
    if process.pid != history.pid || process.base != history.base {
        return Err("游戏进程已变化，不能使用旧培养历史".into());
    }
    if let Some(expected_key) = history.save_key.as_deref() {
        let actual_key = super::structure_identity::current_save_key(&process)
            .ok_or("无法唯一识别当前存档，不能使用旧培养历史")?;
        if expected_key != actual_key {
            return Err("当前存档槽位或地图尺寸已变化，不能使用旧培养历史".into());
        }
    }
    let image = process.image_path();
    let _pause = process
        .suspend()
        .map_err(|error| format!("无法暂停游戏: {error}"))?;
    let mut game = ctw_game::Game::new(&mut process, history.base);
    ensure_training_world(&mut game, history.base, history.world)
        .map_err(|_| "当前世界不可读或已变化，不能使用旧培养历史")?;
    let dwarves = game.read_dwarves(image.as_deref())?;
    ensure_history_roster(&history.rows, &dwarves)?;
    ensure_training_world(&mut game, history.base, history.world)?;
    apply_history_rows(&mut game, &history.rows)
}

pub(super) fn compare_reentry(
    process: &mut ctw_memory::LiveProcess,
    target: &serde_json::Value,
) -> Result<(bool, serde_json::Value, serde_json::Value), String> {
    let expected_key = target
        .get("save_key")
        .and_then(serde_json::Value::as_str)
        .ok_or("培养记录没有可验证的存档身份")?;
    let actual_key = super::structure_identity::current_save_key(process)
        .ok_or("无法唯一识别当前存档，请确认游戏已进入存档后重试")?;
    if expected_key != actual_key {
        return Err("当前存档槽位或地图尺寸与操作时不一致，无法复核".into());
    }
    // Use the same freshly attached process for the whole re-entry check. Re-attaching
    // between the identity check and the map check can mix two game instances during
    // a restart or a world switch and make a valid record look inconsistent.
    let map_before = super::map_dimensions(process, process.base)?;
    let rows: Vec<TrainingRow> =
        serde_json::from_value(target.get("rows").cloned().ok_or("培养记录缺少快照")?)
            .map_err(|_| "培养复核快照无效")?;
    validate_training_rows(&rows)?;
    let image = process.image_path();
    let base = process.base;
    let result = {
        let mut game = ctw_game::Game::new(process, base);
        let dwarves = game.read_dwarves(image.as_deref())?;
        compare_reentry_rows(&mut game, &rows, &dwarves)?
    };
    let map_after = super::map_dimensions(process, process.base)?;
    // A re-entry check is expected to run after the game was restarted, so
    // PID, module base and the in-memory world pointer are allowed to change.
    // The save key above binds the record to the same on-disk world. Keep the
    // map dimensions and world bounds stable across the read itself so a
    // concurrent world switch cannot be mistaken for a successful re-entry.
    if (
        map_after.0,
        map_after.1,
        map_after.2,
        map_after.3,
        map_after.4.to_bits(),
        map_after.5.to_bits(),
    ) != (
        map_before.0,
        map_before.1,
        map_before.2,
        map_before.3,
        map_before.4.to_bits(),
        map_before.5.to_bits(),
    ) {
        return Err("复核期间地图已变化，请重新复核".into());
    }
    Ok(result)
}

fn compare_reentry_rows<M: ctw_memory::MemorySource>(
    game: &mut ctw_game::Game<'_, M>,
    rows: &[TrainingRow],
    dwarves: &[ctw_game::Dwarf],
) -> Result<(bool, serde_json::Value, serde_json::Value), String> {
    let mut expected = Vec::new();
    let mut live = Vec::new();
    let mut matched = true;
    for row in rows {
        let candidates: Vec<_> = dwarves
            .iter()
            .filter(|dwarf| {
                dwarf.name == row.name && dwarf.gender == row.gender && !dwarf.name.is_empty()
            })
            .collect();
        if candidates.len() != 1 {
            return Err(format!("无法唯一识别矮人「{}」，未执行复核", row.name));
        }
        let dwarf = candidates[0];
        let skills = if row.skills_after.is_empty() {
            Vec::new()
        } else {
            game.read_personal_skills(dwarf.address)?
        };
        let equipment = if row.equipment_after.is_empty() {
            Vec::new()
        } else {
            game.read_equipment_checked(dwarf.address)?
        };
        let mut actual_skills = BTreeMap::new();
        for (id, value) in &row.skills_after {
            let actual = skills
                .iter()
                .find(|skill| &skill.id == id)
                .map(|skill| skill.value as f64);
            matched &=
                actual.is_some_and(|number| number.is_finite() && (number - value).abs() <= 0.05);
            actual_skills.insert(id.clone(), actual);
        }
        let mut actual_equipment = BTreeMap::new();
        for (key, value) in &row.equipment_after {
            let actual = equipment
                .iter()
                .find(|slot| slot.key == key)
                .map(|slot| slot.value);
            matched &= actual == Some(*value);
            actual_equipment.insert(key.clone(), actual);
        }
        expected.push(
            json!({"name": row.name, "skills": row.skills_after, "equipment": row.equipment_after}),
        );
        live.push(
            json!({"name": row.name, "skills": actual_skills, "equipment": actual_equipment}),
        );
    }
    Ok((matched, json!(expected), json!(live)))
}

// Undo and redo belong to the original session. Only the read-only re-entry
// comparison may follow a matching name to a different Worker.
fn ensure_history_roster(rows: &[TrainingRow], dwarves: &[ctw_game::Dwarf]) -> Result<(), String> {
    for row in rows {
        let mut candidates = dwarves.iter().filter(|dwarf| {
            !dwarf.name.is_empty() && dwarf.name == row.name && dwarf.gender == row.gender
        });
        if !candidates
            .next()
            .is_some_and(|dwarf| history_row_matches_dwarf(row, dwarf))
            || candidates.next().is_some()
        {
            return Err(format!("无法确认原矮人「{}」，不能应用培养历史", row.name));
        }
    }
    Ok(())
}

fn prepare_training_source(
    process: &mut ctw_memory::LiveProcess,
    request: &mut TrainingRequest,
) -> Result<TrainingSource, String> {
    let source = training_source(process, process.pid, process.base)?;
    if request.equipment.is_empty() && request.outfit.is_none() {
        return Ok(source);
    }
    let catalog = super::equipment_catalog_for(process);
    if catalog.get("ok") != Some(&serde_json::Value::Bool(true)) {
        return Err(catalog
            .get("error")
            .and_then(|value| value.as_str())
            .unwrap_or("装备目录定位失败")
            .to_string());
    }
    if let Some(items) = request.outfit.as_ref() {
        request.equipment = resolve_outfit(items, &catalog)?;
    } else {
        validate_equipment(&request.equipment, &catalog)?;
    }
    Ok(source)
}

pub fn preview_dwarf_training_preset(
    indices: Vec<i32>,
    profile_id: String,
    level: f64,
    equipment: Option<serde_json::Value>,
) -> serde_json::Value {
    let mut request = match offline_training_request(&indices, &profile_id, level, equipment.as_ref()) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "invalid_request", "error": error}),
    };
    let mut process = match ctw_memory::LiveProcess::attach(super::GAME_EXE) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": format!("附加失败: {error}")}),
    };
    let source = match prepare_training_source(&mut process, &mut request) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    let base = process.base;
    let image = process.image_path();
    let mut game = ctw_game::Game::new(&mut process, base);
    let roster = match game.read_dwarf_roster(image.as_deref()) {
        Ok(roster) => roster,
        Err(error) => return json!({"ok":false,"error":error}),
    };
    match plan_for_roster(
        &mut game,
        &roster.rows,
        &request.indices,
        &request.profile_id,
        request.level,
        &request.equipment,
    ) {
        Ok(plan) => {
            if let Err(error) = ensure_training_world(&mut game, base, source.world) {
                return json!({"ok": false, "state": "stale", "error": error});
            }
            let mut value = plan_json(&plan, source);
            if roster.skipped() > 0 {
                value["roster_warning"] = json!(roster.summary());
            }
            value
        }
        Err(error) => json!({"ok": false, "error": error}),
    }
}

pub fn apply_dwarf_training_preset(
    indices: Vec<i32>,
    profile_id: String,
    level: f64,
    equipment: Option<serde_json::Value>,
    expected_revision: Option<String>,
) -> serde_json::Value {
    let _operation_lock = match TRAINING_OPERATION_LOCK.lock() {
        Ok(value) => value,
        Err(_) => return json!({"ok": false, "error": "培养操作正在退出"}),
    };
    // Reject malformed input before attaching to or suspending the game.
    // Equipment class/index validation remains live because it depends on the
    // current resource catalog.
    let mut request = match offline_training_request(&indices, &profile_id, level, equipment.as_ref()) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "invalid_request", "error": error}),
    };
    let mut process = match ctw_memory::LiveProcess::attach(super::GAME_EXE) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": format!("附加失败: {error}")}),
    };
    if let Err(error) = require_writable_build(process.read_only_build()) {
        return json!({"ok": false, "read_only": true, "error": error});
    }
    let source = match prepare_training_source(&mut process, &mut request) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": error}),
    };
    let base = source.base;
    let source_pid = source.pid;
    let world = source.world;
    let image = process.image_path();
    let save_key = super::structure_identity::current_save_key(&process);
    let source_map = if save_key.is_some() {
        super::map_dimensions(&mut process, base)
            .ok()
            .filter(|dims| dims.1 == world)
    } else {
        None
    };
    if save_key.is_some() && source_map.is_none() {
        return json!({"ok": false, "state": "stale", "error": "地图状态不可读，请重新预览"});
    }
    let plan = {
        let mut game = ctw_game::Game::new(&mut process, base);
        match build_plan(&mut game, image.as_deref(), &request) {
            Ok(value) => value,
            Err(error) => return json!({"ok": false, "error": error}),
        }
    };
    if request.outfit.is_some() && plan.skipped.iter().any(|row| row["reason"] != "装备已符合方案") {
        return json!({"ok":false,"error":"部分居民或装备未能确认，未应用方案，请刷新名单"});
    }
    if plan.rows.is_empty() {
        return json!({"ok": false, "error": "没有符合条件的可修改字段", "skipped": plan.skipped});
    }
    if let Err(error) = validate_training_rows(&plan.rows) {
        return json!({"ok": false, "state": "stale", "error": format!("培养计划无效: {error}")});
    }
    let revision = plan_revision(&plan, source);
    if expected_revision.is_some_and(|expected| !expected.trim().is_empty() && expected != revision)
    {
        return json!({"ok": false, "state": "stale", "error": "预览已过期，世界、居民、技能或装备已变化，请重新预览", "revision": revision});
    }
    if let Some(dims) = source_map {
        if !super::map_source_unchanged(&mut process, base, dims) {
            return json!({"ok": false, "state": "stale", "error": "地图已变化，请重新预览"});
        }
    }
    let _pause = match process.suspend() {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "error": format!("无法暂停游戏: {error}")}),
    };
    let mut game = ctw_game::Game::new(&mut process, base);
    if let Err(error) = ensure_training_world(&mut game, base, world) {
        return json!({"ok": false, "state": "stale", "error": error});
    }
    let current_plan = match build_plan(&mut game, image.as_deref(), &request) {
        Ok(value) => value,
        Err(error) => return json!({"ok": false, "state": "stale", "error": error}),
    };
    if let Err(error) = validate_training_rows(&current_plan.rows) {
        return json!({"ok": false, "state": "stale", "error": format!("当前培养计划无效: {error}")});
    }
    if plan_revision(&current_plan, source) != revision {
        return json!({"ok": false, "state": "stale",
            "error": "暂停前矮人、技能或装备已变化，请重新预览"});
    }
    let mut completed = Vec::new();
    let mut failed = None;
    for row in &plan.rows {
        if let Err(error) = ensure_training_world(&mut game, base, world) {
            let rollback_errors = rollback_rows_for_session(&mut game, base, world, &completed);
            let suffix = if rollback_errors.is_empty() {
                "已回滚".to_string()
            } else {
                format!("回滚失败：{}", rollback_errors.join("; "))
            };
            return json!({"ok": false, "state": "stale", "error": format!("会话已变化：{error}，{suffix}")});
        }
        if let Err((error, write_attempted)) = apply_row(&mut game, row) {
            let mut rows_to_rollback = completed.clone();
            if write_attempted {
                rows_to_rollback.push(row.clone());
            }
            let rollback_errors =
                rollback_rows_for_session(&mut game, base, world, &rows_to_rollback);
            let suffix = if rollback_errors.is_empty() {
                "已回滚".to_string()
            } else {
                format!("回滚失败: {}", rollback_errors.join("; "))
            };
            failed = Some(
                json!({"ok": false, "error": format!("培养预设写入失败: {error}，{suffix}"), "skipped": plan.skipped}),
            );
            break;
        }
        completed.push(row.clone());
        if let Err(error) = ensure_training_world(&mut game, base, world) {
            let rollback_errors = rollback_rows_for_session(&mut game, base, world, &completed);
            let suffix = if rollback_errors.is_empty() {
                "已回滚".to_string()
            } else {
                format!("回滚失败：{}", rollback_errors.join("; "))
            };
            return json!({"ok": false, "state": "stale", "error": format!("会话已变化：{error}，{suffix}")});
        }
    }
    if let Some(result) = failed {
        return result;
    }
    for row in &completed {
        if let Err(error) = ensure_training_world(&mut game, base, world) {
            let rollback_errors = rollback_rows_for_session(&mut game, base, world, &completed);
            return json!({"ok": false, "state": "stale", "error": format!("会话已变化：{error}，回滚{}", if rollback_errors.is_empty() { "成功" } else { "失败" })});
        }
        let skills = if row.skills_after.is_empty() { Vec::new() } else { match game.read_personal_skills(row.address) {
            Ok(value) => value,
            Err(error) => {
                let rollback_errors = rollback_rows_for_session(&mut game, base, world, &completed);
                let suffix = if rollback_errors.is_empty() {
                    "成功".to_string()
                } else {
                    format!("失败: {}", rollback_errors.join("; "))
                };
                return json!({"ok": false, "error": format!("写后读取失败: {error}，回滚{suffix}")});
            }
        }};
        for (skill_id, expected) in &row.skills_after {
            let Some(actual) = skills
                .iter()
                .find(|skill| skill.id == *skill_id)
                .map(|skill| skill.value as f64)
            else {
                let rollback_errors = rollback_rows_for_session(&mut game, base, world, &completed);
                return json!({"ok": false, "error": format!("{} 的技能读回失败，回滚{}", row.name, if rollback_errors.is_empty() { "成功".to_string() } else { format!("失败: {}", rollback_errors.join("; ")) })});
            };
            if (actual - *expected).abs() > 0.05 {
                let rollback_errors = rollback_rows_for_session(&mut game, base, world, &completed);
                return json!({"ok": false, "error": format!("{} 的技能读回不一致，回滚{}", row.name, if rollback_errors.is_empty() { "成功".to_string() } else { format!("失败: {}", rollback_errors.join("; ")) })});
            }
        }
        let equipment_now = if row.equipment_after.is_empty() {
            Vec::new()
        } else {
            match game.read_equipment_checked(row.address) {
                Ok(value) => value,
                Err(error) => {
                    let rollback_errors =
                        rollback_rows_for_session(&mut game, base, world, &completed);
                    return json!({"ok": false, "error": format!("装备读回失败: {error}，回滚{}",
                        if rollback_errors.is_empty() { "成功".to_string() } else { format!("失败: {}", rollback_errors.join("; ")) })});
                }
            }
        };
        for (key, expected) in &row.equipment_after {
            let Some(actual) = equipment_now
                .iter()
                .find(|slot| slot.key == key)
                .map(|slot| slot.value)
            else {
                let rollback_errors = rollback_rows_for_session(&mut game, base, world, &completed);
                return json!({"ok": false, "error": format!("{} 的装备读回失败，回滚{}", row.name, if rollback_errors.is_empty() { "成功".to_string() } else { format!("失败: {}", rollback_errors.join("; ")) })});
            };
            if actual != *expected {
                let rollback_errors = rollback_rows_for_session(&mut game, base, world, &completed);
                return json!({"ok": false, "error": format!("{} 的装备读回不一致，回滚{}", row.name, if rollback_errors.is_empty() { "成功".to_string() } else { format!("失败: {}", rollback_errors.join("; ")) })});
            }
        }
    }
    // 本局数据已核对，记录本地历史时无需继续暂停游戏。
    drop(_pause);
    let undo_rows: Vec<_> = completed.iter().rev().map(reversed_row).collect();
    let undo = json!({"kind": "dwarf_training", "pid": source_pid, "base": base,
        "world": world, "save_key": save_key, "rows": undo_rows});
    let redo = json!({"kind": "dwarf_training", "pid": source_pid, "base": base,
        "world": world, "save_key": save_key, "rows": completed});
    let before = format!("{} 名矮人", completed.len());
    let (title, after) = if plan.profile_id == EQUIPMENT_ONLY {
        ("应用装备方案".to_owned(), format!("更换 {} 个装备槽", completed.iter().map(|r| r.equipment_after.len()).sum::<usize>()))
    } else {
        (format!("矮人培养预设：{}", plan.profile_name), format!("目标技能等级 {:.2}", plan.level))
    };
    let reentry_available = save_key.is_some();
    if let Some(key) = save_key.as_ref() {
        super::push_history_verifiable(
            "dwarf_training",
            title,
            before,
            after,
            Some(undo),
            Some(redo),
            json!({"source_pid": source_pid, "source_base": base,
                "save_key": key, "rows": completed}),
        );
    } else {
        super::push_history(
            "dwarf_training",
            title,
            before,
            after,
            Some(undo),
            Some(redo),
        );
    }
    json!({
        "ok": true,
        "changed": completed.len(),
        "revision": revision,
        "pid": source.pid,
        "skipped": plan.skipped,
        "readback_ok": true,
        "reentry_available": reentry_available,
        "reentry_note": if reentry_available {
            "已记录存档槽位和地图尺寸；重进复核仍需确认槽位未被覆盖"
        } else {
            "未能唯一识别存档，已保留同进程撤销，但无法进行重进复核"
        },
        "profile": {"id": plan.profile_id, "name": plan.profile_name},
    })
}

#[cfg(test)]
mod tests {
    use super::{
        apply_history_rows, apply_row, compare_reentry_rows, current_training_world,
        ensure_training_world, history_row_matches_dwarf, offline_training_request,
        parse_equipment, parse_history_payload, require_writable_build, reversed_row, rollback_row,
        rollback_rows_for_session, training_source, validate_equipment, validate_training_rows,
        TrainingRow, TrainingSource,
    };
    use ctw_memory::{MemError, MemorySource, MockMemory};
    use serde_json::json;
    use std::collections::BTreeMap;

    #[test]
    fn named_outfit_rebinds_after_reordering_but_rejects_ambiguous_ids() {
        let choices = json!({"helmet":"Iron_Hat","boots":null});
        let raw = super::parse_outfit(Some(&choices)).unwrap();
        let mut catalog = json!({"by_index":{"1":{"value":1,"id":"iron_hat","class":"helmet"}}});
        let first = super::resolve_outfit(&raw, &catalog).unwrap();
        assert_eq!(first["helmet"], 1);
        assert_eq!(first["boots"], -1);
        assert_eq!(first.len(), 2);
        catalog["by_index"]["42"] = json!({"value":42,"id":"iron_hat","class":"helmet"});
        assert!(super::resolve_outfit(&raw, &catalog).is_err());
        catalog["by_index"]["1"]["id"] = json!("unrelated");
        assert_eq!(super::resolve_outfit(&raw, &catalog).unwrap()["helmet"], 42);
        catalog["by_index"]["42"]["class"] = json!("boots");
        assert!(super::resolve_outfit(&raw, &catalog).is_err());
        catalog["by_index"]["42"]["id"] = json!("unrelated");
        assert!(super::resolve_outfit(&raw, &catalog).is_err());
        for invalid in [json!({}), json!({"helmet":42}), json!({"helmet":" "}), json!({"miner":null})] {
            assert!(super::parse_outfit(Some(&invalid)).is_err());
        }
        for v in [vec![], vec![1,1], vec![9,-1], (0..41).collect()] {
            assert!(offline_training_request(&v, super::EQUIPMENT_ONLY, 0., Some(&choices)).is_err());
        }
        assert_eq!(super::apply_equipment_loadout(vec![2],choices,String::new())["state"],"stale");
    }

    #[test]
    fn equipment_catalog_lookup_uses_requested_item_index_and_class() {
        let catalog = json!({"by_index": {
            "42": {"value": 42, "class": "helmet"},
            "43": {"value": 43, "class": "weapon"}
        }});
        let valid =
            parse_equipment(Some(&json!({"helmet": 42, "weapon": 43, "boots": -1}))).unwrap();
        assert!(validate_equipment(&valid, &catalog).is_ok());
        let wrong_class = parse_equipment(Some(&json!({"helmet": 43}))).unwrap();
        assert!(validate_equipment(&wrong_class, &catalog).is_err());
        let missing = parse_equipment(Some(&json!({"helmet": 44}))).unwrap();
        assert!(validate_equipment(&missing, &catalog).is_err());
        assert!(parse_equipment(Some(&json!({"unknown": 42}))).is_err());
    }

    #[test]
    fn training_request_protocol_is_validated_without_a_live_process() {
        let request =
            offline_training_request(&[2, 2, 300], " MINER ", 25.0, Some(&json!({"helmet": -1})))
                .unwrap();
        assert_eq!(
            request,
            super::TrainingRequest {
                indices: vec![2],
                profile_id: "miner".into(),
                level: 25.0,
                equipment: BTreeMap::from([("helmet".into(), -1)]),
                outfit: None,
            }
        );
        for (indices, profile, level, equipment) in [
            (Vec::new(), "miner", 25.0, None),
            (vec![1], "unknown", 25.0, None),
            (vec![1], "miner", f64::NAN, None),
            (vec![1], "miner", 25.0, Some(json!([]))),
        ] {
            assert!(
                offline_training_request(&indices, profile, level, equipment.as_ref()).is_err()
            );
        }
    }

    #[test]
    fn equipment_write_rejects_stale_snapshot_and_can_roll_back() {
        let worker = 0x10000u32;
        let mut memory = MockMemory::new();
        let mut slots = vec![0xff; 0x20];
        slots[..4].copy_from_slice(&5i32.to_le_bytes());
        memory.map(worker + 0x7a4, slots);
        let mut game = ctw_game::Game::new(&mut memory, 0);
        let mut row = TrainingRow {
            index: 0,
            name: "test".into(),
            address: worker,
            gender: 0,
            skills_before: BTreeMap::new(),
            skills_after: BTreeMap::new(),
            equipment_before: BTreeMap::from([("helmet".into(), 4)]),
            equipment_after: BTreeMap::from([("helmet".into(), 42)]),
        };
        assert!(apply_row(&mut game, &row).is_err());
        assert_eq!(game.read_equipment_checked(worker).unwrap()[1].value, 5);
        row.equipment_before.insert("helmet".into(), 5);
        game.write_equipment(worker, &[("helmet", 42)]).unwrap();
        assert!(!apply_row(&mut game, &row).unwrap_err().1);
        assert_eq!(game.read_equipment_checked(worker).unwrap()[1].value, 42);
        game.write_equipment(worker, &[("helmet", 5)]).unwrap();
        apply_row(&mut game, &row).unwrap();
        assert_eq!(game.read_equipment_checked(worker).unwrap()[1].value, 42);
        rollback_row(&mut game, &row).unwrap();
        assert_eq!(game.read_equipment_checked(worker).unwrap()[1].value, 5);
    }

    #[test]
    fn unreadable_equipment_is_not_an_empty_slot() {
        let worker = 0x10000u32;
        let mut memory = MockMemory::new();
        memory.map(worker + 0x7a4, (-1i32).to_le_bytes().to_vec());
        let mut game = ctw_game::Game::new(&mut memory, 0);
        assert!(game.read_equipment_checked(worker).is_err());
    }

    #[test]
    fn history_preflights_every_dwarf_and_round_trips_equipment() {
        let mut memory = MockMemory::new();
        for (worker, value) in [(0x10000u32, 5i32), (0x20000u32, 9i32)] {
            let mut slots = vec![0xff; 0x20];
            slots[..4].copy_from_slice(&value.to_le_bytes());
            memory.map(worker + 0x7a4, slots);
        }
        let mut game = ctw_game::Game::new(&mut memory, 0);
        let make_row = |index, address, before, after| TrainingRow {
            index,
            name: format!("dwarf {index}"),
            address,
            gender: 0,
            skills_before: BTreeMap::new(),
            skills_after: BTreeMap::new(),
            equipment_before: BTreeMap::from([("helmet".into(), before)]),
            equipment_after: BTreeMap::from([("helmet".into(), after)]),
        };
        let first = make_row(0, 0x10000, 5, 42);
        let mut second = make_row(1, 0x20000, 8, 43);
        assert!(apply_history_rows(&mut game, &[first.clone(), second.clone()]).is_err());
        assert_eq!(game.read_equipment_checked(0x10000).unwrap()[1].value, 5);
        second.equipment_before.insert("helmet".into(), 9);
        let rows = vec![first, second];
        apply_history_rows(&mut game, &rows).unwrap();
        assert_eq!(game.read_equipment_checked(0x10000).unwrap()[1].value, 42);
        assert_eq!(game.read_equipment_checked(0x20000).unwrap()[1].value, 43);
        let undo: Vec<_> = rows.iter().rev().map(reversed_row).collect();
        apply_history_rows(&mut game, &undo).unwrap();
        assert_eq!(game.read_equipment_checked(0x10000).unwrap()[1].value, 5);
        assert_eq!(game.read_equipment_checked(0x20000).unwrap()[1].value, 9);
        apply_history_rows(&mut game, &rows).unwrap();
        assert_eq!(game.read_equipment_checked(0x10000).unwrap()[1].value, 42);
    }

    struct FailOnce {
        memory: MockMemory,
        address: u32,
        failed: bool,
    }

    struct IgnoreWrite {
        memory: MockMemory,
        address: u32,
    }

    impl MemorySource for IgnoreWrite {
        fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
            self.memory.read(addr, len)
        }

        fn write(&mut self, addr: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
            if addr == self.address {
                Ok(())
            } else {
                self.memory.write(addr, bytes)
            }
        }
    }

    impl MemorySource for FailOnce {
        fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
            self.memory.read(addr, len)
        }

        fn write(&mut self, addr: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
            if addr == self.address && !self.failed {
                self.failed = true;
                return Err(MemError::Unmapped {
                    addr,
                    len: bytes.len(),
                });
            }
            self.memory.write(addr, bytes)
        }
    }

    fn training_memory() -> (MockMemory, TrainingRow) {
        let worker = 0x10000u32;
        let record = 0x30000u32;
        let node = 0x40000u32;
        let definition = 0x50000u32;
        let mut memory = MockMemory::new();
        memory.map(
            ctw_game::item_offsets::V1_WORLD,
            0x20000u32.to_le_bytes().to_vec(),
        );
        let mut slots = vec![0xff; 0x20];
        slots[..4].copy_from_slice(&5i32.to_le_bytes());
        memory.map(worker + 0x7a4, slots);
        let mut vector = Vec::new();
        for value in [record, record + 0x2c, record + 0x2c] {
            vector.extend_from_slice(&value.to_le_bytes());
        }
        memory.map(worker + 0x888, vector);
        let mut record_bytes = vec![0u8; 0x2c];
        record_bytes[..4].copy_from_slice(&node.to_le_bytes());
        let value = 15f32.to_bits().to_le_bytes();
        record_bytes[4..8].copy_from_slice(&value);
        record_bytes[8..12].copy_from_slice(&value);
        memory.map(record, record_bytes);
        memory.map(node, definition.to_le_bytes().to_vec());
        let mut id = vec![0u8; 32];
        id[..5].copy_from_slice(b"miner");
        memory.map(definition + 0x58, id);
        let row = TrainingRow {
            index: 0,
            name: "test".into(),
            address: worker,
            gender: 0,
            skills_before: BTreeMap::from([("miner".into(), 15.0)]),
            skills_after: BTreeMap::from([("miner".into(), 100.0)]),
            equipment_before: BTreeMap::from([("helmet".into(), 5)]),
            equipment_after: BTreeMap::from([("helmet".into(), 42)]),
        };
        (memory, row)
    }

    #[test]
    fn steam_training_uses_the_loaded_world_and_roster_for_preview_apply_and_rollback() {
        struct SteamRoster(u32, MockMemory);
        impl MemorySource for SteamRoster {
            fn read_build(&self) -> Option<u32> {
                Some(self.0)
            }
            fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
                self.1.read(addr, len)
            }
            fn write(&mut self, addr: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
                self.1.write(addr, bytes)
            }
        }

        const BASE: u32 = 0x400000;
        const WORLD: u32 = 0x8200_0000;
        const MANAGER: u32 = 0x60000;
        const LIST: u32 = 0x70000;
        // Only map the reviewed singleton pair for each loaded image. A fallback
        // to the previous build or to the non-Steam gender field must fail.
        for (build, world_rva, workers_rva) in [
            (ctw_memory::STEAM_27501645, 0xeb0ea0, 0xe8f554),
            (ctw_memory::STEAM_27594712, 0xeb2650, 0xe9054c),
        ] {
            let (mut memory, row) = training_memory();
            for (address, value) in [
                (BASE + world_rva, WORLD),
                (BASE + workers_rva, MANAGER),
                (MANAGER + 0x40, LIST),
                (MANAGER + 0x44, LIST + 4),
                (LIST, row.address),
                (row.address + 0x18c, 0),
                (row.address + 0x938, 1),
                (row.address + 0x428, 25f32.to_bits()),
                (row.address + 0x42c, 60f32.to_bits()),
            ] {
                memory.map(address, value.to_le_bytes().to_vec());
            }
            let before = memory.snapshot();
            let mut memory = SteamRoster(build, memory);
            let source = training_source(&mut memory, 123, BASE).unwrap();
            assert_eq!((source.build, source.world), (Some(build), WORLD));
            require_writable_build(source.build).unwrap();
            let request =
                offline_training_request(&[0], "miner", 100., Some(&json!({"helmet": 42})))
                    .unwrap();
            let mut game = ctw_game::Game::new(&mut memory, BASE);
            let roster = game.read_dwarf_roster(None).unwrap();
            assert_eq!(roster.skipped(), 0);
            // The outfit path must touch the selected slot only, leaving all skills intact.
            let outfit = super::plan_for_roster(
                &mut game, &roster.rows, &[0], super::EQUIPMENT_ONLY, 0., &request.equipment
            ).unwrap();
            assert_eq!(outfit.rows.len(), 1);
            let chosen = &outfit.rows[0];
            assert!(chosen.skills_before.is_empty() && chosen.skills_after.is_empty());
            assert_eq!(chosen.equipment_after, request.equipment);
            let before_skills = game.read_personal_skills(row.address).unwrap()[0].value;
            apply_row(&mut game, chosen).unwrap();
            super::verify_row_state(&mut game, chosen, true).unwrap();
            assert_eq!(game.read_personal_skills(row.address).unwrap()[0].value, before_skills);
            assert!(rollback_rows_for_session(&mut game, BASE, WORLD, &outfit.rows).is_empty());
            let preview = super::plan_for_roster(
                &mut game,
                &roster.rows,
                &request.indices,
                &request.profile_id,
                request.level,
                &request.equipment,
            )
            .unwrap();
            let plan = super::build_plan(&mut game, None, &request).unwrap();
            assert_eq!(
                super::plan_revision(&preview, source),
                super::plan_revision(&plan, source)
            );
            assert_eq!(plan.rows.len(), 1);
            let target = &plan.rows[0];
            assert_eq!(target.gender, 1);
            assert_eq!(target.skills_before, row.skills_before);
            assert_eq!(target.equipment_before, row.equipment_before);
            super::ensure_history_roster(&plan.rows, &roster.rows).unwrap();
            ensure_training_world(&mut game, BASE, WORLD).unwrap();
            apply_row(&mut game, target).unwrap();
            super::verify_row_state(&mut game, target, true).unwrap();
            assert!(rollback_rows_for_session(&mut game, BASE, WORLD, &plan.rows).is_empty());
            assert_eq!(memory.1.snapshot(), before);

            // Changing just the reported image must never reuse the other roots.
            memory.0 = if build == ctw_memory::STEAM_27594712 {
                ctw_memory::STEAM_27501645
            } else {
                ctw_memory::STEAM_27594712
            };
            assert!(training_source(&mut memory, 123, BASE).is_err());
            let mut game = ctw_game::Game::new(&mut memory, BASE);
            assert!(super::build_plan(&mut game, None, &request).is_err());
        }
    }

    #[test]
    fn training_never_adds_a_skill_to_an_empty_worker_even_when_changing_equipment() {
        let (mut memory, row) = training_memory();
        memory
            .write(row.address + ctw_game::skill_offsets::V1_VECTOR, &[0; 12])
            .unwrap();
        let before = memory.snapshot();
        let roster = [ctw_game::Dwarf {
            hero: None,
            max_satiety: 10.,
            index: row.index,
            address: row.address,
            name: row.name.clone(),
            gender: row.gender,
            hp: None,
            max_hp: None,
            satiety: None,
            x: 0.,
            y: 0.,
        }];
        let mut game = ctw_game::Game::new(&mut memory, 0);
        let skipped =
            super::plan_for_roster(&mut game, &roster, &[0], "miner", 100., &BTreeMap::new())
                .unwrap();
        assert!(skipped.rows.is_empty());
        assert_eq!(skipped.skipped.len(), 1);
        let plan = super::plan_for_roster(
            &mut game,
            &roster,
            &[0],
            "miner",
            100.,
            &row.equipment_after,
        )
        .unwrap();
        assert_eq!(plan.rows.len(), 1);
        assert!(plan.rows[0].skills_before.is_empty() && plan.rows[0].skills_after.is_empty());
        assert!(apply_history_rows(&mut game, &[row.clone()]).is_err());
        apply_history_rows(&mut game, &plan.rows).unwrap();
        assert!(game.read_personal_skills(row.address).unwrap().is_empty());
        assert_eq!(
            game.read_equipment_checked(row.address).unwrap()[1].value,
            42
        );
        apply_history_rows(&mut game, &[reversed_row(&plan.rows[0])]).unwrap();
        assert_eq!(memory.snapshot(), before);
    }

    #[test]
    fn skill_profiles_survive_unavailable_equipment_and_report_read_only() {
        let skills =
            crate::training_profiles_from_catalog(&json!({"ok":false,"error":"目录不可用"}));
        assert_eq!(skills["profiles"].as_array().unwrap().len(), 5);
        assert_eq!(skills["equipment_error"], "目录不可用");
        assert_eq!(skills["equipment_slots"], json!([]));
        let catalog =
            crate::training_profiles_from_catalog(&json!({"ok":true,"pid":123,"read_only":true,
            "by_class":{"helmet":[{"value":42,"name":"铁头盔"}]}}));
        assert_eq!(catalog["pid"], 123);
        let slots = catalog["equipment_slots"].as_array().unwrap();
        assert_eq!(slots.len(), 8);
        assert!(slots.iter().all(|s| s["write_state"] == "read_only"));
        assert_eq!(
            slots.iter().find(|s| s["key"] == "helmet").unwrap()["options"][0]["name"],
            "铁头盔"
        );
    }

    /// Use real resource classifications but assign synthetic numbers only inside this fixture.
    #[test]
    fn local_equipment_preview_for_replay() {
        let Some(root) = std::env::var_os("CTW_EQUIPMENT_ROOT") else {
            return;
        };
        let classes = crate::equipment_resources::load_classes(std::path::Path::new(&root));
        let mut ids = classes.keys().collect::<Vec<_>>();
        ids.sort();
        let catalog = crate::group_equipment(
            789,
            true,
            &classes,
            ids.iter()
                .enumerate()
                .map(|(i, id)| (i as i32, id.as_str(), None)),
        );
        let profiles = crate::training_profiles_from_catalog(&catalog);
        let slots = profiles["equipment_slots"].as_array().unwrap();
        assert_eq!(slots.len(), 8);
        assert_eq!(catalog["by_index"].as_object().unwrap().len(), ids.len());
        let (mut memory, row) = training_memory();
        let mut game = ctw_game::Game::new(&mut memory, 0);
        let target = slots
            .iter()
            .map(|slot| {
                let key = slot["key"].as_str().unwrap();
                let opt = slot["options"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|opt| {
                        opt["value"] != 5
                            && opt["name"]
                                .as_str()
                                .is_some_and(|name| name.chars().any(|c| !c.is_ascii()))
                    })
                    .unwrap_or_else(|| slot["options"].as_array().unwrap().first().unwrap());
                (key.to_string(), opt["value"].as_i64().unwrap() as i32)
            })
            .collect::<BTreeMap<_, _>>();
        validate_equipment(&target, &catalog).unwrap();
        let roster = [ctw_game::Dwarf {
            hero: None,
            max_satiety: 10.,
            index: 0,
            address: row.address,
            name: "样本".to_owned(),
            gender: 0,
            hp: None,
            max_hp: None,
            satiety: None,
            x: 0.,
            y: 0.,
        }];
        let plan =
            super::plan_for_roster(&mut game, &roster, &[0], "miner", 100., &target).unwrap();
        let source = training_source(&mut memory, 789, 0).unwrap();
        let result = super::plan_json(&plan, source);
        assert_eq!(
            result["rows"][0]["equipment_changes"]
                .as_array()
                .unwrap()
                .len(),
            8
        );
        if std::env::var_os("CTW_UI_FIXTURES").is_some() {
            println!(
                "CTW_TRAINING={}",
                json!({"profiles":profiles,"preview":result,"requested":target,"items":ids.len()})
            );
        }
    }

    #[test]
    fn preview_binds_worker_process_and_skips_unavailable_targets() {
        let (mut memory, row) = training_memory();
        let source = training_source(&mut memory, 123, 0).unwrap();
        let mut game = ctw_game::Game::new(&mut memory, 0);
        let roster = [ctw_game::Dwarf {
            hero: None,
            max_satiety: 10.,
            address: row.address,
            index: 2,
            name: "样本".into(),
            gender: 0,
            hp: None,
            max_hp: None,
            satiety: None,
            x: 0.,
            y: 0.,
        }];
        let mut plan = super::plan_for_roster(
            &mut game,
            &roster,
            &[2, 8],
            "miner",
            100.,
            &row.equipment_after,
        )
        .unwrap();
        let data = super::plan_json(&plan, source);
        assert_eq!(data["pid"], 123);
        assert_eq!(data["rows"][0]["address"], "0x10000");
        assert_eq!(data["rows"][0]["equipment_changes"][0]["before"], 5);
        assert_eq!(data["rows"][0]["skill_changes"][0]["after"], 100.);
        assert_eq!(data["changed"], 1);
        assert_eq!(data["skipped"][0]["idx"], 8);
        for changed in [
            TrainingSource { pid: 321, ..source },
            TrainingSource {
                base: 0x400000,
                ..source
            },
            TrainingSource {
                build: Some(ctw_memory::STEAM_27594712),
                ..source
            },
            TrainingSource {
                world: 0x60000,
                ..source
            },
        ] {
            assert_ne!(
                super::plan_json(&plan, changed)["revision"],
                data["revision"]
            );
        }
        plan.rows[0].name = "另一人".into();
        assert_ne!(
            super::plan_json(&plan, source)["revision"],
            data["revision"]
        );
        let same = super::plan_for_roster(
            &mut game,
            &roster,
            &[2],
            "miner",
            15.,
            &row.equipment_before,
        )
        .unwrap();
        assert!(same.rows.is_empty());
        assert_eq!(same.skipped[0]["reason"], "当前值已符合预设");
        let missing = super::plan_for_roster(
            &mut game,
            &roster,
            &[2],
            "miner",
            100.,
            &BTreeMap::from([("absent".into(), 1)]),
        )
        .unwrap();
        assert!(missing.rows.is_empty());
        assert_eq!(missing.skipped.len(), 1);
        let mut unnamed = roster[0].clone();
        unnamed.name.clear();
        let unverified = super::plan_for_roster(
            &mut game,
            &[unnamed],
            &[2],
            "miner",
            100.,
            &row.equipment_after,
        )
        .unwrap();
        assert!(unverified.rows.is_empty());
        assert_eq!(unverified.skipped[0]["idx"], 2);
        assert!(unverified.skipped[0]["reason"]
            .as_str()
            .unwrap()
            .contains("姓名"));
    }

    #[test]
    fn training_history_round_trips_skill_and_equipment() {
        let (mut memory, row) = training_memory();
        let mut game = ctw_game::Game::new(&mut memory, 0);
        apply_history_rows(&mut game, &[row.clone()]).unwrap();
        assert_eq!(
            game.read_personal_skills(row.address).unwrap()[0].value,
            100.0
        );
        assert_eq!(
            game.read_equipment_checked(row.address).unwrap()[1].value,
            42
        );
        apply_history_rows(&mut game, &[reversed_row(&row)]).unwrap();
        assert_eq!(
            game.read_personal_skills(row.address).unwrap()[0].value,
            15.0
        );
        assert_eq!(
            game.read_equipment_checked(row.address).unwrap()[1].value,
            5
        );
        apply_history_rows(&mut game, &[row]).unwrap();
    }

    #[test]
    fn failed_equipment_write_restores_skill_and_equipment() {
        let (memory, row) = training_memory();
        let mut source = FailOnce {
            memory,
            address: row.address + 0x7a4,
            failed: false,
        };
        let mut game = ctw_game::Game::new(&mut source, 0);
        assert!(apply_history_rows(&mut game, &[row.clone()]).is_err());
        assert_eq!(
            game.read_personal_skills(row.address).unwrap()[0].value,
            15.0
        );
        assert_eq!(
            game.read_equipment_checked(row.address).unwrap()[1].value,
            5
        );
    }

    #[test]
    fn rollback_requires_a_final_readback_of_the_before_snapshot() {
        let (mut memory, row) = training_memory();
        memory
            .write(row.address + 0x7a4, &42i32.to_le_bytes())
            .unwrap();
        let mut source = IgnoreWrite {
            memory,
            address: row.address + 0x7a4,
        };
        let mut game = ctw_game::Game::new(&mut source, 0);
        let error = rollback_row(&mut game, &row).unwrap_err();
        assert!(error.contains("回滚读回失败"));
        assert_eq!(
            game.read_equipment_checked(row.address).unwrap()[1].value,
            42
        );
    }

    #[test]
    fn rollback_continues_other_fields_after_one_skill_is_missing() {
        let (mut memory, mut row) = training_memory();
        let mut game = ctw_game::Game::new(&mut memory, 0);
        apply_row(&mut game, &row).unwrap();
        row.skills_before.insert("smith".into(), 12.0);
        row.skills_after.insert("smith".into(), 100.0);

        let error = rollback_row(&mut game, &row).unwrap_err();
        assert!(error.contains("缺少技能槽"));
        assert_eq!(
            game.read_personal_skills(row.address).unwrap()[0].value,
            15.0
        );
        assert_eq!(
            game.read_equipment_checked(row.address).unwrap()[1].value,
            5
        );
    }

    #[test]
    fn batch_failure_rolls_back_completed_and_failed_rows() {
        let (mut memory, first) = training_memory();
        let second_worker = 0x20000u32;
        let mut second_slots = vec![0xff; 0x20];
        second_slots[..4].copy_from_slice(&9i32.to_le_bytes());
        memory.map(second_worker + 0x7a4, second_slots);
        let second = TrainingRow {
            index: 1,
            name: "second".into(),
            address: second_worker,
            gender: 0,
            skills_before: BTreeMap::new(),
            skills_after: BTreeMap::new(),
            equipment_before: BTreeMap::from([("helmet".into(), 9)]),
            equipment_after: BTreeMap::from([("helmet".into(), 43)]),
        };
        let mut source = FailOnce {
            memory,
            address: second_worker + 0x7a4,
            failed: false,
        };
        let mut game = ctw_game::Game::new(&mut source, 0);
        assert!(apply_history_rows(&mut game, &[first.clone(), second]).is_err());
        assert_eq!(
            game.read_personal_skills(first.address).unwrap()[0].value,
            15.0
        );
        assert_eq!(
            game.read_equipment_checked(first.address).unwrap()[1].value,
            5
        );
        assert_eq!(
            game.read_equipment_checked(second_worker).unwrap()[1].value,
            9
        );
    }

    #[test]
    fn history_payload_has_strict_identity_and_row_validation() {
        let (_, row) = training_memory();
        let mut payload = json!({
            "kind": "dwarf_training",
            "pid": 123,
            "base": 0x400000u32,
            "world": 0x50000u32,
            "save_key": null,
            "rows": [row.clone()],
        });
        assert!(parse_history_payload(&payload).is_ok());

        payload["kind"] = json!("other");
        assert!(parse_history_payload(&payload).is_err());
        payload["kind"] = json!("dwarf_training");
        payload["base"] = json!(u64::from(u32::MAX) + 1);
        assert!(parse_history_payload(&payload).is_err());
        payload["base"] = json!(0x400000u32);
        payload["save_key"] = json!("");
        assert!(parse_history_payload(&payload).is_err());

        let mut mismatched = row.clone();
        mismatched.equipment_after.clear();
        payload["save_key"] = serde_json::Value::Null;
        payload["rows"] = json!([mismatched]);
        assert!(parse_history_payload(&payload).is_err());
    }

    #[test]
    fn training_write_guard_accepts_only_reviewed_steam_builds() {
        assert!(require_writable_build(Some(ctw_memory::STEAM_27501645)).is_ok());
        assert!(require_writable_build(Some(ctw_memory::STEAM_27594712)).is_ok());
        assert!(require_writable_build(Some(ctw_memory::STEAM_27594712 + 1)).is_err());
        assert!(require_writable_build(Some(ctw_memory::STEAM_27313933)).is_err());
        assert!(require_writable_build(None).is_err());
        assert_eq!(
            require_writable_build(Some(ctw_memory::STEAM_27408575)).unwrap_err(),
            "Steam 构建 27408575 尚未开放培养计划写入"
        );
        assert!(require_writable_build(Some(1234)).is_err());
    }

    #[test]
    fn training_rows_reject_non_finite_and_duplicate_targets() {
        let (_, row) = training_memory();
        let mut non_finite = row.clone();
        non_finite.skills_before.insert("miner".into(), f64::NAN);
        assert!(validate_training_rows(&[non_finite]).is_err());

        let mut duplicate = row.clone();
        duplicate.index = 1;
        assert!(validate_training_rows(&[row, duplicate]).is_err());
    }

    #[test]
    fn training_inputs_reject_unknown_skill_ids_and_non_object_equipment() {
        assert!(parse_equipment(Some(&json!([]))).is_err());
        assert!(parse_equipment(Some(&json!("helmet"))).is_err());

        let (_, mut row) = training_memory();
        row.skills_before.insert("made_up_skill".into(), 1.0);
        row.skills_after.insert("made_up_skill".into(), 2.0);
        assert!(validate_training_rows(&[row]).is_err());
    }

    #[test]
    fn training_session_guard_rejects_world_replacement() {
        let base = 0x400000u32;
        let world_address = base + ctw_game::item_offsets::V1_WORLD;
        let mut memory = MockMemory::new();
        memory.map(world_address, 0x20000u32.to_le_bytes().to_vec());
        let mut game = ctw_game::Game::new(&mut memory, base);
        assert_eq!(current_training_world(&mut game, base).unwrap(), 0x20000);
        assert!(ensure_training_world(&mut game, base, 0x10000).is_err());
    }

    #[test]
    fn rollback_refuses_to_touch_a_replaced_world() {
        let base = 0x400000u32;
        let worker = 0x10000u32;
        let world = 0x20000u32;
        let replacement = 0x30000u32;
        let mut memory = MockMemory::new();
        memory.map(
            base + ctw_game::item_offsets::V1_WORLD,
            world.to_le_bytes().to_vec(),
        );
        let mut slots = vec![0xff; 0x20];
        slots[..4].copy_from_slice(&5i32.to_le_bytes());
        memory.map(worker + 0x7a4, slots);
        let row = TrainingRow {
            index: 0,
            name: "测试矮人".into(),
            address: worker,
            gender: 0,
            skills_before: BTreeMap::new(),
            skills_after: BTreeMap::new(),
            equipment_before: BTreeMap::from([("helmet".into(), 5)]),
            equipment_after: BTreeMap::from([("helmet".into(), 42)]),
        };
        let mut game = ctw_game::Game::new(&mut memory, base);
        apply_row(&mut game, &row).unwrap();
        assert_eq!(game.read_equipment_checked(worker).unwrap()[1].value, 42);

        let errors = rollback_rows_for_session(&mut game, base, replacement, &[row.clone()]);
        assert_eq!(errors.len(), 2);
        assert!(errors[0].contains("拒绝继续回滚"));
        assert!(errors[1].contains("回滚后会话校验失败"));
        assert_eq!(game.read_equipment_checked(worker).unwrap()[1].value, 42);
    }

    #[test]
    fn reentry_requires_unique_dwarf_and_compares_skills_and_equipment() {
        let (mut memory, row) = training_memory();
        let mut game = ctw_game::Game::new(&mut memory, 0);
        let dwarf = ctw_game::Dwarf {
            hero: None,
            max_satiety: 10.,
            index: 7,
            address: row.address,
            name: row.name.clone(),
            gender: row.gender,
            x: 0.0,
            y: 0.0,
            hp: None,
            max_hp: None,
            satiety: None,
        };
        assert!(
            !compare_reentry_rows(&mut game, &[row.clone()], &[dwarf.clone()])
                .unwrap()
                .0
        );
        assert!(
            compare_reentry_rows(&mut game, &[row.clone()], &[dwarf.clone(), dwarf.clone()])
                .is_err()
        );
        apply_history_rows(&mut game, &[row.clone()]).unwrap();
        assert!(compare_reentry_rows(&mut game, &[row], &[dwarf]).unwrap().0);
    }

    #[test]
    fn reentry_allows_address_reallocation_when_name_and_gender_remain_unique() {
        let old_address = 0x10000u32;
        let new_address = 0x20000u32;
        let mut memory = MockMemory::new();
        let mut slots = vec![0xff; 0x20];
        slots[..4].copy_from_slice(&42i32.to_le_bytes());
        memory.map(new_address + 0x7a4, slots);
        let row = TrainingRow {
            index: 0,
            name: "重进样本".into(),
            address: old_address,
            gender: 1,
            skills_before: BTreeMap::new(),
            skills_after: BTreeMap::new(),
            equipment_before: BTreeMap::from([("helmet".into(), 5)]),
            equipment_after: BTreeMap::from([("helmet".into(), 42)]),
        };
        let dwarf = ctw_game::Dwarf {
            hero: None,
            max_satiety: 10.,
            index: 8,
            address: new_address,
            name: row.name.clone(),
            gender: row.gender,
            x: 0.0,
            y: 0.0,
            hp: None,
            max_hp: None,
            satiety: None,
        };
        let mut game = ctw_game::Game::new(&mut memory, 0);
        let (matched, _, live) = compare_reentry_rows(&mut game, &[row], &[dwarf]).unwrap();
        assert!(matched);
        assert_eq!(live[0]["equipment"]["helmet"], 42);
    }

    #[test]
    fn history_requires_the_same_dwarf_identity_after_refresh() {
        let row = TrainingRow {
            index: 7,
            address: 0x10000,
            name: "样本".into(),
            gender: 0,
            skills_before: BTreeMap::new(),
            skills_after: BTreeMap::new(),
            equipment_before: BTreeMap::new(),
            equipment_after: BTreeMap::new(),
        };
        let same = ctw_game::Dwarf {
            hero: None,
            max_satiety: 10.,
            index: 7,
            address: 0x10000,
            name: "样本".into(),
            gender: 0,
            x: 0.0,
            y: 0.0,
            hp: None,
            max_hp: None,
            satiety: None,
        };
        assert!(history_row_matches_dwarf(&row, &same));
        let rows = std::slice::from_ref(&row);
        assert!(super::ensure_history_roster(rows, std::slice::from_ref(&same)).is_ok());
        assert!(super::ensure_history_roster(rows, &[same.clone(), same.clone()]).is_err());
        for changed in [
            ctw_game::Dwarf {
                name: "替换居民".into(),
                ..same.clone()
            },
            ctw_game::Dwarf {
                gender: 1,
                ..same.clone()
            },
            ctw_game::Dwarf {
                index: 8,
                ..same.clone()
            },
            ctw_game::Dwarf {
                address: 0x20000,
                ..same.clone()
            },
        ] {
            assert!(!history_row_matches_dwarf(&row, &changed));
            assert!(super::ensure_history_roster(rows, &[changed]).is_err());
        }
    }

    #[test]
    #[ignore = "One existing skill and helmet on an explicitly selected resident, with readback and immediate restoration"]
    fn current_world_training_and_gear_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        crate::reports::TEST_REPORT_DIR
            .set(tmp.path().to_owned())
            .unwrap();
        let mut process = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
        let base = process.base;
        let world = crate::world_session::source(&mut process).unwrap();
        assert_eq!(process.read_only_build(), Some(ctw_memory::STEAM_27594712));
        assert_eq!(
            std::env::var("CTW_RESIDENT_TRIAL_WORLD").unwrap(),
            format!("{}/{world}", process.pid)
        );
        let serial: u32 = std::env::var("CTW_TRAINING_RESIDENT")
            .unwrap()
            .parse()
            .unwrap();
        assert_ne!(serial, 0);
        let image = process.image_path();
        let mut game = ctw_game::Game::new(&mut process, base);
        let roster = game.read_dwarf_roster(image.as_deref()).unwrap();
        assert_eq!(roster.skipped(), 0);
        let mut selected = roster.rows.iter().filter(|r| {
            game.peek_i32(r.address + 0x74)
                .filter(|a| ctw_game::valid_runtime_pointer(*a))
                .and_then(|t| game.peek_i32(t as u32 + 0x7c))
                == Some(serial as i32)
        });
        let selected = match (selected.next(), selected.next()) {
            (Some(row), None) => row,
            _ => panic!("resident identity unavailable"),
        };
        let skills = game.read_personal_skills(selected.address).unwrap();
        let (profile, _, _) = crate::TRAINING_PROFILES
            .iter()
            .find(|(_, _, ids)| {
                skills
                    .iter()
                    .filter(|s| ids.contains(&s.id.as_str()))
                    .count()
                    == 1
            })
            .unwrap();
        let gear = game.read_equipment_checked(selected.address).unwrap();
        let helmet = gear.iter().find(|slot| slot.key == "helmet").unwrap().value;
        let catalog = crate::get_dwarf_equipment_catalog();
        let choices = catalog["by_class"]["helmet"]
            .as_array()
            .expect("missing helmet list");
        let other = choices
            .iter()
            .filter_map(|v| v["value"].as_i64())
            .map(|v| v as i32)
            .filter(|v| *v >= 0 && *v != helmet)
            .min_by_key(|v| i32::abs_diff(*v, helmet))
            .unwrap();
        let equipment = json!({"helmet":other});
        let indices = vec![selected.index];
        let level = 37.0;
        let mut request =
            super::offline_training_request(&indices, profile, level, Some(&equipment)).unwrap();
        let source = super::prepare_training_source(&mut process, &mut request).unwrap();
        let mut game = ctw_game::Game::new(&mut process, base);
        let plan = super::build_plan(&mut game, image.as_deref(), &request).unwrap();
        assert_eq!(plan.rows.len(), 1);
        let row = &plan.rows[0];
        assert_eq!(row.address, selected.address);
        assert_eq!(row.skills_after.len(), 1);
        assert_eq!(row.equipment_after.len(), 1);
        let preview = super::preview_dwarf_training_preset(
            indices.clone(),
            profile.to_string(),
            level,
            Some(equipment.clone()),
        );
        let revision = super::plan_revision(&plan, source);
        assert_eq!(preview["revision"], revision, "{preview}");
        assert_eq!(preview["changed"], 1);
        assert_eq!(
            crate::world_session::source(&mut process).as_ref(),
            Some(&world)
        );
        eprintln!(
            "training preview: {} serial={} skill={:?} -> {:?}, helmet={} -> {}",
            row.name, serial, row.skills_before, row.skills_after, helmet, other
        );
        let restore = json!({"kind":"dwarf_training","pid":process.pid,"base":base,
            "world":source.world,"save_key":null,"rows":[super::reversed_row(row)]});
        super::parse_history_payload(&restore).unwrap();
        let applied = super::apply_dwarf_training_preset(
            indices,
            profile.to_string(),
            level,
            Some(equipment),
            Some(revision),
        );
        assert_eq!(applied["ok"], true, "{applied}");
        let mut game = ctw_game::Game::new(&mut process, base);
        let observed = super::verify_row_state(&mut game, row, true);
        let actual = game.read_equipment_checked(selected.address);
        let undo = super::apply_history(&restore);
        assert!(undo.is_ok(), "restore failed {undo:?}");
        let mut game = ctw_game::Game::new(&mut process, base);
        super::verify_row_state(&mut game, row, false).unwrap();
        assert_eq!(game.read_equipment_checked(selected.address).unwrap(), gear);
        assert_eq!(
            skills.iter().map(|s| (&s.id, s.value)).collect::<Vec<_>>(),
            game.read_personal_skills(selected.address)
                .unwrap()
                .iter()
                .map(|s| (&s.id, s.value))
                .collect::<Vec<_>>()
        );
        assert_eq!(applied["readback_ok"], true);
        observed.unwrap();
        let actual = actual.unwrap();
        for slot in &gear {
            assert_eq!(
                actual.iter().find(|v| v.key == slot.key).unwrap().value,
                if slot.key == "helmet" {
                    other
                } else {
                    slot.value
                }
            );
        }
        eprintln!("training readback confirmed and restored, all {} equipment slots and {} skill(s) matched",gear.len(),skills.len());
    }

    #[test]
    #[ignore = "需要正在运行的 Steam 27501645 或 27594712 世界，现场应用后通过历史撤销恢复"]
    fn current_steam_training_apply_and_undo_round_trip() {
        let roster = crate::read_dwarves();
        assert_eq!(roster.ok, true, "{:?}", roster.error);
        let mut selected = None;
        for row in &roster.dwarves {
            for (profile_id, _, _) in crate::TRAINING_PROFILES {
                let preview = super::preview_dwarf_training_preset(
                    vec![row.index],
                    profile_id.into(),
                    100.0,
                    None,
                );
                if preview["ok"] == true && preview["changed"].as_u64().unwrap_or(0) > 0 {
                    selected = Some((row.index, profile_id.to_string(), preview));
                    break;
                }
            }
            if selected.is_some() {
                break;
            }
        }
        let (index, profile_id, preview) = selected.expect("当前世界没有可测试培养目标");
        let revision = preview["revision"].as_str().map(str::to_owned);
        let applied =
            super::apply_dwarf_training_preset(vec![index], profile_id, 100.0, None, revision);
        if applied["ok"] != true {
            panic!("培养现场应用失败：{applied}");
        }

        let history = crate::get_operation_history();
        let id = history["history"]
            .as_array()
            .and_then(|rows| {
                rows.iter()
                    .rev()
                    .find(|row| row["kind"] == "dwarf_training")
            })
            .and_then(|row| row["id"].as_u64())
            .expect("培养操作没有写入历史记录");
        let undone = crate::undo_operation(id);
        assert_eq!(undone["ok"], true, "培养现场撤销失败：{undone}");
        let redone = crate::redo_operation(id);
        assert_eq!(redone["ok"], true, "培养现场重做失败：{redone}");
        let undone_again = crate::undo_operation(id);
        assert_eq!(
            undone_again["ok"], true,
            "培养现场二次撤销失败：{undone_again}"
        );
    }
}
