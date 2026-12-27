//! Trusted update settings. Only the built-in repository inherits the publisher
//! verification key. Custom feeds always require their own explicit key.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

const CONFIG_NAME: &str = "update_source.json";
const OFFICIAL_KEY: &str = include_str!("official-key.hex");
const DEFAULT_CHANNEL: &str = "rust";
const DEFAULT_TARGET: &str = "windows-x86_64";
const DEFAULT_MANIFEST: &str = "ctw-app.manifest.json";
const DEFAULT_SIGNATURE: &str = "ctw-app.manifest.sig";
const DEFAULT_PACKAGE: &str = "ctw-app.exe";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct UpdateSourceConfig {
    pub feed_url: Option<String>,
    pub channel: Option<String>,
    pub target: Option<String>,
    pub public_key_hex: Option<String>,
    pub manifest_asset: Option<String>,
    pub signature_asset: Option<String>,
    pub package_asset: Option<String>,
}

#[derive(Debug, Clone)]
pub(super) struct Source {
    pub config: UpdateSourceConfig,
    pub path: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub(super) struct Asset {
    pub name: String,
    pub url: String,
    pub size: Option<u64>,
}

impl Source {
    pub fn channel(&self) -> &str {
        self.config.channel.as_deref().unwrap_or(DEFAULT_CHANNEL)
    }

    pub fn target(&self) -> &str {
        self.config.target.as_deref().unwrap_or(DEFAULT_TARGET)
    }

    pub fn feed_url(&self) -> &str {
        self.config.feed_url.as_deref().unwrap_or(super::API_URL)
    }

    pub fn manifest_name(&self) -> &str {
        self.config
            .manifest_asset
            .as_deref()
            .unwrap_or(DEFAULT_MANIFEST)
    }

    pub fn signature_name(&self) -> &str {
        self.config
            .signature_asset
            .as_deref()
            .unwrap_or(DEFAULT_SIGNATURE)
    }

    pub fn package_name(&self) -> &str {
        self.config
            .package_asset
            .as_deref()
            .unwrap_or(DEFAULT_PACKAGE)
    }

    pub fn official(&self) -> bool {
        self.feed_url() == super::API_URL
    }

    pub fn builtin(&self) -> bool {
        self.official() && self.config.public_key_hex.is_none() && self.path.is_some()
    }

    fn verification_key(&self) -> Option<&str> {
        self.config
            .public_key_hex
            .as_deref()
            .or_else(|| self.builtin().then_some(OFFICIAL_KEY))
    }

    pub fn configured(&self) -> bool {
        self.verification_key()
            .is_some_and(|key| !key.trim().is_empty())
    }

    pub fn public_key(&self) -> Result<Vec<u8>, String> {
        let key = self.verification_key().ok_or("未配置更新签名公钥")?;
        let bytes = decode_hex(key.trim()).ok_or("更新签名公钥应为 64 个十六进制字符")?;
        if bytes.len() != 32 {
            return Err("更新签名公钥应为 32 字节".into());
        }
        Ok(bytes)
    }

    pub fn config_path_string(&self) -> Option<String> {
        self.path.as_ref().map(|path| path.display().to_string())
    }

    pub fn trust_status(&self) -> Value {
        let configured = self.configured();
        serde_json::json!({
            "configured": configured,
            "builtin": self.builtin(),
            "official_feed": self.official(),
            "config_path": self.config_path_string(),
            "channel": self.channel(),
            "target": self.target(),
            "reason": if self.builtin() {"使用内置发布公钥"} else if configured { "已读取本地可信公钥配置" } else { "尚未配置可信更新公钥，暂存和安装保持关闭" },
        })
    }

    pub fn validate(&self) -> Result<(), String> {
        validate_https_url(self.feed_url(), "更新源")?;
        if self.channel().trim().is_empty() || self.target().trim().is_empty() {
            return Err("更新渠道和目标平台不能为空".into());
        }
        for (label, value) in [
            ("清单资产名", self.manifest_name()),
            ("签名资产名", self.signature_name()),
            ("程序资产名", self.package_name()),
        ] {
            if value.is_empty()
                || value.len() > 128
                || value == "."
                || value == ".."
                || !value
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
            {
                return Err(format!("{label}包含非法路径"));
            }
        }
        if self.configured() {
            let key = self.public_key()?;
            if key.len() != 32 {
                return Err("更新签名公钥长度必须是 32 字节".into());
            }
        }
        Ok(())
    }
}

pub(super) fn load() -> Result<Source, String> {
    load_from(config_path())
}

fn read_config(path: &Path) -> Result<UpdateSourceConfig, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            serde_json::from_str(&text).map_err(|error| format!("更新源配置格式无效：{error}"))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(UpdateSourceConfig::default())
        }
        Err(error) => Err(format!("读取更新源配置失败：{error}")),
    }
}

pub(super) fn load_from(path: Option<PathBuf>) -> Result<Source, String> {
    let config = path
        .as_deref()
        .map(read_config)
        .transpose()?
        .unwrap_or_default();
    let source = Source { config, path };
    source.validate()?;
    Ok(source)
}

pub(super) fn save(config: UpdateSourceConfig) -> Result<Source, String> {
    let path = config_path().ok_or_else(|| "无法确定更新配置目录".to_string())?;
    save_at(path, config)
}

pub(super) fn save_at(path: PathBuf, mut config: UpdateSourceConfig) -> Result<Source, String> {
    // The settings dialog only edits the feed and key. Keep fields omitted
    // by that dialog, but never substitute an old key for a missing new one.
    let previous = read_config(&path)?;
    config.feed_url = config.feed_url.or(previous.feed_url);
    config.channel = config.channel.or(previous.channel);
    config.target = config.target.or(previous.target);
    config.manifest_asset = config.manifest_asset.or(previous.manifest_asset);
    config.signature_asset = config.signature_asset.or(previous.signature_asset);
    config.package_asset = config.package_asset.or(previous.package_asset);
    let source = Source {
        config,
        path: Some(path.clone()),
    };
    source.validate()?;
    if source.config.public_key_hex.is_none() || !source.configured() {
        return Err("必须填写可信 Ed25519 公钥，才能保存更新源配置".into());
    }
    let parent = path
        .parent()
        .ok_or_else(|| "更新配置目录无效".to_string())?;
    std::fs::create_dir_all(parent).map_err(|error| format!("创建更新配置目录失败：{error}"))?;
    let bytes = serde_json::to_vec_pretty(&source.config)
        .map_err(|error| format!("更新配置无法序列化：{error}"))?;
    super::replace_file(&path, &bytes)?;
    Ok(source)
}

pub(super) fn config_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("CTW_UPDATE_SOURCE_CONFIG") {
        return Some(PathBuf::from(path));
    }
    let base = std::env::var_os("LOCALAPPDATA")?;
    Some(
        PathBuf::from(base)
            .join("CraftWorldModifier")
            .join("config")
            .join(CONFIG_NAME),
    )
}

pub(super) fn use_official() -> Result<(), String> {
    let path = config_path().ok_or("无法确定更新配置目录")?;
    if path.try_exists().map_err(|e| e.to_string())? {
        super::replace_file(&path, b"{}\n")?;
    }
    Ok(())
}

pub(super) fn asset(release: &Value, name: &str, feed_url: &str) -> Result<Asset, String> {
    let assets = release
        .get("assets")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("发布中缺少资产列表：{name}"))?;
    let mut matching = assets.iter().filter(|item| {
        item.get("name")
            .and_then(Value::as_str)
            .is_some_and(|value| value == name)
    });
    let item = matching
        .next()
        .ok_or_else(|| format!("发布中缺少资产：{name}"))?;
    if matching.next().is_some() {
        return Err(format!("发布中存在重复资产名：{name}"));
    }
    let url = item
        .get("browser_download_url")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("发布资产缺少下载地址：{name}"))?;
    let file = super::http::https(url)?;
    let feed = super::http::https(feed_url)?;
    if feed_url == super::API_URL {
        let tag = release
            .get("tag_name")
            .and_then(Value::as_str)
            .ok_or("缺少发布标签")?;
        super::stable_release_version(tag)?;
        if url != super::feed::asset_url(tag, name) {
            return Err(format!("下载地址不属于本仓库的对应版本：{name}"));
        }
    } else if file.origin() != feed.origin() {
        return Err(format!("发布资产与自定义更新源不同源：{name}"));
    }
    if item
        .get("state")
        .and_then(Value::as_str)
        .is_some_and(|s| s != "uploaded")
    {
        return Err(format!("发布附件仍在上传：{name}"));
    }
    Ok(Asset {
        name: name.to_string(),
        url: url.to_string(),
        size: item.get("size").and_then(Value::as_u64),
    })
}

pub(super) fn decode_signature(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() == 64 {
        return Some(bytes.to_vec());
    }
    let text = std::str::from_utf8(bytes).ok()?.trim();
    let text = text.strip_prefix("0x").unwrap_or(text);
    let decoded = decode_hex(text)?;
    (decoded.len() == 64).then_some(decoded)
}

fn decode_hex(value: &str) -> Option<Vec<u8>> {
    if value.len() % 2 != 0 {
        return None;
    }
    let mut result = Vec::with_capacity(value.len() / 2);
    let bytes = value.as_bytes();
    for pair in bytes.chunks_exact(2) {
        let high = (pair[0] as char).to_digit(16)? as u8;
        let low = (pair[1] as char).to_digit(16)? as u8;
        result.push(high << 4 | low);
    }
    Some(result)
}

fn validate_https_url(url: &str, label: &str) -> Result<(), String> {
    super::http::https(url)
        .map(|_| ())
        .map_err(|e| format!("{label}无效，{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_a_key_preserves_existing_feed_policy_and_custom_asset_names() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CONFIG_NAME);
        let mut expected = UpdateSourceConfig {
            feed_url: Some("https://updates.invalid/feed".into()),
            channel: Some("rust".into()),
            target: Some("windows-x86_64".into()),
            public_key_hex: Some("11".repeat(32)),
            manifest_asset: Some("custom.json".into()),
            signature_asset: Some("custom.sig".into()),
            package_asset: Some("custom.txt".into()),
        };
        std::fs::write(&path, serde_json::to_vec(&expected).unwrap()).unwrap();
        expected.public_key_hex = Some("22".repeat(32));
        save_at(
            path.clone(),
            UpdateSourceConfig {
                public_key_hex: expected.public_key_hex.clone(),
                ..Default::default()
            },
        )
        .unwrap();
        let saved = load_from(Some(path)).unwrap();
        assert_eq!(
            serde_json::to_value(saved.config).unwrap(),
            serde_json::to_value(expected).unwrap()
        );
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn invalid_new_key_or_unreadable_old_config_leaves_original_bytes_intact() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CONFIG_NAME);
        let valid = UpdateSourceConfig {
            public_key_hex: Some("11".repeat(32)),
            ..Default::default()
        };
        let original = serde_json::to_vec(&valid).unwrap();
        std::fs::write(&path, &original).unwrap();
        for key in [None, Some("abcd".into())] {
            let bad = UpdateSourceConfig {
                public_key_hex: key,
                ..Default::default()
            };
            assert!(save_at(path.clone(), bad).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), original);
        }
        std::fs::write(&path, b"{partial").unwrap();
        assert!(save_at(path.clone(), valid).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"{partial");
    }

    #[test]
    fn custom_source_never_inherits_publishers_key() {
        let source = Source {
            config: UpdateSourceConfig {
                feed_url: Some("https://updates.invalid/latest".into()),
                ..Default::default()
            },
            path: Some(PathBuf::from("C:/config/update_source.json")),
        };
        assert!(!source.configured());
        assert_eq!(source.trust_status()["configured"], false);
        assert!(source.public_key().is_err());
        assert!(source.validate().is_ok());
    }

    #[test]
    fn trusted_key_and_asset_names_are_validated() {
        let source = Source {
            config: UpdateSourceConfig {
                feed_url: Some("https://github.com/example/releases/latest".into()),
                public_key_hex: Some("11".repeat(32)),
                ..UpdateSourceConfig::default()
            },
            path: None,
        };
        assert_eq!(source.public_key().unwrap().len(), 32);
        assert!(source.validate().is_ok());
        let bad = Source {
            config: UpdateSourceConfig {
                manifest_asset: Some("../manifest.json".into()),
                ..source.config.clone()
            },
            path: None,
        };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn signatures_accept_raw_or_hex_and_asset_host_must_match_feed() {
        let raw = vec![7u8; 64];
        assert_eq!(decode_signature(&raw), Some(raw.clone()));
        assert_eq!(decode_signature("07".repeat(64).as_bytes()), Some(raw));
        let release = serde_json::json!({"assets":[{
            "name":"pkg", "browser_download_url":"https://github.com/example/pkg"
        }]});
        assert!(asset(&release, "pkg", "https://github.com/example/releases").is_ok());
        assert!(asset(&release, "pkg", "https://evil.example/releases").is_err());
    }
}
