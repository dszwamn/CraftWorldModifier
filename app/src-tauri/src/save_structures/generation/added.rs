//! Preview and publish a new file from two independently checked observations.
//! Selection contains file-local serials only. Every layer is recomputed.
use super::{packet_parts, save_objects, unambiguous_new, validate_pair, world, Header, Result};
use crate::{
    copy_output, map_copy, reports,
    save_snapshots::digest,
    save_structures::{layers::matched_basis, plan::copy::unchanged},
    save_tables,
};
use ctw_structure::grid_edit::{
    generation::Scope,
    room::{select_added_layers, select_added_records},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub(crate) const MANIFEST: &str = "added-room.json";
pub(crate) const EARLIER: &str = "earlier";

#[cfg(test)]
pub(crate) mod tests;

#[derive(Default, Deserialize, Serialize, Copy, Clone, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Mode {
    #[default]
    Joint,
    Layers,
    Objects,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    pair: Header,
    scope: Scope,
    serials: Vec<u32>,
    #[serde(default)]
    mode: Mode,
    revision: Option<String>,
    #[serde(default)]
    keep_sources: bool,
}

struct Copy {
    summary: Value,
    bytes: Vec<u8>,
    revision: String,
    map_document: Option<Value>,
    width: usize,
    height: usize,
}

impl Copy {
    fn build(req: &Request, raw: &[u8], old: &[u8], levels: &Path) -> Result<Self> {
        let source = &req.pair.source;
        let earlier = &req.pair.earlier;
        let key = &req.pair.template_key;
        let ids = &req.serials;
        if (req.mode == Mode::Layers) != ids.is_empty() {
            return Err("仅回退图层时应保留全部对象，其他模式需要手选新增对象".into());
        }
        if req.mode == Mode::Objects && req.scope != Scope::Both {
            return Err("仅取出对象时不能再指定单个图层".into());
        }
        if ids.len() > 512 || ids.windows(2).any(|v| v[0] >= v[1]) {
            return Err("请按序号逐条勾选新增对象，不可重复".into());
        }
        save_tables::check(raw, Some(&source.file))?;
        let (map, air, table) = save_objects::decode_environment(raw)?;
        let (prior, entries) = save_objects::decode(old)?;
        let before = world(prior, &entries)?;
        if table.objects.iter().any(|o| !o.on_map) {
            return Err("存档含图外记录，不能核对完整地图".into());
        }
        let (basis, index) = matched_basis(map.clone(), &table, levels, key)?;
        let traces = if ids.is_empty() {
            vec![]
        } else {
            save_objects::trace_anchors(&entries, &table, ids)?
        };
        if traces.len() != ids.len() || !traces.iter().all(|t| unambiguous_new(t, &table)) {
            return Err("新增记录的原位、序号、标记或关联有歧义，保留原记录".into());
        }
        let chosen = traces
            .iter()
            .map(|t| t.current.anchor().ok_or("需要固定对象"))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let layers = if req.mode == Mode::Objects {
            select_added_records(
                &basis,
                &table.rooms,
                index,
                &chosen,
                &before,
                &entries.rooms,
            )?
        } else {
            select_added_layers(
                &basis,
                &table.rooms,
                index,
                req.scope,
                &chosen,
                &before,
                &entries.rooms,
            )?
        };
        let (grid, map_document, missing_ids) = if req.mode == Mode::Objects {
            if !layers.steps.is_empty() || !layers.cells.is_empty() {
                return Err("对象操作不允许改变图层".into());
            }
            (raw.to_vec(), None, json!([]))
        } else {
            let (draft, doc) =
                map_copy::room_draft(raw, &source.file, &source.sha256, &layers.steps)?;
            let grid = draft
                .copy
                .ok_or(draft.blocked.unwrap_or("无法取得完整的图层副本"))?;
            if !draft.changes.terrain.is_empty()
                || draft.changes.cells != layers.cells
                || (draft.changes.front, draft.changes.inner) != (layers.front, layers.inner)
            {
                return Err("图层预览和逐格对照不一致".into());
            }
            (grid, Some(doc), json!(draft.changes.missing_ids))
        };
        let (width, height) = (map.width, map.height);
        let mut expected = map;
        for &(pos, front, inner) in &layers.cells {
            let tile = expected.tiles[pos];
            let past = before.tiles[pos];
            if (tile.0 != front && (front != u16::MAX || past.0 != u16::MAX))
                || (tile.1 != inner && (inner != u16::MAX || past.1 != u16::MAX))
            {
                return Err("所选位置含较早文件已有的图层".into());
            }
            expected.tiles[pos] = (front, inner);
        }
        let mut kept = table;
        kept.objects
            .retain(|o| ids.binary_search(&o.serial).is_err());
        let grid_sha256 = digest(&grid);
        let (bytes, proof) = if req.mode == Mode::Layers {
            if grid.len() != raw.len()
                || ctw_structure::save_map::decode_copy_environment(raw, &grid)? != (expected, air)
                || save_objects::decode_derived(raw, &grid)? != kept
            {
                return Err("回退图层时对象表或其他图层发生变化".into());
            }
            (grid, None)
        } else {
            let edited = save_objects::remove_from_project(raw, &grid, ids)?;
            if edited.remaining != kept
                || edited.map != (expected, air)
                || edited.proof.removed != ids.len()
                || edited.proof.restored_sha256 != grid_sha256
                || edited.bytes.len() + edited.proof.removed_bytes != raw.len()
            {
                return Err("保留对象、图层或恢复结果不一致".into());
            }
            (edited.bytes, Some(edited.proof))
        };
        if ctw_structure::quest_log::parse(raw)? != ctw_structure::quest_log::parse(&bytes)? {
            return Err("回退副本的任务表发生变化".into());
        }
        save_tables::check(&bytes, Some(&source.file))?;
        let stock = unchanged(raw, &bytes, false)?;
        let technology = unchanged(raw, &bytes, true)?;
        let mut summary = json!({"format":"ctw-added-room/1","file":source.file,
            "source_sha256":source.sha256,"earlier_sha256":earlier.sha256,
            "source_ms":source.modified_ms,"earlier_ms":earlier.modified_ms,
            "label":basis.label,"template_key":key,"serials":ids,
            "selection":layers,"released_layers":layers.released,"cells":layers.cells.len(),
            "steps":layers.steps,"grid_sha256":grid_sha256,"copy_sha256":digest(&bytes),
            "size":bytes.len(),"inventory":stock,"technology":technology,
            "proof":proof,"retained_unused_ids":missing_ids,
            "ownership_confirmed":false,"same_world_confirmed":false,"can_delete":false});
        // Keep the original joint document and checksum byte-compatible.
        if req.mode != Mode::Joint {
            summary["mode"] = json!(req.mode);
            summary["preserved_objects"] = json!(kept.objects.len());
        }
        let revision = digest(&serde_json::to_vec(&summary).map_err(|e| e.to_string())?);
        Ok(Self {
            summary,
            bytes,
            revision,
            map_document,
            width,
            height,
        })
    }
}

/// Rebuild only from the two retained byte streams. Neither the old slot
/// nor the supplied list of strokes is a source of truth for the new plan.
pub(crate) struct Rebuilt {
    pub(crate) map: Option<Value>,
    pub(crate) objects: Option<Value>,
    pub(crate) origin: Value,
    pub(crate) revision: String,
    pub(crate) bytes: Vec<u8>,
}

pub(crate) fn rebuild(doc: &Value, raw: &[u8], old: &[u8], levels: &Path) -> Result<Rebuilt> {
    let name = doc["file"].as_str().ok_or("缺少存档文件名")?;
    let stamp = doc["source_ms"].as_u64().ok_or("原档时间无效")?;
    if stamp == 0 || stamp > crate::now_ms() || raw.get(4..8) != old.get(4..8) {
        return Err("存档时间或世界编号不一致".into());
    }
    let pair = Header {
        source: super::Selected {
            file: name.into(),
            profile: String::new(),
            slot: String::new(),
            size: raw.len() as u64,
            modified_ms: stamp,
            sha256: digest(raw),
        },
        template_key: doc["template_key"]
            .as_str()
            .ok_or("缺少模板摘要")?
            .to_owned(),
        earlier: super::Earlier {
            backup: false,
            size: old.len() as u64,
            modified_ms: doc["earlier_ms"].as_u64().ok_or("早期存档时间无效")?,
            sha256: digest(old),
        },
    };
    validate_pair(&pair, old)?;
    if doc["source_sha256"] != pair.source.sha256 || doc["earlier_sha256"] != pair.earlier.sha256 {
        return Err("当前或较早存档与清单摘要不一致".into());
    }
    let request = Request {
        pair,
        mode: doc
            .get("mode")
            .map(|v| serde_json::from_value(v.clone()))
            .transpose()
            .map_err(|_| "回退方式无效")?
            .unwrap_or_default(),
        scope: serde_json::from_value(doc["selection"]["scope"].clone())
            .map_err(|_| "新增图层选择无效")?,
        serials: serde_json::from_value(doc["serials"].clone()).map_err(|_| "对象序号无效")?,
        revision: None,
        keep_sources: false,
    };
    let copy = Copy::build(&request, raw, old, levels)?;
    if &copy.summary != doc {
        return Err("清单与两份存档重新核对的范围或内容不一致".into());
    }
    let objects = if request.mode == Mode::Layers {
        None
    } else {
        Some(crate::save_structures::plan::picked_document(
            raw,
            stamp,
            request.serials,
        )?)
    };
    let origin = json!({
        "label":doc["label"], "template_key":doc["template_key"],
        "source_ms":stamp, "earlier_ms":doc["earlier_ms"],
        "earlier_sha256":doc["earlier_sha256"], "object_sha256":objects.as_ref().map(|d| &d["sha256"]),
        "mode":request.mode, "width":copy.width, "height":copy.height,
        "scope":request.scope, "selection":doc["selection"],
        "released_layers":doc["released_layers"], "same_world_confirmed":false,
        "ownership_confirmed":false, "can_delete":false
    });
    Ok(Rebuilt {
        map: copy.map_document,
        objects,
        origin,
        revision: copy.revision,
        bytes: copy.bytes,
    })
}

fn run(roots: &[PathBuf], levels: &Path, body: &[u8], output: Option<&Path>) -> Result<Value> {
    let (request, payload) = packet_parts::<Request>(body)?;
    let h = &request.pair;
    validate_pair(h, payload)?;
    if request.revision.is_some() != output.is_some() || (request.keep_sources && output.is_none())
    {
        return Err("请先核对当前两份文件与勾选范围".into());
    }
    let (raw, old) = h.read(roots, payload)?;
    let copy = Copy::build(&request, &raw, &old, levels)?;
    let mut result = json!({"ok":true,"read_only":true,"live":false,"executed":false,
        "verified_rollback":true,"revision":copy.revision,"summary":copy.summary});
    if let Some(output) = output {
        if request.revision.as_ref() != Some(&copy.revision) {
            return Err("两份存档、模板或所选范围已有变化，请重新核对".into());
        }
        let mut excluded = roots.to_vec();
        excluded.extend(crate::save_backup_root());
        excluded.extend(crate::local_data::file_root());
        let stage = copy_output::stage(&excluded, output, ".added-")?;
        let file = Path::new(&h.source.file);
        let manifest = serde_json::to_vec(&copy.summary).map_err(|e| e.to_string())?;
        copy_output::verified_file(&stage.path().join(MANIFEST), &manifest)?;
        copy_output::verified_file(&stage.path().join(file), &copy.bytes)?;
        let mut paths = vec![file.to_path_buf()];
        if request.keep_sources {
            for (key, data) in [
                (crate::save_project::archive::BASE, raw.as_slice()),
                (EARLIER, old.as_ref()),
            ] {
                let dir = stage.path().join(key);
                std::fs::create_dir(&dir).map_err(|e| format!("无法创建来源副本目录：{e}"))?;
                copy_output::verified_file(&dir.join(file), data)?;
                paths.push(Path::new(key).join(file));
            }
            result["kept_sources"] = json!(true);
        }
        copy_output::check_tree(stage.path(), MANIFEST, &paths)?;
        if copy_output::read_limited(stage.path(), Path::new(MANIFEST), manifest.len())? != manifest
            || copy_output::read_limited(stage.path(), file, copy.bytes.len())? != copy.bytes
        {
            return Err("新增副本或清单未完整写入".into());
        }
        if request.keep_sources
            && (copy_output::read_limited(stage.path(), &paths[1], raw.len())? != raw
                || copy_output::read_limited(stage.path(), &paths[2], old.len())? != old.as_ref())
        {
            return Err("保留的两份存档与本次对照不一致".into());
        }
        h.confirm(roots, &raw, &old)?;
        let dir = copy_output::finish(stage, output, "added")?;
        result["save_path"] = json!(dir.join(file));
        result["plan_path"] = json!(dir.join(MANIFEST));
    } else {
        h.confirm(roots, &raw, &old)?;
    }
    Ok(result)
}

fn dispatch(request: tauri::ipc::Request<'_>, export: bool) -> Result<Value> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("需要两份存档对照及明确的手选序号".into());
    };
    let levels = crate::local_data::file_root()
        .ok_or("未找到本机模板目录")?
        .join("Levels");
    let output = export
        .then(|| reports::output_dir("added_room_copies"))
        .transpose()?;
    run(&crate::save_roots(), &levels, bytes, output.as_deref())
}

#[tauri::command(async)]
pub(crate) fn preview_added_room_copy(request: tauri::ipc::Request<'_>) -> Result<Value> {
    dispatch(request, false)
}

#[tauri::command(async)]
pub(crate) fn export_added_room_copy(request: tauri::ipc::Request<'_>) -> Result<Value> {
    dispatch(request, true)
}
