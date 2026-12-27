//! Read-only re-entry comparison. Positions, HP and satiety can change
//! during gameplay. Matching numbers never prove that the game was saved.
use ctw_game::Dwarf;
use ctw_memory::LiveProcess;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(super) enum Field {
    X,
    Y,
    Health,
    Satiety,
    Capacity,
}

impl Field {
    fn label(self) -> &'static str {
        match self {
            Self::X => "横坐标",
            Self::Y => "纵坐标",
            Self::Health => "生命",
            Self::Satiety => "饱食",
            Self::Capacity => "背包容量",
        }
    }
    fn tolerance(self) -> f64 {
        if self == Self::Capacity {
            0.0
        } else {
            0.05
        }
    }
    fn valid(self, v: f64) -> bool {
        v.is_finite()
            && (self != Self::Capacity || ((0.0..=256.0).contains(&v) && v.fract() == 0.0))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Sample {
    name: String,
    gender: i32,
    field: Field,
    before: Option<f64>,
    after: f64,
}
impl Sample {
    pub fn stat(d: &Dwarf, field: Field, after: f32) -> Self {
        let before = match field {
            Field::X => Some(d.x),
            Field::Y => Some(d.y),
            Field::Health => d.hp,
            Field::Satiety => d.satiety,
            Field::Capacity => None,
        }
        .map(f64::from);
        Self {
            name: d.name.clone(),
            gender: d.gender,
            field,
            before,
            after: after as f64,
        }
    }
    pub fn capacity(d: &super::DwarfRow, before: i32, after: i32) -> Self {
        Self {
            name: d.native_name.clone(),
            gender: d.gender_id,
            field: Field::Capacity,
            before: Some(before as f64),
            after: after as f64,
        }
    }
    pub fn text(&self, undo: bool) -> String {
        let v = if undo { self.before } else { Some(self.after) };
        format!(
            "{} {}",
            self.field.label(),
            v.map(|n| format!("{n:.1}"))
                .unwrap_or_else(|| "未读到".to_owned())
        )
    }
}

fn resolve<'a>(samples: &[Sample], roster: &'a [Dwarf]) -> Result<Vec<&'a Dwarf>, String> {
    if samples.is_empty() || samples.len() > 2048 {
        return Err("矮人记录数量无效".into());
    }
    let mut seen = BTreeSet::new();
    samples
        .iter()
        .map(|s| {
            if s.name.trim().is_empty()
                || !seen.insert((&s.name, s.gender, s.field))
                || !s.field.valid(s.after)
                || s.before.is_some_and(|n| !s.field.valid(n))
            {
                return Err("属性记录缺少身份、数值无效或目标重复".into());
            }
            let mut possible = roster
                .iter()
                .filter(|d| s.name == d.name && s.gender == d.gender);
            let Some(d) = possible.next() else {
                return Err(format!("当前名单中没有「{}」", s.name));
            };
            if possible.next().is_some() {
                return Err(format!("当前名单有多位「{}」，无法唯一核对", s.name));
            }
            Ok(d)
        })
        .collect()
}

fn compare(
    samples: &[Sample],
    roster: &[Dwarf],
    undo: bool,
    mut capacity: impl FnMut(&Dwarf) -> Option<i32>,
) -> Result<(bool, Value, Value), String> {
    let mut expected = Vec::new();
    let mut live = Vec::new();
    let mut matched = true;
    for (s, d) in samples.iter().zip(resolve(samples, roster)?) {
        let wanted = if undo {
            s.before.ok_or("没有撤销前值，无法复核")?
        } else {
            s.after
        };
        let value = match s.field {
            Field::X => Some(d.x as f64),
            Field::Y => Some(d.y as f64),
            Field::Health => d.hp.map(f64::from),
            Field::Satiety => d.satiety.map(f64::from),
            Field::Capacity => capacity(d).map(f64::from),
        }
        .filter(|&n| s.field.valid(n))
        .ok_or_else(|| format!("「{}」的{}未读到", s.name, s.field.label()))?;
        let label = format!("{} · {}", s.name, s.field.label());
        let tolerance = s.field.tolerance();
        matched &= (wanted - value).abs() <= tolerance;
        expected.push(json!({"label":label,"value":wanted,"tolerance":tolerance}));
        live.push(json!({"label":label,"value":value}));
    }
    Ok((matched, json!(expected), json!(live)))
}

fn roster(process: &mut LiveProcess) -> Result<Vec<Dwarf>, String> {
    let image = process.image_path();
    let base = process.base;
    ctw_game::Game::new(process, base).read_dwarves(image.as_deref())
}

pub(super) fn target(pid: Option<u32>, samples: &[Sample]) -> Option<Value> {
    let mut process = LiveProcess::attach(super::GAME_EXE).ok()?;
    if Some(process.pid) != pid {
        return None;
    }
    verified_target(&mut process, None, samples)
}

pub(super) fn verified_target(
    process: &mut LiveProcess,
    source: Option<(&crate::world_session::World, &str)>,
    samples: &[Sample],
) -> Option<Value> {
    let base = process.base;
    let dims = super::map_dimensions(process, base).ok()?;
    let key = super::structure_identity::unique_save_key(process, dims.2, dims.3, dims.4, dims.5)?;
    let current = roster(process).ok()?;
    if let Some((owner, expected)) = source {
        owner.check(process).ok()?;
        if crate::vital_session::roster_key(&owner.token, &current).as_deref() != Some(expected) {
            return None;
        }
    }
    resolve(samples, &current).ok()?;
    if !super::map_source_unchanged(process, base, dims) {
        return None;
    }
    Some(json!({"save_key":key,"source_pid":process.pid,"source_base":base,"samples":samples}))
}

pub(super) fn compare_reentry(
    process: &mut LiveProcess,
    target: &Value,
    undo: bool,
) -> Result<(bool, Value, Value), String> {
    let key = target["save_key"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("没有可核对的原存档身份")?;
    let samples: Vec<Sample> =
        serde_json::from_value(target["samples"].clone()).map_err(|_| "矮人复核快照不完整")?;
    let base = process.base;
    let dims = super::map_dimensions(process, base)?;
    if super::structure_identity::unique_save_key(process, dims.2, dims.3, dims.4, dims.5)
        .as_deref()
        != Some(key)
    {
        return Err("未能确认原存档槽位和地图尺寸，请检查当前世界".into());
    }
    let before = roster(process)?;
    let result = compare(&samples, &before, undo, |d| {
        let game = ctw_game::Game::new(process, base);
        super::backpack_read::checked_capacity(&game, d.address)
    })?;
    let after = roster(process)?;
    let identities = |rows: &[Dwarf]| {
        rows.iter()
            .map(|d| (d.index, d.address, d.name.clone(), d.gender))
            .collect::<Vec<_>>()
    };
    if identities(&before) != identities(&after)
        || !super::map_source_unchanged(process, base, dims)
    {
        return Err("复核期间矮人名单或地图发生变化，请重试".into());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn worker(name: &str, a: u32) -> Dwarf {
        Dwarf {
            hero: None,
            max_satiety: 10.,
            index: 1,
            address: a,
            name: name.into(),
            gender: 0,
            x: 0.0,
            y: 85.0,
            hp: Some(4.0),
            max_hp: Some(8.0),
            satiety: Some(3.0),
        }
    }
    #[test]
    fn reentry_uses_identity_across_address_and_index_changes() {
        let d = worker("矿工", 1);
        let mut new = worker("矿工", 42);
        new.index = 8;
        new.hp = Some(0.0);
        new.satiety = Some(5.0);
        new.x = 7.0;
        let samples = [
            Sample::stat(&d, Field::Health, 0.0),
            Sample::stat(&d, Field::Satiety, 5.0),
            Sample::stat(&d, Field::X, 7.0),
            Sample::stat(&d, Field::Y, 85.0),
            Sample {
                name: d.name.clone(),
                gender: 0,
                field: Field::Capacity,
                before: Some(4.0),
                after: 8.0,
            },
        ];
        let (ok, expected, actual) =
            compare(&samples, &[worker("其他", 1), new.clone()], false, |d| {
                (d.address == 42).then_some(8)
            })
            .unwrap();
        assert!(ok);
        assert_eq!(expected[0]["value"], 0.0);
        assert_eq!(actual[4]["value"], 8.0);
        assert!(compare(&samples, &[d], true, |_| Some(4)).unwrap().0);
        assert!(
            !compare(&samples, &[new.clone()], false, |_| Some(7))
                .unwrap()
                .0
        );
        assert!(compare(&samples, &[new], false, |_| None).is_err());
    }

    #[test]
    fn refuses_ambiguity_missing_and_invalid_values() {
        let mut d = worker("甲", 2);
        let sample = Sample::stat(&d, Field::Health, 0.0);
        let check = |s: &[Sample], r: &[Dwarf]| compare(s, r, false, |_| None);
        let one = std::slice::from_ref(&sample);
        assert!(check(one, &[]).is_err());
        assert!(check(one, &[d.clone(), d.clone()]).is_err());
        assert!(check(&[sample.clone(), sample.clone()], &[d.clone()]).is_err());
        d.gender = 1;
        assert!(check(one, &[d.clone()]).is_err());
        d.gender = 0;
        d.hp = None;
        assert!(check(one, &[d.clone()]).is_err());
        d.hp = Some(f32::NAN);
        assert!(check(one, &[d]).is_err());
    }
}
