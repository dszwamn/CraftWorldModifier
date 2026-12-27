//! Release discovery. The official feed is bound to one GitHub repository.
//! A web-page fallback can announce a stable version even with no signed files.
use super::{
    http::{https, Http, Response, Transport},
    source::Source,
    stable_release_version, version, RELEASE_PAGE,
};
use dom_query::Document;
use semver::Version;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const META_LIMIT: usize = 2 * 1024 * 1024;
const PAGE_LIMIT: usize = 4 * 1024 * 1024;
const REPO_ASSETS: &str = "/github-production-release-asset/1342294970/";
static RETRY_AFTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
pub(super) struct Release {
    pub data: Value,
    pub via: &'static str,
    pub notice: String,
    pub retry_at: u64,
}

pub(super) fn asset_url(tag: &str, name: &str) -> String {
    format!("{RELEASE_PAGE}/download/{tag}/{name}")
}

pub(super) fn epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn github_absolute(value: &str) -> String {
    if value.starts_with('/') && !value.starts_with("//") {
        format!("https://github.com{value}")
    } else {
        value.to_owned()
    }
}

fn tag_at(location: &str) -> Result<String, String> {
    let link = github_absolute(location);
    let tag = link
        .strip_prefix(&format!("{RELEASE_PAGE}/tag/"))
        .ok_or("最新版本链接不属于本仓库")?;
    stable_release_version(tag)?;
    Ok(tag.to_owned())
}

fn redirect(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

fn status_message(status: u16) -> String {
    match status {
        403 | 429 => format!("服务暂时限制访问（HTTP {status}）"),
        404 => "未找到对应的发布内容（HTTP 404）".into(),
        500..=599 => format!("更新服务暂时不可用（HTTP {status}）"),
        _ => format!("服务器返回 HTTP {status}"),
    }
}

fn next_location(url: &str, location: &str, official_download: bool) -> Result<String, String> {
    let start = https(url)?;
    let target = start.join(location).map_err(|_| "更新地址跳转无效")?;
    let checked = https(target.as_str())?;
    if official_download {
        // The first URL was already matched exactly to the tag and filename.
        // GitHub serves the bytes at a signed, repository-specific CDN path.
        if checked.port().is_some()
            || !matches!(
                checked.host_str(),
                Some("release-assets.githubusercontent.com" | "objects.githubusercontent.com")
            )
            || !checked.path().starts_with(REPO_ASSETS)
        {
            return Err("下载跳转不属于本项目的 GitHub 发布附件".into());
        }
    } else if start.origin() != checked.origin() {
        return Err("自定义更新源不能跳转到其他站点".into());
    }
    Ok(checked.to_string())
}

fn follow(
    client: &impl Transport,
    first: &str,
    limit: usize,
    official_download: bool,
) -> Result<Response, String> {
    let mut url = first.to_owned();
    for _ in 0..=3 {
        let response = client.get(&url, limit)?;
        if !redirect(response.status) {
            return Ok(response);
        }
        let location = response.location.ok_or("服务器没有提供跳转地址")?;
        url = next_location(&url, &location, official_download)?;
    }
    Err("更新服务器跳转次数过多".into())
}

pub(super) fn read_asset(
    source: &Source,
    url: &str,
    limit: usize,
    label: &str,
) -> Result<Vec<u8>, String> {
    let response = follow(&Http, url, limit, source.official())
        .map_err(|e| format!("{label}下载失败，{e}"))?;
    if response.status != 200 {
        return Err(format!(
            "{label}下载失败，{}",
            status_message(response.status)
        ));
    }
    Ok(response.body)
}

fn page_notes(body: &[u8]) -> String {
    let Ok(html) = std::str::from_utf8(body) else {
        return String::new();
    };
    let doc = Document::from(html);
    // Keep text only. Do not pass remote HTML or navigation targets to the UI.
    let mut lines = Vec::new();
    for node in doc
        .select(".markdown-body p, .markdown-body li, .markdown-body h2, .markdown-body h3")
        .iter()
        .take(60)
    {
        let line = node.text().split_whitespace().collect::<Vec<_>>().join(" ");
        if !line.is_empty() && lines.last() != Some(&line) {
            lines.push(line);
        }
    }
    lines.join("\n").chars().take(12000).collect()
}

fn public_files(body: &[u8], tag: &str, source: &Source) -> Vec<Value> {
    let Ok(html) = std::str::from_utf8(body) else {
        return Vec::new();
    };
    let expected = [
        source.manifest_name(),
        source.signature_name(),
        source.package_name(),
    ];
    let doc = Document::from(html);
    let mut files = Vec::new();
    for node in doc.select("a[href]").iter() {
        let Some(href) = node.attr("href") else {
            continue;
        };
        let url = github_absolute(&href);
        if let Some(name) = expected.iter().find(|n| asset_url(tag, n) == url) {
            files.push(json!({"name":name,"browser_download_url":url,"state":"uploaded"}));
        }
    }
    files
}

fn page_release(
    source: &Source,
    http: &impl Transport,
    notice: String,
    until: u64,
) -> Result<Release, String> {
    let landing = http.get(&format!("{RELEASE_PAGE}/latest"), PAGE_LIMIT)?;
    let (tag, notes) = if redirect(landing.status) {
        let tag = tag_at(
            landing
                .location
                .as_deref()
                .ok_or("GitHub 发布页缺少版本地址")?,
        )?;
        // The redirect is enough to report the version; unavailable notes
        // must not turn a successful version check into "already up to date".
        let content = http
            .get(&format!("{RELEASE_PAGE}/tag/{tag}"), PAGE_LIMIT)
            .ok()
            .filter(|page| page.status == 200)
            .map(|page| page_notes(&page.body))
            .unwrap_or_default();
        (tag, content)
    } else if landing.status == 200 {
        let html = std::str::from_utf8(&landing.body).map_err(|_| "GitHub 发布页编码无效")?;
        let page = Document::from(html);
        let location = page
            .select("head meta[property='og:url']")
            .attr("content")
            .ok_or("GitHub 发布页没有版本标签")?;
        (tag_at(&location)?, page_notes(&landing.body))
    } else {
        return Err(status_message(landing.status));
    };
    let newer = stable_release_version(&tag)?
        > Version::parse(version()).map_err(|_| "无法识别本机版本")?;
    let files = if newer && source.configured() {
        http.get(&format!("{RELEASE_PAGE}/expanded_assets/{tag}"), META_LIMIT)
            .ok()
            .filter(|r| r.status == 200)
            .map(|r| public_files(&r.body, &tag, source))
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    Ok(Release {
        data: json!({"tag_name":tag,"body":notes,"assets":files}),
        via: "github_page",
        notice,
        retry_at: until,
    })
}

fn retry_time(response: &Response, now: u64) -> u64 {
    let retry = response.retry_after.unwrap_or(0);
    let reset = if response.remaining == Some(0) {
        response.reset.unwrap_or(0)
    } else {
        0
    };
    reset
        .max(now.saturating_add(retry))
        .clamp(now.saturating_add(60), now.saturating_add(24 * 3600))
}

fn discover(
    source: &Source,
    http: &impl Transport,
    now: u64,
    backoff: &AtomicU64,
) -> Result<Release, String> {
    source.validate()?;
    let mut until = backoff.load(Ordering::Relaxed);
    let official = source.official();
    let reason = if official && until > now {
        "GitHub API 暂时限流".to_string()
    } else {
        let response = if official {
            http.get(source.feed_url(), META_LIMIT)
        } else {
            follow(http, source.feed_url(), META_LIMIT, false)
        };
        match response {
            Ok(response) if response.status == 200 => {
                match serde_json::from_slice::<Value>(&response.body) {
                    Ok(data)
                        if data.is_object()
                            && data.get("tag_name").and_then(Value::as_str).is_some() =>
                    {
                        return Ok(Release {
                            data,
                            via: if official { "github_api" } else { "custom" },
                            notice: String::new(),
                            retry_at: 0,
                        });
                    }
                    _ => "更新服务返回的发布信息不完整".into(),
                }
            }
            Ok(response) if official && matches!(response.status, 403 | 429) => {
                until = retry_time(&response, now);
                backoff.fetch_max(until, Ordering::Relaxed);
                if response.status == 429
                    || response.remaining == Some(0)
                    || response.retry_after.is_some()
                {
                    "GitHub API 暂时限流".into()
                } else {
                    "GitHub API 暂时拒绝访问（HTTP 403）".into()
                }
            }
            Ok(response) => status_message(response.status),
            Err(e) => e,
        }
    };
    if !official {
        return Err(reason);
    }
    page_release(
        source,
        http,
        format!("{reason}，已改用 GitHub 发布页。"),
        until,
    )
    .map_err(|e| format!("{reason}。备用发布页查询失败，{e}。可稍后重试或直接打开发布页。"))
}

pub(super) fn latest(source: &Source) -> Result<Release, String> {
    discover(source, &Http, epoch(), &RETRY_AFTER)
}

#[cfg(test)]
#[path = "feed_tests.rs"]
mod tests;
