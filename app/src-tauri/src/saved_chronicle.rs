//! Typed history from a selected save and, where available, its own backup.
//! A common prefix is evidence about rows only, not world or actor identity.
use crate::{inventory_copy::Source, save_map::CatalogWorld, save_snapshots::digest};
use ctw_structure::save_objects::{
    chronicle::{self, Event, Log},
    residents,
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

type Result<T> = std::result::Result<T, String>;

/// Optional support for the separate resident-diff workflow. A log that
/// cannot be parsed must never block an otherwise valid resident comparison.
pub(crate) fn arrivals(previous: &[u8], current: &[u8]) -> BTreeMap<(u32, bool), Vec<u32>> {
    let mut extra = BTreeMap::<_, Vec<_>>::new();
    let (Ok(a), Ok(b)) = (chronicle::inspect(previous), chronicle::inspect(current)) else {
        return extra;
    };
    for r in b.appended_since(&a) {
        if r.standard && r.id == "dwarf_new" {
            if let (Some(index), Some(sex)) = (r.name_index, r.female) {
                extra.entry((index, sex)).or_default().push(r.day);
            }
        }
    }
    extra
}

fn standard_title(id: &str) -> Option<&'static str> {
    Some(match id {
        "dwarf_new" => "矮人到达",
        "dwarf_die" => "矮人死亡",
        "hero_die" => "英雄死亡",
        "monster_wave_good" => "波次记录 · 良好",
        "monster_wave_bad" => "波次记录 · 不利",
        "portal_scroll" => "传送门卷轴",
        "portal_scroll_last" => "最后一张传送门卷轴",
        "alien_capsule_crash" => "太空舱坠毁",
        "alien_spaceship" => "外星飞船",
        "alien_spaceshuttle" => "外星穿梭机",
        "alien_invasion" => "外星入侵",
        "current_day" => "当前天数",
        _ => return None,
    })
}

fn group(e: &Event, keys: usize) -> &'static str {
    match (e.standard, e.id.as_str()) {
        (true, "monster_wave_good" | "monster_wave_bad") => "waves",
        (true, "dwarf_new" | "dwarf_die" | "hero_die") => "people",
        (false, _) if keys != 0 => "pandora",
        _ => "other",
    }
}

fn dictionary(logs: &[&Log], catalog: &Value) -> (Value, Value) {
    let mut keys = BTreeMap::<&str, Vec<(&str, &str)>>::new();
    for line in catalog["events"].as_array().into_iter().flatten() {
        if let (Some(id), Some(key), Some(title)) = (
            line["id"].as_str(),
            line["key"].as_str(),
            line["title"].as_str(),
        ) {
            keys.entry(id).or_default().push((key, title));
        }
    }
    let mut seen = BTreeSet::new();
    let mut types = Vec::new();
    let mut names = BTreeMap::new();
    for r in logs.iter().flat_map(|log| &log.rows) {
        if let (Some(i), Some(f)) = (r.name_index, r.female) {
            let nameset: &[&str] = if f {
                &ctw_game::names::FEMALE_NAMES
            } else {
                &ctw_game::names::MALE_NAMES
            };
            names
                .entry((i, f))
                .or_insert_with(|| json!({"index":i,"female":f,"name":nameset.get(i as usize)}));
        }
        if !seen.insert((&r.id, r.standard)) {
            continue;
        }
        let choices = if r.standard {
            &[][..]
        } else {
            keys.get(r.id.as_str()).map_or(&[][..], Vec::as_slice)
        };
        let title = if r.standard {
            standard_title(&r.id).unwrap_or(&r.id)
        } else {
            choices.first().map_or(r.id.as_str(), |v| v.1)
        };
        types.push(
            json!({"id":r.id,"standard":r.standard,"title":title,"group":group(r,choices.len()),
            "keys":choices.iter().map(|v|v.0).collect::<Vec<_>>()}),
        );
    }
    (json!(types), json!(names.into_values().collect::<Vec<_>>()))
}

struct Observed {
    log: Log,
    sha256: String,
    residents: Option<usize>,
    roster_matches: Option<bool>,
}
impl Observed {
    fn read(raw: &[u8]) -> Result<Self> {
        let log = chronicle::inspect(raw)?;
        let roster = residents::decode(raw).ok();
        let roster_matches = roster.as_ref().map(|people| {
            let mut balance = BTreeMap::<(u32, bool), i64>::new();
            for r in &log.rows {
                if let (true, Some(i), Some(f)) = (r.standard, r.name_index, r.female) {
                    match r.id.as_str() {
                        "dwarf_new" => *balance.entry((i, f)).or_default() += 1,
                        "dwarf_die" => *balance.entry((i, f)).or_default() -= 1,
                        _ => {}
                    }
                }
            }
            for person in people {
                *balance
                    .entry((person.name_index, person.female))
                    .or_default() -= 1;
            }
            balance.values().all(|&n| n == 0)
        });
        Ok(Self {
            log,
            sha256: digest(raw),
            residents: roster.map(|p| p.len()),
            roster_matches,
        })
    }
    fn view(&self) -> Value {
        json!({"sha256":self.sha256,"day":self.log.day,"rows":self.log.rows,
            "residents":self.residents,"roster_matches":self.roster_matches})
    }
}

fn review(source: &Source, roots: &[PathBuf]) -> Result<Value> {
    let (current, backup, reason) =
        match source.with_adjacent(roots, |a, b| Ok((Observed::read(b)?, Observed::read(a)?))) {
            Ok((now, old)) => (now, Some(old), None),
            Err(e) => (Observed::read(&source.read(roots)?)?, None, Some(e)),
        };
    let mut logs = vec![&current.log];
    let common = backup.as_ref().map(|old| {
        logs.push(&old.log);
        current.log.common_prefix(&old.log)
    });
    let (types, names) = dictionary(&logs, &crate::get_pandora_events());
    Ok(
        json!({"ok":true,"read_only":true,"live":false,"source":source,
        "same_world_confirmed":false,"current":current.view(),
        "backup":backup.as_ref().map(Observed::view),"reason":reason,
        "common":common,"types":types,"names":names}),
    )
}

#[tauri::command(async)]
pub(crate) fn read_saved_chronicle(world: CatalogWorld) -> Value {
    let roots = crate::save_roots();
    world
        .bind(&roots)
        .and_then(|selected| {
            let mut report = review(&Source::selected(&selected), &roots)?;
            report["source"] = json!(selected);
            Ok(report)
        })
        .unwrap_or_else(|error| json!({"ok":false,"read_only":true,"live":false,"error":error}))
}

#[cfg(test)]
mod tests;
