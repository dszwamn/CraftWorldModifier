use semver::Version;
use serde_json::{json, Value};

mod feed;
mod health;
mod http;
mod manifest;
mod package;
#[cfg(test)]
mod rehearsal;
mod source;

const API_URL: &str = "https://api.github.com/repos/dszwamn/CraftWorldModifier/releases/latest";
const RELEASE_PAGE: &str = "https://github.com/dszwamn/CraftWorldModifier/releases";
const RELEASE_LATEST: &str = "https://github.com/dszwamn/CraftWorldModifier/releases/latest";
const CHANNEL: &str = "rust";
const CHANNEL_MESSAGE: &str = "自动安装需要独立发布并签名的 Rust 更新包。";
pub(super) const UPDATE_HELPER_FLAG: &str = "--ctw-update-helper";

fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

// Publish either JSON file in one same-directory rename. A failed write or
// sync must leave the previous configuration or staging record in place.
fn replace_file(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;

    let parent = path.parent().ok_or("更新文件目录无效")?;
    match std::fs::symlink_metadata(path) {
        Ok(_) => crate::save_snapshots::plain(path, false)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("读取更新文件信息失败：{error}")),
    }
    let mut temp = tempfile::NamedTempFile::new_in(parent)
        .map_err(|error| format!("创建更新临时文件失败：{error}"))?;
    temp.write_all(bytes)
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|error| format!("写入更新临时文件失败：{error}"))?;
    temp.persist(path)
        .map_err(|error| format!("替换更新文件失败：{error}"))?;
    Ok(())
}

fn stable_release_version(tag: &str) -> Result<Version, String> {
    let trimmed = tag.trim();
    if tag != trimmed || trimmed.len() > 64 {
        return Err("发布版本号格式无效".into());
    }
    let value = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let parsed = Version::parse(value).map_err(|_| "GitHub 发布标签不是有效稳定版本号")?;
    if !parsed.pre.is_empty() || !parsed.build.is_empty() {
        return Err("GitHub 发布标签不是稳定版本号".into());
    }
    Ok(parsed)
}

fn release_result(release: &Value) -> Result<Value, String> {
    release_result_for_source(
        release,
        &source::Source {
            config: source::UpdateSourceConfig::default(),
            path: None,
        },
    )
}

fn release_result_for_source(release: &Value, source: &source::Source) -> Result<Value, String> {
    source.validate()?;
    if ["draft", "prerelease"]
        .iter()
        .any(|k| release.get(*k).is_some_and(|v| v != false))
    {
        return Err("此发布不是正式版".into());
    }
    let tag = release
        .get("tag_name")
        .and_then(Value::as_str)
        .filter(|tag| !tag.is_empty())
        .ok_or("GitHub 未返回发布标签")?;
    if let Some(channel) = release.get("channel").and_then(Value::as_str) {
        if channel.trim() != source.channel() {
            return Err("GitHub 发布渠道与 Rust 渠道不匹配".into());
        }
    }
    if let Some(target) = release.get("target").and_then(Value::as_str) {
        if target.trim() != source.target() {
            return Err("GitHub 发布目标平台与当前平台不匹配".into());
        }
    }
    let latest = stable_release_version(tag)?;
    let current = Version::parse(version()).map_err(|_| "当前版本号不是有效稳定版本号")?;
    let package_available = source.configured()
        && source::asset(release, source.manifest_name(), source.feed_url()).is_ok()
        && source::asset(release, source.signature_name(), source.feed_url()).is_ok()
        && source::asset(release, source.package_name(), source.feed_url()).is_ok();
    let newer = latest > current;
    Ok(json!({
        "ok": true,
        "available": package_available && newer,
        "package_ready": package_available && newer,
        "package_available": package_available,
        "trust": source.trust_status(),
        "current_version": version(),
        "latest_version": latest.to_string(),
        "reference_is_newer": newer,
        "version_state": if newer {"newer"} else if latest==current {"current"} else {"ahead"},
        "official_feed":source.official(),
        "channel": source.channel(),
        "target": source.target(),
        "reference_release": {
            "tag": tag,
            "published_at": release.get("published_at"),
            "notes": release.get("body").and_then(Value::as_str).unwrap_or(""),
        },
        "release_page": RELEASE_LATEST,
        "message": if !newer {
            if latest==current {"已是最新版本。"}else{"本机版本高于当前发布版，无需更新。"}
        } else if package_available {
            "已找到安装包，下载后将核对发布签名和文件内容。"
        } else if !source.configured() {
            "当前更新源未配置可信公钥，可前往发布页手动下载。"
        } else {
            "此版本暂未提供完整的签名更新包，可前往发布页手动下载。"
        }
    }))
}

pub(super) fn prepare_window() -> Result<bool, String> {
    health::prepare()
}

#[tauri::command(rename_all = "snake_case")]
pub(super) fn update_window_ready(
    window: tauri::WebviewWindow,
    ui_version: String,
) -> Result<&'static str, String> {
    health::confirm(window, &ui_version)
}

pub(super) fn get_update_info_snapshot() -> Value {
    update_info_for(source::load())
}

fn update_info_for(loaded: Result<source::Source, String>) -> Value {
    let source = match loaded {
        Ok(source) => source,
        Err(error) => {
            return json!({
                "ok": false,
                "current_version": version(),
                "channel": CHANNEL,
                "package_ready": false,
                "trust": {"configured": false},
                "error": error,
            });
        }
    };
    let current = Version::parse(version()).ok();
    let (staged, staged_error) = current
        .as_ref()
        .map(|current| package::summary(&source, current))
        .unwrap_or((Value::Null, Some("当前版本号无效".into())));
    json!({
        "ok": true,
        "app": "crafttheworld-modifier-rust",
        "current_version": version(),
        "version": version(),
        "channel": source.channel(),
        "target": source.target(),
        "release_page": RELEASE_LATEST,
        "feed_url": source.feed_url(),
        "trust": source.trust_status(),
        "staged": staged,
        "staged_error": staged_error,
        "package_ready": staged != Value::Null,
        "message": if source.builtin() { "内置发布公钥可用。" } else if source.configured() { "已读取自定义公钥。" } else { CHANNEL_MESSAGE },
    })
}

#[tauri::command]
pub(super) async fn get_update_info() -> Value {
    match tauri::async_runtime::spawn_blocking(get_update_info_snapshot).await {
        Ok(value) => value,
        Err(error) => json!({
            "ok": false,
            "current_version": version(),
            "package_ready": false,
            "error": format!("更新状态读取任务失败：{error}"),
        }),
    }
}

#[tauri::command]
pub(super) async fn check_for_update() -> Value {
    match tauri::async_runtime::spawn_blocking(|| {
        let source = source::load()?;
        let release = feed::latest(&source)?;
        let mut result = release_result_for_source(&release.data, &source)?;
        result["checked_at"] = json!(feed::epoch());
        result["checked_via"] = json!(release.via);
        result["notice"] = json!(release.notice);
        result["retry_at"] = json!(release.retry_at);
        Ok::<Value, String>(result)
    })
    .await
    {
        Ok(Ok(value)) => value,
        Ok(Err(error)) => json!({"ok": false, "error": error, "available": false}),
        Err(error) => json!({"ok": false, "error": error.to_string(), "available": false}),
    }
}

#[tauri::command]
pub(super) fn reset_update_source() -> Value {
    match source::use_official() {
        Ok(()) => get_update_info_snapshot(),
        Err(error) => json!({"ok":false,"error":error}),
    }
}

#[tauri::command(rename_all = "snake_case")]
pub(super) fn save_update_source_config(
    feed_url: Option<String>,
    public_key_hex: String,
    manifest_asset: Option<String>,
    signature_asset: Option<String>,
    package_asset: Option<String>,
) -> Value {
    let config = source::UpdateSourceConfig {
        feed_url: feed_url
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty()),
        public_key_hex: Some(public_key_hex.trim().to_string()),
        manifest_asset: manifest_asset
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty()),
        signature_asset: signature_asset
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty()),
        package_asset: package_asset
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty()),
        ..source::UpdateSourceConfig::default()
    };
    match source::save(config) {
        Ok(source) => json!({
            "ok": true,
            "trust": source.trust_status(),
            "feed_url": source.feed_url(),
            "channel": source.channel(),
            "target": source.target(),
            "message": "可信更新源配置已保存。联网检查后才会开放签名包暂存。"
        }),
        Err(error) => json!({"ok": false, "error": error}),
    }
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn stage_update(expected_version: String, channel: String, target: String) -> Value {
    stage_update_with(source::load(), |source, current| {
        if channel != source.channel() || target != source.target() {
            return Err("更新渠道或平台已变化，请重新检查".into());
        }
        let release = feed::latest(&source)?.data;
        let report = release_result_for_source(&release, source)?;
        if report["package_ready"] != true || report["latest_version"] != expected_version {
            return Err("发布内容已变化，请重新检查更新".into());
        }
        package::stage(source, &release, current)
    })
}

fn stage_update_with(
    loaded: Result<source::Source, String>,
    fetch_and_stage: impl FnOnce(&source::Source, &Version) -> Result<Value, String>,
) -> Value {
    let result = (|| {
        let source = loaded?;
        let current =
            Version::parse(version()).map_err(|_| "当前版本号不是有效稳定版本号".to_string())?;
        if !source.configured() {
            return Err(
                "未配置可信更新公钥，不能暂存更新。请配置 update_source.json 的 public_key_hex。"
                    .into(),
            );
        }
        fetch_and_stage(&source, &current)
    })();
    match result {
        Ok(value) => value,
        Err(error) => json!({
            "ok": false,
            "staged": null,
            "package_ready": false,
            "installed": false,
            "read_only": true,
            "code": "stage_rejected",
            "channel": CHANNEL,
            "error": error,
        }),
    }
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn apply_staged_update(
    app: tauri::AppHandle,
    expected_version: String,
    expected_sha256: String,
) -> Value {
    match apply_staged_update_result(source::load(), |stage| {
        require_selected_package(
            &stage.state.version,
            &stage.state.sha256,
            &expected_version,
            &expected_sha256,
        )?;
        package::schedule_install(stage)
    }) {
        Ok(mut value) => {
            value["restarting"] = Value::Bool(true);
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(250));
                app.exit(0);
            });
            value
        }
        Err(error) => json!({
            "ok": false,
            "installed": false,
            "package_ready": false,
            "staged": null,
            "read_only": true,
            "code": "staged_invalid",
            "channel": CHANNEL,
            "error": format!("没有可安装的已验证暂存包：{error}"),
        }),
    }
}

fn require_selected_package(
    version: &str,
    sha256: &str,
    expected_version: &str,
    expected_sha256: &str,
) -> Result<(), String> {
    if version != expected_version || sha256 != expected_sha256 {
        return Err("暂存包已变化，请重新核对版本后再应用".into());
    }
    Ok(())
}

fn apply_staged_update_result(
    loaded: Result<source::Source, String>,
    schedule: impl FnOnce(&package::ValidatedStage) -> Result<Value, String>,
) -> Result<Value, String> {
    let source = loaded?;
    let current = Version::parse(version()).map_err(|_| "当前版本号不是有效稳定版本号")?;
    let stage = package::validate_staged(&source, &current)?;
    schedule(&stage).map_err(|error| format!("安装助手启动失败：{error}"))
}

/// Entry point for the short-lived installer process. It runs before Tauri is
/// initialized, so the old executable can be renamed after the parent exits.
pub(super) fn run_update_helper(args: &[String]) -> i32 {
    match package::run_update_helper(args) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("update helper failed: {error}");
            1
        }
    }
}

/// No input paths, payloads or trust roots cross the WebView boundary.
#[cfg(test)]
pub(super) fn rehearse_update() -> Value {
    rehearsal::run().unwrap_or_else(|error| {
        json!({
            "ok":false, "error":error, "installed":false,"package_ready":false
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approval_is_bound_to_both_version_and_verified_package() {
        let old = "a".repeat(64);
        let new = "b".repeat(64);
        assert!(require_selected_package("2.0.0", &new, "2.0.0", &new).is_ok());
        assert!(require_selected_package("2.0.0", &new, "2.0.0", &old).is_err());
        assert!(require_selected_package("2.0.1", &new, "2.0.0", &new).is_err());
    }

    #[test]
    fn newer_notice_does_not_authorize_an_unsigned_installer() {
        let result = release_result(&json!({
            "tag_name": "v9.0.0",
            "assets": [{"name": "CraftWorldModifier.exe"}],
        }))
        .unwrap();
        assert_eq!(result["reference_release"]["tag"], "v9.0.0");
        assert_eq!(result["latest_version"], "9.0.0");
        assert_eq!(result["reference_is_newer"], true);
        assert_eq!(result["channel"], CHANNEL);
        assert_eq!(result["available"], false);
        assert_eq!(result["package_ready"], false);
        let action = stage_update_with(source::load_from(None), |_, _| panic!("unexpected fetch"));
        assert_eq!(action["ok"], false);
    }

    #[test]
    fn reference_release_rejects_unstable_or_wrong_channel_metadata() {
        assert!(release_result(&json!({"tag_name": "v1.2.0-beta.1"})).is_err());
        assert!(release_result(&json!({
            "tag_name": "v1.2.1",
            "channel": "preview"
        }))
        .is_err());
    }

    #[test]
    fn disabled_staging_has_no_install_side_effects_or_path() {
        let action = stage_update_with(source::load_from(None), |_, _| panic!("unexpected fetch"));
        assert_eq!(action["ok"], false);
        assert_eq!(action["read_only"], true);
        assert_eq!(action["installed"], false);
        assert_eq!(action["package_ready"], false);
        assert_eq!(action["staged"], Value::Null);
        assert_eq!(action["channel"], CHANNEL);
        assert!(action.get("path").is_none());
        assert!(action.get("stage_dir").is_none());
    }
}
