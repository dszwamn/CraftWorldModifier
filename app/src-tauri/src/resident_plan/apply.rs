//! Only the native side retains the approved plan. Re-reading the same file,
//! exporting a plan, or replaying a confirmation cannot authorize an edit.
use super::{review, BTreeMap, Frame, Plan, Result};
use crate::save_snapshots::unique_id;
use serde_json::{json, Value};
use std::sync::Mutex;

mod session;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq)]
struct State {
    skills: BTreeMap<String, f32>,
    gear: BTreeMap<String, i32>,
    // Only equipment involved in this review. Include reused items with a
    // zero net delta so a move between slots cannot silently consume stock.
    stock: BTreeMap<String, (i32, i32)>,
}

#[derive(Clone, Debug, PartialEq)]
enum Action {
    Skill(String),
    Stock,
    Gear,
}

#[derive(Debug, PartialEq)]
struct Batch {
    initial: State,
    steps: Vec<(Action, State)>,
    count: usize,
}

fn skill_value(n: f64) -> Result<f32> {
    let stored = n as f32;
    if !stored.is_finite() || (stored == 0. && n != 0.) {
        return Err("技能目标不能按游戏精度保存".into());
    }
    Ok(stored)
}

fn prepare(frame: &Frame, plan: &Plan) -> Result<Batch> {
    let count = frame.inspect(plan)?.len();
    if count == 0 || count != plan.skills.len() + plan.equipment.len() {
        return Err("请仅提交核对后有变化的项目".into());
    }
    let changes = frame
        .rehearse(plan)?
        .inventory_changes()
        .ok_or("装备库存不足、未知或超出范围，无法应用到本局")?;
    // The live inventory batch accepts 0..=99_999. Both directions have
    // to be legal before even the first skill change is submitted.
    if changes
        .iter()
        .any(|row| row.before > 99_999 || row.after > 99_999)
    {
        return Err("换装前后库存需在 0 到 99999 之间，请使用存档副本".into());
    }
    let mut initial = State {
        skills: frame
            .skills
            .iter()
            .map(|(k, v)| Ok((k.clone(), skill_value(*v)?)))
            .collect::<Result<_>>()?,
        gear: BTreeMap::new(),
        stock: BTreeMap::new(),
    };
    let index = |id: &Option<String>| -> Result<i32> {
        match id {
            None => Ok(-1),
            Some(id) => frame
                .items
                .get(id)
                .and_then(|i| i.index)
                .ok_or_else(|| "装备编号不能确认".into()),
        }
    };
    for s in &frame.slots {
        if s.unavailable {
            return Err("还有未识别的装备槽，请先重新读取居民".into());
        }
        initial.gear.insert(s.key.clone(), index(&s.current)?);
        if let Some((_, target)) = plan.equipment.iter().find(|(k, _)| k == &s.key) {
            for id in s.current.iter().chain(target.iter()) {
                let item = frame.items.get(id).ok_or("装备目录缺项")?;
                initial.stock.insert(
                    id.clone(),
                    (
                        item.index.ok_or("缺少本局装备编号")?,
                        item.quantity.ok_or("装备库存未知")? as i32,
                    ),
                );
            }
        }
    }
    let mut next = initial.clone();
    let mut steps = Vec::new();
    for (id, value) in &plan.skills {
        let before = next.skills.get(id).copied();
        let target = value.map(skill_value).transpose()?;
        if target == before || before.is_some_and(|v| !(0.0..=100000.0).contains(&v)) {
            return Err("技能目标与原值按游戏精度相同，或原值无法恢复".into());
        }
        // A native slot creation/removal cannot guarantee restoration of
        // the original slot order. Never mix it with reversible edits.
        if (before.is_none() || target.is_none()) && count != 1 {
            return Err("新增或移除技能请单独确认一项，组合方案可带到存档".into());
        }
        if let Some(n) = target {
            next.skills.insert(id.clone(), n);
        } else {
            next.skills.remove(id);
        }
        steps.push((Action::Skill(id.clone()), next.clone()));
    }
    if !changes.is_empty() {
        for row in changes {
            let (_, qty) = next.stock.get_mut(&row.id).ok_or("换装清单缺少库存项")?;
            if i64::from(*qty) != row.before {
                return Err("装备库存与预览不符".into());
            }
            *qty = i32::try_from(row.after).map_err(|_| "装备库存超出范围")?;
        }
        steps.push((Action::Stock, next.clone()));
    }
    if !plan.equipment.is_empty() {
        for (key, id) in &plan.equipment {
            next.gear.insert(key.clone(), index(id)?);
        }
        steps.push((Action::Gear, next));
    }
    Ok(Batch {
        initial,
        steps,
        count,
    })
}

struct Pending {
    token: String,
    pid: u32,
    name_key: String,
    stamp: String,
    revision: String,
    plan: Plan,
    batch: Batch,
}
static LAST: Mutex<Option<Pending>> = Mutex::new(None);
static ACTIVE: Mutex<()> = Mutex::new(());

pub(super) fn offer(checked: &mut Value, pid: u32, frame: &Frame) -> Result<()> {
    let mut last = LAST.lock().map_err(|_| "上次确认不可用")?;
    *last = None;
    checked["can_apply"] = json!(false);
    if crate::reviewed_process(pid).is_err()
        || checked["changes"].as_array().is_none_or(Vec::is_empty)
    {
        return Ok(());
    }
    let plan: Plan = serde_json::from_value(checked["plan"].clone()).map_err(|e| e.to_string())?;
    let batch = match prepare(frame, &plan) {
        Ok(p) => p,
        Err(error) => {
            checked["apply_blocked"] = json!(error);
            return Ok(());
        }
    };
    let token = unique_id();
    checked["can_apply"] = json!(true);
    checked["apply_key"] = json!(token);
    *last = Some(Pending {
        token,
        pid,
        plan,
        batch,
        name_key: super::required_text(checked, "name_key")?,
        stamp: super::required_text(checked, "stamp")?,
        revision: super::required_text(checked, "revision")?,
    });
    Ok(())
}

fn claim(
    last: &Mutex<Option<Pending>>,
    key: &str,
    pid: u32,
    name_key: &str,
    revision: &str,
    count: usize,
) -> Result<Pending> {
    let mut current = last.lock().map_err(|_| "本局方案不可用")?;
    if !current.as_ref().is_some_and(|p| {
        p.token == key
            && p.pid == pid
            && p.name_key == name_key
            && p.revision == revision
            && p.batch.count == count
    }) {
        return Err("请重新选择居民并核对方案".into());
    }
    current.take().ok_or_else(|| "该方案已经提交".into())
}

impl Pending {
    fn recheck(&self, frame: &Frame) -> Result<()> {
        let r = review(
            &self.name_key,
            &self.stamp,
            self.pid,
            frame,
            self.plan.clone(),
            None,
        )?;
        if r["revision"] != self.revision || self.batch != prepare(frame, &self.plan)? {
            return Err("技能、装备编号或所需库存已变化，请重新核对".into());
        }
        Ok(())
    }
}

trait Resident {
    fn read(&mut self) -> Result<State>;
    fn change(&mut self, action: &Action, from: &State, to: &State) -> Result<()>;
}

// A partial, unexpected or unreadable state is never overwritten. Only
// previously verified steps can be reversed, and every reversal is read back.
fn restore(resident: &mut impl Resident, batch: &Batch, count: usize) -> Result<()> {
    for i in (0..count).rev() {
        let (action, from) = &batch.steps[i];
        let to = batch.before(i);
        if &resident.read()? != from {
            return Err("恢复前居民或库存已变化".into());
        }
        resident.change(action, from, to)?;
        if &resident.read()? != to {
            return Err("恢复后读数与原值不符".into());
        }
    }
    Ok(())
}

impl Batch {
    fn before(&self, i: usize) -> &State {
        if i == 0 {
            &self.initial
        } else {
            &self.steps[i - 1].1
        }
    }
    fn execute(&self, resident: &mut impl Resident) -> Value {
        let mut attempted = 0;
        let mut verified = 0;
        let mut restored = false;
        let result = (|| -> Result<()> {
            for (i, (action, target)) in self.steps.iter().enumerate() {
                let prior = self.before(i);
                if &resident.read()? != prior {
                    return Err("操作前技能、装备或库存已变化，已停止".into());
                }
                attempted += 1;
                let submitted = resident.change(action, prior, target);
                let current = resident.read()?;
                if submitted.is_ok() && &current == target {
                    verified += 1;
                    continue;
                }
                let error = submitted
                    .err()
                    .unwrap_or_else(|| "本次回读与方案不符".into());
                if &current == prior && verified > 0 {
                    restore(resident, self, verified)
                        .map_err(|e| format!("{error}。恢复未确认，{e}"))?;
                    restored = true;
                }
                return Err(error);
            }
            Ok(())
        })();
        let ok = result.is_ok();
        json!({"ok":ok,"changed":if ok{Some(self.count)}else{None},"attempted":attempted,
            "verified":verified,"restored":restored,"executed":attempted>0,"retry_safe":false,
            "error":result.err()})
    }
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn apply_resident_plan(
    key: String,
    pid: u32,
    name_key: String,
    revision: String,
    count: usize,
) -> Value {
    let result = (|| -> Result<Value> {
        let _active = ACTIVE.try_lock().map_err(|_| "已有居民方案正在执行")?;
        let p = claim(&LAST, &key, pid, &name_key, &revision, count)?;
        let mut process = crate::reviewed_process(pid)?;
        let locks = crate::checked_locks(pid)?;
        if p.batch
            .initial
            .stock
            .keys()
            .any(|id| locks.targets.contains_key(id))
        {
            return Err("换装涉及已锁定的库存，请先解除对应锁定".into());
        }
        let (actual, frame) = Frame::read(&name_key)?;
        if actual != pid {
            return Err("本局已变化".into());
        }
        p.recheck(&frame)?;
        let mut live = session::Live::open(&mut process, &p)?;
        let mut out = p.batch.execute(&mut live);
        drop(locks);
        out["key"] = json!(key);
        out["pid"] = json!(pid);
        out["name_key"] = json!(name_key);
        out["revision"] = json!(revision);
        Ok(out)
    })();
    result.unwrap_or_else(
        |error| json!({"ok":false,"error":error,"attempted":0,"executed":false,"retry_safe":false}),
    )
}
