//! Read-only trials. Only explicit polls take a sample. There is no worker
//! thread, process write, controller installation or configuration persistence.
use crate::pandora_timer::track::{Track, MAX as SECOND};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Mutex,
};
pub(crate) mod disk;
mod observe;
#[cfg(test)]
mod tests;

type Result<T> = std::result::Result<T, String>;
const MONEY: f64 = crate::GOLD_ECONOMY_MAX as f64;
const MAX: f64 = crate::MANA_CONTROL_MAX;
const LIMIT: usize = 96;

#[derive(Clone, Debug, Serialize)]
struct Spec {
    key: &'static str,
    title: &'static str,
    group: &'static str,
    kind: &'static str,
    min: f64,
    max: f64,
    default: f64,
    domain: &'static str,
}
fn specs() -> Vec<Spec> {
    let mut rows = Vec::new();
    let mut add = |key, title, group, kind, min, max, default, domain| {
        rows.push(Spec {
            key,
            title,
            group,
            kind,
            min,
            max,
            default,
            domain,
        })
    };
    let g = "资源";
    add(
        "gold_floor",
        "金币保底",
        g,
        "floor",
        0.,
        MONEY,
        5000.,
        "gold",
    );
    add(
        "gold_fixed",
        "固定金币",
        g,
        "fixed",
        0.,
        MONEY,
        10000.,
        "gold",
    );
    add(
        "gold_range",
        "金币区间",
        g,
        "range",
        0.,
        MONEY,
        5000.,
        "gold",
    );
    add("gold_lock", "锁定金币", g, "capture", 0., MONEY, 0., "gold");
    add(
        "coin_min",
        "常用清单金币保底",
        g,
        "floor",
        0.,
        1e6,
        500.,
        "gold",
    );
    add(
        "mana_reserve",
        "法力低于阈值补回",
        g,
        "percent",
        0.,
        99.,
        30.,
        "mana",
    );
    add("mana_lock", "锁定法力", g, "capture", 0., MAX, 0., "mana");
    add(
        "maximum_lock",
        "锁定法力上限",
        g,
        "capture",
        0.01,
        1e7,
        0.,
        "maximum",
    );
    add(
        "xp_lock",
        "锁定累计经验",
        g,
        "capture",
        0.,
        i32::MAX as f64,
        0.,
        "xp",
    );
    add("item_floor", "物资保底", g, "item", 0., 1e6, 100., "item");
    add(
        "item_lock",
        "锁定单项物资",
        g,
        "item",
        0.,
        MONEY,
        100.,
        "item",
    );
    for (key, title, kind, min, max, default) in [
        ("game_time", "世界时刻", "time", 0., 36000., 300.),
        ("game_speed", "游戏速度", "time", 0.25, 20., 1.),
        ("countdown", "红门倒计时", "timer", 0.1, SECOND, 120.),
        ("pandora", "潘多拉倒计时", "timer", 0.1, SECOND, 120.),
    ] {
        add(key, title, "计时", kind, min, max, default, key)
    }
    for (key, title, default) in crate::enhancements::trial_parameters() {
        let (g, kind, domain) = match key {
            "pyramid_spell_limit" | "spawn_marker_spell_limit" => ("法术", "switch", key),
            "build_time_multiplier" | "dig_time_multiplier" => ("工作", "duration", key),
            "craft_speed_multiplier" => ("工作", "speed", key),
            "damage_multiplier" | "explosion_radius_multiplier" | "item_skill_gain_multiplier" => {
                ("战斗", "quantity", key)
            }
            "carry_capacity_multiplier" => ("行动", "capacity", key),
            "hunger_rate_multiplier" => ("行动", "quantity", "hunger"),
            "climb_speed_multiplier" => ("行动", "speed", "climb"),
            _ => ("行动", "speed", key),
        };
        add(
            key,
            title,
            g,
            kind,
            0.01,
            1000.,
            (default * 100.).round() / 100.,
            domain,
        );
    }
    for (key, title, _) in crate::OTHER_FEATURE_PATCHES {
        let domain = match key {
            "no_hunger" => "hunger",
            "fast_climb" => "climb",
            "infinite_mana" => "mana",
            "mega_xp" => "xp",
            _ => key,
        };
        add(key, title, "常驻", "switch", 0., 1., 1., domain);
    }
    rows
}

#[tauri::command]
pub(super) fn rule_trial_catalog() -> Value {
    json!({"ok":true,"read_only":true,"applied":false,"rules":specs(),"limit":LIMIT})
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Rule {
    key: String,
    target: Option<f64>,
    upper: Option<f64>,
    item: Option<String>,
    base: Option<f64>,
}
impl Rule {
    fn id(&self) -> String {
        match &self.item {
            Some(id) => format!("{}:{id}", self.key),
            None => self.key.clone(),
        }
    }
}

#[derive(Debug)]
struct Entry {
    spec: Spec,
    rule: Rule,
    domain: String,
}
impl Entry {
    fn reads(&self) -> bool {
        matches!(self.spec.group, "资源" | "计时")
    }
    fn target(&self) -> f64 {
        self.rule.target.unwrap_or(self.spec.default)
    }
    fn sample(&self) -> f64 {
        self.rule.base.unwrap_or(match self.domain.as_str() {
            "gold" => 1000.,
            "mana" => 25.,
            "maximum" => 100.,
            "xp" => 1000.,
            "game_time" => 60.,
            "game_speed" => 1.,
            "pandora" | "countdown" => 180.,
            _ => 10.,
        })
    }
}

fn valid_sample_value(spec: &Spec, value: f64) -> bool {
    if !value.is_finite() || value < 0. {
        return false;
    }
    match spec.domain {
        "gold" => value <= MONEY && value.fract() == 0.,
        "mana" => value <= MAX,
        "maximum" => (0.01..=1e7).contains(&value),
        "xp" => value <= i32::MAX as f64 && value.fract() == 0.,
        "game_time" => value < 36000.,
        "game_speed" => (0.25..=20.).contains(&value),
        "countdown" | "pandora" => (0.1..=SECOND).contains(&value),
        "item" => value <= MONEY && value.fract() == 0.,
        _ => value <= 1e9,
    }
}

fn validate(rules: &[Rule]) -> Result<Vec<Entry>> {
    if rules.is_empty() || rules.len() > LIMIT {
        return Err(format!("请选择 1 至 {LIMIT} 项规则"));
    }
    let all = specs();
    let mut seen = BTreeMap::new();
    let mut keys = BTreeSet::new();
    let mut result = Vec::new();
    for rule in rules {
        let s = all.iter().find(|s| s.key == rule.key).ok_or("未知规则")?;
        let bad = || format!("{} 参数越界或不完整", s.title);
        let domain = if s.kind == "item" {
            let id = rule
                .item
                .as_deref()
                .filter(|id| {
                    !id.is_empty()
                        && id.len() <= 128
                        && *id != "money"
                        && id.bytes().all(|b| {
                            b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b)
                        })
                })
                .ok_or("请填写物品英文 ID，金币请用金币规则")?;
            format!("item:{id}")
        } else {
            if rule.item.is_some() {
                return Err(bad());
            }
            s.domain.to_owned()
        };
        if let Some(other) = seen.insert(domain.clone(), s.title) {
            return Err(format!("{} 与 {other} 作用于同一项，请只保留一个", s.title));
        }
        keys.insert(s.key);
        if matches!(s.kind, "switch" | "capture") {
            if rule.target.is_some() {
                return Err(bad());
            }
        } else {
            let v = rule
                .target
                .filter(|v| (s.min..=s.max).contains(v))
                .ok_or_else(bad)?;
            if matches!(s.kind, "item" | "fixed" | "floor" | "range") && v.fract() != 0. {
                return Err(bad());
            }
            if s.key == "game_time" && v >= 36000. {
                return Err(bad());
            }
        }
        match (s.kind, rule.upper) {
            ("range", Some(high))
                if high.fract() == 0. && (rule.target.unwrap()..=MONEY).contains(&high) => {}
            ("percent", Some(high)) if high > rule.target.unwrap() && high <= 100. => {}
            ("range" | "percent", _) | (_, Some(_)) => return Err(bad()),
            _ => {}
        }
        if let Some(base) = rule.base {
            if s.kind == "switch"
                || !valid_sample_value(s, base)
                || (s.kind == "capacity" && base.fract() != 0.)
            {
                return Err(bad());
            }
        }
        result.push(Entry {
            spec: s.clone(),
            rule: rule.clone(),
            domain,
        });
    }
    if keys.contains("infinite_items")
        && (keys.contains("item_floor") || keys.contains("item_lock"))
    {
        return Err("无限物品与单项物资规则不可同时试算".into());
    }
    if keys.contains("portal_mana")
        && (keys.contains("infinite_mana") || keys.contains("mana_lock"))
    {
        return Err("传送门法力不减与全局法力规则重叠".into());
    }
    Ok(result)
}

#[derive(Default, Debug, Clone)]
struct Sample {
    world: String,
    pid: u32,
    values: BTreeMap<String, f64>,
    cycle: Option<f64>,
    phase: Option<u64>,
    wave_id: Option<String>,
    chests: Option<u64>,
    spawner: Option<String>,
    paused: bool,
    level: Option<i32>,
}
impl Sample {
    fn value(&self, key: &str) -> Result<f64> {
        self.values
            .get(key)
            .copied()
            .filter(|v| v.is_finite() && *v >= 0.)
            .ok_or_else(|| format!("缺少有效读数 · {key}"))
    }
}
struct Watch {
    token: String,
    rules: Vec<Rule>,
    start: Sample,
    last: Sample,
    index: usize,
    timers: BTreeMap<&'static str, Track>,
}
static ACTIVE: Mutex<Option<Watch>> = Mutex::new(None);

fn check_transition(entries: &[Entry], a: &Sample, b: &Sample) -> Result<()> {
    if a.world.is_empty() || a.pid == 0 || a.world != b.world || a.pid != b.pid {
        return Err("世界或进程已切换，旧规则已停止".into());
    }
    for e in entries {
        if !e.reads() {
            continue;
        }
        let key = e.spec.key;
        let v = b.value(&e.domain)?;
        if e.spec.kind == "timer" {
            if v <= 0. || v > SECOND || v > a.value(&e.domain)? {
                return Err(format!("{}已到零、越界或重新计时，停止试算", e.spec.title));
            }
            if key == "pandora"
                && (a.chests != Some(0)
                    || b.chests != Some(0)
                    || !b.spawner.as_deref().is_some_and(|id| !id.trim().is_empty())
                    || a.spawner != b.spawner)
            {
                return Err("潘多拉盒已出现或生成器变化，停止试算".into());
            }
            if key == "countdown"
                && (b.phase.is_none()
                    || a.phase != b.phase
                    || a.wave_id != b.wave_id
                    || !b.wave_id.as_deref().is_some_and(|id| !id.trim().is_empty()))
            {
                return Err("红门阶段或场景已变化，停止试算".into());
            }
        }
        if key == "game_time"
            && (a.cycle != b.cycle || !b.cycle.is_some_and(|t| v < t && e.target() < t))
        {
            return Err("时刻越过本世界周期或昼夜周期已变化".into());
        }
        if key == "xp_lock" && (a.level != b.level || a.level.is_none()) {
            return Err("等级已变化，停止经验试算".into());
        }
        if key == "mana_lock" && a.value("maximum")? != b.value("maximum")? {
            return Err("法力上限已变化，停止当前法力试算".into());
        }
    }
    Ok(())
}

fn evaluate(e: &Entry, first: Option<&Sample>, now: Option<&Sample>) -> Result<Value> {
    let live = e.reads() && now.is_some();
    let actual = if live {
        now.unwrap().value(&e.domain)?
    } else {
        e.sample()
    };
    let start = if live {
        first.ok_or("缺少起始读数")?.value(&e.domain)?
    } else {
        actual
    };
    let cap = if live && e.domain == "mana" {
        now.unwrap().value("maximum")?
    } else {
        100.
    };
    project(e, actual, start, cap, now.filter(|_| live))
}

// Explicit values also allow an independent disk comparison without
// creating a live session or using the example value from the form.
fn project(e: &Entry, actual: f64, start: f64, cap: f64, now: Option<&Sample>) -> Result<Value> {
    let s = &e.spec;
    let live = now.is_some();
    let t = e.target();
    let mut note = String::new();
    let mut cases = Vec::new();
    let mut projected_duration = None::<f64>;
    let value = match s.kind {
        "range" | "floor" | "fixed" if e.domain == "gold" => {
            let n = t as i64;
            let r = crate::clean_gold_rule(
                if s.kind == "fixed" { "fixed" } else { "floor" },
                Some(n),
                e.rule.upper.map(|n| n as i64),
                Some(n),
            )?;
            let calc = |v: u32| crate::gold_target(&r, v).unwrap_or(v);
            for v in [n - 1, n, n + 1, r.ceiling.unwrap_or(n) + 1]
                .into_iter()
                .collect::<BTreeSet<_>>()
            {
                if (0..=crate::GOLD_ECONOMY_MAX).contains(&v) {
                    cases.push(json!([v, calc(v as u32)]));
                }
            }
            if actual > MONEY {
                return Err("当前金币越界".into());
            }
            calc(actual as u32) as f64
        }
        "percent" => {
            if cap <= 0. || cap > MAX || actual > cap {
                return Err("当前法力或法力上限无效".into());
            }
            let low = cap * t / 100.;
            let fill = cap * e.rule.upper.unwrap() / 100.;
            let calc = |n: f64| if n < low { fill } else { n };
            for n in [low - cap / 100., low, low + cap / 100.] {
                if n >= 0. && n <= cap {
                    cases.push(json!([n, calc(n)]))
                }
            }
            note = format!("低于 {low:.2} 补回至 {fill:.2}，等于阈值时不补");
            calc(actual)
        }
        "capture" => {
            if !(s.min..=s.max).contains(&start) {
                return Err(format!("{}起始读数越界", s.title));
            }
            if e.domain == "maximum" && live && now.unwrap().value("mana")? > start {
                return Err("当前法力已超过原上限，停止上限试算".into());
            }
            note = "以本次首次读数为目标".into();
            start
        }
        "item" if s.key == "item_floor" => actual.max(t),
        "item" | "timer" | "time" => {
            if live && s.key == "game_speed" && now.unwrap().paused {
                note = "已暂停，只比较设定速度，实际速度仍为 0".into()
            }
            t
        }
        "speed" | "duration" | "capacity" | "quantity" => {
            if s.kind == "speed" {
                projected_duration = Some(1. / t);
                note = format!("等量工作耗时为原来的 {:.4} 倍", 1. / t)
            } else if s.kind == "duration" {
                note = format!("等量工作速度为原来的 {:.4} 倍", 1. / t)
            } else if s.kind == "capacity" {
                note = "理论容量，实际取整和装备加成未验证".into()
            }
            actual * t
        }
        "switch" => {
            return Ok(
                json!({"id":e.rule.id(),"title":s.title,"live":false,"original":false,"actual":false,"projected":true,
                "restore":false,"note":"仅模拟开关，实际状态未确认","cases":[]}),
            )
        }
        _ => return Err("不支持此项试算".into()),
    };
    Ok(
        json!({"id":e.rule.id(),"title":s.title,"live":live,"original":start,"actual":actual,"projected":value,
        "restore":actual,"note":note,"cases":cases,"duration_factor":projected_duration}),
    )
}

fn output(entries: &[Entry], watch: Option<&Watch>, action: &str) -> Result<Value> {
    let rows = entries
        .iter()
        .map(|e| {
            let mut row = evaluate(e, watch.map(|v| &v.start), watch.map(|v| &v.last))?;
            if let Some(t) = watch.and_then(|w| w.timers.get(e.spec.key)) {
                row["timer"] = json!(t);
                row["note"] = json!(if t.holds + t.unchanged == 0 {
                    "从首次读数开始试算".to_string()
                } else if t.drop == 0. {
                    "读数未变，未扣减时间".to_string()
                } else {
                    format!("减少 {:.3} 秒，推进至 {:.3} 秒再保持", t.drop, t.advanced)
                });
            }
            if action == "stop" {
                row["projected"] = row["restore"].clone();
                row["note"] = json!("已停止，按末次读数显示");
            }
            Ok(row)
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(
        json!({"ok":true,"read_only":true,"applied":false,"action":action,"rows":rows,
        "token":watch.filter(|_|action!="stop").map(|v|&v.token),
        "pid":watch.map(|v|v.last.pid),"index":watch.map_or(0,|v|v.index)}),
    )
}

fn run(
    state: &mut Option<Watch>,
    action: &str,
    rules: Vec<Rule>,
    token: Option<String>,
    read: impl FnOnce(&[Entry]) -> Result<Sample>,
) -> Result<Value> {
    match (action, token) {
        ("preview", None) => output(&validate(&rules)?, None, action),
        ("start", None) => {
            let entries = validate(&rules)?;
            if !entries.iter().any(Entry::reads) {
                return Err("倍率和开关只计算样例，请至少选择一项读数规则".into());
            }
            let sample = read(&entries)?;
            check_transition(&entries, &sample, &sample)?;
            let mut timers = BTreeMap::new();
            for e in entries.iter().filter(|e| e.spec.kind == "timer") {
                timers.insert(
                    e.spec.key,
                    Track::new(e.target(), sample.value(&e.domain)?)?,
                );
            }
            let w = Watch {
                token: crate::save_snapshots::unique_id(),
                rules,
                start: sample.clone(),
                last: sample,
                index: 1,
                timers,
            };
            let r = output(&entries, Some(&w), action)?;
            *state = Some(w);
            Ok(r)
        }
        ("step" | "stop", Some(t))
            if rules.is_empty() && state.as_ref().is_some_and(|w| w.token == t) =>
        {
            // On a failure never retain a stale target. A late message for an
            // older window cannot take or stop another window's observation.
            let mut w = state.take().unwrap();
            let entries = validate(&w.rules)?;
            if action == "stop" {
                return output(&entries, Some(&w), action);
            }
            let next = read(&entries)?;
            check_transition(&entries, &w.last, &next)?;
            for e in entries.iter().filter(|e| e.spec.kind == "timer") {
                let timer = w.timers.get_mut(e.spec.key).ok_or("计时试算已过期")?;
                timer
                    .advance(next.value(&e.domain)?)
                    .map_err(|why| format!("{} · {why}，停止试算", e.spec.title))?;
            }
            w.last = next;
            w.index += 1;
            let r = output(&entries, Some(&w), action)?;
            *state = Some(w);
            Ok(r)
        }
        _ => Err("试算已停止、已换组或请求已过期".into()),
    }
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn run_rule_trial(action: String, rules: Vec<Rule>, token: Option<String>) -> Value {
    ACTIVE
        .lock()
        .map_err(|_| "规则试算不可用".into())
        .and_then(|mut state| run(&mut state, &action, rules, token, observe::read))
        .unwrap_or_else(|error| json!({"ok":false,"read_only":true,"applied":false,"error":error}))
}
