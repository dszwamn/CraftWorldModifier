//! Portable, opt-in resident plans. Bind a review to the observed worker.
//! The exported changes contain stable catalog IDs only, never a worker ID.
use crate::{
    get_dwarf_equipment_catalog, read_dwarf_equipment, read_dwarf_skills, read_dwarves, reports,
    save_snapshots::digest, DwarfRow, EQUIPMENT_SLOT_META,
};
use ctw_game::PERSONAL_SKILL_TITLES;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
type Result<T> = std::result::Result<T, String>;
const FORMAT: &str = "ctw-resident-plan/1";
const MAX_DOC: usize = 64 * 1024;
pub(crate) mod apply;
pub(crate) mod disk;
mod rehearsal;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Plan {
    skills: Vec<(String, Option<f64>)>,
    equipment: Vec<(String, Option<String>)>,
}
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct File {
    format: String,
    changes: Plan,
    sha256: String,
}
fn hash<T: Serialize>(data: &T) -> Result<String> {
    serde_json::to_vec(data)
        .map(|bytes| digest(&bytes))
        .map_err(|e| e.to_string())
}
impl File {
    fn new(changes: Plan) -> Result<Self> {
        Ok(Self {
            format: FORMAT.into(),
            sha256: hash(&(FORMAT, &changes))?,
            changes,
        })
    }
    fn parse(data: &str) -> Result<Plan> {
        if data.len() > MAX_DOC {
            return Err("培养方案超过 64 KB".into());
        }
        let saved: File = serde_json::from_str(data).map_err(|_| "培养方案格式无效")?;
        if saved.format != FORMAT || saved.sha256 != hash(&(FORMAT, &saved.changes))? {
            return Err("培养方案摘要不符，请重新选择原文件".into());
        }
        Ok(saved.changes)
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
struct Slot {
    key: String,
    title: String,
    class: String,
    current: Option<String>,
    unavailable: bool,
}
#[derive(Serialize, Clone, Debug)]
struct Item {
    // Not part of the resident stamp or the portable plan. Only the
    // quantities in the selected changes are bound to a review.
    #[serde(skip)]
    quantity: Option<u32>,
    #[serde(skip)]
    index: Option<i32>,
    id: String,
    name: String,
    class: String,
}
#[derive(Serialize, Clone, Debug)]
struct Frame {
    skills: BTreeMap<String, f64>,
    slots: Vec<Slot>,
    items: BTreeMap<String, Item>,
    unresolved: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pack: Option<disk::capacity::Pack>,
}
fn required_text(row: &Value, key: &str) -> Result<String> {
    row[key]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 512)
        .map(str::to_owned)
        .ok_or_else(|| format!("读取结果缺少 {key}"))
}
pub(super) fn verified<'a>(
    row: &'a Value,
    worker: &DwarfRow,
    pid: u32,
    key: &str,
) -> Result<&'a [Value]> {
    if row["ok"] != true {
        return Err(row["error"]
            .as_str()
            .unwrap_or("居民详情读取失败")
            .to_owned());
    }
    if row["pid"] != pid
        || row["idx"] != worker.index
        || row["address"] != worker.address
        || row["native_name"] != worker.native_name
        || row["gender"] != worker.gender
    {
        return Err("居民详情和本次名单不符，请刷新".into());
    }
    row[key]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| "居民详情不完整".into())
}
fn worker(key: &str) -> Result<(u32, DwarfRow)> {
    if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("请选择名单中的居民".into());
    }
    let roster = read_dwarves();
    if !roster.ok {
        return Err(roster.error.unwrap_or_else(|| "名单不可用".into()));
    }
    let pid = roster.pid.ok_or("当前进程未知")?;
    let mut found = roster
        .dwarves
        .into_iter()
        .filter(|r| r.name_key.as_deref() == Some(key));
    let current = found.next().ok_or("居民已离开或已换档，请重新选择")?;
    if found.next().is_some() {
        return Err("居民身份重复，无法确认".into());
    }
    Ok((pid, current))
}
impl Frame {
    fn build(skills: &[Value], slots: &[Value], catalog: &Value) -> Result<Self> {
        let mut values = BTreeMap::new();
        for row in skills {
            let id = required_text(row, "id")?;
            let value = row["value"]
                .as_f64()
                .filter(|n| n.is_finite())
                .ok_or("个人技能值不可读")?;
            if values.insert(id, value).is_some() {
                return Err("重复的个人技能，无法确定原值".into());
            }
        }
        let mut ids = BTreeMap::new();
        let mut items = BTreeMap::new();
        let mut repeated = BTreeSet::new();
        for (index, row) in catalog["by_index"].as_object().ok_or("装备目录缺失")? {
            let value = row["value"]
                .as_i64()
                .filter(|n| (0..=i32::MAX as i64).contains(n) && n.to_string() == *index)
                .ok_or("装备编号冲突")?;
            let id = required_text(row, "id")?;
            let class = required_text(row, "class")?;
            let item = Item {
                quantity: row["quantity"]
                    .as_u64()
                    .filter(|&n| n <= i32::MAX as u64)
                    .map(|n| n as u32),
                index: Some(value as i32),
                id: id.clone(),
                name: required_text(row, "name")?,
                class,
            };
            if items.insert(id.clone(), item).is_some() {
                repeated.insert(id.clone());
            }
            ids.insert(value, id);
        }
        for id in &repeated {
            items.remove(id);
        }
        if slots.len() != EQUIPMENT_SLOT_META.len() {
            return Err("请先读取全部 8 个装备槽".into());
        }
        let mut gear = Vec::new();
        let mut unresolved = 0;
        for (key, title, class, _) in EQUIPMENT_SLOT_META {
            let row = slots
                .iter()
                .find(|r| r["key"] == key)
                .ok_or("装备槽重复或缺失")?;
            let value = row["value"]
                .as_i64()
                .filter(|n| *n >= -1)
                .ok_or("装备槽编号无效")?;
            let current = ids
                .get(&value)
                .filter(|id| items.get(*id).is_some_and(|item| item.class == class))
                .cloned();
            let unavailable = value != -1 && current.is_none();
            unresolved += usize::from(unavailable);
            gear.push(Slot {
                key: key.into(),
                title: title.into(),
                class: class.into(),
                current,
                unavailable,
            });
        }
        Ok(Self {
            skills: values,
            slots: gear,
            items,
            unresolved,
            pack: None,
        })
    }
    fn read(key: &str) -> Result<(u32, Self)> {
        let (pid, row) = worker(key)?;
        let catalog = get_dwarf_equipment_catalog();
        if catalog["ok"] != true || catalog["pid"] != pid {
            return Err(catalog["error"]
                .as_str()
                .unwrap_or("装备目录所属进程已变化")
                .to_owned());
        }
        let skills = read_dwarf_skills(row.address.clone());
        let gear = read_dwarf_equipment(row.address.clone());
        let frame = Self::build(
            verified(&skills, &row, pid, "skills")?,
            verified(&gear, &row, pid, "slots")?,
            &catalog,
        )?;
        let (after, current) = worker(key)?;
        if pid != after || row.index != current.index || row.address != current.address {
            return Err("读取期间居民或世界已变化".into());
        }
        Ok((pid, frame))
    }

    fn inspect(&self, plan: &Plan) -> Result<Vec<Value>> {
        if plan.skills.len() > PERSONAL_SKILL_TITLES.len()
            || plan.equipment.len() > self.slots.len()
        {
            return Err("技能或装备条目过多".into());
        }
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        for (id, target) in &plan.skills {
            let (_, title) = PERSONAL_SKILL_TITLES
                .iter()
                .find(|(k, _)| id == k)
                .ok_or("方案包含未知个人技能")?;
            if !seen.insert(id) {
                return Err(format!("技能重复：{title}"));
            }
            if target.is_some_and(|n| !n.is_finite() || !(0.0..=100_000.0).contains(&n)) {
                return Err("个人技能目标值须在 0 至 100000 之间".into());
            }
            let old = self.skills.get(id).copied();
            if old == *target {
                continue;
            }
            let op = if old.is_none() {
                "add"
            } else if target.is_none() {
                "remove"
            } else {
                "set"
            };
            out.push(json!({"section":"skill","id":id,"title":title,"op":op,"before":old,"after":target}));
        }
        seen.clear();
        for (key, target) in &plan.equipment {
            let slot = self
                .slots
                .iter()
                .find(|s| s.key == *key)
                .ok_or("方案包含未知装备槽")?;
            if !seen.insert(key) {
                return Err(format!("装备槽重复：{}", slot.title));
            }
            if slot.unavailable {
                return Err(format!("{}的现有装备未确认，不能当作空槽", slot.title));
            }
            if let Some(id) = target {
                let item = self
                    .items
                    .get(id)
                    .ok_or_else(|| format!("{id} 在本局目录中不存在或不唯一"))?;
                if item.class != slot.class {
                    return Err(format!("{} 与{}的装备类型不符", item.name, slot.title));
                }
            }
            if *target == slot.current {
                continue;
            }
            let display = |id: &Option<String>| {
                id.as_ref()
                    .and_then(|k| self.items.get(k))
                    .map(|item| item.name.clone())
            };
            out.push(json!({"section":"equipment","id":key,"title":slot.title,
                "op":if target.is_none(){"clear"}else{"equip"},
                "before":slot.current,"after":target,
                "from_name":display(&slot.current),"to_name":display(target)}));
        }
        Ok(out)
    }
}
fn response(r: Result<Value>) -> Value {
    r.unwrap_or_else(|error| json!({"ok":false,"read_only":true,"error":error}))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn read_resident_plan(name_key: String) -> Value {
    response((|| {
        let (pid, f) = Frame::read(&name_key)?;
        let stamp = hash(&(&name_key, &f))?;
        Ok(
            json!({"ok":true,"read_only":true,"name_key":name_key,"stamp":stamp,"pid":pid,"frame":f,
             "skill_options":PERSONAL_SKILL_TITLES}),
        )
    })())
}

fn review(
    name_key: &str,
    stamp: &str,
    pid: impl Into<Option<u32>>,
    frame: &Frame,
    plan: Plan,
    expected: Option<&str>,
) -> Result<Value> {
    let pid = pid.into();
    if hash(&(name_key, frame))? != stamp {
        return Err("居民技能、装备或目录已变化，请重新读取后核对".into());
    }
    let changes = frame.inspect(&plan)?;
    // Imported plans are portable. Keep only the edits shown in this review
    // so re-export cannot introduce unreviewed changes on another worker.
    let mut plan = plan;
    plan.skills.retain(|(id, _)| {
        changes
            .iter()
            .any(|c| c["section"] == "skill" && c["id"] == *id)
    });
    plan.equipment.retain(|(id, _)| {
        changes
            .iter()
            .any(|c| c["section"] == "equipment" && c["id"] == *id)
    });
    let rehearsal = frame.rehearse(&plan)?;
    let revision = hash(&(stamp, &plan, &changes, &rehearsal))?;
    let mut result = json!({"ok":true,"pid":pid,"name_key":name_key,"stamp":stamp,
        "read_only":true,"executed":false,"changes":changes,"revision":revision,"plan":plan,"rehearsal":rehearsal});
    if let Some(expected) = expected {
        if expected != revision || changes.is_empty() {
            return Err("方案或所需装备库存已变化，请重新核对差异".into());
        }
        let file = File::new(plan.clone())?;
        let doc = serde_json::to_value(&file).map_err(|e| e.to_string())?;
        let path = reports::publish_json(
            &reports::output_dir("resident_plans")?,
            "resident-plan",
            &doc,
        )?;
        let bytes = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        if File::parse(&bytes)? != plan {
            return Err("培养方案回读不一致".into());
        }
        result["path"] = json!(path);
    }
    Ok(result)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn preview_resident_plan(
    name_key: String,
    stamp: String,
    plan: Option<Plan>,
    document: Option<String>,
) -> Value {
    response((|| {
        let input = match (plan, document) {
            (Some(p), None) => p,
            (None, Some(raw)) => File::parse(&raw)?,
            _ => return Err("请指定一个方案或选择一份清单".into()),
        };
        let (pid, frame) = Frame::read(&name_key)?;
        let mut checked = review(&name_key, &stamp, pid, &frame, input, None)?;
        apply::offer(&mut checked, pid, &frame)?;
        Ok(checked)
    })())
}

fn transfer(
    name_key: &str,
    stamp: &str,
    pid: u32,
    frame: &Frame,
    plan: Plan,
    revision: &str,
) -> Result<Value> {
    // Recheck the worker and the selected inventory rows. Only the goals
    // that were actually shown are portable, never IDs of residents or stock.
    let checked = review(name_key, stamp, pid, frame, plan, None)?;
    if checked["revision"] != revision
        || !checked["changes"].as_array().is_some_and(|v| !v.is_empty())
    {
        return Err("方案或所需装备库存已变化，请重新核对差异".into());
    }
    let changes: Plan =
        serde_json::from_value(checked["plan"].clone()).map_err(|e| e.to_string())?;
    let document =
        serde_json::to_string(&File::new(changes.clone())?).map_err(|e| e.to_string())?;
    if File::parse(&document)? != changes {
        return Err("培养方案内容不一致，请重新核对".into());
    }
    Ok(
        json!({"ok":true,"read_only":true,"executed":false,"pid":pid,"name_key":name_key,
        "stamp":stamp,"revision":revision,"document":document}),
    )
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn prepare_resident_transfer(
    name_key: String,
    stamp: String,
    plan: Plan,
    revision: String,
) -> Value {
    response((|| {
        let (pid, frame) = Frame::read(&name_key)?;
        transfer(&name_key, &stamp, pid, &frame, plan, &revision)
    })())
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn export_resident_plan(
    name_key: String,
    stamp: String,
    plan: Plan,
    revision: String,
) -> Value {
    response((|| {
        let (pid, frame) = Frame::read(&name_key)?;
        review(&name_key, &stamp, pid, &frame, plan, Some(&revision))
    })())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Vec<Value>, Vec<Value>, Value) {
        let skills = vec![
            json!({"id":"miner","value":12}),
            json!({"id":"cook","value":2.25}),
        ];
        let slots = EQUIPMENT_SLOT_META
            .iter()
            .map(|(key, _, _, _)| json!({"key":key,"value":if *key=="helmet"{1}else{-1}}))
            .collect();
        let cat = json!({"by_index":{
            "1":{"id":"old","name":"布帽","class":"helmet","value":1},
            "2":{"id":"new","name":"皮帽","class":"helmet","value":2},
            "3":{"id":"ring","name":"戒指","class":"item","value":3}
        }});
        (skills, slots, cat)
    }
    pub(super) fn sample() -> (Frame, Plan) {
        let (a, b, c) = fixture();
        let frame = Frame::build(&a, &b, &c).unwrap();
        let plan = Plan {
            skills: vec![
                ("miner".into(), Some(0.0)),
                ("logger".into(), Some(12.5)),
                ("cook".into(), None),
            ],
            equipment: vec![
                ("helmet".into(), Some("new".into())),
                ("item_2".into(), Some("ring".into())),
            ],
        };
        (frame, plan)
    }
    #[test]
    fn changed_added_removed_empty_and_identical_are_distinct() {
        let (f, mut p) = sample();
        let before = f.inspect(&p).unwrap();
        assert_eq!(
            before
                .iter()
                .map(|r| r["op"].as_str().unwrap())
                .collect::<Vec<_>>(),
            vec!["set", "add", "remove", "equip", "equip"]
        );
        assert_eq!(before[0]["after"], 0.0);
        assert_eq!(before[3]["from_name"], "布帽");
        p.equipment[0].1 = None;
        p.skills[0].1 = Some(12.0);
        p.skills[1].1 = None;
        assert_eq!(f.inspect(&p).unwrap()[1]["op"], "clear");
        assert_eq!(f.inspect(&p).unwrap().len(), 3);
    }
    #[test]
    fn rejects_duplicates_unknowns_invalid_numbers_wrong_slot_and_stale_versions() {
        let (f, p) = sample();
        for value in [f64::NAN, f64::INFINITY, -1.0, 100001.0] {
            let mut x = p.clone();
            x.skills[0].1 = Some(value);
            assert!(f.inspect(&x).is_err());
        }
        for id in ["cook", "unknown"] {
            let mut x = p.clone();
            x.skills[0].0 = id.into();
            assert!(f.inspect(&x).is_err());
        }
        for id in ["ring", "unknown"] {
            let mut x = p.clone();
            x.equipment[0].1 = Some(id.into());
            assert!(f.inspect(&x).is_err());
        }
        for key in ["helmet", "unknown"] {
            let mut x = p.clone();
            x.equipment[1].0 = key.into();
            assert!(f.inspect(&x).is_err());
        }
        let stamp = hash(&("worker", &f)).unwrap();
        let r = review("worker", &stamp, 42, &f, p.clone(), None).unwrap();
        assert_eq!(r["executed"], false);
        assert!(review("other", &stamp, 42, &f, p.clone(), None).is_err());
        let mut changed = f.clone();
        changed.skills.insert("miner".into(), 12.5);
        assert!(review("worker", &stamp, 42, &changed, p.clone(), None).is_err());
        assert!(review("worker", &stamp, 42, &f, p.clone(), Some("stale")).is_err());
    }
    #[test]
    fn keep_unknown_slots_and_refuse_ambiguous_choices() {
        let (a, mut b, mut c) = fixture();
        b[0]["value"] = json!(500);
        c["by_index"]["5"] = json!({"id":"new","name":"另一个","class":"helmet","value":5});
        let frame = Frame::build(&a, &b, &c).unwrap();
        assert_eq!(frame.unresolved, 1);
        assert!(!frame.items.contains_key("new"));
        let mut p = sample().1;
        assert!(frame.inspect(&p).is_err());
        p.equipment = vec![("item_1".into(), None)];
        assert!(frame.inspect(&p).is_err());
        p.equipment.clear();
        assert!(frame.inspect(&p).is_ok());
        b[0] = b[1].clone();
        assert!(Frame::build(&a, &b, &c).is_err());
        assert!(Frame::build(&a, &b[..7], &c).is_err());
    }
    #[test]
    fn no_op_targets_are_not_exported_to_another_resident() {
        let (f, mut p) = sample();
        p.skills[0].1 = Some(12.0);
        p.equipment[0].1 = Some("old".into());
        let r = review("key", &hash(&("key", &f)).unwrap(), 1, &f, p, None).unwrap();
        assert_eq!(r["plan"]["skills"].as_array().unwrap().len(), 2);
        assert_eq!(r["plan"]["equipment"].as_array().unwrap().len(), 1);
        assert_eq!(r["changes"].as_array().unwrap().len(), 3);
    }
    #[test]
    fn transfer_only_confirmed_edits_and_recheck_selected_stock() {
        let (mut f, mut p) = sample();
        f.items.get_mut("new").unwrap().quantity = Some(2);
        p.skills[0].1 = Some(12.);
        let stamp = hash(&("worker", &f)).unwrap();
        let checked = review("worker", &stamp, 42, &f, p.clone(), None).unwrap();
        let revision = checked["revision"].as_str().unwrap();
        let data = transfer("worker", &stamp, 42, &f, p.clone(), revision).unwrap();
        let doc = data["document"].as_str().unwrap();
        let mut expected = p.clone();
        expected.skills.remove(0);
        assert_eq!(File::parse(doc).unwrap(), expected);
        for key in [
            "worker", "quantity", "stock", "pid", "revision", "stamp", "name_key", "path",
        ] {
            assert!(!doc.contains(key));
        }
        assert!(transfer("worker", &stamp, 42, &f, p.clone(), "stale").is_err());
        assert!(transfer("other", &stamp, 42, &f, p.clone(), revision).is_err());
        f.items.get_mut("new").unwrap().quantity = Some(1);
        assert!(transfer("worker", &stamp, 42, &f, p, revision).is_err());
        let empty = Plan {
            skills: Vec::new(),
            equipment: Vec::new(),
        };
        let check = review("worker", &stamp, 42, &f, empty.clone(), None).unwrap();
        assert!(transfer(
            "worker",
            &stamp,
            42,
            &f,
            empty,
            check["revision"].as_str().unwrap()
        )
        .is_err());
    }
    #[test]
    fn portable_file_revalidated_without_exporting_worker_identity() {
        let (frame, plan) = sample();
        let text = serde_json::to_string(&File::new(plan.clone()).unwrap()).unwrap();
        for field in [
            "pid",
            "stamp",
            "name_key",
            "address",
            "idx",
            "record",
            "native_name",
        ] {
            assert!(!text.contains(&format!("\"{field}\"")))
        }
        assert_eq!(File::parse(&text).unwrap(), plan);
        assert!(File::parse(&text.replace("12.5", "13.5")).is_err());
        assert!(File::parse(&"x".repeat(MAX_DOC + 1)).is_err());
        let mut other = frame.clone();
        other.items.remove("new");
        assert!(other.inspect(&File::parse(&text).unwrap()).is_err());
    }
}
