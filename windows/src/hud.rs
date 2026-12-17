use crate::settings::{HudAnimationStyle, HudPosition};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Debug, Clone, PartialEq)]
pub enum HudMode {
    Hidden,
    Recording { level: f32 },
    Transcribing,
    Error { until: Instant },
}

#[derive(Clone)]
struct HudState {
    position: HudPosition,
    style: HudAnimationStyle,
    mode: HudMode,
    live_text: String,
    started_at: Instant,
}

#[derive(Clone)]
pub struct HudController {
    state: Arc<Mutex<HudState>>,
}

impl HudController {
    pub fn new(position: HudPosition, style: HudAnimationStyle) -> Self {
        let state = Arc::new(Mutex::new(HudState {
            position,
            style,
            mode: HudMode::Hidden,
            live_text: String::new(),
            started_at: Instant::now(),
        }));
        #[cfg(windows)]
        win_hud::spawn_hud_thread(state.clone());
        Self { state }
    }

    pub fn configure(&self, position: HudPosition, style: HudAnimationStyle) {
        if let Ok(mut st) = self.state.lock() {
            st.position = position;
            st.style = style;
            if position == HudPosition::Off {
                st.mode = HudMode::Hidden;
            }
        }
    }

    pub fn show_recording(&self, level: f32) {
        if let Ok(mut st) = self.state.lock() {
            if st.position == HudPosition::Off {
                st.mode = HudMode::Hidden;
                return;
            }
            if !matches!(st.mode, HudMode::Recording { .. }) {
                st.started_at = Instant::now();
            }
            st.mode = HudMode::Recording {
                level: level.clamp(0.0, 1.0),
            };
        }
    }

    pub fn show_transcribing(&self) {
        if let Ok(mut st) = self.state.lock() {
            if st.position == HudPosition::Off {
                st.mode = HudMode::Hidden;
                return;
            }
            st.started_at = Instant::now();
            st.mode = HudMode::Transcribing;
        }
    }

    pub fn show_error(&self) {
        if let Ok(mut st) = self.state.lock() {
            if st.position == HudPosition::Off {
                st.mode = HudMode::Hidden;
                return;
            }
            st.started_at = Instant::now();
            st.mode = HudMode::Error {
                until: Instant::now() + std::time::Duration::from_millis(2200),
            };
        }
    }

    pub fn set_live_text(&self, text: &str) {
        if let Ok(mut st) = self.state.lock() {
            if st.live_text != text {
                st.live_text = text.to_string();
            }
        }
    }

    pub fn hide(&self) {
        if let Ok(mut st) = self.state.lock() {
            st.mode = HudMode::Hidden;
            st.live_text.clear();
        }
    }
}

/// Pure-Rust software renderer for the 220x44 premultiplied-BGRA translucent pill.
/// Shared across architectures (x64 & x86), unit-testable on macOS/Linux too.
pub const HUD_W: usize = 220;
pub const HUD_H: usize = 44;

pub fn render_hud_frame(
    buf: &mut [u8],
    style: HudAnimationStyle,
    mode: &HudMode,
    t: f32,
) {
    debug_assert_eq!(buf.len(), HUD_W * HUD_H * 4);
    let w = HUD_W as f32;
    let h = HUD_H as f32;
    let r = h * 0.5;

    let (level, is_transcribing, is_error) = match *mode {
        HudMode::Recording { level } => (level, false, false),
        HudMode::Transcribing => (0.35, true, false),
        HudMode::Error { .. } => (0.5, false, true),
        HudMode::Hidden => return,
    };

    for y in 0..HUD_H {
        let fy = y as f32 + 0.5;
        let cy = fy - h * 0.5;
        for x in 0..HUD_W {
            let fx = x as f32 + 0.5;
            // Signed distance to rounded pill capsule
            let dx = (fx - w * 0.5).abs() - (w * 0.5 - r);
            let sd = if dx > 0.0 {
                (dx * dx + cy * cy).sqrt() - r
            } else {
                cy.abs() - r
            };

            let idx = (y * HUD_W + x) * 4;
            if sd > 1.0 {
                buf[idx] = 0;
                buf[idx + 1] = 0;
                buf[idx + 2] = 0;
                buf[idx + 3] = 0;
                continue;
            }

            // Smooth anti-aliased edge
            let mask = (0.5 - sd).clamp(0.0, 1.0);
            // Dark glass capsule background
            let mut cr = 14.0f32;
            let mut cg = 16.0f32;
            let mut cb = 24.0f32;
            let mut ca = 0.88f32 * mask;

            // Subtle glossy rim
            let border = (1.0 - (sd + 1.2).abs() / 1.4).clamp(0.0, 1.0);
            cr += border * 45.0;
            cg += border * 52.0;
            cb += border * 70.0;

            let nx = fx / w; // 0..1
            let ny = (fy - h * 0.5) / (h * 0.5); // -1..1

            if is_error {
                let pulse = 0.55 + 0.45 * (t * 8.0).sin().abs();
                cr += 215.0 * pulse * (0.45 + 0.55 * border);
                cg += 45.0 * pulse;
                cb += 55.0 * pulse;
            } else if is_transcribing {
                // Shimmering cyan-gold sweep while tinyasr decodes
                let sweep = ((t * 1.4) % 1.4) - 0.2;
                let glow = (-((nx - sweep) * 5.0).powi(2)).exp();
                cr += glow * 90.0;
                cg += glow * 210.0;
                cb += glow * 245.0;
                // Three bouncing dots in the center
                for i in 0..3 {
                    let dot_x = w * 0.5 + (i as f32 - 1.0) * 18.0;
                    let bounce = ((t * 6.0 - i as f32 * 0.7).sin()) * 5.0;
                    let dot_y = h * 0.5 + bounce;
                    let d = ((fx - dot_x).powi(2) + (fy - dot_y).powi(2)).sqrt();
                    let dot = (1.0 - (d - 3.2).max(0.0) / 1.8).clamp(0.0, 1.0);
                    cr += dot * 160.0;
                    cg += dot * 225.0;
                    cb += dot * 255.0;
                }
            } else {
                let amp = 0.22 + level * 0.78;
                match style {
                    HudAnimationStyle::Flow => {
                        let env = (nx * std::f32::consts::PI).sin().powf(1.3);
                        let y1 = (nx * 9.0 - t * 5.5).sin() * 0.62 * amp * env;
                        let y2 = (nx * 13.0 + t * 4.2).sin() * 0.48 * amp * env;
                        let d1 = (ny - y1).abs();
                        let d2 = (ny - y2).abs();
                        let g1 = (-d1 * d1 * 28.0).exp();
                        let g2 = (-d2 * d2 * 24.0).exp();
                        cr += g1 * 70.0 + g2 * 210.0;
                        cg += g1 * 215.0 + g2 * 105.0;
                        cb += g1 * 255.0 + g2 * 240.0;
                    }
                    HudAnimationStyle::Aurora => {
                        let edge = (1.0 - (-sd / 12.0).clamp(0.0, 1.0)).powf(1.6);
                        let hue_shift = nx * 4.5 - t * 2.4;
                        let r_col = (hue_shift.sin() * 0.5 + 0.5) * 180.0 + 45.0;
                        let g_col = ((hue_shift + 2.1).sin() * 0.5 + 0.5) * 200.0 + 40.0;
                        let b_col = ((hue_shift + 4.2).sin() * 0.5 + 0.5) * 230.0 + 25.0;
                        let intensity = edge * (0.45 + 0.65 * amp);
                        cr += r_col * intensity;
                        cg += g_col * intensity;
                        cb += b_col * intensity;
                    }
                    HudAnimationStyle::Spectrum => {
                        let bars = 17usize;
                        let margin = 24.0f32;
                        let span = w - margin * 2.0;
                        if fx >= margin && fx <= w - margin {
                            let pos = (fx - margin) / span * bars as f32;
                            let bar_idx = (pos.floor() as usize).min(bars - 1);
                            let in_bar = pos.fract();
                            if in_bar > 0.25 && in_bar < 0.75 {
                                let center_dist =
                                    ((bar_idx as f32) - (bars as f32 - 1.0) * 0.5).abs()
                                        / (bars as f32 * 0.5);
                                let wave = ((t * 7.5 + bar_idx as f32 * 0.85).sin() * 0.5 + 0.5)
                                    * (1.0 - center_dist * 0.55);
                                let bar_h = (0.14 + wave * 0.76 * amp).clamp(0.12, 0.88);
                                if ny.abs() <= bar_h {
                                    let mix = bar_idx as f32 / (bars as f32 - 1.0);
                                    cr += 65.0 + mix * 165.0;
                                    cg += 215.0 - mix * 70.0;
                                    cb += 250.0;
                                }
                            }
                        }
                    }
                    HudAnimationStyle::Pulse => {
                        let dist = ((fx - w * 0.5).powi(2) / 14.0 + (fy - h * 0.5).powi(2)).sqrt();
                        let core_r = 7.0 + amp * 9.0;
                        let core = (-(dist / core_r).powi(2)).exp();
                        let ring_r = ((t * 24.0) % 24.0) + 4.0;
                        let ring = (-((dist - ring_r).abs() / 2.2).powi(2)).exp() * (1.0 - ring_r / 28.0);
                        cr += core * 95.0 + ring * 185.0;
                        cg += core * 225.0 + ring * 140.0;
                        cb += core * 255.0 + ring * 255.0;
                    }
                    HudAnimationStyle::Dots => {
                        let beam_x = ((t * 1.15).sin() * 0.40 + 0.5) * w;
                        let dx_b = (fx - beam_x).abs();
                        let width = 18.0 + amp * 26.0;
                        let glow = (-(dx_b / width).powi(2)).exp() * (-(ny * ny * 3.0)).exp();
                        cr += glow * 90.0;
                        cg += glow * 235.0;
                        cb += glow * 255.0;
                    }
                }
            }

            ca = ca.clamp(0.0, 1.0);
            let a_u8 = (ca * 255.0).round() as u8;
            // Premultiplied BGRA for UpdateLayeredWindow (AC_SRC_ALPHA)
            let b_pm = (cb.clamp(0.0, 255.0) * ca).round() as u8;
            let g_pm = (cg.clamp(0.0, 255.0) * ca).round() as u8;
            let r_pm = (cr.clamp(0.0, 255.0) * ca).round() as u8;
            buf[idx] = b_pm;
            buf[idx + 1] = g_pm;
            buf[idx + 2] = r_pm;
            buf[idx + 3] = a_u8;
        }
    }
}

#[cfg(windows)]
mod win_hud {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use std::thread;
    use std::time::Duration;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        AC_SRC_ALPHA, AC_SRC_OVER, ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER,
        BLENDFUNCTION, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateDIBSection, CreateFontW,
        DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_END_ELLIPSIS, DT_NOPREFIX,
        DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, FF_SWISS, FW_MEDIUM, GetDC,
        OUT_DEFAULT_PRECIS, ReleaseDC, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
    };

    const WIN_W: usize = 460;
    const WIN_H: usize = 84;
    const CAP_TOP: usize = 50;
    const CAP_H: usize = 30;

    fn render_caption_bg(canvas: &mut [u8]) {
        let left = 10.0f32;
        let right = (WIN_W - 10) as f32;
        let top = CAP_TOP as f32;
        let bottom = (CAP_TOP + CAP_H) as f32;
        let r = 13.0f32;
        for y in CAP_TOP..(CAP_TOP + CAP_H) {
            let fy = y as f32 + 0.5;
            for x in 8..(WIN_W - 8) {
                let fx = x as f32 + 0.5;
                let dx = if fx < left + r {
                    (left + r) - fx
                } else if fx > right - r {
                    fx - (right - r)
                } else {
                    0.0
                };
                let dy = if fy < top + r {
                    (top + r) - fy
                } else if fy > bottom - r {
                    fy - (bottom - r)
                } else {
                    0.0
                };
                let sd = (dx * dx + dy * dy).sqrt() - r;
                if sd >= 1.0 {
                    continue;
                }
                let mask = (0.5 - sd).clamp(0.0, 1.0);
                let rim = (1.0 - (sd + 1.0).abs() / 1.2).clamp(0.0, 1.0);
                let a = 0.90 * mask;
                let cr = 18.0 + rim * 70.0;
                let cg = 23.0 + rim * 95.0;
                let cb = 35.0 + rim * 125.0;
                let idx = (y * WIN_W + x) * 4;
                canvas[idx] = (cb * a).round() as u8;
                canvas[idx + 1] = (cg * a).round() as u8;
                canvas[idx + 2] = (cr * a).round() as u8;
                canvas[idx + 3] = (a * 255.0).round() as u8;
            }
        }
    }

    fn tail_caption_text(s: &str, max_chars: usize) -> String {
        let single = s.replace(['\r', '\n'], " ");
        let trimmed = single.trim();
        let count = trimmed.chars().count();
        if count <= max_chars {
            trimmed.to_string()
        } else {
            let skip = count - max_chars;
            format!("…{}", trimmed.chars().skip(skip).collect::<String>().trim_start())
        }
    }
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetSystemMetrics, HWND_TOPMOST, MSG,
        PM_REMOVE, PeekMessageW, RegisterClassW, SM_CXSCREEN, SM_CYSCREEN, SW_HIDE,
        SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE, SetWindowPos, ShowWindow, TranslateMessage,
        ULW_ALPHA, UpdateLayeredWindow, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    };

    fn wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    unsafe extern "system" fn hud_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    pub fn spawn_hud_thread(state: Arc<Mutex<HudState>>) {
        thread::Builder::new()
            .name("govorun-hud".into())
            .spawn(move || unsafe {
                let hinstance = GetModuleHandleW(ptr::null());
                let class_name = wide_null("GovorunHudOverlayClass");

                let wc = WNDCLASSW {
                    style: 0,
                    lpfnWndProc: Some(hud_wnd_proc),
                    cbClsExtra: 0,
                    cbWndExtra: 0,
                    hInstance: hinstance,
                    hIcon: ptr::null_mut(),
                    hCursor: ptr::null_mut(),
                    hbrBackground: ptr::null_mut(),
                    lpszMenuName: ptr::null(),
                    lpszClassName: class_name.as_ptr(),
                };
                RegisterClassW(&wc);

                let ex_style = WS_EX_LAYERED
                    | WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE
                    | WS_EX_TRANSPARENT;

                let hwnd = CreateWindowExW(
                    ex_style,
                    class_name.as_ptr(),
                    wide_null("Govorun HUD").as_ptr(),
                    WS_POPUP,
                    0,
                    0,
                    WIN_W as i32,
                    WIN_H as i32,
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
                        biWidth: WIN_W as i32,
                        biHeight: -(WIN_H as i32), // top-down DIB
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

                let font_face = wide_null("Segoe UI");
                let hfont = CreateFontW(
                    -14,
                    0,
                    0,
                    0,
                    FW_MEDIUM as i32,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET as u32,
                    OUT_DEFAULT_PRECIS as u32,
                    CLIP_DEFAULT_PRECIS as u32,
                    ANTIALIASED_QUALITY as u32,
                    (DEFAULT_PITCH | FF_SWISS) as u32,
                    font_face.as_ptr(),
                );
                let _old_font = if !hfont.is_null() {
                    SelectObject(mem_dc, hfont)
                } else {
                    ptr::null_mut()
                };
                SetBkMode(mem_dc, TRANSPARENT as i32);
                SetTextColor(mem_dc, 0x00F8FAFC);

                let mut visible = false;
                let mut pill_buf = vec![0u8; HUD_W * HUD_H * 4];
                let mut canvas_buf = vec![0u8; WIN_W * WIN_H * 4];
                let mut msg: MSG = std::mem::zeroed();

                loop {
                    while PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }

                    let snapshot = state.lock().ok().map(|mut st| {
                        if let HudMode::Error { until } = st.mode {
                            if Instant::now() >= until {
                                st.mode = HudMode::Hidden;
                                st.live_text.clear();
                            }
                        }
                        st.clone()
                    });

                    let Some(snap) = snapshot else {
                        thread::sleep(Duration::from_millis(40));
                        continue;
                    };

                    if snap.mode == HudMode::Hidden || snap.position == HudPosition::Off {
                        if visible {
                            ShowWindow(hwnd, SW_HIDE);
                            visible = false;
                        }
                        thread::sleep(Duration::from_millis(30));
                        continue;
                    }

                    let t = snap.started_at.elapsed().as_secs_f32();
                    render_hud_frame(&mut pill_buf, snap.style, &snap.mode, t);

                    canvas_buf.fill(0);
                    let x_off = (WIN_W - HUD_W) / 2;
                    for y in 0..HUD_H {
                        let src_start = y * HUD_W * 4;
                        let dst_start = (y * WIN_W + x_off) * 4;
                        canvas_buf[dst_start..dst_start + HUD_W * 4]
                            .copy_from_slice(&pill_buf[src_start..src_start + HUD_W * 4]);
                    }

                    let has_caption = !snap.live_text.trim().is_empty();
                    if has_caption {
                        render_caption_bg(&mut canvas_buf);
                    }

                    ptr::copy_nonoverlapping(
                        canvas_buf.as_ptr(),
                        bits_ptr as *mut u8,
                        canvas_buf.len(),
                    );

                    if has_caption {
                        let caption = tail_caption_text(&snap.live_text, 54);
                        let wide = wide_null(&caption);
                        let mut rc = RECT {
                            left: 22,
                            top: CAP_TOP as i32,
                            right: (WIN_W - 22) as i32,
                            bottom: (CAP_TOP + CAP_H) as i32,
                        };
                        DrawTextW(
                            mem_dc,
                            wide.as_ptr(),
                            (wide.len().saturating_sub(1)) as i32,
                            &mut rc,
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                        );
                        // GDI DrawTextW zeroes alpha bytes on drawn text pixels; restore opaque alpha
                        // inside the caption pill where canvas_buf already had background alpha.
                        let dst_slice = std::slice::from_raw_parts_mut(
                            bits_ptr as *mut u8,
                            WIN_W * WIN_H * 4,
                        );
                        for y in CAP_TOP..(CAP_TOP + CAP_H) {
                            for x in 14..(WIN_W - 14) {
                                let idx = (y * WIN_W + x) * 4;
                                if canvas_buf[idx + 3] > 180 && dst_slice[idx + 3] == 0 {
                                    dst_slice[idx + 3] = 245;
                                }
                            }
                        }
                    }

                    let screen_w = GetSystemMetrics(SM_CXSCREEN);
                    let screen_h = GetSystemMetrics(SM_CYSCREEN);
                    let pos_x = (screen_w - WIN_W as i32) / 2;
                    let pos_y = match snap.position {
                        HudPosition::Top => 18,
                        HudPosition::Bottom => (screen_h - WIN_H as i32 - 58).max(18),
                        HudPosition::Off => 18,
                    };

                    let pt_dst = POINT { x: pos_x, y: pos_y };
                    let sz = SIZE {
                        cx: WIN_W as i32,
                        cy: WIN_H as i32,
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
                            pos_x,
                            pos_y,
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

                    thread::sleep(Duration::from_millis(16)); // ~60 fps
                }

                #[allow(unreachable_code)]
                {
                    if !hfont.is_null() {
                        SelectObject(mem_dc, _old_font);
                        DeleteObject(hfont);
                    }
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
    fn renders_all_five_hud_styles() {
        let mut buf = vec![0u8; HUD_W * HUD_H * 4];
        for &style in HudAnimationStyle::all() {
            render_hud_frame(&mut buf, style, &HudMode::Recording { level: 0.6 }, 0.5);
            // Center pixel must have non-zero alpha
            let center = ((HUD_H / 2) * HUD_W + (HUD_W / 2)) * 4;
            assert!(buf[center + 3] > 180);
            // Corner pixel outside rounded pill must be transparent
            assert_eq!(buf[3], 0);
        }
    }
}
