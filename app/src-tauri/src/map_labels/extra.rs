//! Extra map names from blocks*.xml and the installed Checkmate catalog.
//! Match complete registry keys. Item translations are applied by the caller.
use super::Label;

pub(super) fn catalog(key: &str) -> Label {
    match key {
        "airship_platform" => ("飞船平台", "build"),
        "alien_reactor" => ("反应堆", "build"),
        "alien_transmitter" => ("外星发射器", "build"),
        "ancient door" | "primal_door_ancient" => ("远古门", "build"),
        "big_carpenters_workshop" | "big_carpenter_hl" | "cm_big_carpenter_hl" => {
            ("大型木工作坊", "build")
        }
        "big_laboratory_hl" | "cm_big_laboratory_hl" | "primal_lab" => ("实验室", "build"),
        "big_smithy"
        | "dark_elfs_smithy"
        | "dark_elfs_smithy_mods"
        | "superior_smithy"
        | "big_forge_hl"
        | "cm_big_forge_hl"
        | "primal_forge" => ("铁匠铺", "build"),
        "big_workshop_hl" | "cm_big_workshop_hl" | "ww_workshop" => ("作坊", "build"),
        "biome1_ice_stolb_rail" => ("冰柱轨道", "build"),
        "biome1_ice_stolb_rail_left" => ("冰柱轨道（左端）", "build"),
        "biome1_ice_stolb_rail_right" => ("冰柱轨道（右端）", "build"),
        "biome1_ice_stolb_vagonetka" => ("冰柱矿车", "build"),
        "biome1_lesa_left" => ("木脚手架（左端）", "build"),
        "biome1_lesa_right" => ("木脚手架（右端）", "build"),
        "biome1_lesa_trunk" => ("木脚手架（中段）", "build"),
        "biome1_lesa_trunk_rail" => ("木架轨道", "build"),
        "biome1_lesa_trunk_rail_left" => ("木架轨道（左端）", "build"),
        "biome1_lesa_trunk_rail_right" => ("木架轨道（右端）", "build"),
        "biome1_lesa_trunk_vagonetka" => ("木架矿车", "build"),
        "cave_goblins_camp" | "spr_cave_goblins_camp" => ("洞穴哥布林营地", "build"),
        "cave_goblins_hatch1" => ("洞穴哥布林小屋（1）", "build"),
        "cave_goblins_hatch2" => ("洞穴哥布林小屋（2）", "build"),
        "cave_goblins_hatch3" => ("洞穴哥布林小屋（3）", "build"),
        "charging_station" => ("充电站", "build"),
        "chinese_partition" => ("中式隔断", "build"),
        "dark_elfs_portal"
        | "dwarf_kind_portal"
        | "tf_elf_portal"
        | "tf_dwarf_portal"
        | "tf_level_portal"
        | "dwarf_fortress_door_portal"
        | "primal_portal" => ("传送门", "build"),
        "defense_post" => ("哨塔", "build"),
        "door_farm_l" => ("农场门（左）", "build"),
        "door_farm_r" => ("农场门（右）", "build"),
        "door_mine" => ("矿井门", "build"),
        "door_room_l" => ("房门（左）", "build"),
        "door_room_r" => ("房门（右）", "build"),
        "drawbridge" => ("吊桥", "build"),
        "drawbridge_left" => ("吊桥（左）", "build"),
        "elevator_dwarf" | "ww_elevator_wooden" | "primal_elevator" | "cm_elevator" => {
            ("升降机", "build")
        }
        "elf_ice_tent" | "spr_elf_ice_tent" => ("冰精灵帐篷", "build"),
        "fire_tower" => ("火焰塔", "build"),
        "fireplace" => ("壁炉", "build"),
        "ftp_craft" | "workbench_hl" => ("工作台", "build"),
        "ftp_craft2" => ("大型工作台", "build"),
        "great portal" => ("大型传送门", "build"),
        "ice_platform" => ("冰平台", "build"),
        "ice_platform_left" => ("冰平台（左端）", "build"),
        "ice_platform_right" => ("冰平台（右端）", "build"),
        "ice_staging" => ("冰桥脚手架", "build"),
        "ice_staging_cont" => ("冰桥脚手架（连接段）", "build"),
        "incubator" | "incubator_01" => ("孵化器", "build"),
        "interroom_door" | "jz_interroom_door" => ("室内门", "build"),
        "interroom_door_broken" | "interroom_ordinary_door_broken" => ("破损室内门", "build"),
        "interroom_ordinary_door" => ("木门", "build"),
        "kitchen_wood" | "kitchen_hl" | "big_kitchen_hl" | "superior_kitchen"
        | "cm_big_kitchen_hl" => ("厨房", "build"),
        "level portal" => ("关卡传送门", "build"),
        "library" => ("图书馆", "build"),
        "lighthouse" => ("灯塔", "build"),
        "loophole_stone" | "primal_stone_loophole" => ("石制射击孔", "build"),
        "luke_mine" => ("矿井舱门", "build"),
        "magick_door_mods" => ("魔法门", "build"),
        "magick_hatch_mods" => ("魔法舱门", "build"),
        "mana_expander" => ("魔力储存器", "build"),
        "mana_generator" => ("魔力生成器", "build"),
        "primal_crucible" => ("坩埚", "build"),
        "primal_hatch_ancient" => ("古代舱门", "build"),
        "primal_millstone" => ("磨盘", "build"),
        "primal_oven" => ("烤炉", "build"),
        "primal_sewing_bench" => ("缝纫台", "build"),
        "primal_tower" => ("防御塔", "build"),
        "primal_wall_ancient_overgrown" => ("长满植物的古代墙", "build"),
        "primal_wooden_window" => ("木制窗户", "build"),
        "prison door" | "prison_door_mine" => ("监狱门", "build"),
        "pyramid" => ("金字塔石块", "build"),
        "pyramid_easy" => ("金字塔石块（易碎）", "build"),
        "pyramid_trap_rec" => ("金字塔陷阱（可复原）", "build"),
        "rails_mine_01" | "rails_mine_02" | "rails_mine_03" | "rails_mine_04" => ("铁轨", "build"),
        "scaffolding_iron_hl" => ("铁脚手架", "build"),
        "shop_elf" | "shop_elf_mods" => ("精灵商店", "build"),
        "spr_frostling_camp" => ("冰霜生物营地", "build"),
        "spr_goblins_camp" => ("哥布林营地", "build"),
        "stained_window"
        | "window_stained_7"
        | "jz_stained_window"
        | "elfs_stained_glass"
        | "obsidian_stained_glass" => ("彩色玻璃窗", "build"),
        "static_portal" => ("静态传送门", "build"),
        "strong_hatch" => ("坚固舱门", "build"),
        "strong_hatch_broken" => ("破损舱门", "build"),
        "support" | "scaffolding_hl" | "scaffolding_elfs" | "scaffolding_f" => ("脚手架", "build"),
        "temple" => ("神殿", "build"),
        "totem" | "totem_china" | "primal_totem" | "cave_orcs_totem" => ("图腾", "build"),
        "treasury_door_closed" => ("宝库门（关闭）", "build"),
        "treasury_door_open" => ("宝库门（开启）", "build"),
        "trolley" | "trolley_01" | "trolley_02" | "trolley_03" | "trolley_hl_01"
        | "trolley_dwarf" => ("矿车", "build"),
        "trolley_switch" => ("轨道道岔", "build"),
        "truemp_warehouse" | "additional_warehouse_hl" | "ww_warehouse" => ("仓库", "build"),
        "wall_cement" => ("水泥墙", "build"),
        "wall_moss" => ("苔藓墙", "build"),
        "window3" | "window_01" | "window_02" | "cm_window" => ("窗户", "build"),
        "ww_wall_elite_set" => ("装饰墙", "build"),
        "ww_wall_stone_set" => ("石墙", "build"),
        "ww_wall_wood_set" => ("木墙", "build"),
        "ancient_mechanism" | "primal_ancient_mechanism" => ("古代机械装置", "decor"),
        "bloody_battle_flag" => ("浴血战旗", "decor"),
        "brain_in_jar" => ("罐装大脑", "decor"),
        "brl_ancient1"
        | "brl_ancient2"
        | "brl_ancient3"
        | "primal_brl_ancient1"
        | "primal_brl_ancient2"
        | "primal_brl_ancient3" => ("古代浮雕", "decor"),
        "brothel_1" => ("杂物柜（1）", "decor"),
        "brothel_2" => ("杂物柜（2）", "decor"),
        "chest_biome1_armor" => ("异界护甲箱", "decor"),
        "chest_biome1_defend" => ("异界防御箱", "decor"),
        "chest_biome1_magic" => ("异界魔法箱", "decor"),
        "chest_biome1_resource" => ("异界资源箱", "decor"),
        "chest_biome1_weapon" => ("异界武器箱", "decor"),
        "cupboard_ancient" | "primal_cupboard_ancient" => ("古代柜子", "decor"),
        "deep_ancient1" | "deep_ancient2" | "primal_deep_ancient1" | "primal_deep_ancient2" => {
            ("古代凹槽", "decor")
        }
        "fountain_ancient" | "primal_fountain_ancient" => ("古代喷泉", "decor"),
        "gargoyle_ancient" | "primal_gargoyle_ancient" => ("古代石像鬼", "decor"),
        "gargoyle_ancient_empty" | "primal_gargoyle_ancient_empty" => ("古代石像鬼（空）", "decor"),
        "golden_defend" => ("黄金防御饰物（剑士）", "decor"),
        "incubator_elf_chest" => ("精灵孵化器宝箱", "decor"),
        "laboratory_book_mods_01" => ("实验室书籍（1）", "decor"),
        "laboratory_book_mods_02" => ("实验室书籍（2）", "decor"),
        "laboratory_book_mods_03" => ("实验室书籍（3）", "decor"),
        "laboratory_cupboard_mods_01" => ("实验室书柜（1）", "decor"),
        "laboratory_cupboard_mods_02" => ("实验室书柜（2）", "decor"),
        "laboratory_cupboard_mods_03" => ("实验室书柜（3）", "decor"),
        "laboratory_cupboard_mods_04" => ("实验室书柜（4）", "decor"),
        "laboratory_cupboard_mods_05" => ("实验室书柜（5）", "decor"),
        "laboratory_shelf_mods_01" => ("实验室书架（1）", "decor"),
        "laboratory_shelf_mods_02" => ("实验室书架（2）", "decor"),
        "laboratory_shelf_mods_03" => ("实验室书架（3）", "decor"),
        "laboratory_shelf_mods_04" => ("实验室书架（4）", "decor"),
        "laboratory_shelf_mods_05" => ("实验室书架（5）", "decor"),
        "laboratory_shelf_mods_06" => ("实验室书架（6）", "decor"),
        "pennant_ancient" | "primal_pennant_ancient" => ("古代三角旗", "decor"),
        "primal_bed_ancient" => ("古代床", "decor"),
        "primal_chair_ancient" => ("古代椅子", "decor"),
        "primal_chest_ancient" => ("古代宝箱", "decor"),
        "primal_statue_ancient" => ("古代雕像", "decor"),
        "primal_table_ancient" => ("古代桌子", "decor"),
        "pumpkin" | "pumpkin_pot" => ("南瓜装饰", "decor"),
        "pyramid_treasury" => ("金字塔宝藏", "decor"),
        "rat_chest_resources" => ("鼠族资源箱", "decor"),
        "stone_ancient" | "primal_stone_ancient" => ("古代石雕", "decor"),
        "tomb_01" | "gravestone" | "cave_gravestone" => ("墓碑", "decor"),
        "torch_ancient1" | "torch_ancient2" | "primal_torch_ancient1" | "primal_torch_ancient2" => {
            ("古代火把", "decor")
        }
        "trash_stone_small" => ("小堆碎石", "decor"),
        "trash_wood_small" => ("小堆废木", "decor"),
        "vase_ancient" | "primal_vase_ancient" => ("古代花瓶", "decor"),
        "biome_spider_stalactite1" => ("蜘蛛洞钟乳石（1）", "earth"),
        "biome_spider_stalactite2" => ("蜘蛛洞钟乳石（2）", "earth"),
        "biome_spider_stalactite3" => ("蜘蛛洞钟乳石（3）", "earth"),
        "blockage_earth" => ("塌方", "earth"),
        "jz_obsidian_ground" => ("黑曜石地面", "earth"),
        "pile_of_land_01" | "pile_of_land_02" | "rock_earth_dirt_mods" => ("土堆", "earth"),
        "primal_arable" => ("耕地", "earth"),
        "primal_block_01_stalactite" | "stalactites_hl_top" => ("钟乳石", "earth"),
        "primal_block_01_stalagmite" | "stalactites_hl_bottom" => ("石笋", "earth"),
        "primal_stone_dirty_1" => ("石化泥土", "earth"),
        "stone_eater_rock_block" => ("岩石", "earth"),
        "trash_stone" => ("碎石堆", "earth"),
        "air_lift" => ("间歇泉", "nature"),
        "beetle_biome_corpse1" => ("甲虫残骸（1）", "nature"),
        "beetle_biome_corpse2" => ("甲虫残骸（2）", "nature"),
        "beetle_biome_egg" => ("甲虫巢穴虫卵", "nature"),
        "beetle_biome_egg_big" => ("甲虫巢穴大型虫卵", "nature"),
        "beetle_biome_slime" => ("甲虫巢穴黏液", "nature"),
        "beetle_biome_slime_up" => ("甲虫巢穴黏液（上部）", "nature"),
        "beetle_biome_worker_in_stone" => ("甲虫化石", "nature"),
        "beetle_nest" => ("甲虫巢", "nature"),
        "biome1_ice_stolb" => ("异界冰柱", "nature"),
        "cm_egg_vampire_guard" => ("吸血鬼守卫卵", "nature"),
        "dinosaur_bones_01" => ("恐龙骨骼", "nature"),
        "dinosaur_eggs_01" | "big_dinosaur_eggs_01" | "primal_eggs_dirty" => ("恐龙蛋", "nature"),
        "dragon_cave_skeleton" => ("龙穴骸骨", "nature"),
        "dragon_egg" => ("龙蛋", "nature"),
        "glowing_growth_blue_01_mods" => ("蓝色发光黏液（1）", "nature"),
        "glowing_growth_blue_02_mods" => ("蓝色发光黏液（2）", "nature"),
        "glowing_growth_blue_03_mods" => ("蓝色发光黏液（3）", "nature"),
        "glowing_growth_pink_01_mods" => ("粉色发光黏液（1）", "nature"),
        "glowing_growth_pink_02_mods" => ("粉色发光黏液（2）", "nature"),
        "glowing_growth_pink_03_mods" => ("粉色发光黏液（3）", "nature"),
        "hive" => ("蜂巢", "nature"),
        "ice_stalactite1"
        | "ice_stalactite2"
        | "ice_stalactite3"
        | "icicles_top"
        | "icicles_bottom"
        | "icicles_bottom_blok" => ("冰锥", "nature"),
        "primal_bones_charred" => ("枯骨", "nature"),
        "primal_rift_charred" => ("熔岩裂隙", "nature"),
        "spr_octopus_nest" => ("章鱼巢", "nature"),
        "wild_icicle" => ("天然冰锥", "nature"),
        "gold_f01" | "gold_f02" | "gold_f03" => ("金块", "ore"),
        "meteorite_derbis" => ("陨石碎片", "ore"),
        "pile_of_gold_01" => ("金矿堆", "ore"),
        "primal_pile_gold" => ("金锭堆", "ore"),
        "primal_pile_mithril" => ("秘银锭堆", "ore"),
        "incubator_kozel_spawner" => ("精灵法师生成点", "other"),
        "service_spawn_animal_01" => ("绵羊生成点", "other"),
        "service_spawn_animal_02" => ("鸡生成点", "other"),
        "service_spawn_animal_03" => ("牦牛生成点", "other"),
        "service_spawn_dblake_boss" => ("首领生成点（dblake）", "other"),
        "service_spawn_deadboss" => ("亡灵领主生成点", "other"),
        "service_spawn_dirtyroom" => ("狂暴吸血鬼守卫生成点", "other"),
        "service_spawn_dragonboss" => ("巨龙首领生成点", "other"),
        "service_spawn_earth_unworld" => ("洞穴野兽生成点", "other"),
        "service_spawn_fly_unworld" => ("远古石像鬼生成点", "other"),
        "service_spawn_gargoyley_nightmare" => ("噩梦石像鬼生成点", "other"),
        "service_spawn_mana_garklan" => ("魔力鸟类生成点（garklan）", "other"),
        "service_spawn_rage_barry" => ("狂暴僵尸生成点（Barry）", "other"),
        "service_spawn_rage_dark_01" => ("狂暴暗黑精灵男性生成点", "other"),
        "service_spawn_rage_dark_02" => ("狂暴暗黑精灵女性生成点", "other"),
        "service_spawn_rage_dark_03" => ("狂暴暗黑精灵剑士生成点", "other"),
        "service_spawn_rage_gargoyley_mods" => ("木乃伊石像鬼生成点", "other"),
        "service_spawn_rage_pirate" => ("狂暴海盗首领生成点", "other"),
        "service_spawn_temple_golem" => ("神殿魔像生成点", "other"),
        "service_spawn_timeroom" => ("首领生成点（timeroom）", "other"),
        "service_spawn_timeroom_octopus" => ("章鱼生成点（timeroom）", "other"),
        "service_spawn_treeroom" => ("破甲者首领生成点", "other"),
        "ss_rage_troll" => ("狂暴巨魔生成点", "other"),
        "ss_raged_ww_boss" => ("狂暴魔龟首领生成点", "other"),
        "temple_golem_appears" => ("弱化神殿魔像生成点", "other"),
        "alien_plant_spike" => ("外星灌木", "plant"),
        "beetle_biome_bush1" => ("甲虫巢穴浆果灌木", "plant"),
        "biome1_liana_frozen" => ("冰冻藤蔓", "plant"),
        "blueberries_bush" => ("蓝莓丛", "plant"),
        "bush_desert_wood" => ("沙漠木本灌木", "plant"),
        "cm_block_oak_bark" => ("橡树皮", "plant"),
        "cm_block_oak_bark_oak_mushroom" => ("橡树菇", "plant"),
        "cm_block_oak_bark_oak_pitch" => ("橡树树脂", "plant"),
        "cm_block_oak_ironwood" => ("橡树铁木", "plant"),
        "edible_mushrooms" => ("食用蘑菇", "plant"),
        "glowing_mushrooms_01" | "glowing_mushrooms_02" | "glowing_mushrooms_03" => {
            ("发光蘑菇", "plant")
        }
        "growing_liana1" => ("生长中的藤蔓（1）", "plant"),
        "growing_liana2" => ("生长中的藤蔓（2）", "plant"),
        "growing_liana3" => ("生长中的藤蔓（3）", "plant"),
        "magick_bush_mods1" => ("魔法灌木（1）", "plant"),
        "magick_bush_mods2" => ("魔法灌木（2）", "plant"),
        "magick_bush_mods3" => ("魔法灌木（3）", "plant"),
        "primal_mountain_shrub" => ("灌木", "plant"),
        "twofrt_bush_snow" | "high_bush_snow" => ("雪地灌木（1）", "plant"),
        "twofrt_bush_snow1" | "high_bush_snow1" => ("雪地灌木（2）", "plant"),
        "ww_moss_plant" => ("苔藓", "plant"),
        _ => ("", category(key)),
    }
}

// These entries already have item titles. Only supply their map category.
// Keep arrays alphabetized for binary_search, including the lowercase DLC keys.
#[rustfmt::skip]
const BUILD: &[&str] = &[
    "alien_base", "alien_capsule", "alien_capsule_broken", "alien_guard_post", "animal_trap",
    "arce_vip_l", "arce_vip_r", "arch_01", "arch_02", "archer_training", "archer_training_simple",
    "basilisk_pet_house", "basilisk_pet_house_checkmate", "block_gnomes_metro", "boiler_broken_01",
    "boiler_broken_02", "boiler_broken_03", "buildings_outside_01", "buildings_outside_02",
    "buildings_outside_03", "buildings_outside_04", "buildings_outside_05", "cable_bot",
    "cable_cent", "cable_top", "cat_pet_house", "cat_pet_house_checkmate", "cave_orcs_camp",
    "cave_orcs_hatch_01", "cave_orcs_hatch_02", "cave_orcs_hatch_03", "cell_iron", "cell_wood",
    "cm_pirate_cannon", "column_throne", "craft_iron_planking", "crip_cat_pet_house",
    "dark_elfs_altar", "dark_elfs_altar_mods", "dark_elfs_cage", "dark_elfs_cage_02",
    "dark_elfs_cage_03", "dark_elfs_catapult", "dark_elfs_control_pad", "dark_elfs_conveyors",
    "dark_elfs_crystal_stand_01", "dark_elfs_crystal_stand_02", "dark_elfs_crystal_stand_03",
    "dark_elfs_goal", "dark_elfs_staircase_l", "dark_elfs_staircase_r", "dig_machine",
    "dig_machine_crystal", "dirtyroom_wall", "door_desert_temple", "door_evil_facade",
    "door_gnomes_facade", "drilling_machine_01", "drilling_machine_01_l", "drilling_machine_02",
    "drilling_machine_02_l", "dwarf_cannon_big", "dwarf_goal", "dwarf_goal_r",
    "engine_compartment_01", "fabricator_device", "factory_dark_elfs_01", "factory_dark_elfs_02",
    "factory_dark_elfs_03", "factory_dark_elfs_04", "factory_dark_elfs_05", "factory_dark_elfs_06",
    "factory_dark_elfs_07", "factory_dark_elfs_08", "factory_dark_elfs_09", "factory_dark_elfs_10",
    "factory_dark_elfs_11", "factory_dark_elfs_12", "factory_dark_elfs_13", "factory_dark_elfs_14",
    "factory_dark_elfs_15", "factory_dark_elfs_16", "fence_bot", "fence_top", "fishborn_barracks",
    "fishborn_barracks_bottom", "fishborn_barracks_room", "fishborn_barracks_temple",
    "fishborn_block_01", "fishborn_block_02", "fishborn_block_hall", "fishborn_block_hall_02",
    "fishborn_block_hall_03", "fishborn_block_hall_04", "fishborn_block_moss_01",
    "fishborn_block_moss_02", "fishborn_block_root_01", "fishborn_block_stone",
    "fishborn_caviar_factory", "fishborn_door", "fishborn_hatch", "fishborn_temple",
    "forest_elves_arch", "forest_elves_cornice_l", "forest_elves_cornice_m",
    "forest_elves_cornice_r", "forest_elves_fence_l", "forest_elves_fence_m",
    "forest_elves_fence_r", "gate_jormund", "gate_main", "gravestone_spikes", "hand_trolley",
    "hatch_evil_facade", "hatch_gnomes_facade", "ice_spikes", "imp_pet_house", "incubator_kozel",
    "jz_poor_wall_plaster", "jz_window_gnomes_facade_01", "kitchen_hl_broken",
    "lattice_evil_dungeon", "loading_crane_01", "loading_crane_02", "locomotive_dwarf",
    "loophole_gnomes", "magic_cauldron", "magician_training", "magician_training_simple",
    "main_bridge_l", "main_bridge_r", "main_gate_hl", "mana_pylon", "melting_plant_01",
    "melting_plant_02", "metro_fan", "metro_pipes_01", "mine_arch_01", "mine_arch_02",
    "obsidian_ground_imitate", "obsidian_miner", "orbital_cannon", "parapet_evil_facade",
    "passage_f", "peak_evil_facade", "pipeline_beholder", "pipeline_big_zombie",
    "pipes_center_elfs", "pipes_elfs", "pipes_hl", "pipes_hl_center", "pipline_skeleton",
    "pirate_cannon", "platform_metro", "poor_wall_plaster", "poor_wall_plaster_broken",
    "primal_casting_molds", "primal_drying_rack", "primal_dwarf_base", "primal_morlock_bridge",
    "primal_morlock_fence", "primal_morlocks_yurt", "primal_pet_house", "primal_wooden_cage",
    "pyramid_trap", "sand_room_door", "sand_rune_door", "scorpio_base", "shield_wall",
    "shooter_tower_gnomes", "shop_dwarf_01", "shop_dwarf_02", "shop_dwarf_03",
    "shop_dwarf_broken_01", "shop_dwarf_broken_02", "shop_dwarf_broken_03", "side_staircase_l",
    "side_staircase_r", "slime_trap", "station_dwarf", "stove_f01", "superior_boiler",
    "superior_weave", "tailor_machine", "temporal_tower", "tower_blocker", "tower_spike",
    "trap_iron", "trap_wood", "treasury_arch_01", "treasury_arch_02", "treasury_arch_03",
    "trolley_coal", "trolley_iron", "trolley_rock", "vip_staircase_l", "vip_staircase_r",
    "wall_arch_gnomes", "warrior_training", "warrior_training_simple", "window_dark_elfs_01",
    "window_dark_elfs_02", "window_evil_dungeon_01", "window_evil_dungeon_02",
    "window_gnomes_facade_01", "wire_panels_01", "wire_panels_02", "wire_panels_03",
    "wire_panels_04", "wooden_spikes", "wooden_supports", "workshop_01", "workshop_02",
    "workshop_03", "ww_balista", "ww_gnats_pump",
];

#[rustfmt::skip]
const DECOR: &[&str] = &[
    "ach_finish_first_level", "ach_fortress_keeper", "ach_giant_worm_kiler",
    "ach_gifted_researcher", "ach_great_donator", "ach_great_explorer", "ach_hardcore_game",
    "ach_immortal", "alice_heart_chest", "alien_lava_lamp", "alien_lava_lamp_wall",
    "alien_plant_dekor_01", "alien_plant_dekor_02", "alien_plant_dekor_wall", "angle_chest",
    "armor_stand_01", "armor_stand_02", "armor_stand_03", "armor_stand_04", "bag_mine_01",
    "bag_mine_02", "bag_mine_03", "bag_mine_04", "bag_mine_05", "bag_mine_06", "bags_tf_01",
    "bags_tf_02", "bags_tf_03", "bags_tf_04", "bags_tf_05", "barrel_hl_01", "barrel_hl_02",
    "barrel_hl_03", "barrel_mine_01", "barrel_mine_02", "barrel_mine_03", "barrel_mine_04",
    "barrel_mine_05", "barrel_mine_06", "barrel_tf_01", "barrels_liquid_01", "barrels_liquid_02",
    "barrels_liquid_exploited_01", "barrels_liquid_exploited_02", "bas_relief", "bas_relief1",
    "bed_01", "bed_barracks_01", "bed_barracks_01_broken", "bed_barracks_02",
    "bed_barracks_02_broken", "bed_f01", "beholder_statue", "beware", "big_chair", "big_safe",
    "big_safe_broken", "big_safe_closed", "bird", "blood_rune_chest_mods", "bones_shield",
    "bookcase", "bookcase_broken", "bookcase_closed", "bookshelf_lm", "bookshelf_lm_broken",
    "botany_chest", "bowler_01", "box_01", "box_02", "box_03", "box_04", "box_05", "box_06",
    "box_07", "box_08", "box_mine_01", "box_mine_02", "box_mine_03", "box_mine_04", "boxes_tf_01",
    "boxes_tf_01_empty", "boxes_tf_02", "boxes_tf_03", "boxes_tf_03_empty", "boxes_tf_04",
    "boxes_tf_05", "boxes_tf_05_empty", "boxes_tf_06", "boxes_tf_broken_06", "brazier_hl_01",
    "brazier_hl_02", "bush_flower", "candles_back_01", "candles_back_02", "candles_back_03",
    "case_glass", "ceiling_chandelier", "ceiling_chandelier_broken", "chafing_dish_01",
    "chafing_dish_02", "chain_lamp_mine", "chain_mine_l", "chain_mine_m1", "chain_mine_m2",
    "chain_mine_r", "chair_01", "chair_02", "chair_evil_02", "chair_f01", "chair_leather_china",
    "chair_wooden", "chair_wooden_02", "chair_wooden_02_broken", "chair_wooden_broken",
    "chandelier_f01", "chest_biome1", "chest_biome2", "chest_evil_02", "chest_f01",
    "chest_ordinary", "chest_ordinary_broken", "chest_ordinary_closed", "christmas_wreath",
    "clock1", "clock2", "closet", "cm_barrel", "cm_lamp_tree", "cm_pennant", "cm_wallpaper_01",
    "coat_stand", "comfortable_bed", "comfortable_bed_broken", "compatible_boxes_01",
    "compatible_boxes_02", "compatible_boxes_03", "compatible_boxes_04", "composition_elfs_01",
    "composition_elfs_02", "composition_elfs_03", "composition_elfs_mods", "corridor_light",
    "corridor_light_broken", "cupboard_mine_01", "cupboard_mine_02", "cupboard_mine_03",
    "cupboard_mine_04", "cupboard_mine_05", "cupboard_mine_06", "cupboard_mine_07",
    "cupboard_mine_08", "dark_elfs_barrel_01", "dark_elfs_barrel_02", "dark_elfs_bottle_01",
    "dark_elfs_bottle_02", "dark_elfs_bottle_03", "dark_elfs_bottle_04", "dark_elfs_bottle_05",
    "dark_elfs_bottle_06", "dark_elfs_bottle_07", "dark_elfs_bottle_08", "dark_elfs_bottle_09",
    "dark_elfs_box_01", "dark_elfs_box_02", "dark_elfs_box_03", "dark_elfs_cupboard_01",
    "dark_elfs_cupboard_02", "dark_elfs_factory_lamp", "dark_elfs_flag_01", "dark_elfs_flag_02",
    "dark_elfs_flag_03", "dark_elfs_instrument_01", "dark_elfs_instrument_02",
    "dark_elfs_instrument_03", "dark_elfs_statue_01", "dark_elfs_statue_02", "dark_elfs_statue_03",
    "decor_f01", "decor_f02", "decor_f05", "decor_f06", "decor_finishing", "decorative_shield",
    "decorative_skin", "dirtyroom_chest", "dirtyroom_chest_false", "dishes_f01", "dishes_f02",
    "dragon_statue1", "dragon_statue2", "dried_mushrooms_01", "dried_mushrooms_02",
    "dried_mushrooms_03", "dwarf_shelf_01", "dwarf_shelf_02", "dwarf_shelf_03", "elf_mine_table",
    "elfroom_chest", "elfs_iron_maiden_01", "elfs_iron_maiden_02", "elfs_iron_maiden_03",
    "elfs_posters_01", "elfs_posters_02", "elfs_posters_03", "elfs_posters_04",
    "elfs_prison_chains_01", "elfs_prison_chains_02", "elfs_prison_rack_01", "elfs_prison_rack_02",
    "elven_chest", "elven_flag", "elven_shield", "evil_chest", "exploding_barrel",
    "fishborn_flag_01", "fishborn_flag_02", "fishborn_ritual_bowl", "fishborn_statue_01",
    "fishborn_torch_01", "fishborn_torch_02", "flag1", "flashlight", "flashlight_china",
    "flashlight_china_03", "flask", "floor_lamp_02", "floor_lamp_02_broken", "flowers_in_a_pot",
    "flowers_on_a_stand", "food_bags_01", "food_bags_02", "food_bags_03", "food_bags_04",
    "food_bags_05", "food_f01", "food_f02", "food_f03", "food_rack", "food_shelf_01",
    "food_shelf_02", "food_shelf_tf_01", "food_shelf_tf_02", "food_shelf_tf_03",
    "food_shelf_tf_04", "forest_elves_lamp_01", "forest_elves_lamp_01_broken", "fountain_ordinary",
    "fountain_ordinary_broken", "frame_of_branches", "gargoyle", "gargoyle2", "gorgoyle_statue_01",
    "gorgoyle_statue_02", "gorgoyle_statue_03", "gravestonetree", "green_flowers",
    "green_flowers_wall", "gunnar_ironfist", "halloween_picture", "hero_barry_statue",
    "hero_barry_statue_broken", "hero_dragon_mage_statue", "hero_dragon_mage_statue_broken",
    "hero_frog_statue", "hero_frog_statue_broken", "hero_girl_nature_statue",
    "hero_girl_nature_statue_broken", "hero_magni_statue", "hero_magni_statue_broken",
    "hero_priestess_statue", "hero_priestess_statue_broken", "hero_scientist_satue",
    "hero_scientist_satue_broken", "hero_werewolf_statue", "hero_werewolf_statue_broken",
    "horse_statue", "ice_number_0", "ice_number_1", "ice_number_2", "ice_number_3", "ice_number_4",
    "ice_number_5", "ice_number_6", "ice_number_7", "ice_number_8", "ice_number_9",
    "ice_rune_chest_mods", "ice_tree", "incubator_kozel_chest", "jz_bed_barracks_01",
    "jz_bed_barracks_02", "jz_big_safe", "jz_bookcase", "jz_bookshelf_lm", "jz_ceiling_chandelier",
    "jz_chair_wooden", "jz_chair_wooden_02", "jz_chest_ordinary", "jz_comfortable_bed",
    "jz_corridor_light", "jz_flowers_in_a_pot", "jz_flowers_on_a_stand", "jz_kitchen_cabinet_01",
    "jz_kitchen_cabinet_02", "jz_kitchen_light", "jz_knight_throne", "jz_lamp_wall",
    "jz_luxury_bed", "jz_ordinary_armchair", "jz_ordinary_chair", "jz_pennant", "jz_picture_lm",
    "jz_torch_ice", "jz_wooden_chest", "jz_wooden_table", "kitchen_cabinet_01",
    "kitchen_cabinet_02", "kitchen_cabinet_broken_01", "kitchen_light", "kitchen_light_broken",
    "laboratory_book_01", "laboratory_book_02", "laboratory_book_03", "laboratory_cupboard_01",
    "laboratory_cupboard_02", "laboratory_cupboard_03", "laboratory_cupboard_04",
    "laboratory_cupboard_05", "laboratory_shelf_01", "laboratory_shelf_02", "laboratory_shelf_03",
    "laboratory_shelf_04", "laboratory_shelf_05", "laboratory_shelf_06", "lamp_corridor",
    "lamp_corridor_broken", "lamp_evil_main", "lamp_throne_01", "lamp_throne_02", "lamp_tree",
    "lamp_wall", "lamp_wall_broken", "lamponthefloor3", "lamps_of_branches_blue",
    "lamps_of_branches_pink", "lamps_of_ceiling", "large_crystal_of_the_main_hall",
    "light_dark_elfs_01", "light_dark_elfs_02", "light_dark_elfs_03", "light_metro",
    "lighthouse_chest", "locker", "locker3", "locker_china", "locomotive_dwarf_fake", "luxury_bed",
    "luxury_bed_broken", "luxury_bed_checkmate", "magic_mirror", "magick_mirror",
    "main_gnome_statue_01", "main_gnome_statue_01_broken", "main_gnome_statue_02",
    "main_gnome_statue_02_broken", "meat_suspended", "meat_suspended_block",
    "miner_lamp_dreamland", "mirror_ring", "monkey_king_statue", "monkey_king_statue_broken",
    "mosaic_01", "mosaic_02", "mosquito_net", "mosquito_net_slime", "new_itemdecor_01",
    "new_year_tree", "new_years_shelf", "nextbox_bronze", "nextbox_gold", "nextbox_silver",
    "niche_dark_elfs_01", "niche_dark_elfs_02", "obsidian_vase_01", "obsidian_vase_02",
    "obsidian_vase_03", "ordinary_armchair", "ordinary_armchair_broken", "ordinary_chair",
    "ordinary_chair_broken", "painting_of_flowers", "painting_with_pet_01", "paper_garland",
    "paper_lantern", "part_statue_01", "part_statue_02", "pennant", "pennant_broken",
    "pennants_01", "pennants_02", "pennants_03", "pennants_04", "pennants_column_01",
    "pennants_column_02", "picture3", "picture_02", "picture_china", "picture_lm",
    "picture_lm_broken_01", "present_new_year_01", "primal_bed_leaves", "primal_bench",
    "primal_candle", "primal_dino_skin", "primal_gunnar", "primal_jug", "primal_morlak_bonfire",
    "primal_painting", "primal_pennant", "primal_rock_painting", "primal_rory",
    "primal_rough_table", "primal_trophy_carnotaurus", "primal_trophy_dilophosaurus",
    "primal_trophy_gallimimus", "primal_trophy_pterodactylus", "primal_trophy_raptor",
    "primal_trophy_scull", "primal_trophy_triceratops", "primal_wooden_statue",
    "production_box_01", "production_box_01_broken", "production_box_02",
    "production_box_02_broken", "production_box_03", "production_box_03_broken",
    "production_container_01", "production_container_01_broken", "production_container_02",
    "production_container_02_broken", "production_container_03", "production_container_03_broken",
    "pyramid_vase", "rabbit_statue", "rack_with_utensils_01", "rack_with_utensils_02",
    "rack_with_utensils_03", "rack_with_utensils_broken_01", "rageskelroom_chest",
    "royal_throne_dwarves", "rudolf", "sarcophagus_01", "sarcophagus_02", "scarecrow_dwarf",
    "scarecrow_haizhinv", "scarecrow_mars", "scarecrow_skeleton", "scroll_chest", "shelf_f",
    "shelf_f02", "shelf_f02_l", "shelf_f02_r", "shenyroom_chest", "sign_board_carpenter",
    "sign_board_forge", "sign_board_kitchen", "sign_board_laboratory", "sign_board_stone_workshop",
    "sign_shop", "smoke_head", "snake_statue", "snow_globe", "snowman_basilisk", "snowman_catowl",
    "spr_chandelier", "spr_grail", "spr_lucky_chest", "spr_parocheth", "spr_potting",
    "spr_round_table", "stacks_of_dishes_01", "stacks_of_dishes_02", "stacks_of_dishes_03",
    "stacks_of_dishes_04", "stacks_of_dishes_05", "stacks_of_dishes_06",
    "stacks_of_dishes_broken_01", "stacks_of_dishes_broken_02", "stacks_of_dishes_broken_03",
    "statue3", "statue_01", "statue_02", "statue_03", "statue_04", "statue_05", "statue_06",
    "statue_07", "statue_08", "statue_09", "statue_desert", "statue_dwarf_tf",
    "statue_dwarf_tf_broken", "statue_dwarf_tf_l", "statue_dwarf_tf_r", "statue_hill",
    "statue_hill_male", "statue_tf_01", "statue_tf_02", "statue_tf_03", "statue_tf_04",
    "statue_tf_05", "statue_tf_06", "statue_tf_07", "statue_tf_08", "statue_tf_09", "table_01",
    "table_02", "table_03", "table_candles", "table_evil_02", "table_f01", "temporal_tower_build",
    "throne_dwarf_tf", "tiger_statue", "timeroom_chest", "torch_desert", "torch_farm",
    "torch_orcs_01", "torch_orcs_02", "torch_orcs_03", "torture_rack", "trash_wood",
    "treasury_safe_01_closed", "treasury_safe_01_open", "treasury_safe_02_closed",
    "treasury_safe_02_open", "treeroom_chest", "treeroom_cure_female", "treeroom_glassball",
    "tricky_toki", "vase_01_desert", "vase_02_desert", "vase_03_desert", "vase_04_desert",
    "vase_f01", "vase_f02", "vase_f03", "vase_f04", "vase_f05", "vase_f06", "vase_f07", "vase_f09",
    "wall_decor_china_01", "wall_decor_china_02", "wall_decor_china_03", "wallpaper_new_year_01",
    "warning_light", "water_bottle_hl", "weapon_rack_post_01", "weapon_rack_post_02",
    "weapon_rack_post_03", "weapon_stand_01", "weapon_stand_02", "weapon_stand_03",
    "wine_barrel_dlc", "wine_shelf_01", "wine_shelf_tf_01", "wooden_chest", "wooden_chest_broken",
    "wooden_chest_closed", "wooden_table", "wooden_table_broken", "workshop_rack",
    "workshop_rack_02", "workshop_rack_03", "workshop_rack_04", "workshop_rack_05",
    "workshop_shelf_01", "workshop_shelf_02", "workshop_shelf_03", "workshop_shelf_04",
    "ww_bed_02", "ww_chest_01", "ww_decor_01", "ww_decor_02", "ww_decor_03", "ww_decor_table",
    "ww_decor_table_03", "ww_painting_01", "ww_painting_02", "ww_painting_03", "ww_shelf",
    "ww_statue", "ww_statue_02", "ww_torch", "ww_wardrobe", "ww_weapon_stand_01",
    "ww_weapon_stand_02",
];

#[rustfmt::skip]
const EARTH: &[&str] = &[
    "blockage_cave", "blockage_desert", "blockage_forest", "blockage_mystone", "blockmys_stone",
    "cm_block_strong", "dirt_under_jz_c", "elevator_blockage_01", "entrance_rock_01",
    "entrance_rock_02", "entrance_rock_big_01", "entrance_rock_big_02", "entrance_rock_big_03",
    "entrance_rock_big_04", "fishborn_stone_01", "fishborn_stone_02", "fishborn_stone_03",
    "fishborn_stone_04", "fishborn_stone_05", "fishborn_stone_06", "fishborn_stone_07",
    "fishborn_stone_08", "fishborn_stone_09", "fishborn_stone_10", "fishborn_stone_11",
    "mys_stone", "primal_stone_charred", "primal_stone_charred_03", "primal_stone_charred_04",
    "primal_stone_charred_05", "primal_stone_charred_06", "primal_stone_charred_07",
    "workshop_stones_01", "workshop_stones_02", "workshop_stones_03", "workshop_stones_04",
    "workshop_stones_05", "workshop_stones_06",
];

#[rustfmt::skip]
const NATURE: &[&str] = &[
    "airroom_nest", "cm_skeleton_01", "egg_laying_ceiling_01", "egg_laying_ceiling_02",
    "egg_laying_floor_01", "egg_laying_floor_02", "egg_laying_wall_01", "egg_laying_wall_02",
    "glowing_growth_blue_01", "glowing_growth_blue_02", "glowing_growth_blue_03",
    "glowing_growth_green_01", "glowing_growth_green_02", "glowing_growth_green_03",
    "glowing_growth_pink_01", "glowing_growth_pink_02", "glowing_growth_pink_03",
    "primal_crater_charred_01", "skeleton_01", "skeleton_02", "skeleton_hl", "stone_eater_cave",
    "stone_eater_cave1", "stone_eater_cave2", "stone_eater_cave3", "stone_eater_cave4",
    "stone_eater_cave5",
];

#[rustfmt::skip]
const ORE: &[&str] = &[
    "big_crystal_mods", "many_ingots_01", "many_ingots_02", "rock_crystal_mods",
];

#[rustfmt::skip]
const PLANT: &[&str] = &[
    "biome1_bush1", "biome1_bush2", "biome1_bush3", "biome1_bush4", "biome1_bush5", "biome1_bush6",
    "biome1_bush7", "biome1_bush8", "biome1_liana", "block_leafs_mods", "block_mushroom_special",
    "box_plant_02", "funny_mushrooms_bottom", "funny_mushrooms_top", "growth_ccc",
    "growth_mods_bemushroom_01", "growth_mods_bemushroom_02", "growth_mods_bemushroom_03",
    "growth_mods_biom_plant", "magic_tree_dreamland", "seed_ccc", "snag_swamp_01", "snag_swamp_02",
    "snag_swamp_03", "snag_swamp_04", "snag_swamp_05", "snag_swamp_06", "super_tree_mods",
    "ww_ent_tree",
];

const CATEGORIES: &[(&str, &[&str])] = &[
    ("build", BUILD),
    ("decor", DECOR),
    ("earth", EARTH),
    ("nature", NATURE),
    ("ore", ORE),
    ("plant", PLANT),
];

fn category(key: &str) -> &'static str {
    CATEGORIES
        .iter()
        .find(|(_, names)| names.binary_search(&key).is_ok())
        .map_or("other", |(kind, _)| *kind)
}

// Only these eight Checkmate blocks expose the 39 children of dirt.
// The cold blocks use biome_ice and drop water, ice and snow.
const GROUNDS: &[(&str, &str, &str)] = &[
    ("dirt3_insane", "泥土（第3层·模组）", "earth"),
    ("dirt4_insane", "泥土（第4层·模组）", "earth"),
    ("dirt0_insdes", "狂野平原泥土", "earth"),
    ("dirt_insdes", "碎石土", "earth"),
    ("block_stone_insdes_01", "狂野平原岩石", "earth"),
    ("dirt_inscold", "极寒冰洞寒冰", "nature"),
    ("dirt1_inscold", "极寒冰洞寒冰（第1层）", "nature"),
    ("dirt2_inscold", "极寒冰洞寒冰（第2层）", "nature"),
];

fn ground(key: &str) -> Option<(String, &'static str)> {
    for &(base, name, kind) in GROUNDS {
        let Some(tail) = key.strip_prefix(base) else {
            continue;
        };
        if tail.is_empty() {
            return Some((name.to_owned(), kind));
        }
        let child = tail.strip_prefix('_')?;
        let resource = match child.rsplit_once("_spawn") {
            Some((mineral, "0" | "1" | "2" | "3")) => mineral,
            _ => child,
        };
        if !matches!(
            resource,
            "iron"
                | "silver"
                | "gold"
                | "coal"
                | "mithril"
                | "diamond"
                | "sulfur"
                | "seed"
                | "roots"
                | "water_spawn"
                | "water_hole"
        ) {
            return None;
        }
        let (title, group) = super::deposit(child)?;
        return Some((format!("{name} · {title}"), group));
    }
    None
}

// A composite block has a finite set of actual sub-blocks. A Mod may use
// similar prefixes, so validate both the root and its layout before naming it.
#[derive(Clone, Copy)]
enum Layout {
    Standard,
    Double,
    Wall,
    Bridge,
    WoodBridge,
    Tomb,
    StoneColumn,
}

fn composite(root: &str) -> Option<(&'static str, &'static str, Layout)> {
    use Layout::*;
    Some(match root {
        "bridge_ancient" => ("古代桥", "build", Bridge),
        "bridge_f" => ("木桥", "build", Bridge),
        "forest_elves_bridge" => ("森林精灵桥", "build", Bridge),
        "primal_bridge_ancient" => ("古代桥梁", "build", Bridge),
        "stone_bridge"
        | "elven_bridge"
        | "bridge_gnomes_facade"
        | "bridge_f_02"
        | "primal_stone_bridge"
        | "jz_bridge_gnomes_facade" => ("石桥", "build", Bridge),
        "collumn_ancient" => ("古代石柱", "build", Double),
        "collumn_gothic" => ("古老的圆柱", "build", Double),
        "collumn_pyramid" => ("金字塔石柱", "build", Double),
        "collumn_tomb" => ("墓室石柱", "build", Double),
        "dust" | "primal_dust" => ("灰尘", "nature", Double),
        "primal_tiled_roof" => ("陶瓦屋顶", "build", Double),
        "roof_asian" => ("悬山顶", "build", Double),
        "roof_leaves" | "primal_leafy_roof" => ("树叶屋顶", "build", Double),
        "roof_tile" => ("木瓦屋顶", "build", Double),
        "tree_fantasy" => ("魔法树", "plant", Double),
        "tree_fern" => ("树蕨", "plant", Double),
        "tree_liana" => ("藤树", "plant", Double),
        "tree_mush" => ("蘑菇树", "plant", Double),
        "arch_hl" => ("大厅拱柱", "build", Standard),
        "beetle_biome_bush2" => ("甲虫巢穴蘑菇（1）", "plant", Standard),
        "beetle_biome_bush3" => ("甲虫巢穴蘑菇（2）", "plant", Standard),
        "beetle_biome_bush4" => ("甲虫巢穴蘑菇（3）", "plant", Standard),
        "biome1_tree1" => ("异界蘑菇树", "plant", Standard),
        "bone_bridge" => ("骨桥", "build", Standard),
        "cave_ladder" => ("洞穴梯", "build", Standard),
        "cm_roof" => ("蓝羽屋檐", "build", Standard),
        "collumn" | "column_gnomes_facade" | "column_evil_main" | "jz_column_gnomes_facade" => {
            ("石柱", "build", Standard)
        }
        "column_desert_temple" => ("沙漠神殿石柱", "build", Standard),
        "column_evil_facade" => ("堡垒外柱", "build", Standard),
        "column_grottoes_stalactite" => ("洞穴钟乳石", "earth", Standard),
        "column_luxury" | "column_luxury_broken" | "column_chinese" | "jz_column_luxury" => {
            ("装饰柱", "build", Standard)
        }
        "column_mine" | "column_prop" | "jz_column_prop" => ("木柱", "build", Standard),
        "column_ordinary" | "column_entrance" | "jz_column_ordinary" => {
            ("承重柱", "build", Standard)
        }
        "column_ordinary_broken" => ("坏掉的柱子", "build", Standard),
        "column_prop_broken" => ("陈旧的柱子", "build", Standard),
        "dragon_cave_nest" => ("龙巢", "nature", Standard),
        "elf_fence" => ("精灵围栏", "build", Standard),
        "farm_fence" => ("农场栅栏", "build", Standard),
        "fence_brick" => ("砖块围墙", "build", Standard),
        "fishborn_column" => ("鱼骨柱", "build", Standard),
        "fishborn_column_farm" => ("蜥蜴人农场石柱", "build", Standard),
        "fishborn_column_room" => ("蜥蜴人房间石柱", "build", Standard),
        "forest_elves_ladder" => ("森林精灵梯子", "build", Standard),
        "forest_elves_roof" => ("森林精灵屋顶", "build", Standard),
        "garland" => ("花环", "decor", Standard),
        "goblins_farm_fence" => ("哥布林农场栅栏", "build", Standard),
        "halloween_tree_01" | "halloween_tree_un_01" => ("万圣节树（1）", "plant", Standard),
        "halloween_tree_02" | "halloween_tree_un_02" => ("万圣节树（2）", "plant", Standard),
        "halloween_tree_03" | "halloween_tree_un_03" => ("万圣节树（3）", "plant", Standard),
        "high_tree_black" => ("高地黑树", "plant", Standard),
        "high_tree_fir" => ("高地冷杉", "plant", Standard),
        "high_tree_pine" => ("高地松树", "plant", Standard),
        "jungles_creepers_column" | "primal_liana" | "primal_liana_green" => {
            ("藤蔓", "plant", Standard)
        }
        "ladder" | "ladder_f" => ("梯子", "build", Standard),
        "ladder_ancient" | "primal_ladder_ancient" => ("古代梯子", "build", Standard),
        "ladder_desert_temple" => ("沙漠神殿梯子", "build", Standard),
        "ladder_mine" => ("矿井梯子", "build", Standard),
        "ladder_of_planks" => ("楼梯", "build", Standard),
        "maple_tree" => ("枫树", "plant", Standard),
        "primal_charred_column" => ("熔岩柱", "build", Standard),
        "primal_collumn_ancient" => ("古老的圆柱", "build", Standard),
        "roof_chinese" => ("优雅的屋顶", "build", Standard),
        "roof_gnomes_facade" | "jz_roof_gnomes_facade" => ("岩石屋顶", "build", Standard),
        "staircase_with_railinge" | "jz_staircase_with_railinge" => ("金属扶梯", "build", Standard),
        "staircase_with_railinge_broken" | "staircase_without_railings_broken" => {
            ("坏掉的楼梯", "build", Standard)
        }
        "staircase_without_railings" | "jz_staircase_without_railings" => {
            ("开放式楼梯", "build", Standard)
        }
        "steel_ladder" => ("钢梯", "build", Standard),
        "stone_staircase" | "fishborn_ladder" => ("石头楼梯", "build", Standard),
        "tomb_collumn_spr" => ("黑岩柱", "build", Standard),
        "tree" | "newtree" => ("树", "plant", Standard),
        "tree_baomboo" => ("竹子", "plant", Standard),
        "tree_black" | "twofrt_tree_black" => ("黑树", "plant", Standard),
        "tree_cactus" | "tree_cactus2" | "tree_cactus3" => ("仙人掌", "plant", Standard),
        "tree_china" => ("中式松树", "plant", Standard),
        "tree_fir" | "twofrt_tree_fir" | "newtree_fir" => ("冷杉", "plant", Standard),
        "tree_mushroom1" | "tree_mushroom2" | "tree_mushroom3" | "tree_mushroom4"
        | "tree_mushroom5" => ("蘑菇树", "plant", Standard),
        "tree_palm" | "tree_palm2" => ("棕榈树", "plant", Standard),
        "tree_pine" | "twofrt_tree_pine" | "newtree_pine" => ("松树", "plant", Standard),
        "tree_white" | "newtree_white" => ("白树", "plant", Standard),
        "collumn_stone" => ("黑柱", "build", StoneColumn),
        "block_tomb_spr" => ("黑岩墙", "build", Tomb),
        "tomb_wall" => ("墓室墙", "build", Tomb),
        "alien_base_block" => ("外星基地墙", "build", Wall),
        "alien_base_block_broken" => ("破损的外星基地墙", "build", Wall),
        "alien_lab_block" => ("外星实验室墙", "build", Wall),
        "alien_lab_block_broken" => ("破损的外星实验室墙", "build", Wall),
        "asian_wood_wall" => ("木雕墙", "build", Wall),
        "block_01_desert_temple" | "block_02_desert_temple" => ("砂岩墙", "build", Wall),
        "block_evil_dungeon" => ("地牢墙", "build", Wall),
        "block_evil_facade" => ("堡垒外墙", "build", Wall),
        "block_gnomes_corridor_broken" => ("破损走廊墙", "build", Wall),
        "block_gnomes_facade_broken" => ("破损的堡垒外墙", "build", Wall),
        "block_gnomes_throne_broken" => ("破损王座厅墙", "build", Wall),
        "block_gnomes_workshop_broken" => ("破损工坊墙", "build", Wall),
        "block_obsidian" => ("黑曜石墙", "build", Wall),
        "block_timeroom" => ("永恒壁垒·赤", "build", Wall),
        "brick_wall" | "block_gnomes_workshop" => ("砖墙", "build", Wall),
        "fishborn_block_farm" => ("蜥蜴人农场墙块", "build", Wall),
        "fishborn_block_room_01" => ("蜥蜴人房间墙块 1", "build", Wall),
        "fishborn_block_room_02" => ("蜥蜴人房间墙块 2", "build", Wall),
        "fishborn_block_room_03" => ("蜥蜴人房间墙块 3", "build", Wall),
        "ice_wall" => ("冰墙", "build", Wall),
        "jz_block_gnomes_corridor" => ("走廊石墙", "build", Wall),
        "jz_block_gnomes_facade" => ("宏伟石墙", "build", Wall),
        "jz_block_gnomes_throne" => ("宫殿石墙", "build", Wall),
        "jz_block_gnomes_workshop" => ("工坊砖墙", "build", Wall),
        "kronos_wall" => ("永恒壁垒", "build", Wall),
        "metal_wall" | "block_elfs_iron" | "jz_metal_wall" | "jz_block_gnomes_metro" => {
            ("铁墙", "build", Wall)
        }
        "metal_wall_broken" => ("生锈的墙", "build", Wall),
        "middle_wall_01" | "jz_middle_wall_01" => ("承重墙", "build", Wall),
        "middle_wall_broken" => ("破损承重墙", "build", Wall),
        "poor_wall_broken_02" | "poor_wall_02" | "jz_poor_wall_02" => ("廉价的墙", "build", Wall),
        "primal_constr_block" => ("泥土块", "build", Wall),
        "rich_wall_01" | "jz_rich_wall_01" => ("坚固的装饰墙", "build", Wall),
        "rich_wall_broken_01" => ("损坏的装饰墙", "build", Wall),
        "steel_wall" => ("钢墙", "build", Wall),
        "stone_wall"
        | "block_gnomes_facade"
        | "block_evil_main"
        | "block_gnomes_corridor"
        | "block_gnomes_throne"
        | "primal_stone_wall" => ("石墙", "build", Wall),
        "wall_ancient" | "primal_wall_ancient" => ("古代墙", "build", Wall),
        "wall_mine" | "poor_wall_broken_01" | "poor_wall_01" | "jz_poor_wall_01" => {
            ("陈旧的墙", "build", Wall)
        }
        "wall_stucco" | "wall_stucco_china" => ("威尼斯灰泥", "build", Wall),
        "wooden" | "primal_wooden_wall" => ("木墙", "build", Wall),
        "wooden_bridge" => ("木桥", "build", WoodBridge),
        _ => return None,
    })
}

fn segment(key: &str) -> Option<(String, &'static str)> {
    use Layout::*;
    let (root, part) = if let Some(root) = key.strip_prefix("trunk") {
        let (root, index) = root.rsplit_once('_')?;
        if !matches!(index, "0" | "1" | "2") {
            return None;
        }
        (root, index)
    } else {
        ["top", "bottom", "middle_left", "middle_right", "pillar"]
            .into_iter()
            .find_map(|p| key.strip_prefix(p).map(|root| (root, p)))?
    };
    let (name, group, layout) = composite(root)?;
    let suffix = match (layout, part) {
        (WoodBridge, "top" | "bottom") | (StoneColumn, "bottom") => return None,
        (_, "top") => "顶段",
        (_, "bottom") => "底段",
        (_, "0") => "中段",
        (Double | Tomb | StoneColumn, "1") => "中段（2）",
        (Tomb | StoneColumn, "2") => "中段（3）",
        (Wall | Tomb, "middle_left") => "左段",
        (Wall | Tomb, "middle_right") => "右段",
        (Bridge | WoodBridge, "pillar") => "桥墩",
        _ => return None,
    };
    Some((format!("{name} · {suffix}"), group))
}

pub(super) fn expanded(key: &str) -> Option<(String, &'static str)> {
    if let Some((name, group, _)) = composite(key) {
        return Some((name.to_owned(), group));
    }
    ground(key).or_else(|| segment(key))
}

#[cfg(test)]
mod tests {
    use super::super::describe;
    use super::{CATEGORIES, GROUNDS};

    #[test]
    fn current_map_and_named_portals() {
        for (key, title, kind) in [
            ("pennant_ancient", "古代三角旗", "decor"),
            ("ancient_mechanism", "古代机械装置", "decor"),
            ("growing_liana1", "生长中的藤蔓（1）", "plant"),
            ("growing_liana2", "生长中的藤蔓（2）", "plant"),
            ("growing_liana3", "生长中的藤蔓（3）", "plant"),
            ("Great Portal", "大型传送门", "build"),
            ("Level Portal", "关卡传送门", "build"),
            ("Prison Door", "监狱门", "build"),
            ("Ancient Door", "远古门", "build"),
        ] {
            assert_eq!(describe(key, key), (title.to_owned(), kind));
            assert_eq!(describe(key, "我的译名"), ("我的译名".to_owned(), kind));
        }
    }

    #[test]
    fn exact_names_and_existing_translations() {
        for &(kind, keys) in CATEGORIES {
            assert!(keys.windows(2).all(|p| p[0] < p[1]));
            for key in keys {
                assert_eq!(
                    describe(key, "自定义"),
                    ("自定义".to_owned(), kind),
                    "{key}"
                );
            }
        }
        for &(key, _, _) in GROUNDS {
            let k = format!("{key}_iron_spawn3");
            assert_eq!(describe(&k, "专用铁矿"), ("专用铁矿".to_owned(), "ore"));
            assert!(describe(&k, "").0.ends_with("铁矿生成点（阶段3）"));
            for (tail, kind) in [
                ("water_spawn", "nature"),
                ("roots", "plant"),
                ("seed", "plant"),
                ("diamond", "ore"),
            ] {
                assert_eq!(describe(&format!("{key}_{tail}"), "").1, kind);
            }
        }
        assert_eq!(
            describe("  TOPSTONE_WALL ", "石墙顶"),
            ("石墙顶".to_owned(), "build")
        );
        assert_eq!(describe("pillarstone_bridge", "").0, "石桥 · 桥墩");
        for key in [
            "growing_liana4",
            "my_ancient_mechanism",
            "great_portal",
            "mod_window_01",
            "laboratory_book_mods_04",
            "dirt_inscold_copper",
            "dirt_inscold_dirt_iron",
            "dirt_inscold_seed_spawn0",
            "dirt_inscold_iron_spawn4",
            "dirt_inscold_water_spawn0",
            "topcustom_wall",
            "trunkladder_1",
            "trunkladder_top",
            "pillarstone_wall",
            "middle_lefttree",
            "topwooden_bridge",
            "trunkstone_wall_00",
            "topstone_wall_extra",
        ] {
            assert_eq!(describe(key, key), (key.to_owned(), "other"), "{key}");
            assert_eq!(describe(key, "用户名称"), ("用户名称".to_owned(), "other"));
        }
    }
}
