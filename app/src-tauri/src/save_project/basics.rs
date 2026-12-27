//! Fixed-width everyday edits. The UI never chooses byte positions. A draft
//! describes semantic values on one exact save, rechecked by Review::build.
use super::{inventory_copy, json, save_map, save_table, Result, Source, Value};
use crate::resident_plan::disk::{name, same_keys};
use ctw_structure::save_objects::{
    read_clock_and_mana,
    residents::{self, Resident, Targets},
    ClockAndMana,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod growth;
#[cfg(test)]
pub(crate) mod rules;
mod snapshots;
#[cfg(test)]
mod tests;
pub(crate) mod vitals;
pub(crate) use snapshots::compare_snapshots;

pub(crate) fn valid_speed(speed: f32) -> bool {
    (ctw_game::game_offsets::MIN_SPEED..=ctw_game::game_offsets::MAX_SPEED).contains(&speed)
}

#[cfg(test)]
fn speed_plan(
    reading: &crate::TimeReading,
    pid: u32,
    expected: f32,
    op: &str,
    target: Option<f32>,
) -> Result<Value> {
    let before = reading
        .speed
        .filter(|v| valid_speed(*v))
        .ok_or("当前设定速度不可用")?;
    let active = reading
        .active_speed
        .filter(|v| *v == 0. || valid_speed(*v))
        .ok_or("当前实际速度不可用")?;
    if !reading.ok || reading.pid != Some(pid) || before != expected {
        return Err("游戏已切换或速度已变化，请刷新".into());
    }
    let (next, rate) = match (op, target) {
        ("set", Some(v)) if valid_speed(v) => (v, if active == 0. { 0. } else { v }),
        ("pause", None) => (before, 0.),
        ("resume", None) => (before, before),
        _ => return Err("速度应为 0.25 至 20 倍，暂停和恢复不需要数值".into()),
    };
    Ok(
        json!({"ok":true,"read_only":true,"pid":pid,"world_session":reading.world_session,"before":before,"active":active,"target":next,"rate":rate,
        "changed":before!=next || active!=rate,"operation":op}),
    )
}

const GOLD_MAX: f64 = 2_000_000_000.;
const DAY: f32 = 300.;
const NIGHT: f32 = 200.;
const TWILIGHT: f32 = 60.;
pub(crate) const CYCLE: f32 = DAY + NIGHT + TWILIGHT * 2.;
const LIMIT: usize = 4096 * 4 + 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Field {
    Gold,
    Mana,
    Maximum,
    Level,
    Xp,
    Production,
    Hardening,
    Magic,
    Education,
    AdditionalDwarfs,
    Time,
    X,
    Y,
    Hp,
    Satiety,
    PetHp,
    MonsterHp,
    AnimalHp,
}

// JSON.stringify(10.0) is "10". Use one numeric representation in the
// manifest for browser operations and for re-opening an exported plan.
fn number<S: serde::Serializer>(n: &f64, out: S) -> std::result::Result<S::Ok, S::Error> {
    if n.fract() == 0.0 && n.abs() <= i32::MAX as f64 {
        out.serialize_i64(*n as i64)
    } else {
        out.serialize_f64(*n)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Edit {
    field: Field,
    serial: u32,
    #[serde(serialize_with = "number")]
    before: f64,
    #[serde(serialize_with = "number")]
    after: f64,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct Action {
    field: Field,
    serial: u32,
    operation: String,
    value: Option<f64>,
}

type Key = (Field, u32);
type Changes = BTreeMap<Key, Edit>;

struct Frame {
    gold: Result<i64>,
    world: Result<ClockAndMana>,
    experience: Result<growth::Experience>,
    size: [usize; 2],
    people: Result<BTreeMap<u32, Resident>>,
    animals: Option<ctw_structure::save_objects::health::Records>,
}

fn gold_row(raw: &[u8]) -> Result<crate::SaveRecord> {
    let mut rows = save_table(raw, false)?
        .into_iter()
        .filter(|r| r.id.eq_ignore_ascii_case("money"));
    let row = rows.next().ok_or("这份存档没有金币条目 money")?;
    if rows.next().is_some() || row.id != "money" || !(0..=GOLD_MAX as i64).contains(&row.value) {
        return Err("金币条目重复或数量越界".into());
    }
    Ok(row)
}

impl Frame {
    fn read(raw: &[u8]) -> Result<Self> {
        let map = save_map::decode(raw)?;
        let people = residents::decode(raw)
            .map(|rows| rows.into_iter().map(|r| (r.serial, r)).collect())
            .map_err(str::to_owned);
        let world = read_clock_and_mana(raw).map_err(str::to_owned);
        Ok(Self {
            gold: gold_row(raw).map(|row| row.value),
            experience: growth::Experience::read(raw, &world),
            world,
            size: [map.width, map.height],
            people,
            animals: None,
        })
    }
    fn value(&self, (field, id): Key) -> Result<f64> {
        use Field::*;
        if field.is_animal() {
            return Ok(self.vitality(field, id)?.0);
        }
        let global = !matches!(field, X | Y | Hp | Satiety);
        if global != (id == 0) {
            return Err("目标类型和居民序号不符".into());
        }
        if global {
            return Ok(match field {
                Gold => *self.gold.as_ref().map_err(Clone::clone)? as f64,
                Mana => self.world.as_ref().map_err(Clone::clone)?.current as f64,
                Maximum => self.world.as_ref().map_err(Clone::clone)?.maximum as f64,
                Time => self.world.as_ref().map_err(Clone::clone)?.elapsed as f64,
                Level => self.experience.as_ref().map_err(Clone::clone)?.level as f64,
                Xp => self.experience.as_ref().map_err(Clone::clone)?.xp as f64,
                AdditionalDwarfs => self
                    .world
                    .as_ref()
                    .map_err(Clone::clone)?
                    .additional_dwarfs()? as f64,
                _ => self.world.as_ref().map_err(Clone::clone)?.skills()?
                    [field.skill().ok_or("未知技能")?] as f64,
            });
        }
        let c = self.person(id)?.condition();
        let v = match field {
            X => c.x,
            Y => c.y,
            Hp => c.hp.ok_or("该居民的生命值或上限无法核对")?,
            Satiety => c.satiety.ok_or("该居民的饱食度无法核对")?,
            _ => unreachable!(),
        };
        Ok(f64::from(v))
    }
    fn person(&self, id: u32) -> Result<&Resident> {
        self.people
            .as_ref()
            .map_err(Clone::clone)?
            .get(&id)
            .ok_or_else(|| format!("居民 #{id} 已不在这份存档内"))
    }
    fn limit(&self, (field, id): Key) -> Result<f64> {
        use Field::*;
        Ok(match field {
            Gold => GOLD_MAX,
            Mana | Maximum => crate::MANA_CONTROL_MAX,
            Level => growth::LEVELS.len() as f64,
            Xp => i32::MAX as f64,
            AdditionalDwarfs => 9998.,
            Production | Hardening | Magic | Education => 9999.,
            Time => CYCLE as f64,
            Hp => self
                .person(id)?
                .condition()
                .max_hp
                .ok_or("没有个人生命上限")? as f64,
            Satiety => 10.,
            PetHp | MonsterHp | AnimalHp => self.vitality(field, id)?.1,
            X | Y => {
                if !self.person(id)?.condition().can_move {
                    return Err("居民行动格与位置未对齐，坐标保持原样".into());
                }
                (self.size[usize::from(field == Y)] * 60) as f64
            }
        })
    }
    fn validate(&self, list: &[Edit]) -> Result<Changes> {
        if list.len() > LIMIT || list.iter().filter(|e| e.field.is_animal()).count() > 4096 {
            return Err("基础数值变更过多".into());
        }
        let mut changes = Changes::new();
        for edit in list {
            let key = (edit.field, edit.serial);
            let original = self.value(key)?;
            let limit = self.limit(key)?;
            if original != edit.before
                || original == edit.after
                || !edit.after.is_finite()
                || !(0.0..=limit).contains(&edit.after)
                || (matches!(edit.field, Field::Time | Field::X | Field::Y) && edit.after >= limit)
                || (edit.field == Field::Maximum && edit.after == 0.)
                || !edit.allowed_health()
                || (edit.field.skill().is_some()
                    && (!(1.0..=limit).contains(&original) || edit.after < 1.))
                || if matches!(
                    edit.field,
                    Field::Gold | Field::Level | Field::Xp | Field::AdditionalDwarfs
                ) || edit.field.skill().is_some()
                {
                    edit.after.fract() != 0.
                } else {
                    f64::from(edit.after as f32) != edit.after
                }
            {
                return Err(format!(
                    "原值已变、目标越界或无变化 · {:?} #{}",
                    edit.field, edit.serial
                ));
            }
            if changes.insert(key, edit.clone()).is_some() {
                return Err("同一基础字段重复出现".into());
            }
        }
        self.validate_pairs(&changes)?;
        Ok(changes)
    }
}

// One calculation for the original one-shot commands and offline copies.
pub(crate) fn gold_target(before: i64, op: &str, value: Option<f64>) -> Result<i64> {
    let v = value
        .filter(|v| v.is_finite() && v.abs() <= GOLD_MAX)
        .ok_or("请填写有效的金币参数")?;
    if matches!(op, "set" | "add") && v.fract() != 0. {
        return Err("金币数量必须为整数".into());
    }
    if !(0..=GOLD_MAX as i64).contains(&before) {
        return Err("当前金币数量越界".into());
    }
    let v = match op {
        "set" => v,
        "add" => before as f64 + v,
        "multiply" => before as f64 * v,
        "percent" => before as f64 * v / 100.,
        _ => return Err("未知的金币操作".into()),
    };
    Ok(v.round().clamp(0., GOLD_MAX) as i64)
}

pub(crate) fn mana_target(before: f64, maximum: f64, op: &str, value: Option<f64>) -> Result<f64> {
    if !maximum.is_finite()
        || !(0.0..=crate::MANA_CONTROL_MAX).contains(&maximum)
        || maximum == 0.
        || !(0.0..=maximum).contains(&before)
    {
        return Err("法力值或上限异常".into());
    }
    let arg = || {
        value
            .filter(|n| n.is_finite() && n.abs() <= crate::MANA_CONTROL_MAX)
            .ok_or("请填写有效的法力参数")
    };
    let next = match op {
        "set" => arg()?,
        "add" => before + arg()?,
        "percent" => maximum * arg()? / 100.,
        "fill" => maximum,
        "zero" => 0.,
        _ => return Err("未知当前法力操作".into()),
    };
    Ok(next.clamp(0., maximum))
}

// A retained archive can still be inspected on another machine. New previews
// and exports must not reuse a time edit after changing the world settings.
pub(super) fn check_cycle(edits: &[Edit]) -> Result<()> {
    if edits
        .iter()
        .any(|e| matches!(e.field, Field::Level | Field::Xp | Field::AdditionalDwarfs))
        && !growth::standard_levels()
    {
        return Err("当前目录的标准等级表未核对，请恢复等级和经验后重试".into());
    }
    if edits.iter().any(|edit| edit.field == Field::Time) && !standard_cycle() {
        return Err("当前目录未核对标准昼夜周期，请移除时刻变更后重试".into());
    }
    Ok(())
}

pub(crate) fn standard_cycle() -> bool {
    let Some(root) = crate::local_data::file_root() else {
        return false;
    };
    let Ok(xml) = std::fs::read_to_string(root.join("data/world.xml")) else {
        return false;
    };
    let Ok(doc) = roxmltree::Document::parse(&xml) else {
        return false;
    };
    [
        ("DayTime", DAY),
        ("NightTime", NIGHT),
        ("RiseFallTime", TWILIGHT),
    ]
    .into_iter()
    .all(|(id, expected)| {
        let mut rows = doc
            .descendants()
            .filter(|n| n.has_tag_name("param") && n.attribute("name") == Some(id));
        rows.next()
            .and_then(|n| n.attribute("value")?.parse::<f32>().ok())
            == Some(expected)
            && rows.next().is_none()
    })
}

impl Frame {
    fn apply(&self, changes: &mut Changes, action: Action, standard: bool) -> Result<Value> {
        use Field::*;
        if action.field.grouped() && action.operation != "clear" {
            return self.apply_pair(changes, &action);
        }
        let Action {
            field,
            serial,
            operation,
            value,
        } = action;
        let op = operation.as_str();
        if field.is_animal() && op != "reset" {
            return Err("请从宠物与生物页选择范围并核对生命目标".into());
        }
        if op == "clear" && serial == 0 && value.is_none() {
            let n = changes.len();
            changes.clear();
            return Ok(json!({"changed":n,"skipped":[]}));
        }
        let all = op == "fill_all";
        if all && (!matches!(field, Hp | Satiety) || serial != 0) {
            return Err("全体操作只支持生命或饱食".into());
        }
        if matches!(op, "fill" | "fill_all" | "zero" | "reset") != value.is_none() {
            return Err("请核对操作和数值".into());
        }
        let ids = if all {
            self.people
                .as_ref()
                .map_err(Clone::clone)?
                .keys()
                .copied()
                .collect::<Vec<_>>()
        } else {
            vec![serial]
        };
        if ids.is_empty() {
            return Err("本世界没有可选居民".into());
        }
        let mut skipped = Vec::new();
        let mut count = 0;
        let mut unchanged = 0;
        for id in ids {
            let key = (field, id);
            let before = match self.value(key) {
                Ok(v) => v,
                Err(e) if all => {
                    skipped.push(json!({"serial":id,"reason":e}));
                    continue;
                }
                Err(e) => return Err(e),
            };
            let current = changes.get(&key).map_or(before, |c| c.after);
            let next = if op == "reset" {
                if field == Mana && before > self.planned(changes, Maximum)? {
                    return Err("原法力超过当前上限，请一并恢复法力与上限".into());
                }
                before
            } else {
                let limit = if field == Mana {
                    self.planned(changes, Maximum)?
                } else {
                    self.limit(key)?
                };
                if field == Time && (!standard || before >= limit) {
                    return Err("未核对标准昼夜周期，保留原时刻".into());
                }
                if matches!(op, "fill_all" | "fill") && current > limit {
                    skipped.push(json!({"serial":id,"reason":"已高于个人上限，保留原值"}));
                    continue;
                }
                let v = match field {
                    Gold => gold_target(current as i64, op, value)? as f64,
                    Mana => mana_target(current, limit, op, value)?,
                    AdditionalDwarfs if op == "population" => {
                        let level = self.planned(changes, Level)?;
                        let total = value
                            .filter(|v| v.fract() == 0. && (level..=9999.).contains(v))
                            .ok_or_else(|| format!("预计总人数需要是 {level} 至 9999 的整数"))?;
                        total - level
                    }
                    Hp | Satiety if matches!(op, "fill" | "fill_all") => limit,
                    _ if op == "set" => value.ok_or("缺少目标值")?,
                    _ => return Err("不支持这项操作".into()),
                };
                if matches!(field, Gold | AdditionalDwarfs) || field.skill().is_some() {
                    v
                } else {
                    f64::from(v as f32)
                }
            };
            if current == next {
                unchanged += 1;
                continue;
            }
            if before == next {
                changes.remove(&key);
            } else {
                changes.insert(
                    key,
                    Edit {
                        field,
                        serial: id,
                        before,
                        after: next,
                    },
                );
            }
            count += 1;
        }
        Ok(json!({"changed":count,"unchanged":unchanged,"skipped":skipped}))
    }

    fn info(
        &self,
        source: &Source,
        changes: &[Edit],
        action: Option<Action>,
        standard: bool,
    ) -> Result<Value> {
        let mut next = self.validate(changes)?;
        let result = action
            .map(|a| self.apply(&mut next, a, standard))
            .transpose()?;
        let list = next.into_values().collect::<Vec<_>>();
        self.validate(&list)?;
        if !standard && list.iter().any(|e| e.field == Field::Time) {
            return Err("当前目录未核对标准昼夜周期，请移除时刻变更后重试".into());
        }
        let rows=self.people.as_ref().ok().into_iter().flat_map(|p|p.values()).map(|row|{
            let c=row.condition();
            json!({"serial":row.serial,"name":name(row),"x":c.x as f64,"y":c.y as f64,
                "hp":c.hp.map(f64::from),"max_hp":c.max_hp.map(f64::from),"satiety":c.satiety.map(f64::from),"can_move":c.can_move})
        }).collect::<Vec<_>>();
        let world = self.world.as_ref().ok();
        let experience = self.experience.as_ref().ok();
        let levels_ok = experience.is_some() && growth::standard_levels();
        if !levels_ok
            && list
                .iter()
                .any(|e| matches!(e.field, Field::Level | Field::Xp | Field::AdditionalDwarfs))
        {
            return Err("当前目录的标准等级表未核对，请恢复等级和经验后重试".into());
        }
        let skills = world.map(|w| w.skills());
        let values = skills.and_then(|s| s.ok());
        let extra = world.map(|w| w.additional_dwarfs());
        Ok(
            json!({"ok":true,"read_only":true,"source":source,"changes":list,"result":result,
            "gold":self.gold.as_ref().ok(),"gold_error":self.gold.as_ref().err(),
            "world_error":self.world.as_ref().err(),"mana":world.map(|w|w.current as f64),"maximum":world.map(|w|w.maximum as f64),
            "time":world.map(|w|w.elapsed as f64),"day":world.map(|w|w.day),
            "level":experience.map(|e|e.level),"xp":experience.map(|e|e.xp),
            "additional_dwarfs":extra.and_then(|v|v.ok()),"population_error":extra.and_then(|v|v.err()),
            "thresholds":levels_ok.then_some(growth::LEVELS.as_slice()),"level_error":self.experience.as_ref().err(),
            "production":values.map(|a|a[0]),"hardening":values.map(|a|a[1]),"magic":values.map(|a|a[2]),"education":values.map(|a|a[3]),
            "skill_error":skills.and_then(|s|s.err()),
            "cycle":world.filter(|w| standard && w.elapsed<CYCLE).map(|_|CYCLE as u32),
            "size":self.size,"people":rows,"people_error":self.people.as_ref().err(),
            "animals":self.health_rows()}),
        )
    }
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn plan_save_basics(
    source: Source,
    changes: Vec<Edit>,
    action: Option<Action>,
) -> Value {
    source
        .read(&crate::save_roots())
        .and_then(|raw| Frame::read_for(&raw, &changes))
        .and_then(|frame| frame.info(&source, &changes, action, standard_cycle()))
        .unwrap_or_else(super::failure)
}

#[derive(Default)]
pub(super) struct Verified {
    edits: Vec<Edit>,
    restore: Vec<(usize, u8)>,
}

impl Verified {
    /// Apply after any variable-length residents or object spans. Offsets
    /// always come from the new layout, never from the unmerged file.
    pub(super) fn combine(
        merged: &mut super::Merge<'_>,
        source: &Source,
        edits: &[Edit],
    ) -> Result<Self> {
        if edits.is_empty() {
            return Ok(Self::default());
        }
        let original = Frame::read_for(merged.original, edits)?;
        original.validate(edits)?;
        let raw = &merged.bytes;
        let frame = if merged.changed == 0 {
            &original
        } else {
            &Frame::read_for(raw, edits)
                .map_err(|e| format!("整合后的基础字段无法独立读取，请分开导出 · {e}"))?
        };
        let changes = frame.validate(edits)?;
        let mut part = super::Merge::new(raw);
        if let Some(e) = changes.get(&(Field::Gold, 0)) {
            let local = Source::retained(source.file(), &super::digest(raw));
            let entry = inventory_copy::Change {
                id: "money".into(),
                before: e.before as i64,
                after: e.after as i64,
            };
            part.add(&inventory_copy::balanced_copy(raw, &local, &[entry])?)?;
        }
        let amount = changes.get(&(Field::Mana, 0));
        let maximum = changes.get(&(Field::Maximum, 0));
        let time = changes.get(&(Field::Time, 0));
        let has_skills = changes.keys().any(|k| k.0.skill().is_some());
        if amount.is_some() || time.is_some() || maximum.is_some() || has_skills {
            let world = frame.world.as_ref().map_err(Clone::clone)?;
            if time.is_some() && world.elapsed >= CYCLE {
                return Err("此存档的时刻超出标准周期".into());
            }
            let current = amount.map_or(world.current, |e| e.after as f32);
            let elapsed = time.map_or(world.elapsed, |e| e.after as f32);
            let skills = if has_skills {
                let mut levels = world.skills()?;
                for (i, field) in growth::SKILLS.into_iter().enumerate() {
                    levels[i] = frame.planned(&changes, field)? as u32;
                }
                Some(levels)
            } else {
                None
            };
            part.add(&world.copy_with_growth(
                raw,
                current,
                maximum.map_or(world.maximum, |e| e.after as f32),
                elapsed,
                if time.is_some() { CYCLE } else { f32::MAX },
                skills,
            )?)?;
        }
        if changes.contains_key(&(Field::Xp, 0)) || changes.contains_key(&(Field::Level, 0)) {
            let record = frame.experience.as_ref().map_err(Clone::clone)?;
            part.add(&record.copy(
                raw,
                frame.planned(&changes, Field::Level)? as i32,
                frame.planned(&changes, Field::Xp)? as i32,
            )?)?;
        }
        if let Some(edit) = changes.get(&(Field::AdditionalDwarfs, 0)) {
            let world = frame.world.as_ref().map_err(Clone::clone)?;
            part.add(&world.copy_with_additional_dwarfs(raw, edit.after as u32)?)?;
        }
        if let Some(bytes) = frame.health_copy(raw, &original, edits)? {
            part.add(&bytes)?;
        }
        let mut people = BTreeMap::<u32, Targets>::new();
        for e in edits
            .iter()
            .filter(|e| e.serial != 0 && !e.field.is_animal())
        {
            if !same_keys(original.person(e.serial)?, frame.person(e.serial)?) {
                return Err("整合前后居民身份不一致".into());
            }
            let t = people.entry(e.serial).or_default();
            let field = match e.field {
                Field::X => &mut t.x,
                Field::Y => &mut t.y,
                Field::Hp => &mut t.hp,
                Field::Satiety => &mut t.satiety,
                _ => return Err("目标类型不符".into()),
            };
            *field = Some(e.after as f32);
        }
        if !people.is_empty() {
            part.add(&residents::body_copy(raw, &people)?)?;
        }
        part.verify()?;
        let checked = Frame::read_for(&part.bytes, edits)?;
        for e in edits {
            if checked.value((e.field, e.serial))? != e.after {
                return Err("整合副本的基础数值与目标不一致".into());
            }
        }
        let restore = part
            .seen
            .iter()
            .enumerate()
            .filter_map(|(i, &yes)| yes.then_some((i, raw[i])))
            .collect::<Vec<_>>();
        if restore.len() > edits.len() * 48 {
            return Err("基础数值变更范围异常".into());
        }
        merged.changed += part.changed;
        merged.bytes = part.bytes;
        Ok(Self {
            edits: edits.to_vec(),
            restore,
        })
    }
    pub(super) fn project<'a>(&self, raw: &'a [u8]) -> std::borrow::Cow<'a, [u8]> {
        if self.restore.is_empty() {
            return std::borrow::Cow::Borrowed(raw);
        }
        let mut base = raw.to_vec();
        for &(at, v) in &self.restore {
            base[at] = v;
        }
        std::borrow::Cow::Owned(base)
    }
    pub(super) fn compare(
        &self,
        original: &[u8],
        latest: &[u8],
        exact: bool,
    ) -> Result<Vec<Value>> {
        // Gold has its own verified inventory row. Do not count it twice.
        if self.edits.iter().all(|e| e.field == Field::Gold) {
            return Ok(vec![]);
        }
        let first = Frame::read_for(original, &self.edits)?;
        let last = if exact {
            None
        } else {
            Frame::read_for(latest, &self.edits).ok()
        };
        let mut rows = Vec::new();
        for e in self.edits.iter().filter(|e| e.field != Field::Gold) {
            let person = if e.serial == 0 || e.field.is_animal() {
                None
            } else {
                Some(first.person(e.serial)?)
            };
            let actual = if exact {
                Some(e.after)
            } else {
                last.as_ref().and_then(|f| {
                    if e.field.is_animal() && !first.same_animal(f, e.serial) {
                        return None;
                    }
                    if let Some(row) = person {
                        if !same_keys(row, f.person(e.serial).ok()?) {
                            return None;
                        }
                    }
                    f.value((e.field, e.serial)).ok()
                })
            };
            let status = match actual {
                None => 3,
                Some(v) if v == e.after => 0,
                Some(v) if v == e.before => 1,
                _ => 2,
            };
            let label = person.map(name).or_else(|| first.animal_title(e.serial));
            rows.push(json!({"field":e.field,"serial":e.serial,"name":label,"before":e.before,"expected":e.after,"actual":actual,"status":status}));
        }
        Ok(rows)
    }
}
