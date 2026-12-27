//! Bind an explicit fixed-record selection to its independently recomputed
//! layer subset. A plain map draft cannot import the coupled map by itself.
use super::{json, map_copy, Plan, Result, Review, Source, Value};
use crate::{
    save_map::Selected,
    save_structures::{
        intersection,
        layers::matched_basis,
        plan::{picked_document, removal_serials},
    },
};
use ctw_structure::{
    grid_edit::{generation::Scope, room::select_picked_layers},
    save_objects,
};
use std::path::{Path, PathBuf};

mod coverage;

fn compose(
    raw: &[u8],
    source: &Source,
    levels: &Path,
    key: &str,
    scope: Scope,
    doc: &Value,
    revision: Option<&str>,
) -> Result<(Value, Vec<u8>)> {
    let serials = removal_serials(raw, doc)?;
    let (map, env, table) = save_objects::decode_environment(raw)?;
    let (basis, index) = matched_basis(map, &table, levels, key)?;
    let picked = table
        .objects
        .iter()
        .filter(|o| serials.contains(&o.serial))
        .filter_map(|o| o.anchor())
        .collect::<Vec<_>>();
    if serials.is_empty() || picked.len() != serials.len() {
        return Err("勾选对象与原档不一致".into());
    }
    let (layers, evidence) = if let Some(revision) = revision {
        let check = intersection::review(&basis, &table, index, key, levels)
            .ok_or("无法重新区分重叠图层，请保留原有登记范围")?;
        if let Some(reason) = save_objects::removal_protection(raw, &serials)?
            .values()
            .next()
        {
            return Err((*reason).into());
        }
        (
            check.selection(revision, scope, &picked)?,
            Some(check.evidence),
        )
    } else {
        (
            select_picked_layers(&basis, &table.rooms, index, scope, &picked)?,
            None,
        )
    };
    let (draft, mut document) =
        map_copy::room_draft(raw, source.file(), source.sha256(), &layers.steps)?;
    let copy = draft
        .copy
        .ok_or(draft.blocked.unwrap_or("没有可核对的地图副本"))?;
    if !draft.changes.terrain.is_empty()
        || draft.changes.cells != layers.cells
        || draft.changes.total != layers.cells.len()
        || (draft.changes.front, draft.changes.inner) != (layers.front, layers.inner)
    {
        return Err("清空的层与手选记录对应的区域不一致".into());
    }
    let (after, air) = ctw_structure::save_map::decode_copy_environment(raw, &copy)?;
    let mut expected = basis.world.tiles;
    for &(pos, a, b) in &layers.cells {
        expected[pos] = (a, b);
    }
    if after.tiles != expected || env != air || save_objects::decode_derived(raw, &copy)? != table {
        return Err("地图阶段改变了保留图层或对象表".into());
    }
    document["picked_room"] = json!({"template_key":key,"label":basis.label,
        "object_sha256":doc["sha256"],"scope":scope,"selection":layers,
        "released_layers":layers.released,"ownership_confirmed":false,"can_delete":false});
    if let Some(evidence) = evidence {
        document["picked_room"]["intersection"] = json!(evidence);
    }
    Ok((document, copy))
}

fn levels() -> Result<PathBuf> {
    crate::local_data::file_root()
        .map(|dir| dir.join("Levels"))
        .ok_or("请先确认本机模板目录，再复核手选结构副本".into())
}

pub(super) fn recover(
    raw: &[u8],
    source: &Source,
    map: &Value,
    objects: Option<&Value>,
) -> Result<Vec<u8>> {
    let doc = objects.ok_or("该地图与手选对象绑定，不能单独使用")?;
    let origin = &map["picked_room"];
    if origin.get("object_sha256") != doc.get("sha256") {
        return Err("结构副本的手选记录已改变".into());
    }
    let key = origin["template_key"]
        .as_str()
        .ok_or("结构副本缺少模板摘要")?;
    let scope = serde_json::from_value(origin["scope"].clone()).map_err(|_| "结构副本缺少图层")?;
    let revision = origin
        .get("intersection")
        .map(|e| e["revision"].as_str().ok_or("缺少重叠图层核对摘要"))
        .transpose()?;
    let (verified, bytes) = compose(raw, source, &levels()?, key, scope, doc, revision)?;
    if verified != *map {
        return Err("手选对象、匹配轮廓或保留图层与原档重算不符".into());
    }
    Ok(bytes)
}

fn preview(
    roots: &[PathBuf],
    world: &Selected,
    key: &str,
    scope: Scope,
    serials: Vec<u32>,
    revision: Option<&str>,
) -> Result<Value> {
    let raw = world.read(roots)?;
    let source = Source::selected(world);
    let doc = picked_document(&raw, world.modified_ms, serials.clone())?;
    let (map, _) = compose(&raw, &source, &levels()?, key, scope, &doc, revision)?;
    let plan = Plan {
        objects: Some(doc),
        map: Some(map),
        ..Plan::default()
    };
    let checked = Review::run(roots, &source, plan)?;
    let (before, records) = save_objects::decode(&raw)?;
    let confirmed = checked.objects.as_ref().ok_or("未找到核对后的独立对象")?;
    let report = coverage::compare(
        (&before, &records),
        (&confirmed.map.0, &confirmed.remaining),
        &serials,
        &checked.project["plan"]["map"],
    )?;
    if world.read(roots)? != raw {
        return Err("预览期间来源已变化，请重新选择存档".into());
    }
    let mut info = checked.info();
    info["coverage"] = report;
    Ok(info)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn preview_picked_room(
    source: Selected,
    template_key: String,
    scope: Scope,
    serials: Vec<u32>,
    intersection: Option<String>,
) -> Value {
    preview(
        &crate::save_roots(),
        &source,
        &template_key,
        scope,
        serials,
        intersection.as_deref(),
    )
    .unwrap_or_else(super::failure)
}

#[cfg(test)]
pub(crate) fn check_layer_project(
    source: &Source,
    raw: &[u8],
    draft: &Value,
    expected: &[u8],
) -> Value {
    let plan = Plan {
        map: Some(draft.clone()),
        ..Plan::default()
    };
    let review = Review::build(source, raw, plan).unwrap();
    assert!(review.bytes == expected);
    assert_eq!(review.project["plan"]["map"], *draft);
    assert!(review.project.get("boundary").is_none());
    json!(super::follow_up::compare(raw, &review, expected).unwrap())
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::desktop_files;
