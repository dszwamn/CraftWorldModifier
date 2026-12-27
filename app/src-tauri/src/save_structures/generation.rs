//! Offline observations only. The request identifies one matched template.
//! Its exact expected layers and anchors are recomputed from the selected
//! bytes and local catalog, not from data supplied by the renderer.
use super::{
    backup_path, checked_bytes, digest, report, save_objects, Observation, Result, SaveMap,
};
use crate::room_history::generation::{disk_pair, publish_disk_world};
use ctw_structure::room_review::World;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub(crate) mod added;
#[cfg(test)]
pub(super) mod tests;

const MAX_HEADER: usize = 32 * 1024;
const MAX_FILE: usize = 64 * 1024 * 1024;

pub(crate) use crate::save_map::Selected;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Earlier {
    backup: bool,
    size: u64,
    modified_ms: u64,
    sha256: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Header {
    source: Selected,
    template_key: String,
    earlier: Earlier,
}

fn packet_parts<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<(T, &[u8])> {
    let n = crate::read_u32_at(bytes, 0).ok_or("缺少存档对照清单")? as usize;
    if !(1..=MAX_HEADER).contains(&n) || bytes.len() < 4 + n || bytes.len() > 4 + n + MAX_FILE {
        return Err("清单或对照存档大小异常".into());
    }
    let h = serde_json::from_slice(&bytes[4..4 + n]).map_err(|_| "存档对照清单格式不符")?;
    Ok((h, &bytes[4 + n..]))
}

fn unpack(bytes: &[u8]) -> Result<(Header, &[u8])> {
    let (h, payload) = packet_parts::<Header>(bytes)?;
    validate_pair(&h, payload)?;
    Ok((h, payload))
}

fn validate_pair(h: &Header, payload: &[u8]) -> Result<()> {
    let earlier = &h.earlier;
    if !(8..=MAX_FILE as u64).contains(&earlier.size)
        || (earlier.backup && !payload.is_empty())
        || (!earlier.backup && payload.len() as u64 != earlier.size)
    {
        return Err("请选择一份完整存档或同目录备份".into());
    }
    if ![&h.template_key, &earlier.sha256, &h.source.sha256]
        .iter()
        .all(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err("存档或房间摘要格式不符".into());
    }
    if earlier.modified_ms == 0 || earlier.modified_ms >= h.source.modified_ms {
        return Err("无法确认先后，请选择文件时间早于当前存档的文件".into());
    }
    if earlier.sha256 == h.source.sha256 {
        return Err("两份文件内容相同，没有可比较的变化".into());
    }
    Ok(())
}

impl Header {
    fn read_backup(&self, roots: &[PathBuf]) -> Result<Vec<u8>> {
        checked_bytes(
            &backup_path(&self.source.path(roots)?)?,
            self.earlier.size,
            self.earlier.modified_ms,
        )
    }
    fn read<'a>(
        &self,
        roots: &[PathBuf],
        payload: &'a [u8],
    ) -> Result<(Vec<u8>, std::borrow::Cow<'a, [u8]>)> {
        let raw = self.source.read(roots)?;
        let old = if self.earlier.backup {
            std::borrow::Cow::Owned(self.read_backup(roots)?)
        } else {
            std::borrow::Cow::Borrowed(payload)
        };
        if digest(&old) != self.earlier.sha256 {
            return Err("较早存档或备份摘要已变化，请重新选择".into());
        }
        if raw.get(4..8) != old.get(4..8) {
            return Err("两次记录的世界编号不同".into());
        }
        Ok((raw, old))
    }
    fn confirm(&self, roots: &[PathBuf], raw: &[u8], old: &[u8]) -> Result<()> {
        if self.earlier.backup && self.read_backup(roots)? != old {
            return Err("复核期间备份发生变化".into());
        }
        if self.source.read(roots)? != raw {
            return Err("对照期间存档内容变化".into());
        }
        Ok(())
    }
}

fn unambiguous_new(t: &save_objects::AnchorTrace, table: &Observation) -> bool {
    t.previous.is_empty()
        && t.other_before == 0
        && t.other_after == 0
        && t.marker == save_objects::MarkerMatch::Unseen
        && t.previous_use.is_none()
        && t.missing_elsewhere == 0
        && table
            .rooms
            .iter()
            .filter(|r| super::in_area(&t.current, r.area))
            .count()
            == 1
}

pub(super) fn world(map: SaveMap, table: &Observation) -> Result<World> {
    if table.objects.iter().any(|o| !o.on_map) {
        return Err("存档含地图外对象，无法建立完整全图基准，仍可查看对象记录".into());
    }
    grid_view(map, table)
}

/// Only use directly for local room review. Keep the full observation beside
/// the grid to account for off-map serials. Full baselines must call world().
pub(super) fn grid_view(map: SaveMap, table: &Observation) -> Result<World> {
    for o in &table.objects {
        o.validate_position(map.width, map.height)?;
    }
    let objects = table.objects.iter().filter_map(|o| o.anchor()).collect();
    let frame = World {
        width: map.width,
        height: map.height,
        materials: map.names,
        tiles: map.tiles,
        objects,
    };
    frame.validate()?;
    Ok(frame)
}

fn matched_serials(info: &Value, key: &str, table: &Observation) -> Result<Vec<u32>> {
    let room = info["rooms"]
        .as_array()
        .and_then(|v| v.iter().find(|r| r["template_key"] == key))
        .ok_or("房间无法重新确认")?;
    room["anchors"]
        .as_array()
        .ok_or("房间没有匹配对象")?
        .iter()
        .map(|v| {
            let index = v
                .as_u64()
                .and_then(|i| usize::try_from(i).ok())
                .ok_or("对象序号无效")?;
            Ok(table.objects.get(index).ok_or("对象记录不存在")?.serial)
        })
        .collect()
}

// Cross-check the independent record counts against the full-map comparison.
// The pair export contains anchors, not serials. This extra evidence is valid
// only while both selected disk files can still be verified.
fn record_evidence(
    raw: &[u8],
    earlier: &Observation,
    current: &Observation,
    info: &Value,
    key: &str,
    pair: &Value,
) -> Result<Value> {
    use ctw_structure::object_plan::Anchor;
    use std::collections::BTreeSet;
    let ids = matched_serials(info, key, current)?;
    let rows = save_objects::trace_anchors(earlier, current, &ids)?;
    let group = |name: &str| -> Result<BTreeSet<Anchor>> {
        let items = serde_json::from_value::<Vec<Anchor>>(pair["changes"][name].clone())
            .map_err(|_| "无法重新核对存档锚点")?;
        let count = items.len();
        let keys = items.into_iter().collect::<BTreeSet<_>>();
        if keys.len() != count {
            return Err("存档锚点重复".into());
        }
        Ok(keys)
    };
    let mut added = group("added_objects")?;
    let mut matched = group("matched_objects")?;
    let mut duplicates = group("duplicate_objects")?;
    let mut shared = group("shared_objects")?;
    let mut selected = Vec::new();
    for t in &rows {
        let anchor = t.current.anchor().ok_or("记录不是固定锚点")?;
        let correct = match t.previous.len() {
            0 => added.remove(&anchor),
            1 => matched.remove(&anchor),
            _ => duplicates.remove(&anchor),
        };
        if !correct {
            return Err("对象记录与全图锚点的前后数量不符".into());
        }
        if !t.previous.is_empty() {
            continue;
        }
        let occupied = t.other_before + t.other_after > 0;
        if shared.remove(&anchor) != occupied {
            return Err("同格对象与全图对照不符".into());
        }
        // An object can be in another registration even when there is just
        // one exact template match. Keep those cases out of the split.
        if pair["comparable"] == true && unambiguous_new(t, current) {
            selected.push(t.current.serial);
        }
    }
    if !added.is_empty() || !matched.is_empty() || !duplicates.is_empty() || !shared.is_empty() {
        return Err("全图锚点有遗漏，无法确认对象对照".into());
    }
    let split = if (1..=512).contains(&selected.len()) {
        Some(save_objects::rehearse(raw, &selected)?)
    } else {
        None
    };
    let protected = if split.is_some() {
        let mut blocked = save_objects::removal_protection(raw, &selected)?;
        for t in rows.iter().filter(|t| selected.contains(&t.current.serial)) {
            let now = current
                .rooms
                .iter()
                .find(|r| super::in_area(&t.current, r.area));
            let mut previous = earlier
                .rooms
                .iter()
                .filter(|r| super::in_area(&t.current, r.area));
            if previous.next().is_some_and(|r| Some(r) != now) || previous.next().is_some() {
                blocked.insert(t.current.serial, "较早文件中的其他房间也占用该格，保留记录");
            }
        }
        Some(blocked)
    } else {
        None
    };
    Ok(
        json!({"rows":rows,"split":split,"protected":protected,"executed":false,"ownership_confirmed":false}),
    )
}

fn review(roots: &[PathBuf], levels: Option<&Path>, data: &[u8]) -> Result<Value> {
    let (h, payload) = unpack(data)?;
    let source = &h.source;
    let earlier = &h.earlier;
    let (raw, previous) = h.read(roots, payload)?;
    let (map, table) = save_objects::decode(&raw)?;
    let (old, entries) = save_objects::decode(&previous).map_err(|e| format!("较早存档 · {e}"))?;
    if (old.width, old.height) != (map.width, map.height) {
        return Err("两次记录的地图尺寸不同".into());
    }
    let (details, row) = report(&map, &table, levels, Some(&h.template_key))?;
    if let Some(reason) = details["warning"].as_str() {
        return Err(reason.into());
    }
    let row = row.ok_or("房间登记、匹配图层或对象已变化，请重新选择逐层吻合的房间")?;
    let before = world(old, &entries).map_err(|e| format!("较早存档 · {e}"))?;
    let after = world(map, &table)?;
    let mut out = disk_pair(
        before,
        earlier.modified_ms,
        after,
        source.modified_ms,
        &row,
        |pair| {
            let records = record_evidence(&raw, &entries, &table, &details, &h.template_key, pair)?;
            h.confirm(roots, &raw, &previous)?;
            pair["records"] = records;
            Ok(())
        },
    )?;
    out["source_sha256"] = json!(source.sha256);
    out["earlier_sha256"] = json!(earlier.sha256);
    out["moving_before"] = json!(entries.objects.iter().filter(|o| o.moving()).count());
    out["moving_after"] = json!(table.objects.iter().filter(|o| o.moving()).count());
    out["backup"] = json!(earlier.backup);
    out["template_key"] = json!(h.template_key);
    Ok(out)
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Selection {
    Matched {
        template_key: String,
    },
    Picked {
        serials: Vec<u32>,
    },
    Copy {
        serials: Vec<u32>,
        left: usize,
        top: usize,
    },
}

pub(crate) fn layout_revision(
    source: &str,
    serials: &[u32],
    left: usize,
    top: usize,
    proof: &save_objects::trials::Proof,
) -> Result<String> {
    let data = serde_json::to_vec(&("ctw-layout-review/1", source, serials, left, top, proof))
        .map_err(|e| e.to_string())?;
    Ok(digest(&data))
}

fn rehearse_records(
    roots: &[PathBuf],
    levels: Option<&Path>,
    source: &Selected,
    selection: Selection,
) -> Result<Value> {
    let raw = source.read(roots)?;
    let mut whole_copy = None;
    let mut protected = None;
    let mut intersection = None;
    let (result, key, layers, scope) = match selection {
        Selection::Copy { serials, left, top } => {
            use save_objects::trials::{rehearse, Target};
            let result = save_objects::rehearse_copy(&raw, &serials, left, top)?;
            let targets = result
                .selection
                .selected
                .iter()
                .zip(&result.targets)
                .map(|(src, dst)| Target {
                    serial: src.serial,
                    col: dst.col,
                    row: dst.row,
                })
                .collect::<Vec<_>>();
            let mut info = json!(result);
            match rehearse(&raw, &targets) {
                Ok(proof) => {
                    if proof.restored_sha256 != source.sha256
                        || proof.inserted_bytes != result.copied_bytes
                        || proof.original != result.preserved
                        || proof.inserted != result.targets.len()
                    {
                        return Err("对象表与整档演练结果不一致".into());
                    }
                    let ordered = targets.iter().map(|t| t.serial).collect::<Vec<_>>();
                    info["layout_revision"] = json!(layout_revision(
                        &source.sha256,
                        &ordered,
                        left,
                        top,
                        &proof
                    )?);
                    info["whole"] = json!(proof);
                }
                Err(e) => info["whole_error"] = json!(e),
            }
            (info, None, None, "object_copy_only")
        }
        Selection::Picked { serials } => {
            let split = save_objects::rehearse(&raw, &serials)?;
            whole_copy = Some(super::plan::copy::preview(&raw, source, &serials));
            (json!(split), None, None, "object_table_only")
        }
        Selection::Matched { template_key } => {
            if template_key.len() != 64 || !template_key.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("房间摘要不正确".into());
            }
            let (map, table) = save_objects::decode(&raw)?;
            let (info, matched) = report(&map, &table, levels, Some(&template_key))?;
            let row = matched
                .filter(|_| info["warning"].is_null())
                .ok_or("房间或匹配对象变化，请重新查看")?;
            let ids = matched_serials(&info, &template_key, &table)?;
            let outline = crate::room_history::outline(&row).ok_or("模板图层或对象不完整")?;
            let label = crate::room_history::label(&row);
            if (1..=512).contains(&ids.len()) {
                let mut reasons = save_objects::removal_protection(&raw, &ids)?;
                // The separate opt-in can only lift a rectangle veto. Preserve
                // every file-level reason, including those on a shared cell.
                if let (Some(levels), Some(index)) = (
                    levels,
                    row["template_match"]["record_index"]
                        .as_u64()
                        .and_then(|i| usize::try_from(i).ok()),
                ) {
                    if label.contains(" · 组合 ")
                        && info["rooms"][index]["template_key"] == template_key
                    {
                        if let Ok(world) = grid_view(map, &table) {
                            let basis = ctw_structure::room_review::Baseline {
                                world,
                                outline: outline.clone(),
                                label: label.clone(),
                            };
                            if let Some(check) = super::intersection::review(
                                &basis,
                                &table,
                                index,
                                &template_key,
                                levels,
                            ) {
                                intersection =
                                    Some(json!({"evidence": check.evidence, "blocked": reasons}));
                            }
                        }
                    }
                }
                for o in info["objects"].as_array().ok_or("缺少对象信息")? {
                    let Some(serial) = o["serial"].as_u64().and_then(|n| u32::try_from(n).ok())
                    else {
                        continue;
                    };
                    if ids.contains(&serial) && o["rooms"].as_array().is_some_and(|v| v.len() > 1) {
                        reasons
                            .entry(serial)
                            .or_insert("重叠登记，结构副本保留该记录");
                    }
                }
                protected = Some(reasons);
            }
            let (proof, split) =
                ctw_structure::grid_edit::room::rehearse(&raw, outline, label, &ids)?;
            (
                json!(split),
                Some(template_key),
                Some(proof),
                "matched_layers_and_table",
            )
        }
    };
    if source.read(roots)? != raw {
        return Err("演练期间存档内容变化".into());
    }
    Ok(
        json!({"ok":true,"live":false,"read_only":true,"executed":false,"can_delete":false,
        "same_world_confirmed":false,"ownership_confirmed":false,"source_sha256":source.sha256,
        "template_key":key,"scope":scope,"result":result,"layers":layers,"whole_copy":whole_copy,
        "room_protection":protected,"intersection":intersection}),
    )
}

#[tauri::command(async)]
pub(crate) fn rehearse_save_objects(source: Selected, selection: Selection) -> Result<Value> {
    let levels = crate::local_data::file_root().map(|root| root.join("Levels"));
    rehearse_records(&crate::save_roots(), levels.as_deref(), &source, selection)
}

fn export(roots: &[PathBuf], source: &Selected, output: &Path) -> Result<Value> {
    let raw = source.read(roots)?;
    let (map, table) = save_objects::decode(&raw)?;
    let frame = world(map, &table)?;
    source.read(roots)?;
    let mut out = publish_disk_world(frame, source.modified_ms, output)?;
    out["source_sha256"] = json!(source.sha256);
    out["moving"] = json!(table.objects.iter().filter(|o| o.moving()).count());
    Ok(out)
}

#[tauri::command(async)]
pub(crate) fn review_save_room_pair(request: tauri::ipc::Request<'_>) -> Result<Value> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("需要选择较早存档或同目录备份".into());
    };
    let levels = crate::local_data::file_root().map(|root| root.join("Levels"));
    review(&crate::save_roots(), levels.as_deref(), bytes)
}

#[tauri::command(async)]
pub(crate) fn export_save_world_baseline(source: Selected) -> Result<Value> {
    export(
        &crate::save_roots(),
        &source,
        &crate::reports::output_dir("room_reviews")?,
    )
}
