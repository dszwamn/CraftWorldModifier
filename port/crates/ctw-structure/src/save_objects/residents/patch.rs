//! Build one set of changes in original coordinates for the entire roster.
//! Only known string/skill spans and their verified downstream links may move.
//! Map and inventory edits may be overlaid later only at disjoint positions.
use super::super::relocation::Layout;
use super::{after_auxiliary_grid, decode, save_map, world_records, Resident, Result, SLOT_KEYS};
use std::ops::Range;

#[derive(Debug)]
struct Edit {
    old_at: usize,
    new_at: usize,
    old: Vec<u8>,
    new: Vec<u8>,
}
impl Edit {
    fn end(&self) -> usize {
        self.old_at + self.old.len()
    }
    fn delta(&self) -> isize {
        (self.new_at + self.new.len()) as isize - self.end() as isize
    }
}

fn shifted(pos: usize, edits: &[Edit]) -> Result<usize> {
    let i = edits.partition_point(|e| e.end() <= pos);
    if edits.get(i).is_some_and(|s| s.old_at < pos) {
        return Err("记录边界落入居民修改范围");
    }
    let delta = i.checked_sub(1).map(|k| edits[k].delta()).unwrap_or(0);
    pos.checked_add_signed(delta).ok_or("居民记录位置异常")
}

fn layout(data: &[u8]) -> Result<Layout> {
    let (map, cells) = save_map::decode_located(data)?;
    let (w, h) = (map.width, map.height);
    let (_, _, pos) = world_records(data, after_auxiliary_grid(&map, cells)?, w, h)?;
    Layout::read(data, pos, w, h)
}

#[derive(Debug)]
pub struct RosterPatch {
    edits: Vec<Edit>,
    before: usize,
    after: usize,
}

impl RosterPatch {
    fn reference<'a>(rows: &'a [Resident], id: &str) -> Result<&'a super::Skill> {
        let mut refs = rows.iter().flat_map(|r| &r.skills).filter(|s| s.id == id);
        let sample = refs.next().ok_or("同一存档内没有可参考的同名技能")?;
        if refs.any(|s| s.companion.to_bits() != sample.companion.to_bits()) {
            return Err("同一存档内该技能的附属值不一致");
        }
        Ok(sample)
    }

    pub fn skill_reference(rows: &[Resident], id: &str) -> Result<()> {
        Self::reference(rows, id).map(|_| ())
    }

    /// An added skill inherits only the second value of the same skill in
    /// this world. Conflicting or absent evidence leaves the plan unexportable.
    pub fn personal(
        raw: &[u8],
        serial: u32,
        gear: &[(&str, &str, &str)],
        changes: &[(&str, Option<f32>, Option<f32>)],
    ) -> Result<Self> {
        let mut rows = decode(raw)?;
        let mut row = rows
            .iter()
            .find(|r| r.serial == serial)
            .cloned()
            .ok_or("原档中找不到该居民")?;
        row.editable()?;
        if !gear.is_empty() {
            super::gear::stage(&mut row, gear)?;
        }
        let mut seen = std::collections::BTreeSet::new();
        for &(id, before, after) in changes {
            if !seen.insert(id.to_ascii_lowercase())
                || before == after
                || after.is_some_and(|n| !(0.0..=100000.).contains(&n))
            {
                return Err("技能重复、没有变化或数值越界");
            }
            let old = row.skills.iter().position(|s| s.id == id);
            if old.map(|i| row.skills[i].value.to_bits()) != before.map(f32::to_bits) {
                return Err("原技能记录已经变化");
            }
            match (old, after) {
                (Some(i), Some(value)) => row.skills[i].value = value,
                (Some(i), None) => {
                    row.skills.remove(i);
                }
                (None, Some(value)) => {
                    let mut sample = Self::reference(&rows, id)?.clone();
                    sample.value = value;
                    row.skills.push(sample);
                }
                _ => return Err("原居民没有这项技能"),
            }
        }
        *rows.iter_mut().find(|r| r.serial == serial).unwrap() = row;
        Self::between(raw, &rows)
    }

    fn add(&mut self, data: &[u8], span: Range<usize>, new: Vec<u8>) -> Result<()> {
        let old = data.get(span.clone()).ok_or("居民记录范围不完整")?;
        if old == new {
            return Ok(());
        }
        if self
            .edits
            .last()
            .is_some_and(|prev| prev.end() > span.start)
        {
            return Err("居民记录发生重叠");
        }
        let new_at = shifted(span.start, &self.edits)?;
        self.edits.push(Edit {
            old_at: span.start,
            new_at,
            old: old.to_vec(),
            new,
        });
        Ok(())
    }

    /// Each expected resident comes from a validated individual copy. Their
    /// byte positions can differ. Only positions from the original are used.
    pub fn between(raw: &[u8], expected: &[Resident]) -> Result<Self> {
        let before = decode(raw)?;
        if before.len() != expected.len() {
            return Err("居民人数与原档不符");
        }
        let mut patch = Self {
            edits: vec![],
            before: raw.len(),
            after: raw.len(),
        };
        for (a, b) in before.iter().zip(expected) {
            if a.hero != b.hero
                || (a.hero.is_some() && a != b)
                || a.serial != b.serial
                || b.equipment.len() != SLOT_KEYS.len()
                || a.companions != b.companions
                || a.equipment
                    .iter()
                    .zip(&b.equipment)
                    .any(|((k, x), (key, y))| k != key || (x != y && a.reserved_slot(k)))
            {
                return Err("居民身份或受保护装备发生变化");
            }
            if a.equipment != b.equipment {
                if a.encode_gear()? != raw[a.equipment_span.clone()] {
                    return Err("无法无损还原原装备表");
                }
                patch.add(raw, a.equipment_span.clone(), b.encode_gear()?)?;
            }
            if a.skills != b.skills {
                if a.encode_skills()? != raw[a.skill_span.clone()] {
                    return Err("无法无损还原原技能表");
                }
                patch.add(raw, a.skill_span.clone(), b.encode_skills()?)?;
            }
        }
        if patch.edits.is_empty() {
            return Err("居民清单没有实际变化");
        }
        let displaced = patch.edits.iter().any(|e| e.old.len() != e.new.len());
        let structure = if displaced { Some(layout(raw)?) } else { None };
        patch.after = shifted(raw.len(), &patch.edits)?;
        let mut target_links = Vec::new();
        if let Some(original) = &structure {
            let mut boundaries = Vec::new();
            for &at in &original.links {
                let old = &raw[at..at + 4];
                let end = u32::from_le_bytes(old.try_into().unwrap()) as usize;
                let new_at = shifted(at, &patch.edits)?;
                let new_end = shifted(end, &patch.edits)?;
                if end < at + 4 || end > raw.len() || new_end.checked_sub(new_at) != Some(end - at)
                {
                    return Err("居民清单与已有记录交叉");
                }
                target_links.push(new_at);
                if at != new_at {
                    let new = u32::try_from(new_end).map_err(|_| "居民副本超过文件长度限制")?;
                    boundaries.push(Edit {
                        old_at: at,
                        new_at,
                        old: old.to_vec(),
                        new: new.to_le_bytes().to_vec(),
                    });
                }
            }
            patch.edits.extend(boundaries);
            patch.edits.sort_by_key(|e| e.old_at);
        }
        let copy = patch.apply(raw)?;
        if let Some(original) = structure {
            let other = layout(&copy)?;
            if other.links != target_links
                || original.creatures != other.creatures
                || original.globals != other.globals
                || original.fields != other.fields
                || original.journal != other.journal
                || other.residents != expected
            {
                return Err("重读居民、任务、世界对象或边界与副本计划不一致");
            }
        } else if decode(&copy)? != expected {
            return Err("重读居民副本与计划不一致");
        }
        if patch.revert(&copy)? != raw {
            return Err("居民副本逐字节回退失败");
        }
        Ok(patch)
    }

    pub fn changed_bytes(&self) -> usize {
        self.edits
            .iter()
            .map(|e| {
                e.old.iter().zip(&e.new).filter(|(a, b)| a != b).count()
                    + e.old.len().abs_diff(e.new.len())
            })
            .sum()
    }

    pub fn translate(&self, pos: usize) -> Result<usize> {
        if pos >= self.before {
            return Err("记录超过原档长度");
        }
        shifted(pos, &self.edits)
    }

    fn rebuild(&self, data: &[u8], back: bool) -> Result<Vec<u8>> {
        let (before, after) = if back {
            (self.after, self.before)
        } else {
            (self.before, self.after)
        };
        if data.len() != before {
            return Err("居民副本的文件长度已变化");
        }
        let mut cursor = 0;
        let mut out = Vec::with_capacity(after);
        for e in &self.edits {
            let (at, to, old, new) = if back {
                (e.new_at, e.old_at, &e.new, &e.old)
            } else {
                (e.old_at, e.new_at, &e.old, &e.new)
            };
            out.extend_from_slice(data.get(cursor..at).ok_or("居民记录相互重叠")?);
            cursor = at + old.len();
            if out.len() != to || data.get(at..cursor) != Some(old.as_slice()) {
                return Err("居民记录与其他变更冲突");
            }
            out.extend_from_slice(new);
        }
        out.extend_from_slice(&data[cursor..]);
        if out.len() != after {
            return Err("重建后的居民副本长度不一致");
        }
        Ok(out)
    }
    pub fn apply(&self, data: &[u8]) -> Result<Vec<u8>> {
        self.rebuild(data, false)
    }
    pub fn revert(&self, data: &[u8]) -> Result<Vec<u8>> {
        self.rebuild(data, true)
    }
}

impl Resident {
    fn encode_skills(&self) -> Result<Vec<u8>> {
        if self.skills.len() > 32 {
            return Err("居民技能数量超过上限");
        }
        let mut out = (self.skills.len() as u32).to_le_bytes().to_vec();
        for skill in &self.skills {
            if skill.id.is_empty()
                || skill.id.len() > 127
                || !skill
                    .id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
                || !(0.0..=1_000_000.).contains(&skill.value)
                || !(0.0..=1_000_000.).contains(&skill.companion)
            {
                return Err("居民技能记录无效");
            }
            out.extend(skill.value.to_le_bytes());
            out.extend(skill.companion.to_le_bytes());
            out.extend((skill.id.len() as u32 + 1).to_le_bytes());
            out.extend(skill.id.as_bytes());
            out.push(0);
        }
        out.extend(1f32.to_le_bytes());
        Ok(out)
    }
}
