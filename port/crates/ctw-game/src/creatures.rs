use crate::{valid_runtime_pointer, Game};
use ctw_memory::MemorySource;

/// 生物表里一个活动生物。
#[derive(Debug, Clone)]
pub struct CreatureRow {
    /// 生物管理器向量里的条目地址（4 字节指针所在位置）。
    pub entry: u32,
    /// 由条目指向的 IEnemyBase 回推。Steam 标准生物减 0x568，MobGameObject 减 0x128。
    pub object: u32,
    /// vtable 的模块相对地址。
    pub vtable_rva: u32,
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    /// 当前生命；读不出来是 None（不是 0）。
    pub hp: Option<f32>,
    /// 是否 SecureFloat 双副本。
    pub secure: bool,
    /// 当前地图校验通过的世界坐标与格子。未核对布局或地图不可读时为空。
    pub position: Option<CreaturePosition>,
    /// 同一地址在生物离开后可能复用。编号来自本局对象登记的 Transform。
    pub serial: Option<u32>,
    pub editable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CreaturePosition {
    pub x: f32,
    pub y: f32,
    pub col: i32,
    pub row: i32,
}

// Observation-only. This view never produces a creature editing token.
// A BaseMob is a shared implementation; require a catalog ID on the exact
// registered actor and a valid transform, health and grid position together.
#[derive(Debug, Clone)]
pub struct CatalogMob {
    pub object: u32,
    pub component: u32,
    pub serial: u32,
    pub position: CreaturePosition,
    pub hp: f32,
    pub id: String,
}

const CURRENT_BASE_MOB: u32 = 0xc49c78;

/// 生物管理器与健康布局的偏移。来源：交接文档 F023。
pub mod creature_offsets {
    pub const ENEMY_MANAGER_RVA: u32 = 0xDC3604;
    pub const ENEMY_BEGIN_OFF: u32 = 0x24;
    pub const ENEMY_END_OFF: u32 = 0x28;
    pub const ENEMY_MAX_ENTRIES: u32 = 20000;
    pub const PET_COMPONENT_VTABLE_RVA: u32 = 0xBC5440;
}

/// 健康布局：(base_delta, hp_off, 是否 SecureFloat)。
///
/// 熊/树人/兽人首领/巨魔是 MobGameObject 子对象，生命在 entry-0x44 的普通 float；
/// 其余标准生物在「完整对象」+0x190 的 SecureFloat 双副本。
pub fn creature_health_layout(rva: u32) -> (i32, i32, bool) {
    match rva {
        0xBBDAC0 | 0xBAB338 | 0xBB7430 | 0xBD5BDC => (0, -0x44, false),
        _ => (-0x568, 0x190, true),
    }
}

/// 按 vtable RVA 查定义；内部控制器返回 `("", "", "skip")`。
pub fn creature_by_vtable(rva: u32) -> Option<(&'static str, &'static str, &'static str)> {
    CREATURE_VTABLES
        .iter()
        .find(|(value, _, _, _)| *value == rva)
        .map(|(_, name, id, category)| (*name, *id, *category))
}

/// 当前扫描结果的稳定身份。它只用于把页面读到的条目绑定回同一帧里的对象，
/// 执行端会重新计算并比对，不把页面传来的地址当作可信身份。
pub fn creature_token(row: &CreatureRow) -> String {
    let key = format!(
        "{:08x}:{:08x}:{:08x}:{}",
        row.entry, row.object, row.vtable_rva, row.id
    );
    match row.serial {
        Some(serial) => format!("{key}:{serial}"),
        None => key,
    }
}

/// vtable RVA → (名称, 游戏 ID, 类别)。来源：Python `V1_CREATURE_VTABLE_INFO`。
pub const CREATURE_VTABLES: [(u32, &str, &str, &str); 21] = [
    (0xBD6B80, "吸血鬼守卫", "vampire_guard", "monster"),
    (0xBCCAE4, "骷髅", "skeleton", "monster"),
    (0xBBDAC0, "熊", "medved", "other"),
    (0xBB6D9C, "幼虫", "larva", "other"),
    (0xBA32AC, "鸡", "chicken", "other"),
    (0xBE0270, "僵尸", "zombie", "monster"),
    (0xBB1794, "幽灵", "ghost", "monster"),
    (0xBCD1A4, "蛞蝓", "slug", "monster"),
    (0xBAB338, "树人", "ent", "other"),
    (0xBDF9D8, "野猪", "yak", "other"),
    (0xBCBE08, "绵羊", "sheep", "other"),
    (0xBB8A78, "小龙", "little_dragon", "monster"),
    (0xB9E71C, "眼魔", "beholder", "monster"),
    (0xBC9C1C, "老鼠", "rat", "monster"),
    (0xBB2140, "哥布林", "goblin", "monster"),
    (0xBB4E7C, "小鬼宠物", "imp_pet", "pet"),
    (0xB9BBF0, "通用生物（待识别）", "base_mob", "monster"),
    (0xBB7430, "兽人首领", "level_boss_orc", "monster"),
    (0xBD5BDC, "巨魔", "troll", "monster"),
    (0xBBD338, "主仓库（内部对象）", "", "skip"),
    (0xBDA1B8, "矮人（Worker，已由矮人数组读取）", "", "skip"),
];

// Match IEnemyBase by class, not by a common displacement. A missing mapping
// is an unknown class, never an implicit match against the older build.
fn read_class(rva: u32, build: Option<u32>) -> Option<(&'static str, &'static str, &'static str)> {
    let Some(build) = build else {
        return creature_by_vtable(rva);
    };
    use ctw_memory::{
        STEAM_27313933 as PREVIOUS, STEAM_27408575 as CURRENT, STEAM_27501645 as NEWEST,
    };
    if !matches!(build, PREVIOUS | CURRENT | NEWEST) {
        return None;
    }
    let id = match (build, rva) {
        (NEWEST, 0xc4b808) => "beholder",
        (NEWEST, 0xc50744) => "chicken",
        (NEWEST, 0xc58d68) => "ent",
        (NEWEST, 0xc5f374) => "ghost",
        (NEWEST, 0xc5fd44) => "goblin",
        (NEWEST, 0xc6570c) => "larva",
        (NEWEST, 0xc67664) => "little_dragon",
        (NEWEST, 0xc6c76c) => "medved",
        (NEWEST, 0xc7452c) => "imp_pet",
        (NEWEST, 0xc7c274) => "sheep",
        (NEWEST, 0xc7cfe0) => "skeleton",
        (NEWEST, 0xc7d6b0) => "slug",
        (NEWEST, 0xc8670c) => "troll",
        (NEWEST, 0xc876f4) => "vampire_guard",
        (NEWEST, 0xc8ac00) => return Some(("矮人（Worker，已由矮人数组读取）", "", "skip")),
        (NEWEST, 0xc92654) => "zombie",
        (NEWEST, 0xc835a4) => return Some(("巨人投掷者", "thrower_giant", "monster")),
        (NEWEST, 0xc65dd4) => "level_boss_orc",
        (NEWEST, 0xc60a58) => return Some(("机械守护者", "golem", "monster")),
        (NEWEST, 0xc5e48c) => return Some(("石像鬼", "gargoyley", "monster")),
        (NEWEST, 0xc79de8) => "rat",
        (NEWEST, 0xc91db0) => "yak",
        (NEWEST, 0xc6bfcc) => return Some(("", "", "skip")),
        (NEWEST, 0xc4e97c) => return Some(("洞穴哥布林", "cave_goblin", "monster")),
        (NEWEST, 0xc60070) => return Some(("", "", "skip")),
        (PREVIOUS | CURRENT, 0xc4e44c) => return Some(("石像鬼", "gargoyley", "monster")),
        (PREVIOUS | CURRENT, 0xc50a18) => return Some(("机械守护者", "golem", "monster")),
        (PREVIOUS, 0xc73434) | (CURRENT, 0xc733d4) => {
            return Some(("巨人投掷者", "thrower_giant", "monster"))
        }
        (PREVIOUS, 0xc775c4) | (CURRENT, 0xc77524) => "vampire_guard",
        (PREVIOUS, 0xc6ce04) | (CURRENT, 0xc6ce10) => "skeleton",
        (PREVIOUS | CURRENT, 0xc5c72c) => "medved",
        (PREVIOUS | CURRENT, 0xc556cc) => "larva",
        (PREVIOUS | CURRENT, 0xc40714) => "chicken",
        (PREVIOUS, 0xc81c54) | (CURRENT, 0xc81bc4) => "zombie",
        (PREVIOUS | CURRENT, 0xc4f334) => "ghost",
        (PREVIOUS, 0xc6d4d4) | (CURRENT, 0xc6d4e0) => "slug",
        (PREVIOUS | CURRENT, 0xc48d28) => "ent",
        (PREVIOUS, 0xc813b0) | (CURRENT, 0xc81320) => "yak",
        (PREVIOUS | CURRENT, 0xc6c0a4) => "sheep",
        (PREVIOUS | CURRENT, 0xc57624) => "little_dragon",
        (PREVIOUS | CURRENT, 0xc3b7f8) => "beholder",
        (PREVIOUS, 0xc69da0) | (CURRENT, 0xc69da8) => "rat",
        (PREVIOUS | CURRENT, 0xc4fd04) => "goblin",
        (PREVIOUS | CURRENT, 0xc52b74) => "imp_pet",
        (PREVIOUS | CURRENT, 0xc38c68) => "base_mob",
        (PREVIOUS | CURRENT, 0xc55d94) => "level_boss_orc",
        (PREVIOUS, 0xc765e4) | (CURRENT, 0xc7653c) => "troll",
        // MainWarehouseEntity, Worker and GoblinsCampEntity are not creature rows.
        (PREVIOUS | CURRENT, 0xc5bf8c | 0xc50030) | (PREVIOUS, 0xc7aad0) | (CURRENT, 0xc7aa30) => {
            return Some(("", "", "skip"))
        }
        _ => return None,
    };
    CREATURE_VTABLES
        .iter()
        .find(|row| row.2 == id)
        .map(|row| (row.1, row.2, row.3))
}

// 名单和生命操作共用类型表。实际操作另需核对本局身份、位置和生命字段。
// 27594712 的每个 RVA 都对应独立的 ??_7<Class>@@6BIEnemyBase@@@ 符号。
fn roster_class(
    rva: u32,
    build: Option<u32>,
) -> Option<(&'static str, &'static str, &'static str)> {
    if build != Some(ctw_memory::STEAM_27594712) {
        return read_class(rva, build);
    }
    let id = match rva {
        0xc4c808 => "beholder",                                            // Beholder
        0xc4f97c => return Some(("洞穴哥布林", "cave_goblin", "monster")), // CaveGoblin
        0xc51744 => "chicken",                                             // Chicken
        0xc59d68 => "ent",                                                 // Ent
        0xc5f48c => return Some(("石像鬼", "gargoyley", "monster")),       // Gargoyley
        0xc60374 => "ghost",                                               // Ghost
        0xc60d44 => "goblin",                                              // Goblin
        0xc61070 => return Some(("", "", "skip")),                         // GoblinsCampEntity
        0xc61a58 => return Some(("机械守护者", "golem", "monster")),       // Golem
        0xc63bb4 => return Some(("", "", "skip")),                         // ImpPet
        0xc6670c => "larva",                                               // Larva
        0xc66dd4 => "level_boss_orc",                                      // LevelBossOrc
        0xc68664 => "little_dragon",                                       // LittleDragon
        0xc6cfcc => return Some(("", "", "skip")),                         // MainWarehouseEntity
        0xc6d76c => "medved",                                              // Medved
        0xc75548 => return Some(("", "", "skip")),                         // Pet
        0xc7ae08 => "rat",                                                 // Rat
        0xc7d294 => "sheep",                                               // Sheep
        0xc7e000 => "skeleton",                                            // SkeletonCreature
        0xc7e6d0 => "slug",                                                // Slug
        0xc845c4 => return Some(("巨人投掷者", "thrower_giant", "monster")), // ThrowerGiant
        0xc87728 => "troll",                                               // Troll
        0xc88714 => "vampire_guard",                                       // VampireGuard
        0xc8bc20 => return Some(("", "", "skip")),                         // Worker
        0xc92dd0 => "yak",                                                 // Yak
        0xc93674 => "zombie",                                              // Zombie
        // BaseMob 是共用实现，不能凭此识别具体物种或阵营。
        _ => return None,
    };
    CREATURE_VTABLES
        .iter()
        .find(|row| row.2 == id)
        .map(|row| (row.1, row.2, row.3))
}

#[cfg(test)]
mod read_tests {
    use super::*;
    #[test]
    fn classes_are_build_specific() {
        let old = Some(ctw_memory::STEAM_27313933);
        let new = Some(ctw_memory::STEAM_27408575);
        for version in [old, new] {
            assert_eq!(read_class(0xc4e44c, version).unwrap().1, "gargoyley");
            assert_eq!(read_class(0xc50030, version).unwrap().2, "skip");
            assert!(read_class(0xbccae4, version).is_none());
        }
        assert_eq!(read_class(0xc6ce04, old), read_class(0xbccae4, None));
        assert!(read_class(0xc6ce04, None).is_none());
        assert!(read_class(0xc4e44c, Some(0)).is_none());
        for (a, b) in [
            (0xc73434, 0xc733d4),
            (0xc775c4, 0xc77524),
            (0xc6ce04, 0xc6ce10),
            (0xc81c54, 0xc81bc4),
            (0xc6d4d4, 0xc6d4e0),
            (0xc813b0, 0xc81320),
            (0xc69da0, 0xc69da8),
            (0xc765e4, 0xc7653c),
            (0xc7aad0, 0xc7aa30),
        ] {
            assert!(read_class(a, old).is_some());
            assert_eq!(read_class(a, old), read_class(b, new));
            assert!(read_class(a, new).is_none() && read_class(b, old).is_none());
        }
    }

    #[test]
    fn steam_27501645_uses_pdb_creature_vtables_only() {
        let newest = Some(ctw_memory::STEAM_27501645);
        assert_eq!(
            read_class(0xc5e48c, newest),
            Some(("石像鬼", "gargoyley", "monster"))
        );
        assert_eq!(
            read_class(0xc60a58, newest),
            Some(("机械守护者", "golem", "monster"))
        );
        assert_eq!(
            read_class(0xc835a4, newest),
            Some(("巨人投掷者", "thrower_giant", "monster"))
        );
        assert_eq!(
            read_class(0xc7452c, newest),
            Some(("小鬼宠物", "imp_pet", "pet"))
        );

        // These are legacy-build RVAs. They must stay unknown on the new
        // image instead of inheriting a matching class by displacement.
        for legacy_rva in [
            0xc4e44c, 0xc50a18, 0xc5c72c, 0xc556cc, 0xc40714, 0xc4f334, 0xc48d28, 0xc6c0a4,
            0xc57624, 0xc3b7f8, 0xc4fd04, 0xc52b74, 0xc38c68, 0xc55d94,
        ] {
            assert!(read_class(legacy_rva, newest).is_none(), "{legacy_rva:#x}");
        }
    }

    const BUILD: u32 = ctw_memory::STEAM_27594712;
    const BASE: u32 = 0x0040_0000;
    const MANAGER: u32 = 0x8100_0000;
    const SLOTS: u32 = 0x8200_0000;
    const WORLD: u32 = 0x8300_0000;
    const GAME: u32 = 0x8400_0000;

    #[test]
    fn current_roster_matches_each_concrete_predecessor_by_class() {
        let prior = Some(ctw_memory::STEAM_27501645);
        let current = Some(BUILD);
        for (old, now) in [
            (0xc4b808, 0xc4c808),
            (0xc4e97c, 0xc4f97c),
            (0xc50744, 0xc51744),
            (0xc58d68, 0xc59d68),
            (0xc5e48c, 0xc5f48c),
            (0xc5f374, 0xc60374),
            (0xc5fd44, 0xc60d44),
            (0xc60a58, 0xc61a58),
            (0xc6570c, 0xc6670c),
            (0xc65dd4, 0xc66dd4),
            (0xc67664, 0xc68664),
            (0xc6c76c, 0xc6d76c),
            (0xc79de8, 0xc7ae08),
            (0xc7c274, 0xc7d294),
            (0xc7cfe0, 0xc7e000),
            (0xc7d6b0, 0xc7e6d0),
            (0xc835a4, 0xc845c4),
            (0xc8670c, 0xc87728),
            (0xc876f4, 0xc88714),
            (0xc91db0, 0xc92dd0),
            (0xc92654, 0xc93674),
        ] {
            let expected = read_class(old, prior).unwrap();
            assert_eq!(roster_class(now, current), Some(expected), "{now:#x}");
            assert!(roster_class(old, current).is_none());
            assert!(roster_class(now, prior).is_none());
            assert!(roster_class(now, Some(BUILD + 1)).is_none());
            // 名单新增的读映射不扩展生命操作的类型范围。
            assert!(read_class(now, current).is_none());
        }
        // SkeletonCreature 的其他子表、按早期类型差值猜出的地址和共享基类均不匹配。
        for rva in [0xc7dde8, 0xc7dfb4, 0xc7dfe0, 0xc49c78, 0xc7043c, 0xbccae4] {
            assert!(roster_class(rva, current).is_none(), "{rva:#x}");
        }
    }

    fn sample(enemies: u32, entries: &[(u32, u32)]) -> ctw_memory::MockMemory {
        let mut mem = ctw_memory::MockMemory::new();
        mem.map(BASE + enemies, MANAGER.to_le_bytes().to_vec());
        mem.map(MANAGER + 0x24, SLOTS.to_le_bytes().to_vec());
        let end = SLOTS + entries.len() as u32 * 4;
        mem.map(MANAGER + 0x28, end.to_le_bytes().to_vec());
        mem.map(
            SLOTS,
            entries.iter().flat_map(|(p, _)| p.to_le_bytes()).collect(),
        );
        for &(component, rva) in entries {
            mem.map(component, (BASE + rva).to_le_bytes().to_vec());
        }
        mem
    }

    fn current_game(mem: &mut ctw_memory::MockMemory) -> Game<'_, ctw_memory::MockMemory> {
        let mut game = Game::new(mem, BASE);
        game.reads = crate::read_layout::ReadLayout::for_build(Some(BUILD));
        game
    }

    #[test]
    fn legacy_scans_still_use_their_own_manager_and_skeleton_types() {
        for (build, rva) in [
            (None, 0xbccae4),
            (Some(ctw_memory::STEAM_27313933), 0xc6ce04),
            (Some(ctw_memory::STEAM_27408575), 0xc6ce10),
            (Some(ctw_memory::STEAM_27501645), 0xc7cfe0),
        ] {
            let layout = crate::read_layout::ReadLayout::for_build(build);
            let mut mem = sample(
                layout.enemies,
                &[(0x9000_0568, rva), (0x9100_0568, 0xc7e000)],
            );
            let mut game = Game::new(&mut mem, BASE);
            game.reads = layout;
            let (rows, unknown) = game.scan_creatures_with_diagnostics().unwrap();
            assert_eq!(unknown, [(0xc7e000, 1)].into());
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].id, "skeleton");
            assert_eq!(rows[0].vtable_rva, rva);
            assert_eq!(rows[0].position, None);
        }
    }

    #[test]
    fn current_scan_distinguishes_empty_from_unreadable_or_invalid_vectors() {
        let mut mem = ctw_memory::MockMemory::new();
        mem.map(BASE + 0xe9053c, MANAGER.to_le_bytes().to_vec());
        assert!(current_game(&mut mem).scan_creatures().is_err());
        for (begin, end, empty) in [
            (0, 0, true),
            (SLOTS, SLOTS, true),
            (0, SLOTS, false),
            (SLOTS + 4, SLOTS, false),
            (SLOTS + 1, SLOTS + 5, false),
            (SLOTS, SLOTS + 4 * 20_001, false),
            (SLOTS, SLOTS + 4, false), // 非空数组的条目不可读
        ] {
            let mut image = mem.clone();
            image.map(MANAGER + 0x24, begin.to_le_bytes().to_vec());
            image.map(MANAGER + 0x28, end.to_le_bytes().to_vec());
            let scan = current_game(&mut image).scan_creatures();
            if empty {
                let (rows, unknown) = scan.unwrap();
                assert!(rows.is_empty() && unknown == 0);
            } else {
                assert!(scan.is_err(), "{begin:#x}..{end:#x}");
            }
        }
    }

    #[test]
    fn castle_family_requires_registered_actor_and_its_exact_definition() {
        for (rva, base_id, expected) in [
            (0xc93674, "zombie", "zombie_solder"),
            (0xc88714, "vampire_guard", "dead_lord"),
            (0xc61a58, "golem", "primal_lava_golem"),
        ] {
            for id in [base_id, "zombie_boss", expected] {
                let object = 0x9000_0000;
                let go = object + 0x4c;
                let trans = 0x9100_0000;
                let mut mem = sample(0xe9053c, &[(object + 0x568, rva)]);
                for (addr, v) in [
                    (BASE + 0xeb2650, WORLD),
                    (go + 0x6c, WORLD),
                    (go + 0x28, trans),
                    (trans + 4, go),
                    (trans + 0x7c, 123),
                ] {
                    mem.map(addr, v.to_le_bytes().to_vec());
                }
                let mut text = vec![0u8; 24];
                if id.len() > 15 {
                    let heap = 0x9200_0000u32;
                    mem.map(heap, id.as_bytes().to_vec());
                    text[..4].copy_from_slice(&heap.to_le_bytes());
                    text[20] = 31;
                } else {
                    text[..id.len()].copy_from_slice(id.as_bytes());
                    text[20] = 15;
                }
                text[16] = id.len() as u8;
                mem.map(object + 0x5c, text);
                let mut g = current_game(&mut mem);
                let mut row = g.scan_creatures().unwrap().0.remove(0);
                assert_eq!(row.id, base_id);
                assert_eq!(
                    g.room_spawn_identity(&row),
                    (id == expected).then_some(expected)
                );
                row.serial = Some(124);
                assert_eq!(g.room_spawn_identity(&row), None);
                row.serial = Some(123);
                row.entry += 4;
                assert_eq!(g.room_spawn_identity(&row), None);
            }
        }
    }

    #[test]
    fn current_scan_keeps_original_slots_and_only_counts_distinct_unknowns() {
        let skeleton = 0x9000_0000;
        let bear = 0x9100_0000;
        let mut mem = sample(
            0xe9053c,
            &[
                (0x8600_0568, 0xc8bc20), // Worker
                (0x8700_0568, 0xc75548), // Pet
                (0x8800_0568, 0xc63bb4), // ImpPet
                (0x8900_0000, 0xc61070), // GoblinsCampEntity
                (0x8a00_0000, 0xc6cfcc), // MainWarehouseEntity
                (skeleton + 0x568, 0xc7e000),
                (skeleton + 0x568, 0xc7e000),
                (bear + 0x128, 0xc6d76c),
                (0x9200_0568, 0xc49c78), // BaseMob
                (0x9200_0568, 0xc49c78),
                (0x9300_0568, 0xc49c78),
                (0x9400_0568, 0xc7cfe0), // 27501645 的骷髅
                (0x9500_0568, 0xc93674), // 已死亡
                (0x10004, 0xc7e000),     // 完整对象越界
                (0, 0xc7e000),
            ],
        );
        for (address, value) in [
            (BASE + 0xeb2650, WORLD),
            (BASE + 0xe90560, GAME),
            (GAME + 0x30, WORLD),
            (WORLD + 0x468, 0xa000_0000),
            (WORLD + 0x47c, 20),
            (WORLD + 0x480, 10),
            (WORLD + 0x488, 48),
            (skeleton + 0x424, 76.0f32.to_bits()),
            (skeleton + 0x428, 144.75f32.to_bits()),
            (skeleton + 0x42c, 95.5f32.to_bits()),
            (bear + 0x38, 959.5f32.to_bits()),
            (bear + 0x3c, 479.5f32.to_bits()),
        ] {
            mem.map(address, value.to_le_bytes().to_vec());
        }
        let hp = 12.5f32.to_bits();
        mem.map(
            skeleton + 0x190,
            [hp, hp, 0, 0]
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect(),
        );
        mem.map(0x9500_0190, vec![0; 16]);
        let before = mem.snapshot();
        let game = current_game(&mut mem);
        let (rows, unknown) = game.scan_creatures_with_diagnostics().unwrap();
        assert_eq!(unknown, [(0xc49c78, 2), (0xc7cfe0, 1)].into());
        assert_eq!(rows.len(), 2);
        let (a, b) = (&rows[0], &rows[1]);
        assert_eq!(
            (a.entry, a.object, a.id, a.category),
            (SLOTS + 20, skeleton, "skeleton", "monster")
        );
        assert_eq!(
            (b.entry, b.object, b.id, b.category),
            (SLOTS + 28, bear, "medved", "other")
        );
        assert_eq!((a.hp, b.hp), (Some(12.5), None));
        assert!(!a.editable && !b.editable);
        assert!(game.creature_health_target(a.entry).is_err());
        assert!(game.creature_health_target(b.entry).is_err());
        assert_eq!(
            a.position,
            Some(CreaturePosition {
                x: 144.75,
                y: 95.5,
                col: 3,
                row: 1
            })
        );
        assert_eq!(
            b.position,
            Some(CreaturePosition {
                x: 959.5,
                y: 479.5,
                col: 19,
                row: 9
            })
        );
        assert_eq!(before, mem.snapshot());
    }

    #[test]
    fn catalog_mob_needs_a_known_name_live_owner_and_is_never_an_edit_target() {
        fn name(mem: &mut ctw_memory::MockMemory, address: u32, data: u32, id: &str) {
            let mut header = vec![0; 24];
            header[0..4].copy_from_slice(&data.to_le_bytes());
            header[16..20].copy_from_slice(&(id.len() as u32).to_le_bytes());
            header[20..24].copy_from_slice(&31u32.to_le_bytes());
            mem.map(data, id.as_bytes().to_vec());
            mem.map(address, header);
        }
        let object = 0x9000_0000u32;
        let component = object + 0x568;
        let mut mem = sample(
            0xe9053c,
            &[(component, CURRENT_BASE_MOB), (component, CURRENT_BASE_MOB)],
        );
        for (a, v) in [
            (BASE + 0xeb2650, WORLD),
            (BASE + 0xe90560, GAME),
            (GAME + 0x30, WORLD),
            (WORLD + 0x468, 0xa000_0000),
            (WORLD + 0x47c, 230),
            (WORLD + 0x480, 100),
            (WORLD + 0x488, 48),
            (object + 0x428, 6936f32.to_bits()),
            (object + 0x42c, 1464f32.to_bits()),
            (object + 0x4c + 0x6c, WORLD),
            (object + 0x4c + 0x28, 0xa100_0000),
            (0xa100_0004, object + 0x4c),
            (0xa100_007c, 314),
        ] {
            mem.map(a, v.to_le_bytes().to_vec());
        }
        for off in [0x190, 0x1c0] {
            let h = 64f32.to_bits();
            mem.map(
                object + off,
                [h, h, 0, 0]
                    .into_iter()
                    .flat_map(u32::to_le_bytes)
                    .collect(),
            );
        }
        let known = |s: &str| matches!(s, "ww_lizard_worker" | "dwarf_fortress_bow");
        assert!(current_game(&mut mem)
            .catalog_mobs(known)
            .unwrap()
            .is_empty());
        name(&mut mem, object + 0x5c, 0xa200_0000, "ww_lizard_worker");
        let original = mem.snapshot();
        {
            let game = current_game(&mut mem);
            assert!(game.catalog_mobs(|_| false).unwrap().is_empty());
            let mobs = game.catalog_mobs(known).unwrap();
            assert_eq!(mobs.len(), 1);
            let row = &mobs[0];
            assert_eq!(
                (row.id.as_str(), row.serial, row.hp),
                ("ww_lizard_worker", 314, 64.)
            );
            assert_eq!((row.position.col, row.position.row), (144, 30));
            assert!(game.scan_creatures_with_diagnostics().unwrap().0.is_empty());
        }
        assert!(current_game(&mut mem)
            .creature_health_target(SLOTS)
            .is_err());
        assert_eq!(original, mem.snapshot());
        name(
            &mut mem,
            component + 0x2fc,
            0xa200_0040,
            "dwarf_fortress_bow",
        );
        assert!(current_game(&mut mem)
            .catalog_mobs(known)
            .unwrap()
            .is_empty());
        mem.write(object + 0x5c + 0x10, &0u32.to_le_bytes())
            .unwrap();
        assert_eq!(
            current_game(&mut mem).catalog_mobs(known).unwrap()[0].id,
            "dwarf_fortress_bow"
        );
        mem.write(object + 0x190, &[0; 16]).unwrap();
        assert!(current_game(&mut mem)
            .catalog_mobs(known)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn current_targets_use_two_validated_health_locations_and_transform_identity() {
        let skeleton = 0x9000_0000;
        let bear = 0x9100_0000;
        let mut mem = sample(
            0xe9053c,
            &[(skeleton + 0x568, 0xc7e000), (bear + 0x128, 0xc6d76c)],
        );
        for (address, value) in [
            (BASE + 0xeb2650, WORLD),
            (BASE + 0xe90560, GAME),
            (GAME + 0x30, WORLD),
            (WORLD + 0x468, 0xa000_0000),
            (WORLD + 0x47c, 20),
            (WORLD + 0x480, 10),
            (WORLD + 0x488, 48),
            (skeleton + 0x428, 144.75f32.to_bits()),
            (skeleton + 0x42c, 95.5f32.to_bits()),
            (bear + 0x38, 959.5f32.to_bits()),
            (bear + 0x3c, 479.5f32.to_bits()),
            (bear, BASE + 0xabc),
            (bear + 0xe4, 121.5f32.to_bits()),
            (bear + 0xe8, 121.5f32.to_bits()),
        ] {
            mem.map(address, value.to_le_bytes().to_vec());
        }
        for (go, tr, num) in [
            (skeleton + 0x4c, 0xa100_0000u32, 43u32),
            (bear, 0xa200_0000, 44),
        ] {
            for (a, v) in [
                (go + 0x6c, WORLD),
                (go + 0x28, tr),
                (tr + 4, go),
                (tr + 0x7c, num),
            ] {
                mem.map(a, v.to_le_bytes().to_vec());
            }
        }
        for offset in [0x190, 0x1c0] {
            let hp = 12.5f32.to_bits();
            mem.map(
                skeleton + offset,
                [hp, hp, 0, 0]
                    .into_iter()
                    .flat_map(u32::to_le_bytes)
                    .collect(),
            );
        }
        let original = mem.snapshot();
        {
            let mut game = current_game(&mut mem);
            let rows = game.scan_creatures().unwrap().0;
            assert_eq!(rows.len(), 2);
            assert!(rows.iter().all(|row| row.editable));
            assert_eq!(rows[0].serial, Some(43));
            assert_eq!(rows[1].serial, Some(44));
            assert_eq!(
                game.creature_health_target(SLOTS).unwrap(),
                (skeleton + 0x190, true)
            );
            assert_eq!(
                game.creature_health_target(SLOTS + 4).unwrap(),
                (bear + 0xe4, false)
            );
            for row in &rows {
                let (before, after) = game.zero_creature_health(row.entry).unwrap();
                assert_eq!(before, row.hp);
                assert_eq!(after, 0.0);
                assert_eq!(game.scan_creatures().unwrap().0.len(), 1);
                game.restore_creature_health(row.entry, before).unwrap();
            }
        }
        assert_eq!(original, mem.snapshot());
        mem.write(0xa200_0004, &(bear + 16).to_le_bytes()).unwrap();
        assert!(current_game(&mut mem)
            .creature_health_target(SLOTS + 4)
            .is_err());
    }

    #[test]
    fn invalid_or_unavailable_coordinates_do_not_invent_a_map_cell() {
        let object = 0x9000_0000;
        for (x, y) in [
            (0.0f32, 0.0f32),
            (0.0, -2.98),
            (1.0, 20.0),
            (960.0, 20.0),
            (48.0, 480.0),
            (f32::NAN, 96.0),
            (50.0, f32::INFINITY),
        ] {
            let mut mem = sample(0xe9053c, &[(object + 0x568, 0xc93674)]);
            mem.map(object + 0x428, x.to_le_bytes().to_vec());
            mem.map(object + 0x42c, y.to_le_bytes().to_vec());
            let game = current_game(&mut mem);
            assert!(game
                .creature_position(object, object + 0x568, (20, 10, 48))
                .is_none());
        }
        let mut mem = sample(0xe9053c, &[(object + 0x568, 0xc93674)]);
        mem.map(object + 0x428, 96.0f32.to_le_bytes().to_vec());
        mem.map(object + 0x42c, 48.0f32.to_le_bytes().to_vec());
        let (rows, count) = current_game(&mut mem).scan_creatures().unwrap();
        assert_eq!(
            (rows.len(), count, rows[0].position, rows[0].hp),
            (1, 0, None, None)
        );
    }

    #[test]
    fn creature_token_changes_when_any_runtime_identity_changes() {
        let row = CreatureRow {
            entry: 0x12000,
            object: 0x23000,
            vtable_rva: 0xBE0270,
            id: "zombie",
            name: "僵尸",
            category: "monster",
            hp: Some(10.0),
            secure: true,
            position: None,
            serial: None,
            editable: true,
        };
        let token = creature_token(&row);
        assert!(token.contains("00012000:00023000:00be0270:zombie"));
        let mut changed = row.clone();
        changed.serial = Some(33);
        assert_ne!(token, creature_token(&changed));
        changed = row.clone();
        changed.object += 4;
        assert_ne!(token, creature_token(&changed));
        changed = row.clone();
        changed.entry += 4;
        assert_ne!(token, creature_token(&changed));
        changed = row;
        changed.vtable_rva += 4;
        assert_ne!(token, creature_token(&changed));
    }
}

impl<'a, M: MemorySource> Game<'a, M> {
    // 与 app 的 Steam 地图校验保持一致。坐标不可用不影响名单和未知类型统计。
    fn health_layout_for_class(&self, id: &str, rva: u32) -> (i32, i32, bool) {
        if self.reads.steam.is_none() {
            return creature_health_layout(rva);
        }
        match id {
            // MobGameObject::IEnemyBase 在 +0x128，CreatureGameObject::HasHealth 在 +0xe4。
            "medved" | "ent" | "level_boss_orc" | "troll" => (-0x128, 0xe4, false),
            _ => (-0x568, 0x190, true),
        }
    }

    /// Resolve the co-op and lava room creatures only. They share AI and display
    /// classes with ordinary monsters. The primary GameObject ID used by the
    /// Python roster must agree with the family and the same registered actor.
    /// Never change the class used for health editing or the general roster.
    pub fn room_spawn_identity(&self, row: &CreatureRow) -> Option<&'static str> {
        if self.reads.steam != Some(ctw_memory::STEAM_27594712)
            || !row.secure
            || row.category != "monster"
            || !valid_runtime_pointer(row.object as i32)
        {
            return None;
        }
        let expected = match row.id {
            "golem" => "primal_lava_golem",
            "vampire_guard" => "dead_lord",
            "zombie" => "zombie_solder",
            _ => return None,
        };
        self.registered_species(row, expected)
    }

    /// A shared AI family alone is not a species. Reuse the room verifier
    /// and require the exact primary ID of a known surface animal.
    pub fn ground_animal_identity(&self, row: &CreatureRow) -> Option<&'static str> {
        if self.reads.steam != Some(ctw_memory::STEAM_27594712)
            || row.category != "other"
            || !row.secure
            || !valid_runtime_pointer(row.object as i32)
            || !matches!(row.id, "sheep" | "chicken" | "yak")
        {
            return None;
        }
        self.registered_species(row, row.id)
    }

    fn registered_species(
        &self,
        row: &CreatureRow,
        expected: &'static str,
    ) -> Option<&'static str> {
        let id = self.active_primary_id(row)?;
        id.eq_ignore_ascii_case(expected).then_some(expected)
    }

    /// Read the exact ID only if the same registered actor still owns the entry.
    pub fn active_primary_id(&self, row: &CreatureRow) -> Option<String> {
        if self.reads.steam != Some(ctw_memory::STEAM_27594712)
            || !matches!(row.category, "monster" | "other")
            || !valid_runtime_pointer(row.object as i32)
        {
            return None;
        }
        let serial = row.serial?;
        let component = row
            .object
            .checked_add(if row.secure { 0x568 } else { 0x128 })?;
        let valid = || {
            self.peek_i32(row.entry).map(|v| v as u32) == Some(component)
                && self.peek_i32(component).map(|v| v as u32)
                    == self.base.checked_add(row.vtable_rva)
                && self.creature_serial(row.object, row.secure) == Some(serial)
        };
        if !valid() {
            return None;
        }
        let id = self.read_native_string_object(
            row.object
                .checked_add(if row.secure { 0x5c } else { 0x10 })?,
            32,
        );
        (!id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') && valid())
            .then(|| id.to_ascii_lowercase())
    }

    fn creature_serial(&self, object: u32, secure: bool) -> Option<u32> {
        if self.reads.steam != Some(ctw_memory::STEAM_27594712) {
            return None;
        }
        let go = if secure { object + 0x4c } else { object };
        let world = self.peek_i32(self.base.checked_add(self.reads.world)?)?;
        let transform = self.peek_i32(go + 0x28)?;
        if !valid_runtime_pointer(world)
            || self.peek_i32(go + 0x6c)? != world
            || !valid_runtime_pointer(transform)
            || self.peek_i32(transform as u32 + 4)? as u32 != go
        {
            return None;
        }
        let serial = self.peek_i32(transform as u32 + 0x7c)? as u32;
        (serial != 0 && serial != u32::MAX).then_some(serial)
    }

    fn verified_max_health(&self, object: u32, secure: bool) -> Option<f32> {
        if secure {
            self.read_secure_float(object + 0x1c0, 0.0, 1.0e7, 0.05)
        } else {
            self.peek_f32(object + 0xe8)
                .filter(|hp| (0.0..=1.0e7).contains(hp))
        }
        .filter(|hp| *hp > 0.0)
    }

    fn creature_grid(&self) -> Option<(i32, i32, i32)> {
        if self.reads.steam != Some(ctw_memory::STEAM_27594712) {
            return None;
        }
        let world = self.peek_i32(self.base.checked_add(self.reads.world)?)?;
        let game = self.peek_i32(self.base.checked_add(self.reads.game)?)?;
        if !valid_runtime_pointer(world)
            || !valid_runtime_pointer(game)
            || self.peek_i32(game as u32 + 0x30)? != world
        {
            return None;
        }
        let world = world as u32;
        let blocks = self.peek_i32(world + self.reads.blocks)?;
        let width = self.peek_i32(world + self.reads.size)?;
        let height = self.peek_i32(world + self.reads.size + 4)?;
        let cell = self.peek_i32(world + 0x488)?;
        if !valid_runtime_pointer(blocks)
            || !(1..=1000).contains(&width)
            || !(1..=1000).contains(&height)
            || !(1..=1024).contains(&cell)
        {
            return None;
        }
        (blocks as u32).checked_add((width * height * 32) as u32)?;
        Some((width, height, cell))
    }

    fn creature_position(
        &self,
        object: u32,
        component: u32,
        (width, height, cell): (i32, i32, i32),
    ) -> Option<CreaturePosition> {
        let offset = match component.checked_sub(object)? {
            0x568 => 0x428, // Battle::IEnemyBase, AI::m_position
            0x128 => 0x38,  // MobGameObject::IEnemyBase, GameObject::bounds.m_pos
            _ => return None,
        };
        let x = self.peek_f32(object + offset)?;
        let y = self.peek_f32(object + offset + 4)?;
        // 管理器可能暂留 (0, 0)、(0, -2.98) 等待命或回收坐标。
        if !(x > 1.0 && y > 1.0 && x < (width * cell) as f32 && y < (height * cell) as f32) {
            return None;
        }
        Some(CreaturePosition {
            x,
            y,
            col: x as i32 / cell,
            row: y as i32 / cell,
        })
    }

    /// 扫描生物管理器，返回当前活动生物（只读）。
    ///
    /// 未知 vtable 的条目被跳过并计数；内部控制器直接丢弃。
    pub fn scan_creatures(&mut self) -> Result<(Vec<CreatureRow>, u32), String> {
        self.scan_creatures_with_diagnostics()
            .map(|(rows, missing)| (rows, missing.values().sum()))
    }

    fn creature_entries(&self) -> Result<(u32, u32), String> {
        let base = self.base;
        let manager = self
            .peek_i32(
                base.checked_add(self.reads.enemies)
                    .ok_or("生物管理器地址无效")?,
            )
            .filter(|p| valid_runtime_pointer(*p))
            .ok_or("生物管理器尚未加载")? as u32;
        let begin = self
            .peek_i32(manager + creature_offsets::ENEMY_BEGIN_OFF)
            .ok_or("生物管理器数组起点不可读")? as u32;
        let end = self
            .peek_i32(manager + creature_offsets::ENEMY_END_OFF)
            .ok_or("生物管理器数组终点不可读")? as u32;
        if begin == 0 && end == 0 {
            return Ok((0, 0));
        }
        if !valid_runtime_pointer(begin as i32)
            || !valid_runtime_pointer(end as i32)
            || end < begin
            || (begin | end) & 3 != 0
        {
            return Err("生物管理器数组边界无效".to_string());
        }
        let count = (end - begin) / 4;
        if count > creature_offsets::ENEMY_MAX_ENTRIES {
            return Err(format!("生物数量异常：{count}"));
        }
        Ok((begin, count))
    }

    /// Return only catalog actors in the same supported world. Keep these
    /// separate from the list handled by creature_health_target.
    pub fn catalog_mobs(&self, known: impl Fn(&str) -> bool) -> Result<Vec<CatalogMob>, String> {
        if self.reads.steam != Some(ctw_memory::STEAM_27594712) {
            return Ok(Vec::new());
        }
        let (begin, count) = self.creature_entries()?;
        let Some(grid) = self.creature_grid() else {
            return Ok(Vec::new());
        };
        let mut result = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for i in 0..count {
            let slot = begin + i * 4;
            let Some(component) = self
                .peek_i32(slot)
                .filter(|p| valid_runtime_pointer(*p))
                .map(|p| p as u32)
            else {
                continue;
            };
            if !seen.insert(component)
                || self.peek_i32(component).map(|p| p as u32)
                    != self.base.checked_add(CURRENT_BASE_MOB)
            {
                continue;
            }
            if let Some(mob) = self.read_catalog_mob(slot, component, grid, &known) {
                result.push(mob);
            }
        }
        Ok(result)
    }

    fn read_catalog_mob(
        &self,
        slot: u32,
        component: u32,
        grid: (i32, i32, i32),
        known: &impl Fn(&str) -> bool,
    ) -> Option<CatalogMob> {
        // Reuse the two actor layouts already supported by this reader.
        // The transform's owner and world identify the layout independently
        // of the name. Never infer an ID from HP or the shared class.
        let mut owners = [false, true].into_iter().filter_map(|secure| {
            let object = component.checked_sub(if secure { 0x568 } else { 0x128 })?;
            if !valid_runtime_pointer(object as i32) {
                return None;
            }
            let serial = self.creature_serial(object, secure)?;
            Some((object, secure, serial))
        });
        let (object, secure, serial) = owners.next()?;
        if owners.next().is_some() {
            return None;
        }
        let valid = || {
            self.peek_i32(slot).map(|v| v as u32) == Some(component)
                && self.peek_i32(component).map(|v| v as u32)
                    == self.base.checked_add(CURRENT_BASE_MOB)
                && self.creature_serial(object, secure) == Some(serial)
        };
        let position = self.creature_position(object, component, grid)?;
        let hp = if secure {
            self.read_secure_float(object + 0x190, 0., 1e7, 0.05)?
        } else {
            self.peek_f32(object + 0xe4)?
        };
        let maximum = self.verified_max_health(object, secure)?;
        if !hp.is_finite() || hp <= 0. || hp > maximum + 0.05 {
            return None;
        }
        // Python's _read_runtime_creature_definition uses the saved name
        // on BaseMob as well as the primary GameObject name. Never replace
        // a conflicting exact variant by the common AI family.
        let primary = object.checked_add(if secure { 0x5c } else { 0x10 })?;
        let mut found = None;
        for field in [
            Some(primary),
            component.checked_add(0x2fc),
            secure.then(|| object + 0x15c),
            secure.then(|| object + 0x384),
        ]
        .into_iter()
        .flatten()
        {
            let name = self
                .read_native_string_object(field, 32)
                .to_ascii_lowercase();
            if name.is_empty()
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                || !known(&name)
            {
                continue;
            }
            if found.as_ref().is_some_and(|old| old != &name) {
                return None;
            }
            found = Some(name);
        }
        let id = found?;
        valid().then_some(CatalogMob {
            object,
            component,
            serial,
            position,
            hp,
            id,
        })
    }

    pub fn scan_creatures_with_diagnostics(
        &self,
    ) -> Result<(Vec<CreatureRow>, std::collections::BTreeMap<u32, u32>), String> {
        let base = self.base;
        let (begin, count) = self.creature_entries()?;
        if count == 0 {
            return Ok((Vec::new(), Default::default()));
        }
        let pet_vtable = base.wrapping_add(self.reads.pet_component);
        let grid = self.creature_grid();
        let mut rows: Vec<CreatureRow> = Vec::new();
        let mut seen: std::collections::HashSet<u32> = std::collections::HashSet::new();
        let mut unknown = std::collections::BTreeMap::new();
        for index in 0..count {
            let entry = begin + index * 4;
            let obj = self.peek_i32(entry).ok_or("生物管理器数组读取不完整")? as u32;
            if !valid_runtime_pointer(obj as i32) || !seen.insert(obj) {
                continue;
            }
            let vtable = self.peek_i32(obj).unwrap_or(0) as u32;
            if vtable == 0 || vtable == pet_vtable {
                continue;
            }
            let rva = vtable.wrapping_sub(base);
            let Some((name, id, category)) = roster_class(rva, self.reads.steam) else {
                *unknown.entry(rva).or_insert(0) += 1;
                continue;
            };
            if !matches!(category, "monster" | "other") {
                continue;
            }
            let (base_delta, hp_off, secure) = self.health_layout_for_class(id, rva);
            let object = (obj as i32).wrapping_add(base_delta) as u32;
            if !valid_runtime_pointer(object as i32) {
                continue;
            }
            let hp_addr = (object as i32).wrapping_add(hp_off) as u32;
            let current = self.reads.steam == Some(ctw_memory::STEAM_27594712);
            let hp = if self.reads.steam.is_some() && !secure && !current {
                // 未核对的旧 Steam 布局不得使用对象首地址作为生命值。
                None
            } else if secure {
                self.read_secure_float(hp_addr, -1.0, 1.0e7, 0.05)
            } else {
                self.peek_bytes(hp_addr, 4)
                    .map(|bytes| f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
                    .filter(|value| value.is_finite())
            };
            // 仅移除已确认死亡的条目，不把读不到生命的生物当作死亡。
            if self.reads.steam == Some(ctw_memory::STEAM_27594712)
                && hp.is_some_and(|value| value <= 0.0)
            {
                continue;
            }
            let position = grid.and_then(|dims| self.creature_position(object, obj, dims));
            let serial = self.creature_serial(object, secure);
            let editable = hp.is_some_and(|v| v > 0.0 && v <= 1.0e7)
                && (!current
                    || (serial.is_some()
                        && position.is_some()
                        && self.verified_max_health(object, secure).is_some()));
            rows.push(CreatureRow {
                entry,
                object,
                vtable_rva: rva,
                id,
                name,
                category,
                hp,
                secure,
                position,
                serial,
                editable,
            });
        }
        Ok((rows, unknown))
    }

    pub fn creature_health_target(&self, entry: u32) -> Result<(u32, bool), String> {
        let base = self.base;
        let obj = self.peek_i32(entry).unwrap_or(0) as u32;
        if !(0x10000..0xFFF0_0000).contains(&obj) {
            return Err("条目指针无效".to_string());
        }
        let vtable = self.peek_i32(obj).unwrap_or(0) as u32;
        let pet_vtable = base.wrapping_add(self.reads.pet_component);
        if vtable == 0 || vtable == pet_vtable {
            return Err("对象已变化（vtable 不符）".to_string());
        }
        let rva = vtable.wrapping_sub(base);
        let Some((_, id, category)) = roster_class(rva, self.reads.steam) else {
            return Err("未知生物类型".to_string());
        };
        if category != "monster" && category != "other" {
            return Err(format!("类别 {category} 不允许归零"));
        }
        let (base_delta, hp_off, secure) = self.health_layout_for_class(id, rva);
        let object = (obj as i32).wrapping_add(base_delta) as u32;
        let hp_addr = (object as i32).wrapping_add(hp_off) as u32;
        if !valid_runtime_pointer(object as i32) || !valid_runtime_pointer(hp_addr as i32) {
            return Err("生物对象指针无效".into());
        }
        if self.reads.steam == Some(ctw_memory::STEAM_27594712) {
            let position = self
                .creature_grid()
                .and_then(|grid| self.creature_position(object, obj, grid));
            if position.is_none()
                || self.creature_serial(object, secure).is_none()
                || self.verified_max_health(object, secure).is_none()
            {
                return Err("此生物未在当前地图登记有效位置或生命上限，请刷新列表".into());
            }
            let hp = if secure {
                self.read_secure_float(hp_addr, 0.0, 1.0e7, 0.05)
            } else {
                self.peek_f32(hp_addr)
            };
            if !hp.is_some_and(|v| (0.0..=1.0e7).contains(&v)) {
                return Err("生物生命值不可确认".into());
            }
        } else if !secure && self.reads.steam.is_some() {
            return Err("此版本未确认该类生物的生命位置".into());
        }
        Ok((hp_addr, secure))
    }

    /// 把指定条目的生命写为 0，返回 (写入前, 写入后)。
    ///
    /// 写前核对当前构建的 vtable 与类别，写后读回；不一致就回滚并返回错误。
    pub fn zero_creature_health(&mut self, entry: u32) -> Result<(Option<f32>, f32), String> {
        let (hp_addr, secure) = self.creature_health_target(entry)?;
        if secure {
            let before = self.read_secure_float(hp_addr, -1.0, 1.0e7, 0.05);
            if self.write_secure_float(hp_addr, 0.0).is_none() {
                return Err("写入失败".to_string());
            }
            match self.read_secure_float(hp_addr, -1.0, 1.0e7, 0.05) {
                Some(after) if after == 0.0 => Ok((before, after)),
                _ => {
                    if let Some(value) = before {
                        let _ = self.write_secure_float(hp_addr, value);
                    }
                    Err("读回不一致，已回滚".to_string())
                }
            }
        } else {
            let before = self
                .peek_bytes(hp_addr, 4)
                .map(|bytes| f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]));
            if self.poke_bytes(hp_addr, &0.0f32.to_le_bytes()).is_err() {
                return Err("写入失败".to_string());
            }
            let after = self
                .peek_bytes(hp_addr, 4)
                .map(|bytes| f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]));
            match after {
                Some(value) if value == 0.0 => Ok((before, value)),
                _ => {
                    if let Some(bytes) = before.map(|value| value.to_le_bytes()) {
                        let _ = self.poke_bytes(hp_addr, &bytes);
                    }
                    Err("读回不一致，已回滚".to_string())
                }
            }
        }
    }

    /// 将一次已成功写入的生命值恢复到写入前的数值。
    pub fn restore_creature_health(
        &mut self,
        entry: u32,
        before: Option<f32>,
    ) -> Result<(), String> {
        let value = before.ok_or_else(|| "原生命值不可读，无法回滚".to_string())?;
        let (hp_addr, secure) = self.creature_health_target(entry)?;
        if secure {
            if self.write_secure_float(hp_addr, value).is_none()
                || self.read_secure_float(hp_addr, -1.0, 1.0e7, 0.05) != Some(value)
            {
                return Err("生命值回滚读回不一致".to_string());
            }
        } else {
            let bytes = value.to_le_bytes();
            if self.poke_bytes(hp_addr, &bytes).is_err()
                || self.peek_bytes(hp_addr, 4).as_deref() != Some(bytes.as_slice())
            {
                return Err("生命值回滚读回不一致".to_string());
            }
        }
        Ok(())
    }
}
