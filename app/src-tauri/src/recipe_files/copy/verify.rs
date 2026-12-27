//! Reopen a published recipe folder without trusting paths from its manifest.
//! Rebuild from the current catalog. The only path chosen outside Rust is
//! the folder confirmed in the system dialog, never a path from the webview.
use super::{local_data, plain, reply, Preview, Result, MAX_PROJECT};
use crate::copy_output::{check_tree, read_limited};
use serde_json::{json, Value};
use std::path::Path;

const MANIFEST: &str = "recipe-project.json";

pub(super) fn check(root: &Path, folder: &Path, revision: &str) -> Result<Value> {
    plain(folder, true)?;
    let path = Path::new(MANIFEST);
    let raw = read_limited(folder, path, MAX_PROJECT)?;
    let text = std::str::from_utf8(&raw).map_err(|_| "配方清单不是有效的 UTF-8 文件")?;
    let preview = Preview::import(root, text)?;
    if preview.doc.revision != revision {
        return Err("所选目录和当前预览不是同一份配方清单".into());
    }
    check_tree(
        folder,
        MANIFEST,
        preview.sources.iter().map(|s| &s.relative),
    )?;
    let mut total = 0usize;
    for source in &preview.sources {
        let actual = read_limited(
            folder,
            &source.relative,
            source.updated.len().max(source.original.len()),
        )?;
        if actual == source.original {
            return Err(format!(
                "仍是未编辑的原文件 · {}",
                source.relative.display()
            ));
        }
        if actual != source.updated {
            return Err(format!(
                "文件内容与预览不符 · {}",
                source.relative.display()
            ));
        }
        total += actual.len();
    }
    preview.recheck(root)?;
    check_tree(
        folder,
        MANIFEST,
        preview.sources.iter().map(|s| &s.relative),
    )?;
    if read_limited(folder, path, MAX_PROJECT)? != raw {
        return Err("核对期间配方清单发生变化".into());
    }
    let project = &preview.doc.project;
    Ok(json!({
        "ok":true, "read_only":true, "revision":revision, "verified_rollback":true,
        "verified_files":preview.sources.len(), "verified_bytes":total,
        "changed_recipes":project.changes.len(), "changed_cells":project.changed_cells,
        "unchanged":project.files.iter().map(|f| f.total-f.edited).sum::<usize>(),
    }))
}

#[cfg(windows)]
fn review(owner: usize, revision: &str) -> Result<Value> {
    let Some(folder) = crate::copy_output::pick(
        owner,
        "recipe_copies",
        "选择包含 recipe-project.json 的配方副本目录",
    )?
    else {
        return Ok(json!({"ok":false, "read_only":true, "cancelled":true}));
    };
    let _lock = crate::recipe_files::SYNC
        .lock()
        .map_err(|_| "配方保存锁异常")?;
    let root = local_data::file_root().ok_or("找不到游戏目录")?;
    let result = check(&root, &folder, revision)?;
    if local_data::file_root().as_ref() != Some(&root) {
        return Err("配方来源发生变化，请重新核对".into());
    }
    Ok(result)
}

#[tauri::command]
pub(crate) async fn verify_recipe_copy(window: tauri::Window, revision: String) -> Value {
    #[cfg(windows)]
    {
        let owner = match window.hwnd() {
            Ok(handle) => handle.0 as usize,
            Err(e) => return reply(Err(e.to_string())),
        };
        let result = tauri::async_runtime::spawn_blocking(move || review(owner, &revision)).await;
        reply(result.unwrap_or_else(|e| Err(e.to_string())))
    }
    #[cfg(not(windows))]
    {
        let _ = (window, revision);
        reply(Err("此平台尚不支持目录选择".into()))
    }
}
