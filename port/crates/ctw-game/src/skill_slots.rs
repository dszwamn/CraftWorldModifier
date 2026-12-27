//! Transactional personal skills for Steam 27594712. A slot consists of a
//! definition and two game values (procent, prevAdd). Moving an existing
//! skill carries its own progress, a new skill uses its initial value as the baseline.
use crate::{skill_offsets as off, Game, PersonalSkill, PERSONAL_SKILL_TITLES};
use ctw_memory::MemorySource;
use std::collections::BTreeSet;

pub const MAX_SLOTS: usize = 3;
const PREV_ADD: u32 = 24;
const BYTES: usize = off::RECORD_SIZE as usize;
type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub id: String,
    pub value: f32,
}

pub fn choices<'a>(rows: impl IntoIterator<Item = (&'a str, f64)>) -> Result<Vec<Choice>> {
    let mut out = Vec::new();
    for (id, value) in rows {
        let id = id.trim().to_ascii_lowercase();
        if out.len() >= MAX_SLOTS {
            return Err("个人技能最多选择 3 项".into());
        }
        if !value.is_finite()
            || !(0.0..=100_000.).contains(&value)
            || !PERSONAL_SKILL_TITLES.iter().any(|&(key, _)| key == id)
            || out.iter().any(|s: &Choice| s.id == id)
        {
            return Err("个人技能类型、数值或重复选择无效".into());
        }
        out.push(Choice {
            id,
            value: value as f32,
        });
    }
    Ok(out)
}

#[derive(Debug, PartialEq)]
pub struct Snapshot {
    worker: u32,
    header: [u32; 3],
    image: Vec<u8>,
    pub skills: Vec<PersonalSkill>,
    progress: Vec<f32>,
}
impl Snapshot {
    pub fn capacity(&self) -> usize {
        ((self.header[2] - self.header[0]) as usize / BYTES).min(MAX_SLOTS)
    }
    pub fn matches(&self, rows: &[Choice]) -> bool {
        self.skills.len() == rows.len()
            && self
                .skills
                .iter()
                .zip(rows)
                .all(|(a, b)| a.id == b.id && a.value == b.value)
    }
    /// The baseline belongs to the skill ID, not its position or the resident's
    /// current displayed level. Only expose values decoded from this snapshot.
    pub fn skills_with_progress(&self) -> impl Iterator<Item = (&PersonalSkill, f32)> {
        self.skills.iter().zip(self.progress.iter().copied())
    }
    pub fn revision_bytes(&self) -> Vec<u8> {
        let mut result = self.worker.to_le_bytes().to_vec();
        result.extend(pack(self.header));
        for (skill, progress) in self.skills_with_progress() {
            result.extend_from_slice(skill.id.as_bytes());
            result.push(0);
            result.extend(skill.value.to_le_bytes());
            result.extend(progress.to_le_bytes());
        }
        result
    }
    fn row(&self, n: usize) -> &[u8] {
        &self.image[n * BYTES..(n + 1) * BYTES]
    }
    pub fn example(&self) -> Option<Example> {
        self.skills
            .first()
            .map(|_| Example(self.row(0).try_into().unwrap()))
    }
}
#[derive(Clone)]
pub struct Example([u8; BYTES]);
fn pack(h: [u32; 3]) -> Vec<u8> {
    h.into_iter().flat_map(u32::to_le_bytes).collect()
}

/// A snapshot of one detached Skills::m_skills list. Only a copy made by
/// the game may cross the ownership boundary into a resident.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotBuffer {
    vector: [u32; 3],
    bytes: Vec<u8>,
}
impl SlotBuffer {
    pub fn empty(&self) -> bool {
        self.vector == [0; 3]
    }
    pub fn count(&self) -> usize {
        self.bytes.len() / BYTES
    }
    pub fn matches(&self, snapshot: &Snapshot) -> bool {
        self.vector == snapshot.header && self.bytes == snapshot.image
    }
    fn row(&self, i: usize) -> &[u8] {
        &self.bytes[i * BYTES..(i + 1) * BYTES]
    }
    pub fn example(&self) -> Option<Example> {
        (self.count() > 0).then(|| Example(self.row(0).try_into().unwrap()))
    }
}

/// Reject a missing/partial list and all aliases, including unused capacity
/// of other residents and the whole temporary Skills object itself.
fn span(v: [u32; 3]) -> Result<(u32, u32)> {
    let [a, b, c] = v;
    if v == [0; 3] {
        return Ok((0, 0));
    }
    if a < 0x10000
        || a % 4 != 0
        || c >= 0xfff00000
        || a > b
        || b > c
        || a == c
        || (c - a) % off::RECORD_SIZE != 0
        || (b - a) % off::RECORD_SIZE != 0
        || (c - a) / off::RECORD_SIZE > off::MAX_COUNT
        || (b - a) / off::RECORD_SIZE > MAX_SLOTS as u32
    {
        return Err("个人技能列表范围无效".into());
    }
    Ok((a, c))
}

impl<M: MemorySource> Game<'_, M> {
    pub fn detached_skill_list(&self, header: u32, workers: &[u32]) -> Result<SlotBuffer> {
        if self.reads.steam != Some(ctw_memory::STEAM_27594712)
            || !(0x10008..0xffef0000).contains(&header)
            || header % 4 != 0
            || workers.is_empty()
        {
            return Err("无法核对技能列表归属".into());
        }
        let raw = self
            .peek_bytes(header, 12)
            .filter(|v| v.len() == 12)
            .ok_or("技能列表无法读取")?;
        let vector =
            std::array::from_fn(|i| u32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap()));
        let (begin, limit) = span(vector)?;
        let temp = header - 8;
        let overlaps =
            |lo: u32, hi: u32| (begin < hi && lo < limit) || (temp < hi && lo < header + 12);
        if begin < header + 12 && temp < limit {
            return Err("技能列表与临时记录重叠".into());
        }
        for &worker in workers {
            if !(0x10000..0xffef0000).contains(&worker)
                || overlaps(worker, worker + off::V1_VECTOR + 12)
            {
                return Err("技能列表与居民记录重叠".into());
            }
            let (b, e, c, _) = self.skill_vector(worker).ok_or("无法核对居民的技能列表")?;
            span([b, e, c])?;
            if overlaps(b, c) {
                return Err("其他居民仍在使用该技能列表".into());
            }
        }
        let bytes = if vector[1] == begin {
            Vec::new()
        } else {
            self.peek_bytes(begin, (vector[1] - begin) as usize)
                .filter(|buf| buf.len() == (vector[1] - begin) as usize)
                .ok_or("临时技能记录无法读取")?
        };
        Ok(SlotBuffer { vector, bytes })
    }

    /// Validate every newly created game value, including the baseline.
    pub fn verify_personal_draft(
        &mut self,
        draft: &SlotBuffer,
        wanted: &[Choice],
        nodes: &[(&str, u32)],
    ) -> Result<()> {
        if draft.count() != wanted.len()
            || wanted.is_empty()
            || wanted.len() > MAX_SLOTS
            || draft.vector[2] - draft.vector[0] > off::RECORD_SIZE * MAX_SLOTS as u32
        {
            return Err("游戏未完整建立所选的个人技能".into());
        }
        for (i, skill) in wanted.iter().enumerate() {
            let row = draft.row(i);
            let node = u32::from_le_bytes(row[..4].try_into().unwrap());
            let address = draft.vector[0] + i as u32 * off::RECORD_SIZE;
            if !nodes.iter().any(|(k, p)| *k == skill.id && *p == node)
                || self.personal_node_id(node) != skill.id
                || self.peek_bytes(address, BYTES).as_deref() != Some(row)
                || [off::VALUE_OFF, PREV_ADD].into_iter().any(|at| {
                    self.read_secure_float(address + at, 0., 100000., 0.10) != Some(skill.value)
                })
            {
                return Err(format!(
                    "第 {} 项的个人技能或初始进度未确认，保留原技能",
                    i + 1
                ));
            }
        }
        Ok(())
    }
}

impl<M: MemorySource> Game<'_, M> {
    pub fn personal_slots(&mut self, worker: u32) -> Result<Snapshot> {
        if self.reads.steam != Some(ctw_memory::STEAM_27594712) {
            return Err("当前版本未核对个人技能槽".into());
        }
        if !(0x10000..0xffef0000).contains(&worker) {
            return Err("居民信息无效".into());
        }
        let v = worker.checked_add(off::V1_VECTOR).ok_or("居民信息无效")?;
        let limit = self.peek_i32(v - 4).ok_or("无法确认技能槽上限")?;
        if limit != MAX_SLOTS as i32 {
            return Err(format!("该居民的技能上限为 {limit}，请刷新核对"));
        }
        let (b, e, c, n) = self.skill_vector(worker).ok_or("个人技能槽结构不完整")?;
        if n as usize > MAX_SLOTS
            || (c - b) % off::RECORD_SIZE != 0
            || (c - b) / off::RECORD_SIZE > off::MAX_COUNT
        {
            return Err("技能记录超出可编辑范围".into());
        }
        let image = if b == e {
            Vec::new()
        } else {
            self.peek_bytes(b, (e - b) as usize)
                .ok_or("个人技能记录不可读")?
        };
        let skills = self.read_personal_skills(worker)?;
        let progress = skills
            .iter()
            .map(|skill| {
                self.read_secure_float(skill.record + PREV_ADD, 0., 1_000_000., 0.10)
                    .ok_or("个人技能进度不可读，请重新读取")
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if self.skill_vector(worker) != Some((b, e, c, n))
            || skills.len() != n as usize
            || (!image.is_empty()
                && self.peek_bytes(b, image.len()).as_deref() != Some(image.as_slice()))
        {
            return Err("居民技能正在更新，请重新读取".into());
        }
        Ok(Snapshot {
            worker,
            header: [b, e, c],
            image,
            skills,
            progress,
        })
    }

    fn assemble(
        &self,
        old: &Snapshot,
        wanted: &[Choice],
        nodes: &[(&str, u32)],
        template: Option<&Example>,
        prepared: Option<&SlotBuffer>,
    ) -> Result<Vec<u8>> {
        choices(wanted.iter().map(|s| (s.id.as_str(), f64::from(s.value))))?;
        let mut records = Vec::new();
        let mut chosen = BTreeSet::new();
        for (position, skill) in wanted.iter().enumerate() {
            let existing = old.skills.iter().position(|r| r.id == skill.id);
            let row = match existing {
                Some(i) => old.row(i),
                None if prepared.is_some() => prepared.unwrap().row(position),
                None => &template.ok_or("未能确认新技能的记录格式")?.0,
            };
            let node = nodes
                .iter()
                .find(|(key, _)| *key == skill.id)
                .map(|x| x.1)
                .ok_or("本局未登记所选技能")?;
            if !chosen.insert(node) || self.personal_node_id(node) != skill.id {
                return Err("所选技能定义已更改，请重新读取".into());
            }
            if let Some(i) = existing {
                if old.row(i)[..4] != node.to_le_bytes() {
                    return Err("技能表已更换，未执行保存".into());
                }
            }
            records.extend(node.to_le_bytes());
            records.extend_from_slice(&row[4..]);
        }
        // Prepare new values in an isolated image using the same game value
        // adapter as the single-skill editor. No partial rows reach the game.
        if records.is_empty() {
            return Ok(records);
        }
        let size = records.len();
        let mut draft = ctw_memory::MockMemory::new();
        const FIRST: u32 = 0x10000;
        draft.map(FIRST, records);
        let mut edit = Game::new(&mut draft, 0);
        for (i, skill) in wanted.iter().enumerate() {
            let address = FIRST + i as u32 * off::RECORD_SIZE;
            let current = old.skills.iter().find(|r| r.id == skill.id);
            if current.is_none() && prepared.is_some() {
                continue;
            }
            if current.is_none() {
                edit.write_secure_float(address + PREV_ADD, skill.value)
                    .ok_or("无法初始化技能进度")?;
            }
            if current.is_none_or(|r| r.value != skill.value) {
                edit.write_secure_float(address + off::VALUE_OFF, skill.value)
                    .ok_or("无法设置技能数值")?;
            }
        }
        draft.read(FIRST, size).map_err(|e| e.to_string())
    }

    /// Caller holds the world and resident lock and a single paused frame.
    /// Ownership of a verified game allocation changes only on success.
    pub fn save_personal_slots(
        &mut self,
        old: &Snapshot,
        wanted: &[Choice],
        nodes: &[(&str, u32)],
        template: Option<&Example>,
        stage: Option<u32>,
    ) -> Result<Snapshot> {
        if self.personal_slots(old.worker)? != *old {
            return Err("个人技能已变化，请重新打开".into());
        }
        if old.matches(wanted) {
            return self.personal_slots(old.worker);
        }
        let header = old.worker + off::V1_VECTOR;
        let [b, _, c] = old.header;
        let growth = wanted.len() > old.capacity();
        let buffer = if growth {
            let h = stage.ok_or("无法取得独立技能列表，原技能未改动")?;
            let prepared = self.detached_skill_list(h, &[old.worker])?;
            let [a, end, limit] = prepared.vector;
            if a == 0
                || (limit - a) / off::RECORD_SIZE > MAX_SLOTS as u32
                || ((limit - a) / off::RECORD_SIZE) < wanted.len() as u32
            {
                return Err("技能预留空间不可独立使用".into());
            }
            if end != a {
                self.verify_personal_draft(&prepared, wanted, nodes)?;
            }
            Some((h, prepared))
        } else {
            if stage.is_some() {
                return Err("当前技能列表无需更换".into());
            }
            None
        };
        let own = old.example();
        let rows = self.assemble(
            old,
            wanted,
            nodes,
            own.as_ref().or(template),
            buffer.as_ref().map(|(_, b)| b).filter(|s| s.count() != 0),
        )?;
        let (dest, limit, swap) = match &buffer {
            Some((h, slots)) => (
                slots.vector[0],
                slots.vector[2],
                Some((*h, pack(slots.vector))),
            ),
            None => (b, c, None),
        };
        let previous = if rows.is_empty() {
            Vec::new()
        } else {
            self.peek_bytes(dest, rows.len())
                .ok_or("无法备份技能记录")?
        };
        let target = [dest, dest + rows.len() as u32, limit];
        let commit = (|| -> Result<Snapshot> {
            if !rows.is_empty() && previous != rows {
                self.poke_bytes(dest, &rows).map_err(|e| e.to_string())?;
            }
            if let Some((h, _)) = &swap {
                self.poke_bytes(*h, &pack(old.header))
                    .map_err(|e| e.to_string())?;
                if self.peek_bytes(*h, 12) != Some(pack(old.header)) {
                    return Err("原有技能空间交接未确认".into());
                }
            }
            if target != old.header {
                self.poke_bytes(header, &pack(target))
                    .map_err(|e| e.to_string())?;
            }
            let now = self.personal_slots(old.worker)?;
            if now.header != target || now.image != rows || !now.matches(wanted) {
                return Err("个人技能读回与所选内容不同".into());
            }
            Ok(now)
        })();
        if let Err(reason) = commit {
            let mut restored = true;
            if target != old.header {
                restored &= self.poke_bytes(header, &pack(old.header)).is_ok();
            }
            if let Some((h, original)) = swap {
                restored &= self.poke_bytes(h, &original).is_ok()
                    && self.peek_bytes(h, 12) == Some(original);
            }
            if !rows.is_empty() && rows != previous {
                restored &= self.poke_bytes(dest, &previous).is_ok()
                    && self.peek_bytes(dest, previous.len()) == Some(previous);
            }
            restored &= self
                .personal_slots(old.worker)
                .is_ok_and(|after| after == *old);
            return Err(format!(
                "{reason}，{}",
                if restored {
                    "已恢复原技能"
                } else {
                    "技能恢复未确认，请核对居民"
                }
            ));
        }
        commit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_memory::{MemError, MockMemory, STEAM_27594712};
    const WORKER: u32 = 0x20000;
    const V: u32 = WORKER + off::V1_VECTOR;
    const ACTIVE: u32 = 0x22000;
    const STAGE: u32 = 0x23000;
    const RESERVE: u32 = 0x24000;
    const NODES: [(&str, u32); 3] = [("miner", 0x25000), ("smith", 0x25100), ("cook", 0x25200)];

    struct Memory {
        mem: MockMemory,
        fail: Option<usize>,
        writes: usize,
    }
    impl MemorySource for Memory {
        fn read_build(&self) -> Option<u32> {
            Some(STEAM_27594712)
        }
        fn read(&self, a: u32, n: usize) -> ctw_memory::Result<Vec<u8>> {
            self.mem.read(a, n)
        }
        fn write(&mut self, a: u32, d: &[u8]) -> ctw_memory::Result<()> {
            self.writes += 1;
            if self.fail == Some(self.writes) {
                self.mem.write(a, &d[..d.len() / 2])?;
                return Err(MemError::Io("模拟写入中断".into()));
            }
            self.mem.write(a, d)
        }
    }
    fn fixture() -> Memory {
        let mut mem = MockMemory::new();
        mem.map(WORKER, vec![0; 0x900]);
        mem.map(ACTIVE, vec![0x37; BYTES]);
        mem.map(STAGE, pack([RESERVE, RESERVE, RESERVE + 132]));
        mem.map(RESERVE, vec![0xa1; 132]);
        mem.write(V - 4, &3u32.to_le_bytes()).unwrap();
        mem.write(V, &pack([ACTIVE, ACTIVE + 44, ACTIVE + 44]))
            .unwrap();
        for (name, node) in NODES {
            mem.map(node, vec![0u8; 0x100]);
            mem.write(node, &(node + 8).to_le_bytes()).unwrap();
            mem.write(node + 8 + off::DEF_ID_OFF, name.as_bytes())
                .unwrap();
        }
        mem.write(ACTIVE, &NODES[0].1.to_le_bytes()).unwrap();
        let mut game = Game::new(&mut mem, 0);
        game.write_secure_float(ACTIVE + 4, 7.25).unwrap();
        game.write_secure_float(ACTIVE + 24, 1.75).unwrap();
        Memory {
            mem,
            fail: None,
            writes: 0,
        }
    }
    fn all() -> Vec<Choice> {
        choices([(" SMITH ", 10.0), ("miner", 7.25), ("cook", 0.)]).unwrap()
    }

    fn with_native_draft(list: &[Choice]) -> Memory {
        let mut m = fixture();
        let mut game = Game::new(&mut m.mem, 0);
        let end = RESERVE + (BYTES * list.len()) as u32;
        game.poke_bytes(STAGE, &pack([RESERVE, end, end])).unwrap();
        for (n, item) in list.iter().enumerate() {
            let record = RESERVE + n as u32 * off::RECORD_SIZE;
            let node = NODES.iter().find(|v| v.0 == item.id).unwrap().1;
            game.poke_bytes(record, &node.to_le_bytes()).unwrap();
            for value in [off::VALUE_OFF, PREV_ADD] {
                game.write_secure_float(record + value, item.value).unwrap();
            }
        }
        m
    }
    #[test]
    fn adopts_two_and_three_initialized_skills_preserving_progress_and_native_records() {
        for n in 2..=3 {
            let wanted = all();
            let list = &wanted[..n];
            let mut m = with_native_draft(list);
            let mut g = Game::new(&mut m, 0);
            let old = g.personal_slots(WORKER).unwrap();
            let draft = g.detached_skill_list(STAGE, &[WORKER]).unwrap();
            g.verify_personal_draft(&draft, list, &NODES).unwrap();
            let next = g
                .save_personal_slots(&old, list, &NODES, None, Some(STAGE))
                .unwrap();
            assert_eq!(next.capacity(), n);
            assert!(next.matches(list));
            assert_eq!(next.row(1), old.row(0));
            assert_eq!(next.row(0), draft.row(0));
            assert!(g
                .detached_skill_list(STAGE, &[WORKER])
                .unwrap()
                .matches(&old));
            assert!(g.detached_skill_list(V, &[WORKER]).is_err());
        }
    }
    #[test]
    fn prepared_list_supports_a_first_skill_without_borrowing_a_resident() {
        let chosen = choices([("cook", 75.25)]).unwrap();
        let mut m = with_native_draft(&chosen);
        let mut g = Game::new(&mut m, 0);
        g.poke_bytes(V, &pack([0; 3])).unwrap();
        let old = g.personal_slots(WORKER).unwrap();
        let next = g
            .save_personal_slots(&old, &chosen, &NODES, None, Some(STAGE))
            .unwrap();
        assert!(next.matches(&chosen));
        assert!(g.detached_skill_list(STAGE, &[WORKER]).unwrap().empty());
    }
    #[test]
    fn rejects_displaced_skill_or_wrong_baseline_and_foreign_capacity() {
        for offset in [0, 4, 24] {
            let mut m = with_native_draft(&all());
            let mut g = Game::new(&mut m, 0);
            let old = g.personal_slots(WORKER).unwrap();
            if offset == 0 {
                g.poke_bytes(RESERVE, &NODES[0].1.to_le_bytes()).unwrap();
            } else {
                g.write_secure_float(RESERVE + offset, 17.).unwrap();
            }
            assert!(g
                .save_personal_slots(&old, &all(), &NODES, None, Some(STAGE))
                .is_err());
            assert_eq!(g.personal_slots(WORKER).unwrap(), old);
        }
        let other = 0x2c000;
        let mut m = with_native_draft(&all());
        m.mem.map(other, vec![0; 0x900]);
        let mut g = Game::new(&mut m, 0);
        g.poke_bytes(
            other + off::V1_VECTOR,
            &pack([RESERVE + 44, RESERVE + 44, RESERVE + 88]),
        )
        .unwrap();
        assert!(g.detached_skill_list(STAGE, &[WORKER, other]).is_err());
        assert!(g.detached_skill_list(STAGE, &[]).is_err());
    }
    #[test]
    fn partial_transfer_of_prepared_skills_restores_the_resident_and_game_list() {
        for fail in 1..=3 {
            let mut m = with_native_draft(&all());
            m.fail = Some(fail);
            let original = m.mem.snapshot();
            let mut g = Game::new(&mut m, 0);
            let old = g.personal_slots(WORKER).unwrap();
            let err = g
                .save_personal_slots(&old, &all(), &NODES, None, Some(STAGE))
                .unwrap_err();
            assert!(err.contains("已恢复"), "{err}");
            assert_eq!(m.mem.snapshot(), original);
        }
    }
    #[test]
    fn grows_moves_deletes_and_reuses_empty_without_carrying_experience() {
        let mut m = fixture();
        let mut g = Game::new(&mut m, 0);
        let start = g.personal_slots(WORKER).unwrap();
        let seed = start.example().unwrap();
        let after = g
            .save_personal_slots(&start, &all(), &NODES, None, Some(STAGE))
            .unwrap();
        assert_eq!(after.capacity(), 3);
        assert_eq!(after.row(1), start.row(0));
        assert_eq!(g.peek_bytes(STAGE, 12), Some(pack(start.header)));
        for (i, x) in [10., 1.75, 0.].into_iter().enumerate() {
            assert_eq!(
                g.read_secure_float(after.skills[i].record + 24, 0., 10., 0.001),
                Some(x)
            );
        }
        let only = choices([("cook", 100000.)]).unwrap();
        let one = g
            .save_personal_slots(&after, &only, &NODES, None, None)
            .unwrap();
        assert_eq!(one.skills[0].value, 100000.);
        let empty = g
            .save_personal_slots(&one, &[], &NODES, None, None)
            .unwrap();
        assert_eq!(empty.capacity(), 3);
        assert!(empty.skills.is_empty());
        let again = g
            .save_personal_slots(&empty, &all(), &NODES, Some(&seed), None)
            .unwrap();
        assert!(again.matches(&all()));
    }
    #[test]
    fn progress_alone_invalidates_an_open_editor_and_invalid_progress_is_not_zero() {
        let mut m = fixture();
        let mut g = Game::new(&mut m, 0);
        let before = g.personal_slots(WORKER).unwrap();
        g.write_secure_float(ACTIVE + PREV_ADD, 0.).unwrap();
        let after = g.personal_slots(WORKER).unwrap();
        assert_eq!(before.skills, after.skills);
        assert_ne!(before.revision_bytes(), after.revision_bytes());
        assert_eq!(after.skills_with_progress().next().unwrap().1, 0.);
        assert!(g
            .save_personal_slots(&before, &[], &NODES, None, None)
            .is_err());
        assert_eq!(g.personal_slots(WORKER).unwrap(), after);
        for bad in [f32::NAN, f32::INFINITY, -1., 1_000_001.] {
            g.write_secure_float(ACTIVE + PREV_ADD, bad).unwrap();
            assert!(g.personal_slots(WORKER).is_err());
        }
    }
    #[test]
    fn reorder_and_edit_after_reopening_preserve_progress_by_id() {
        let mut m = with_native_draft(&all());
        let original = {
            let mut g = Game::new(&mut m, 0);
            let old = g.personal_slots(WORKER).unwrap();
            g.save_personal_slots(&old, &all(), &NODES, None, Some(STAGE))
                .unwrap()
        };
        // Reopen without retaining any editor-side example or row addresses.
        let mut g = Game::new(&mut m, 0);
        let old = g.personal_slots(WORKER).unwrap();
        let order = choices([("cook", 0.), ("smith", 10.), ("miner", 7.25)]).unwrap();
        let moved = g
            .save_personal_slots(&old, &order, &NODES, None, None)
            .unwrap();
        for (i, previous) in [2, 0, 1].into_iter().enumerate() {
            assert_eq!(moved.row(i), original.row(previous));
        }
        let edited = choices([("miner", 0.), ("cook", 31.5), ("smith", 75.25)]).unwrap();
        let now = g
            .save_personal_slots(&moved, &edited, &NODES, None, None)
            .unwrap();
        assert!(now.matches(&edited));
        assert_eq!(
            now.skills_with_progress()
                .map(|(s, p)| (s.id.as_str(), p))
                .collect::<Vec<_>>(),
            [("miner", 1.75), ("cook", 0.), ("smith", 10.)]
        );
        for (i, previous) in [1, 2, 0].into_iter().enumerate() {
            assert_eq!(
                &now.row(i)[PREV_ADD as usize..],
                &original.row(previous)[PREV_ADD as usize..]
            );
        }
    }
    #[test]
    fn cleared_capacity_can_reuse_a_fresh_game_example_after_tool_restart() {
        let selected = choices([("smith", 0.), ("miner", 75.25)]).unwrap();
        let mut m = with_native_draft(&selected);
        {
            let mut g = Game::new(&mut m, 0);
            let before = g.personal_slots(WORKER).unwrap();
            let now = g
                .save_personal_slots(&before, &selected, &NODES, None, Some(STAGE))
                .unwrap();
            g.save_personal_slots(&now, &[], &NODES, None, None)
                .unwrap();
        }
        let mut g = Game::new(&mut m, 0);
        let empty = g.personal_slots(WORKER).unwrap();
        assert_eq!(empty.capacity(), 2);
        assert!(empty.example().is_none());
        let desired = choices([("cook", 0.), ("smith", 7.25)]).unwrap();
        let mut fresh = with_native_draft(&desired);
        let mut game = Game::new(&mut fresh, 0);
        let draft = game.detached_skill_list(STAGE, &[WORKER]).unwrap();
        game.verify_personal_draft(&draft, &desired, &NODES)
            .unwrap();
        let now = g
            .save_personal_slots(&empty, &desired, &NODES, draft.example().as_ref(), None)
            .unwrap();
        assert_eq!(now.header[0], empty.header[0]);
        assert!(now.matches(&desired));
        assert_eq!(now.progress, [0., 7.25]);
    }
    #[test]
    fn read_errors_are_not_empty_and_invalid_headers_cannot_be_saved() {
        let mut m = fixture();
        let mut g = Game::new(&mut m, 0);
        assert!(g.read_personal_skills(0x88000).is_err());
        g.poke_bytes(V, &pack([ACTIVE, ACTIVE + 44, ACTIVE + 45]))
            .unwrap();
        assert!(g.personal_slots(WORKER).is_err());
    }
    #[test]
    fn rejects_stale_values_bad_definitions_and_missing_capacity() {
        let mut m = fixture();
        let mut g = Game::new(&mut m, 0);
        let before = g.personal_slots(WORKER).unwrap();
        let next = choices([("cook", 75.)]).unwrap();
        assert!(g
            .save_personal_slots(&before, &all(), &NODES, None, None)
            .is_err());
        let bad = [("cook", NODES[1].1)];
        assert!(g
            .save_personal_slots(&before, &next, &bad, None, None)
            .is_err());
        let changed = g
            .save_personal_slots(&before, &next, &NODES, None, None)
            .unwrap();
        assert_eq!(changed.skills[0].title, "烹饪");
        assert_eq!(changed.skills[0].value, 75.);
        assert!(g
            .save_personal_slots(&before, &all(), &NODES, None, Some(STAGE))
            .is_err());
        assert_eq!(changed, g.personal_slots(WORKER).unwrap());
    }
    #[test]
    fn transaction_rolls_back_partial_rows_and_both_owners() {
        for fail in 1..=3 {
            let mut m = fixture();
            m.fail = Some(fail);
            let snapshot = m.mem.snapshot();
            let mut g = Game::new(&mut m, 0);
            let before = g.personal_slots(WORKER).unwrap();
            let err = g
                .save_personal_slots(&before, &all(), &NODES, None, Some(STAGE))
                .unwrap_err();
            assert!(err.contains("已恢复"), "{err}");
            assert_eq!(snapshot, m.mem.snapshot());
        }
    }
    #[test]
    fn empty_header_accepts_three_slots_but_overlapping_buffers_fail() {
        let mut m = fixture();
        let mut g = Game::new(&mut m, 0);
        let original = g.personal_slots(WORKER).unwrap();
        let example = original.example();
        assert!(g
            .save_personal_slots(&original, &all(), &NODES, None, Some(V))
            .is_err());
        g.poke_bytes(V, &[0; 12]).unwrap();
        let empty = g.personal_slots(WORKER).unwrap();
        assert!(g
            .save_personal_slots(&empty, &all(), &NODES, None, Some(STAGE))
            .is_err());
        assert!(g
            .save_personal_slots(&empty, &all(), &NODES, example.as_ref(), Some(STAGE))
            .unwrap()
            .matches(&all()));
    }
    #[test]
    fn validates_personal_slot_choices_before_work() {
        for bad in [-0.01, 100000.01, f64::INFINITY, f64::NAN] {
            assert!(choices([("cook", bad)]).is_err());
        }
        assert!(choices([("cOok", 3.), (" COOK ", 4.)]).is_err());
        assert!(choices([("random", 1.)]).is_err());
        assert!(choices([("cook", 0.), ("miner", 1.), ("smith", 2.), ("mage", 3.)]).is_err());
        assert!(choices([]).unwrap().is_empty());
    }
}
