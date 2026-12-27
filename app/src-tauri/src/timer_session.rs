//! Per-world lifecycle for the four clock switches. A slow observation may
//! finish after cancellation. Only an active ticket can perform a step.
use crate::{
    pandora_timer::hold::{self, Sample},
    world_session::{self, World},
    LOCK_INTERVAL_MS, LOCK_KINDS,
};
use ctw_memory::LiveProcess;
use serde_json::{json, Value};
use std::{
    sync::{Mutex, MutexGuard},
    time::Duration,
};

type Result<T> = std::result::Result<T, String>;
const PERIOD: Duration = Duration::from_millis(LOCK_INTERVAL_MS);
static CLOCKS: [Mutex<Clock>; LOCK_KINDS.len()] =
    [const { Mutex::new(Clock::empty()) }; LOCK_KINDS.len()];

pub(super) struct Clock {
    generation: u64,
    owner: Option<World>,
    target: Option<f32>,
    pending: bool,
    error: Option<String>,
}

impl Clock {
    const fn empty() -> Self {
        Self {
            generation: 0,
            owner: None,
            target: None,
            pending: false,
            error: None,
        }
    }
    fn running(&self) -> bool {
        self.pending || self.target.is_some()
    }
    fn start(&mut self, owner: World) -> Result<u64> {
        if self.running() {
            return Err("该计时锁正在核对或已启用，请先停用".into());
        }
        self.generation = self.generation.wrapping_add(1);
        self.owner = Some(owner);
        self.pending = true;
        self.error = None;
        Ok(self.generation)
    }
    fn matches(&self, ticket: u64) -> bool {
        self.running() && self.generation == ticket
    }
    fn stop(&mut self, owner: &World) -> Result<()> {
        if self.running() && self.owner.as_ref() != Some(owner) {
            return Err("计时锁已属于另一局，请重新读取".into());
        }
        self.generation = self.generation.wrapping_add(1);
        self.owner = None;
        self.pending = false;
        self.target = None;
        self.error = None;
        Ok(())
    }
    fn fail(&mut self, ticket: u64, error: String) {
        if self.matches(ticket) {
            self.pending = false;
            self.target = None;
            self.error = Some(error);
        }
    }
    fn commit(
        &mut self,
        ticket: u64,
        target: f32,
        apply: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        if !self.matches(ticket) {
            return Err("本次计时操作已取消".into());
        }
        if let Err(error) = apply() {
            self.fail(ticket, error.clone());
            return Err(error);
        }
        self.pending = false;
        self.target = Some(target);
        Ok(())
    }
    fn status(&self, world: Option<&World>) -> Value {
        let belongs = world.is_some() && self.owner.as_ref() == world;
        json!({"enabled":belongs && self.target.is_some(),"pending":belongs && self.pending,
            "target":if belongs{self.target}else{None},"error": if belongs{self.error.as_deref()}else{None}})
    }
}

fn slot(kind: &str) -> Result<&'static Mutex<Clock>> {
    let position = LOCK_KINDS
        .iter()
        .position(|v| *v == kind)
        .ok_or("未知的计时锁定类型")?;
    Ok(&CLOCKS[position])
}

fn lock(clock: &'static Mutex<Clock>) -> Result<MutexGuard<'static, Clock>> {
    clock.lock().map_err(|_| "计时锁状态不可用".into())
}

pub(super) fn manual(kind: &str) -> Result<MutexGuard<'static, Clock>> {
    let guard = lock(slot(kind)?)?;
    if guard.running() {
        return Err("请先停用对应的计时锁".into());
    }
    Ok(guard)
}

pub(super) fn context() -> (Option<World>, bool) {
    let Ok(mut p) = LiveProcess::attach(crate::GAME_EXE) else {
        return (None, false);
    };
    let Some(token) = world_session::source(&mut p) else {
        return (None, false);
    };
    let allowed = ctw_memory::supports_steam_write(p.read_only_build())
        && crate::ensure_pandora_layout(&mut p).is_ok();
    (Some(World { pid: p.pid, token }), allowed)
}

pub(super) fn status(kind: &str, world: Option<&World>) -> Value {
    slot(kind)
        .and_then(lock)
        .map(|s| s.status(world))
        .unwrap_or_else(|error| json!({"error":error}))
}

fn valid_target(kind: &str, target: Option<f32>) -> Result<f32> {
    let (lo, hi) = crate::lock_range(kind).ok_or("未知的计时锁定类型")?;
    target
        .filter(|v| (lo..=hi).contains(v))
        .ok_or_else(|| "锁定值超出允许范围".into())
}

fn ordinary(p: &mut LiveProcess, world: &World, kind: &str, target: f32) -> Result<()> {
    world.check(p)?;
    crate::apply_lock_target(p, world, kind, target)?;
    world.check(p)
}

fn run(
    clock: &'static Mutex<Clock>,
    ticket: u64,
    mut p: LiveProcess,
    world: World,
    kind: String,
    target: Option<f32>,
) -> Result<()> {
    let active = || -> Result<()> {
        if lock(clock)?.matches(ticket) {
            Ok(())
        } else {
            Err("已取消".into())
        }
    };
    let hold = if kind == "pandora" {
        let mut first = true;
        let observation = hold::prepare(|| {
            if !first {
                std::thread::sleep(PERIOD)
            }
            first = false;
            active()?;
            Sample::read(&world, &mut p)
        })?;
        lock(clock)?.commit(ticket, observation.seconds, || world.check(&mut p))?;
        Some(observation)
    } else {
        None
    };
    let target = hold.map(|s| s.seconds).or(target).ok_or("缺少计时目标")?;
    loop {
        std::thread::sleep(PERIOD);
        active()?;
        if let Some(hold) = hold {
            // Never hold the UI's state mutex through a full observation.
            let next = Sample::read(&world, &mut p)?;
            lock(clock)?.commit(ticket, target, || {
                hold::maintain(&world, &mut p, hold, next)
            })?;
        } else {
            lock(clock)?.commit(ticket, target, || ordinary(&mut p, &world, &kind, target))?;
        }
    }
}

pub(super) fn set(owner: World, kind: String, enabled: bool, target: Option<f32>) -> Result<Value> {
    let clock = slot(&kind)?;
    if !enabled {
        lock(clock)?.stop(&owner)?;
        return Ok(
            json!({"ok":true,"pid":owner.pid,"world_session":owner.token,"kind":kind,
            "enabled":false,"pending":false,"target":null}),
        );
    }
    let pending = kind == "pandora";
    let target = if pending {
        if target.is_some() {
            return Err("潘多拉锁定只采用核对后的当前倒计时".into());
        }
        None
    } else {
        Some(valid_target(&kind, target)?)
    };
    let mut p = owner.open()?;
    if pending {
        crate::ensure_pandora_layout(&mut p)?;
    }
    let ticket = lock(clock)?.start(owner.clone())?;
    if let Some(value) = target {
        lock(clock)?.commit(ticket, value, || ordinary(&mut p, &owner, &kind, value))?;
    }
    let response = json!({"ok":true,"pid":owner.pid,"world_session":owner.token,"kind":kind,
        "enabled":!pending,"pending":pending,"target":target});
    let worker = std::thread::Builder::new()
        .name(format!("timer-{kind}"))
        .spawn(move || {
            if let Err(error) = run(clock, ticket, p, owner, kind, target) {
                if let Ok(mut state) = lock(clock) {
                    state.fail(ticket, error);
                }
            }
        });
    if worker.is_err() {
        let error = "无法启动计时任务，锁定已停止".to_owned();
        lock(clock)?.fail(ticket, error.clone());
        return Err(error);
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(c: char) -> World {
        World::new(13, c.to_string().repeat(64)).unwrap()
    }

    #[test]
    fn late_read_after_cancel_never_commits() {
        let mut s = Clock::empty();
        let a = world('a');
        let old = s.start(a.clone()).unwrap();
        assert_eq!(s.status(Some(&a))["pending"], true);
        assert_eq!(s.status(Some(&a))["enabled"], false);
        assert!(s.start(a.clone()).is_err());
        s.stop(&a).unwrap();
        let b = world('b');
        let next = s.start(b.clone()).unwrap();
        assert!(s.commit(old, 12., || panic!("stale hold")).is_err());
        s.fail(old, "obsolete".into());
        assert!(s.stop(&a).is_err());
        s.commit(next, 75., || Ok(())).unwrap();
        assert_eq!(s.status(Some(&b))["target"], 75.);
        assert!(s.status(Some(&a))["target"].is_null());
        assert!(s.error.is_none());
        s.stop(&b).unwrap();
        assert!(!s.matches(next));
    }

    #[test]
    fn write_or_sampling_failure_disables_and_preserves_reason() {
        let mut s = Clock::empty();
        let a = world('a');
        let id = s.start(a.clone()).unwrap();
        s.fail(id, "已有盒子".into());
        assert_eq!(s.status(Some(&a))["error"], "已有盒子");
        assert!(!s.running());
        let id = s.start(a.clone()).unwrap();
        s.commit(id, 10., || Ok(())).unwrap();
        let mut applied = 0;
        for _ in 0..3 {
            s.commit(id, 10., || {
                applied += 1;
                Ok(())
            })
            .unwrap();
        }
        assert!(s.commit(id, 10., || Err("失效".into())).is_err());
        assert!(s
            .commit(id, 10., || panic!("failed worker reentered"))
            .is_err());
        assert!(!s.running());
        assert_eq!(applied, 3);
        assert_eq!(s.status(Some(&a))["error"], "失效");
        assert!(s.status(None)["error"].is_null());
    }

    #[test]
    fn invalid_requests_refused_without_connecting() {
        assert!(World::new(0, "a".repeat(64)).is_err());
        assert!(World::new(10, "x".repeat(64)).is_err());
        assert!(slot("unknown").is_err());
        assert!(set(world('a'), "pandora".into(), true, Some(300.)).is_err());
        for name in ["game_time", "game_speed", "countdown"] {
            for bad in [None, Some(f32::NAN), Some(-0.01), Some(f32::INFINITY)] {
                assert!(set(world('a'), name.to_owned(), true, bad).is_err());
            }
        }
    }
}
