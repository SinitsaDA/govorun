pub const SETTINGS_WINDOW_TITLE: &str = "Говорун — Настройки";

#[cfg(windows)]
mod imp {
    use super::SETTINGS_WINDOW_TITLE;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND,
    };
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, IsWindowVisible, PostMessageW, SW_HIDE, SW_RESTORE, SW_SHOW,
        SetForegroundWindow, ShowWindow, WM_CLOSE,
    };

    fn wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    pub struct SingleInstanceGuard {
        handle: HANDLE,
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe { CloseHandle(self.handle) };
            }
        }
    }

    /// Acquires a per-user named mutex. If another instance is already running,
    /// reveals its Settings window and returns `None`.
    pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
        let name = wide_null("Local\\SinitsaDA_Govorun_SingleInstance_v1");
        let handle = unsafe { CreateMutexW(ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            return Some(SingleInstanceGuard {
                handle: ptr::null_mut(),
            });
        }
        let err = unsafe { GetLastError() };
        if err == ERROR_ALREADY_EXISTS {
            unsafe {
                let title = wide_null(SETTINGS_WINDOW_TITLE);
                let hwnd = FindWindowW(ptr::null(), title.as_ptr());
                if !hwnd.is_null() {
                    ShowWindow(hwnd, SW_SHOW);
                    ShowWindow(hwnd, SW_RESTORE);
                    SetForegroundWindow(hwnd);
                }
                CloseHandle(handle);
            }
            return None;
        }
        Some(SingleInstanceGuard { handle })
    }

    pub fn show_window(hwnd_raw: isize) {
        if hwnd_raw == 0 {
            return;
        }
        unsafe {
            let hwnd = hwnd_raw as HWND;
            ShowWindow(hwnd, SW_SHOW);
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }

    pub fn hide_window(hwnd_raw: isize) {
        if hwnd_raw == 0 {
            return;
        }
        unsafe {
            ShowWindow(hwnd_raw as HWND, SW_HIDE);
        }
    }

    pub fn is_window_visible(hwnd_raw: isize) -> bool {
        if hwnd_raw == 0 {
            return true;
        }
        unsafe { IsWindowVisible(hwnd_raw as HWND) != 0 }
    }

    pub fn post_close(hwnd_raw: isize) {
        if hwnd_raw == 0 {
            return;
        }
        unsafe {
            let hwnd = hwnd_raw as HWND;
            ShowWindow(hwnd, SW_SHOW);
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub struct SingleInstanceGuard;

    pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
        Some(SingleInstanceGuard)
    }

    pub fn show_window(_hwnd_raw: isize) {}
    pub fn hide_window(_hwnd_raw: isize) {}
    pub fn is_window_visible(_hwnd_raw: isize) -> bool {
        true
    }
    pub fn post_close(_hwnd_raw: isize) {}
}

pub use imp::{acquire_single_instance, hide_window, is_window_visible, post_close, show_window};
