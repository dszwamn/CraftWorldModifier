use super::*;
use crate::resident_plan::{hash, tests::sample};

fn sample_plan() -> (Frame, Plan) {
    let (mut f, mut p) = sample();
    for (id, n) in [("old", 0), ("new", 2), ("ring", 1)] {
        f.items.get_mut(id).unwrap().quantity = Some(n);
    }
    p.skills = vec![("miner".into(), Some(0.0)), ("cook".into(), Some(12.125))];
    (f, p)
}
fn pending() -> Pending {
    let (f, plan) = sample_plan();
    let stamp = hash(&("d", &f)).unwrap();
    let r = review("d", &stamp, 9, &f, plan.clone(), None).unwrap();
    Pending {
        token: "once".into(),
        pid: 9,
        name_key: "d".into(),
        stamp,
        revision: r["revision"].as_str().unwrap().into(),
        batch: prepare(&f, &plan).unwrap(),
        plan,
    }
}

struct Fake {
    state: State,
    writes: Vec<Action>,
    reject: Vec<usize>,
    diverge: Option<usize>,
    offline: Option<usize>,
}
impl Fake {
    fn new(batch: &Batch) -> Self {
        Self {
            state: batch.initial.clone(),
            writes: vec![],
            reject: vec![],
            diverge: None,
            offline: None,
        }
    }
}
impl Resident for Fake {
    fn read(&mut self) -> Result<State> {
        if self.offline == Some(self.writes.len()) {
            return Err("已换档".into());
        }
        Ok(self.state.clone())
    }
    fn change(&mut self, action: &Action, from: &State, to: &State) -> Result<()> {
        assert_eq!(&self.state, from);
        self.writes.push(action.clone());
        if self.reject.contains(&self.writes.len()) {
            return Err("失败".into());
        }
        match action {
            Action::Skill(id) => {
                if let Some(&n) = to.skills.get(id) {
                    self.state.skills.insert(id.clone(), n);
                } else {
                    self.state.skills.remove(id);
                }
            }
            Action::Gear => self.state.gear = to.gear.clone(),
            Action::Stock => self.state.stock = to.stock.clone(),
        }
        if self.diverge == Some(self.writes.len()) {
            self.state.gear.insert("boots".into(), 99);
        }
        Ok(())
    }
}

#[test]
fn confirmed_combination_returns_old_gear_debits_consumed_items_and_leaves_other_slots() {
    let b = pending().batch;
    let mut f = Fake::new(&b);
    let r = b.execute(&mut f);
    assert_eq!(r["ok"], true);
    assert_eq!(r["changed"], 4);
    assert_eq!(f.state.skills["miner"], 0.);
    assert_eq!(f.state.skills["cook"], 12.125);
    assert_eq!(f.state.gear["helmet"], 2);
    assert_eq!(f.state.gear["item_2"], 3);
    assert_eq!(f.state.gear["item_1"], -1);
    assert_eq!(f.state.gear.len(), 8);
    for (k, n) in [("new", 1), ("old", 1), ("ring", 0)] {
        assert_eq!(f.state.stock[k].1, n)
    }
}

#[test]
fn failed_gear_or_skill_restores_only_verified_steps_in_reverse() {
    let b = pending().batch;
    for stop in 1..=4 {
        let mut f = Fake::new(&b);
        f.reject = vec![stop];
        let r = b.execute(&mut f);
        assert_eq!(r["ok"], false);
        assert_eq!(r["verified"], stop - 1);
        assert_eq!(r["restored"], stop > 1);
        assert_eq!(f.state, b.initial);
        assert!(f.writes[..stop - 1].iter().rev().eq(&f.writes[stop..]));
    }
    let mut f = Fake::new(&b);
    f.reject = vec![4, 5];
    let r = b.execute(&mut f);
    assert_eq!(r["restored"], false);
    assert_eq!(r["executed"], true);
    assert!(r["error"].as_str().unwrap().contains("恢复未确认"));
    assert_eq!(f.writes.len(), 5);
}

#[test]
fn never_overwrites_external_changes_or_retries_after_lost_read() {
    let b = pending().batch;
    for lost in [true, false] {
        let mut f = Fake::new(&b);
        if lost {
            f.offline = Some(3)
        } else {
            f.diverge = Some(3)
        }
        let r = b.execute(&mut f);
        assert_eq!(r["ok"], false);
        assert_eq!(r["restored"], false);
        assert_eq!(r["retry_safe"], false);
        assert_eq!(f.writes.len(), 3);
    }
    let mut f = Fake::new(&b);
    f.state.stock.get_mut("ring").unwrap().1 = 0;
    assert_eq!(b.execute(&mut f)["executed"], false);
    assert!(f.writes.is_empty());
}

#[test]
fn review_binds_worker_numbering_supply_and_only_one_confirmation() {
    let (mut frame, _) = sample_plan();
    let p = pending();
    p.recheck(&frame).unwrap();
    frame.items.get_mut("new").unwrap().quantity = Some(3);
    assert!(p.recheck(&frame).is_err());
    frame.items.get_mut("new").unwrap().quantity = Some(2);
    frame.items.get_mut("new").unwrap().index = Some(5);
    assert!(p.recheck(&frame).is_err());
    let rev = p.revision.clone();
    let last = Mutex::new(Some(p));
    for (k, pid, id, r, n) in [
        ("other", 9, "d", rev.as_str(), 4),
        ("once", 8, "d", &rev, 4),
        ("once", 9, "x", &rev, 4),
        ("once", 9, "d", "bad", 4),
        ("once", 9, "d", &rev, 3),
    ] {
        assert!(claim(&last, k, pid, id, r, n).is_err());
    }
    assert!(claim(&last, "once", 9, "d", &rev, 4).is_ok());
    assert!(claim(&last, "once", 9, "d", &rev, 4).is_err());
}

#[test]
fn unknown_or_short_stock_overflow_and_unresolved_gear_cannot_enter_batch() {
    let (f, p) = sample_plan();
    for (id, q) in [
        ("new", Some(0)),
        ("old", None),
        ("old", Some(2_000_000_000)),
        ("old", Some(99_999)),
        ("new", Some(100_000)),
        ("ring", None),
    ] {
        let mut frame = f.clone();
        frame.items.get_mut(id).unwrap().quantity = q;
        assert!(prepare(&frame, &p).is_err())
    }
    let mut frame = f.clone();
    frame.slots[0].unavailable = true;
    assert!(prepare(&frame, &p).is_err());
    let mut frame = f;
    frame.items.get_mut("new").unwrap().index = None;
    assert!(prepare(&frame, &p).is_err());
}

#[test]
fn moving_an_accessory_keeps_stock_and_an_empty_slot_returns_its_item() {
    let (mut f, mut p) = sample_plan();
    f.slots
        .iter_mut()
        .find(|s| s.key == "item_1")
        .unwrap()
        .current = Some("ring".into());
    f.items.get_mut("ring").unwrap().quantity = Some(0);
    p.skills.clear();
    p.equipment = vec![
        ("item_1".into(), None),
        ("item_2".into(), Some("ring".into())),
    ];
    let b = prepare(&f, &p).unwrap();
    assert_eq!(b.steps.len(), 1);
    let mut fake = Fake::new(&b);
    assert_eq!(b.execute(&mut fake)["ok"], true);
    assert_eq!(fake.state.stock, b.initial.stock);
    p.equipment.pop();
    let b = prepare(&f, &p).unwrap();
    let mut fake = Fake::new(&b);
    assert_eq!(b.execute(&mut fake)["ok"], true);
    assert_eq!(fake.state.stock["ring"].1, 1);
    assert_eq!(fake.state.gear["item_1"], -1);
}

#[test]
fn skill_slot_creation_and_removal_are_isolated_and_preserve_zero() {
    let (f, mut p) = sample_plan();
    for (id, target) in [("logger", Some(0.)), ("cook", None)] {
        p.skills = vec![(id.into(), target)];
        assert!(prepare(&f, &p).is_err());
        let b = prepare(
            &f,
            &Plan {
                skills: p.skills.clone(),
                equipment: vec![],
            },
        )
        .unwrap();
        let mut fake = Fake::new(&b);
        assert_eq!(b.execute(&mut fake)["ok"], true);
        assert_eq!(fake.state.skills.get(id).copied(), target.map(|v| v as f32));
    }
    for n in [1e-100, 12.00000001, 12.] {
        assert!(prepare(
            &f,
            &Plan {
                skills: vec![("miner".into(), Some(n))],
                equipment: vec![]
            }
        )
        .is_err())
    }
}
