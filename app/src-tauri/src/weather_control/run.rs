//! One worker per game session. The worker owns cleanup, even after the tab closes.
use super::*;
use Plan::*;
const STALL: &str = "没有读到游戏时间推进，请退出暂停或菜单，回到存档。";

/// Only fixed in-game weather operations. Tests use a synthetic clock and a fake sky.
pub(super) trait Sky {
    type Funnel: Copy;
    fn sample(&mut self) -> Result<Reading>;
    fn sunny(&mut self, keep: bool) -> Result<()>;
    fn climate(&mut self, target: i32) -> Result<()>;
    fn rain(&mut self, snow: bool, level: i32, band: Option<(f32, f32)>) -> Result<bool>;
    fn release(&mut self, prior: &Reading, fade: bool, sunny: bool, controlled: bool)
        -> Result<()>;
    fn event(&mut self, kind: Hazard, x: i32, y: i32) -> Result<Option<Self::Funnel>>;
    /// The native flash lasts one game second. A request receipt alone proves no flash.
    fn flashing(&mut self) -> Result<bool>;
    fn exists(&mut self, t: Self::Funnel) -> Result<bool>;
    fn settle(&mut self, t: Self::Funnel, col: i32, row: i32) -> Result<()>;
}

impl Sky for GameWeather {
    type Funnel = LiveTornado;
    fn sample(&mut self) -> Result<Reading> {
        GameWeather::sample(self)
    }
    fn sunny(&mut self, keep: bool) -> Result<()> {
        self.check()?;
        self.local.sunny(keep)
    }
    fn climate(&mut self, target: i32) -> Result<()> {
        self.check()?;
        self.local.climate(target)
    }
    fn rain(&mut self, snow: bool, level: i32, band: Option<(f32, f32)>) -> Result<bool> {
        self.check()?;
        self.local.precipitate(snow, level, band)
    }
    fn release(
        &mut self,
        prior: &Reading,
        fade: bool,
        sunny: bool,
        controlled: bool,
    ) -> Result<()> {
        self.check()?;
        self.local.release(prior, fade, sunny, controlled)
    }
    fn event(&mut self, kind: Hazard, x: i32, y: i32) -> Result<Option<LiveTornado>> {
        let _gate = crate::NATIVE_QUEUE_LOCK
            .try_lock()
            .map_err(|_| "另一项游戏操作正在进行，已停止本批天气。")?;
        self.check()?;
        crate::pets::check_item_update(&self.p)?;
        let event = self.local.event(kind, x, y)?;
        self.check()?;
        Ok(event)
    }
    fn flashing(&mut self) -> Result<bool> {
        self.check()?;
        let base = self.p.base;
        let reading = Game::new(&mut self.p, base)
            .read_weather_state()
            .ok_or("无法核对游戏闪光状态，未继续发送。")?;
        self.check()?;
        match (reading.lightning_state, reading.lightning_timer) {
            (Some(0), _) => Ok(false),
            (Some(1), Some(t)) if (0.0..=1.25).contains(&t) => Ok(true),
            _ => Err("游戏的闪光计时异常，已停止后续闪电。".into()),
        }
    }
    fn exists(&mut self, t: LiveTornado) -> Result<bool> {
        self.local.alive(t)
    }
    fn settle(&mut self, t: LiveTornado, col: i32, row: i32) -> Result<()> {
        self.check()?;
        self.local.settle(t, col, row)
    }
}

#[derive(Clone, Copy)]
struct Spawn<T> {
    object: T,
    col: i32,
    row: i32,
    started: Duration,
}
pub(super) struct Runner<'a, T> {
    task: &'a Task,
    map: Map,
    original: Reading,
    changed: bool,
    next: Duration,
    began: Option<Duration>,
    unverified: Option<Duration>,
    count: u32,
    flash_busy: Option<Duration>,
    active: Vec<Spawn<T>>,
}
const MS: fn(u64) -> Duration = Duration::from_millis;
impl<'a, T: Copy> Runner<'a, T> {
    pub fn new(task: &'a Task, map: Map, original: Reading) -> Self {
        Self {
            task,
            map,
            original,
            changed: false,
            next: Duration::ZERO,
            began: None,
            unverified: None,
            count: 0,
            flash_busy: None,
            active: Vec::new(),
        }
    }
    fn report(&self, m: &str, band: Option<(f32, f32)>) {
        self.task.edit(|p| {
            p.message = m.to_owned();
            p.current = band;
            p.emitted = self.count;
            if self.began.is_some() && p.active_since.is_none() {
                p.active_since = Some(Instant::now())
            }
        })
    }
    fn awaiting(&mut self, now: Duration) -> Result<()> {
        if now.saturating_sub(*self.unverified.get_or_insert(now)) >= Duration::from_secs(12) {
            return Err("天气切换未能确认。请检查游戏是否暂停或当前地图是否允许降水。".into());
        }
        self.report("等待游戏完成天气切换…", None);
        Ok(())
    }

    // Some = finished. Duration starts when the requested weather is first observed.
    pub fn step(
        &mut self,
        sky: &mut impl Sky<Funnel = T>,
        now: Duration,
    ) -> Result<Option<&'static str>> {
        let plan = self.task.plan;
        let elapsed = now.saturating_sub(self.began.unwrap_or(now));
        if self.task.stopped() {
            return Ok(Some("已停止"));
        }
        let state = sky.sample()?;
        if self.began.is_some()
            && plan
                .seconds()
                .is_some_and(|d| d > 0 && elapsed >= Duration::from_secs(d.into()))
        {
            return Ok(Some("计时结束"));
        }
        if let Some((snow, level)) = plan.rain() {
            let band = plan.band(self.map, elapsed.as_secs_f32());
            let wanted = if snow { Kind::Snow } else { Kind::Rain };
            let aligned = state.kind == wanted
                && state.level == level
                && state.forced == level
                && state.climate == i32::from(!snow);
            self.changed = true;
            if (!aligned || band.is_some()) && !sky.rain(snow, level, band)? {
                self.awaiting(now)?;
                return Ok(None);
            }
            if !aligned {
                let check = sky.sample()?;
                if check.kind != wanted
                    || check.level != level
                    || check.forced != level
                    || check.climate != i32::from(!snow)
                {
                    self.awaiting(now)?;
                    return Ok(None);
                }
            }
            self.unverified = None;
            if !matches!(plan, Lightning { .. }) {
                self.began.get_or_insert(now);
            }
            self.report(
                if band.is_some() {
                    "正在维持局部范围，游戏镜头附近可见"
                } else {
                    if let Climate { climate, .. } = plan {
                        if climate == 0 {
                            "已核实寒冷气候与降雪"
                        } else {
                            "已核实温带气候与降雨"
                        }
                    } else {
                        "已读回降水类型和强度"
                    }
                },
                band,
            );
            if !matches!(plan, Lightning { .. }) {
                return Ok(plan
                    .seconds()
                    .is_none()
                    .then_some("已触发，持续时间交给游戏"));
            }
        }
        match plan {
            Clear {}
            | Natural {}
            | Sunny { .. }
            | Climate {
                climate: 2,
                weather: Some(0),
                ..
            } => {
                let keep = plan.holds_sun();
                let hot = matches!(plan, Climate { .. });
                if hot && state.climate != 2 {
                    self.changed = true;
                    sky.climate(2)?;
                }
                if matches!(plan, Natural {})
                    && state.forced == 0
                    && state.level != 0
                    && !self.changed
                {
                    return Ok(Some("当前为自然降水，已保留本轮天气"));
                }
                self.changed = true;
                if state.level != 0
                    || state.forced != 0
                    || if keep {
                        state.timer < 500.
                    } else {
                        !(20.0..=400.0).contains(&state.timer)
                    }
                {
                    sky.sunny(keep)?;
                }
                let check = sky.sample()?;
                if check.level != 0
                    || check.forced != 0
                    || keep && check.timer < 500.
                    || hot && check.climate != 2
                {
                    self.awaiting(now)?;
                    return Ok(None);
                }
                self.unverified = None;
                self.began.get_or_insert(now);
                if keep {
                    self.report(
                        if hot {
                            "已核实炎热气候和晴天，计时期间保持晴朗"
                        } else {
                            "晴天锁定中"
                        },
                        None,
                    );
                    return Ok(None);
                }
                self.changed = false;
                return Ok(Some("已放晴，下一次降水由游戏安排"));
            }
            Climate { climate, .. } => {
                if state.climate != climate {
                    self.changed = true;
                    sky.climate(climate)?
                }
                if sky.sample()?.climate != climate {
                    return Err("地区气候未能确认。".into());
                }
                self.began.get_or_insert(now);
                self.report(
                    "已核实气候。当前降水不变，下次自然降水按本局规则决定。",
                    None,
                );
            }
            Lightning {
                count,
                interval_ms,
                seconds,
            } => {
                if now >= self.next {
                    // Never count an earlier or naturally occurring flash as a new one.
                    if sky.flashing()? {
                        if now.saturating_sub(*self.flash_busy.get_or_insert(now))
                            > Duration::from_secs(4)
                        {
                            return Err("上一轮天空闪光仍未结束，已停止后续闪电。".into());
                        }
                        self.report("等上一轮天空闪光结束再触发", None);
                        return Ok(None);
                    }
                    self.flash_busy = None;
                    if state.climate == 0 && seconds == 0 {
                        self.changed = true;
                        sky.climate(1)?;
                    }
                    self.fire(sky, Hazard::Lightning, 0, 0)?;
                    if self.count >= count {
                        self.began.get_or_insert(now);
                    }
                    self.next = now
                        + MS(if self.count < count {
                            interval_ms
                        } else {
                            2500
                        });
                    self.report("已读到天空闪光，雷声可能稍晚出现", None);
                    if self.count >= count && seconds == 0 {
                        return Ok(Some("白天可能较难看清，雷声可能稍晚出现"));
                    }
                }
            }
            FireRain {
                count, interval_ms, ..
            } => {
                self.began.get_or_insert(now);
                if now >= self.next {
                    let (x, y) = plan.point(self.map, self.count);
                    self.fire(sky, Hazard::Fireball, x, y)?;
                    self.report("已读到火球下落，命中效果由游戏决定", None);
                    self.next = now + MS(interval_ms);
                    if self.count >= count {
                        return Ok(Some("命中效果以游戏为准"));
                    }
                }
            }
            Tornado { count, seconds, .. } => {
                // Only maintain the tornadoes created by this job, never a recycled object.
                let mut pending = false;
                let mut alive = Vec::new();
                for entry in &self.active {
                    if !sky.exists(entry.object)? {
                        continue;
                    }
                    if now.saturating_sub(entry.started) < MS(2000) {
                        pending = true;
                        sky.settle(entry.object, entry.col, entry.row)?;
                    }
                    alive.push(*entry);
                }
                self.active = alive;
                if self.count >= count && seconds == 0 && !pending {
                    return Ok(Some("已完成放置，龙卷风将自然移动和消散"));
                }
                let replenish = seconds > 0 && self.active.len() < count as usize;
                if (self.count < count || replenish) && now >= self.next {
                    let (col, row) = plan.point(self.map, self.count);
                    let object = self
                        .fire(sky, Hazard::Tornado, col, row)?
                        .ok_or("龙卷风未能确认。")?;
                    self.active.push(Spawn {
                        object,
                        col,
                        row,
                        started: now,
                    });
                    if self.count >= count {
                        self.began.get_or_insert(now);
                    }
                    self.next = now + MS(if self.count < count { 400 } else { 1800 });
                }
                self.report(
                    &format!("本次创建的龙卷风仍有 {} 股在场", self.active.len()),
                    None,
                );
            }
            _ => {}
        }
        Ok(None)
    }

    fn fire(
        &mut self,
        sky: &mut impl Sky<Funnel = T>,
        kind: Hazard,
        x: i32,
        y: i32,
    ) -> Result<Option<T>> {
        if self.task.stopped() {
            return Err("已停止，未继续提交。".into());
        }
        let r = sky.event(kind, x, y)?;
        if kind == Hazard::Lightning && !sky.flashing()? {
            return Err("游戏已接收请求，但没有读到新的天空闪光。已停止后续闪电。".into());
        }
        self.count += 1;
        self.task.edit(|v| v.emitted = self.count);
        Ok(r)
    }
    pub fn finish(&self, sky: &mut impl Sky<Funnel = T>, outcome: Result<&str>) -> Result<String> {
        let plan = self.task.plan;
        let released = if self.changed {
            let rain = plan.rain().is_some();
            let fade =
                rain && (plan.seconds().is_some() || outcome.is_err() || self.began.is_none());
            let controlled = rain || plan.holds_sun() || matches!(plan, Clear {} | Natural {});
            sky.release(&self.original, fade, plan.holds_sun(), controlled)
        } else {
            Ok(())
        };
        if let Err(e) = released {
            return Err(format!(
                "{}。未确认恢复，{e}",
                outcome.as_deref().unwrap_or_else(|v| v.as_str())
            ));
        }
        let mut msg = outcome?.to_string();
        if self.changed {
            msg.push_str(if plan.rain().is_some() && plan.seconds().is_some() {
                "，已解除强度覆盖并恢复原气候，降水将逐渐消退"
            } else {
                if matches!(plan, Climate { .. }) {
                    "，已恢复原气候"
                } else {
                    "，已解除临时设置"
                }
            });
        }
        if matches!(plan, Tornado { .. } | FireRain { .. }) && self.count > 0 && self.task.stopped()
        {
            msg.push_str("，已生成的实体将继续按游戏规则活动");
        }
        Ok(msg)
    }
}

pub(super) fn start(task: &Task) -> Result<String> {
    // Leave time to switch back to the game. No pending effect owns game resources.
    let lead = Duration::from_secs(task.lead_seconds as u64);
    while !task.stopped() && task.started.elapsed() < lead {
        thread::park_timeout(lead.saturating_sub(task.started.elapsed()).min(MS(100)));
    }
    if task.stopped() {
        return Ok("已取消，未执行天气操作".into());
    }
    let mut sky = GameWeather::open(Some(&task.owner))?;
    task.plan.validate(sky.map)?;
    let original = sky.sample()?;
    if original.forced != 0
        && !matches!(
            task.plan,
            Clear {}
                | Natural {}
                | Climate { weather: None, .. }
                | Tornado { .. }
                | FireRain { .. }
                | Lightning { seconds: 0, .. }
        )
    {
        return Err("已有强度覆盖。请先停止其他天气控制或点击「恢复自然」。".into());
    }
    if task.plan.rain().is_some()
        || (original.level != 0
            && (matches!(task.plan, Clear {} | Natural {}) || task.plan.holds_sun()))
    {
        let start = Instant::now();
        while !sky.sample()?.advancing_since(&original) {
            if task.stopped() {
                return Ok("已取消，未改动天气".into());
            }
            if start.elapsed() > Duration::from_secs(3) {
                return Err(STALL.into());
            }
            thread::park_timeout(MS(90));
        }
    }
    let mut runner = Runner::new(task, sky.map, original);
    let tick = MS(match task.plan {
        Band { .. } => 60,
        Tornado { .. } => 80,
        Lightning { .. } | FireRain { .. } => 50,
        _ => 200,
    });
    let start = Instant::now();
    let outcome = loop {
        let now = start.elapsed();
        match runner.step(&mut sky, now) {
            Ok(Some(text)) => break Ok(text),
            Ok(None) => {}
            Err(error) => break Err(error),
        }
        thread::park_timeout(tick.saturating_sub(start.elapsed() - now));
    };
    runner.finish(&mut sky, outcome)
}
