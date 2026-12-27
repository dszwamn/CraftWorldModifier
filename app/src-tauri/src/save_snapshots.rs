//! File-backed save snapshots. A restore is bound to one profile, one snapshot
//! and the precise contents of the target at preview time.
use super::{
    format_utc_compact, game_is_running, is_save_file, now_ms, save_backup_root, save_roots,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    LazyLock, Mutex,
};

#[path = "snapshot_review.rs"]
pub(crate) mod review;

type Files = BTreeMap<String, Vec<u8>>;
type Result<T> = std::result::Result<T, String>;

pub(super) fn digest(bytes: &[u8]) -> String {
    // Slot transitions verify several multi-megabyte world files. Use the
    // same SHA-256 representation as older exports, including in debug builds.
    use std::fmt::Write;
    let digest = ring::digest::digest(&ring::digest::SHA256, bytes);
    let mut hex = String::with_capacity(64);
    for byte in digest.as_ref() {
        write!(&mut hex, "{byte:02x}").unwrap();
    }
    hex
}

#[test]
fn slot_digests_match_legacy_exports() {
    use sha2::{Digest, Sha256};
    let all = (0..=255u8).collect::<Vec<_>>().repeat(4097);
    for n in [0, 1, 55, 56, 63, 64, 65, 127, 128, 4096, all.len()] {
        assert_eq!(
            digest(&all[..n]),
            format!("{:x}", Sha256::digest(&all[..n]))
        );
    }
}
pub(super) fn unique_id() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!(
        "{:x}-{:x}-{:x}",
        now_ms(),
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

pub(super) fn valid_slot(slot: &str) -> bool {
    slot.to_ascii_lowercase()
        .strip_prefix("slot")
        .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}

pub(super) fn plain(path: &Path, directory: bool) -> Result<()> {
    let meta = fs::symlink_metadata(path).map_err(|e| format!("{}：{e}", path.display()))?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err("不支持重解析点".into());
        }
    }
    if meta.file_type().is_symlink()
        || (if directory {
            !meta.is_dir()
        } else {
            !meta.is_file()
        })
    {
        return Err(format!("目录或文件类型异常：{}", path.display()));
    }
    Ok(())
}

pub(super) fn locate(roots: &[PathBuf], slot: &str, profile: Option<&str>) -> Result<PathBuf> {
    if !valid_slot(slot) {
        return Err("槽位名称无效".into());
    }
    let mut folders = roots
        .iter()
        .filter(|root| profile.is_none_or(|p| root.to_string_lossy() == p))
        .map(|root| root.join(slot))
        .filter(|p| p.is_dir());
    let folder = folders.next().ok_or("所选存档目录已不存在，请刷新槽位")?;
    if folders.next().is_some() {
        return Err("多个目录有同名槽位，请明确选择存档来源".into());
    }
    plain(&folder, true)?;
    Ok(folder)
}

pub(super) fn folder(slot: &str, profile: Option<&str>) -> Result<PathBuf> {
    locate(&save_roots(), slot, profile)
}
pub(super) fn game_file(folder: &Path) -> Result<PathBuf> {
    let mut names = Vec::new();
    for entry in fs::read_dir(folder).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_save_file(&name) && name.to_ascii_lowercase().ends_with(".sav") {
            plain(&entry.path(), false)?;
            names.push(name);
        }
    }
    names.sort_by_key(|n| (!n.eq_ignore_ascii_case("game1.sav"), n.to_ascii_lowercase()));
    names
        .first()
        .map(|n| folder.join(n))
        .ok_or("槽位里没有 gameN.sav".into())
}
#[cfg(test)]
pub(super) fn fixture_files(folder: &Path) -> Result<BTreeMap<String, Vec<u8>>> {
    read_files(folder)
}

fn read_files(folder: &Path) -> Result<Files> {
    plain(folder, true)?;
    let mut files = Files::new();
    for entry in fs::read_dir(folder).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !is_save_file(&name) {
            continue;
        }
        plain(&entry.path(), false)?;
        let bytes = fs::read(entry.path()).map_err(|e| format!("读取 {name} 失败：{e}"))?;
        files.insert(name, bytes);
    }
    if files.is_empty() {
        return Err("没有可备份的存档文件".into());
    }
    Ok(files)
}

fn root() -> Result<PathBuf> {
    save_backup_root().ok_or("找不到备份目录".into())
}
fn backup_folder(root: &Path, slot: &str, id: &str) -> Result<PathBuf> {
    if !valid_slot(slot)
        || id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err("快照标识无效".into());
    }
    let base = root.join(slot);
    plain(&base, true)?;
    let path = base.join(id);
    plain(&path, true)?;
    Ok(path)
}
fn manifest(path: &Path, slot: &str, id: &str) -> Result<Value> {
    let file = path.join("manifest.json");
    plain(&file, false)?;
    let m: Value = serde_json::from_slice(&fs::read(file).map_err(|e| e.to_string())?)
        .map_err(|_| "快照清单格式无效")?;
    if m["slot"] != slot || m["snapshot_id"] != id {
        return Err("快照标识或槽位与清单不符".into());
    }
    let rows = m["files"]
        .as_array()
        .filter(|r| !r.is_empty())
        .ok_or("快照清单没有文件")?;
    let mut names = std::collections::HashSet::new();
    for row in rows {
        let name = row["name"].as_str().ok_or("缺少文件名")?;
        if !is_save_file(name)
            || !names.insert(name.to_ascii_lowercase())
            || !row["sha256"]
                .as_str()
                .is_some_and(|hash| hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit()))
        {
            return Err(format!("快照条目无效或重复：{name}"));
        }
    }
    Ok(m)
}
fn check(path: &Path, m: &Value) -> Result<(Value, Files)> {
    let nested = path.join("files");
    let dir = if nested.try_exists().map_err(|e| e.to_string())? {
        plain(&nested, true)?;
        nested
    } else {
        path.to_owned()
    };
    let mut files = Files::new();
    let mut rows = Vec::new();
    for row in m["files"].as_array().ok_or("快照清单无效")? {
        let name = row["name"].as_str().ok_or("文件名无效")?;
        let source = dir.join(name);
        let bytes =
            plain(&source, false).and_then(|_| fs::read(&source).map_err(|e| e.to_string()));
        let actual = bytes.as_ref().ok().map(|v| digest(v));
        let ok = actual
            .as_ref()
            .is_some_and(|d| d.eq_ignore_ascii_case(row["sha256"].as_str().unwrap_or("")))
            && row["size"]
                .as_u64()
                .is_none_or(|n| bytes.as_ref().is_ok_and(|v| v.len() as u64 == n));
        rows.push(json!({"name":name,"expected":row["sha256"],"actual":actual,"ok":ok}));
        if let Ok(data) = bytes {
            files.insert(name.to_owned(), data);
        }
    }
    Ok((
        json!({"ok":true,"verified":!rows.is_empty() && rows.iter().all(|r|r["ok"]==true),"files":rows,"snapshot_id":m["snapshot_id"],"slot":m["slot"]}),
        files,
    ))
}
fn publish(root: &Path, folder: &Path, slot: &str, kind: &str, files: &Files) -> Result<Value> {
    let base = root.join(slot);
    fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    plain(&base, true)?;
    let stage = tempfile::Builder::new()
        .prefix(".pending-")
        .tempdir_in(&base)
        .map_err(|e| e.to_string())?;
    let now = now_ms();
    let stamp = format_utc_compact(now);
    let id = format!("{stamp}_{kind}_{}", unique_id());
    let mut rows = Vec::new();
    for (name, bytes) in files {
        fs::write(stage.path().join(name), bytes).map_err(|e| format!("备份 {name} 失败：{e}"))?;
        rows.push(json!({"name":name,"size":bytes.len(),"sha256":digest(bytes)}));
    }
    let m = json!({"slot":slot,"snapshot_id":id,"created_at_ms":now,"created_at":stamp,"kind":kind,
        "profile":folder.parent(),"files":rows});
    fs::write(
        stage.path().join("manifest.json"),
        serde_json::to_vec_pretty(&m).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let stored = manifest(stage.path(), slot, &id)?;
    if check(stage.path(), &stored)?.0["verified"] != true || &read_files(folder)? != files {
        return Err("备份未通过回读或原存档在备份时发生变化，请重新操作".into());
    }
    fs::rename(stage.path(), base.join(&id)).map_err(|e| e.to_string())?;
    Ok(
        json!({"ok":true,"snapshot_id":id,"file_count":files.len(),"total_bytes":files.values().map(Vec::len).sum::<usize>()}),
    )
}
fn list(root: &Path, slot: &str, profile: Option<&str>) -> Result<Value> {
    if !valid_slot(slot) {
        return Err("槽位无效".into());
    }
    let mut rows = Vec::new();
    let mut skipped = 0;
    let base = root.join(slot);
    if base.try_exists().map_err(|e| e.to_string())? {
        plain(&base, true)?;
        for entry in fs::read_dir(base).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let id = entry.file_name().to_string_lossy().into_owned();
            if id.starts_with('.') || !entry.path().is_dir() {
                continue;
            }
            let Ok(m) = backup_folder(root, slot, &id).and_then(|p| manifest(&p, slot, &id)) else {
                skipped += 1;
                continue;
            };
            if let (Some(expected), Some(actual)) = (profile, m["profile"].as_str()) {
                if expected != actual {
                    continue;
                }
            }
            let files = m["files"].as_array().unwrap();
            rows.push(json!({"snapshot_id":id,"slot":slot,"profile":m["profile"],"created_at":m["created_at"],
                "created_at_ms":m["created_at_ms"],"kind":m["kind"],"file_count":files.len(),
                "names":files.iter().map(|f|&f["name"]).collect::<Vec<_>>(),
                "total_bytes":files.iter().filter_map(|f|f["size"].as_u64()).fold(0u64,u64::saturating_add)}));
        }
    }
    rows.sort_by(|a, b| {
        b["created_at_ms"]
            .as_u64()
            .cmp(&a["created_at_ms"].as_u64())
            .then_with(|| b["snapshot_id"].as_str().cmp(&a["snapshot_id"].as_str()))
    });
    Ok(json!({"ok":true,"snapshots":rows,"skipped":skipped}))
}

fn fingerprints(files: &Files) -> BTreeMap<String, String> {
    files
        .iter()
        .map(|(name, data)| (name.clone(), digest(data)))
        .collect()
}
fn differences(before: &Files, after: &Files) -> Vec<Value> {
    let names = before
        .keys()
        .chain(after.keys())
        .collect::<std::collections::BTreeSet<_>>();
    names.into_iter().map(|name|{
        let action=match (before.get(name),after.get(name)){
            (Some(a),Some(b)) if a==b=>"unchanged",
            (Some(_),Some(_))=>"replace",
            (None,Some(_))=>"add",
            _=>"remove",
        };
        json!({"name":name,"action":action,"before_size":before.get(name).map(Vec::len),"after_size":after.get(name).map(Vec::len)})
    }).collect()
}

// The destination may appear after the last check (e.g. a cloud sync).
// Use a move that can't replace that file, including during recovery.
#[cfg(windows)]
fn move_new(from: &Path, to: &Path) -> Result<()> {
    use windows::{core::HSTRING, Win32::Storage::FileSystem::MoveFileW};
    let source = HSTRING::from(from.as_os_str());
    let target = HSTRING::from(to.as_os_str());
    // SAFETY: both path strings are NUL-terminated and live through this call.
    unsafe { MoveFileW(&source, &target) }.map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn move_new(from: &Path, to: &Path) -> Result<()> {
    let mut path = tempfile::TempPath::try_from_path(from).map_err(|e| e.to_string())?;
    // On a conflict the original must remain available for manual recovery.
    path.disable_cleanup(true);
    path.persist_noclobber(to).map_err(|e| e.error.to_string())
}

// Stage every new file first. On any later error reverse only the moves we made.
fn replace(
    folder: &Path,
    before: &Files,
    after: &Files,
    mut ready: impl FnMut() -> Result<()>,
) -> Result<()> {
    let stage = tempfile::Builder::new()
        .prefix(".ctw-")
        .tempdir_in(folder)
        .map_err(|e| e.to_string())?;
    let old = stage.path().join("original");
    fs::create_dir(&old).map_err(|e| e.to_string())?;
    for (name, data) in after {
        if before.get(name) == Some(data) {
            continue;
        }
        let path = stage.path().join(name);
        fs::write(&path, data).map_err(|e| e.to_string())?;
        if fs::read(&path).map_err(|e| e.to_string())? != *data {
            return Err("临时文件校验失败".into());
        }
    }
    if &read_files(folder)? != before {
        return Err("槽位已变化，未覆盖".into());
    }
    let mut saved = Vec::new();
    let mut installed = Vec::new();
    let operation = (|| {
        for (name, data) in before {
            if after.get(name) == Some(data) {
                continue;
            }
            ready()?;
            move_new(&folder.join(name), &old.join(name))
                .map_err(|e| format!("暂存 {name} 失败：{e}"))?;
            saved.push(name);
            if fs::read(old.join(name)).map_err(|e| e.to_string())? != *data {
                return Err(format!("{name} 已变化"));
            }
        }
        for (name, data) in after {
            if before.get(name) == Some(data) {
                continue;
            }
            ready()?;
            if folder.join(name).try_exists().map_err(|e| e.to_string())? {
                return Err(format!("{name} 已被其他程序创建"));
            }
            move_new(&stage.path().join(name), &folder.join(name))
                .map_err(|e| format!("替换 {name} 失败：{e}"))?;
            installed.push(name);
        }
        if &read_files(folder)? != after {
            return Err("写入后校验失败".to_string());
        }
        Ok(())
    })();
    if let Err(error) = operation {
        let mut failed = false;
        for name in installed.into_iter().rev() {
            let target = folder.join(name);
            let withdrawn = stage.path().join(name);
            if plain(&target, false).is_err()
                || fs::read(&target).ok().as_ref() != after.get(name)
                || move_new(&target, &withdrawn).is_err()
            {
                failed = true;
            } else if fs::read(&withdrawn).ok().as_ref() != after.get(name) {
                // An external edit landed during withdrawal. Keep both versions.
                let _ = move_new(&withdrawn, &target);
                failed = true;
            }
        }
        for name in saved.into_iter().rev() {
            if move_new(&old.join(name), &folder.join(name)).is_err() {
                failed = true;
            }
        }
        if failed || read_files(folder).ok().as_ref() != Some(before) {
            return Err(format!(
                "{error}，未能完整回滚，请核对操作前快照及 {}",
                stage.keep().display()
            ));
        }
        return Err(format!("{error}，已回滚并核对原文件"));
    }
    Ok(())
}

pub(super) fn offline() -> Result<()> {
    if game_is_running()? {
        Err("存档写入要求游戏完全退出".into())
    } else {
        Ok(())
    }
}
pub(super) static WRITE: Mutex<()> = Mutex::new(());
pub(super) fn answer(result: Result<Value>) -> Value {
    result.unwrap_or_else(|error| json!({"ok":false,"error":error}))
}
#[tauri::command(rename_all = "snake_case")]
pub(super) fn backup_save_slot(slot: String, profile: Option<String>) -> Value {
    answer((|| {
        let _guard = WRITE.try_lock().map_err(|_| "正在处理另一项存档操作")?;
        let folder = folder(&slot, profile.as_deref())?;
        publish(&root()?, &folder, &slot, "manual", &read_files(&folder)?)
    })())
}
#[tauri::command(rename_all = "snake_case")]
pub(super) fn list_save_snapshots(slot: String, profile: Option<String>) -> Value {
    answer(root().and_then(|root| list(&root, &slot, profile.as_deref())))
}

fn resolve(
    root: &Path,
    id: &str,
    slot: Option<&str>,
    profile: Option<&str>,
) -> Result<(PathBuf, Value)> {
    let mut matches = vec![];
    for entry in fs::read_dir(root).map_err(|e| e.to_string())? {
        let name = entry
            .map_err(|e| e.to_string())?
            .file_name()
            .to_string_lossy()
            .into_owned();
        if slot.is_some_and(|s| s != name) {
            continue;
        }
        if let Ok(dir) = backup_folder(root, &name, id) {
            let m = manifest(&dir, &name, id)?;
            if let (Some(expected), Some(found)) = (profile, m["profile"].as_str()) {
                if expected != found {
                    return Err("快照属于其他存档目录".into());
                }
            }
            matches.push((dir, m));
        }
    }
    if matches.len() != 1 {
        return Err("没有找到唯一匹配的快照".into());
    }
    Ok(matches.pop().unwrap())
}
#[tauri::command(rename_all = "snake_case")]
pub(super) fn verify_save_snapshot(
    snapshot_id: String,
    slot: Option<String>,
    profile: Option<String>,
) -> Value {
    answer((|| {
        let (dir, m) = resolve(&root()?, &snapshot_id, slot.as_deref(), profile.as_deref())?;
        Ok(check(&dir, &m)?.0)
    })())
}

#[derive(PartialEq)]
struct Grant {
    folder: PathBuf,
    slot: String,
    id: String,
    before: BTreeMap<String, String>,
    after: BTreeMap<String, String>,
}
static GRANTS: LazyLock<Mutex<HashMap<String, (Grant, u64)>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn plan(
    root: &Path,
    roots: &[PathBuf],
    id: &str,
    slot: Option<&str>,
    profile: Option<&str>,
) -> Result<(Grant, Files, Files)> {
    let (path, m) = resolve(root, id, slot, profile)?;
    let slot = m["slot"].as_str().ok_or("快照槽位缺失")?;
    let folder = locate(roots, slot, profile.or(m["profile"].as_str()))?;
    let (verification, after) = check(&path, &m)?;
    if verification["verified"] != true {
        return Err("快照文件校验失败，无法恢复".into());
    }
    let before = read_files(&folder)?;
    if !after
        .keys()
        .any(|n| n.to_ascii_lowercase().ends_with(".sav"))
        && before
            .keys()
            .any(|n| n.to_ascii_lowercase().ends_with(".sav"))
    {
        return Err("快照没有主存档文件，无法替换已有存档".into());
    }
    Ok((
        Grant {
            folder,
            slot: slot.to_owned(),
            id: id.to_owned(),
            before: fingerprints(&before),
            after: fingerprints(&after),
        },
        before,
        after,
    ))
}
fn preview(
    root: &Path,
    roots: &[PathBuf],
    id: &str,
    slot: Option<&str>,
    profile: Option<&str>,
) -> Result<Value> {
    let (grant, before, after) = plan(root, roots, id, slot, profile)?;
    let token = unique_id();
    let now = now_ms();
    let result = json!({"ok":true,"token":token,"slot":grant.slot,"folder":grant.folder,"snapshot_id":id,
        "changes":differences(&before,&after),"expires_in_ms":600000,"warning":"确认后先备份当前槽位，再恢复所选快照。"});
    let mut grants = GRANTS.lock().map_err(|_| "无法保存预览")?;
    grants.retain(|_, (_, expires)| *expires > now);
    grants.insert(token, (grant, now + 600000));
    Ok(result)
}
#[tauri::command(rename_all = "snake_case")]
pub(super) fn prepare_save_restore(
    snapshot_id: String,
    slot: Option<String>,
    profile: Option<String>,
) -> Value {
    answer(offline().and_then(|_| {
        preview(
            &root()?,
            &save_roots(),
            &snapshot_id,
            slot.as_deref(),
            profile.as_deref(),
        )
    }))
}
fn restore(
    root: &Path,
    roots: &[PathBuf],
    id: &str,
    token: &str,
    phrase: &str,
    mut ready: impl FnMut() -> Result<()>,
) -> Result<Value> {
    let (expected, expires) = GRANTS
        .lock()
        .map_err(|_| "无法核对预览")?
        .remove(token)
        .ok_or("预览已失效，请重新预览")?;
    if expected.id != id || expires <= now_ms() || phrase != "RESTORE" {
        return Err("恢复确认无效，请重新预览".into());
    }
    ready()?;
    let profile = expected
        .folder
        .parent()
        .and_then(Path::to_str)
        .ok_or("目标目录无效")?;
    let (grant, before, after) = plan(root, roots, id, Some(&expected.slot), Some(profile))?;
    if grant != expected {
        return Err("快照或当前存档已变化，请重新预览".into());
    }
    let backup = publish(root, &grant.folder, &grant.slot, "pre_restore", &before)?;
    replace(&grant.folder, &before, &after, &mut ready)
        .map_err(|e| format!("{}。恢复前快照 {}", e, backup["snapshot_id"]))?;
    Ok(
        json!({"ok":true,"snapshot_id":id,"slot":grant.slot,"restored":after.keys().collect::<Vec<_>>(),
        "restored_count":after.len(),"removed":before.keys().filter(|n|!after.contains_key(*n)).collect::<Vec<_>>(),
        "pre_restore_snapshot":backup["snapshot_id"]}),
    )
}
#[tauri::command(rename_all = "snake_case")]
pub(super) fn restore_save_snapshot(snapshot_id: String, token: String, phrase: String) -> Value {
    answer((|| {
        let _guard = WRITE.try_lock().map_err(|_| "正在处理另一项存档操作")?;
        restore(
            &root()?,
            &save_roots(),
            &snapshot_id,
            &token,
            &phrase,
            offline,
        )
    })())
}

pub(super) struct Candidate {
    pub source: PathBuf,
    pub original: String,
    pub staged: String,
    pub slot: String,
    pub path: PathBuf,
    pub expires: u64,
}

pub(super) fn commit_edit(
    root: &Path,
    roots: &[PathBuf],
    candidate: &Candidate,
    mut ready: impl FnMut() -> Result<()>,
) -> Result<Value> {
    ready()?;
    let profile = candidate
        .source
        .parent()
        .and_then(Path::parent)
        .and_then(Path::to_str)
        .ok_or("存档目录错误")?;
    let folder = locate(roots, &candidate.slot, Some(profile))?;
    let target = game_file(&folder)?;
    let name = target
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("存档文件名错误")?;
    let before = read_files(&folder)?;
    if target != candidate.source
        || !before
            .get(name)
            .is_some_and(|v| digest(v) == candidate.original)
    {
        return Err("原存档已变化，请刷新并重新预览".into());
    }
    let bytes = fs::read(&candidate.path).map_err(|e| e.to_string())?;
    if digest(&bytes) != candidate.staged {
        return Err("候选内容已变化，请重新预览".into());
    }
    let len = bytes.len();
    let backup = publish(root, &folder, &candidate.slot, "pre_edit", &before)?;
    let mut after = before.clone();
    after.insert(name.to_owned(), bytes);
    replace(&folder, &before, &after, &mut ready)
        .map_err(|e| format!("{}。编辑前快照 {}", e, backup["snapshot_id"]))?;
    Ok(
        json!({"ok":true,"slot":candidate.slot,"written":target,"bytes":len,"pre_edit_snapshot":backup["snapshot_id"]}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    mod conflicts;

    fn setup() -> (tempfile::TempDir, PathBuf, Vec<PathBuf>, PathBuf, String) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("backups");
        let roots = vec![tmp.path().join("a"), tmp.path().join("b")];
        for base in &roots {
            let folder = base.join("slot2");
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("game1.sav"), b"old").unwrap();
            fs::write(folder.join("info"), b"info").unwrap();
        }
        let folder = roots[1].join("slot2");
        let backup = publish(
            &root,
            &folder,
            "slot2",
            "manual",
            &read_files(&folder).unwrap(),
        )
        .unwrap();
        let id = backup["snapshot_id"].as_str().unwrap().to_owned();
        (tmp, root, roots, folder, id)
    }
    #[test]
    fn exact_profile_roundtrip_pre_restore_and_replay() {
        let (_tmp, root, roots, folder, id) = setup();
        assert!(locate(&roots, "slot2", None).is_err());
        assert!(plan(&root, &roots, &id, None, roots[0].to_str()).is_err());
        assert_eq!(
            list(&root, "slot2", roots[0].to_str()).unwrap()["snapshots"],
            json!([])
        );
        fs::write(folder.join("game1.sav"), b"new").unwrap();
        fs::write(folder.join("game2.sav.bak"), b"extra").unwrap();
        fs::write(folder.join("notes.txt"), b"keep").unwrap();
        fs::remove_file(folder.join("info")).unwrap();
        let current = read_files(&folder).unwrap();
        let p = preview(&root, &roots, &id, Some("slot2"), roots[1].to_str()).unwrap();
        assert_eq!(read_files(&folder).unwrap(), current);
        assert_eq!(p["changes"][0]["action"], "replace");
        assert_eq!(p["changes"][1]["action"], "remove");
        assert_eq!(p["changes"][2]["action"], "add");
        let token = p["token"].as_str().unwrap();
        let outcome = restore(&root, &roots, &id, token, "RESTORE", || Ok(())).unwrap();
        assert!(restore(&root, &roots, &id, token, "RESTORE", || Ok(())).is_err());
        assert_eq!(fs::read(folder.join("notes.txt")).unwrap(), b"keep");
        assert_eq!(
            read_files(&folder).unwrap(),
            read_files(&roots[0].join("slot2")).unwrap()
        );
        let auto = outcome["pre_restore_snapshot"].as_str().unwrap();
        assert_eq!(plan(&root, &roots, auto, None, None).unwrap().2, current);
    }
    #[test]
    fn table_requires_complete_unambiguous_records_for_both_v1_headers() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("game1.sav");
        for magic in crate::SAVE_MAGICS {
            let mut data = magic.to_le_bytes().to_vec();
            data.extend(1u32.to_le_bytes());
            data.extend(55u32.to_le_bytes());
            for n in 0..55 {
                let id = if n == 0 {
                    "dirt".into()
                } else {
                    format!("item{n}")
                };
                data.extend((id.len() as u32 + 1).to_le_bytes());
                data.extend(id.as_bytes());
                data.push(0);
                data.extend([0u8; 14]);
            }
            let read = |bytes: &[u8]| {
                fs::write(&path, bytes).unwrap();
                crate::read_offline_file(&path, "slot2".into(), None, Some(true))
            };
            assert_eq!(read(&data)["chain_length"], 55);
            assert_eq!(read(&data[..data.len() - 1])["ok"], false);
            let mut truncated = data.clone();
            truncated[8..12].copy_from_slice(&54u32.to_le_bytes());
            assert_eq!(read(&truncated)["ok"], false);
            let mut duplicate = data.clone();
            duplicate.extend(&data[8..]);
            assert_eq!(read(&duplicate)["ok"], false);
            data[0] = 0;
            assert_eq!(read(&data)["ok"], false);
        }
    }
    #[test]
    fn restore_rejects_expired_wrong_phrase_and_changed_snapshot_identity() {
        let (_tmp, root, roots, folder, id) = setup();
        let before = read_files(&folder).unwrap();
        let issue = || {
            preview(&root, &roots, &id, None, None).unwrap()["token"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        let token = issue();
        GRANTS.lock().unwrap().get_mut(&token).unwrap().1 = 0;
        assert!(restore(&root, &roots, &id, &token, "RESTORE", || Ok(())).is_err());
        assert!(restore(&root, &roots, &id, &issue(), "wrong", || Ok(())).is_err());
        assert!(restore(&root, &roots, "other", &issue(), "RESTORE", || Ok(())).is_err());
        assert!(restore(&root, &roots, &id, &issue(), "RESTORE", || Err(
            "game running".into()
        ))
        .is_err());
        assert_eq!(read_files(&folder).unwrap(), before);
    }
    #[test]
    fn invalid_manifest_missing_content_and_stale_grants_are_rejected() {
        let (_tmp, root, roots, folder, id) = setup();
        let dir = root.join("slot2").join(&id);
        let preview_now = || {
            preview(&root, &roots, &id, None, None).unwrap()["token"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        let token = preview_now();
        fs::write(folder.join("game1.sav"), b"updated").unwrap();
        assert!(restore(&root, &roots, &id, &token, "RESTORE", || Ok(())).is_err());
        let token = preview_now();
        fs::write(dir.join("game1.sav"), b"bad").unwrap();
        assert!(restore(&root, &roots, &id, &token, "RESTORE", || Ok(())).is_err());
        assert_eq!(fs::read(folder.join("game1.sav")).unwrap(), b"updated");
        let mut m = manifest(&dir, "slot2", &id).unwrap();
        for names in [
            vec![],
            vec!["game1.sav", "GAME1.SAV"],
            vec!["game1/../../test.sav"],
            vec!["../info"],
        ] {
            m["files"] = json!(names
                .iter()
                .map(|n| json!({"name":n,"sha256":digest(b"old")}))
                .collect::<Vec<_>>());
            fs::write(dir.join("manifest.json"), m.to_string()).unwrap();
            assert!(manifest(&dir, "slot2", &id).is_err());
        }
        assert_eq!(list(&root, "slot2", None).unwrap()["skipped"], 1);
    }
    #[test]
    fn mid_restore_failure_rolls_back_only_save_files() {
        let (_tmp, root, roots, folder, id) = setup();
        fs::write(folder.join("game1.sav"), b"new").unwrap();
        fs::write(folder.join("info"), b"new info").unwrap();
        let before = read_files(&folder).unwrap();
        let p = preview(&root, &roots, &id, None, None).unwrap();
        let mut checks = 0;
        let error = restore(
            &root,
            &roots,
            &id,
            p["token"].as_str().unwrap(),
            "RESTORE",
            || {
                checks += 1;
                if checks == 5 {
                    Err("interrupted".into())
                } else {
                    Ok(())
                }
            },
        )
        .unwrap_err();
        assert!(error.contains("已回滚"), "{error}");
        assert_eq!(read_files(&folder).unwrap(), before);
    }
    #[test]
    fn edit_checks_both_candidate_and_original_and_backs_up_correct_profile() {
        let (tmp, root, roots, folder, _) = setup();
        let path = tmp.path().join("candidate");
        let source = folder.join("game1.sav");
        let c = Candidate {
            source: source.clone(),
            path: path.clone(),
            slot: "slot2".into(),
            expires: 0,
            original: digest(b"old"),
            staged: digest(b"new"),
        };
        fs::write(&path, b"bad").unwrap();
        assert!(commit_edit(&root, &roots, &c, || Ok(())).is_err());
        fs::write(&path, b"new").unwrap();
        fs::write(&source, b"changed").unwrap();
        assert!(commit_edit(&root, &roots, &c, || Ok(())).is_err());
        fs::write(&source, b"old").unwrap();
        let outcome = commit_edit(&root, &roots, &c, || Ok(())).unwrap();
        assert!(outcome["pre_edit_snapshot"].is_string());
        assert_eq!(fs::read(source).unwrap(), b"new");
        assert_eq!(fs::read(roots[0].join("slot2/game1.sav")).unwrap(), b"old");
    }
    #[test]
    fn configured_offline_inventory_and_tech_roundtrip_on_copy() {
        let Ok(id) = std::env::var("CTW_CHECK_SNAPSHOT_ID") else {
            return;
        };
        let source = root().unwrap();
        let (dir, m) = resolve(&source, &id, Some("slot2"), None).unwrap();
        let (verification, files) = check(&dir, &m).unwrap();
        assert_eq!(verification["verified"], true);
        let tmp = tempfile::tempdir().unwrap();
        exercise_copy(files, tmp.path());
        let local = save_roots().into_iter().next().unwrap().join("slot2");
        let tmp = tempfile::tempdir().unwrap();
        exercise_copy(read_files(&local).unwrap(), tmp.path());
    }
    fn exercise_copy(files: Files, base: &Path) {
        let backups = base.join("backups");
        let roots = vec![base.join("slots")];
        let dest = roots[0].join("slot2");
        fs::create_dir_all(&dest).unwrap();
        for (name, bytes) in &files {
            fs::write(dest.join(name), bytes).unwrap();
        }
        let source = game_file(&dest).unwrap();
        let read = || crate::read_offline_file(&source, "slot2".into(), Some(0), Some(true));
        let baseline = read();
        assert_eq!(baseline["ok"], true, "{}", baseline["error"]);
        println!(
            "real format in temp: {} inventory, {} technologies",
            baseline["chain_length"], baseline["technology_count"]
        );
        for (kind, list, field, grant) in [
            ("inventory", "entries", "quantity", true),
            ("inventory", "entries", "quantity", false),
            ("technology", "technology", "state", false),
        ] {
            let data = read();
            let rows = data[list].as_array().unwrap();
            let row = rows
                .iter()
                .find(|row| {
                    rows.iter().filter(|r| r["id"] == row["id"]).count() == 1
                        && row[field].as_i64().unwrap() < 1_999_999_999
                })
                .unwrap();
            let target = row["id"].as_str().unwrap();
            let before = row[field].as_i64().unwrap();
            let next = if kind == "technology" {
                (before + 1) % 3
            } else {
                before + 1
            };
            let stage = |hash: &str| {
                crate::stage_offline_candidate(
                    source.clone(),
                    &backups,
                    "slot2".into(),
                    kind,
                    target.into(),
                    if grant { 1 } else { next },
                    Some(hash.into()),
                    grant,
                )
            };
            assert_eq!(stage("stale")["ok"], false);
            let p = stage(data["sha256"].as_str().unwrap());
            assert_eq!(p["ok"], true, "{}", p["error"]);
            assert_eq!(p["original"], before);
            assert_eq!(p["candidate"], next);
            let candidate = crate::OFFLINE_EDIT_TOKENS
                .lock()
                .unwrap()
                .remove(p["token"].as_str().unwrap())
                .unwrap();
            let a = fs::read(&source).unwrap();
            let b = fs::read(&candidate.path).unwrap();
            let start = crate::offline_find_target(&a, kind, target).unwrap().0;
            let width = if kind == "technology" {
                let expected = if next == 2 { 1.0f32 } else { 0.0f32 };
                assert_eq!(p["original_progress"], row["progress"]);
                assert_eq!(p["candidate_progress"], expected);
                assert_eq!(crate::save_tech_payload(&b, start).unwrap().0, expected);
                8
            } else {
                assert!(p["candidate_progress"].is_null());
                4
            };
            assert_eq!(&a[..start], &b[..start]);
            assert_eq!(&a[start + width..], &b[start + width..]);
            let outcome = commit_edit(&backups, &roots, &candidate, || Ok(())).unwrap();
            assert_eq!(outcome["ok"], true);
            let updated = read();
            assert_eq!(
                updated[list]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|r| r["id"] == target)
                    .unwrap()[field],
                next
            );
            let auto = outcome["pre_edit_snapshot"].as_str().unwrap();
            let plan = preview(&backups, &roots, auto, None, None).unwrap();
            restore(
                &backups,
                &roots,
                auto,
                plan["token"].as_str().unwrap(),
                "RESTORE",
                || Ok(()),
            )
            .unwrap();
            assert_eq!(read_files(&dest).unwrap(), files);
            println!("real copy: {kind} increment={grant}, {before} -> {next}, restored");
        }
    }
    #[test]
    fn configured_catalog_is_read_only() {
        if std::env::var_os("CTW_CHECK_SNAPSHOT_ID").is_none() {
            return;
        }
        let catalog = crate::get_save_manager_catalog();
        let slots = catalog["slots"].as_array().unwrap();
        let keys: std::collections::HashSet<_> = slots
            .iter()
            .map(|row| row["pin_key"].as_str().unwrap())
            .collect();
        assert_eq!(slots.len(), keys.len());
        let rows: Vec<_> = slots.iter().filter(|row| row["slot"] == "slot2").collect();
        assert!(!rows.is_empty());
        println!(
            "real catalog: {} slots, {} matching slot2, running={}",
            slots.len(),
            rows.len(),
            catalog["game_running"]
        );
        for row in slots {
            let profile = row["profile"].as_str().unwrap();
            let data = crate::get_offline_save_data(
                row["slot"].as_str().unwrap().into(),
                Some(true),
                None,
                Some(profile.to_owned()),
                None,
            );
            assert_eq!(data["ok"], true, "{} {}", row["slot"], data["error"]);
            assert!(
                data["technology_count"].as_u64().unwrap() > 0,
                "{} {}",
                row["slot"],
                data["technology_error"]
            );
            assert!(Path::new(data["path"].as_str().unwrap()).starts_with(profile));
            for field in ["entries", "technology"] {
                let rows = data[field].as_array().unwrap();
                assert!(rows
                    .iter()
                    .all(|r| r["title"].as_str().is_some_and(|v| !v.is_empty())));
                assert!(rows.iter().any(|r| r["title"] != r["id"]), "{field}");
            }
            println!(
                "real read: {} inventory, {} technologies",
                data["chain_length"], data["technology_count"]
            );
        }
    }
    #[test]
    fn configured_snapshot_is_read_only_and_restored_only_in_temp() {
        let Ok(id) = std::env::var("CTW_CHECK_SNAPSHOT_ID") else {
            return;
        };
        let source = root().unwrap();
        let (dir, m) = resolve(&source, &id, Some("slot2"), None).unwrap();
        let (verification, files) = check(&dir, &m).unwrap();
        assert_eq!(verification["verified"], true);
        let tmp = tempfile::tempdir().unwrap();
        let isolated = tmp.path().join("isolated");
        let copy = isolated.join("slot2").join(&id);
        fs::create_dir_all(&copy).unwrap();
        let roots = vec![tmp.path().join("slots")];
        let dest = roots[0].join("slot2");
        fs::create_dir_all(&dest).unwrap();
        for (name, data) in &files {
            fs::write(copy.join(name), data).unwrap();
        }
        fs::write(copy.join("manifest.json"), m.to_string()).unwrap();
        fs::write(dest.join("game1.sav"), b"test").unwrap();
        let p = preview(&isolated, &roots, &id, None, roots[0].to_str()).unwrap();
        let out = restore(
            &isolated,
            &roots,
            &id,
            p["token"].as_str().unwrap(),
            "RESTORE",
            || Ok(()),
        )
        .unwrap();
        assert_eq!(read_files(&dest).unwrap(), files);
        println!(
            "real snapshot verified, {} files restored in temp only",
            out["restored_count"]
        );
    }
}
