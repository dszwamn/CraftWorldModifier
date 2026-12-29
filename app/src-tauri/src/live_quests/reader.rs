//! Read a bounded quest journal from a single, already identified world.
//! The layouts here are for the supported Steam live profiles. The save parser uses
//! different type tags and does not supply missing values for a live read.
use super::{Research, Result};
use crate::tech_offsets as tech;
use ctw_game::{item_offsets as items, valid_runtime_pointer, Game};
use ctw_memory::{MemorySource, STEAM_27408575, STEAM_27501645, STEAM_27594712};
use ctw_structure::quest_log::{Entry, Journal, Requirement, Tunnel};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod tests;

const MAX_RECORDS: usize = 4096;
const LIMIT: usize = 12 * 1024 * 1024;
const BAD: &str = "本局任务表不完整或已变化，请重新读取";

fn requirement_kind(steam: Option<u32>, kind_rva: u32) -> &'static str {
    match steam {
        // CraftWorld_steam.pdb F4DAB38A-5BDE-4944-902E-0CBAD83BE2AD, age 1.
        // Use the primary QuestRequire vftable, never a data mixin's vftable.
        Some(STEAM_27594712) => match kind_rva {
            0xc79d8c => "dig_tunnel",
            0xc79e18 => "build_block",
            0xc79e88 => "dig_property",
            0xc79ef0 => "craft",
            0xc79f38 => "house_activate",
            0xc79f80 => "food_to_table",
            0xc79fc8 => "put_to_char_inv",
            0xc7a040 => "kill",
            0xc7a08c => "house_area",
            0xc7a0d8 => "deep",
            0xc7a118 => "cast_spell",
            0xc7a16c => "shop",
            0xc7a1a4 => "dig_res",
            0xc7a204 => "use_device",
            0xc7a248 => "collect",
            0xc7a2a8 => "find_hidden",
            0xc7a2ec => "technology",
            _ => "unknown",
        },
        Some(STEAM_27501645) => match kind_rva {
            0xc78d6c => "dig_tunnel",
            0xc78df8 => "build_block",
            0xc78e68 => "dig_property",
            0xc78ed0 => "craft",
            0xc78f18 => "house_activate",
            0xc78f60 => "food_to_table",
            0xc78fa8 => "put_to_char_inv",
            0xc79020 => "kill",
            0xc7906c => "house_area",
            0xc790b8 => "deep",
            0xc790f8 => "cast_spell",
            0xc7914c => "shop",
            0xc79184 => "dig_res",
            0xc791e4 => "use_device",
            0xc79228 => "collect",
            0xc79288 => "find_hidden",
            0xc792cc => "technology",
            _ => "unknown",
        },
        Some(STEAM_27408575) => match kind_rva {
            0xc68d2c => "dig_tunnel",
            0xc68db8 => "build_block",
            0xc68e28 => "dig_property",
            0xc68e90 => "craft",
            0xc68ed8 => "house_activate",
            0xc68f20 => "food_to_table",
            0xc68f68 => "put_to_char_inv",
            0xc68fe0 => "kill",
            0xc6902c => "house_area",
            0xc69078 => "deep",
            0xc690b8 => "cast_spell",
            0xc6910c => "shop",
            0xc69144 => "dig_res",
            0xc691a4 => "use_device",
            0xc691e8 => "collect",
            0xc69248 => "find_hidden",
            0xc6928c => "technology",
            _ => "unknown",
        },
        _ => "unknown",
    }
}

#[derive(Debug, PartialEq)]
pub(super) struct Status {
    pub pending: Option<usize>,
    pub done: bool,
    pub read: bool,
}

#[derive(Debug, PartialEq)]
pub(super) struct Snapshot {
    // Include identities and order in equality, even when the count is unchanged.
    manager: u32,
    header: Vec<u8>,
    instances: Vec<u32>,
    requirements: Vec<u32>,
    pub journal: Journal,
    pub flags: BTreeMap<String, Status>,
    pub research: Option<Research>,
}

fn word(buf: &[u8], i: usize) -> u32 {
    // Only used on exact-sized blocks and chunks checked below.
    u32::from_le_bytes(buf[i..i + 4].try_into().unwrap())
}

fn address(value: u32) -> Result<u32> {
    (valid_runtime_pointer(value as i32) && value % 4 == 0)
        .then_some(value)
        .ok_or_else(|| BAD.to_string())
}
fn plus(base: u32, off: u32) -> Result<u32> {
    address(base.checked_add(off).ok_or(BAD)?)
}

fn span(buf: &[u8], i: usize, unit: usize, max: usize) -> Result<(u32, usize)> {
    let (start, end, cap) = (word(buf, i), word(buf, i + 4), word(buf, i + 8));
    if (start, end, cap) == (0, 0, 0) {
        return Ok((0, 0));
    }
    address(start)?;
    address(end)?;
    address(cap)?;
    let size = end.checked_sub(start).ok_or(BAD)? as usize;
    if cap < end || size % unit != 0 || (cap - start) as usize % unit != 0 || size / unit > max {
        return Err(BAD.into());
    }
    Ok((start, size))
}

struct Reader<'a, 'b, M: MemorySource> {
    game: &'a Game<'b, M>,
    budget: usize,
}

impl<M: MemorySource> Reader<'_, '_, M> {
    fn manager_rva(&self) -> Result<u32> {
        self.game
            .reads
            .quest_manager
            .ok_or_else(|| "当前版本没有已验证的任务管理器布局".into())
    }

    fn task_vtable_rva(&self) -> Result<u32> {
        self.game
            .reads
            .quest_vtable
            .ok_or_else(|| "当前版本没有已验证的任务记录布局".into())
    }

    fn manager_vtables(&self) -> Result<(u32, u32)> {
        self.game
            .reads
            .quest_manager_vtables
            .ok_or_else(|| "当前版本没有已验证的任务管理器类型".into())
    }

    fn bytes(&mut self, at: u32, n: usize) -> Result<Vec<u8>> {
        if n == 0 {
            return Ok(Vec::new());
        }
        self.budget = self.budget.checked_sub(n).ok_or("任务数据超出读取上限")?;
        if !valid_runtime_pointer(at as i32)
            || !valid_runtime_pointer(at.checked_add((n - 1) as u32).ok_or(BAD)? as i32)
        {
            return Err(BAD.into());
        }
        self.game
            .peek_bytes(at, n)
            .filter(|raw| raw.len() == n)
            .ok_or_else(|| BAD.into())
    }
    fn pointer(&mut self, relative: u32) -> Result<u32> {
        let raw = self.bytes(plus(self.game.base, relative)?, 4)?;
        address(word(&raw, 0))
    }
    fn vector(&mut self, buf: &[u8], i: usize, unit: usize, max: usize) -> Result<Vec<u8>> {
        let (start, n) = span(buf, i, unit, max)?;
        self.bytes(start, n)
    }
    fn refs(&mut self, buf: &[u8], i: usize, max: usize) -> Result<Vec<u32>> {
        let mut seen = BTreeSet::new();
        self.vector(buf, i, 4, max)?
            .chunks_exact(4)
            .map(|v| {
                let ptr = address(word(v, 0))?;
                if !seen.insert(ptr) {
                    return Err("任务列表包含重复记录".into());
                }
                Ok(ptr)
            })
            .collect()
    }
    fn text(&mut self, buf: &[u8], i: usize, max: usize) -> Result<String> {
        let n = word(buf, i + 16) as usize;
        let cap = word(buf, i + 20) as usize;
        if n > max || cap < n || !(15..=65535).contains(&cap) {
            return Err(BAD.into());
        }
        let raw = if cap == 15 {
            buf[i..i + n + 1].to_vec()
        } else {
            self.bytes(word(buf, i), n + 1)?
        };
        let s = std::str::from_utf8(raw.strip_suffix(&[0]).ok_or(BAD)?).map_err(|_| BAD)?;
        if s.chars().any(char::is_control) {
            return Err(BAD.into());
        }
        Ok(s.into())
    }
    fn identifier(&mut self, buf: &[u8], i: usize) -> Result<String> {
        let id = self.text(buf, i, 512)?;
        if id.is_empty()
            || !id
                .chars()
                .all(|c| c.is_alphanumeric() || "_-/.:".contains(c))
        {
            return Err(BAD.into());
        }
        Ok(id)
    }
    fn resource(&mut self, world: u32, index: u32) -> Result<String> {
        let header = self.bytes(plus(world, items::ARR_START)?, 8)?;
        let start = address(word(&header, 0))?;
        let end = address(word(&header, 4))?;
        let span = end.checked_sub(start).ok_or(BAD)?;
        let size = self.game.reads.resource_size;
        if size == 0 || span % size != 0 || span / size > items::MAX_SLOTS || index >= span / size {
            return Err("任务奖励的物品编号无法核对".into());
        }
        let slot = plus(start, index * size)?;
        if word(&self.bytes(plus(slot, items::RESOURCE_ID)?, 4)?, 0) != index {
            return Err("任务奖励的物品编号与本局目录不符".into());
        }
        let name = self.bytes(plus(slot, items::NAME_EN)?, 24)?;
        self.identifier(&name, 0)
    }
    fn technology(&mut self) -> Result<Research> {
        let root = self.pointer(self.game.reads.reciper)?;
        let groups = self.bytes(
            plus(root, tech::GROUPS)?,
            (tech::GROUP_COUNT * tech::GROUP_STRIDE) as usize,
        )?;
        let mut nodes = Vec::new();
        for (group, header) in groups.chunks_exact(tech::GROUP_STRIDE as usize).enumerate() {
            let size = tech::NODE_SIZE as usize;
            let raw = self.vector(header, 0, size, 512)?;
            for (position, node) in raw.chunks_exact(size).enumerate() {
                // Columns have reserved empty slots. Keep their numeric positions.
                let name = tech::NODE_NAME as usize;
                if word(node, name + 16) == 0 {
                    self.text(node, name, 512)?;
                    continue;
                }
                let id = self.identifier(node, name)?;
                let state = word(node, tech::NODE_STATE as usize);
                let progress = f32::from_bits(word(node, tech::NODE_PROGRESS as usize));
                if !progress.is_finite() {
                    return Err(BAD.into());
                }
                nodes.push(([position as u32, group as u32], id, state, progress));
            }
        }
        if nodes.is_empty()
            || self.pointer(self.game.reads.reciper)? != root
            || self.bytes(plus(root, tech::GROUPS)?, groups.len())? != groups
        {
            return Err("本局科技表暂不可用".into());
        }
        Research::from_nodes(nodes)
    }
    fn requirement(&mut self, ptr: u32) -> Result<Requirement> {
        let data = self.bytes(ptr, 16)?;
        let kind_rva = word(&data, 0).checked_sub(self.game.base).ok_or(BAD)?;
        let kind = requirement_kind(self.game.reads.steam, kind_rva);
        let mut req = Requirement {
            kind,
            current: None,
            goal: None,
            research: None,
            points: None,
            tunnel: None,
            targets: Vec::new(),
        };
        match kind {
            // A technology requirement stores a location. Its common counter
            // does not measure the research progress of the referenced node.
            "technology" => {
                let pair = self.bytes(plus(ptr, 16)?, 8)?;
                let (pos, group) = (word(&pair, 0), word(&pair, 4));
                req.research = (pos < 512 && group < 64).then_some([pos, group]);
            }
            "dig_tunnel" => {
                let h = self.bytes(plus(ptr, 32)?, 16)?;
                let raw = self.vector(&h, 0, 8, 200_000)?;
                req.points = Some((raw.len() / 8) as u32);
                req.tunnel = Some(Tunnel::decode(&raw)?);
                req.goal = Some(word(&h, 12));
            }
            "unknown" | "shop" | "cast_spell" => {}
            _ => {
                req.current = Some(word(&data, 12));
                req.goal = Some(word(&data, 8));
                if kind == "kill" {
                    let h = self.bytes(plus(ptr, 16)?, 12)?;
                    req.targets = self
                        .vector(&h, 0, 4, 4096)?
                        .chunks_exact(4)
                        .map(|v| word(v, 0))
                        .collect();
                }
            }
        }
        if req.goal.is_some_and(|n| n == 0 || n > i32::MAX as u32)
            || req.current.is_some_and(|n| n > i32::MAX as u32)
        {
            return Err("本局任务条件计数无效".into());
        }
        Ok(req)
    }
    fn snapshot(&mut self, world: u32) -> Result<Snapshot> {
        let base = self.game.base;
        let manager_rva = self.manager_rva()?;
        let manager = self.pointer(manager_rva)?;
        let header = self.bytes(manager, 48)?;
        let (manager_vtable, manager_secondary) = self.manager_vtables()?;
        if word(&header, 0) != plus(base, manager_vtable)?
            || word(&header, 8) != plus(base, manager_secondary)?
        {
            return Err("本局任务管理器尚未就绪".into());
        }
        let active = self.refs(&header, 12, MAX_RECORDS)?;
        let waiting = self.refs(&header, 24, MAX_RECORDS)?;
        let instances = self.refs(&header, 36, MAX_RECORDS)?;
        let all = instances.iter().copied().collect::<BTreeSet<_>>();
        if !active.iter().chain(&waiting).all(|ptr| all.contains(ptr)) {
            return Err("任务栏存在无法对应的任务".into());
        }
        let order = |v: &[u32]| {
            v.iter()
                .enumerate()
                .map(|(i, &p)| (p, i + 1))
                .collect::<BTreeMap<_, _>>()
        };
        let listed = order(&active);
        let pending = order(&waiting);
        let mut records = Vec::new();
        let mut flags = BTreeMap::new();
        let mut ids = BTreeSet::new();
        let mut refs = Vec::new();
        let mut used = BTreeSet::new();
        for &ptr in &instances {
            let b = self.bytes(ptr, 252)?;
            let position = listed.get(&ptr).copied();
            let wait = pending.get(&ptr).copied();
            if word(&b, 0) != plus(base, self.task_vtable_rva()?)?
                || b[197] != u8::from(position.is_some())
                || b[198] > 1
                || b[199] > 1
                || (position.is_some() && wait.is_some())
            {
                return Err("任务标记与当前队列不一致，请刷新".into());
            }
            let id = self.identifier(&b, 8)?;
            if !ids.insert(id.to_ascii_lowercase()) {
                return Err("本局任务 ID 重复".into());
            }
            let title_key = self.text(&b, 104, 8192)?;
            let description_key = self.text(&b, 128, 8192)?;
            if position.is_some() && (title_key.is_empty() || description_key.is_empty()) {
                return Err("任务栏记录缺少标题或说明".into());
            }
            let mut requirements = Vec::new();
            for child in self.refs(&b, 184, 128)? {
                if !used.insert(child) {
                    return Err("不同任务共用了同一条件记录".into());
                }
                refs.push(child);
                requirements.push(self.requirement(child)?);
            }
            let mut rewards = Vec::new();
            for pair in self.vector(&b, 172, 8, 1024)?.chunks_exact(8) {
                let count = word(pair, 4);
                if count > i32::MAX as u32 {
                    return Err("任务奖励数量无效".into());
                }
                rewards.push((self.resource(world, word(pair, 0))?, count));
            }
            flags.insert(
                id.clone(),
                Status {
                    pending: wait,
                    done: b[199] == 1,
                    read: b[198] == 1,
                },
            );
            records.push(Entry {
                id,
                listed: position.is_some(),
                position,
                title_key,
                description_key,
                experience: word(&b, 168),
                rewards,
                requirements,
            });
        }
        let research = if records
            .iter()
            .any(|r| r.requirements.iter().any(|c| c.kind == "technology"))
        {
            self.technology().ok()
        } else {
            None
        };
        if manager != self.pointer(manager_rva)? || header != self.bytes(manager, 48)? {
            return Err(BAD.into());
        }
        Ok(Snapshot {
            manager,
            header,
            instances,
            requirements: refs,
            journal: Journal {
                records,
                listed: active.len(),
            },
            flags,
            research,
        })
    }
}

pub(super) fn stable<M: MemorySource>(game: &Game<'_, M>, world: u32) -> Result<Snapshot> {
    super::quest_build(game.reads.steam)?;
    address(world)?;
    let once = || {
        Reader {
            game,
            budget: LIMIT,
        }
        .snapshot(world)
    };
    let first = once()?;
    let last = once()?;
    if first != last {
        return Err("两次读取的任务、条件或科技记录不同，请刷新".into());
    }
    Ok(last)
}
