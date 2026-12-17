#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertOutcome {
    CopiedOnly,
    Pasted,
    KeptInClipboardSelfWindow,
    KeptInClipboardElevatedTarget,
    ClipboardFailed,
}

#[cfg(windows)]
mod imp {
    use super::InsertOutcome;
    use crate::diag;
    use crate::hotkey::GOVORUN_KEY_EXTRA_INFO;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::thread;
    use std::time::Duration;
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, GetLastError, GlobalFree, HANDLE, HWND,
    };
    use windows_sys::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    };
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber,
        OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
        KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, VK_LCONTROL, VK_LMENU,
        VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId,
    };

    const CF_UNICODETEXT: u32 = 13;

    static OWNER_HWND: AtomicIsize = AtomicIsize::new(0);
    static SELF_ELEVATED: OnceLock<bool> = OnceLock::new();

    pub fn set_owner_hwnd(hwnd: isize) {
        OWNER_HWND.store(hwnd, Ordering::SeqCst);
    }

    fn owner_hwnd() -> HWND {
        let raw = OWNER_HWND.load(Ordering::SeqCst);
        if raw == 0 {
            ptr::null_mut()
        } else {
            raw as HWND
        }
    }

    fn wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn open_clipboard_retry() -> bool {
        let owner = owner_hwnd();
        for attempt in 0..10 {
            let hwnd = if attempt < 6 { owner } else { ptr::null_mut() };
            if unsafe { OpenClipboard(hwnd) } != 0 {
                return true;
            }
            thread::sleep(Duration::from_millis(12));
        }
        false
    }

    unsafe fn set_raw_format(format: u32, bytes: &[u8]) -> bool {
        let hmem = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len()) };
        if hmem.is_null() {
            diag::log(format!("ERROR: GlobalAlloc failed for clipboard fmt={format}"));
            return false;
        }
        let dst = unsafe { GlobalLock(hmem) } as *mut u8;
        if dst.is_null() {
            unsafe { GlobalFree(hmem) };
            diag::log(format!("ERROR: GlobalLock failed for clipboard fmt={format}"));
            return false;
        }
        unsafe {
            ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
            GlobalUnlock(hmem);
            let res = SetClipboardData(format, hmem);
            if res.is_null() {
                let err = GetLastError();
                GlobalFree(hmem);
                diag::log(format!(
                    "ERROR: SetClipboardData(fmt={format}) failed (err={err})"
                ));
                return false;
            }
        }
        true
    }

    unsafe fn read_raw_format(format: u32) -> Option<Vec<u8>> {
        let h = unsafe { GetClipboardData(format) };
        if h.is_null() {
            return None;
        }
        let sz = unsafe { GlobalSize(h) };
        if sz == 0 || sz > 16 * 1024 * 1024 {
            return None;
        }
        let ptr_src = unsafe { GlobalLock(h) } as *const u8;
        if ptr_src.is_null() {
            return None;
        }
        let mut out = vec![0u8; sz];
        unsafe {
            ptr::copy_nonoverlapping(ptr_src, out.as_mut_ptr(), sz);
            GlobalUnlock(h);
        }
        Some(out)
    }

    struct ClipboardSnapshot {
        items: Vec<(u32, Vec<u8>)>,
    }

    fn capture_snapshot() -> ClipboardSnapshot {
        let mut items = Vec::new();
        if !open_clipboard_retry() {
            return ClipboardSnapshot { items };
        }
        unsafe {
            let html_fmt = RegisterClipboardFormatW(wide_null("HTML Format").as_ptr());
            let rtf_fmt = RegisterClipboardFormatW(wide_null("Rich Text Format").as_ptr());
            for fmt in [CF_UNICODETEXT, html_fmt, rtf_fmt] {
                if fmt != 0 {
                    if let Some(bytes) = read_raw_format(fmt) {
                        items.push((fmt, bytes));
                    }
                }
            }
            CloseClipboard();
        }
        ClipboardSnapshot { items }
    }

    fn restore_snapshot(snapshot: ClipboardSnapshot) {
        if !open_clipboard_retry() {
            return;
        }
        unsafe {
            EmptyClipboard();
            for (fmt, bytes) in snapshot.items {
                let _ = set_raw_format(fmt, &bytes);
            }
            CloseClipboard();
        }
    }

    fn write_unicode_text(text: &str, transient: bool) -> Option<u32> {
        if !open_clipboard_retry() {
            diag::log("ERROR: OpenClipboard failed after retries");
            return None;
        }
        let wide = wide_null(text);
        let byte_len = wide.len() * std::mem::size_of::<u16>();
        let bytes = unsafe { std::slice::from_raw_parts(wide.as_ptr() as *const u8, byte_len) };

        unsafe {
            EmptyClipboard();
            if !set_raw_format(CF_UNICODETEXT, bytes) {
                CloseClipboard();
                return None;
            }

            if transient {
                // Prevent Windows 10/11 Clipboard History (Win+V) and Cloud Clipboard from storing transient dictation
                let exclude_fmt = RegisterClipboardFormatW(
                    wide_null("ExcludeClipboardContentFromMonitorProcessing").as_ptr(),
                );
                let history_fmt = RegisterClipboardFormatW(
                    wide_null("CanIncludeInClipboardHistory").as_ptr(),
                );
                let cloud_fmt = RegisterClipboardFormatW(
                    wide_null("CanUploadToCloudClipboard").as_ptr(),
                );
                let zero = 0u32.to_le_bytes();
                if exclude_fmt != 0 {
                    let _ = set_raw_format(exclude_fmt, &zero);
                }
                if history_fmt != 0 {
                    let _ = set_raw_format(history_fmt, &zero);
                }
                if cloud_fmt != 0 {
                    let _ = set_raw_format(cloud_fmt, &zero);
                }
            }
            CloseClipboard();
            Some(GetClipboardSequenceNumber())
        }
    }

    pub fn copy_to_clipboard(text: &str) {
        let _ = write_unicode_text(text, false);
    }

    fn is_handle_elevated(process_handle: HANDLE) -> Option<bool> {
        unsafe {
            let mut token: HANDLE = ptr::null_mut();
            if OpenProcessToken(process_handle, TOKEN_QUERY, &mut token) == 0 {
                return None;
            }
            let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
            let mut ret_len = 0u32;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                &mut elevation as *mut _ as *mut core::ffi::c_void,
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut ret_len,
            );
            CloseHandle(token);
            if ok != 0 {
                Some(elevation.TokenIsElevated != 0)
            } else {
                None
            }
        }
    }

    fn is_self_elevated() -> bool {
        *SELF_ELEVATED.get_or_init(|| unsafe {
            is_handle_elevated(GetCurrentProcess()).unwrap_or(false)
        })
    }

    fn is_target_pid_elevated_blocked(pid: u32) -> bool {
        if pid == 0 || is_self_elevated() {
            return false;
        }
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return GetLastError() == ERROR_ACCESS_DENIED;
            }
            let elevated = is_handle_elevated(h).unwrap_or(false);
            CloseHandle(h);
            elevated
        }
    }

    fn window_class_name(hwnd: HWND) -> String {
        if hwnd.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 128];
        let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        if len <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
    }

    struct ForegroundInfo {
        is_self_window: bool,
        is_elevated_blocked: bool,
        class_name: String,
    }

    fn inspect_foreground() -> ForegroundInfo {
        unsafe {
            let fg = GetForegroundWindow();
            let our = owner_hwnd();
            let is_self_window = !fg.is_null() && !our.is_null() && fg == our;
            let mut pid = 0u32;
            if !fg.is_null() {
                GetWindowThreadProcessId(fg, &mut pid);
            }
            let is_elevated_blocked = !is_self_window && is_target_pid_elevated_blocked(pid);
            let class_name = window_class_name(fg);
            ForegroundInfo {
                is_self_window,
                is_elevated_blocked,
                class_name,
            }
        }
    }

    fn make_key_input(vk: u16, key_up: bool) -> INPUT {
        let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
        let is_extended = matches!(vk, VK_RMENU | VK_RCONTROL | VK_LWIN | VK_RWIN);
        let mut flags = 0u32;
        if key_up {
            flags |= KEYEVENTF_KEYUP;
        }
        if is_extended {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: scan,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: GOVORUN_KEY_EXTRA_INFO,
                },
            },
        }
    }

    fn send_single(inp: INPUT) -> u32 {
        unsafe { SendInput(1, &inp, std::mem::size_of::<INPUT>() as i32) }
    }

    fn send_ctrl_v(target_class: &str) -> bool {
        // Release ONLY modifiers that are genuinely still physically held down.
        // Never send stray Alt/Menu key-up events, which would focus the foreground Menu Bar!
        let mut released = 0u32;
        for vk in [
            VK_RMENU,
            VK_LMENU,
            VK_RSHIFT,
            VK_LSHIFT,
            VK_RCONTROL,
            VK_LCONTROL,
            VK_LWIN,
            VK_RWIN,
        ] {
            let down = unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 };
            if down {
                released += send_single(make_key_input(vk, true));
            }
        }
        if released > 0 {
            thread::sleep(Duration::from_millis(15));
        }

        let s1 = send_single(make_key_input(VK_LCONTROL, false));
        thread::sleep(Duration::from_millis(15));
        let s2 = send_single(make_key_input(b'V' as u16, false));
        thread::sleep(Duration::from_millis(15));
        let s3 = send_single(make_key_input(b'V' as u16, true));
        thread::sleep(Duration::from_millis(12));
        let s4 = send_single(make_key_input(VK_LCONTROL, true));
        let total = s1 + s2 + s3 + s4;
        if total < 4 {
            diag::log(format!(
                "WARN: SendInput(Ctrl+V) partial send ({s1},{s2},{s3},{s4}) to class='{target_class}' — target window may be elevated (Admin)"
            ));
            false
        } else {
            diag::log(format!("Paste sent (Ctrl+V) to class='{target_class}'"));
            true
        }
    }

    pub fn insert_text(text: &str, copy_only: bool, restore_clipboard: bool) -> InsertOutcome {
        if copy_only {
            if write_unicode_text(text, false).is_some() {
                diag::log("Copied text to clipboard (copy_only=true)");
                InsertOutcome::CopiedOnly
            } else {
                InsertOutcome::ClipboardFailed
            }
        } else {
            let fg = inspect_foreground();
            if fg.is_self_window {
                if write_unicode_text(text, false).is_some() {
                    diag::log(
                        "Paste skipped: Govorun window is focused — text kept in clipboard",
                    );
                    return InsertOutcome::KeptInClipboardSelfWindow;
                }
                return InsertOutcome::ClipboardFailed;
            }
            if fg.is_elevated_blocked {
                if write_unicode_text(text, false).is_some() {
                    diag::log(format!(
                        "Paste skipped: foreground window (class='{}') is elevated (Admin) — text kept in clipboard",
                        fg.class_name
                    ));
                    return InsertOutcome::KeptInClipboardElevatedTarget;
                }
                return InsertOutcome::ClipboardFailed;
            }

            let snapshot = if restore_clipboard {
                Some(capture_snapshot())
            } else {
                None
            };

            let seq = write_unicode_text(text, restore_clipboard);
            if seq.is_none() {
                return InsertOutcome::ClipboardFailed;
            }

            let target_class = fg.class_name;
            thread::spawn(move || {
                // Brief settle time so target app observes updated clipboard
                thread::sleep(Duration::from_millis(40));
                let sent_ok = send_ctrl_v(&target_class);

                if sent_ok {
                    if let (Some(snap), Some(expected_seq)) = (snapshot, seq) {
                        // Generous delay for WinUI3/Electron/Chromium/Office apps to finish pasting
                        thread::sleep(Duration::from_millis(600));
                        let now_seq = unsafe { GetClipboardSequenceNumber() };
                        if now_seq == expected_seq {
                            restore_snapshot(snap);
                        }
                    }
                }
            });
            InsertOutcome::Pasted
        }
    }

    /// Returns the lowercase executable filename (e.g. `"telegram.exe"`, `"code.exe"`)
    /// of the currently focused foreground window, for automatic dictation profiles.
    pub fn active_process_name() -> Option<String> {
        let fg = unsafe { GetForegroundWindow() };
        if fg.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        unsafe { GetWindowThreadProcessId(fg, &mut pid) };
        if pid == 0 {
            return None;
        }
        let hproc = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if hproc.is_null() {
            return None;
        }
        let mut buf = [0u16; 512];
        let mut len: u32 = buf.len() as u32;
        let ok = unsafe { QueryFullProcessImageNameW(hproc, 0, buf.as_mut_ptr(), &mut len) };
        unsafe { CloseHandle(hproc) };
        if ok == 0 || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        std::path::Path::new(&full)
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_ascii_lowercase())
    }

    /// Sends Ctrl+Z to the active window (used by standalone voice command "отменить последнее").
    pub fn send_ctrl_z() -> bool {
        let fg = inspect_foreground_window();
        if fg.is_self_process || fg.is_elevated_blocked {
            return false;
        }
        let mut inputs: Vec<INPUT> = Vec::with_capacity(4);
        inputs.push(make_key_input(VK_LCONTROL, false));
        inputs.push(make_key_input(0x5A, false)); // 'Z'
        inputs.push(make_key_input(0x5A, true));
        inputs.push(make_key_input(VK_LCONTROL, true));
        let sent = unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            )
        };
        sent as usize == inputs.len()
    }

    /// Reads UTF-16 clipboard text (`CF_UNICODETEXT`) if present.
    pub fn read_clipboard_text() -> Option<String> {
        if !open_clipboard_retry() {
            return None;
        }
        let bytes = unsafe { read_raw_format(CF_UNICODETEXT) };
        unsafe { CloseClipboard() };
        let bytes = bytes?;
        let u16s: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&w| w != 0)
            .collect();
        String::from_utf16(&u16s).ok()
    }
}

#[cfg(not(windows))]
mod imp {
    use super::InsertOutcome;

    pub fn set_owner_hwnd(_hwnd: isize) {}
    pub fn copy_to_clipboard(_text: &str) {}
    pub fn read_clipboard_text() -> Option<String> {
        None
    }
    pub fn active_process_name() -> Option<String> {
        None
    }
    pub fn send_ctrl_z() -> bool {
        false
    }
    pub fn insert_text(_text: &str, copy_only: bool, _restore_clipboard: bool) -> InsertOutcome {
        if copy_only {
            InsertOutcome::CopiedOnly
        } else {
            InsertOutcome::Pasted
        }
    }
}

pub use imp::{
    active_process_name, copy_to_clipboard, insert_text, read_clipboard_text, send_ctrl_z,
    set_owner_hwnd,
};
