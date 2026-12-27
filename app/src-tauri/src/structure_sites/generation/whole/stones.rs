//! Optional second phase, explicitly chosen for the original golem room 17.
//! Never retry the room. Accept only the two original foreground craters,
//! after two stable frames. An independently registered stone wins.
use super::super::commit::Writer;
use super::*;

const WRONG: &str = "房间或坑口已变化，未补放焦黑石";

pub(super) fn patch(
    f: &Frame,
    plan: &Placement,
    a: &Frame,
    z: &Frame,
) -> Result<Option<Placement>> {
    let shape = plan.native.as_ref().ok_or(CHANGED)?;
    let stone = shape.stone_id.ok_or(CHANGED)?;
    let r = &plan.request;
    let b = plan.bounds;
    if !r.whole_room
        || !r.charred_stones
        || !r.accept_review
        || r.overwrite
        || r.tiles_only
        || r.file != GOLEM
        || !known_file(GOLEM, &shape.digest)
        || r.variant != 1
        || b.shape() != (24, 12)
        || !r.repairs.is_empty()
        || !plan.members.is_empty()
        || shape.optional.len() != 2
        || shape.actors.len() != 1
        || shape.actors[0].id != GOLEM_KIND
        || (shape.actors[0].col, shape.actors[0].row) != (17, 7)
        || stone >= 16384
        || f.region(b)? != plan.before
        || [a, z].into_iter().any(|v| {
            v.owner != f.owner
                || v.width != f.width
                || v.registrations != f.registrations
                || v.tiles.len() != f.tiles.len()
        })
        || a.items(b) != z.items(b)
        || a.near(b) != z.near(b)
        || receipt::boundary(f, a, z, b) != 0
    {
        return Err(WRONG.into());
    }
    clear_area(f, b)?;
    let before = z.region(b)?;
    if before != a.region(b)? || before.len() != plan.after.len() {
        return Err(WRONG.into());
    }
    let mut expected = plan.after.clone();
    let spawn = b.index(b.col + 17, b.row + 7);
    if before[spawn].0 == EMPTY {
        expected[spawn].0 = EMPTY;
    }
    let nearby = z.near(b);
    let mut next = before.clone();
    let mut stamps = vec![];
    for x in [8, 12] {
        let point = shape
            .optional
            .iter()
            .find(|m| m.id == STONE && m.col == x && m.row == 8)
            .ok_or(WRONG)?;
        let (col, row) = (b.col + x, b.row + 8);
        let k = b.index(col, row);
        let (front, inner) = before[k];
        if front == stone {
            expected[k].0 = stone;
            continue;
        }
        if front == EMPTY || front != expected[k].0 || inner != expected[k].1 {
            return Err(WRONG.into());
        }
        if nearby
            .iter()
            .any(|o| o.at(b, point) || o.protection(z.unit).contains(col, row))
        {
            // Keep a real emitted item. Any other new object cancels the
            // entire correction below instead of overwriting its support.
            continue;
        }
        next[k].0 = stone;
        stamps.push(Stamp {
            col: col as i32,
            row: row as i32,
            before: [front, inner],
            after: [stone, inner],
        });
    }
    if before != expected
        || nearby
            .iter()
            .any(|o| !o.registered || !shape.optional.iter().any(|m| o.at(b, m)))
    {
        return Err(WRONG.into());
    }
    if stamps.is_empty() {
        return Ok(None);
    }
    // Only the two derived stamps may replace a foreground. The original
    // confirmed room request remains immutable and never allows overwrites.
    let mut edit = plan.clone();
    edit.old_objects = z.items(b);
    edit.before = before;
    edit.after = next;
    edit.stamps = stamps;
    edit.native = None;
    edit.request.whole_room = false;
    edit.request.overwrite = true;
    Ok(Some(edit))
}

pub(super) fn apply(
    p: &mut LiveProcess,
    f: &Frame,
    room: &Placement,
    a: &Frame,
    z: &Frame,
) -> Result<usize> {
    let Some(edit) = patch(f, room, a, z)? else {
        return Ok(0);
    };
    editing(&f.owner)?;
    let changed = crate::map_edit::blueprint::apply(
        f.owner.pid,
        &f.owner.signature,
        &f.owner.world_session,
        &edit.stamps,
        true,
        false,
        |p, d| {
            let now = Frame::read(p, &f.owner)?;
            commit::context(z, &now, &edit, &[], false)?;
            if now.near(room.bounds) != z.near(room.bounds) {
                return Err(WRONG.into());
            }
            require_dry(p, d, room.bounds)?;
            map_ready()
        },
    )?;
    if changed != edit.stamps.len() {
        return Err("焦黑石补放数量不符，请核对地图".into());
    }
    commit::Live(p).verify(z, &edit, &[], true)?;
    Ok(changed)
}
