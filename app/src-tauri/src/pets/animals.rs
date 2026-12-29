//! Shared workflow for free placement. Only the fixed, verified IDs in the
//! local catalog are valid. All generated individuals are checked separately.
use super::*;
use crate::structure_sites::generation::whole::{creature_name_scope, RoomInputs};
use ctw_game::{CreatureRow, Game};
use ctw_memory::{LiveProcess, STEAM_27594712};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

mod catalog;
mod encounter;
mod habitat;
pub(crate) mod hauling;
pub(crate) mod forge;
use crate::world_objects::encounters;
mod routes;
pub(crate) mod sphinx;
use crate::special_entities::recruitment;
pub(in crate::pets) use encounter::verify_site;
use routes::{route, Route};
mod fauna;
pub(super) use catalog::Species;
use catalog::{book, entry};
use fauna::runtime::LiveTable;
pub(in crate::pets) use fauna::runtime::{Guest, FAUNA_DEFAULT, WORLD_FIELD};
const LIMIT: usize = 16;

#[derive(Clone, Debug)]
struct Observation {
    object: u32,
    serial: Option<u32>,
    species: Option<&'static str>,
    pos: Option<PetCell>,
    alive: bool,
    // An observation alone never authorizes a health edit.
    mob: Option<(u32, f32)>,
}
impl Observation {
    fn read(row: &CreatureRow, exact: Option<String>) -> Self {
        Self {
            object: row.object,
            serial: row.serial,
            species: exact
                .as_deref()
                .and_then(entry)
                .map(|profile| profile.id.as_str()),
            pos: row.position.map(|pos| PetCell {
                col: pos.col,
                row: pos.row,
            }),
            alive: row.hp.is_some_and(|hp| hp.is_finite() && hp > 0.),
            mob: None,
        }
    }
    fn is_returned(&self, returned: u32) -> bool {
        self.object == returned || self.mob.is_some_and(|(component, _)| component == returned)
    }
    fn identified(&self) -> bool {
        self.alive && self.pos.is_some() && self.serial.is_some_and(|s| s != 0 && s != u32::MAX)
    }
    fn matches(&self, species: Species) -> bool {
        self.species == Some(species.id()) && self.identified()
    }
}

// Keep the existing family-based roster and use its registered primary ID,
// never the family itself. A second index covers confirmed live actors that
// have no separate health-editing entry. It grants no editing permissions.
fn snapshot(p: &mut LiveProcess) -> Result<Vec<Observation>, String> {
    let base = p.base;
    let (actors, _) = Game::new(p, base).scan_creatures_with_diagnostics()?;
    snapshot_from(p, &actors)
}
/// Primary rows keep their original token. Extra rows require a second identity check.
pub(crate) fn named_roster(p: &mut LiveProcess, actors: &[CreatureRow], display: &mut Vec<Value>) {
    if p.read_only_build() != Some(STEAM_27594712) {
        return;
    }
    let Ok((rows, scene)) = with_scene(p, actors) else {
        return;
    };
    let original: HashSet<_> = actors.iter().map(|r| r.object).collect();
    let indexed: BTreeMap<_, _> = rows.iter().map(|r| (r.object, r)).collect();
    let mut occurrences = BTreeMap::new();
    for r in &rows {
        if let Some(n) = r.serial {
            *occurrences.entry(n).or_insert(0u32) += 1;
        }
    }
    for (raw, item) in actors.iter().zip(display.iter_mut()) {
        let Some(r) = indexed.get(&raw.object) else {
            continue;
        };
        let Some(profile) = r.species.and_then(entry) else {
            continue;
        };
        if raw.serial == r.serial
            && r.identified()
            && r.serial.is_some_and(|n| occurrences.get(&n) == Some(&1))
        {
            item["species_name"] = json!(profile.display_name());
            item["species_id"] = json!(profile.id);
        }
    }
    // A name and a position alone only grant a map marker. For a batch
    // operation the game must also identify the very same live individual.
    let eligible = registry_targets(p, actors, &rows, scene.as_ref()).unwrap_or_default();
    for r in &rows {
        if original.contains(&r.object) || !r.identified() {
            continue;
        }
        let (Some(profile), Some(serial), Some(c)) = (r.species.and_then(entry), r.serial, r.pos)
        else {
            continue;
        };
        if profile.kind == "pet"
            || (profile.kind == "resident" && profile.policy != "fortress")
            || occurrences.get(&serial) != Some(&1)
        {
            continue;
        }
        let Some(hp) = r
            .mob
            .map(|(_, hp)| hp)
            .or_else(|| verified_pet_health(p, r.object).map(|v| v.0))
        else {
            continue;
        };
        let key = format!("observed-{}-{}", profile.id, serial);
        let accepted = eligible.get(&key).map(|v| &v.pick);
        display.push(json!({
            "entry":key, "id":profile.id,"species_id":profile.id,
            "name":profile.display_name(),"species_name":profile.display_name(),"serial":serial,
            "category":actor_category(profile),"hp":hp,"col":c.col,"row":c.row,
            "object":accepted.map(|v|&v.object),"vtable":accepted.map(|v|&v.vtable),
            "creature_token":accepted.map(|v|&v.creature_token),
            "editable":accepted.is_some(),"observation_only":accepted.is_none()
        }));
    }
}

fn actor_category(profile: &catalog::Profile) -> &'static str {
    if profile.kind == "monster"
        && !matches!(route(profile), Some(Route::Summon(_) | Route::Healer))
    {
        "monster"
    } else {
        "other"
    }
}

// Only the back end supplies this map. Registry rows do not have a stable
// enemy-list slot. Never parse a request's serial or entry as a write address.
pub(crate) struct RegistryTarget {
    pub(crate) pick: crate::CreatureSelection,
    pub(crate) hp_addr: u32,
    // Only scene actors verified by the registered encounter reader use plain HP.
    pub(crate) scene_hp: Option<f32>,
}
pub(crate) type RegistryTargets = BTreeMap<String, RegistryTarget>;

fn registry_targets(
    p: &mut LiveProcess,
    actors: &[CreatureRow],
    rows: &[Observation],
    scene: Option<&encounters::Scene>,
) -> Result<RegistryTargets, String> {
    let mut out = RegistryTargets::new();
    if p.read_only_build() != Some(STEAM_27594712) {
        return Ok(out);
    }
    let base = p.base;
    let dims = crate::map_dimensions(p, base)?;
    let members = creature_registry(p)?;
    let primary: HashSet<_> = actors.iter().map(|v| v.object).collect();
    let sites = if rows.iter().any(|r| {
        matches!(
            r.species,
            Some("altar_shaman" | "altar_shaman_mods" | "scorpio_sphinx")
        )
    }) {
        encounters::sites(p, dims).ok()
    } else {
        None
    };
    let mut serials = BTreeMap::new();
    for r in rows {
        if let Some(id) = r.serial {
            *serials.entry(id).or_insert(0usize) += 1;
        }
    }
    for r in rows {
        let (Some(serial), Some(name), Some(_)) = (r.serial, r.species, r.pos) else {
            continue;
        };
        if !r.identified() || primary.contains(&r.object) || serials.get(&serial) != Some(&1) {
            continue;
        }
        let Some(profile) = entry(name) else { continue };
        let (hp_addr, scene_hp) = if matches!(name, "big_plant" | "scorpio_sphinx") {
            let Some(scene) = scene else { continue };
            let Some(actor) = scene
                .actors
                .iter()
                .find(|v| v.serial == serial && v.object == r.object && v.name == name)
            else {
                continue;
            };
            if r.mob != Some((actor.object, actor.hp)) || scene.uncertain.contains(name) {
                continue;
            }
            if name == "scorpio_sphinx"
                && (scene.base
                    || !sites.as_ref().is_some_and(|s| !s.temple)
                    || !sphinx::standalone_for_batch(p, dims, actor))
            {
                continue;
            }
            let Some(slot) = actor.object.checked_add(encounters::ACTOR_HP as u32) else {
                continue;
            };
            (slot, Some(actor.hp))
        } else {
            let Ok(species) = Species::picker(name) else {
                continue;
            };
            let shaman = matches!(name, "altar_shaman" | "altar_shaman_mods");
            if shaman {
                if !sites.as_ref().is_some_and(|s| !s.altar)
                    || !scene.is_some_and(|s| {
                        r.object.checked_add(0x4c).is_some_and(|go| {
                            s.shaman_objects.iter().filter(|&&x| x == go).count() == 1
                        })
                    })
                {
                    continue;
                }
            } else if Species::parse(name).is_err() || route(profile).is_some() {
                continue;
            } // Placement never grants health-edit authority.
            let secure_actor = match r.mob {
                Some((component, _)) => {
                    profile.ai == "BaseMob"
                        && r.object.checked_add(PET_COMPONENT_OFFSET) == Some(component)
                }
                None => {
                    (profile.ai == "fish" && species.wet())
                        || (shaman && profile.ai == "altar_shaman")
                }
            };
            if !secure_actor
                || !members.contains(&r.object)
                || lifecycle::serial_for(p, r.object, dims.1) != Some(serial)
                || !lifecycle::not_leaving(p, r.object)
                || registered_name(p, r.object).as_deref() != Some(name)
                || !verified_pet_health(p, r.object).is_some_and(|(v, _)| v > 0.)
                || lifecycle::serial_for(p, r.object, dims.1) != Some(serial)
            {
                continue;
            }
            let Some(hp_addr) = r.object.checked_add(PET_HEALTH_OFFSET) else {
                continue;
            };
            (hp_addr, None)
        };
        let layout = if scene_hp.is_some() {
            "scene"
        } else {
            "registry"
        };
        let key = format!("observed-{}-{}", name, serial);
        let pick = crate::CreatureSelection {
            entry: key.clone(),
            object: format!("actor-{serial}"),
            vtable: layout.into(),
            id: name.into(),
            category: actor_category(profile).into(),
            creature_token: crate::save_snapshots::digest(
                format!(
                    "{layout}/{}/{}/{}/{}/{}/{}",
                    p.pid, dims.1, r.object, serial, profile.ai, name
                )
                .as_bytes(),
            ),
        };
        out.insert(
            key,
            RegistryTarget {
                pick,
                hp_addr,
                scene_hp,
            },
        );
    }
    if !crate::map_source_unchanged(p, base, dims) {
        return Err("生物所属世界变化，请刷新".into());
    }
    Ok(out)
}

pub(crate) fn batch_roster(p: &mut LiveProcess) -> Result<RegistryTargets, String> {
    let base = p.base;
    let (actors, _) = Game::new(p, base).scan_creatures_with_diagnostics()?;
    let (rows, scene) = with_scene(p, &actors)?;
    registry_targets(p, &actors, &rows, scene.as_ref())
}

fn snapshot_from(p: &mut LiveProcess, actors: &[CreatureRow]) -> Result<Vec<Observation>, String> {
    Ok(with_scene(p, actors)?.0)
}
fn with_scene(
    p: &mut LiveProcess,
    actors: &[CreatureRow],
) -> Result<(Vec<Observation>, Option<encounters::Scene>), String> {
    let base = p.base;
    let dims = crate::map_dimensions(p, base)?;
    let mut rows = {
        let game = Game::new(p, base);
        actors
            .iter()
            .map(|row| {
                (
                    row.object,
                    Observation::read(row, game.active_primary_id(row)),
                )
            })
            .collect::<BTreeMap<_, _>>()
    };
    // The common BaseMob family is intentionally absent from the health
    // editor. It has its own verified, read-only name and position view.
    let extra =
        Game::new(p, base).catalog_mobs(|id| entry(id).is_some_and(|p| p.ai == "BaseMob"))?;
    for actor in extra {
        let Some(profile) = entry(&actor.id) else {
            continue;
        };
        rows.entry(actor.object).or_insert(Observation {
            object: actor.object,
            serial: Some(actor.serial),
            species: Some(&profile.id),
            pos: Some(PetCell {
                col: actor.position.col,
                row: actor.position.row,
            }),
            alive: true,
            mob: Some((actor.component, actor.hp)),
        });
    }
    let members = creature_registry(p)?;
    for object in members {
        if rows
            .get(&object)
            .is_some_and(|r| r.species.is_some() && r.identified())
        {
            continue;
        }
        let Some(serial) = lifecycle::serial_for(p, object, dims.1) else {
            continue;
        };
        let Some(profile) = registered_name(p, object).as_deref().and_then(entry) else {
            continue;
        };
        if !lifecycle::not_leaving(p, object)
            || !verified_pet_health(p, object).is_some_and(|(hp, _)| hp > 0.)
        {
            continue;
        }
        let Some((col, row, ..)) = registered_location(p, object, dims) else {
            continue;
        };
        if lifecycle::serial_for(p, object, dims.1) != Some(serial) {
            continue;
        }
        rows.insert(
            object,
            Observation {
                object,
                serial: Some(serial),
                species: Some(&profile.id),
                pos: Some(PetCell { col, row }),
                alive: true,
                mob: None,
            },
        );
    }
    // GameObject-only actors have no Creature pointer. Keep their exact
    // registered identity separate from lifecycle::serial_for and never
    // infer that their HP field can be edited.
    let scene = encounters::read(p, base, dims).ok();
    if let Some(scene) = &scene {
        for actor in &scene.actors {
            let Some(profile) = entry(&actor.name) else {
                continue;
            };
            rows.entry(actor.object).or_insert(Observation {
                object: actor.object,
                serial: Some(actor.serial),
                species: Some(&profile.id),
                pos: Some(PetCell {
                    col: actor.col,
                    row: actor.row,
                }),
                alive: true,
                mob: Some((actor.object, actor.hp)),
            });
        }
    }
    if !crate::map_source_unchanged(p, base, dims) {
        return Err("读取期间世界已变化，请重新选择".into());
    }
    Ok((rows.into_values().collect(), scene))
}
fn counts(rows: &[Observation]) -> BTreeMap<&'static str, usize> {
    let mut names = BTreeMap::new();
    for r in rows.iter().filter(|r| r.identified()) {
        if let Some(id) = r.species {
            *names.entry(id).or_default() += 1;
        }
    }
    names
}

pub(super) struct Baseline {
    pub(super) name_scope: Option<RoomInputs>,
    pub(super) guest: Option<Guest>,
    species: Species,
    cell: PetCell,
    rows: Vec<Observation>,
}
impl Baseline {
    // Presence near a new body is useful evidence; it is not a proof of
    // ownership. Reject ambiguous candidates and previously known serials.
    fn tail_candidate(&self, rows: &[Observation]) -> Option<u32> {
        if self.species.id() != "ww_shield_beetle" {
            return None;
        }
        let mut new = rows.iter().filter(|r| {
            r.species == Some("ww_shield_beetle_tail")
                && r.identified()
                && r.pos.is_some_and(|c| {
                    c.col.abs_diff(self.cell.col) <= 4 && c.row.abs_diff(self.cell.row) <= 2
                })
                && !self
                    .rows
                    .iter()
                    .any(|v| v.serial == r.serial || v.object == r.object)
        });
        let id = new.next()?.serial?;
        new.next().is_none().then_some(id)
    }
    pub(super) fn subject(&self) -> Species {
        self.species
    }
    fn count(&self) -> usize {
        self.rows.iter().filter(|r| r.matches(self.species)).count()
    }
    // Use the exact returned individual. Neither an increasing species count nor a
    // newly observed neighbour is a receipt. Reject recycled or conflicting keys.
    fn new_serial(&self, after: &[Observation], object: u32, first: Option<u32>) -> Option<u32> {
        let mut matches = after.iter().filter(|r| r.is_returned(object));
        let animal = matches.next()?;
        if matches.next().is_some() || !animal.matches(self.species) {
            return None;
        }
        if self.species.scene_actor()
            && (animal.object != object
                || !animal.mob.is_some_and(|(component, hp)| {
                    component == object && hp.is_finite() && hp > 0.
                }))
        {
            return None;
        }
        let serial = animal.serial?;
        if self.rows.iter().any(|old| {
            old.is_returned(object) || old.object == animal.object || old.serial == Some(serial)
        }) || after.iter().filter(|r| r.serial == Some(serial)).count() != 1
        {
            return None;
        }
        let pos = animal.pos?;
        match first {
            None if pos != self.cell => return None,
            Some(id) if serial != id || !near(pos, self.cell) => return None,
            _ => {}
        }
        Some(serial)
    }
}
fn near(a: PetCell, b: PetCell) -> bool {
    a.col.abs_diff(b.col) <= 1 && a.row.abs_diff(b.row) <= 1
}
fn stable(name: &str) -> bool {
    if matches!(name, "stone" | "granite") {
        return true;
    }
    let (soil, ore) = name.split_once('_').unwrap_or((name, ""));
    matches!(soil, "dirt" | "dirt1" | "dirt2" | "dirt3" | "dirt4")
        && matches!(
            ore,
            "" | "iron" | "gold" | "silver" | "diamond" | "mithril" | "coal"
        )
}
fn world(p: &mut LiveProcess, expected: &PetSession) -> Result<(), String> {
    if p.read_only_build() != Some(STEAM_27594712) || &read_pet_session(p)? != expected {
        return Err("请在支持的游戏版本进入同一世界后重新选点".into());
    }
    Ok(())
}

// The ordered list is a list of individuals. Repeated positions are intentional.
// Only a fresh serial, never the cell or a species count, confirms each one.
fn check_plan(points: &[PetCell]) -> Result<(), String> {
    if !(1..=LIMIT).contains(&points.len()) {
        return Err("每批可生成 1–16 只生物".into());
    }
    Ok(())
}

struct Survey {
    occupants: Vec<Observation>,
    terrain: Vec<u8>,
    cave: Vec<u8>,
    plan: Option<encounter::Plan>,
    asset_errors: BTreeMap<encounter::Encounter, String>,
    level: i32,
    headroom: Vec<u8>,
    water: Vec<u8>,
    floor: Vec<String>,
    w: i32,
    h: i32,
    gate: Option<PetCell>,
    nearby: Vec<PetCell>,
    definitions: HashSet<String>,
    fauna: fauna::World,
    active: Option<LiveTable>,
    name_scope: Option<RoomInputs>,
}
impl Survey {
    fn validate(&self, species: Species, c: PetCell) -> Result<usize, String> {
        self.validate_profile(species.profile(), c)
    }
    fn validate_profile(&self, p: &catalog::Profile, c: PetCell) -> Result<usize, String> {
        if !(1..self.w - 1).contains(&c.col) || !(1..self.h - 1).contains(&c.row) {
            return Err("请在地图边界内选点".into());
        }
        let i = c.row as usize * self.w as usize + c.col as usize;
        match route(p) {
            Some(Route::Encounter(mode)) => {
                return if self.plan.as_ref().is_some_and(|p| p.valid(mode, i)) {
                    Ok(i)
                } else {
                    Err(format!("这里没有足够的安全空间。{}", mode.hint()))
                }
            }
            Some(Route::Burrow) if self.cave.get(i) != Some(&b'+') => {
                return Err("需要深层空地，距主门至少 30 格，距其他掘地虫至少 40 格".into())
            }
            _ => (),
        }
        let points = if p.policy == "water" {
            &self.water
        } else {
            &self.terrain
        };
        match points.get(i) {
            Some(b'+') => (),
            Some(b'-') => return Err("脚下需要稳固、干燥的石头、花岗岩或泥土地面".into()),
            _ if p.policy == "water" => return Err("请选择有足够水深的已探索格".into()),
            _ => return Err("地形不合适，请重新选择绿色格".into()),
        }
        if p.policy != "water" {
            let fits = |n: usize| {
                self.headroom
                    .get(n)
                    .is_some_and(|code| *code >= b'0' + p.height)
            };
            if !fits(i) || p.wide && (!fits(i - 1) || !fits(i + 1)) {
                return Err(format!(
                    "该生物需要至少 {} 格宽、{} 格高的空间",
                    if p.wide { 3 } else { 1 },
                    p.height
                ));
            }
        }
        Ok(i)
    }
    // Moving actors never determine terrain validity.
    fn proximity(&self, points: &[PetCell]) -> Value {
        self.near_site(points, [0, 0, 0])
    }
    fn near_site(&self, points: &[PetCell], area: [usize; 3]) -> Value {
        let [radius, above, below] = area.map(|x| x as i64 + 1);
        let any_near = |b: PetCell| {
            points.iter().any(|p| {
                let dy = b.row as i64 - p.row as i64;
                (b.col as i64 - p.col as i64).abs() <= radius && (-above..=below).contains(&dy)
            })
        };
        json!({"gate": self.gate.is_some_and(any_near),
               "actors": self.nearby.iter().filter(|&&c| any_near(c)).count()})
    }
    fn restriction(&self, p: &catalog::Profile, n: usize) -> Option<String> {
        if let Some(why) = encounter::Encounter::of(p).and_then(|rule| self.asset_errors.get(&rule))
        {
            return Some(why.clone());
        }
        if let Some(problem) = p.reason(&self.definitions, n, self.name_scope.is_some()) {
            return Some(problem.into());
        }
        if let Some(r) = route(p) {
            let Some(live) = &self.active else {
                return Some("未读到当前世界的生物表，暂不开放专属生成。".into());
            };
            if let Some(id) = r.required() {
                if !live.allows(id) && !live.is_guest(id) {
                    return Some("当前世界停用了配套部件，无法放置完整生物。".into());
                }
            }
            match r {
                Route::Encounter(mode) => {
                    let Some(plan) = &self.plan else {
                        return Some("未核实场景和固定物件，请刷新生物目录。".into());
                    };
                    if let Some(why) = plan.reason(
                        p.id.as_str(),
                        mode,
                        &self.definitions,
                        live,
                        &self.occupants,
                    ) {
                        return Some(why);
                    }
                }
                Route::Burrow => {
                    if self.level < 6 {
                        return Some("游戏配置要求达到 6 级，当前等级不足或无法核实。".into());
                    }
                    if n >= 3 {
                        return Some("本局已有 3 只掘地虫，达到游戏配置上限。".into());
                    }
                    if !self.cave.contains(&b'+') {
                        return Some(
                            "本局暂时没有符合深度和距离要求的空地，请先探索更深的洞穴。".into(),
                        );
                    }
                }
                _ => (),
            }
            if r == Route::Boss && n > 0 {
                return Some("本局已有同种首领，为避免重复触发战斗和掉落，请先核对地图。".into());
            }
        }
        if let Some(t) = &self.active {
            if t.allows(&p.id) {
                return None;
            }
            if !t.is_guest(&p.id) {
                return Some("本局明确停用了该物种，不能按普通跨世界生物处理。".into());
            }
            if !self.definitions.contains(&p.id) {
                return Some("未在当前安装和本局资源中确认完整定义，无法跨世界生成。".into());
            }
            return None;
        }
        self.fauna.reason(p, n)
    }
    fn listed(&self, id: &str, count: usize) -> bool {
        self.active
            .as_ref()
            .map_or_else(|| self.fauna.includes(id) || count > 0, |t| t.allows(id))
    }
    fn guest(&self, species: Species) -> Option<Guest> {
        self.active.as_ref()?.guest(species)
    }
    fn check_kind(&self, species: Species) -> Result<usize, String> {
        let n = self.occupants.iter().filter(|r| r.matches(species)).count();
        match self.restriction(species.profile(), n) {
            Some(error) => Err(error),
            None => Ok(n),
        }
    }
}
fn survey(p: &mut LiveProcess, session: &PetSession) -> Result<Survey, String> {
    world(p, session)?;
    let base = p.base;
    let dims = crate::map_dimensions(p, base)?;
    let (_, root, w, h, world_w, world_h) = dims;
    let names = crate::map_edit::structure_names(p, root)?;
    let layers = crate::runtime_checks::read_layers(p, base, dims)?;
    let dwarves = crate::read_dwarves_from(p);
    let mut nearby = Vec::new();
    if dwarves.ok && dwarves.pid == Some(session.pid) {
        nearby.extend(
            crate::map_markers(
                &dwarves,
                session.pid,
                w as u32,
                h as u32,
                world_w / w as f32,
                world_h / h as f32,
            )
            .iter()
            .filter_map(|m| {
                Some(PetCell {
                    col: i32::try_from(m["col"].as_i64()?).ok()?,
                    row: i32::try_from(m["row"].as_i64()?).ok()?,
                })
            }),
        );
    }
    let gate = current_pet_spawn_point(p)
        .ok()
        .map(|(col, row, _)| PetCell { col, row });
    let (actors, _) = Game::new(p, base).scan_creatures_with_diagnostics()?;
    let (occupants, scene) = with_scene(p, &actors)?;
    nearby.extend(occupants.iter().filter(|a| a.alive).filter_map(|a| a.pos));
    let (encoded, _) = placement::preview(&layers, w, h);
    let mut terrain = encoded.into_bytes();
    let mut water = terrain.clone();
    let mut headroom = vec![b'0'; terrain.len()];
    let mut floor = vec![String::new(); terrain.len()];
    let stride = w as usize;
    let clear = |i: usize| {
        layers.explored.get(i) == Some(&1)
            && layers.front.get(i).is_some_and(|v| *v as u16 == u16::MAX)
    };
    let wet = |i: usize| clear(i) && layers.water.get(i).is_some_and(|v| matches!(*v, 143 | 159));
    for (i, code) in terrain.iter_mut().enumerate() {
        let (col, row) = ((i % stride) as i32, (i / stride) as i32);
        if clear(i) && layers.water[i] & 31 == 0 {
            let prior = if i >= stride {
                headroom[i - stride]
            } else {
                b'0'
            };
            headroom[i] = (prior + 1).min(b'6');
        }
        if *code == b'+' {
            water[i] = b'.';
        }
        if row <= 0 || col <= 0 || row >= h - 1 || col >= w - 1 {
            continue;
        }
        if wet(i)
            && [i + 1, i - 1, i + stride, i - stride]
                .iter()
                .copied()
                .any(wet)
        {
            water[i] = b'+';
        }
        if *code != b'+' && water[i] != b'+' {
            continue;
        }
        if water[i] == b'+' {
            floor[i] = "water".into();
            continue;
        }
        let idx = i + stride;
        let Some(name) = layers
            .front
            .get(idx)
            .and_then(|id| names.get(&(*id as u16)))
        else {
            *code = b'-';
            continue;
        };
        if !stable(name) || layers.water.get(idx).is_none_or(|v| v & 31 != 0) {
            *code = b'-';
            continue;
        }
        floor[i] = name.clone();
    }
    let image = p.image_path().map(std::path::PathBuf::from);
    let dir = image.as_ref().and_then(|p| p.parent());
    let mut sources = Vec::new();
    let mut definitions = catalog::verified_definitions(dir, &names, &mut sources);
    let asset_errors = encounter::issues(dir);
    let local_items = names.values().map(String::as_str).collect::<HashSet<_>>();
    for item in book() {
        if let Some(Route::Pet(house)) = route(item) {
            if !local_items.contains(house) {
                definitions.remove(&item.id);
            }
        }
    }
    // Runtime data is authoritative, including user worlds and mod merges.
    // The last matching save is only a fallback and can never issue a Guest.
    let active = LiveTable::read(p, base, root).ok();
    let level = habitat::cave_level(p);
    let cave = habitat::caves(&terrain, w, gate, level, &occupants);
    let plan = scene.and_then(|registered| {
        let sites = encounters::sites(p, dims).ok()?;
        encounter::Plan::new(&layers, &names, w, h, registered, sites, None)
    });
    let hint = active
        .as_ref()
        .map(|t| t.name.clone())
        .or_else(|| crate::play_record::saved_fauna_hint(p, dims, &layers));
    let fauna = fauna::World::read(dir, hint, &sources);
    let name_scope = creature_name_scope(p, root).ok();
    world(p, session)?;
    Ok(Survey {
        occupants,
        terrain,
        cave,
        plan,
        asset_errors,
        level,
        water,
        headroom,
        floor,
        w,
        h,
        gate,
        nearby,
        definitions,
        fauna,
        active,
        name_scope,
    })
}
fn describe(s: &Survey) -> Value {
    let counts = counts(&s.occupants);
    let current_sphinx = sphinx::listed(&s.occupants);
    let registry=book().iter().map(|p|{
        let count=counts.get(p.id.as_str()).copied().unwrap_or(0);
        let problem=s.restriction(p,count);
        let mode=route(p);
        let place=encounter::Encounter::of(p);
        let notice=match (place,&s.plan) {
            (Some(rule),Some(plan))=>Some(plan.notice(rule)),
            _=>mode.map(|r|r.note()),
        };
        let guest=problem.is_none()&&s.active.as_ref().is_some_and(|t|t.is_guest(&p.id));
        // A missing pack and an unsupported world require different guidance.
        let elsewhere=problem.is_some() && p.reason(&s.definitions,count,s.name_scope.is_some()).is_none();
        json!({
            "id":p.id,"name":p.display_name(),
            "kind":if p.id=="hero_werewolf"{"hero"}else{mode.map_or(p.kind.as_str(),|r|r.category(p))},"source":p.source,
            "habitat":match mode{Some(Route::Encounter(rule))=>rule.key(),Some(Route::Burrow)=>"cave",_=>""},
            "sphinx":if p.id=="scorpio_sphinx"{current_sphinx.as_ref()}else{None},
            "area":place.map(|r|r.area()),"site_hint":place.map(|r|r.hint()),
            "notice":notice,"single_only":p.single(),
            "mod":p.external,"listed":p.listed,"count":count,
            "reason":problem,"enabled":problem.is_none(),"water":p.policy=="water",
            "world_limited":elsewhere,"listed_here":s.listed(&p.id,count),"cross_world":guest,
            "height":p.height,"wide":p.wide,"direct":s.definitions.contains(&p.id),"policy":p.policy
        })
    }).collect();
    Value::Array(registry)
}
#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn get_ground_animal_map(pid: u32, world_session: String) -> Value {
    let result = (|| -> Result<Value, String> {
        let mut p = attach()?;
        let owner = session(&mut p, pid, &world_session)?;
        let info = survey(&mut p, &owner)?;
        let available = info.terrain.iter().filter(|c| **c == b'+').count();
        let helpers: Vec<_> = info
            .occupants
            .iter()
            .filter(|a| {
                a.identified()
                    && matches!(
                        a.species,
                        Some("imp_cargo" | "altar_shaman" | "altar_shaman_mods")
                    )
            })
            .filter_map(|a| {
                let c = a.pos?;
                Some(json!({"id":a.species,"serial":a.serial,"col":c.col,"row":c.row}))
            })
            .collect();
        let gate = info.gate.map(|p| json!({"col":p.col,"row":p.row}));
        let mut names = describe(&info);
        let hero_terrain = describe_heroes(&mut p, &owner, &info, &mut names);
        world(&mut p, &owner)?;
        let counts = counts(&info.occupants);
        let text = |v| String::from_utf8(v).map_err(|_| "地形预览未能生成");
        Ok(
            json!({"ok":true,"pid":pid,"world_session":world_session,"width":info.w,"height":info.h,
            "terrain":text(info.terrain)?,"hero_terrain":hero_terrain,
            "cave_terrain":text(info.cave)?,"sites":info.plan.map(|plan|plan.masks),"water_terrain":text(info.water)?,"headroom":text(info.headroom)?,
            "available":available,"counts":counts,"catalog":names,"gate":gate,"max_points":LIMIT,
            "fauna":info.fauna.key,"fauna_name":info.fauna.name,"live_fauna":info.active.is_some(),
            "helpers":helpers,"nearby":info.nearby.iter().map(|c|[c.col,c.row]).collect::<Vec<_>>()}),
        )
    })();
    result.unwrap_or_else(|error| json!({"ok":false,"error":error}))
}

pub(super) fn preflight(
    p: &mut LiveProcess,
    session: &PetSession,
    species: Species,
    cell: PetCell,
) -> Result<Baseline, String> {
    let info = survey(p, session)?;
    info.check_kind(species)?;
    let _ = info.validate(species, cell)?;
    let baseline = Baseline {
        name_scope: info.name_scope,
        guest: info.guest(species),
        species,
        cell,
        rows: info.occupants,
    };
    world(p, session)?;
    if !species.needs_site() {
        resolve_creature_position(p, Some(cell), species.wet())?;
    }
    Ok(baseline)
}
pub(super) fn confirm(
    p: &mut LiveProcess,
    session: &PetSession,
    baseline: Baseline,
    accepted: bool,
    object: u32,
    daytime: u32,
) -> Result<Value, SpawnFailure> {
    // A failed receipt says nothing about whether the game kept an actor.
    // Preserve this distinction and consume the point exactly once.
    if !accepted || !valid_pointer(object) {
        return Err(SpawnFailure::submitted(
            "游戏未返回可核对的生物。请先检查游戏和名单，勿重复提交。",
        ));
    }
    let mut reason = "未在活动名单中读到返回的生物";
    let mut matched = None;
    let mut tail_seen = None;
    let limit = Instant::now() + Duration::from_secs(2);
    while Instant::now() < limit {
        world(p, session).map_err(SpawnFailure::submitted)?;
        if let Ok(rows) = snapshot(p) {
            if let Some(row) = rows.iter().find(|r| r.is_returned(object)) {
                reason = if row.species.is_some_and(|s| s != baseline.species.id()) {
                    "返回的物种与所选生物不一致"
                } else if !row.matches(baseline.species) {
                    "未读到完整的物种、生命值或编号"
                } else if matched.is_none() && row.pos != Some(baseline.cell) {
                    "首次读到的生物位置与出生格不符"
                } else if matched.is_none() {
                    "无法确认生物编号是否为本次新增"
                } else {
                    "未能在后续游戏帧再次确认该生物"
                };
            }
            if let Some(serial) = baseline.new_serial(&rows, object, matched.map(|(_, id)| id)) {
                if baseline.species.profile().companion() {
                    let dims = crate::map_dimensions(p, p.base).map_err(SpawnFailure::submitted)?;
                    if current_pet_identity(p, object, dims.1).as_deref()
                        != Some(baseline.species.id())
                        || !active_pet_addresses(p)
                            .is_ok_and(|(active, _)| active.contains(&object))
                    {
                        reason = "尚未核对到正确的宠物身份和活动名单";
                        matched = None;
                        thread::sleep(Duration::from_millis(30));
                        continue;
                    }
                }
                reason = "尚未在不同游戏帧确认同一只生物，请检查游戏是否暂停";
                if let Some(clock) = pet_clock(p, daytime) {
                    let shield = baseline.species.id() == "ww_shield_beetle";
                    // Wait for the game's Start callback to create the companion.
                    // A detached tail is never submitted as a second spawn.
                    let tail = if shield {
                        baseline.tail_candidate(&rows)
                    } else {
                        None
                    };
                    let confirmed_tail = tail.filter(|v| {
                        Some(*v) == tail_seen && matched.is_some_and(|(old, _)| old != clock)
                    });
                    if matched.is_some_and(|(old, id)| old != clock && id == serial)
                        && (!shield
                            || confirmed_tail.is_some()
                            || Instant::now() + Duration::from_millis(650) >= limit)
                    {
                        world(p, session).map_err(SpawnFailure::submitted)?;
                        return Ok(
                            json!({"ok":true,"submitted":true,"state":"verified","generated":1,
                           "species":baseline.species.id(),"serial":serial,"nearby_tail":confirmed_tail,
                           "col":baseline.cell.col,"row":baseline.cell.row,
                           "before":baseline.count(),"after":rows.iter().filter(|r|r.matches(baseline.species)).count(),
                           "world_session":session.world_session,"pid":session.pid}),
                        );
                    }
                    if tail_seen != tail || matched.is_none() {
                        tail_seen = tail;
                        matched = Some((clock, serial));
                    }
                }
            }
        }
        thread::sleep(Duration::from_millis(30));
    }
    Err(SpawnFailure::submitted(format!(
        "{reason}。请核对游戏和名单，勿重复提交。"
    )))
}

// The ticket owns all points, species and the world. It is consumed before
// submitting each step. Only a verified receipt enables the following step.
#[derive(Clone)]
struct Choice {
    session: PetSession,
    support: Option<sphinx::Support>,
    guest: Option<Guest>,
    species: Species,
    points: Vec<PetCell>,
    issued: Instant,
    number: u64,
    earlier: Vec<u32>,
}
impl Choice {
    fn accept(
        &self,
        owner: &PetSession,
        kind: Species,
        index: usize,
        target: PetCell,
        number: u64,
    ) -> Result<(), String> {
        if &self.session != owner
            || kind != self.species
            || self.number != number
            || index != self.earlier.len()
            || self.points.get(index) != Some(&target)
            || self.issued.elapsed() >= Duration::from_secs(45)
        {
            return Err("物种、点位、顺序或世界已变化，或预检已过期，请重新核对".into());
        }
        Ok(())
    }
    fn advance(&mut self, receipt: &Value) -> Result<bool, SpawnFailure> {
        let error =
            || SpawnFailure::submitted("无法核实本次生成结果，已停止后续落点，请勿重复生成");
        let cell = self.points.get(self.earlier.len()).ok_or_else(error)?;
        let serial = receipt["serial"]
            .as_u64()
            .and_then(|v| u32::try_from(v).ok())
            .filter(|v| *v > 0 && *v < u32::MAX)
            .ok_or_else(error)?;
        if self.earlier.contains(&serial)
            || receipt["ok"] != true
            || receipt["state"] != "verified"
            || receipt["generated"] != 1
            || receipt["species"] != self.species.id()
            || receipt["col"] != cell.col
            || receipt["row"] != cell.row
            || receipt["pid"] != self.session.pid
            || receipt["world_session"] != self.session.world_session
        {
            return Err(error());
        }
        self.earlier.push(serial);
        self.issued = Instant::now();
        Ok(self.earlier.len() < self.points.len())
    }
}

// Previews share a single confirmation slot. Reviewing a different actor,
// placement or action invalidates even a previous batch in progress.
enum Ticket {
    Creature(Choice),
    Sphinx(sphinx::actions::Review),
    Hero {
        owner: PetSession,
        species: &'static str,
        target: PetCell,
        site: recruitment::Site,
        issued: Instant,
        number: u64,
    },
}
static CHOICE: Mutex<Option<Ticket>> = Mutex::new(None);
static NEXT: AtomicU64 = AtomicU64::new(1);

pub(crate) fn hero_title(id: &str) -> Option<&'static str> {
    hero_entry(id).map(|p| p.name.as_str())
}
pub(super) fn companion(id: &str) -> bool {
    entry(id).is_some_and(|p| p.companion())
}
fn hero_entry(id: &str) -> Option<&'static catalog::Profile> {
    entry(id).filter(|p| {
        p.ai == "worker"
            && p.kind == "resident"
            && p.source == "data/creatures_5.xml"
            && recruitment::HEROES.iter().any(|x| x.0 == id)
    })
}
fn describe_heroes(
    p: &mut LiveProcess,
    owner: &PetSession,
    scene: &Survey,
    catalog: &mut Value,
) -> Option<String> {
    let town = recruitment::Town::read(p, owner.pid, &owner.world_session, &scene.definitions);
    let locations = town.as_ref().map(|t| t.positions(p)).unwrap_or_default();
    for row in catalog.as_array_mut()? {
        let Some(profile) = row["id"].as_str().and_then(hero_entry) else {
            continue;
        };
        let mut hero = match &town {
            Ok(t) => t.describe(&profile.id),
            Err(problem) => json!({"type":"hero","state":"unavailable","message":problem}),
        };
        if let Some(v) = hero["resident_serial"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .and_then(|n| locations.get(&n))
        {
            hero["location"] = v.clone();
        }
        let available = hero["state"] == "ready";
        row["kind"] = json!("hero");
        row["enabled"] = json!(available);
        row["count"] = json!(if hero["state"] == "recruited" { 1 } else { 0 });
        row["world_limited"] = json!(false);
        row["listed_here"] = json!(true);
        row["reason"] = if available {
            Value::Null
        } else {
            hero["message"].clone()
        };
        row["single_only"] = json!(true);
        row["hero"] = hero;
    }
    town.ok().map(|t| t.mask(&scene.terrain))
}

fn review_hero(
    p: &mut LiveProcess,
    owner: &PetSession,
    scene: &Survey,
    profile: &'static catalog::Profile,
    target: PetCell,
) -> Result<recruitment::Site, String> {
    let _ = scene.validate_profile(profile, target)?;
    let town = recruitment::Town::read(p, owner.pid, &owner.world_session, &scene.definitions)?;
    town.review(p, &profile.id, target)
}

fn session(p: &mut LiveProcess, pid: u32, id: &str) -> Result<PetSession, String> {
    let owner = writable_pet_session(p)?;
    if owner.pid != pid
        || owner.world_session != id
        || !valid_world_session(id)
        || p.read_only_build() != Some(STEAM_27594712)
    {
        return Err("地图或游戏版本已变化，请重新读取当前世界".into());
    }
    Ok(owner)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn preview_ground_animal(
    species: String,
    target: PetCell,
    pid: u32,
    world_session: String,
    points: Option<Vec<PetCell>>,
) -> Value {
    prepare_animal(species, target, pid, world_session, points, None)
}

fn prepare_animal(
    species: String,
    target: PetCell,
    pid: u32,
    world_session: String,
    points: Option<Vec<PetCell>>,
    support: Option<sphinx::Target>,
) -> Value {
    let result = (|| -> Result<Value, String> {
        let _lock = PET_LOCK.try_lock().map_err(|_| "生物操作正在进行")?;
        let mut active = CHOICE.lock().map_err(|_| "选点状态不可用")?;
        *active = None;
        let points = points.unwrap_or_else(|| vec![target]);
        check_plan(&points)?;
        if points.first() != Some(&target) {
            return Err("首个落点与本次选点不一致".into());
        }
        if let Some(profile) = hero_entry(&species) {
            if points.len() != 1 {
                return Err("英雄每次只允许放置一座雕像".into());
            }
            let mut p = attach()?;
            let owner = session(&mut p, pid, &world_session)?;
            let scene = survey(&mut p, &owner)?;
            let site = review_hero(&mut p, &owner, &scene, profile, target)?;
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let response = json!({"ok":true,"species":species,"pid":pid,"world_session":world_session,
                "col":target.col,"row":target.row,"points":[[target.col,target.row]],
                "ticket":number,"before":0,"nearby":scene.proximity(&points),"cross_world":false,
                "mode":"statue","signature":site.signature(),"statue":site.statue_id()});
            *active = Some(Ticket::Hero {
                owner,
                species: &profile.id,
                target,
                site,
                issued: Instant::now(),
                number,
            });
            return Ok(response);
        }
        let species = Species::picker(&species)?;
        if species.profile().single() && points.len() != 1 {
            return Err("这类生物需要独立空间，请使用单只模式。".into());
        }
        let mut p = attach()?;
        let owner = session(&mut p, pid, &world_session)?;
        let scene = survey(&mut p, &owner)?;
        let before = scene.check_kind(species)?;
        let support = support
            .map(|boss| sphinx::Support::review(&mut p, &owner, boss, species, &points))
            .transpose()?;
        let mut floors = Vec::new();
        for (i, &c) in points.iter().enumerate() {
            let j = scene
                .validate(species, c)
                .map_err(|why| format!("第 {} 点 ({}, {}) · {why}", i + 1, c.col, c.row))?;
            floors.push(&scene.floor[j]);
        }
        // Build exactly the same typed name and coordinates as the final
        // call, without running the game operation during a preview.
        for c in &points {
            dispatch::creature_argument(species, c.col, c.row, scene.name_scope)?;
        }
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let coordinates: Vec<_> = points.iter().map(|p| [p.col, p.row]).collect();
        let proximity = scene.near_site(
            &points,
            species.encounter().map(|m| m.area()).unwrap_or_default(),
        );
        let guest = scene.guest(species);
        let caution = species
            .encounter()
            .and_then(|rule| scene.plan.as_ref().map(|plan| plan.notice(rule)));
        *active = Some(Ticket::Creature(Choice {
            session: owner,
            support,
            guest,
            species,
            points,
            issued: Instant::now(),
            number,
            earlier: vec![],
        }));
        Ok(
            json!({"ok":true,"species":species.id(),"col":target.col,"row":target.row,"points":coordinates,"before":before,
            "floor":floors[0],"caution":caution,"ticket":number,"nearby":proximity,"cross_world":guest.is_some()}),
        )
    })();
    result.unwrap_or_else(|e| json!({"ok":false,"submitted":false,"error":e}))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn spawn_ground_animal(
    species: String,
    target: PetCell,
    pid: u32,
    world_session: String,
    ticket: u64,
    index: Option<usize>,
) -> Value {
    let result = (|| -> Result<Value, SpawnFailure> {
        let _lock = PET_LOCK.try_lock().map_err(|_| "生物操作正在进行")?;
        let selected = CHOICE
            .lock()
            .map_err(|_| "选点状态不可用")?
            .take()
            .ok_or("请重新核对落点")?;
        let mut selected = match selected {
            Ticket::Hero {
                owner,
                species: id,
                target: expected,
                site,
                issued,
                number,
            } => {
                if species != id
                    || ticket != number
                    || index.unwrap_or(0) != 0
                    || target != expected
                    || issued.elapsed() >= Duration::from_secs(45)
                    || pid != owner.pid
                    || owner.world_session != world_session
                {
                    return Err("英雄、落点或世界已变化，或确认超时，请重新核对".into());
                }
                let mut p = attach()?;
                if session(&mut p, pid, &world_session)? != owner {
                    return Err("游戏世界已变化，请重新核对".into());
                }
                let scene = survey(&mut p, &owner)?;
                scene.validate_profile(hero_entry(id).ok_or("缺少有效的英雄定义")?, target)?;
                let town =
                    recruitment::Town::read(&mut p, pid, &world_session, &scene.definitions)?;
                return Ok(town.commit(&mut p, &site)?);
            }
            Ticket::Creature(plan) => plan,
            Ticket::Sphinx(_) => return Err("本次确认是本体动作，请重新核对落点".into()),
        };
        let species = Species::picker(&species)?;
        let mut p = attach()?;
        let owner = session(&mut p, pid, &world_session)?;
        selected.accept(&owner, species, index.unwrap_or(0), target, ticket)?;
        if let Some(guard) = &selected.support {
            guard.verify(&mut p, &owner, species, target)?;
        }
        let mut receipt = spawn_selected_current(
            &mut p,
            Subject::Animal(species, selected.guest),
            Some(&owner),
            Some(target),
            None,
        )?;
        let more = selected.advance(&receipt)?;
        receipt["completed"] = json!(selected.earlier.len());
        receipt["total"] = json!(selected.points.len());
        if more {
            *CHOICE
                .lock()
                .map_err(|_| SpawnFailure::submitted("已生成一只，后续点位未提交"))? =
                Some(Ticket::Creature(selected));
        }
        Ok(receipt)
    })();
    result.unwrap_or_else(spawn_failure_json)
}

#[cfg(test)]
pub(super) fn test_species() -> Vec<Species> {
    book()
        .iter()
        .filter_map(|p| Species::picker(&p.id).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor(obj: u32, id: u32) -> Observation {
        Observation {
            object: obj,
            serial: Some(id),
            species: Some("sheep"),
            pos: Some(PetCell { col: 10, row: 7 }),
            alive: true,
            mob: None,
        }
    }
    fn scene() -> Baseline {
        let mut old = actor(1, 10);
        old.pos = Some(PetCell { col: 5, row: 12 });
        Baseline {
            name_scope: None,
            guest: None,
            species: Species::parse("sheep").unwrap(),
            cell: PetCell { col: 10, row: 7 },
            rows: vec![old],
        }
    }

    #[test]
    fn scene_receipt_cannot_be_a_neighbour_recycled_serial_or_ordinary_actor() {
        for key in [
            "kraken",
            "scorpio_sphinx",
            "tentacles_weak",
            "ww_boss",
            "tentacles_strong",
        ] {
            let mut before = scene();
            before.species = Species::picker(key).unwrap();
            let mut added = actor(77, 500);
            added.species = Some(key);
            let check = |a: &Observation| before.new_serial(std::slice::from_ref(a), 77, None);
            assert_eq!(check(&added), None);
            added.mob = Some((77, 100.));
            assert_eq!(check(&added), Some(500));
            added.pos = Some(PetCell { col: 11, row: 7 });
            assert_eq!(check(&added), None);
            assert_eq!(
                before.new_serial(std::slice::from_ref(&added), 77, Some(500)),
                Some(500)
            );
            added.pos = Some(before.cell);
            assert_eq!(
                before.new_serial(&[added.clone(), added.clone()], 77, None),
                None
            );
            added.serial = Some(10);
            assert_eq!(check(&added), None);
            added.serial = Some(501);
            added.species = Some("sheep");
            assert_eq!(check(&added), None);
        }
    }

    #[test]
    fn pets_and_other_targets_cannot_cross() {
        for id in ["sheep", "yak", "chicken"] {
            assert!(normalize_pet_type(id).is_err());
            assert_eq!(Species::parse(id).unwrap().id(), id);
        }
        for id in [
            "worker",
            "sheep_house",
            "catowl_pet",
            "kraken",
            "sheep\0",
            "SHEEP",
            "",
        ] {
            assert!(Species::parse(id).is_err());
        }
    }
    #[test]
    fn common_ai_requires_the_exact_new_individual() {
        for id in ["ww_lizard_worker", "dwarf_fortress_bow"] {
            let mut b = scene();
            b.species = Species::parse(id).unwrap();
            let a = Observation {
                species: Some(id),
                mob: Some((4, 50.)),
                ..actor(2, 11)
            };
            assert_eq!(b.new_serial(std::slice::from_ref(&a), 2, None), Some(11));
            assert_eq!(
                b.new_serial(std::slice::from_ref(&a), 4, Some(11)),
                Some(11)
            );
            assert_eq!(b.new_serial(std::slice::from_ref(&a), 3, None), None);
            assert_eq!(b.new_serial(&[a.clone(), actor(4, 12)], 4, None), None);
            assert_eq!(
                b.new_serial(
                    &[Observation {
                        species: Some("dwarf_fortress"),
                        ..a.clone()
                    }],
                    4,
                    None
                ),
                None
            );
            b.rows.push(a.clone());
            assert_eq!(b.new_serial(&[a], 4, None), None);
        }
    }

    #[test]
    fn exact_animal_and_target_are_required() {
        let b = scene();
        let new = actor(2, 11);
        assert_eq!(b.new_serial(&[new.clone()], 2, None), Some(11));
        for invalid in [
            actor(1, 11),
            actor(2, 10),
            actor(2, 0),
            actor(2, u32::MAX),
            Observation {
                alive: false,
                ..new.clone()
            },
            Observation {
                species: Some("lama"),
                ..new.clone()
            },
            Observation {
                species: None,
                ..new.clone()
            },
            Observation {
                pos: None,
                ..new.clone()
            },
        ] {
            assert_eq!(b.new_serial(&[invalid], 2, None), None);
        }
        let mut moved = new.clone();
        moved.pos = Some(PetCell { col: 11, row: 7 });
        assert_eq!(b.new_serial(&[moved.clone()], 2, None), None);
        assert_eq!(b.new_serial(&[moved.clone()], 2, Some(11)), Some(11));
        assert_eq!(b.new_serial(&[moved], 2, Some(55)), None);
        assert_eq!(b.new_serial(&[new.clone(), actor(3, 11)], 2, None), None);
        assert_eq!(b.new_serial(&[new.clone(), actor(2, 12)], 2, None), None);
        assert_eq!(b.new_serial(&[new], 4, None), None);
    }
    #[test]
    fn occupants_and_ground_are_checked_separately() {
        let mut b = scene();
        b.rows.push(actor(2, 11));
        let same_cell = [actor(2, 11), actor(3, 12)];
        assert_eq!(b.new_serial(&same_cell, 2, None), None);
        assert_eq!(b.new_serial(&same_cell, 3, None), Some(12));
        for n in ["dirt", "stone", "granite", "dirt3_coal"] {
            assert!(stable(n));
        }
        for n in [
            "dirt_stalactite",
            "dirt_stalagmite",
            "sand",
            "sea",
            "lava",
            "chair",
            "",
        ] {
            assert!(!stable(n));
        }
    }

    #[test]
    fn same_cell_at_gate_and_actors_is_advisory_only() {
        let p = PetCell { col: 2, row: 2 };
        let q = PetCell { col: 3, row: 2 };
        let mut map = Survey {
            occupants: vec![],
            terrain: vec![b'+'; 25],
            cave: vec![],
            plan: None,
            asset_errors: BTreeMap::new(),
            level: 12,
            water: vec![b'+'; 25],
            headroom: vec![b'6'; 25],
            floor: vec!["stone".into(); 25],
            w: 5,
            h: 5,
            gate: Some(p),
            nearby: vec![q, p],
            definitions: HashSet::new(),
            fauna: fauna::World::default(),
            active: None,
            name_scope: None,
        };
        let sheep = Species::parse("sheep").unwrap();
        assert!(check_plan(&[p, q, p]).is_ok());
        assert!(check_plan(&[p; 16]).is_ok());
        assert!(check_plan(&[p; 17]).is_err());
        assert!(check_plan(&[]).is_err());
        assert_eq!(map.proximity(&[p, p]), json!({"gate":true,"actors":2}));
        let far = [PetCell { col: 7, row: 4 }];
        assert_eq!(
            map.near_site(&far, [4, 3, 3]),
            json!({"gate":true,"actors":2})
        );
        assert_eq!(map.proximity(&far), json!({"gate":false,"actors":0}));
        assert!(map.validate(sheep, p).is_ok());
        assert!(map.validate(sheep, q).is_ok());
        assert!(map.validate(Species::parse("fish_red").unwrap(), p).is_ok());
        map.terrain[12] = b'#';
        assert!(map.validate(sheep, p).is_err());
        assert!(map
            .validate(
                sheep,
                PetCell {
                    col: i32::MAX,
                    row: 2
                }
            )
            .is_err());
    }

    #[test]
    fn ticket_rejects_changed_world_type_point_and_sequence() {
        let s = PetSession {
            pid: 3,
            base: 5,
            world_session: "d".repeat(64),
        };
        let mut other = s.clone();
        other.world_session = "a".repeat(64);
        let z = Species::parse("zombie").unwrap();
        let a = PetCell { col: 6, row: 12 };
        let b = PetCell { col: 11, row: 8 };
        let mut request = Choice {
            session: s.clone(),
            support: None,
            guest: None,
            species: z,
            points: vec![a, a],
            issued: Instant::now(),
            number: 77,
            earlier: vec![],
        };
        assert!(request.accept(&s, z, 0, a, 77).is_ok());
        assert!(request.accept(&other, z, 0, a, 77).is_err());
        assert!(request.accept(&s, z, 0, b, 77).is_err());
        assert!(request
            .accept(&s, Species::parse("zombie_boss").unwrap(), 0, a, 77)
            .is_err());
        assert!(request.accept(&s, z, 1, b, 77).is_err());
        assert!(request.accept(&s, z, 0, a, 78).is_err());
        let mut receipt = json!({"ok":true,"state":"verified","generated":1,"species":"zombie","pid":s.pid,"world_session":s.world_session,
            "serial":501,"col":a.col,"row":a.row});
        assert_eq!(request.advance(&receipt), Ok(true));
        assert!(request.accept(&s, z, 0, a, 77).is_err());
        assert!(request.accept(&s, z, 1, b, 77).is_err());
        assert!(request.accept(&s, z, 1, a, 77).is_ok());
        assert!(request.advance(&receipt).is_err());
        receipt["serial"] = json!(502);
        receipt["state"] = json!("unknown");
        assert!(request.advance(&receipt).is_err());
        receipt["state"] = json!("verified");
        assert_eq!(request.advance(&receipt), Ok(false));
        assert!(request.accept(&s, z, 1, b, 77).is_err());
        assert!(request.advance(&receipt).is_err());
    }

    #[test]
    #[ignore = "read-only scene, real site checks and preview tickets only; never submit"]
    fn current_encounters_preview_only() {
        let mut p = attach().unwrap();
        let session = read_pet_session(&mut p).unwrap();
        let view = survey(&mut p, &session).unwrap();
        let plan = view.plan.as_ref().unwrap();
        let mut checked = vec![];
        for profile in book() {
            let Some(mode) = encounter::Encounter::of(profile) else {
                continue;
            };
            let species = Species::picker(&profile.id).unwrap();
            let id = species.id();
            if let Err(why) = view.check_kind(species) {
                checked.push(json!({"id":id,"blocked":why}));
                continue;
            }
            let mask = plan.masks[mode.key()].as_bytes();
            let pick = |ok: bool| {
                mask.iter()
                    .enumerate()
                    .filter(|(_, c)| (**c == b'+') == ok)
                    .map(|(i, _)| PetCell {
                        col: (i % view.w as usize) as i32,
                        row: (i / view.w as usize) as i32,
                    })
                    .min_by_key(|c| c.col.abs_diff(view.w * 2 / 3) + c.row.abs_diff(view.h / 4))
                    .unwrap()
            };
            let a = pick(true);
            let b = pick(false);
            let guest = view.guest(species);
            assert_eq!(
                verify_site(&mut p, species, guest, Some(a)).unwrap(),
                (a.col, a.row, mode.key())
            );
            assert!(verify_site(&mut p, species, guest, Some(b)).is_err());
            if guest.is_some() {
                assert!(verify_site(&mut p, species, None, Some(a)).is_err())
            }
            let preview = |cell, points| {
                preview_ground_animal(
                    id.to_owned(),
                    cell,
                    session.pid,
                    session.world_session.clone(),
                    points,
                )
            };
            let v = preview(a, None);
            assert_eq!(v["ok"], true, "{id}: {:?}", v["error"]);
            assert_eq!(v["species"], id);
            assert_eq!(v["points"], json!([[a.col, a.row]]));
            assert_eq!(v["cross_world"], guest.is_some());
            assert!(v["caution"].as_str().is_some_and(|s| !s.is_empty()));
            assert_eq!(preview(a, Some(vec![a, a]))["ok"], false);
            assert_eq!(preview(b, None)["ok"], false);
            assert!(CHOICE.lock().unwrap().is_none());
            checked.push(
                json!({"id":id,"col":a.col,"row":a.row,"cross":guest.is_some(),
                "available":mask.iter().filter(|&&c|c==b'+').count(),"caution":v["caution"]}),
            );
        }
        assert_eq!(checked.len(), 14);
        world(&mut p, &session).unwrap();
        eprintln!("SITE_CHECKS {}", json!({"submitted":0,"rows":checked}));
    }

    #[test]
    #[ignore = "Read-only runtime placement evidence. Never calls generation."]
    fn placement_evidence_read_only() {
        let mut p = attach().unwrap();
        let s = read_pet_session(&mut p).unwrap();
        let a = get_ground_animal_map(s.pid, s.world_session.clone());
        assert_eq!(a["ok"], true, "{}", a["error"]);
        let base = p.base;
        let (_, root, ..) = crate::map_dimensions(&mut p, base).unwrap();
        let names = crate::map_edit::structure_names(&p, root).unwrap();
        let mut report = a.clone();
        report.as_object_mut().unwrap().remove("pid");
        report.as_object_mut().unwrap().remove("world_session");
        report["blocks"] = json!(names.values().collect::<Vec<_>>());
        let terrain = a["terrain"].as_str().unwrap().as_bytes();
        let width = a["width"].as_u64().unwrap() as usize;
        let gate = a["gate"].as_object().map(|m| PetCell {
            col: m["col"].as_i64().unwrap() as i32,
            row: m["row"].as_i64().unwrap() as i32,
        });
        let ground = terrain
            .iter()
            .enumerate()
            .filter(|(_, b)| **b == b'+')
            .map(|(i, _)| PetCell {
                col: (i % width) as i32,
                row: (i / width) as i32,
            })
            .collect::<Vec<_>>();
        let mut checks = vec![];
        let occupied = a["nearby"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|c| {
                Some(PetCell {
                    col: c[0].as_i64()? as i32,
                    row: c[1].as_i64()? as i32,
                })
            })
            .find(|c| ground.contains(c));
        for cell in [
            gate.and_then(|g| {
                ground
                    .iter()
                    .min_by_key(|c| c.col.abs_diff(g.col) + c.row.abs_diff(g.row))
                    .copied()
            }),
            occupied,
        ]
        .into_iter()
        .flatten()
        {
            let test = preview_ground_animal(
                "sheep".into(),
                cell,
                s.pid,
                s.world_session.clone(),
                Some(vec![cell; 16]),
            );
            assert_eq!(test["ok"], true, "{test}");
            assert_eq!(test["points"].as_array().unwrap().len(), 16);
            checks.push(test);
        }
        report["checks"] = json!(checks);
        *CHOICE.lock().unwrap() = None;
        eprintln!("SCENE_ONLY {}", report);
        assert_eq!(
            read_pet_session(&mut p).unwrap().world_session,
            s.world_session
        );
    }

    #[test]
    #[ignore = "Read-only current world classification and roster. No submit."]
    fn current_fauna_read_only() {
        let mut p = attach().unwrap();
        let session = read_pet_session(&mut p).unwrap();
        let view = survey(&mut p, &session).unwrap();
        let rows = describe(&view);
        let rows = rows.as_array().unwrap();
        assert_eq!(rows.len(), book().len());
        for row in rows {
            if let Ok(species) = Species::picker(row["id"].as_str().unwrap()) {
                assert_eq!(row["enabled"], view.check_kind(species).is_ok());
            } else {
                assert_eq!(row["enabled"], false);
            }
        }
        let subset = |v: &&Value| {
            matches!(
                v["id"].as_str(),
                Some(
                    "ww_lizard_worker"
                        | "dwarf_fortress_bow"
                        | "dwarf_peasant"
                        | "hero_werewolf"
                        | "skeleton_builder"
                )
            )
        };
        let focus = rows.iter().filter(subset).cloned().collect::<Vec<_>>();
        let known = rows
            .iter()
            .filter(|v| v["enabled"] == true && v["listed_here"] == true)
            .count();
        let other = rows.iter().filter(|v| v["world_limited"] == true).count();
        let ready = rows.iter().filter(|v| v["enabled"] == true).count();
        eprintln!(
            "FAUNA_ONLY {}",
            json!({"world":view.fauna.name,"key":view.fauna.key,"total":rows.len(),"enabled":ready,"listed":known,"other":other,"example":focus,"submitted":0})
        );
        world(&mut p, &session).unwrap();
    }

    #[test]
    #[ignore = "Read-only map, availability and preview of disjoint groups, never submits"]
    fn ground_catalog_read_only() {
        let mut p = attach().unwrap();
        let s = read_pet_session(&mut p).unwrap();
        let a = get_ground_animal_map(s.pid, s.world_session.clone());
        assert_eq!(a["ok"], true, "{}", a["error"]);
        let cat = a["catalog"].as_array().unwrap();
        assert_eq!(cat.len(), 320);
        let current = cat
            .iter()
            .filter(|x| x["enabled"] == true)
            .collect::<Vec<_>>();
        let by_kind = |key: &str| current.iter().filter(|v| v["kind"] == key).count();
        eprintln!(
            "catalog={} available={} monsters={} animals={} water={}",
            cat.len(),
            current.len(),
            by_kind("monster"),
            by_kind("animal"),
            by_kind("water")
        );
        eprintln!(
            "enabled: {}",
            current
                .iter()
                .filter_map(|v| v["id"].as_str())
                .collect::<Vec<_>>()
                .join(",")
        );
        let width = a["width"].as_u64().unwrap() as usize;
        for (key, layer) in [
            ("sheep", "terrain"),
            ("zombie", "terrain"),
            ("skeleton_archer", "terrain"),
            ("beholder", "terrain"),
            ("fish_red", "water_terrain"),
        ] {
            if !current.iter().any(|v| v["id"] == key) && key == "fish_red" {
                continue;
            }
            let points = a[layer]
                .as_str()
                .unwrap()
                .bytes()
                .enumerate()
                .filter(|(_, c)| *c == b'+')
                .take(3)
                .map(|(i, _)| PetCell {
                    col: (i % width) as i32,
                    row: (i / width) as i32,
                })
                .collect::<Vec<_>>();
            assert!(!points.is_empty());
            let check = preview_ground_animal(
                key.into(),
                points[0],
                s.pid,
                s.world_session.clone(),
                Some(points),
            );
            eprintln!("preview {key} {check}");
            assert_eq!(check["ok"], true, "{check}");
        }
        *CHOICE.lock().unwrap() = None;
    }
}

#[cfg(test)]
mod associated_tests {
    use super::*;
    #[test]
    fn carrier_requires_its_own_original_movement_and_art() {
        let def = r#"<creature name="imp_cargo"><params><ai value="imp"/><cargo_speed value="60"/><empty_speed value="80"/>
           <height value="30"/><width value="30"/><path_code value="777"/></params>
           <animations><state name="idle" ani="imp_cargo\fly_empty"/><state name="move" ani="imp_cargo\fly_carry"/>
           <state name="action" ani="imp_cargo\take"/></animations></creature>"#;
        let verify = |text: &str| {
            let x = roxmltree::Document::parse(text).unwrap();
            Route::Carrier.verify(x.root_element(), false)
        };
        assert!(verify(def));
        assert!(!verify(&def.replace("imp_cargo", "imp")));
        assert!(!verify(&def.replace("777", "666")));
        assert!(!verify(&def.replace("idle", "other")));
    }
    #[test]
    fn never_count_old_or_ambiguous_tail_as_new() {
        let c = PetCell { col: 8, row: 12 };
        let tail = |id| Observation {
            object: id + 100,
            serial: Some(id),
            species: Some("ww_shield_beetle_tail"),
            pos: Some(c),
            alive: true,
            mob: None,
        };
        let b = Baseline {
            species: Species::picker("ww_shield_beetle").unwrap(),
            rows: vec![tail(1)],
            cell: c,
            name_scope: None,
            guest: None,
        };
        assert_eq!(b.tail_candidate(&[tail(1)]), None);
        assert_eq!(b.tail_candidate(&[tail(1), tail(2)]), Some(2));
        assert_eq!(b.tail_candidate(&[tail(2), tail(3)]), None);
        let mut far = tail(9);
        far.pos = Some(PetCell { col: 80, row: 12 });
        assert_eq!(b.tail_candidate(&[far]), None);
    }

    #[test]
    #[ignore = "single-player read-only placement review; does not submit"]
    fn linked_placement_previews_only() {
        let mut p = attach().unwrap();
        let owner = read_pet_session(&mut p).unwrap();
        let info = survey(&mut p, &owner).unwrap();
        let rows = describe(&info);
        println!(
            "SHAMAN_ONLY {:?}",
            info.occupants
                .iter()
                .filter(|o| matches!(o.species, Some("altar_shaman" | "altar_shaman_mods")))
                .map(|o| (o.species, o.serial, o.pos))
                .collect::<Vec<_>>()
        );
        for name in [
            "imp_cargo",
            "ww_shield_beetle",
            "altar_shaman",
            "altar_shaman_mods",
        ] {
            let item = rows
                .as_array()
                .unwrap()
                .iter()
                .find(|v| v["id"] == name)
                .unwrap();
            if item["enabled"] != true {
                println!("{} blocked {}", name, item["reason"]);
                continue;
            }
            let kind = Species::picker(name).unwrap();
            let candidate = (0..info.terrain.len())
                .map(|i| PetCell {
                    col: i as i32 % info.w,
                    row: i as i32 / info.w,
                })
                .filter(|&c| info.validate(kind, c).is_ok())
                .min_by_key(|c| c.col.abs_diff(150) + c.row.abs_diff(30))
                .unwrap();
            let v = preview_ground_animal(
                name.to_owned(),
                candidate,
                owner.pid,
                owner.world_session.clone(),
                None,
            );
            println!(
                "PREVIEW {} ({},{}) {} {}",
                name, candidate.col, candidate.row, v["ok"], v["error"]
            );
            assert_eq!(v["ok"], true);
            assert_eq!(v["species"], name);
            assert_eq!(v["points"].as_array().unwrap().len(), 1);
        }
    }
}
