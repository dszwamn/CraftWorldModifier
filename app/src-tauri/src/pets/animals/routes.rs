//! Only independent entry points from the game's own item, spell and spawner
//! definitions. Companion IDs also require a pet-house registration. A missing
//! body part, template or event must never fall back to a similar creature.
use super::{catalog::Profile, encounter::Encounter as Site};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(super) enum Route {
    Pet(&'static str),
    Summon(u8),
    Healer,
    Shield,
    Carrier,
    Fog,
    Plant,
    Spore,
    Boss,
    Brood,
    Burrow,
    Encounter(Site),
}

pub(super) fn route(p: &Profile) -> Option<Route> {
    use Route::*;
    match (p.id.as_str(), p.ai.as_str(), p.policy.as_str()) {
        ("basilisk_pet", "pet", "dedicated") => Some(Pet("basilisk_pet_house")),
        ("catowl_pet", "pet", "dedicated") => Some(Pet("cat_pet_house")),
        ("crip_catowl_pet", "pet", "dedicated") => Some(Pet("crip_cat_pet_house")),
        ("imp_pet", "ImpPet", "dedicated") => Some(Pet("imp_pet_house")),
        ("mana_basilisk_pet", "pet", "dependent") => Some(Pet("basilisk_pet_house_checkmate")),
        ("mana_catowl_pet", "pet", "dependent") => Some(Pet("cat_pet_house_checkmate")),
        ("mana_elf_mods", "pet", "dependent") => Some(Pet("pure_sys_bule")),
        ("dwarf_tick" | "ww_balista_tick" | "rage_dwarf_tick", "BaseMob", "event") => {
            Some(Summon(30))
        }
        ("dwarf_basilisk" | "dwarf_catowl", "BaseMob", "event") => Some(Summon(20)),
        ("dwarf_crip_catowl", "BaseMob", "event") => Some(Summon(15)),
        ("elven_mage" | "elven_mage_kozel_mods", "BaseMob", "event") => Some(Healer),
        ("imp_cargo", "imp", "event") if !p.external && p.source == "data/creatures.xml" => {
            Some(Carrier)
        }
        ("ww_shield_beetle", "BaseMob", "event") => Some(Shield),
        ("black_fluffy", "black_fluffy", "event") => Some(Fog),
        ("big_plant", "BigPlant", "event") => Some(Plant),
        ("spore", "FlyingSpore", "event") => Some(Spore),
        // Named service spawns and TF_LevelBossSpawner::SpawnBoss use the
        // same game creature factory. Do not fire a campaign script here.
        ("level_boss_orc" | "rage_level_boss_orc", "LevelBossOrc", "event") => Some(Boss),
        (
            "tf_level_boss_1"
            | "tf_level_boss_2"
            | "tf_level_boss_3"
            | "rage_tf_level_boss_3"
            | "timeroom_boss"
            | "dblake_boss",
            "TF_LevelBossElf",
            "event",
        ) => Some(Boss),
        // FindBrood is optional in the child's movement, attack and death
        // logic. The two Checkmate drops create these by name, without a nest.
        (
            "beetle_warrior" | "beetle_worker" | "rage_worker_mods" | "rage_warrior_mods",
            "beetle_child",
            "colony",
        ) => Some(Brood),
        ("vivern_boss" | "vivern_boss_underworld", "VivernBoss", "event") => Some(Boss),
        ("primal_carnotaurus", "PrimalBoss", "event") => Some(Boss),
        ("worm_dig", "DigWorm", "event") => Some(Burrow),
        _ => Site::of(p).map(Encounter),
    }
}

impl Route {
    pub(super) fn single(self) -> bool {
        matches!(
            self,
            Self::Boss
                | Self::Shield
                | Self::Carrier
                | Self::Plant
                | Self::Encounter(_)
                | Self::Burrow
        )
    }
    pub(super) fn category(self, p: &Profile) -> &str {
        match self {
            Self::Healer | Self::Summon(_) => "ally",
            Self::Boss => "boss",
            Self::Encounter(s) => s.category(),
            _ => &p.kind,
        }
    }
    pub(super) fn note(self) -> String {
        match self {
            Self::Summon(seconds) => format!("临时友军 · 游戏内约 {seconds} 秒后消失。"),
            Self::Healer => "支援角色 · 会治疗附近的友方单位。".into(),
            Self::Pet(_) => "宠物 · 生成后会核对宠物名册，不附送宠物屋。".into(),
            Self::Shield => "持盾者自行创建尾部，可能破坏两侧方块。请留出空地。".into(),
            Self::Carrier => {
                "原版自动拾取，优先选掉落物附近。游戏分配任务，可能长期停留。".into()
            }
            Self::Fog => "洞穴生物 · 建议选在地下暗处。".into(),
            Self::Plant => "固定生物 · 请为灌木留出完整空间。".into(),
            Self::Spore => "飞行生物 · 会移动并可能爆炸。".into(),
            Self::Boss => "首领可能召唤援军或影响关卡进度，请先备份。".into(),
            Self::Brood => "仅生成个体，不会带来王后和虫巢。".into(),
            Self::Burrow => "掘地虫会破坏地形，请远离建筑并备份存档。".into(),
            Self::Encounter(s) => s.notice().into(),
        }
    }
    pub(super) fn required(self) -> Option<&'static str> {
        match self {
            Self::Shield => Some("ww_shield_beetle_tail"),
            _ => None,
        }
    }

    // Check the behavior itself, not just an ability or name in localization.
    pub(super) fn verify(self, c: roxmltree::Node<'_, '_>, inherited: bool) -> bool {
        let has = |tag: &str| {
            c.descendants()
                .find(|e| e.has_tag_name("behaviour") && e.attribute("value") == Some(tag))
        };
        match self {
            Self::Summon(seconds) => {
                let Some(timer) = has("KillMobBehaviour") else {
                    return inherited;
                };
                timer
                    .children()
                    .find(|e| e.has_tag_name("life_time"))
                    .and_then(|v| v.attribute("value"))
                    .and_then(|s| s.parse::<u8>().ok())
                    == Some(seconds)
            }
            Self::Carrier => {
                // The normal creature factory initializes an empty Imp.
                // A trade job supplies its destination separately. Never add
                // cargo, bind a chest or write the world's trade counters.
                let field = |tag: &str| {
                    c.children()
                        .filter(|n| n.has_tag_name("params"))
                        .flat_map(|n| n.children())
                        .find(|n| n.has_tag_name(tag))
                        .and_then(|n| n.attribute("value"))
                };
                !inherited
                    && c.attribute("name") == Some("imp_cargo")
                    && field("ai") == Some("imp")
                    && field("cargo_speed") == Some("60")
                    && field("empty_speed") == Some("80")
                    && field("path_code") == Some("777")
                    && field("height") == Some("30")
                    && field("width") == Some("30")
                    && !c.descendants().any(|n| n.has_tag_name("behaviour"))
                    && ["idle", "move", "action"].iter().all(|&name| {
                        c.descendants().any(|v| {
                            v.attribute("name") == Some(name)
                                && v.attribute("ani")
                                    .is_some_and(|a| a.starts_with("imp_cargo\\"))
                        })
                    })
            }
            Self::Shield => {
                has("ShieldBeetleMobLogic").and_then(|e| e.attribute("_tail")) == self.required()
            }
            Self::Healer => inherited || has("HealingRangeBehaviour").is_some(),
            Self::Brood => {
                inherited
                    || c.descendants().any(|e| {
                        e.has_tag_name("specialization")
                            && matches!(e.attribute("value"), Some("warrior" | "worker"))
                    })
            }
            Self::Encounter(s) => s.verify(c, inherited),
            Self::Burrow => c
                .descendants()
                .any(|n| n.has_tag_name("base_length") && n.attribute("value") == Some("6")),
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::catalog::{book, entry, Species};
    use super::*;
    #[test]
    fn each_extra_route_requires_one_concrete_class_and_is_not_a_generic_override() {
        let all = book()
            .iter()
            .filter(|p| route(p).is_some())
            .collect::<Vec<_>>();
        assert!(all.len() >= 38);
        for profile in all {
            let s = Species::picker(&profile.id).unwrap();
            assert_eq!(s.id(), profile.id);
            if matches!(
                route(profile),
                Some(Route::Pet(_) | Route::Burrow | Route::Encounter(_))
            ) {
                assert!(Species::parse(s.id()).is_err());
            }
            assert!(profile.reason(&Default::default(), 1, true).is_some());
        }
        for id in [
            "hero_barry",
            "hero_werewolf",
            "worker",
            "ww_shield_beetle_tail",
            "wrong",
            "pirate_boss_2",
            "beetle_boss",
            "scorpio_base",
        ] {
            assert!(Species::picker(id).is_err(), "{id}");
        }
        assert_eq!(
            route(entry("rage_dwarf_tick").unwrap()),
            Some(Route::Summon(30))
        );
        assert_eq!(
            route(entry("dwarf_crip_catowl").unwrap()),
            Some(Route::Summon(15))
        );
        assert!(entry("level_boss_orc").unwrap().single());
        assert!(entry("ww_shield_beetle").unwrap().single());
        assert!(entry("imp_cargo").unwrap().single());
        assert_eq!(Species::picker("imp_cargo").unwrap().id(), "imp_cargo");
        assert!(Species::parse("imp_cargo").is_err());
        assert!(!entry("elven_mage").unwrap().single());
        assert_eq!(
            Species::picker("kraken").unwrap().encounter(),
            Some(Site::Kraken)
        );
    }

    #[test]
    fn dependency_is_not_inferred_from_the_label() {
        let check = |r: Route, s: &str| {
            r.verify(roxmltree::Document::parse(s).unwrap().root_element(), false)
        };
        let head = r#"<creature><behaviour value="ShieldBeetleMobLogic" _tail="ww_shield_beetle_tail"/></creature>"#;
        assert!(check(Route::Shield, head));
        assert!(!check(Route::Shield, &head.replace("_tail=", "extra=")));
        let timed = r#"<creature><behaviour value="KillMobBehaviour"><life_time value="20"/></behaviour></creature>"#;
        assert!(check(Route::Summon(20), timed));
        assert!(!check(Route::Summon(30), timed));
        let known = std::collections::HashSet::from(["ww_shield_beetle".to_string()]);
        assert!(entry("ww_shield_beetle")
            .unwrap()
            .reason(&known, 1, true)
            .is_some());
    }
}
