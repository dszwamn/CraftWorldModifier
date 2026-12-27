use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ObjectAttribution {
    pub confirmed: Vec<Value>,
    pub unconfirmed: Vec<Value>,
    pub state: &'static str,
    pub reason: Option<String>,
}

fn object_coordinate(value: &Value, key: &str) -> Option<i64> {
    value.get(key).and_then(Value::as_i64).or_else(|| {
        value
            .get(key)
            .and_then(Value::as_u64)
            .and_then(|v| i64::try_from(v).ok())
    })
}

fn same_target(object: &Value, target: &Value) -> bool {
    object
        .get("id")
        .and_then(Value::as_str)
        .zip(target.get("id").and_then(Value::as_str))
        .is_some_and(|(left, right)| left.eq_ignore_ascii_case(right))
        && object_coordinate(object, "col") == object_coordinate(target, "col")
        && object_coordinate(object, "row") == object_coordinate(target, "row")
}

fn all_unconfirmed(added: Vec<Value>, reason: impl Into<String>) -> ObjectAttribution {
    ObjectAttribution {
        confirmed: Vec::new(),
        unconfirmed: added,
        state: "unconfirmed",
        reason: Some(reason.into()),
    }
}

fn transform_anchor(
    col: i32,
    row: i32,
    width: i32,
    height: i32,
    mirror_x: f32,
    mirror_y: f32,
) -> Option<(i32, i32)> {
    let local_col = (mirror_x != -1.0)
        .then_some(col)
        .or_else(|| width.checked_sub(1)?.checked_sub(col))?;
    let local_row = (mirror_y != -1.0)
        .then_some(row)
        .or_else(|| height.checked_sub(1)?.checked_sub(row))?;
    Some((local_col, local_row))
}

/// Parse the local template's fixed object table and project its anchors onto
/// the requested placement. Segmented or incomplete object tables deliberately
/// return an error because their selected layout is not an exact target set.
pub(super) fn template_object_targets(
    bytes: &[u8],
    col: i32,
    row: i32,
    mirror_x: f32,
    mirror_y: f32,
) -> Result<Vec<Value>, String> {
    if col < 0
        || row < 0
        || !mirror_x.is_finite()
        || !mirror_y.is_finite()
        || ![-1.0, 1.0].contains(&mirror_x)
        || ![-1.0, 1.0].contains(&mirror_y)
    {
        return Err("结构对象目标的放置坐标或镜像参数无效".into());
    }
    let template = ctw_structure::template::decode(bytes).map_err(|error| error.to_string())?;
    let table = template
        .objects(bytes)
        .map_err(|error| format!("结构对象表未通过核对：{error}"))?;
    if table.segment_count != 0 || table.skipped != 0 {
        return Err("结构对象表含分段或未解析记录，无法建立精确目标".into());
    }
    if !table.markers.is_empty() && table.fixed_markers(&template).is_none() {
        return Err("结构对象表含重复或越界锚点，无法建立精确目标".into());
    }
    let width = i32::try_from(template.grid.width).map_err(|_| "模板宽度无效".to_string())?;
    let height = i32::try_from(template.grid.height).map_err(|_| "模板高度无效".to_string())?;
    let mut targets = Vec::with_capacity(table.markers.len());
    for marker in table.markers {
        let (local_col, local_row) = transform_anchor(
            marker.col as i32,
            marker.row as i32,
            width,
            height,
            mirror_x,
            mirror_y,
        )
        .ok_or_else(|| "结构对象目标变换坐标无效".to_string())?;
        let target_col = col
            .checked_add(local_col)
            .ok_or_else(|| "结构对象目标列坐标溢出".to_string())?;
        let target_row = row
            .checked_add(local_row)
            .ok_or_else(|| "结构对象目标行坐标溢出".to_string())?;
        targets.push(json!({
            "id": marker.id,
            "col": target_col,
            "row": target_row,
        }));
    }
    Ok(targets)
}

/// Attribute only the exact template targets among the added instances.
/// A complete target set is required before any object is considered safe.
/// Extra instances remain visible to the caller but never enter deletion data.
pub(super) fn attribute_added_objects(
    before: &[Value],
    added: &[Value],
    targets: &[Value],
) -> Result<ObjectAttribution, String> {
    let mut addresses = BTreeSet::new();
    for object in added {
        let address = object
            .get("address")
            .and_then(Value::as_str)
            .ok_or("新增对象缺少实例地址")?;
        if !addresses.insert(address.to_ascii_lowercase()) {
            return Err("新增对象含重复实例地址，无法建立归属".into());
        }
        if object.get("id").and_then(Value::as_str).is_none()
            || object_coordinate(object, "col").is_none()
            || object_coordinate(object, "row").is_none()
        {
            return Err("新增对象缺少类型或精确锚点".into());
        }
    }
    let mut target_keys = BTreeSet::new();
    for target in targets {
        let id = target
            .get("id")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .ok_or("模板对象目标缺少类型")?;
        let col = object_coordinate(target, "col").ok_or("模板对象目标列坐标无效")?;
        let row = object_coordinate(target, "row").ok_or("模板对象目标行坐标无效")?;
        let key = format!("{}:{col}:{row}", id.to_ascii_lowercase());
        if !target_keys.insert(key) {
            return Ok(all_unconfirmed(
                added.to_vec(),
                "模板对象目标重复，无法唯一归属新增实例",
            ));
        }
    }
    if targets.is_empty() {
        return if added.is_empty() {
            Ok(ObjectAttribution {
                confirmed: Vec::new(),
                unconfirmed: Vec::new(),
                state: "confirmed",
                reason: None,
            })
        } else {
            Ok(all_unconfirmed(
                added.to_vec(),
                "模板没有可核对的固定对象目标",
            ))
        };
    }

    let mut used = BTreeSet::new();
    for target in targets {
        let candidates: Vec<_> = added
            .iter()
            .filter(|object| same_target(object, target))
            .collect();
        if candidates.len() != 1 {
            return Ok(all_unconfirmed(
                added.to_vec(),
                "新增对象未与模板类型和变换锚点唯一匹配",
            ));
        }
        if before.iter().any(|object| same_target(object, target)) {
            return Ok(all_unconfirmed(
                added.to_vec(),
                "模板目标在放置前已有同类型同锚点对象，新增实例归属不唯一",
            ));
        }
        let address = candidates[0]
            .get("address")
            .and_then(Value::as_str)
            .ok_or("新增对象缺少实例地址")?;
        used.insert(address.to_ascii_lowercase());
    }

    let mut confirmed = Vec::new();
    let mut unconfirmed = Vec::new();
    for object in added {
        let address = object
            .get("address")
            .and_then(Value::as_str)
            .ok_or("新增对象缺少实例地址")?;
        if used.contains(&address.to_ascii_lowercase()) {
            confirmed.push(object.clone());
        } else {
            unconfirmed.push(object.clone());
        }
    }
    let reason = (!unconfirmed.is_empty()).then(|| {
        format!(
            "有 {} 个新增对象未命中模板的精确类型和变换锚点，已保留为未确认",
            unconfirmed.len()
        )
    });
    Ok(ObjectAttribution {
        confirmed,
        unconfirmed,
        state: if reason.is_some() {
            "partial"
        } else {
            "confirmed"
        },
        reason,
    })
}

pub(super) fn read_template_object_targets(
    root: &Path,
    filename: &str,
    col: i32,
    row: i32,
    mirror_x: f32,
    mirror_y: f32,
) -> Result<Vec<Value>, String> {
    let bytes = std::fs::read(root.join("Levels").join(filename))
        .map_err(|error| format!("结构模板读取失败：{error}"))?;
    template_object_targets(&bytes, col, row, mirror_x, mirror_y)
}

pub(super) fn verified_observations(
    groups: Option<&serde_json::Map<String, Value>>,
    map_key: Option<&str>,
    records: &[Value],
    objects: &[Value],
    tiles: &[(u16, u16)],
    width: i32,
    height: i32,
) -> (Vec<Value>, usize) {
    let observations: Vec<Value> = map_key
        .and_then(|key| groups.and_then(|groups| groups.get(key)))
        .and_then(Value::as_array)
        .map(|rows| rows.iter().take(16).cloned().collect())
        .unwrap_or_default();
    let verified: Vec<Value> = observations
        .iter()
        .filter(|observation| {
            let Some(col) = observation.get("mask_origin_col").and_then(Value::as_u64) else {
                return false;
            };
            let Some(row) = observation.get("mask_origin_row").and_then(Value::as_u64) else {
                return false;
            };
            let Some(cols) = observation.get("mask_width").and_then(Value::as_u64) else {
                return false;
            };
            let Some(rows) = observation.get("mask_height").and_then(Value::as_u64) else {
                return false;
            };
            if width <= 0
                || height <= 0
                || cols == 0
                || rows == 0
                || cols > 400
                || rows > 400
                || col.checked_add(cols).is_none_or(|end| end > width as u64)
                || row.checked_add(rows).is_none_or(|end| end > height as u64)
                || tiles.len() != width as usize * height as usize
            {
                return false;
            }
            let mut front = Vec::with_capacity((cols * rows) as usize);
            let mut inner = Vec::with_capacity((cols * rows) as usize);
            for r in row..row + rows {
                for c in col..col + cols {
                    let (a, b) = tiles[(r * width as u64 + c) as usize];
                    front.push(a);
                    inner.push(b);
                }
            }
            let region = json!({"cols": cols, "rows": rows, "front": front, "w2": inner});
            ctw_structure::validate_observation(
                observation,
                records,
                objects,
                &region,
                i64::from(width),
                i64::from(height),
            )
            .unwrap_or(false)
        })
        .cloned()
        .collect();
    let stale = observations.len() - verified.len();
    (verified, stale)
}

fn paths_in_buffer(bytes: &[u8]) -> BTreeSet<String> {
    const SUFFIX: &[u8] = b"game1.sav";
    let mut paths = BTreeSet::new();
    for position in memchr::memchr2_iter(b'g', b'G', bytes) {
        if position + SUFFIX.len() > bytes.len() {
            break;
        }
        if !bytes[position..position + SUFFIX.len()].eq_ignore_ascii_case(SUFFIX) {
            continue;
        }
        if bytes
            .get(position + SUFFIX.len())
            .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'.')
        {
            continue;
        }
        let start = position.saturating_sub(768);
        for i in (start..position).rev() {
            if i + 2 >= position
                || !bytes[i].is_ascii_alphabetic()
                || bytes[i + 1] != b':'
                || !matches!(bytes[i + 2], b'\\' | b'/')
            {
                continue;
            }
            let path = &bytes[i..position + SUFFIX.len()];
            if path.iter().all(|b| {
                (32..=126).contains(b) && !matches!(b, b'<' | b'>' | b'"' | b'|' | b'?' | b'*')
            }) {
                paths.insert(
                    String::from_utf8_lossy(path)
                        .replace('/', "\\")
                        .to_ascii_lowercase(),
                );
            }
            break;
        }
    }
    paths
}

pub(super) fn unique_save_key(
    process: &ctw_memory::LiveProcess,
    width: i32,
    height: i32,
    world_width: f32,
    world_height: f32,
) -> Option<String> {
    const CHUNK: u32 = 1 << 20;
    const OVERLAP: u32 = 1024;
    let mut keys = BTreeSet::new();
    for region in process.writable_private_regions() {
        let mut offset = 0u32;
        while offset < region.size {
            let remaining = region.size - offset;
            let len = CHUNK.min(remaining);
            let buffer = process
                .read_bytes(
                    region.base.checked_add(offset)?,
                    (len + OVERLAP).min(remaining) as usize,
                )
                .ok()?;
            for path in paths_in_buffer(&buffer) {
                if let Some(key) = ctw_structure::structure_save_key(
                    width,
                    height,
                    world_width,
                    world_height,
                    &path,
                ) {
                    keys.insert(key);
                    if keys.len() > 1 {
                        return None;
                    }
                }
            }
            offset = offset.checked_add(len)?;
        }
    }
    (keys.len() == 1).then(|| keys.into_iter().next()).flatten()
}

pub(super) fn current_save_key(process: &ctw_memory::LiveProcess) -> Option<String> {
    let (data, root, width, height, world_width, world_height) = super::resolve_map_root().ok()?;
    let key = unique_save_key(process, width, height, world_width, world_height)?;
    let current = ctw_memory::LiveProcess::attach(super::GAME_EXE).ok()?;
    let (data_now, root_now, width_now, height_now, world_width_now, world_height_now) =
        super::resolve_map_root().ok()?;
    if (
        current.pid,
        current.base,
        data_now,
        root_now,
        width_now,
        height_now,
        world_width_now.to_bits(),
        world_height_now.to_bits(),
    ) != (
        process.pid,
        process.base,
        data,
        root,
        width,
        height,
        world_width.to_bits(),
        world_height.to_bits(),
    ) {
        return None;
    }
    Some(key)
}

#[cfg(test)]
mod tests {
    use super::{
        attribute_added_objects, paths_in_buffer, template_object_targets, transform_anchor,
        verified_observations,
    };
    use serde_json::json;

    #[test]
    fn detects_complete_absolute_paths_and_keeps_multiple_slots_distinct() {
        let data = b"\0C:\\game\\saves\\slot1\\game1.sav\0c:/game/saves/slot2/GAME1.SAV\0";
        let paths = paths_in_buffer(data);
        assert_eq!(paths.len(), 2);
        assert!(paths.contains(r"c:\game\saves\slot1\game1.sav"));
        assert!(paths.contains(r"c:\game\saves\slot2\game1.sav"));
        assert!(paths_in_buffer(b"saves/slot1/game1.sav").is_empty());
        assert!(paths_in_buffer(b"C:\\game\\saves\\slot1\\game1.sav.bak").is_empty());
        assert!(paths_in_buffer(b"C:\\game\\saves\\slot1\\game1.sa").is_empty());
        assert!(paths_in_buffer(b"C:\\game\\saves\\slot1\\GaMe1.SaV\0")
            .contains(r"c:\game\saves\slot1\game1.sav"));
    }

    #[test]
    fn live_identity_scan_when_requested() {
        if std::env::var_os("CTW_LIVE_SAVE_IDENTITY").is_none() {
            return;
        }
        let process = ctw_memory::LiveProcess::attach(super::super::GAME_EXE).unwrap();
        let (_, _, width, height, world_width, world_height) =
            super::super::resolve_map_root().unwrap();
        let start = std::time::Instant::now();
        let key = super::unique_save_key(&process, width, height, world_width, world_height);
        println!(
            "save_identity_available={} elapsed_ms={}",
            key.is_some(),
            start.elapsed().as_millis()
        );
    }

    #[test]
    #[cfg_attr(not(feature = "historical-fixtures"), ignore = "Requires private historical map samples")]
    fn only_matching_save_with_unchanged_evidence_loads_observation() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/research/portal-clean-room-20261026/reentry-20261026");
        let bytes = std::fs::read(root.join("map_tiles.bin")).unwrap();
        let tiles: Vec<_> = bytes
            .chunks_exact(32)
            .map(|cell| {
                (
                    u16::from_le_bytes([cell[0], cell[1]]),
                    u16::from_le_bytes([cell[2], cell[3]]),
                )
            })
            .collect();
        let sample: serde_json::Value =
            serde_json::from_slice(&std::fs::read(root.join("reentry_spawn_mask.json")).unwrap())
                .unwrap();
        let room_bytes = std::fs::read(root.join("underroom_records.bin")).unwrap();
        let records: Vec<_> = room_bytes.chunks_exact(0x34).enumerate().map(|(index, raw)| {
            let number = |offset| f32::from_le_bytes(raw[offset..offset + 4].try_into().unwrap());
            json!({"record_index": index, "width": number(12).round_ties_even() as i32,
                "height": number(16).round_ties_even() as i32, "native_anchor_col": number(4).round_ties_even() as i32,
                "native_anchor_row": number(8).round_ties_even() as i32,
                "native_type": u32::from_le_bytes(raw[..4].try_into().unwrap())})
        }).collect();
        let objects = vec![
            json!({"id": "portal", "col": 119, "row": 74}),
            json!({"id": "prison_door", "col": 111, "row": 74}),
        ];
        let mut front = Vec::new();
        let mut inner = Vec::new();
        for row in 66..80 {
            for col in 107..125 {
                let (a, b) = tiles[row * 230 + col];
                front.push(a);
                inner.push(b);
            }
        }
        let region = json!({"cols": 18, "rows": 14, "front": front, "w2": inner});
        let observation = json!({
            "col": 107, "row": 66, "width": 18, "height": 14,
            "mask_origin_col": 107, "mask_origin_row": 66, "mask_width": 18, "mask_height": 14,
            "mask": sample["mask"], "mask_source": "observed-generation", "mask_confidence": "exact",
            "native_record_index": 8, "registry_signature": ctw_structure::registry_signature(&records).unwrap(),
            "layer_signature": ctw_structure::region_signature(&region).unwrap(),
            "required_objects": objects
        });
        let groups = json!({"world-fixture": [observation]});
        let run = |key, objects: &[serde_json::Value], tiles: &[(u16, u16)]| {
            verified_observations(groups.as_object(), key, &records, objects, tiles, 230, 100)
        };
        assert_eq!(run(Some("world-fixture"), &objects, &tiles).0.len(), 1);
        assert_eq!(run(Some("world-other"), &objects, &tiles), (vec![], 0));
        assert_eq!(run(None, &objects, &tiles), (vec![], 0));
        assert_eq!(
            run(Some("world-fixture"), &objects[..1], &tiles),
            (vec![], 1)
        );
        let mut changed = tiles.clone();
        changed[66 * 230 + 107].0 ^= 1;
        assert_eq!(run(Some("world-fixture"), &objects, &changed), (vec![], 1));
        assert_eq!(
            run(Some("world-fixture"), &objects, &tiles[..100]),
            (vec![], 1)
        );
    }

    #[test]
    fn mirror_transform_projects_template_anchor_across_full_extent() {
        assert_eq!(transform_anchor(2, 3, 10, 8, 1.0, 1.0), Some((2, 3)));
        assert_eq!(transform_anchor(2, 3, 10, 8, -1.0, 1.0), Some((7, 3)));
        assert_eq!(transform_anchor(2, 3, 10, 8, 1.0, -1.0), Some((2, 4)));
        assert_eq!(transform_anchor(2, 3, 10, 8, -1.0, -1.0), Some((7, 4)));
    }

    #[test]
    fn attribution_keeps_unrelated_new_objects_out_of_structure_records() {
        let before = vec![json!({
            "address": "0x10000", "id": "old", "col": 9, "row": 9
        })];
        let added = vec![
            json!({"address":"0x20000", "id":"portal", "col":12, "row":8,
                "vtable":"0x1234"}),
            json!({"address":"0x30000", "id":"creature", "col":2, "row":2,
                "vtable":"0x5678"}),
        ];
        let targets = vec![json!({"id":"portal", "col":12, "row":8})];
        let result = attribute_added_objects(&before, &added, &targets).unwrap();
        assert_eq!(result.state, "partial");
        assert_eq!(result.confirmed, vec![added[0].clone()]);
        assert_eq!(result.unconfirmed, vec![added[1].clone()]);
        assert!(result.reason.is_some());
    }

    #[test]
    fn attribution_rejects_wrong_type_wrong_anchor_and_preexisting_target() {
        let before = vec![json!({
            "address": "0x10000", "id": "portal", "col": 12, "row": 8
        })];
        let wrong_type = vec![json!({
            "address": "0x20000", "id": "door", "col": 12, "row": 8
        })];
        let target = vec![json!({"id":"portal", "col":12, "row":8})];
        let result = attribute_added_objects(&[], &wrong_type, &target).unwrap();
        assert!(result.confirmed.is_empty());
        assert_eq!(result.unconfirmed, wrong_type);

        let wrong_anchor = vec![json!({
            "address": "0x30000", "id": "portal", "col": 13, "row": 8
        })];
        let result = attribute_added_objects(&[], &wrong_anchor, &target).unwrap();
        assert!(result.confirmed.is_empty());
        assert_eq!(result.unconfirmed, wrong_anchor);

        let new_same_target = vec![json!({
            "address": "0x40000", "id": "portal", "col": 12, "row": 8
        })];
        let result = attribute_added_objects(&before, &new_same_target, &target).unwrap();
        assert!(result.confirmed.is_empty());
        assert_eq!(result.unconfirmed, new_same_target);
    }

    #[test]
    #[cfg_attr(not(feature = "historical-fixtures"), ignore = "Requires private historical map samples")]
    fn segmented_template_object_table_cannot_supply_exact_targets() {
        let bytes = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../../docs/research/portal-clean-room-20261026/reentry-20261026/portal.map.source.bin",
        ))
        .unwrap();
        assert!(template_object_targets(&bytes, 10, 20, 1.0, 1.0).is_err());
    }
}
