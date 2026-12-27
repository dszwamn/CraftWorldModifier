//! Offline contract for the live nine-cell recipe save.
//!
//! The live command is kept outside this module, but its request must obey the
//! same compare-before-commit rules when it is exercised without a game
//! process.  This model makes those rules testable without touching a process
//! or a save file.

use super::{valid_id, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RecipeGridState {
    pub(super) id: String,
    pub(super) revision: String,
    pub(super) pid: u32,
    pub(super) world_session: Option<String>,
    pub(super) grid: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RecipeGridSaveRequest {
    pub(super) id: String,
    pub(super) grid: Vec<String>,
    pub(super) expected_revision: Option<String>,
    pub(super) expected_pid: Option<u32>,
    pub(super) expected_world_session: Option<String>,
}

fn normalize_grid(grid: &[String]) -> Result<Vec<String>> {
    if grid.len() != 9 {
        return Err("配方必须包含完整的 3×3 九宫格".into());
    }
    let mut normalized = Vec::with_capacity(9);
    for cell in grid {
        let value = cell.trim().to_ascii_lowercase();
        if !value.is_empty() && !valid_id(&value) {
            return Err("九宫格包含无效的材料 ID".into());
        }
        normalized.push(value);
    }
    Ok(normalized)
}

fn revision_for(state: &RecipeGridState, grid: &[String]) -> String {
    let mut input = format!(
        "{}\n{}\n{}\n",
        state.pid,
        state.world_session.as_deref().unwrap_or_default(),
        state.id.trim().to_ascii_lowercase()
    );
    for cell in grid {
        input.push_str(cell);
        input.push('\n');
    }
    super::super::save_snapshots::digest(input.as_bytes())
}

/// Validate a live-save request before any state is committed.
///
/// Every check happens before cloning or changing the returned state.  An
/// omitted expected value keeps the same compatibility as the command API,
/// while a supplied value must match the current process, world and recipe
/// snapshot exactly.
pub(super) fn save_recipe_grid_offline(
    current: &RecipeGridState,
    request: &RecipeGridSaveRequest,
) -> Result<RecipeGridState> {
    if current.grid.len() != 9 {
        return Err("当前配方九宫格版本无效".into());
    }
    if !current.id.trim().eq_ignore_ascii_case(request.id.trim()) {
        return Err("配方身份已变化，请重新读取九宫格".into());
    }
    if request
        .expected_revision
        .as_deref()
        .is_some_and(|expected| expected != current.revision)
    {
        return Err("配方九宫格已变化，请重新读取九宫格".into());
    }
    if request
        .expected_pid
        .is_some_and(|expected| expected != current.pid)
    {
        return Err("游戏进程已变化，请重新读取九宫格".into());
    }
    if request.expected_world_session != current.world_session
        && request.expected_world_session.is_some()
    {
        return Err("当前世界已变化，请重新读取九宫格".into());
    }
    let grid = normalize_grid(&request.grid)?;
    if grid == current.grid {
        return Ok(current.clone());
    }
    let mut after = current.clone();
    after.grid = grid;
    after.revision = revision_for(&after, &after.grid);
    Ok(after)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn current() -> RecipeGridState {
        RecipeGridState {
            id: "ladder".into(),
            revision: "recipe-v1".into(),
            pid: 42,
            world_session: Some("world-a".into()),
            grid: vec!["wood".into(), String::new(), "stone".into()]
                .into_iter()
                .chain(std::iter::repeat_n(String::new(), 6))
                .collect(),
        }
    }

    fn request(base: &RecipeGridState) -> RecipeGridSaveRequest {
        RecipeGridSaveRequest {
            id: base.id.clone(),
            grid: vec![
                " WOOD ".into(),
                String::new(),
                "stone".into(),
                String::new(),
                "iron".into(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
            ],
            expected_revision: Some(base.revision.clone()),
            expected_pid: Some(base.pid),
            expected_world_session: base.world_session.clone(),
        }
    }

    #[test]
    fn rejects_bad_grid_identity_version_or_session_without_commit() {
        let base = current();
        let cases = [
            {
                let mut value = request(&base);
                value.grid.pop();
                value
            },
            {
                let mut value = request(&base);
                value.id = "furnace".into();
                value
            },
            {
                let mut value = request(&base);
                value.expected_revision = Some("stale".into());
                value
            },
            {
                let mut value = request(&base);
                value.expected_pid = Some(99);
                value
            },
            {
                let mut value = request(&base);
                value.expected_world_session = Some("world-b".into());
                value
            },
            {
                let mut value = request(&base);
                value.grid[0] = "wood/invalid".into();
                value
            },
        ];
        for request in cases {
            assert!(save_recipe_grid_offline(&base, &request).is_err());
            assert_eq!(base.grid.len(), 9);
            assert_eq!(base.revision, "recipe-v1");
        }
    }

    #[test]
    fn successful_save_normalizes_and_readback_matches_the_committed_version() {
        let base = current();
        let after = save_recipe_grid_offline(&base, &request(&base)).unwrap();
        assert_eq!(after.grid[0], "wood");
        assert_eq!(after.grid[4], "iron");
        assert_eq!(after.grid.len(), 9);
        assert_ne!(after.revision, base.revision);

        let reread = save_recipe_grid_offline(
            &after,
            &RecipeGridSaveRequest {
                id: "LADDER".into(),
                grid: after.grid.clone(),
                expected_revision: Some(after.revision.clone()),
                expected_pid: Some(after.pid),
                expected_world_session: after.world_session.clone(),
            },
        )
        .unwrap();
        assert_eq!(reread.grid, after.grid);
        assert_eq!(reread.revision, after.revision);
        assert_eq!(base.grid[0], "wood");
        assert_eq!(base.grid[4], "");
    }

    #[test]
    fn unchanged_grid_keeps_the_original_revision_for_a_noop_save() {
        let base = current();
        let mut request = request(&base);
        request.grid = base.grid.clone();
        let after = save_recipe_grid_offline(&base, &request).unwrap();
        assert_eq!(after, base);
    }
}
