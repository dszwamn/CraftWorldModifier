//! Plan execution uses exactly the same game-owned removal queue as individual
//! objects. Never splice registries, never touch UnderRoom.opened, never issue
//! a block crash or a rectangular clear.
use super::*;
use plan::Plan;

pub(super) fn preflight(p: &mut LiveProcess, plan: &Plan) -> Result<()> {
    let d = plan.owner.require(p)?;
    for member in &plan.members {
        check_identity(p, d, member)?;
    }
    Ok(())
}
fn check_identity(p: &LiveProcess, d: MapDimensions, m: &Member) -> Result<()> {
    if !m.0.registered
        || m.0.serial == 0
        || world_objects::registered_serial(p, p.base, d.1, m.address())? != Some(m.0.serial)
    {
        return Err(CHANGED.into());
    }
    crate::special_entities::check_room_member(p, m.address())
}

// Seeing an empty square is not an object removal receipt. All other
// identities in this room must still exist, even on the same square.
pub(super) fn check_context(
    original: &Frame,
    current: &Frame,
    plan: &Plan,
    removed: usize,
    cleared: bool,
) -> Result<()> {
    if removed > plan.members.len()
        || plan.owner != current.owner
        || original.width != current.width
        || original.registrations != current.registrations
    {
        return Err(CHANGED.into());
    }
    let b = plan.registration.bounds;
    let expected: Vec<_> = plan
        .surrounding
        .iter()
        .filter(|o| !plan.members[..removed].iter().any(|m| &m.0 == *o))
        .cloned()
        .collect();
    let nearby = if plan.restore.is_some() {
        current.near(b)
    } else {
        current.items(b)
    };
    if expected != nearby
        || plan.members[..removed].iter().any(|m| {
            current
                .objects
                .iter()
                .any(|o| o.serial == m.0.serial || o.addr == m.0.addr)
        })
    {
        return Err("附属对象或保留对象的编号、位置已变化，请重新扫描".into());
    }
    let mut tiles = plan.before.clone();
    if cleared {
        for (n, t) in plan.targets.iter().enumerate() {
            let (x, y) = (t.col as usize, t.row as usize);
            if !b.contains(x, y) {
                return Err(CHANGED.into());
            }
            let tile = &mut tiles[b.index(x, y)];
            let prior = plan
                .restore
                .as_ref()
                .and_then(|list| list.get(n))
                .map(|x| x.before)
                .unwrap_or([EMPTY, EMPTY]);
            if t.bits & 1 != 0 {
                tile.0 = prior[0];
            }
            if t.bits & 2 != 0 {
                tile.1 = prior[1];
            }
        }
    }
    if tiles != current.region(b)? {
        return Err("房间内的实际图层与清单不一致，请重新扫描".into());
    }
    Ok(())
}

trait Action {
    fn submit(&mut self, n: usize, issued: &mut bool) -> Result<()>;
    fn verify_absent(&mut self, n: usize) -> Result<()>;
    fn tiles(&mut self, issued: &mut bool) -> Result<usize>;
    fn verify(&mut self) -> Result<()>;
}

struct Live<'a> {
    process: &'a mut LiveProcess,
    original: &'a Frame,
    plan: &'a Plan,
}

impl Action for Live<'_> {
    fn submit(&mut self, n: usize, issued: &mut bool) -> Result<()> {
        map_ready()?;
        let owner = &self.plan.owner;
        crate::map_edit::structure::require_editor(
            owner.pid,
            &owner.signature,
            &owner.world_session,
        )?;
        let p = &mut *self.process;
        let m = &self.plan.members[n];
        let _frame = p.suspend().map_err(|e| e.to_string())?;
        let current = Frame::read(p, &self.plan.owner)?;
        check_context(self.original, &current, self.plan, n, false)?;
        let d = self.plan.owner.require(p)?;
        check_identity(p, d, m)?;
        map_ready()?;
        *issued = true;
        crate::special_entities::request_room_member(p, m)
    }
    fn verify_absent(&mut self, n: usize) -> Result<()> {
        let p = &mut *self.process;
        let m = &self.plan.members[n];
        let start = Instant::now();
        let mut reads = 0;
        while start.elapsed() < Duration::from_secs(3) {
            let d = self.plan.owner.require(p)?;
            if matches!(
                world_objects::registered_serial(p, p.base, d.1, m.address()),
                Ok(None)
            ) {
                reads += 1;
                if reads == 2 {
                    let current = Frame::read(p, &self.plan.owner)?;
                    check_context(self.original, &current, self.plan, n + 1, false)?;
                    return Ok(());
                }
            } else {
                reads = 0;
            }
            std::thread::sleep(Duration::from_millis(45));
        }
        Err(format!(
            "{} #{} 移除请求已提交，仍在等待游戏清理登记。请恢复游戏运行并刷新。",
            world_objects::display_name(&m.0.id),
            m.0.serial
        ))
    }
    fn tiles(&mut self, issued: &mut bool) -> Result<usize> {
        let plan = self.plan;
        let owner = &plan.owner;
        let guard = |p: &mut LiveProcess, _: MapDimensions| {
            let current = Frame::read(p, owner)?;
            check_context(self.original, &current, plan, plan.members.len(), false)?;
            map_ready()?;
            *issued = true;
            Ok(())
        };
        if let Some(stamps) = &plan.restore {
            crate::map_edit::blueprint::apply(
                owner.pid,
                &owner.signature,
                &owner.world_session,
                stamps,
                false,
                true,
                guard,
            )
        } else {
            crate::map_edit::structure::clear(
                owner.pid,
                &owner.signature,
                &owner.world_session,
                &plan.targets,
                guard,
            )
        }
    }
    fn verify(&mut self) -> Result<()> {
        let current = Frame::read(self.process, &self.plan.owner)?;
        check_context(
            self.original,
            &current,
            self.plan,
            self.plan.members.len(),
            true,
        )
    }
}

fn perform(io: &mut impl Action, plan: &Plan) -> Value {
    let mut removed = 0;
    let mut changed = 0;
    let mut submitted = false;
    let run = (|| -> Result<()> {
        for n in 0..plan.members.len() {
            io.submit(n, &mut submitted)?;
            io.verify_absent(n)?;
            removed += 1;
        }
        if !plan.targets.is_empty() {
            changed = io.tiles(&mut submitted)?;
            if changed != plan.targets.len() {
                return Err("结构清理格数不符，请重新扫描".into());
            }
        }
        io.verify()
    })();
    json!({"ok":run.is_ok(),"verified":run.is_ok(),"error":run.err(),"submitted":submitted,
        "deleted_objects":removed,"deleted_cells":changed,"deleted_layers":if changed==plan.targets.len(){plan.layer_count()}else{0},
        "requested_cells":plan.targets.len(),"requested_objects":plan.members.len()})
}

pub(super) fn apply(p: &mut LiveProcess, original: &Frame, plan: &Plan) -> Value {
    perform(
        &mut Live {
            process: p,
            original,
            plan,
        },
        plan,
    )
}

#[cfg(test)]
struct Rehearsal<'a> {
    original: &'a Frame,
    copy: Frame,
    plan: &'a Plan,
    fail: Option<usize>,
}
#[cfg(test)]
impl Action for Rehearsal<'_> {
    fn submit(&mut self, n: usize, issued: &mut bool) -> Result<()> {
        check_context(self.original, &self.copy, self.plan, n, false)?;
        *issued = true;
        if self.fail == Some(n) {
            return Err("模拟游戏未受理对象".into());
        }
        let obj = &self.plan.members[n].0;
        self.copy.objects.retain(|o| o != obj);
        Ok(())
    }
    fn verify_absent(&mut self, n: usize) -> Result<()> {
        check_context(self.original, &self.copy, self.plan, n + 1, false)
    }
    fn tiles(&mut self, issued: &mut bool) -> Result<usize> {
        check_context(
            self.original,
            &self.copy,
            self.plan,
            self.plan.members.len(),
            false,
        )?;
        *issued = true;
        self.copy.tiles = match &self.plan.restore {
            Some(stamps) => crate::map_edit::blueprint::replay(
                self.copy.width,
                &self.copy.tiles,
                stamps,
                false,
                true,
            )?,
            None => crate::map_edit::structure::replay(
                self.copy.width,
                &self.copy.tiles,
                &self.plan.targets,
            )?,
        };
        Ok(self.plan.targets.len())
    }
    fn verify(&mut self) -> Result<()> {
        check_context(
            self.original,
            &self.copy,
            self.plan,
            self.plan.members.len(),
            true,
        )
    }
}
#[cfg(test)]
pub(super) fn rehearsal(frame: &Frame, plan: &Plan) -> Frame {
    let mut io = Rehearsal {
        original: frame,
        copy: frame.clone(),
        plan,
        fail: None,
    };
    let receipt = perform(&mut io, plan);
    assert_eq!(receipt["verified"], true, "{receipt}");
    let actual = frame
        .tiles
        .iter()
        .zip(&io.copy.tiles)
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(n, (a, b))| (n, (a.0 != b.0) as u8 + 2 * (a.1 != b.1) as u8))
        .collect::<Vec<_>>();
    let expected = plan
        .targets
        .iter()
        .map(|t| (t.row as usize * frame.width + t.col as usize, t.bits))
        .collect::<Vec<_>>();
    assert_eq!(actual, expected);
    assert_eq!(
        io.copy.objects,
        frame
            .objects
            .iter()
            .filter(|o| !plan.members.iter().any(|m| &m.0 == *o))
            .cloned()
            .collect::<Vec<_>>()
    );
    io.copy
}
#[cfg(test)]
pub(super) fn interrupted(frame: &Frame, plan: &Plan, n: usize) -> (Frame, Value) {
    let mut io = Rehearsal {
        original: frame,
        copy: frame.clone(),
        plan,
        fail: Some(n),
    };
    let receipt = perform(&mut io, plan);
    (io.copy, receipt)
}
