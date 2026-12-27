//! A snapshot can compare both directions without turning a same-name
//! world into a confirmed identity. Skip ambiguous people and missing fields.
use super::{json, name, same_keys, Frame, Result, Value};

pub(crate) fn compare_snapshots(before: &[u8], after: &[u8]) -> Result<Value> {
    let a = Frame::read(before)?;
    let b = Frame::read(after)?;
    let mut rows = Vec::new();
    let mut checked = 0usize;
    let mut unknown = 0usize;
    let mut compare = |serial: u32, who: &str, field: &str, old: Option<f64>, new: Option<f64>| {
        if let (Some(old), Some(new)) = (old, new) {
            checked += 1;
            if old != new {
                rows.push(
                    json!({"serial":serial,"name":who,"field":field,"before":old,"after":new}),
                );
            }
        } else {
            unknown += 1;
        }
    };
    compare(
        0,
        "世界",
        "gold",
        a.gold.as_ref().ok().map(|&n| n as f64),
        b.gold.as_ref().ok().map(|&n| n as f64),
    );
    for key in ["mana", "maximum", "time", "day"] {
        let get = |r: &Result<super::ClockAndMana>| {
            r.as_ref().ok().map(|w| match key {
                "mana" => w.current as f64,
                "maximum" => w.maximum as f64,
                "day" => w.day as f64,
                _ => w.elapsed as f64,
            })
        };
        compare(0, "世界", key, get(&a.world), get(&b.world));
    }
    use super::Field::*;
    for (field, key) in [
        (Level, "level"),
        (Xp, "xp"),
        (AdditionalDwarfs, "additional_dwarfs"),
        (Production, "production"),
        (Hardening, "hardening"),
        (Magic, "magic"),
        (Education, "education"),
    ] {
        compare(
            0,
            "世界",
            key,
            a.value((field, 0)).ok(),
            b.value((field, 0)).ok(),
        );
    }
    let mut matched = 0usize;
    let mut unmatched = None;
    if let (Ok(first), Ok(last)) = (&a.people, &b.people) {
        for (serial, p) in first {
            let Some(q) = last.get(serial).filter(|q| same_keys(p, q)) else {
                continue;
            };
            matched += 1;
            let who = name(p);
            let (c, d) = (p.condition(), q.condition());
            for (field, old, new) in [
                ("hp", c.hp, d.hp),
                ("max_hp", c.max_hp, d.max_hp),
                ("satiety", c.satiety, d.satiety),
                ("x", Some(c.x), Some(d.x)),
                ("y", Some(c.y), Some(d.y)),
            ] {
                compare(*serial, &who, field, old.map(f64::from), new.map(f64::from));
            }
        }
        unmatched = Some(first.len() + last.len() - 2 * matched);
    }
    if checked == 0 {
        return Err("无法核对任何基础字段".into());
    }
    Ok(
        json!({"ok":true,"changes":rows,"matched":matched,"unmatched":unmatched,"checked":checked,"unknown":unknown}),
    )
}
