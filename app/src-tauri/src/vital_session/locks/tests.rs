use super::*;
use std::cell::{Cell, RefCell};

fn world(pid: u32, token: &str) -> World {
    World::new(pid, token.repeat(64)).unwrap()
}

fn dwarf(index: i32, hp: f32, satiety: f32) -> Dwarf {
    Dwarf {
        hero: None,
        max_satiety: 10.,
        index,
        address: 0x10000 + index as u32 * 0x1000,
        name: format!("居民{index}"),
        x: 12.,
        y: 34.,
        hp: Some(hp),
        max_hp: Some(10.),
        satiety: Some(satiety),
        gender: 0,
    }
}

// A probe can see a different roster than the stable frame. No LiveProcess,
// threads, timers or app state are used by these simulations.
#[derive(Default)]
struct Memory {
    rows: Vec<Dwarf>,
    probe_rows: Option<Result<Vec<Dwarf>>>,
    frames: Cell<usize>,
    probes: usize,
    reads: usize,
    batches: usize,
    writes: Vec<(u32, Fields)>,
    disconnected: bool,
    switch_on_probe: bool,
    unreadable: bool,
    fail_after: Option<usize>,
    replace_on_failure: bool,
}

impl Access for Memory {
    fn check(&mut self) -> Result<()> {
        if self.disconnected {
            return Err("世界已切换或游戏已断开".into());
        }
        Ok(())
    }

    fn read(&mut self) -> Result<Vec<Dwarf>> {
        self.check()?;
        self.reads += 1;
        if self.unreadable {
            return Err("名单不可读".into());
        }
        Ok(self.rows.clone())
    }

    fn write(&mut self, d: &Dwarf, values: Fields) -> Result<()> {
        self.check()?;
        let row = self.rows.get_mut(d.index as usize).ok_or("索引已过期")?;
        if row.address != d.address {
            return Err("地址已过期".into());
        }
        self.writes.push((d.address, values));
        values.assign(row);
        if self.fail_after == Some(self.writes.len()) {
            if self.replace_on_failure {
                row.address += 0x80;
            }
            return Err("批量读回失败".into());
        }
        Ok(())
    }

    fn write_batch(&mut self, changes: &[(Dwarf, Fields)]) -> Result<()> {
        self.batches += 1;
        for (d, v) in changes {
            self.write(d, *v)?;
        }
        Ok(())
    }
}

impl LockAccess for Memory {
    type Frame = ();

    fn probe(&mut self) -> Result<Vec<Dwarf>> {
        self.probes += 1;
        self.disconnected |= self.switch_on_probe;
        self.probe_rows
            .take()
            .unwrap_or_else(|| Ok(self.rows.clone()))
    }

    fn frame(&self) -> Result<()> {
        self.frames.set(self.frames.get() + 1);
        Ok(())
    }
}

const BOTH: Rules = Rules {
    hp: true,
    satiety: true,
};

fn fill(io: &mut Memory) -> Result<()> {
    step(io, "world", || Ok(BOTH))
}

fn start(s: &mut State, owner: &World, kind: Fill) -> u64 {
    let id = s.begin(owner, kind).unwrap().unwrap();
    s.activate(kind, id, || Ok(())).unwrap();
    s.worker.unwrap()
}

#[test]
fn status_is_inert_and_only_two_wire_names_are_accepted() {
    let s = State::default();
    let owner = world(22, "a");
    let idle = json!({"ok":true,"pid":22,"world_session":owner.token,
        "hp":{"enabled":false,"error":null},"satiety":{"enabled":false,"error":null}});
    assert_eq!(s.observed_status(Ok(owner.clone())).unwrap(), idle);
    assert_eq!(s.observed_status(Ok(owner)).unwrap(), idle);
    assert!(s.observed_status(Err("无存档".into())).is_err());
    assert!(s.owner.is_none());
    assert_eq!(s.worker, None);
    assert_eq!(parse_kind("hp").unwrap(), Fill::Health);
    assert_eq!(parse_kind("satiety").unwrap(), Fill::Satiety);
    for invalid in ["sat", "HP", " hp", "", "x"] {
        assert!(parse_kind(invalid).is_err());
    }
}

#[test]
fn idle_status_is_world_scoped_and_a_late_observation_cannot_clear_a_click() {
    let mut s = State::default();
    let owner = world(13, "b");
    let next = world(13, "c");
    let id = start(&mut s, &owner, Fill::Health);
    assert_eq!(s.observed_status(Ok(next.clone())).unwrap(), s.status());
    assert_eq!(
        s.observed_status(Err("迟到的查询".into())).unwrap(),
        s.status()
    );
    s.fail(Task::Hold(id), "已断开");
    assert_eq!(
        s.observed_status(Ok(owner)).unwrap()["hp"]["error"],
        "已断开"
    );
    let view = s.observed_status(Ok(next.clone())).unwrap();
    assert_eq!(view["world_session"], next.token);
    assert_eq!(view["hp"], json!({"enabled":false,"error":null}));
    assert_eq!(view["satiety"], view["hp"]);
    assert!(!s.busy() && s.worker.is_none());
}

#[test]
fn one_batch_fills_only_missing_fields_of_confirmed_living_residents() {
    let mut rows = vec![
        dwarf(0, 2., 0.),
        dwarf(1, 10., 4.),
        dwarf(2, 3., 10.),
        dwarf(3, 10., 10.),
        dwarf(4, 0., 0.),
        dwarf(5, 2., 3.),
        dwarf(6, 2., 3.),
        dwarf(7, 11., 4.),
        dwarf(8, 1., 11.),
    ];
    rows[0].max_hp = Some(17.5);
    rows[5].hp = None;
    rows[6].max_hp = None;
    let mut io = Memory {
        rows: rows.clone(),
        ..Memory::default()
    };
    fill(&mut io).unwrap();
    assert_eq!(io.batches, 1);
    assert_eq!(io.writes.len(), 4);
    assert_eq!(
        io.writes[0].1,
        Fields::from_options(None, None, Some(17.5), Some(10.))
    );
    assert_eq!(
        io.writes[1].1,
        Fields::from_options(None, None, None, Some(10.))
    );
    assert_eq!(
        io.writes[2].1,
        Fields::from_options(None, None, Some(10.), None)
    );
    assert_eq!(io.writes[3].1.sat, None);
    rows[0].hp = Some(17.5);
    rows[0].satiety = Some(10.);
    rows[1].satiety = Some(10.);
    rows[2].hp = Some(10.);
    rows[8].hp = Some(10.);
    assert_eq!(io.rows, rows);
    fill(&mut io).unwrap();
    assert_eq!((io.probes, io.frames.get(), io.batches), (2, 1, 1));
}

#[test]
fn selection_is_independent_and_uses_one_worker_until_the_last_off() {
    let owner = world(1, "a");
    let mut s = State::default();
    let worker = start(&mut s, &owner, Fill::Health);
    let task = Task::Hold(worker);
    let mut io = Memory {
        rows: vec![dwarf(0, 2., 3.)],
        ..Memory::default()
    };
    step(&mut io, &owner.token, || s.rules(task)).unwrap();
    assert_eq!(io.rows, [dwarf(0, 10., 3.)]);
    assert!(s.begin(&owner, Fill::Health).unwrap().is_none());
    let id = s.begin(&owner, Fill::Satiety).unwrap().unwrap();
    let reply = s
        .activate(Fill::Satiety, id, || Err("重复启动".into()))
        .unwrap();
    assert_eq!(reply["pid"], owner.pid);
    assert_eq!(reply["world_session"], owner.token);
    assert_eq!(s.rules(task).unwrap(), BOTH);
    s.stop(&owner, Fill::Health).unwrap();
    io.rows[0].hp = Some(2.);
    step(&mut io, &owner.token, || s.rules(task)).unwrap();
    assert_eq!(io.rows, [dwarf(0, 2., 10.)]);
    s.stop(&owner, Fill::Satiety).unwrap();
    assert!(step(&mut io, &owner.token, || s.rules(task)).is_err());
    assert_eq!((io.probes, io.batches), (2, 2));
    assert!(s.worker.is_none());
}

#[test]
fn fresh_frame_replaces_stale_probe_and_tracks_empty_roster_growth_and_new_caps() {
    let mut replacement = dwarf(0, 3., 5.);
    replacement.address = 0x43000;
    replacement.max_hp = Some(19.);
    let mut io = Memory {
        probe_rows: Some(Ok(vec![dwarf(0, 6., 3.)])),
        rows: vec![replacement.clone(), dwarf(1, 2., 7.)],
        ..Memory::default()
    };
    fill(&mut io).unwrap();
    assert_eq!(io.writes[0].0, replacement.address);
    assert_eq!(io.rows[0].hp, Some(19.));
    io.rows.clear();
    fill(&mut io).unwrap();
    assert_eq!(io.batches, 1);
    replacement.address += 0x100;
    replacement.max_hp = Some(8.);
    io.rows.push(replacement.clone());
    io.probe_rows = Some(Err("读取期间矮人名单已变化".into()));
    fill(&mut io).unwrap();
    assert_eq!(io.batches, 2);
    assert_eq!(io.writes[2].0, replacement.address);
    assert_eq!(io.rows[0].hp, Some(8.));
    io.probe_rows = Some(Ok(vec![replacement]));
    io.rows[0].hp = Some(0.);
    fill(&mut io).unwrap();
    assert_eq!(io.batches, 2);
    assert_eq!(io.rows[0].hp, Some(0.));
}

#[test]
fn cancel_pending_and_cancel_after_read_cannot_submit_or_restart() {
    let owner = world(8, "b");
    let s = RefCell::new(State::default());
    let id = s.borrow_mut().begin(&owner, Fill::Health).unwrap().unwrap();
    let task = Task::Enable(Fill::Health, id);
    let mut io = Memory {
        rows: vec![dwarf(0, 2., 3.)],
        ..Memory::default()
    };
    let calls = Cell::new(0);
    let result = step(&mut io, &owner.token, || {
        calls.set(calls.get() + 1);
        if calls.get() == 3 {
            s.borrow_mut().stop(&owner, Fill::Health)?;
        }
        s.borrow().rules(task)
    });
    assert!(result.is_err());
    assert_eq!((io.reads, io.batches), (1, 0));
    let mut s = s.into_inner();
    assert!(s.activate(Fill::Health, id, || Ok(())).is_err());
    let next = start(&mut s, &owner, Fill::Health);
    s.fail(task, "迟到的错误");
    assert_ne!(next, id);
    assert!(s.hp.enabled && s.hp.error.is_none());
}

#[test]
fn turning_off_one_rule_inside_a_shared_scan_preserves_only_the_other_field() {
    let owner = world(9, "f");
    let mut s = State::default();
    let task = Task::Hold(start(&mut s, &owner, Fill::Health));
    start(&mut s, &owner, Fill::Satiety);
    let s = RefCell::new(s);
    let mut io = Memory {
        rows: vec![dwarf(0, 2., 3.)],
        ..Memory::default()
    };
    let calls = Cell::new(0);
    step(&mut io, &owner.token, || {
        calls.set(calls.get() + 1);
        if calls.get() == 3 {
            s.borrow_mut().stop(&owner, Fill::Satiety)?;
        }
        s.borrow().rules(task)
    })
    .unwrap();
    assert_eq!(io.rows, [dwarf(0, 10., 3.)]);
    assert_eq!(io.batches, 1);
    assert_eq!(io.writes[0].1.sat, None);
    assert!(s.borrow().rules(task).unwrap().hp);
}

#[test]
fn world_change_or_disconnect_stops_both_and_old_work_cannot_follow_reentry() {
    for switched in [false, true] {
        let owner = world(3, "c");
        let mut s = State::default();
        let task = Task::Hold(start(&mut s, &owner, Fill::Health));
        start(&mut s, &owner, Fill::Satiety);
        let mut io = Memory {
            disconnected: !switched,
            switch_on_probe: switched,
            rows: vec![dwarf(0, 1., 1.)],
            ..Memory::default()
        };
        let error = step(&mut io, &owner.token, || s.rules(task)).unwrap_err();
        s.fail(task, &error);
        assert!(s.worker.is_none());
        for key in ["hp", "satiety"] {
            assert_eq!(s.status()[key], json!({"enabled":false, "error":error}));
        }
        io.disconnected = false;
        io.switch_on_probe = false;
        assert!(step(&mut io, &owner.token, || s.rules(task)).is_err());
        assert!(io.writes.is_empty());
        let next = if switched {
            world(3, "d")
        } else {
            owner.clone()
        };
        let new_worker = start(&mut s, &next, Fill::Satiety);
        assert!(s.stop(&world(4, "c"), Fill::Satiety).is_err());
        if switched {
            assert!(s.stop(&owner, Fill::Satiety).is_err());
            assert!(s.hp.error.is_none());
        }
        s.fail(task, "旧任务");
        assert!(!s.hp.enabled && s.satiety.enabled);
        step(&mut io, &next.token, || s.rules(Task::Hold(new_worker))).unwrap();
        assert_eq!(io.rows, [dwarf(0, 1., 10.)]);
    }
}

#[test]
fn startup_failure_malformed_roster_and_partial_write_fail_closed() {
    let owner = world(10, "e");
    let mut s = State::default();
    let id = s.begin(&owner, Fill::Health).unwrap().unwrap();
    let error = s
        .activate(Fill::Health, id, || Err("启动失败".into()))
        .unwrap_err();
    s.fail(Task::Enable(Fill::Health, id), &error);
    assert_eq!(s.hp.error.as_deref(), Some("启动失败"));
    assert!(!s.hp.busy() && !s.satiety.busy() && s.worker.is_none());

    let original = vec![dwarf(0, 2., 3.), dwarf(1, 4., 5.)];
    let mut io = Memory {
        rows: original.clone(),
        unreadable: true,
        ..Memory::default()
    };
    assert!(fill(&mut io).is_err());
    io.unreadable = false;
    io.rows[1].address = original[0].address;
    assert!(fill(&mut io).is_err());
    assert!(io.writes.is_empty());

    for replaced in [false, true] {
        let mut io = Memory {
            rows: original.clone(),
            fail_after: Some(2),
            replace_on_failure: replaced,
            ..Memory::default()
        };
        let task = Task::Hold(start(&mut s, &owner, Fill::Health));
        start(&mut s, &owner, Fill::Satiety);
        let error = step(&mut io, &owner.token, || s.rules(task)).unwrap_err();
        s.fail(task, &error);
        assert!(s.worker.is_none());
        assert!(s.hp.error.is_some() && s.satiety.error.is_some());
        assert_eq!(io.batches, 1);
        if replaced {
            assert_eq!(io.writes.len(), 2);
            assert!(error.contains("无法确认"));
        } else {
            assert_eq!(io.rows, original);
            assert_eq!(io.writes.len(), 4);
        }
    }
}
