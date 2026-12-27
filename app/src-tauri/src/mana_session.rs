//! Current mana, capacity and low-mana replenishment share one session.
mod transaction;
use crate::world_session::{self, World};
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::{Mutex, MutexGuard};
use transaction::{Failure, Live, Store};
#[cfg(test)]
mod tests;

type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(super) struct Pair {
    current: f32,
    maximum: f32,
}

impl Pair {
    pub(super) fn new(current: f32, maximum: f32) -> Result<Self> {
        if !(0.0..=maximum).contains(&current)
            || !(0. < maximum && maximum <= crate::MANA_CONTROL_MAX as f32)
        {
            return Err("法力或上限读数无效".into());
        }
        Ok(Self { current, maximum })
    }
    fn target(self, operation: &str, value: Option<f64>, sync: Option<bool>) -> Result<Self> {
        if let Some(sync) = sync {
            let n = value
                .filter(|v| v.is_finite() && v.abs() <= crate::MANA_CONTROL_MAX)
                .ok_or("法力上限参数无效")?;
            let maximum = match operation {
                "set" => n,
                "add" => f64::from(self.maximum) + n,
                "multiply" => f64::from(self.maximum) * n,
                _ => return Err("未知法力上限操作".into()),
            };
            if maximum <= 0. || maximum > crate::MANA_CONTROL_MAX {
                return Err("上限需大于 0 且不超过 1 亿".into());
            }
            let maximum = maximum as f32;
            Self::new(
                if sync {
                    maximum
                } else {
                    self.current.min(maximum)
                },
                maximum,
            )
        } else {
            if operation == "percent" && !value.is_some_and(|v| (0.0..=100.).contains(&v)) {
                return Err("法力百分比需在 0 至 100 之间".into());
            }
            if operation == "set" && value.is_some_and(|v| v < 0.) {
                return Err("当前法力不能小于 0".into());
            }
            let current = crate::save_project::basics::mana_target(
                self.current.into(),
                self.maximum.into(),
                operation,
                value,
            )?;
            Self::new(current as f32, self.maximum)
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Rules {
    current: Option<f32>,
    maximum: Option<f32>,
    reserve: Option<(f64, f64)>,
}

#[derive(Clone, Copy)]
pub(super) enum Switch {
    Current,
    Maximum(Option<f64>),
    Reserve(Option<f64>, Option<f64>),
}
impl Switch {
    fn kind(self) -> &'static str {
        match self {
            Self::Current => "mana",
            Self::Maximum(_) => "mana_max",
            Self::Reserve(..) => "mana_reserve",
        }
    }
}
impl Rules {
    fn change(mut self, which: Switch, enable: bool, pair: Option<Pair>) -> Result<Self> {
        let read = || pair.ok_or("未确认本局法力");
        match which {
            Switch::Current => {
                if enable && self.reserve.is_some() {
                    return Err("请先停用法力保留".into());
                }
                self.current = if enable { Some(read()?.current) } else { None };
            }
            Switch::Maximum(value) => {
                self.maximum = if enable {
                    let v = value
                        .filter(|v| *v > 0. && *v <= crate::MANA_MAX_LOCK_LIMIT)
                        .ok_or("锁定上限无效")? as f32;
                    if v != read()?.maximum {
                        return Err("当前上限已变化，请重新读取".into());
                    }
                    Some(v)
                } else {
                    None
                };
            }
            Switch::Reserve(low, restore) => {
                self.reserve = if enable {
                    if self.current.is_some() {
                        return Err("请先解除当前法力锁定".into());
                    }
                    let (low, restore) =
                        (low.ok_or("缺少触发比例")?, restore.ok_or("缺少补回比例")?);
                    if !(0. <= low && low < restore && restore <= 100.) {
                        return Err("补回比例必须高于阈值，均在 0 至 100 之间".into());
                    }
                    Some((low, restore))
                } else {
                    None
                };
            }
        }
        Ok(self)
    }

    fn project(self, pair: Pair) -> Result<Pair> {
        let maximum = self.maximum.unwrap_or(pair.maximum);
        if self.current.is_some_and(|v| v > maximum) {
            return Err("锁定值已超过新上限，法力规则已停止".into());
        }
        let mut current = self.current.unwrap_or(pair.current.min(maximum));
        if let Some((low, restore)) = self.reserve {
            let at = (f64::from(maximum) * low / 100.) as f32;
            if current < at {
                current = (f64::from(maximum) * restore / 100.) as f32;
            }
        }
        Pair::new(current, maximum)
    }

    fn allows(self, before: Pair, after: Pair) -> Result<()> {
        if self.maximum.is_some() && before.maximum != after.maximum {
            return Err("请先解除法力上限锁定".into());
        }
        if self.current.is_some() && before.current != after.current {
            return Err("请先解除当前法力锁定".into());
        }
        if self.project(after)? != after {
            return Err("目标与法力保留或锁定冲突，请先停用对应规则".into());
        }
        Ok(())
    }
}
#[derive(Default)]
struct State {
    owner: Option<World>,
    rules: Rules,
    generation: u64,
    previous: Option<(Pair, Pair)>,
    error: Option<String>,
}
static STATE: std::sync::LazyLock<Mutex<State>> = std::sync::LazyLock::new(Default::default);
fn state() -> Result<MutexGuard<'static, State>> {
    STATE.lock().map_err(|_| "法力状态不可用".into())
}

impl State {
    fn observe(&mut self, world: &World, now: Pair) {
        if self.owner.as_ref() != Some(world) {
            self.clear(None);
            self.owner = Some(world.clone());
        }
        if self.previous.is_some_and(|(_, after)| now != after) {
            self.previous = None
        }
    }
    fn clear(&mut self, error: Option<String>) {
        self.generation = self.generation.wrapping_add(1);
        self.rules = Rules::default();
        self.previous = None;
        self.error = error;
    }
    fn restore(&self, world: &World, now: Pair) -> Option<Pair> {
        self.previous
            .filter(|(before, after)| {
                self.owner.as_ref() == Some(world)
                    && *after == now
                    && self.rules.allows(now, *before).is_ok()
            })
            .map(|(before, _)| before)
    }
    fn commit(
        &mut self,
        s: &mut impl Store,
        before: Pair,
        after: Pair,
        remember: bool,
    ) -> Result<()> {
        if before == after {
            return Ok(());
        }
        if let Err(failure) = transaction::apply(s, before, after) {
            let error = failure.message().to_owned();
            if failure == Failure::Unknown {
                self.clear(Some(error.clone()))
            }
            return Err(error);
        }
        self.previous = remember.then_some((before, after));
        self.error = None;
        Ok(())
    }
    fn current(&self, world: &World, ticket: u64) -> bool {
        self.owner.as_ref() == Some(world)
            && ticket == self.generation
            && self.rules != Rules::default()
    }
    fn apply_rules(&mut self, s: &mut impl Store, world: &World, ticket: u64) -> bool {
        if !self.current(world, ticket) {
            return false;
        }
        let result = (|| {
            let before = s.read()?;
            self.observe(world, before);
            let target = self.rules.project(before)?;
            self.commit(s, before, target, false)
        })();
        if let Err(error) = result {
            self.clear(Some(error));
            return false;
        }
        true
    }
}

pub(super) fn snapshot(read: impl FnOnce() -> crate::Basics) -> crate::Basics {
    // Serialize the pair and the restore record. A stale read must not erase
    // the recovery point of a newer confirmed operation.
    let guard = state();
    let mut b = read();
    if let Ok(mut s) = guard {
        let world = b
            .pid
            .zip(b.world_session.clone())
            .and_then(|(pid, t)| World::new(pid, t).ok());
        let pair = b
            .mana_current
            .zip(b.mana_max)
            .and_then(|(a, m)| Pair::new(a, m).ok());
        if let (Some(owner), Some(pair)) = (world, pair) {
            s.observe(&owner, pair);
            b.mana_restore = s.restore(&owner, pair);
        } else {
            s.clear(None);
            s.owner = None;
        }
    }
    b
}

pub(super) fn read() -> Result<Value> {
    let mut p = ctw_memory::LiveProcess::attach(crate::GAME_EXE).map_err(|e| e.to_string())?;
    let world = world_session::source(&mut p).ok_or("请先进入存档世界")?;
    let (base, path) = (p.base, p.image_path());
    let (cur, max) = ctw_game::Game::new(&mut p, base)
        .read_mana_pair(path.as_deref())
        .ok_or("法力读取失败")?;
    let pair = Pair::new(cur, max)?;
    if world_session::source(&mut p).as_ref() != Some(&world) {
        return Err("世界已变化，请重新读取".into());
    }
    Ok(
        json!({"ok":true,"state":"verified","current":pair.current,"maximum":pair.maximum,"pid":p.pid,"world_session":world}),
    )
}

pub(super) fn edit(
    owner: World,
    expected: Pair,
    op: &str,
    value: Option<f64>,
    sync: Option<bool>,
    restore_max: Option<f32>,
) -> Result<Value> {
    let mut p = owner.open()?;
    let mut guard = state()?;
    let mut s = Live {
        owner: &owner,
        process: &mut p,
    };
    let before = s.read()?;
    guard.observe(&owner, before);
    if before != expected {
        return Err("当前法力或上限已变化，请刷新核对".into());
    }
    let restore = op == "restore" && sync.is_none();
    let after = if restore {
        guard
            .restore(&owner, before)
            .filter(|pair| {
                Some(pair.maximum) == restore_max
                    && Some(f64::from(pair.current)) == value.map(|n| f64::from(n as f32))
            })
            .ok_or("恢复记录已变化，请重新核对")?
    } else {
        before.target(op, value, sync)?
    };
    guard.rules.allows(before, after)?;
    guard.commit(&mut s, before, after, !restore)?;
    Ok(
        json!({"ok":true,"changed":before!=after,"readback_ok":true,"pid":owner.pid,"world_session":owner.token,
        "before_current":before.current,"before_max":before.maximum,"current":after.current,"maximum":after.maximum}),
    )
}

pub(super) fn status(owner: Option<&World>) -> (Value, Value, Value) {
    let Ok(s) = state() else {
        return (Value::Null, Value::Null, Value::Null);
    };
    let same = s.owner.as_ref() == owner;
    let rules = if same { s.rules } else { Rules::default() };
    let (low, restore) = rules.reserve.unwrap_or((30., 80.));
    let row = |v: Option<f32>| json!({"enabled":v.is_some(),"target":v});
    (
        row(rules.current),
        row(rules.maximum),
        json!({"enabled":rules.reserve.is_some(),"low_percent":low,
        "restore_percent":restore,"error":if same{s.error.as_deref()}else{None}}),
    )
}

pub(super) fn configure(owner: World, which: Switch, enable: bool) -> Result<Value> {
    let mut p = if enable { Some(owner.open()?) } else { None };
    let mut g = state()?;
    if !enable && g.owner.as_ref() != Some(&owner) {
        return Err("法力规则不属于当前世界，请刷新".into());
    }
    let mut first = None;
    let rules = if let Some(p) = p.as_mut() {
        let mut s = Live {
            owner: &owner,
            process: p,
        };
        let now = s.read()?;
        g.observe(&owner, now);
        let rules = g.rules.change(which, true, Some(now))?;
        let after = rules.project(now)?;
        g.commit(&mut s, now, after, false)?;
        first = Some(json!({"changed":now!=after,"current":after.current,"maximum":after.maximum}));
        rules
    } else {
        g.rules.change(which, false, None)?
    };
    // One worker handles all compatible mana rules. Updating or dropping
    // one switch does not restart or invalidate another switch.
    let spawn = g.rules == Rules::default() && rules != Rules::default();
    g.rules = rules;
    g.error = None;
    if rules == Rules::default() {
        g.generation = g.generation.wrapping_add(1)
    }
    let target = match which {
        Switch::Current => rules.current,
        Switch::Maximum(_) => rules.maximum,
        _ => None,
    };
    let result = json!({"ok":true,"pid":owner.pid,"world_session":owner.token,"kind":which.kind(),"enabled":enable,
        "value":target,"target":target,"low_percent":rules.reserve.map(|v|v.0),"restore_percent":rules.reserve.map(|v|v.1),"first":first});
    if spawn {
        let ticket = g.generation;
        let mut p = p.ok_or("法力会话不可用")?;
        let start = std::thread::Builder::new()
            .name("mana-rules".into())
            .spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_millis(350));
                let Ok(mut g) = state() else { return };
                let mut s = Live {
                    owner: &owner,
                    process: &mut p,
                };
                if !g.apply_rules(&mut s, &owner, ticket) {
                    return;
                }
            });
        if start.is_err() {
            let error = "法力规则任务启动失败，请刷新核对".to_owned();
            g.clear(Some(error.clone()));
            return Err(error);
        }
    }
    Ok(result)
}
