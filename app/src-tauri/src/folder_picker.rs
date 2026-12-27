//! Windows folder picker. Each dialog owns an STA and never runs a subprocess.
use std::path::{Path, PathBuf};
use windows::{
    core::{w, Result, HSTRING},
    Win32::{
        Foundation::{ERROR_CANCELLED, HWND},
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
            COINIT_APARTMENTTHREADED,
        },
        UI::Shell::{
            FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName,
            FOS_DONTADDTORECENT, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_PATHMUSTEXIST,
            FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
        },
    },
};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

fn folder_path(item: &IShellItem) -> Result<PathBuf> {
    unsafe {
        let path = item.GetDisplayName(SIGDN_FILESYSPATH)?;
        let result = path.to_string();
        CoTaskMemFree(Some(path.0.cast()));
        Ok(PathBuf::from(result?))
    }
}

pub(super) fn choose(owner: usize, initial: Option<&Path>) -> Result<Option<PathBuf>> {
    choose_with_title(owner, initial, "选择 CraftWorld 游戏目录")
}

pub(crate) fn choose_with_title(
    owner: usize,
    initial: Option<&Path>,
    title: &str,
) -> Result<Option<PathBuf>> {
    // The apartment outlives every COM object, including on cancellation.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _apartment = Apartment;
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(
            dialog.GetOptions()?
                | FOS_PICKFOLDERS
                | FOS_FORCEFILESYSTEM
                | FOS_NOCHANGEDIR
                | FOS_PATHMUSTEXIST
                | FOS_DONTADDTORECENT,
        )?;
        dialog.SetTitle(&HSTRING::from(title))?;
        dialog.SetOkButtonLabel(w!("选择目录"))?;
        if let Some(path) = initial.filter(|p| p.is_dir()) {
            let shell: IShellItem =
                SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)?;
            dialog.SetFolder(&shell)?;
        }
        #[cfg(test)]
        let _driver = test_driver::attach(&dialog)?;
        let hwnd = (owner != 0).then_some(HWND(owner as *mut _));
        match dialog.Show(hwnd) {
            Ok(()) => folder_path(&dialog.GetResult()?).map(Some),
            Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => Ok(None),
            Err(e) => Err(e),
        }
    }
}

// Only the explicitly requested dialog test sets this thread-local action.
// The modal loop invokes the callback on its own STA. Never search the desktop
// for windows, send global keystrokes, or interact with another application.
#[cfg(test)]
pub(super) mod test_driver {
    use super::*;
    use std::cell::RefCell;
    use windows::{
        core::Interface,
        Win32::{
            Foundation::{LPARAM, WPARAM},
            System::Ole::IOleWindow,
            UI::WindowsAndMessaging::{
                GetDlgItem, IsWindowVisible, KillTimer, PostMessageW, SetTimer, IDCANCEL, IDOK,
                WM_COMMAND,
            },
        },
    };

    #[derive(Default)]
    struct Action {
        expected: Option<PathBuf>,
        dialog: Option<IFileOpenDialog>,
        sent: bool,
        ticks: u32,
    }
    thread_local! {static STATE: RefCell<Action>=RefCell::default();}
    pub(super) struct Driver(usize);
    impl Drop for Driver {
        fn drop(&mut self) {
            unsafe {
                let _ = KillTimer(None, self.0);
            }
            STATE.with(|s| s.borrow_mut().dialog = None);
        }
    }
    pub(super) fn attach(dialog: &IFileOpenDialog) -> Result<Driver> {
        STATE.with(|s| s.borrow_mut().dialog = Some(dialog.clone()));
        let timer = unsafe { SetTimer(None, 0, 200, Some(tick)) };
        if timer == 0 {
            STATE.with(|s| s.borrow_mut().dialog = None);
            return Err(windows::core::Error::from_thread());
        }
        Ok(Driver(timer))
    }
    unsafe extern "system" fn tick(_: HWND, _: u32, _: usize, _: u32) {
        let (dialog, expected, ticks, sent) = STATE.with(|s| {
            let mut a = s.borrow_mut();
            a.ticks += 1;
            (a.dialog.clone(), a.expected.clone(), a.ticks, a.sent)
        });
        let Some(dialog) = dialog else { return };
        if ticks >= 40 {
            let _ = dialog.Close(ERROR_CANCELLED.to_hresult());
            return;
        }
        if sent || ticks < 3 {
            return;
        }
        let Ok(hwnd) = dialog.cast::<IOleWindow>().and_then(|w| w.GetWindow()) else {
            return;
        };
        if !IsWindowVisible(hwnd).as_bool() {
            return;
        }
        let id = if let Some(path) = expected {
            if dialog
                .GetFolder()
                .and_then(|i| folder_path(&i))
                .ok()
                .as_ref()
                != Some(&path)
            {
                return;
            }
            IDOK.0
        } else {
            IDCANCEL.0
        };
        let Ok(button) = GetDlgItem(Some(hwnd), id) else {
            return;
        };
        if PostMessageW(
            Some(hwnd),
            WM_COMMAND,
            WPARAM(id as usize),
            LPARAM(button.0 as isize),
        )
        .is_ok()
        {
            STATE.with(|s| s.borrow_mut().sent = true);
        }
    }
    pub(crate) fn action(path: Option<PathBuf>) {
        STATE.with(|s| {
            *s.borrow_mut() = Action {
                expected: path,
                ..Default::default()
            }
        });
    }
    pub(crate) fn assert_clicked() {
        STATE.with(|s| {
            let a = s.borrow();
            assert!(
                a.sent && a.ticks < 40,
                "dialog did not accept the test action after {} ticks",
                a.ticks
            );
        });
    }
}
