//! Only the current HP target already verified by the main roster is
//! writable on non-Creature actors. Never interpret them as scaled actors.
use super::{
    roster::{Actor, Identity, Origin},
    stats::Stats,
    *,
};
use crate::world_objects::encounters;
use ctw_game::{CreatureRow, Game};
pub(super) const LIFE: u32 = encounters::ACTOR_HP as u32;

pub(super) fn read(m: &impl MemorySource, obj: u32) -> Option<Stats> {
    let hp = pets::read_f32(m, obj.checked_add(LIFE)?)?;
    let max_hp = pets::read_f32(m, obj.checked_add(LIFE + 4)?)?;
    ((0.01..=1e7).contains(&max_hp) && hp.is_finite() && hp > 0. && hp <= max_hp).then_some(Stats {
        hp,
        max_hp,
        scale: 1.,
    })
}
fn verified(
    p: &LiveProcess,
    owner: &World,
    obj: u32,
    serial: u32,
    id: &str,
    hp: f32,
    col: i32,
    row: i32,
) -> Option<Actor> {
    let stats = read(p, obj)?;
    if stats.hp != hp {
        return None;
    }
    let transform = pets::read_u32(p, obj.checked_add(0x28)?)?;
    let vtable = pets::read_u32(p, obj)?;
    if !pets::valid_pointer(transform)
        || pets::read_u32(p, transform.checked_add(4)?) != Some(obj)
        || pets::read_u32(p, transform.checked_add(0x7c)?) != Some(serial)
        || serial == 0
        || serial == u32::MAX
    {
        return None;
    }
    let key = crate::save_snapshots::digest(
        format!(
            "life/{}/{obj}/{id}/{vtable}/{transform}/{serial}",
            owner.token
        )
        .as_bytes(),
    );
    Some(Actor {
        identity: Identity {
            obj,
            serial,
            id: id.into(),
            vtable,
            transform,
            key,
            origin: Origin::Life,
        },
        col,
        row,
        stats,
    })
}
pub(super) fn collect(
    p: &mut LiveProcess,
    owner: &World,
    dim: crate::MapDimensions,
    actors: &[CreatureRow],
    scene_needed: bool,
) -> Vec<Actor> {
    let base = p.base;
    let mut result = Vec::new();
    for r in actors {
        if r.secure || !r.editable || !matches!(r.id, "medved" | "ent" | "level_boss_orc" | "troll")
        {
            continue;
        }
        let (Some(pos), Some(serial), Some(hp)) = (r.position, r.serial, r.hp) else {
            continue;
        };
        let game = Game::new(p, base);
        if game.creature_health_target(r.entry) != Ok((r.object.saturating_add(LIFE), false)) {
            continue;
        }
        let id = game.active_primary_id(r).unwrap_or_else(|| r.id.into());
        if let Some(v) = verified(p, owner, r.object, serial, &id, hp, pos.col, pos.row) {
            result.push(v)
        }
    }
    if scene_needed {
        if let Ok(scene) = encounters::read(p, base, dim) {
            for a in &scene.actors {
                if !matches!(a.name.as_str(), "big_plant" | "scorpio_sphinx")
                    || scene.uncertain.contains(a.name.as_str())
                {
                    continue;
                }
                if a.name == "scorpio_sphinx"
                    && (scene.base
                        || !encounters::sites(p, dim).is_ok_and(|s| !s.temple)
                        || !super::super::sphinx::standalone_for_batch(p, dim, a))
                {
                    continue;
                }
                if let Some(v) = verified(p, owner, a.object, a.serial, &a.name, a.hp, a.col, a.row)
                {
                    result.push(v)
                }
            }
        }
    }
    result
}

pub(super) fn current(
    p: &mut LiveProcess,
    owner: &World,
    dim: crate::MapDimensions,
    ids: &[&Identity],
) -> Result<HashMap<u32, Actor>> {
    let mut scene = false;
    let mut ordinary = false;
    for id in ids.iter().filter(|id| id.origin == Origin::Life) {
        if matches!(id.id.as_str(), "big_plant" | "scorpio_sphinx") {
            scene = true
        } else {
            ordinary = true
        }
    }
    if !scene && !ordinary {
        return Ok(HashMap::new());
    }
    let base = p.base;
    let rows = if ordinary {
        Game::new(p, base).scan_creatures_with_diagnostics()?.0
    } else {
        Vec::new()
    };
    let mut out = HashMap::new();
    let mut serials = HashSet::new();
    for a in collect(p, owner, dim, &rows, scene) {
        if !serials.insert(a.identity.serial) || out.insert(a.identity.obj, a).is_some() {
            return Err(LOST.into());
        }
    }
    Ok(out)
}
