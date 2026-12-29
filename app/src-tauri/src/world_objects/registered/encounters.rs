//! Read-only Steam 27594712 scene identities. A CreatureGameObject is not
//! necessarily a Creature or an IEnemyBase (notably, the body of a kraken).
//! Restrict this reader to known classes. It never assigns write permissions.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

const WORM_CLASS: u32 = 0xc928c0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Body {
    Kraken,
    Tentacle,
    Sphinx,
    Plant,
    DigWorm,
    Spore,
    Orc,
    Elf,
    Primal,
    Forest,
}
impl Body {
    fn from_type(class: u32) -> Option<Self> {
        Some(match class {
            0xc656ac => Self::Kraken,
            0xc82260 => Self::Tentacle,
            0xc7c7d8 => Self::Sphinx,
            0xc4cba8 => Self::Plant,
            0xc560bc => Self::DigWorm,
            0xc5c6d4 => Self::Spore,
            0xc66d70 => Self::Orc,
            0xc83844 => Self::Elf,
            0xc7755c => Self::Primal,
            0xc8a978 => Self::Forest,
            _ => return None,
        })
    }
    pub(crate) fn for_id(id: &str) -> Option<Self> {
        Some(match id {
            "kraken" => Self::Kraken,
            "tentacles_middle" | "tentacles_weak" | "tentacles_strong" => Self::Tentacle,
            "scorpio_sphinx" => Self::Sphinx,
            "big_plant" => Self::Plant,
            "worm_dig" => Self::DigWorm,
            "spore" => Self::Spore,
            "level_boss_orc" | "rage_level_boss_orc" => Self::Orc,
            "tf_level_boss_1"
            | "tf_level_boss_2"
            | "tf_level_boss_3"
            | "rage_tf_level_boss_3"
            | "timeroom_boss"
            | "dblake_boss" => Self::Elf,
            "primal_carnotaurus" => Self::Primal,
            "ww_boss" | "raged_ww_boss" => Self::Forest,
            _ => return None,
        })
    }
}

/// An unidentified member of a unique encounter family blocks a second
/// encounter, even when it is absent from the ordinary monster list.
#[derive(Default)]
pub(crate) struct Scene {
    pub actors: Vec<Actor>,
    pub uncertain: BTreeSet<&'static str>,
    pub pirates: bool,
    pub lighthouse: bool,
    pub base: bool,
    pub shaman: bool,
    pub shaman_objects: Vec<u32>,
    pub hive: bool,
    pub giant: bool,
}
pub(crate) struct Actor {
    pub name: String,
    pub object: u32,
    pub serial: u32,
    pub col: i32,
    pub row: i32,
    pub hp: f32,
}

pub(crate) const ACTOR_HP: usize = 0xe4;

fn read_actor(
    p: &impl MemorySource,
    addr: u32,
    dim: crate::MapDimensions,
    body: Body,
    expected: u32,
) -> Option<Actor> {
    let (_, world, w, h, pw, ph) = dim;
    let bytes = block::<0x108>(p, addr).ok()?;
    if word(&bytes, 0) != expected
        || word(&bytes, WORLD) != world
        || bytes[0x7a] != 0
        || bytes[0xa6] != 0
        || bytes[0xa7] != 0
        || bytes[0x7c] != 1
        || bytes[0x7d] != 1
    {
        return None;
    }
    let pointer = word(&bytes, TRANSFORM);
    let id = Identity::read(p, pointer).ok()?;
    if !id.valid(addr) {
        return None;
    }
    // The transform's world cache is often (0,0) for an unparented
    // actor. Use the same local cell as the registered map entities,
    // and require its *corresponding* pixel position to agree.
    let tr = block::<0x80>(p, pointer).ok()?;
    if word(&tr, 4) != addr || word(&tr, 0x7c) != id.serial || tr[8] > 1 {
        return None;
    }
    let linked = tr[8] == 1 && word(&tr, 0x6c) != 0;
    let off = if linked { 0x0c } else { 0x1c };
    let (x, y) = (word(&tr, off + 8) as i32, word(&tr, off + 12) as i32);
    let pixel = |i| f32::from_bits(word(&tr, i));
    if anchor_cell(
        pixel(off),
        pixel(off + 4),
        pw / w as f32,
        ph / h as f32,
        w,
        h,
    ) != Some((x, y))
    {
        return None;
    }
    let hp = f32::from_bits(word(&bytes, ACTOR_HP));
    let max = f32::from_bits(word(&bytes, 0xe8));
    if !(0.01..=1.0e7).contains(&max) || !hp.is_finite() || hp <= 0. || hp > max + 0.05 {
        return None;
    }
    let mut name = None;
    for offset in [0x10, 0xf0] {
        let current = object_id_from(p, &bytes[offset..offset + 24]);
        if let Some(actual) = Body::for_id(&current) {
            if body != actual || name.as_ref().is_some_and(|s| s != &current) {
                return None;
            }
            name = Some(current);
        }
    }
    let a = identity(p, addr, world).ok()?;
    if a.serial != id.serial || a.transform != pointer || read_u32(p, addr) != Some(expected) {
        return None;
    }
    Some(Actor {
        name: name?,
        object: addr,
        serial: id.serial,
        col: x,
        row: y,
        hp,
    })
}

pub(crate) fn read(
    p: &impl MemorySource,
    base: u32,
    dim: crate::MapDimensions,
) -> Result<Scene, String> {
    current(p, dim.1)?;
    let (mgr, table) = manager(p, base)?;
    let mut result = Scene::default();
    let mut unique = BTreeMap::new();
    for &addr in &table.entries {
        let Some(vt) = read_u32(p, addr) else {
            return Err(STALE.into());
        };
        let Some(class) = vt.checked_sub(base) else {
            continue;
        };
        if matches!(
            class,
            0xc76508 | 0xc75e90 | 0xc767cc | 0xc7c208 | 0xc46d54 | 0xc4b688 | WORM_CLASS
        ) {
            if read_u32(p, addr.checked_add(WORLD as u32).ok_or(STALE)?) != Some(dim.1) {
                continue;
            }
            match class {
                0xc767cc => result.lighthouse = true,
                0xc7c208 => result.base = true,
                0xc46d54 => {
                    result.shaman = true;
                    result.shaman_objects.push(addr);
                }
                0xc4b688 => result.hive = true,
                WORM_CLASS => result.giant = true,
                _ => result.pirates = true,
            }
        }
        let Some(body) = Body::from_type(class) else {
            continue;
        };
        if read_u32(p, addr.checked_add(WORLD as u32).ok_or(STALE)?) != Some(dim.1) {
            continue;
        }
        if let Some(actor) = read_actor(p, addr, dim, body, vt) {
            if unique.insert(addr, actor.serial).is_some() {
                return Err(STALE.into());
            }
            result.actors.push(actor);
        } else {
            result.uncertain.insert(match body {
                Body::Kraken => "kraken",
                Body::Sphinx => "scorpio_sphinx",
                Body::Tentacle => "tentacles",
                Body::Forest => "forest",
                Body::Elf => "elf",
                Body::Orc => "orc",
                Body::Primal => "primal",
                Body::DigWorm => "worm_dig",
                Body::Spore => "spore",
                Body::Plant => "big_plant",
            });
        }
    }
    let (again, after) = manager(p, base)?;
    if mgr != again || table != after {
        return Err(STALE.into());
    }
    if unique.values().collect::<BTreeSet<_>>().len() != unique.len() {
        return Err(STALE.into());
    }
    Ok(result)
}

// Read fixed anchors from the world's own list. An empty foreground tile
// can still contain a ship, a statue, or a player-placed chest.
#[derive(Default)]
pub(crate) struct Sites {
    pub anchors: Vec<(i32, i32)>,
    pub ship: bool,
    pub temple: bool,
    pub altar: bool,
    pub brood: bool,
}
impl Sites {
    pub(crate) fn mark(&mut self, name: &str) {
        match name {
            "pirate_ship"
            | "pirate_cannon"
            | "cm_pirate_cannon"
            | "service_pirate_spawner"
            | "service_pirate_aggro_marker"
            | "spawn_pirate_boss"
            | "service_spawn_rage_pirate" => self.ship = true,
            "scorpio_base" => self.temple = true,
            "god_altar" => self.altar = true,
            "beetle_biome_egg_big" => self.brood = true,
            _ => (),
        }
    }
}
pub(crate) fn sites(p: &impl MemorySource, dim: crate::MapDimensions) -> Result<Sites, String> {
    let (_, world, w, h, pw, ph) = dim;
    current(p, world)?;
    let objects = object_vector(p, world)?;
    let mut result = Sites::default();
    for chunk in objects.1.chunks_exact(4) {
        let addr = word(chunk, 0);
        let item = Row::read(p, addr).ok_or(STALE)?;
        if item.destroyed() {
            continue;
        }
        let id = item.identity.filter(|t| t.valid(addr)).ok_or(STALE)?;
        if word(&item.header, WORLD) != world {
            return Err(STALE.into());
        }
        result.mark(&item.id);
        let (x, y) = id.cell;
        if (0..w).contains(&x) && (0..h).contains(&y) {
            // Keep a conservative clearance around multi-cell furniture.
            // This is read-only and never drives a removal or terrain edit.
            let radius = |px: f32, unit: f32| {
                if px.is_finite() && px > 0. && unit > 0. {
                    ((px / unit).ceil() as i32).saturating_sub(1).clamp(0, 12)
                } else {
                    0
                }
            };
            let dx = radius(item.number(super::super::WIDTH_OFFSET), pw / w as f32);
            let dy = radius(item.number(super::super::HEIGHT_OFFSET), ph / h as f32);
            for row in (y - dy).max(0)..=(y + dy).min(h - 1) {
                for col in (x - dx).max(0)..=(x + dx).min(w - 1) {
                    result.anchors.push((col, row));
                }
            }
        }
    }
    if objects != object_vector(p, world)? {
        return Err(STALE.into());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_memory::LiveProcess;
    #[test]
    #[ignore = "read-only list of the current single-player scene"]
    fn survey_current_scene_only() {
        let mut p = LiveProcess::attach(crate::GAME_EXE).unwrap();
        let base = p.base;
        let dim = crate::map_dimensions(&mut p, base).unwrap();
        let token = crate::world_session::source(&mut p).unwrap();
        let (_, entries) = manager(&p, base).unwrap();
        let mut known = BTreeMap::new();
        let mut seen = 0;
        for a in &entries.entries {
            let Some(rva) = read_u32(&p, *a).and_then(|v| v.checked_sub(base)) else {
                continue;
            };
            if read_u32(&p, a + WORLD as u32) != Some(dim.1) {
                continue;
            }
            if matches!(
                rva,
                0xc8bbd4 | 0xc4baac | 0xc767cc | 0xc76508 | 0xc75e90 | 0xc4b688 | 0xc7c208
            ) || Body::from_type(rva).is_some()
            {
                let b = block::<0xa8>(&p, *a).unwrap();
                let id = object_id_from(&p, &b[16..40]);
                *known.entry(id).or_insert(0u32) += 1;
                if b[0x7c] == 1 && b[0x7d] == 1 {
                    seen += 1
                }
            }
        }
        println!(
            "SAMPLE_ONLY {} items, selected={:?}, active={} no actions",
            entries.entries.len(),
            known,
            seen
        );
        let start = std::time::Instant::now();
        let result = read(&p, base, dim).unwrap();
        let sites = sites(&p, dim).unwrap();
        println!(
            "SITES_ONLY reserved={} ship={} temple={} altar={} brood={} shaman={} hive={} giant={}",
            sites.anchors.len(),
            sites.ship,
            sites.temple,
            sites.altar,
            sites.brood,
            result.shaman,
            result.hive,
            result.giant
        );
        println!("ENCOUNTER_ONLY {} ms; entities={:?}; pirates={} lighthouse={} shrine={} uncertain={:?} submitted=0",start.elapsed().as_millis(),result.actors.iter().map(|x|(&x.name,x.serial,x.col,x.row,x.hp)).collect::<Vec<_>>(),
            result.pirates,result.lighthouse,result.base,result.uncertain);
        assert_eq!(
            crate::world_session::source(&mut p).as_deref(),
            Some(token.as_str())
        );
    }
}
