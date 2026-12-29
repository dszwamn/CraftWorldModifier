//! The picker accepts exact, compiled catalog IDs only. A file in the game
//! directory is insufficient evidence that an expansion is present in a world.
use super::routes::{route, Route};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::SystemTime,
};

#[derive(Debug, Deserialize, PartialEq, Eq)]
pub(super) struct Profile {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub policy: String,
    pub source: String,
    pub ai: String,
    #[serde(default)]
    parent: Option<String>,
    #[serde(default)]
    logic: Option<String>,
    #[serde(rename = "mod")]
    pub external: bool,
    pub height: u8,
    pub wide: bool,
    pub listed: bool,
}
static BOOK: OnceLock<Vec<Profile>> = OnceLock::new();
pub(super) fn book() -> &'static [Profile] {
    BOOK.get_or_init(|| {
        serde_json::from_str(include_str!("../../data/creature_profiles.json")).unwrap_or_default()
    })
}
pub(super) fn entry(id: &str) -> Option<&'static Profile> {
    static INDEX: OnceLock<HashMap<&'static str, &'static Profile>> = OnceLock::new();
    INDEX
        .get_or_init(|| book().iter().map(|v| (v.id.as_str(), v)).collect())
        .get(id)
        .copied()
}

fn valid_id(id: &str) -> bool {
    (1..=32).contains(&id.len())
        && id
            .bytes()
            .all(|b| b == b'_' || b.is_ascii_lowercase() || b.is_ascii_digit())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::pets) struct Species(&'static Profile);
impl Species {
    pub(in crate::pets) fn id(self) -> &'static str {
        self.0.id.as_str()
    }
    pub(super) fn encounter(self) -> Option<super::encounter::Encounter> {
        super::encounter::Encounter::of(self.0)
    }
    pub(in crate::pets) fn scene_actor(self) -> bool {
        crate::world_objects::encounters::Body::for_id(self.id()).is_some()
    }
    pub(in crate::pets) fn needs_site(self) -> bool {
        self.encounter().is_some()
    }
    pub(in crate::pets) fn wet(self) -> bool {
        self.0.policy == "water"
    }
    pub(super) fn profile(self) -> &'static Profile {
        self.0
    }
    // The general parser continues to refuse pets. The picker has additional
    // checks on the house, live actor class, and companion roster.
    pub(super) fn picker(id: &str) -> Result<Self, String> {
        if let Some(p) = entry(id).filter(|p| p.special_only() && valid_id(&p.id)) {
            return Ok(Self(p));
        }
        Self::parse(id)
    }
    pub(super) fn parse(id: &str) -> Result<Self, String> {
        let p = entry(id).ok_or("目录中没有这个生物")?;
        if p.special_only() {
            return Err("需要专属生物的场地和身份核对".into());
        }
        if let Some(reason) = p.fixed_reason() {
            return Err(reason.to_string());
        }
        Ok(Self(p))
    }
}
impl Profile {
    pub(super) fn display_name(&self) -> &str {
        match self.id.as_str() {
            "imp_cargo" => "搬运小精灵",
            "hero_werewolf" => "狼人沃尔夫 · 变身形态",
            _ => &self.name,
        }
    }
    fn special_only(&self) -> bool {
        self.companion()
            || matches!(
                route(self),
                Some(Route::Encounter(_) | Route::Burrow | Route::Carrier)
            )
    }
    pub(super) fn companion(&self) -> bool {
        self.kind == "pet" && matches!(route(self), Some(Route::Pet(_)))
    }
    pub(super) fn single(&self) -> bool {
        route(self).is_some_and(Route::single)
    }
    pub(super) fn fixed_reason(&self) -> Option<&'static str> {
        if !valid_id(&self.id) {
            return Some("无法完整核实该生物的名称");
        }
        if matches!(self.policy.as_str(), "event" | "colony") && route(self).is_some() {
            return None;
        }
        match self.policy.as_str() {
            "dedicated" if self.kind == "pet" => Some("请到「宠物管理」生成，以保留宠物归属"),
            "dedicated" => Some("请使用「生成矮人」，保留居民档案和技能"),
            "fortress"
                if self.kind == "resident"
                    && self.ai == "BaseMob"
                    && self.source == "data/creatures_6.xml"
                    && matches!(
                        self.id.as_str(),
                        "dwarf_fortress"
                            | "dwarf_fortress_female"
                            | "dwarf_fortress_bow"
                            | "dwarf_fortress_bow_female"
                            | "dwarf_fortress_sword"
                            | "dwarf_fortress_sword_female"
                            | "dwarf_peasant"
                            | "dwarf_peasant_female"
                    ) =>
            {
                None
            }
            "dependent" if self.id == "hero_werewolf" => {
                Some("由沃尔夫进入战斗后变身，脱战后返回原形。请通过沃尔夫雕像招募。")
            }
            "dependent" if self.id.starts_with("hero_") => {
                Some("英雄需要游戏的招募和初始装备流程。请使用游戏内的英雄招募。")
            }
            "dependent" => Some("需要宠物或随从归属，无法单独放置"),
            "colony" => Some("甲虫子代需要对应虫群和王后，无法单独放置"),
            "event" => Some(match self.id.as_str() {
                "ww_shield_beetle_tail" => "持盾者会自己生成尾部。单独放置尾部无法绑定本体。",
                "imp_cargo" => "搬运小精灵的行为定义未核实，未分派货运任务。",
                _ => "缺少已核实的完整场景或生成条件。",
            }),
            "ordinary" | "water"
                if matches!(self.kind.as_str(), "monster" | "animal" | "water") =>
            {
                None
            }
            _ => Some("当前版本不能核对该物种"),
        }
    }
    pub(super) fn reason(
        &self,
        known: &HashSet<String>,
        count: usize,
        has_long: bool,
    ) -> Option<&'static str> {
        if !self.companion() {
            if let Some(problem) = self.fixed_reason() {
                return Some(problem);
            }
        }
        if let Some(r) = route(self) {
            if !known.contains(&self.id) {
                return Some("本机定义、所属资料包或关联行为未能核实");
            }
            if r.required().is_some_and(|s| !known.contains(s)) {
                return Some("未核对到持盾者的尾部配套定义");
            }
        }
        if self.id.len() > 15 && !has_long {
            return Some("本局未能验证长名称支持，请检查版本后重新读取");
        }
        if known.contains(&self.id) || count > 0 {
            return None;
        }
        Some(if self.external {
            "本局未核实该模组、物种定义或其继承来源"
        } else if self.source == BASE {
            "未从当前游戏目录核实物种定义或活动个体"
        } else {
            "本局未核实对应 DLC、物种定义或其继承来源"
        })
    }
}

const BASE: &str = "data/creatures.xml";
// Each triplet consists of distinct IDs unique to the corresponding pack
// across the inspected block catalogs. Look them up in the live table, not
// the editor's merged offline catalog. No arbitrary paths come from the UI.
const SOURCES: &[(&str, &[&str])] = &[
    (BASE, &[]),
    (
        "data/creatures_1.xml",
        &["dig_machine", "dig_machine_crystal", "pirate_ship"],
    ),
    (
        "data/creatures_2.xml",
        &["wall_mine", "ladder_mine", "box_mine_01"],
    ),
    (
        "data/creatures_3.xml",
        &["block_land_01", "block_stone_01", "column_luxury"],
    ),
    (
        "data/creatures_4.xml",
        &["stone_with_moss", "statue_hill", "statue_hill_male"],
    ),
    (
        "data/creatures_5.xml",
        &[
            "monkey_king_statue",
            "hero_frog_statue",
            "hero_priestess_statue",
        ],
    ),
    (
        "data/creatures_6.xml",
        &[
            "block_evil_dungeon",
            "block_evil_facade",
            "block_gnomes_facade",
        ],
    ),
    (
        "data/creatures_7.xml",
        &["stone_eater_rock_block", "fire_tower", "stone_eater_cave"],
    ),
    (
        "data/creatures_8.xml",
        &["growth_carrot", "seed_carrot", "farm_block"],
    ),
    (
        "data/creatures_11.xml",
        &["alien_block", "alien_base_block", "alien_lab_block"],
    ),
    (
        "data/creatures_12.xml",
        &["block_oak_bark", "block_oak_leaf", "block_oak_root"],
    ),
    (
        "data/creatures_15.xml",
        &["block_obsidian", "obsidian_table_01", "obsidian_lamp_01"],
    ),
    (
        "data/creatures_16.xml",
        &["primal_block_01", "primal_block_02", "primal_block_03"],
    ),
    (
        "mods/checkmate/data/creatures.xml",
        &[
            "service_boss1_spawner",
            "service_boss2_spawner",
            "service_boss3_spawner",
        ],
    ),
];

fn pack_present(ids: &HashSet<&str>, keys: &[&str]) -> bool {
    keys.iter().all(|k| ids.contains(k))
}

// Some game files use long dashed comment rulers which strict XML rejects.
// Remove entire comments, never parse commented-out creatures or partial XML.
pub(super) fn without_comments(mut raw: &str) -> Option<String> {
    let mut out = String::with_capacity(raw.len());
    while let Some((before, comment)) = raw.split_once("<!--") {
        out.push_str(before);
        out.push(' ');
        raw = comment.split_once("-->")?.1;
    }
    out.push_str(raw);
    Some(out)
}

fn index_source(source: &str, raw: &str) -> HashSet<String> {
    let Some(xml) = without_comments(raw.trim_start_matches('\u{feff}')) else {
        return HashSet::new();
    };
    let Ok(doc) = roxmltree::Document::parse(&xml) else {
        return HashSet::new();
    };
    let mut good = HashSet::new();
    let mut seen = HashSet::new();
    for c in doc
        .root_element()
        .children()
        .filter(|e| e.has_tag_name("creature"))
    {
        let Some(id) = c.attribute("name") else {
            continue;
        };
        let Some(p) = entry(id) else {
            continue;
        };
        let guard_alias = source == "data/creatures_8.xml"
            && p.policy == "fortress"
            && p.id.starts_with("dwarf_fortress")
            && p.source == "data/creatures_6.xml";
        if (!guard_alias && p.source != source) || c.attribute("merge") == Some("partial") {
            continue;
        }
        if !seen.insert(id) {
            good.remove(id);
            continue;
        }
        if p.parent.as_deref() != c.attribute("from") || p.ai.is_empty() {
            continue;
        }
        let mut ai = c
            .children()
            .filter(|n| n.has_tag_name("params"))
            .flat_map(|n| n.children().filter(|a| a.has_tag_name("ai")));
        let found = match ai.next() {
            Some(node) => node.attribute("value"),
            None => p
                .parent
                .as_deref()
                .and_then(entry)
                .map(|base| base.ai.as_str()),
        };
        if ai.next().is_some() || found != Some(&p.ai) {
            continue;
        }
        if let Some(behavior) = p.logic.as_deref() {
            if !c
                .descendants()
                .any(|n| n.has_tag_name("behaviour") && n.attribute("value") == Some(behavior))
            {
                continue;
            }
        }
        if route(p).is_some_and(|r| !r.verify(c, p.parent.is_some())) {
            continue;
        }
        good.insert(id.to_owned());
    }
    good
}

fn complete_lineage<'a>(mut p: &'a Profile, known: &HashSet<String>) -> bool {
    for _ in 0..=book().len() {
        if !known.contains(&p.id) {
            return false;
        }
        let Some(parent) = p.parent.as_deref() else {
            return true;
        };
        let Some(base) = entry(parent) else {
            return false;
        };
        p = base;
    }
    false
}

struct FileIndex {
    time: SystemTime,
    size: u64,
    known: HashSet<String>,
}
#[derive(Default)]
struct Cache {
    dir: PathBuf,
    files: HashMap<&'static str, FileIndex>,
}
fn load(dir: &Path, source: &'static str, cache: &mut Cache) -> Option<HashSet<String>> {
    let file = dir.join(source);
    let meta = file.symlink_metadata().ok()?;
    let size = meta.len();
    let time = meta.modified().ok()?;
    if !meta.is_file() || size > 8_000_000 {
        return None;
    }
    if let Some(c) = cache
        .files
        .get(source)
        .filter(|v| v.time == time && v.size == size)
    {
        return Some(c.known.clone());
    }
    if !file.canonicalize().ok()?.starts_with(dir) {
        return None;
    }
    let xml = std::fs::read_to_string(&file).ok()?;
    if xml.len() as u64 != size || file.metadata().ok()?.modified().ok()? != time {
        return None;
    }
    let known = index_source(source, &xml);
    cache.files.insert(
        source,
        FileIndex {
            size,
            time,
            known: known.clone(),
        },
    );
    Some(known)
}
pub(super) fn verified_definitions(
    dir: Option<&Path>,
    names: &BTreeMap<u16, String>,
    sources: &mut Vec<&'static str>,
) -> HashSet<String> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    let Some(dir) = dir.and_then(|d| d.canonicalize().ok()) else {
        return HashSet::new();
    };
    let Ok(mut cache) = CACHE.get_or_init(|| Mutex::new(Cache::default())).lock() else {
        return HashSet::new();
    };
    if dir != cache.dir {
        cache.files.clear();
        cache.dir.clone_from(&dir);
    }
    let ids = names.values().map(String::as_str).collect::<HashSet<_>>();
    let mut matched = HashSet::new();
    for &(file, keys) in SOURCES {
        if !pack_present(&ids, keys) {
            continue;
        }
        if let Some(index) = load(&dir, file, &mut cache) {
            sources.push(file);
            matched.extend(index);
        }
    }
    book()
        .iter()
        .filter(|p| complete_lineage(p, &matched))
        .map(|p| p.id.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_separates_definitions_and_ready_profiles() {
        assert_eq!(book().len(), 320);
        assert_eq!(
            book().iter().map(|p| &p.id).collect::<HashSet<_>>().len(),
            book().len()
        );
        let known = book().iter().map(|p| p.id.to_owned()).collect();
        for p in book() {
            assert!(!p.name.trim().is_empty());
            assert!(SOURCES.iter().any(|(f, _)| *f == p.source), "{}", p.id);
            assert!(complete_lineage(p, &known));
            if let Ok(s) = Species::parse(&p.id) {
                assert!(s.id().len() <= 32 && s.id() == p.id);
                assert_ne!(p.kind, "pet");
                if p.kind == "resident" {
                    assert_eq!(p.policy, "fortress");
                    assert_eq!(p.ai, "BaseMob");
                }
                assert_eq!(s.wet(), p.kind == "water");
                if p.ai == "BaseMob" {
                    assert!(p.parent.is_some() || p.logic.is_some());
                }
                assert!(p.reason(&HashSet::new(), 0, true).is_some());
                assert!(p.reason(&known, 0, true).is_none());
                assert_eq!(p.reason(&known, 0, false).is_none(), s.id().len() <= 15);
            } else if p.special_only() {
                assert!(Species::picker(&p.id).is_ok());
                assert!(p.reason(&known, 10, true).is_none());
                assert!(p.reason(&HashSet::new(), 1, true).is_some());
            } else {
                assert!(p.reason(&known, 10, true).is_some());
            }
        }
        for id in [
            "worker",
            "catowl_pet",
            "kraken",
            "ww_shield_beetle_tail",
            "worker_female",
            "skeleton_archerX",
            "zombIE",
            "zombie\u{0}",
            "paprika",
            "skeleton_builde",
            "skeleton_builder.map",
            "../zombie",
        ] {
            assert!(Species::parse(id).is_err(), "{id}");
        }
        for id in [
            "skeleton",
            "skeleton_archer",
            "goblin",
            "zombie",
            "zombie_solder",
            "beholder",
            "rat",
            "sheep",
            "chicken",
            "yak",
            "skeleton_builder",
            "spawn_gargoyley_ancient_mods",
            "primal_raptor",
        ] {
            assert_eq!(Species::parse(id).unwrap().id(), id);
        }
    }
    #[test]
    fn fortress_ids_are_explicit_and_the_other_pack_cannot_supply_peasants() {
        let xml = r#"<root>
          <creature name="dwarf_fortress"><params><ai value="BaseMob"/></params><behaviours><behaviour value="DwarfFortressLogic"/></behaviours></creature>
          <creature name="dwarf_fortress_bow" from="dwarf_fortress"/>
          <creature name="dwarf_peasant" from="dwarf_fortress"><behaviours><behaviour value="DwarfFortressLogic"/></behaviours></creature>
        </root>"#;
        let extra = index_source("data/creatures_8.xml", xml);
        assert!(complete_lineage(
            entry("dwarf_fortress_bow").unwrap(),
            &extra
        ));
        assert!(!extra.contains("dwarf_peasant"));
        assert!(index_source("data/creatures_6.xml", xml).contains("dwarf_peasant"));
        let missing = index_source(
            "data/creatures_8.xml",
            &xml.replace("DwarfFortressLogic", "Other"),
        );
        assert!(!complete_lineage(
            entry("dwarf_fortress_bow").unwrap(),
            &missing
        ));
        for id in ["dwarf_fortress_bow", "dwarf_peasant_female"] {
            assert!(Species::parse(id).is_ok());
        }
        for id in [
            "hero_barry",
            "hero_werewolf",
            "worker",
            "worker_female",
            "dwarf_fortress_pet",
        ] {
            assert!(Species::parse(id).is_err());
        }
    }

    #[test]
    fn monsters_do_not_need_an_existing_copy_but_must_match_the_pack() {
        let xml = r#"<root><creature name="zombie"><params><ai value="zombie"/></params></creature><creature name="zombie_solder"><params><ai value="zombie"/></params></creature></root>"#;
        let verified = index_source(BASE, xml);
        assert_eq!(verified.len(), 2);
        assert!(entry("zombie")
            .unwrap()
            .reason(&verified, 0, false)
            .is_none());
        assert!(entry("skeleton")
            .unwrap()
            .reason(&verified, 0, false)
            .is_some());
        assert!(index_source("data/creatures_1.xml", xml).is_empty());
        assert!(!index_source(BASE, &xml.replace("zombie_solder", "zombie")).contains("zombie"));
        assert!(
            index_source(BASE, &xml.replace("value=\"zombie\"", "value=\"skeleton\"")).is_empty()
        );
        assert!(index_source(BASE, &format!("<r><!--{xml}--></r>")).is_empty());
        assert!(index_source(BASE, &format!("{xml}<!--")).is_empty());
        assert!(index_source(
            BASE,
            &xml.replace("<creature ", "<creature merge='partial' ")
        )
        .is_empty());
    }
    #[test]
    fn exact_long_name_inherited_identity_and_class_behavior() {
        let file = "data/creatures_16.xml";
        let xml = r#"<r><creature name="primal_raptor"><params><ai value="BaseMob"/></params><behaviours><behaviour value="DinoBehaviour"/></behaviours></creature><creature name="primal_raptor_elite" from="primal_raptor"/></r>"#;
        let p = entry("primal_raptor_elite").unwrap();
        assert!(complete_lineage(p, &index_source(file, xml)));
        assert!(!complete_lineage(
            p,
            &index_source(file, &xml.replace("DinoBehaviour", "Dummy"))
        ));
        assert!(!complete_lineage(
            p,
            &index_source(
                file,
                &xml.replace("from=\"primal_raptor\"", "from=\"zombie\"")
            )
        ));
        assert!(!complete_lineage(
            p,
            &index_source(file, &xml.replace("BaseMob", "fish"))
        ));
        assert!(!pack_present(
            &HashSet::from(["one"]),
            &["one", "two", "three"]
        ));
        assert!(pack_present(
            &HashSet::from(["one", "two", "three"]),
            &["one", "two", "three"]
        ));
        assert!(p.reason(&HashSet::new(), 1, true).is_none());
        assert!(p.reason(&HashSet::new(), 1, false).is_some());
    }
}
