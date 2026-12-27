use super::super::{
    release_result_for_source,
    source::{asset, load_from},
    API_URL,
};
use super::*;
use std::cell::Cell;
fn official() -> Source {
    let temp = tempfile::tempdir().unwrap();
    load_from(Some(temp.path().join("config.json"))).unwrap()
}
const TAG: &str = "v9.1.0";
fn fixture() -> Value {
    let s = official();
    let assets = [s.package_name(), s.manifest_name(), s.signature_name()].map(|n| {
        json!({
            "name":n,"state":"uploaded","browser_download_url":asset_url(TAG,n)
        })
    });
    json!({"tag_name":TAG, "assets":assets, "body":"- one\n- two"})
}
fn response(status: u16, b: &str) -> Response {
    Response {
        status,
        body: b.as_bytes().to_vec(),
        ..Default::default()
    }
}
impl<T> Transport for T
where
    T: Fn(&str) -> Result<Response, String>,
{
    fn get(&self, url: &str, _: usize) -> Result<Response, String> {
        self(url)
    }
}
#[test]
fn default_channel_is_ready_for_signed_updates_without_player_setup() {
    let s = official();
    assert!(s.builtin());
    assert_eq!(s.public_key().unwrap().len(), 32);
    let report = release_result_for_source(&fixture(), &s).unwrap();
    assert_eq!(report["version_state"], "newer");
    assert_eq!(report["available"], true);
    assert_eq!(report["package_ready"], true);
    let mut no_sig = fixture();
    no_sig["assets"].as_array_mut().unwrap().pop();
    let report = release_result_for_source(&no_sig, &s).unwrap();
    assert_eq!(report["available"], false);
    assert_eq!(report["reference_is_newer"], true);
}
#[test]
fn version_notice_is_independent_from_install_authorization() {
    let s = official();
    for (tag, state) in [("v2.0.0", "ahead"), ("v9.1.0", "newer")] {
        let data = release_result_for_source(&json!({"tag_name":tag}), &s).unwrap();
        assert_eq!(data["version_state"], state);
        assert_eq!(data["package_ready"], false);
    }
    assert_eq!(
        release_result_for_source(&json!({"tag_name":version()}), &s).unwrap()["version_state"],
        "current"
    );
    for release in [
        json!({"tag_name":TAG,"prerelease":true}),
        json!({"tag_name":TAG,"draft":true}),
    ] {
        assert!(release_result_for_source(&release, &s).is_err());
    }
}
#[test]
fn reject_another_project_version_or_file_even_on_github() {
    let mut value = fixture();
    let s = official();
    let url = asset_url(TAG, s.package_name());
    assert!(asset(&value, s.package_name(), API_URL).is_ok());
    for other in [
        url.replace("dszwamn", "other"),
        url.replace(TAG, "v8.0.0"),
        url.replace("ctw-app.exe", "other.exe"),
        url.replace("https:", "http:"),
        url.replace("github.com", "github.com.invalid"),
        url.replace("github.com", "api.github.com"),
        url.replace("github.com", "github.com@other.invalid"),
        format!("{url}?file=other"),
        format!("{url}#other"),
    ] {
        value["assets"][0]["browser_download_url"] = json!(other);
        assert!(asset(&value, s.package_name(), API_URL).is_err(), "{other}");
    }
    let mut duplicate = fixture();
    let first = duplicate["assets"][0].clone();
    duplicate["assets"].as_array_mut().unwrap().push(first);
    assert!(asset(&duplicate, s.package_name(), API_URL).is_err());
}
#[test]
fn allow_only_repository_cdn_or_same_origin_for_custom_feeds() {
    let from = asset_url(TAG, "ctw-app.exe");
    let cdn = format!("https://release-assets.githubusercontent.com{REPO_ASSETS}asset?sig=example");
    assert_eq!(next_location(&from, &cdn, true).unwrap(), cdn);
    for bad in [
        cdn.replace("1342294970", "77"),
        cdn.replace("https:", "http:"),
        cdn.replace("com/", "com:8080/"),
        cdn.replace("release-assets", "other"),
        cdn.replace("release-assets", "user@release-assets"),
        "https://example.org/file".to_string(),
    ] {
        assert!(next_location(&from, &bad, true).is_err(), "{bad}");
    }
    assert!(next_location("https://custom.test/files", "/files/new", false).is_ok());
    assert!(next_location(
        "https://custom.test/files",
        "https://custom.test:8443/files",
        false
    )
    .is_err());
    assert!(next_location("https://custom.test/files", &cdn, false).is_err());
}
#[test]
fn rate_limit_uses_page_and_does_not_poll_api_until_reset() {
    let s = official();
    let backoff = AtomicU64::new(0);
    let api_calls = Cell::new(0);
    let get = |url: &str| {
        if url == API_URL {
            api_calls.set(api_calls.get() + 1);
            return Ok(Response {
                status: 403,
                reset: Some(2000),
                remaining: Some(0),
                ..Default::default()
            });
        }
        if url == format!("{RELEASE_PAGE}/latest") {
            return Ok(Response {
                status: 302,
                location: Some(format!("{RELEASE_PAGE}/tag/{TAG}")),
                ..Default::default()
            });
        }
        if url == format!("{RELEASE_PAGE}/tag/{TAG}") {
            return Ok(response(
                200,
                "<div class='markdown-body'><li>地图更新<img src='x'></li><li>显示版本</li></div>",
            ));
        }
        assert_eq!(url, format!("{RELEASE_PAGE}/expanded_assets/{TAG}"));
        let html = fixture()["assets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| {
                let path = v["browser_download_url"]
                    .as_str()
                    .unwrap()
                    .strip_prefix("https://github.com")
                    .unwrap();
                format!(r#"<a href="{path}">download</a>"#)
            })
            .collect::<String>();
        Ok(response(200, &html))
    };
    for now in [1200, 1400] {
        let page = discover(&s, &get, now, &backoff).unwrap();
        assert_eq!(page.via, "github_page");
        assert!(page.notice.contains("限流"));
        assert_eq!(page.retry_at, 2000);
        assert_eq!(page.data["body"], "地图更新\n显示版本");
        let report = release_result_for_source(&page.data, &s).unwrap();
        assert_eq!(report["available"], true);
    }
    assert_eq!(api_calls.get(), 1);
    let _ = discover(&s, &get, 2001, &backoff).unwrap();
    assert_eq!(api_calls.get(), 2);
}
#[test]
fn fallback_keeps_version_without_notes_never_guesses_an_installer() {
    let s = official();
    let get = |url: &str| {
        if url.ends_with("/releases/latest") && url != API_URL {
            Ok(Response {
                status: 302,
                location: Some(format!("/dszwamn/CraftWorldModifier/releases/tag/{TAG}")),
                ..Default::default()
            })
        } else {
            Err("offline".into())
        }
    };
    let page = discover(&s, &get, 2, &AtomicU64::new(0)).unwrap();
    let result = release_result_for_source(&page.data, &s).unwrap();
    assert_eq!(result["reference_is_newer"], true);
    assert_eq!(result["package_ready"], false);
    assert!(tag_at("https://github.com/other/test/releases/tag/v2.0.0").is_err());
    for suffix in ["dev", "v9.1.0-rc1", "v9.1.0?x=y", "v9.1.0/other"] {
        assert!(tag_at(&format!("{RELEASE_PAGE}/tag/{suffix}")).is_err());
    }
}
#[test]
fn custom_source_failures_never_redirect_to_official_project() {
    let mut s = official();
    s.config.feed_url = Some("https://custom.test/latest".into());
    let calls = Cell::new(0);
    let get = |url: &str| {
        assert_eq!(url, "https://custom.test/latest");
        calls.set(calls.get() + 1);
        Ok(response(429, ""))
    };
    assert!(discover(&s, &get, 1, &AtomicU64::new(0))
        .unwrap_err()
        .contains("429"));
    assert_eq!(calls.get(), 1);
    assert!(!s.configured());
}
#[test]
fn failure_is_not_misrepresented_as_up_to_date() {
    let get = |_: &str| Err("离线".into());
    let err = discover(&official(), &get, 1, &AtomicU64::new(0)).unwrap_err();
    assert!(err.contains("离线") && err.contains("备用发布页"));
}
#[test]
#[ignore = "Opt in to read the official release, web fallback and digest file only. Never stages or installs."]
fn live_official_feed_and_rate_limit_fallback() {
    let source = official();
    let normal = discover(&source, &Http, epoch(), &AtomicU64::new(0)).unwrap();
    let fallback = discover(&source, &Http, epoch(), &AtomicU64::new(epoch() + 300)).unwrap();
    let tag = normal.data["tag_name"].as_str().unwrap();
    assert_eq!(fallback.data["tag_name"], tag);
    assert_eq!(fallback.via, "github_page");
    let notes = fallback.data["body"].as_str().unwrap();
    assert!(!notes.is_empty());
    let sums = read_asset(
        &source,
        &asset_url(tag, "SHA256SUMS.txt"),
        32 * 1024,
        "校验清单",
    )
    .unwrap();
    assert!(String::from_utf8_lossy(&sums).contains("ctw-app.exe"));
    println!("API or fallback: {}, tag {tag}. Forced page fallback: {} characters; signed CDN link returned {} bytes.",normal.via,notes.chars().count(),sums.len());
}
