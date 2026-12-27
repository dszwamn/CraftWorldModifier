//! Prepare training changes for a specific world file. The normal single-person
//! and merged-project readers must both accept them before any export is offered.
use super::{
    copy, field_label, frame, json, key, name, residents, response, BTreeSet, Plan, Read, Result,
    Source, Value, EQUIPMENT_SLOT_META,
};
use crate::{save_project, TRAINING_PROFILES};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    serials: Vec<u32>,
    profile: Option<String>,
    level: Option<f64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    raise_only: bool,
    equipment: Vec<(String, Option<String>)>,
}

impl Request {
    fn validate(&self) -> Result<(&'static [&'static str], f64)> {
        if self.serials.is_empty()
            || self.serials.len() > 40
            || self.serials.iter().collect::<BTreeSet<_>>().len() != self.serials.len()
        {
            return Err("请选择 1 至 40 名不同的存档居民".into());
        }
        let mut seen = BTreeSet::new();
        for (slot, id) in &self.equipment {
            if !EQUIPMENT_SLOT_META.iter().any(|s| s.0 == slot)
                || !seen.insert(slot)
                || id.as_ref().is_some_and(|s| s.is_empty() || s.len() > 128)
            {
                return Err("培养方案中的装备槽、物品或选择次数无效".into());
            }
        }
        match (&self.profile, self.level) {
            (None, None) if !self.equipment.is_empty() && !self.raise_only => Ok((&[], 0.)),
            (Some(id), Some(level)) if level.is_finite() && (0.0..=100_000.).contains(&level) => {
                let profile = TRAINING_PROFILES
                    .iter()
                    .find(|p| p.0 == id)
                    .ok_or("培养方向不存在")?;
                Ok((profile.2, level))
            }
            _ => Err("请选择培养方向和 0 至 100000 的目标，或仅调整装备".into()),
        }
    }
}

#[tauri::command(async)]
pub(crate) fn read_saved_training(source: Source) -> Value {
    response((|| {
        let raw = source.read(&crate::save_roots())?;
        let rows = residents::decode(&raw)?;
        let gear_catalog = crate::local_data::file_root()
            .as_deref()
            .map(super::capacity::GearCatalog::load)
            .unwrap_or_default();
        let catalog = rows
            .first()
            .map(|row| frame(&raw, row, &gear_catalog))
            .transpose()?;
        let items = catalog
            .iter()
            .flat_map(|f| f.items.values())
            .map(|i| {
                json!({
                    "id":i.id,"title":i.name,"class":i.class,"available":i.quantity,"bonus":gear_catalog.bonus(&i.id)
                })
            })
            .collect::<Vec<_>>();
        let profiles=TRAINING_PROFILES.iter().map(|(id,title,skills)|json!({
            "id":id,"title":title,"skills":skills.iter().map(|s|json!({"id":s,"title":field_label("skill",s)})).collect::<Vec<_>>()
        })).collect::<Vec<_>>();
        let slots = EQUIPMENT_SLOT_META
            .iter()
            .map(|(key, title, class, _)| json!({"key":key,"title":title,"class":class}))
            .collect::<Vec<_>>();
        let people = rows
            .iter()
            .map(|row| {
                let gear = row
                    .equipment
                    .iter()
                    .map(|(k, id)| {
                        json!({"key":k,"id":id,
                "protected":row.reserved_slot(k)})
                    })
                    .collect::<Vec<_>>();
                let skills = row
                    .skills
                    .iter()
                    .map(|s| json!({"id":s.id,"value":f64::from(s.value)}))
                    .collect::<Vec<_>>();
                json!({"serial":row.serial,"name":name(row),"skills":skills,"equipment":gear,"capacity":gear_catalog.status(row)})
            })
            .collect::<Vec<_>>();
        Ok(
            json!({"ok":true,"read_only":true,"file":source.file(),"source_sha256":source.sha256(),
            "profiles":profiles,"slots":slots,"items":items,"people":people}),
        )
    })())
}

fn build(source: Source, mut plan: save_project::Plan, request: Request) -> Result<Value> {
    let (targets, level) = request.validate()?;
    let roots = crate::save_roots();
    let raw = source.read(&roots)?;
    let roster = residents::decode(&raw)?;
    let gear_catalog = if request.equipment.is_empty() {
        Default::default()
    } else {
        let root = crate::local_data::file_root().ok_or("请先选择游戏目录，再核对装备类别")?;
        let gear_catalog = super::capacity::GearCatalog::load(&root);
        if gear_catalog.classes.is_empty() {
            return Err("装备目录不可用，未生成培养清单".into());
        }
        gear_catalog
    };
    let mut skipped = Vec::new();
    let mut preserved = Vec::new();
    let start = plan.residents.len();
    for &serial in &request.serials {
        if plan.residents.iter().any(|d| d["serial"] == serial) {
            return Err(format!("居民 #{serial} 已在整合清单内，请先移除该项"));
        }
        let row = roster
            .iter()
            .find(|r| r.serial == serial)
            .ok_or_else(|| format!("原档中没有居民 #{serial}"))?;
        let display = name(row);
        let mut skills = Vec::new();
        let mut found = false;
        for &id in targets {
            if let Some(skill) = row.skills.iter().find(|s| s.id == id) {
                found = true;
                // Keep the same threshold and existing-skill rule as the live preview.
                if request.raise_only && f64::from(skill.value) > level {
                    preserved.push(json!({"serial":serial,"id":id,"value":f64::from(skill.value)}));
                } else if (f64::from(skill.value) - level).abs() > 0.05 {
                    skills.push((id.to_string(), Some(level)));
                }
            }
        }
        let mut equipment = Vec::new();
        for (slot, target) in &request.equipment {
            let old = row
                .equipment
                .iter()
                .find(|s| s.0 == slot)
                .ok_or("居民装备槽不完整")?;
            if old.1 != target.as_deref().unwrap_or_default() {
                equipment.push((slot.clone(), target.clone()));
            } else if let Some(id) = target {
                let expected = EQUIPMENT_SLOT_META.iter().find(|s| s.0 == slot).unwrap().2;
                if gear_catalog.classes.get(id).map(String::as_str) != Some(expected) {
                    return Err(format!("{display} #{serial} 的装备类型无法核实"));
                }
            }
        }
        if skills.is_empty() && equipment.is_empty() {
            let reason = if !found && !targets.is_empty() {
                "未持有对应技能，装备无变化"
            } else {
                "符合预设，无需调整"
            };
            skipped.push(json!({"serial":serial,"reason":reason}));
            continue;
        }
        let input = Plan { skills, equipment };
        let read = Read {
            raw: raw.clone(),
            key: key(&source, serial)?,
            row: row.clone(),
            frame: frame(&raw, row, &gear_catalog)?,
        };
        if let Some(reason) = copy::restriction(&read, &input) {
            return Err(format!("{display} #{serial} · {reason}"));
        }
        let candidate = copy::Candidate::build(&source, &read, &input)
            .map_err(|e| format!("{display} #{serial} · {e}"))?
            .ok_or_else(|| format!("{display} #{serial} 的装备数量或技能精度不足，请重新选择"))?;
        plan.residents.push(candidate.summary()["document"].take());
    }
    let changed = plan.residents.len() - start;
    let mut report = if changed == 0 {
        json!({"ok":true,"read_only":true,"project":null})
    } else {
        let result = save_project::preview_save_project(source.clone(), Some(plan), None);
        if result["ok"] != true {
            return Ok(result);
        }
        result
    };
    source.read(&roots)?;
    report["training"] = json!({"request":request,"changed":changed,"skipped":skipped,"preserved":preserved,
        "source_sha256":source.sha256(),"file":source.file()});
    Ok(report)
}

#[tauri::command(async)]
pub(crate) fn preview_saved_training(
    source: Source,
    plan: save_project::Plan,
    request: Request,
) -> Value {
    response(build(source, plan, request))
}

#[cfg(test)]
mod tests;
