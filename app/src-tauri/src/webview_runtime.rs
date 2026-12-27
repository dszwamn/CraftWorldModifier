//! Per-launch WebView2 preflight. Nothing in this module creates a webview.
//! The native dialog works even on a machine with no web runtime installed.
use std::cell::Cell;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use windows::{
    core::{w, HRESULT, PCWSTR},
    Win32::{
        Foundation::{
            CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, S_OK, WPARAM,
        },
        Storage::FileSystem::FILE_SHARE_READ,
        System::Threading::CreateMutexW,
        UI::{
            Controls::*,
            Shell::ShellExecuteW,
            WindowsAndMessaging::{
                MessageBoxW, SendMessageW, IDCANCEL, IDYES, MB_DEFBUTTON2, MB_ICONERROR,
                MB_ICONINFORMATION, MB_OK, MB_YESNO, SW_SHOWNORMAL,
            },
        },
    },
};

const SETUP: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/MicrosoftEdgeWebview2Setup.exe"));
const TITLE: PCWSTR = w!("打造世界工具箱 · 运行环境");
const INSTALL: i32 = 101;
const RECHECK: i32 = 102;
const MANUAL: i32 = 103;
const TIMEOUT: Duration = Duration::from_secs(600);
const CHECK_INTERVAL: Duration = Duration::from_millis(350);
const EXIT_GRACE: usize = 20;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Choice {
    Install,
    Recheck,
    Manual,
    Quit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Issue {
    Missing,
    InProgress,
    Prepare,
    Start(i32),
    Installer(i32),
    Timeout,
    Undetected,
    Unexpected,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Finish {
    Check,
    Cancelled,
    Error(Issue),
}

// Use the same WebView2Loader as Tauri. A registry entry alone can be stale.
fn stable_version(text: &str) -> bool {
    let mut parts = text.trim().split('.');
    match parts
        .next()
        .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|s| s.parse::<u32>().ok())
    {
        Some(major) if major > 0 => {}
        _ => return false,
    }
    (0..3).all(|_| {
        parts.next().is_some_and(|s| {
            !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && s.parse::<u32>().is_ok()
        })
    }) && parts.next().is_none()
}

fn ready() -> bool {
    tauri::webview_version().is_ok_and(|v| stable_version(&v))
}

/// No install on cancel, no automatic retries, and no second process needed
/// for the GUI. A successful installer exit alone never authorizes startup.
fn preflight(
    mut detect: impl FnMut() -> bool,
    mut ask: impl FnMut(Issue) -> Choice,
    mut setup: impl FnMut() -> Finish,
    mut manual: impl FnMut(),
) -> bool {
    let mut issue = Issue::Missing;
    while !detect() {
        match ask(issue) {
            Choice::Quit => return false,
            Choice::Manual => {
                manual();
                issue = Issue::Missing;
            }
            Choice::Recheck => issue = Issue::Missing,
            Choice::Install => {
                if detect() {
                    return true;
                }
                issue = match setup() {
                    Finish::Cancelled => return false,
                    Finish::Check => Issue::Undetected,
                    Finish::Error(reason) => reason,
                };
            }
        }
    }
    true
}

pub(super) fn ensure() -> bool {
    preflight(ready, prompt, install, open_download_page)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn button(id: i32, label: PCWSTR) -> TASKDIALOG_BUTTON {
    TASKDIALOG_BUTTON {
        nButtonID: id,
        pszButtonText: label,
    }
}

fn prompt(issue: Issue) -> Choice {
    let show_install = !matches!(issue, Issue::InProgress | Issue::Timeout);
    let heading = match issue {
        Issue::Missing => "需要 Microsoft Edge WebView2 运行库",
        Issue::InProgress => "另一个窗口正在安装运行库",
        Issue::Timeout => "安装时间超过预期",
        _ => "暂时无法启动工具箱",
    };
    let detail = match issue {
        Issue::Missing => "未检测到可用的 WebView2 运行库。工具箱需要它来显示界面。\n\n点击「一键安装」后，微软安装程序将联网下载运行库。安装完成后，工具箱会自动打开。".to_owned(),
        Issue::InProgress => "请等待另一个窗口完成安装。已安装完成时，可以点击「重新检测」。".to_owned(),
        Issue::Prepare => "无法准备微软安装程序。请检查临时目录的写入权限和可用空间。".to_owned(),
        Issue::Start(n) => format!("无法启动微软安装程序（Windows 错误 {n}）。请检查系统权限，或从微软官网下载运行库。"),
        Issue::Installer(n) => format!("微软安装程序返回 0x{:08X}。请检查网络连接和系统权限，再重试或从微软官网下载运行库。", n as u32),
        Issue::Timeout => "已等待 10 分钟。微软安装程序可能还在运行，请稍后重新检测，避免重复安装。".to_owned(),
        Issue::Undetected => "安装程序已结束，仍未检测到可用的 WebView2。请稍后重新检测，必要时重启电脑或从微软官网下载运行库。".to_owned(),
        Issue::Unexpected => "准备 WebView2 时发生错误。请重新检测，或从微软官网下载运行库。".to_owned(),
    };
    let mut buttons = Vec::new();
    if show_install {
        buttons.push(button(
            INSTALL,
            if issue == Issue::Missing {
                w!("一键安装")
            } else {
                w!("重试安装")
            },
        ));
    }
    buttons.push(button(RECHECK, w!("重新检测")));
    if !matches!(issue, Issue::Timeout | Issue::InProgress) {
        buttons.push(button(MANUAL, w!("微软下载页")));
    }
    buttons.push(button(IDCANCEL.0, w!("退出")));
    let title = wide(heading);
    let body = wide(&detail);
    let config = TASKDIALOGCONFIG {
        cbSize: std::mem::size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_CAN_BE_MINIMIZED,
        pszWindowTitle: TITLE,
        Anonymous1: TASKDIALOGCONFIG_0 {
            pszMainIcon: if issue == Issue::Missing {
                TD_INFORMATION_ICON
            } else {
                TD_WARNING_ICON
            },
        },
        pszMainInstruction: PCWSTR(title.as_ptr()),
        pszContent: PCWSTR(body.as_ptr()),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: if issue == Issue::Missing {
            INSTALL
        } else {
            RECHECK
        },
        cxWidth: 292,
        ..Default::default()
    };
    let mut answer = 0;
    // SAFETY: TaskDialogIndirect is synchronous. The strings and array live
    // until the dialog is closed. Only a known affirmative ID runs setup.
    if unsafe { TaskDialogIndirect(&config, Some(&mut answer), None, None) }.is_err() {
        let question = if show_install {
            "是否联网安装 WebView2？"
        } else {
            "是否重新检测？"
        };
        let msg = wide(&format!("{heading}\n\n{detail}\n\n{question}"));
        let yes = unsafe {
            MessageBoxW(
                None,
                PCWSTR(msg.as_ptr()),
                TITLE,
                MB_YESNO | MB_ICONINFORMATION | MB_DEFBUTTON2,
            )
        };
        if yes != IDYES {
            return Choice::Quit;
        }
        return if show_install {
            Choice::Install
        } else {
            Choice::Recheck
        };
    }
    match answer {
        INSTALL if show_install => Choice::Install,
        RECHECK => Choice::Recheck,
        MANUAL => Choice::Manual,
        _ => Choice::Quit,
    }
}

fn open_download_page() {
    // Never accept an arbitrary executable or URL from the command line or UI.
    let rc = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            w!("https://developer.microsoft.com/zh-cn/microsoft-edge/webview2/#download-section"),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if rc.0 as usize <= 32 {
        unsafe {
            MessageBoxW(None,w!("无法打开默认浏览器。请访问 https://developer.microsoft.com/microsoft-edge/webview2/ 下载 Evergreen 运行库。"),TITLE,MB_ICONERROR|MB_OK);
        }
    }
}

pub(super) fn startup_error() {
    unsafe {
        MessageBoxW(None, w!("工具箱窗口创建失败。请关闭其他工具箱窗口后重试。如果 WebView2 已损坏，可在 Windows 已安装的应用中修复 Microsoft Edge WebView2 Runtime。"),w!("打造世界工具箱 · 启动失败"), MB_ICONERROR|MB_OK);
    }
}

/// A named object is held only while setting up this runtime. A second
/// double-click must not run a second installer in the same Windows session.
struct InstallGuard(HANDLE);

impl InstallGuard {
    fn acquire() -> Result<Self, Issue> {
        let handle =
            unsafe { CreateMutexW(None, false, w!("Local\\CraftWorldToolbox.WebView2.Install")) }
                .map_err(|_| Issue::Unexpected)?;
        let already_running = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let guard = Self(handle);
        if already_running {
            Err(Issue::InProgress)
        } else {
            Ok(guard)
        }
    }
}

impl Drop for InstallGuard {
    fn drop(&mut self) {
        // We use object lifetime, not mutex ownership, for exclusion.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Never run an installer left next to the application or in a shared
/// download cache. Hold the verified copy against replacement until exit.
fn stage(dir: &Path) -> io::Result<(PathBuf, File)> {
    let path = dir.join("MicrosoftEdgeWebview2Setup.exe");
    {
        let mut out = OpenOptions::new()
            .create_new(true)
            .write(true)
            .share_mode(0)
            .open(&path)?;
        out.write_all(SETUP)?;
        out.flush()?;
    }
    let locked = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0)
        .open(&path)?;
    let mut check = Vec::with_capacity(SETUP.len() + 1);
    (&locked)
        .take(SETUP.len() as u64 + 1)
        .read_to_end(&mut check)?;
    if check != SETUP {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Unexpected WebView2 setup bytes",
        ));
    }
    Ok((path, locked))
}

fn install_inner() -> Finish {
    let dir = match tempfile::Builder::new()
        .prefix("CraftWorld-WebView2-")
        .tempdir()
    {
        Ok(dir) => dir,
        Err(_) => return Finish::Error(Issue::Prepare),
    };
    let (path, _locked) = match stage(dir.path()) {
        Ok(pair) => pair,
        Err(_) => return Finish::Error(Issue::Prepare),
    };
    let mut child = match Command::new(&path)
        .args(["/silent", "/install"])
        .current_dir(dir.path())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(e) => return Finish::Error(Issue::Start(e.raw_os_error().unwrap_or(0))),
    };
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < TIMEOUT => thread::sleep(CHECK_INTERVAL),
            Ok(None) => return Finish::Error(Issue::Timeout),
            Err(_) => return Finish::Error(Issue::Unexpected),
        }
    };
    // The loader can lag behind the installer's process exit. A concurrent
    // installation may also have succeeded even when this one returned an error.
    for _ in 0..EXIT_GRACE {
        if ready() {
            return Finish::Check;
        }
        thread::sleep(CHECK_INTERVAL);
    }
    if status.success() {
        Finish::Check
    } else {
        Finish::Error(Issue::Installer(status.code().unwrap_or(-1)))
    }
}

struct Progress<'a> {
    job: &'a thread::JoinHandle<Finish>,
    completed: Cell<bool>,
}

unsafe extern "system" fn progress_callback(
    hwnd: HWND,
    msg: TASKDIALOG_NOTIFICATIONS,
    _: WPARAM,
    _: LPARAM,
    data: isize,
) -> HRESULT {
    // SAFETY: The callback and its possibly nested messages run synchronously
    // on the dialog thread. The caller owns both the state and the worker.
    let state = unsafe { &*(data as *const Progress<'_>) };
    if msg == TDN_CREATED {
        unsafe {
            SendMessageW(
                hwnd,
                TDM_SET_PROGRESS_BAR_MARQUEE.0 as u32,
                Some(WPARAM(1)),
                Some(LPARAM(40)),
            );
        }
    }
    if msg == TDN_TIMER && state.job.is_finished() && !state.completed.replace(true) {
        unsafe {
            SendMessageW(
                hwnd,
                TDM_CLICK_BUTTON.0 as u32,
                Some(WPARAM(IDCANCEL.0 as usize)),
                None,
            );
        }
    }
    S_OK
}

/// Dismissing the progress window suppresses opening the toolbox. Do not
/// terminate Microsoft's installer mid-update or delete a running program.
fn show_progress(job: &thread::JoinHandle<Finish>) -> bool {
    let state = Progress {
        job,
        completed: Cell::new(false),
    };
    let cancel = button(IDCANCEL.0, w!("安装后不打开"));
    let config = TASKDIALOGCONFIG {
        cbSize: std::mem::size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_CALLBACK_TIMER | TDF_SHOW_MARQUEE_PROGRESS_BAR
            | TDF_ALLOW_DIALOG_CANCELLATION | TDF_CAN_BE_MINIMIZED,
        pszWindowTitle: TITLE,
        Anonymous1: TASKDIALOGCONFIG_0 { pszMainIcon: TD_INFORMATION_ICON },
        pszMainInstruction: w!("正在安装 Microsoft Edge WebView2"),
        pszContent: w!("请保持网络连接。如果 Windows 提示授权，请确认发布者为 Microsoft Corporation。安装并检测成功后，工具箱会自动打开。\n\n关闭此窗口后安装仍会继续，工具箱将不再自动打开。"),
        cButtons: 1,
        pButtons: &cancel,
        nDefaultButton: IDCANCEL.0,
        pfCallback: Some(progress_callback),
        lpCallbackData: (&state as *const Progress<'_>) as isize,
        cxWidth: 292,
        ..Default::default()
    };
    // On a dialog error still wait for the authorized installer and recheck.
    unsafe { TaskDialogIndirect(&config, None, None, None) }.is_err() || state.completed.get()
}

fn install() -> Finish {
    let _guard = match InstallGuard::acquire() {
        Ok(guard) => guard,
        Err(issue) => return Finish::Error(issue),
    };
    if ready() {
        return Finish::Check;
    }
    let Ok(job) = thread::Builder::new()
        .name("webview2-setup".into())
        .spawn(install_inner)
    else {
        return Finish::Error(Issue::Unexpected);
    };
    let should_open = show_progress(&job);
    let result = job.join().unwrap_or(Finish::Error(Issue::Unexpected));
    if should_open {
        result
    } else {
        Finish::Cancelled
    }
}

#[cfg(test)]
#[path = "webview_runtime_tests.rs"]
mod tests;
