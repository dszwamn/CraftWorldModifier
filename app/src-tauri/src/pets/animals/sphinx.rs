//! Control and observe an existing, independently placed Sphinx.
//! No new game entry point. Only its own pending animation and cooldowns
//! are eligible. The current animation, target list and world rules are read-only.
use super::*;
use ctw_memory::MemorySource;
use serde::Deserialize;

const S: &str = "scorpio_sphinx";
const ATTACK_RANGE: f32 = 420.0;
const ESCORTS: [&str; 3] = ["scarab_assault", "gorgoyle_mummy", "scarab_defender"];
const INVALID: &str = "未能核实斯芬克斯或动画组件，请刷新当前世界";
const CHANGED: &str = "斯芬克斯、位置或当前世界已改变，请重新核对";
const MOVING: &str = "游戏没有推进，请先解除暂停并保持游戏运行";
const BUSY: &str = "正在处理其他生物操作，请稍后重试";
const RECHECK: &str = "本次确认已过期或状态变化，请重新核对";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Action {
    Wake,
    Seek,
    Rally,
}

impl Action {
    fn key(self) -> &'static str {
        match self {
            Self::Wake => "wake",
            Self::Seek => "seek",
            Self::Rally => "rally",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Sleeping,
    Rising,
    Idle,
    Attacking,
    Calling,
    Dying,
}
impl Phase {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "sleep" => Self::Sleeping,
            "sleep_idle" | "spawn" | "sit" => Self::Rising,
            "idle" => Self::Idle,
            "attack" => Self::Attacking,
            "spawn_allies" => Self::Calling,
            "die" => Self::Dying,
            _ => return None,
        })
    }
    fn key(self) -> &'static str {
        match self {
            Self::Sleeping => "sleeping",
            Self::Rising => "rising",
            Self::Idle => "idle",
            Self::Attacking => "attacking",
            Self::Calling => "calling",
            Self::Dying => "dying",
        }
    }
}
fn word(v: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(v[i..i + 4].try_into().unwrap())
}
fn number(v: &[u8], i: usize) -> f32 {
    f32::from_bits(word(v, i))
}

mod scene;
use scene::{Key, State};
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Target {
    pub serial: u32,
    pub col: i32,
    pub row: i32,
}
impl Target {
    fn json(self) -> Value {
        json!({"serial":self.serial,"col":self.col,"row":self.row})
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rules {
    local: [bool; 3],
    supported: [bool; 3],
}
impl Rules {
    fn read(t: &LiveTable) -> Self {
        Self {
            local: ESCORTS.map(|id| t.allows(id)),
            supported: ESCORTS.map(|id| t.allows(id) || t.is_guest(id)),
        }
    }
    fn native(self) -> bool {
        self.local[0] && self.local[1]
    }
}
impl State {
    fn restriction(&self, op: Action, r: Rules) -> Option<&'static str> {
        if self.key.native_base {
            return Some("与原版底座关联，请由原关卡触发。");
        }
        if self.paused {
            return Some("动画已暂停，请恢复游戏后刷新。");
        }
        if self.pending_animation || self.reserve > 0 {
            return Some("上一段动画或召援仍在处理中。");
        }
        match (op, self.phase) {
            (_, Phase::Dying) => Some("斯芬克斯正在退场。"),
            (_, Phase::Rising) => Some("正在醒来，等起身动画结束。"),
            (Action::Wake, Phase::Sleeping) => None,
            (Action::Wake, _) => Some("这只斯芬克斯已经醒来。"),
            (_, Phase::Sleeping) => Some("请先唤醒斯芬克斯。"),
            (_, Phase::Attacking | Phase::Calling) => Some("等当前动作结束后再操作。"),
            (Action::Rally, _) if !r.native() => {
                Some("本局未启用完整的突击援军，可用下方的定点补援。")
            }
            (Action::Rally, _) if self.summon <= 0.25 || self.counter > 0 => {
                Some("原版召援即将触发或尚未结束。")
            }
            (Action::Seek, _) if self.summon <= 0.25 || self.counter > 0 => {
                Some("原版即将召援，请稍后再索敌。")
            }
            (Action::Rally, _) if self.search <= 0.25 => Some("即将自然索敌，请稍后再召援。"),
            (Action::Seek, _) if self.search <= 0.1 => Some("即将自然索敌，请稍后刷新。"),
            _ => None,
        }
    }
    fn support_block(&self) -> Option<&'static str> {
        if self.key.native_base {
            return Some("此个体由原关卡管理。");
        }
        if self.pending_animation || self.paused || self.reserve > 0 {
            return Some("请等当前动画切换完成。");
        }
        match self.phase {
            Phase::Idle | Phase::Attacking => None,
            Phase::Sleeping => Some("请先唤醒斯芬克斯。"),
            Phase::Rising => Some("请等斯芬克斯起身。"),
            Phase::Calling => Some("原版正在召援，请稍后确认。"),
            Phase::Dying => Some("斯芬克斯正在退场。"),
        }
    }
    fn result(&self, owner: &PetSession, r: Rules, nearby: Value) -> Value {
        json!({"ok":true,"pid":owner.pid,"world_session":owner.world_session,"target":self.key.entity.json(),
      "phase":self.phase.key(),"animation":self.id,"hp":self.hp,"max_hp":self.max,
      "attack_in":self.search.max(0.),"rally_in":self.summon.max(0.),"wave":self.wave,"waiting":self.pending_animation,
      "targets":if self.phase==Phase::Attacking{self.targets}else{0},"queued_allies":self.reserve,
      "native_rally":r.native(),"shrine":self.key.native_base,"nearby":nearby,
      "block":{"wake":self.restriction(Action::Wake,r),"seek":self.restriction(Action::Seek,r),
       "rally":self.restriction(Action::Rally,r),"support":self.support_block()},
      "species":ESCORTS.iter().enumerate().map(|(i,id)|json!({"id":id,"local":r.local[i],"supported":r.supported[i]})).collect::<Vec<_>>()})
    }
}
fn load(
    p: &mut LiveProcess,
    owner: &PetSession,
    entity: Target,
) -> Result<(State, Rules, crate::MapDimensions), String> {
    world(p, owner)?;
    let base = p.base;
    let dim = crate::map_dimensions(p, base)?;
    let s = scene::locate(p, base, dim, entity)?;
    let table = LiveTable::read(p, base, dim.1)?;
    if !table.allows(S) && !table.is_guest(S) {
        return Err("本局明确停用了斯芬克斯。".into());
    }
    world(p, owner)?;
    Ok((s, Rules::read(&table), dim))
}
fn in_range(s: &State, x: f32, y: f32) -> bool {
    let a = x - s.center.0;
    let b = y - s.center.1;
    a * a + b * b <= ATTACK_RANGE * ATTACK_RANGE
}
fn area(p: &mut LiveProcess, owner: &PetSession, s: &State, dim: crate::MapDimensions) -> Value {
    let (_, _, w, h, pw, ph) = dim;
    let (cw, ch) = (pw / w as f32, ph / h as f32);
    let scan = crate::read_dwarves_from(p);
    let valid = scan.ok && scan.pid == Some(owner.pid);
    let people = if valid {
        crate::map_markers(&scan, owner.pid, w as u32, h as u32, cw, ch)
            .into_iter()
            .filter_map(|m| {
                let (x, y) = (m["x"].as_f64()? as f32, m["y"].as_f64()? as f32);
                let (dx, dy) = (x - s.center.0, y - s.center.1);
                let distance = (dx * dx + dy * dy).sqrt();
                Some((
                    distance,
                    json!({"col":m["col"],"row":m["row"],"name":m["name"],"within":in_range(s,x,y),
             "distance":distance/cw}),
                ))
            })
            .collect::<Vec<_>>()
    } else {
        vec![]
    };
    let nearest = people
        .iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|j| j.1.clone());
    let guards = snapshot(p).ok().map(|actors| {
        actors
            .iter()
            .filter_map(|a| {
                let id = a.species?;
                if !a.identified() || !ESCORTS.contains(&id) {
                    return None;
                }
                let pos = a.pos?;
                if !in_range(s, (pos.col as f32 + 0.5) * cw, (pos.row as f32 + 0.5) * ch) {
                    return None;
                }
                Some(json!({"id":id,"serial":a.serial,"col":pos.col,"row":pos.row}))
            })
            .collect::<Vec<_>>()
    });
    json!({"center_x":s.center.0/cw,"center_y":s.center.1/ch,"radius_x":ATTACK_RANGE/cw,"radius_y":ATTACK_RANGE/ch,"residents_known":valid,
           "nearest":nearest,"residents":people.into_iter().filter(|r|r.1["within"]==true).map(|r|r.1).collect::<Vec<_>>(),
           "allies":guards})
}
fn failure(error: String) -> Value {
    json!({"ok":false,"error":error,"submitted":false})
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn read_sphinx(pid: u32, world_session: String, target: Target) -> Value {
    (|| -> Result<Value, String> {
        let mut p = attach()?;
        let owner = session(&mut p, pid, &world_session)?;
        let (s, r, dim) = load(&mut p, &owner, target)?;
        let near = area(&mut p, &owner, &s, dim);
        world(&mut p, &owner)?;
        Ok(s.result(&owner, r, near))
    })()
    .unwrap_or_else(failure)
}

pub(crate) mod actions;

pub(super) fn standalone_for_batch(
    p: &LiveProcess,
    dim: crate::MapDimensions,
    actor: &encounters::Actor,
) -> bool {
    let target = Target {
        serial: actor.serial,
        col: actor.col,
        row: actor.row,
    };
    scene::locate(p, p.base, dim, target)
        .is_ok_and(|s| !s.key.native_base && s.key.object == actor.object && s.hp == actor.hp)
}

pub(super) fn listed(actors: &[Observation]) -> Option<Value> {
    let mut found = actors.iter().filter(|a| a.species == Some(S) && a.alive);
    let a = found.next()?;
    if !a.identified() || found.next().is_some() {
        return None;
    }
    let cell = a.pos?;
    Some(
        Target {
            serial: a.serial?,
            col: cell.col,
            row: cell.row,
        }
        .json(),
    )
}

// A manual escort is a normal creature, not a quest event. It uses exactly
// the existing one-per-receipt flow. A ticket bound to a Sphinx additionally
// requires that same independent, awake actor for every individual.
#[derive(Clone)]
pub(super) struct Support {
    key: Key,
}
fn allowed(
    s: &State,
    r: Rules,
    dim: crate::MapDimensions,
    species: Species,
    cell: PetCell,
) -> Result<(), String> {
    let (_, _, w, h, pw, ph) = dim;
    let i = ESCORTS
        .iter()
        .position(|id| *id == species.id())
        .ok_or("请选择斯芬克斯的援军")?;
    if let Some(why) = s.support_block() {
        return Err(why.into());
    }
    if !r.supported[i] {
        return Err("本局明确停用了该兵种。".into());
    }
    if !(0..w).contains(&cell.col)
        || !(0..h).contains(&cell.row)
        || !in_range(
            s,
            (cell.col as f32 + 0.5) * pw / w as f32,
            (cell.row as f32 + 0.5) * ph / h as f32,
        )
    {
        return Err("请在斯芬克斯附近的绿色落脚点上补援。".into());
    }
    Ok(())
}
impl Support {
    pub(super) fn review(
        p: &mut LiveProcess,
        owner: &PetSession,
        target: Target,
        species: Species,
        points: &[PetCell],
    ) -> Result<Self, String> {
        if !(1..=10).contains(&points.len()) || points.iter().any(|pt| *pt != points[0]) {
            return Err("一次在一处补援 1–10 只。".into());
        }
        let (s, r, d) = load(p, owner, target)?;
        allowed(&s, r, d, species, points[0])?;
        Ok(Self { key: s.key })
    }
    pub(super) fn verify(
        &self,
        p: &mut LiveProcess,
        owner: &PetSession,
        species: Species,
        cell: PetCell,
    ) -> Result<(), String> {
        let (s, r, d) = load(p, owner, self.key.entity)?;
        if s.key != self.key {
            return Err(CHANGED.into());
        }
        allowed(&s, r, d, species, cell)
    }
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn preview_sphinx_support(
    pid: u32,
    world_session: String,
    target: Target,
    species: String,
    point: PetCell,
    quantity: usize,
) -> Value {
    if !ESCORTS.contains(&species.as_str()) || !(1..=10).contains(&quantity) {
        return failure("请选择指定援军，数量为 1–10 只。".into());
    }
    let mut value = prepare_animal(
        species,
        point,
        pid,
        world_session.clone(),
        Some(vec![point; quantity]),
        Some(target),
    );
    if value["ok"] == true {
        value["target"] = target.json();
        value["pid"] = json!(pid);
        value["world_session"] = json!(world_session);
    }
    value
}

#[cfg(test)]
#[test]
#[ignore = "read only on the player's local game, never submits a command"]
fn current_status_only() {
    let mut p = attach().unwrap();
    let owner = read_pet_session(&mut p).unwrap();
    let base = p.base;
    let dim = crate::map_dimensions(&mut p, base).unwrap();
    let scene = encounters::read(&p, base, dim).unwrap();
    for a in scene.actors.iter().filter(|a| a.name == S) {
        let target = Target {
            serial: a.serial,
            col: a.col,
            row: a.row,
        };
        let roster = crate::get_creature_list();
        let selected = roster["creatures"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["species_id"] == S && r["serial"] == a.serial)
            .expect("roster");
        assert_eq!(selected["col"], target.col);
        assert_eq!(selected["row"], target.row);
        println!(
            "ROSTER_ONLY {} {}",
            selected["category"], selected["serial"]
        );
        let mut msg = read_sphinx(owner.pid, owner.world_session.clone(), target);
        msg.as_object_mut().unwrap().remove("world_session");
        msg.as_object_mut().unwrap().remove("pid");
        println!("STATUS_ONLY {}", msg);
        assert_eq!(msg["ok"], true);
    }
}

#[cfg(test)]
#[test]
#[ignore = "local single-player diagnostics: preview only; never submits a command"]
fn current_previews_only() {
    let mut p = attach().unwrap();
    let owner = read_pet_session(&mut p).unwrap();
    let base = p.base;
    let dim = crate::map_dimensions(&mut p, base).unwrap();
    let actors = encounters::read(&p, base, dim).unwrap();
    let info = survey(&mut p, &owner).unwrap();
    for a in actors.actors.iter().filter(|a| a.name == S) {
        let target = Target {
            serial: a.serial,
            col: a.col,
            row: a.row,
        };
        let (s, r, d) = load(&mut p, &owner, target).unwrap();
        assert_eq!(listed(&info.occupants), Some(target.json()));
        let query = |act| {
            actions::preview_sphinx_action(owner.pid, owner.world_session.clone(), target, act)
        };
        for act in [Action::Wake, Action::Seek, Action::Rally] {
            let v = query(act);
            println!("{} preview {} {}", act.key(), v["ok"], v["error"]);
        }
        if s.support_block().is_none() {
            for id in ESCORTS {
                let species = Species::picker(id).unwrap();
                let mut possible = vec![];
                for i in 0..info.terrain.len() {
                    if info.terrain[i] != b'+' {
                        continue;
                    }
                    let c = PetCell {
                        col: i as i32 % info.w,
                        row: i as i32 / info.w,
                    };
                    if allowed(&s, r, d, species, c).is_ok() && info.validate(species, c).is_ok() {
                        possible.push(c)
                    }
                }
                possible.sort_by_key(|c| {
                    c.col.abs_diff(target.col).pow(2) + c.row.abs_diff(target.row).pow(2)
                });
                if let Some(&cell) = possible.first() {
                    let v = preview_sphinx_support(
                        owner.pid,
                        owner.world_session.clone(),
                        target,
                        id.into(),
                        cell,
                        1,
                    );
                    println!(
                        "{} {} candidate cells ({},{}) preview {} {}",
                        id,
                        possible.len(),
                        cell.col,
                        cell.row,
                        v["ok"],
                        v["error"]
                    );
                }
            }
        }
    }
}
