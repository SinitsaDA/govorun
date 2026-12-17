use crate::settings::{HotkeySpec, TriggerMode};
use std::time::{Duration, Instant};

/// Unique `dwExtraInfo` marker placed on synthetic key events sent by Govorun itself
/// (fits in 32-bit `usize` on x86 and 64-bit `usize` on x64).
pub const GOVORUN_KEY_EXTRA_INFO: usize = 0x4756_524E;

const VK_CONTROL_U32: u32 = 0x11;
const VK_MENU_U32: u32 = 0x12;
const VK_ESCAPE_U32: u32 = 0x1B;
const VK_LSHIFT_U32: u32 = 0xA0;
const VK_RSHIFT_U32: u32 = 0xA1;
const VK_LCONTROL_U32: u32 = 0xA2;
const VK_RCONTROL_U32: u32 = 0xA3;
const VK_LMENU_U32: u32 = 0xA4;
const VK_RMENU_U32: u32 = 0xA5;
const VK_LWIN_U32: u32 = 0x5B;
const VK_RWIN_U32: u32 = 0x5C;

pub const LLKHF_EXTENDED: u32 = 0x01;
pub const LLKHF_INJECTED: u32 = 0x10;
pub const LLKHF_ALTDOWN: u32 = 0x20;

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotkeyEvent {
    TriggerDown,
    TriggerUp,
    Cancel,
    Captured(HotkeySpec),
    CaptureCancelled,
    HookVerified { injected: bool },
}

#[derive(Debug, Clone, Copy, Default)]
struct PhysMods {
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
}

#[derive(Debug, Clone, Default)]
struct TrackedMods {
    lctrl: bool,
    rctrl: bool,
    lalt: bool,
    ralt: bool,
    lshift: bool,
    rshift: bool,
    lwin: bool,
    rwin: bool,
    last_updated: Option<Instant>,
}

impl TrackedMods {
    fn reset(&mut self) {
        *self = Self::default();
    }

    fn update(&mut self, vk: u32, down: bool, now: Instant) {
        let matched = match vk {
            VK_LCONTROL_U32 => {
                self.lctrl = down;
                true
            }
            VK_RCONTROL_U32 => {
                self.rctrl = down;
                true
            }
            VK_LMENU_U32 => {
                self.lalt = down;
                true
            }
            VK_RMENU_U32 => {
                self.ralt = down;
                true
            }
            VK_LSHIFT_U32 => {
                self.lshift = down;
                true
            }
            VK_RSHIFT_U32 => {
                self.rshift = down;
                true
            }
            VK_LWIN_U32 => {
                self.lwin = down;
                true
            }
            VK_RWIN_U32 => {
                self.rwin = down;
                true
            }
            _ => false,
        };
        if matched {
            self.last_updated = Some(now);
        }
    }

    /// Auto-heal any modifier whose key-up was missed (e.g. UAC / elevated window)
    fn heal_stale(&mut self, phys: PhysMods, injected: bool, now: Instant) {
        let Some(ts) = self.last_updated else {
            return;
        };
        let elapsed = now.saturating_duration_since(ts);
        // For physical keyboards, trust OS state after 450 ms; for remote/injected input
        // (Aspia/RDP where GetAsyncKeyState may lag), wait 4 s of modifier inactivity.
        let threshold = if injected {
            Duration::from_secs(4)
        } else {
            Duration::from_millis(450)
        };
        if elapsed < threshold {
            return;
        }
        if !phys.ctrl {
            self.lctrl = false;
            self.rctrl = false;
        }
        if !phys.alt {
            self.lalt = false;
            self.ralt = false;
        }
        if !phys.shift {
            self.lshift = false;
            self.rshift = false;
        }
        if !phys.win {
            self.lwin = false;
            self.rwin = false;
        }
    }

    fn ctrl(&self) -> bool {
        self.lctrl || self.rctrl
    }
    fn alt(&self) -> bool {
        self.lalt || self.ralt
    }
    fn shift(&self) -> bool {
        self.lshift || self.rshift
    }
    fn win(&self) -> bool {
        self.lwin || self.rwin
    }
}

#[inline]
fn normalize_vk(vk: u32, flags: u32) -> u32 {
    let ext = (flags & LLKHF_EXTENDED) != 0;
    match vk {
        VK_CONTROL_U32 => {
            if ext {
                VK_RCONTROL_U32
            } else {
                VK_LCONTROL_U32
            }
        }
        VK_MENU_U32 => {
            if ext {
                VK_RMENU_U32
            } else {
                VK_LMENU_U32
            }
        }
        _ => vk,
    }
}

struct HookState {
    spec: HotkeySpec,
    mode: TriggerMode,
    capture_mode: bool,
    is_recording: bool,
    trigger_held: bool,
    last_trigger_down: Option<Instant>,
    capture_pending_modifier: Option<u32>,
    capture_swallow_up_vk: Option<u32>,
    mods: TrackedMods,
    capture_mods: TrackedMods,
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
            capture_swallow_up_vk: None,
            mods: TrackedMods::default(),
            capture_mods: TrackedMods::default(),
        }
    }
}

struct KeyProcessOutcome {
    swallow: bool,
    event: Option<HotkeyEvent>,
}

impl HookState {
    fn process_key(
        &mut self,
        raw_vk: u32,
        flags: u32,
        is_down: bool,
        is_up: bool,
        phys: PhysMods,
        now: Instant,
    ) -> KeyProcessOutcome {
        let vk = normalize_vk(raw_vk, flags);
        let was_mod = HotkeySpec::is_modifier_vk(vk);
        let injected = (flags & LLKHF_INJECTED) != 0;

        // Always keep tracked modifiers updated
        if was_mod {
            if is_down {
                self.mods.update(vk, true, now);
            } else if is_up {
                self.mods.update(vk, false, now);
            }
        }

        // Swallow the trailing key-up of the key that just finished capture mode
        if is_up && self.capture_swallow_up_vk == Some(vk) {
            self.capture_swallow_up_vk = None;
            return KeyProcessOutcome {
                swallow: true,
                event: None,
            };
        }

        let mut swallow = false;
        let mut event = None;

        if self.capture_mode {
            if is_down {
                if vk == VK_ESCAPE_U32 {
                    self.capture_mode = false;
                    self.capture_pending_modifier = None;
                    self.capture_mods.reset();
                    event = Some(HotkeyEvent::CaptureCancelled);
                    swallow = true;
                } else if was_mod {
                    // Track modifiers inside HookState because swallowing prevents Windows
                    // from updating GetAsyncKeyState for these modifier keys!
                    self.capture_mods.update(vk, true, now);
                    self.capture_pending_modifier = Some(vk);
                    swallow = true;
                } else {
                    let captured = HotkeySpec {
                        vk_code: vk,
                        ctrl: self.capture_mods.ctrl() || phys.ctrl,
                        alt: self.capture_mods.alt()
                            || phys.alt
                            || (flags & LLKHF_ALTDOWN) != 0,
                        shift: self.capture_mods.shift() || phys.shift,
                        win: self.capture_mods.win() || phys.win,
                        is_modifier_only: false,
                    };
                    self.capture_mode = false;
                    self.capture_pending_modifier = None;
                    self.capture_mods.reset();
                    self.capture_swallow_up_vk = Some(vk);
                    event = Some(HotkeyEvent::Captured(captured));
                    swallow = true;
                }
            } else if is_up && was_mod {
                self.capture_mods.update(vk, false, now);
                if self.capture_pending_modifier == Some(vk) {
                    let captured = HotkeySpec {
                        vk_code: vk,
                        ctrl: false,
                        alt: false,
                        shift: false,
                        win: false,
                        is_modifier_only: true,
                    };
                    self.capture_mode = false;
                    self.capture_pending_modifier = None;
                    self.capture_mods.reset();
                    event = Some(HotkeyEvent::Captured(captured));
                    swallow = true;
                } else {
                    swallow = true;
                }
            }
            return KeyProcessOutcome { swallow, event };
        }

        if is_down && vk == VK_ESCAPE_U32 && self.is_recording {
            self.trigger_held = false;
            self.last_trigger_down = None;
            event = Some(HotkeyEvent::Cancel);
            swallow = true;
        } else if self.spec.is_modifier_only {
            if vk == self.spec.vk_code {
                if is_down {
                    // Always swallow the configured modifier trigger (e.g. Right Alt / Right Ctrl)
                    // so releasing Alt never activates the foreground window's Menu Bar.
                    swallow = true;
                    let stale = self.trigger_held
                        && !self.is_recording
                        && self
                            .last_trigger_down
                            .is_some_and(|t| now.saturating_duration_since(t) > Duration::from_millis(700));
                    if !self.trigger_held || stale {
                        self.trigger_held = true;
                        self.last_trigger_down = Some(now);
                        event = Some(HotkeyEvent::TriggerDown);
                    } else {
                        self.last_trigger_down = Some(now);
                    }
                } else if is_up {
                    swallow = true;
                    if self.trigger_held {
                        self.trigger_held = false;
                        self.last_trigger_down = None;
                        if self.mode == TriggerMode::Hold {
                            event = Some(HotkeyEvent::TriggerUp);
                        }
                    }
                }
            }
        } else if vk == self.spec.vk_code {
            if is_down {
                let stale = self.trigger_held
                    && !self.is_recording
                    && self
                        .last_trigger_down
                        .is_some_and(|t| now.saturating_duration_since(t) > Duration::from_millis(700));
                if self.trigger_held && !stale {
                    // Swallow OS key auto-repeat while holding the hotkey
                    self.last_trigger_down = Some(now);
                    swallow = true;
                } else {
                    self.mods.heal_stale(phys, injected, now);
                    let eff_ctrl = self.mods.ctrl() || phys.ctrl;
                    let eff_alt =
                        self.mods.alt() || phys.alt || (flags & LLKHF_ALTDOWN) != 0;
                    let eff_shift = self.mods.shift() || phys.shift;
                    let eff_win = self.mods.win() || phys.win;

                    let mods_match = eff_ctrl == self.spec.ctrl
                        && eff_alt == self.spec.alt
                        && eff_shift == self.spec.shift
                        && eff_win == self.spec.win;
                    if mods_match {
                        self.trigger_held = true;
                        self.last_trigger_down = Some(now);
                        event = Some(HotkeyEvent::TriggerDown);
                        swallow = true;
                    }
                }
            } else if is_up && self.trigger_held {
                self.trigger_held = false;
                self.last_trigger_down = None;
                swallow = true;
                if self.mode == TriggerMode::Hold {
                    event = Some(HotkeyEvent::TriggerUp);
                }
            }
        } else if is_up && was_mod && self.trigger_held && self.mode == TriggerMode::Hold {
            // If user releases a required modifier before releasing the main key (e.g. releases Alt
            // slightly before releasing A in Alt+A Hold mode), cleanly stop recording right away.
            let required_mod_released = (self.spec.ctrl && !self.mods.ctrl())
                || (self.spec.alt && !self.mods.alt())
                || (self.spec.shift && !self.mods.shift())
                || (self.spec.win && !self.mods.win());
            if required_mod_released {
                self.trigger_held = false;
                self.last_trigger_down = None;
                self.capture_swallow_up_vk = Some(self.spec.vk_code);
                event = Some(HotkeyEvent::TriggerUp);
            }
        }

        KeyProcessOutcome { swallow, event }
    }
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
    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU,
        VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, KBDLLHOOKSTRUCT, MSG, SetWindowsHookExW,
        TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN,
        WM_SYSKEYUP,
    };

    static HOOK_STATE: OnceLock<Mutex<HookState>> = OnceLock::new();
    static EVENT_TX: OnceLock<Mutex<Option<Sender<HotkeyEvent>>>> = OnceLock::new();
    static STARTED: AtomicBool = AtomicBool::new(false);
    static FIRST_KEY_LOGGED: AtomicBool = AtomicBool::new(false);

    fn state() -> &'static Mutex<HookState> {
        HOOK_STATE.get_or_init(|| Mutex::new(HookState::default()))
    }

    fn event_tx_slot() -> &'static Mutex<Option<Sender<HotkeyEvent>>> {
        EVENT_TX.get_or_init(|| Mutex::new(None))
    }

    #[inline]
    fn vk_is_physically_down(vk: u16) -> bool {
        unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
    }

    #[inline]
    fn read_phys_mods() -> PhysMods {
        PhysMods {
            ctrl: vk_is_physically_down(VK_LCONTROL)
                || vk_is_physically_down(VK_RCONTROL)
                || vk_is_physically_down(VK_CONTROL),
            alt: vk_is_physically_down(VK_LMENU)
                || vk_is_physically_down(VK_RMENU)
                || vk_is_physically_down(VK_MENU),
            shift: vk_is_physically_down(VK_LSHIFT)
                || vk_is_physically_down(VK_RSHIFT)
                || vk_is_physically_down(VK_SHIFT),
            win: vk_is_physically_down(VK_LWIN) || vk_is_physically_down(VK_RWIN),
        }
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

                let phys = read_phys_mods();
                let now = Instant::now();
                let mut swallow = false;
                let mut event_to_emit = None;

                // Use try_lock so the hook can NEVER stall waiting on another thread
                if let Ok(mut st) = state().try_lock() {
                    let out = st.process_key(kb.vkCode, flags, is_down, is_up, phys, now);
                    swallow = out.swallow;
                    event_to_emit = out.event;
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
                st.mods.reset();
                st.capture_mods.reset();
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
                    "Hotkey configured: '{}' (vk=0x{:02X}, ctrl={}, alt={}, shift={}, win={}, mod_only={}), mode={mode:?}",
                    spec.display_name(),
                    spec.vk_code,
                    spec.ctrl,
                    spec.alt,
                    spec.shift,
                    spec.win,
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
                st.capture_swallow_up_vk = None;
                st.capture_mods.reset();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captures_alt_plus_a_even_when_phys_state_is_false() {
        let mut st = HookState::default();
        st.capture_mode = true;
        let t = Instant::now();
        let no_phys = PhysMods::default();

        // Press Left Alt (swallowed -> Windows GetAsyncKeyState stays false)
        let r1 = st.process_key(VK_LMENU_U32, LLKHF_INJECTED, true, false, no_phys, t);
        assert!(r1.swallow);
        assert!(r1.event.is_none());

        // Press 'A' (0x41) while Alt is held -> must capture Alt + A!
        let r2 = st.process_key(0x41, LLKHF_INJECTED, true, false, no_phys, t);
        assert!(r2.swallow);
        assert_eq!(
            r2.event,
            Some(HotkeyEvent::Captured(HotkeySpec {
                vk_code: 0x41,
                ctrl: false,
                alt: true,
                shift: false,
                win: false,
                is_modifier_only: false,
            }))
        );
        assert!(!st.capture_mode);

        // Trailing 'A' key-up is swallowed, Alt key-up resets modifier state
        let r3 = st.process_key(0x41, LLKHF_INJECTED, false, true, no_phys, t);
        assert!(r3.swallow);
        let r4 = st.process_key(VK_LMENU_U32, LLKHF_INJECTED, false, true, no_phys, t);
        assert!(!r4.swallow);
        assert!(!st.mods.alt());
    }

    #[test]
    fn triggers_alt_plus_a_via_injected_input_and_stops_on_alt_release() {
        let mut st = HookState::default();
        st.spec = HotkeySpec {
            vk_code: 0x41,
            ctrl: false,
            alt: true,
            shift: false,
            win: false,
            is_modifier_only: false,
        };
        st.mode = TriggerMode::Hold;
        let t = Instant::now();
        let no_phys = PhysMods::default();

        // Alt down (injected, GetAsyncKeyState lags as false)
        let r1 = st.process_key(VK_LMENU_U32, LLKHF_INJECTED, true, false, no_phys, t);
        assert!(!r1.swallow);
        assert!(r1.event.is_none());

        // 'A' down -> TriggerDown!
        let r2 = st.process_key(0x41, LLKHF_INJECTED, true, false, no_phys, t);
        assert!(r2.swallow);
        assert_eq!(r2.event, Some(HotkeyEvent::TriggerDown));

        // Release Alt before releasing A -> TriggerUp immediately!
        let r3 = st.process_key(VK_LMENU_U32, LLKHF_INJECTED, false, true, no_phys, t);
        assert_eq!(r3.event, Some(HotkeyEvent::TriggerUp));

        // Release A -> swallowed, no duplicate TriggerUp
        let r4 = st.process_key(0x41, LLKHF_INJECTED, false, true, no_phys, t);
        assert!(r4.swallow);
        assert!(r4.event.is_none());
    }

    #[test]
    fn captures_single_right_alt_and_handles_esc_cancel() {
        let mut st = HookState::default();
        st.capture_mode = true;
        let t = Instant::now();
        let no_phys = PhysMods::default();

        // Esc cancels capture and notifies UI
        let r_esc = st.process_key(VK_ESCAPE_U32, 0, true, false, no_phys, t);
        assert!(r_esc.swallow);
        assert_eq!(r_esc.event, Some(HotkeyEvent::CaptureCancelled));
        assert!(!st.capture_mode);

        // Single Right Alt press and release (using generic VK_MENU + LLKHF_EXTENDED)
        st.capture_mode = true;
        let r1 = st.process_key(VK_MENU_U32, LLKHF_EXTENDED, true, false, no_phys, t);
        assert!(r1.swallow);
        assert!(r1.event.is_none());
        let r2 = st.process_key(VK_MENU_U32, LLKHF_EXTENDED, false, true, no_phys, t);
        assert!(r2.swallow);
        assert_eq!(r2.event, Some(HotkeyEvent::Captured(HotkeySpec::right_alt())));
    }
}
