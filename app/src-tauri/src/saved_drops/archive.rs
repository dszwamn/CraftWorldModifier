//! A retained collection is self-contained. Rebuild it from the original
//! and compare all bytes even if a later slot has the same file name.
use super::*;
use crate::copy_output::{check_tree, read_limited, verified_file};
const DIR: &str = "collection_copies";
const MANIFEST: &str = "collection.json";
const MAX_DOC: usize = 8 * 1024 * 1024;
const MAX_FILE: usize = 64 * 1024 * 1024;

fn files(name: &str) -> Result<[PathBuf; 2]> {
    if !crate::is_save_file(name) || !name.to_ascii_lowercase().ends_with(".sav") || name.len() > 64
    {
        return Err("收集副本需要明确的世界文件名".into());
    }
    Ok([
        Path::new("original").join(name),
        Path::new("applied").join(name),
    ])
}
fn paths(folder: &Path, review: &Review) -> Result<Value> {
    let [original, applied] = files(&review.project.file)?;
    let mut result = review.reply();
    result["project_path"] = json!(folder.join(MANIFEST));
    result["original_path"] = json!(folder.join(original));
    result["save_path"] = json!(folder.join(applied));
    Ok(result)
}

pub(super) fn publish(
    roots: &[PathBuf],
    output: &Path,
    source: &Source,
    scope: Scope,
    revision: &str,
) -> Result<Value> {
    let raw = source.read(roots)?;
    let frame = Frame::read(&raw)?;
    let review = Review::build(source.file(), &raw, &frame, scope)?;
    if review.revision != revision {
        return Err("所选范围或来源与核对结果不同，请重新核对".into());
    }
    let manifest = serde_json::to_vec(&review.project).map_err(|e| e.to_string())?;
    if manifest.len() > MAX_DOC {
        return Err("收集清单过大，请缩小选择范围".into());
    }
    let mut excluded = roots.to_vec();
    excluded.extend(crate::save_backup_root());
    excluded.extend(crate::local_data::file_root());
    excluded.extend(crate::local_data::runtime_root());
    let [original, applied] = files(source.file())?;
    let tmp = copy_output::stage(&excluded, output, ".collect-")?;
    for sub in ["original", "applied"] {
        fs::create_dir(tmp.path().join(sub)).map_err(|e| e.to_string())?;
    }
    verified_file(&tmp.path().join(MANIFEST), &manifest)?;
    verified_file(&tmp.path().join(&original), &raw)?;
    verified_file(&tmp.path().join(&applied), &review.copy)?;
    check_tree(tmp.path(), MANIFEST, &[original, applied])?;
    if source.read(roots)? != raw {
        return Err("核对期间存档发生变化，未导出".into());
    }
    let folder = copy_output::finish(tmp, output, "collect")?;
    paths(&folder, &review)
}

pub(super) fn reopen(folder: &Path) -> Result<Value> {
    crate::save_snapshots::plain(folder, true)?;
    let bytes = read_limited(folder, Path::new(MANIFEST), MAX_DOC)?;
    let project: Project = serde_json::from_slice(&bytes).map_err(|_| "不是可复核的收集清单")?;
    if project.format != "ctw-ground-collection/1"
        || project.serials.is_empty()
        || project.serials.len() > drops::MAX_ROWS
    {
        return Err("收集清单版本或数量异常".into());
    }
    let paths_in = files(&project.file)?;
    check_tree(folder, MANIFEST, &paths_in)?;
    let raw = read_limited(folder, &paths_in[0], MAX_FILE)?;
    if digest(&raw) != project.source_sha256 {
        return Err("保留原件的摘要不符".into());
    }
    save_tables::check(&raw, Some(&project.file))?;
    let frame = Frame::read(&raw)?;
    let review = Review::build(&project.file, &raw, &frame, project.scope.clone())?;
    if project != review.project || review.copy != read_limited(folder, &paths_in[1], MAX_FILE)? {
        return Err("原件复算结果与收集清单或副本不一致".into());
    }
    check_tree(folder, MANIFEST, &paths_in)?;
    if bytes != read_limited(folder, Path::new(MANIFEST), MAX_DOC)?
        || raw != read_limited(folder, &paths_in[0], MAX_FILE)?
    {
        return Err("复核期间原件或清单变化".into());
    }
    let mut result = paths(folder, &review)?;
    result["data"] = frame.view();
    Ok(result)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn export_saved_collection(source: Source, scope: Scope, revision: String) -> Value {
    response(
        reports::output_dir(DIR)
            .and_then(|out| publish(&crate::save_roots(), &out, &source, scope, &revision)),
    )
}

#[tauri::command]
pub(crate) async fn open_saved_collection(window: tauri::Window) -> Value {
    #[cfg(windows)]
    {
        let owner = match window.hwnd() {
            Ok(h) => h.0 as usize,
            Err(e) => return response(Err(e.to_string())),
        };
        let result = tauri::async_runtime::spawn_blocking(move || {
            let Some(folder) =
                copy_output::pick(owner, DIR, "选择含 collection.json 的收集副本目录")?
            else {
                return Ok(json!({"ok":false,"read_only":true,"cancelled":true}));
            };
            reopen(&folder)
        })
        .await;
        response(result.unwrap_or_else(|e| Err(e.to_string())))
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        response(Err("此平台尚不支持目录选择".into()))
    }
}
