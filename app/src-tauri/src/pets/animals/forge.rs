//! 生物属性改造工坊 · based on the supplied creature-forge v0.1.0.
//! Bind to the game's current, standard creature registry. No game assets,
//! scripts, extra executables, pointer fields or unverified movement fields.
use crate::pets::{self, lifecycle};
use crate::world_session::World;
use ctw_memory::{LiveProcess, MemorySource, STEAM_27594712};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

mod life;
mod roster;
mod stats;
type Result<T> = std::result::Result<T, String>;
const STALE: &str = "游戏或存档已切换，已停止。请进入地图后刷新生物。";
const LOST: &str = "生物已离场、死亡或身份变化，未对新个体操作。";

fn fail(message: String) -> Value {
    json!({"ok":false,"error":message})
}
fn open(expected: Option<&World>) -> Result<(LiveProcess, World, crate::MapDimensions)> {
    let mut p = LiveProcess::attach(crate::GAME_EXE)
        .map_err(|_| "未连接《打造世界》，请先进入存档地图。")?;
    if p.read_only_build() != Some(STEAM_27594712) {
        return Err("生物改造仅支持 Steam 27594712。".into());
    }
    let base = p.base;
    let dims = crate::map_dimensions(&mut p, base)?;
    let owner = World::new(p.pid, crate::world_session::identity(p.pid, base, dims))?;
    if expected.is_some_and(|e| e != &owner) {
        return Err(STALE.into());
    }
    owner.check(&mut p)?;
    Ok((p, owner, dims))
}

#[tauri::command(async)]
pub(crate) fn read_creature_forge() -> Value {
    let mut response = (|| -> Result<Value> {
        let (mut p, owner, dims) = open(None)?;
        let list = roster::scan(&mut p, &owner, dims)?;
        let rows = list.view(&mut p, &owner)?;
        Ok(
            json!({"ok":true,"read_only":true,"pid":owner.pid,"world_session":owner.token,
            "build":STEAM_27594712,"width":dims.2,"height":dims.3,
            "skipped":list.skipped,"rows":rows}),
        )
    })()
    .unwrap_or_else(fail);
    service().publish(&mut response);
    response
}

use plan::Review;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::thread::{self, JoinHandle};
use std::time::Instant;
mod plan;
mod run;
#[cfg(test)]
mod tests;

const BUSY: &str = "已有改造在生效。请先停止并核对恢复结果。";
pub(crate) static EDIT: Mutex<()> = Mutex::new(());
static SERVICE: Mutex<Workshop> = Mutex::new(Workshop {
    seq: 0,
    preview: None,
    job: None,
    thread: None,
    closing: false,
});

struct Workshop {
    seq: u64,
    preview: Option<Review>,
    job: Option<Arc<Job>>,
    thread: Option<JoinHandle<()>>,
    closing: bool,
}

struct Job {
    id: u64,
    review: Review,
    stop: AtomicBool,
    state: Mutex<Progress>,
}
#[derive(Clone, Default)]
struct Progress {
    since: Option<Instant>,
    done: bool,
    failed: bool,
    message: String,
    applied: usize,
    missing: Vec<u32>,
    restored: usize,
    limited: usize,
}
impl Job {
    fn new(id: u64, review: Review) -> Self {
        Self {
            id,
            review,
            stop: AtomicBool::new(false),
            state: Mutex::new(Progress::default()),
        }
    }
    fn update(&self, f: impl FnOnce(&mut Progress)) {
        f(&mut self.state.lock().unwrap_or_else(|e| e.into_inner()))
    }
    fn running(&self) -> bool {
        !self.state.lock().unwrap_or_else(|e| e.into_inner()).done
    }
    fn cancelled(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
    fn alive(&self) -> bool {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        !state.done && !self.cancelled() && !expired(state.since, self.review.spec.seconds)
    }
    fn view(&self) -> Value {
        let s = self.state.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let seconds = self.review.spec.seconds;
        let remaining = if seconds == 0 || s.done {
            None
        } else {
            Some(seconds.saturating_sub(s.since.map_or(0, |t| t.elapsed().as_secs() as u32)))
        };
        let keys: Vec<_> = self
            .review
            .subjects
            .iter()
            .filter(|t| !s.missing.contains(&t.actor.identity.serial))
            .map(|t| &t.actor.identity.key)
            .collect();
        json!({"id":self.id,"pid":self.review.owner.pid,"world_session":self.review.owner.token,
            "running":!s.done,"stopping":!s.done&&self.cancelled(),"starting":!s.done&&s.since.is_none(),
            "changes":self.review.spec,"count":self.review.subjects.len(),"applied":s.applied,"keys":keys,
            "lost":s.missing,"restored":s.restored,"limited":s.limited,"message":s.message,
            "remaining":remaining,"failed":s.failed})
    }
    fn finish(&self, outcome: Result<String>) {
        let failed = outcome.is_err();
        let message = outcome.unwrap_or_else(|m| m);
        self.update(|s| {
            s.done = true;
            s.failed = failed;
            s.message = message.clone();
        });
        crate::push_history(
            "creature_forge",
            format!("生物改造 · {} 只", self.review.subjects.len()),
            "本局".into(),
            message,
            None,
            None,
        );
    }
}
fn expired(since: Option<Instant>, seconds: u32) -> bool {
    seconds > 0 && since.is_some_and(|t| t.elapsed().as_secs() >= u64::from(seconds))
}

impl Workshop {
    fn available(&self) -> Result<()> {
        if self.closing || self.job.as_ref().is_some_and(|t| t.running()) {
            return Err(BUSY.into());
        }
        Ok(())
    }
    fn publish(&self, v: &mut Value) {
        v["sequence"] = self.seq.into();
        if let Some(t) = &self.job {
            if t.running()
                || v.get("pid").is_none()
                || (v["pid"] == t.review.owner.pid && v["world_session"] == t.review.owner.token)
            {
                v["task"] = t.view()
            }
        }
    }
    fn launch(&mut self, owner: World, key: &str, count: usize, confirmed: bool) -> Result<Value> {
        self.available()?;
        let review = self.preview.as_ref().ok_or(plan::EXPIRED)?;
        review.confirm(key, &owner, count, confirmed)?;
        let n = self.seq.checked_add(1).ok_or("请重启工具")?;
        let job = Arc::new(Job::new(n, self.preview.take().ok_or(plan::EXPIRED)?));
        let work = job.clone();
        let handle = thread::Builder::new()
            .name("creature-forge".into())
            .spawn(move || {
                let outcome = run::start(&work);
                work.finish(outcome);
            })
            .map_err(|_| "无法启动改造任务。")?;
        self.seq = n;
        self.job = Some(job.clone());
        self.thread = Some(handle);
        Ok(json!({"ok":true,"sequence":self.seq,"task":job.view()}))
    }
    fn stop(&self, id: u64) -> Result<Value> {
        let job = self
            .job
            .as_ref()
            .filter(|j| j.id == id)
            .ok_or("改造任务已经变化，请先刷新。")?;
        job.stop.store(true, Ordering::Release);
        if let Some(t) = &self.thread {
            t.thread().unpark()
        }
        Ok(json!({"ok":true,"sequence":self.seq,"task":job.view()}))
    }
}
fn service() -> std::sync::MutexGuard<'static, Workshop> {
    SERVICE.lock().unwrap_or_else(|e| e.into_inner())
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn preview_creature_forge(
    pid: u32,
    world_session: String,
    keys: Vec<String>,
    changes: stats::Changes,
) -> Value {
    (|| -> Result<Value> {
        changes.check()?;
        if keys.is_empty()
            || keys.len() > 20_000
            || keys
                .iter()
                .any(|k| k.len() != 64 || !k.bytes().all(|c| c.is_ascii_hexdigit()))
        {
            return Err("请在本局名单中选择有效生物。".into());
        }
        let nonce = {
            let mut s = service();
            s.available()?;
            s.seq = s.seq.checked_add(1).ok_or("请重启工具")?;
            s.preview = None;
            s.seq
        };
        let owner = World::new(pid, world_session)?;
        let (mut p, _, dims) = open(Some(&owner))?;
        let list = roster::scan(&mut p, &owner, dims)?;
        let review = Review::prepare(owner, list, keys, changes, nonce)?;
        let result = review.view();
        let mut s = service();
        s.available()?;
        if s.seq != nonce {
            return Err(plan::EXPIRED.into());
        }
        s.preview = Some(review);
        Ok(result)
    })()
    .unwrap_or_else(fail)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn start_creature_forge(
    pid: u32,
    world_session: String,
    key: String,
    count: usize,
    confirmed: bool,
) -> Value {
    World::new(pid, world_session)
        .and_then(|owner| service().launch(owner, &key, count, confirmed))
        .unwrap_or_else(fail)
}

#[tauri::command(async)]
pub(crate) fn stop_creature_forge(id: u64) -> Value {
    service().stop(id).unwrap_or_else(fail)
}

#[tauri::command(async)]
pub(crate) fn creature_forge_status() -> Value {
    let mut v = json!({"ok":true});
    service().publish(&mut v);
    v
}

pub(crate) fn on_exit() {
    let handle = {
        let mut s = service();
        s.closing = true;
        if let Some(t) = &s.job {
            t.stop.store(true, Ordering::Release)
        }
        s.thread.take()
    };
    if let Some(h) = handle {
        h.thread().unpark();
        let _ = h.join();
    }
}
