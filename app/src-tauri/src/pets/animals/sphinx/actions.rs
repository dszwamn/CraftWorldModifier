//! One user review authorizes exactly one state request for one existing actor.
//! Never set a live attack target or call an animation/combat function directly.
use super::*;

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

pub(in crate::pets::animals) struct Review {
    owner: PetSession,
    key: Key,
    action: Action,
    rules: Rules,
    timer: f32,
    issued: Instant,
    ticket: u64,
}
impl Review {
    fn check(
        &self,
        owner: &PetSession,
        target: Target,
        action: Action,
        ticket: u64,
    ) -> Result<(), String> {
        if &self.owner != owner
            || self.key.entity != target
            || self.action != action
            || self.ticket != ticket
            || self.issued.elapsed() >= Duration::from_secs(30)
        {
            return Err(RECHECK.into());
        }
        Ok(())
    }
    fn validate(&self, s: &State, r: Rules) -> Result<(), String> {
        self.check(&self.owner, s.key.entity, self.action, self.ticket)?;
        if self.key != s.key || self.rules != r {
            return Err(CHANGED.into());
        }
        if let Some(why) = s.restriction(self.action, r) {
            return Err(why.into());
        }
        if s.timer(self.action) > self.timer + 0.001 {
            return Err("游戏已自行触发过本轮动作，请重新核对。".into());
        }
        Ok(())
    }
}
impl State {
    fn timer(&self, action: Action) -> f32 {
        match action {
            Action::Wake => 0.,
            Action::Seek => self.search,
            Action::Rally => self.summon,
        }
    }
}
// Check actual resource packs even for an actor that survived a save/reload.
// Survey also rejects a changed world. Placement restrictions are not valid
// here because the unique actor already exists.
fn resources(p: &mut LiveProcess, owner: &PetSession) -> Result<(), String> {
    let info = survey(p, owner)?;
    if let Some(e) = info.asset_errors.get(&encounter::Encounter::Sphinx) {
        return Err(e.clone());
    }
    if !info.definitions.contains(S) || ESCORTS.iter().any(|id| !info.definitions.contains(*id)) {
        return Err("未核实斯芬克斯及援军的资源，请检查游戏目录。".into());
    }
    Ok(())
}
#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn preview_sphinx_action(
    pid: u32,
    world_session: String,
    target: Target,
    action: Action,
) -> Value {
    (|| -> Result<Value, String> {
        let _lock = PET_LOCK.try_lock().map_err(|_| BUSY)?;
        *CHOICE.lock().map_err(|_| BUSY)? = None;
        let mut p = attach()?;
        let owner = session(&mut p, pid, &world_session)?;
        resources(&mut p, &owner)?;
        let (s, r, dim) = load(&mut p, &owner, target)?;
        if let Some(why) = s.restriction(action, r) {
            return Err(why.into());
        }
        let near = area(&mut p, &owner, &s, dim);
        world(&mut p, &owner)?;
        let ticket = NEXT.fetch_add(1, Ordering::Relaxed);
        let mut value = s.result(&owner, r, near);
        value["ticket"] = json!(ticket);
        value["action"] = json!(action.key());
        *CHOICE.lock().map_err(|_| BUSY)? = Some(Ticket::Sphinx(Review {
            key: s.key,
            owner,
            action,
            rules: r,
            ticket,
            issued: Instant::now(),
            timer: s.timer(action),
        }));
        Ok(value)
    })()
    .unwrap_or_else(failure)
}

#[derive(Debug)]
enum Issue {
    Rejected(String),
    Uncertain,
}
impl From<String> for Issue {
    fn from(s: String) -> Self {
        Self::Rejected(s)
    }
}
impl From<&str> for Issue {
    fn from(s: &str) -> Self {
        Self::Rejected(s.into())
    }
}

// Only invoked with the simulation held or with an offline fixture. A byte
// receipt confirms the request, never an attack, a wake or an extra monster.
fn request(m: &mut impl MemorySource, s: &State, review: &Review) -> Result<(), Issue> {
    review.validate(s, review.rules)?;
    let old = s.timer(review.action).to_le_bytes();
    let zero = 0f32.to_le_bytes();
    let (at, prior, next): (Option<u32>, &[u8], &[u8]) = match review.action {
        Action::Wake => (
            s.key.component.checked_add(scene::WAITING as u32),
            &s.pending,
            &s.key.wake,
        ),
        Action::Seek => (s.key.object.checked_add(scene::SEARCH as u32), &old, &zero),
        Action::Rally => (s.key.object.checked_add(scene::SUMMON as u32), &old, &zero),
    };
    let at = at.ok_or(INVALID)?;
    if m.read_build() != Some(STEAM_27594712)
        || m.read(at, prior.len()).ok().as_deref() != Some(prior)
    {
        return Err(CHANGED.into());
    }
    if m.write(at, next).is_ok() && m.read(at, next.len()).ok().as_deref() == Some(next) {
        return Ok(());
    }
    // The original actor was checked with the game held. Restore just its
    // one field in case of a short write or a failed readback.
    if m.read(at, prior.len()).ok().as_deref() == Some(prior)
        || (m.write(at, prior).is_ok() && m.read(at, prior.len()).ok().as_deref() == Some(prior))
    {
        return Err("操作未生效，已确认原状态未改变。".into());
    }
    Err(Issue::Uncertain)
}

#[derive(Debug, Default)]
struct Evidence {
    changed: bool,
    awake: bool,
    attack: bool,
    targets: u32,
    calling: bool,
    checks: usize,
}
impl Evidence {
    fn sample(&mut self, act: Action, s: &State) {
        self.checks += 1;
        match act {
            Action::Wake => {
                self.awake |= matches!(s.phase, Phase::Idle | Phase::Calling | Phase::Attacking);
                self.changed |= self.awake || s.phase == Phase::Rising;
            }
            Action::Seek => {
                if s.phase == Phase::Attacking {
                    self.attack = true;
                    self.targets = self.targets.max(s.targets)
                }
                self.changed |= self.attack || s.search > 0.;
            }
            Action::Rally => {
                self.calling |= s.phase == Phase::Calling;
                self.changed |= self.calling || s.summon > 0.;
            }
        }
    }
    fn message(&self, op: Action, added: Option<usize>) -> (&'static str, String) {
        if !self.changed || self.checks < 2 {
            return (
                "unconfirmed",
                "已提交，暂未核实游戏动作。请先刷新状态，不要重复提交。".into(),
            );
        }
        match op {
            Action::Wake if self.awake => ("awake", "已确认斯芬克斯醒来。".into()),
            Action::Wake => (
                "rising",
                "已开始苏醒。等待起身动画结束后再索敌或召援。".into(),
            ),
            Action::Seek if self.attack => (
                "attack",
                format!(
                    "已观察到攻击动作，锁定 {} 个目标。伤害由游戏结算。",
                    self.targets
                ),
            ),
            Action::Seek => (
                "searched",
                "索敌冷却已重置，未观察到攻击。目标距离、阵营和游戏判定都会影响结果。".into(),
            ),
            Action::Rally => {
                let prefix = if self.calling {
                    "已观察到召援动作"
                } else {
                    "召援冷却已重置"
                };
                let detail = match added {
                    Some(0) => "暂未发现新援军，请先等游戏结算。".into(),
                    Some(n) => format!("附近发现 {n} 只新援军。"),
                    None => "暂时无法核对援军名单。".into(),
                };
                ("rally", format!("{prefix}，{detail}"))
            }
        }
    }
}

// Count newly observed, identified allies. Compare to the whole prior roster
// so an existing monster walking into range isn't counted as a new one.
fn fresh_allies(prior: &[Observation], near: &Value) -> Option<Vec<Value>> {
    let old: HashSet<_> = prior.iter().filter_map(|a| a.serial).collect();
    let mut new = HashSet::new();
    Some(
        near["allies"]
            .as_array()?
            .iter()
            .filter_map(|a| {
                let id = u32::try_from(a["serial"].as_u64()?).ok()?;
                (!old.contains(&id) && new.insert(id)).then(|| a.clone())
            })
            .collect(),
    )
}

fn observe(p: &mut LiveProcess, review: &Review, prior: Option<Vec<Observation>>) -> Value {
    let op = review.action;
    let target = review.key.entity;
    let mut proof = Evidence::default();
    let mut seen = None;
    let start = Instant::now();
    let until = if op == Action::Rally { 3200 } else { 1650 };
    while start.elapsed() < Duration::from_millis(until) {
        thread::sleep(Duration::from_millis(if proof.checks < 3 {
            48
        } else {
            135
        }));
        let Ok((s, r, d)) = load(p, &review.owner, target) else {
            break;
        };
        if s.key != review.key || r != review.rules || s.phase == Phase::Dying {
            break;
        }
        proof.sample(op, &s);
        seen = Some((s, r, d));
        if op != Action::Rally && proof.changed && proof.checks >= 2 {
            break;
        }
        if op == Action::Rally
            && proof.calling
            && proof.checks >= 3
            && seen
                .as_ref()
                .is_some_and(|(s, ..)| s.phase == Phase::Idle && s.reserve == 0)
        {
            break;
        }
    }
    let mut added = None;
    let current = seen.and_then(|(s, r, dim)| {
        let near = area(p, &review.owner, &s, dim);
        if world(p, &review.owner).is_err() {
            return None;
        }
        added = prior.as_ref().and_then(|old| fresh_allies(old, &near));
        Some(s.result(&review.owner, r, near))
    });
    let (state, message) = proof.message(op, added.as_ref().map(Vec::len));
    json!({"ok":state!="unconfirmed","state":state,"submitted":true,"message":message,
        "current":current,"action":op.key(),"target":target.json(),"added":added,
        "pid":review.owner.pid,"world_session":review.owner.world_session})
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn apply_sphinx_action(
    pid: u32,
    world_session: String,
    target: Target,
    action: Action,
    ticket: u64,
) -> Value {
    (|| -> Result<Value, Issue> {
        let _lock = PET_LOCK.try_lock().map_err(|_| BUSY)?;
        let Some(Ticket::Sphinx(review)) = CHOICE.lock().map_err(|_| BUSY)?.take() else {
            return Err(RECHECK.into());
        };
        let mut p = attach()?;
        let owner = session(&mut p, pid, &world_session)?;
        review.check(&owner, target, action, ticket)?;
        resources(&mut p, &owner)?;
        let clock = crate::locate_time_objects(&mut p).0.ok_or(MOVING)?;
        if !wait_pet_updates(&mut p, clock) {
            return Err(MOVING.into());
        }
        let prior = if action == Action::Rally {
            Some(snapshot(&mut p)?)
        } else {
            None
        };
        {
            let _busy = crate::NATIVE_QUEUE_LOCK.try_lock().map_err(|_| BUSY)?;
            if PENDING_CURRENT_SPAWN.lock().map_err(|_| BUSY)?.is_some() {
                return Err(BUSY.into());
            }
            let (s, r, dim) = load(&mut p, &owner, target)?;
            review.validate(&s, r)?;
            // Hold for one small fixed-size actor check and a verified data
            // change only. No scans, asset reads, sleeps or polling here.
            let _held = p.suspend().map_err(|_| "未能安全核对游戏状态，已取消。")?;
            world(&mut p, &owner)?;
            let current = scene::recheck(&p, owner.base, dim, &s)?;
            review.validate(&current, r)?;
            request(&mut p, &current, &review)?;
        }
        Ok(observe(&mut p, &review, prior))
    })()
    .unwrap_or_else(|e| match e {
        Issue::Rejected(reason) => failure(reason),
        Issue::Uncertain => json!({"ok":false,"submitted":true,"state":"unconfirmed",
            "message":"未能核实操作结果，请先查看游戏状态，勿重复提交。"}),
    })
}
