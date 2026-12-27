//! Portable selection on the exact fixed-record sequence of one disk image.
//! No file paths, record bytes, serials, markers or runtime handles leave here.
//! The later-world review is by count and position, never by row ordinal.
use super::generation::{Selected, Selection};
use super::{digest, save_objects, Result};
use crate::reports;
use ctw_structure::object_plan::{project_records, Action, Anchor, Projection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

pub(crate) mod copy;

pub(crate) const FORMAT: &str = "ctw-save-object-plan/1";
const LIMIT: usize = 16 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Plan {
    format: String,
    read_only: bool,
    executed: bool,
    pub(crate) source_sha256: String,
    pub(crate) captured_ms: u64,
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) outside: usize,
    moving: usize,
    pub(crate) before: Vec<Anchor>,
    selected: Vec<usize>,
    pub(crate) projection: Projection,
    pub(crate) sha256: String,
}

impl Plan {
    // The digest covers the typed document with the checksum field blank.
    fn checksum(&mut self) -> Result<String> {
        let old = std::mem::take(&mut self.sha256);
        let encoded = serde_json::to_vec(&*self);
        self.sha256 = old;
        Ok(digest(&encoded.map_err(|e| e.to_string())?))
    }

    pub(crate) fn parse(text: &str) -> Result<Self> {
        if text.len() > LIMIT {
            return Err("对象方案超过 16 MB".into());
        }
        let mut p: Self =
            serde_json::from_str(text).map_err(|_| "需要存档对象页导出的方案原文件")?;
        if p.format != FORMAT
            || !p.read_only
            || p.executed
            || p.captured_ms == 0
            || p.source_sha256.len() != 64
            || !p
                .source_sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            || p.before
                .len()
                .saturating_add(p.outside)
                .saturating_add(p.moving)
                > 20000
            || p.projection
                .expected
                .len()
                .saturating_add(p.outside)
                .saturating_add(p.moving)
                > 20000
            || p.before
                .iter()
                .any(|o| save_objects::Object::moving_type(&o.id))
            || p.checksum()? != p.sha256
        {
            return Err("存档对象方案的来源、范围或摘要不一致".into());
        }
        let recomputed = project_records(
            p.width,
            p.height,
            &p.before,
            &p.selected,
            p.projection.action,
        )?;
        if recomputed != p.projection {
            return Err("存档对象方案的勾选、保留记录或落点与重算结果不一致".into());
        }
        Ok(p)
    }

    fn receipt(&self, serials: &[u32]) -> Value {
        json!({"ok":true,"format":FORMAT,"live":false,"read_only":true,"executed":false,
            "can_delete":false,"ownership_confirmed":false,"source_sha256":self.source_sha256,
            "captured_ms":self.captured_ms,"sha256":self.sha256,"moving":self.moving,"outside":self.outside,
            "fixed":self.before.len(),"serials":serials,"action":self.projection.action,
            "source":self.projection.source,"targets":self.projection.copies})
    }
}

// Both exporting and reading a plan re-run the underlying record proof. The
// proof enforces occupancy by moving records as well as fixed anchors.
fn build(raw: &[u8], stamp: u64, selection: Selection) -> Result<(Plan, Vec<u32>)> {
    let (map, table) = save_objects::decode(raw)?;
    let (serials, action) = match selection {
        Selection::Picked { serials } => (serials, Action::Remove),
        Selection::Copy { serials, left, top } => (serials, Action::Copy { left, top }),
        Selection::Matched { .. } => return Err("只能保存手动勾选的对象，不能导出整座房间".into()),
    };
    if !(1..=512).contains(&serials.len()) {
        return Err("请选择 1 至 512 条记录".into());
    }
    let wanted = serials.iter().copied().collect::<BTreeSet<_>>();
    let mut selected = vec![];
    let mut ordered = vec![];
    let mut before = vec![];
    for o in &table.objects {
        if let Some(a) = o.anchor() {
            if wanted.contains(&o.serial) {
                selected.push(before.len());
                ordered.push(o.serial);
            }
            before.push(a);
        }
    }
    if ordered.len() != serials.len() {
        return Err("选择中有重复、缺失、移动或图外记录".into());
    }
    let projection = project_records(map.width, map.height, &before, &selected, action)?;
    let proof = match action {
        Action::Remove => save_objects::rehearse(raw, &ordered)?,
        Action::Copy { left, top } => {
            let copy = save_objects::rehearse_copy(raw, &ordered, left, top)?;
            if !copy.restored || copy.targets != projection.copies {
                return Err("复制对象的落点与演练结果不同".into());
            }
            copy.selection
        }
    };
    if proof.table_sha256 != proof.restored_sha256
        || proof
            .selected
            .iter()
            .filter_map(save_objects::Object::anchor)
            .ne(projection.source.iter().cloned())
        || proof
            .selected
            .iter()
            .map(|o| o.serial)
            .ne(ordered.iter().copied())
    {
        return Err("对象表的勾选顺序或还原结果不一致".into());
    }
    let mut plan = Plan {
        format: FORMAT.into(),
        read_only: true,
        executed: false,
        source_sha256: digest(raw),
        captured_ms: stamp,
        width: map.width,
        height: map.height,
        moving: table.objects.iter().filter(|o| o.moving()).count(),
        outside: table.objects.iter().filter(|o| !o.on_map).count(),
        before,
        selected,
        projection,
        sha256: String::new(),
    };
    plan.sha256 = plan.checksum()?;
    Ok((plan, ordered))
}

fn save(
    roots: &[PathBuf],
    source: &Selected,
    selection: Selection,
    output: &Path,
) -> Result<Value> {
    let raw = source.read(roots)?;
    let (plan, serials) = build(&raw, source.modified_ms, selection)?;
    let text = serde_json::to_string(&plan).map_err(|e| e.to_string())?;
    if Plan::parse(&text)? != plan || source.read(roots)? != raw {
        return Err("核对期间存档或方案变化，未保存".into());
    }
    let path = reports::publish_compact_json(output, "save-object-plan", &plan)?;
    let stored = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    if stored != text || Plan::parse(&stored)? != plan {
        return Err("对象方案落盘后回读不一致，请勿使用".into());
    }
    let mut receipt = plan.receipt(&serials);
    receipt["path"] = json!(path);
    Ok(receipt)
}

fn restore(roots: &[PathBuf], source: &Selected, document: &str) -> Result<Value> {
    let plan = Plan::parse(document)?;
    if plan.source_sha256 != source.sha256 {
        return Err("原存档内容已变化或文件不同，保留当前勾选".into());
    }
    let raw = source.read(roots)?;
    let ordered = match_source(&raw, &plan)?;
    if source.read(roots)? != raw {
        return Err("方案与当前存档中的逐条记录不一致，保留当前勾选".into());
    }
    Ok(plan.receipt(&ordered))
}

pub(crate) fn picked_document(raw: &[u8], stamp: u64, serials: Vec<u32>) -> Result<Value> {
    let (plan, _) = build(raw, stamp, Selection::Picked { serials })?;
    Ok(json!(plan))
}

pub(crate) fn removal_serials(raw: &[u8], doc: &Value) -> Result<Vec<u32>> {
    let plan = Plan::parse(&doc.to_string())?;
    if plan.projection.action != Action::Remove {
        return Err("复制方案仅支持演练，不能作为取出对象的清单".into());
    }
    match_source(raw, &plan)
}

#[cfg(test)]
pub(crate) fn sample_removal(raw: &[u8]) -> Result<Value> {
    let (_, obs) = save_objects::decode(raw)?;
    let ids = obs
        .objects
        .iter()
        .filter(|o| o.anchor().is_some())
        .map(|o| o.serial)
        .take(512)
        .collect::<Vec<_>>();
    let veto = save_objects::removal_protection(raw, &ids)?;
    let serials = ids
        .into_iter()
        .filter(|n| !veto.contains_key(n))
        .take(2)
        .collect();
    picked_document(raw, 12345, serials)
}

fn match_source(raw: &[u8], plan: &Plan) -> Result<Vec<u32>> {
    let (_, table) = save_objects::decode(raw)?;
    let fixed: Vec<_> = table
        .objects
        .iter()
        .filter(|o| o.on_map && !o.moving())
        .collect();
    let serials = plan
        .selected
        .iter()
        .map(|&i| fixed.get(i).map(|o| o.serial).ok_or("方案中的记录已不存在"))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let selection = match plan.projection.action {
        Action::Remove => Selection::Picked { serials },
        Action::Copy { left, top } => Selection::Copy { serials, left, top },
    };
    let (expected, ordered) = build(raw, plan.captured_ms, selection)?;
    if &expected != plan {
        return Err("方案与当前存档中的逐条记录不一致，保留当前勾选".into());
    }
    Ok(ordered)
}

#[tauri::command(async)]
pub(crate) fn export_save_object_plan(source: Selected, selection: Selection) -> Result<Value> {
    save(
        &crate::save_roots(),
        &source,
        selection,
        &reports::output_dir("reports")?,
    )
}

#[tauri::command(async)]
pub(crate) fn read_save_object_plan(source: Selected, document: String) -> Result<Value> {
    restore(&crate::save_roots(), &source, &document)
}

#[cfg(test)]
pub(crate) mod tests;
