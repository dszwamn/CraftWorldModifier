//! One in-memory pet target per loaded world. No saved switch, no pet-house
//! dependency and no pending order is replayed after a world or process change.
use super::{
    lifecycle::{self, PetId, Roster},
    *,
};
use ctw_memory::{LiveProcess, STEAM_27594712};
use std::sync::Condvar;

const INTERVAL: Duration = Duration::from_millis(700);
static RULE: Mutex<Option<Rule>> = Mutex::new(None);
static WAKE: Condvar = Condvar::new();
static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

#[derive(Clone, Debug)]
pub(super) struct Order {
    number: u64,
    owner: PetSession,
    kind: String,
    goal: u32,
    target: Option<PetCell>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Watching,
    Filling,
    Stopping,
    Stopped,
    Failed,
}
impl Phase {
    fn enabled(self) -> bool {
        matches!(self, Self::Watching | Self::Filling | Self::Stopping)
    }
    fn label(self) -> &'static str {
        match self {
            Self::Watching => "watching",
            Self::Filling => "filling",
            Self::Stopping => "stopping",
            Self::Stopped => "stopped",
            Self::Failed => "failed",
        }
    }
}
struct Rule {
    order: Order,
    phase: Phase,
    generated: u64,
    error: Option<String>,
}
impl Rule {
    fn to_json(&self) -> Value {
        let r = &self.order;
        json!({"enabled":self.phase.enabled(),"phase":self.phase.label(),"generated":self.generated,
            "pet_type":r.kind,"target_count":r.goal,"target":r.target.map(|p|json!({"col":p.col,"row":p.row})),
            "error":self.error})
    }
    fn matches_world(&self, pid: u32, world: Option<&str>) -> bool {
        self.order.owner.pid == pid && Some(self.order.owner.world_session.as_str()) == world
    }

    fn stop(&mut self) {
        self.phase = match self.phase {
            Phase::Filling | Phase::Stopping => Phase::Stopping,
            _ => Phase::Stopped,
        };
    }
    fn finished(&mut self, result: Result<bool, String>) {
        match result {
            Ok(added) => {
                if added {
                    self.generated += 1;
                }
                self.phase = if matches!(self.phase, Phase::Stopping | Phase::Stopped) {
                    Phase::Stopped
                } else {
                    Phase::Watching
                };
            }
            Err(error) => {
                self.error = Some(error);
                self.phase = Phase::Failed;
            }
        }
    }
}

pub(super) fn status(pid: u32, world: Option<&str>) -> Value {
    if let Ok(mut lock) = RULE.lock() {
        if let Some(rule) = lock.as_mut() {
            if rule.matches_world(pid, world) {
                return rule.to_json();
            }
            // This snapshot came from a fresh attached game under PET_LOCK.
            // A briefly unloaded world must not reactivate the previous order.
            if rule.phase.enabled() {
                rule.stop();
                WAKE.notify_all();
            }
        }
    }
    json!({"enabled":false,"phase":"off","generated":0,"error":null})
}
fn response(owner: &PetSession, state: Value) -> Value {
    json!({"ok":true,"pid":owner.pid,"world_session":owner.world_session,"auto_replenish":state})
}
fn with_order<T>(number: u64, f: impl FnOnce(&mut Rule) -> T) -> Option<T> {
    let mut current = RULE.lock().ok()?;
    current.as_mut().filter(|r| r.order.number == number).map(f)
}
fn watching(number: u64) -> bool {
    with_order(number, |s| s.phase == Phase::Watching) == Some(true)
}

pub(super) fn shutdown() {
    if let Ok(mut current) = RULE.lock() {
        if let Some(rule) = current.as_mut() {
            rule.stop();
        }
    }
    WAKE.notify_all();
}

pub(super) fn set(
    enabled: bool,
    pid: u32,
    world: String,
    pet_type: Option<String>,
    goal: Option<u32>,
    target: Option<PetCell>,
) -> Result<Value, String> {
    if !enabled {
        let mut lock = RULE.lock().map_err(|_| "补足状态暂不可用")?;
        if let Some(rule) = lock.as_mut() {
            lifecycle::match_session(&rule.order.owner, Some(pid), Some(&world))?;
            rule.stop();
            let result = response(&rule.order.owner, rule.to_json());
            WAKE.notify_all();
            return Ok(result);
        }
        return Ok(
            json!({"ok":true,"pid":pid,"world_session":world,"auto_replenish":{"enabled":false,"phase":"off","generated":0}}),
        );
    }
    let goal = goal
        .filter(|n| (1..=20).contains(n))
        .ok_or("同类宠物目标数量应为 1 到 20")?;
    let kind = normalize_pet_type(pet_type.as_deref().ok_or("请选择宠物种类")?)?;
    let _lock = PET_LOCK
        .try_lock()
        .map_err(|_| "宠物操作尚未完成，请稍后再试")?;
    let mut process = attach()?;
    if process.read_only_build() != Some(STEAM_27594712) {
        return Err("当前游戏版本未匹配宠物自动补足".into());
    }
    let owner = writable_pet_session(&mut process)?;
    lifecycle::match_session(&owner, Some(pid), Some(&world))?;
    reconcile_pending_current_spawn(&mut process)?;
    resolve_spawn_point(&mut process, target)?;
    lifecycle::roster(&mut process, &owner)?;
    let clock = crate::locate_time_objects(&mut process)
        .0
        .ok_or("游戏尚未进入存档世界")?;
    pet_clock(&mut process, clock).ok_or("游戏时间不可读")?;
    let order = Order {
        number: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        owner: owner.clone(),
        kind,
        goal,
        target,
    };
    let mut current = RULE.lock().map_err(|_| "补足状态暂不可用")?;
    if let Some(rule) = current.as_mut().filter(|s| s.phase.enabled()) {
        if rule.order.owner == owner {
            return Err("已有自动补足任务，请先停止再更改目标".into());
        }
        rule.stop();
    }
    let rule = Rule {
        order: order.clone(),
        phase: Phase::Watching,
        generated: 0,
        error: None,
    };
    let result = response(&owner, rule.to_json());
    *current = Some(rule);
    WAKE.notify_all();
    let number = order.number;
    if let Err(error) = thread::Builder::new()
        .name("pet-replenish".into())
        .spawn(move || {
            if std::panic::catch_unwind(|| watch(order, clock)).is_err() {
                with_order(number, |r| {
                    r.finished(Err("补足任务意外退出，请刷新宠物列表".into()))
                });
            }
        })
    {
        *current = None;
        return Err(format!("补足任务未启动，{error}"));
    }
    Ok(result)
}

#[derive(Default)]
struct Observation {
    last: Option<(Vec<u32>, (u32, u32))>,
}
impl Observation {
    fn observe(&mut self, pets: &Roster, order: &Order, time: (u32, u32)) -> bool {
        let ids: Vec<_> = pets
            .iter()
            .filter(|p| p.kind == order.kind)
            .map(|p| p.serial)
            .collect();
        if ids.len() >= order.goal as usize {
            self.last = None;
            return false;
        }
        let ready = self
            .last
            .as_ref()
            .is_some_and(|(prev, t)| prev == &ids && *t != time);
        self.last = if ready { None } else { Some((ids, time)) };
        ready
    }
}

// The stock check is repeated in the same game frame as the existing
// direct-creation request, after waiting for any unrelated operation.
const SATISFIED: &str = "同类宠物已足够";
const CANCELLED: &str = "自动补足已停止";
pub(super) struct Reservation {
    _lock: std::sync::MutexGuard<'static, Option<Rule>>,
}

// Serialize Stop with the instant of submission. No lock is held while
// waiting for game frames or verifying the newly registered pet.
pub(super) fn reserve(p: &mut LiveProcess, order: &Order) -> Result<Reservation, String> {
    let current = lifecycle::roster(p, &order.owner)?;
    if lifecycle::count_kind(&current, &order.kind) >= order.goal {
        return Err(SATISFIED.into());
    }
    let lock = RULE.lock().map_err(|_| "补足状态暂不可用")?;
    if !lock
        .as_ref()
        .is_some_and(|r| r.order.number == order.number && r.phase == Phase::Filling)
    {
        return Err(CANCELLED.into());
    }
    Ok(Reservation { _lock: lock })
}

fn next_one(p: &mut LiveProcess, order: &Order, before: &Roster) -> Result<bool, String> {
    match spawn_one_current_direct(
        p,
        &order.kind,
        Some(&order.owner),
        order.target,
        Some(order),
    ) {
        Err(e) if !e.submitted && matches!(e.message.as_str(), SATISFIED | CANCELLED) => Ok(false),
        Err(e) => Err(format!("自动补足已停止。{}", e.message)),
        Ok(row) => {
            let id = PetId::from_result(&row)?;
            let after = lifecycle::roster(p, &order.owner)?;
            if id.kind != order.kind
                || before.iter().any(|r| r.serial == id.serial)
                || !after.contains(&id)
            {
                return Err("新增宠物未能确认，自动补足已停止，请刷新核对".into());
            }
            Ok(true)
        }
    }
}

fn tick(order: &Order, clock: u32, sample: &mut Observation) -> Result<(), String> {
    let Ok(_guard) = PET_LOCK.try_lock() else {
        return Ok(());
    };
    if !watching(order.number) {
        return Ok(());
    }
    let mut process = attach()?;
    let now = writable_pet_session(&mut process)?;
    validate_restore_session(&order.owner, &now)?;
    if process.read_only_build() != Some(STEAM_27594712) {
        return Err("游戏版本已变化，补足已停止".into());
    }
    let time = pet_clock(&mut process, clock).ok_or("本局时钟已变化，补足已停止")?;
    let pets = lifecycle::roster(&mut process, &order.owner)?;
    if !sample.observe(&pets, order, time) {
        return Ok(());
    }
    if with_order(order.number, |rule| {
        if rule.phase != Phase::Watching {
            return false;
        }
        rule.phase = Phase::Filling;
        true
    }) != Some(true)
    {
        return Ok(());
    }
    let result = next_one(&mut process, order, &pets);
    with_order(order.number, |rule| rule.finished(result));
    Ok(())
}

fn watch(order: Order, clock: u32) {
    let mut sample = Observation::default();
    while watching(order.number) {
        if let Err(error) = tick(&order, clock, &mut sample) {
            with_order(order.number, |r| r.finished(Err(error)));
            return;
        }
        let Ok(current) = RULE.lock() else { return };
        let active = |state: &mut Option<Rule>| {
            state
                .as_ref()
                .is_some_and(|r| r.order.number == order.number && r.phase == Phase::Watching)
        };
        if WAKE.wait_timeout_while(current, INTERVAL, active).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn order() -> Order {
        Order {
            number: 999,
            owner: PetSession {
                pid: 7,
                base: 0x400000,
                world_session: "e".repeat(64),
            },
            kind: "catowl_pet".into(),
            goal: 2,
            target: None,
        }
    }
    fn rule() -> Rule {
        Rule {
            order: order(),
            phase: Phase::Watching,
            generated: 0,
            error: None,
        }
    }
    fn animal(serial: u32, kind: &str) -> PetId {
        PetId {
            address: 0x50000 + serial * 0x1000,
            serial,
            kind: kind.into(),
        }
    }
    #[test]
    fn two_consistent_samples_require_time_progress_and_count_only_the_selected_species() {
        let a = animal(1, "catowl_pet");
        let b = animal(2, "catowl_pet");
        let other = animal(3, "basilisk_pet");
        let target = order();
        let mut o = Observation::default();
        let one = Roster::from([a.clone(), other.clone()]);
        let both = Roster::from([a.clone(), b.clone(), other.clone()]);
        assert_eq!(lifecycle::count_kind(&one, &target.kind), 1);
        assert!(!o.observe(&one, &target, (7, 2)));
        assert!(!o.observe(&one, &target, (7, 2)));
        assert!(!o.observe(&both, &target, (7, 3)));
        assert!(!o.observe(&one, &target, (7, 4)));
        assert!(o.observe(&one, &target, (7, 5)));
        assert!(!o.observe(&both, &target, (7, 6)));
        assert!(!o.observe(&both, &target, (7, 7)));
        assert!(!o.observe(&one, &target, (7, 8)));
        assert!(!o.observe(&Roster::from([b, other]), &target, (7, 9)));
    }
    #[test]
    fn disabled_order_never_rearms_after_delayed_success() {
        let mut state = rule();
        state.stop();
        assert_eq!(state.phase, Phase::Stopped);
        assert!(!state.phase.enabled());
        state.phase = Phase::Filling;
        state.stop();
        assert_eq!(state.phase, Phase::Stopping);
        state.finished(Ok(true));
        assert!(!state.phase.enabled());
        assert_eq!(state.generated, 1);
        assert_eq!(state.to_json()["target"], Value::Null);
    }
    #[test]
    fn transient_recovery_and_unknown_submission_do_not_issue_another_order() {
        let mut s = rule();
        s.phase = Phase::Filling;
        s.finished(Ok(false));
        assert_eq!(s.phase, Phase::Watching);
        assert_eq!(s.generated, 0);
        s.phase = Phase::Filling;
        s.finished(Err("pending".into()));
        assert_eq!(s.phase, Phase::Failed);
        assert!(!s.phase.enabled());
        assert_eq!(s.generated, 0);
        assert_eq!(s.to_json()["error"], "pending");
        let mut o = rule();
        o.order.target = Some(PetCell { col: 7, row: 5 });
        assert_eq!(o.to_json()["target"], json!({"col":7,"row":5}));
    }
    #[test]
    fn a_different_process_or_loaded_world_cannot_restore_old_orders() {
        let old = rule();
        let token = old.order.owner.world_session.as_str();
        assert!(old.matches_world(7, Some(token)));
        assert!(!old.matches_world(8, Some(token)));
        assert!(!old.matches_world(7, None));
        assert!(!old.matches_world(7, Some(&"b".repeat(64))));
    }
    #[test]
    fn invalid_targets_are_refused_before_accessing_a_game() {
        for n in [None, Some(0), Some(21), Some(u32::MAX)] {
            assert!(
                set(true, 1, "a".repeat(64), Some("catowl_pet".into()), n, None)
                    .unwrap_err()
                    .contains("20")
            );
        }
        assert!(set(
            true,
            1,
            "a".repeat(64),
            Some("worker".into()),
            Some(1),
            None
        )
        .unwrap_err()
        .contains("宠物类型"));
    }
}
