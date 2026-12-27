//! Shared staging for independent local exports. Callers choose all file
//! names from known save files or constants and recheck their input before
//! publishing. Neither temporary nor final folders may be inside a save root.
use crate::save_snapshots::{plain, unique_id};
use std::{collections::BTreeSet, io::Read};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::TempDir;
type Result<T> = std::result::Result<T, String>;

pub(super) fn verified_file(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("无法创建副本文件：{e}"))?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    drop(file);
    if fs::read(path).map_err(|e| e.to_string())? != bytes {
        return Err("副本文件回读失败".into());
    }
    Ok(())
}

pub(super) fn stage(roots: &[PathBuf], output: &Path, prefix: &str) -> Result<TempDir> {
    // The fixed report folder is a direct child of the application directory.
    // Reject an application located in a save tree before creating any folder.
    let check = |dir: &Path| -> Result<()> {
        let normalized = dir.canonicalize().map_err(|e| e.to_string())?;
        for root in roots {
            let root = match root.canonicalize() {
                Ok(path) => path,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(format!("无法确认存档目录：{e}")),
            };
            if normalized.starts_with(root) {
                return Err("不能导出到游戏存档目录或原始安装目录".into());
            }
        }
        Ok(())
    };
    if !output.try_exists().map_err(|e| e.to_string())? {
        check(output.parent().ok_or("找不到应用目录")?)?;
        fs::create_dir(output).map_err(|e| e.to_string())?;
    }
    plain(output, true)?;
    check(output)?;
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(output)
        .map_err(|e| e.to_string())
}

pub(super) fn finish(temp: TempDir, output: &Path, prefix: &str) -> Result<PathBuf> {
    let folder = output.join(format!("{prefix}-{}", unique_id()));
    if folder.try_exists().map_err(|e| e.to_string())? {
        return Err("导出目录冲突，请重试".into());
    }
    fs::rename(temp.path(), &folder).map_err(|e| format!("发布副本失败：{e}"))?;
    let _ = temp.keep();
    Ok(folder)
}

pub(crate) fn read_limited(folder: &Path, relative: &Path, cap: usize) -> Result<Vec<u8>> {
    let path = folder.join(relative);
    let name = relative.display();
    plain(&path, false).map_err(|_| format!("缺少文件或类型异常 · {name}"))?;
    let mut bytes = Vec::new();
    fs::File::open(&path)
        .and_then(|f| f.take(cap as u64 + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("无法读取 {name} · {e}"))?;
    if bytes.len() > cap {
        return Err(format!("文件过大或长度发生变化 · {name}"));
    }
    Ok(bytes)
}

// Walk only directories computed by the catalog. Refuse extra files and
// directories without descending into them, even if they are empty.
pub(crate) fn check_tree<'a>(
    folder: &Path,
    manifest: &str,
    paths: impl IntoIterator<Item = &'a PathBuf>,
) -> Result<()> {
    let mut directories = BTreeSet::from([PathBuf::new()]);
    let mut missing = BTreeSet::from([PathBuf::from(manifest)]);
    for relative in paths {
        missing.insert(relative.clone());
        directories.extend(relative.ancestors().skip(1).map(Path::to_path_buf));
    }
    for relative in &directories {
        let parent = folder.join(relative);
        plain(&parent, true).map_err(|_| format!("目录缺失或类型异常 · {}", relative.display()))?;
        for entry in fs::read_dir(parent).map_err(|e| e.to_string())? {
            let child = relative.join(entry.map_err(|e| e.to_string())?.file_name());
            if directories.contains(&child) {
                plain(&folder.join(&child), true)?;
            } else if missing.remove(&child) {
                plain(&folder.join(&child), false)?;
            } else {
                return Err(format!("副本中有清单外的文件或目录 · {}", child.display()));
            }
        }
    }
    if let Some(path) = missing.first() {
        return Err(format!("副本缺少文件 · {}", path.display()));
    }
    Ok(())
}

#[cfg(windows)]
pub(crate) fn pick(owner: usize, dir: &str, title: &str) -> Result<Option<PathBuf>> {
    let initial = crate::reports::output_dir(dir)?;
    // A hidden integration test uses only the single export created inside
    // its own temporary profile. Never open an interactive window in CI.
    #[cfg(test)]
    if crate::reports::TEST_REPORT_DIR.get().is_some() {
        let mut entries = fs::read_dir(&initial).map_err(|e| e.to_string())?;
        let entry = entries
            .next()
            .ok_or("没有测试副本")?
            .map_err(|e| e.to_string())?;
        if entries.next().is_some() {
            return Err("未能唯一确定测试副本".into());
        }
        return Ok(Some(entry.path()));
    }
    crate::folder_picker::choose_with_title(owner, Some(&initial), title)
        .map_err(|e| format!("无法选择副本目录 · {e}"))
}
