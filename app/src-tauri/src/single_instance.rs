//! Keep one interactive toolbox per Windows desktop session. A second
//! launch signals the owner and exits before it can attach to the game.
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use tauri::Manager;
use windows::core::HSTRING;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject, INFINITE};

pub(super) struct Owner(OwnedHandle);
impl Owner {
    fn claim(name: &HSTRING) -> Result<Option<Self>, String> {
        // Auto reset is intentional. Even a launch during first-window setup
        // leaves a pending request for the listener.
        let raw = unsafe { CreateEventW(None, false, false, name) }.map_err(|e| e.to_string())?;
        let duplicate = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        // The returned handle belongs exclusively to this wrapper.
        let event = Self(unsafe { OwnedHandle::from_raw_handle(raw.0) });
        if duplicate {
            unsafe { SetEvent(event.raw()) }.map_err(|e| e.to_string())?;
            return Ok(None);
        }
        Ok(Some(event))
    }
    fn raw(&self) -> HANDLE {
        HANDLE(self.0.as_raw_handle())
    }
    pub(super) fn acquire() -> Result<Option<Self>, String> {
        Self::claim(&HSTRING::from(
            r"Local\CraftWorldToolbox.Desktop.Activate.1",
        ))
    }
    pub(super) fn listen(self, app: tauri::AppHandle) {
        std::thread::spawn(move || {
            while unsafe { WaitForSingleObject(self.raw(), INFINITE) } == WAIT_OBJECT_0 {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.unminimize();
                    let _ = window.set_focus();
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::WAIT_TIMEOUT;
    #[test]
    fn repeat_launch_notifies_only_owner_and_restart_can_reacquire() {
        let name = HSTRING::from(format!(r"Local\CTW.Test.Owner.{}", std::process::id()));
        let first = Owner::claim(&name).unwrap().unwrap();
        assert_eq!(unsafe { WaitForSingleObject(first.raw(), 0) }, WAIT_TIMEOUT);
        assert!(Owner::claim(&name).unwrap().is_none());
        assert_eq!(
            unsafe { WaitForSingleObject(first.raw(), 100) },
            WAIT_OBJECT_0
        );
        assert_eq!(unsafe { WaitForSingleObject(first.raw(), 0) }, WAIT_TIMEOUT);
        drop(first);
        assert!(Owner::claim(&name).unwrap().is_some());
    }
}
