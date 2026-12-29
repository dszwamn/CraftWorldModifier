//! A guard holds one immutable roster. Re-scan registration before every
//! frame that can change data. An expired or lost target is never re-added.
use super::*;
use roster::Identity;
use stats::{Edit, Effect, Stats};
use std::sync::TryLockError;
use std::time::Duration;
const PERIOD: Duration = Duration::from_millis(250);

pub(super) struct Watch {
    pub(super) id: Identity,
    effect: Effect,
}

// Keep the plan/commit boundary usable with a local in-memory test actor.
pub(super) trait Access {
    fn observe(&mut self, ids: &[&Identity]) -> Result<Vec<Option<Stats>>>;
    fn commit(&mut self, edits: &[Edit]) -> Result<()>;
}

struct Session<'a> {
    p: &'a mut LiveProcess,
    owner: &'a World,
    dims: crate::MapDimensions,
}
impl Access for Session<'_> {
    fn observe(&mut self, ids: &[&Identity]) -> Result<Vec<Option<Stats>>> {
        self.owner.check(self.p).map_err(|_| STALE)?;
        let members = roster::Index::read(
            self.p,
            ids.iter().any(|id| id.origin != roster::Origin::Registry),
        )?;
        let others = life::current(self.p, self.owner, self.dims, ids)?;
        let mut rows = Vec::with_capacity(ids.len());
        for id in ids {
            if id.origin == roster::Origin::Life {
                rows.push(
                    others
                        .get(&id.obj)
                        .filter(|a| &a.identity == *id)
                        .map(|a| a.stats),
                );
            } else {
                rows.push(roster::recheck(self.p, self.dims.1, &members, id));
            }
        }
        self.owner.check(self.p).map_err(|_| STALE)?;
        Ok(rows)
    }
    fn commit(&mut self, edits: &[Edit]) -> Result<()> {
        self.owner.check(self.p).map_err(|_| STALE)?;
        stats::commit(self.p, edits)
    }
}

impl Session<'_> {
    fn frame<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let _lock = EDIT.lock().map_err(|_| "生物改造正在停止。")?;
        self.owner.check(self.p).map_err(|_| STALE)?;
        let _pause = self
            .p
            .suspend()
            .map_err(|_| "无法取得稳定游戏帧，未提交。")?;
        f(self)
    }
}

pub(super) fn begin(a: &mut impl Access, job: &Job) -> Result<Vec<Watch>> {
    let subjects = &job.review.subjects;
    let ids = subjects
        .iter()
        .map(|s| &s.actor.identity)
        .collect::<Vec<_>>();
    let rows = a.observe(&ids)?;
    if rows.len() != ids.len() || !job.alive() {
        return Err("改造已取消，未提交。".into());
    }
    let mut watches = Vec::with_capacity(ids.len());
    let mut edits = Vec::new();
    for (s, now) in subjects.iter().zip(rows) {
        let id = &s.actor.identity;
        let original = now.ok_or_else(|| format!("#{} · {LOST}", id.serial))?;
        let spec = job.review.spec;
        let before = s.effect.original;
        if spec.scale.is_some() && original.scale != before.scale
            || (spec.max_hp.is_some() || spec.hp.is_some() || spec.fill)
                && original.max_hp != before.max_hp
        {
            return Err(format!("#{} 的初始属性已变化，请重新预览。", id.serial));
        }
        // Damage between preview and confirmation is normal. Use the actual
        // starting HP as the baseline; never resurrect a subject that left.
        let effect = Effect::new(original, spec)?;
        edits.push(Edit {
            obj: id.obj,
            life_only: id.origin == roster::Origin::Life,
            before: original,
            after: effect.target,
        });
        watches.push(Watch {
            id: id.clone(),
            effect,
        });
    }
    if !job.alive() {
        return Err("已取消改造。".into());
    }
    a.commit(&edits)?;
    Ok(watches)
}

pub(super) fn needs_work(a: &mut impl Access, watch: &[Watch]) -> Result<bool> {
    let ids = watch.iter().map(|x| &x.id).collect::<Vec<_>>();
    let rows = a.observe(&ids)?;
    Ok(rows.len() != ids.len()
        || watch
            .iter()
            .zip(rows)
            .any(|(w, s)| s.is_none_or(|now| w.effect.next(now, false) != Ok(now))))
}

pub(super) fn step(
    a: &mut impl Access,
    watch: &mut Vec<Watch>,
    job: &Job,
    restore: bool,
) -> Result<()> {
    let ids = watch.iter().map(|x| &x.id).collect::<Vec<_>>();
    let rows = a.observe(&ids)?;
    if rows.len() != ids.len() {
        return Err("无法核对完整的改造名单。".into());
    }
    let mut edits = Vec::new();
    let mut missing = HashSet::new();
    let mut limited = 0;
    let mut restored = 0;
    let mut issues = Vec::new();
    for (w, now) in watch.iter().zip(rows) {
        let Some(before) = now else {
            missing.insert(w.id.serial);
            continue;
        };
        let after = match w.effect.next(before, restore) {
            Ok(s) => s,
            Err(message) => {
                if !restore {
                    return Err(message);
                }
                issues.push(format!("#{} · {message}", w.id.serial));
                continue;
            }
        };
        let edit = Edit {
            obj: w.id.obj,
            life_only: w.id.origin == roster::Origin::Life,
            before,
            after,
        };
        if !restore {
            edits.push(edit);
            continue;
        }
        // The initial transaction is atomic. Cleanup is independent per
        // subject: an unreadable one must not keep other survivors modified.
        match a.commit(std::slice::from_ref(&edit)) {
            Ok(()) => {
                restored += 1;
                if w.effect.spec.hp.is_none() && !w.effect.spec.fill && before.hp > after.hp {
                    limited += 1;
                }
            }
            Err(e) => {
                issues.push(format!("#{} · {e}", w.id.serial));
                if e == STALE {
                    break;
                }
            }
        }
    }
    if !missing.is_empty() {
        watch.retain(|s| !missing.contains(&s.id.serial));
        job.update(|s| {
            s.missing.extend(missing);
            s.missing.sort_unstable();
        });
    }
    if !edits.is_empty() && job.alive() {
        a.commit(&edits)?;
    }
    if restore {
        job.update(|s| {
            s.restored = restored;
            s.limited = limited;
        });
        if !issues.is_empty() {
            return Err(format!(
                "有 {} 只未确认恢复。{}",
                watch.len().saturating_sub(restored),
                issues.iter().take(4).cloned().collect::<Vec<_>>().join(" ")
            ));
        }
    }
    Ok(())
}

fn start_group(session: &mut Session<'_>, job: &Job) -> Result<Vec<Watch>> {
    // Avoid a simultaneous house/creature operation during initial selection.
    let _pets = pets::PET_LOCK
        .try_lock()
        .map_err(|_| "有其他生物操作正在进行，请稍后再试。")?;
    let active = session.frame(|a| begin(a, job))?;
    job.update(|s| {
        s.applied = active.len();
        s.since = Some(Instant::now());
        s.message = format!("已核对 {} 只，持续保持选中属性。", active.len());
    });
    Ok(active)
}

pub(super) fn start(job: &Job) -> Result<String> {
    let (mut p, owner, dims) = open(Some(&job.review.owner))?;
    let mut session = Session {
        p: &mut p,
        owner: &owner,
        dims,
    };
    let mut active = start_group(&mut session, job)?;
    let mut issue = None;
    while job.alive() && !active.is_empty() {
        thread::park_timeout(PERIOD);
        if !job.alive() {
            break;
        }
        let _pets = match pets::PET_LOCK.try_lock() {
            Ok(g) => g,
            Err(TryLockError::WouldBlock) => continue,
            Err(_) => {
                issue = Some("生物操作已停止。".to_string());
                break;
            }
        };
        // Most polls observe the desired values and never pause the game.
        let outcome = needs_work(&mut session, &active).and_then(|dirty| {
            if dirty && job.alive() {
                session.frame(|a| step(a, &mut active, job, false))
            } else {
                Ok(())
            }
        });
        if let Err(e) = outcome {
            issue = Some(e);
            break;
        }
    }
    job.stop.store(true, Ordering::Release);
    if !active.is_empty() {
        let reset = (|| -> Result<()> {
            let _pets = pets::PET_LOCK.lock().map_err(|_| "生物操作已停止。")?;
            session.frame(|a| step(a, &mut active, job, true))
        })();
        if let Err(e) = reset {
            let summary = job.state.lock().unwrap_or_else(|e| e.into_inner());
            return Err(format!(
                "停止后已核实恢复 {} / {} 只。{} 请核对本局生物。",
                summary.restored, summary.applied, e
            ));
        }
    }
    let summary = job.state.lock().unwrap_or_else(|e| e.into_inner());
    let mut msg = format!("已恢复 {} / {} 只。", summary.restored, summary.applied);
    if !summary.missing.is_empty() {
        msg.push_str(&format!(
            "{} 只已离场、死亡或无法确认，未写回。",
            summary.missing.len()
        ))
    }
    if summary.limited != 0 {
        msg.push_str(&format!("{} 只的生命已回落到原上限。", summary.limited))
    }
    if let Some(e) = issue {
        Err(format!("{e} {msg}"))
    } else if !summary.missing.is_empty() {
        Err(msg)
    } else {
        Ok(msg)
    }
}
