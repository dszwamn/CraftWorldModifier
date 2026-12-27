//! Two opt-in rules share a worker and one verified batch. A roster, its
//! addresses and its caps never survive a tick.
use super::{
    commit, edit, open_vital, roster_key, Access, Dwarf, Fields, Fill, Limits, LiveProcess, Plan,
    Result, Session, World, SERIAL,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    sync::{LazyLock, Mutex, MutexGuard},
    time::Duration,
};

#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Rules {
    hp: bool,
    satiety: bool,
}

impl Rules {
    fn target(self, d: &Dwarf) -> Option<Fields> {
        // A manual heal permits zero HP. A lock must never revive or feed
        // someone whose positive health cannot be confirmed.
        let hp = d.hp.filter(|v| *v > 0.)?;
        let full = Fill::Health.goal(d)?.hp?;
        let mut fields = Fields::default();
        if self.hp && hp < full {
            fields.hp = Some(full);
        }
        if self.satiety {
            if let Some(goal) = Fill::Satiety.goal(d) {
                if goal.sat != d.satiety {
                    fields.sat = goal.sat;
                }
            }
        }
        (fields != Fields::default()).then_some(fields)
    }

    fn plan(self, rows: &[Dwarf]) -> Result<Plan> {
        let mut plan = Plan {
            total: rows.len(),
            ..Plan::default()
        };
        for d in rows {
            if let Some(fields) = self.target(d) {
                // No coordinate is ever requested, so no map bounds are needed.
                if let Some(change) = edit(d, fields, Limits::default())? {
                    plan.changes.push(change);
                }
            }
        }
        Ok(plan)
    }
}

#[derive(Default, Serialize)]
struct Switch {
    enabled: bool,
    error: Option<String>,
    #[serde(skip)]
    pending: Option<u64>,
}

impl Switch {
    fn busy(&self) -> bool {
        self.enabled || self.pending.is_some()
    }

    fn fail(&mut self, error: &str) {
        if self.busy() {
            self.enabled = false;
            self.pending = None;
            self.error = Some(error.to_owned());
        }
    }
}

#[derive(Clone, Copy)]
enum Task {
    Enable(Fill, u64),
    Hold(u64),
}

#[derive(Default)]
struct State {
    owner: Option<World>,
    hp: Switch,
    satiety: Switch,
    next: u64,
    worker: Option<u64>,
}

impl State {
    fn busy(&self) -> bool {
        self.hp.busy() || self.satiety.busy()
    }

    fn status(&self) -> Value {
        let owner = self.owner.as_ref();
        json!({"ok":true, "pid":owner.map(|w| w.pid), "world_session":owner.map(|w| &w.token),
            "hp":self.hp, "satiety":self.satiety})
    }

    // The page needs a matching world even before the first click. A slow
    // idle observation must never replace a newer activation or its errors.
    fn observed_status(&self, observed: Result<World>) -> Result<Value> {
        if self.busy() {
            return Ok(self.status());
        }
        let owner = observed?;
        if self.owner.as_ref() == Some(&owner) {
            return Ok(self.status());
        }
        Ok(Self {
            owner: Some(owner),
            ..Self::default()
        }
        .status())
    }

    fn slot(&mut self, kind: Fill) -> &mut Switch {
        match kind {
            Fill::Health => &mut self.hp,
            Fill::Satiety => &mut self.satiety,
        }
    }

    fn bind(&mut self, owner: &World) -> Result<()> {
        if self.owner.as_ref() != Some(owner) {
            if self.busy() {
                return Err("人物锁定属于另一局，请刷新后重试".into());
            }
            self.hp = Switch::default();
            self.satiety = Switch::default();
            self.owner = Some(owner.clone());
        }
        Ok(())
    }

    // Reserve before dispatching blocking work so a later off click can
    // invalidate even an enable that has not started opening the process.
    fn begin(&mut self, owner: &World, kind: Fill) -> Result<Option<u64>> {
        self.bind(owner)?;
        let slot = self.slot(kind);
        if slot.enabled {
            return Ok(None);
        }
        if slot.pending.is_some() {
            return Err("正在核对本局人物，请稍候".into());
        }
        self.next = self.next.wrapping_add(1);
        let ticket = self.next;
        let slot = self.slot(kind);
        slot.pending = Some(ticket);
        slot.error = None;
        Ok(Some(ticket))
    }

    fn stop(&mut self, owner: &World, kind: Fill) -> Result<()> {
        self.bind(owner)?;
        *self.slot(kind) = Switch::default();
        if !self.hp.enabled && !self.satiety.enabled {
            self.worker = None;
        }
        Ok(())
    }

    fn rules(&self, task: Task) -> Result<Rules> {
        match task {
            Task::Enable(kind, id) => {
                let hp = kind == Fill::Health;
                let slot = if hp { &self.hp } else { &self.satiety };
                if slot.pending == Some(id) {
                    return Ok(Rules { hp, satiety: !hp });
                }
            }
            Task::Hold(id) if self.worker == Some(id) => {
                return Ok(Rules {
                    hp: self.hp.enabled,
                    satiety: self.satiety.enabled,
                });
            }
            _ => {}
        }
        Err("本次人物锁定已取消".into())
    }

    fn activate(
        &mut self,
        kind: Fill,
        id: u64,
        spawn: impl FnOnce() -> Result<()>,
    ) -> Result<Value> {
        self.rules(Task::Enable(kind, id))?;
        if self.worker.is_none() {
            spawn()?;
            self.worker = Some(id);
        }
        let slot = self.slot(kind);
        slot.pending = None;
        slot.enabled = true;
        Ok(self.status())
    }

    fn fail(&mut self, task: Task, error: &str) {
        if self.rules(task).is_err() {
            return;
        }
        match task {
            Task::Enable(kind, _) => self.slot(kind).fail(error),
            Task::Hold(_) => {
                // Both rules depend on this exact process and world. Never
                // retry a failed transaction or follow a newly loaded world.
                self.worker = None;
                self.hp.fail(error);
                self.satiety.fail(error);
            }
        }
    }
}

// Never hold STATE over process I/O, another mutex, or sleep. An off click
// drains only a lock transaction, not a manual edit or an unfinished scan.
static STATE: LazyLock<Mutex<State>> = LazyLock::new(Default::default);
static COMMITTING: Mutex<()> = Mutex::new(());

fn state() -> Result<MutexGuard<'static, State>> {
    STATE.lock().map_err(|_| "人物锁定状态不可用".into())
}

fn idle_world() -> Result<World> {
    // Cache only a handle for reading the map identity, never a roster or
    // write permission override. Drop a stale handle before reconnecting.
    static VIEW: Mutex<Option<LiveProcess>> = Mutex::new(None);
    let mut view = VIEW.lock().map_err(|_| "本局标识不可用")?;
    let identify = |p: &mut LiveProcess| {
        crate::world_session::source(p).map(|token| World { pid: p.pid, token })
    };
    if let Some(world) = view.as_mut().and_then(identify) {
        return Ok(world);
    }
    *view = None;
    let mut p = LiveProcess::attach(crate::GAME_EXE).map_err(|e| e.to_string())?;
    let world = identify(&mut p).ok_or("请先进入存档世界")?;
    *view = Some(p);
    Ok(world)
}

pub(super) async fn get() -> Result<Value> {
    {
        let s = state()?;
        if s.busy() {
            return Ok(s.status());
        }
    }
    tauri::async_runtime::spawn_blocking(|| {
        let observed = idle_world();
        state()?.observed_status(observed)
    })
    .await
    .map_err(|e| e.to_string())?
}

trait LockAccess: Access {
    type Frame;
    fn probe(&mut self) -> Result<Vec<Dwarf>>;
    fn frame(&self) -> Result<Self::Frame>;
}

impl LockAccess for Session<'_> {
    type Frame = ctw_memory::live::ProcessPause;

    fn probe(&mut self) -> Result<Vec<Dwarf>> {
        self.roster()
    }

    fn frame(&self) -> Result<Self::Frame> {
        self.process
            .suspend()
            .map_err(|e| format!("未能核对人物所在帧，锁定已停止 · {e}"))
    }
}

fn step(io: &mut impl LockAccess, world: &str, current: impl Fn() -> Result<Rules>) -> Result<()> {
    let rules = current()?;
    io.check()?;
    let probe = io.probe();
    io.check()?;
    // A changing roster can invalidate the unlocked scan. Resolve it once
    // on a stable frame. A failed world check above is always terminal.
    if let Ok(rows) = probe {
        if !rows.iter().any(|d| rules.target(d).is_some()) {
            return Ok(());
        }
    }

    let _serial = SERIAL.lock().map_err(|_| "人物操作繁忙")?;
    current()?;
    io.check()?;
    let _frame = io.frame()?;
    let rows = io.read()?;
    if rows.is_empty() {
        return Ok(());
    }
    let key = roster_key(world, &rows).ok_or("无法核对当前人物名单，锁定已停止")?;
    // Take the drain guard before the final switch check. Either a stop has
    // invalidated this work, or it must wait for commit and any rollback.
    let _batch = COMMITTING.lock().map_err(|_| "人物锁定事务不可用")?;
    let plan = current()?.plan(&rows)?;
    // Never call run/record here. History is for explicit one-shot edits.
    commit(io, world, &key, &rows, &plan)
}

fn maintain(owner: World, mut process: LiveProcess, image: Option<String>, id: u64) {
    let task = Task::Hold(id);
    let mut io = Session {
        owner: &owner,
        process: &mut process,
        image,
    };
    loop {
        std::thread::sleep(Duration::from_millis(crate::LOCK_INTERVAL_MS));
        if let Err(error) = step(&mut io, &owner.token, || state()?.rules(task)) {
            if let Ok(mut s) = state() {
                s.fail(task, &error);
            }
            return;
        }
    }
}

fn enable(owner: World, kind: Fill, id: u64) -> Result<Value> {
    let task = Task::Enable(kind, id);
    state()?.rules(task)?;
    let mut process = open_vital(&owner)?;
    let image = process.image_path();
    let mut io = Session {
        owner: &owner,
        process: &mut process,
        image,
    };
    step(&mut io, &owner.token, || state()?.rules(task))?;
    let image = io.image;
    state()?.activate(kind, id, || {
        std::thread::Builder::new()
            .name("dwarf-vitals".into())
            .spawn(move || maintain(owner, process, image, id))
            .map(|_| ())
            .map_err(|e| format!("首次补充检查已完成，但无法持续锁定 · {e}"))
    })
}

fn parse_kind(kind: &str) -> Result<Fill> {
    match kind {
        "hp" => Ok(Fill::Health),
        "satiety" => Ok(Fill::Satiety),
        _ => Err("未知的人物锁定类型".into()),
    }
}

pub(super) async fn set(kind: &str, enabled: bool, pid: u32, token: String) -> Result<Value> {
    let kind = parse_kind(kind)?;
    let owner = World::new(pid, token)?;
    if !enabled {
        let reply = {
            let mut s = state()?;
            s.stop(&owner, kind)?;
            s.status()
        };
        // Invalidate immediately, then let any already-started batch finish
        // verification/rollback before acknowledging off. No process attach.
        if COMMITTING.try_lock().is_err() {
            tauri::async_runtime::spawn_blocking(|| {
                COMMITTING
                    .lock()
                    .map(drop)
                    .map_err(|_| "人物锁定事务不可用")
            })
            .await
            .map_err(|e| e.to_string())??;
        }
        return Ok(reply);
    }
    let id = {
        let mut s = state()?;
        let Some(id) = s.begin(&owner, kind)? else {
            return Ok(s.status());
        };
        id
    };
    let result = tauri::async_runtime::spawn_blocking(move || enable(owner, kind, id))
        .await
        .map_err(|e| e.to_string())
        .and_then(|r| r);
    if let Err(error) = &result {
        state()?.fail(Task::Enable(kind, id), error);
    }
    result
}

#[cfg(test)]
mod tests;
