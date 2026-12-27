//! Time and speed are two independent edits on the same clock. Reading the
//! selected rate back cannot prove that the game advanced by that amount.
use crate::{
    locate_time_objects, save_project::basics::valid_speed, timer_session, world_session::World,
    TimeBounds, TimeReading,
};
use ctw_game::{Game, TimeState};
use ctw_memory::{LiveProcess, MemorySource};

type Result<T> = std::result::Result<T, String>;
type Addresses = (Option<u32>, Option<u32>);

impl From<&TimeState> for TimeBounds {
    fn from(t: &TimeState) -> Self {
        Self {
            day_end: t.day_end,
            sunset_mid: t.sunset_mid,
            night_begin: t.night_begin,
            night_end: t.night_end,
            sunrise_mid: t.sunrise_mid,
            cycle: t.cycle,
        }
    }
}

pub(super) fn reading(
    pid: u32,
    world_session: Option<String>,
    t: &TimeState,
    speed: Option<(f32, f32)>,
) -> TimeReading {
    TimeReading {
        ok: true,
        world_session,
        pid: Some(pid),
        day_count: Some(t.day_count),
        current: Some(t.current),
        cycle: Some(t.cycle),
        phase: Some(t.phase.into()),
        bounds: Some(t.into()),
        speed: speed.map(|(_, selected)| selected),
        active_speed: speed.map(|(active, _)| active),
        error: None,
    }
}

#[derive(Clone, Copy)]
pub(super) enum Request {
    Time {
        day: u32,
        bounds: TimeBounds,
        seconds: f32,
    },
    Speed {
        expected: f32,
        paused: bool,
        speed: f32,
    },
}

impl Request {
    fn kind(self) -> &'static str {
        match self {
            Self::Time { .. } => "game_time",
            Self::Speed { .. } => "game_speed",
        }
    }
    fn validate(self) -> Result<()> {
        match self {
            Self::Time {
                bounds, seconds, ..
            } if (0. ..bounds.cycle).contains(&seconds)
                && bounds.cycle.is_finite()
                && bounds.cycle <= ctw_game::time_offsets::MAX_CYCLE =>
            {
                Ok(())
            }
            Self::Speed {
                expected, speed, ..
            } if valid_speed(expected) && valid_speed(speed) => Ok(()),
            Self::Time { .. } => Err("时刻应在本日范围内，不能达到或超过全天长度".into()),
            Self::Speed { .. } => Err("设定速度必须在 0.25 至 20 倍之间".into()),
        }
    }
}

fn day<M: MemorySource>(g: &Game<'_, M>, address: u32) -> Result<TimeState> {
    if g.peek_i32(address) != Some(g.base.wrapping_add(g.reads.daytime) as i32) {
        return Err("昼夜对象已变化，请刷新".into());
    }
    g.read_time_state(address)
        .ok_or_else(|| "昼夜读数不可用".into())
}

fn rate<M: MemorySource>(g: &Game<'_, M>, address: u32) -> Option<(f32, f32)> {
    // V1 keeps the object vtable at a fixed module RVA. Steam 27501645 uses
    // the current Game singleton pointer instead, so the old vtable check
    // would reject a valid current-build object before reading its fields.
    // Keep both identities checked so stale mock/runtime handles still fail.
    let identity_ok = if g.reads.steam.is_some() {
        g.peek_i32(g.base.wrapping_add(g.reads.game)) == Some(address as i32)
    } else {
        let vt = g
            .base
            .wrapping_add(ctw_game::game_offsets::V1_GAME_VTABLE_RVA);
        g.peek_i32(address) == Some(vt as i32)
    };
    if !identity_ok {
        return None;
    }
    g.read_game_speed(address).filter(|(active, selected)| {
        (*active == 0. || valid_speed(*active)) && valid_speed(*selected)
    })
}

// Manual changes are made while the world stays on the same frame.
// A clock change must never reset the selected speed or increment the day.
fn transact<M: MemorySource>(
    g: &mut Game<'_, M>,
    owner: &World,
    addresses: Addresses,
    request: Request,
) -> Result<TimeReading> {
    request.validate()?;
    let clock = addresses.0.ok_or("未找到昼夜读数")?;
    let t = day(g, clock)?;
    let before = addresses.1.and_then(|a| rate(g, a));
    let (target, selected) = match request {
        Request::Time {
            day,
            bounds,
            seconds,
        } => {
            if day != t.day_count || bounds != TimeBounds::from(&t) {
                return Err("天数或昼夜周期已变化，请重新选择时刻".into());
            }
            if t.current != seconds && g.write_time(clock, seconds) != Some(seconds) {
                return Err("时刻读回未确认，请刷新核对".into());
            }
            (seconds, before)
        }
        Request::Speed {
            expected,
            paused,
            speed,
        } => {
            let address = addresses.1.ok_or("未找到速度读数")?;
            let (active, old) = before.ok_or("速度读数无效")?;
            if old != expected || paused != (active == 0.) {
                return Err("速度或暂停状态已变化，请重新选择".into());
            }
            if speed != old && g.write_game_speed(address, speed) != Some(speed) {
                return Err("设定速度读回未确认，请刷新核对".into());
            }
            (t.current, Some((active, speed)))
        }
    };
    let after = day(g, clock)?;
    let pair = addresses.1.and_then(|a| rate(g, a));
    let pair_ok = match request {
        Request::Time { .. } => pair == selected,
        Request::Speed { paused, speed, .. } => pair.is_some_and(|(active, source)| {
            (active == 0.0) == paused && (source - speed).abs() <= f32::EPSILON
        }),
    };
    if t.day_count != after.day_count
        || TimeBounds::from(&t) != TimeBounds::from(&after)
        || after.current != target
        || !pair_ok
    {
        return Err("昼夜或倍率结果不符，请核对本局".into());
    }
    Ok(reading(owner.pid, Some(owner.token.clone()), &after, pair))
}

pub(super) fn apply(pid: u32, token: String, req: Request) -> Result<TimeReading> {
    req.validate()?;
    let owner = World::new(pid, token)?;
    let _manual = timer_session::manual(req.kind())?;
    let mut p = owner.open()?;
    let addresses = locate_time_objects(&mut p);
    let base = p.base;
    let _frame = p
        .suspend()
        .map_err(|e| format!("未能核对同一帧，未调整 · {e}"))?;
    owner.check(&mut p)?;
    let r = transact(&mut Game::new(&mut p, base), &owner, addresses, req)?;
    owner.check(&mut p)?;
    Ok(r)
}

// Continuous locks do not pause the game. Read back the selected rate or
// the immediate clock value; fail closed on unexpected changes.
pub(super) fn hold(p: &mut LiveProcess, owner: &World, kind: &str, target: f32) -> Result<()> {
    let (clock, speed) = locate_time_objects(p);
    owner.check(p)?;
    let base = p.base;
    let mut g = Game::new(p, base);
    match kind {
        "game_time" => {
            let address = clock.ok_or("未找到昼夜读数")?;
            let t = day(&g, address)?;
            if !(0. ..t.cycle).contains(&target) {
                return Err("锁定时刻超出当前昼夜周期".into());
            }
            if t.current != target
                && !g
                    .write_time(address, target)
                    .is_some_and(|v| (v - target).abs() <= 0.05)
            {
                return Err("游戏时刻未确认，已停止锁定".into());
            }
        }
        "game_speed" => {
            let address = speed.ok_or("未找到速度读数")?;
            let (_, current) = rate(&g, address).ok_or("速度读数无效")?;
            if !valid_speed(target)
                || (current != target && g.write_game_speed(address, target) != Some(target))
            {
                return Err("设定速度未确认，已停止锁定".into());
            }
        }
        _ => return Err("未知的时钟操作".into()),
    }
    owner.check(p)
}

#[cfg(test)]
mod tests;
