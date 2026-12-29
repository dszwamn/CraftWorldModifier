use super::roster::{Actor, Identity, List, Origin};
use super::run::{begin, needs_work, step, Access};
use super::stats::{Changes, Edit, Stats, HP, MAX, SCALE};
use super::*;
use ctw_memory::{MemError, MockMemory};
use std::time::Duration;
const A: u32 = 0x104000;
const B: u32 = 0x107000;
fn world() -> World {
    World::new(1, "a".repeat(64)).unwrap()
}
fn preset() -> Changes {
    Changes {
        scale: Some(4.),
        max_hp: Some(200.),
        fill: true,
        seconds: 60,
        ..Default::default()
    }
}
fn base() -> Stats {
    Stats {
        hp: 7.2,
        max_hp: 20.,
        scale: 0.7,
    }
}
fn animal(obj: u32, n: u32, s: Stats) -> Actor {
    Actor {
        identity: Identity {
            obj,
            serial: n,
            key: format!("{n:064x}"),
            transform: obj + 0x900,
            vtable: 42,
            id: "goblin".into(),
            origin: Origin::Registry,
        },
        col: 28,
        row: 7,
        stats: s,
    }
}
fn list(rows: Vec<Actor>) -> List {
    List {
        rows,
        skipped: 0,
        actors: Vec::new(),
    }
}
fn prepare(rows: Vec<Actor>, spec: Changes) -> Review {
    let keys = rows.iter().map(|a| a.identity.key.clone()).collect();
    Review::prepare(world(), list(rows), keys, spec, 1).unwrap()
}
#[derive(Default)]
struct Simulation {
    m: MockMemory,
    ids: HashMap<u32, Identity>,
    writes: Vec<u32>,
    fail_at: Option<u32>,
    changed_world: bool,
}
impl MemorySource for Simulation {
    fn read_build(&self) -> Option<u32> {
        Some(STEAM_27594712)
    }
    fn read(&self, addr: u32, n: usize) -> ctw_memory::Result<Vec<u8>> {
        self.m.read(addr, n)
    }
    fn write(&mut self, addr: u32, b: &[u8]) -> ctw_memory::Result<()> {
        self.writes.push(addr);
        if self.fail_at == Some(addr) {
            self.fail_at = None;
            return Err(MemError::Io("test failed field".into()));
        }
        self.m.write(addr, b)
    }
}
impl Simulation {
    fn new(rows: &[Actor]) -> Self {
        let mut s = Self::default();
        for r in rows {
            let obj = r.identity.obj;
            s.ids.insert(obj, r.identity.clone());
            s.m.map(obj, vec![0x53; 0x618]);
            s.m.write(obj + SCALE, &r.stats.scale.to_le_bytes())
                .unwrap();
            pets::write_secure_pair(&mut s.m, obj + HP, r.stats.hp).unwrap();
            pets::write_secure_pair(&mut s.m, obj + MAX, r.stats.max_hp).unwrap();
        }
        s
    }
}
impl Access for Simulation {
    fn observe(&mut self, ids: &[&Identity]) -> Result<Vec<Option<Stats>>> {
        if self.changed_world {
            return Err(STALE.into());
        }
        Ok(ids
            .iter()
            .map(|&id| {
                (self.ids.get(&id.obj) == Some(id))
                    .then(|| {
                        if id.origin == Origin::Life {
                            life::read(&self.m, id.obj)
                        } else {
                            stats::read(&self.m, id.obj)
                        }
                    })
                    .flatten()
            })
            .collect())
    }
    fn commit(&mut self, edits: &[Edit]) -> Result<()> {
        stats::commit(self, edits)
    }
}
fn prepare_pair(spec: Changes) -> (Simulation, Job) {
    let animals = vec![
        animal(A, 41, base()),
        animal(
            B,
            52,
            Stats {
                hp: 3.,
                max_hp: 4.,
                scale: 1.2,
            },
        ),
    ];
    (
        Simulation::new(&animals),
        Job::new(1, prepare(animals, spec)),
    )
}

#[test]
fn roundtrip_only_touches_requested_fields_and_honors_individual_originals() {
    let (mut sim, job) = prepare_pair(preset());
    let before = sim.m.snapshot();
    let mut watches = begin(&mut sim, &job).unwrap();
    let target = Stats {
        scale: 4.,
        hp: 200.,
        max_hp: 200.,
    };
    assert_eq!(stats::read(&sim, A), Some(target));
    assert_eq!(stats::read(&sim, B), Some(target));
    assert!(sim.writes.iter().all(
        |&p| [A, B].iter().any(|&b| [SCALE, HP, MAX, HP + 4, MAX + 4]
            .iter()
            .any(|&o| p == b + o))
    ));
    assert!(!needs_work(&mut sim, &watches).unwrap());
    pets::write_secure_pair(&mut sim.m, A + HP, 17.).unwrap();
    sim.writes.clear();
    assert!(needs_work(&mut sim, &watches).unwrap());
    step(&mut sim, &mut watches, &job, false).unwrap();
    assert_eq!(sim.writes, [A + HP, A + HP + 4]);
    assert_eq!(stats::read(&sim, A), Some(target));
    step(&mut sim, &mut watches, &job, true).unwrap();
    assert_eq!(sim.m.snapshot(), before);
}
#[test]
fn scale_only_never_heals_or_writes_speed_and_relative_does_not_compound() {
    let (mut sim, job) = prepare_pair(Changes {
        relative: true,
        scale: Some(2.),
        ..Default::default()
    });
    let mut watches = begin(&mut sim, &job).unwrap();
    pets::write_secure_pair(&mut sim.m, A + HP, 1.).unwrap();
    for _ in 0..4 {
        step(&mut sim, &mut watches, &job, false).unwrap()
    }
    assert_eq!(stats::read(&sim, A).unwrap().scale, 1.4);
    assert_eq!(stats::read(&sim, B).unwrap().scale, 2.4);
    step(&mut sim, &mut watches, &job, true).unwrap();
    assert!(sim.writes.iter().all(|&p| p == A + SCALE || p == B + SCALE));
    assert_eq!(stats::read(&sim, A).unwrap(), Stats { hp: 1., ..base() });
}
#[test]
fn a_partial_second_copy_failure_rewinds_the_entire_batch_in_reverse() {
    for offset in [SCALE, HP, HP + 4, MAX, MAX + 4] {
        let (mut sim, job) = prepare_pair(preset());
        let before = sim.m.snapshot();
        sim.fail_at = Some(B + offset);
        assert!(begin(&mut sim, &job).is_err());
        assert_eq!(sim.m.snapshot(), before);
    }
}
#[test]
fn lost_and_recycled_identity_are_not_resurrected_or_restored() {
    for recycled in [true, false] {
        let (mut sim, job) = prepare_pair(preset());
        let mut active = begin(&mut sim, &job).unwrap();
        if recycled {
            sim.ids.get_mut(&A).unwrap().serial += 1
        } else {
            pets::write_secure_pair(&mut sim.m, A + HP, 0.).unwrap()
        }
        let snapshot = sim.m.read(A, 0x618).unwrap();
        sim.writes.clear();
        step(&mut sim, &mut active, &job, false).unwrap();
        step(&mut sim, &mut active, &job, true).unwrap();
        assert_eq!(sim.m.read(A, 0x618).unwrap(), snapshot);
        assert_eq!(sim.ids.len(), 2);
        assert_eq!(job.view()["lost"], json!([41]));
        assert_eq!(job.view()["restored"], 1);
        assert!(sim.writes.iter().all(|&p| p >= B));
    }
}
#[test]
fn new_world_drops_authority_for_maintenance_and_cleanup() {
    let (mut sim, job) = prepare_pair(preset());
    let mut active = begin(&mut sim, &job).unwrap();
    sim.changed_world = true;
    sim.writes.clear();
    assert!(step(&mut sim, &mut active, &job, false).is_err());
    assert!(step(&mut sim, &mut active, &job, true).is_err());
    assert_eq!(job.view()["restored"], 0);
    assert!(sim.writes.is_empty());
}
#[test]
fn preview_rejects_bad_input_and_unknown_or_duplicate_targets() {
    let row = animal(A, 9, base());
    for spec in [
        Changes::default(),
        Changes {
            scale: Some(f32::NAN),
            ..preset()
        },
        Changes {
            scale: Some(21.),
            ..preset()
        },
        Changes {
            scale: Some(0.04),
            ..preset()
        },
        Changes {
            hp: Some(0.),
            fill: false,
            ..preset()
        },
        Changes {
            hp: Some(0.8),
            ..preset()
        },
        Changes {
            hp: Some(99.),
            fill: false,
            max_hp: Some(50.),
            ..preset()
        },
        Changes {
            max_hp: Some(1.),
            fill: false,
            ..preset()
        },
        Changes {
            max_hp: Some(f32::INFINITY),
            ..preset()
        },
        Changes {
            seconds: 86401,
            ..preset()
        },
    ] {
        assert!(Review::prepare(
            world(),
            list(vec![row.clone()]),
            vec![row.identity.key.clone()],
            spec,
            1
        )
        .is_err());
    }
    assert!(serde_json::from_value::<Changes>(json!({"seconds":5,"speed":2.})).is_err());
    assert!(
        serde_json::from_value::<Changes>(json!({"seconds":5,"address":"test","scale":1.}))
            .is_err()
    );
    for keys in [
        vec![],
        vec!["view-1".to_string()],
        vec![row.identity.key.clone(); 2],
    ] {
        assert!(Review::prepare(world(), list(vec![row.clone()]), keys, preset(), 1).is_err());
    }
}
#[test]
fn only_the_bound_review_can_start_and_the_clock_is_monotonic() {
    let mut r = prepare(vec![animal(A, 41, base())], preset());
    let other = World::new(9, "b".repeat(64)).unwrap();
    let k = r.key.clone();
    assert!(r.confirm(&k, &world(), 1, true).is_ok());
    assert!(r.confirm(&k, &other, 1, true).is_err());
    assert!(r.confirm(&k, &world(), 1, false).is_err());
    assert!(r.confirm("unrelated", &world(), 1, true).is_err());
    assert!(r.confirm(&k, &world(), 2, true).is_err());
    r.created -= Duration::from_secs(95);
    assert!(r.confirm(&k, &world(), 1, true).is_err());
    let since = Some(Instant::now() - Duration::from_secs(3));
    assert!(expired(since, 3));
    assert!(!expired(since, 0));
    assert!(!expired(since, 10));
}
#[test]
fn nothing_is_committed_on_cancel_or_failed_initial_identity() {
    let (mut sim, job) = prepare_pair(preset());
    sim.ids.get_mut(&B).unwrap().serial += 1;
    assert!(begin(&mut sim, &job).is_err());
    assert!(sim.writes.is_empty());
    sim.ids.get_mut(&B).unwrap().serial -= 1;
    job.stop.store(true, Ordering::Release);
    assert!(begin(&mut sim, &job).is_err());
    assert!(sim.writes.is_empty());
}
#[test]
fn health_only_snapshots_the_actual_start_and_does_not_change_maximum_or_scale() {
    let (mut sim, job) = prepare_pair(Changes {
        fill: true,
        ..Default::default()
    });
    pets::write_secure_pair(&mut sim.m, A + HP, 5.).unwrap();
    let before = sim.m.snapshot();
    let mut watch = begin(&mut sim, &job).unwrap();
    assert_eq!(stats::read(&sim, A).unwrap().hp, 20.);
    assert_eq!(stats::read(&sim, B).unwrap().hp, 4.);
    step(&mut sim, &mut watch, &job, true).unwrap();
    assert_eq!(sim.m.snapshot(), before);
}
#[test]
fn reducing_the_ceiling_preserves_damage_and_never_leaves_excess_life() {
    let (mut sim, job) = prepare_pair(Changes {
        max_hp: Some(30.),
        ..Default::default()
    });
    let mut watch = begin(&mut sim, &job).unwrap();
    pets::write_secure_pair(&mut sim.m, A + HP, 25.).unwrap();
    pets::write_secure_pair(&mut sim.m, B + HP, 2.).unwrap();
    step(&mut sim, &mut watch, &job, true).unwrap();
    assert_eq!(stats::read(&sim, A).unwrap().hp, 20.);
    assert_eq!(stats::read(&sim, B).unwrap().hp, 2.);
    assert_eq!(job.view()["limited"], 1);
}
#[test]
fn stale_task_cannot_cancel_another_group() {
    let (sim, job) = prepare_pair(preset());
    let t = Arc::new(job);
    let s = Workshop {
        seq: 1,
        job: Some(t.clone()),
        preview: None,
        thread: None,
        closing: false,
    };
    assert!(s.available().is_err());
    assert!(s.stop(2).is_err());
    assert!(!t.cancelled());
    assert!(s.stop(1).is_ok());
    assert!(t.cancelled());
    assert_eq!(sim.writes.len(), 0);
}

#[test]
#[ignore = "Only copy the loaded roster. Detach first, all edits use isolated mock memory."]
fn loaded_actors_roundtrip_on_private_copy() {
    let (mut sim, actors) = {
        let (mut p, owner, dims) = open(None).unwrap();
        let scan = roster::scan(&mut p, &owner, dims).unwrap();
        let mut sim = Simulation::default();
        let mut rows = Vec::new();
        for mut a in scan
            .rows
            .into_iter()
            .filter(|v| v.reason().is_none() && v.identity.origin != Origin::Life)
        {
            let obj = a.identity.obj;
            let mut m = MockMemory::new();
            for (offset, n) in [(SCALE, 4), (HP, 16), (MAX, 16)] {
                m.map(obj + offset, p.read(obj + offset, n).unwrap());
            }
            let Some(live) = stats::read(&m, obj) else {
                continue;
            };
            a.stats = live;
            for (addr, raw) in m.snapshot() {
                sim.m.map(addr, raw);
            }
            sim.ids.insert(obj, a.identity.clone());
            rows.push(a);
        }
        owner.check(&mut p).unwrap();
        (sim, rows)
    };
    assert!(!actors.is_empty());
    let total = actors.len();
    let snapshot = sim.m.snapshot();
    let job = Job::new(1, prepare(actors, preset()));
    let mut active = begin(&mut sim, &job).unwrap();
    assert_eq!(active.len(), total);
    assert!(active.iter().all(|w| stats::read(&sim, w.id.obj)
        == Some(Stats {
            scale: 4.,
            hp: 200.,
            max_hp: 200.
        })));
    step(&mut sim, &mut active, &job, true).unwrap();
    assert!(
        sim.m.snapshot() == snapshot,
        "original values not all restored"
    );
    eprintln!("FORGE_SIMULATION count={total} restored={total} game_writes=0");
}

#[test]
fn scene_health_ignores_both_scale_and_maximum_even_in_a_mixed_batch() {
    let (mut sim, _job) = prepare_pair(preset());
    let a = animal(A, 41, base());
    let mut b = animal(
        B,
        52,
        Stats {
            hp: 5.,
            max_hp: 20.,
            scale: 1.,
        },
    );
    b.identity.id = "ent".into();
    b.identity.origin = Origin::Life;
    sim.ids.insert(B, b.identity.clone());
    sim.m
        .write(B + life::LIFE, &b.stats.hp.to_le_bytes())
        .unwrap();
    sim.m
        .write(B + life::LIFE + 4, &b.stats.max_hp.to_le_bytes())
        .unwrap();
    let rows = vec![a, b];
    let keys = rows.iter().map(|a| a.identity.key.clone()).collect();
    assert!(Review::prepare(world(), list(rows.clone()), keys, preset(), 1).is_err());
    let before = sim.m.snapshot();
    let task = Job::new(
        1,
        prepare(
            rows,
            Changes {
                fill: true,
                ..Default::default()
            },
        ),
    );
    let mut active = begin(&mut sim, &task).unwrap();
    assert_eq!(life::read(&sim, B).unwrap().hp, 20.);
    assert_eq!(stats::read(&sim, A).unwrap().hp, 20.);
    assert!(sim
        .writes
        .iter()
        .all(|&w| w == A + HP || w == A + HP + 4 || w == B + life::LIFE));
    step(&mut sim, &mut active, &task, true).unwrap();
    assert_eq!(sim.m.snapshot(), before);
}

#[test]
#[ignore = "Loaded world, read only. Test current HP on detached private copies."]
fn scene_life_roundtrip_on_private_copy() {
    let (mut sim, rows) = {
        let (mut p, owner, dims) = open(None).unwrap();
        let list = roster::scan(&mut p, &owner, dims).unwrap();
        let rows: Vec<_> = list
            .rows
            .into_iter()
            .filter(|r| r.identity.origin == Origin::Life && r.reason().is_none())
            .collect();
        let mut sim = Simulation::default();
        let ids = rows.iter().map(|a| &a.identity).collect::<Vec<_>>();
        let checked = life::current(&mut p, &owner, dims, &ids).unwrap();
        for row in &rows {
            let obj = row.identity.obj;
            assert_eq!(checked[&obj].identity, row.identity);
            sim.ids.insert(obj, row.identity.clone());
            sim.m
                .map(obj + life::LIFE, p.read(obj + life::LIFE, 8).unwrap());
        }
        owner.check(&mut p).unwrap();
        (sim, rows)
    };
    if rows.is_empty() {
        eprintln!("FORGE_LIFE_SIM no actors present");
        return;
    }
    let before = sim.m.snapshot();
    let task = Job::new(
        1,
        prepare(
            rows,
            Changes {
                hp: Some(0.5),
                ..Default::default()
            },
        ),
    );
    let mut active = begin(&mut sim, &task).unwrap();
    assert!(active
        .iter()
        .all(|w| life::read(&sim, w.id.obj).unwrap().hp == 0.5));
    step(&mut sim, &mut active, &task, true).unwrap();
    assert_eq!(sim.m.snapshot(), before);
    eprintln!(
        "FORGE_LIFE_SIM count={} restored={} game_writes=0",
        active.len(),
        active.len()
    );
}

#[test]
fn a_failed_recovery_never_undoes_its_neighbors_recovery() {
    let (mut sim, job) = prepare_pair(preset());
    let before_b = stats::read(&sim, B).unwrap();
    let mut active = begin(&mut sim, &job).unwrap();
    let after_a = stats::read(&sim, A).unwrap();
    sim.fail_at = Some(A + HP + 4);
    let error = step(&mut sim, &mut active, &job, true).unwrap_err();
    assert!(error.contains("#41"));
    assert_eq!(job.view()["restored"], 1);
    assert_eq!(stats::read(&sim, A), Some(after_a));
    assert_eq!(stats::read(&sim, B), Some(before_b));
}

#[test]
fn a_last_bit_difference_in_native_hp_never_changes_on_scaling() {
    let a = animal(
        A,
        5,
        Stats {
            hp: 10.50001,
            max_hp: 10.5,
            scale: 1.,
        },
    );
    let mut sim = Simulation::new(std::slice::from_ref(&a));
    let original = sim.m.snapshot();
    let job = Job::new(
        1,
        prepare(
            vec![a],
            Changes {
                scale: Some(2.),
                ..Default::default()
            },
        ),
    );
    let mut active = begin(&mut sim, &job).unwrap();
    assert!(!needs_work(&mut sim, &active).unwrap());
    step(&mut sim, &mut active, &job, true).unwrap();
    assert_eq!(sim.m.snapshot(), original);
    assert_eq!(sim.writes, vec![A + SCALE, A + SCALE]);
}

#[test]
fn a_short_heap_name_and_the_same_inline_name_have_the_same_species() {
    let mut s = Simulation::default();
    s.m.map(A, vec![0; 24]);
    s.m.map(B, b"beholder".to_vec());
    s.write(A, &B.to_le_bytes()).unwrap();
    s.write(A + 16, &8u32.to_le_bytes()).unwrap();
    s.write(A + 20, &31u32.to_le_bytes()).unwrap();
    assert_eq!(pets::read_sso(&s, A).as_deref(), Some("beholder"));
    s.write(A, b"beholder").unwrap();
    s.write(A + 20, &15u32.to_le_bytes()).unwrap();
    assert_eq!(pets::read_sso(&s, A).as_deref(), Some("beholder"));
    s.write(A + 20, &7u32.to_le_bytes()).unwrap();
    assert!(pets::read_sso(&s, A).is_none());
}

#[test]
fn elapsed_duration_and_manual_stop_both_allow_exact_cleanup() {
    for seconds in [0u32, 1] {
        let (mut sim, job) = prepare_pair(Changes {
            seconds,
            ..preset()
        });
        let before = sim.m.snapshot();
        let mut active = begin(&mut sim, &job).unwrap();
        let since = Instant::now();
        job.update(|s| {
            s.since = Some(since);
            s.applied = 2
        });
        assert!(job.alive());
        if seconds == 0 {
            job.stop.store(true, Ordering::Release);
        } else {
            while job.alive() && since.elapsed().as_secs() < 3 {
                std::thread::park_timeout(Duration::from_millis(30));
            }
            assert!(since.elapsed() >= Duration::from_secs(1));
        }
        assert!(!job.alive());
        step(&mut sim, &mut active, &job, true).unwrap();
        assert_eq!(sim.m.snapshot(), before);
        assert_eq!(job.view()["restored"], 2);
    }
}
