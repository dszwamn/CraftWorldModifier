//! Bounded HTTPS GETs for the updater. Follow redirects only after validating
//! each destination. No shell, browser cookies or GitHub credentials are used.
use std::{
    ffi::c_void,
    ptr,
    time::{Duration, Instant},
};
use tauri::Url;
use windows::{
    core::{w, PCWSTR},
    Win32::Networking::WinHttp::*,
};

#[derive(Debug, Default)]
pub(super) struct Response {
    pub status: u16,
    pub location: Option<String>,
    pub remaining: Option<u64>,
    pub reset: Option<u64>,
    pub retry_after: Option<u64>,
    pub body: Vec<u8>,
}

pub(super) trait Transport {
    fn get(&self, url: &str, limit: usize) -> Result<Response, String>;
}

pub(super) struct Http;
struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self, String> {
        if raw.is_null() {
            Err(network_error(
                std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32,
            ))
        } else {
            Ok(Self(raw))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: each handle is owned once, in request -> connection -> session drop order.
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

fn network_error(code: u32) -> String {
    match code {
        12002 => "请求超时，请稍后重试".into(),
        12007 => "无法解析更新服务器地址，请检查网络连接".into(),
        12029..=12031 => "无法连接更新服务器，请检查网络和代理设置".into(),
        12037 | 12038 | 12045 | 12175 => "HTTPS 证书校验失败，请检查系统时间和网络环境".into(),
        _ => format!("网络请求失败（Windows 错误 {code}）"),
    }
}
fn win_error(e: windows::core::Error) -> String {
    network_error(e.code().0 as u32 & 0xffff)
}
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

fn header(handle: &Handle, field: u32, name: PCWSTR) -> Option<String> {
    // The longest header needed is the GitHub release store's temporary URL.
    let mut buf = vec![0u16; 8192];
    let mut bytes = (2 * buf.len()) as u32;
    // SAFETY: length is in bytes, the header name is static, and the synchronous
    // request outlives the call. The returned length excludes the NUL terminator.
    unsafe {
        WinHttpQueryHeaders(
            handle.0,
            field,
            name,
            Some(buf.as_mut_ptr().cast()),
            &mut bytes,
            ptr::null_mut(),
        )
        .ok()?;
    }
    String::from_utf16(buf.get(..(bytes as usize / 2))?)
        .ok()
        .map(|s| s.trim().to_string())
}
fn number(handle: &Handle, field: u32, name: PCWSTR) -> Option<u64> {
    header(handle, field, name)?.parse().ok()
}

/// Only accept plain HTTPS URLs. In particular, do not carry credentials
/// or fragments over to a subsequent request.
pub(super) fn https(raw: &str) -> Result<Url, String> {
    let invalid = || "需要不含账号、密码和片段的 HTTPS 地址".to_string();
    if !raw.starts_with("https://")
        || raw.len() > 8192
        || raw
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
        || raw[8..]
            .split(['/', '?', '#'])
            .next()
            .is_none_or(|s| s.is_empty() || s.contains('@'))
    {
        return Err(invalid());
    }
    let url = Url::parse(raw).map_err(|_| invalid())?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return Err(invalid());
    }
    Ok(url)
}

impl Transport for Http {
    fn get(&self, raw: &str, limit: usize) -> Result<Response, String> {
        let url = https(raw)?;
        let host = wide(url.host_str().ok_or("更新服务器地址为空")?);
        let mut request_path = url.path().to_owned();
        if let Some(q) = url.query() {
            request_path.push('?');
            request_path.push_str(q);
        }
        let path = wide(&request_path);
        let large = limit > 2 * 1024 * 1024;
        let start = Instant::now();
        let deadline = Duration::from_secs(if large { 240 } else { 24 });
        // SAFETY: WinHTTP is synchronous here. The strings, buffers and handles
        // remain valid until their last use. No certificate checks are disabled.
        unsafe {
            let session = Handle::new(WinHttpOpen(
                w!("CraftWorldModifier-Updater/2"),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ))?;
            WinHttpSetTimeouts(
                session.0,
                4500,
                6500,
                8000,
                if large { 25000 } else { 12000 },
            )
            .map_err(win_error)?;
            let connection = Handle::new(WinHttpConnect(
                session.0,
                PCWSTR(host.as_ptr()),
                url.port_or_known_default().unwrap_or(443),
                0,
            ))?;
            let request = Handle::new(WinHttpOpenRequest(
                connection.0,
                w!("GET"),
                PCWSTR(path.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                ptr::null(),
                WINHTTP_FLAG_SECURE,
            ))?;
            let flags = WINHTTP_DISABLE_COOKIES
                | WINHTTP_DISABLE_AUTHENTICATION
                | WINHTTP_DISABLE_REDIRECTS;
            WinHttpSetOption(
                Some(request.0.cast_const()),
                WINHTTP_OPTION_DISABLE_FEATURE,
                Some(&flags.to_ne_bytes()),
            )
            .map_err(win_error)?;
            let headers: Vec<u16> = "Cache-Control: no-cache\r\nAccept: */*\r\n"
                .encode_utf16()
                .collect();
            WinHttpSendRequest(request.0, Some(&headers), None, 0, 0, 0).map_err(win_error)?;
            WinHttpReceiveResponse(request.0, ptr::null_mut()).map_err(win_error)?;
            let status = number(&request, WINHTTP_QUERY_STATUS_CODE, PCWSTR::null())
                .and_then(|v| u16::try_from(v).ok())
                .ok_or("未收到有效 HTTP 状态")?;
            let mut response = Response {
                status,
                ..Default::default()
            };
            match status {
                301 | 302 | 303 | 307 | 308 => {
                    response.location = header(&request, WINHTTP_QUERY_LOCATION, PCWSTR::null())
                }
                403 | 429 => {
                    response.remaining =
                        number(&request, WINHTTP_QUERY_CUSTOM, w!("X-RateLimit-Remaining"));
                    response.reset =
                        number(&request, WINHTTP_QUERY_CUSTOM, w!("X-RateLimit-Reset"));
                    response.retry_after =
                        number(&request, WINHTTP_QUERY_CUSTOM, w!("Retry-After"));
                }
                200 => {
                    let length = number(&request, WINHTTP_QUERY_CONTENT_LENGTH, PCWSTR::null());
                    if length.is_some_and(|n| n > limit as u64) {
                        return Err("更新文件超过允许大小".into());
                    }
                    let mut buf = [0u8; 32768];
                    loop {
                        if start.elapsed() > deadline {
                            return Err("下载超时，稍后可以重试".into());
                        }
                        let mut count = 0;
                        WinHttpReadData(
                            request.0,
                            buf.as_mut_ptr().cast(),
                            buf.len() as u32,
                            &mut count,
                        )
                        .map_err(win_error)?;
                        if count == 0 {
                            break;
                        }
                        if response.body.len() + count as usize > limit {
                            return Err("更新文件超过允许大小".into());
                        }
                        response.body.extend_from_slice(&buf[..count as usize]);
                    }
                    if length.is_some_and(|n| n != response.body.len() as u64) {
                        return Err("下载中断，文件不完整".into());
                    }
                }
                _ => {}
            }
            Ok(response)
        }
    }
}
