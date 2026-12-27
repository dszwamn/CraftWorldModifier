//! Steam 27594712. Match the game's own Skills type and its 14 definitions.
//! No component directory, external installer or UI-provided address is used.
use super::*;
use crate::save_snapshots::digest;
use ctw_memory::MemorySource;

const CONSTRUCTOR: u32 = 0x6de550;
const ADD_SKILL: u32 = 0x6de750;
const DROP_SKILLS: u32 = 0x835ca0;
const TABLE: u32 = 0xea4adc;
const SKILLS_TYPE: u32 = 0xc7e47c;
const NAME: u32 = 0x50;
const VERSION: &str = "当前版本的个人技能格式未匹配，未更改技能";
const TABLE_ERROR: &str = "技能目录正在加载或已变化，请刷新居民列表";
fn word(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().unwrap())
}

pub(super) fn available(p: &LiveProcess) -> Result<()> {
    if p.read_only_build() != Some(STEAM_27594712) {
        return Err(VERSION.into());
    }
    // Include both the string overload used by Python and the insertion
    // branch it calls. Only the constructor contains a relocated type word.
    for (offset, n, expected) in [
        (
            CONSTRUCTOR,
            48,
            "56a2d4c33d3715c457332231fb459713387fcfe1ca45f69cbf038c0f55ed242c",
        ),
        (
            ADD_SKILL,
            286,
            "b87d9dab8f5452790851f94ee255bec35ead96afae1147221d3241273973e1d3",
        ),
        (
            0x6dec60,
            151,
            "f2f0f297f69c9f02ef138807bcdbd2e1b6ff94aca6d9be012ad2e40b1fb6fb55",
        ),
        (
            0x6de6e0,
            101,
            "0791abdd0d2728597d767951a90eea595f7a636ed4ee700373d4be8ef5292607",
        ),
        (
            DROP_SKILLS,
            101,
            "35fcce15af27d155912aebb0142521931c2691d1454566a071ef023231aaa4ae",
        ),
    ] {
        let mut raw = p
            .read_bytes(p.base.checked_add(offset).ok_or(VERSION)?, n)
            .map_err(|_| VERSION)?;
        if raw.len() != n {
            return Err(VERSION.into());
        }
        if offset == CONSTRUCTOR {
            if word(&raw, 14) != p.base.checked_add(SKILLS_TYPE).ok_or(VERSION)? {
                return Err(VERSION.into());
            }
            raw[14..18].fill(0);
        }
        if digest(&raw) != expected {
            return Err(VERSION.into());
        }
    }
    Ok(())
}

// m_allSkills is the game's list of definitions. Read it independently
// of the residents: an entire roster with no skills must still be editable.
pub(super) fn catalog_from_game<M: MemorySource>(game: &Game<'_, M>) -> Result<Nodes> {
    if game.mem.read_build() != Some(STEAM_27594712) {
        return Err(VERSION.into());
    }
    let at = game.base.checked_add(TABLE).ok_or(VERSION)?;
    let header = game
        .peek_bytes(at, 12)
        .filter(|r| r.len() == 12)
        .ok_or(TABLE_ERROR)?;
    let first = word(&header, 0);
    let last = word(&header, 4);
    let cap = word(&header, 8);
    let length = crate::PSK_ORDER.len() as u32 * crate::PSK_NODE_STRIDE;
    if first < 0x10000
        || first % 4 != 0
        || first.checked_add(length) != Some(last)
        || cap < last
        || cap >= 0xfff00000
    {
        return Err(TABLE_ERROR.into());
    }
    let mut nodes = Vec::with_capacity(crate::PSK_ORDER.len());
    let rows = game
        .peek_bytes(first, length as usize)
        .filter(|b| b.len() == length as usize)
        .ok_or(TABLE_ERROR)?;
    for (i, &id) in crate::PSK_ORDER.iter().enumerate() {
        let node = first + i as u32 * crate::PSK_NODE_STRIDE;
        let index = (node - first + NAME) as usize;
        let name = &rows[index..index + 24];
        if crate::psk_node_id(game, node).as_deref() != Some(id)
            || word(name, 16) as usize != id.len()
            || word(name, 20) != 15
            || name[id.len()] != 0
            || !name[..id.len()].eq_ignore_ascii_case(id.as_bytes())
        {
            return Err(TABLE_ERROR.into());
        }
        nodes.push((id, node));
    }
    if game.peek_bytes(at, 12).as_deref() != Some(header.as_slice()) {
        return Err(TABLE_ERROR.into());
    }
    Ok(nodes)
}

pub(super) fn support(p: &mut LiveProcess) -> Result<()> {
    available(p)?;
    let base = p.base;
    catalog_from_game(&Game::new(p, base)).map(|_| ())
}

use skill_slots::SlotBuffer;
const PROFILE_SIZE: usize = 20;
const SLOTS: u32 = 8;
const CHANGED: &str = "技能或居民身份已变化，未继续操作";

/// The only game-thread operations here act on a new, private Skills object.
/// In particular, no resident pointer is ever used as a callback target.
#[derive(Clone, Copy)]
pub(crate) enum Action {
    Build {
        constructor: u32,
        rows: [(u32, u32); MAX_SLOTS],
        count: usize,
    },
    Release,
}
#[derive(Clone, Copy)]
pub(crate) struct Inputs {
    pub(crate) world_slot: u32,
    pub(crate) world: u32,
    pub(crate) function: u32,
    pub(crate) target: u32,
    pub(crate) action: Action,
}
struct Draft<'a> {
    target: &'a Target<'a>,
    addr: u32,
    original: &'a Snapshot,
    wanted: &'a [Choice],
    nodes: &'a [(&'static str, u32)],
}
pub(crate) struct Step<'a> {
    draft: &'a Draft<'a>,
    release: Option<&'a SlotBuffer>,
}
impl Step<'_> {
    pub(crate) fn inputs(&self, p: &mut LiveProcess) -> Result<Inputs> {
        available(p)?;
        let d = self.draft;
        let base = p.base;
        let world_slot = base
            .checked_add(ctw_game::read_layout::ReadLayout::for_build(Some(STEAM_27594712)).world)
            .ok_or(VERSION)?;
        let world = Game::new(p, base)
            .peek_i32(world_slot)
            .filter(|&a| ctw_game::valid_runtime_pointer(a))
            .ok_or(CHANGED)? as u32;
        if crate::world_session::source(p).as_deref() != Some(d.target.world) {
            return Err(CHANGED.into());
        }
        let (function, action) = if self.release.is_some() {
            (DROP_SKILLS, Action::Release)
        } else {
            let nodes = catalog_from_game(&Game::new(p, base))?;
            if nodes != d.nodes || d.wanted.is_empty() || d.wanted.len() > MAX_SLOTS {
                return Err(TABLE_ERROR.into());
            }
            let mut rows = [(0, 0); MAX_SLOTS];
            for (i, choice) in d.wanted.iter().enumerate() {
                let (_, node) = nodes
                    .iter()
                    .find(|(key, _)| *key == choice.id)
                    .ok_or(TABLE_ERROR)?;
                rows[i] = (node + NAME, choice.value.to_bits());
            }
            (
                ADD_SKILL,
                Action::Build {
                    constructor: base.checked_add(CONSTRUCTOR).ok_or(VERSION)?,
                    rows,
                    count: d.wanted.len(),
                },
            )
        };
        Ok(Inputs {
            world_slot,
            world,
            function: base.checked_add(function).ok_or(VERSION)?,
            target: d.addr,
            action,
        })
    }
    pub(crate) fn recheck(&self, p: &mut LiveProcess) -> Result<()> {
        self.inputs(p)?;
        let d = self.draft;
        if let Some(expected) = self.release {
            if &d.detached(p)? != expected {
                return Err("独立技能列表已变化，未清理".into());
            }
        } else {
            d.target.roster(p)?;
            let base = p.base;
            if p.read_bytes(d.addr, PROFILE_SIZE).map_err(|_| CHANGED)? != [0; PROFILE_SIZE]
                || Game::new(p, base).personal_slots(d.target.worker)? != *d.original
            {
                return Err(CHANGED.into());
            }
        }
        Ok(())
    }
}
impl Draft<'_> {
    fn header(&self) -> u32 {
        self.addr + SLOTS
    }
    fn detached(&self, p: &mut LiveProcess) -> Result<SlotBuffer> {
        let owners = self.target.roster(p)?;
        let base = p.base;
        let prefix = p.read_bytes(self.addr, 8).map_err(|_| CHANGED)?;
        if prefix.len() != 8
            || word(&prefix, 0) != base.checked_add(SKILLS_TYPE).ok_or(VERSION)?
            || word(&prefix, 4) != MAX_SLOTS as u32
        {
            return Err("游戏返回的技能列表类型不匹配".into());
        }
        Game::new(p, base).detached_skill_list(self.header(), &owners)
    }
    fn reserve(&self, p: &mut LiveProcess, queue: &Queue<'_>) -> Result<SlotBuffer> {
        let step = Step {
            draft: self,
            release: None,
        };
        if let Err((submitted, error)) = crate::pets::run_skill_step(p, &step, queue) {
            // Once dispatched, the update may still be using this private
            // object. Never free it based on a timeout or retry the request.
            if !submitted {
                let _ = p.free(self.addr);
            }
            return Err(error);
        }
        self.detached(p)
    }
    fn install(&self, p: &mut LiveProcess, fresh: &SlotBuffer) -> Result<Snapshot> {
        if self.detached(p)? != *fresh {
            return Err(CHANGED.into());
        }
        let base = p.base;
        let mut game = Game::new(p, base);
        game.verify_personal_draft(fresh, self.wanted, self.nodes)?;
        let grow = self.wanted.len() > self.original.capacity();
        game.save_personal_slots(
            self.original,
            self.wanted,
            self.nodes,
            fresh.example().as_ref(),
            grow.then_some(self.header()),
        )
    }
    fn retire(
        &self,
        p: &mut LiveProcess,
        fresh: &SlotBuffer,
        transferred: bool,
        queue: &Queue<'_>,
    ) -> Result<()> {
        let detached = self.detached(p)?;
        if !(if transferred {
            detached.matches(self.original)
        } else {
            detached == *fresh
        }) {
            return Err("未确认技能列表已交接，不重复释放".into());
        }
        if !detached.empty() {
            let release = Step {
                draft: self,
                release: Some(&detached),
            };
            crate::pets::run_skill_step(p, &release, queue).map_err(|(_, s)| s)?;
            if !p.read_bytes(self.header(), 12).is_ok_and(|v| v == [0; 12]) {
                return Err("旧技能列表的清理尚未确认".into());
            }
        }
        p.free(self.addr).map_err(|e| e.to_string())
    }
}

pub(super) fn save(
    p: &mut LiveProcess,
    target: &Target<'_>,
    old: &Snapshot,
    wanted: &[Choice],
    nodes: &Nodes,
    queue: &Queue<'_>,
) -> Result<Outcome> {
    available(p)?;
    let addr = p.allocate_data(PROFILE_SIZE).map_err(|e| e.to_string())?;
    let draft = Draft {
        target,
        addr,
        original: old,
        wanted,
        nodes,
    };
    let fresh = draft.reserve(p, queue)?;
    let expanded = wanted.len() > old.capacity();
    let result = (|| {
        let _pause = p.suspend().map_err(|e| e.to_string())?;
        draft.install(p, &fresh)
    })();
    let cleanup = draft
        .retire(p, &fresh, expanded && result.is_ok(), queue)
        .err();
    match result {
        Ok(now) => Ok(Outcome {
            now,
            expanded,
            cleanup: cleanup
                .map(|_| "技能已保存，旧列表清理尚未确认，请刷新查看，勿重复提交。".into()),
        }),
        Err(err) => Err(if let Some(note) = cleanup {
            format!("{err}。{note}")
        } else {
            err
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_game::skill_offsets::V1_VECTOR;
    fn exercise_current(count: usize, round_trip: bool) -> Result<()> {
        let queue = crate::NATIVE_QUEUE_LOCK.try_lock().unwrap();
        let mut p = LiveProcess::attach(crate::GAME_EXE).map_err(|e| e.to_string())?;
        let world = crate::world_session::source(&mut p).ok_or("no current world")?;
        let mut p = crate::world_session::World::new(p.pid, world.clone())?.open()?;
        support(&mut p)?;
        let base = p.base;
        let image = p.image_path();
        let mut game = Game::new(&mut p, base);
        let roster = game.read_dwarf_roster(image.as_deref())?;
        if roster.skipped() != 0 {
            return Err("roster incomplete".into());
        }
        let key = crate::vital_session::roster_key(&world, &roster.rows).ok_or("no key")?;
        let nodes = catalog_from_game(&game)?;
        let old = roster
            .rows
            .iter()
            .find_map(|d| {
                let original = game.personal_slots(d.address).ok()?;
                (original.capacity() == 1 && original.skills.len() == 1)
                    .then_some((d.address, original))
            })
            .ok_or("no baseline one-skill resident")?;
        let (worker, old) = old;
        let target = Target {
            worker,
            serial: crate::dwarf_spawn::worker_serial(&p, worker)?,
            world: &world,
            roster: &key,
        };
        let mut wanted: Vec<Choice> = nodes
            .iter()
            .filter(|(id, _)| *id != old.skills[0].id)
            .take(count - 1)
            .enumerate()
            .map(|(i, (id, _))| Choice {
                id: id.to_string(),
                value: if i == 0 { 75.25 } else { 0. },
            })
            .collect();
        wanted.push(Choice {
            id: old.skills[0].id.clone(),
            value: old.skills[0].value,
        });
        preflight(&mut p, &wanted)?;
        let addr = p.allocate_data(PROFILE_SIZE).map_err(|e| e.to_string())?;
        let draft = Draft {
            target: &target,
            addr,
            original: &old,
            wanted: &wanted,
            nodes: &nodes,
        };
        let timer = std::time::Instant::now();
        let fresh = draft.reserve(&mut p, &queue)?;
        let check = Game::new(&mut p, base).verify_personal_draft(&fresh, &wanted, &nodes);
        let outcome=check.and_then(|_|{
            if !round_trip{return Ok(())}
            let pause=p.suspend().map_err(|e|e.to_string())?;
            let paused=std::time::Instant::now();
            let owners=target.roster(&mut p)?;
            let header=worker+V1_VECTOR;
            let mut g=Game::new(&mut p,base);
            let first=g.peek_bytes(header,12).ok_or("original header")?;
            let second=g.peek_bytes(draft.header(),12).ok_or("temporary header")?;
            let original_record=g.peek_bytes(old.skills[0].record,44).ok_or("old record")?;
            let private=word(&second,0);
            let bytes=g.peek_bytes(private,44*count).ok_or("prepared rows")?;
            if g.personal_slots(worker)?!=old || !g.detached_skill_list(draft.header(),&owners)?.eq(&fresh){
                return Err("original changed before test".into())
            }
            // No early exit, assertion or extra game update until both
            // owners have been restored and checked.
            let attempt=draft.install(&mut p,&fresh).and_then(|now|{
                let mut g=Game::new(&mut p,base);
                if now.capacity()!=count || !now.matches(&wanted) || g.personal_slots(worker)?!=now ||
                    g.peek_bytes(now.skills[count-1].record,44).as_deref()!=Some(original_record.as_slice()) ||
                    !g.detached_skill_list(draft.header(),&owners)?.matches(&old){
                    return Err("new profile or retained progress mismatch".into());
                }
                Ok(())
            });
            let mut game=Game::new(&mut p,base);
            if game.peek_bytes(header,12).as_deref()!=Some(first.as_slice()){
                game.poke_bytes(header,&first).map_err(|e|e.to_string())?;
            }
            if game.personal_slots(worker)?!=old {return Err("original profile not restored".into())}
            game.poke_bytes(draft.header(),&second).map_err(|e|e.to_string())?;
            game.poke_bytes(private,&bytes).map_err(|e|e.to_string())?;
            if game.peek_bytes(header,12)!=Some(first) || game.peek_bytes(old.skills[0].record,44)!=Some(original_record) ||
                game.detached_skill_list(draft.header(),&owners)?!=fresh{return Err("restored bytes differ".into())}
            drop(pause);
            eprintln!("While updates paused: 1 -> {count} -> 1 in {:?}. Original header, skill values + progress restored before resume",paused.elapsed());
            attempt
        });
        draft.retire(&mut p, &fresh, false, &queue)?;
        outcome?;
        crate::pets::check_item_update(&p)?;
        target.roster(&mut p)?;
        if Game::new(&mut p, base).personal_slots(worker)? != old {
            return Err("resident has since changed".into());
        }
        eprintln!("Verified {count} private native skill entries including exact initial progress, released in {:?}",timer.elapsed());
        Ok(())
    }

    #[test]
    #[ignore = "Live private three-skill profile only. Never assigned to a resident."]
    fn private_skills_round_trip() {
        exercise_current(3, false).unwrap()
    }
    #[test]
    #[ignore = "Live same-frame ownership test. All updates held until original resident bytes restored."]
    fn paused_personal_round_trip() {
        exercise_current(2, true).unwrap();
        exercise_current(3, true).unwrap()
    }
}

#[cfg(test)]
mod catalog_checks {
    use super::*;
    use ctw_memory::MockMemory;
    const FIRST: u32 = 0x21000;
    const IDS: u32 = 0x26000;
    struct Book(MockMemory);
    impl MemorySource for Book {
        fn read_build(&self) -> Option<u32> {
            Some(STEAM_27594712)
        }
        fn read(&self, a: u32, n: usize) -> ctw_memory::Result<Vec<u8>> {
            self.0.read(a, n)
        }
        fn write(&mut self, _: u32, _: &[u8]) -> ctw_memory::Result<()> {
            panic!("catalog must not write")
        }
    }
    fn book() -> Book {
        let mut src = MockMemory::new();
        let len = crate::PSK_ORDER.len() as u32 * crate::PSK_NODE_STRIDE;
        src.map(
            TABLE,
            [FIRST, FIRST + len, FIRST + len]
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect(),
        );
        src.map(FIRST, vec![0; len as usize]);
        src.map(IDS, vec![0; crate::PSK_ORDER.len() * 128]);
        for (i, &id) in crate::PSK_ORDER.iter().enumerate() {
            let def = IDS + i as u32 * 128;
            let node = FIRST + i as u32 * crate::PSK_NODE_STRIDE;
            src.write(def + crate::PSK_DEF_ID_OFF, id.as_bytes())
                .unwrap();
            src.write(node, &def.to_le_bytes()).unwrap();
            src.write(node + NAME, id.as_bytes()).unwrap();
            src.write(node + NAME + 16, &(id.len() as u32).to_le_bytes())
                .unwrap();
            src.write(node + NAME + 20, &15u32.to_le_bytes()).unwrap();
        }
        Book(src)
    }
    #[test]
    fn resolves_every_definition_without_a_resident_or_cached_example() {
        let mut source = book();
        let game = Game::new(&mut source, 0);
        let table = catalog_from_game(&game).unwrap();
        assert_eq!(table.len(), 14);
        assert_eq!(table[0], ("logger", FIRST));
        assert_eq!(table[13].0, "stonecutter");
    }
    #[test]
    fn rejects_unknown_reordered_truncated_and_noninline_definitions() {
        for (a, v) in [
            (TABLE + 4, 0),
            (TABLE + 8, 0),
            (FIRST, IDS + 128),
            (FIRST + NAME, 0),
            (FIRST + NAME + 16, 0),
            (FIRST + NAME + 20, 127),
        ] {
            let mut source = book();
            source.0.write(a, &v.to_le_bytes()).unwrap();
            assert!(catalog_from_game(&Game::new(&mut source, 0)).is_err());
        }
    }
}
