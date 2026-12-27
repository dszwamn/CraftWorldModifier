//! Reproduce the exact additions at each recorded boundary. A matching
//! recipe proves how the copy was made, never ownership in a live world.
use super::{checked_file, listed, placement, Groups, Request, Result, Scope, Stroke};
use crate::save_snapshots::digest;
use ctw_structure::grid_edit::{self, Draft};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlacementSource {
    pub start: usize,
    pub file: String,
    pub template_sha256: String,
    pub left: usize,
    pub top: usize,
    pub scope: Scope,
    pub variant: Option<usize>,
}

pub(in crate::map_copy) fn replay(
    bytes: Vec<u8>,
    steps: &[Stroke],
    groups: &Groups,
    origins: &[PlacementSource],
) -> Result<(Draft, Vec<Value>)> {
    if origins.is_empty() {
        return Ok((
            grid_edit::prepare_batches(bytes, steps, groups)?,
            Vec::new(),
        ));
    }
    // Old groups may have no origin. Do not infer one from nearby cells.
    if origins.len() > groups.fills.len()
        || origins.len() > 128
        || origins.windows(2).any(|w| w[0].start >= w[1].start)
        || origins.iter().any(|o| {
            !groups.fills.iter().any(|g| g.start == o.start)
                || o.template_sha256.len() != 64
                || !o.template_sha256.bytes().all(|b| b.is_ascii_hexdigit())
        })
    {
        return Err("模板来源缺少对应分组、顺序错误或摘要无效".into());
    }
    let levels = crate::local_data::file_root()
        .ok_or("请在设置中确认游戏目录，才能复核放置模板")?
        .join("Levels");
    let catalog = crate::get_structure_catalog();
    let mut verified = Vec::with_capacity(origins.len());
    let mut cached = None;
    let draft = grid_edit::prepare_inspected(bytes, steps, groups, |grid, table, group| {
        let Some(origin) = origins
            .get(verified.len())
            .filter(|o| o.start == group.start)
        else {
            return Ok(());
        };
        let row = listed(&catalog, &origin.file).map_err(|_| "放置来源不在结构目录中")?;
        // A bounded one-file cache avoids repeatedly parsing a template
        // during a row of identical placements, never across reviews.
        if !matches!(&cached, Some((name, _, _, _)) if *name == origin.file.as_str()) {
            let (tpl, raw) = checked_file(&levels, row).ok_or("本机放置模板不可读或与目录不符")?;
            let sha = digest(&raw);
            cached = Some((origin.file.as_str(), tpl, raw, sha));
        }
        let (_, tpl, raw, sha) = cached.as_ref().ok_or("缺少放置模板")?;
        if *sha != origin.template_sha256 {
            return Err("放置模板摘要已变，请核对本机模板版本");
        }
        let request = Request {
            left: origin.left,
            top: origin.top,
            nearest: false,
            scope: origin.scope,
            variant: origin.variant,
        };
        let plan = placement::plan_in_world(grid, table, tpl, raw, request)
            .map_err(|_| "放置模板在该步的落点、组合或图层无法复现")?;
        if plan.steps != steps[group.start..group.start + group.count] {
            return Err("放置区段与模板在该步的实际新增图层不符");
        }
        verified.push(json!({
            "source":origin, "name":row["name"], "area":plan.area,
            "added_front":plan.added_front, "added_inner":plan.added_inner,
            "unchanged":plan.unchanged
        }));
        Ok(())
    })?;
    if verified.len() != origins.len() {
        return Err("存在未复核的模板来源".into());
    }
    Ok((draft, verified))
}
