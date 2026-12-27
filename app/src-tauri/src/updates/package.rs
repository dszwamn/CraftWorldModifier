//! Verified package staging and install preflight.
//!
//! Staging never replaces the running executable. Every read of a staged
//! package re-authenticates the manifest, checks the payload digest and
//! compares the persisted receipt. Installation runs through a copied helper
//! executable so the running binary is never asked to replace itself.
use super::{manifest::Policy, replace_file, source, stable_release_version};
use crate::save_snapshots::{digest, plain};
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const HELPER_WAIT_MS: u32 = 60_000;
const HEALTH_WAIT: Duration = Duration::from_secs(3);
const HEALTH_POLL: Duration = Duration::from_millis(75);

const STAGING_DIR: &str = "update-staging";
const STATE_FILE: &str = "update-state.json";
const MANIFEST_FILE: &str = "manifest.json";
const SIGNATURE_FILE: &str = "manifest.sig";
const PACKAGE_FILE: &str = "package.bin";
const MAX_PACKAGE: usize = 256 * 1024 * 1024;
const STATE_SCHEMA: &str = "ctw-update-state/1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StagedState {
    pub schema: String,
    pub dir_name: String,
    pub package_name: String,
    pub channel: String,
    pub target: String,
    pub version: String,
    pub bytes: u64,
    pub sha256: String,
    pub manifest_sha256: String,
    pub receipt: String,
}

#[derive(Debug)]
pub(super) struct ValidatedStage {
    pub state: StagedState,
    pub package: PathBuf,
}

fn io(error: std::io::Error) -> String {
    format!("更新暂存文件读写失败：{error}")
}

fn config_dir(source: &source::Source) -> Result<PathBuf, String> {
    source
        .path
        .as_ref()
        .and_then(|path| path.parent())
        .map(Path::to_path_buf)
        .ok_or_else(|| "未找到更新配置目录，无法安全暂存更新".to_string())
}

fn staging_root(source: &source::Source) -> Result<PathBuf, String> {
    Ok(config_dir(source)?.join(STAGING_DIR))
}

fn state_path(source: &source::Source) -> Result<PathBuf, String> {
    Ok(config_dir(source)?.join(STATE_FILE))
}

fn safe_dir_name(value: &str) -> bool {
    // Match exactly the shape emitted by stage_name. A shared prefix is not
    // sufficient evidence that a directory belongs to this updater.
    let Some(rest) = value.strip_prefix("stage-") else {
        return false;
    };
    let Some((version, suffix)) = rest.split_once('-') else {
        return false;
    };
    let Some((pid, stamp)) = suffix.split_once('-') else {
        return false;
    };
    Version::parse(version).is_ok_and(|v| v.pre.is_empty() && v.build.is_empty())
        && [pid, stamp]
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(io)?;
    use std::io::Write;
    file.write_all(bytes).map_err(io)?;
    file.sync_all().map_err(io)
}

fn read_limited(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let metadata = fs::metadata(path).map_err(io)?;
    if metadata.len() > limit as u64 {
        return Err("更新暂存文件超过大小限制".into());
    }
    fs::read(path).map_err(io)
}

fn stage_dir(root: &Path, name: &str) -> Result<PathBuf, String> {
    if !safe_dir_name(name) {
        return Err("暂存状态目录名无效".into());
    }
    plain(root, true)?;
    plain(&root.join(name), true)?;
    let root = root.canonicalize().map_err(io)?;
    let dir = root.join(name).canonicalize().map_err(io)?;
    if dir.parent() != Some(root.as_path()) || !dir.is_dir() {
        return Err("暂存目录不在可信暂存根目录内".into());
    }
    Ok(dir)
}

fn read_stage_file(dir: &Path, name: &str, limit: usize) -> Result<(PathBuf, Vec<u8>), String> {
    let path = dir.join(name).canonicalize().map_err(io)?;
    if path.parent() != Some(dir) || !path.is_file() {
        return Err(format!("暂存文件不在暂存目录内：{name}"));
    }
    let raw = read_limited(&path, limit)?;
    Ok((path, raw))
}

fn release_matches_manifest(release: &Version, manifest_version: &str) -> Result<(), String> {
    let manifest = Version::parse(manifest_version)
        .map_err(|_| "签名清单中的版本号无效，拒绝暂存".to_string())?;
    if manifest != *release {
        return Err("发布标签与签名清单版本不一致，拒绝暂存".into());
    }
    Ok(())
}

fn stage_name(version: &Version) -> String {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_nanos())
        .unwrap_or_default();
    format!("stage-{version}-{}-{stamp}", std::process::id())
}

// A new stage must not be published between reading and removing the old
// state. Only hold this file during the local commit or cleanup, never while
// fetching assets or checking the health of a restarted application.
#[cfg(windows)]
fn stage_write_guard(root: &Path) -> Result<fs::File, String> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows::Win32::Storage::FileSystem::FILE_FLAG_DELETE_ON_CLOSE;

    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0)
        .open(root.join(".ctw-update-writing"))
        .map_err(|error| format!("无法独占更新暂存目录，请稍后重试：{error}"))
}

fn remove_owned_dir(root: &Path, name: &str) -> Result<(), String> {
    let dir = stage_dir(root, name)?;
    let mut files = Vec::new();
    for entry in fs::read_dir(&dir).map_err(io)? {
        let entry = entry.map_err(io)?;
        if !matches!(
            entry.file_name().to_str(),
            Some(MANIFEST_FILE | SIGNATURE_FILE | PACKAGE_FILE)
        ) {
            return Err("暂存目录含有其他文件，已保留该目录".into());
        }
        plain(&entry.path(), false)?;
        files.push(entry.path());
    }
    for path in files {
        fs::remove_file(path).map_err(io)?;
    }
    fs::remove_dir(dir).map_err(io)
}

pub(super) fn stage(
    source: &source::Source,
    release: &Value,
    current: &Version,
) -> Result<Value, String> {
    stage_with_reader(source, release, current, source::read_bytes)
}

fn stage_with_reader(
    source: &source::Source,
    release: &Value,
    current: &Version,
    mut read: impl FnMut(&str, usize, &str) -> Result<Vec<u8>, String>,
) -> Result<Value, String> {
    source.validate()?;
    if !source.configured() {
        return Err("未配置可信更新公钥，不能暂存更新".into());
    }
    let tag = release
        .get("tag_name")
        .and_then(Value::as_str)
        .ok_or_else(|| "发布信息缺少版本标签".to_string())?;
    let release_version = stable_release_version(tag)?;
    if release_version <= *current {
        return Err("发布版本不高于当前版本，拒绝暂存".into());
    }
    let manifest_asset = source::asset(release, source.manifest_name(), source.feed_url())?;
    let signature_asset = source::asset(release, source.signature_name(), source.feed_url())?;
    let package_asset = source::asset(release, source.package_name(), source.feed_url())?;
    if manifest_asset.size.is_some_and(|size| size > 8 * 1024) {
        return Err("发布签名清单超过大小限制".into());
    }
    if signature_asset.size.is_some_and(|size| size > 16 * 1024) {
        return Err("发布清单签名超过大小限制".into());
    }
    if package_asset
        .size
        .is_some_and(|size| size > super::manifest::MAX_BYTES)
    {
        return Err("发布程序超过允许的 256 MiB 限制".into());
    }

    let manifest_raw = read(&manifest_asset.url, 8 * 1024, "签名清单")?;
    let signature_raw = read(&signature_asset.url, 16 * 1024, "清单签名")?;
    let signature = source::decode_signature(&signature_raw)
        .ok_or_else(|| "清单签名必须是 64 字节二进制或 128 个十六进制字符".to_string())?;
    let key = source.public_key()?;
    let policy = Policy {
        key: &key,
        channel: source.channel(),
        target: source.target(),
        current,
    };
    let authenticated = policy
        .authenticate(&manifest_raw, &signature)
        .map_err(|reason| format!("签名清单校验失败：{reason:?}"))?;
    release_matches_manifest(&release_version, &authenticated.manifest().version)?;
    let payload = read(&package_asset.url, MAX_PACKAGE, "更新程序")?;
    authenticated
        .check_payload(&payload)
        .map_err(|reason| format!("更新程序校验失败：{reason:?}"))?;

    let root = staging_root(source)?;
    fs::create_dir_all(&root).map_err(io)?;
    plain(&root, true)?;
    #[cfg(windows)]
    let _guard = stage_write_guard(&root)?;
    let new_name = stage_name(&release_version);
    let dir = root.join(&new_name);
    fs::create_dir(&dir).map_err(io)?;
    let result = (|| {
        write_new(&dir.join(MANIFEST_FILE), &manifest_raw)?;
        write_new(&dir.join(SIGNATURE_FILE), &signature)?;
        write_new(&dir.join(PACKAGE_FILE), &payload)?;
        let m = authenticated.manifest();
        let state = StagedState {
            schema: STATE_SCHEMA.into(),
            dir_name: new_name.clone(),
            package_name: package_asset.name,
            channel: m.channel.clone(),
            target: m.target.clone(),
            version: m.version.clone(),
            bytes: m.bytes,
            sha256: m.sha256.clone(),
            manifest_sha256: authenticated.raw_digest().to_string(),
            receipt: authenticated
                .receipt()
                .map_err(|reason| format!("无法生成暂存收据：{reason:?}"))?,
        };
        let state_raw = serde_json::to_vec_pretty(&state)
            .map_err(|error| format!("暂存状态无法序列化：{error}"))?;
        replace_file(&state_path(source)?, &state_raw)?;
        Ok::<_, String>(state)
    })();
    match result {
        Ok(state) => {
            let cleanup_error = cleanup_old_stages(&root, &state.dir_name).err();
            Ok(json!({
                "ok": true,
                "staged": true,
                "package_ready": true,
                "version": state.version,
                "bytes": state.bytes,
                "sha256": state.sha256,
                "manifest_sha256": state.manifest_sha256,
                "channel": state.channel,
                "target": state.target,
                "cleanup_pending": cleanup_error.is_some(),
                "cleanup_error": cleanup_error,
                "message": "签名清单和程序摘要均已核对，更新包已安全暂存，可启动独立更新助手完成替换。"
            }))
        }
        Err(error) => {
            let _ = remove_owned_dir(&root, &new_name);
            Err(error)
        }
    }
}

fn cleanup_old_stages(root: &Path, keep: &str) -> Result<(), String> {
    let entries = fs::read_dir(root).map_err(io)?;
    for entry in entries {
        let entry = entry.map_err(io)?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name != keep && safe_dir_name(&name) && entry.file_type().map_err(io)?.is_dir() {
            remove_owned_dir(root, &name)?;
        }
    }
    Ok(())
}

fn read_state(path: &Path) -> Result<StagedState, String> {
    plain(path, false)?;
    let raw = read_limited(path, 64 * 1024)?;
    let state: StagedState =
        serde_json::from_slice(&raw).map_err(|error| format!("暂存状态格式无效：{error}"))?;
    if state.schema != STATE_SCHEMA || !safe_dir_name(&state.dir_name) {
        return Err("暂存状态版本或目录名无效".into());
    }
    Ok(state)
}

pub(super) fn validate_staged(
    source: &source::Source,
    current: &Version,
) -> Result<ValidatedStage, String> {
    let state = read_state(&state_path(source)?)?;
    let root = staging_root(source)?;
    let dir = stage_dir(&root, &state.dir_name)?;
    let (_, manifest_raw) = read_stage_file(&dir, MANIFEST_FILE, 8 * 1024)?;
    let (_, signature_raw) = read_stage_file(&dir, SIGNATURE_FILE, 16 * 1024)?;
    let signature = source::decode_signature(&signature_raw)
        .ok_or_else(|| "暂存清单签名格式无效".to_string())?;
    let key = source.public_key()?;
    let policy = Policy {
        key: &key,
        channel: source.channel(),
        target: source.target(),
        current,
    };
    let authenticated = policy
        .authenticate(&manifest_raw, &signature)
        .map_err(|reason| format!("暂存清单重新验签失败：{reason:?}"))?;
    let (package, payload) = read_stage_file(&dir, PACKAGE_FILE, MAX_PACKAGE)?;
    authenticated
        .check_payload(&payload)
        .map_err(|reason| format!("暂存程序重新校验失败：{reason:?}"))?;
    let m = authenticated.manifest();
    if state.package_name != source.package_name()
        || state.channel != source.channel()
        || state.target != source.target()
        || state.version != m.version
        || state.bytes != m.bytes
        || state.sha256 != m.sha256
        || state.manifest_sha256 != digest(&manifest_raw)
        || state.receipt
            != authenticated
                .receipt()
                .map_err(|reason| format!("暂存收据无效：{reason:?}"))?
    {
        return Err("暂存状态与签名清单不一致".into());
    }
    Ok(ValidatedStage { state, package })
}

pub(super) fn summary(source: &source::Source, current: &Version) -> (Value, Option<String>) {
    let Some(_) = source.path else {
        return (Value::Null, None);
    };
    match validate_staged(source, current) {
        Ok(stage) => (
            json!({
                "version": stage.state.version,
                "bytes": stage.state.bytes,
                "sha256": stage.state.sha256,
                "channel": stage.state.channel,
                "target": stage.state.target,
                "verified": true
            }),
            None,
        ),
        Err(error) if state_path(source).is_ok_and(|path| path.exists()) => {
            (Value::Null, Some(error))
        }
        Err(_) => (Value::Null, None),
    }
}

pub(super) fn install_preflight(stage: &ValidatedStage) -> Value {
    let current = std::env::current_exe().ok();
    let current_ok = current.as_ref().is_some_and(|path| path.is_file());
    let candidate_ok = stage.package.is_file();
    json!({
        "verified": true,
        "candidate_readable": candidate_ok,
        "current_executable_readable": current_ok,
        "candidate": stage.package.display().to_string(),
        "current_executable": current.map(|path| path.display().to_string()),
        "rollback": "替换失败时恢复原程序，成功启动新程序后清理备份",
        "install_enabled": current_ok && candidate_ok,
        "reason": if current_ok && candidate_ok { "已具备独立助手替换条件" } else { "当前程序或暂存包不可读，拒绝替换" }
    })
}

fn helper_name() -> String {
    format!(
        ".ctw-update-helper-{}-{}.exe",
        std::process::id(),
        timestamp()
    )
}

fn timestamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_nanos())
        .unwrap_or_default()
}

fn remove_stale_helpers(parent: &Path) {
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or_default();
        if name.starts_with(".ctw-update-helper-") && name.ends_with(".exe") {
            let _ = fs::remove_file(path);
        }
    }
}

pub(super) fn schedule_install(stage: &ValidatedStage) -> Result<Value, String> {
    let current = std::env::current_exe().map_err(io)?;
    let current = current.canonicalize().map_err(io)?;
    if !current.is_file() || !stage.package.is_file() {
        return Err("当前程序或已验证暂存包不可读，拒绝启动安装助手".into());
    }
    let parent = current
        .parent()
        .ok_or_else(|| "当前程序目录不可用，拒绝启动安装助手".to_string())?;
    remove_stale_helpers(parent);
    let helper = parent.join(helper_name());
    if let Err(error) = fs::copy(&current, &helper) {
        let _ = fs::remove_file(&helper);
        return Err(io(error));
    }
    let launch = (|| -> Result<(), String> {
        let mut command = Command::new(&helper);
        command.args([
            super::UPDATE_HELPER_FLAG,
            &std::process::id().to_string(),
            &current.to_string_lossy(),
            &stage.package.to_string_lossy(),
            &helper.to_string_lossy(),
        ]);
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);
        command
            .spawn()
            .map_err(|error| format!("启动更新助手失败：{error}"))?;
        Ok(())
    })();
    if let Err(error) = launch {
        let _ = fs::remove_file(&helper);
        return Err(error);
    }
    Ok(json!({
        "ok": true,
        "installed": false,
        "installing": true,
        "restarting": true,
        "package_ready": true,
        "staged": true,
        "code": "install_scheduled",
        "preflight": install_preflight(stage),
        "message": "已启动独立更新助手，应用退出后会验签、替换并重新启动。"
    }))
}

fn parse_helper_args(args: &[String]) -> Result<(u32, PathBuf, PathBuf, PathBuf), String> {
    if args.len() != 5 || args.first().map(String::as_str) != Some(super::UPDATE_HELPER_FLAG) {
        return Err("更新助手参数数量或标记无效".into());
    }
    let pid = args[1]
        .parse::<u32>()
        .map_err(|_| "更新助手父进程标识无效".to_string())?;
    if pid == 0 {
        return Err("更新助手父进程标识无效".into());
    }
    let target = PathBuf::from(&args[2]);
    let package = PathBuf::from(&args[3]);
    let helper = PathBuf::from(&args[4]);
    if !target.is_absolute() || !package.is_absolute() || !helper.is_absolute() {
        return Err("更新助手路径必须是绝对路径".into());
    }
    Ok((pid, target, package, helper))
}

#[cfg(windows)]
fn wait_for_parent(pid: u32) -> Result<(), String> {
    use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    };
    let handle = unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            false,
            pid,
        )
    }
    .map_err(|error| format!("无法等待旧程序退出：{error}"))?;
    let result = unsafe { WaitForSingleObject(handle, HELPER_WAIT_MS) };
    unsafe {
        CloseHandle(handle).ok();
    }
    if result == WAIT_OBJECT_0 {
        Ok(())
    } else {
        Err("旧程序未在限定时间内退出，更新助手未替换文件".into())
    }
}

#[cfg(not(windows))]
fn wait_for_parent(_pid: u32) -> Result<(), String> {
    Err("更新助手只支持 Windows".into())
}

fn sync_copy(source: &Path, target: &Path) -> Result<(), String> {
    let mut input = fs::File::open(source).map_err(io)?;
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)
        .map_err(io)?;
    let result = (|| {
        std::io::copy(&mut input, &mut output).map_err(io)?;
        output.sync_all().map_err(io)
    })();
    if result.is_err() {
        let _ = fs::remove_file(target);
    }
    result
}

fn verify_payload_file(path: &Path, state: &StagedState) -> Result<(), String> {
    let bytes = read_limited(path, MAX_PACKAGE)?;
    if bytes.len() as u64 != state.bytes {
        return Err("复制后的更新程序大小与签名清单不一致".into());
    }
    if digest(&bytes) != state.sha256 {
        return Err("复制后的更新程序摘要与签名清单不一致".into());
    }
    Ok(())
}

fn spawn_and_check_health(target: &Path) -> Result<(), String> {
    let mut child = Command::new(target)
        .spawn()
        .map_err(|error| format!("新程序启动失败：{error}"))?;
    let deadline = Instant::now() + HEALTH_WAIT;
    loop {
        match child
            .try_wait()
            .map_err(|error| format!("读取新程序状态失败：{error}"))?
        {
            Some(status) => {
                return Err(format!(
                    "新程序在健康检查窗口内退出：{}",
                    status
                        .code()
                        .map_or_else(|| "异常结束".to_string(), |code| code.to_string())
                ));
            }
            None if Instant::now() >= deadline => return Ok(()),
            None => std::thread::sleep(HEALTH_POLL),
        }
    }
}

fn file_digest(path: &Path) -> Result<ring::digest::Digest, String> {
    use std::io::Read;

    plain(path, false)?;
    let mut file = fs::File::open(path).map_err(io)?;
    let mut hash = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buf = [0u8; 64 * 1024];
    loop {
        let len = file.read(&mut buf).map_err(io)?;
        if len == 0 {
            return Ok(hash.finish());
        }
        hash.update(&buf[..len]);
    }
}

fn verify_original(path: &Path, original: &ring::digest::Digest) -> Result<(), String> {
    if file_digest(path)?.as_ref() != original.as_ref() {
        return Err("旧程序文件与替换前的摘要不一致".into());
    }
    Ok(())
}

fn restore_backup(
    target: &Path,
    backup: &Path,
    original: &ring::digest::Digest,
) -> Result<(), String> {
    // A missing, damaged or locked fallback must not cost us the active file.
    verify_original(backup, original)?;
    fs::rename(backup, target).map_err(io)?;
    verify_original(target, original)
}

struct HelperCleanup(PathBuf);

impl Drop for HelperCleanup {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_file(&self.0) {
            if error.kind() != std::io::ErrorKind::NotFound {
                eprintln!("update helper cleanup failed: {error}");
            }
        }
    }
}

pub(super) fn run_update_helper(args: &[String]) -> Result<(), String> {
    let (parent_pid, target, package, helper) = parse_helper_args(args)?;
    let current_helper = std::env::current_exe()
        .map_err(io)?
        .canonicalize()
        .map_err(io)?;
    let expected_helper = helper.canonicalize().map_err(io)?;
    if current_helper != expected_helper || !helper.is_file() {
        return Err("更新助手身份不匹配".into());
    }
    let target_parent = target
        .parent()
        .ok_or_else(|| "目标程序目录不可用".to_string())?
        .canonicalize()
        .map_err(io)?;
    let helper_parent = helper
        .parent()
        .ok_or_else(|| "更新助手目录不可用".to_string())?
        .canonicalize()
        .map_err(io)?;
    if target_parent != helper_parent
        || target.canonicalize().map_err(io)? == current_helper
        || target.extension().and_then(|value| value.to_str()) != Some("exe")
        || !helper
            .file_name()
            .and_then(|value| value.to_str())
            .is_some_and(|value| {
                value.starts_with(".ctw-update-helper-") && value.ends_with(".exe")
            })
    {
        return Err("更新助手目标不在当前程序目录，拒绝替换".into());
    }
    let _helper_cleanup = HelperCleanup(helper.clone());
    let source = source::load()?;
    let current = Version::parse(env!("CARGO_PKG_VERSION"))
        .map_err(|_| "当前版本号不是有效稳定版本号".to_string())?;
    let stage = validate_staged(&source, &current)?;
    if stage.package.canonicalize().map_err(io)? != package.canonicalize().map_err(io)? {
        return Err("更新助手暂存包与已验证状态不一致".into());
    }
    if !target.is_file() || !package.is_file() {
        return Err("更新助手目标程序或暂存包不可读".into());
    }
    wait_for_parent(parent_pid)?;
    install_staged_files(
        &source,
        &current,
        &stage,
        &package,
        &target,
        spawn_and_check_health,
    )
}

// This is also the offline test boundary. Only the real helper supplies a
// launcher. Both paths reopen the source and authenticate the staged bytes.
fn install_staged_files(
    source: &source::Source,
    current: &Version,
    expected: &ValidatedStage,
    package: &Path,
    target: &Path,
    check_health: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let reopened = source::load_from(source.path.clone())?;
    if reopened.public_key()? != source.public_key()? {
        return Err("更新助手等待期间可信公钥发生变化，拒绝替换".into());
    }
    let stage = validate_staged(&reopened, current)?;
    if stage.state != expected.state
        || stage.package != expected.package
        || stage.package.canonicalize().map_err(io)? != package.canonicalize().map_err(io)?
    {
        return Err("更新助手等待期间暂存包身份发生变化，拒绝替换".into());
    }
    if !target.is_file() || !stage.package.is_file() {
        return Err("更新助手二次校验后目标程序或暂存包不可读".into());
    }
    let parent = target.parent().ok_or("目标程序目录不可用")?;
    let original = file_digest(target)?;
    let mut temp = tempfile::Builder::new()
        .prefix(".ctw-install-")
        .tempfile_in(parent)
        .map_err(io)?;
    std::io::copy(&mut fs::File::open(&stage.package).map_err(io)?, &mut temp).map_err(io)?;
    temp.as_file().sync_all().map_err(io)?;
    verify_payload_file(temp.path(), &stage.state)?;

    // Keep the old file at its normal path up to the single replacement.
    // The independent, synced copy is usable even if the new file is damaged.
    let name = format!(".ctw-backup-{}-{}", std::process::id(), timestamp());
    let backup = parent
        .join(name)
        .with_extension(target.extension().unwrap_or_default());
    sync_copy(target, &backup)?;
    let replaced = verify_original(&backup, &original)
        .and_then(|_| verify_original(target, &original))
        .and_then(|_| {
            temp.persist(target)
                .map(drop)
                .map_err(|error| io(error.error))
        });
    if let Err(error) = replaced {
        if verify_original(target, &original).is_ok() {
            let _ = fs::remove_file(&backup);
        }
        return Err(error);
    }
    let checked = verify_payload_file(target, &stage.state)
        .and_then(|_| check_health(target))
        .and_then(|_| verify_payload_file(target, &stage.state));
    if let Err(error) = checked {
        return match restore_backup(target, &backup, &original) {
            Ok(()) => Err(format!("{error}，已恢复旧程序")),
            Err(rollback_error) => Err(format!(
                "{error}，恢复旧程序失败：{rollback_error}，备份位置：{}",
                backup.display()
            )),
        };
    }
    if let Err(error) = fs::remove_file(&backup) {
        eprintln!("update helper retained rollback backup: {error}");
    }
    if let Err(error) = clear_installed_stage(source, &stage.state) {
        eprintln!("update helper retained staging files: {error}");
    }
    Ok(())
}

fn clear_installed_stage(source: &source::Source, installed: &StagedState) -> Result<(), String> {
    let path = state_path(source)?;
    let root = staging_root(source)?;
    plain(&root, true)?;
    #[cfg(windows)]
    let _guard = stage_write_guard(&root)?;
    // The restarted app can already have staged another version.
    if &read_state(&path)? == installed {
        fs::remove_file(path).map_err(io)?;
        remove_owned_dir(&root, &installed.dir_name)?;
    }
    Ok(())
}

#[cfg(test)]
mod install_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use ring::{
        rand::SystemRandom,
        signature::{Ed25519KeyPair, KeyPair},
    };
    use serde_json::json;

    #[test]
    fn staging_names_are_confined_to_the_owned_root() {
        assert!(safe_dir_name("stage-1.2.3-4-5"));
        assert!(!safe_dir_name("stage-notes"));
        assert!(!safe_dir_name("stage-1.2.3-4-5.extra"));
        assert!(!safe_dir_name("../stage-evil"));
        assert!(!safe_dir_name("stage-evil\\child"));
        assert!(!safe_dir_name("other"));
    }

    #[test]
    fn install_preflight_requires_both_readable_paths() {
        let stage = ValidatedStage {
            state: StagedState {
                schema: STATE_SCHEMA.into(),
                dir_name: "stage-x".into(),
                package_name: "ctw-app.exe".into(),
                channel: "rust".into(),
                target: "windows-x86_64".into(),
                version: "2.0.0".into(),
                bytes: 1,
                sha256: "a".repeat(64),
                manifest_sha256: "b".repeat(64),
                receipt: "r".into(),
            },
            package: PathBuf::from("C:/stage-x/package.bin"),
        };
        let result = install_preflight(&stage);
        assert_eq!(result["verified"], true);
        assert_eq!(result["install_enabled"], false);
        assert!(result["reason"].as_str().unwrap().contains("拒绝"));
    }

    #[test]
    fn signed_payload_round_trip_uses_the_real_manifest_policy() {
        let key = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        let key = Ed25519KeyPair::from_pkcs8(key.as_ref()).unwrap();
        let payload = b"candidate";
        let manifest = json!({
            "schema": super::super::manifest::SCHEMA,
            "product": super::super::manifest::PRODUCT,
            "channel": "rust", "target": "windows-x86_64", "version": "2.0.0",
            "bytes": payload.len(), "sha256": digest(payload)
        });
        let raw = serde_json::to_vec(&manifest).unwrap();
        let policy = Policy {
            key: key.public_key().as_ref(),
            channel: "rust",
            target: "windows-x86_64",
            current: &Version::new(1, 0, 0),
        };
        let auth = policy.authenticate(&raw, key.sign(&raw).as_ref()).unwrap();
        assert!(auth.check_payload(payload).is_ok());
    }

    #[test]
    fn persisted_stage_is_reauthenticated_and_tampering_is_rejected() {
        let key = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        let key = Ed25519KeyPair::from_pkcs8(key.as_ref()).unwrap();
        let payload = b"candidate";
        let manifest = json!({
            "schema": super::super::manifest::SCHEMA,
            "product": super::super::manifest::PRODUCT,
            "channel": "rust",
            "target": "windows-x86_64",
            "version": "2.0.0",
            "bytes": payload.len(),
            "sha256": digest(payload)
        });
        let manifest_raw = serde_json::to_vec(&manifest).unwrap();
        let signature = key.sign(&manifest_raw);
        let current = Version::new(1, 0, 0);
        let policy = Policy {
            key: key.public_key().as_ref(),
            channel: "rust",
            target: "windows-x86_64",
            current: &current,
        };
        let auth = policy
            .authenticate(&manifest_raw, signature.as_ref())
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let source = source::Source {
            config: source::UpdateSourceConfig {
                public_key_hex: Some(
                    key.public_key()
                        .as_ref()
                        .iter()
                        .map(|byte| format!("{byte:02x}"))
                        .collect(),
                ),
                ..source::UpdateSourceConfig::default()
            },
            path: Some(dir.path().join("update_source.json")),
        };
        let root = staging_root(&source).unwrap();
        fs::create_dir_all(&root).unwrap();
        let stage_dir = root.join("stage-2.0.0-10-20");
        fs::create_dir(&stage_dir).unwrap();
        write_new(&stage_dir.join(MANIFEST_FILE), &manifest_raw).unwrap();
        write_new(&stage_dir.join(SIGNATURE_FILE), signature.as_ref()).unwrap();
        write_new(&stage_dir.join(PACKAGE_FILE), payload).unwrap();
        let state = StagedState {
            schema: STATE_SCHEMA.into(),
            dir_name: "stage-2.0.0-10-20".into(),
            package_name: "ctw-app.exe".into(),
            channel: "rust".into(),
            target: "windows-x86_64".into(),
            version: "2.0.0".into(),
            bytes: payload.len() as u64,
            sha256: digest(payload),
            manifest_sha256: digest(&manifest_raw),
            receipt: auth.receipt().unwrap(),
        };
        replace_file(
            &state_path(&source).unwrap(),
            &serde_json::to_vec(&state).unwrap(),
        )
        .unwrap();
        let checked = validate_staged(&source, &current).unwrap();
        assert_eq!(checked.state.version, "2.0.0");
        fs::write(checked.package, b"tampered").unwrap();
        assert!(validate_staged(&source, &current).is_err());
    }

    #[test]
    fn release_tag_must_match_the_signed_manifest_version() {
        let release = Version::new(2, 0, 0);
        assert!(release_matches_manifest(&release, "2.0.0").is_ok());
        assert!(release_matches_manifest(&release, "2.0.1").is_err());
        assert!(release_matches_manifest(&release, "2.0.0-dev").is_err());
    }

    #[test]
    fn state_replacement_keeps_the_previous_file_until_commit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(STATE_FILE);
        fs::write(&path, b"old-state").unwrap();
        replace_file(&path, b"new-state").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new-state");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn state_replacement_rejects_a_directory_without_removing_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(STATE_FILE);
        fs::create_dir(&path).unwrap();
        assert!(replace_file(&path, b"new-state").is_err());
        assert!(path.is_dir());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn copied_candidate_must_still_match_the_signed_digest() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source.bin");
        let target = dir.path().join("target.bin");
        let payload = b"candidate-payload";
        fs::write(&source, payload).unwrap();
        let state = StagedState {
            schema: STATE_SCHEMA.into(),
            dir_name: "stage-test".into(),
            package_name: "ctw-app.exe".into(),
            channel: "rust".into(),
            target: "windows-x86_64".into(),
            version: "2.0.0".into(),
            bytes: payload.len() as u64,
            sha256: digest(payload),
            manifest_sha256: "a".repeat(64),
            receipt: "receipt".into(),
        };
        sync_copy(&source, &target).unwrap();
        verify_payload_file(&target, &state).unwrap();
        fs::write(&target, b"tampered").unwrap();
        assert!(verify_payload_file(&target, &state).is_err());
    }
}
