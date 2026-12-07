//! Geometry, palette, analytical SDF rasterization, Gaussian glow blur, and
//! right/bottom fade mask for riff-uiux `TabOverload`.

use std::sync::Arc;

use gpui_kit::RenderImage;
use gpui_kit::base::Easing;
use image::{Frame, RgbaImage};
use smallvec::SmallVec;

use crate::theme::RiffTheme;

pub(crate) const VIEW_W: f32 = 360.0;
pub(crate) const VIEW_H: f32 = 240.0;
pub(crate) const RAST_SCALE: f32 = 2.0;
pub(crate) const RAST_W: u32 = 720;
pub(crate) const RAST_H: u32 = 480;
pub(crate) const SHIMMER_PERIOD_MS: f32 = 2400.0;
pub(crate) const DEFAULT_LABEL: &str =
    "Three overlapping browser windows full of placeholder content";

/// `(window_number, x, y)` in viewBox coordinates (`0..360 × 0..240`).
pub(crate) const WINDOWS: [(u8, f32, f32); 3] =
    [(1, 30.0, 68.0), (2, 125.0, 56.0), (3, 220.0, 44.0)];

/// Placeholder content blocks `(dx, dy, w, h, rx)` inside each window.
const CONTENT_BLOCKS: [(f32, f32, f32, f32, f32); 7] = [
    (12.0, 36.0, 30.0, 30.0, 4.0),
    (52.0, 38.0, 100.0, 6.0, 2.0),
    (52.0, 46.0, 100.0, 6.0, 2.0),
    (52.0, 54.0, 35.0, 6.0, 2.0),
    (12.0, 72.0, 140.0, 6.0, 2.0),
    (12.0, 80.0, 140.0, 6.0, 2.0),
    (12.0, 88.0, 55.0, 6.0, 2.0),
];

const ACTIVE_DOT_COLORS: [[f32; 3]; 3] = [
    [1.0, 107.0 / 255.0, 92.0 / 255.0],  // #FF6B5C
    [1.0, 184.0 / 255.0, 158.0 / 255.0], // #FFB89E
    [168.0 / 255.0, 181.0 / 255.0, 1.0], // #A8B5FF
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    pub frame_fill: [f32; 4],
    pub frame_stroke: [f32; 4],
    pub dot_idle: [f32; 4],
    pub page_fill: [f32; 4],
    pub page_stroke: [f32; 4],
    pub shimmer_a: [f32; 3],
    pub shimmer_b: [f32; 3],
}

const fn rgb(r: u8, g: u8, b: u8) -> [f32; 3] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

const fn rgba4(r: u8, g: u8, b: u8, a: f32) -> [f32; 4] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a]
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        if theme.mode.is_dark() {
            Self {
                frame_fill: rgba4(0x1b, 0x1b, 0x1d, 1.0),
                frame_stroke: rgba4(255, 255, 255, 0.10),
                dot_idle: rgba4(0x3a, 0x3a, 0x3f, 1.0),
                page_fill: rgba4(0x23, 0x23, 0x26, 1.0),
                page_stroke: rgba4(255, 255, 255, 0.08),
                shimmer_a: rgb(0x2e, 0x2e, 0x32),
                shimmer_b: rgb(0x3a, 0x3a, 0x3f),
            }
        } else {
            Self {
                frame_fill: rgba4(0xf4, 0xf5, 0xf7, 1.0),
                frame_stroke: rgba4(0xe4, 0xe7, 0xec, 1.0),
                dot_idle: rgba4(0xcc, 0xcc, 0xcc, 1.0),
                page_fill: rgba4(0xff, 0xff, 0xff, 1.0),
                page_stroke: rgba4(0xe4, 0xe7, 0xec, 1.0),
                shimmer_a: rgb(0xef, 0xf1, 0xf4),
                shimmer_b: rgb(0xdd, 0xe1, 0xe5),
            }
        }
    }
}

/// Linear fade from 1.0 at 70% to 0.0 at 100% on both right and bottom edges.
#[inline]
pub(crate) fn edge_mask(vx: f32, vy: f32) -> f32 {
    let mx = ((1.0 - vx / VIEW_W) / 0.30).clamp(0.0, 1.0);
    let my = ((1.0 - vy / VIEW_H) / 0.30).clamp(0.0, 1.0);
    mx * my
}

/// Shimmer interpolation factor `[0, 1]` over the `2.4s` ease-in-out pulse.
pub(crate) fn shimmer_mix(elapsed_ms: f32) -> f32 {
    let phase = (elapsed_ms / SHIMMER_PERIOD_MS).rem_euclid(1.0);
    if phase <= 0.5 {
        Easing::EaseInOut.sample(phase * 2.0)
    } else {
        Easing::EaseInOut.sample((1.0 - phase) * 2.0)
    }
}

#[inline]
fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Premultiplied Porter-Duff `source-over` onto `dst`.
#[inline]
fn over_pm(dst: &mut [f32; 4], src_rgb: [f32; 3], src_a: f32) {
    if src_a <= 1e-5 {
        return;
    }
    let inv = 1.0 - src_a;
    dst[0] = src_rgb[0] * src_a + dst[0] * inv;
    dst[1] = src_rgb[1] * src_a + dst[1] * inv;
    dst[2] = src_rgb[2] * src_a + dst[2] * inv;
    dst[3] = src_a + dst[3] * inv;
}

/// Premultiplied `source-over` where `src` is already premultiplied `[r, g, b, a]`.
#[inline]
fn over_pm_premul(dst: &mut [f32; 4], src: [f32; 4]) {
    if src[3] <= 1e-5 {
        return;
    }
    let inv = 1.0 - src[3];
    dst[0] = src[0] + dst[0] * inv;
    dst[1] = src[1] + dst[1] * inv;
    dst[2] = src[2] + dst[2] * inv;
    dst[3] = src[3] + dst[3] * inv;
}

/// Exact signed distance to a rounded rectangle in viewBox units (`< 0` inside).
#[inline]
fn rounded_rect_sdf(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let hx = w * 0.5 - r;
    let hy = h * 0.5 - r;
    let qx = (px - cx).abs() - hx;
    let qy = (py - cy).abs() - hy;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// Separable Gaussian blur of a 1× (`360×240`) premultiplied RGBA buffer.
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

    let mut min_x = w;
    let mut max_x = 0usize;
    let mut min_y = h;
    let mut max_y = 0usize;
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            if src[row + x][3] > 1e-5 {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    if min_x > max_x {
        return vec![[0.0; 4]; w * h];
    }

    let x0 = min_x.saturating_sub(rad);
    let x1 = (max_x + rad).min(w - 1);
    let y0 = min_y.saturating_sub(rad);
    let y1 = (max_y + rad).min(h - 1);

    let mut horiz = vec![[0.0f32; 4]; w * h];
    for y in min_y..=max_y {
        let row = y * w;
        for x in x0..=x1 {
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
    for y in y0..=y1 {
        let row = y * w;
        let k_start = rad.saturating_sub(y);
        let k_end = ksize.min(rad + h - y);
        for x in x0..=x1 {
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

/// Precomputes the two `stdDeviation = 12` blurred glow ellipses for one active
/// window at 1× viewBox resolution (`360×240`) in premultiplied RGBA.
pub(crate) fn build_window_glow(window_n: u8) -> Vec<[f32; 4]> {
    let (_, wx, wy) = WINDOWS[(window_n.clamp(1, 3) - 1) as usize];
    let w = VIEW_W as usize;
    let h = VIEW_H as usize;
    let n = w * h;

    // 1. Horizontal ellipse: cx=x+70, cy=y+8, rx=90, ry=14,
    //    gradient #FFB89E @0.3 -> #C8A8E5 @0.3 -> #A8B5FF @0.3
    let mut h_raw = vec![[0.0f32; 4]; n];
    {
        let cx = wx + 70.0;
        let cy = wy + 8.0;
        let rx = 90.0f32;
        let ry = 14.0f32;
        let c0 = rgb(0xff, 0xb8, 0x9e);
        let c1 = rgb(0xc8, 0xa8, 0xe5);
        let c2 = rgb(0xa8, 0xb5, 0xff);
        let y0 = ((cy - ry - 2.0).floor().max(0.0) as usize).min(h);
        let y1 = ((cy + ry + 2.0).ceil().max(0.0) as usize).min(h);
        let x0 = ((cx - rx - 2.0).floor().max(0.0) as usize).min(w);
        let x1 = ((cx + rx + 2.0).ceil().max(0.0) as usize).min(w);
        for y in y0..y1 {
            let vy = y as f32 + 0.5;
            let dy = (vy - cy) / ry;
            let row = y * w;
            for x in x0..x1 {
                let vx = x as f32 + 0.5;
                let dx = (vx - cx) / rx;
                let dist = dx.hypot(dy);
                if dist <= 1.04 {
                    let cov = ((1.0 - dist) * ry.min(rx) + 0.5).clamp(0.0, 1.0);
                    let t = ((vx - (cx - rx)) / (2.0 * rx)).clamp(0.0, 1.0);
                    let col = if t <= 0.5 {
                        lerp_rgb(c0, c1, t * 2.0)
                    } else {
                        lerp_rgb(c1, c2, (t - 0.5) * 2.0)
                    };
                    let a = 0.30 * cov;
                    h_raw[row + x] = [col[0] * a, col[1] * a, col[2] * a, a];
                }
            }
        }
    }
    let h_blur = gaussian_blur_pm(&h_raw, w, h, 12.0);

    // 2. Vertical ellipse: cx=x+8, cy=y+96, rx=14, ry=90,
    //    gradient bottom-to-top #FF6B5C @0.3 -> #FFB89E @0.3
    let mut v_raw = vec![[0.0f32; 4]; n];
    {
        let cx = wx + 8.0;
        let cy = wy + 96.0;
        let rx = 14.0f32;
        let ry = 90.0f32;
        let c_bot = rgb(0xff, 0x6b, 0x5c);
        let c_top = rgb(0xff, 0xb8, 0x9e);
        let y0 = ((cy - ry - 2.0).floor().max(0.0) as usize).min(h);
        let y1 = ((cy + ry + 2.0).ceil().max(0.0) as usize).min(h);
        let x0 = ((cx - rx - 2.0).floor().max(0.0) as usize).min(w);
        let x1 = ((cx + rx + 2.0).ceil().max(0.0) as usize).min(w);
        for y in y0..y1 {
            let vy = y as f32 + 0.5;
            let dy = (vy - cy) / ry;
            let t = (((cy + ry) - vy) / (2.0 * ry)).clamp(0.0, 1.0);
            let col = lerp_rgb(c_bot, c_top, t);
            let row = y * w;
            for x in x0..x1 {
                let vx = x as f32 + 0.5;
                let dx = (vx - cx) / rx;
                let dist = dx.hypot(dy);
                if dist <= 1.04 {
                    let cov = ((1.0 - dist) * rx.min(ry) + 0.5).clamp(0.0, 1.0);
                    let a = 0.30 * cov;
                    v_raw[row + x] = [col[0] * a, col[1] * a, col[2] * a, a];
                }
            }
        }
    }
    let v_blur = gaussian_blur_pm(&v_raw, w, h, 12.0);

    let mut combined = h_blur;
    for (dst, &src) in combined.iter_mut().zip(v_blur.iter()) {
        over_pm_premul(dst, src);
    }
    combined
}

/// Bilinearly samples a `360×240` premultiplied RGBA buffer at viewBox `(vx, vy)`.
#[inline]
fn sample_bilinear(buf: &[[f32; 4]], vx: f32, vy: f32) -> [f32; 4] {
    let w = VIEW_W as usize;
    let h = VIEW_H as usize;
    let fx = (vx - 0.5).clamp(0.0, (w - 1) as f32);
    let fy = (vy - 0.5).clamp(0.0, (h - 1) as f32);
    let x0 = fx.floor() as usize;
    let y0 = fy.floor() as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;

    let p00 = buf[y0 * w + x0];
    let p10 = buf[y0 * w + x1];
    let p01 = buf[y1 * w + x0];
    let p11 = buf[y1 * w + x1];
    let mut out = [0.0f32; 4];
    for c in 0..4 {
        let top = p00[c] + (p10[c] - p00[c]) * tx;
        let bot = p01[c] + (p11[c] - p01[c]) * tx;
        out[c] = top + (bot - top) * ty;
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn draw_rounded_rect(
    pm: &mut [[f32; 4]],
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    fill: [f32; 4],
    stroke: Option<([f32; 4], f32)>,
) {
    let wi = RAST_W as usize;
    let hi = RAST_H as usize;
    let pad = stroke.map_or(1.5, |(_, sw)| sw * 0.5 + 1.5);
    let px0 = (((x - pad) * RAST_SCALE).floor().max(0.0) as usize).min(wi);
    let px1 = (((x + w + pad) * RAST_SCALE).ceil().max(0.0) as usize).min(wi);
    let py0 = (((y - pad) * RAST_SCALE).floor().max(0.0) as usize).min(hi);
    let py1 = (((y + h + pad) * RAST_SCALE).ceil().max(0.0) as usize).min(hi);

    let fill_rgb = [fill[0], fill[1], fill[2]];
    for py in py0..py1 {
        let vy = (py as f32 + 0.5) / RAST_SCALE;
        let row = py * wi;
        for px in px0..px1 {
            let vx = (px as f32 + 0.5) / RAST_SCALE;
            let sdf = rounded_rect_sdf(vx, vy, x, y, w, h, r);
            if fill[3] > 0.0 {
                let cov = (0.5 - sdf * RAST_SCALE).clamp(0.0, 1.0);
                if cov > 0.0 {
                    over_pm(&mut pm[row + px], fill_rgb, fill[3] * cov);
                }
            }
            if let Some((scol, sw)) = stroke
                && scol[3] > 0.0
            {
                let scov = ((sw * 0.5 - sdf.abs()) * RAST_SCALE + 0.5).clamp(0.0, 1.0);
                if scov > 0.0 {
                    over_pm(
                        &mut pm[row + px],
                        [scol[0], scol[1], scol[2]],
                        scol[3] * scov,
                    );
                }
            }
        }
    }
}

fn draw_circle(pm: &mut [[f32; 4]], cx: f32, cy: f32, r: f32, col: [f32; 4]) {
    let wi = RAST_W as usize;
    let hi = RAST_H as usize;
    let px0 = (((cx - r - 1.5) * RAST_SCALE).floor().max(0.0) as usize).min(wi);
    let px1 = (((cx + r + 1.5) * RAST_SCALE).ceil().max(0.0) as usize).min(wi);
    let py0 = (((cy - r - 1.5) * RAST_SCALE).floor().max(0.0) as usize).min(hi);
    let py1 = (((cy + r + 1.5) * RAST_SCALE).ceil().max(0.0) as usize).min(hi);
    let rgb_c = [col[0], col[1], col[2]];
    for py in py0..py1 {
        let vy = (py as f32 + 0.5) / RAST_SCALE;
        let row = py * wi;
        for px in px0..px1 {
            let vx = (px as f32 + 0.5) / RAST_SCALE;
            let sdf = (vx - cx).hypot(vy - cy) - r;
            let cov = (0.5 - sdf * RAST_SCALE).clamp(0.0, 1.0);
            if cov > 0.0 {
                over_pm(&mut pm[row + px], rgb_c, col[3] * cov);
            }
        }
    }
}

/// Evaluates the 4-stop active L-outline gradient from top-right `(100%, 0%)`
/// to bottom-left `(0%, 100%)`.
#[inline]
fn sample_outline_gradient(t: f32) -> [f32; 3] {
    const STOPS: [(f32, [f32; 3]); 4] = [
        (0.00, rgb(0xb5, 0xc0, 0xff)), // #B5C0FF
        (0.40, rgb(0xd5, 0xbb, 0xef)), // #D5BBEF
        (0.75, rgb(0xff, 0xc5, 0xab)), // #FFC5AB
        (1.00, rgb(0xff, 0xb5, 0xbc)), // #FFB5BC
    ];
    let t = t.clamp(0.0, 1.0);
    for pair in STOPS.windows(2) {
        let (t0, c0) = pair[0];
        let (t1, c1) = pair[1];
        if t <= t1 {
            let f = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
            return lerp_rgb(c0, c1, f);
        }
    }
    STOPS[3].1
}

/// Draws `M x 240 L x (y+6) A 6 6 0 0 1 (x+6) y L end_x y`, `strokeWidth = 0.8`.
fn draw_active_outline(pm: &mut [[f32; 4]], wx: f32, wy: f32, end_x: f32) {
    let wi = RAST_W as usize;
    let hi = RAST_H as usize;
    let sw = 0.8f32;
    let half_sw = sw * 0.5;
    let r = 6.0f32;
    let span_x = (end_x - wx).max(1.0);
    let span_y = (VIEW_H - wy).max(1.0);

    let px0 = (((wx - 2.0) * RAST_SCALE).floor().max(0.0) as usize).min(wi);
    let px1 = (((end_x + 2.0) * RAST_SCALE).ceil().max(0.0) as usize).min(wi);
    let py0 = (((wy - 2.0) * RAST_SCALE).floor().max(0.0) as usize).min(hi);
    let py1 = hi;

    for py in py0..py1 {
        let vy = (py as f32 + 0.5) / RAST_SCALE;
        let row = py * wi;
        // Skip interior pixels well away from both the top edge and left edge
        let near_top = vy <= wy + r + 2.0;
        let inner_x_end = if near_top {
            px1
        } else {
            (((wx + 2.0) * RAST_SCALE).ceil().max(0.0) as usize).min(px1)
        };
        for px in px0..inner_x_end {
            let vx = (px as f32 + 0.5) / RAST_SCALE;
            let dist = if vx <= wx + r && vy <= wy + r {
                ((vx - (wx + r)).hypot(vy - (wy + r)) - r).abs()
            } else if vx > wx + r && vy <= wy + r {
                (vx - vx.clamp(wx + r, end_x)).hypot(vy - wy)
            } else if vx <= wx + r && vy > wy + r {
                (vx - wx).hypot(vy - vy.clamp(wy + r, VIEW_H))
            } else {
                continue;
            };
            let cov = ((half_sw - dist) * RAST_SCALE + 0.5).clamp(0.0, 1.0);
            if cov > 0.0 {
                let bx = ((vx - wx) / span_x).clamp(0.0, 1.0);
                let by = ((vy - wy) / span_y).clamp(0.0, 1.0);
                let grad_t = ((1.0 - bx) + by) * 0.5;
                let col = sample_outline_gradient(grad_t);
                over_pm(&mut pm[row + px], col, cov);
            }
        }
    }
}

/// Rasterizes the full `720×480` `TabOverload` frame into a straight-BGRA
/// `RenderImage`, including blurred active glow, 3 overlapping browser windows,
/// animated content shimmer, active colored dots + L-outline, and right/bottom
/// linear fade mask.
pub(crate) fn render_tab_overload_image(
    look: &Look,
    active_window: u8,
    shimmer_t: f32,
    active_glow: &[[f32; 4]],
) -> Arc<RenderImage> {
    let wi = RAST_W as usize;
    let hi = RAST_H as usize;
    let mut pm = vec![[0.0f32; 4]; wi * hi];

    let active_n = active_window.clamp(1, 3);
    let shimmer_rgb = lerp_rgb(look.shimmer_a, look.shimmer_b, shimmer_t);

    for &(n, wx, wy) in &WINDOWS {
        let is_active = n == active_n;

        // 1. Glow blobs behind the active window
        if is_active {
            for py in 0..hi {
                let vy = (py as f32 + 0.5) / RAST_SCALE;
                let row = py * wi;
                for px in 0..wi {
                    let vx = (px as f32 + 0.5) / RAST_SCALE;
                    let g = sample_bilinear(active_glow, vx, vy);
                    over_pm_premul(&mut pm[row + px], g);
                }
            }
        }

        // 2. Window outer frame (380×300, rx=6)
        draw_rounded_rect(
            &mut pm,
            wx,
            wy,
            380.0,
            300.0,
            6.0,
            look.frame_fill,
            Some((look.frame_stroke, 0.7)),
        );

        // 3 idle dots at (14,14), (24,14), (34,14) r=3
        for dx in [14.0, 24.0, 34.0] {
            draw_circle(&mut pm, wx + dx, wy + 14.0, 3.0, look.dot_idle);
        }

        // Inner page (x=4, y=24, w=372, h=272, rx=5)
        draw_rounded_rect(
            &mut pm,
            wx + 4.0,
            wy + 24.0,
            372.0,
            272.0,
            5.0,
            look.page_fill,
            Some((look.page_stroke, 0.7)),
        );

        // 3. Content blocks (opacity 1.0 if active else 0.2)
        let block_a = if is_active { 1.0 } else { 0.2 };
        let block_col = [shimmer_rgb[0], shimmer_rgb[1], shimmer_rgb[2], block_a];
        for &(dx, dy, bw, bh, rx) in &CONTENT_BLOCKS {
            draw_rounded_rect(&mut pm, wx + dx, wy + dy, bw, bh, rx, block_col, None);
        }
    }

    // Active window top decoration: 3 colored dots + colored L-outline
    let (_, ax, ay) = WINDOWS[(active_n - 1) as usize];
    for (i, dx) in [14.0, 24.0, 34.0].into_iter().enumerate() {
        let c = ACTIVE_DOT_COLORS[i];
        draw_circle(&mut pm, ax + dx, ay + 14.0, 3.0, [c[0], c[1], c[2], 1.0]);
    }
    let end_x = if active_n == 3 { VIEW_W } else { ax + 95.0 };
    draw_active_outline(&mut pm, ax, ay, end_x);

    // Apply right & bottom edge fade mask and convert premultiplied RGBA -> straight BGRA
    let mut bgra = vec![0u8; wi * hi * 4];
    for py in 0..hi {
        let vy = (py as f32 + 0.5) / RAST_SCALE;
        let row = py * wi;
        for px in 0..wi {
            let p = pm[row + px];
            if p[3] <= 1e-4 {
                continue;
            }
            let vx = (px as f32 + 0.5) / RAST_SCALE;
            let mask = edge_mask(vx, vy);
            let out_a = (p[3] * mask).clamp(0.0, 1.0);
            if out_a <= 1e-4 {
                continue;
            }
            let inv = 1.0 / p[3];
            let idx = (row + px) * 4;
            bgra[idx] = ((p[2] * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
            bgra[idx + 1] = ((p[1] * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
            bgra[idx + 2] = ((p[0] * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
            bgra[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    let img = RgbaImage::from_raw(RAST_W, RAST_H, bgra).expect("exact BGRA tab-overload buffer");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}
