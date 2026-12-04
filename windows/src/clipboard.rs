#[cfg(windows)]
mod imp {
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
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_CONTROL,
        VK_LMENU, VK_LSHIFT, VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_SHIFT,
    };

    const CF_UNICODETEXT: u32 = 13;

    fn wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn open_clipboard_retry() -> bool {
        for _ in 0..8 {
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
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: if key_up { KEYEVENTF_KEYUP } else { 0 },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn send_ctrl_v() {
        // Release potentially lingering modifier keys before sending Ctrl+V
        let inputs = [
            make_key_input(VK_RMENU, true),
            make_key_input(VK_LMENU, true),
            make_key_input(VK_MENU, true),
            make_key_input(VK_RSHIFT, true),
            make_key_input(VK_LSHIFT, true),
            make_key_input(VK_SHIFT, true),
            make_key_input(VK_RCONTROL, true),
            make_key_input(VK_CONTROL, false),
            make_key_input(b'V' as u16, false),
            make_key_input(b'V' as u16, true),
            make_key_input(VK_CONTROL, true),
        ];
        unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            );
        }
    }

    pub fn insert_text(text: &str, copy_only: bool, restore_clipboard: bool) {
        if copy_only {
            copy_to_clipboard(text);
            return;
        }

        let snapshot = if restore_clipboard {
            Some(capture_snapshot())
        } else {
            None
        };

        let seq = write_unicode_text(text, restore_clipboard);

        thread::spawn(move || {
            // Brief settle time so target app observes updated clipboard
            thread::sleep(Duration::from_millis(30));
            send_ctrl_v();

            if let (Some(snap), Some(expected_seq)) = (snapshot, seq) {
                // Generous delay for Electron/Chromium/Office apps to finish pasting
                thread::sleep(Duration::from_millis(520));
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
