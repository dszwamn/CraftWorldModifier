//! From a single matched room to an independent, undoable map draft.
//! The UI submits a key and side, never a rectangle or a list of addresses.
use super::{generation::grid_view, report, save_objects, Result};
use crate::{map_copy::Review, room_history, save_map::Selected};
use ctw_structure::{
    grid_edit::{
        generation::Scope,
        room::{select_layers, LayerSelection},
        Groups, Stroke,
    },
    room_review::Baseline,
    save_map::{decode_copy_environment, SaveMap},
    save_objects::Observation,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Only the template key and scope are portable. Never take a mask,
/// object selection, label, or ownership flag from a user-supplied draft.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RoomSource {
    pub template_key: String,
    pub scope: Scope,
}

fn resolve(
    map: SaveMap,
    table: &Observation,
    levels: &Path,
    key: &str,
    scope: Scope,
) -> Result<(Baseline, LayerSelection)> {
    let (basis, index) = matched_basis(map, table, levels, key)?;
    let plan = select_layers(&basis, &table.rooms, index, scope)?;
    Ok((basis, plan))
}

pub(crate) fn matched_basis(
    map: SaveMap,
    table: &Observation,
    levels: &Path,
    key: &str,
) -> Result<(Baseline, usize)> {
    if key.len() != 64 || !key.bytes().all(|v| v.is_ascii_hexdigit()) {
        return Err("请选择逐层吻合的房间".into());
    }
    let (info, chosen) = report(&map, table, Some(levels), Some(key))?;
    let row = chosen
        .filter(|_| info["warning"].is_null())
        .ok_or("原存档、房间或模板已变化，请重新读取")?;
    let index = row["template_match"]["record_index"]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or("房间没有登记序号")?;
    let room = &info["rooms"][index];
    if room["state"] != "matched" || room["template_key"] != key {
        return Err("登记序号与房间不符".into());
    }
    let basis = Baseline {
        world: grid_view(map, table)?,
        outline: room_history::outline(&row).ok_or("缺少完整的模板轮廓")?,
        label: room_history::label(&row),
    };
    Ok((basis, index))
}

impl RoomSource {
    pub(crate) fn check(&self, raw: &[u8], steps: &[Stroke], group: usize) -> Result<Value> {
        if group == 0 || group > steps.len() {
            return Err("房间来源缺少完整的清空组".into());
        }
        let levels = crate::local_data::file_root()
            .ok_or("需要本机模板才能复核房间来源")?
            .join("Levels");
        let (map, _, table) = save_objects::decode_environment(raw)?;
        let (basis, plan) = resolve(map, &table, &levels, &self.template_key, self.scope)?;
        if plan.steps != steps[..group] {
            return Err("清空组和原房间轮廓不符，请重新预览".into());
        }
        Ok(json!({"label":basis.label, "selection":plan}))
    }
}

fn preview(
    roots: &[PathBuf],
    levels: &Path,
    source: &Selected,
    key: &str,
    scope: Scope,
) -> Result<Value> {
    let raw = source.read(roots)?;
    let (map, env, table) = save_objects::decode_environment(&raw)?;
    let (basis, plan) = resolve(map, &table, levels, key, scope)?;
    let mut review = Review::run(
        roots,
        source,
        &plan.steps,
        &Groups::clearing(plan.steps.len()),
    )?;
    let changes = &review.draft.changes;
    if !changes.terrain.is_empty()
        || changes.cells != plan.cells
        || changes.total != plan.cells.len()
        || (changes.front, changes.inner) != (plan.front, plan.inner)
    {
        return Err("地图副本和所选轮廓逐格不一致".into());
    }
    let copy = review
        .draft
        .copy
        .as_ref()
        .ok_or(review.draft.blocked.unwrap_or("无法核对图层副本"))?;
    let (grid, environment) = decode_copy_environment(&raw, copy)?;
    if env != environment || save_objects::decode_derived(&raw, copy)? != table {
        return Err("水位、探索、登记或独立对象发生了变化".into());
    }
    let mut expected = basis.world.tiles;
    for &(i, f, b) in &plan.cells {
        expected[i] = (f, b);
    }
    if grid.tiles != expected || source.read(roots)? != raw {
        return Err("逐格复核时地图或源文件已变化".into());
    }
    let origin = RoomSource {
        template_key: key.into(),
        scope,
    };
    review.bind_room(
        source,
        &origin,
        json!({"label":basis.label,"selection":plan}),
    )?;
    let mut data = review.preview();
    data["outline"] = json!({"selection":plan,"template_key":key,"label":basis.label,
        "objects_edited":0,"ownership_confirmed":false,"can_delete":false,
        "live":false,"verified_rollback":true});
    Ok(data)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn preview_room_layer_copy(
    source: Selected,
    template_key: String,
    scope: Scope,
) -> Value {
    let run = || {
        let root = crate::local_data::file_root().ok_or("请先在设置中确认游戏目录")?;
        preview(
            &crate::save_roots(),
            &root.join("Levels"),
            &source,
            &template_key,
            scope,
        )
    };
    run().unwrap_or_else(|error: String| json!({"ok":false,"read_only":true,"error":error}))
}

#[cfg(test)]
mod tests;
