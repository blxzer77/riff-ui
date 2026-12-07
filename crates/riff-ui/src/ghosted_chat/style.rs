//! Geometry, palette, blurred pastel alert glow `RenderImage`, and entrance /
//! shine timing helpers for riff-uiux `GhostedChat`.

use std::sync::{Arc, OnceLock};

use gpui_kit::{BoxShadow, Hsla, RenderImage};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const VIEW_W: f32 = 360.0;
pub(crate) const VIEW_H: f32 = 240.0;
pub(crate) const CONTENT_SCALE: f32 = 0.86;
/// Scaled `.ui-gc-content` box inside the `360×240` artboard:
/// unscaled `(22, 22, 316, 218)` scaled `0.86` about `(50%, 45%)`.
pub(crate) const SCALED_LEFT: f32 = 44.12;
pub(crate) const SCALED_TOP: f32 = 35.734;
pub(crate) const SCALED_W: f32 = 271.76;
pub(crate) const SCALED_H: f32 = 187.48;

pub(crate) const SHINE_PERIOD_MS: f32 = 4500.0;
pub(crate) const DEFAULT_LABEL: &str = "A chat with three unanswered messages marked as read";

pub(crate) const STATUS_TEXT: &str = "No new messages";
pub(crate) const BUBBLE_1: &str = "Hi team!";
pub(crate) const BUBBLE_2: &str = "Are you by any chance looking for a recruiter?";
pub(crate) const BUBBLE_3: &str = "Hello?";
pub(crate) const READ_TEXT: &str = "Read";
pub(crate) const REPLY_EMOJI: &str = "👎";

/// Entrance arrival delays (in ms) for status, bubble 1, bubble 2, bubble 3, read.
pub(crate) const ARRIVAL_DELAYS_MS: [f32; 5] = [150.0, 550.0, 1250.0, 2250.0, 3200.0];
pub(crate) const ARRIVAL_DUR_MS: f32 = 380.0;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    pub status: Hsla,
    pub read: Hsla,
    pub bubble_bg: Hsla,
    pub bubble_border: Hsla,
    pub bubble_text: Hsla,
    pub alert_text: Hsla,
    pub alert_shine: Hsla,
    pub reply_bg: Hsla,
    pub reply_text: Hsla,
    pub dark: bool,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        if dark {
            Self {
                status: hex(0x8f8f8f),
                read: hex(0x8f8f8f),
                bubble_bg: hex(0x232326),
                bubble_border: rgba(255, 255, 255, 0.08),
                bubble_text: hex(0xc4c4c4),
                alert_text: hex(0xededed),
                alert_shine: hex(0xff4d47),
                reply_bg: hex(0x155eef),
                reply_text: hex(0xffffff),
                dark,
            }
        } else {
            Self {
                status: hex(0x9a9da3),
                read: hex(0xa8abb1),
                bubble_bg: hex(0xffffff),
                bubble_border: hex(0xededed),
                bubble_text: hex(0x4a4c52),
                alert_text: hex(0x202020),
                alert_shine: hex(0xff4d47),
                reply_bg: hex(0x155eef),
                reply_text: hex(0xffffff),
                dark,
            }
        }
    }

    pub fn bubble_shadows(&self, k: f32) -> Vec<BoxShadow> {
        let (a1, a2) = if self.dark {
            (0.35, 0.40)
        } else {
            (0.08, 0.05)
        };
        vec![
            css_shadow(2.0 * k, 6.0 * k, 0.0, rgba(28, 29, 31, a1)),
            css_shadow(1.0 * k, 2.0 * k, 0.0, rgba(28, 29, 31, a2)),
        ]
    }

    pub fn reply_shadows(&self, k: f32) -> Vec<BoxShadow> {
        let (a1, a2) = if self.dark {
            (0.40, 0.40)
        } else {
            (0.22, 0.18)
        };
        vec![
            css_shadow(4.0 * k, 12.0 * k, 0.0, rgba(21, 94, 239, a1)),
            css_shadow(1.0 * k, 2.0 * k, 0.0, rgba(21, 94, 239, a2)),
        ]
    }
}

/// Computes staggered item opacities `[status, b1, b2, b3, read]` at `elapsed_ms`.
pub(crate) fn arrival_opacities(elapsed_ms: f32, settled: bool) -> [f32; 5] {
    if settled {
        return [1.0; 5];
    }
    let mut out = [0.0f32; 5];
    for (slot, &delay) in out.iter_mut().zip(ARRIVAL_DELAYS_MS.iter()) {
        *slot = ((elapsed_ms - delay) / ARRIVAL_DUR_MS).clamp(0.0, 1.0);
    }
    out
}

fn sample_glow_gradient(t: f32) -> [f32; 3] {
    const STOPS: [(f32, [f32; 3]); 4] = [
        (0.00, [1.0, 160.0 / 255.0, 171.0 / 255.0]), // #FFA0AB
        (0.33, [1.0, 184.0 / 255.0, 158.0 / 255.0]), // #FFB89E
        (0.66, [200.0 / 255.0, 168.0 / 255.0, 229.0 / 255.0]), // #C8A8E5
        (1.00, [168.0 / 255.0, 181.0 / 255.0, 1.0]), // #A8B5FF
    ];
    let t = t.clamp(0.0, 1.0);
    for pair in STOPS.windows(2) {
        let (t0, c0) = pair[0];
        let (t1, c1) = pair[1];
        if t <= t1 {
            let f = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
            return [
                c0[0] + (c1[0] - c0[0]) * f,
                c0[1] + (c1[1] - c0[1]) * f,
                c0[2] + (c1[2] - c0[2]) * f,
            ];
        }
    }
    STOPS[3].1
}

fn gaussian_blur_pm(src: &[[f32; 4]], w: usize, h: usize, sigma: f32) -> Vec<[f32; 4]> {
    let rad = (sigma * 3.0).ceil() as usize;
    let ksize = rad * 2 + 1;
    let mut kernel = vec![0.0f32; ksize];
    let inv2s2 = 1.0 / (2.0 * sigma * sigma);
    let mut ksum = 0.0f32;
    for (i, slot) in kernel.iter_mut().enumerate() {
        let d = i as f32 - rad as f32;
        let v = (-d * d * inv2s2).exp();
        *slot = v;
        ksum += v;
    }
    for v in &mut kernel {
        *v /= ksum;
    }

    let mut horiz = vec![[0.0f32; 4]; w * h];
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            let k_start = rad.saturating_sub(x);
            let k_end = ksize.min(rad + w - x);
            for (k, &kw) in kernel.iter().enumerate().take(k_end).skip(k_start) {
                let p = src[row + x + k - rad];
                acc[0] += p[0] * kw;
                acc[1] += p[1] * kw;
                acc[2] += p[2] * kw;
                acc[3] += p[3] * kw;
            }
            horiz[row + x] = acc;
        }
    }

    let mut out = vec![[0.0f32; 4]; w * h];
    for y in 0..h {
        let row = y * w;
        let k_start = rad.saturating_sub(y);
        let k_end = ksize.min(rad + h - y);
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            for (k, &kw) in kernel.iter().enumerate().take(k_end).skip(k_start) {
                let p = horiz[(y + k - rad) * w + x];
                acc[0] += p[0] * kw;
                acc[1] += p[1] * kw;
                acc[2] += p[2] * kw;
                acc[3] += p[3] * kw;
            }
            out[row + x] = acc;
        }
    }
    out
}

/// Cached `blur(12px)` pastel glow pill positioned underneath Bubble 3 (`"Hello?"`).
/// Padded by `36px` (`3σ`) on all four sides (`core 64×22` inside `136×94`).
pub(crate) fn alert_glow_image(dark: bool) -> Arc<RenderImage> {
    static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
    static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
    let slot = if dark { &DARK } else { &LIGHT };
    slot.get_or_init(|| {
        let pad = 36usize;
        let core_w = 64usize;
        let core_h = 22usize;
        let w = core_w + pad * 2;
        let h = core_h + pad * 2;
        let opacity = if dark { 0.45f32 } else { 0.60f32 };

        let cx = pad as f32 + core_w as f32 * 0.5;
        let cy = pad as f32 + core_h as f32 * 0.5;
        let r = core_h as f32 * 0.5;
        let hx = core_w as f32 * 0.5 - r;
        let hy = 0.0f32;

        let mut raw = vec![[0.0f32; 4]; w * h];
        for y in 0..h {
            let py = y as f32 + 0.5;
            let qy = (py - cy).abs() - hy;
            let row = y * w;
            for x in 0..w {
                let px_f = x as f32 + 0.5;
                let qx = (px_f - cx).abs() - hx;
                let sdf = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
                let cov = (0.5 - sdf).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let t = ((px_f - pad as f32) / core_w as f32).clamp(0.0, 1.0);
                    let rgb = sample_glow_gradient(t);
                    let a = opacity * cov;
                    raw[row + x] = [rgb[0] * a, rgb[1] * a, rgb[2] * a, a];
                }
            }
        }

        let blurred = gaussian_blur_pm(&raw, w, h, 12.0);
        let mut bgra = vec![0u8; w * h * 4];
        for (i, &[r, g, b, a]) in blurred.iter().enumerate() {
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
        let img = RgbaImage::from_raw(w as u32, h as u32, bgra).expect("exact BGRA glow size");
        Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
    })
    .clone()
}
