use crate::settings::{HotkeySpec, TriggerMode};

/// Unique `dwExtraInfo` marker placed on synthetic key events sent by Govorun itself
/// (fits in 32-bit `usize` on x86 and 64-bit `usize` on x64).
pub const GOVORUN_KEY_EXTRA_INFO: usize = 0x4756_524E;

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum HotkeyEvent {
    TriggerDown,
    TriggerUp,
    Cancel,
    Captured(HotkeySpec),
    HookVerified { injected: bool },
}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::diag;
    use std::ptr;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{self, Sender};
    use std::sync::{Mutex, OnceLock};
    use std::thread;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_ESCAPE, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN,
        VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, KBDLLHOOKSTRUCT, MSG, SetWindowsHookExW,
        TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN,
        WM_SYSKEYUP,
    };

    struct HookState {
        spec: HotkeySpec,
        mode: TriggerMode,
        capture_mode: bool,
        is_recording: bool,
        trigger_held: bool,
        last_trigger_down: Option<Instant>,
        capture_pending_modifier: Option<u32>,
    }

    impl Default for HookState {
        fn default() -> Self {
            Self {
                spec: HotkeySpec::default(),
                mode: TriggerMode::default(),
                capture_mode: false,
                is_recording: false,
                trigger_held: false,
                last_trigger_down: None,
                capture_pending_modifier: None,
            }
        }
    }

    static HOOK_STATE: OnceLock<Mutex<HookState>> = OnceLock::new();
    static EVENT_TX: OnceLock<Mutex<Option<Sender<HotkeyEvent>>>> = OnceLock::new();
    static STARTED: AtomicBool = AtomicBool::new(false);
    static FIRST_KEY_LOGGED: AtomicBool = AtomicBool::new(false);

    const LLKHF_EXTENDED: u32 = 0x01;
    const LLKHF_INJECTED: u32 = 0x10;
    const LLKHF_ALTDOWN: u32 = 0x20;

    fn state() -> &'static Mutex<HookState> {
        HOOK_STATE.get_or_init(|| Mutex::new(HookState::default()))
    }

    fn event_tx_slot() -> &'static Mutex<Option<Sender<HotkeyEvent>>> {
        EVENT_TX.get_or_init(|| Mutex::new(None))
    }

    #[inline]
    fn normalize_vk(vk: u32, flags: u32) -> u32 {
        let ext = (flags & LLKHF_EXTENDED) != 0;
        match vk {
            x if x == VK_CONTROL as u32 => {
                if ext {
                    VK_RCONTROL as u32
                } else {
                    VK_LCONTROL as u32
                }
            }
            x if x == VK_MENU as u32 => {
                if ext {
                    VK_RMENU as u32
                } else {
                    VK_LMENU as u32
                }
            }
            _ => vk,
        }
    }

    #[inline]
    fn vk_is_physically_down(vk: u16) -> bool {
        unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
    }

    #[inline]
    fn ctrl_down() -> bool {
        vk_is_physically_down(VK_LCONTROL)
            || vk_is_physically_down(VK_RCONTROL)
            || vk_is_physically_down(VK_CONTROL)
    }

    #[inline]
    fn alt_down(flags: u32) -> bool {
        vk_is_physically_down(VK_LMENU)
            || vk_is_physically_down(VK_RMENU)
            || vk_is_physically_down(VK_MENU)
            || (flags & LLKHF_ALTDOWN) != 0
    }

    #[inline]
    fn shift_down() -> bool {
        vk_is_physically_down(VK_LSHIFT)
            || vk_is_physically_down(VK_RSHIFT)
            || vk_is_physically_down(VK_SHIFT)
    }

    #[inline]
    fn win_down() -> bool {
        vk_is_physically_down(VK_LWIN) || vk_is_physically_down(VK_RWIN)
    }

    /// Low-level Windows keyboard hook.
    /// CRITICAL: Must return immediately (< 1 ms) and NEVER call UI/egui/blocking I/O
    /// so Windows never hits LowLevelHooksTimeout (300 ms) and silently removes the hook.
    unsafe extern "system" fn ll_keyboard_proc(
        code: i32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if code >= 0 {
            let kb = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
            // Ignore ONLY our own synthetic key events (e.g. SendInput Ctrl+V),
            // NOT external injected keys from remote desktop (Aspia/RDP/AnyDesk)
            // or virtual/macro keyboard drivers.
            if kb.dwExtraInfo == GOVORUN_KEY_EXTRA_INFO {
                return unsafe { CallNextHookEx(ptr::null_mut(), code, wparam, lparam) };
            }

            let flags = kb.flags;
            let vk = normalize_vk(kb.vkCode, flags);
            let msg = wparam as u32;
            let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;

            if is_down || is_up {
                let first_key_ev = if is_down && !FIRST_KEY_LOGGED.swap(true, Ordering::Relaxed) {
                    Some(HotkeyEvent::HookVerified {
                        injected: (flags & LLKHF_INJECTED) != 0,
                    })
                } else {
                    None
                };

                let mut swallow = false;
                let mut event_to_emit: Option<HotkeyEvent> = None;

                // Use try_lock so the hook can NEVER stall waiting on another thread
                if let Ok(mut st) = state().try_lock() {
                    let was_mod = HotkeySpec::is_modifier_vk(vk);

                    if st.capture_mode {
                        if is_down {
                            if vk == VK_ESCAPE as u32 {
                                st.capture_mode = false;
                                st.capture_pending_modifier = None;
                                swallow = true;
                            } else if was_mod {
                                st.capture_pending_modifier = Some(vk);
                                swallow = true;
                            } else {
                                let captured = HotkeySpec {
                                    vk_code: vk,
                                    ctrl: ctrl_down(),
                                    alt: alt_down(flags),
                                    shift: shift_down(),
                                    win: win_down(),
                                    is_modifier_only: false,
                                };
                                st.capture_mode = false;
                                st.capture_pending_modifier = None;
                                event_to_emit = Some(HotkeyEvent::Captured(captured));
                                swallow = true;
                            }
                        } else if is_up && was_mod {
                            if st.capture_pending_modifier == Some(vk) {
                                let captured = HotkeySpec {
                                    vk_code: vk,
                                    ctrl: false,
                                    alt: false,
                                    shift: false,
                                    win: false,
                                    is_modifier_only: true,
                                };
                                st.capture_mode = false;
                                st.capture_pending_modifier = None;
                                event_to_emit = Some(HotkeyEvent::Captured(captured));
                                swallow = true;
                            }
                        }
                    } else if is_down && vk == VK_ESCAPE as u32 && st.is_recording {
                        st.trigger_held = false;
                        st.last_trigger_down = None;
                        event_to_emit = Some(HotkeyEvent::Cancel);
                        swallow = true;
                    } else if st.spec.is_modifier_only {
                        if vk == st.spec.vk_code {
                            if is_down {
                                // Always swallow the configured modifier trigger (e.g. Right Alt)
                                // so releasing Alt never activates the foreground window's Menu Bar!
                                swallow = true;
                                // Auto-recover if a prior key-up was missed (UAC/elevated window)
                                let stale = st.trigger_held
                                    && !st.is_recording
                                    && st
                                        .last_trigger_down
                                        .is_some_and(|t| t.elapsed() > Duration::from_millis(700));
                                if !st.trigger_held || stale {
                                    st.trigger_held = true;
                                    st.last_trigger_down = Some(Instant::now());
                                    event_to_emit = Some(HotkeyEvent::TriggerDown);
                                } else {
                                    // Refresh timestamp on continuous OS key-repeat
                                    st.last_trigger_down = Some(Instant::now());
                                }
                            } else if is_up {
                                // Always swallow release of our configured modifier hotkey
                                swallow = true;
                                if st.trigger_held {
                                    st.trigger_held = false;
                                    st.last_trigger_down = None;
                                    if st.mode == TriggerMode::Hold {
                                        event_to_emit = Some(HotkeyEvent::TriggerUp);
                                    }
                                }
                            }
                        }
                    } else if vk == st.spec.vk_code {
                        if is_down {
                            let stale = st.trigger_held
                                && !st.is_recording
                                && st
                                    .last_trigger_down
                                    .is_some_and(|t| t.elapsed() > Duration::from_millis(700));
                            if st.trigger_held && !stale {
                                // Swallow OS key auto-repeat while holding the hotkey
                                st.last_trigger_down = Some(Instant::now());
                                swallow = true;
                            } else {
                                let mods_match = ctrl_down() == st.spec.ctrl
                                    && alt_down(flags) == st.spec.alt
                                    && shift_down() == st.spec.shift
                                    && win_down() == st.spec.win;
                                if mods_match {
                                    st.trigger_held = true;
                                    st.last_trigger_down = Some(Instant::now());
                                    event_to_emit = Some(HotkeyEvent::TriggerDown);
                                    swallow = true;
                                }
                            }
                        } else if is_up && st.trigger_held {
                            st.trigger_held = false;
                            st.last_trigger_down = None;
                            swallow = true;
                            if st.mode == TriggerMode::Hold {
                                event_to_emit = Some(HotkeyEvent::TriggerUp);
                            }
                        }
                    }
                }

                // Send strictly AFTER dropping HOOK_STATE lock, via non-blocking channel!
                if first_key_ev.is_some() || event_to_emit.is_some() {
                    if let Ok(guard) = event_tx_slot().try_lock() {
                        if let Some(tx) = guard.as_ref() {
                            if let Some(ev0) = first_key_ev {
                                let _ = tx.send(ev0);
                            }
                            if let Some(ev) = event_to_emit {
                                let _ = tx.send(ev);
                            }
                        }
                    }
                }

                if swallow {
                    return 1;
                }
            }
        }
        unsafe { CallNextHookEx(ptr::null_mut(), code, wparam, lparam) }
    }

    pub struct HotkeyMonitor;

    impl HotkeyMonitor {
        pub fn start(
            spec: HotkeySpec,
            mode: TriggerMode,
            callback: impl Fn(HotkeyEvent) + Send + Sync + 'static,
        ) -> Self {
            if let Ok(mut st) = state().lock() {
                st.spec = spec.clone();
                st.mode = mode;
                st.trigger_held = false;
                st.last_trigger_down = None;
            }

            let (tx, rx) = mpsc::channel::<HotkeyEvent>();
            if let Ok(mut slot) = event_tx_slot().lock() {
                *slot = Some(tx);
            }

            // Dedicated event-dispatch thread completely decoupled from WH_KEYBOARD_LL
            thread::Builder::new()
                .name("govorun-hotkey-dispatch".into())
                .spawn(move || {
                    while let Ok(ev) = rx.recv() {
                        callback(ev);
                    }
                })
                .ok();

            if !STARTED.swap(true, Ordering::SeqCst) {
                let spec_label = spec.display_name();
                thread::Builder::new()
                    .name("govorun-hotkey-hook".into())
                    .spawn(move || unsafe {
                        let hmod = GetModuleHandleW(ptr::null());
                        let hook = SetWindowsHookExW(
                            WH_KEYBOARD_LL,
                            Some(ll_keyboard_proc),
                            hmod,
                            0,
                        );
                        if hook.is_null() {
                            let err = windows_sys::Win32::Foundation::GetLastError();
                            diag::log(format!(
                                "ERROR: SetWindowsHookExW(WH_KEYBOARD_LL) failed (err={err})"
                            ));
                            return;
                        }
                        diag::log(format!(
                            "Hotkey hook installed (WH_KEYBOARD_LL), hotkey='{spec_label}', mode={mode:?}"
                        ));
                        let mut msg: MSG = std::mem::zeroed();
                        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                            TranslateMessage(&msg);
                            DispatchMessageW(&msg);
                        }
                        UnhookWindowsHookEx(hook);
                        diag::log("Hotkey hook uninstalled");
                    })
                    .ok();
            }
            Self
        }

        pub fn configure(&self, spec: HotkeySpec, mode: TriggerMode) {
            if let Ok(mut st) = state().lock() {
                diag::log(format!(
                    "Hotkey configured: '{}' (vk=0x{:02X}, mod_only={}), mode={mode:?}",
                    spec.display_name(),
                    spec.vk_code,
                    spec.is_modifier_only
                ));
                st.spec = spec;
                st.mode = mode;
                st.trigger_held = false;
                st.last_trigger_down = None;
            }
        }

        pub fn set_recording(&self, recording: bool) {
            if let Ok(mut st) = state().lock() {
                st.is_recording = recording;
            }
        }

        pub fn set_capture_mode(&self, capture: bool) {
            if let Ok(mut st) = state().lock() {
                st.capture_mode = capture;
                st.capture_pending_modifier = None;
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub struct HotkeyMonitor;

    impl HotkeyMonitor {
        pub fn start(
            _spec: HotkeySpec,
            _mode: TriggerMode,
            _callback: impl Fn(HotkeyEvent) + Send + Sync + 'static,
        ) -> Self {
            Self
        }

        pub fn configure(&self, _spec: HotkeySpec, _mode: TriggerMode) {}
        pub fn set_recording(&self, _recording: bool) {}
        pub fn set_capture_mode(&self, _capture: bool) {}
    }
}

pub use imp::HotkeyMonitor;
