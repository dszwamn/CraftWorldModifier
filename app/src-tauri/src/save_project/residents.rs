//! Every resident manifest is first replayed independently against exactly
//! the same world. Only then may their stock requirements be pooled.
use super::{inventory_copy, json, save_table, Merge, Plan, Result, Source, Value};
use crate::resident_plan::disk::{self, field_label as label};
use ctw_structure::save_objects::residents::{decode, Resident, RosterPatch};
use inventory_copy::Change;
use std::collections::{BTreeMap, BTreeSet};

// WebView serializes an integral skill target (including zero) without its
// decimal point. This is the only numeric representation that may differ
// between the original Rust document and the subsequent browser request.
// Normalize only for comparison, never rewrite a retained JSON document.
pub(super) fn web_numbers(plan: &mut Value) {
    let Some(people) = plan.get_mut("residents").and_then(Value::as_array_mut) else {
        return;
    };
    for doc in people {
        let Some(edits) = doc.get_mut("changes").and_then(Value::as_array_mut) else {
            continue;
        };
        for edit in edits {
            for key in ["before", "requested", "after"] {
                let Some(value) = edit.get_mut(key) else {
                    continue;
                };
                if let Some(n) = value.as_f64() {
                    if (0.0..=1_000_000.0).contains(&n) && n.fract() == 0.0 {
                        *value = json!(n as u64);
                    }
                }
            }
        }
    }
}

fn skills(row: &Resident) -> BTreeMap<&str, f64> {
    row.skills
        .iter()
        .map(|s| (s.id.as_str(), f64::from(s.value)))
        .collect()
}

fn skill_changes<'a>(a: &'a Resident, b: &'a Resident) -> Vec<(&'a str, Value, Value)> {
    let left = skills(a);
    let right = skills(b);
    let ids = left
        .keys()
        .chain(right.keys())
        .copied()
        .collect::<BTreeSet<_>>();
    let value = |v: Option<&f64>| v.map_or_else(|| json!(""), |n| json!(n));
    ids.into_iter()
        .filter(|k| left.get(k) != right.get(k))
        .map(|id| (id, value(left.get(id)), value(right.get(id))))
        .collect()
}

#[derive(Default)]
pub(super) struct Batch {
    // Rebuild all selected spans in the original coordinate system at once.
    // Never combine absolute offsets from different single-person copies.
    patch: Option<RosterPatch>,
    before: Vec<Resident>,
    expected: Vec<Resident>,
    pub(super) stock: Vec<Change>,
}

fn add_stock(pool: &mut BTreeMap<String, Change>, entry: Change) -> Result<()> {
    let balance = pool.entry(entry.id.clone()).or_insert_with(|| Change {
        id: entry.id.clone(),
        before: entry.before,
        after: entry.before,
    });
    if balance.before != entry.before {
        return Err(format!("{} 在两份居民清单中的原库存不同", entry.id));
    }
    balance.after += entry.after - entry.before;
    Ok(())
}

fn settle(pool: BTreeMap<String, Change>, inventory: Option<&Value>) -> Result<Vec<Change>> {
    let mut out = Vec::new();
    let manual = inventory
        .and_then(|d| d["entries"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|v| v["id"].as_str().map(str::to_ascii_lowercase))
        .collect::<BTreeSet<_>>();
    for (key, entry) in pool {
        if manual.contains(&key) {
            return Err(format!(
                "{} 同时用于换装和库存清单，请从库存清单中移除该物品",
                entry.id
            ));
        }
        if entry.after < 0 {
            return Err(format!("多人换装后 {} 还缺 {} 件", entry.id, -entry.after));
        }
        if entry.after > 2_000_000_000 {
            return Err(format!("多人换装后 {} 超过库存上限", entry.id));
        }
        if entry.before != entry.after {
            out.push(entry);
        }
    }
    Ok(out)
}

impl Batch {
    pub(super) fn prepare(original: &[u8], source: &Source, plan: &Plan) -> Result<Self> {
        if plan.residents.is_empty() {
            return Ok(Self::default());
        }
        let before = decode(original)?;
        let mut expected = before.clone();
        let mut serials = BTreeSet::new();
        let mut selected = Vec::new();
        for doc in &plan.residents {
            let serial = doc["serial"]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or("居民清单缺少序号")?;
            if doc["source_sha256"] != source.sha256() || doc["file"] != source.file() {
                return Err("居民清单与整合副本的原档不符".into());
            }
            if !serials.insert(serial) {
                return Err(format!("居民 #{serial} 已有一份清单，请先移除旧清单"));
            }
            selected.push(
                before
                    .iter()
                    .position(|r| r.serial == serial)
                    .ok_or("原档中没有清单指定的居民")?,
            );
        }
        let classes = if plan.residents.iter().any(|d| d.get("equipment").is_some()) {
            let root =
                crate::local_data::file_root().ok_or("请先选择游戏目录，再复核换装物品类别")?;
            disk::capacity::GearCatalog::load(&root)
        } else {
            Default::default()
        };
        let records = save_table(original, false)?
            .into_iter()
            .map(|r| (r.id.to_ascii_lowercase(), r))
            .collect::<BTreeMap<_, _>>();
        let mut pool = BTreeMap::new();
        for (doc, idx) in plan.residents.iter().zip(selected) {
            let (mut personal, stock) =
                disk::copy::recover_person(source, original, &before[idx], &classes, doc)?;
            for entry in stock {
                let row = records.get(&entry.id).ok_or("所选装备的库存记录不存在")?;
                let range = row.payload..row.payload + 4;
                if row.value != entry.before
                    || personal[range.clone()] != (entry.after as i32).to_le_bytes()
                {
                    return Err("换装库存与单人副本不一致".into());
                }
                personal[range.clone()].copy_from_slice(&original[range]);
                add_stock(&mut pool, entry)?;
            }
            let mut people = decode(&personal)?;
            let person = people.get_mut(idx).ok_or("换装后居民序号缺失")?;
            if person.serial != before[idx].serial || person == &before[idx] {
                return Err("居民清单没有产生可核对的变化".into());
            }
            std::mem::swap(&mut expected[idx], person);
            if people != before {
                return Err("单人清单改变了其他居民".into());
            }
        }
        let stock = settle(pool, plan.inventory.as_ref())?;
        let patch = Some(RosterPatch::between(original, &expected)?);
        Ok(Self {
            patch,
            before,
            expected,
            stock,
        })
    }

    pub(super) fn apply(&self, merged: &mut Merge<'_>) -> Result<()> {
        if merged.changed != 0 || self.patch.is_none() {
            merged.verify()?;
        }
        if let Some(patch) = &self.patch {
            let out = patch.apply(&merged.bytes)?;
            if patch.revert(&out)? != merged.bytes {
                return Err("整合后居民副本未能还原地图、库存和科技".into());
            }
            merged.bytes = out;
            merged.changed += patch.changed_bytes();
        }
        Ok(())
    }

    pub(super) fn position(&self, at: usize) -> Option<usize> {
        self.patch
            .as_ref()
            .map_or(Some(at), |p| p.translate(at).ok())
    }

    /// Used only for an internally rebuilt project. Later user-supplied
    /// files must always go through the ordinary, unprojected decoders.
    pub(super) fn grid<'a>(
        &self,
        original: &[u8],
        merged: &'a [u8],
    ) -> Result<std::borrow::Cow<'a, [u8]>> {
        if let Some(patch) = &self.patch {
            let reverted = patch.revert(merged)?;
            if crate::save_tables::secondary(original) {
                return Ok(std::borrow::Cow::Owned(
                    crate::save_tables::grid_part(original, &reverted)?.into_owned(),
                ));
            }
            return Ok(std::borrow::Cow::Owned(reverted));
        }
        crate::save_tables::grid_part(original, merged)
    }

    // Display-only labels stay out of the portable manifest and checksums.
    pub(super) fn labels(&self) -> Value {
        let mut names = BTreeMap::new();
        let mut fields = BTreeMap::new();
        for (a, b) in self
            .before
            .iter()
            .zip(&self.expected)
            .filter(|(a, b)| a != b)
        {
            names.insert(a.serial, disk::name(a));
            for (id, _, _) in skill_changes(a, b) {
                fields.insert(id, label("skill", id));
            }
            for ((key, x), (_, y)) in a.equipment.iter().zip(&b.equipment) {
                if x != y {
                    fields.insert(*key, label("equipment", key));
                }
            }
        }
        json!({"names":names,"fields":fields})
    }

    pub(super) fn compare(
        &self,
        original: &[u8],
        latest: &[u8],
        exact: bool,
    ) -> Result<(Vec<Value>, Option<Value>)> {
        // A directly reviewed export was already rebuilt and checked byte
        // for byte. For a later save also show *unplanned* roster changes.
        let unavailable = |error: String| json!({"ok":false,"error":error});
        if self.patch.is_none() {
            let roster = (!exact)
                .then(|| disk::compare::files(original, latest).unwrap_or_else(unavailable));
            return Ok((vec![], roster));
        }
        let decoded;
        let actual = if exact {
            &self.expected
        } else {
            decoded = decode(latest)?;
            &decoded
        };
        let mut rows = Vec::new();
        for (original, planned) in self.before.iter().zip(&self.expected) {
            if original == planned {
                continue;
            }
            // No identity inference by name or row order across saves.
            let person = actual
                .iter()
                .find(|r| r.serial == original.serial)
                .filter(|r| disk::same_keys(r, original));
            let mut push = |kind: &str,
                            key: &str,
                            before: Value,
                            expected: Value,
                            actual: Option<Value>| {
                let status = match &actual {
                    None => 3,
                    Some(v) if *v == expected => 0,
                    Some(v) if *v == before => 1,
                    Some(_) => 2,
                };
                rows.push(json!({"serial":original.serial,"name":disk::name(original),"kind":kind,"key":key,"title":label(kind,key),
                    "before":before,"expected":expected,"actual":actual,"status":status}));
            };
            for (id, before, after) in skill_changes(original, planned) {
                // Empty means a known person without this skill. Null is
                // reserved for a person whose identity could not be verified.
                let value = person.map(|r| {
                    r.skills
                        .iter()
                        .find(|it| it.id == id)
                        .map_or_else(|| json!(""), |it| json!(f64::from(it.value)))
                });
                push("skill", id, before, after, value);
            }
            for ((key, a), (_, b)) in original.equipment.iter().zip(&planned.equipment) {
                if a != b {
                    let value = person
                        .and_then(|r| r.equipment.iter().find(|(k, _)| k == key))
                        .map(|it| json!(&it.1));
                    push("equipment", key, json!(a), json!(b), value);
                }
            }
        }
        let roster = (!exact)
            .then(|| disk::compare::compare(&self.before, actual).unwrap_or_else(unavailable));
        Ok((rows, roster))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalize_only_exact_whole_skill_values_for_browser_comparisons() {
        let mut rust = json!({"residents":[{"changes":[{"before":9.0,"requested":0.0,"after":0.0},
            {"before":null,"requested":10.125,"after":10.125},{"before":17.0,"after":null}]}],
            "inventory":{"before":123.0}});
        let web = json!({"residents":[{"changes":[{"before":9,"requested":0,"after":0},
            {"before":null,"requested":10.125,"after":10.125},{"before":17,"after":null}]}],
            "inventory":{"before":123.0}});
        assert_ne!(rust, web);
        web_numbers(&mut rust);
        assert_eq!(rust, web);
        assert!(rust["residents"][0]["changes"][2]
            .get("requested")
            .is_none());
        assert!(rust["inventory"]["before"].is_f64());
    }
    fn row(before: i64, after: i64) -> Change {
        Change {
            id: "ring".into(),
            before,
            after,
        }
    }
    #[test]
    fn simultaneous_costs_reuse_returns_but_do_not_double_spend() {
        let mut pool = BTreeMap::new();
        add_stock(&mut pool, row(1, 0)).unwrap();
        add_stock(&mut pool, row(1, 0)).unwrap();
        assert!(settle(pool.clone(), None).unwrap_err().contains("缺 1 件"));
        assert!(add_stock(&mut pool, row(2, 1)).is_err());
        add_stock(&mut pool, row(1, 2)).unwrap();
        assert_eq!(settle(pool.clone(), None).unwrap(), vec![row(1, 0)]);
        assert!(settle(pool.clone(), Some(&json!({"entries":[{"id":"RiNg"}]}))).is_err());
        add_stock(&mut pool, row(1, 2)).unwrap();
        assert!(settle(pool, None).unwrap().is_empty());
        let mut pool = BTreeMap::new();
        for _ in 0..2 {
            add_stock(&mut pool, row(1_999_999_999, 2_000_000_000)).unwrap();
        }
        assert!(settle(pool, None).is_err());
    }
    mod integration;
}
