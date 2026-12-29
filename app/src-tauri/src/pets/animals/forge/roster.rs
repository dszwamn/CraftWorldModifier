use super::{super::catalog, *};
use stats::Stats;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Identity {
    pub obj: u32,
    pub serial: u32,
    pub id: String,
    pub vtable: u32,
    pub transform: u32,
    pub origin: Origin,
    pub key: String,
}

#[derive(Clone, Debug)]
pub(super) struct Actor {
    pub identity: Identity,
    pub col: i32,
    pub row: i32,
    pub stats: Stats,
}
impl Actor {
    pub fn view(&self) -> Value {
        let a = &self.identity;
        let profile = catalog::entry(&a.id);
        let name = profile.map(|p| p.display_name()).unwrap_or(&a.id);
        let kind = profile.map(|p| p.kind.as_str()).unwrap_or("other");
        json!({"key":a.key,"serial":a.serial,"id":a.id,"name":name,"kind":kind,
            "col":self.col,"row":self.row,"hp":self.stats.hp,
            "max_hp":self.stats.max_hp,"scale":(a.origin!=Origin::Life).then_some(self.stats.scale),"health_only":a.origin==Origin::Life,
            "editable":self.reason().is_none(),"reason":self.reason()})
    }
    pub fn reason(&self) -> Option<&'static str> {
        match catalog::entry(&self.identity.id) {
            None => Some("未识别生物定义，仅显示本局读数。"),
            Some(p) if p.kind == "resident" && p.policy != "fortress" => {
                Some("居民和英雄请使用居民列表。")
            }
            Some(p) if p.kind == "pet" => Some("家养宠物请使用宠物管理。"),
            _ => None,
        }
    }
}
pub(super) struct List {
    pub rows: Vec<Actor>,
    pub skipped: usize,
    pub actors: Vec<ctw_game::CreatureRow>,
}

// Never reuse an address supplied by the renderer. The name, game-assigned
// serial, concrete class and owner all belong to the same current individual.
fn instance(p: &mut LiveProcess, world: u32, obj: u32) -> Option<(u32, String, u32, u32)> {
    if !pets::valid_pointer(obj) || obj.checked_add(0x568).is_none() {
        return None;
    }
    let serial = lifecycle::serial_for(p, obj, world)?;
    if !lifecycle::not_leaving(p, obj) {
        return None;
    }
    let vtable = pets::read_u32(p, obj)?;
    if !(0xc34000..0xdf4000).contains(&vtable.checked_sub(p.base)?) {
        return None;
    }
    let transform = pets::read_u32(p, obj + pets::PET_TRANSFORM_OFFSET)?;
    let id = pets::registered_name(p, obj)?;
    if id.is_empty()
        || id.len() > 128
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-. ".contains(&c))
    {
        return None;
    }
    Some((serial, id, vtable, transform))
}

fn inspect(
    p: &mut LiveProcess,
    owner: &World,
    dims: crate::MapDimensions,
    obj: u32,
) -> Option<Actor> {
    let (serial, id, vtable, transform) = instance(p, dims.1, obj)?;
    if !registered_class(p, vtable) {
        return None;
    }
    let (col, row, ..) = pets::registered_location(p, obj, dims)?;
    let stats = stats::read(p, obj)?;
    if lifecycle::serial_for(p, obj, dims.1) != Some(serial) {
        return None;
    }
    let key = crate::save_snapshots::digest(
        format!(
            "forge/{}/{obj}/{serial}/{id}/{vtable}/{transform}",
            owner.token
        )
        .as_bytes(),
    );
    Some(Actor {
        identity: Identity {
            obj,
            serial,
            id,
            vtable,
            transform,
            key,
            origin: Origin::Registry,
        },
        col,
        row,
        stats,
    })
}

// A second, already validated index contains e.g. event monsters absent
// from MonstersManager. It must prove the standard layout independently.
// A scene object's plain HP field is never substituted for a creature's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Origin {
    Registry,
    Primary(u32),
    Life,
}

pub(super) struct Index {
    registered: HashSet<u32>,
    components: HashSet<u32>,
}
impl Index {
    pub fn read(p: &LiveProcess, need_primary: bool) -> Result<Self> {
        let registered = pets::creature_registry(p)?;
        let components = if need_primary {
            let layout = ctw_game::read_layout::ReadLayout::for_build(p.read_only_build());
            pets::manager_members(p, layout.enemies, pets::ENEMY_BEGIN, pets::ENEMY_END)?
        } else {
            HashSet::new()
        };
        Ok(Self {
            registered,
            components,
        })
    }
    fn contains(&self, p: &impl MemorySource, id: &Identity) -> bool {
        match id.origin {
            Origin::Registry => self.registered.contains(&id.obj),
            Origin::Life => false,
            Origin::Primary(vtable) => {
                id.obj
                    .checked_add(pets::PET_COMPONENT_OFFSET)
                    .is_some_and(|c| {
                        self.components.contains(&c) && pets::read_u32(p, c) == Some(vtable)
                    })
            }
        }
    }
}

pub(super) fn recheck(
    p: &mut LiveProcess,
    world: u32,
    index: &Index,
    id: &Identity,
) -> Option<Stats> {
    if !index.contains(p, id) {
        return None;
    }
    let (serial, name, vt, transform) = instance(p, world, id.obj)?;
    if serial != id.serial || name != id.id || vt != id.vtable || transform != id.transform {
        return None;
    }
    let values = stats::read(p, id.obj)?;
    (lifecycle::serial_for(p, id.obj, world) == Some(serial) && lifecycle::not_leaving(p, id.obj))
        .then_some(values)
}

fn registered_class(p: &impl MemorySource, vt: u32) -> bool {
    let Some(locator) = pets::read_u32(p, vt - 4).filter(|&q| pets::valid_pointer(q)) else {
        return false;
    };
    let Some(t) = locator
        .checked_add(12)
        .and_then(|q| pets::read_u32(p, q))
        .filter(|&q| pets::valid_pointer(q))
    else {
        return false;
    };
    let Some(raw) = t.checked_add(8).and_then(|ptr| p.read(ptr, 5).ok()) else {
        return false;
    };
    raw.len() == 5 && (raw.starts_with(b".?AV") || raw.starts_with(b".?AU")) && raw[4] != 0
}
pub(super) fn scan(p: &mut LiveProcess, owner: &World, dims: crate::MapDimensions) -> Result<List> {
    let members = pets::creature_registry(p)?;
    let base = p.base;
    let (actors, _) = ctw_game::Game::new(p, base).scan_creatures_with_diagnostics()?;
    let mut rows: Vec<_> = members
        .iter()
        .filter_map(|&obj| inspect(p, owner, dims, obj))
        .collect();
    for r in &actors {
        if !r.secure
            || !r.editable
            || !matches!(r.category, "monster" | "other")
            || members.contains(&r.object)
        {
            continue;
        }
        let Some(name) = ctw_game::Game::new(p, base).active_primary_id(r) else {
            continue;
        };
        let Some(mut a) = inspect(p, owner, dims, r.object) else {
            continue;
        };
        if r.serial != Some(a.identity.serial) || a.identity.id != name {
            continue;
        }
        let Some(vt) = base.checked_add(r.vtable_rva) else {
            continue;
        };
        a.identity.origin = Origin::Primary(vt);
        rows.push(a);
    }
    let extra = life::collect(p, owner, dims, &actors, true);
    let mut count = HashMap::new();
    for a in &extra {
        *count.entry(a.identity.serial).or_insert(0usize) += 1
    }
    for a in &rows {
        *count.entry(a.identity.serial).or_insert(0usize) += 1
    }
    let now = Index::read(
        p,
        rows.iter().any(|a| a.identity.origin != Origin::Registry),
    )?;
    rows.retain(|a| count[&a.identity.serial] == 1 && now.contains(p, &a.identity));
    rows.extend(
        extra
            .into_iter()
            .filter(|a| count[&a.identity.serial] == 1 && !members.contains(&a.identity.obj)),
    );
    let skipped = members.len().saturating_sub(
        rows.iter()
            .filter(|a| a.identity.origin == Origin::Registry)
            .count(),
    );
    rows.sort_by(|a, b| {
        (&a.identity.id, a.identity.serial).cmp(&(&b.identity.id, b.identity.serial))
    });
    owner.check(p)?;
    Ok(List {
        skipped,
        rows,
        actors,
    })
}

impl List {
    // Match the ordinary roster's read-only display for other layouts, too.
    // These entries have no selectable key on the server.
    pub fn view(&self, p: &mut LiveProcess, owner: &World) -> Result<Vec<Value>> {
        let mut rows: Vec<_> = self.rows.iter().map(Actor::view).collect();
        let mut seen: HashSet<_> = self.rows.iter().map(|v| v.identity.serial).collect();
        let mut remaining: Vec<Value> = self
            .actors
            .iter()
            .map(|r| {
                json!({"id":r.id,"name":r.name,"category":r.category,"serial":r.serial,"hp":r.hp,
                "secure":r.secure,"col":r.position.map(|p|p.col),"row":r.position.map(|p|p.row)})
            })
            .collect();
        super::super::named_roster(p, &self.actors, &mut remaining);
        for row in remaining {
            let Some(serial) = row["serial"].as_u64().and_then(|v| u32::try_from(v).ok()) else {
                continue;
            };
            if serial == 0
                || serial == u32::MAX
                || !row["hp"].as_f64().is_some_and(|v| v > 0.)
                || !row["col"].is_i64()
                || !row["row"].is_i64()
                || !seen.insert(serial)
            {
                continue;
            }
            let id = row["species_id"]
                .as_str()
                .or_else(|| row["id"].as_str())
                .unwrap_or_default();
            let profile = catalog::entry(id);
            let name = profile
                .map(|pr| pr.display_name())
                .or_else(|| row["name"].as_str())
                .unwrap_or(id);
            let kind = profile
                .map(|pr| pr.kind.as_str())
                .or_else(|| row["category"].as_str())
                .unwrap_or("other");
            let why = if row["secure"] == false || matches!(id, "big_plant" | "scorpio_sphinx") {
                "场景生物的体型与生命结构不同，暂不支持改造。"
            } else {
                "未能核实完整的生物身份、体型或生命上限，暂不可改。"
            };
            rows.push(
                json!({"key":format!("view-{serial}"),"serial":serial,"name":name,
                "id":id,"kind":kind,"hp":row["hp"],"col":row["col"],"row":row["row"],
                "max_hp":null,"scale":null,"editable":false,"reason":why}),
            );
        }
        owner.check(p)?;
        Ok(rows)
    }
}

#[cfg(test)]
#[test]
#[ignore = "Local Steam map. Read only. No process suspension or writes."]
fn current_forge_roster_read_only() {
    let r = read_creature_forge();
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["read_only"], true);
    let rows = r["rows"].as_array().unwrap();
    let mut kinds = std::collections::BTreeMap::new();
    let mut keys = HashSet::new();
    for row in rows {
        let id = row["id"].as_str().unwrap();
        assert!(keys.insert(row["key"].as_str().unwrap()));
        *kinds.entry(id).or_insert(0) += 1;
    }
    let page = crate::get_creature_list();
    let existing: HashSet<_> = page["creatures"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|r| r["serial"].as_u64())
        .collect();
    let matching = rows
        .iter()
        .filter(|r| existing.contains(&r["serial"].as_u64().unwrap()))
        .count();
    assert_eq!(r["world_session"], page["world_session"]);
    let mut serials = HashSet::new();
    let mut sample_keys = Vec::new();
    for a in rows {
        assert!(serials.insert(a["serial"].as_u64().unwrap()));
        assert!(a["hp"].as_f64().is_some_and(|v| v > 0.));
        assert!(a.get("object").is_none() && a.get("address").is_none());
        if a["editable"] == true && a["health_only"] == false && sample_keys.len() < 3 {
            sample_keys.push(a["key"].as_str().unwrap().to_string());
        }
    }
    if !sample_keys.is_empty() {
        let n = sample_keys.len();
        let review = preview_creature_forge(
            r["pid"].as_u64().unwrap() as u32,
            r["world_session"].as_str().unwrap().into(),
            sample_keys,
            stats::Changes {
                scale: Some(2.),
                relative: true,
                seconds: 60,
                ..Default::default()
            },
        );
        assert_eq!(review["ok"], true, "{}", review["error"]);
        assert_eq!(review["read_only"], true);
        assert_eq!(review["executed"], false);
        assert_eq!(review["rows"].as_array().unwrap().len(), n);
        assert!(service().job.is_none());
        eprintln!("FORGE_PREVIEW count={n} executed=false");
    }
    let only: Vec<_> = rows
        .iter()
        .filter(|r| r["health_only"] == true)
        .map(|r| &r["id"])
        .collect();
    eprintln!("FORGE_LIFE {}", json!(only));
    eprintln!(
        "FORGE_READ {}",
        json!({"kinds":kinds,"total":rows.len(),
         "editable":rows.iter().filter(|r|r["editable"]==true).count(),
         "skipped":r["skipped"],"existing":existing.len(),"matching":matching,"width":r["width"],"height":r["height"]})
    );
}
