use super::{commit_creature_batch, world_session, CreatureSelection};
use ctw_game::{
    creatures::{creature_token, CreatureRow},
    Game,
};
use ctw_memory::{MemError, MemorySource, Result, STEAM_27594712};
use std::{cell::RefCell, collections::BTreeMap};

/// The only writable storage in this test is a copy. The live reader
/// goes out of scope before any batch operation is attempted.
#[derive(Default)]
struct CopyOfRoster {
    bytes: BTreeMap<u32, u8>,
    fail_at: Option<u32>,
    writes: Vec<u32>,
}
impl CopyOfRoster {
    fn put(&mut self, addr: u32, data: &[u8]) {
        for (i, &b) in data.iter().enumerate() {
            self.bytes.insert(addr + i as u32, b);
        }
    }
    fn word(&mut self, addr: u32, value: u32) {
        self.put(addr, &value.to_le_bytes());
    }
}
impl MemorySource for CopyOfRoster {
    fn read_build(&self) -> Option<u32> {
        Some(STEAM_27594712)
    }
    fn read(&self, addr: u32, len: usize) -> Result<Vec<u8>> {
        (0..len)
            .map(|i| {
                self.bytes
                    .get(&(addr + i as u32))
                    .copied()
                    .ok_or(MemError::Unmapped { addr, len })
            })
            .collect()
    }
    fn write(&mut self, addr: u32, data: &[u8]) -> Result<()> {
        self.writes.push(addr);
        if self.fail_at == Some(addr) {
            self.fail_at = None;
            return Err(MemError::Io("injected failure".into()));
        }
        self.read(addr, data.len())?;
        self.put(addr, data);
        Ok(())
    }
}

fn selection(r: &CreatureRow) -> CreatureSelection {
    CreatureSelection {
        entry: format!("0x{:X}", r.entry),
        object: format!("0x{:X}", r.object),
        vtable: format!("0x{:X}", r.vtable_rva),
        id: r.id.into(),
        category: r.category.into(),
        creature_token: creature_token(r),
    }
}

fn verify_batch(mem: &mut CopyOfRoster, base: u32, owner: &world_session::World) {
    let (rows, skipped) = Game::new(mem, base).scan_creatures().unwrap();
    let normal = rows
        .iter()
        .find(|r| r.secure && r.editable && r.category == "monster")
        .unwrap();
    let other = rows
        .iter()
        .find(|r| !r.secure && r.editable && r.category == "other")
        .unwrap();
    let both = [selection(other), selection(normal)];
    let before = mem.bytes.clone();
    let mut stale = both.clone();
    stale[1].creature_token.push('9');
    let err = commit_creature_batch(mem, base, owner, &stale, &Default::default(), |_| Ok(()));
    assert_eq!(err["ok"], false, "{err}");
    assert!(mem.writes.is_empty());
    let mut duplicate = both.clone();
    duplicate[1] = duplicate[0].clone();
    assert_eq!(
        commit_creature_batch(
            mem,
            base,
            owner,
            &duplicate,
            &Default::default(),
            |_| Ok(())
        )["ok"],
        false
    );
    assert!(mem.writes.is_empty());
    // The first target and the first copy of the second target must both roll back.
    mem.fail_at = Some(normal.object + 0x194);
    let failed = commit_creature_batch(mem, base, owner, &both, &Default::default(), |_| Ok(()));
    assert!(mem.fail_at.is_none(), "{failed}");
    assert!(
        failed["ok"] == false && failed["rolled_back"] == true,
        "{failed}"
    );
    assert_eq!(mem.bytes, before);
    let count = std::cell::Cell::new(0);
    let failed = commit_creature_batch(mem, base, owner, &both, &Default::default(), |_| {
        count.set(count.get() + 1);
        if count.get() == 2 {
            Err("world changed".into())
        } else {
            Ok(())
        }
    });
    assert!(
        failed["ok"] == false && failed["rolled_back"] == true,
        "{failed}"
    );
    assert_eq!(mem.bytes, before);
    mem.writes.clear();
    let ok = commit_creature_batch(mem, base, owner, &both, &Default::default(), |_| Ok(()));
    assert!(
        ok["ok"] == true && ok["verified"] == true && ok["zeros"] == 2,
        "{ok}"
    );
    assert_eq!(
        mem.writes,
        vec![
            other.object + 0xe4,
            normal.object + 0x190,
            normal.object + 0x194
        ]
    );
    let (after, still_skipped) = Game::new(mem, base).scan_creatures().unwrap();
    assert_eq!(after.len() + 2, rows.len());
    assert_eq!(skipped, still_skipped);
    let retained: Vec<_> = rows
        .iter()
        .filter(|r| {
            !both
                .iter()
                .any(|pick| creature_token(r) == pick.creature_token)
        })
        .map(|r| (creature_token(r), r.hp))
        .collect();
    assert_eq!(
        retained,
        after
            .iter()
            .map(|r| (creature_token(r), r.hp))
            .collect::<Vec<_>>()
    );
    eprintln!("creature batch copy: rows={} eligible={} positions={} types={} monsters={} other={} unknown={} selected={}/{} unchanged={} stale/partial/late-error passed",
        rows.len(),rows.iter().filter(|r|r.editable).count(),rows.iter().filter(|r|r.position.is_some()).count(),
        rows.iter().map(|r|r.id).collect::<std::collections::HashSet<_>>().len(),
        rows.iter().filter(|r|r.category=="monster").count(),rows.iter().filter(|r|r.category=="other").count(),
        skipped,other.id,normal.id,retained.len());
}

#[test]
fn two_types_are_atomic_including_partial_second_target() {
    let base = 0x400000;
    let mut mem = CopyOfRoster::default();
    for (addr, value) in [
        (base + 0xe9053c, 0x100000),
        (0x100024, 0x110000),
        (0x100028, 0x11000c),
        (base + 0xeb2650, 0x120000),
        (base + 0xe90560, 0x130000),
        (0x130030, 0x120000),
        (0x120468, 0x140000),
        (0x12047c, 100),
        (0x120480, 60),
        (0x120488, 48),
    ] {
        mem.word(addr, value);
    }
    for (i, (object, vt)) in [
        (0x160000, 0xc6d76c),
        (0x170000, 0xc7e000),
        (0x180000, 0xc93674),
    ]
    .into_iter()
    .enumerate()
    {
        let mob = i == 0;
        let component = object + if mob { 0x128 } else { 0x568 };
        let go = object + if mob { 0 } else { 0x4c };
        let tr = object + 0x1000;
        let pos = object + if mob { 0x38 } else { 0x428 };
        for (a, v) in [
            (0x110000 + i as u32 * 4, component),
            (component, base + vt),
            (go + 0x6c, 0x120000),
            (go + 0x28, tr),
            (tr + 4, go),
            (tr + 0x7c, 50 + i as u32),
            (pos, 150f32.to_bits()),
            (pos + 4, 75f32.to_bits()),
        ] {
            mem.word(a, v);
        }
        if mob {
            mem.word(object + 0xe4, 20f32.to_bits());
            mem.word(object + 0xe8, 30f32.to_bits());
        } else {
            for off in [0x190, 0x1c0] {
                mem.put(
                    object + off,
                    &[10f32.to_bits(), 10f32.to_bits(), 0, 0]
                        .into_iter()
                        .flat_map(u32::to_le_bytes)
                        .collect::<Vec<_>>(),
                );
            }
        }
    }
    let owner = world_session::World::new(42, "f".repeat(64)).unwrap();
    verify_batch(&mut mem, base, &owner);
}

struct Capture<'a> {
    reader: &'a ctw_memory::LiveProcess,
    snapshot: RefCell<CopyOfRoster>,
}
impl MemorySource for Capture<'_> {
    fn read_build(&self) -> Option<u32> {
        self.reader.read_build()
    }
    fn read(&self, addr: u32, len: usize) -> Result<Vec<u8>> {
        let data = self.reader.read(addr, len)?;
        self.snapshot.borrow_mut().put(addr, &data);
        Ok(data)
    }
    fn write(&mut self, _: u32, _: &[u8]) -> Result<()> {
        panic!("live reader is immutable")
    }
}

#[test]
#[ignore = "Requires a loaded world with both monster and MobGameObject. Writes only to an isolated copy."]
fn loaded_world_copy() {
    let (mut mem, base, owner) = {
        let mut process = ctw_memory::LiveProcess::attach(super::GAME_EXE).unwrap();
        assert_eq!(process.read_only_build(), Some(STEAM_27594712));
        let owner =
            world_session::World::new(process.pid, world_session::source(&mut process).unwrap())
                .unwrap();
        let base = process.base;
        let mut capture = Capture {
            reader: &process,
            snapshot: Default::default(),
        };
        let rows = Game::new(&mut capture, base).scan_creatures().unwrap().0;
        assert!(rows.len() > 2);
        let saved = capture.snapshot.into_inner();
        owner.check(&mut process).unwrap();
        (saved, base, owner)
    };
    verify_batch(&mut mem, base, &owner);
}

/// Exercise supplemental (fish and fortress) entries on a private copy only.
/// No writes are possible through Capture, and the process is dropped before
/// the first call to the mutation path.
#[test]
#[ignore = "Requires an active world. All changes happen in CopyOfRoster."]
fn extended_roster_copy_only() {
    let (mut mem, base, owner, extra, mut picks) = {
        let mut process = ctw_memory::LiveProcess::attach(super::GAME_EXE).unwrap();
        let owner =
            world_session::World::new(process.pid, world_session::source(&mut process).unwrap())
                .unwrap();
        let base = process.base;
        let extra = crate::pets::animals::batch_roster(&mut process).unwrap();
        let mut capture = Capture {
            reader: &process,
            snapshot: Default::default(),
        };
        let rows = Game::new(&mut capture, base).scan_creatures().unwrap().0;
        for t in extra.values() {
            capture.read(t.hp_addr, 16).unwrap();
        }
        let mut picks = extra.values().map(|v| v.pick.clone()).collect::<Vec<_>>();
        // Mirror a full select-all in 其他, plus any confirmed guests from
        // the other tab. Only the copy below will receive the writes.
        picks.extend(
            rows.iter()
                .filter(|r| r.editable && r.category == "other")
                .map(selection),
        );
        assert!(picks.len() > extra.len());
        let saved = capture.snapshot.into_inner();
        owner.check(&mut process).unwrap();
        (saved, base, owner, extra, picks)
    };
    let report = super::get_creature_list();
    let shown = report["creatures"].as_array().unwrap();
    let other = shown.iter().filter(|v| v["category"] == "other").count();
    let disabled = shown
        .iter()
        .filter(|v| v["editable"] != true)
        .map(|v| v["id"].clone())
        .collect::<Vec<_>>();
    let extras = shown
        .iter()
        .filter(|v| {
            v["entry"]
                .as_str()
                .is_some_and(|e| e.starts_with("observed-"))
        })
        .map(|v| (&v["id"], &v["editable"]))
        .collect::<Vec<_>>();
    eprintln!(
        "ROSTER_ONLY {}",
        serde_json::json!({"total":shown.len(),"other":other,"disabled":disabled,"extras":extras,"prepared":extra.len(),"copy_selected":picks.len(),"copy_other":picks.iter().filter(|p|p.category=="other").count(),"submitted":0})
    );
    assert!(!extra.is_empty());
    let before = mem.bytes.clone();
    let mut rejected = picks.clone();
    rejected[0].creature_token.push('x');
    let mut duplicate = picks.clone();
    duplicate.push(picks[0].clone());
    let mut swapped = picks.clone();
    swapped[0].category = "pet".into();
    for invalid in [rejected, duplicate, swapped] {
        let res = commit_creature_batch(&mut mem, base, &owner, &invalid, &extra, |_| Ok(()));
        assert_eq!(res["ok"], false);
        assert_eq!(mem.bytes, before);
        assert!(mem.writes.is_empty());
    }
    picks.reverse();
    mem.fail_at = Some(extra[&picks.last().unwrap().entry].hp_addr + 4);
    let failed = commit_creature_batch(&mut mem, base, &owner, &picks, &extra, |_| Ok(()));
    assert_eq!(failed["ok"], false);
    assert_eq!(failed["rolled_back"], true);
    assert!(mem.fail_at.is_none(), "{failed}");
    assert_eq!(mem.bytes, before);
    let actual = commit_creature_batch(&mut mem, base, &owner, &picks, &extra, |_| Ok(()));
    assert_eq!(actual["ok"], true, "{actual}");
    assert_eq!(actual["zeros"].as_u64(), Some(picks.len() as u64));
    let g = Game::new(&mut mem, base);
    for target in extra.values() {
        assert_eq!(
            g.read_secure_float(target.hp_addr, 0., 10000., 0.05),
            Some(0.)
        );
    }
}
