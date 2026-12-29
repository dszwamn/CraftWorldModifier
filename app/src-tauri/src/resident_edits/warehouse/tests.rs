use super::*;

#[test]
#[ignore = "single-player read-only roster and bag preview; no transfers"]
fn current_pack_preview_only() {
    let mut p = LiveProcess::attach(crate::GAME_EXE).unwrap();
    let scan = crate::read_dwarves_from(&mut p);
    let owner = Owner {
        pid: p.pid,
        roster_key: scan.roster_key.clone().unwrap(),
        world_session: scan.world_session.clone().unwrap(),
    };
    let mut view = preview_bag_warehouse(
        owner,
        Scope {
            all: true,
            indices: vec![],
            include_equipment: false,
        },
    );
    view.as_object_mut().unwrap().remove("world_session");
    view.as_object_mut().unwrap().remove("roster_key");
    println!("BAGS_ONLY {}", view);
    assert_eq!(view["ok"], true);
    assert_eq!(view["preview"], true);
}

// Redacted item IDs and counts only, from the supplied v0.1.0 snapshot.
// Addresses, resident names and process identifiers below are all synthetic.
use super::transaction::{commit, Stock};
use ctw_memory::{MemError, MockMemory};
use std::cell::{Cell, RefCell};
const BASE: u32 = 0x400000;
fn worker(index: i32, ids: &[i32]) -> Bag {
    let worker = 0x21000000 + index as u32 * 0x10000;
    let begin = worker + 0x4000;
    Bag {
        index,
        address: worker,
        label: format!("居民 {index}"),
        pack: Contents {
            begin,
            end: begin + 4 * ids.len() as u32,
            cap: begin + 1024,
            capacity: 3,
            ids: ids.to_vec(),
        },
        equipped: [-1; 8],
    }
}
fn supply(id: i32, key: &str, category: i32, count: i32) -> Supply {
    Supply {
        id,
        key: key.into(),
        title: key.into(),
        slot: 0x20000000 + id as u32 * 512,
        category,
        count,
    }
}
fn sample() -> Load {
    let mut rows = vec![
        worker(0, &[40, 223, 40]),
        worker(1, &[49, 224, 40]),
        worker(2, &[]),
        worker(3, &[347, 97, 21]),
        worker(4, &[21, 87, 40]),
        worker(5, &[2279, 1840, 2271]),
        worker(6, &[29, 40, 300]),
        worker(8, &[300, 40, 21]),
        worker(9, &[1463, 40, 29]),
        worker(10, &[385, 29, 21]),
        worker(11, &[1848, 21, 223]),
        worker(12, &[]),
    ];
    rows[5].equipped[..3].copy_from_slice(&[2279, 1840, 2271]);
    let mut items: Items = [
        supply(21, "brains", 8, 515),
        supply(40, "cabels", 8, 43),
        supply(49, "mithril_ingot", 8, 4),
        supply(223, "garland", 8, 15),
        supply(224, "christmas_wreath", 8, 7),
        supply(300, "gingerbread_cookies", 8, 76),
        supply(1463, "blueberries", 8, 19),
        supply(29, "money", 8, 300),
    ]
    .into_iter()
    .map(|s| (s.id, s))
    .collect();
    for id in [347, 97, 87, 2279, 1840, 2271, 385, 1848] {
        items.insert(id, supply(id, &format!("gear_{id}"), 1, 0));
    }
    Load {
        owner: Owner {
            pid: 21,
            world_session: "a".repeat(64),
            roster_key: "b".repeat(64),
        },
        catalog: "c".repeat(64),
        scope: Scope {
            all: true,
            indices: vec![],
            include_equipment: false,
        },
        bags: rows,
        skipped: vec!["英雄".into()],
        items,
    }
}
struct Frame {
    mem: MockMemory,
    writes: usize,
    fail: Option<u32>,
}
impl MemorySource for Frame {
    fn read_build(&self) -> Option<u32> {
        Some(STEAM_27594712)
    }
    fn read(&self, at: u32, n: usize) -> ctw_memory::Result<Vec<u8>> {
        self.mem.read(at, n)
    }
    fn write(&mut self, at: u32, b: &[u8]) -> ctw_memory::Result<()> {
        self.writes += 1;
        if self.fail == Some(at) {
            self.fail = None;
            self.mem.write(at, &b[..b.len() / 2])?;
            return Err(MemError::Unmapped {
                addr: at,
                len: b.len(),
            });
        }
        self.mem.write(at, b)
    }
}
struct Depot {
    counts: RefCell<BTreeMap<i32, i32>>,
    fail: Cell<bool>,
}
impl Stock<Frame> for Depot {
    fn matches(&self, _: &mut Frame, rows: &[StockChange], after: bool) -> Result<()> {
        let m = self.counts.borrow();
        if rows
            .iter()
            .all(|r| m[&r.item.id] == r.item.count + if after { r.add } else { 0 })
        {
            Ok(())
        } else {
            Err(DIFFERENT.into())
        }
    }
    fn update(&self, m: &mut Frame, rows: &[StockChange], reverse: bool) -> Result<()> {
        self.matches(m, rows, reverse)?;
        let mut q = self.counts.borrow_mut();
        for row in rows {
            q.insert(
                row.item.id,
                row.item.count + if reverse { 0 } else { row.add },
            );
        }
        if self.fail.replace(false) {
            return Err("mock failed readback".into());
        }
        Ok(())
    }
}
fn fixture(s: &Load) -> (Frame, Depot) {
    let mut m = MockMemory::new();
    for a in &s.bags {
        let mut data = vec![0u8; 0x820];
        data[0x1e8..0x1ec].copy_from_slice(&3i32.to_le_bytes());
        for (i, offset) in [0x7bc, 0x7a4, 0x7b0, 0x7ac, 0x7b8, 0x7a8, 0x7c0, 0x7b4]
            .into_iter()
            .enumerate()
        {
            data[offset..offset + 4].copy_from_slice(&a.equipped[i].to_le_bytes());
        }
        for (i, v) in [a.pack.begin, a.pack.end, a.pack.cap]
            .into_iter()
            .enumerate()
        {
            data[0x780 + i * 4..0x784 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
        let mut bag = vec![0x55u8; 1024];
        for (i, id) in a.pack.ids.iter().enumerate() {
            bag[i * 4..4 + i * 4].copy_from_slice(&id.to_le_bytes())
        }
        m.map(a.address, data).map(a.pack.begin, bag);
    }
    let depot = Depot {
        counts: RefCell::new(s.items.values().map(|v| (v.id, v.count)).collect()),
        fail: Cell::new(false),
    };
    (
        Frame {
            mem: m,
            writes: 0,
            fail: None,
        },
        depot,
    )
}
fn all(s: &Load) -> Transfer {
    s.select(vec![21, 40, 49, 223, 224, 300, 1463], &ItemLocks::default())
        .unwrap()
}
fn check_kept(f: &mut Frame, s: &Load) {
    for b in &s.bags {
        let mut g = Game::new(f, BASE);
        assert_eq!(worn(&mut g, b.address).unwrap(), b.equipped);
        assert_eq!(contents(&g, b.address).unwrap(), b.pack);
    }
}

#[test]
fn excluding_coins_matches_original_7_stock_rows_and_restores_exact_order() {
    let s = sample();
    let (mut f, db) = fixture(&s);
    let plan = all(&s);
    assert_eq!(plan.units(), 19);
    assert_eq!(plan.bags.len(), 9);
    let before = db.counts.borrow().clone();
    commit(&mut f, BASE, &plan, false, &db).unwrap();
    for (id, n) in [
        (21, 520),
        (40, 50),
        (49, 5),
        (223, 17),
        (224, 8),
        (300, 78),
        (1463, 20),
        (29, 300),
    ] {
        assert_eq!(db.counts.borrow()[&id], n);
    }
    let kept = [
        vec![],
        vec![],
        vec![],
        vec![347, 97],
        vec![87],
        vec![2279, 1840, 2271],
        vec![29],
        vec![],
        vec![29],
        vec![385, 29],
        vec![1848],
        vec![],
    ];
    for (a, want) in s.bags.iter().zip(kept) {
        let mut g = Game::new(&mut f, BASE);
        assert_eq!(contents(&g, a.address).unwrap().ids, want);
        assert_eq!(worn(&mut g, a.address).unwrap(), a.equipped);
    }
    assert!(commit(&mut f, BASE, &plan, false, &db).is_err());
    commit(&mut f, BASE, &plan, true, &db).unwrap();
    assert_eq!(*db.counts.borrow(), before);
    check_kept(&mut f, &s);
    assert!(commit(&mut f, BASE, &plan, true, &db).is_err());
}
#[test]
fn protects_equipped_unrecognized_and_excluded_categories() {
    let mut s = sample();
    let locks = ItemLocks::default();
    assert!(s.select(vec![347], &locks).is_err());
    s.scope.include_equipment = true;
    for id in [2279, 1840, 2271, 55555] {
        assert!(s.select(vec![id], &locks).is_err());
    }
    assert_eq!(s.select(vec![347], &locks).unwrap().units(), 1);
    s.bags = vec![worker(0, &[21, 224, 21, -12, 99999, 29])];
    let t = s.select(vec![21], &locks).unwrap();
    assert_eq!(t.bags[0].kept, [224, -12, 99999, 29]);
    assert_eq!(t.units(), 2);
    assert!(s.select(vec![21, 21], &locks).is_err());
    assert!(s.select(vec![], &locks).is_err());
}

#[test]
fn rollback_includes_the_partly_updated_bag_and_preserves_stock() {
    let s = sample();
    let plan = all(&s);
    for point in [
        Some(s.bags[4].pack.begin),
        Some(s.bags[6].address + 0x784),
        None,
    ] {
        let (mut f, db) = fixture(&s);
        let before = db.counts.borrow().clone();
        f.fail = point;
        db.fail.set(point.is_none());
        assert!(commit(&mut f, BASE, &plan, false, &db).is_err());
        assert!(f.writes > 0);
        assert!(f.fail.is_none());
        check_kept(&mut f, &s);
        assert_eq!(*db.counts.borrow(), before);
    }
}
#[test]
fn refuse_consumed_stock_or_new_pickups_during_undo() {
    let s = sample();
    let plan = all(&s);
    for i in 0..3 {
        let (mut f, db) = fixture(&s);
        commit(&mut f, BASE, &plan, false, &db).unwrap();
        let n = f.writes;
        match i {
            0 => *db.counts.borrow_mut().get_mut(&40).unwrap() -= 1,
            1 => f
                .mem
                .write(s.bags[3].pack.begin, &91i32.to_le_bytes())
                .unwrap(),
            _ => f
                .mem
                .write(s.bags[1].address + 0x7a4, &30i32.to_le_bytes())
                .unwrap(),
        }
        assert!(commit(&mut f, BASE, &plan, true, &db).is_err());
        assert_eq!(f.writes, n);
    }
}
#[test]
fn preflight_stops_before_first_write_on_roster_gear_or_bag_drift() {
    let s = sample();
    let plan = all(&s);
    let d = &s.bags[10];
    for at in [d.address + 0x784, d.address + 0x7a8, d.pack.begin] {
        let (mut f, db) = fixture(&s);
        f.mem.write(at, &87i32.to_le_bytes()).unwrap();
        assert!(commit(&mut f, BASE, &plan, false, &db).is_err());
        assert_eq!(f.writes, 0);
    }
}
#[test]
fn tickets_expire_and_are_never_reused() {
    let s = sample();
    let owner = s.owner.clone();
    for i in 0..4 {
        let mut key = owner.clone();
        if i == 0 {
            key.pid += 1
        }
        if i == 1 {
            key.roster_key = "x".repeat(64);
        }
        let mut at = Instant::now();
        if i == 2 {
            at -= Duration::from_secs(61)
        }
        let mut book = Book {
            pending: Some(Review {
                ticket: 41,
                at,
                load: s.clone(),
            }),
            last: None,
        };
        assert!(book.take(&key, 41).is_ok() == (i == 3));
        assert!(book.take(&owner, 41).is_err());
    }
}
#[test]
fn blocked_or_over_limit_never_alters_a_bag_and_zero_stock_is_valid() {
    let mut s = sample();
    let mut locks = ItemLocks::default();
    locks.targets.insert("brains".into(), 515);
    assert!(s.select(vec![21], &locks).is_err());
    s.items.get_mut(&40).unwrap().count = MAX_QTY - 6;
    assert!(s.select(vec![40], &locks).is_err());
    s.items.get_mut(&223).unwrap().count = 0;
    let (mut f, db) = fixture(&s);
    commit(
        &mut f,
        BASE,
        &s.select(vec![223], &locks).unwrap(),
        false,
        &db,
    )
    .unwrap();
    assert_eq!(db.counts.borrow()[&223], 2);
}

#[test]
fn wallet_receives_bag_coins_once_and_undo_restores_each_bag() {
    let mut s = sample();
    let mut locks = ItemLocks::default();
    s.items.get_mut(&29).unwrap().category = 0;
    let preview = s.preview(&locks, 22);
    let coin = preview["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["key"] == "money")
        .unwrap();
    assert_eq!(coin["count"], 3);
    assert_eq!(coin["equipment"], false);
    let (mut f, db) = fixture(&s);
    let t = s
        .select(vec![29, 21, 40, 49, 223, 224, 300, 1463], &locks)
        .unwrap();
    assert_eq!(t.units(), 22);
    assert_eq!(t.stock.len(), 8);
    commit(&mut f, BASE, &t, false, &db).unwrap();
    assert_eq!(db.counts.borrow()[&29], 303);
    assert!(t.bags.iter().all(|b| !b.kept.contains(&29)));
    assert!(commit(&mut f, BASE, &t, false, &db).is_err());
    db.counts.borrow_mut().insert(29, 302);
    assert!(commit(&mut f, BASE, &t, true, &db).is_err());
    db.counts.borrow_mut().insert(29, 303);
    commit(&mut f, BASE, &t, true, &db).unwrap();
    assert_eq!(db.counts.borrow()[&29], 300);
    check_kept(&mut f, &s);
    assert_eq!(s.select(vec![29], &locks).unwrap().units(), 3);
    locks.targets.insert("money".into(), 300);
    assert!(s.select(vec![29], &locks).is_err());
    assert!(s.select(vec![21], &locks).is_ok());
    locks.targets.clear();
    s.items.get_mut(&29).unwrap().count = MAX_QTY - 2;
    assert!(s.select(vec![29], &locks).is_err());
}
