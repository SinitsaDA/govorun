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

const DS_COLS: usize = 43;
const DS_ROWS: usize = 9;
const DS_DOTS: usize = DS_COLS * DS_ROWS;
const DS_HIST: usize = 128;

/// DotScope 43x9 phosphor dot-matrix oscilloscope simulation (inspired by Telegram Dictator, MIT).
pub struct DotScopeSim {
    level: f32,
    amp: f32,
    amp_vel: f32,
    cool: f32,
    fail: f32,
    carrier: f32,
    phases: [[f32; 4]; 2],
    history: [f32; DS_HIST],
    hist_head: usize,
    head_phosphor: [f32; DS_DOTS * 2],
    tail_phosphor: [f32; DS_DOTS * 2],
    dots_power: [f32; DS_DOTS],
    dots_fresh: [f32; DS_DOTS],
}

impl Default for DotScopeSim {
    fn default() -> Self {
        Self::new()
    }
}

impl DotScopeSim {
    pub fn new() -> Self {
        Self {
            level: 0.0,
            amp: 0.0,
            amp_vel: 0.0,
            cool: 0.0,
            fail: 0.0,
            carrier: 0.0,
            phases: [[0.1, 1.7, 3.3, 4.6], [2.4, 0.6, 5.1, 1.9]],
            history: [0.0; DS_HIST],
            hist_head: 0,
            head_phosphor: [0.0; DS_DOTS * 2],
            tail_phosphor: [0.0; DS_DOTS * 2],
            dots_power: [0.0; DS_DOTS],
            dots_fresh: [0.0; DS_DOTS],
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn step(&mut self, mode: &HudMode, t: f32, dt: f32) {
        let h = dt.clamp(0.004, 0.05);
        let tau = std::f32::consts::TAU;
        let (raw_level, target_cool, target_fail) = match *mode {
            HudMode::Recording { level } => (level.clamp(0.0, 1.0), 0.0f32, 0.0f32),
            HudMode::Transcribing => (0.34, 1.0f32, 0.0f32),
            HudMode::Error { .. } => (0.55, 0.0f32, 1.0f32),
            HudMode::Hidden => return,
        };

        let follow_tau = if raw_level > self.level { 0.03 } else { 0.11 };
        self.level += (raw_level - self.level) * (1.0 - (-h / follow_tau).exp());
        self.cool += (target_cool - self.cool) * (1.0 - (-h / 0.18).exp());
        self.fail += (target_fail - self.fail) * (1.0 - (-h / 0.14).exp());

        // Spring-damped voice envelope for silky organic bounce
        let w = tau * 5.8;
        let z = 0.52;
        self.amp_vel += (-w * w * (self.amp - self.level) - 2.0 * z * w * self.amp_vel) * h;
        self.amp = (self.amp + self.amp_vel * h).clamp(0.0, 1.35);

        self.history[self.hist_head] = self.amp;
        self.hist_head = (self.hist_head + 1) % DS_HIST;

        let go = 0.65 + 1.15 * (self.level * 1.6).min(1.0);
        let speeds = [0.8f32, 1.25, 1.85, 2.6];
        let base_weights = [0.55f32, 0.42, 0.30, 0.20];
        let spatial = [1.4f32, 2.4, 3.8, 5.6];
        self.carrier = (self.carrier + h * tau * (0.48 + 0.52 * go)).rem_euclid(tau);
        for k in 0..2 {
            for c in 0..4 {
                self.phases[k][c] = (self.phases[k][c] + h * tau * speeds[c] * go).rem_euclid(tau);
            }
        }

        let mid = (DS_ROWS as f32 - 1.0) * 0.5;
        let half = mid - 0.45;
        let breath = 0.5 + 0.5 * (t * tau / 5.5).sin();
        let rest = (0.55 + 0.35 * breath) * (0.45 + 0.55 * (1.0 - self.cool));
        let helix_cycles = 1.65f32;
        let is_processing = self.cool > 0.35;
        let sweep_x = ((t * 1.15) % 1.4) - 0.2;

        let mut strand_y = [[mid; DS_COLS]; 2];
        let mut strand_br = [[0.0f32; DS_COLS]; 2];

        for k in 0..2 {
            let sign = if k == 0 { 1.0f32 } else { -1.0f32 };
            for i in 0..DS_COLS {
                let xn = i as f32 / (DS_COLS as f32 - 1.0); // 0..1
                let own = (xn - 0.5).abs() * 2.0; // 0 at center .. 1 at edge
                let ends = (xn / 0.14).clamp(0.0, 1.0) * ((1.0 - xn) / 0.14).clamp(0.0, 1.0);
                let ends = ends * ends * (3.0 - 2.0 * ends);

                let delay_steps = (own * 18.0).min((DS_HIST - 2) as f32);
                let idx_a = (self.hist_head + DS_HIST - 1 - delay_steps.floor() as usize) % DS_HIST;
                let idx_b = (idx_a + DS_HIST - 1) % DS_HIST;
                let frac = delay_steps.fract();
                let a = self.history[idx_a] * (1.0 - frac) + self.history[idx_b] * frac;

                let reach = 1.0 - 0.65 * own * own;
                let mut spread = 0.0f32;
                for c in 0..4 {
                    spread += a * base_weights[c] * (tau * spatial[c] * xn - self.phases[k][c]).sin();
                }

                let helix = (rest + half * 0.62 * a * reach)
                    * (tau * helix_cycles * xn - self.carrier).sin();
                let y_off = half * ((helix + half * 0.72 * spread * reach) / half).tanh() * ends;
                strand_y[k][i] = mid - sign * y_off;

                let mut br = (0.35 + 0.65 * (a * 1.9).min(1.0)) * (0.45 + 0.55 * ends);
                if is_processing {
                    let shimmer = (-((xn - sweep_x) * 4.5).powi(2)).exp();
                    br = (br * 0.65 + shimmer * 0.95).min(1.35);
                }
                strand_br[k][i] = br;
            }
        }

        // 2-stage CRT phosphor decay (crisp head + velvety tail)
        let head_keep = (-h / 0.14).exp();
        let tail_keep = (-h / 0.55).exp();

        for i in 0..DS_COLS {
            for j in 0..DS_ROWS {
                let n = j * DS_COLS + i;
                let mut now = 0.0f32;
                let mut total = 0.0f32;
                let mut lit = [0.0f32; 2];

                for k in 0..2 {
                    let dy = j as f32 - strand_y[k][i];
                    let d2 = dy * dy;
                    let on_beam = (-d2 / 0.30).exp();
                    let lightness = strand_br[k][i];
                    let instant = (on_beam + 0.48 * (-dy.abs() / 0.85).exp()).min(1.2) * lightness;
                    let core = on_beam * lightness;

                    let p_idx = k * DS_DOTS + n;
                    self.head_phosphor[p_idx] = (self.head_phosphor[p_idx] * head_keep).max(core);
                    self.tail_phosphor[p_idx] = (self.tail_phosphor[p_idx] * tail_keep).max(core);

                    let light = instant
                        .max(self.head_phosphor[p_idx])
                        .max(0.55 * self.tail_phosphor[p_idx]);
                    lit[k] = light;
                    now += instant;
                    total += light;
                }

                let power = (1.0 - (1.0 - lit[0].min(1.0)) * (1.0 - lit[1].min(1.0))).clamp(0.0, 1.0);
                let fresh = (now / total.max(1e-4)).clamp(0.0, 1.0);
                self.dots_power[n] = power;
                self.dots_fresh[n] = fresh;
            }
        }
    }

    fn render_into(&self, buf: &mut [u8]) {
        let w = HUD_W as f32;
        let h = HUD_H as f32;
        let r = h * 0.5;
        let pitch = 4.45f32;
        let cx_off = (DS_COLS as f32 - 1.0) * 0.5;
        let cy_off = (DS_ROWS as f32 - 1.0) * 0.5;

        // Warm ivory (recording) -> cool silver-blue (processing) -> soft coral (error)
        let mix3 = |a: [f32; 3], b: [f32; 3], t: f32| -> [f32; 3] {
            [
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ]
        };
        let you_base = [219.0f32, 212.0, 196.0];
        let you_core = [250.0f32, 245.0, 235.0];
        let cool_base = [178.0f32, 199.0, 230.0];
        let cool_core = [235.0f32, 242.0, 255.0];
        let err_base = [255.0f32, 97.0, 79.0];
        let err_core = [255.0f32, 168.0, 153.0];

        let base_col = mix3(mix3(you_base, cool_base, self.cool), err_base, self.fail);
        let core_col = mix3(mix3(you_core, cool_core, self.cool), err_core, self.fail);

        for y in 0..HUD_H {
            let fy = y as f32 + 0.5;
            let py = fy - h * 0.5;
            for x in 0..HUD_W {
                let fx = x as f32 + 0.5;
                let px = fx - w * 0.5;
                let dx = px.abs() - (w * 0.5 - r);
                let sd = if dx > 0.0 {
                    (dx * dx + py * py).sqrt() - r
                } else {
                    py.abs() - r
                };

                let idx = (y * HUD_W + x) * 4;
                if sd > 1.0 {
                    buf[idx] = 0;
                    buf[idx + 1] = 0;
                    buf[idx + 2] = 0;
                    buf[idx + 3] = 0;
                    continue;
                }

                let shape = (0.5 - sd).clamp(0.0, 1.0);
                // Deep obsidian Dictator plate (#111114, 94% alpha) + subtle warm-glass rim
                let mut cr = 17.0f32;
                let mut cg = 17.0f32;
                let mut cb = 20.0f32;
                let mut ca = 0.94f32 * shape;

                let rim = (1.0 - (sd + 0.7).abs() / 0.95).clamp(0.0, 1.0);
                cr += rim * 34.0;
                cg += rim * 34.0;
                cb += rim * 38.0;

                // Soft central atmospheric glow behind active dots
                let dist_center = (px * px * 0.25 + py * py).sqrt();
                let amb = (1.0 - (dist_center / 54.0).clamp(0.0, 1.0)) * (0.10 + 0.14 * self.amp);
                cr += base_col[0] * amb;
                cg += base_col[1] * amb;
                cb += base_col[2] * amb;

                // Nearest 3x3 dot-matrix neighborhood
                let i0 = (px / pitch + cx_off).round() as isize;
                let j0 = (py / pitch + cy_off).round() as isize;
                for dj in -1..=1 {
                    let j = j0 + dj;
                    if j < 0 || j >= DS_ROWS as isize {
                        continue;
                    }
                    let dot_cy = (j as f32 - cy_off) * pitch;
                    let row_norm = (dot_cy.abs() / (h * 0.5)).clamp(0.0, 1.0);
                    for di in -1..=1 {
                        let i = i0 + di;
                        if i < 0 || i >= DS_COLS as isize {
                            continue;
                        }
                        let dot_cx = (i as f32 - cx_off) * pitch;
                        // Soft capsule inner margin mask
                        let cdx = dot_cx.abs() - (w * 0.5 - r);
                        let csd = if cdx > 0.0 {
                            (cdx * cdx + dot_cy * dot_cy).sqrt() - r
                        } else {
                            dot_cy.abs() - r
                        };
                        let cap_mask = ((-csd - 2.2) / 4.0).clamp(0.0, 1.0);
                        if cap_mask <= 0.0 {
                            continue;
                        }

                        let n = j as usize * DS_COLS + i as usize;
                        let power = self.dots_power[n];
                        let fresh = self.dots_fresh[n];
                        let floor_alpha = 0.075 * (1.0 - 0.65 * row_norm * row_norm);
                        let alpha = floor_alpha
                            + (0.96 - floor_alpha) * power.powf(0.88 * (1.35 - 0.35 * fresh));
                        let dot_r = (0.23 + 0.17 * power.powf(0.6)) * pitch;
                        let core_mix = (power * power * 1.1).clamp(0.0, 0.92) * (0.3 + 0.7 * fresh);
                        let col = mix3(base_col, core_col, core_mix);

                        let d = ((px - dot_cx).powi(2) + (py - dot_cy).powi(2)).sqrt();
                        if power > 0.05 {
                            let halo = ((dot_r * 2.1 - d) / (dot_r * 1.5)).clamp(0.0, 1.0);
                            let h_alpha = 0.16 * power * power * cap_mask * shape * halo * halo;
                            cr = cr + (col[0] - cr) * h_alpha;
                            cg = cg + (col[1] - cg) * h_alpha;
                            cb = cb + (col[2] - cb) * h_alpha;
                        }
                        let cov = (0.75 + dot_r - d).clamp(0.0, 1.0);
                        if cov > 0.0 {
                            let a_dot = (alpha * cap_mask * shape * cov).clamp(0.0, 1.0);
                            cr = cr + (col[0] - cr) * a_dot;
                            cg = cg + (col[1] - cg) * a_dot;
                            cb = cb + (col[2] - cb) * a_dot;
                            ca = (ca + a_dot * (1.0 - ca)).clamp(0.0, 1.0);
                        }
                    }
                }

                let a_u8 = (ca.clamp(0.0, 1.0) * 255.0).round() as u8;
                buf[idx] = (cb.clamp(0.0, 255.0) * ca).round() as u8;
                buf[idx + 1] = (cg.clamp(0.0, 255.0) * ca).round() as u8;
                buf[idx + 2] = (cr.clamp(0.0, 255.0) * ca).round() as u8;
                buf[idx + 3] = a_u8;
            }
        }
    }
}

pub fn render_hud_frame_with_sim(
    buf: &mut [u8],
    style: HudAnimationStyle,
    mode: &HudMode,
    t: f32,
    dt: f32,
    sim: &mut DotScopeSim,
) {
    if style == HudAnimationStyle::DotScope {
        sim.step(mode, t, dt);
        sim.render_into(buf);
        return;
    }
    render_hud_frame(buf, style, mode, t);
}

pub fn render_hud_frame(
    buf: &mut [u8],
    style: HudAnimationStyle,
    mode: &HudMode,
    t: f32,
) {
    debug_assert_eq!(buf.len(), HUD_W * HUD_H * 4);
    if style == HudAnimationStyle::DotScope {
        let mut sim = DotScopeSim::new();
        sim.step(mode, t, 0.016);
        sim.render_into(buf);
        return;
    }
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
                    HudAnimationStyle::DotScope => {}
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
                let mut dot_sim = DotScopeSim::new();
                let mut last_tick = Instant::now();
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
                            dot_sim.reset();
                        }
                        last_tick = Instant::now();
                        thread::sleep(Duration::from_millis(30));
                        continue;
                    }

                    let now = Instant::now();
                    let dt = now.duration_since(last_tick).as_secs_f32();
                    last_tick = now;
                    let t = snap.started_at.elapsed().as_secs_f32();
                    render_hud_frame_with_sim(
                        &mut pill_buf,
                        snap.style,
                        &snap.mode,
                        t,
                        dt,
                        &mut dot_sim,
                    );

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
