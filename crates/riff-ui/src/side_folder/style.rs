//! Exact geometry, color palette, cubic-bezier easing, 3D left-hinge
//! perspective homography, and 2× HiDPI software frosted-glass compositor for
//! riff-uiux's `.ui-sf` (`SideFolder`).

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::RenderImage;
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Fill, Mask, Origin, Stroke, Style, Transform};

pub(crate) const DEFAULT_WIDTH: f32 = 360.0;
pub(crate) const ASPECT_H_OVER_W: f32 = 2.0 / 3.0;
pub(crate) const ICON_WIDTH_RATIO: f32 = 0.37;
pub(crate) const VIEW_W: f32 = 440.0;
pub(crate) const VIEW_H: f32 = 520.0;
pub(crate) const FRONT_W: f32 = 380.0;
pub(crate) const FRONT_H: f32 = 520.0;

pub(crate) const ICON_DURATION: Duration = Duration::from_millis(600);
pub(crate) const DOC_DURATION: Duration = Duration::from_millis(550);
pub(crate) const HOVER_ICON_SCALE: f32 = 1.03;

// 1cqw = 1% of .ui-sf-icon width = 4.4 SVG units.
const CQW: f32 = VIEW_W * 0.01;
const PERSPECTIVE_SVG: f32 = 260.0 * CQW; // 1144.0
const PERSP_OX: f32 = VIEW_W * 0.40; // 176.0
const PERSP_OY: f32 = VIEW_H * 0.50; // 260.0
const HOVER_TZ_SVG: f32 = 3.0 * CQW; // 13.2
const HOVER_ROT_Y_DEG: f32 = -12.0;
const FROST_BLUR_SVG: f32 = 4.5 * CQW; // 19.8

const BACK_RECT: [f32; 4] = [0.0, 18.0, 440.0, 486.0];
const BACK_RX: f32 = 36.0;
const BACK_RGB: [f32; 3] = [91.0 / 255.0, 183.0 / 255.0, 234.0 / 255.0]; // #5bb7ea
const BACK_SHADOW_RGB: [f32; 3] = [60.0 / 255.0, 130.0 / 255.0, 180.0 / 255.0];

// Triple blue drop shadows in SVG units (CSS blur -> Gaussian sigma = blur / 2):
// (dy_svg, sigma_svg, alpha)
const BACK_SHADOWS: [(f32, f32, f32); 3] = [
    (5.4 * CQW, 3.2 * CQW, 0.28),
    (1.8 * CQW, 1.35 * CQW, 0.16),
    (0.45 * CQW, 0.45 * CQW, 0.10),
];

const DOC_GROUP_SCALE: f32 = 1.15;
const DOC_W: f32 = 280.0;
const DOC_H: f32 = 350.0;
const DOC_RECT: [f32; 4] = [0.6, 0.6, 278.8, 348.8];
const DOC_RX: f32 = 19.4;
const DOC_CENTER_X: f32 = 140.0;
const DOC_CENTER_Y: f32 = 175.0;
const DOC_SHADOW_PAD: f32 = 12.0;
const DOC_SHADOW_DY: f32 = 3.0;
const DOC_SHADOW_SIGMA: f32 = 2.0; // CSS drop-shadow blur 4px -> sigma 2px
const DOC_SHADOW_RGB: [f32; 3] = [0.0, 30.0 / 255.0, 60.0 / 255.0];
const DOC_SHADOW_ALPHA: f32 = 0.18;
const DOC_TOP_RGB: [f32; 3] = [1.0, 1.0, 1.0]; // #ffffff
const DOC_BOT_RGB: [f32; 3] = [234.0 / 255.0, 242.0 / 255.0, 248.0 / 255.0]; // #eaf2f8
const DOC_LINE_WIDTHS: [f32; 7] = [78.0, 180.0, 140.0, 175.0, 126.0, 168.0, 110.0];

pub(crate) const FRONT_PATH: &str = "M40 0H290Q330 0 330 40V318Q330 338 344 348L364 362Q380 372 380 396V480Q380 520 340 520H40Q0 520 0 480V40Q0 0 40 0Z";
const FRONT_GRAD_TOP: [f32; 3] = [132.0 / 255.0, 214.0 / 255.0, 248.0 / 255.0];
const FRONT_GRAD_BOT: [f32; 3] = [69.0 / 255.0, 170.0 / 255.0, 220.0 / 255.0];
const FRONT_GRAD_ALPHA: f32 = 0.45;
const FRONT_SHADE_RGB: [f32; 3] = [0.0, 40.0 / 255.0, 75.0 / 255.0];
const FRONT_SHADE_ALPHA: f32 = 0.26;
const FRONT_STROKE_ALPHA: f32 = 0.30;

/// Interpolated transform of one paper document inside the `scale(1.15)` group.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DocPose {
    pub tx: f32,
    pub ty: f32,
    pub rot_deg: f32,
}

/// Evaluates the 3 paper sheet transforms (`--top`, `--bottom`, `--middle`)
/// in draw order at normalized progress `t in 0..=1`.
pub(crate) fn doc_poses(t: f32) -> [DocPose; 3] {
    let t = t.clamp(0.0, 1.0);
    let lerp = |a: f32, b: f32| a + (b - a) * t;
    [
        // --top
        DocPose {
            tx: lerp(83.0, 100.0),
            ty: lerp(43.0, 35.0),
            rot_deg: lerp(3.0, 6.0),
        },
        // --bottom
        DocPose {
            tx: lerp(78.0, 93.0),
            ty: lerp(68.0, 75.0),
            rot_deg: lerp(4.0, 7.0),
        },
        // --middle
        DocPose {
            tx: lerp(73.0, 95.0),
            ty: lerp(56.0, 54.0),
            rot_deg: lerp(-2.0, 0.0),
        },
    ]
}

/// Evaluates CSS `cubic-bezier(0.2, 0.85, 0.25, 1.0)` at `u in 0..=1`.
pub(crate) fn eval_ease(u: f32) -> f32 {
    if u <= 0.0 {
        return 0.0;
    }
    if u >= 1.0 {
        return 1.0;
    }
    const X1: f32 = 0.2;
    const Y1: f32 = 0.85;
    const X2: f32 = 0.25;
    const Y2: f32 = 1.0;

    let cx = 3.0 * X1;
    let bx = 3.0 * (X2 - X1) - cx;
    let ax = 1.0 - cx - bx;

    let cy = 3.0 * Y1;
    let by = 3.0 * (Y2 - Y1) - cy;
    let ay = 1.0 - cy - by;

    let sample_x = |t: f32| ((ax * t + bx) * t + cx) * t;
    let deriv_x = |t: f32| (3.0 * ax * t + 2.0 * bx) * t + cx;
    let sample_y = |t: f32| ((ay * t + by) * t + cy) * t;

    let mut t = u;
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    for _ in 0..8 {
        let err = sample_x(t) - u;
        if err.abs() < 1e-6 {
            break;
        }
        if err < 0.0 {
            lo = t;
        } else {
            hi = t;
        }
        let d = deriv_x(t);
        let next = if d.abs() > 1e-6 {
            t - err / d
        } else {
            0.5 * (lo + hi)
        };
        t = if next > lo && next < hi {
            next
        } else {
            0.5 * (lo + hi)
        };
    }
    sample_y(t)
}

/// Forward 3D perspective projection of local front-pocket coordinates `(fx, fy)`
/// (`0..380 × 0..520`) into `.ui-sf-icon` SVG space (`0..440 × 0..520`) under
/// `perspective: 260cqw; perspective-origin: 40% 50%; transform-origin: 0 50%;
/// transform: translateZ(3cqw * t) rotateY(-12deg * t)`.
#[inline]
pub(crate) fn front_project(fx: f32, fy: f32, t: f32) -> (f32, f32) {
    let tz = HOVER_TZ_SVG * t;
    let (sin_a, cos_a) = (HOVER_ROT_Y_DEG * t).to_radians().sin_cos();
    let x = fx * cos_a;
    let z = tz - fx * sin_a;
    let w_clip = ((PERSPECTIVE_SVG - z) / PERSPECTIVE_SVG).max(0.05);
    let sx = PERSP_OX + (x - PERSP_OX) / w_clip;
    let sy = PERSP_OY + (fy - PERSP_OY) / w_clip;
    (sx, sy)
}

/// Exact closed-form column inverse homography: maps icon-space `sx` to
/// `(fx, w_clip)` so each vertical pixel column evaluates `fy = 260 + (sy - 260) * w_clip`.
#[inline]
pub(crate) fn front_unproject_column(sx: f32, t: f32) -> Option<(f32, f32)> {
    let tz = HOVER_TZ_SVG * t;
    let (sin_a, cos_a) = (HOVER_ROT_Y_DEG * t).to_radians().sin_cos();
    let dx = sx - PERSP_OX;
    let denom = PERSPECTIVE_SVG * cos_a - dx * sin_a;
    if denom <= 1e-4 {
        return None;
    }
    let fx = (dx * (PERSPECTIVE_SVG - tz) + PERSPECTIVE_SVG * PERSP_OX) / denom;
    let z = tz - fx * sin_a;
    let w_clip = (PERSPECTIVE_SVG - z) / PERSPECTIVE_SVG;
    if w_clip <= 0.05 {
        return None;
    }
    Some((fx, w_clip))
}

#[cfg(test)]
pub(crate) fn front_unproject(sx: f32, sy: f32, t: f32) -> Option<(f32, f32)> {
    let (fx, w_clip) = front_unproject_column(sx, t)?;
    let fy = PERSP_OY + (sy - PERSP_OY) * w_clip;
    Some((fx, fy))
}

/* ---------- Compositing, SDF & fast separable Gaussian blur ---------- */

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

#[inline]
fn rounded_rect_sdf(x: f32, y: f32, rect: [f32; 4], r: f32) -> f32 {
    let cx = rect[0] + rect[2] * 0.5;
    let cy = rect[1] + rect[3] * 0.5;
    let hx = rect[2] * 0.5 - r;
    let hy = rect[3] * 0.5 - r;
    let qx = (x - cx).abs() - hx;
    let qy = (y - cy).abs() - hy;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

fn gaussian_kernel(sigma: f32) -> (usize, Vec<f32>) {
    let rad = (sigma * 3.0).ceil() as usize;
    let mut k = vec![0.0_f32; rad * 2 + 1];
    let inv2s2 = 1.0 / (2.0 * sigma * sigma);
    let mut sum = 0.0_f32;
    for (i, slot) in k.iter_mut().enumerate() {
        let d = i as f32 - rad as f32;
        let v = (-d * d * inv2s2).exp();
        *slot = v;
        sum += v;
    }
    for v in &mut k {
        *v /= sum;
    }
    (rad, k)
}

fn gaussian_blur_f32_direct(src: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    if sigma < 0.08 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let (rad, kernel) = gaussian_kernel(sigma);
    let ksize = kernel.len();

    let mut horiz = vec![0.0_f32; w * h];
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut acc = 0.0_f32;
            let k_start = rad.saturating_sub(x);
            let k_end = ksize.min(rad + w - x);
            for (ki, &kw) in kernel.iter().enumerate().take(k_end).skip(k_start) {
                acc += src[row + x + ki - rad] * kw;
            }
            horiz[row + x] = acc;
        }
    }

    let mut out = vec![0.0_f32; w * h];
    for y in 0..h {
        let row = y * w;
        let k_start = rad.saturating_sub(y);
        let k_end = ksize.min(rad + h - y);
        for x in 0..w {
            let mut acc = 0.0_f32;
            for (ki, &kw) in kernel.iter().enumerate().take(k_end).skip(k_start) {
                acc += horiz[(y + ki - rad) * w + x] * kw;
            }
            out[row + x] = acc;
        }
    }
    out
}

/// Fast separable Gaussian blur for scalar masks: uses direct convolution for
/// small sigmas and 2× downsampled continuous Gaussian for large sigmas.
fn gaussian_blur_f32(src: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    if sigma <= 4.5 || w < 16 || h < 16 {
        return gaussian_blur_f32_direct(src, w, h, sigma);
    }
    let dw = w.div_ceil(2);
    let dh = h.div_ceil(2);
    let mut down = vec![0.0_f32; dw * dh];
    for y in 0..dh {
        let sy0 = y * 2;
        let sy1 = (sy0 + 1).min(h - 1);
        for x in 0..dw {
            let sx0 = x * 2;
            let sx1 = (sx0 + 1).min(w - 1);
            down[y * dw + x] = 0.25
                * (src[sy0 * w + sx0]
                    + src[sy0 * w + sx1]
                    + src[sy1 * w + sx0]
                    + src[sy1 * w + sx1]);
        }
    }
    let blurred = gaussian_blur_f32_direct(&down, dw, dh, sigma * 0.5);
    let mut out = vec![0.0_f32; w * h];
    let scale_x = dw as f32 / w as f32;
    let scale_y = dh as f32 / h as f32;
    for y in 0..h {
        let fy = (y as f32 + 0.5) * scale_y;
        let row = y * w;
        for x in 0..w {
            let fx = (x as f32 + 0.5) * scale_x;
            out[row + x] = sample_f32_bilinear_clamped(&blurred, dw, dh, fx, fy);
        }
    }
    out
}

fn gaussian_blur_rgba_direct(src: &[[f32; 4]], w: usize, h: usize, sigma: f32) -> Vec<[f32; 4]> {
    if sigma < 0.08 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let (rad, kernel) = gaussian_kernel(sigma);
    let ksize = kernel.len();

    let mut horiz = vec![[0.0_f32; 4]; w * h];
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut acc = [0.0_f32; 4];
            let k_start = rad.saturating_sub(x);
            let k_end = ksize.min(rad + w - x);
            for (ki, &kw) in kernel.iter().enumerate().take(k_end).skip(k_start) {
                let p = src[row + x + ki - rad];
                acc[0] += p[0] * kw;
                acc[1] += p[1] * kw;
                acc[2] += p[2] * kw;
                acc[3] += p[3] * kw;
            }
            horiz[row + x] = acc;
        }
    }

    let mut out = vec![[0.0_f32; 4]; w * h];
    for y in 0..h {
        let row = y * w;
        let k_start = rad.saturating_sub(y);
        let k_end = ksize.min(rad + h - y);
        for x in 0..w {
            let mut acc = [0.0_f32; 4];
            for (ki, &kw) in kernel.iter().enumerate().take(k_end).skip(k_start) {
                let p = horiz[(y + ki - rad) * w + x];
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

/// Fast separable Gaussian blur for premultiplied RGBA buffers: uses 2×
/// downsampled continuous Gaussian for large sigmas (mathematically lossless
/// for `sigma > 4.5` while 8× faster during live hover animation).
fn gaussian_blur_rgba(src: &[[f32; 4]], w: usize, h: usize, sigma: f32) -> Vec<[f32; 4]> {
    if sigma <= 4.5 || w < 16 || h < 16 {
        return gaussian_blur_rgba_direct(src, w, h, sigma);
    }
    let dw = w.div_ceil(2);
    let dh = h.div_ceil(2);
    let mut down = vec![[0.0_f32; 4]; dw * dh];
    for y in 0..dh {
        let sy0 = y * 2;
        let sy1 = (sy0 + 1).min(h - 1);
        for x in 0..dw {
            let sx0 = x * 2;
            let sx1 = (sx0 + 1).min(w - 1);
            let p00 = src[sy0 * w + sx0];
            let p10 = src[sy0 * w + sx1];
            let p01 = src[sy1 * w + sx0];
            let p11 = src[sy1 * w + sx1];
            down[y * dw + x] = [
                0.25 * (p00[0] + p10[0] + p01[0] + p11[0]),
                0.25 * (p00[1] + p10[1] + p01[1] + p11[1]),
                0.25 * (p00[2] + p10[2] + p01[2] + p11[2]),
                0.25 * (p00[3] + p10[3] + p01[3] + p11[3]),
            ];
        }
    }
    let blurred = gaussian_blur_rgba_direct(&down, dw, dh, sigma * 0.5);
    let mut out = vec![[0.0_f32; 4]; w * h];
    let scale_x = dw as f32 / w as f32;
    let scale_y = dh as f32 / h as f32;
    for y in 0..h {
        let fy = (y as f32 + 0.5) * scale_y;
        let row = y * w;
        for x in 0..w {
            let fx = (x as f32 + 0.5) * scale_x;
            out[row + x] = sample_pm_bilinear_clamped(&blurred, dw, dh, fx, fy);
        }
    }
    out
}

fn sample_f32_bilinear_zero(buf: &[f32], w: usize, h: usize, fx: f32, fy: f32) -> f32 {
    let x = fx - 0.5;
    let y = fy - 0.5;
    if x < -1.0 || y < -1.0 || x >= w as f32 || y >= h as f32 {
        return 0.0;
    }
    let x0 = x.floor() as isize;
    let y0 = y.floor() as isize;
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    let fetch = |ix: isize, iy: isize| -> f32 {
        if ix < 0 || iy < 0 || ix >= w as isize || iy >= h as isize {
            0.0
        } else {
            buf[iy as usize * w + ix as usize]
        }
    };
    fetch(x0, y0) * (1.0 - tx) * (1.0 - ty)
        + fetch(x0 + 1, y0) * tx * (1.0 - ty)
        + fetch(x0, y0 + 1) * (1.0 - tx) * ty
        + fetch(x0 + 1, y0 + 1) * tx * ty
}

fn sample_f32_bilinear_clamped(buf: &[f32], w: usize, h: usize, fx: f32, fy: f32) -> f32 {
    let x = (fx - 0.5).clamp(0.0, (w - 1) as f32);
    let y = (fy - 0.5).clamp(0.0, (h - 1) as f32);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    buf[y0 * w + x0] * (1.0 - tx) * (1.0 - ty)
        + buf[y0 * w + x1] * tx * (1.0 - ty)
        + buf[y1 * w + x0] * (1.0 - tx) * ty
        + buf[y1 * w + x1] * tx * ty
}

fn sample_pm_bilinear_zero(buf: &[[f32; 4]], w: usize, h: usize, fx: f32, fy: f32) -> [f32; 4] {
    let x = fx - 0.5;
    let y = fy - 0.5;
    if x < -1.0 || y < -1.0 || x >= w as f32 || y >= h as f32 {
        return [0.0; 4];
    }
    let x0 = x.floor() as isize;
    let y0 = y.floor() as isize;
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    let fetch = |ix: isize, iy: isize| -> [f32; 4] {
        if ix < 0 || iy < 0 || ix >= w as isize || iy >= h as isize {
            [0.0; 4]
        } else {
            buf[iy as usize * w + ix as usize]
        }
    };
    let c00 = fetch(x0, y0);
    let c10 = fetch(x0 + 1, y0);
    let c01 = fetch(x0, y0 + 1);
    let c11 = fetch(x0 + 1, y0 + 1);
    let w00 = (1.0 - tx) * (1.0 - ty);
    let w10 = tx * (1.0 - ty);
    let w01 = (1.0 - tx) * ty;
    let w11 = tx * ty;
    [
        c00[0] * w00 + c10[0] * w10 + c01[0] * w01 + c11[0] * w11,
        c00[1] * w00 + c10[1] * w10 + c01[1] * w01 + c11[1] * w11,
        c00[2] * w00 + c10[2] * w10 + c01[2] * w01 + c11[2] * w11,
        c00[3] * w00 + c10[3] * w10 + c01[3] * w01 + c11[3] * w11,
    ]
}

fn sample_pm_bilinear_clamped(buf: &[[f32; 4]], w: usize, h: usize, fx: f32, fy: f32) -> [f32; 4] {
    let x = (fx - 0.5).clamp(0.0, (w - 1) as f32);
    let y = (fy - 0.5).clamp(0.0, (h - 1) as f32);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    let c00 = buf[y0 * w + x0];
    let c10 = buf[y0 * w + x1];
    let c01 = buf[y1 * w + x0];
    let c11 = buf[y1 * w + x1];
    let w00 = (1.0 - tx) * (1.0 - ty);
    let w10 = tx * (1.0 - ty);
    let w01 = (1.0 - tx) * ty;
    let w11 = tx * ty;
    [
        c00[0] * w00 + c10[0] * w10 + c01[0] * w01 + c11[0] * w11,
        c00[1] * w00 + c10[1] * w10 + c01[1] * w01 + c11[1] * w11,
        c00[2] * w00 + c10[2] * w10 + c01[2] * w01 + c11[2] * w11,
        c00[3] * w00 + c10[3] * w10 + c01[3] * w01 + c11[3] * w11,
    ]
}

/* ---------- Pre-rasterized static sprites (document + front pocket) ---------- */

pub(crate) struct DocSprite {
    w: usize,
    h: usize,
    scale: f32,
    body_pm: Vec<[f32; 4]>,
    sh_w: usize,
    sh_h: usize,
    shadow_a: Vec<f32>,
}

pub(crate) struct FrontMasks {
    w: usize,
    h: usize,
    scale: f32,
    fill_mask: Vec<f32>,
    stroke_mask: Vec<f32>,
}

pub(crate) struct CachedSprites {
    doc: DocSprite,
    front: FrontMasks,
}

impl CachedSprites {
    pub(crate) fn build(rw: u32) -> Self {
        let base_u = (ICON_WIDTH_RATIO * rw as f32) / VIEW_W;
        let doc = build_doc_sprite((base_u * DOC_GROUP_SCALE * 1.25).clamp(0.5, 2.5));
        let front = build_front_masks((base_u * 1.35).clamp(0.6, 2.5));
        Self { doc, front }
    }
}

fn build_doc_sprite(scale: f32) -> DocSprite {
    let w = (DOC_W * scale).ceil().max(16.0) as usize;
    let h = (DOC_H * scale).ceil().max(16.0) as usize;
    let mut body_pm = vec![[0.0_f32; 4]; w * h];

    for y in 0..h {
        let ly = (y as f32 + 0.5) / scale;
        let gt = ((ly - DOC_RECT[1]) / DOC_RECT[3]).clamp(0.0, 1.0);
        let grad_rgb = [
            DOC_TOP_RGB[0] + (DOC_BOT_RGB[0] - DOC_TOP_RGB[0]) * gt,
            DOC_TOP_RGB[1] + (DOC_BOT_RGB[1] - DOC_TOP_RGB[1]) * gt,
            DOC_TOP_RGB[2] + (DOC_BOT_RGB[2] - DOC_TOP_RGB[2]) * gt,
        ];
        let row = y * w;
        for x in 0..w {
            let lx = (x as f32 + 0.5) / scale;
            let d = rounded_rect_sdf(lx, ly, DOC_RECT, DOC_RX);
            let fill_cov = (0.5 - d * scale).clamp(0.0, 1.0);
            let stroke_cov = ((0.6 - d.abs()) * scale + 0.5).clamp(0.0, 1.0);
            if fill_cov <= 0.0 && stroke_cov <= 0.0 {
                continue;
            }
            let mut c = [0.0_f32; 4];
            if fill_cov > 0.0 {
                let mut inner = [grad_rgb[0], grad_rgb[1], grad_rgb[2], 1.0];
                // 7 horizontal placeholder lines (x=30, y=87+i*28, h=9, rx=4.5)
                if (28.0..=214.0).contains(&lx) && (84.0..=270.0).contains(&ly) {
                    for (i, &lw) in DOC_LINE_WIDTHS.iter().enumerate() {
                        let line_y = 87.0 + i as f32 * 28.0;
                        if (ly - (line_y + 4.5)).abs() <= 6.0 {
                            let ld = rounded_rect_sdf(lx, ly, [30.0, line_y, lw, 9.0], 4.5);
                            let lc = (0.5 - ld * scale).clamp(0.0, 1.0);
                            if lc > 0.0 {
                                over_pm(&mut inner, [0.0, 0.0, 0.0], 0.12 * lc);
                            }
                        }
                    }
                }
                c = [
                    inner[0] * fill_cov,
                    inner[1] * fill_cov,
                    inner[2] * fill_cov,
                    fill_cov,
                ];
            }
            if stroke_cov > 0.0 {
                over_pm(&mut c, [0.0, 0.0, 0.0], 0.12 * stroke_cov);
            }
            body_pm[row + x] = c;
        }
    }

    // Pre-blur doc silhouette once (rotational invariance of 2D Gaussian allows
    // exact downward drop-shadow sampling for all 3 rotated sheets with 0 per-frame blurs).
    let sh_w = ((DOC_W + DOC_SHADOW_PAD * 2.0) * scale).ceil().max(16.0) as usize;
    let sh_h = ((DOC_H + DOC_SHADOW_PAD * 2.0) * scale).ceil().max(16.0) as usize;
    let mut raw_a = vec![0.0_f32; sh_w * sh_h];
    for y in 0..sh_h {
        let ly = (y as f32 + 0.5) / scale - DOC_SHADOW_PAD;
        let row = y * sh_w;
        for x in 0..sh_w {
            let lx = (x as f32 + 0.5) / scale - DOC_SHADOW_PAD;
            let d = rounded_rect_sdf(lx, ly, DOC_RECT, DOC_RX);
            raw_a[row + x] = (0.5 - d * scale).clamp(0.0, 1.0);
        }
    }
    let shadow_a = gaussian_blur_f32(&raw_a, sh_w, sh_h, DOC_SHADOW_SIGMA * scale);

    DocSprite {
        w,
        h,
        scale,
        body_pm,
        sh_w,
        sh_h,
        shadow_a,
    }
}

fn build_front_masks(scale: f32) -> FrontMasks {
    let w = (FRONT_W * scale).ceil().max(16.0) as u32;
    let h = (FRONT_H * scale).ceil().max(16.0) as u32;
    let n = (w as usize) * (h as usize);
    let xform = Transform::scale(scale, scale);

    let mut fill_u8 = vec![0u8; n];
    Mask::new(FRONT_PATH)
        .size(w, h)
        .origin(Origin::TopLeft)
        .transform(Some(xform))
        .style(Style::Fill(Fill::NonZero))
        .render_into(&mut fill_u8, None);

    let mut stroke_u8 = vec![0u8; n];
    Mask::new(FRONT_PATH)
        .size(w, h)
        .origin(Origin::TopLeft)
        .transform(Some(xform))
        .style(Style::Stroke(Stroke::new(4.0)))
        .render_into(&mut stroke_u8, None);

    let fill_mask: Vec<f32> = fill_u8.iter().map(|&v| f32::from(v) / 255.0).collect();
    // Clip the 4px stroke to the pocket silhouette to match the clipped inner glass bevel.
    let stroke_mask: Vec<f32> = stroke_u8
        .iter()
        .zip(fill_mask.iter())
        .map(|(&s, &f)| (f32::from(s) / 255.0) * f)
        .collect();

    FrontMasks {
        w: w as usize,
        h: h as usize,
        scale,
        fill_mask,
        stroke_mask,
    }
}

/* ---------- Full 3-layer frame compositor ---------- */

#[derive(Clone, Copy, Debug)]
pub(crate) struct RenderParams {
    pub rw: u32,
    pub rh: u32,
    pub t_icon: f32,
    pub t_doc: f32,
}

#[inline]
fn saturate_pm(c: [f32; 4], amount: f32) -> [f32; 4] {
    let a = c[3];
    if a <= 1e-5 {
        return [0.0; 4];
    }
    let luma = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    [
        (luma + (c[0] - luma) * amount).clamp(0.0, a),
        (luma + (c[1] - luma) * amount).clamp(0.0, a),
        (luma + (c[2] - luma) * amount).clamp(0.0, a),
        a,
    ]
}

/// Renders one complete `SideFolder` frame into straight BGRA bytes (`rw × rh`).
pub(crate) fn render_side_folder_bgra(sprites: &CachedSprites, params: &RenderParams) -> Vec<u8> {
    let rw = params.rw as usize;
    let rh = params.rh as usize;
    let t_icon = params.t_icon.clamp(0.0, 1.0);
    let t_doc = params.t_doc.clamp(0.0, 1.0);

    let icon_scale = 1.0 + (HOVER_ICON_SCALE - 1.0) * t_icon;
    let u = (ICON_WIDTH_RATIO * rw as f32 / VIEW_W) * icon_scale;
    let cx_r = rw as f32 * 0.5;
    let cy_r = rh as f32 * 0.5;
    let svg_to_rx = |sx: f32| cx_r + (sx - VIEW_W * 0.5) * u;
    let svg_to_ry = |sy: f32| cy_r + (sy - VIEW_H * 0.5) * u;

    let mut backdrop_pm = vec![[0.0_f32; 4]; rw * rh];

    // --- Layer 1: Back folder (#5bb7ea, top inner white highlight, triple blue drop shadows) ---
    let max_sh_pad = (3.0 * BACK_SHADOWS[0].1 + BACK_SHADOWS[0].0 + 6.0) * u;
    let bx0 = (svg_to_rx(BACK_RECT[0]) - max_sh_pad).floor().max(0.0) as usize;
    let bx1 = (svg_to_rx(BACK_RECT[0] + BACK_RECT[2]) + max_sh_pad)
        .ceil()
        .min(rw as f32) as usize;
    let by0 = (svg_to_ry(BACK_RECT[1]) - max_sh_pad).floor().max(0.0) as usize;
    let by1 = (svg_to_ry(BACK_RECT[1] + BACK_RECT[3]) + max_sh_pad)
        .ceil()
        .min(rh as f32) as usize;

    if bx1 > bx0 && by1 > by0 {
        let bw = bx1 - bx0;
        let bh = by1 - by0;
        let mut back_a = vec![0.0_f32; bw * bh];
        for y in 0..bh {
            let sy = VIEW_H * 0.5 + (((by0 + y) as f32 + 0.5) - cy_r) / u;
            let row = y * bw;
            for x in 0..bw {
                let sx = VIEW_W * 0.5 + (((bx0 + x) as f32 + 0.5) - cx_r) / u;
                let d = rounded_rect_sdf(sx, sy, BACK_RECT, BACK_RX);
                back_a[row + x] = (0.5 - d * u).clamp(0.0, 1.0);
            }
        }

        let sh_blurs = [
            gaussian_blur_f32(&back_a, bw, bh, BACK_SHADOWS[0].1 * u),
            gaussian_blur_f32(&back_a, bw, bh, BACK_SHADOWS[1].1 * u),
            gaussian_blur_f32(&back_a, bw, bh, BACK_SHADOWS[2].1 * u),
        ];
        let inner_blur = gaussian_blur_f32(&back_a, bw, bh, 4.0 * u);
        let bevel_dy_px = 3.0 * u;

        for y in 0..bh {
            let dst_row = (by0 + y) * rw + bx0;
            let src_row = y * bw;
            for x in 0..bw {
                let dst = &mut backdrop_pm[dst_row + x];
                for (si, &(dy_svg, _, sh_alpha)) in BACK_SHADOWS.iter().enumerate() {
                    let sy_sample = (y as f32 + 0.5) - dy_svg * u;
                    let a =
                        sample_f32_bilinear_zero(&sh_blurs[si], bw, bh, x as f32 + 0.5, sy_sample);
                    if a > 1e-4 {
                        over_pm(dst, BACK_SHADOW_RGB, a * sh_alpha);
                    }
                }

                let ba = back_a[src_row + x];
                if ba > 1e-4 {
                    over_pm(dst, BACK_RGB, ba);
                    let shifted = sample_f32_bilinear_zero(
                        &inner_blur,
                        bw,
                        bh,
                        x as f32 + 0.5,
                        (y as f32 + 0.5) - bevel_dy_px,
                    );
                    let bevel = (ba - shifted).clamp(0.0, 1.0) * 0.65 * ba;
                    if bevel > 1e-4 {
                        over_pm(dst, [1.0, 1.0, 1.0], bevel);
                    }
                }
            }
        }
    }

    // --- Layer 2: Three rotated paper documents inside <g transform="scale(1.15)"> ---
    let doc = &sprites.doc;
    for pose in doc_poses(t_doc) {
        let (sin_r, cos_r) = pose.rot_deg.to_radians().sin_cos();
        let pivot_gx = DOC_CENTER_X + pose.tx;
        let pivot_gy = DOC_CENTER_Y + pose.ty;

        // Compute tight screen bounding box from the 4 padded corners.
        let half_w = DOC_W * 0.5 + DOC_SHADOW_PAD;
        let half_h = DOC_H * 0.5 + DOC_SHADOW_PAD + DOC_SHADOW_DY;
        let mut min_x = rw as f32;
        let mut max_x = 0.0_f32;
        let mut min_y = rh as f32;
        let mut max_y = 0.0_f32;
        for (dx, dy) in [
            (-half_w, -half_h),
            (half_w, -half_h),
            (-half_w, half_h),
            (half_w, half_h),
        ] {
            let gx = pivot_gx + dx * cos_r - dy * sin_r;
            let gy = pivot_gy + dx * sin_r + dy * cos_r;
            let rx = svg_to_rx(gx * DOC_GROUP_SCALE);
            let ry = svg_to_ry(gy * DOC_GROUP_SCALE);
            min_x = min_x.min(rx);
            max_x = max_x.max(rx);
            min_y = min_y.min(ry);
            max_y = max_y.max(ry);
        }

        let dx0 = (min_x.floor() - 1.0).max(0.0) as usize;
        let dx1 = (max_x.ceil() + 1.0).min(rw as f32) as usize;
        let dy0 = (min_y.floor() - 1.0).max(0.0) as usize;
        let dy1 = (max_y.ceil() + 1.0).min(rh as f32) as usize;

        for y in dy0..dy1 {
            let gy = (VIEW_H * 0.5 + ((y as f32 + 0.5) - cy_r) / u) / DOC_GROUP_SCALE;
            let uy = gy - pivot_gy;
            let uy_sh = (gy - DOC_SHADOW_DY) - pivot_gy;
            let dst_row = y * rw;
            for x in dx0..dx1 {
                let gx = (VIEW_W * 0.5 + ((x as f32 + 0.5) - cx_r) / u) / DOC_GROUP_SCALE;
                let ux = gx - pivot_gx;

                // Downward shadow in rotated local coordinates.
                let lx_sh = DOC_CENTER_X + ux * cos_r + uy_sh * sin_r;
                let ly_sh = DOC_CENTER_Y - ux * sin_r + uy_sh * cos_r;
                if (-DOC_SHADOW_PAD..=DOC_W + DOC_SHADOW_PAD).contains(&lx_sh)
                    && (-DOC_SHADOW_PAD..=DOC_H + DOC_SHADOW_PAD).contains(&ly_sh)
                {
                    let sa = sample_f32_bilinear_zero(
                        &doc.shadow_a,
                        doc.sh_w,
                        doc.sh_h,
                        (lx_sh + DOC_SHADOW_PAD) * doc.scale,
                        (ly_sh + DOC_SHADOW_PAD) * doc.scale,
                    );
                    if sa > 1e-4 {
                        over_pm(
                            &mut backdrop_pm[dst_row + x],
                            DOC_SHADOW_RGB,
                            sa * DOC_SHADOW_ALPHA,
                        );
                    }
                }

                // Document body.
                let lx = DOC_CENTER_X + ux * cos_r + uy * sin_r;
                let ly = DOC_CENTER_Y - ux * sin_r + uy * cos_r;
                if (-1.0..=DOC_W + 1.0).contains(&lx) && (-1.0..=DOC_H + 1.0).contains(&ly) {
                    let px_c = sample_pm_bilinear_zero(
                        &doc.body_pm,
                        doc.w,
                        doc.h,
                        lx * doc.scale,
                        ly * doc.scale,
                    );
                    if px_c[3] > 1e-4 {
                        over_pm_premul(&mut backdrop_pm[dst_row + x], px_c);
                    }
                }
            }
        }
    }

    // --- Layer 3: Frosted translucent front pocket with exact 3D hinge homography ---
    let mut f_min_x = rw as f32;
    let mut f_max_x = 0.0_f32;
    let mut f_min_y = rh as f32;
    let mut f_max_y = 0.0_f32;
    for (fx, fy) in [
        (0.0, 0.0),
        (FRONT_W, 0.0),
        (0.0, FRONT_H),
        (FRONT_W, FRONT_H),
    ] {
        let (sx, sy) = front_project(fx, fy, t_icon);
        let rx = svg_to_rx(sx);
        let ry = svg_to_ry(sy);
        f_min_x = f_min_x.min(rx);
        f_max_x = f_max_x.max(rx);
        f_min_y = f_min_y.min(ry);
        f_max_y = f_max_y.max(ry);
    }

    let px0 = (f_min_x.floor() - 2.0).max(0.0) as usize;
    let px1 = (f_max_x.ceil() + 2.0).min(rw as f32) as usize;
    let py0 = (f_min_y.floor() - 2.0).max(0.0) as usize;
    let py1 = (f_max_y.ceil() + 2.0).min(rh as f32) as usize;

    if px1 > px0 && py1 > py0 {
        let blur_sigma = FROST_BLUR_SVG * u;
        let blur_pad = (blur_sigma * 3.0).ceil() as usize + 2;
        let sub_x0 = px0.saturating_sub(blur_pad);
        let sub_x1 = (px1 + blur_pad).min(rw);
        let sub_y0 = py0.saturating_sub(blur_pad);
        let sub_y1 = (py1 + blur_pad).min(rh);
        let sw = sub_x1 - sub_x0;
        let sh = sub_y1 - sub_y0;

        let mut sub_buf = vec![[0.0_f32; 4]; sw * sh];
        for y in 0..sh {
            let src_start = (sub_y0 + y) * rw + sub_x0;
            let dst_start = y * sw;
            sub_buf[dst_start..dst_start + sw]
                .copy_from_slice(&backdrop_pm[src_start..src_start + sw]);
        }
        let frosted = gaussian_blur_rgba(&sub_buf, sw, sh, blur_sigma);

        // CSS linear-gradient(160deg, ...) unit vector and exact gradient line length.
        let grad_rad = 160.0_f32.to_radians();
        let g_dx = grad_rad.sin();
        let g_dy = -grad_rad.cos();
        let g_len = (FRONT_W * g_dx.abs()) + (FRONT_H * g_dy.abs());
        let front = &sprites.front;

        for x in px0..px1 {
            let sx = VIEW_W * 0.5 + ((x as f32 + 0.5) - cx_r) / u;
            let Some((fx, w_clip)) = front_unproject_column(sx, t_icon) else {
                continue;
            };
            if !(-1.0..=FRONT_W + 1.0).contains(&fx) {
                continue;
            }
            let fx_mask = fx * front.scale;
            let g_proj_x = (fx - FRONT_W * 0.5) * g_dx;

            for y in py0..py1 {
                let sy = VIEW_H * 0.5 + ((y as f32 + 0.5) - cy_r) / u;
                let fy = PERSP_OY + (sy - PERSP_OY) * w_clip;
                if !(-1.0..=FRONT_H + 1.0).contains(&fy) {
                    continue;
                }
                let fy_mask = fy * front.scale;
                let mask_a =
                    sample_f32_bilinear_zero(&front.fill_mask, front.w, front.h, fx_mask, fy_mask);
                if mask_a <= 1e-4 {
                    continue;
                }

                // 1. Blurred + saturated(1.1) backdrop behind the frosted glass.
                let mut pocket = saturate_pm(frosted[(y - sub_y0) * sw + (x - sub_x0)], 1.1);

                // 2. Base 160deg translucent blue gradient (alpha 0.45).
                let gt = ((g_proj_x + (fy - FRONT_H * 0.5) * g_dy) / g_len + 0.5).clamp(0.0, 1.0);
                let g_rgb = [
                    FRONT_GRAD_TOP[0] + (FRONT_GRAD_BOT[0] - FRONT_GRAD_TOP[0]) * gt,
                    FRONT_GRAD_TOP[1] + (FRONT_GRAD_BOT[1] - FRONT_GRAD_TOP[1]) * gt,
                    FRONT_GRAD_TOP[2] + (FRONT_GRAD_BOT[2] - FRONT_GRAD_TOP[2]) * gt,
                ];
                over_pm(&mut pocket, g_rgb, FRONT_GRAD_ALPHA);

                // 3. Bottom shade gradient (76% -> 100%, rgba(0, 40, 75, 0..0.26)).
                let v = (fy / FRONT_H).clamp(0.0, 1.0);
                if v > 0.76 {
                    let st = ((v - 0.76) / 0.24).clamp(0.0, 1.0);
                    over_pm(&mut pocket, FRONT_SHADE_RGB, FRONT_SHADE_ALPHA * st);
                }

                // 4. White glass edge highlight stroke (rgba(255,255,255,0.3), width 4).
                let stroke_a = sample_f32_bilinear_zero(
                    &front.stroke_mask,
                    front.w,
                    front.h,
                    fx_mask,
                    fy_mask,
                );
                if stroke_a > 1e-4 {
                    over_pm(&mut pocket, [1.0, 1.0, 1.0], FRONT_STROKE_ALPHA * stroke_a);
                }

                // Replace sharp backdrop inside the frosted glass silhouette via mask_a.
                let dst = &mut backdrop_pm[y * rw + x];
                let inv = 1.0 - mask_a;
                dst[0] = dst[0] * inv + pocket[0] * mask_a;
                dst[1] = dst[1] * inv + pocket[1] * mask_a;
                dst[2] = dst[2] * inv + pocket[2] * mask_a;
                dst[3] = dst[3] * inv + pocket[3] * mask_a;
            }
        }
    }

    // --- Convert premultiplied RGBA -> straight BGRA ---
    let mut bgra = vec![0u8; rw * rh * 4];
    for (i, &[r, g, b, a]) in backdrop_pm.iter().enumerate() {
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
    bgra
}

pub(crate) fn render_side_folder_image(
    sprites: &CachedSprites,
    params: &RenderParams,
) -> Option<Arc<RenderImage>> {
    let bgra = render_side_folder_bgra(sprites, params);
    let img = RgbaImage::from_raw(params.rw, params.rh, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}
