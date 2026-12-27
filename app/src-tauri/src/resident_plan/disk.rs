//! Review a specific resident in an exact world file. The name is for
//! display only. No lookup by display name, PID, current roster or index.
use super::{
    hash, response, review, File, Frame, Item, Plan, Result, Slot, EQUIPMENT_SLOT_META,
    PERSONAL_SKILL_TITLES,
};
use crate::{inventory_copy::Source, save_snapshots::digest, save_table};
use ctw_structure::save_objects::residents::{self, Resident};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

pub(crate) fn name(row: &Resident) -> String {
    if let Some(role)=row.hero{
        return format!("{} · 英雄",crate::pets::animals::hero_title(role).unwrap_or(role));
    }
    if !row.custom_name.is_empty() {
        return row.custom_name.clone();
    }
    let names: &[&str] = if row.female {
        &ctw_game::names::FEMALE_NAMES
    } else {
        &ctw_game::names::MALE_NAMES
    };
    names
        .get(row.name_index as usize)
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("姓名编号 {}", row.name_index))
}

pub(crate) fn field_label<'a>(kind: &str, key: &'a str) -> &'a str {
    if kind == "skill" {
        PERSONAL_SKILL_TITLES
            .iter()
            .find(|v| v.0 == key)
            .map(|v| v.1)
            .unwrap_or(key)
    } else {
        EQUIPMENT_SLOT_META
            .iter()
            .find(|v| v.0 == key)
            .map(|v| v.1)
            .unwrap_or(key)
    }
}

// Agreement on all four keys is necessary for a comparison. It does not
// establish a stable game identity or authorize transferring a plan.
pub(crate) fn same_keys(a: &Resident, b: &Resident) -> bool {
    a.serial == b.serial && a.hero == b.hero
        && a.female == b.female
        && a.name_index == b.name_index
        && a.custom_name == b.custom_name
}

fn title_with(names: &std::collections::HashMap<String, String>, id: &str) -> String {
    names
        .get(&id.to_ascii_lowercase())
        .cloned()
        .unwrap_or_else(|| id.to_owned())
}

fn key(source: &Source, serial: u32) -> Result<String> {
    hash(&("saved-resident/1", source, serial))
}

fn list(source: &Source, data: &[u8]) -> Result<Value> {
    let mut rows = Vec::new();
    let names = crate::item_display_names(&crate::read_config());
    let catalog = crate::local_data::file_root()
        .as_deref()
        .map(capacity::GearCatalog::load)
        .unwrap_or_default();
    for row in residents::decode(data)? {
        let carried: Vec<_> = row
            .carried
            .iter()
            .map(|id| json!({"id":id,"title":title_with(&names, id)}))
            .collect();
        let gear: Vec<_> = row
            .equipment
            .iter()
            .map(|(key, id)| {
                let label = field_label("equipment", key);
                json!({"key":key,"label":label,"id":id,"title":title_with(&names, id)})
            })
            .collect();
        let skills: Vec<_> = row
            .skills
            .iter()
            .map(|s| {
                let label = field_label("skill", &s.id);
                json!({"id":s.id,"title":label,"value":s.value})
            })
            .collect();
        rows.push(
            json!({"serial":row.serial,"name":name(&row),"gender":if row.female{"女"}else{"男"},
            "col":row.col,"row":row.row,"skills":skills,"equipment":gear,"carried":carried,
            "hero":row.hero,"capacity":catalog.status(&row),"name_key":key(source,row.serial)?}),
        );
    }
    Ok(
        json!({"ok":true,"read_only":true,"file":source.file(),"source_sha256":source.sha256(),"rows":rows}),
    )
}

fn frame(data: &[u8], row: &Resident, catalog: &capacity::GearCatalog) -> Result<Frame> {
    let names = crate::item_display_names(&crate::read_config());
    let mut items = BTreeMap::new();
    let mut repeated = BTreeSet::new();
    for r in save_table(data, false)? {
        let id = r.id.to_ascii_lowercase();
        let Some(class) = catalog.classes.get(&id) else {
            continue;
        };
        let entry = Item {
            index: None,
            id: id.clone(),
            class: class.clone(),
            quantity: u32::try_from(r.value)
                .ok()
                .filter(|v| *v <= i32::MAX as u32),
            name: title_with(&names, &id),
        };
        if items.insert(id.clone(), entry).is_some() {
            repeated.insert(id);
        }
    }
    for id in repeated {
        items.remove(&id);
    }
    let mut slots = Vec::new();
    for (key, label, class, _) in EQUIPMENT_SLOT_META {
        let (_, id) = row
            .equipment
            .iter()
            .find(|s| s.0 == key)
            .ok_or("存档缺少装备槽")?;
        let current = items
            .get(&id.to_ascii_lowercase())
            .filter(|i| i.class == class)
            .map(|i| i.id.clone());
        let unavailable = !id.is_empty() && current.is_none();
        slots.push(Slot {
            key: key.into(),
            title: label.into(),
            class: class.into(),
            current,
            unavailable,
        });
    }
    let unresolved = slots.iter().filter(|s| s.unavailable).count();
    let skills = row
        .skills
        .iter()
        .map(|s| (s.id.to_owned(), f64::from(s.value)))
        .collect();
    Ok(Frame {
        skills,
        slots,
        items,
        unresolved,
        pack: Some(catalog.pack(row)),
    })
}

struct Read {
    key: String,
    row: Resident,
    frame: Frame,
    raw: Vec<u8>,
}
impl Read {
    fn load(roots: &[PathBuf], source: &Source, serial: u32, root: Option<&Path>) -> Result<Self> {
        let raw = source.read(roots)?;
        let row = residents::decode(&raw)?
            .into_iter()
            .find(|v| v.serial == serial)
            .ok_or("居民序号与所选文件不符")?;
        let catalog = root.map(capacity::GearCatalog::load).unwrap_or_default();
        let frame = frame(&raw, &row, &catalog)?;
        Ok(Self {
            key: key(source, serial)?,
            row,
            frame,
            raw,
        })
    }
    fn current(source: &Source, serial: u32) -> Result<Self> {
        Self::load(
            &crate::save_roots(),
            source,
            serial,
            crate::local_data::file_root().as_deref(),
        )
    }
    fn snapshot(&self) -> Result<Value> {
        let roster = residents::decode(&self.raw)?;
        let references=PERSONAL_SKILL_TITLES.iter().filter(|(id,_)| !self.frame.skills.contains_key(*id))
            .map(|(id,_)| json!({"id":id,"reason":residents::RosterPatch::skill_reference(&roster,id).err()}))
            .collect::<Vec<_>>();
        let reserved: Vec<_> = self
            .frame
            .slots
            .iter()
            .filter(|slot| self.row.reserved_slot(&slot.key))
            .map(|slot| &slot.key)
            .collect();
        // Advisory counts belong to this read only. The exported plan stays
        // portable and a review always recomputes the actual stock balance.
        let stock: BTreeMap<_, _> = self
            .frame
            .items
            .iter()
            .map(|(id, item)| (id, item.quantity))
            .collect();
        Ok(
            json!({"ok":true,"name_key":self.key,"pid":null,"read_only":true,
            "stamp":hash(&(&self.key,&self.frame))?,"frame":self.frame,"reserved_slots":reserved,"equipment_stock":stock,
            "skill_options":PERSONAL_SKILL_TITLES,"references":references}),
        )
    }
}

#[tauri::command(async)]
pub(crate) fn read_saved_residents(source: Source) -> Value {
    response(
        source
            .read(&crate::save_roots())
            .and_then(|bytes| list(&source, &bytes)),
    )
}

#[tauri::command(async)]
pub(crate) fn read_saved_resident_plan(source: Source, serial: u32) -> Value {
    response(Read::current(&source, serial).and_then(|read| read.snapshot()))
}

#[tauri::command(async)]
pub(crate) fn preview_saved_resident_plan(
    source: Source,
    serial: u32,
    stamp: String,
    plan: Option<Plan>,
    document: Option<String>,
) -> Value {
    response((|| {
        let read = Read::current(&source, serial)?;
        let input = match (plan, document) {
            (Some(p), None) => p,
            (None, Some(s)) => {
                File::parse(&s).or_else(|_| copy::Candidate::import(&source, &read, &s))?
            }
            _ => return Err("请选择一个方案或一份清单".into()),
        };
        let mut result = review(&read.key, &stamp, None, &read.frame, input, None)?;
        let actual: Plan =
            serde_json::from_value(result["plan"].clone()).map_err(|e| e.to_string())?;
        let candidate = match copy::Candidate::build(&source, &read, &actual) {
            Ok(copy) => copy,
            Err(reason) => {
                // A valid local plan can still be saved when no full-file
                // copy can be proved, e.g. a missing reference skill.
                result["copy_blocked"] = json!(reason);
                return Ok(result);
            }
        };
        if let Some(copy) = candidate {
            result["copy"] = copy.summary();
        } else if let Some(reason) = copy::restriction(&read, &actual) {
            result["copy_blocked"] = json!(reason);
        } else if !actual.equipment.is_empty() || !actual.skills.is_empty() {
            let stock = result["rehearsal"]["stock"]
                .as_array()
                .ok_or("未能复核库存")?;
            let reason = if stock
                .iter()
                .any(|s| s["missing"].as_u64().is_some_and(|n| n > 0))
            {
                "换装物品不足，可查看装备估算。"
            } else if stock.iter().any(|s| {
                ["available", "remaining"]
                    .iter()
                    .any(|&key| s[key].as_u64().is_none_or(|n| n > 2_000_000_000))
            }) {
                "所需库存未知或超出 0 至 20 亿的范围。"
            } else {
                "存档精度无法表示此次技能变化。"
            };
            result["copy_blocked"] = json!(reason);
        }
        Ok(result)
    })())
}

#[tauri::command(async)]
pub(crate) fn export_saved_resident_plan(
    source: Source,
    serial: u32,
    stamp: String,
    plan: Plan,
    revision: String,
) -> Value {
    response((|| {
        let read = Read::current(&source, serial)?;
        review(&read.key, &stamp, None, &read.frame, plan, Some(&revision))
    })())
}

pub(crate) mod adjacent;
pub(crate) mod arrival;
pub(crate) mod capacity;
pub(crate) mod compare;
pub(crate) mod copy;
pub(crate) mod inhabitants;
#[cfg(test)]
mod tests;
pub(crate) mod training;
