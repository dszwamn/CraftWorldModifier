//! A lock keeps only the captured level's progress. A level change or
//! pending reward ends the lock without changing any level or reward.
use crate::{
    world_session::World,
    xp_control::{self, XpState},
};
use ctw_memory::LiveProcess;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Mutex;

type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct Expected {
    xp: i32,
    level: i32,
    level_start_xp: i32,
    next_xp: i32,
}

impl From<&XpState> for Expected {
    fn from(s: &XpState) -> Self {
        Self {
            xp: s.xp,
            level: s.level,
            level_start_xp: s.start,
            next_xp: s.next,
        }
    }
}
impl Expected {
    fn valid(self) -> bool {
        self.level >= 1
            && self.level_start_xp >= 0
            && (self.level == 1) == (self.level_start_xp == 0)
            && self.level_start_xp <= self.xp
            && self.xp < self.next_xp
    }
    fn verify(self, s: &XpState) -> Result<()> {
        if !self.valid() || self != Self::from(s) {
            return Err("经验或本级范围已变化，请刷新后重新确认".into());
        }
        Ok(())
    }
    fn same_level(self, actual: Self) -> bool {
        self.valid()
            && actual.valid()
            && Self {
                xp: actual.xp,
                ..self
            } == actual
    }
}

#[derive(Debug, PartialEq)]
enum Goal {
    Same,
    Progress(i32),
    Promote(i32),
}

fn plan(s: &XpState, expected: Expected, action: &str, value: Option<f64>) -> Result<Goal> {
    expected.verify(s)?;
    if action == "set" && value.is_some_and(|n| n.fract() != 0.) {
        return Err("经验必须是整数".into());
    }
    let target = xp_control::target(s, action, value)?;
    if matches!(action, "level" | "add_levels" | "max_level") && target < s.next {
        return Err("目标等级必须高于当前等级".into());
    }
    if action == "next" && s.target_supported && s.level as usize + 1 >= s.thresholds.len() {
        return Err("当前已是等级表的最高级".into());
    }
    if target == s.xp {
        return Ok(Goal::Same);
    }
    if target < s.start {
        return Err("降级需要同时调整等级和累计经验，请使用基础副本".into());
    }
    if target >= s.next {
        return if matches!(action, "level" | "next" | "add_levels" | "max_level") {
            Ok(Goal::Promote(target))
        } else {
            Err("跨级请使用目标等级或到下一级".into())
        };
    }
    Ok(Goal::Progress(target))
}

pub(super) fn confirmed_level(before: &XpState, after: &XpState, target: i32) -> bool {
    if after.xp != target
        || after.level <= before.level
        || after.start != target
        || !Expected::from(after).valid()
    {
        return false;
    }
    if before.target_supported {
        before.thresholds == after.thresholds
            && after.target_supported
            && before.thresholds.get(after.level as usize - 1) == Some(&target)
    } else {
        after.level == before.level + 1 && target == before.next
    }
}

fn read(owner: &World, p: &mut LiveProcess) -> Result<XpState> {
    owner.check(p)?;
    let s = crate::xp_state_from(p)?;
    owner.check(p)?;
    if !Expected::from(&s).valid() {
        return Err("当前经验与等级区间不符".into());
    }
    Ok(s)
}

fn progress(owner: &World, p: &mut LiveProcess, before: &XpState, target: i32) -> Result<Expected> {
    let expected = Expected::from(before);
    let after = Expected {
        xp: target,
        ..expected
    };
    if !expected.same_level(after) {
        return Err("只能在当前等级内调整进度".into());
    }
    let (base, image) = (p.base, p.image_path());
    let _pause = p
        .suspend()
        .map_err(|e| format!("无法暂停游戏，未调整经验 · {e}"))?;
    if &read(owner, p)? != before {
        return Err("经验或等级表已变化，未提交".into());
    }
    let wrote = ctw_game::Game::new(p, base)
        .write_xp(target, image.as_deref())
        .is_ok();
    let actual = read(owner, p)?;
    if actual.thresholds != before.thresholds || !wrote || after.verify(&actual).is_err() {
        return Err("经验或等级读回未确认，请先核对本局进度".into());
    }
    Ok(after)
}

fn direct_promote(
    owner: &World,
    p: &mut LiveProcess,
    before: &XpState,
    target_xp: i32,
) -> Result<Value> {
    let _pause = p
        .suspend()
        .map_err(|error| format!("无法暂停游戏，未调整等级 · {error}"))?;
    owner.check(p)?;
    let base = p.base;
    let image = p.image_path();
    promote_checked(
        &mut ctw_game::Game::new(p, base),
        image.as_deref(),
        before,
        target_xp,
    )
}

// Both promotion paths use the same receipt. requested_xp is the planned
// threshold, independent of what was actually observed after the operation.
pub(super) fn promotion_receipt(
    before: Expected,
    after: Expected,
    target_xp: i32,
    native: bool,
) -> Value {
    json!({
        "ok":true, "changed":true, "native":native, "readback_ok":true,
        "before":before, "after":after, "requested_xp":target_xp,
        "message": if native {"已通过游戏原生经验结算处理"} else {"已核对目标等级和累计经验"}
    })
}

fn promote_checked<M: ctw_memory::MemorySource>(
    game: &mut ctw_game::Game<'_, M>,
    image: Option<&str>,
    before: &XpState,
    target_xp: i32,
) -> Result<Value> {
    let target_level = before
        .thresholds
        .iter()
        .position(|value| *value == target_xp)
        .filter(|index| *index + 1 < before.thresholds.len())
        .map(|index| index as i32 + 1)
        .filter(|level| *level > before.level)
        .ok_or("目标经验没有对应的等级边界")?;
    if crate::xp_control::read(game, image)? != *before {
        return Err("经验或等级表已变化，未提交".into());
    }
    let object = game
        .peek_i32(game.base + game.reads.levels)
        .filter(|value| ctw_game::valid_runtime_pointer(*value))
        .map(|value| value as u32)
        .ok_or("经验对象未读取到")?;
    let level_address = object + ctw_game::offsets::XP_LEVEL;
    let xp_address = object + ctw_game::offsets::XP_VALUE;
    if game.peek_i32(level_address) != Some(before.level)
        || game.peek_i32(xp_address) != Some(before.xp)
    {
        return Err("提交前经验或等级已变化，请刷新".into());
    }
    let result = game
        .write_i32(xp_address, target_xp)
        .and_then(|_| game.write_i32(level_address, target_level))
        .map_err(|err| format!("等级写入失败：{err}"))
        .and_then(|_| xp_control::read(game, image))
        .and_then(|after| {
            if after.level == target_level && confirmed_level(before, &after, target_xp) {
                Ok(Expected::from(&after))
            } else {
                Err("等级、经验或等级表读回不一致".into())
            }
        });
    match result {
        Ok(after) => Ok(promotion_receipt(
            Expected::from(before),
            after,
            target_xp,
            false,
        )),
        Err(error) => {
            // Attempt both restorations even if one fails. Only a verified
            // restoration permits the user to issue a fresh request.
            let same = game.peek_i32(game.base + game.reads.levels) == Some(object as i32);
            if same {
                let _ = game.write_i32(xp_address, before.xp);
                let _ = game.write_i32(level_address, before.level);
            }
            let restored = same && xp_control::read(game, image).as_ref() == Ok(before);
            let status = if restored {
                "已回滚"
            } else {
                "回滚未确认，请先核对游戏"
            };
            Ok(
                json!({"ok":false,"error":format!("{error}，{status}"),"requested_xp":target_xp,
                "retry_safe":restored,"submitted":!restored,"rolled_back":restored}),
            )
        }
    }
}

#[derive(Default)]
struct State {
    ticket: u64,
    owner: Option<World>,
    held: Option<Expected>,
    error: Option<String>,
}

impl State {
    fn active(&self, ticket: u64) -> bool {
        self.ticket == ticket && self.held.is_some()
    }
    fn start(&mut self, owner: World, target: Expected) -> Result<u64> {
        if self.held.is_some() {
            return Err("已有经验锁，请刷新后再试".into());
        }
        if !target.valid() {
            return Err("无法确认本级经验范围".into());
        }
        self.ticket = self.ticket.wrapping_add(1);
        self.owner = Some(owner);
        self.held = Some(target);
        self.error = None;
        Ok(self.ticket)
    }
    fn stop(&mut self, owner: &World) -> Result<()> {
        if self.held.is_some() && self.owner.as_ref() != Some(owner) {
            return Err("经验锁属于其他世界，请刷新".into());
        }
        self.held = None;
        self.error = None;
        Ok(())
    }
    fn tick(&mut self, ticket: u64, apply: impl FnOnce(&World, Expected) -> Result<()>) -> bool {
        if !self.active(ticket) {
            return false;
        }
        let (Some(owner), Some(target)) = (&self.owner, self.held) else {
            return false;
        };
        if let Err(error) = apply(owner, target) {
            self.held = None;
            self.error = Some(error);
            return false;
        }
        true
    }
}

static STATE: std::sync::LazyLock<Mutex<State>> = std::sync::LazyLock::new(Default::default);
pub(super) fn status(world: Option<&World>) -> Value {
    let Ok(s) = STATE.lock() else {
        return Value::Null;
    };
    let same = world.is_some() && s.owner.as_ref() == world;
    let target = if same { s.held.map(|v| v.xp) } else { None };
    json!({"enabled":target.is_some(),"target":target,"error":if same{s.error.as_deref()}else{None}})
}

fn step(p: &mut LiveProcess, owner: &World, held: Expected) -> Result<()> {
    let _queue = crate::NATIVE_QUEUE_LOCK
        .lock()
        .map_err(|_| "经验队列不可用")?;
    owner.check(p)?;
    crate::portal_director::ensure_no_pending_xp(p)?;
    let s = read(owner, p)?;
    if !held.same_level(Expected::from(&s)) {
        return Err("等级或区间发生变化，已停止经验锁定".into());
    }
    if s.xp != held.xp {
        progress(owner, p, &s, held.xp)?;
    }
    Ok(())
}

pub(super) fn configure(owner: World, enabled: bool, expected: Option<Expected>) -> Result<Value> {
    let mut state = STATE.lock().map_err(|_| "经验锁状态不可用")?;
    if !enabled {
        state.stop(&owner)?;
        return Ok(
            json!({"ok":true,"kind":"xp","pid":owner.pid,"world_session":owner.token,"enabled":false,"target":null}),
        );
    }
    let held = expected.ok_or("缺少本级经验读数")?;
    let mut p = owner.open()?;
    let _queue = crate::NATIVE_QUEUE_LOCK
        .lock()
        .map_err(|_| "经验队列不可用")?;
    crate::portal_director::ensure_no_pending_xp(&mut p)?;
    held.verify(&read(&owner, &mut p)?)?;
    let ticket = state.start(owner.clone(), held)?;
    let worker = std::thread::Builder::new()
        .name("xp-lock".into())
        .spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_millis(300));
            let Ok(mut guard) = STATE.lock() else { return };
            if !guard.tick(ticket, |o, v| step(&mut p, o, v)) {
                return;
            }
        });
    if worker.is_err() {
        state.stop(&owner)?;
        return Err("经验锁没有启动".into());
    }
    Ok(
        json!({"ok":true,"kind":"xp","pid":owner.pid,"world_session":owner.token,"enabled":true,"target":held.xp,"value":held.xp}),
    )
}

pub(super) fn execute(
    owner: World,
    expected: Expected,
    action: &str,
    value: Option<f64>,
) -> Result<Value> {
    let state = STATE.lock().map_err(|_| "经验锁状态不可用")?;
    if state.held.is_some() {
        return Err("请先解除经验锁定".into());
    }
    let mut p = owner.open()?;
    let _queue = crate::NATIVE_QUEUE_LOCK
        .lock()
        .map_err(|_| "经验队列不可用")?;
    if let Err(error) = crate::portal_director::ensure_no_pending_xp(&mut p) {
        return Ok(json!({"ok":false,"retry_safe":false,"error":error}));
    }
    let s = read(&owner, &mut p)?;
    let goal = plan(&s, expected, action, value)?;
    let mut reply = match goal {
        Goal::Same => {
            json!({"ok":true,"changed":false,"before":expected,"after":expected,"readback_ok":true})
        }
        Goal::Progress(n) => match progress(&owner, &mut p, &s, n) {
            Ok(after) => {
                json!({"ok":true,"changed":true,"before":expected,"after":after,"readback_ok":true})
            }
            Err(error) => json!({"ok":false,"retry_safe":false,"error":error}),
        },
        Goal::Promote(n) if ctw_memory::supports_steam_write(p.read_only_build()) => {
            direct_promote(&owner, &mut p, &s, n)?
        }
        Goal::Promote(n) => crate::xp_native_to_target(p, &owner, n, &s),
    };
    reply["pid"] = owner.pid.into();
    reply["world_session"] = owner.token.into();
    Ok(reply)
}
#[cfg(test)]
mod tests;
