#[cfg(windows)]
mod imp {
    use crate::diag;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use std::thread;
    use std::time::Duration;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber,
        OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
        KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, VK_CONTROL, VK_LCONTROL,
        VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN,
    };

    const CF_UNICODETEXT: u32 = 13;

    fn wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn open_clipboard_retry() -> bool {
        for _ in 0..10 {
            if unsafe { OpenClipboard(ptr::null_mut()) } != 0 {
                return true;
            }
            thread::sleep(Duration::from_millis(12));
        }
        false
    }

    unsafe fn set_raw_format(format: u32, bytes: &[u8]) {
        let hmem = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len()) };
        if hmem.is_null() {
            return;
        }
        let dst = unsafe { GlobalLock(hmem) } as *mut u8;
        if !dst.is_null() {
            unsafe {
                ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
                GlobalUnlock(hmem);
                SetClipboardData(format, hmem);
            }
        }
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
                set_raw_format(fmt, &bytes);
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
            set_raw_format(CF_UNICODETEXT, bytes);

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
                    set_raw_format(exclude_fmt, &zero);
                }
                if history_fmt != 0 {
                    set_raw_format(history_fmt, &zero);
                }
                if cloud_fmt != 0 {
                    set_raw_format(cloud_fmt, &zero);
                }
            }
            CloseClipboard();
            Some(GetClipboardSequenceNumber())
        }
    }

    pub fn copy_to_clipboard(text: &str) {
        let _ = write_unicode_text(text, false);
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
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn send_single(inp: INPUT) -> u32 {
        unsafe { SendInput(1, &inp, std::mem::size_of::<INPUT>() as i32) }
    }

    fn send_ctrl_v() {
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
            thread::sleep(Duration::from_millis(12));
        }

        let s1 = send_single(make_key_input(VK_CONTROL, false));
        thread::sleep(Duration::from_millis(12));
        let s2 = send_single(make_key_input(b'V' as u16, false));
        thread::sleep(Duration::from_millis(12));
        let s3 = send_single(make_key_input(b'V' as u16, true));
        thread::sleep(Duration::from_millis(10));
        let s4 = send_single(make_key_input(VK_CONTROL, true));
        if s1 + s2 + s3 + s4 < 4 {
            diag::log(format!(
                "WARN: SendInput(Ctrl+V) partial send ({s1},{s2},{s3},{s4}) — target window may be elevated (Admin)"
            ));
        }
    }

    pub fn insert_text(text: &str, copy_only: bool, restore_clipboard: bool) {
        if copy_only {
            copy_to_clipboard(text);
            diag::log("Copied text to clipboard (copy_only=true)");
            return;
        }

        let snapshot = if restore_clipboard {
            Some(capture_snapshot())
        } else {
            None
        };

        let seq = write_unicode_text(text, restore_clipboard);
        if seq.is_none() {
            return;
        }

        thread::spawn(move || {
            // Brief settle time so target app observes updated clipboard
            thread::sleep(Duration::from_millis(35));
            send_ctrl_v();

            if let (Some(snap), Some(expected_seq)) = (snapshot, seq) {
                // Generous delay for Electron/Chromium/Office apps to finish pasting
                thread::sleep(Duration::from_millis(550));
                let now_seq = unsafe { GetClipboardSequenceNumber() };
                if now_seq == expected_seq {
                    restore_snapshot(snap);
                }
            }
        });
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn copy_to_clipboard(_text: &str) {}
    pub fn insert_text(_text: &str, _copy_only: bool, _restore_clipboard: bool) {}
}

pub use imp::{copy_to_clipboard, insert_text};
