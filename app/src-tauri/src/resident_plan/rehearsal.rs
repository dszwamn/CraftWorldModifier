//! Project one resident's requested changes onto an owned copy, and undo
//! them on that copy. No inventory or process writes. The stock figures
//! are estimates under the stated assumption that removed gear is reusable.
use super::{BTreeMap, Frame, Plan, Result};
use serde::Serialize;

#[derive(Serialize, Debug, PartialEq)]
pub(super) struct Balance {
    id: String,
    available: Option<u32>,
    take_off: u32,
    put_on: u32,
    reuse: u32,
    need: u32,
    missing: Option<u32>,
    remaining: Option<u32>,
}

#[derive(Serialize, Debug, PartialEq)]
pub(super) struct Rehearsal {
    scope: &'static str,
    restored: bool,
    skills_before: usize,
    skills_after: usize,
    occupied_before: usize,
    occupied_after: usize,
    stock: Vec<Balance>,
}

impl Rehearsal {
    pub(super) fn inventory_changes(&self) -> Option<Vec<crate::inventory_copy::Change>> {
        let mut entries = Vec::new();
        for row in &self.stock {
            let (before, after) = (row.available?, row.remaining?);
            if before > 2_000_000_000 || after > 2_000_000_000 || row.missing != Some(0) {
                return None;
            }
            if before != after {
                entries.push(crate::inventory_copy::Change {
                    id: row.id.clone(),
                    before: i64::from(before),
                    after: i64::from(after),
                });
            }
        }
        Some(entries)
    }
}

// The inverse stores only the original values of the selected fields.
// Missing, zero and unchanged skills must remain distinguishable.
impl Frame {
    fn stage(&mut self, plan: &Plan) -> Result<Plan> {
        let mut undo = Plan {
            skills: Vec::with_capacity(plan.skills.len()),
            equipment: Vec::with_capacity(plan.equipment.len()),
        };
        for (id, target) in &plan.skills {
            let old = match target {
                Some(value) => self.skills.insert(id.clone(), *value),
                None => self.skills.remove(id),
            };
            undo.skills.push((id.clone(), old));
        }
        for (key, target) in &plan.equipment {
            let slot = self
                .slots
                .iter_mut()
                .find(|s| s.key == *key && !s.unavailable)
                .ok_or("演练中的装备槽无法确认")?;
            let old = std::mem::replace(&mut slot.current, target.clone());
            undo.equipment.push((key.clone(), old));
        }
        Ok(undo)
    }

    /// Called after inspect and removal of no-op edits.
    pub(super) fn rehearse(&self, plan: &Plan) -> Result<Rehearsal> {
        let mut projected = self.clone();
        let undo = projected.stage(plan)?;
        if !projected.inspect(plan)?.is_empty() {
            return Err("培养方案在居民副本中的结果与目标不一致".into());
        }
        let mut tally = BTreeMap::<&str, (u32, u32)>::new();
        for (before, after) in self.slots.iter().zip(&projected.slots) {
            if before.current == after.current {
                continue;
            }
            if let Some(id) = &before.current {
                tally.entry(id).or_default().0 += 1;
            }
            if let Some(id) = &after.current {
                tally.entry(id).or_default().1 += 1;
            }
        }
        let mut stock = Vec::with_capacity(tally.len());
        for (id, (take_off, put_on)) in tally {
            let available = self.items.get(id).ok_or("装备不在本局目录内")?.quantity;
            let reuse = put_on.min(take_off);
            let need = put_on - reuse;
            let missing = available.map(|n| need.saturating_sub(n));
            // A deficit has no resulting nonnegative balance. Do not show
            // it as zero, which is reserved for exactly sufficient stock.
            let remaining = available.and_then(|n| (n + take_off).checked_sub(put_on));
            stock.push(Balance {
                id: id.to_owned(),
                available,
                take_off,
                put_on,
                reuse,
                need,
                missing,
                remaining,
            });
        }
        let occupied = |f: &Frame| f.slots.iter().filter(|s| s.current.is_some()).count();
        let summary = Rehearsal {
            scope: "resident_copy",
            restored: true,
            skills_before: self.skills.len(),
            skills_after: projected.skills.len(),
            occupied_before: occupied(self),
            occupied_after: occupied(&projected),
            stock,
        };
        let redo = projected.stage(&undo)?;
        if &redo != plan || projected.skills != self.skills || projected.slots != self.slots {
            return Err("演练回退后个人技能或装备与原始读取不一致".into());
        }
        Ok(summary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resident_plan::{hash, review, tests::sample, File};
    use serde_json::json;

    #[test]
    fn swap_clear_and_add_on_the_copy_keep_the_original_and_round_trip() {
        let (mut f, plan) = sample();
        f.items.get_mut("old").unwrap().quantity = Some(0);
        f.items.get_mut("new").unwrap().quantity = Some(1);
        let before = hash(&f).unwrap();
        let projected = f.rehearse(&plan).unwrap();
        assert_eq!((projected.skills_before, projected.skills_after), (2, 2));
        assert_eq!(
            (projected.occupied_before, projected.occupied_after),
            (1, 2)
        );
        assert!(projected.restored);
        assert_eq!(projected.stock.len(), 3);
        let by_id = |id: &str| projected.stock.iter().find(|s| s.id == id).unwrap();
        assert_eq!(by_id("new").remaining, Some(0));
        assert_eq!(by_id("new").missing, Some(0));
        assert_eq!(by_id("old").remaining, Some(1));
        assert_eq!(by_id("ring").remaining, None);
        assert_eq!(by_id("ring").missing, None);
        assert_eq!(hash(&f).unwrap(), before);
        let mut clear = plan;
        clear.skills.clear();
        clear.equipment = vec![("helmet".into(), None)];
        let empty = f.rehearse(&clear).unwrap();
        assert_eq!(empty.occupied_after, 0);
        assert_eq!(empty.stock[0].need, 0);
        assert_eq!(empty.stock[0].remaining, Some(1));
    }

    #[test]
    fn duplicate_requests_use_one_pool_and_moving_an_accessory_needs_no_second_copy() {
        let (mut f, mut plan) = sample();
        f.items.get_mut("ring").unwrap().quantity = Some(1);
        plan.equipment[0] = ("item_1".into(), Some("ring".into()));
        let both = f.rehearse(&plan).unwrap();
        assert_eq!(both.stock.len(), 1);
        let ring = &both.stock[0];
        assert_eq!(
            (ring.put_on, ring.need, ring.missing, ring.remaining),
            (2, 2, Some(1), None)
        );
        f.slots[0].current = Some("ring".into());
        f.items.get_mut("ring").unwrap().quantity = Some(0);
        plan.equipment[0].1 = None;
        let moving = f.rehearse(&plan).unwrap();
        let ring = &moving.stock[0];
        assert_eq!(
            (ring.take_off, ring.put_on, ring.reuse, ring.need),
            (1, 1, 1, 0)
        );
        assert_eq!((ring.missing, ring.remaining), (Some(0), Some(0)));
        plan.equipment.reverse();
        assert_eq!(moving, f.rehearse(&plan).unwrap());
    }

    #[test]
    fn no_partial_inventory_for_unknown_missing_or_overflowing_balances() {
        let (mut f, mut plan) = sample();
        assert!(f.rehearse(&plan).unwrap().inventory_changes().is_none());
        plan.equipment.pop();
        for (old, new, allowed) in [
            (1, 0, false),
            (2_000_000_000, 1, false),
            (1, 2_000_000_001, false),
            (1_999_999_999, 1, true),
        ] {
            f.items.get_mut("old").unwrap().quantity = Some(old);
            f.items.get_mut("new").unwrap().quantity = Some(new);
            let changes = f.rehearse(&plan).unwrap().inventory_changes();
            assert_eq!(changes.is_some(), allowed);
            if let Some(delta) = changes {
                assert_eq!(delta.len(), 2);
                assert_eq!(delta[0].after, 0);
                assert_eq!(delta[1].after, 2_000_000_000);
            }
        }
    }

    #[test]
    fn only_relevant_stock_invalidates_export_and_stock_never_enters_the_plan() {
        let (mut f, mut plan) = sample();
        plan.equipment.pop();
        let stamp = hash(&("worker", &f)).unwrap();
        let preview = |f: &Frame| review("worker", &stamp, 5, f, plan.clone(), None).unwrap();
        let first = preview(&f);
        f.items.get_mut("ring").unwrap().quantity = Some(8);
        assert_eq!(preview(&f), first);
        f.items.get_mut("new").unwrap().quantity = Some(0);
        let updated = preview(&f);
        assert_eq!(updated["stamp"], first["stamp"]);
        assert_ne!(updated["revision"], first["revision"]);
        assert_eq!(updated["rehearsal"]["stock"][0]["missing"], 1);
        let err = review(
            "worker",
            &stamp,
            5,
            &f,
            plan.clone(),
            first["revision"].as_str(),
        )
        .unwrap_err();
        assert!(err.contains("重新核对"));
        let exported = json!(File::new(plan).unwrap());
        assert_eq!(exported["changes"], first["plan"]);
        let text = exported.to_string();
        for key in ["quantity", "available", "missing", "stock", "resident_copy"] {
            assert!(!text.contains(key));
        }
    }
}
