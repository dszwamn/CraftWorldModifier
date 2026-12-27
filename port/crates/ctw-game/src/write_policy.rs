//! 由 `docs/rust-port/tools/generate_write_policy.py` 生成，请勿手改。
//!
//! 内容来自 Python 的 `_WRITE_SAFETY_POLICY`：每个写入入口的安全等级与理由。
//! 界面用它解释「为什么这个操作不能用」，而不是笼统地藏掉按钮。

/// 安全等级。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SafetyLevel {
    Verified,
    UserTested,
    Experimental,
    Disabled,
}

impl SafetyLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            SafetyLevel::Verified => "已验证且可安全写入",
            SafetyLevel::UserTested => "保留可用（用户已测试）",
            SafetyLevel::Experimental => "实验性：未完成完整验收",
            SafetyLevel::Disabled => "明确禁用",
        }
    }

    /// 排序用的稳定键（原实现按 state 字符串排序）。
    pub fn sort_key(self) -> &'static str {
        self.as_str()
    }
}

/// 一条写入入口的安全说明。
pub struct WritePolicy {
    pub endpoint: &'static str,
    pub feature: &'static str,
    pub level: SafetyLevel,
    pub reason: &'static str,
}

/// 100 条写入入口。
pub const WRITE_POLICY: [WritePolicy; 100] = [
    WritePolicy {
        endpoint: "activate_structure_portal",
        feature: "结构传送门原生激活",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "add_portal_time",
        feature: "传送门倒计时写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "apply_dwarf_equipment_preset",
        feature: "全体装备预设",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "apply_dwarf_training_preset",
        feature: "矮人培养预设",
        level: SafetyLevel::Verified,
        reason: "仅写入已有个人技能与已实机验收的头盔槽；采用单对象快照、暂停事务、写后读回及批次失败回滚。",
    },
    WritePolicy {
        endpoint: "apply_item_quick_selection",
        feature: "常用物品待修改项写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "apply_item_quick_settings",
        feature: "常用物品批量写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "apply_skill_targets",
        feature: "技能等级快捷应用",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "cast_magic_collect",
        feature: "原生收集魔法调用",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "cast_magic_collect_full_map",
        feature: "无耗蓝全图收集",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "clear_pet_limit_override",
        feature: "恢复自动宠物上限",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "close_portal",
        feature: "传送门关闭",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "confirm_offline_save_edit",
        feature: "离线存档正式替换",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "delete_sand_temple_entity_native",
        feature: "沙漠神庙实体原生删除",
        level: SafetyLevel::Experimental,
        reason: "已确认 TempleEntity 定位和游戏原生销毁入口，但尚未完成贴图、碰撞、方块与重进存档的完整实机验收。",
    },
    WritePolicy {
        endpoint: "delete_special_entities_in_cells",
        feature: "选区特殊实体原生删除",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "delete_structure_cell_native",
        feature: "结构单格原生删除探针",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "delete_structure_complete",
        feature: "结构完整删除（贴图、方块与材质）",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "delete_structure_native",
        feature: "结构原生隐藏探针",
        level: SafetyLevel::Experimental,
        reason: "当前只验证了 UnderRoom 隐藏标志写入，尚未证明地图、碰撞、实体和存档对象会同步销毁；暂不允许从界面或旧脚本调用。",
    },
    WritePolicy {
        endpoint: "end_current_monster_portal_event",
        feature: "结束当前怪物传送门事件",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "force_pandora_event",
        feature: "潘多拉事件预设",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "full_sat",
        feature: "全体补饱食度",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "gold_apply_operation",
        feature: "金币即时操作",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "heal_all",
        feature: "全体回血",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "heal_all_pets",
        feature: "全体宠物恢复",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "mana_apply_max_operation",
        feature: "法力上限操作",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "mana_apply_operation",
        feature: "当前法力操作",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "map_apply_cells",
        feature: "地图区域写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "map_clear",
        feature: "地图全图清空",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "map_explore_all",
        feature: "全图标记已探索",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "map_fill",
        feature: "地图全图填充",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "map_replace",
        feature: "地图方块编辑",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "map_replace_front",
        feature: "地图外层方块编辑",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "map_set_explored",
        feature: "地图探索状态写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "map_set_water",
        feature: "地图水量写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "modify_item_qty",
        feature: "单个已有物品数量",
        level: SafetyLevel::Verified,
        reason: "已采用 Doctor、容器有效性校验、暂停、数量双副本一致性校验、快照、写后读回和失败回滚。",
    },
    WritePolicy {
        endpoint: "modify_shop_entry",
        feature: "商店条目运行时编辑",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "native_shop_purchase_one",
        feature: "哥布林商店单包原生购买",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "native_skill_upgrade",
        feature: "原生技能升级调用",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "pet_house",
        feature: "宠物按屋生成",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "pet_infinite",
        feature: "宠物无限生成",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "pet_spawn",
        feature: "宠物生成",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "redo_latest_operation",
        feature: "最近撤销恢复",
        level: SafetyLevel::Verified,
        reason: "仅恢复最近一项已成功撤销、且当前值仍匹配快照的操作。",
    },
    WritePolicy {
        endpoint: "redo_operation",
        feature: "已撤销操作恢复",
        level: SafetyLevel::Verified,
        reason: "仅在当前值仍等于撤销后的快照时恢复，避免覆盖游戏后续变化。",
    },
    WritePolicy {
        endpoint: "remove_pet",
        feature: "单只宠物原生死亡移除",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "restore_map_resource_visibility",
        feature: "恢复地图资源原始显示状态",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "restore_pandora_events",
        feature: "潘多拉事件配置恢复",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "restore_save_snapshot",
        feature: "离线存档快照恢复",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "save_dwarf",
        feature: "旧版矮人属性写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "save_dwarf_equipment",
        feature: "矮人已验证装备槽",
        level: SafetyLevel::Verified,
        reason: "仅允许已识别、已验证槽位的已有物品；写入后立即读回，并保留操作记录与撤销。",
    },
    WritePolicy {
        endpoint: "save_dwarf_fields",
        feature: "单矮人坐标、血量与饱食度",
        level: SafetyLevel::Verified,
        reason: "仅写入当前仍在列表中的单个矮人；暂停事务包含写前快照、立即读回、失败回滚以及可撤销记录。",
    },
    WritePolicy {
        endpoint: "save_dwarf_personal_skill_slots",
        feature: "矮人已验证个人技能",
        level: SafetyLevel::Verified,
        reason: "仅写入已读取的技能槽；保存前后都校验对象和数值，并保留操作记录与撤销。",
    },
    WritePolicy {
        endpoint: "save_dwarf_personal_skills",
        feature: "旧版个人技能写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "save_recipe_grid",
        feature: "运行时配方编辑",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "save_skills",
        feature: "全局技能等级写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "set_all_dwarf_backpack_capacity",
        feature: "全体矮人基础背包上限",
        level: SafetyLevel::Verified,
        reason: "逐个重新校验当前 Worker 对象后批量写入；任一对象失败则整批回滚。",
    },
    WritePolicy {
        endpoint: "set_all_item_quantities",
        feature: "批量设置物品数量",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "set_creature_health_batch",
        feature: "批量生物生命归零",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "set_ctw_enhancement",
        feature: "CTW 辅助倍率与规则",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "set_ctw_resource_floor",
        feature: "资源与金币保底",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "set_dwarf_backpack_capacity",
        feature: "单矮人基础背包上限",
        level: SafetyLevel::Verified,
        reason: "仅写入已验证 Worker 的基础容量字段；要求不小于当前背包数量，暂停事务立即读回。",
    },
    WritePolicy {
        endpoint: "set_dwarf_name",
        feature: "本地显示名",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "set_dwarf_population_cap",
        feature: "矮人上限（本局锁定）",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "set_game_speed",
        feature: "全局速度写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "set_game_time",
        feature: "游戏时间写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "set_gold_economy_rule",
        feature: "金币低频经济规则",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "set_magic_portal_duration_multiplier",
        feature: "魔法传送门持续时间倍率",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "set_magic_value",
        feature: "魔法参数运行时编辑",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "set_mana_max_lock",
        feature: "法力上限锁定",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "set_mana_reserve_rule",
        feature: "法力低频保留规则",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "set_map_write_enabled",
        feature: "地图写入开关",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "set_pandora_spawn_timer",
        feature: "潘多拉倒计时写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "set_pet_health",
        feature: "单只宠物生命值写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "set_pet_limit_override",
        feature: "宠物上限本局覆盖",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "set_portal_timer",
        feature: "传送门倒计时写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "set_tech_node_state",
        feature: "科技树节点状态写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "set_timer_lock",
        feature: "世界事件倒计时锁定",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "spawn_monster_portal",
        feature: "怪物传送门生成",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "spawn_native_dwarf",
        feature: "原生矮人生成",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "spawn_special_entities",
        feature: "复制特殊实体原生生成",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "spawn_special_entity",
        feature: "特殊实体原生生成",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "spawn_special_entity_batch",
        feature: "特殊实体原生批量生成",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "sync_recipe_grid_to_local",
        feature: "本地配方同步写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "toggle_gold_lock",
        feature: "金币锁定",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "toggle_lock",
        feature: "通用锁定",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "toggle_mana_lock",
        feature: "法力锁定",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "toggle_other_feature",
        feature: "其它功能开关",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "toggle_portal_lock",
        feature: "传送门锁定",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "toggle_xp_lock",
        feature: "经验锁定",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "undo_latest_operation",
        feature: "最近操作撤销",
        level: SafetyLevel::Verified,
        reason: "仅撤销最近一项带有完整快照和读回记录的已验证操作。",
    },
    WritePolicy {
        endpoint: "undo_operation",
        feature: "已验证操作撤销",
        level: SafetyLevel::Verified,
        reason: "仅撤销带有完整快照和读回记录的已验证操作。",
    },
    WritePolicy {
        endpoint: "unlock_all_technology",
        feature: "完成全部科技并解锁关联配方",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "unlock_map_resources",
        feature: "解锁地图限制资源显示",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "unlock_recipe",
        feature: "配方直接解锁",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "unlock_selected_resources",
        feature: "选择性显示隐藏资源",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "write_gold",
        feature: "金币写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "write_mana",
        feature: "当前法力写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "write_mana_max",
        feature: "法力上限写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "write_timer",
        feature: "倒计时写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "write_xp",
        feature: "经验写入",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "xp_apply_progress",
        feature: "等级与经验进度操作",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
    WritePolicy {
        endpoint: "xp_to_next",
        feature: "经验设置为下一级",
        level: SafetyLevel::UserTested,
        reason: "保留用户已测试的入口；执行时仍由各功能自身进行连接、对象、范围或确认校验。",
    },
];

/// 按原实现的顺序（state 字符串升序、feature、endpoint）排好的索引。
pub fn sorted_rows() -> Vec<&'static WritePolicy> {
    let mut rows: Vec<&WritePolicy> = WRITE_POLICY.iter().collect();
    rows.sort_by(|left, right| {
        left.level
            .sort_key()
            .cmp(right.level.sort_key())
            .then_with(|| left.feature.cmp(right.feature))
            .then_with(|| left.endpoint.cmp(right.endpoint))
    });
    rows
}
