//! Independent save edits. A changed level and its cumulative experience
//! form one transaction. The standard progression can also be verified
//! offline when reopening an archive without a local game installation.
use super::{json, save_table, Action, Changes, ClockAndMana, Edit, Field, Frame, Result, Value};
use crate::{
    read_u32_at,
    xp_control::{self, XpState},
};
use Field::*;

pub(super) const SKILLS: [Field; 4] = [Production, Hardening, Magic, Education];
pub(super) const LEVELS: [i32; 40] = [
    0, 100, 500, 1250, 2500, 5000, 10000, 20000, 40000, 80000, 160000, 320000, 640000, 998400,
    1630720, 2452736, 3521357, 4910564, 6716533, 9064293, 12116381, 16084095, 21242123, 27947561,
    36664629, 47996817, 62728662, 81880061, 106776880, 139142743, 181218366, 235916676, 307024479,
    399464623, 519636810, 675860653, 878951649, 1142969944, 1486193727, 1932384645,
];

pub(super) fn standard_levels() -> bool {
    let Some(root) = crate::local_data::file_root() else {
        return false;
    };
    let Ok(text) = std::fs::read_to_string(root.join("data/char_levels.txt")) else {
        return false;
    };
    let mut lines = text
        .trim_start_matches('\u{feff}')
        .lines()
        .filter(|s| !s.trim().is_empty());
    LEVELS
        .iter()
        .map(|&n| n as u32)
        .chain([2512432838u32])
        .enumerate()
        .all(|(i, xp)| {
            let mut words = lines.next().unwrap_or("").split_whitespace();
            words.next().and_then(|v| v.parse::<usize>().ok()) == Some(i + 1)
                && words.next().and_then(|v| v.parse::<u32>().ok()) == Some(xp)
        })
}

impl Field {
    pub(super) fn skill(self) -> Option<usize> {
        SKILLS.iter().position(|&s| s == self)
    }
    pub(super) fn grouped(self) -> bool {
        matches!(self, Level | Xp | Maximum)
    }
}

#[derive(Clone, Debug)]
pub(super) struct Experience {
    at: usize,
    pub level: i32,
    pub xp: i32,
}

fn level_at(xp: i32) -> i32 {
    LEVELS.partition_point(|&start| start <= xp) as i32
}

impl Experience {
    pub fn read(raw: &[u8], world: &Result<ClockAndMana>) -> Result<Self> {
        let table = save_table(raw, true)?;
        let at = table.last().ok_or("没有完整科技表")?.payload + 22;
        if !world.as_ref().map_err(Clone::clone)?.growth_matches(at)
            || read_u32_at(raw, at + 8) != Some(7)
            || raw[at + 12..at + 19].iter().any(|&v| v > 1)
            || read_u32_at(raw, at + 19) != Some(8)
            || raw[at + 23..at + 63].chunks_exact(5).any(|row| row[0] > 1)
        {
            return Err("科技与任务之间的等级记录格式未确认".into());
        }
        let level = read_u32_at(raw, at).ok_or("等级缺失")? as i32;
        let xp = read_u32_at(raw, at + 4).ok_or("累计经验缺失")? as i32;
        if xp < 0 || level_at(xp) != level {
            return Err(format!(
                "存档等级 {level} 和累计经验 {xp} 与标准表不符，保留两项原值"
            ));
        }
        Ok(Self { at, level, xp })
    }

    pub fn copy(&self, raw: &[u8], level: i32, xp: i32) -> Result<Vec<u8>> {
        if xp < 0
            || level_at(xp) != level
            || read_u32_at(raw, self.at) != Some(self.level as u32)
            || read_u32_at(raw, self.at + 4) != Some(self.xp as u32)
        {
            return Err("等级与累计经验不匹配或原值已变".into());
        }
        let mut out = raw.to_vec();
        out[self.at..self.at + 4].copy_from_slice(&level.to_le_bytes());
        out[self.at + 4..self.at + 8].copy_from_slice(&xp.to_le_bytes());
        Ok(out)
    }
}

fn target_xp(xp: i32, action: &Action) -> Result<i32> {
    let level = level_at(xp);
    let i = level as usize;
    let op = action.operation.as_str();
    let value = action.value;
    if matches!(op, "level_start" | "next" | "next_minus_one") != value.is_none()
        || value.is_some_and(|v| !v.is_finite() || (op != "progress" && v.fract() != 0.))
    {
        return Err("请核对等级、累计经验或进度参数".into());
    }
    if !matches!(
        (action.field, op),
        (Level, "level" | "add_levels" | "next")
            | (Xp, "set" | "progress" | "next_minus_one" | "level_start")
    ) {
        return Err("不支持这项成长操作".into());
    }
    if i == LEVELS.len() && matches!(op, "next" | "next_minus_one" | "progress") {
        return Err("第 41 级阈值超出可核对范围，无法按比例或跨级".into());
    }
    // Only the first 40 levels fit in the signed game counter. The sentinel
    // bounds level selection and is never used for percentage calculations.
    let mut thresholds = LEVELS.to_vec();
    thresholds.push(i32::MAX);
    let state = XpState {
        xp,
        level,
        start: thresholds[i - 1],
        next: thresholds[i],
        thresholds,
        target_supported: true,
    };
    xp_control::target(&state, op, value)
}

impl Frame {
    pub(super) fn planned(&self, changes: &Changes, field: Field) -> Result<f64> {
        let key = (field, 0);
        Ok(changes.get(&key).map_or(self.value(key)?, |e| e.after))
    }

    pub(super) fn validate_pairs(&self, changes: &Changes) -> Result<()> {
        let has = |field| changes.contains_key(&(field, 0));
        if (has(Mana) || has(Maximum))
            && self.planned(changes, Mana)? > self.planned(changes, Maximum)?
        {
            return Err("法力不能超过副本中的上限，请同步调整".into());
        }
        if (has(Level) || has(Xp))
            && self.planned(changes, Level)? as i32 != level_at(self.planned(changes, Xp)? as i32)
        {
            return Err("目标等级与累计经验不一致".into());
        }
        if has(AdditionalDwarfs) {
            self.people.as_ref().map_err(Clone::clone)?;
            if self.planned(changes, Level)? + self.planned(changes, AdditionalDwarfs)? > 9999. {
                return Err("等级加额外人口不能超过 9999，请先调低额外人口".into());
            }
        }
        Ok(())
    }

    pub(super) fn apply_pair(&self, changes: &mut Changes, a: &Action) -> Result<Value> {
        if a.serial != 0 || a.operation == "reset" && a.value.is_some() {
            return Err("请核对世界成长参数".into());
        }
        let op = a.operation.as_str();
        let fields = if a.field == Maximum {
            let current = self.planned(changes, Mana)?;
            let (cap, amount) = match (op, a.value) {
                ("reset", None) => (self.value((Maximum, 0))?, self.value((Mana, 0))?),
                ("set" | "sync", Some(v))
                    if v.is_finite() && v > 0. && v <= crate::MANA_CONTROL_MAX =>
                {
                    let cap = f64::from(v as f32);
                    if cap == 0. {
                        return Err("法力上限过小".into());
                    }
                    (cap, if op == "sync" { cap } else { current.min(cap) })
                }
                _ => return Err("法力上限必须大于 0 且不超过 1 亿".into()),
            };
            [(Maximum, cap), (Mana, amount)]
        } else {
            let xp = if op == "reset" {
                self.value((Xp, 0))? as i32
            } else {
                if !standard_levels() {
                    return Err("当前目录的标准等级表未核对".into());
                }
                target_xp(self.planned(changes, Xp)? as i32, a)?
            };
            [(Level, level_at(xp) as f64), (Xp, xp as f64)]
        };
        let mut changed = 0;
        for (field, after) in fields {
            let key = (field, 0);
            let before = self.value(key)?;
            if after == self.planned(changes, field)? {
                continue;
            }
            if after == before {
                changes.remove(&key);
            } else {
                changes.insert(
                    key,
                    Edit {
                        field,
                        serial: 0,
                        before,
                        after,
                    },
                );
            }
            changed += 1;
        }
        Ok(json!({"changed":changed,"unchanged":2-changed,"skipped":[]}))
    }
}
