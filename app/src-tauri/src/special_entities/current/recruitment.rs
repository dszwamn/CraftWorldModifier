//! Hero statues are registered furniture. Never send heroes, transformed
//! workers or statue names to the ordinary creature factory.
use super::*;
use crate::pets::PetCell;
use std::collections::HashSet;

pub(crate) use ctw_structure::save_objects::residents::HERO_STATUES as HEROES;

pub(crate) fn is_statue(id: &str) -> bool {
    HEROES.iter().any(|&(_, statue)| statue == id)
}

fn statue(id: &str) -> Checked<&'static str> {
    HEROES
        .iter()
        .find(|(hero, _)| *hero == id)
        .map(|x| x.1)
        .ok_or_else(|| "请从英雄列表选择原始英雄，不能独立召唤变身形态".into())
}

const DUPLICATE: &str = "这位英雄已有雕像或已在居民名单中，不能重复招募";
const UNREADABLE: &str = "当前无法核对完整的英雄、雕像或主门信息，请稍后重新读取";

fn verify_xml(items: &str, actors: &str) -> Checked<HashSet<&'static str>> {
    let items = roxmltree::Document::parse(items.trim_start_matches('\u{feff}'))
        .map_err(|_| "未能核对本机英雄雕像定义")?;
    let actors = roxmltree::Document::parse(actors.trim_start_matches('\u{feff}'))
        .map_err(|_| "未能核对本机英雄定义")?;
    Ok(HEROES
        .iter()
        .filter_map(|&(hero, id)| {
            let mut rows = items
                .root_element()
                .children()
                .filter(|e| e.has_tag_name("item") && e.attribute("name") == Some(id));
            let item = rows.next()?;
            if rows.next().is_some() || item.attribute("size") != Some("1.00,2.00") {
                return None;
            }
            let mut links = item.descendants().filter(|e| {
                e.has_tag_name("behaviour") && e.attribute("value") == Some("HeroStatueBehaviour")
            });
            let link = links.next()?;
            let broken = format!("{id}_broken");
            let field = |key: &str| {
                let mut values = link.children().filter(|e| e.has_tag_name(key));
                let value = values.next()?.attribute("value")?;
                values.next().is_none().then_some(value)
            };
            if links.next().is_some()
                || link.attribute("saveable") != Some("true")
                || field("hero") != Some(hero)
                || field("broken") != Some(broken.as_str())
            {
                return None;
            }
            let mut rows = actors
                .root_element()
                .children()
                .filter(|e| e.has_tag_name("creature") && e.attribute("name") == Some(hero));
            let actor = rows.next()?;
            if rows.next().is_some()
                || !actor
                    .descendants()
                    .any(|e| e.has_tag_name("ai") && e.attribute("value") == Some("worker"))
            {
                return None;
            }
            ["HeroBehaviour", "StartupEquipBehaviour"]
                .iter()
                .all(|&tag| {
                    actor
                        .descendants()
                        .any(|e| e.has_tag_name("behaviour") && e.attribute("value") == Some(tag))
                })
                .then_some(hero)
        })
        .collect())
}

fn local_pairs(p: &LiveProcess) -> Checked<HashSet<&'static str>> {
    let file = p
        .image_path()
        .map(std::path::PathBuf::from)
        .ok_or(UNREADABLE)?;
    let dir = file.parent().ok_or(UNREADABLE)?.join("data");
    let xml = |file: &str| -> Checked<String> {
        let path = dir.join(file);
        let len = std::fs::metadata(&path)
            .map_err(|_| "本机缺少英雄 DLC 资料")?
            .len();
        if !(1..=8 * 1024 * 1024).contains(&len) {
            return Err(UNREADABLE.into());
        }
        std::fs::read_to_string(path).map_err(|_| UNREADABLE.into())
    };
    verify_xml(&xml("items_5.xml")?, &xml("creatures_5.xml")?)
}

type Roster = BTreeMap<u32, (String, u32)>;
fn resident<'a>(rows: &'a Roster, hero: &str) -> Option<(&'a str, u32)> {
    rows.values()
        .find(|(id, _)| id == hero || (hero == "hero_skjall" && id == "hero_werewolf"))
        .map(|(id, s)| (id.as_str(), *s))
}
fn existing<'a>(objects: &'a [Value], id: &str) -> Option<&'a Value> {
    objects.iter().find(|o| {
        let test = |k: &str| {
            o[k].as_str()
                .is_some_and(|s| s == id || s.strip_suffix("_broken") == Some(id))
        };
        test("id") || test("item_id")
    })
}

pub(super) fn clear_world(p: &mut LiveProcess, dim: MapDimensions) -> Checked<WorldSnapshot> {
    let scan = crate::world_objects::scan_from(p, dim, Some(false), true)?;
    if scan["unreadable_objects"] != 0 || scan["transient_failures"] != 0 {
        return Err("部分物件正在变化，无法排除已有雕像，请重新读取".into());
    }
    let runtime = runtime_identity(&scan)?;
    let rows = scan
        .get("entities")
        .and_then(Value::as_array)
        .ok_or(UNREADABLE)?
        .clone();
    identity_map(&rows)?;
    if rows
        .iter()
        .filter(|o| o["id"] == "home" && o["registered"] == true)
        .count()
        != 1
    {
        return Err("本局没有可确认的唯一主门，无法进行英雄招募".into());
    }
    Ok(WorldSnapshot { runtime, rows })
}

// Anchor-only scans deliberately do not call into the game. Reserve a
// conservative envelope for large items, even if their anchor is off the tile.
fn overlaps(o: &Value, c: PetCell, dim: MapDimensions) -> bool {
    let (Some(x), Some(y)) = (o["col"].as_i64(), o["row"].as_i64()) else {
        return true;
    };
    let radius = |name: &str, size: f32| {
        let cells = (o[name].as_f64().unwrap_or(0.) / f64::from(size))
            .ceil()
            .clamp(1., 256.) as i64;
        cells - 1
    };
    let (dx, dy) = (
        radius("world_width", dim.4 / dim.2 as f32),
        radius("world_height", dim.5 / dim.3 as f32),
    );
    let (col, row) = (i64::from(c.col), i64::from(c.row));
    (col - x).abs() <= dx && row >= y - dy && row <= y + dy + 1
}

pub(crate) struct Town {
    before: WorldSnapshot,
    dims: MapDimensions,
    residents: Roster,
    ready: HashSet<&'static str>,
}
impl Town {
    pub(crate) fn read(
        p: &mut LiveProcess,
        pid: u32,
        session: &str,
        known: &HashSet<String>,
    ) -> Checked<Self> {
        placement_ready(p)?;
        let dims = crate::map_dimensions(p, p.base)?;
        let before = clear_world(p, dims)?;
        if before.runtime.pid != pid || before.runtime.world_session != session {
            return Err(SWITCHED.into());
        }
        let residents = crate::dwarf_spawn::resident_classes(p)?;
        let pairs = local_pairs(p)?;
        let catalog = crate::world_objects::catalog_items(p, dims.1, HEROES.iter().map(|x| x.1))?;
        let blocks = crate::map_edit::structure_names(p, dims.1)?;
        let ready = HEROES
            .iter()
            .filter_map(|&(id, key)| {
                (known.contains(id)
                    && pairs.contains(id)
                    && catalog.get(key).is_some_and(Option::is_some)
                    && blocks.values().filter(|v| v.as_str() == key).count() == 1)
                    .then_some(id)
            })
            .collect();
        world(p, &before)?;
        Ok(Self {
            before,
            dims,
            residents,
            ready,
        })
    }
    fn available(&self, hero: &str) -> Checked<&'static str> {
        let id = statue(hero)?;
        if resident(&self.residents, hero).is_some() || existing(&self.before.rows, id).is_some() {
            return Err(DUPLICATE.into());
        }
        if !self.ready.contains(hero) {
            return Err("未核对到本局英雄 DLC、雕像和英雄的完整对应关系".into());
        }
        if self.residents.len() >= 256 {
            return Err("当前居民过多，无法安全核对新成员".into());
        }
        Ok(id)
    }
    pub(crate) fn describe(&self, hero: &str) -> Value {
        let Ok(id) = statue(hero) else {
            return Value::Null;
        };
        let member = resident(&self.residents, hero);
        let found = existing(&self.before.rows, id);
        let placed = found.map(|o| json!({"col":o["col"],"row":o["row"],"serial":o["serial"]}));
        let (state, message) = if let Some((_, number)) = member {
            (
                "recruited",
                format!("已在居民名单中 · 编号 {number}。每位英雄只能招募一次。"),
            )
        } else if let Some(o) = found {
            let where_at = format!("({}, {})", o["col"], o["row"]);
            if o["id"].as_str().is_some_and(|n| n.ends_with("_broken")) {
                (
                    "broken",
                    format!("在 {where_at} 找到破损雕像，请先在游戏中处理。"),
                )
            } else {
                ("placed",format!("雕像在 {where_at}，尚未在居民名单中确认英雄。请让游戏运行一段时间，再重新读取。"))
            }
        } else if let Err(problem) = self.available(hero) {
            ("unavailable", problem)
        } else {
            ("ready", "选定雕像位置，由游戏从主门招募英雄。".to_owned())
        };
        json!({"type":"hero","statue":id,"state":state,"message":message,
          "site":placed,"resident_serial":member.map(|v|v.1)})
    }
    pub(crate) fn positions(&self, p: &mut LiveProcess) -> BTreeMap<u32, Value> {
        let mut found = BTreeMap::new();
        if !self
            .residents
            .values()
            .any(|(id, _)| id.starts_with("hero_"))
        {
            return found;
        }
        let crew = crate::read_dwarves_from(p);
        let (_, _, w, h, ww, wh) = self.dims;
        if crew.world_session.as_deref() != Some(&self.before.runtime.world_session) {
            return found;
        }
        for mark in crate::map_markers(
            &crew,
            p.pid,
            w as u32,
            h as u32,
            ww / w as f32,
            wh / h as f32,
        ) {
            let Some(address) = mark["address"]
                .as_str()
                .and_then(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok())
            else {
                continue;
            };
            if let Some((role, serial)) = self.residents.get(&address) {
                if role.starts_with("hero_")
                    && crate::dwarf_spawn::worker_serial(p, address).ok() == Some(*serial)
                {
                    found.insert(*serial, json!({"col":mark["col"],"row":mark["row"]}));
                }
            }
        }
        found
    }
    pub(crate) fn mask(&self, terrain: &[u8]) -> String {
        let w = self.dims.2 as usize;
        terrain
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let c = PetCell {
                    col: (i % w) as i32,
                    row: (i / w) as i32,
                };
                if v == b'+' && self.before.rows.iter().any(|r| overlaps(r, c, self.dims)) {
                    '-'
                } else {
                    v as char
                }
            })
            .collect()
    }
}

/// A short-lived, single-use permit bound to the actual 1x2 footprint,
/// including its support. It never authorizes generic map object creation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Site {
    hero: &'static str,
    item: &'static str,
    pub(super) cell: PetCell,
    owner: RuntimeIdentity,
    cells: [[u8; 4]; 3],
}
impl Site {
    pub(crate) fn statue_id(&self) -> &'static str {
        self.item
    }
    pub(crate) fn signature(&self) -> &str {
        &self.owner.signature
    }
    fn unchanged(&self, other: &Self) -> Checked<()> {
        if self != other {
            Err("英雄、雕像落点或世界有变化，请重新选择".into())
        } else {
            Ok(())
        }
    }
    pub(super) fn recheck(&self, p: &mut LiveProcess, now: &WorldSnapshot) -> Checked<()> {
        require_same_runtime(&self.owner, &now.runtime)?;
        let dims = world(p, now)?;
        let people = crate::dwarf_spawn::resident_classes(p)?;
        self.unchanged(&inspect(p, dims, now, &people, self.hero, self.cell)?)
    }
}

fn inspect(
    p: &LiveProcess,
    dims: MapDimensions,
    now: &WorldSnapshot,
    people: &Roster,
    hero: &'static str,
    cell: PetCell,
) -> Checked<Site> {
    let id = statue(hero)?;
    if resident(people, hero).is_some() || existing(&now.rows, id).is_some() {
        return Err(DUPLICATE.into());
    }
    if people.len() >= 256
        || now
            .rows
            .iter()
            .filter(|o| o["id"] == "home" && o["registered"] == true)
            .count()
            != 1
    {
        return Err(UNREADABLE.into());
    }
    cell.validate(p, dims)?;
    if now.rows.iter().any(|o| overlaps(o, cell, dims)) {
        return Err("雕像需要两格净空，请避开主门和已有物件".into());
    }
    let (x, y) = (cell.col, cell.row);
    let cells = [
        free(p, dims, now, x, y - 1)?,
        free(p, dims, now, x, y)?,
        layers(p, dims, x, y + 1)?,
    ];
    Ok(Site {
        hero,
        item: id,
        cell,
        owner: now.runtime.clone(),
        cells,
    })
}

impl Town {
    pub(crate) fn review(
        &self,
        p: &mut LiveProcess,
        hero: &'static str,
        c: PetCell,
    ) -> Checked<Site> {
        self.available(hero)?;
        let site = inspect(p, self.dims, &self.before, &self.residents, hero, c)?;
        let _ = ItemPlacement::recruit(p, &self.before, &site)?;
        Ok(site)
    }

    pub(crate) fn commit(&self, p: &mut LiveProcess, site: &Site) -> Checked<Value> {
        let _lock = ENTITY_LOCK
            .try_lock()
            .map_err(|_| "正在处理其他地图对象，请稍后再试")?;
        if crate::map_write_guard("请先允许本次放置雕像").is_some() {
            return Err("当前地图未开启编辑，无法放置英雄雕像".into());
        }
        site.unchanged(&self.review(p, site.hero, site.cell)?)?;
        let request = ItemPlacement::recruit(p, &self.before, site)?;
        let result = match crate::pets::place_world_item(p, &request) {
            Ok(created) => check_spawn(p, &request, created),
            Err((false, error)) => return Err(error),
            Err((true, error)) => Err(error),
        };
        let base = json!({"species":site.hero,"statue":site.item,"pid":site.owner.pid,
            "world_session":site.owner.world_session,"col":site.cell.col,"row":site.cell.row,
            "submitted":true,"retry_safe":false,"generated":0});
        let mut reply = base;
        match result {
            Ok(o)
                if o["serial"]
                    .as_u64()
                    .is_some_and(|s| s != 0 && s < u32::MAX as u64)
                    && o["id"] == site.item
                    && o["col"] == site.cell.col
                    && o["row"] == site.cell.row =>
            {
                reply["ok"] = json!(true);
                reply["state"] = json!("statue_verified");
                reply["statue_serial"] = o["serial"].clone();
            }
            other => {
                reply["ok"] = json!(false);
                reply["state"] = json!("unconfirmed");
                reply["error"] = json!(format!(
                    "雕像放置已提交，{}。请先重新读取，勿重复操作。",
                    other.err().unwrap_or_else(|| "未能确认雕像编号".into())
                ));
            }
        }
        Ok(reply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "read-only, live session"]
    fn check_hero_choices_read_only() {
        use crate::pets::animals::{get_ground_animal_map, preview_ground_animal};
        let mut p = LiveProcess::attach(crate::GAME_EXE).unwrap();
        let pid = p.pid;
        let slot = crate::active_profile::Profile::read(&p, p.base).unwrap();
        let owner = crate::world_session::source(&mut p).unwrap();
        let data = get_ground_animal_map(pid, owner.clone());
        let rows = data["catalog"].as_array().unwrap();
        let count = rows.iter().filter(|a| a["kind"] == "hero").count();
        let c = PetCell { col: 144, row: 30 };
        let terrain = data["hero_terrain"].as_str().unwrap();
        let w = data["width"].as_u64().unwrap() as usize;
        let index = c.row as usize * w + c.col as usize;
        let mut verified = 0;
        let mut disabled = vec![];
        for &(id, item) in HEROES {
            let row = rows.iter().find(|v| v["id"] == id).unwrap();
            let target = if terrain.as_bytes().get(index) == Some(&b'+') {
                c
            } else {
                let i = terrain.bytes().position(|v| v == b'+').unwrap();
                PetCell {
                    col: (i % w) as i32,
                    row: (i / w) as i32,
                }
            };
            let a = preview_ground_animal(id.into(), target, pid, owner.clone(), None);
            if row["enabled"] == true {
                assert_eq!(a["ok"], true, "{a}");
                assert_eq!(a["mode"], "statue");
                assert_eq!(a["statue"], item);
                verified += 1;
            } else {
                assert_eq!(a["ok"], false);
                disabled.push((id, row["hero"]["state"].clone()));
            }
        }
        for (id, cc, points) in [
            ("hero_werewolf", c, None),
            ("hero_barry", c, Some(vec![c, c])),
            ("hero_barry", PetCell { col: -1, row: 30 }, None),
            ("hero_barry", PetCell { col: 144, row: 31 }, None),
        ] {
            let r = preview_ground_animal(id.into(), cc, pid, owner.clone(), points);
            assert_eq!(r["ok"], false);
            assert_eq!(r["submitted"], false);
        }
        let before = crate::dwarf_spawn::resident_classes(&mut p).unwrap().len();
        println!(
            "LOOK_ONLY {}",
            json!({"pid":pid,"slot":slot.slot,"game":slot.game,"world":owner,"count":count,"ready":verified,
            "blocked":disabled,"room":terrain.as_bytes().get(index)==Some(&b'+'),"residents":before,"submitted":0})
        );
        assert_eq!(count, 9);
    }

    fn snapshot() -> Site {
        Site {
            hero: "hero_barry",
            item: "hero_barry_statue",
            cell: PetCell { col: 144, row: 30 },
            owner: RuntimeIdentity {
                pid: 7,
                signature: "origin".to_string(),
                world_session: "a".repeat(64),
            },
            cells: [[0; 4]; 3],
        }
    }
    #[test]
    fn exact_pairing_excludes_transformed_actor_and_keeps_game_spellings() {
        let roles = HEROES.iter().map(|x| x.0).collect::<HashSet<_>>();
        let statues = HEROES.iter().map(|x| x.1).collect::<HashSet<_>>();
        assert_eq!((roles.len(), statues.len()), (9, 9));
        for &(id, title) in ctw_game::hero::HERO_NAMES {
            assert!(roles.contains(id));
            assert_eq!(crate::pets::animals::hero_title(id), Some(title));
        }
        assert_eq!(statue("hero_scientist").unwrap(), "hero_scientist_satue");
        assert_eq!(statue("hero_skjall").unwrap(), "hero_werewolf_statue");
        assert_eq!(statue("hero_monkey_king").unwrap(), "monkey_king_statue");
        for bad in [
            "hero_werewolf",
            "worker",
            "hero_dragon_mag",
            "hero_magni_statue",
            "hero_frog\0",
        ] {
            assert!(statue(bad).is_err());
            assert_eq!(is_statue(bad), bad == "hero_magni_statue");
        }
        for (_, item) in HEROES {
            assert!(is_statue(item));
            assert!(!crate::special_entities::policy::known(item));
            assert!(!crate::special_entities::policy::removable(item));
        }
    }
    #[test]
    fn changed_site_head_floor_session_or_role_invalidates_confirmation() {
        let a = snapshot();
        for i in 0..8 {
            let mut b = a.clone();
            match i {
                0..=2 => b.cells[i][0] = 1,
                3 => b.owner.world_session = "b".repeat(64),
                4 => b.owner.pid = 8,
                5 => b.cell.col += 1,
                6 => b.hero = "hero_frog",
                _ => b.item = "hero_frog_statue",
            }
            assert!(a.unchanged(&b).is_err())
        }
        assert!(a.unchanged(&a).is_ok());
    }
    #[test]
    fn no_duplicate_for_broken_statue_or_wolf_form() {
        let rows = vec![
            json!({"id":"hero_barry_statue_broken"}),
            json!({"item_id":"hero_monkey_king_statue"}),
        ];
        assert!(existing(&rows, "hero_barry_statue").is_some());
        assert!(existing(&rows, "hero_monkey_king_statue").is_some());
        assert!(existing(&rows, "hero_girl_nature_statue").is_none());
        let people = Roster::from([
            (15, ("hero_werewolf".into(), 22)),
            (16, ("hero_girl_nature".into(), 45)),
        ]);
        assert!(resident(&people, "hero_skjall").is_some());
        assert_eq!(
            resident(&people, "hero_girl_nature"),
            Some(("hero_girl_nature", 45))
        );
        assert!(resident(&people, "hero_barry").is_none());
    }
    #[test]
    fn avoid_both_target_tiles_and_objects_extending_across_an_anchor() {
        let cell = snapshot().cell;
        let dims = (0, 0, 230, 100, 23000., 10000.);
        for y in [29, 30] {
            assert!(overlaps(
                &json!({"col":144,"row":y,"world_width":100.,"world_height":100.}),
                cell,
                dims
            ));
        }
        assert!(overlaps(
            &json!({"col":143,"row":28,"world_width":200.,"world_height":200.}),
            cell,
            dims
        ));
        assert!(!overlaps(
            &json!({"col":143,"row":28,"world_width":100.,"world_height":100.}),
            cell,
            dims
        ));
    }
    #[test]
    fn reject_changed_or_ambiguous_installation() {
        let item = r#"<item name="hero_barry_statue" size="1.00,2.00"><this><behaviour value="HeroStatueBehaviour" saveable="true"><hero value="hero_barry"/><broken value="hero_barry_statue_broken"/></behaviour></this></item>"#;
        let roles = r#"<all><creature name="hero_barry"><params><ai value="worker"/></params><behaviour value="HeroBehaviour"/><behaviour value="StartupEquipBehaviour"/></creature></all>"#;
        let a = format!("<items>{item}</items>");
        assert_eq!(verify_xml(&a, roles).unwrap().len(), 1);
        for invalid in [
            a.replace("1.00,2.00", "1.00,1.00"),
            a.replace("value=\"hero_barry\"", "value=\"hero_frog\""),
            format!("<items>{item}{item}</items>"),
            a.replace("saveable=\"true\"", "saveable=\"false\""),
        ] {
            assert!(verify_xml(&invalid, roles).unwrap().is_empty());
        }
        assert!(
            verify_xml(&a, &roles.replace("StartupEquipBehaviour", "other"))
                .unwrap()
                .is_empty()
        );
        assert!(verify_xml(&a, &roles.replace("worker", "BaseMob"))
            .unwrap()
            .is_empty());
    }
    #[test]
    #[ignore = "read-only, requires a user-loaded local game"]
    fn hero_roster_read_only() {
        let mut p = LiveProcess::attach(crate::GAME_EXE).unwrap();
        let base = p.base;
        let dims = crate::map_dimensions(&mut p, base).unwrap();
        let classes = crate::dwarf_spawn::resident_classes(&mut p);
        let counts = classes.as_ref().map(|values| {
            values.values().fold(BTreeMap::new(), |mut b, (id, _)| {
                *b.entry(id).or_insert(0) += 1;
                b
            })
        });
        let registered =
            crate::world_objects::catalog_items(&p, dims.1, HEROES.iter().map(|x| x.1)).unwrap();
        let names = crate::map_edit::structure_names(&mut p, dims.1).unwrap();
        let scan = crate::world_objects::scan_from(&mut p, dims, Some(false), true).unwrap();
        let mut info = scan.clone();
        info.as_object_mut().unwrap().retain(|k, _| {
            matches!(
                k.as_str(),
                "unreadable"
                    | "unreadable_objects"
                    | "count"
                    | "filtered_fragments"
                    | "destroyed_count"
            )
        });
        let objects = world_snapshot_for(&mut p, dims, true).unwrap();
        println!("HERO_ONLY classes={counts:?} defs={} blocks={} scan={info} rows={} statue={} factory={:?} submitted=0",
          registered.values().flatten().count(),names.values().filter(|n|is_statue(n)).count(),objects.rows.len(),
          objects.rows.iter().filter(|r|r["id"].as_str().is_some_and(is_statue)).count(),placement_ready(&p));
        assert!(classes.is_ok());
        let defs = HEROES.iter().map(|x| x.0.to_owned()).collect();
        let town = Town::read(
            &mut p,
            objects.runtime.pid,
            &objects.runtime.world_session,
            &defs,
        )
        .unwrap();
        let ready = town.ready.len();
        println!("HERO_POS {:?}", town.positions(&mut p));
        let normal = world_snapshot(&mut p).unwrap();
        let diff = town
            .before
            .rows
            .iter()
            .filter(|r| !normal.rows.iter().any(|o| o["address"] == r["address"]))
            .map(|r| r["id"].clone())
            .collect::<Vec<_>>();
        println!(
            "SCOPES ordinary={} complete={} differences={:?}",
            normal.rows.len(),
            town.before.rows.len(),
            diff
        );
        if town.available("hero_barry").is_ok() {
            let pt = PetCell { col: 144, row: 30 };
            if let Ok(site) = town.review(&mut p, "hero_barry", pt) {
                let request = ItemPlacement::recruit(&mut p, &town.before, &site).unwrap();
                for _ in 0..3 {
                    std::thread::sleep(Duration::from_millis(90));
                    let again = request.snapshot(&mut p, dims).unwrap();
                    validate_spawn_state(&town.before, &again, &[]).unwrap();
                    site.recheck(&mut p, &again).unwrap();
                }
                println!("SELF_CHECK read-only repeated=3 submitted=0");
            }
        }
        let c = PetCell { col: 144, row: 30 };
        println!(
            "HERO_ONLY verified={ready} at_room={:?}",
            town.review(&mut p, "hero_barry", c).map(|_| "preview")
        );
        assert_eq!(ready, 9);
    }
}
