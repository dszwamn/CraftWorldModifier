//! Apply exactly the differences approved at preview. Do not blindly repeat an
//! object request after a timeout. A verified prefix remains individually removable.
use super::*;

pub(super) trait Writer {
    fn material(
        &mut self,
        original: &Frame,
        plan: &Placement,
        reverse: bool,
        issued: &mut bool,
    ) -> Result<usize>;
    fn verify(
        &mut self,
        original: &Frame,
        plan: &Placement,
        added: &[Object],
        after: bool,
    ) -> Result<()>;
    fn add(
        &mut self,
        original: &Frame,
        plan: &Placement,
        added: &[Object],
        sent: &mut bool,
    ) -> Result<Object>;
}
pub(super) struct Live<'a>(pub &'a mut LiveProcess);

pub(super) fn context(
    original: &Frame,
    current: &Frame,
    plan: &Placement,
    added: &[Object],
    after: bool,
) -> Result<()> {
    if current.owner != original.owner
        || current.width != original.width
        || current.registrations != original.registrations
        || current.region(plan.bounds)? != *(if after { &plan.after } else { &plan.before })
    {
        return Err(CHANGED.into());
    }
    let mut expected = plan.old_objects.clone();
    expected.extend_from_slice(added);
    expected.sort();
    let mut nearby = original.near(plan.bounds);
    nearby.extend_from_slice(added);
    nearby.sort();
    if expected != current.items(plan.bounds) || nearby != current.near(plan.bounds) {
        return Err("选点范围内的附属对象与清单不符，请核对地图".into());
    }
    Ok(())
}

pub(super) fn addition(
    original: &Frame,
    now: &Frame,
    plan: &Placement,
    added: &[Object],
    addr: u32,
) -> Result<Object> {
    let item = plan.members.get(added.len()).ok_or(CHANGED)?;
    let o = now
        .objects
        .iter()
        .find(|o| {
            o.addr == addr
                && addr != 0
                && o.registered
                && o.serial != 0
                && o.id == item.id
                && o.col == item.col as usize
                && o.row == item.row as usize
        })
        .ok_or("新附属对象的位置或身份未确认")?;
    let same = |v: &Object| v.addr == o.addr || v.serial == o.serial;
    if original.objects.iter().chain(added).any(same)
        || now.objects.iter().filter(|c| same(c)).count() != 1
    {
        return Err("附属对象编号与原有对象重复".into());
    }
    let mut all = added.to_vec();
    all.push(o.clone());
    context(original, now, plan, &all, true)?;
    Ok(o.clone())
}
impl Writer for Live<'_> {
    fn material(
        &mut self,
        original: &Frame,
        plan: &Placement,
        reverse: bool,
        issued: &mut bool,
    ) -> Result<usize> {
        let owner = &original.owner;
        editing(owner)?;
        crate::map_edit::blueprint::apply(
            owner.pid,
            &owner.signature,
            &owner.world_session,
            &plan.stamps,
            plan.request.overwrite,
            reverse,
            |p, _| {
                let current = Frame::read(p, owner)?;
                context(original, &current, plan, &[], reverse)?;
                map_ready()?;
                *issued = true;
                Ok(())
            },
        )
    }
    fn verify(
        &mut self,
        original: &Frame,
        plan: &Placement,
        added: &[Object],
        after: bool,
    ) -> Result<()> {
        let now = Frame::read(self.0, &original.owner)?;
        context(original, &now, plan, added, after)?;
        let d = original.owner.require(self.0)?;
        for o in added {
            if world_objects::registered_serial(self.0, self.0.base, d.1, o.addr)? != Some(o.serial)
            {
                return Err(CHANGED.into());
            }
        }
        Ok(())
    }
    fn add(
        &mut self,
        original: &Frame,
        plan: &Placement,
        added: &[Object],
        sent: &mut bool,
    ) -> Result<Object> {
        let item = plan.members.get(added.len()).ok_or(CHANGED)?;
        let approved = item.for_commit(added)?;
        let addr = crate::special_entities::place_room_anchor(self.0, &approved).map_err(
            |(submitted, e)| {
                *sent = submitted;
                e
            },
        )?;
        *sent = true;
        let started = Instant::now();
        let mut previous = None;
        loop {
            let d = original.owner.require(self.0)?;
            let sample = Frame::read(self.0, &original.owner)
                .and_then(|now| addition(original, &now, plan, added, addr))
                .and_then(|o| {
                    if world_objects::registered_serial(self.0, self.0.base, d.1, addr)?
                        != Some(o.serial)
                    {
                        return Err("附属物尚未完成登记".into());
                    }
                    Ok(o)
                });
            match sample {
                Ok(o) if previous.as_ref() == Some(&o) => return Ok(o),
                Ok(o) => previous = Some(o),
                Err(e) if started.elapsed() >= Duration::from_millis(2250) => return Err(e),
                Err(_) => previous = None,
            }
            if started.elapsed() >= Duration::from_secs(3) {
                return Err("附属物位置尚未稳定".into());
            }
            std::thread::sleep(Duration::from_millis(45));
        }
    }
}

pub(super) fn run(
    w: &mut impl Writer,
    original: &Frame,
    plan: &Placement,
    history: &mut History,
) -> Value {
    let mut submitted = false;
    let mut layers_ok = false;
    let mut issued_object = false;
    let mut added = vec![];
    let result = (|| -> Result<()> {
        if !plan.stamps.is_empty() {
            let count = w.material(original, plan, false, &mut submitted)?;
            if count != plan.stamps.len() {
                return Err("图层写入数量不一致，请核对地图".into());
            }
            layers_ok = true;
        }
        w.verify(original, plan, &[], true)?;
        for item in &plan.members {
            let mut sent = false;
            let result = w.add(original, plan, &added, &mut sent);
            submitted |= sent;
            issued_object |= sent;
            added.push(result.map_err(|e| {
                format!(
                    "{} ({}, {}) · {e}",
                    world_objects::display_name(&item.id),
                    item.col,
                    item.row
                )
            })?);
        }
        if !added.is_empty() {
            w.verify(original, plan, &added, true)?;
        }
        Ok(())
    })();
    let ok = result.is_ok();
    let mut reason = result.err().unwrap_or_default();
    let mut reverted = false;
    // No object was submitted. It is safe to restore only if every approved
    // layer and existing object can still be validated under the write lock.
    if !ok && layers_ok && !issued_object && added.is_empty() {
        match w.material(original, plan, true, &mut submitted) {
            Ok(n) if n == plan.stamps.len() => {
                layers_ok = false;
                reverted = w.verify(original, plan, &[], false).is_ok();
                reason.push_str(if reverted {
                    "，已还原本次方块"
                } else {
                    "，方块还原结果未确认"
                });
            }
            _ => reason.push_str("，无法自动还原，请检查本次生成记录"),
        }
    }
    let counts = if layers_ok {
        (
            plan.stamps.len(),
            plan.summary["layers"].as_u64().unwrap_or(0),
        )
    } else {
        (0, 0)
    };
    let object_count = added.len();
    let record = if layers_ok || !added.is_empty() {
        let r = &plan.request;
        Some(
            history.add(history::Placed {
                name: if ok && r.charred_stones {
                    format!("{} · 焦黑石", plan.name)
                } else if ok && plan.summary["skipped"].as_u64().unwrap_or(0) == 0 {
                    plan.name.clone()
                } else {
                    format!("{} · 部分生成", plan.name)
                },
                file: r.file.clone(),
                variant: r.variant,
                bounds: plan.bounds,
                overlaps: original
                    .registrations
                    .iter()
                    .filter(|r| r.bounds.intersects(plan.bounds))
                    .cloned()
                    .collect(),
                changes: if layers_ok {
                    plan.stamps.clone()
                } else {
                    vec![]
                },
                protected: vec![0; counts.0],
                objects: added,
            }),
        )
    } else {
        None
    };
    json!({"ok":ok,"verified":ok,"submitted":submitted,"record_index":record,"reverted":reverted,
        "charred_stones":plan.request.charred_stones,
        "stones_verified":if ok && plan.request.charred_stones {2} else {0},
        "skipped":plan.summary["skipped"],"merged":plan.summary["merged"],
        "placed_cells":counts.0,"placed_layers":counts.1,"placed_objects":object_count,"error":reason})
}
