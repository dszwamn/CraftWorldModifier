//! Shared editor for the resident inspector and a freshly registered arrival.
use crate::dwarf_spawn::SkillChoice;
#[cfg(test)]
mod checks;
pub(crate) mod native;
use ctw_game::{
    skill_slots::{self, Choice, Example, Snapshot, MAX_SLOTS},
    Game, PersonalSkill,
};
use ctw_memory::{LiveProcess, STEAM_27594712};
use serde_json::{json, Value};
use std::sync::Mutex;
type Result<T> = std::result::Result<T, String>;
type Nodes = Vec<(&'static str, u32)>;

pub fn catalog() -> Vec<Value> {
    ctw_game::PERSONAL_SKILL_TITLES
        .iter()
        .map(|(id, name)| json!({"id":id,"name":name}))
        .collect()
}

pub fn canonical(input: &[SkillChoice]) -> Result<Vec<Choice>> {
    skill_slots::choices(input.iter().map(|v| (v.id.as_str(), v.value)))
}

pub(crate) fn rows(skills: &[PersonalSkill]) -> Vec<Value> {
    skills.iter().map(|s| json!({"id":s.id,"title":s.title,"value":s.value,"record":format!("0x{:X}",s.record)})).collect()
}

// Clearing the last skill in a world must not destroy the only reference
// to its definitions. A cached table is valid only for this exact world and
// only after verifying all fourteen definitions again.
#[derive(Clone)]
struct Definitions {
    pid: u32,
    world: String,
    nodes: Nodes,
    example: Option<Example>,
}
static DEFINITIONS: Mutex<Option<Definitions>> = Mutex::new(None);
fn definitions(
    game: &mut Game<'_, LiveProcess>,
    world: &str,
    old: &Snapshot,
) -> Result<Definitions> {
    let pid = game.mem.pid;
    let mut saved = DEFINITIONS.lock().map_err(|_| "技能目录暂不可用")?;
    let mut entry = if let Some(last) = saved.as_ref().filter(|last| {
        last.pid == pid
            && last.world == world
            && last
                .nodes
                .iter()
                .all(|(id, a)| crate::psk_node_id(game, *a).as_deref() == Some(*id))
    }) {
        last.clone()
    } else {
        Definitions {
            pid,
            world: world.to_string(),
            nodes: native::catalog_from_game(game).or_else(|_| crate::psk_resolve_nodes(game))?,
            example: None,
        }
    };
    if let Some(example) = old.example() {
        entry.example = Some(example);
    }
    if entry.example.is_none() {
        for d in game.read_dwarves(None)? {
            if let Some(example) = game
                .personal_slots(d.address)
                .ok()
                .and_then(|x| x.example())
            {
                entry.example = Some(example);
                break;
            }
        }
    }
    *saved = Some(entry.clone());
    Ok(entry)
}

fn revision(p: &LiveProcess, worker: u32, old: &Snapshot) -> Result<String> {
    let mut key = old.revision_bytes();
    key.extend(crate::dwarf_spawn::worker_serial(p, worker)?.to_le_bytes());
    Ok(crate::save_snapshots::digest(&key))
}

pub fn details(game: &mut Game<'_, LiveProcess>, worker: u32) -> Result<Value> {
    if game.mem.read_only_build() != Some(STEAM_27594712) {
        return Ok(
            json!({"ok":true,"skills":rows(&game.read_personal_skills(worker)?),"slot_edit":false,
            "slot_error":"当前版本仅支持逐项编辑技能值"}),
        );
    }
    match game
        .personal_slots(worker)
        .and_then(|s| Ok((revision(game.mem, worker, &s)?, s)))
    {
        Ok((version, s)) => {
            let support = native::support(game.mem);
            Ok(json!({
                "ok":true, "skills":rows(&s.skills), "catalog":catalog(), "slot_edit":true, "slot_revision":version,
                "slot_capacity":s.capacity(), "max_skills":MAX_SLOTS,
                "slot_limit":if support.is_ok(){MAX_SLOTS}else{s.capacity()},
                "growth_mode":if support.is_ok(){"native"}else{"existing"},
                "growth_note":support.err().unwrap_or_default(),
            }))
        }
        Err(reason) => Ok(
            json!({"ok":true,"skills":rows(&game.read_personal_skills(worker)?),"slot_edit":false,"slot_error":reason}),
        ),
    }
}

pub fn spawn_options(p: &mut LiveProcess, options: &mut Value) {
    let support = native::support(p);
    options["spawn_skills_enabled"] = json!(true);
    options["spawn_skill_limit"] = json!(if support.is_ok() { MAX_SLOTS } else { 1 });
    options["growth_mode"] = json!(if support.is_ok() {
        "native"
    } else {
        "existing"
    });
    options["growth_note"] = json!(support.err().unwrap_or_default());
}
pub fn preflight(p: &mut LiveProcess, wanted: &[Choice]) -> Result<()> {
    if wanted.len() > 1 {
        native::support(p)
            .and_then(|_| crate::pets::check_item_update(p))
            .map_err(|e| format!("{e}。未生成居民。"))?;
    }
    Ok(())
}

type Queue<'a> = std::sync::MutexGuard<'a, ()>;
struct Target<'a> {
    worker: u32,
    serial: u32,
    world: &'a str,
    roster: &'a str,
}
impl Target<'_> {
    fn roster(&self, p: &mut LiveProcess) -> Result<Vec<u32>> {
        if crate::world_session::source(p).as_deref() != Some(self.world) {
            return Err("游戏世界已切换，请刷新居民".into());
        }
        let base = p.base;
        let image = p.image_path();
        let list = Game::new(p, base).read_dwarf_roster(image.as_deref())?;
        if list.skipped() != 0
            || !list.rows.iter().any(|w| w.address == self.worker)
            || crate::vital_session::roster_key(self.world, &list.rows).as_deref()
                != Some(self.roster)
            || crate::dwarf_spawn::worker_serial(p, self.worker)? != self.serial
        {
            return Err("居民名单或所选身份已变化，未继续修改".into());
        }
        Ok(list.rows.into_iter().map(|w| w.address).collect())
    }
}

struct Outcome {
    now: Snapshot,
    expanded: bool,
    cleanup: Option<String>,
}

fn apply(
    p: &mut LiveProcess,
    target: &Target<'_>,
    old: &Snapshot,
    wanted: &[Choice],
    queue: &Queue<'_>,
) -> Result<Outcome> {
    let base = p.base;
    let defs = definitions(&mut Game::new(p, base), target.world, old)?;
    // Only growth needs the game update queue. Never wait for a frame
    // while holding the simulation pause used for the final comparison.
    if wanted.len() > old.capacity() || (!wanted.is_empty() && defs.example.is_none()) {
        return native::save(p, target, old, wanted, &defs.nodes, queue);
    }
    let _pause = p.suspend().map_err(|e| e.to_string())?;
    target.roster(p)?;
    let now = Game::new(p, base).save_personal_slots(
        old,
        wanted,
        &defs.nodes,
        defs.example.as_ref(),
        None,
    )?;
    Ok(Outcome {
        now,
        expanded: false,
        cleanup: None,
    })
}

pub fn arrival(
    p: &mut LiveProcess,
    worker: u32,
    serial: u32,
    world: &str,
    roster: &str,
    wanted: &[Choice],
    queue: &Queue<'_>,
) -> Result<(Option<Snapshot>, Option<String>)> {
    if wanted.is_empty() {
        return Ok((None, None));
    }
    let target = Target {
        worker,
        serial,
        world,
        roster,
    };
    target.roster(p)?;
    let base = p.base;
    let old = Game::new(p, base).personal_slots(worker)?;
    let result = apply(p, &target, &old, wanted, queue)?;
    Ok((Some(result.now), result.cleanup))
}

pub fn save(
    p: &mut LiveProcess,
    worker: u32,
    world: &str,
    roster: &str,
    expected: &[Choice],
    wanted: &[Choice],
    version: &str,
) -> Result<Value> {
    let queue = crate::NATIVE_QUEUE_LOCK
        .try_lock()
        .map_err(|_| "游戏正在提交另一项操作，请稍后再试")?;
    let target = Target {
        worker,
        world,
        roster,
        serial: crate::dwarf_spawn::worker_serial(p, worker)?,
    };
    target.roster(p)?;
    let base = p.base;
    let before = Game::new(p, base).personal_slots(worker)?;
    if !before.matches(expected) || revision(p, worker, &before)? != version {
        return Err("个人技能或居民身份已变化，未覆盖当前进度".into());
    }
    let Outcome {
        now,
        expanded,
        cleanup,
    } = apply(p, &target, &before, wanted, &queue)?;
    let mut reply = json!({"ok":true,"readback_ok":true,"address":format!("0x{worker:X}"),
        "serial":target.serial,
        "changed":before!=now,"expanded":expanded,"slot_capacity":now.capacity(),
        "cleanup_warning":cleanup,"skills":rows(&now.skills),"slot_revision":revision(p,worker,&now)?});
    if before != now {
        let review = crate::dwarf_spawn::reentry::target(
            p,
            worker,
            target.serial,
            world,
            Some(roster),
            Some(&now),
        );
        crate::dwarf_spawn::reentry::record(&mut reply, review, Some((&before, &now)));
    }
    Ok(reply)
}
