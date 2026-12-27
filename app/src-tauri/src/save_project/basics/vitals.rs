//! File-only changes. The same local serial may also occur in the worker or
//! object tables. Keep the field type in every key and re-derive the species.
use super::{json, BTreeMap, Changes, Edit, Field, Frame, Result, Source, Value};
use ctw_structure::save_objects::{health, inhabitants::PET_TYPES};
use serde::Deserialize;
use std::collections::BTreeSet;

impl Field {
    pub(super) fn is_animal(self) -> bool {
        matches!(self, Self::PetHp | Self::MonsterHp | Self::AnimalHp)
    }
}

impl Edit {
    pub(super) fn allowed_health(&self) -> bool {
        match self.field {
            Field::PetHp => self.before > 0. && self.after > self.before,
            Field::MonsterHp | Field::AnimalHp => self.before > 0. && self.after == 0.,
            _ => true,
        }
    }
}

fn species(id: &str) -> Option<(Field, &'static str)> {
    if PET_TYPES.contains(&id) {
        return Some((
            Field::PetHp,
            match id {
                "imp_pet" => "小鬼宠物",
                "catowl_pet" => "猫头鹰宠物",
                "crip_catowl_pet" => "骷髅猫头鹰宠物",
                "basilisk_pet" => "青蛙人",
                _ => return None,
            },
        ));
    }
    // Use only exact, named species from the existing game catalogue.
    // The generic placeholder is not a classification.
    if id.is_empty() || id == "base_mob" {
        return None;
    }
    let (_, title, _, group) = ctw_game::CREATURE_VTABLES.iter().find(|r| r.2 == id)?;
    match *group {
        "monster" => Some((Field::MonsterHp, title)),
        "other" => Some((Field::AnimalHp, title)),
        _ => None,
    }
}

impl Frame {
    pub(super) fn read_for(raw: &[u8], edits: &[Edit]) -> Result<Self> {
        let mut frame = Self::read(raw)?;
        if edits.iter().any(|e| e.field.is_animal()) {
            frame.animals = Some(health::inspect(raw)?);
        }
        Ok(frame)
    }
    fn animal(&self, id: u32) -> Option<&health::Record> {
        self.animals.as_ref()?.get(&id)
    }
    pub(super) fn animal_title(&self, id: u32) -> Option<String> {
        Some(species(&self.animal(id)?.entry.id)?.1.to_owned())
    }
    pub(super) fn same_animal(&self, other: &Self, id: u32) -> bool {
        match (self.animal(id), other.animal(id)) {
            (Some(a), Some(b)) => {
                a.entry == b.entry
                    && a.health.is_some()
                    && a.health.map(|v| v.1) == b.health.map(|v| v.1)
            }
            _ => false,
        }
    }
    pub(super) fn vitality(&self, field: Field, id: u32) -> Result<(f64, f64)> {
        let r = self.animal(id).ok_or("未找到对应的存档生物")?;
        if !r.entry.on_map || species(&r.entry.id).map(|a| a.0) != Some(field) {
            return Err("所选生物不属于此类别或位置在地图外".into());
        }
        let (hp, max) = r.health.ok_or("当前生命或上限未确认")?;
        Ok((f64::from(hp), f64::from(max)))
    }
    pub(super) fn health_rows(&self) -> Option<Value> {
        let source = self.animals.as_ref()?;
        let rows=source.values().filter_map(|row|{
            let e=&row.entry;
            let (field,title)=species(&e.id)?;
            let values=row.health.map(|(a,b)|(f64::from(a),f64::from(b)));
            Some(json!({"field":field,"name":title,"id":e.id,"serial":e.serial,"col":e.col,"row":e.row,"on_map":e.on_map,
                "hp":values.map(|v|v.0),"max_hp":values.map(|v|v.1)}))
        }).collect::<Vec<_>>();
        Some(json!({"total":source.len(),"unclassified":source.len()-rows.len(),"rows":rows}))
    }
    pub(super) fn health_copy(
        &self,
        raw: &[u8],
        original: &Self,
        edits: &[Edit],
    ) -> Result<Option<Vec<u8>>> {
        let mut goals = BTreeMap::new();
        for edit in edits.iter().filter(|e| e.field.is_animal()) {
            if !self.same_animal(original, edit.serial)
                || !edit.allowed_health()
                || goals
                    .insert(edit.serial, (edit.before as f32, edit.after as f32))
                    .is_some()
            {
                return Err("合并前后生物、位置或生命目标不一致".into());
            }
        }
        if goals.is_empty() {
            return Ok(None);
        }
        Ok(Some(health::copy(raw, &goals)?))
    }
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct Selection {
    field: Field,
    // None is an explicit whole-category request. An empty list never means all.
    serials: Option<Vec<u32>>,
    all: bool,
    percent: Option<u32>,
}

fn apply(frame: &Frame, changes: &mut Changes, selection: Selection) -> Result<Value> {
    let Selection {
        field,
        serials,
        all,
        percent,
    } = selection;
    if !field.is_animal()
        || all != serials.is_none()
        || (if field == Field::PetHp {
            !matches!(percent, Some(1..=100))
        } else {
            percent.is_some()
        })
    {
        return Err("请选择一种生物范围。宠物只能恢复至 1 至 100%".into());
    }
    let animals = frame.animals.as_ref().ok_or("存档生物表不可读")?;
    let ids = match serials {
        Some(group) => {
            let set = group.iter().copied().collect::<BTreeSet<_>>();
            if set.len() != group.len()
                || group.iter().any(|id| {
                    animals
                        .get(id)
                        .and_then(|r| species(&r.entry.id))
                        .map(|a| a.0)
                        != Some(field)
                })
            {
                return Err("生物序号重复、已失效或不在本类".into());
            }
            group
        }
        None => animals
            .iter()
            .filter_map(|(&id, r)| (species(&r.entry.id)?.0 == field).then_some(id))
            .collect(),
    };
    if ids.is_empty() {
        return Err("请先选择一项或明确选择整类".into());
    }
    let mut changed = 0;
    let mut unchanged = 0;
    let mut skipped = Vec::new();
    for serial in ids {
        let key = (field, serial);
        let (before, cap) = match frame.vitality(field, serial) {
            Ok((hp, cap)) if hp > 0. => (hp, cap),
            _ => {
                skipped.push(json!({"serial":serial,"reason":"图外、生命未知或已归零"}));
                continue;
            }
        };
        let current = changes.get(&key).map_or(before, |v| v.after);
        let target = percent.map_or(0., |p| {
            f64::from((cap * f64::from(p) / 100.) as f32).max(current)
        });
        if current == target {
            unchanged += 1;
            continue;
        }
        changes.insert(
            key,
            Edit {
                field,
                serial,
                before,
                after: target,
            },
        );
        changed += 1;
    }
    Ok(json!({"changed":changed,"unchanged":unchanged,"skipped":skipped}))
}

fn project(
    source: &Source,
    bytes: &[u8],
    changes: &[Edit],
    action: Option<Selection>,
) -> Result<Value> {
    let mut frame = Frame::read(bytes)?;
    frame.animals = Some(health::inspect(bytes)?);
    let mut next = frame.validate(changes)?;
    let result = action
        .map(|sel| apply(&frame, &mut next, sel))
        .transpose()?;
    let edits = next.into_values().collect::<Vec<_>>();
    let mut out = frame.info(source, &edits, None, super::standard_cycle())?;
    out["result"] = json!(result);
    Ok(out)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn plan_saved_health(
    source: Source,
    changes: Vec<Edit>,
    action: Option<Selection>,
) -> Value {
    source
        .read(&crate::save_roots())
        .and_then(|raw| project(&source, &raw, &changes, action))
        .unwrap_or_else(super::super::failure)
}

#[cfg(test)]
mod tests;
