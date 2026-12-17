use std::sync::{Arc, Mutex};
use std::time::Instant;

pub const BTN_SIZE: usize = 58;

#[derive(Debug, Clone, PartialEq)]
pub enum FloatingButtonMode {
    Idle,
    Recording { level: f32 },
    Transcribing,
    Busy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatingButtonEvent {
    ToggleRecording,
    Moved(i32, i32),
}

#[derive(Clone)]
struct ButtonState {
    enabled: bool,
    mode: FloatingButtonMode,
    desired_pos: Option<(i32, i32)>,
    pos_revision: u64,
    started_at: Instant,
    dirty: bool,
}

#[derive(Clone)]
pub struct FloatingButtonController {
    state: Arc<Mutex<ButtonState>>,
}

impl FloatingButtonController {
    pub fn new(
        enabled: bool,
        pos: Option<(i32, i32)>,
        on_event: impl Fn(FloatingButtonEvent) + Send + Sync + 'static,
    ) -> Self {
        let state = Arc::new(Mutex::new(ButtonState {
            enabled,
            mode: FloatingButtonMode::Busy,
            desired_pos: pos,
            pos_revision: 1,
            started_at: Instant::now(),
            dirty: true,
        }));
        #[cfg(windows)]
        win_btn::spawn_button_thread(state.clone(), Arc::new(on_event));
        #[cfg(not(windows))]
        let _ = on_event;
        Self { state }
    }

    pub fn set_enabled(&self, enabled: bool) {
        if let Ok(mut st) = self.state.lock() {
            if st.enabled != enabled {
                st.enabled = enabled;
                st.dirty = true;
            }
        }
    }

    pub fn set_position(&self, pos: Option<(i32, i32)>) {
        if let Ok(mut st) = self.state.lock() {
            st.desired_pos = pos;
            st.pos_revision = st.pos_revision.wrapping_add(1);
            st.dirty = true;
        }
    }

    pub fn set_mode(&self, mode: FloatingButtonMode) {
        if let Ok(mut st) = self.state.lock() {
            let changed_kind = std::mem::discriminant(&st.mode) != std::mem::discriminant(&mode);
            if changed_kind {
                st.started_at = Instant::now();
            }
            if st.mode != mode {
                st.mode = mode;
                st.dirty = true;
            }
        }
    }

    pub fn set_recording_level(&self, level: f32) {
        if let Ok(mut st) = self.state.lock() {
            if matches!(st.mode, FloatingButtonMode::Recording { .. }) {
                st.mode = FloatingButtonMode::Recording {
                    level: level.clamp(0.0, 1.0),
                };
                st.dirty = true;
            }
        }
    }
}

/// Signed distance to a rounded box centered at `(cx, cy)` with half-extents `(hx, hy)` and corner radius `r`.
#[inline]
fn sd_rounded_box(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - (hx - r);
    let qy = (py - cy).abs() - (hy - r);
    let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    out + inside - r
}

/// Signed distance to a line segment from `(ax, ay)` to `(bx, by)`.
#[inline]
fn sd_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let h = ((pax * bax + pay * bay) / (bax * bax + bay * bay).max(1e-6)).clamp(0.0, 1.0);
    ((pax - bax * h).powi(2) + (pay - bay * h).powi(2)).sqrt()
}

/// Signed distance to a crisp microphone icon centered around `(cx, cy)`.
fn sd_microphone_icon(px: f32, py: f32, cx: f32, cy: f32) -> f32 {
    // 1. Capsule head
    let head = sd_rounded_box(px, py, cx, cy - 3.5, 4.1, 6.8, 4.1);

    // 2. U-shaped cradle arc (lower semicircle centered at (cx, cy - 1.5), radius 7.4)
    let dx = px - cx;
    let dy = py - (cy - 1.5);
    let arc = if dy >= 0.0 {
        (dx * dx + dy * dy).sqrt() - 7.4
    } else {
        // Vertical tips up to cy - 3.2
        let top_y = cy - 3.2;
        let tip_d = if dx >= 0.0 {
            sd_segment(px, py, cx + 7.4, cy - 1.5, cx + 7.4, top_y)
        } else {
            sd_segment(px, py, cx - 7.4, cy - 1.5, cx - 7.4, top_y)
        };
        tip_d
    };
    let cradle = arc.abs() - 1.15;

    // 3. Stem + base stand
    let stem = sd_segment(px, py, cx, cy + 5.9, cx, cy + 10.2) - 1.15;
    let base = sd_segment(px, py, cx - 4.4, cy + 10.2, cx + 4.4, cy + 10.2) - 1.15;

    head.min(cradle).min(stem).min(base)
}

/// Pure-Rust software renderer for the 58x58 premultiplied-BGRA floating dictation button.
pub fn render_floating_button_frame(
    buf: &mut [u8],
    mode: &FloatingButtonMode,
    hovered: bool,
    pressed: bool,
    t: f32,
) {
    debug_assert_eq!(buf.len(), BTN_SIZE * BTN_SIZE * 4);
    let size = BTN_SIZE as f32;
    let cx = size * 0.5;
    let cy = size * 0.5;
    let btn_r = if pressed { 21.8f32 } else { 23.0f32 };

    let (is_rec, rec_level, is_trans, is_busy) = match *mode {
        FloatingButtonMode::Idle => (false, 0.0, false, false),
        FloatingButtonMode::Recording { level } => (true, level, false, false),
        FloatingButtonMode::Transcribing => (false, 0.0, true, false),
        FloatingButtonMode::Busy => (false, 0.0, false, true),
    };

    for y in 0..BTN_SIZE {
        let fy = y as f32 + 0.5;
        for x in 0..BTN_SIZE {
            let fx = x as f32 + 0.5;
            let idx = (y * BTN_SIZE + x) * 4;

            let dist = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            let sd = dist - btn_r;

            // Soft drop shadow & animated outer halo
            let mut r = 0.0f32;
            let mut g = 0.0f32;
            let mut b = 0.0f32;
            let mut a = 0.0f32;

            // Subtle ambient shadow behind circle
            let shadow_dist = ((fx - cx).powi(2) + (fy - (cy + 1.8)).powi(2)).sqrt() - (btn_r + 0.8);
            if shadow_dist > -1.0 && shadow_dist < 5.5 {
                let sh = (1.0 - (shadow_dist / 5.5).clamp(0.0, 1.0)).powf(2.0) * 0.36;
                a = sh;
            }

            // Outer recording pulse ring
            if is_rec && sd > -1.0 && sd < 6.0 {
                let pulse = 0.55 + 0.45 * (t * 6.5).sin().abs();
                let halo = (1.0 - (sd.max(0.0) / (4.2 + rec_level * 2.2)).clamp(0.0, 1.0)).powf(1.8)
                    * (0.42 + 0.40 * rec_level)
                    * pulse;
                if halo > 0.001 {
                    r = 244.0;
                    g = 63.0;
                    b = 94.0;
                    a = a.max(halo);
                }
            }

            if sd < 1.0 {
                let mask = (0.5 - sd).clamp(0.0, 1.0);
                let grad_y = ((fy - (cy - btn_r)) / (2.0 * btn_r)).clamp(0.0, 1.0);

                let (mut cr, mut cg, mut cb) = if is_rec {
                    // Rich coral-red recording gradient
                    (
                        238.0 - grad_y * 36.0,
                        62.0 - grad_y * 20.0,
                        88.0 - grad_y * 18.0,
                    )
                } else if is_trans {
                    // Luminous cyan-blue transcribing gradient
                    (
                        32.0 + grad_y * 10.0,
                        156.0 - grad_y * 32.0,
                        236.0 - grad_y * 24.0,
                    )
                } else if is_busy {
                    (52.0, 58.0, 72.0)
                } else if hovered {
                    // Brightened cobalt glass on hover
                    (
                        44.0 - grad_y * 12.0,
                        116.0 - grad_y * 28.0,
                        245.0 - grad_y * 36.0,
                    )
                } else {
                    // Sleek dark-cobalt glass in idle
                    (
                        26.0 + (1.0 - grad_y) * 14.0,
                        40.0 + (1.0 - grad_y) * 26.0,
                        72.0 + (1.0 - grad_y) * 44.0,
                    )
                };

                // Specular top sheen + crisp rim
                let rim = (1.0 - (sd + 1.1).abs() / 1.35).clamp(0.0, 1.0);
                let rim_boost = if is_rec {
                    75.0
                } else if hovered {
                    95.0
                } else {
                    68.0
                };
                cr += rim * rim_boost;
                cg += rim * (rim_boost + 10.0);
                cb += rim * (rim_boost + 24.0);

                if is_trans {
                    let angle = (fy - cy).atan2(fx - cx);
                    let sweep = ((angle - t * 4.2).sin() * 0.5 + 0.5).powf(4.0);
                    cr += rim * sweep * 90.0;
                    cg += rim * sweep * 110.0;
                    cb += rim * sweep * 120.0;
                }

                // Foreground icon
                let icon_alpha = if is_rec {
                    // Crisp white rounded Stop square
                    let d = sd_rounded_box(fx, fy, cx, cy, 6.8, 6.8, 2.2);
                    (0.5 - d).clamp(0.0, 1.0)
                } else if is_trans {
                    // Three bouncing white dots
                    let mut dot_a = 0.0f32;
                    for i in 0..3 {
                        let dx_dot = cx + (i as f32 - 1.0) * 8.5;
                        let dy_dot = cy + (t * 6.5 - i as f32 * 0.75).sin() * 3.4;
                        let d = ((fx - dx_dot).powi(2) + (fy - dy_dot).powi(2)).sqrt() - 2.3;
                        dot_a = dot_a.max((0.5 - d).clamp(0.0, 1.0));
                    }
                    dot_a
                } else {
                    let d = sd_microphone_icon(fx, fy, cx, cy);
                    let ia = (0.5 - d).clamp(0.0, 1.0);
                    if is_busy { ia * 0.5 } else { ia * 0.96 }
                };

                cr = cr * (1.0 - icon_alpha) + 255.0 * icon_alpha;
                cg = cg * (1.0 - icon_alpha) + 255.0 * icon_alpha;
                cb = cb * (1.0 - icon_alpha) + 255.0 * icon_alpha;

                let fg_a = (if is_rec || hovered { 0.96 } else { 0.92 }) * mask;
                // Alpha-over blend onto shadow/halo
                let out_a = fg_a + a * (1.0 - fg_a);
                if out_a > 1e-4 {
                    r = (cr * fg_a + r * a * (1.0 - fg_a)) / out_a;
                    g = (cg * fg_a + g * a * (1.0 - fg_a)) / out_a;
                    b = (cb * fg_a + b * a * (1.0 - fg_a)) / out_a;
                    a = out_a;
                }
            }

            let ca = a.clamp(0.0, 1.0);
            let a_u8 = (ca * 255.0).round() as u8;
            buf[idx] = (b.clamp(0.0, 255.0) * ca).round() as u8;
            buf[idx + 1] = (g.clamp(0.0, 255.0) * ca).round() as u8;
            buf[idx + 2] = (r.clamp(0.0, 255.0) * ca).round() as u8;
            buf[idx + 3] = a_u8;
        }
    }
}

#[cfg(windows)]
mod win_btn {
    use super::*;
    use std::cell::RefCell;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use std::thread;
    use std::time::Duration;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
        CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC,
        ReleaseDC, SelectObject,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorPos, GetSystemMetrics,
        GetWindowRect, HWND_TOPMOST, IDC_HAND, LoadCursorW, MA_NOACTIVATE, MSG, PM_REMOVE,
        PeekMessageW, RegisterClassW, SM_CXSCREEN, SM_CYSCREEN, SPI_GETWORKAREA, SW_HIDE,
        SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE, SetWindowPos, ShowWindow,
        SystemParametersInfoW, TranslateMessage, ULW_ALPHA, UpdateLayeredWindow, WM_CAPTURECHANGED,
        WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WNDCLASSW, WS_EX_LAYERED,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };

    type EventCb = Arc<dyn Fn(FloatingButtonEvent) + Send + Sync>;

    struct LocalDragState {
        hovered: bool,
        pressed: bool,
        dragged: bool,
        start_cursor: POINT,
        start_win: POINT,
        cur_pos: POINT,
        visual_dirty: bool,
        on_event: Option<EventCb>,
    }

    impl Default for LocalDragState {
        fn default() -> Self {
            Self {
                hovered: false,
                pressed: false,
                dragged: false,
                start_cursor: POINT { x: 0, y: 0 },
                start_win: POINT { x: 0, y: 0 },
                cur_pos: POINT { x: 0, y: 0 },
                visual_dirty: true,
                on_event: None,
            }
        }
    }

    thread_local! {
        static DRAG: RefCell<LocalDragState> = RefCell::new(LocalDragState::default());
    }

    fn wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    unsafe fn work_area() -> RECT {
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: unsafe { GetSystemMetrics(SM_CXSCREEN) },
            bottom: unsafe { GetSystemMetrics(SM_CYSCREEN) },
        };
        unsafe {
            SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut rc as *mut _ as *mut _, 0);
        }
        rc
    }

    unsafe fn clamp_to_work_area(x: i32, y: i32) -> (i32, i32) {
        let rc = unsafe { work_area() };
        let max_x = (rc.right - BTN_SIZE as i32 - 4).max(rc.left);
        let max_y = (rc.bottom - BTN_SIZE as i32 - 4).max(rc.top);
        (x.clamp(rc.left + 4, max_x), y.clamp(rc.top + 4, max_y))
    }

    unsafe fn default_position() -> (i32, i32) {
        let rc = unsafe { work_area() };
        let x = (rc.right - BTN_SIZE as i32 - 28).max(rc.left + 8);
        let y = (rc.bottom - BTN_SIZE as i32 - 48).max(rc.top + 8);
        (x, y)
    }

    unsafe extern "system" fn btn_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_MOUSEACTIVATE => {
                // CRITICAL: never steal focus from the user's active typing window!
                return MA_NOACTIVATE as LRESULT;
            }
            WM_LBUTTONDOWN => {
                let mut cur = POINT { x: 0, y: 0 };
                let mut rect = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                unsafe {
                    GetCursorPos(&mut cur);
                    GetWindowRect(hwnd, &mut rect);
                    SetCapture(hwnd);
                }
                DRAG.with(|cell| {
                    let mut d = cell.borrow_mut();
                    d.pressed = true;
                    d.dragged = false;
                    d.start_cursor = cur;
                    d.start_win = POINT {
                        x: rect.left,
                        y: rect.top,
                    };
                    d.cur_pos = d.start_win;
                    d.visual_dirty = true;
                });
                return 0;
            }
            WM_MOUSEMOVE => {
                let mut move_to: Option<(i32, i32)> = None;
                let mut cur = POINT { x: 0, y: 0 };
                unsafe { GetCursorPos(&mut cur) };
                DRAG.with(|cell| {
                    let mut d = cell.borrow_mut();
                    if !d.hovered {
                        d.hovered = true;
                        d.visual_dirty = true;
                    }
                    if d.pressed {
                        let dx = cur.x - d.start_cursor.x;
                        let dy = cur.y - d.start_cursor.y;
                        if dx.abs() > 4 || dy.abs() > 4 {
                            d.dragged = true;
                        }
                        if d.dragged {
                            let nx = d.start_win.x + dx;
                            let ny = d.start_win.y + dy;
                            move_to = Some((nx, ny));
                        }
                    }
                });
                if let Some((nx, ny)) = move_to {
                    let (cx, cy) = unsafe { clamp_to_work_area(nx, ny) };
                    unsafe {
                        SetWindowPos(
                            hwnd,
                            HWND_TOPMOST,
                            cx,
                            cy,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOACTIVATE,
                        );
                    }
                    DRAG.with(|cell| {
                        cell.borrow_mut().cur_pos = POINT { x: cx, y: cy };
                    });
                }
                return 0;
            }
            WM_LBUTTONUP => {
                unsafe { ReleaseCapture() };
                let mut ev: Option<(EventCb, FloatingButtonEvent)> = None;
                DRAG.with(|cell| {
                    let mut d = cell.borrow_mut();
                    if d.pressed {
                        d.pressed = false;
                        d.visual_dirty = true;
                        if let Some(cb) = &d.on_event {
                            if d.dragged {
                                ev = Some((
                                    cb.clone(),
                                    FloatingButtonEvent::Moved(d.cur_pos.x, d.cur_pos.y),
                                ));
                            } else {
                                ev = Some((cb.clone(), FloatingButtonEvent::ToggleRecording));
                            }
                        }
                        d.dragged = false;
                    }
                });
                if let Some((cb, action)) = ev {
                    cb(action);
                }
                return 0;
            }
            WM_CAPTURECHANGED => {
                DRAG.with(|cell| {
                    let mut d = cell.borrow_mut();
                    if d.pressed {
                        d.pressed = false;
                        d.dragged = false;
                        d.visual_dirty = true;
                    }
                });
                return 0;
            }
            _ => {}
        }
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    pub fn spawn_button_thread(state: Arc<Mutex<ButtonState>>, on_event: EventCb) {
        thread::Builder::new()
            .name("govorun-floating-btn".into())
            .spawn(move || unsafe {
                DRAG.with(|cell| {
                    cell.borrow_mut().on_event = Some(on_event);
                });

                let hinstance = GetModuleHandleW(ptr::null());
                let class_name = wide_null("GovorunFloatingButtonClass");
                let wc = WNDCLASSW {
                    style: 0,
                    lpfnWndProc: Some(btn_wnd_proc),
                    cbClsExtra: 0,
                    cbWndExtra: 0,
                    hInstance: hinstance,
                    hIcon: ptr::null_mut(),
                    hCursor: LoadCursorW(ptr::null_mut(), IDC_HAND),
                    hbrBackground: ptr::null_mut(),
                    lpszMenuName: ptr::null(),
                    lpszClassName: class_name.as_ptr(),
                };
                RegisterClassW(&wc);

                let ex_style =
                    WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;

                let (init_x, init_y) = default_position();
                let hwnd = CreateWindowExW(
                    ex_style,
                    class_name.as_ptr(),
                    wide_null("Говорун — Кнопка диктовки").as_ptr(),
                    WS_POPUP,
                    init_x,
                    init_y,
                    BTN_SIZE as i32,
                    BTN_SIZE as i32,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    hinstance,
                    ptr::null(),
                );
                if hwnd.is_null() {
                    return;
                }

                let screen_dc = GetDC(ptr::null_mut());
                let mem_dc = CreateCompatibleDC(screen_dc);

                let bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: BTN_SIZE as i32,
                        biHeight: -(BTN_SIZE as i32),
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB,
                        biSizeImage: 0,
                        biXPelsPerMeter: 0,
                        biYPelsPerMeter: 0,
                        biClrUsed: 0,
                        biClrImportant: 0,
                    },
                    bmiColors: [std::mem::zeroed()],
                };

                let mut bits_ptr: *mut core::ffi::c_void = ptr::null_mut();
                let hbitmap = CreateDIBSection(
                    screen_dc,
                    &bmi,
                    DIB_RGB_COLORS,
                    &mut bits_ptr,
                    ptr::null_mut(),
                    0,
                );
                if hbitmap.is_null() || bits_ptr.is_null() {
                    DeleteDC(mem_dc);
                    ReleaseDC(ptr::null_mut(), screen_dc);
                    return;
                }
                let _old_obj = SelectObject(mem_dc, hbitmap);

                let mut visible = false;
                let mut applied_pos_rev: u64 = 0;
                let mut frame_buf = vec![0u8; BTN_SIZE * BTN_SIZE * 4];
                let mut msg: MSG = std::mem::zeroed();

                DRAG.with(|cell| {
                    cell.borrow_mut().cur_pos = POINT {
                        x: init_x,
                        y: init_y,
                    };
                });

                loop {
                    while PeekMessageW(&mut msg, hwnd, 0, 0, PM_REMOVE) != 0 {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }

                    let snap = state.lock().ok().map(|mut st| {
                        let was_dirty = st.dirty;
                        st.dirty = false;
                        (
                            st.enabled,
                            st.mode.clone(),
                            st.desired_pos,
                            st.pos_revision,
                            st.started_at,
                            was_dirty,
                        )
                    });

                    let Some((enabled, mode, desired_pos, pos_rev, started_at, state_dirty)) = snap
                    else {
                        thread::sleep(Duration::from_millis(60));
                        continue;
                    };

                    if !enabled {
                        if visible {
                            ShowWindow(hwnd, SW_HIDE);
                            visible = false;
                        }
                        thread::sleep(Duration::from_millis(80));
                        continue;
                    }

                    // Update hover off when cursor leaves button bounds
                    if visible {
                        let mut cur = POINT { x: 0, y: 0 };
                        let mut rc = RECT {
                            left: 0,
                            top: 0,
                            right: 0,
                            bottom: 0,
                        };
                        GetCursorPos(&mut cur);
                        GetWindowRect(hwnd, &mut rc);
                        let inside = cur.x >= rc.left
                            && cur.x <= rc.right
                            && cur.y >= rc.top
                            && cur.y <= rc.bottom;
                        DRAG.with(|cell| {
                            let mut d = cell.borrow_mut();
                            if d.hovered != inside && !d.pressed {
                                d.hovered = inside;
                                d.visual_dirty = true;
                            }
                        });
                    }

                    // Apply explicit position update (initial load or Reset position)
                    if applied_pos_rev != pos_rev {
                        applied_pos_rev = pos_rev;
                        let (px, py) = match desired_pos {
                            Some((x, y)) => clamp_to_work_area(x, y),
                            None => default_position(),
                        };
                        DRAG.with(|cell| {
                            let mut d = cell.borrow_mut();
                            d.cur_pos = POINT { x: px, y: py };
                            d.visual_dirty = true;
                        });
                        SetWindowPos(
                            hwnd,
                            HWND_TOPMOST,
                            px,
                            py,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOACTIVATE,
                        );
                    }

                    let is_animated = matches!(
                        mode,
                        FloatingButtonMode::Recording { .. } | FloatingButtonMode::Transcribing
                    );

                    let (hovered, pressed, cur_pos, local_dirty) = DRAG.with(|cell| {
                        let mut d = cell.borrow_mut();
                        let ld = d.visual_dirty;
                        d.visual_dirty = false;
                        (d.hovered, d.pressed, d.cur_pos, ld)
                    });

                    let need_redraw = !visible || is_animated || state_dirty || local_dirty;
                    if need_redraw {
                        let t = started_at.elapsed().as_secs_f32();
                        render_floating_button_frame(&mut frame_buf, &mode, hovered, pressed, t);
                        ptr::copy_nonoverlapping(
                            frame_buf.as_ptr(),
                            bits_ptr as *mut u8,
                            frame_buf.len(),
                        );

                        let pt_dst = POINT {
                            x: cur_pos.x,
                            y: cur_pos.y,
                        };
                        let sz = SIZE {
                            cx: BTN_SIZE as i32,
                            cy: BTN_SIZE as i32,
                        };
                        let pt_src = POINT { x: 0, y: 0 };
                        let blend = BLENDFUNCTION {
                            BlendOp: AC_SRC_OVER as u8,
                            BlendFlags: 0,
                            SourceConstantAlpha: 255,
                            AlphaFormat: AC_SRC_ALPHA as u8,
                        };

                        if !visible {
                            SetWindowPos(
                                hwnd,
                                HWND_TOPMOST,
                                cur_pos.x,
                                cur_pos.y,
                                0,
                                0,
                                SWP_NOSIZE | SWP_NOACTIVATE,
                            );
                            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                            visible = true;
                        }

                        UpdateLayeredWindow(
                            hwnd,
                            screen_dc,
                            &pt_dst,
                            &sz,
                            mem_dc,
                            &pt_src,
                            0,
                            &blend,
                            ULW_ALPHA,
                        );
                    }

                    thread::sleep(Duration::from_millis(if is_animated { 16 } else { 30 }));
                }

                #[allow(unreachable_code)]
                {
                    SelectObject(mem_dc, _old_obj);
                    DeleteObject(hbitmap);
                    DeleteDC(mem_dc);
                    ReleaseDC(ptr::null_mut(), screen_dc);
                }
            })
            .ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_all_floating_button_modes() {
        let mut buf = vec![0u8; BTN_SIZE * BTN_SIZE * 4];
        for mode in [
            FloatingButtonMode::Idle,
            FloatingButtonMode::Recording { level: 0.7 },
            FloatingButtonMode::Transcribing,
            FloatingButtonMode::Busy,
        ] {
            render_floating_button_frame(&mut buf, &mode, false, false, 0.4);
            let center = ((BTN_SIZE / 2) * BTN_SIZE + (BTN_SIZE / 2)) * 4;
            assert!(buf[center + 3] > 200);
            // Outer corner must remain transparent
            assert_eq!(buf[3], 0);
        }
    }
}
