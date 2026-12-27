//! Operation rules for the single-player catalog. The 57 IDs are the
//! existing Python catalog. A live action additionally needs the matching
//! game definition, current session and the relevant instance checks.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub group: &'static str,
    pub single_only: bool,
    pub can_fall: bool,
    pub breaks_on_fall: bool,
    pub protected: bool,
    pub warning: &'static str,
    pub note: &'static str,
}

pub fn rule(id: &str) -> Option<Rule> {
    // Groups are independent of resource categories. In particular, the
    // event chest is not a regular reward chest and is never auto-opened.
    let group = match id {
        "boost_chest" | "goblin_chest" | "chest_lev1_coop" | "scroll_chest" | "evil_chest"
        | "wine_barrel_dlc" => "宝箱与容器",
        "animal_trap" | "wooden_trap" | "iron_trap" | "slime_trap" | "exploding_barrel" => {
            "陷阱与爆炸桶"
        }
        "snow_globe"
        | "ice_tree"
        | "new_year_tree"
        | "melting_plant_01"
        | "melting_plant_02"
        | "biome1_crystal"
        | "dig_machine_crystal"
        | "large_crystal_of_the_main_hall" => "装饰与水晶",
        "dragon_egg" | "beetle_nest" | "beetle_egg" | "octopus_nest" | "rat_nest" => "巢穴与孵化",
        "shop" | "lighthouse" | "home_add" | "home" | "mana_generator" | "pirate_ship"
        | "pirate_cannon" | "shop_elf" | "ww_elf_merchant" | "goblin_camp" | "totem"
        | "god_altar" | "frostling_camp" | "cave_goblins_camp" | "dark_elfs_altar" => "建筑与据点",
        "prison_door" | "ancient_door" | "sand_room_door" | "sand_rune_door" | "alien_door"
        | "portal" | "static_portal" | "dark_elfs_portal" | "dwarf_kind_portal"
        | "tf_elf_portal" | "tf_dwarf_portal" | "tf_level_portal" => "门与传送门",
        "alien_capsule_broken"
        | "elf_mine_table"
        | "service_sand_temple"
        | "pandora_chest"
        | "portal_shard"
        | "pyramid_spawner" => "任务与事件",
        _ => return None,
    };
    let protected = matches!(id, "home" | "portal");
    let single_only = protected || id == "pyramid_spawner";
    // data/items*.xml: can_fall and crash_after_fall are distinct.
    let breaks_on_fall = matches!(id, "wooden_trap" | "iron_trap" | "slime_trap");
    let can_fall = breaks_on_fall
        || matches!(
            id,
            "dragon_egg"
                | "scroll_chest"
                | "beetle_egg"
                | "animal_trap"
                | "dig_machine_crystal"
                | "pirate_cannon"
        );
    let warning = match id {
        "home" => "主仓库关联居民到达和库存。已有主仓库的世界只能定位，需要更多仓库可选附加仓库。",
        "portal" => "主传送门关联关卡进度。已有主门时只能定位，激活已有传送门请使用结构工作台。",
        "pyramid_spawner" => "会持续产生大量敌人，可能影响游戏性能和存档。只允许逐个放置。",
        "exploding_barrel" => "爆炸可能伤及附近生物或建筑，请远离居民和仓库。",
        "evil_chest" => "开启后可能触发敌对事件。",
        "pandora_chest" => "开启后会触发潘多拉事件，请先核对事件和位置。",
        "octopus_nest" | "rat_nest" | "beetle_nest" | "goblin_camp" | "frostling_camp"
        | "cave_goblins_camp" => "可能生成敌对生物，请远离居住区。",
        "pirate_ship" | "pirate_cannon" => "可能影响海盗事件，请在周围留出空间。",
        "home_add" | "totem" | "god_altar" | "mana_generator" | "dark_elfs_altar"
        | "static_portal" => "关联建筑功能，移除前请检查周围设施和正在使用的物品。",
        "shop" | "shop_elf" | "ww_elf_merchant" | "lighthouse" => {
            "请先结束交互。放置或移除可能影响本局服务。"
        }
        "animal_trap" | "wooden_trap" | "iron_trap" | "slime_trap" => {
            "会捕获或伤害生物，请核对落点。"
        }
        "alien_capsule_broken"
        | "elf_mine_table"
        | "service_sand_temple"
        | "portal_shard"
        | "biome1_crystal"
        | "dig_machine_crystal"
        | "large_crystal_of_the_main_hall" => "可能关联任务或关卡机关，放置不会同步任务进度。",
        _ if group == "门与传送门" => {
            "门的配对、解锁和关卡状态由游戏管理，移除前请确认没有生物正在通过。"
        }
        _ => "",
    };
    let note = match id {
        "dragon_egg" | "beetle_egg" => "新蛋由游戏开始孵化，空中放置可能下落。",
        "boost_chest" | "goblin_chest" | "chest_lev1_coop" | "evil_chest" | "scroll_chest" => {
            "新宝箱的奖励由游戏初始化，不复制原箱的开启状态。"
        }
        "wine_barrel_dlc" => "酒桶的计时和产出由游戏管理。",
        "dig_machine_crystal" => "建议放在铁轨上方，留出机器活动空间。",
        "pirate_ship" => "体积较大，请先在地图上确认周围水面和空间。",
        _ if breaks_on_fall => "下落会损坏，请选下方有支撑的空格。",
        _ if can_fall => "空中放置可能下落，结果以实际落点为准。",
        _ if group == "门与传送门" => "只放置门本身。门的配对和通行条件仍由关卡决定。",
        _ if group == "任务与事件" => "只放置对象，事件由游戏处理。",
        _ if group == "建筑与据点" => "放置后由游戏接管。若未完成初始化，可保存后重进。",
        _ if group == "巢穴与孵化" => "孵化和生物活动由游戏处理。",
        _ => "按所选格放置，较大的物件请在周围留出空间。",
    };
    Some(Rule {
        group,
        single_only,
        can_fall,
        breaks_on_fall,
        protected,
        warning,
        note,
    })
}
