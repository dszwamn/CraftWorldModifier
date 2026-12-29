//! Operation rules for the single-player catalog. The 57 IDs are the
//! existing Python catalog. A live action additionally needs the matching
//! game definition, current session and the relevant instance checks.
use serde_json::Value;

pub(crate) use ctw_structure::object_plan::catalog::rule;

pub(crate) fn known(id: &str) -> bool {
    rule(id).is_some()
        && crate::SPECIAL_ENTITY_DEFINITIONS
            .iter()
            .any(|r| r.0 == id && r.3)
}
pub(crate) fn copyable(id: &str) -> bool {
    known(id) && rule(id).is_some_and(|r| !r.single_only)
}
pub(crate) fn removable(id: &str) -> bool {
    known(id) && rule(id).is_some_and(|r| !r.protected)
}
pub(crate) fn protected_reason(id: &str, rows: &[Value]) -> Option<&'static str> {
    match id {
        "home" if rows.iter().any(|r| r["id"] == "home") => {
            Some("本局已有主仓库，可定位或改用附加仓库。")
        }
        "portal"
            if rows.iter().any(|r| {
                matches!(
                    r["id"].as_str(),
                    Some("portal" | "primal_portal" | "tf_level_portal")
                )
            }) =>
        {
            Some("本局已有世界传送门。可点坐标定位，在地图画布上单独核对能否删除。")
        }
        _ => None,
    }
}

/// These items may only be selected for a single, explicitly confirmed map
/// removal. They are never added to the generic placement or bulk catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MapTarget {
    HeroStatue,
    LevelPortal,
}

pub(crate) fn map_target(id: &str) -> Option<MapTarget> {
    if matches!(id, "portal" | "primal_portal") {
        Some(MapTarget::LevelPortal)
    } else if super::recruitment::is_statue(id.strip_suffix("_broken").unwrap_or(id)) {
        Some(MapTarget::HeroStatue)
    } else {
        None
    }
}

impl MapTarget {
    pub(crate) fn class(self) -> u32 {
        match self {
            Self::HeroStatue => 0xc648a0, // Steam 27594712 ItemEntity
            Self::LevelPortal => crate::portal_activation::current::LEVEL_PORTAL_CLASS,
        }
    }
    pub(crate) fn warning(self) -> &'static str {
        match self {
            Self::HeroStatue => "移除雕像可能影响关联英雄的复活或招募。工具不会另外删除英雄。",
            Self::LevelPortal => {
                "移除关卡传送门可能影响通关和已装部件。重新读档时游戏也可能重建它。建议先备份存档。"
            }
        }
    }
}

pub(crate) fn map_removable(id: &str) -> bool {
    map_target(id).is_some() || removable(id)
}

pub(crate) fn removal_allowed(id: &str, row: &Value) -> bool {
    row["registered"] == true
        && row["item_id"] == id
        && row["id"] == id
        && if map_target(id).is_some() {
            row["map_single"] == true && row["map_removable"] == true
        } else {
            removable(id) && row["removable"] == true
        }
}
