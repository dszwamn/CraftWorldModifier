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
            Some("本局已有主传送门，请定位现有传送门。")
        }
        _ => None,
    }
}
