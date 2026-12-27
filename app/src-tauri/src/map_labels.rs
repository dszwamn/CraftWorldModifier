//! Map labels are keyed by block names, never by a world's numeric material IDs.
//! The caller supplies the merged item dictionary (including local Mod names).

#[path = "map_labels/extra.rs"]
mod extra;

type Label = (&'static str, &'static str);

/// Only these terrain blocks inherit the resource children of `dirt` or `block_01`
/// in blocks*.xml. Layer numbers follow the name, not the tile's front/back slot.
fn layer(key: &str) -> Option<Label> {
    Some(match key {
        "dirt" => ("泥土", "earth"),
        "dirt1" => ("泥土（第1层）", "earth"),
        "dirt2" => ("泥土（第2层）", "earth"),
        "dirt3" => ("泥土（第3层）", "earth"),
        "dirt4" => ("泥土（第4层）", "earth"),
        "dirt_under" => ("地下泥土", "earth"),
        "dirt1_under" => ("地下泥土（第1层）", "earth"),
        "dirt2_under" => ("地下泥土（第2层）", "earth"),
        "dirt_china" => ("中式泥土", "earth"),
        "dirt_biome1" => ("异界泥土（第1层）", "earth"),
        "dirt_biome2" => ("异界泥土（第2层）", "earth"),
        "dirt_biome3" => ("异界泥土（第3层）", "earth"),
        "biome_spider_dirt1" => ("蜘蛛洞泥土（第1层）", "earth"),
        "biome_spider_dirt2" => ("蜘蛛洞泥土（第2层）", "earth"),
        "biome_spider_dirt3" => ("蜘蛛洞泥土（第3层）", "earth"),
        "ice_biome1" => ("异界寒冰（第1层）", "nature"),
        "ice_biome2" => ("异界寒冰（第2层）", "nature"),
        "ice_biome3" => ("异界寒冰（第3层）", "nature"),
        "ice_biome4" => ("异界寒冰（第4层）", "nature"),
        "block_land_01" => ("高地泥土", "earth"),
        "block_stone_01" => ("高地岩石", "earth"),
        "block_01" => ("巨树世界泥土（第1层）", "earth"),
        "block_02" => ("巨树世界泥土（第2层）", "earth"),
        "block_03" => ("巨树世界泥土（第3层）", "earth"),
        "primal_block_01" => ("原始世界泥土", "earth"),
        "primal_block_02" => ("原始世界土地", "earth"),
        "primal_block_03" => ("原始世界玄武岩", "earth"),
        "block_stone_jungles" => ("丛林浮石", "earth"),
        _ => return None,
    })
}

fn resource(key: &str) -> Option<Label> {
    Some(match key {
        "iron" => ("铁矿", "ore"),
        "silver" => ("银矿", "ore"),
        "gold" => ("金矿", "ore"),
        "coal" => ("煤矿", "ore"),
        "mithril" => ("秘银矿", "ore"),
        "diamond" => ("水晶", "ore"),
        "sulfur" => ("硫磺", "ore"),
        "copper" => ("铜矿", "ore"),
        "tin" => ("锡矿", "ore"),
        "flint" => ("燧石", "ore"),
        "seed" => ("麦种", "plant"),
        "rice_seed" => ("稻种", "plant"),
        "roots" => ("树根", "plant"),
        "water_spawn" => ("水源", "nature"),
        "water_hole" => ("水坑", "nature"),
        _ => return None,
    })
}

fn deposit(key: &str) -> Option<(String, &'static str)> {
    // A spawn stage belongs to the mineral, e.g. dirt2_iron_spawn3.
    let (base, stage) = match key.rsplit_once("_spawn") {
        Some((base, n @ ("0" | "1" | "2" | "3"))) => (base, Some(n)),
        _ => (key, None),
    };
    let (ground, child) = if resource(base).is_some() {
        ("", base)
    } else if let Some(parent) = base.strip_suffix("_water_spawn") {
        (parent, "water_spawn")
    } else if let Some(parent) = base.strip_suffix("_water_hole") {
        (parent, "water_hole")
    } else if base == "dirt_china_rice_seed" {
        ("dirt_china", "rice_seed")
    } else {
        base.rsplit_once('_')?
    };
    if ground.is_empty() && base != child {
        return None;
    }
    let (title, category) = resource(child)?;
    if matches!(child, "copper" | "tin" | "flint")
        && !matches!(
            ground,
            "" | "primal_block_01" | "primal_block_02" | "primal_block_03" | "block_stone_jungles"
        )
    {
        return None;
    }
    let mut title = if let Some(n) = stage {
        if !matches!(
            child,
            "iron" | "silver" | "gold" | "coal" | "mithril" | "diamond" | "sulfur"
        ) {
            return None;
        }
        format!("{title}生成点（阶段{n}）")
    } else {
        title.to_owned()
    };
    if !ground.is_empty() {
        let (parent, _) = layer(ground)?;
        title = format!("{parent} · {title}");
    }
    Some((title, category))
}

/// Numbered variants whose item titles are identical (e.g. 一堆矿石).
fn variant(key: &str) -> Option<(String, &'static str)> {
    let (family, digits) = key.rsplit_once('_')?;
    if digits.len() != 2 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n = digits.parse::<u8>().ok()?;
    let (title, category) = match (family, n) {
        ("earth_coal", 1..=6) => ("煤矿堆", "ore"),
        ("earth_iron", 1..=5) => ("铁矿堆", "ore"),
        ("earth_silver", 1..=3) => ("银矿堆", "ore"),
        ("earth_gold", 1..=3) => ("金矿堆", "ore"),
        ("earth_mithril", 1..=3) => ("秘银矿堆", "ore"),
        ("rock_coal", 1..=3) => ("含煤岩石", "ore"),
        ("rock_iron", 1..=3) => ("含铁矿岩石", "ore"),
        ("lot_of_ore", 1..=3) => ("高地铁矿堆", "ore"),
        ("salt", 1..=2) => ("盐晶", "ore"),
        ("rock", 1..=4) => ("矿洞岩石", "earth"),
        ("rock_hl", 1..=6 | 8..=20) => ("高地碎石", "earth"),
        ("roots_top", 1..=3) => ("树根上段", "plant"),
        ("roots_bot", 1..=3) => ("树根下段", "plant"),
        ("alien_plants", 1..=3) => ("外星灌木", "plant"),
        ("alien_plants_up", 1..=3) => ("倒挂外星灌木", "plant"),
        ("primal_jungles_plant", 1..=6) => ("热带灌木", "plant"),
        ("block_oak_trunk", 1..=3) => ("精灵墙", "build"),
        _ => return None,
    };
    Some((format!("{title}（{n}）"), category))
}

// Resolve gaps and misleading item names here. E.g. diamond drops portal
// crystals, and alien_block is contaminated soil, not the planet Earth.
fn special(key: &str) -> Option<Label> {
    Some(match key {
        "granite" => ("花岗岩", "earth"),
        "biome_granite" => ("异界花岗岩", "earth"),
        "stone" => ("石头", "earth"),
        "stone_dirt" => ("土石混合层", "earth"),
        "stone_china" => ("中式石头", "earth"),
        "sand" => ("沙子", "earth"),
        "clay" => ("黏土", "earth"),
        "block_strong_stone_01" => ("高地坚岩", "earth"),
        "rock" => ("岩石", "earth"),
        "rock_gray" => ("灰色岩石", "earth"),
        "rock_sand" => ("砂岩", "earth"),
        "obsidian_ground" => ("黑曜石地面", "earth"),
        "dirt_stalactite" => ("泥土钟乳石", "earth"),
        "dirt_stalagmite" => ("泥土石笋", "earth"),
        "dirt_stalactite_under" => ("地下泥土钟乳石", "earth"),
        "dirt_stalagmite_under" => ("地下泥土石笋", "earth"),
        "block_01_stalactite" => ("巨树世界钟乳石", "earth"),
        "block_01_stalagmite" => ("巨树世界石笋", "earth"),
        "block_swamp" => ("沼泽地", "earth"),
        "stone_with_moss" => ("苔藓黏土", "earth"),
        "stone_with_moss_all" => ("覆满苔藓的黏土", "earth"),
        "block_stone_jungles_dirty" => ("石化泥土", "earth"),
        "block_stone_jungles_charred" => ("冷却中的熔岩", "earth"),
        "alien_block" => ("受污染的泥土", "earth"),
        "alien_block_radioactive" => ("受污染的泥土 · 放射性矿石", "ore"),
        "radioactive" | "alien_radioactive_ore" => ("放射性矿石", "ore"),
        "quartz" => ("石英", "ore"),
        "pink_crystal" => ("粉水晶", "ore"),
        "needle_crystal" => ("针状水晶", "ore"),
        "big_crystal_01" => ("大型石英晶体", "ore"),
        "big_crystal_02" => ("大型粉水晶", "ore"),
        "primal_red_crystal_0" => ("原始世界红水晶", "ore"),
        "meteorite" => ("陨石", "ore"),
        "obsidian" => ("黑曜石", "ore"),
        "space_crystal" => ("天界水晶", "ore"),
        "sea" => ("海水", "nature"),
        "sea_up" => ("海水（上层）", "nature"),
        "sea_down" => ("海水（下层）", "nature"),
        "sea_water" => ("海水（场景动画）", "nature"),
        "water" => ("水", "nature"),
        "water3" => ("水（水位3）", "nature"),
        "water4" => ("水（水位4）", "nature"),
        "waterfall_01" => ("瀑布", "nature"),
        "cube_of_water" => ("水块", "nature"),
        "lava" => ("岩浆", "nature"),
        "snow" => ("雪", "nature"),
        "ice" => ("冰", "nature"),
        "web" => ("蜘蛛网", "nature"),
        "dirt_roots_down" => ("垂根泥土", "plant"),
        "root" => ("树根", "plant"),
        "tree" => ("树", "plant"),
        "tree_white" => ("白树", "plant"),
        "tree_black" => ("黑树", "plant"),
        "tree_pine" => ("松树", "plant"),
        "tree_fir" => ("冷杉", "plant"),
        "tree_palm" | "tree_palm2" => ("棕榈树", "plant"),
        "tree_cactus" | "tree_cactus2" | "tree_cactus3" | "cactus" => ("仙人掌", "plant"),
        "tree_liana" => ("藤树", "plant"),
        "tree_fern" => ("树蕨", "plant"),
        "tree_baomboo" => ("竹子", "plant"),
        "tree_china" => ("中式松树", "plant"),
        "tree_mush" | "tree_mushroom1" | "tree_mushroom2" | "tree_mushroom3" | "tree_mushroom4"
        | "tree_mushroom5" => ("蘑菇树", "plant"),
        "bush" => ("灌木", "plant"),
        "bush_snow" | "bush_snow1" => ("雪地灌木", "plant"),
        "bush_desert" | "bush_desert1" | "bush_desert2" | "bush_desert3" | "bush_desert4" => {
            ("沙漠灌木", "plant")
        }
        "bush_und1" | "bush_und2" | "bush_und3" => ("地下灌木", "plant"),
        "down_roots1" | "down_roots2" | "down_roots3" => ("下垂树根", "plant"),
        "plants" => ("蔓生植物", "plant"),
        "predator" => ("食肉植物", "plant"),
        "wheat" | "growth_wheat" => ("小麦", "plant"),
        "rice" | "growth_rice" => ("水稻", "plant"),
        "growth_carrot" => ("生长中的胡萝卜", "plant"),
        "growth_cucumber" => ("生长中的黄瓜", "plant"),
        "growth_tomato" => ("生长中的番茄", "plant"),
        "growth_potato" => ("生长中的土豆", "plant"),
        "block_leaf_jungles" => ("丛林草丛", "plant"),
        "block_leaf_fruits_jungles" => ("果实灌木丛", "plant"),
        "block_oak_bark" => ("橡树皮", "plant"),
        "block_oak_leaf" => ("橡树叶", "plant"),
        "block_oak_root" => ("橡树根", "plant"),
        "block_oak_trunk" => ("橡树干", "plant"),
        "block_oak_ironwood" => ("橡树铁木", "plant"),
        "oak_mushroom" | "block_oak_bark_oak_mushroom" => ("橡树菇", "plant"),
        "oak_pitch" | "block_oak_bark_oak_pitch" => ("橡树树脂", "plant"),
        "alien_tree" => ("外星树", "plant"),
        "wooden" | "wooden_block" => ("木墙", "build"),
        "alien_lab_block" => ("外星实验室墙", "build"),
        "alien_lab_block_broken" => ("破损的外星实验室墙", "build"),
        "alien_base_block" => ("外星基地墙", "build"),
        "alien_base_block_broken" => ("破损的外星基地墙", "build"),
        "vase" => ("花瓶", "decor"),
        _ => return None,
    })
}

// For ordinary catalog entries the caller's localized title takes precedence.
// Match full keys so that e.g. a Mod's "greenhouse_wall" remains untouched.
fn catalog(key: &str) -> Label {
    match key {
        "stone_wall" => ("石墙", "build"),
        "brick_wall" => ("砖墙", "build"),
        "steel_wall" => ("钢墙", "build"),
        "ice_wall" => ("冰墙", "build"),
        "door_wooden" => ("木门", "build"),
        "door_iron" => ("铁门", "build"),
        "door_steel" => ("钢门", "build"),
        "ladder" => ("梯子", "build"),
        "wooden_bridge" => ("木桥", "build"),
        "stone_bridge" => ("石桥", "build"),
        "block_ground" => ("土块", "build"),
        "block_ground_blue" => ("土墙", "build"),
        "block_obsidian" => ("黑曜石墙", "build"),
        "primal_stone_wall" => ("原始石墙", "build"),
        "primal_wooden_wall" => ("原始木墙", "build"),
        "bed" => ("木床", "decor"),
        "chair" => ("木椅", "decor"),
        "table_wooden" => ("木桌", "decor"),
        "chest_wooden" => ("木箱", "decor"),
        "chest_metal" => ("金属箱", "decor"),
        "torch" => ("火把", "decor"),
        "lamp" => ("壁灯", "decor"),
        "plant" => ("盆栽花", "decor"),
        "farm_block" => ("耕地", "earth"),
        "stone_with_moss_gr" => ("苔藓黏土块", "earth"),
        "stone_with_moss_liana_block" | "stone_with_moss_all_liana" => ("藤蔓黏土", "earth"),
        "stone_with_moss_liana_spine" | "stone_with_moss_all_liana_spine" => {
            ("带刺藤蔓黏土", "earth")
        }
        "stone_with_moss_stalactite" | "stone_with_moss_all_stalactite" => ("黏土钟乳石", "earth"),
        "stone_with_moss_stalagmite" | "stone_with_moss_all_stalagmite" => ("黏土石笋", "earth"),
        "seed_carrot" | "seed_cucumber" | "seed_tomato" | "seed_potato" => ("蔬菜种子", "plant"),
        "pink_mushroom" => ("粉色蘑菇", "plant"),
        "grey_mushroom" => ("灰色蘑菇", "plant"),
        "blue_mushroom_01" => ("蓝色蘑菇", "plant"),
        "ginger_mushroom" => ("橙色蘑菇", "plant"),
        "bush_jungle" | "bush_fantasy" | "primal_berry_bush" => ("灌木", "plant"),
        "tree_fantasy" | "magic_tree" => ("魔法树", "plant"),
        "maple_tree" => ("枫树", "plant"),
        "tangerine_tree" => ("橘树", "plant"),
        "block_oak_bark_02" | "block_oak_bark_special" => ("橡树皮", "plant"),
        "block_oak_leaf_02" => ("橡树叶", "plant"),
        "block_oak_growth" => ("橡树生长块", "plant"),
        "primal_liana" | "primal_liana_green" => ("藤蔓", "plant"),
        "primal_grape_bush" => ("葡萄藤", "plant"),
        "door_room" | "door_ancient" | "alien_door" | "primal_wooden_door" => ("门", "build"),
        "hatch_ancient" | "hatch_wooden" | "hatch_iron" => ("舱门", "build"),
        "ladder_ancient" | "cave_ladder" | "goblin_ladder" | "ladder_mine" => ("梯子", "build"),
        "steel_ladder" => ("钢梯", "build"),
        "wall_ancient" | "wall_mine" | "tomb_wall" | "metal_wall" => ("墙体", "build"),
        "wall_stucco" | "wall_stucco_china" => ("灰泥墙", "build"),
        "wall_elite_set" | "wall_stone_set" | "wall_wood_set" | "asian_wood_wall" => {
            ("墙体", "build")
        }
        "bridge_ancient" | "timbered_bridge" | "bone_bridge" | "primal_stone_bridge" => {
            ("桥", "build")
        }
        "rail" => ("铁轨", "build"),
        "elevator" => ("升降机", "build"),
        "staging" => ("脚手架", "build"),
        "fence_iron" | "fence_wooden" | "fence_brick" | "farm_fence" => ("栅栏", "build"),
        "roof_tile" | "roof_leaves" | "roof_asian" | "roof_chinese" => ("屋顶", "build"),
        "primal_leafy_roof" | "primal_tiled_roof" => ("原始屋顶", "build"),
        "window" | "round_window" | "stained_window_1" => ("窗户", "build"),
        "stone_staircase" => ("石楼梯", "build"),
        "collumn" | "collumn_stone" | "collumn_gothic" => ("石柱", "build"),
        "warehouse" => ("仓库", "build"),
        "workshop" | "primal_workshop" => ("作坊", "build"),
        "smithy" => ("铁匠铺", "build"),
        "workbench" => ("工作台", "build"),
        "stone_furnace" | "big_furnace" => ("炉灶", "build"),
        "millstone" => ("磨盘", "build"),
        "tesla_tower" | "wood_tower" | "wood_tower_2" | "catapult_tower" => ("防御塔", "build"),
        "block_01_desert_temple" | "block_02_desert_temple" => ("砂岩墙", "build"),
        "bed_leaves" | "bed_02" | "bed_china" | "bed_chic" | "bed_multistorey" => ("床", "decor"),
        "bed_ancient" | "primal_wooden_bed" | "primal_multi_bed" => ("床", "decor"),
        "chair_tissue" | "chair_china" | "chair_stone" | "chair_leather" => ("椅子", "decor"),
        "chair_ancient" | "primal_wooden_chair" => ("椅子", "decor"),
        "table_china" | "table_ice" | "table_normal_01" | "table_expensive" => ("桌子", "decor"),
        "table_ancient" | "obsidian_table_01" => ("桌子", "decor"),
        "chest" | "chest_ancient" | "pandora_chest" => ("宝箱", "decor"),
        "bookshelf" => ("书架", "decor"),
        "carpet" => ("壁毯", "decor"),
        "sofa" | "sofa_china" => ("沙发", "decor"),
        "plant_pot" => ("花盆", "decor"),
        "barrel" => ("木桶", "decor"),
        "mirror" => ("镜子", "decor"),
        "aquarium" => ("水族箱", "decor"),
        "flag" => ("旗帜", "decor"),
        "fountain" => ("喷泉", "decor"),
        "torch_mucus" | "torch_ice" | "primal_torch" => ("火把", "decor"),
        "miner_lamp" | "outdoor_lamp" | "chandelier_small" | "obsidian_lamp_01" => {
            ("灯具", "decor")
        }
        "dragon_statue" | "ice_statue" | "statue_ancient" | "obsidian_dragon_statue" => {
            ("雕像", "decor")
        }
        "clay_vase" | "glass_vase" | "vase_china" => ("花瓶", "decor"),
        _ => extra::catalog(key),
    }
}

pub(super) fn describe(name: &str, fallback: &str) -> (String, &'static str) {
    let name = name.trim();
    let key = name.to_ascii_lowercase();
    let key = key.as_str();
    if let Some((title, category)) = layer(key).or_else(|| special(key)) {
        return (title.to_owned(), category);
    }
    if let Some(label) = deposit(key).or_else(|| variant(key)) {
        return label;
    }

    let (default, category) = catalog(key);
    let expanded = (default.is_empty() && category == "other")
        .then(|| extra::expanded(key))
        .flatten();
    let (default, category) = expanded
        .as_ref()
        .map_or((default, category), |(title, kind)| (title.as_str(), *kind));
    let fallback = fallback.trim();
    // The legacy translation file also contains numeric "id=key|title" rows.
    let legacy = key.bytes().all(|b| b.is_ascii_digit()) && fallback.contains('|');
    let title = if !fallback.is_empty() && !fallback.eq_ignore_ascii_case(key) && !legacy {
        fallback
    } else if !default.is_empty() {
        default
    } else if name.is_empty() {
        "未知方块"
    } else {
        name
    };
    (title.to_owned(), category)
}

#[cfg(test)]
mod tests {
    use super::describe;
    use std::collections::HashSet;

    fn check(key: &str, fallback: &str, expected: &str, category: &str) {
        let (title, kind) = describe(key, fallback);
        assert_eq!((title.as_str(), kind), (expected, category), "{key}");
    }

    #[test]
    fn layer_names_and_ores_remain_distinct_with_legacy_titles() {
        let mut seen = HashSet::new();
        for layer in [
            "dirt",
            "dirt1",
            "dirt2",
            "dirt3",
            "dirt4",
            "dirt_under",
            "dirt1_under",
            "dirt2_under",
        ] {
            let (name, kind) = describe(layer, "泥土");
            assert_eq!(kind, "earth");
            assert!(seen.insert(name.clone()));
            for (child, title) in [
                ("coal", "煤矿"),
                ("iron", "铁矿"),
                ("silver", "银矿"),
                ("gold", "金矿"),
                ("mithril", "秘银矿"),
                ("diamond", "水晶"),
                ("sulfur", "硫磺"),
            ] {
                let key = format!("{layer}_{child}");
                let expected = format!("{name} · {title}");
                check(&key, &key, &expected, "ore");
                check(&key, "泥土", &expected, "ore");
                assert!(seen.insert(expected));
            }
        }
        check("dirt", "泥土", "泥土", "earth");
        check(" DIRT2_Iron ", "泥土铁矿", "泥土（第2层） · 铁矿", "ore");
        check("dirt_roots", "dirt_roots", "泥土 · 树根", "plant");
        check("dirt2_seed", "泥土种子", "泥土（第2层） · 麦种", "plant");
        check("dirt_china_rice_seed", "", "中式泥土 · 稻种", "plant");
    }

    #[test]
    fn water_rock_and_generators_use_block_semantics() {
        check("sea", "sea", "海水", "nature");
        check("sea_down", "", "海水（下层）", "nature");
        check("dirt1_water_spawn", "", "泥土（第1层） · 水源", "nature");
        check("granite", "granite", "花岗岩", "earth");
        check("biome_granite", "群系", "异界花岗岩", "earth");
        check("gold_spawn0", "金生成", "金矿生成点（阶段0）", "ore");
        check("dirt_iron_spawn3", "", "泥土 · 铁矿生成点（阶段3）", "ore");
        assert_ne!(describe("water3", "水"), describe("water4", "水"));
    }

    #[test]
    fn dlc_minerals_and_non_mineral_lookalikes() {
        check(
            "ice_biome3_iron",
            "冰群系铁",
            "异界寒冰（第3层） · 铁矿",
            "ore",
        );
        check(
            "block_02_gold",
            "方块金",
            "巨树世界泥土（第2层） · 金矿",
            "ore",
        );
        check("primal_block_03_tin", "", "原始世界玄武岩 · 锡矿", "ore");
        check("block_stone_jungles_flint", "", "丛林浮石 · 燧石", "ore");
        check(
            "alien_block_radioactive",
            "",
            "受污染的泥土 · 放射性矿石",
            "ore",
        );
        check("earth_mithril_03", "一堆矿石", "秘银矿堆（3）", "ore");
        check("rock_coal_02", "石头", "含煤岩石（2）", "ore");
        check("block_oak_ironwood", "", "橡树铁木", "plant");
        check("door_iron", "铁门", "铁门", "build");
        check("block_obsidian", "黑曜石墙", "黑曜石墙", "build");
        check("obsidian_table_01", "黑曜石桌子", "黑曜石桌子", "decor");
        check("bed", "我的床", "我的床", "decor");
    }

    #[test]
    fn unknown_keys_do_not_inherit_partial_matches_or_numeric_aliases() {
        for key in [
            "mod_dirt_iron",
            "custom_wall",
            "tree_magic_mod",
            "dirt5",
            "dirt1_mod",
            "dirt_copper",
            "dirt_seed_spawn0",
            "rock_iron_04",
            "coal_spawn4",
            "earth_gold_+1",
            "Mod_水晶",
            "_iron",
            "dirt_iron_extra",
        ] {
            check(key, "", key, "other");
            check(key, "自定义名称", "自定义名称", "other");
        }
        check("40", "dirt1|泥土", "40", "other");
        check("0", "", "0", "other");
        check("MyMod_Gold", "mymod_gold", "MyMod_Gold", "other");
        check("", "", "未知方块", "other");
    }
}
