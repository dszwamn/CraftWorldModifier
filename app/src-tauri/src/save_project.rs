//! Combine separately reviewed map, inventory, resident and technology edits against
//! one exact source. No part of this operation publishes to a save slot.
use crate::{
    copy_output,
    inventory_copy::{self, Source},
    map_copy,
    save_snapshots::digest,
    save_table, SaveRecord,
};
use ctw_structure::{quest_log, save_map};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, String>;
pub(crate) mod archive;
pub(crate) mod basics;
pub(crate) mod follow_up;
mod objects;
pub(crate) mod order;
mod residents;
pub(crate) mod room;
const FORMAT: &str = "ctw-save-project/1";
const MAX_PLAN: usize = 8 * 1024 * 1024;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct Change {
    id: String,
    before: i64,
    progress: f32,
    after: i64,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct Plan {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    basics: Vec<basics::Edit>,
    technology: Vec<Change>,
    map: Option<Value>,
    inventory: Option<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) residents: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    objects: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gate: Option<Value>,
}

pub(super) fn coherent(state: i64, progress: f32) -> bool {
    match state {
        0 => progress == 0.0,
        1 => (0.0..1.0).contains(&progress),
        2 => progress == 1.0,
        _ => false,
    }
}

/// A node's progress and state form one value. Both the single-file
/// preview and the combined copy use this transition and verify it in place.
pub(super) fn transition(
    bytes: &mut [u8],
    pos: usize,
    before: i64,
    after: i64,
) -> Result<(f32, f32)> {
    let fields = bytes
        .get_mut(pos..)
        .and_then(|b| b.get_mut(..8))
        .ok_or("科技记录不完整")?;
    let previous = f32::from_le_bytes(fields[..4].try_into().unwrap());
    let state = u32::from_le_bytes(fields[4..].try_into().unwrap());
    if i64::from(state) != before || !coherent(before, previous) || !(0..=2).contains(&after) {
        return Err("科技状态与进度不一致，未生成候选".into());
    }
    if before == after {
        return Err("科技状态未改变，原进度已保留".into());
    }
    let next = if after == 2 { 1.0f32 } else { 0.0f32 };
    fields[..4].copy_from_slice(&next.to_le_bytes());
    fields[4..].copy_from_slice(&(after as u32).to_le_bytes());
    Ok((previous, next))
}

fn indexed(rows: &[SaveRecord]) -> Result<BTreeMap<String, &SaveRecord>> {
    let mut out = BTreeMap::new();
    for row in rows {
        if out.insert(row.id.to_ascii_lowercase(), row).is_some() {
            return Err(format!("科技标识重复：{}", row.id));
        }
    }
    Ok(out)
}

// A change requests a new state. It never overwrites progress of a node
// already in that state. Re-opening a completed node explicitly resets it.
fn technology(bytes: &[u8], rows: &[SaveRecord], changes: &[Change]) -> Result<Vec<u8>> {
    let entries = indexed(rows)?;
    let mut seen = BTreeSet::new();
    let mut candidate = bytes.to_vec();
    for edit in changes {
        let row = entries
            .get(&edit.id.to_ascii_lowercase())
            .ok_or("存档中没有所选科技")?;
        if row.id != edit.id
            || !seen.insert(row.payload)
            || edit.before != row.value
            || edit.progress.to_bits() != row.progress.to_bits()
        {
            return Err(format!(
                "{} 科技的标识、进度或状态不一致，请重新选择",
                row.id
            ));
        }
        let (original, _) = transition(&mut candidate, row.payload, edit.before, edit.after)?;
        if original.to_bits() != edit.progress.to_bits() {
            return Err(format!("{} 科技原始进度已变化", row.id));
        }
    }
    Ok(candidate)
}

fn same_table(a: &[SaveRecord], b: &[SaveRecord], people: &residents::Batch) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            a.id == b.id
                && people.position(a.payload) == Some(b.payload)
                && a.value == b.value
                && a.progress.to_bits() == b.progress.to_bits()
        })
}

struct Merge<'a> {
    original: &'a [u8],
    bytes: Vec<u8>,
    seen: Vec<bool>,
    changed: usize,
}
impl<'a> Merge<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            original: bytes,
            bytes: bytes.to_vec(),
            seen: vec![false; bytes.len()],
            changed: 0,
        }
    }
    fn add(&mut self, part: &[u8]) -> Result<()> {
        if part.len() != self.bytes.len() {
            return Err("副本长度发生变化，无法合并".into());
        }
        for (i, (&from, &to)) in self.original.iter().zip(part).enumerate() {
            if from == to {
                continue;
            }
            if std::mem::replace(&mut self.seen[i], true) {
                return Err("两份副本涉及相同位置，已停止合并".into());
            }
            self.bytes[i] = to;
            self.changed += 1;
        }
        Ok(())
    }
    fn verify(&self) -> Result<()> {
        let mut rollback = self.bytes.clone();
        for (i, &changed) in self.seen.iter().enumerate() {
            if changed {
                rollback[i] = self.original[i];
            }
        }
        if self.changed == 0 || self.original != rollback {
            return Err("未检测到有效变更或无法回退到原文件".into());
        }
        Ok(())
    }
}

struct Review {
    basics: basics::Verified,
    bytes: Vec<u8>,
    project: Value,
    revision: String,
    people: residents::Batch,
    objects: Option<objects::Checked>,
    verified_room: Option<Value>,
}
impl Review {
    fn build(source: &Source, original: &[u8], plan: Plan) -> Result<Self> {
        if plan.technology.len() > 2048
            || serde_json::to_vec(&plan).map_err(|e| e.to_string())?.len() > MAX_PLAN
        {
            return Err("清单过大或科技节点超过 2048 项".into());
        }
        if plan.basics.is_empty()
            && plan.technology.is_empty()
            && plan.inventory.is_none()
            && plan.map.is_none()
            && plan.residents.is_empty()
            && plan.objects.is_none()
            && plan.gate.is_none()
        {
            return Err("请先更改科技状态或导入副本清单".into());
        }
        if plan.gate.is_some()
            && (!plan.basics.is_empty()
                || !plan.technology.is_empty()
                || plan.inventory.is_some()
                || plan.map.is_some()
                || !plan.residents.is_empty()
                || plan.objects.is_some())
        {
            return Err("传送门部件副本不能与其他整合方案混用".into());
        }
        if digest(original) != source.sha256() {
            return Err("来源已发生变化".into());
        }
        let mut merged = Merge::new(original);
        let gate_after = if let Some(doc) = &plan.gate {
            let serial = doc["gate"]["serial"]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or("传送门副本缺少记录序号")?;
            let (copy, after) = crate::save_structures::gate::project_bytes(original, serial)?;
            merged.add(&copy)?;
            Some(after)
        } else {
            None
        };
        let old = save_table(original, true)?;
        let tech_copy = technology(original, &old, &plan.technology)?;
        let targets = save_table(&tech_copy, true)?;
        if old.len() != targets.len() {
            return Err("科技副本节点数不符".into());
        }
        let changed = plan
            .technology
            .iter()
            .map(|c| (c.id.as_str(), c))
            .collect::<BTreeMap<_, _>>();
        for (a, b) in old.iter().zip(&targets) {
            let (state, progress) = if let Some(c) = changed.get(a.id.as_str()) {
                (c.after, if c.after == 2 { 1.0f32 } else { 0.0f32 })
            } else {
                (a.value, a.progress)
            };
            if a.id != b.id
                || a.payload != b.payload
                || state != b.value
                || progress.to_bits() != b.progress.to_bits()
            {
                return Err("科技目标回读不符".into());
            }
        }
        merged.add(&tech_copy)?;
        let people = residents::Batch::prepare(original, source, &plan)?;
        let mut inventory = if let Some(doc) = &plan.inventory {
            let part = inventory_copy::recover_project(original, source, doc)?;
            merged.add(&part)?;
            save_table(&part, false)?
        } else {
            save_table(original, false)?
        };
        if !people.stock.is_empty() {
            let part = inventory_copy::balanced_copy(original, source, &people.stock)?;
            merged.add(&part)?;
            for entry in &people.stock {
                let row = inventory
                    .iter_mut()
                    .find(|r| r.id.eq_ignore_ascii_case(&entry.id))
                    .filter(|r| r.value == entry.before)
                    .ok_or("换装和库存清单涉及同一物品或库存已变化")?;
                row.value = entry.after;
            }
        }
        let read_grid = |bytes: &[u8]| {
            if plan
                .map
                .as_ref()
                .is_some_and(|doc| doc.get("retained_unused_ids").is_some())
            {
                save_map::decode_copy_environment(original, bytes)
            } else {
                save_map::decode_environment(bytes)
            }
        };
        let mut verified_room = None;
        let map = if let Some(doc) = &plan.map {
            let part = if doc.get("picked_room").is_some() {
                room::recover(original, source, doc, plan.objects.as_ref())?
            } else {
                let (bytes, room) =
                    map_copy::recover_with_room(original, source.file(), source.sha256(), doc)?;
                verified_room = room;
                bytes
            };
            merged.add(&part)?;
            read_grid(&part)?
        } else {
            save_map::decode_environment(original)?
        };
        // Verify the already reversible fixed-width merge and any roster edits.
        // An object-only project has no preceding changes to reverse.
        if merged.changed > 0
            || !plan.residents.is_empty()
            || (plan.objects.is_none() && plan.basics.is_empty())
        {
            people.apply(&mut merged)?;
        }
        if merged.bytes.len() > 64 * 1024 * 1024 {
            return Err("整合副本超过 64 MB".into());
        }
        let projected = people.grid(original, &merged.bytes)?;
        if !same_table(&inventory, &save_table(&merged.bytes, false)?, &people)
            || !same_table(&targets, &save_table(&merged.bytes, true)?, &people)
            || read_grid(&projected)? != map
            || crate::save_tables::secondary(original)
                && save_map::decode_copy_environment(original, &projected)? != map
        {
            return Err("合并后地图、库存或科技与独立预览不符".into());
        }
        let quests = quest_log::parse(original).map_err(|_| "原存档的任务表无法完整核对")?;
        if quest_log::parse(&merged.bytes)? != quests {
            return Err("任务表发生意外变化".into());
        }
        let objects = plan
            .objects
            .as_ref()
            .map(|doc| objects::Checked::apply(doc, &mut merged, &map))
            .transpose()?;
        let basics = basics::Verified::combine(&mut merged, source, &plan.basics)?;
        let mut project = json!({"format":FORMAT,"source_sha256":source.sha256(),"file":source.file(),
            "copy_sha256":digest(&merged.bytes),"plan":plan,"changed_bytes":merged.changed,
            "total_technology":targets.len(),"total_inventory":inventory.len(),
            "quests":quests.records.len(),"tiles":map.0.tiles.len()});
        if !plan.residents.is_empty() {
            project["resident_stock"] = json!(&people.stock);
        }
        if let Some(checked) = &objects {
            project["object_removal"] = checked.info();
        }
        if let Some(after) = gate_after {
            project["gate"] = json!(after);
        }
        if objects.is_some()
            || plan
                .residents
                .iter()
                .any(|d| d["format"] == "ctw-resident-copy/3")
        {
            project["length_delta"] = json!(merged.bytes.len() as i64 - original.len() as i64);
        }
        if serde_json::to_vec(&project)
            .map_err(|e| e.to_string())?
            .len()
            > MAX_PLAN
        {
            return Err("完整清单超过 8 MB".into());
        }
        let mut browser;
        let comparable = if plan.residents.is_empty() {
            &project
        } else {
            browser = project.clone();
            residents::web_numbers(&mut browser["plan"]);
            &browser
        };
        let revision =
            digest(&serde_json::to_vec(&(source, comparable)).map_err(|e| e.to_string())?);
        Ok(Self {
            basics,
            bytes: merged.bytes,
            project,
            revision,
            people,
            objects,
            verified_room,
        })
    }
    fn run(roots: &[PathBuf], source: &Source, plan: Plan) -> Result<Self> {
        basics::check_cycle(&plan.basics)?;
        Self::build(source, &source.read(roots)?, plan)
    }
    fn import(roots: &[PathBuf], source: &Source, doc: &str) -> Result<Self> {
        if doc.len() > MAX_PLAN {
            return Err("整合清单超过 8 MB".into());
        }
        let saved: Value = serde_json::from_str(doc).map_err(|_| "整合清单不是有效 JSON")?;
        if saved["format"] != FORMAT
            || saved["source_sha256"] != source.sha256()
            || saved["file"] != source.file()
        {
            return Err("整合清单格式或原文件不一致".into());
        }
        let plan = serde_json::from_value(saved["plan"].clone()).map_err(|_| "清单内容无效")?;
        let checked = Self::run(roots, source, plan)?;
        if checked.project != saved {
            return Err("整合清单与重算的科技、地图、库存、居民或对象结果不一致".into());
        }
        Ok(checked)
    }
    fn info(&self) -> Value {
        let mut info = json!({"ok":true,"read_only":true,"verified_rollback":true,
               "revision":self.revision,"project":self.project});
        if self.project.get("resident_stock").is_some() {
            info["resident_labels"] = self.people.labels();
        }
        info
    }
}

fn publish(
    roots: &[PathBuf],
    source: &Source,
    plan: Plan,
    revision: &str,
    output: &Path,
    keep_original: bool,
) -> Result<Value> {
    basics::check_cycle(&plan.basics)?;
    let original = source.read(roots)?;
    let review = Review::build(source, &original, plan)?;
    if revision != review.revision {
        return Err("副本内容与上次预览不一致".into());
    }
    let temp = copy_output::stage(roots, output, ".project-")?;
    let doc = serde_json::to_vec(&review.project).map_err(|e| e.to_string())?;
    copy_output::verified_file(&temp.path().join(archive::MANIFEST), &doc)?;
    copy_output::verified_file(&temp.path().join(source.file()), &review.bytes)?;
    if keep_original {
        let dir = temp.path().join(archive::BASE);
        std::fs::create_dir(&dir).map_err(|e| format!("无法创建原档目录：{e}"))?;
        copy_output::verified_file(&dir.join(source.file()), &original)?;
    }
    if source.read(roots)? != original {
        return Err("导出期间原档发生变化，已取消本次导出".into());
    }
    let folder = copy_output::finish(temp, output, "project")?;
    let mut out = review.info();
    out["save_path"] = json!(folder.join(source.file()));
    out["project_path"] = json!(folder.join(archive::MANIFEST));
    if keep_original {
        out["original_path"] = json!(folder.join(archive::BASE).join(source.file()));
    }
    Ok(out)
}

fn failure(error: String) -> Value {
    json!({"ok":false,"read_only":true,"error":error})
}
#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn preview_save_project(
    source: Source,
    plan: Option<Plan>,
    document: Option<String>,
) -> Value {
    let roots = crate::save_roots();
    match (plan, document) {
        (Some(p), None) => Review::run(&roots, &source, p),
        (None, Some(raw)) => Review::import(&roots, &source, &raw),
        _ => Err("请选择一份整合清单或一组变更".into()),
    }
    .map(|v| v.info())
    .unwrap_or_else(failure)
}
#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn export_save_project(
    source: Source,
    plan: Plan,
    revision: String,
    keep_original: Option<bool>,
) -> Value {
    crate::reports::output_dir("save_projects")
        .and_then(|output| {
            publish(
                &crate::save_roots(),
                &source,
                plan,
                &revision,
                &output,
                keep_original.unwrap_or(false),
            )
        })
        .unwrap_or_else(failure)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    fn row() -> SaveRecord {
        SaveRecord {
            id: "craft".into(),
            value: 1,
            progress: 0.5,
            payload: 4,
        }
    }
    fn selected(r: &SaveRecord) -> Change {
        Change {
            id: r.id.clone(),
            before: r.value,
            progress: r.progress,
            after: if r.value == 2 { 0 } else { 2 },
        }
    }
    #[test]
    fn technology_preserves_nonselected_bytes_and_requires_an_exact_original() {
        let mut bytes = vec![0xc5; 40];
        bytes[4..8].copy_from_slice(&0.5f32.to_le_bytes());
        bytes[8..12].copy_from_slice(&1i32.to_le_bytes());
        let edit = selected(&row());
        let copy = technology(&bytes, &[row()], std::slice::from_ref(&edit)).unwrap();
        assert_eq!(copy[..4], bytes[..4]);
        assert_eq!(copy[4..8], 1f32.to_le_bytes());
        assert_eq!(copy[8..12], 2i32.to_le_bytes());
        assert_eq!(copy[12..], bytes[12..]);
        for bad in [
            Change {
                after: 3,
                ..edit.clone()
            },
            Change {
                after: 1,
                ..edit.clone()
            },
            Change {
                before: 0,
                ..edit.clone()
            },
            Change {
                progress: 0.4,
                ..edit.clone()
            },
            Change {
                id: "Craft".into(),
                ..edit.clone()
            },
            Change {
                id: "missing".into(),
                ..edit.clone()
            },
        ] {
            assert!(technology(&bytes, &[row()], &[bad]).is_err());
        }
        assert!(technology(&bytes, &[row(), row()], std::slice::from_ref(&edit)).is_err());
        assert!(technology(&bytes, &[row()], &[edit.clone(), edit]).is_err());
        assert!(!coherent(0, 0.5) && !coherent(2, 0.5) && !coherent(1, f32::NAN));
        assert!(coherent(0, 0.0) && coherent(1, 0.0) && coherent(2, 1.0));
    }

    #[test]
    fn single_transition_preserves_partial_research_and_rejects_incoherent_input() {
        for (state, progress) in [(0, 0.0f32), (1, 0.0), (1, 0.6386625), (2, 1.0)] {
            for to in [-1, 0, 1, 2, 3] {
                let mut data = [0x55; 22];
                data[..4].copy_from_slice(&progress.to_le_bytes());
                data[4..8].copy_from_slice(&(state as u32).to_le_bytes());
                let old = data;
                let result = transition(&mut data, 0, state, to);
                if state == to || !(0..=2).contains(&to) {
                    assert!(result.is_err());
                    assert_eq!(data, old);
                } else {
                    let next = if to == 2 { 1.0f32 } else { 0.0f32 };
                    assert_eq!(result.unwrap(), (progress, next));
                    assert_eq!(data[..4], next.to_le_bytes());
                    assert_eq!(data[4..8], (to as u32).to_le_bytes());
                    assert_eq!(data[8..], old[8..]);
                }
            }
        }
        for value in [f32::NAN, -0.001, 1.0, 1.001] {
            let mut bad = [0; 8];
            bad[..4].copy_from_slice(&value.to_le_bytes());
            bad[4] = 1;
            let old = bad;
            assert!(transition(&mut bad, 0, 1, 2).is_err());
            assert_eq!(bad, old);
        }
        assert!(transition(&mut [0; 7], 0, 0, 2).is_err());
        assert!(transition(&mut [0; 8], usize::MAX, 0, 2).is_err());
        assert!(transition(&mut [0; 8], 0, 1, 2).is_err());
    }

    #[test]
    fn independent_deltas_never_overwrite_each_other_or_resize_the_save() {
        let original = [1, 2, 3, 4];
        let mut draft = Merge::new(&original);
        assert!(draft.verify().is_err());
        assert!(draft.add(&[1, 2, 3]).is_err());
        draft.add(&[1, 1, 3, 4]).unwrap();
        draft.add(&[1, 2, 3, 0]).unwrap();
        assert_eq!(draft.bytes, [1, 1, 3, 0]);
        draft.verify().unwrap();
        assert!(draft.add(&[1, 0, 3, 4]).is_err());
        assert!(draft.add(&[1, 1, 3, 4]).is_err());
        draft.bytes[0] = 0;
        assert!(draft.verify().is_err());
    }

    #[test]
    fn all_available_projects_reparse_and_reverse_when_configured() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        let _fixtures = crate::test_saves::isolated();
        let roots = crate::save_roots();
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("projects");
        let (mut worlds, mut kept, mut active, mut journals, mut changed) = (0, 0, 0, 0, 0);
        for path in crate::save_map::paths(&roots) {
            let bytes = crate::save_map::stable_file(&path).unwrap();
            if crate::read_u32_at(&bytes, 4) != Some(crate::SAVE_VERSION) {
                continue;
            }
            let parent = path.parent().unwrap();
            let mut origin = json!({"profile":parent.parent().unwrap(),"slot":parent.file_name().unwrap().to_str().unwrap(),
                "file":path.file_name().unwrap().to_str().unwrap(),"sha256":digest(&bytes)});
            let source: Source = serde_json::from_value(origin.clone()).unwrap();
            let entries = save_table(&bytes, false).unwrap();
            let item = &entries[0];
            let inventory = inventory_copy::preview_inventory_copy(
                source.clone(),
                serde_json::from_value(json!([{
                    "id":item.id,"before":item.value,"after":if item.value==0{1}else{0}
                }]))
                .unwrap(),
                None,
            );
            assert_eq!(inventory["ok"], true);
            let meta = path.metadata().unwrap();
            origin["size"] = json!(meta.len());
            origin["modified_ms"] = json!(crate::file_modified_ms(&meta));
            let (_, env) = save_map::decode_environment(&bytes).unwrap();
            let stroke = json!([{"layer":"explored","left":0,"top":0,"right":0,"bottom":0,"filter":"any","target":1-env.explored[0]}]);
            let map = map_copy::preview_save_map_copy(
                serde_json::from_value(origin.clone()).unwrap(),
                serde_json::from_value(stroke).unwrap(),
                None,
                None,
                None,
                None,
            );
            assert_eq!(map["ok"], true, "{map}");
            let rows = save_table(&bytes, true).unwrap();
            let selected_indices = (0..rows.len())
                .filter(|&i| {
                    i == 0
                        || i + 1 == rows.len()
                        || rows[i].progress > 0.0 && rows[i].progress < 1.0
                })
                .collect::<BTreeSet<_>>();
            let edits = selected_indices
                .iter()
                .map(|&i| selected(&rows[i]))
                .collect::<Vec<_>>();
            active += edits
                .iter()
                .filter(|u| u.progress > 0.0 && u.progress < 1.0)
                .count();
            changed += edits.len();
            let plan = Plan {
                technology: edits,
                map: Some(map["project"].clone()),
                inventory: Some(inventory["project"].clone()),
                ..Plan::default()
            };
            let check = Review::run(&roots, &source, plan.clone()).unwrap();
            if worlds == 0 {
                let (grid, _) = save_map::decode_environment(&bytes).unwrap();
                if std::env::var_os("CTW_RECIPE_TEST_DATA").is_some() {
                    let file = map_copy::template::example(&grid).unwrap();
                    let placed = map_copy::template::preview_template_copy(
                        serde_json::from_value(origin.clone()).unwrap(),
                        Vec::new(),
                        None,
                        None,
                        None,
                        None,
                        file,
                        ctw_structure::grid_edit::placement::Request {
                            left: 1,
                            top: 1,
                            nearest: true,
                            variant: None,
                            scope: ctw_structure::grid_edit::generation::Scope::Both,
                        },
                    );
                    assert_eq!(placed["ok"], true, "{placed}");
                    let mut with_template = plan.clone();
                    with_template.map = Some(placed["project"].clone());
                    let merged = Review::run(&roots, &source, with_template).unwrap();
                    let reopened =
                        Review::import(&roots, &source, &merged.project.to_string()).unwrap();
                    assert_eq!(merged.bytes, reopened.bytes);
                    assert_eq!(reopened.project["plan"]["map"], placed["project"]);
                    let report = serde_json::to_value(
                        follow_up::compare(&bytes, &reopened, &reopened.bytes).unwrap(),
                    )
                    .unwrap();
                    assert_eq!(report["target_cells"], placed["project"]["cells"]);
                    assert!(report["layers"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|r| r[1] == 0));
                }
                let (pair, expected) = map_copy::test_observation(&grid);
                let grouped = map_copy::preview_generation_copy(
                    serde_json::from_value(origin.clone()).unwrap(),
                    pair,
                    ctw_structure::grid_edit::generation::Scope::Both,
                );
                assert_eq!(grouped["project"]["clear_segments"], 2);
                let mut with_room = plan.clone();
                with_room.map = Some(grouped["project"].clone());
                let merged = Review::run(&roots, &source, with_room).unwrap();
                let reopened =
                    Review::import(&roots, &source, &merged.project.to_string()).unwrap();
                assert_eq!(merged.bytes, reopened.bytes);
                assert_eq!(
                    save_map::decode_copy_environment(&bytes, &reopened.bytes)
                        .unwrap()
                        .0,
                    expected
                );
                assert_eq!(reopened.project["plan"]["map"]["clear_segments"], 2);
                let inspection = serde_json::to_value(
                    follow_up::compare(&bytes, &reopened, &reopened.bytes).unwrap(),
                )
                .unwrap();
                assert_eq!(inspection["target_cells"], 2);
                assert_eq!(inspection["layers"].as_array().unwrap().len(), 2);
                assert!(inspection["layers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|r| r[1] == 0));

                let (grid, _) = save_map::decode_environment(&bytes).unwrap();
                let clear = ["front", "inner"].map(|layer| {
                    json!({
                        "layer":layer,"left":0,"top":0,"right":grid.width-1,"bottom":grid.height-1,
                        "filter":"any","target":65535
                    })
                });
                let empty = map_copy::preview_save_map_copy(
                    serde_json::from_value(origin).unwrap(),
                    serde_json::from_value(json!(clear)).unwrap(),
                    None,
                    None,
                    None,
                    None,
                );
                assert_eq!(empty["ok"], true);
                let both = Plan {
                    map: Some(empty["project"].clone()),
                    ..plan.clone()
                };
                let review = Review::run(&roots, &source, both).unwrap();
                assert_eq!(review.bytes.len(), bytes.len());
                assert_eq!(
                    review.project["plan"]["map"]["retained_unused_ids"]
                        .as_array()
                        .unwrap()
                        .len(),
                    grid.names.len()
                );
                let exported =
                    Review::import(&roots, &source, &review.project.to_string()).unwrap();
                assert_eq!(exported.bytes, review.bytes);
                assert!(save_map::decode_copy_environment(&bytes, &exported.bytes)
                    .unwrap()
                    .0
                    .tiles
                    .iter()
                    .all(|v| *v == (65535, 65535)));
                assert_eq!(
                    quest_log::parse(&bytes).unwrap(),
                    quest_log::parse(&exported.bytes).unwrap()
                );
                let report = serde_json::to_value(
                    follow_up::compare(&bytes, &exported, &exported.bytes).unwrap(),
                )
                .unwrap();
                let nonempty = grid.tiles.iter().filter(|&&p| p != (65535, 65535)).count();
                assert_eq!(report["target_cells"], nonempty);
                assert!(report["layers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|r| r[1] == 0 && r[5] == 0));
                let mut wrong = plan.clone();
                wrong.map.as_mut().unwrap()["source_sha256"] = json!("0".repeat(64));
                assert!(Review::run(&roots, &source, wrong).is_err());
                let mut wrong = plan.clone();
                wrong.inventory.as_mut().unwrap()["copy_sha256"] = json!("0".repeat(64));
                assert!(Review::run(&roots, &source, wrong).is_err());
                assert!(publish(&roots, &source, plan.clone(), "stale", &target, true).is_err());
                assert!(!target.exists());
                let mut bad = check.project.clone();
                bad["changed_bytes"] = json!(0);
                assert!(Review::import(&roots, &source, &bad.to_string()).is_err());
                let single = Review::run(
                    &roots,
                    &source,
                    Plan {
                        technology: rows.iter().map(selected).collect(),
                        ..Plan::default()
                    },
                )
                .unwrap();
                assert_eq!(
                    single.project["plan"]["technology"]
                        .as_array()
                        .unwrap()
                        .len(),
                    rows.len()
                );
                assert_eq!(
                    save_map::decode_environment(&single.bytes).unwrap(),
                    save_map::decode_environment(&bytes).unwrap()
                );
            }
            let output = publish(&roots, &source, plan, &check.revision, &target, false).unwrap();
            assert!(output.get("original_path").is_none());
            let folder = Path::new(output["save_path"].as_str().unwrap())
                .parent()
                .unwrap();
            assert!(!folder.join(archive::BASE).exists());
            let raw = fs::read_to_string(output["project_path"].as_str().unwrap()).unwrap();
            let loaded = Review::import(&roots, &source, &raw).unwrap();
            let written = fs::read(output["save_path"].as_str().unwrap()).unwrap();
            assert_eq!(written, loaded.bytes);
            assert_eq!(digest(&written), check.project["copy_sha256"]);
            assert_eq!(check.revision, loaded.revision);
            assert_eq!(source.read(&roots).unwrap(), bytes);
            let final_rows = save_table(&written, true).unwrap();
            for (i, (from, to)) in rows.iter().zip(final_rows).enumerate() {
                if !selected_indices.contains(&i) {
                    assert_eq!(
                        &written[from.payload..from.payload + 22],
                        &bytes[from.payload..from.payload + 22]
                    );
                    kept += 1;
                } else {
                    assert_eq!(to.value, selected(from).after);
                    assert!(coherent(to.value, to.progress));
                }
            }
            journals += quest_log::parse(&written).unwrap().records.len();
            worlds += 1;
        }
        assert!(worlds > 0);
        eprintln!("save projects: {worlds} worlds, {changed} technologies changed ({active} partial), {kept} untouched, {journals} quests unchanged");
    }
}
