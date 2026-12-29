//! Session-owned weather. No task is started from a read or a renderer timer.
use crate::world_session::World;
use ctw_game::Game;
use ctw_memory::{LiveProcess, STEAM_27594712};
use ctw_weather_local::{Hazard, Kind, LocalWeather, Reading, Tornado as LiveTornado};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
mod plan;
mod run;
use plan::Map;
pub(crate) use plan::Plan;

type Result<T> = std::result::Result<T, String>;
const UNAVAILABLE: &str = "天气控制仅适用于 Steam 27594712。请先进入单人存档并刷新。";
const CHANGED: &str = "已换档、游戏已退出或地图已变化，天气控制已停止。";
const BUSY: &str = "已有天气任务，请先停止该任务。";

struct GameWeather {
    p: LiveProcess,
    local: LocalWeather,
    owner: World,
    map: Map,
    cell: f32,
}
impl GameWeather {
    fn open(expected: Option<&World>) -> Result<Self> {
        let mut p =
            LiveProcess::attach(crate::GAME_EXE).map_err(|_| "尚未连接游戏，请先进入存档。")?;
        if p.read_only_build() != Some(STEAM_27594712) || STEAM_27594712 != ctw_weather_local::BUILD
        {
            return Err(UNAVAILABLE.into());
        }
        let base = p.base;
        let dims = crate::map_dimensions(&mut p, base)?;
        let owner = World::new(p.pid, crate::world_session::identity(p.pid, base, dims))?;
        if expected.is_some_and(|e| e != &owner) {
            return Err(CHANGED.into());
        }
        let (cells, world, w, h, px, _) = dims;
        let info = Game::new(&mut p, base)
            .read_weather_state()
            .ok_or("本局天气尚未就绪，请进入地图后刷新。")?;
        let local = LocalWeather::open(p.pid, world, cells, info.object)?;
        owner.check(&mut p).map_err(|_| CHANGED)?;
        Ok(Self {
            p,
            local,
            owner,
            map: Map { w, h },
            cell: px / w as f32,
        })
    }
    fn check(&mut self) -> Result<()> {
        self.owner.check(&mut self.p).map_err(|_| CHANGED.into())
    }
    fn sample(&mut self) -> Result<Reading> {
        self.check()?;
        self.local.read()
    }
    fn status(&mut self) -> Result<Value> {
        let state = self.sample()?;
        let base = self.p.base;
        let flash = Game::new(&mut self.p, base)
            .read_weather_state()
            .and_then(|v| v.lightning_state);
        self.check()?;
        Ok(
            json!({"ok":true,"pid":self.owner.pid,"world_session":self.owner.token,"build":STEAM_27594712,
            "width":self.map.w,"height":self.map.h,"cell_size":self.cell,"weather":state,"lightning":flash}),
        )
    }
}

#[derive(Default)]
struct Service {
    generation: u64,
    task: Option<Arc<Task>>,
    thread: Option<JoinHandle<()>>,
    closing: bool,
}
static SERVICE: Mutex<Service> = Mutex::new(Service {
    generation: 0,
    task: None,
    thread: None,
    closing: false,
});
struct Task {
    id: u64,
    owner: World,
    plan: Plan,
    cancel: AtomicBool,
    started: Instant,
    lead_seconds: u32,
    state: Mutex<Progress>,
}
#[derive(Clone, Default)]
struct Progress {
    message: String,
    active_since: Option<Instant>,
    finished: Option<Instant>,
    failed: bool,
    emitted: u32,
    current: Option<(f32, f32)>,
}
impl Task {
    fn new(id: u64, owner: World, plan: Plan, lead_seconds: u32) -> Self {
        let mut progress = Progress::default();
        progress.message = "正在核对本局天气…".into();
        Self {
            id,
            owner,
            plan,
            cancel: AtomicBool::new(false),
            started: Instant::now(),
            lead_seconds,
            state: Mutex::new(progress),
        }
    }
    fn edit(&self, edit: impl FnOnce(&mut Progress)) {
        edit(&mut self.state.lock().unwrap_or_else(|e| e.into_inner()));
    }
    fn running(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .finished
            .is_none()
    }
    fn stop(&self) {
        self.cancel.store(true, Ordering::Release)
    }
    fn stopped(&self) -> bool {
        self.cancel.load(Ordering::Acquire)
    }
    fn view(&self) -> Value {
        let s = self.state.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let running = s.finished.is_none();
        let elapsed = s
            .finished
            .unwrap_or_else(Instant::now)
            .saturating_duration_since(s.active_since.unwrap_or(self.started))
            .as_secs_f32();
        let remaining = self.plan.seconds().filter(|x| *x != 0).map(|x| {
            if s.active_since.is_none() {
                x
            } else {
                (x as f32 - elapsed).max(0.).ceil() as u32
            }
        });
        let wait = if running && s.active_since.is_none() {
            self.lead_seconds.saturating_sub(elapsed as u32)
        } else {
            0
        };
        json!({"id":self.id,"waiting":wait,"pid":self.owner.pid,"world_session":self.owner.token,"title":self.plan.name(),
            "plan":self.plan,"running":running,"stopping":running&&self.stopped(),"failed":s.failed,
            "starting":running&&s.active_since.is_none(),"elapsed":elapsed.floor() as u32,
            "remaining":remaining,"emitted":s.emitted,"band":s.current,"message":s.message})
    }
    fn finish(&self, outcome: Result<String>) {
        let failed = outcome.is_err();
        let mut message = outcome.unwrap_or_else(|m| m);
        if failed && self.plan.hazard() {
            message.push_str(" 请先查看游戏，勿重复提交。")
        }
        let title = self.plan.name();
        self.edit(|s| {
            if s.emitted > 0 {
                message = match self.plan {
                    Plan::Lightning { .. } => {
                        format!("已核实 {} 次天空闪光 · {message}", s.emitted)
                    }
                    Plan::FireRain { .. } => format!("已核实 {} 枚火球下落 · {message}", s.emitted),
                    _ => format!("已核对 {} 次 · {message}", s.emitted),
                }
            }
            s.message = message.clone();
            s.finished = Some(Instant::now());
            s.failed = failed;
        });
        crate::push_history(
            "weather",
            format!("天气控制 · {title}"),
            "本局".into(),
            message,
            None,
            None,
        );
    }
}

impl Service {
    fn ready(&self, sequence: u64) -> Result<()> {
        if self.closing {
            return Err("工具正在退出。".into());
        }
        if self.task.as_ref().is_some_and(|x| x.running()) {
            return Err(BUSY.into());
        }
        if self.generation != sequence {
            return Err("天气任务已变化，请刷新后重新操作。".into());
        }
        Ok(())
    }
    fn publish(&self, response: &mut Value) {
        response["sequence"] = self.generation.into();
        if let Some(t) = &self.task {
            if t.running()
                || (response["pid"] == t.owner.pid && response["world_session"] == t.owner.token)
            {
                response["task"] = t.view();
            }
        }
    }
    fn launch(&mut self, owner: World, plan: Plan, sequence: u64, lead: u32) -> Result<Value> {
        self.ready(sequence)?;
        let id = self.generation.checked_add(1).ok_or("请重启工具")?;
        let task = Arc::new(Task::new(id, owner, plan, lead));
        let job = task.clone();
        let handle = thread::Builder::new()
            .name("local-weather".into())
            .spawn(move || {
                let result = run::start(&job);
                job.finish(result);
            })
            .map_err(|_| "天气控制线程未能启动。")?;
        self.generation = id;
        self.task = Some(task.clone());
        self.thread = Some(handle);
        Ok(json!({"ok":true,"sequence":id,"task":task.view()}))
    }
    fn cancel(&self, id: u64) -> Result<Value> {
        let Some(t) = self.task.as_ref().filter(|t| t.id == id) else {
            return Err("天气任务已变化，请先刷新。".into());
        };
        if t.running() {
            t.stop();
            if let Some(handle) = &self.thread {
                handle.thread().unpark()
            }
        }
        Ok(json!({"ok":true,"sequence":id,"task":t.view()}))
    }
}
fn fail(error: String) -> Value {
    json!({"ok":false,"error":error})
}
#[tauri::command(async)]
pub(crate) fn read_weather_control() -> Value {
    let mut res = GameWeather::open(None)
        .and_then(|mut g| g.status())
        .unwrap_or_else(fail);
    SERVICE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish(&mut res);
    res
}
#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn start_weather_control(
    pid: u32,
    world_session: String,
    sequence: u64,
    plan: Plan,
    confirmed: bool,
    lead_seconds: Option<u32>,
) -> Value {
    let start = || -> Result<Value> {
        if plan.hazard() && !confirmed {
            return Err("特殊天气必须确认后才会执行。".into());
        }
        let lead = lead_seconds.unwrap_or(0);
        if lead > 0 && (!plan.hazard() || !matches!(lead, 3 | 5)) {
            return Err("仅特殊天气可设置 3 秒或 5 秒的准备时间。".into());
        }
        let owner = World::new(pid, world_session)?;
        SERVICE.lock().map_err(|_| BUSY)?.ready(sequence)?;
        let mut game = GameWeather::open(Some(&owner))?;
        plan.validate(game.map)?;
        if matches!(plan, Plan::FireRain { .. }) {
            game.local.fire_rain_ready()?;
        }
        game.sample()?;
        SERVICE
            .lock()
            .map_err(|_| BUSY)?
            .launch(owner, plan, sequence, lead)
    };
    start().unwrap_or_else(fail)
}
#[tauri::command(async)]
pub(crate) fn stop_weather_control(id: u64) -> Value {
    SERVICE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .cancel(id)
        .unwrap_or_else(fail)
}
pub(crate) fn on_exit() {
    let handle = {
        let mut s = SERVICE.lock().unwrap_or_else(|e| e.into_inner());
        s.closing = true;
        if let Some(t) = &s.task {
            t.stop();
        }
        s.thread.take()
    };
    if let Some(h) = handle {
        h.thread().unpark();
        let _ = h.join();
    }
}

#[cfg(test)]
mod tests;
