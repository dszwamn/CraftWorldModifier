//! The replacement starts hidden. Accept it only when its actual desktop
//! script has rendered successfully and reports the signed version.
use ring::rand::{SecureRandom, SystemRandom};
use std::{
    path::Path,
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
    time::{Duration, Instant},
};
use windows::{
    core::HSTRING,
    Win32::{
        Foundation::{
            CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT,
        },
        System::Threading::{
            CreateEventW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
        },
    },
};

const HEALTH_ENV: &str = "CTW_UPDATE_READY_EVENT";
const RECOVERY_ENV: &str = "CTW_UPDATE_RECOVERED";
static EVENT: OnceLock<HSTRING> = OnceLock::new();
static RESTORED: AtomicBool = AtomicBool::new(false);
static CONFIRMED: AtomicBool = AtomicBool::new(false);

struct Signal(HANDLE);
impl Drop for Signal {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn event_name(nonce: &str) -> HSTRING {
    HSTRING::from(format!("Local\\CraftWorldToolbox.Update.{nonce}"))
}
fn ticket(value: &str, expected: &str) -> Option<HSTRING> {
    let (version, nonce) = value.split_once('/')?;
    if version != expected || nonce.len() != 32 || !nonce.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(event_name(nonce))
}

// Windows keeps an executing image open. The verified child removes exactly
// its own helper after that process exits; never glob-delete files by prefix.
const CLEANUP_ENV: &str = "CTW_UPDATE_HELPER_RECEIPT";

fn helper_name_valid(name: &str) -> bool {
    let Some(value) = name
        .strip_prefix(".ctw-update-helper-")
        .and_then(|remaining| remaining.strip_suffix(".exe"))
    else {
        return false;
    };
    let Some((pid, stamp)) = value.split_once('-') else {
        return false;
    };
    (1..=10).contains(&pid.len())
        && (15..=24).contains(&stamp.len())
        && pid.bytes().chain(stamp.bytes()).all(|c| c.is_ascii_digit())
}

fn child_command(path: &Path) -> Result<Command, String> {
    let helper = std::env::current_exe().map_err(|e| e.to_string())?;
    let name = helper
        .file_name()
        .and_then(|v| v.to_str())
        .filter(|s| helper_name_valid(s))
        .ok_or("更新助手名称不匹配")?;
    let digest = super::package::file_digest(&helper)?;
    let hex: String = digest.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    let mut cmd = Command::new(path);
    cmd.env(CLEANUP_ENV, format!("{}:{name}:{hex}", std::process::id()));
    Ok(cmd)
}

fn remove_helper(parent: &Path, name: &str, expected: &str) -> bool {
    if !helper_name_valid(name) || expected.len() != 64 {
        return false;
    }
    let path = parent.join(name);
    let Ok(digest) = super::package::file_digest(&path) else {
        return false;
    };
    let hash: String = digest.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    hash == expected && std::fs::remove_file(&path).is_ok()
}

fn defer_cleanup(receipt: Option<String>) {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};
    let Some(receipt) = receipt else {
        return;
    };
    let _ = std::thread::Builder::new()
        .name("update-cleanup".into())
        .spawn(move || {
            let mut fields = receipt.split(':');
            let Some(pid) = fields.next().and_then(|v| v.parse::<u32>().ok()) else {
                return;
            };
            let (Some(name), Some(expected), None) = (fields.next(), fields.next(), fields.next())
            else {
                return;
            };
            if pid == 0 || pid == std::process::id() || !helper_name_valid(name) {
                return;
            }
            let Ok(exe) = std::env::current_exe() else {
                return;
            };
            let Some(parent) = exe.parent() else {
                return;
            };
            if exe.file_name().is_some_and(|f| f == name) {
                return;
            }
            if let Ok(handle) = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) } {
                let helper = Signal(handle);
                if unsafe { WaitForSingleObject(helper.0, 50_000) } != WAIT_OBJECT_0 {
                    return;
                }
            }
            let _ = remove_helper(parent, name, expected);
        });
}

/// Called before Tauri creates any worker or WebView processes.
pub(super) fn prepare() -> Result<bool, String> {
    RESTORED.store(
        std::env::var(RECOVERY_ENV).as_deref() == Ok("1"),
        Ordering::Relaxed,
    );
    let cleanup = std::env::var(CLEANUP_ENV).ok();
    std::env::remove_var(CLEANUP_ENV);
    let token = std::env::var(HEALTH_ENV).ok();
    std::env::remove_var(HEALTH_ENV);
    std::env::remove_var(RECOVERY_ENV);
    let Some(token) = token else {
        if RESTORED.load(Ordering::Relaxed) {
            defer_cleanup(cleanup);
        }
        return Ok(false);
    };
    let name = ticket(&token, super::version()).ok_or("签名清单与程序版本不符")?;
    let _probe = Signal(
        unsafe { OpenEventW(EVENT_MODIFY_STATE, false, &name) }.map_err(|_| "更新助手已退出")?,
    );
    defer_cleanup(cleanup);
    Ok(EVENT.set(name).is_ok())
}

pub(super) fn confirm(
    window: tauri::WebviewWindow,
    ui_version: &str,
) -> Result<&'static str, String> {
    if window.label() != "main" || ui_version != super::version() {
        return Err("启动版本核对失败".into());
    }
    if let Some(event) = EVENT.get() {
        if !CONFIRMED.swap(true, Ordering::AcqRel) {
            let handle = Signal(
                unsafe { OpenEventW(EVENT_MODIFY_STATE, false, event) }
                    .map_err(|_| "更新助手已退出")?,
            );
            window.show().map_err(|_| "无法显示新窗口")?;
            unsafe { SetEvent(handle.0) }.map_err(|_| "无法通知更新助手")?;
            return Ok("updated");
        }
    }
    Ok(if RESTORED.swap(false, Ordering::AcqRel) {
        "restored"
    } else {
        "normal"
    })
}

pub(super) fn launch(path: &Path, expected: &str) -> Result<(), String> {
    let mut bytes = [0u8; 16];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| "无法准备更新确认")?;
    let nonce: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let name = event_name(&nonce);
    let event = Signal(
        unsafe { CreateEventW(None, true, false, &name) }.map_err(|_| "无法创建更新确认事件")?,
    );
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return Err("更新确认事件冲突".into());
    }
    let mut child = child_command(path)?
        .env(HEALTH_ENV, format!("{expected}/{nonce}"))
        .spawn()
        .map_err(|e| format!("新程序启动失败，{e}"))?;
    let deadline = Instant::now() + Duration::from_secs(35);
    let mut ready = None;
    loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| format!("检查新程序失败，{e}"))?
        {
            return Err(format!("新程序在启动确认前退出（{status}）"));
        }
        if let Some(t) = ready {
            if Instant::now() >= t {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(80));
            continue;
        }
        let state = unsafe { WaitForSingleObject(event.0, 100) };
        if state == WAIT_OBJECT_0 {
            ready = Some(Instant::now() + Duration::from_secs(2));
        } else if state != WAIT_TIMEOUT || Instant::now() >= deadline {
            // Only this helper's newly launched, unconfirmed child is stopped.
            // Never look up a process by its name or touch the user's game.
            if child.kill().is_ok() {
                let _ = child.wait();
            }
            return Err("新窗口未能确认启动".into());
        }
    }
}

pub(super) fn reopen(path: &Path) -> Result<(), String> {
    child_command(path)?
        .env(RECOVERY_ENV, "1")
        .spawn()
        .map(drop)
        .map_err(|e| format!("重新打开原程序失败，{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cleanup_only_removes_the_exact_named_and_hashed_helper() {
        let folder = tempfile::tempdir().unwrap();
        let name = ".ctw-update-helper-123-1234567891234567890.exe";
        let neighbor = folder.path().join(".ctw-update-helper-custom.exe");
        let expected = crate::save_snapshots::digest(b"own");
        std::fs::write(folder.path().join(name), b"changed").unwrap();
        std::fs::write(&neighbor, b"own").unwrap();
        assert!(!remove_helper(folder.path(), name, &expected));
        assert!(!remove_helper(folder.path(), "../other.exe", &expected));
        assert!(!remove_helper(
            folder.path(),
            ".ctw-update-helper-custom.exe",
            &expected
        ));
        assert!(folder.path().join(name).exists());
        std::fs::write(folder.path().join(name), b"own").unwrap();
        assert!(remove_helper(folder.path(), name, &expected));
        assert_eq!(std::fs::read(neighbor).unwrap(), b"own");
    }
    #[test]
    fn startup_handshake_is_one_version_and_local_nonce_only() {
        let token = "2.1.1/0123456789abcdef0123456789abcdef";
        assert!(ticket(token, "2.1.1").is_some());
        assert!(ticket(token, "2.1.0").is_none());
        assert!(ticket("2.1.1/..", "2.1.1").is_none());
        assert!(ticket("2.1.1/0123456789abcdef0123456789abcde/", "2.1.1").is_none());
    }
}
