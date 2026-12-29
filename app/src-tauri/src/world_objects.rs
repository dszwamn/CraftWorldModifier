use serde_json::{json, Value};
use std::time::{Duration, Instant};

mod registered;
pub(crate) use registered::encounters;
pub(crate) use registered::{catalog_items, registered_item, registered_items, registered_serial};

const WORLD_BEGIN: u32 = 0x194;
const WORLD_END: u32 = 0x198;
const NAME_OFFSET: u32 = 0x10;
const X_OFFSET: u32 = 0x38;
const Y_OFFSET: u32 = 0x3C;
const WIDTH_OFFSET: u32 = 0x40;
const HEIGHT_OFFSET: u32 = 0x44;
const DESTROYED_OFFSET: u32 = 0xA6;
const MAX_OBJECTS: u32 = 20_000;

const OCCUPANCY_REQUEST: u32 = 0x600;
const OCCUPANCY_TARGET: u32 = 0x604;
const OCCUPANCY_C0: u32 = 0x608;
const OCCUPANCY_C1: u32 = 0x60C;
const OCCUPANCY_R0: u32 = 0x610;
const OCCUPANCY_R1: u32 = 0x614;
const OCCUPANCY_COUNT: u32 = 0x618;
const OCCUPANCY_STATUS: u32 = 0x61C;
const OCCUPANCY_MASK: u32 = 0x630;
const OCCUPANCY_MAX_CELLS: usize = 256;

fn read_u32(process: &impl ctw_memory::MemorySource, address: u32) -> Option<u32> {
    let bytes = process.read(address, 4).ok()?;
    (bytes.len() == 4).then(|| u32::from_le_bytes(bytes.try_into().unwrap()))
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

fn valid_pointer(value: u32) -> bool {
    ctw_game::valid_runtime_pointer(value as i32)
}

fn read_f32(process: &mut ctw_memory::LiveProcess, address: u32) -> Option<f32> {
    let bytes = process.read_bytes(address, 4).ok()?;
    let value = f32::from_le_bytes(bytes.try_into().ok()?);
    value.is_finite().then_some(value)
}

fn valid_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    matches!(chars.next(), Some(first) if first.is_ascii_alphabetic())
        && chars
            .all(|value| value.is_ascii_alphanumeric() || matches!(value, '_' | '.' | '-' | ' '))
        && value.len() <= 64
}

/// The current build stores most object IDs as ASCII identifiers. A few
/// moving or service objects use a display-style name in the same field,
/// including `Airship Goblin`. Keep the raw type evidence while canonicalizing
/// the separator so the object remains selectable and comparable with the
/// save-side name (`goblin_airship`).
fn canonical_object_id(value: &str) -> Option<String> {
    let value = value.trim().to_ascii_lowercase();
    if !valid_identifier(&value) {
        return None;
    }
    let mut id = value.split_whitespace().collect::<Vec<_>>().join("_");
    if id == "airship_goblin" {
        id = "goblin_airship".into();
    }
    Some(id)
}

fn read_object_id(process: &mut ctw_memory::LiveProcess, object: u32) -> String {
    let Ok(raw) = process.read_bytes(object + NAME_OFFSET, 32) else {
        return String::new();
    };
    object_id_from(process, &raw)
}

fn object_id_from(process: &impl ctw_memory::MemorySource, raw: &[u8]) -> String {
    // A heap-backed name starts with an address. Its low byte may be a
    // printable letter, so decode a valid string header before inline text.
    if raw.len()>=24 {
        let length=u32::from_le_bytes(raw[16..20].try_into().unwrap()) as usize;
        let cap=u32::from_le_bytes(raw[20..24].try_into().unwrap()) as usize;
        let pointer=u32::from_le_bytes(raw[..4].try_into().unwrap());
        if (16..=65535).contains(&cap) && (1..=64).contains(&length) && length<=cap && valid_pointer(pointer){
            return process.read(pointer,length+1).ok()
                .filter(|v|v.len()==length+1 && v[length]==0)
                .and_then(|v|canonical_object_id(std::str::from_utf8(&v[..length]).ok()?))
                .unwrap_or_default();
        }
    }
    let direct = raw
        .split(|byte| *byte == 0)
        .next()
        .and_then(|value| std::str::from_utf8(value).ok())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if let Some(id) = canonical_object_id(&direct) {
        return id;
    }
    if raw.len() < 24 {
        return String::new();
    }
    let pointer = u32::from_le_bytes(raw[..4].try_into().unwrap());
    let length = u32::from_le_bytes(raw[16..20].try_into().unwrap()) as usize;
    if !valid_pointer(pointer) || !(1..=64).contains(&length) {
        return String::new();
    }
    let Ok(bytes) = process.read(pointer, length) else {
        return String::new();
    };
    canonical_object_id(&String::from_utf8_lossy(&bytes)).unwrap_or_default()
}

pub(super) fn display_name(id: &str) -> String {
    if let Some(row)=crate::SPECIAL_ENTITY_DEFINITIONS.iter().find(|r|r.0==id) { return row.1.to_owned(); }
    match id {
        _ if cave_anchor(id) => "食石兽洞穴",
        "dragon_egg" => "龙蛋",
        "goblin_camp" => "哥布林营地",
        "shop" => "哥布林商店",
        "home" => "主仓库",
        "lighthouse" => "灯塔",
        "totem" => "图腾",
        "god_altar" => "神坛",
        "frostling_camp" => "冰蜥营地",
        "cave_goblins_camp" => "洞窟哥布林营地",
        "home_add" => "附加仓库",
        "mana_generator" => "法力发生器",
        "static_portal" => "静态传送门",
        "prison_door" => "监狱门",
        "prison_door_mine" => "矿井监狱门",
        "primal_portal" => "原始传送门",
        "ancient_door" => "远古门",
        "sand_room_door" => "沙漠房间门",
        "sand_rune_door" => "沙漠符文门",
        "alien_door" => "异星门",
        "pandora_chest" => "潘多拉箱子",
        "portal_shard" => "传送门碎片",
        "pirate_ship" => "海盗船",
        "pirate_cannon" => "海盗炮",
        "shop_elf" => "精灵商店",
        "ww_elf_merchant" => "精灵商人",
        "dark_elfs_altar" => "暗精灵祭坛",
        "dark_elfs_portal" => "暗精灵传送门",
        "dwarf_kind_portal" => "矮人王国传送门",
        "tf_elf_portal" => "双界堑精灵传送门",
        "tf_dwarf_portal" => "双界堑矮人传送门",
        "tf_level_portal" => "双界堑关卡传送门",
        "pyramid_spawner" => "金字塔生成器",
        "elf_mine_table" => "精灵矿井桌",
        "portal" => "主传送门",
        "goblin_airship" => "地精飞艇",
        "service_sand_temple" => "沙漠神庙服务对象",
        "chest_lev1_coop" => "联机城堡宝箱",
        "dead_lord" => "亡灵领主",
        "zombie_solder" => "僵尸士兵",
        "greate_portal" => "大型传送门",
        "knight_throne" => "骑士王座",
        "long_banner" => "长旗",
        "primal_stone_charred_03" => "焦黑石块",
        "temples" => "神殿",
        "wall_hole" => "墙洞",
        "passage_f" => "鱼人通道",
        "gate_main" => "鱼人主门",
        "fishborn_temple" => "鱼人神殿",
        "trolley_switch" => "铁路转辙机",
        _ if id.is_empty() => "未命名对象",
        _ => return crate::item_name_map().get(&id.to_ascii_lowercase())
            .filter(|label|label.chars().any(|c| ('一'..='龥').contains(&c)))
            .cloned().unwrap_or_else(||id.replace('_', " ")),
    }
    .to_string()
}

pub(super) fn cave_anchor(id: &str) -> bool {
    matches!(
        id,
        "stone_eater_cave"
            | "stone_eater_cave1"
            | "stone_eater_cave2"
            | "stone_eater_cave3"
            | "stone_eater_cave4"
            | "stone_eater_cave5"
    )
}

fn displayable(id: &str) -> bool {
    !id.is_empty() && id != "r1" && id != "xr1" && !id.starts_with("stone_eater_cave")
}

#[test]
fn canonicalizes_display_style_special_object_names() {
    assert_eq!(canonical_object_id("dragon_egg"), Some("dragon_egg".into()));
    assert_eq!(
        canonical_object_id("Airship Goblin"),
        Some("goblin_airship".into())
    );
    assert_eq!(
        canonical_object_id("stone_eater_cave3"),
        Some("stone_eater_cave3".into())
    );
    assert_eq!(canonical_object_id("bad/name"), None);
    assert_eq!(display_name("goblin_airship"), "地精飞艇");
    assert!(displayable("goblin_airship"));
}

#[test]
fn cave_parts_are_exact_and_limited_to_structural_scans() {
    for suffix in ["", "1", "2", "3", "4", "5"] {
        let id = format!("stone_eater_cave{suffix}");
        assert!(cave_anchor(&id));
        assert!(!displayable(&id));
        assert_eq!(display_name(&id), "食石兽洞穴");
    }
    for id in [
        "stone_eater_cave0",
        "stone_eater_cave6",
        "stone_eater_cave50",
        "stone_eater_cave_5",
        "stone_eater_cave5_extra",
    ] {
        assert!(!cave_anchor(id));
    }
}

fn native_cells(
    process: &mut ctw_memory::LiveProcess,
    data: u32,
    object: u32,
    anchor_col: i32,
    anchor_row: i32,
    object_width: f32,
    object_height: f32,
    cell_width: f32,
    cell_height: f32,
    map_width: i32,
    map_height: i32,
) -> Result<Vec<(i32, i32)>, String> {
    if read_u32(process, data + OCCUPANCY_REQUEST).unwrap_or(1) != 0 {
        return Err("独立对象占位查询队列仍在等待处理".into());
    }
    let span_cols = ((object_width / cell_width).ceil() as i32).max(1);
    let span_rows = ((object_height / cell_height).ceil() as i32).max(1);
    let c0 = (anchor_col - span_cols - 2).max(0);
    let c1 = (anchor_col + span_cols + 2).min(map_width - 1);
    let r0 = (anchor_row - span_rows - 2).max(0);
    let r1 = (anchor_row + span_rows + 2).min(map_height - 1);
    if c0 > c1 || r0 > r1 {
        return Ok(Vec::new());
    }
    let mut cells = Vec::new();
    for chunk_c0 in (c0..=c1).step_by(16) {
        let chunk_c1 = (chunk_c0 + 15).min(c1);
        let cols = (chunk_c1 - chunk_c0 + 1) as usize;
        let rows_per_chunk = (OCCUPANCY_MAX_CELLS / cols).max(1) as i32;
        for chunk_r0 in (r0..=r1).step_by(rows_per_chunk as usize) {
            let chunk_r1 = (chunk_r0 + rows_per_chunk - 1).min(r1);
            let rows = (chunk_r1 - chunk_r0 + 1) as usize;
            let total = cols * rows;
            if total == 0 || total > OCCUPANCY_MAX_CELLS {
                return Err("独立对象占位查询范围无效".into());
            }
            process
                .write_bytes(data + OCCUPANCY_MASK, &vec![0u8; OCCUPANCY_MAX_CELLS])
                .map_err(|error| error.to_string())?;
            write_u32(process, data + OCCUPANCY_TARGET, object)?;
            write_u32(process, data + OCCUPANCY_C0, chunk_c0 as u32)?;
            write_u32(process, data + OCCUPANCY_C1, chunk_c1 as u32)?;
            write_u32(process, data + OCCUPANCY_R0, chunk_r0 as u32)?;
            write_u32(process, data + OCCUPANCY_R1, chunk_r1 as u32)?;
            write_u32(process, data + OCCUPANCY_COUNT, 0)?;
            write_u32(process, data + OCCUPANCY_STATUS, 0)?;
            write_u32(process, data + OCCUPANCY_REQUEST, 1)?;
            let deadline = Instant::now() + Duration::from_millis(600);
            while Instant::now() < deadline
                && read_u32(process, data + OCCUPANCY_STATUS).unwrap_or(0) != 1
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            if read_u32(process, data + OCCUPANCY_STATUS) != Some(1) {
                super::portal_director::mark_native_queue_uncertain(process, data)?;
                return Err("游戏线程未确认独立对象占位查询".into());
            }
            let raw = process
                .read_bytes(data + OCCUPANCY_MASK, total)
                .map_err(|error| error.to_string())?;
            for local_col in 0..cols {
                for local_row in 0..rows {
                    if raw[local_col * rows + local_row] == 1 {
                        cells.push((chunk_c0 + local_col as i32, chunk_r0 + local_row as i32));
                    }
                }
            }
        }
    }
    cells.sort_unstable();
    cells.dedup();
    Ok(cells)
}

/// An off-map object cannot be evidence for an adjacent edge cell.
pub(crate) fn anchor_cell(x: f32, y: f32, w: f32, h: f32, cols: i32, rows: i32) -> Option<(i32, i32)> {
    let (c, r) = ((x / w).floor(), (y / h).floor());
    (c >= 0.0 && r >= 0.0 && c < cols as f32 && r < rows as f32).then_some((c as i32, r as i32))
}

/// Normalize the address emitted by the live scan before using it as an
/// identity token. The game is 32-bit, so a non-zero 32-bit hexadecimal value
/// is sufficient evidence for the instance address. This deliberately does
/// not call `valid_pointer`, because the address is evidence copied from the
/// already validated World vector and may be outside the process helper's
/// conservative probe range on a different Windows allocation.
fn object_address(value: &Value) -> Option<String> {
    let raw = value.get("address")?.as_str()?.trim();
    let digits = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X"))?;
    if digits.is_empty() || digits.len() > 8 {
        return None;
    }
    let address = u32::from_str_radix(digits, 16).ok()?;
    (address != 0).then(|| format!("0x{address:08X}"))
}

fn object_identity(value: &Value) -> Option<(String, String, u64, u64)> {
    let id = value.get("id")?.as_str()?.trim();
    if id.is_empty() {
        return None;
    }
    Some((
        object_address(value)?,
        id.to_ascii_lowercase(),
        value.get("col")?.as_u64()?,
        value.get("row")?.as_u64()?,
    ))
}

fn valid_occupancy_state(value: &Value) -> bool {
    matches!(
        value.as_str(),
        Some("anchor-only") | Some("native-cell-hit")
    )
}

pub(super) fn complete_scan<'a>(data: &'a Value, pid: u32, signature: &str) -> Option<&'a [Value]> {
    let entities = data["entities"].as_array()?;
    let mut addresses = std::collections::BTreeSet::new();
    if data["ok"] != true
        || data["state"] != "verified"
        || data["read_only"] != true
        || data["identity_state"] != "verified"
        || data["pid"] != pid
        || data["signature"] != signature
        || data["transient_failures"] != 0
        || data["unreadable_objects"] != 0
        || data["raw_count"].as_u64().is_none_or(|count| count == 0)
        || data["raw_count"]
            .as_u64()
            .is_some_and(|count| count < entities.len() as u64)
        || entities.is_empty()
        || data["count"] != entities.len()
        || entities.iter().any(|o| {
            let Some((address, id, _, _)) = object_identity(o) else {
                return true;
            };
            !addresses.insert(address)
                || id.is_empty()
                || o["confidence"] != "verified"
                || !valid_occupancy_state(&o["occupancy_state"])
        })
    {
        return None;
    }
    Some(entities)
}

pub(super) fn same_anchors(before: &[Value], after: &[Value]) -> bool {
    fn snapshot(
        values: &[Value],
    ) -> Option<std::collections::BTreeMap<String, (String, u64, u64)>> {
        let mut result = std::collections::BTreeMap::new();
        for value in values {
            let (address, id, col, row) = object_identity(value)?;
            if result.insert(address, (id, col, row)).is_some() {
                return None;
            }
        }
        Some(result)
    }
    before.len() == after.len()
        && snapshot(before).is_some_and(|left| snapshot(after).is_some_and(|right| left == right))
}

/// The geometry library deliberately returns only labels and cells. Rejoin
/// unique anchors here so a second scan can detect a replacement at the same
/// coordinates. These tokens have no meaning outside this desktop session.
pub(super) fn bind_room_anchors(
    structures: &mut [Value],
    entities: &[Value],
    pid: u32,
    signature: &str,
) {
    use std::collections::{HashMap, HashSet};
    use std::hash::{BuildHasher, RandomState};
    use std::sync::OnceLock;
    static HASH: OnceLock<RandomState> = OnceLock::new();
    fn cell(v: &Value) -> Option<(&str, u64, u64)> {
        let id = v["id"].as_str().filter(|s| !s.is_empty())?;
        Some((id, v["col"].as_u64()?, v["row"].as_u64()?))
    }
    let hash = HASH.get_or_init(RandomState::new);
    let mut index: HashMap<(String, u64, u64), Option<String>> = HashMap::new();
    let mut seen = HashSet::new();
    let mut duplicates = HashSet::new();
    for entity in entities {
        let address = object_address(entity);
        if let Some(a) = address.as_deref() {
            if !seen.insert(a.to_owned()) {
                duplicates.insert(a.to_owned());
            }
        }
        if let (Some((id, col, row)), Some(address)) = (cell(entity), address) {
            index
                .entry((id.to_ascii_lowercase(), col, row))
                .and_modify(|a| *a = None)
                .or_insert(Some(address));
        }
    }
    for room in structures {
        let (objects_len, bound, ambiguous, missing) = {
            let Some(objects) = room["linked_objects"].as_array_mut() else {
                room["session_anchors"] = json!(false);
                room["anchor_binding_state"] = json!("unavailable");
                continue;
            };
            let objects_len = objects.len() as u64;
            let mut bound = 0u64;
            let mut ambiguous = 0u64;
            let mut missing = 0u64;
            for obj in objects.iter_mut() {
                if let Some(fields) = obj.as_object_mut() {
                    fields.remove("instance_key");
                    fields.remove("address");
                }
                let Some((id, col, row)) = cell(obj) else {
                    obj["instance_evidence"] = json!("invalid-linked-anchor");
                    continue;
                };
                let key = (id.to_ascii_lowercase(), col, row);
                let Some(candidate) = index.get(&key) else {
                    obj["instance_evidence"] = json!("missing-live-anchor");
                    missing += 1;
                    continue;
                };
                let Some(address) = candidate.as_deref() else {
                    obj["instance_evidence"] = json!("ambiguous-live-anchor");
                    ambiguous += 1;
                    continue;
                };
                if duplicates.contains(address) {
                    obj["instance_evidence"] = json!("duplicate-live-address");
                    ambiguous += 1;
                    continue;
                }
                let token = hash.hash_one((pid, signature, (&key.0, key.1, key.2), address));
                obj["instance_key"] = json!(format!("{token:016x}"));
                obj["instance_evidence"] = json!("unique-live-anchor");
                bound += 1;
            }
            (objects_len, bound, ambiguous, missing)
        };
        let binding_state = if objects_len == 0 {
            "no-linked-objects"
        } else if ambiguous == 0 && missing == 0 && bound == objects_len {
            "unique"
        } else if bound > 0 {
            "partial"
        } else {
            "unconfirmed"
        };
        room["session_anchors"] = json!(true);
        room["anchor_binding_basis"] = json!("id+anchor+unique-address");
        room["anchor_binding_count"] = json!(bound);
        room["anchor_ambiguous_count"] = json!(ambiguous);
        room["anchor_unmatched_count"] = json!(missing);
        room["anchor_binding_state"] = json!(binding_state);
    }
}

/// Summarize structure ownership after template refinement has run. A linked
/// object is only a candidate because `ctw-structure` starts from a bounds
/// window. The template's declared anchors are the stronger evidence. Objects
/// inside the window that are absent from that declaration stay counted as
/// extras and are never included in the structure's ownership claim.
pub(super) fn classify_structure_ownership(structures: &mut [Value]) {
    fn anchor(value: &Value) -> Option<(&str, u64, u64)> {
        Some((
            value.get("id")?.as_str()?.trim(),
            value.get("col")?.as_u64()?,
            value.get("row")?.as_u64()?,
        ))
    }

    for structure in structures {
        let linked = structure["linked_objects"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let expected = structure["template_match"]["objects"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let exact_template = structure["occupancy_state"] == "template"
            && structure["mask_confidence"] == "template"
            && structure["template_match"].is_object();
        let mut used = std::collections::BTreeSet::new();
        let mut matched = 0u64;
        let mut ambiguous = 0u64;
        for target in &expected {
            let Some((target_id, target_col, target_row)) = anchor(target) else {
                ambiguous += 1;
                continue;
            };
            let candidates: Vec<_> = linked
                .iter()
                .enumerate()
                .filter(|(index, object)| {
                    !used.contains(index)
                        && anchor(object).is_some_and(|(id, col, row)| {
                            id.eq_ignore_ascii_case(target_id)
                                && col == target_col
                                && row == target_row
                        })
                })
                .collect();
            if candidates.len() != 1 || candidates[0].1["instance_evidence"] != "unique-live-anchor"
            {
                if !candidates.is_empty() {
                    ambiguous += 1;
                }
                continue;
            }
            used.insert(candidates[0].0);
            matched += 1;
        }
        let extra = linked.len().saturating_sub(used.len()) as u64;
        let state = if exact_template && ambiguous == 0 && matched == expected.len() as u64 {
            "confirmed"
        } else if exact_template && matched > 0 {
            "partial"
        } else {
            "unconfirmed"
        };
        let basis = if !exact_template {
            "conservative-region-only"
        } else if expected.is_empty() {
            "exact-template-mask"
        } else {
            "exact-template-mask+expected-object-anchors"
        };
        let reason = if !exact_template {
            "缺少逐层模板匹配，候选区域不能证明结构归属"
        } else if ambiguous > 0 {
            "模板对象锚点存在歧义或未绑定到唯一活动对象"
        } else if matched != expected.len() as u64 {
            "模板对象锚点未全部匹配"
        } else if extra > 0 {
            "模板归属已确认，候选范围内另有未声明对象"
        } else {
            "逐层模板与对象锚点均已确认"
        };
        structure["ownership_state"] = json!(state);
        structure["ownership_basis"] = json!(basis);
        structure["ownership_reason"] = json!(reason);
        structure["expected_object_count"] = json!(expected.len());
        structure["matched_expected_object_count"] = json!(matched);
        structure["ambiguous_expected_object_count"] = json!(ambiguous);
        structure["extra_linked_object_count"] = json!(extra);
        structure["deletion_ready"] = json!(false);
    }
}

#[cfg(test)]
mod scan_tests {
    use super::*;

    #[test]
    fn identity_is_local_to_the_process_and_map_and_requires_unique_evidence() {
        fn bind(entities: &[Value], pid: u32, sig: &str) -> Value {
            let mut rooms = [json!({"linked_objects":[{"id":"door","col":4,"row":2},
                {"id":"other","col":7,"row":2,"instance_key":"stale"}]})];
            bind_room_anchors(&mut rooms, entities, pid, sig);
            assert_eq!(rooms[0]["session_anchors"], true);
            assert_eq!(rooms[0]["anchor_binding_basis"], "id+anchor+unique-address");
            assert!(rooms[0]["linked_objects"][1].get("instance_key").is_none());
            assert!(rooms[0]["linked_objects"][0].get("address").is_none());
            rooms[0]["linked_objects"][0]["instance_key"].clone()
        }
        let a = json!({"id":"door","col":4,"row":2,"address":"0x00100000"});
        let b = json!({"id":"door","col":4,"row":2,"address":"0x00100004"});
        let one = std::slice::from_ref(&a);
        let first = bind(one, 1, "map-a");
        assert_eq!(first.as_str().unwrap().len(), 16);
        assert_eq!(first, bind(one, 1, "map-a"));
        assert_ne!(first, bind(one, 2, "map-a"));
        assert_ne!(first, bind(one, 1, "map-b"));
        assert_ne!(first, bind(std::slice::from_ref(&b), 1, "map-a"));
        assert!(bind(&[a.clone(), b], 1, "map-a").is_null());
        let duplicate = json!({"id":"other","col":7,"row":2,"address":"0x00100000"});
        assert!(bind(&[a, duplicate], 1, "map-a").is_null());
        assert!(bind(
            &[json!({"id":"door","col":4,"row":2,"address":"bad"})],
            1,
            "map-a"
        )
        .is_null());
    }

    #[test]
    fn room_anchor_evidence_distinguishes_unique_ambiguous_and_missing_matches() {
        let entities = [
            json!({"id":"door","col":4,"row":2,"address":"0x00100000"}),
            json!({"id":"crate","col":5,"row":2,"address":"0x00100004"}),
            json!({"id":"crate","col":5,"row":2,"address":"0x00100008"}),
        ];
        let mut rooms = [json!({"linked_objects":[
            {"id":"door","col":4,"row":2,"address":"stale"},
            {"id":"crate","col":5,"row":2},
            {"id":"missing","col":6,"row":2}
        ]})];
        bind_room_anchors(&mut rooms, &entities, 7, "map");
        let linked = rooms[0]["linked_objects"].as_array().unwrap();
        assert_eq!(linked[0]["instance_evidence"], "unique-live-anchor");
        assert_eq!(linked[1]["instance_evidence"], "ambiguous-live-anchor");
        assert_eq!(linked[2]["instance_evidence"], "missing-live-anchor");
        assert_eq!(rooms[0]["anchor_binding_state"], "partial");
        assert_eq!(rooms[0]["anchor_binding_count"], 1);
        assert_eq!(rooms[0]["anchor_ambiguous_count"], 1);
        assert_eq!(rooms[0]["anchor_unmatched_count"], 1);
        assert!(linked.iter().all(|obj| obj.get("address").is_none()));
    }

    #[test]
    fn structure_ownership_uses_template_anchors_and_excludes_extra_window_objects() {
        let mut rows = [json!({
            "occupancy_state":"template",
            "mask_confidence":"template",
            "template_match":{"objects":[{"id":"portal","col":4,"row":2}]},
            "linked_objects":[
                {"id":"portal","col":4,"row":2,"instance_evidence":"unique-live-anchor"},
                {"id":"tree","col":5,"row":2,"instance_evidence":"unique-live-anchor"}
            ]
        })];
        classify_structure_ownership(&mut rows);
        assert_eq!(rows[0]["ownership_state"], "confirmed");
        assert_eq!(
            rows[0]["ownership_basis"],
            "exact-template-mask+expected-object-anchors"
        );
        assert_eq!(rows[0]["expected_object_count"], 1);
        assert_eq!(rows[0]["matched_expected_object_count"], 1);
        assert_eq!(rows[0]["extra_linked_object_count"], 1);
        assert_eq!(rows[0]["deletion_ready"], false);
        assert!(rows[0]["ownership_reason"]
            .as_str()
            .unwrap()
            .contains("未声明对象"));
    }

    #[test]
    fn structure_ownership_does_not_confirm_estimated_or_ambiguous_regions() {
        let mut rows = [
            json!({
                "occupancy_state":"estimated",
                "mask_confidence":"conservative",
                "linked_objects":[{"id":"portal","col":4,"row":2,
                    "instance_evidence":"unique-live-anchor"}]
            }),
            json!({
                "occupancy_state":"template",
                "mask_confidence":"template",
                "template_match":{"objects":[{"id":"portal","col":4,"row":2}]},
                "linked_objects":[{"id":"portal","col":4,"row":2,
                    "instance_evidence":"ambiguous-live-anchor"}]
            }),
        ];
        classify_structure_ownership(&mut rows);
        assert_eq!(rows[0]["ownership_state"], "unconfirmed");
        assert_eq!(rows[1]["ownership_state"], "unconfirmed");
        assert_eq!(rows[1]["ambiguous_expected_object_count"], 1);
        assert_eq!(rows[1]["deletion_ready"], false);
    }

    #[test]
    fn anchors_require_same_entity_type_and_coordinates() {
        let before = [json!({"address":"0x00100000","id":"door","col":5,"row":2})];
        let mut after = before.clone();
        after[0]["world_x"] = json!(999);
        assert!(same_anchors(&before, &after));
        assert!(!same_anchors(&before, &[]));
        for key in ["address", "id", "col", "row"] {
            let mut other = after.clone();
            other[0][key] = json!(0);
            assert!(!same_anchors(&before, &other));
        }
        let second = json!({"address":"0x00100004","id":"portal","col":2,"row":8});
        let reordered = [second.clone(), before[0].clone()];
        assert!(same_anchors(&[before[0].clone(), second], &reordered));
        assert!(!same_anchors(
            &before,
            &[
                json!({"address":"0x00100000","id":"door","col":5,"row":2}),
                json!({"address":"0x00100000","id":"portal","col":2,"row":8})
            ]
        ));
    }
    #[test]
    fn empty_and_invalid_object_spans_are_distinct() {
        assert_eq!(object_span(0, 0), Ok(0));
        assert_eq!(object_span(0x20000, 0x20000), Ok(0));
        assert_eq!(object_span(0x20000, 0x20004), Ok(4));
        for (a, b) in [
            (0, 4),
            (1, 1),
            (0x20004, 0x20000),
            (0x20000, 0x20002),
            (0x20001, 0x20005),
            (0x20000, 0x20000 + 4 * (MAX_OBJECTS + 1)),
        ] {
            assert!(object_span(a, b).is_err());
        }
    }
    #[test]
    fn edge_anchors_must_be_inside_the_world() {
        let cell = |x, y| anchor_cell(x, y, 60., 60., 4, 2);
        assert_eq!(cell(0., 0.), Some((0, 0)));
        assert_eq!(cell(239.9, 119.99), Some((3, 1)));
        for (x, y) in [
            (-0.01, 10.),
            (240., 0.),
            (0., 120.),
            (1., -10.),
            (f32::NAN, 1.),
            (2., f32::INFINITY),
        ] {
            assert_eq!(cell(x, y), None);
        }
    }

    #[test]
    fn only_complete_same_world_scans_may_supply_anchors() {
        let mut data = json!({"ok":true,"state":"verified","read_only":true,
            "identity_state":"verified","pid":14,"signature":"a","entities":[],
            "count":0,"raw_count":0,"unreadable_objects":0,"transient_failures":0});
        assert!(complete_scan(&data, 14, "a").is_none());
        data["entities"] = json!([{"id":"portal","col":0,"row":0,
            "address":"0x00100000","confidence":"verified","occupancy_state":"anchor-only"}]);
        assert!(complete_scan(&data, 14, "a").is_none());
        data["count"] = json!(1);
        data["raw_count"] = json!(1);
        assert_eq!(complete_scan(&data, 14, "a").unwrap().len(), 1);
        assert!(complete_scan(&data, 15, "a").is_none());
        assert!(complete_scan(&data, 14, "b").is_none());
        data["transient_failures"] = json!(1);
        assert!(complete_scan(&data, 14, "a").is_none());
        data["transient_failures"] = json!(0);
        data["entities"][0]["row"] = json!(-1);
        assert!(complete_scan(&data, 14, "a").is_none());
        data["entities"][0]["row"] = json!(0);
        data["entities"][0]["address"] = json!("bad");
        assert!(complete_scan(&data, 14, "a").is_none());
        data["entities"][0]["address"] = json!("0x00100000");
        data["unreadable_objects"] = json!(1);
        assert!(complete_scan(&data, 14, "a").is_none());
        data["unreadable_objects"] = json!(0);
        data["entities"][0]["confidence"] = json!("estimated");
        assert!(complete_scan(&data, 14, "a").is_none());
        data["entities"][0]["confidence"] = json!("verified");
        data["entities"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"home","col":1,"row":0,
            "address":"0x00100000","confidence":"verified","occupancy_state":"anchor-only"}));
        data["count"] = json!(2);
        data["raw_count"] = json!(2);
        assert!(complete_scan(&data, 14, "a").is_none());
    }
}

fn object_span(begin: u32, end: u32) -> Result<usize, String> {
    if (begin, end) == (0, 0) {
        return Ok(0);
    }
    if !valid_pointer(begin) || !valid_pointer(end) || begin % 4 != 0 {
        return Err("独立对象列表边界无效".into());
    }
    end.checked_sub(begin)
        .filter(|v| *v % 4 == 0 && *v <= MAX_OBJECTS * 4)
        .map(|v| v as usize)
        .ok_or_else(|| "独立对象列表长度无效".into())
}

fn object_vector(
    process: &impl ctw_memory::MemorySource,
    world: u32,
) -> Result<(u32, Vec<u8>), String> {
    let begin = read_u32(process, world + WORLD_BEGIN).ok_or("读取独立对象列表失败")?;
    let end = read_u32(process, world + WORLD_END).ok_or("读取独立对象列表边界失败")?;
    let span = object_span(begin, end)?;
    let payload = if span == 0 {
        Vec::new()
    } else {
        process
            .read(begin, span)
            .map_err(|e| format!("独立对象列表读取失败：{e}"))?
    };
    if payload.len() != span
        || read_u32(process, world + WORLD_BEGIN) != Some(begin)
        || read_u32(process, world + WORLD_END) != Some(end)
    {
        return Err("独立对象列表已变化或读取不完整".into());
    }
    Ok((begin, payload))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn scan_map_world_objects(precise: Option<bool>) -> serde_json::Value {
    let result = (|| -> Result<Value, String> {
        let mut process = ctw_memory::LiveProcess::attach(super::GAME_EXE)
            .map_err(|error| format!("附加失败: {error}"))?;
        let base = process.base;
        let dims = super::map_dimensions(&mut process, base)?;
        scan_from(&mut process, dims, precise, false)
    })();
    result.unwrap_or_else(|error| json!({"ok": false, "state": "stale", "error": error}))
}

pub(super) fn scan_from(
    process: &mut ctw_memory::LiveProcess,
    dims: super::MapDimensions,
    precise: Option<bool>,
    room_markers: bool,
) -> Result<Value, String> {
    let (map_data, world, map_width, map_height, world_width, world_height) = dims;
    if !super::map_source_unchanged(process, process.base, dims) {
        return Err("地图已变化，请刷新后重试".into());
    }
    let pid = process.pid;
    let world_session = super::world_session::source(process);
    let signature =
        super::map_signature(map_data, map_width, map_height, world_width, world_height);
    let module_base = process.base;
    let layout = ctw_game::read_layout::ReadLayout::for_build(process.read_only_build());
    if precise == Some(true) && layout.steam.is_some() {
        return Err("当前构建仅支持只读对象列表，无法请求精确占位".into());
    }
    let (begin, vector) = object_vector(process, world)?;
    let registration = (process.read_only_build() == Some(ctw_memory::STEAM_27594712))
        .then(|| registered::scan(process, module_base, world, &vector))
        .transpose()?;
    let span = vector.len() as u32;
    let cell_width = world_width / map_width as f32;
    let cell_height = world_height / map_height as f32;
    let precise = precise.unwrap_or(false) && !vector.is_empty();
    let _queue_lock = if precise {
        Some(
            super::NATIVE_QUEUE_LOCK
                .lock()
                .map_err(|_| "游戏原生请求队列正在退出")?,
        )
    } else {
        None
    };
    let occupancy_data = if precise {
        Some(super::portal_director::ensure_update_queue_data(process)?)
    } else {
        None
    };
    let mut entities = Vec::new();
    let mut transient_failures = 0u32;
    let mut filtered_fragments = 0u32;
    let mut unreadable_objects = 0u32;
    let mut seen = std::collections::BTreeSet::new();
    for index in 0..(span / 4) {
        let object = u32::from_le_bytes(
            vector[index as usize * 4..index as usize * 4 + 4]
                .try_into()
                .unwrap(),
        );
        if !valid_pointer(object) || !seen.insert(object) {
            transient_failures += 1;
            continue;
        }
        let current = match &registration {
            Some(rows) => {
                let Some(row) = &rows[index as usize] else {
                    transient_failures += 1;
                    continue;
                };
                Some(row)
            }
            None => None,
        };
        let destroyed = match current {
            Some(row) => Some(row.destroyed()),
            None => process
                .read_bytes(object + DESTROYED_OFFSET, 1)
                .ok()
                .and_then(|bytes| bytes.first().map(|&v| v != 0)),
        };
        let Some(destroyed) = destroyed else {
            transient_failures += 1;
            continue;
        };
        if destroyed {
            continue;
        }
        let [Some(x), Some(y), Some(width), Some(height)] =
            [X_OFFSET, Y_OFFSET, WIDTH_OFFSET, HEIGHT_OFFSET].map(|offset| match current {
                Some(row) => Some(row.number(offset)).filter(|n| n.is_finite()),
                None => read_f32(process, object + offset),
            })
        else {
            transient_failures += 1;
            continue;
        };
        if width <= 0.0 || height <= 0.0 || width > world_width * 2.0 || height > world_height * 2.0
        {
            continue;
        }
        let id = current
            .map(|row| row.id.clone())
            .unwrap_or_else(|| read_object_id(process, object));
        if id.is_empty() {
            unreadable_objects += 1;
            continue;
        }
        if !displayable(&id) && !(room_markers && cave_anchor(&id)) {
            filtered_fragments += 1;
            continue;
        }
        let Some((col, row)) = anchor_cell(x, y, cell_width, cell_height, map_width, map_height)
        else {
            continue;
        };
        let mut cells = occupancy_data
            .and_then(|data| {
                native_cells(
                    process,
                    data,
                    object,
                    col,
                    row,
                    width,
                    height,
                    cell_width,
                    cell_height,
                    map_width,
                    map_height,
                )
                .ok()
            })
            .unwrap_or_default();
        let occupancy_state = if cells.is_empty() {
            "anchor-only"
        } else {
            "native-cell-hit"
        };
        if cells.is_empty() {
            cells.push((col, row));
        }
        let bounds_left = cells
            .iter()
            .map(|(cell_col, _)| *cell_col)
            .min()
            .unwrap_or(col);
        let bounds_top = cells
            .iter()
            .map(|(_, cell_row)| *cell_row)
            .min()
            .unwrap_or(row);
        let bounds_right = cells
            .iter()
            .map(|(cell_col, _)| *cell_col)
            .max()
            .unwrap_or(col)
            + 1;
        let bounds_bottom = cells
            .iter()
            .map(|(_, cell_row)| *cell_row)
            .max()
            .unwrap_or(row)
            + 1;
        let cells_json: Vec<Value> = cells
            .iter()
            .map(|(cell_col, cell_row)| json!({"col": cell_col, "row": cell_row}))
            .collect();
        let vtable = current
            .map(|r| r.vtable())
            .unwrap_or_else(|| read_u32(process, object).unwrap_or(0));
        let mut entity = json!({
            "index": index,
            "id": id,
            "name": display_name(&id),
            "address": format!("0x{object:08X}"),
            "vtable": format!("0x{vtable:08X}"),
            "col": col,
            "row": row,
            "right": bounds_right,
            "bottom": bounds_bottom,
            "width": bounds_right - bounds_left,
            "height": bounds_bottom - bounds_top,
            "cells": cells_json,
            "occupied_cells": cells.len(),
            "occupancy_state": occupancy_state,
            "world_x": (x * 100.0).round() / 100.0,
            "world_y": (y * 100.0).round() / 100.0,
            "world_width": (width * 100.0).round() / 100.0,
            "world_height": (height * 100.0).round() / 100.0,
            "confidence": "verified",
            "identity_evidence": "address+id+anchor",
        });
        if let Some(row) = current {
            row.extend(&mut entity, dims, module_base);
        }
        entities.push(entity);
    }
    let (again, check) = object_vector(process, world)?;
    if begin != again
        || vector != check
        || super::world_session::source(process) != world_session
        || !super::map_source_unchanged(process, module_base, dims)
    {
        return Err("对象列表或地图在读取期间发生变化，请重新扫描".into());
    }
    entities.sort_by_key(|value| {
        (
            value.get("row").and_then(Value::as_i64).unwrap_or(0),
            value.get("col").and_then(Value::as_i64).unwrap_or(0),
            value.get("index").and_then(Value::as_i64).unwrap_or(0),
        )
    });
    Ok(json!({
        "ok": true,
        "state": "verified",
        "read_only": true,
        "build": process.read_only_build(),
        "entities": entities,
        "pid":pid,
        "world_session":world_session,
        "signature":signature,
        "count": entities.len(),
        "raw_count": span / 4,
        "filtered_fragments": filtered_fragments,
        "unreadable_objects": unreadable_objects,
        "transient_failures": transient_failures,
        "identity_state": "verified",
        "identity_fields": ["address", "id", "col", "row"],
        "precise": precise,
        "note": "已从 World 独立对象容器读取，精确模式使用游戏线程占位查询，普通模式只返回已确认锚点",
    }))
}
