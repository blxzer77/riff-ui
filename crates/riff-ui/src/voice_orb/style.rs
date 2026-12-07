//! Visual tokens, 3D Fibonacci sphere projection, and HiDPI rasterizer for
//! [`VoiceOrb`](super::VoiceOrb).

use std::f32::consts::PI;
use std::sync::Arc;

use gpui_kit::{Hsla, RenderImage};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub const DEFAULT_SIZE: f32 = 220.0;
pub const DEFAULT_DOTS: usize = 520;
pub const MIN_DOTS: usize = 60;

pub(crate) const PRESSED_SCALE: f32 = 0.97;
pub(crate) const STATE_TRANSITION_MS: u64 = 160;
pub(crate) const LABEL_HEIGHT: f32 = 20.0;
pub(crate) const LABEL_FONT_SIZE: f32 = 13.0;
pub(crate) const LABEL_GAP: f32 = 2.0;
pub(crate) const DOT_SIZE: f32 = 2.5;
pub(crate) const DOT_GAP: f32 = 2.0;
pub(crate) const DOT_MARGIN_LEFT: f32 = 2.0;
pub(crate) const BLINK_PERIOD_SECS: f32 = 1.2;
pub(crate) const BLINK_DELAY_STEP_SECS: f32 = 0.16;

/// Rotation speeds in rad/s for `[idle, listening, thinking, speaking]`.
pub(crate) const ROT_SPEEDS: [f32; 4] = [0.16, 0.30, 1.90, 0.42];

/// Semantic state of a [`VoiceOrb`](super::VoiceOrb).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum VoiceOrbState {
    #[default]
    Idle,
    Listening,
    Thinking,
    Speaking,
}

impl VoiceOrbState {
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "idle" => Some(Self::Idle),
            "listening" => Some(Self::Listening),
            "thinking" => Some(Self::Thinking),
            "speaking" => Some(Self::Speaking),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Listening => "listening",
            Self::Thinking => "thinking",
            Self::Speaking => "speaking",
        }
    }

    pub fn default_label(self) -> &'static str {
        match self {
            Self::Idle => "Tap to speak",
            Self::Listening => "Listening",
            Self::Thinking => "Thinking",
            Self::Speaking => "Speaking",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Idle => Self::Listening,
            Self::Listening => Self::Thinking,
            Self::Thinking => Self::Speaking,
            Self::Speaking => Self::Idle,
        }
    }

    pub(crate) fn index(self) -> usize {
        match self {
            Self::Idle => 0,
            Self::Listening => 1,
            Self::Thinking => 2,
            Self::Speaking => 3,
        }
    }

    pub(crate) fn rot_speed(self) -> f32 {
        ROT_SPEEDS[self.index()]
    }

    pub(crate) fn is_active_label(self) -> bool {
        matches!(self, Self::Listening | Self::Speaking)
    }
}

/// Resolved light/dark palette tokens for [`VoiceOrb`](super::VoiceOrb).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    pub ink: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub focus: Hsla,
}

impl Look {
    pub fn of(theme: &RiffTheme) -> Self {
        if theme.mode.is_dark() {
            Self {
                ink: hex(0xededed),
                muted: hex(0x8b8b92),
                accent: hex(0x6f9bff),
                focus: rgba(255, 255, 255, 0.30),
            }
        } else {
            Self {
                ink: hex(0x171717),
                muted: hex(0x8f8f8f),
                accent: hex(0x2f6bff),
                focus: rgba(23, 23, 23, 0.22),
            }
        }
    }
}

/// One-hot state weight vector `[w_idle, w_listening, w_thinking, w_speaking]`.
pub(crate) fn state_weights(state: VoiceOrbState) -> [f32; 4] {
    let mut w = [0.0; 4];
    w[state.index()] = 1.0;
    w
}

/// Generates `dots.max(MIN_DOTS)` evenly distributed unit points on a sphere
/// using the golden-angle Fibonacci spiral.
pub(crate) fn fibonacci_sphere(dots: usize) -> Vec<[f32; 3]> {
    let n = dots.max(MIN_DOTS);
    let ga = PI * (3.0 - 5.0_f32.sqrt());
    let denom = (n - 1) as f32;
    let mut pts = Vec::with_capacity(n);
    for i in 0..n {
        let y = 1.0 - (i as f32 / denom) * 2.0;
        let r_xz = (1.0 - y * y).max(0.0).sqrt();
        let (sin_t, cos_t) = (ga * i as f32).sin_cos();
        pts.push([cos_t * r_xz, y, sin_t * r_xz]);
    }
    pts
}

/// Synthetic loudness level in `0.0..=1.0` used when `level` is omitted during
/// live animation.
pub(crate) fn synthetic_level(state: VoiceOrbState, c: f32) -> f32 {
    match state {
        VoiceOrbState::Listening => (0.35
            + 0.35 * (c * 2.1).sin() * (c * 5.3).sin()
            + 0.3 * (c * 9.7 + 1.0).sin() * (c * 0.9).sin())
        .clamp(0.0, 1.0),
        _ => (0.3 + 0.7 * (c * 4.1).sin().abs() * (0.5 + 0.5 * (c * 1.3 + 2.0).sin()))
            .clamp(0.0, 1.0),
    }
}

/// Evaluates the pulsing opacity of one of the 3 label dots (`0..3`) at elapsed
/// time `t_secs`. Matches the 1.2s period with 0s / 0.16s / 0.32s delays.
pub(crate) fn blink_dot_opacity(dot_idx: usize, t_secs: f32, reduce_motion: bool) -> f32 {
    if reduce_motion {
        return 0.45;
    }
    let delay = dot_idx as f32 * BLINK_DELAY_STEP_SECS;
    if t_secs <= delay {
        return 0.25;
    }
    let phase = ((t_secs - delay) / BLINK_PERIOD_SECS).rem_euclid(1.0);
    if phase < 0.4 {
        let u = phase / 0.4;
        let e = u * u * (3.0 - 2.0 * u);
        0.25 + 0.75 * e
    } else if phase < 0.8 {
        let u = (phase - 0.4) / 0.4;
        let e = u * u * (3.0 - 2.0 * u);
        1.0 - 0.75 * e
    } else {
        0.25
    }
}

/// Soft radial background glow alpha for the current state weights and loudness.
pub(crate) fn glow_alpha(weights: [f32; 4], s_level: f32) -> f32 {
    (weights[1] + weights[3]) * s_level * 0.16 + weights[2] * 0.05
}

/// Inputs for projecting and rasterizing one orb frame.
pub(crate) struct OrbFrameParams<'a> {
    pub points: &'a [[f32; 3]],
    pub size: f32,
    pub weights: [f32; 4],
    pub c: f32,
    pub rot: f32,
    pub s_level: f32,
    pub pointer: Option<(f32, f32)>,
    pub pointer_strength: f32,
}

/// One projected 2D dot ready for anti-aliased rasterization.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ProjectedDot {
    pub sx: f32,
    pub sy: f32,
    pub rz: f32,
    pub radius: f32,
    pub opacity: f32,
    pub accent_mix: f32,
}

/// Projects all 3D Fibonacci sphere points for the current animation frame,
/// sorted back-to-front by `rz`.
pub(crate) fn project_dots(params: &OrbFrameParams<'_>) -> Vec<ProjectedDot> {
    let size = params.size.max(1.0);
    let [w_idle, w_listening, w_thinking, w_speaking] = params.weights;
    let c = params.c;
    let rot = params.rot;
    let s_level = params.s_level.clamp(0.0, 1.0);

    let j = size * 0.32;
    let center = size * 0.5;
    let tilt = 0.32 + w_thinking * 0.55;
    let base_r = (size / 190.0).max(0.9);
    let (sin_rot, cos_rot) = rot.sin_cos();
    let (sin_tilt, cos_tilt) = tilt.sin_cos();
    let l_rad = size * 0.2;

    let mut out = Vec::with_capacity(params.points.len());

    for (i, &[x, y, z]) in params.points.iter().enumerate() {
        let noise =
            ((x * 3.1 + c * 2.3).sin() + (y * 4.3 - c * 1.7).sin() + (z * 5.2 + c * 2.9).sin())
                / 3.0;
        let d_idle = w_idle * 0.022 * (c * 1.3 + y * 2.0).sin();
        let d_listen = w_listening * s_level * 0.30 * noise.max(0.0).powf(1.4);
        let d_speak = w_speaking * s_level * 0.13 * (y * 7.5 - c * 7.0).sin();
        let f = d_idle + d_listen + d_speak;

        let mut px = x * (1.0 + f);
        let mut py = y * (1.0 + f);
        let mut pz = z * (1.0 + f);
        let mut b = 0.0_f32;
        let mut alpha_mul = 1.0_f32;

        if w_thinking > 0.001 {
            let raw_xz = x.hypot(z);
            let rad_xz = if raw_xz > 1e-6 { raw_xz } else { 1.0 };
            let ring_r = 1.0 + 0.035 * (c * 3.0 + i as f32 * 0.7).sin();
            px += ((x / rad_xz) * ring_r - px) * w_thinking;
            py += (y * 0.2 - py) * w_thinking;
            pz += ((z / rad_xz) * ring_r - pz) * w_thinking;
            alpha_mul = 1.0 - w_thinking * (1.0 - ((raw_xz - 0.25) * 2.2).clamp(0.0, 1.0));
            let ang = z.atan2(x) + rot;
            b = w_thinking * (ang - c * 2.2).cos().max(0.0).powi(6);
        }

        // Y-rotation by `rot`, then X-tilt by `tilt`
        let rx = px * cos_rot + pz * sin_rot;
        let rz0 = -px * sin_rot + pz * cos_rot;
        let ry = py * cos_tilt - rz0 * sin_tilt;
        let rz = py * sin_tilt + rz0 * cos_tilt;

        // Perspective projection
        let k = 3.4 / (3.4 - rz);
        let mut sx = center + rx * j * k;
        let mut sy = center + ry * j * k;

        // Pointer repulsion
        if let Some((mx, my)) = params.pointer
            && params.pointer_strength > 0.001
        {
            let dx = sx - mx;
            let dy = sy - my;
            let dist = dx.hypot(dy);
            if dist < l_rad && dist > 1e-4 {
                let t = 1.0 - dist / l_rad;
                let push = t * t * size * 0.07 * params.pointer_strength;
                sx += (dx / dist) * push;
                sy += (dy / dist) * push;
            }
        }

        // Depth shading
        let depth = (rz + 1.3) / 2.6;
        let accent_mix = ((d_listen + d_speak).abs() * 9.0 + b).clamp(0.0, 1.0);
        let radius = base_r * (0.55 + 0.75 * depth) * k * (1.0 + accent_mix * 0.5);
        let opacity =
            (0.12 + 0.88 * depth.max(0.0).powf(1.6) + accent_mix * 0.3).clamp(0.0, 1.0) * alpha_mul;

        if radius <= 0.05 || opacity <= 0.004 {
            continue;
        }

        out.push(ProjectedDot {
            sx,
            sy,
            rz,
            radius,
            opacity,
            accent_mix,
        });
    }

    out.sort_by(|a, b| a.rz.total_cmp(&b.rz));
    out
}

/// Rasterizes the soft radial glow and all anti-aliased sphere dots at `scale`×
/// resolution into straight BGRA pixels for GPUI's [`RenderImage`].
pub(crate) fn rasterize_orb_bgra(
    params: &OrbFrameParams<'_>,
    ink_rgb: [f32; 3],
    accent_rgb: [f32; 3],
    scale: f32,
) -> (u32, u32, Vec<u8>) {
    let w = (params.size * scale).round().max(16.0) as u32;
    let h = w;
    let wi = w as usize;
    let hi = h as usize;
    let mut pm = vec![[0.0_f32; 4]; wi * hi];

    // 1. Soft radial background glow
    let z_glow = glow_alpha(params.weights, params.s_level);
    if z_glow > 0.004 {
        let j = params.size * 0.32;
        let cx = params.size * 0.5 * scale;
        let cy = cx;
        let r_in = j * 0.2 * scale;
        let r_out = j * 1.55 * scale;
        let span = (r_out - r_in).max(1e-4);

        let gx0 = (cx - r_out - 1.0).floor().max(0.0) as usize;
        let gx1 = ((cx + r_out + 1.0).ceil() as usize).min(wi);
        let gy0 = (cy - r_out - 1.0).floor().max(0.0) as usize;
        let gy1 = ((cy + r_out + 1.0).ceil() as usize).min(hi);

        for py in gy0..gy1 {
            let dy = py as f32 + 0.5 - cy;
            let row = py * wi;
            for px_i in gx0..gx1 {
                let dist = (px_i as f32 + 0.5 - cx).hypot(dy);
                if dist < r_out {
                    let falloff = if dist <= r_in {
                        1.0
                    } else {
                        (1.0 - (dist - r_in) / span).clamp(0.0, 1.0)
                    };
                    let a = z_glow * falloff;
                    pm[row + px_i] = [accent_rgb[0] * a, accent_rgb[1] * a, accent_rgb[2] * a, a];
                }
            }
        }
    }

    // 2. Anti-aliased back-to-front sphere dots
    let dots = project_dots(params);
    for dot in dots {
        let cx = dot.sx * scale;
        let cy = dot.sy * scale;
        let r = dot.radius * scale;
        let mix_t = dot.accent_mix;
        let dr = ink_rgb[0] + (accent_rgb[0] - ink_rgb[0]) * mix_t;
        let dg = ink_rgb[1] + (accent_rgb[1] - ink_rgb[1]) * mix_t;
        let db = ink_rgb[2] + (accent_rgb[2] - ink_rgb[2]) * mix_t;

        let x0 = (cx - r - 1.0).floor().max(0.0) as usize;
        let x1 = ((cx + r + 1.0).ceil() as usize).min(wi);
        let y0 = (cy - r - 1.0).floor().max(0.0) as usize;
        let y1 = ((cy + r + 1.0).ceil() as usize).min(hi);

        for py in y0..y1 {
            let dy = py as f32 + 0.5 - cy;
            let row = py * wi;
            for px_i in x0..x1 {
                let dist = (px_i as f32 + 0.5 - cx).hypot(dy);
                let cov = (r + 0.5 - dist).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                let src_a = cov * dot.opacity;
                if src_a <= 1e-4 {
                    continue;
                }
                let dst = &mut pm[row + px_i];
                let inv = 1.0 - src_a;
                dst[0] = dr * src_a + dst[0] * inv;
                dst[1] = dg * src_a + dst[1] * inv;
                dst[2] = db * src_a + dst[2] * inv;
                dst[3] = src_a + dst[3] * inv;
            }
        }
    }

    // 3. Premultiplied RGBA -> straight BGRA for GPUI RenderImage
    let mut bgra = vec![0u8; wi * hi * 4];
    for (i, &[r, g, b, a]) in pm.iter().enumerate() {
        if a <= 1e-4 {
            continue;
        }
        let inv = 1.0 / a;
        let idx = i * 4;
        bgra[idx] = ((b * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[idx + 1] = ((g * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[idx + 2] = ((r * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[idx + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
    }

    (w, h, bgra)
}

/// Builds a GPUI [`RenderImage`] for one [`VoiceOrb`](super::VoiceOrb) frame.
pub(crate) fn rasterize_orb_image(
    params: &OrbFrameParams<'_>,
    ink_rgb: [f32; 3],
    accent_rgb: [f32; 3],
    scale: f32,
) -> Option<Arc<RenderImage>> {
    let (w, h, bgra) = rasterize_orb_bgra(params, ink_rgb, accent_rgb, scale);
    let img = RgbaImage::from_raw(w, h, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}
