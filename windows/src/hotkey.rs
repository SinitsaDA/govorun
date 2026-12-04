use crate::settings::{HotkeySpec, TriggerMode};

#[derive(Debug, Clone)]
pub enum HotkeyEvent {
    TriggerDown,
    TriggerUp,
    Cancel,
    Captured(HotkeySpec),
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, OnceLock};
    use std::thread;
    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        VK_ESCAPE, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RMENU, VK_RSHIFT,
        VK_RWIN,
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
        // Track currently held modifiers inside hook for reliability
        lctrl: bool,
        rctrl: bool,
        lalt: bool,
        ralt: bool,
        lshift: bool,
        rshift: bool,
        lwin: bool,
        rwin: bool,
        // For capturing single modifier press-and-release
        capture_pending_modifier: Option<u32>,
        callback: Option<Box<dyn Fn(HotkeyEvent) + Send + Sync>>,
    }

    impl Default for HookState {
        fn default() -> Self {
            Self {
                spec: HotkeySpec::default(),
                mode: TriggerMode::default(),
                capture_mode: false,
                is_recording: false,
                trigger_held: false,
                lctrl: false,
                rctrl: false,
                lalt: false,
                ralt: false,
                lshift: false,
                rshift: false,
                lwin: false,
                rwin: false,
                capture_pending_modifier: None,
                callback: None,
            }
        }
    }

    impl HookState {
        fn ctrl_held(&self) -> bool {
            self.lctrl || self.rctrl
        }
        fn alt_held(&self) -> bool {
            self.lalt || self.ralt
        }
        fn shift_held(&self) -> bool {
            self.lshift || self.rshift
        }
        fn win_held(&self) -> bool {
            self.lwin || self.rwin
        }

        fn update_modifier(&mut self, vk: u32, down: bool) {
            match vk {
                x if x == VK_LCONTROL as u32 => self.lctrl = down,
                x if x == VK_RCONTROL as u32 => self.rctrl = down,
                x if x == VK_LMENU as u32 => self.lalt = down,
                x if x == VK_RMENU as u32 => self.ralt = down,
                x if x == VK_LSHIFT as u32 => self.lshift = down,
                x if x == VK_RSHIFT as u32 => self.rshift = down,
                x if x == VK_LWIN as u32 => self.lwin = down,
                x if x == VK_RWIN as u32 => self.rwin = down,
                _ => {}
            }
        }

        fn emit(&self, ev: HotkeyEvent) {
            if let Some(cb) = &self.callback {
                cb(ev);
            }
        }
    }

    static HOOK_STATE: OnceLock<Mutex<HookState>> = OnceLock::new();
    static STARTED: AtomicBool = AtomicBool::new(false);

    fn state() -> &'static Mutex<HookState> {
        HOOK_STATE.get_or_init(|| Mutex::new(HookState::default()))
    }

    unsafe extern "system" fn ll_keyboard_proc(
        code: i32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if code >= 0 {
            let kb = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
            // Ignore our own injected keys (e.g. SendInput Ctrl+V)
            const LLKHF_INJECTED: u32 = 0x10;
            if (kb.flags & LLKHF_INJECTED) != 0 {
                return unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) };
            }

            let vk = kb.vkCode;
            let is_down = wparam as u32 == WM_KEYDOWN || wparam as u32 == WM_SYSKEYDOWN;
            let is_up = wparam as u32 == WM_KEYUP || wparam as u32 == WM_SYSKEYUP;

            if is_down || is_up {
                let mut swallow = false;
                let mut event_to_emit: Option<HotkeyEvent> = None;

                if let Ok(mut st) = state().lock() {
                    let was_mod = HotkeySpec::is_modifier_vk(vk);
                    st.update_modifier(vk, is_down);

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
                                    ctrl: st.ctrl_held(),
                                    alt: st.alt_held(),
                                    shift: st.shift_held(),
                                    win: st.win_held(),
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
                    } else {
                        // Cancel active recording on Escape
                        if is_down && vk == VK_ESCAPE as u32 && st.is_recording {
                            st.trigger_held = false;
                            event_to_emit = Some(HotkeyEvent::Cancel);
                            swallow = true;
                        } else if st.spec.is_modifier_only {
                            if vk == st.spec.vk_code {
                                if is_down && !st.trigger_held {
                                    st.trigger_held = true;
                                    event_to_emit = Some(HotkeyEvent::TriggerDown);
                                } else if is_up && st.trigger_held {
                                    st.trigger_held = false;
                                    if st.mode == TriggerMode::Hold {
                                        event_to_emit = Some(HotkeyEvent::TriggerUp);
                                    }
                                }
                            }
                        } else if vk == st.spec.vk_code {
                            let mods_match = st.ctrl_held() == st.spec.ctrl
                                && st.alt_held() == st.spec.alt
                                && st.shift_held() == st.spec.shift
                                && st.win_held() == st.spec.win;
                            if is_down && mods_match && !st.trigger_held {
                                st.trigger_held = true;
                                event_to_emit = Some(HotkeyEvent::TriggerDown);
                                swallow = true;
                            } else if is_up && st.trigger_held {
                                st.trigger_held = false;
                                if st.mode == TriggerMode::Hold {
                                    event_to_emit = Some(HotkeyEvent::TriggerUp);
                                }
                                swallow = true;
                            }
                        }
                    }

                    if let Some(ev) = event_to_emit {
                        st.emit(ev);
                    }
                }

                if swallow {
                    return 1;
                }
            }
        }
        unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
    }

    pub struct HotkeyMonitor;

    impl HotkeyMonitor {
        pub fn start(
            spec: HotkeySpec,
            mode: TriggerMode,
            callback: impl Fn(HotkeyEvent) + Send + Sync + 'static,
        ) -> Self {
            if let Ok(mut st) = state().lock() {
                st.spec = spec;
                st.mode = mode;
                st.callback = Some(Box::new(callback));
            }
            if !STARTED.swap(true, Ordering::SeqCst) {
                thread::Builder::new()
                    .name("govorun-hotkey-hook".into())
                    .spawn(|| unsafe {
                        let hook = SetWindowsHookExW(
                            WH_KEYBOARD_LL,
                            Some(ll_keyboard_proc),
                            std::ptr::null_mut(),
                            0,
                        );
                        if hook.is_null() {
                            eprintln!("Failed to install WH_KEYBOARD_LL hook");
                            return;
                        }
                        let mut msg: MSG = std::mem::zeroed();
                        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                            TranslateMessage(&msg);
                            DispatchMessageW(&msg);
                        }
                        UnhookWindowsHookEx(hook);
                    })
                    .ok();
            }
            Self
        }

        pub fn configure(&self, spec: HotkeySpec, mode: TriggerMode) {
            if let Ok(mut st) = state().lock() {
                st.spec = spec;
                st.mode = mode;
                st.trigger_held = false;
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
