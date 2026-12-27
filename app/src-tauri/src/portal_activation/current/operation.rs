//! Activate one registered LevelPortal. The preview binds every other gate
//! as a witness. Never infer success from an acknowledgement or an address.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    NewPart(u32),
    AllowAll,
}
fn actions(gate: &Gate) -> Check<Vec<Action>> {
    if !gate.ready() {
        return Err("请选择未激活且五个部件可核对的传送门".into());
    }
    let mut queue = gate
        .key
        .ids
        .iter()
        .zip(&gate.parts)
        .filter_map(|(&id, &present)| (!present).then_some(Action::NewPart(id)))
        .collect::<Vec<_>>();
    queue.push(Action::AllowAll);
    Ok(queue)
}
impl Ticket {
    pub(super) fn consume(
        slot: &mut Option<Ticket>,
        world: &World,
        serial: u32,
        token: &str,
        confirmation: &str,
    ) -> Check<Self> {
        if confirmation.is_empty()
            || !slot
                .as_ref()
                .is_some_and(|t| t.confirmation == confirmation)
        {
            return Err("请先预览所选传送门，确认已失效".into());
        }
        let old = slot.take().ok_or(CHANGED)?;
        if old.frame.owner != *world
            || old.serial != serial
            || old.token != token
            || old.time.elapsed() > Duration::from_secs(120)
        {
            return Err("激活确认已过期或目标已改变，请重新选门".into());
        }
        old.frame.select(serial, token)?;
        Ok(old)
    }
}

/// The dispatcher accepts only a short-lived ticket created here. The client
/// never provides an address, a component number or a native entry point.
pub(crate) struct Step<'a> {
    pub(super) frame: &'a Snapshot,
    pub(super) target: &'a Gate,
    pub(super) action: Action,
}
#[derive(Clone, Copy)]
pub(crate) struct Inputs {
    pub world_slot: u32,
    pub world: u32,
    pub portal: u32,
    pub class: u32,
    pub pos: [u32; 2],
    pub action: Action,
    pub function: u32,
}
impl Step<'_> {
    pub(crate) fn inputs(&self, p: &mut LiveProcess) -> Check<Inputs> {
        let d = self.frame.owner.require(p)?;
        let base = p.base;
        let k = &self.target.key;
        let function = match self.action {
            Action::NewPart(id) => {
                if !k
                    .ids
                    .iter()
                    .zip(&self.target.parts)
                    .any(|(&n, &present)| n == id && !present)
                {
                    return Err("部件编号已变化或已装上，未重复提交".into());
                }
                snapshot::NEW_PART
            }
            Action::AllowAll => {
                if self.target.parts != [true; 5] {
                    return Err("五件部件尚未齐全".into());
                }
                snapshot::ALLOW_ALL
            }
        };
        let layout = ctw_game::read_layout::ReadLayout::for_build(p.read_only_build());
        Ok(Inputs {
            world_slot: base.checked_add(layout.world).ok_or(CHANGED)?,
            world: d.1,
            portal: k.address,
            class: base.checked_add(snapshot::CLASS).ok_or(CHANGED)?,
            pos: k.pos,
            action: self.action,
            function: base.checked_add(function).ok_or(CHANGED)?,
        })
    }
    pub(crate) fn recheck(&self, p: &mut LiveProcess) -> Check<()> {
        self.frame.owner.editing()?;
        if Snapshot::read(p, &self.frame.owner)? != *self.frame {
            return Err("传送门状态或身份已改变，请重新预览".into());
        }
        self.inputs(p)?;
        Ok(())
    }
}
pub(super) fn verify_step(before: &Snapshot, now: &Snapshot, serial: u32, a: Action) -> Check<()> {
    if before.owner != now.owner || before.gates.len() != now.gates.len() {
        return Err(CHANGED.into());
    }
    for (old, new) in before.gates.iter().zip(&now.gates) {
        if old.key.serial != serial {
            if old != new {
                return Err("其他传送门的编号或状态有变化，已停止，请重新扫描".into());
            }
            continue;
        }
        if old.key != new.key
            || new.problem.is_some()
            || new.parts.len() != 5
            || old.parts.len() != 5
            || new.active.is_none()
        {
            return Err("传送门身份或部件表变化，已停止".into());
        }
        let mut expected = old.parts.clone();
        match a {
            Action::NewPart(id) => {
                let idx = old
                    .key
                    .ids
                    .iter()
                    .position(|&i| i == id)
                    .filter(|&i| i < 5)
                    .ok_or(CHANGED)?;
                if expected[idx] {
                    return Err("该部件已装上".into());
                }
                expected[idx] = true;
            }
            Action::AllowAll => {
                if old.parts != [true; 5] || !new.complete() {
                    return Err("部件已齐，游戏尚未确认激活".into());
                }
            }
        }
        if expected != new.parts {
            return Err("所选门的部件读回与预期不符".into());
        }
    }
    now.find(serial)?;
    Ok(())
}
pub(super) trait Driver {
    fn read(&mut self, owner: &World) -> Check<Snapshot>;
    fn send(&mut self, step: &Step<'_>) -> Result<(), (bool, String)>;
}
pub(super) struct Live<'a>(pub &'a mut LiveProcess);
impl Driver for Live<'_> {
    fn read(&mut self, owner: &World) -> Check<Snapshot> {
        Snapshot::read(self.0, owner)
    }
    fn send(&mut self, step: &Step<'_>) -> Result<(), (bool, String)> {
        crate::pets::apply_gate_step(self.0, step)
    }
}

pub(super) fn perform(driver: &mut impl Driver, ticket: Ticket) -> Value {
    let Ticket {
        frame,
        serial,
        token,
        ..
    } = ticket;
    let mut sent = false;
    let mut added = 0usize;
    let mut last = frame.clone();
    let result = (|| -> Check<Value> {
        let initial = frame.select(serial, &token)?;
        if driver.read(&frame.owner)? != frame {
            return Err("预览后传送门已变化，请刷新后重选".into());
        }
        for action in actions(initial)? {
            let step = Step {
                frame: &last,
                target: last.find(serial)?,
                action,
            };
            if let Err((submitted, error)) = driver.send(&step) {
                sent |= submitted;
                return Err(error);
            }
            sent = true;
            let now = driver.read(&frame.owner)?;
            verify_step(&last, &now, serial, action)?;
            if matches!(action, Action::NewPart(_)) {
                added += 1;
            }
            last = now;
        }
        let fresh = driver.read(&frame.owner)?;
        let selected = fresh.find(serial)?;
        if fresh != last || !selected.complete() {
            return Err("激活后再次读取不一致，请核对游戏".into());
        }
        selected.public(&frame.owner)
    })();
    let body = match result {
        Ok(portal) => {
            json!({"ok":true,"verified":true,"submitted":true,"added":added,"portal":portal})
        }
        Err(e) => json!({"ok":false,"verified":false,"submitted":sent,"added":added,
            "error":if sent{format!("{e}，已确认补齐 {added} 件，请刷新核对")}else{e}}),
    };
    frame.owner.stamp(body)
}
