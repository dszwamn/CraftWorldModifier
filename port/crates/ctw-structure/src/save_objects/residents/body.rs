//! Fixed-width fields inside the already bounded worker action and transform.
//! Unknown action variants must not make the existing roster reader unusable.
use super::{decode, Resident, Result};
use std::collections::BTreeMap;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Condition {
    pub x: f32,
    pub y: f32,
    pub hp: Option<f32>,
    pub max_hp: Option<f32>,
    pub satiety: Option<f32>,
    pub can_move: bool,
}

#[derive(Debug, Clone)]
pub(super) struct Position {
    action: usize,
    bounds: usize,
    size: [usize; 2],
    condition: Condition,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Targets {
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub hp: Option<f32>,
    pub satiety: Option<f32>,
}

fn cell(x: f32, y: f32) -> [u32; 2] {
    [(x / 60.0).floor() as u32, (y / 60.0).floor() as u32]
}

impl Position {
    pub(super) fn read(
        data: &[u8],
        action: usize,
        end: usize,
        bounds: usize,
        [x, y]: [f32; 2],
        size: [usize; 2],
    ) -> Self {
        let mut condition = Condition {
            x,
            y,
            hp: None,
            max_hp: None,
            satiety: None,
            can_move: false,
        };
        // The transform was verified independently by location(). Only use
        // the fixed prefix when both tags and the current tile also agree.
        if let Some(prefix) = data.get(action..end).and_then(|s| s.get(..118)) {
            let word = |i: usize| u32::from_le_bytes(prefix[i..i + 4].try_into().unwrap());
            let value = |i| f32::from_bits(word(i));
            let tile = cell(x, y);
            if prefix[88] == 1 && word(101) == 10 && [word(110), word(114)] == tile {
                condition.can_move = [word(32), word(36)] == tile;
                let (hp, max_hp, satiety) = (value(89), value(93), value(97));
                if (0.0..=1_000_000.0).contains(&max_hp)
                    && max_hp > 0.0
                    && (0.0..=max_hp + 0.01).contains(&hp)
                {
                    condition.hp = Some(hp);
                    condition.max_hp = Some(max_hp);
                }
                if (0.0..=10.0).contains(&satiety) {
                    condition.satiety = Some(satiety);
                }
            }
        }
        Self {
            action,
            bounds,
            size,
            condition,
        }
    }

    fn apply(&self, data: &mut [u8], targets: Targets) -> Result<Condition> {
        let mut result = self.condition;
        let mut write = |at: usize, v: f32| data[at..at + 4].copy_from_slice(&v.to_le_bytes());
        if let Some(hp) = targets.hp {
            let maximum = result.max_hp.ok_or("所选居民的生命上限无法核对")?;
            if !(0.0..=maximum).contains(&hp) {
                return Err("生命目标必须在零和个人上限之间");
            }
            write(self.action + 89, hp);
            result.hp = Some(hp);
        }
        if let Some(satiety) = targets.satiety {
            if result.satiety.is_none() || !(0.0..=10.0).contains(&satiety) {
                return Err("无法核对饱食值或目标不在 0 至 10 之间");
            }
            write(self.action + 97, satiety);
            result.satiety = Some(satiety);
        }
        if targets.x.is_some() || targets.y.is_some() {
            let x = targets.x.unwrap_or(result.x);
            let y = targets.y.unwrap_or(result.y);
            if !result.can_move
                || !(0.0..self.size[0] as f32 * 60.0).contains(&x)
                || !(0.0..self.size[1] as f32 * 60.0).contains(&y)
            {
                return Err("居民的行动格与实际格不同，或目标坐标超出地图");
            }
            // Keep both centres, the bounding rectangle and the two
            // current grid positions together. Never move route or task goals.
            let b = self.bounds;
            for (at, v) in [
                (self.action + 4, x),
                (self.action + 8, y),
                (b, x - 30.),
                (b + 4, y - 30.),
                (b + 8, x + 30.),
                (b + 12, y + 30.),
                (b + 32, x),
                (b + 36, y),
            ] {
                write(at, v);
            }
            let [col, row] = cell(x, y);
            for at in [self.action + 32, self.action + 110] {
                data[at..at + 4].copy_from_slice(&col.to_le_bytes());
                data[at + 4..at + 8].copy_from_slice(&row.to_le_bytes());
            }
            result.x = x;
            result.y = y;
        }
        if result == self.condition {
            return Err("居民属性没有变化");
        }
        Ok(result)
    }
}

impl Resident {
    pub fn condition(&self) -> Condition {
        self.body.condition
    }
}

pub fn body_copy(data: &[u8], targets: &BTreeMap<u32, Targets>) -> Result<Vec<u8>> {
    let mut people = decode(data)?;
    if targets.is_empty() || targets.len() > people.len() {
        return Err("请选择存档中已有的居民");
    }
    let mut out = data.to_vec();
    let mut count = 0;
    for row in &mut people {
        if let Some(target) = targets.get(&row.serial) {
            row.editable()?;
            let cond = row.body.apply(&mut out, *target)?;
            let [col, row_index] = cell(cond.x, cond.y);
            row.col = col as usize;
            row.row = row_index as usize;
            row.body.condition = cond;
            count += 1;
        }
    }
    if count != targets.len() {
        return Err("所选居民已变化，请重新选择");
    }
    let check = decode(&out)?;
    if people != check
        || people
            .iter()
            .zip(&check)
            .any(|(a, b)| a.condition() != b.condition())
    {
        return Err("居民身份、属性或未选记录回读不一致");
    }
    Ok(out)
}
