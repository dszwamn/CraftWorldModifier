//! Inspect an explicitly selected saved level portal. Only the confirmed
//! six-flag pattern can be exported, always in an independent directory.
use super::{backup_path, checked_bytes, digest, Result};
use crate::{copy_output, save_map::Selected};
use ctw_structure::save_objects::gates::{self, Gate};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};
#[cfg(test)]
mod tests;

fn catalog(root: &Path, gate: &Gate) -> Result<String> {
    let file = match gate.id.as_str() {
        "portal" => "items.xml",
        "primal_portal" => "items_16.xml",
        _ => return Err("不是结构传送门".into()),
    };
    let raw = copy_output::read_limited(&root.join("data"), Path::new(file), 8 * 1024 * 1024)?;
    let xml = std::str::from_utf8(&raw).map_err(|_| "部件目录编码异常")?;
    let doc = roxmltree::Document::parse(xml).map_err(|_| "部件目录格式异常")?;
    let mut items = doc
        .descendants()
        .filter(|n| n.has_tag_name("item") && n.attribute("name") == Some(gate.id.as_str()));
    let item = items.next().ok_or("缺少传送门目录项")?;
    let mut blocks = item.children().filter(|n| n.has_tag_name("parts"));
    let parts = blocks.next().ok_or("缺少部件目录")?;
    if items.next().is_some()
        || blocks.next().is_some()
        || parts.attribute("complete") != Some("gate")
        || !item
            .attribute("properties")
            .unwrap_or("")
            .split(',')
            .any(|s| s == "level_portal")
    {
        return Err("传送门定义重复或完成条件无法核对".into());
    }
    let resources = parts
        .children()
        .filter(|n| n.is_element())
        .collect::<Vec<_>>();
    if resources.len() != 5
        || resources
            .iter()
            .zip(&gate.parts)
            .enumerate()
            .any(|(i, (n, p))| {
                !n.has_tag_name("part")
                    || n.attribute("name") != Some(format!("block{}", i + 1).as_str())
                    || n.attribute("resource") != Some(p.id.as_str())
            })
    {
        return Err("五个部件与本机目录不一致".into());
    }
    Ok(digest(&raw))
}

fn backup(path: &Path, raw: &[u8], gate: &Gate) -> Result<Value> {
    let path = backup_path(path)?;
    let meta = fs::symlink_metadata(&path).map_err(|_| "无同名备份")?;
    let stamp = crate::file_modified_ms(&meta);
    let old = checked_bytes(&path, meta.len(), stamp)?;
    if old.get(..8) != raw.get(..8) {
        return Err("备份格式不同".into());
    }
    let list = gates::inspect(&old)?;
    let mut counterparts = list
        .iter()
        .filter(|p| p.id == gate.id && p.col == gate.col && p.row == gate.row);
    let other = counterparts.next().ok_or("备份同格未找到同类门")?;
    if counterparts.next().is_some()
        || other
            .parts
            .iter()
            .zip(&gate.parts)
            .any(|(a, b)| a.code != b.code || a.id != b.id)
    {
        return Err("备份同类门不唯一或部件不匹配".into());
    }
    Ok(json!({"ok":true,"gate":other,"sha256":digest(&old),"same_instance":null}))
}

struct Review {
    result: Value,
    bytes: Option<Vec<u8>>,
    doc: Value,
    raw: Vec<u8>,
}

pub(crate) fn project_bytes(raw: &[u8], serial: u32) -> Result<(Vec<u8>, Gate)> {
    gates::project(raw, serial).map_err(str::to_owned)
}
fn build(roots: &[PathBuf], root: Option<&Path>, source: &Selected, serial: u32) -> Result<Review> {
    let raw = source.read(roots)?;
    let all = gates::inspect(&raw)?;
    let gate = all
        .iter()
        .find(|g| g.serial == serial)
        .ok_or("该记录不是所选存档的结构传送门")?;
    let unique = all
        .iter()
        .filter(|o| o.id == gate.id && o.col == gate.col && o.row == gate.row)
        .count()
        == 1;
    let xml = root
        .ok_or_else(|| "请先选择本机游戏目录".to_string())
        .and_then(|r| catalog(r, gate));
    let old = if unique {
        backup(&source.path(roots)?, &raw, gate)
    } else {
        Err("同格有多个同类门，不能配对".into())
    };
    let inventory = crate::save_table(&raw, false).ok();
    let stock = gate
        .parts
        .iter()
        .map(|p| {
            let mut entries = inventory
                .as_ref()?
                .iter()
                .filter(|r| r.id.eq_ignore_ascii_case(&p.id));
            let n = entries.next()?.value;
            (entries.next().is_none() && n >= 0).then_some(n)
        })
        .collect::<Vec<_>>();
    let done = gate.parts.iter().filter(|p| p.present).count();
    let reason = if let Err(e) = &xml {
        Some(e.as_str())
    } else if !unique {
        Some("同格有多个同类门，不生成副本")
    } else if done == 5 {
        Some("五个部件标记均已置位，无需补齐")
    } else if !gate.can_project {
        Some("缺少同格式、相同附属状态的完整样本，只显示已核对的部件")
    } else {
        None
    };
    let mut bytes = None;
    let mut doc = Value::Null;
    let mut revision = None;
    if reason.is_none() {
        let (copy, after) = gates::project(&raw, serial)?;
        if inventory.is_none()
            || crate::save_table(&copy, false)?
                .iter()
                .map(|r| (&r.id, r.value, r.payload))
                .ne(inventory
                    .as_ref()
                    .unwrap()
                    .iter()
                    .map(|r| (&r.id, r.value, r.payload)))
        {
            return Err("库存无法完整核对，不生成副本".into());
        }
        doc = json!({"format":"ctw-gate-copy/1","file":source.file,"source_sha256":source.sha256,
            "copy_sha256":digest(&copy),"catalog_sha256":xml.as_ref().ok(),"gate":gate,"after":after,
            "changed_bytes":6,"verified_rollback":true,"game_verified":false,"inventory_changed":false});
        revision = Some(digest(
            &serde_json::to_vec(&(source, &doc)).map_err(|e| e.to_string())?,
        ));
        bytes = Some(copy);
    }
    let result = json!({"ok":true,"read_only":true,"live":false,"source_sha256":source.sha256,"gate":gate,
        "installed":done,"catalog":xml.is_ok(),"inventory":stock,"reason":reason,"game_active":null,
        "project":doc,"revision":revision,"backup":old.unwrap_or_else(|error|json!({"ok":false,"error":error}))});
    Ok(Review {
        result,
        bytes,
        raw,
        doc,
    })
}

fn export(
    roots: &[PathBuf],
    root: &Path,
    output: &Path,
    source: &Selected,
    serial: u32,
    revision: &str,
    retain: bool,
) -> Result<Value> {
    let review = build(roots, Some(root), source, serial)?;
    let copy = review.bytes.ok_or("仅支持部件对照")?;
    if review.result["revision"] != revision {
        return Err("原档、目录或目标已变化，请重新核对".into());
    }
    let mut protected = roots.to_vec();
    protected.push(root.to_path_buf());
    let tmp = copy_output::stage(&protected, output, ".portal-")?;
    let manifest = "gate-project.json";
    copy_output::verified_file(
        &tmp.path().join(manifest),
        &serde_json::to_vec_pretty(&review.doc).map_err(|e| e.to_string())?,
    )?;
    copy_output::verified_file(&tmp.path().join(&source.file), &copy)?;
    if retain {
        let dir = tmp.path().join("original");
        fs::create_dir(&dir).map_err(|e| e.to_string())?;
        copy_output::verified_file(&dir.join(&source.file), &review.raw)?;
    }
    let gate = gates::inspect(&review.raw)?
        .into_iter()
        .find(|g| g.serial == serial)
        .ok_or("主门已变化")?;
    if catalog(root, &gate)?
        != review.doc["catalog_sha256"]
            .as_str()
            .ok_or("缺少目录摘要")?
        || source.read(roots)? != review.raw
    {
        return Err("导出期间来源已变化".into());
    }
    let dir = copy_output::finish(tmp, output, "gate")?;
    Ok(
        json!({"ok":true,"read_only":true,"live":false,"source_sha256":source.sha256,"copy_sha256":digest(&copy),
        "revision":revision,"verified_rollback":true,"save_path":dir.join(&source.file),"project_path":dir.join(manifest),
        "original_path":retain.then(||dir.join("original").join(&source.file))}),
    )
}

fn fail(error: String) -> Value {
    json!({"ok":false,"read_only":true,"live":false,"error":error})
}
#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn review_saved_gate(source: Selected, serial: u32) -> Value {
    build(
        &crate::save_roots(),
        crate::local_data::file_root().as_deref(),
        &source,
        serial,
    )
    .map(|r| r.result)
    .unwrap_or_else(fail)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn export_saved_gate_copy(
    source: Selected,
    serial: u32,
    revision: String,
    keep_original: bool,
) -> Value {
    (|| {
        let root = crate::local_data::file_root().ok_or("找不到游戏目录")?;
        export(
            &crate::save_roots(),
            &root,
            &crate::reports::output_dir("gate_copies")?,
            &source,
            serial,
            &revision,
            keep_original,
        )
    })()
    .unwrap_or_else(fail)
}
