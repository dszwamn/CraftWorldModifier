//! A void return from putRoom is not evidence of placement. Only protect
//! differences at original source anchors which agree in two fresh reads.
//! A partial receipt cannot be replayed as if the previous call had failed.
use super::*;
use std::time::{Duration, Instant};

fn stable(
    before: &Frame,
    plan: &Placement,
    first: &Frame,
    second: &Frame,
    m: &Marker,
    claimed: &mut BTreeSet<u32>,
) -> Option<Object> {
    let b = plan.bounds;
    let mut at = second.objects.iter().filter(|o| o.at(b, m));
    let found = at.next()?;
    if at.next().is_some()
        || !found.registered
        || matches!(found.serial, 0 | u32::MAX)
        || found.addr == 0
        || claimed.contains(&found.serial)
    {
        return None;
    }
    let collides = |c: &&Object| c.serial == found.serial || c.addr == found.addr;
    if before.objects.iter().filter(collides).next().is_some()
        || [first, second].into_iter().any(|f| {
            let mut matching = f.objects.iter().filter(collides);
            matching.next() != Some(found) || matching.next().is_some()
        })
    {
        return None;
    }
    claimed.insert(found.serial);
    Some(found.clone())
}

// Look one cell beyond the silhouette as well. Never claim an unexpected
// layer or object, even if it arrived on the same update as the room.
pub(super) fn boundary(before: &Frame, first: &Frame, second: &Frame, b: Bounds) -> usize {
    let l = b.col.saturating_sub(1);
    let top = b.row.saturating_sub(1);
    let right = (b.col + b.width + 1).min(before.width);
    let bottom = (b.row + b.height + 1).min(before.tiles.len() / before.width);
    let ring = Bounds {
        col: l,
        row: top,
        width: right - l,
        height: bottom - top,
    };
    let mut changes = 0;
    for y in top..bottom {
        for x in l..right {
            if !b.contains(x, y)
                && (before.at(x, y) != first.at(x, y) || before.at(x, y) != second.at(x, y))
            {
                changes += 1;
            }
        }
    }
    let ring_items = |frame: &Frame| {
        frame
            .objects
            .iter()
            .filter(|o| ring.contains(o.col, o.row) && !b.contains(o.col, o.row))
            .cloned()
            .collect::<BTreeSet<_>>()
    };
    let baseline = ring_items(before);
    let mut changed = BTreeSet::new();
    for f in [first, second] {
        let frame = ring_items(f);
        changed.extend(
            baseline
                .symmetric_difference(&frame)
                .map(|o| (o.col, o.row)),
        );
    }
    changes + changed.len()
}

pub(super) fn collect(
    f: &Frame,
    plan: &Placement,
    first: &Frame,
    second: &Frame,
    actors: Value,
    history: &mut History,
) -> Result<Value> {
    let bp = plan.native.as_ref().ok_or(CHANGED)?;
    let b = plan.bounds;
    if f.owner != first.owner
        || f.owner != second.owner
        || f.width != first.width
        || f.width != second.width
        || f.region(b)? != plan.before
        || [first, second]
            .iter()
            .any(|s| s.registrations.iter().any(|r| r.bounds.intersects(b)))
    {
        return Err("加载后世界或天然结构登记发生变化，未归入自动删除记录".into());
    }
    let a = first.region(b)?;
    let z = second.region(b)?;
    let outside = boundary(f, first, second, b);
    let mut targets = plan.after.clone();
    let mut consumed = BTreeSet::new();
    let mut stone_tiles = BTreeSet::new();
    // An exact spawn event may consume its foreground immediately. Only
    // accept the exact actor at the exact approved cell. Keep that foreground
    // out of the removal receipt, even when the player restores it later.
    if let Some(rows) = actors["rows"].as_array() {
        for m in bp.actors.iter().filter(|m| m.id == GOLEM_KIND) {
            let (x, y) = (b.col + m.col, b.row + m.row);
            let k = b.index(x, y);
            if targets[k].0 != EMPTY
                && a[k].0 == EMPTY
                && z[k].0 == EMPTY
                && rows.iter().any(|r| {
                    r["id"] == GOLEM_KIND
                        && r["observed_id"] == GOLEM_KIND
                        && r["col"] == x
                        && r["row"] == y
                        && r["status"] == "confirmed"
                })
            {
                targets[k].0 = EMPTY;
                consumed.insert(k);
            }
        }
    }
    if let Some(stone) = bp.stone_id {
        for m in &bp.optional {
            let k = b.index(b.col + m.col, b.row + m.row);
            if a[k].0 == stone && z[k].0 == stone {
                targets[k].0 = stone;
                stone_tiles.insert(k);
            }
        }
    }
    let mut changes = vec![];
    let mut layers = 0usize;
    for s in &plan.stamps {
        let (x, y) = (s.col as usize, s.row as usize);
        if !b.contains(x, y) {
            return Err(CHANGED.into());
        }
        let k = b.index(x, y);
        let mut after = s.before;
        for (side, (v1, v2)) in [(a[k].0, z[k].0), (a[k].1, z[k].1)].into_iter().enumerate() {
            let expected = if side == 0 {
                targets[k].0
            } else {
                targets[k].1
            };
            if v1 == v2 && v1 == expected && s.before[side] != v1 {
                after[side] = v1;
                layers += 1;
            }
        }
        if after != s.before {
            changes.push(Stamp { after, ..*s });
        }
    }
    changes.sort_unstable_by_key(|s| (s.row, s.col));
    let mut claims = BTreeSet::new();
    let mut items = vec![];
    let mut missing = vec![];
    for expected in &plan.members {
        let point = Marker {
            id: expected.id.clone(),
            col: expected.col as usize - b.col,
            row: expected.row as usize - b.row,
        };
        if let Some(o) = stable(f, plan, first, second, &point, &mut claims) {
            items.push(o);
        } else {
            missing.push(world_objects::display_name(&point.id));
        }
    }
    let count = items.len();
    let mut accounted = stone_tiles.clone();
    for point in &bp.optional {
        if let Some(o) = stable(f, plan, first, second, point, &mut claims) {
            accounted.insert(b.index(o.col, o.row));
            items.push(o);
        }
    }
    let optional = items.len() - count;
    let changed = changes.len();
    let extra_tiles = z
        .iter()
        .zip(&targets)
        .filter(|(observed, target)| observed != target)
        .count();
    let extra_items = second
        .items(b)
        .iter()
        .filter(|o| !items.contains(o))
        .count();
    let consumed_cells = consumed
        .iter()
        .filter(|&&k| targets[k] == plan.before[k])
        .count();
    let core = extra_tiles == 0
        && outside == 0
        && extra_items == 0
        && a == z
        && missing.is_empty()
        && changed + consumed_cells == plan.stamps.len()
        && Some((layers + consumed.len()) as u64) == plan.summary["layers"].as_u64();
    let exact_actors = actors["readable"] != false
        && actors["expected"] == bp.actors.len()
        && actors["confirmed"].as_u64() == Some(bp.actors.len() as u64);
    let complete = core && exact_actors && accounted.len() == bp.optional.len();
    let record = if changes.is_empty() && items.is_empty() {
        None
    } else {
        Some(history.add(history::Placed {
            name: if complete {
                format!("{} · 整座", plan.name)
            } else {
                format!("{} · 整座部分确认", plan.name)
            },
            file: plan.request.file.clone(),
            variant: plan.request.variant,
            bounds: b,
            overlaps: vec![],
            changes,
            protected: vec![0; changed],
            objects: items,
        }))
    };
    let error = if core {
        String::new()
    } else {
        format!(
            "整座请求已提交，{} 格不符、{} 件物品未确认、{} 件额外物品、外围 {outside} 处变化。请核对地图，不要重复提交",
            extra_tiles,
            missing.len(),
            extra_items
        )
    };
    Ok(
        json!({"ok":core, "verified":core,"whole_room":true,"complete":complete,"submitted":true,
      "retry_safe":false, "record_index":record, "placed_cells":changed,"placed_layers":layers,
      "placed_objects":count,"optional_objects":optional,"requested_optional":bp.optional.len(),
      "optional_tiles":stone_tiles.len(),"optional_confirmed":accounted.len(),"outside_changes":outside,
      "charred_stones":plan.request.charred_stones,
      "stone_points":stone_tiles.iter().map(|&i| b.point(i)).collect::<Vec<_>>(),
      "used_points":consumed.iter().map(|&i|b.point(i)).collect::<Vec<_>>(),
      "consumed_layers":consumed.len(),"consumed_cells":consumed_cells,
      "missing_items":missing,"different_cells":extra_tiles,"unexpected_objects":extra_items,
      "actor_result":actors,"error":error}),
    )
}

fn uncertain(error: impl ToString) -> Value {
    json!({"ok":false,"whole_room":true,"submitted":true,"verified":false,
        "complete":false,"unknown":true,"retry_safe":false,"error":error.to_string()})
}

pub(in crate::structure_sites::generation) fn run(
    p: &mut LiveProcess,
    f: &Frame,
    plan: &Placement,
    h: &mut History,
) -> Result<Value> {
    let bp = plan.native.as_ref().ok_or(CHANGED)?;
    let mut order = RoomCall::new(p, f, plan)?;
    let goals = bp
        .actors
        .iter()
        .map(|m| {
            (
                m.id.clone(),
                plan.bounds.col + m.col,
                plan.bounds.row + m.row,
            )
        })
        .collect::<Vec<_>>();
    let roster = if goals.is_empty() {
        None
    } else {
        Some(residents::read(p)?)
    };
    let response = crate::pets::load_room(p, &order);
    let cleanup = order.finish().err();
    if let Err((sent, mut message)) = response {
        if let Some(warn) = cleanup {
            message.push_str("。");
            message.push_str(&warn);
        }
        if sent {
            return Ok(uncertain(message));
        }
        return Err(message);
    }
    let check = (|| -> Result<Value> {
        let mut actors = json!({"expected":goals.len(),"confirmed":0,"candidates":0,"rows":[]});
        let mut reads = 0usize;
        let mut failures = 0usize;
        let mut last: Option<Frame> = None;
        let started = Instant::now();
        loop {
            let now = Frame::read(p, &f.owner)?;
            if let Some(roster) = &roster {
                if let Ok(after) = residents::read(p) {
                    reads += 1;
                    let sample = residents::compare(roster, &after, &goals);
                    let score = |r: &Value| (r["confirmed"].as_u64(), r["candidates"].as_u64());
                    if score(&sample) > score(&actors)
                        || actors["rows"].as_array().is_none_or(Vec::is_empty)
                    {
                        actors = sample;
                    }
                } else {
                    failures += 1;
                }
            }
            if let Some(old) = &last {
                let settled = old.region(plan.bounds)? == now.region(plan.bounds)?
                    && old.items(plan.bounds) == now.items(plan.bounds);
                let observed = actors["confirmed"] == goals.len();
                let settle_ms = if observed { 140 } else { 700 };
                if (settled && started.elapsed() >= Duration::from_millis(settle_ms))
                    || started.elapsed() >= Duration::from_millis(1200)
                {
                    f.owner.require(p)?;
                    actors["readable"] = json!(goals.is_empty() || reads > 0);
                    actors["read_errors"] = json!(failures);
                    if plan.request.charred_stones {
                        // The original request may already have taken effect. A
                        // supplement failure never retries/drops the original.
                        let result = stones::apply(p, f, plan, old, &now);
                        let one = Frame::read(p, &f.owner)?;
                        std::thread::sleep(Duration::from_millis(48));
                        let two = Frame::read(p, &f.owner)?;
                        f.owner.require(p)?;
                        let mut reply = collect(f, plan, &one, &two, actors, h)?;
                        match result {
                            Ok(n) => reply["supplemented"] = json!(n),
                            Err(e) => reply["stone_warning"] = json!(e),
                        }
                        return Ok(reply);
                    }
                    return collect(f, plan, old, &now, actors, h);
                }
            }
            last = Some(now);
            std::thread::sleep(Duration::from_millis(48));
        }
    })();
    let mut result = check.unwrap_or_else(uncertain);
    if let Some(warn) = cleanup {
        result["cleanup_warning"] = json!(warn);
    }
    Ok(result)
}
