//! Carrying capacity is an estimate based on installed data. The save itself
//! records cargo and worn items, not the effective runtime limit.
use super::{Plan, Resident};
use crate::{equipment_resources, rate_copy, xml_copy};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
};

#[derive(Default)]
pub(crate) struct GearCatalog {
    pub(super) classes: HashMap<String, String>,
    base: [Option<u16>; 2],
    bonuses: HashMap<String, Option<u16>>,
}

fn bonus(properties: &str) -> Option<u16> {
    let mut found = None;
    for entry in properties.split(',') {
        let (key, value) = entry.trim().split_once('=').unwrap_or((entry.trim(), ""));
        if !key.trim().eq_ignore_ascii_case("capacity") {
            continue;
        }
        let value = value.trim();
        if found.is_some() || value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        found = Some(value.parse::<u16>().ok().filter(|&n| n <= 255)?);
    }
    Some(found.unwrap_or(0))
}

impl GearCatalog {
    pub(crate) fn load(root: &Path) -> Self {
        let mut result = Self {
            base: rate_copy::worker_capacities(root).unwrap_or_default(),
            ..Self::default()
        };
        let mut remaining = 48 * 1024 * 1024;
        for path in equipment_resources::resource_files(root) {
            let Ok(rel) = path.strip_prefix(root) else {
                continue;
            };
            let Ok(bytes) = xml_copy::read(root, rel, remaining) else {
                // Do not silently declare the unavailable definition to have no bonus.
                result.bonuses.values_mut().for_each(|v| *v = None);
                result.base = [None; 2];
                continue;
            };
            remaining -= bytes.len();
            let text = String::from_utf8_lossy(&bytes);
            equipment_resources::visit_xml(&text, |name, class, props| {
                let n = bonus(props);
                let prior = result.classes.insert(name.clone(), class.clone());
                result
                    .bonuses
                    .entry(name)
                    .and_modify(|v| {
                        if *v != n || prior.as_ref() != Some(&class) {
                            *v = None;
                        }
                    })
                    .or_insert(n);
            });
        }
        result
    }

    pub(super) fn bonus(&self, id: &str) -> Option<u16> {
        self.bonuses
            .get(&id.to_ascii_lowercase())
            .copied()
            .flatten()
    }
    pub(super) fn pack(&self, row: &Resident) -> Pack {
        let mut pack = Pack {
            base: self.base[usize::from(row.female)],
            carried: row.carried.len(),
            bonuses: self
                .bonuses
                .iter()
                .filter(|(_, v)| **v != Some(0))
                .map(|(k, &v)| (k.clone(), v))
                .collect(),
        };
        for (_, id) in &row.equipment {
            let id = id.to_ascii_lowercase();
            if !id.is_empty() && !self.classes.contains_key(&id) {
                pack.bonuses.insert(id, None);
            }
        }
        pack
    }
    pub(super) fn status(&self, row: &Resident) -> Estimate {
        self.pack(row)
            .estimate(row.equipment.iter().map(|(_, id)| id.as_str()))
    }
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Pack {
    base: Option<u16>,
    carried: usize,
    // Zero is implicit for recognized equipment only. A null bonus is unknown.
    bonuses: BTreeMap<String, Option<u16>>,
}

#[derive(PartialEq, Debug, Serialize)]
pub(super) struct Estimate {
    pub(super) base: Option<u16>,
    carried: usize,
    pub(super) total: Option<u16>,
    bonus: Option<u16>,
}

impl Pack {
    fn estimate<'a>(&self, ids: impl Iterator<Item = &'a str>) -> Estimate {
        let mut extra = Some(0);
        for id in ids.filter(|s| !s.is_empty()) {
            let n = self
                .bonuses
                .get(&id.to_ascii_lowercase())
                .copied()
                .unwrap_or(Some(0));
            extra = match (extra, n) {
                (Some(x), Some(0)) => Some(x),
                (Some(0), Some(n)) => Some(n),
                // There is no evidence for additive or maximum stacking.
                _ => None,
            };
        }
        let total = self
            .base
            .zip(extra)
            .map(|(base, n)| base + n)
            .filter(|n| *n <= 256);
        Estimate {
            base: self.base,
            carried: self.carried,
            total,
            bonus: extra,
        }
    }
    pub(super) fn restriction(&self, row: &Resident, plan: &Plan) -> Option<&'static str> {
        if plan.equipment.is_empty() {
            return None;
        }
        let mut before = Vec::new();
        let mut after = Vec::new();
        for (slot, id) in &row.equipment {
            let next = plan
                .equipment
                .iter()
                .find(|(k, _)| k == slot)
                .map_or(id.as_str(), |(_, v)| v.as_deref().unwrap_or(""));
            if next != id {
                if !id.is_empty() {
                    before.push(id.as_str());
                }
                if !next.is_empty() {
                    after.push(next);
                }
            }
        }
        before.sort_unstable();
        after.sort_unstable();
        // A pure accessory swap does not remove any carrying equipment.
        if before == after {
            return None;
        }
        let relevant = |id: &&str| self.bonuses.contains_key(&id.to_ascii_lowercase());
        if !before.iter().any(relevant) && !after.iter().any(relevant) {
            return None;
        }
        let estimate = self.estimate(row.equipment.iter().map(|(slot, id)| {
            plan.equipment
                .iter()
                .find(|(k, _)| k == slot)
                .map_or(id.as_str(), |(_, v)| v.as_deref().unwrap_or(""))
        }));
        match estimate.total {
            Some(limit) if self.carried > usize::from(limit) => {
                Some("换装后预计容量小于随身物品件数，请保留背包或更换装备。")
            }
            None if self
                .base
                .is_none_or(|base| self.carried > usize::from(base)) =>
            {
                Some("基础容量或装备加成无法核对，不能确认能装下现有物品。")
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
