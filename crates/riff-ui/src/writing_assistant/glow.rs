//! Smooth 3-blob ambient Gaussian glow matching `.ui-wa__glow` in `writing-assistant.tsx`.
//!
//! Renders the three drifting CSS ellipses (`pink`, `violet`, `blue`) into a compact
//! offscreen BGRA buffer, applies a 3-pass separable box blur matching `filter: blur(34px)`,
//! and returns a `RenderImage` drawn cleanly inside the panel's rounded clip with zero banding.

use std::sync::Arc;

use gpui_kit::base::Easing;
use gpui_kit::{Hsla, RenderImage};
use image::Frame;
use smallvec::SmallVec;

const GRID_W: usize = 128;
const GRID_H: usize = 120;
const BLUR_CSS_PX: f32 = 34.;
const REF_PANEL_W: f32 = 362.;

fn ease_in_out(t: f32) -> f32 {
    Easing::EaseInOut.sample(t.clamp(0., 1.))
}

/// Evaluates an `infinite alternate` ease-in-out 3-stop keyframe `(0%, 50%, 100%)`.
fn eval_drift(
    time_ms: f32,
    period_ms: f32,
    mid: (f32, f32, f32),
    end: (f32, f32, f32),
) -> (f32, f32, f32) {
    let cycle = (time_ms / period_ms).rem_euclid(2.0);
    let p = if cycle <= 1.0 { cycle } else { 2.0 - cycle };
    if p <= 0.5 {
        let e = ease_in_out(p * 2.0);
        (mid.0 * e, mid.1 * e, 1.0 + (mid.2 - 1.0) * e)
    } else {
        let e = ease_in_out((p - 0.5) * 2.0);
        (
            mid.0 + (end.0 - mid.0) * e,
            mid.1 + (end.1 - mid.1) * e,
            mid.2 + (end.2 - mid.2) * e,
        )
    }
}

struct BlobSpec {
    // Unscaled box in normalized [0, 1] panel coords: left, top, width, height
    left: f32,
    top: f32,
    w: f32,
    h: f32,
    // Drift transform (tx fraction of own width, ty fraction of own height, scale)
    tx: f32,
    ty: f32,
    scale: f32,
    color: Hsla,
}

#[allow(clippy::too_many_arguments)]
fn render_blurred_ellipse(
    spec: &BlobSpec,
    sigma_x: f32,
    sigma_y: f32,
    opacity: f32,
    out_r: &mut [f32],
    out_g: &mut [f32],
    out_b: &mut [f32],
    out_a: &mut [f32],
) {
    let mut alpha_buf = vec![0.0f32; GRID_W * GRID_H];
    let cx = (spec.left + spec.w * (0.5 + spec.tx)) * GRID_W as f32;
    let cy = (spec.top + spec.h * (0.5 + spec.ty)) * GRID_H as f32;
    let rx = (spec.w * 0.5 * spec.scale * GRID_W as f32).max(1.0);
    let ry = (spec.h * 0.5 * spec.scale * GRID_H as f32).max(1.0);

    for y in 0..GRID_H {
        let dy = (y as f32 + 0.5 - cy) / ry;
        let row = y * GRID_W;
        for x in 0..GRID_W {
            let dx = (x as f32 + 0.5 - cx) / rx;
            let d2 = dx * dx + dy * dy;
            if d2 <= 1.0 {
                alpha_buf[row + x] = 1.0;
            } else if d2 < 1.15 {
                let d = d2.sqrt();
                alpha_buf[row + x] = (1.0 - (d - 1.0) / 0.075).clamp(0.0, 1.0);
            }
        }
    }

    // 3-pass separable box blur approximates Gaussian sigma: r ≈ sqrt((12 * sigma^2 / 3 + 1)) / 2
    let rad_x = ((2.0 * sigma_x * sigma_x).sqrt()).round().max(1.0) as usize;
    let rad_y = ((2.0 * sigma_y * sigma_y).sqrt()).round().max(1.0) as usize;
    let mut tmp = vec![0.0f32; GRID_W * GRID_H];

    for _ in 0..3 {
        box_blur_h(&alpha_buf, &mut tmp, GRID_W, GRID_H, rad_x);
        box_blur_v(&tmp, &mut alpha_buf, GRID_W, GRID_H, rad_y);
    }

    let rgb = spec.color.to_rgb();
    for i in 0..(GRID_W * GRID_H) {
        let src_a = (alpha_buf[i] * opacity * rgb.a).clamp(0.0, 1.0);
        if src_a <= 1e-4 {
            continue;
        }
        // Standard Porter-Duff source-over in premultiplied channels
        let inv = 1.0 - src_a;
        out_r[i] = rgb.r * src_a + out_r[i] * inv;
        out_g[i] = rgb.g * src_a + out_g[i] * inv;
        out_b[i] = rgb.b * src_a + out_b[i] * inv;
        out_a[i] = src_a + out_a[i] * inv;
    }
}

fn box_blur_h(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize) {
    let denom = (2 * r + 1) as f32;
    let ri = r as isize;
    for y in 0..h {
        let row = y * w;
        let mut sum = 0.0f32;
        for k in -ri..=ri {
            if k >= 0 && (k as usize) < w {
                sum += src[row + k as usize];
            }
        }
        for x in 0..w {
            dst[row + x] = sum / denom;
            let remove_idx = x as isize - ri;
            let add_idx = x as isize + ri + 1;
            if remove_idx >= 0 && (remove_idx as usize) < w {
                sum -= src[row + remove_idx as usize];
            }
            if add_idx >= 0 && (add_idx as usize) < w {
                sum += src[row + add_idx as usize];
            }
        }
    }
}

fn box_blur_v(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize) {
    let denom = (2 * r + 1) as f32;
    let ri = r as isize;
    for x in 0..w {
        let mut sum = 0.0f32;
        for k in -ri..=ri {
            if k >= 0 && (k as usize) < h {
                sum += src[k as usize * w + x];
            }
        }
        for y in 0..h {
            dst[y * w + x] = sum / denom;
            let remove_idx = y as isize - ri;
            let add_idx = y as isize + ri + 1;
            if remove_idx >= 0 && (remove_idx as usize) < h {
                sum -= src[remove_idx as usize * w + x];
            }
            if add_idx >= 0 && (add_idx as usize) < h {
                sum += src[add_idx as usize * w + x];
            }
        }
    }
}

pub(crate) fn build_glow_image(
    pink: Hsla,
    violet: Hsla,
    blue: Hsla,
    opacity: f32,
    time_ms: f32,
) -> Arc<RenderImage> {
    let mut out_r = vec![0.0f32; GRID_W * GRID_H];
    let mut out_g = vec![0.0f32; GRID_W * GRID_H];
    let mut out_b = vec![0.0f32; GRID_W * GRID_H];
    let mut out_a = vec![0.0f32; GRID_W * GRID_H];

    let sigma_x = BLUR_CSS_PX * (GRID_W as f32 / REF_PANEL_W);
    let sigma_y = BLUR_CSS_PX * (GRID_H as f32 / 340.0);

    let (ax, ay, as_) = eval_drift(time_ms, 6000., (0.55, -0.22, 1.25), (0.20, 0.14, 0.85));
    let (bx, by, bs) = eval_drift(time_ms, 7000., (-0.55, 0.24, 0.85), (-0.22, -0.16, 1.25));
    let (cx, cy, cs) = eval_drift(time_ms, 5500., (-0.45, -0.26, 1.20), (0.30, -0.10, 0.88));

    let blobs = [
        // .ui-wa__blob--pink: left: -18%; top: 46%; width: 60%; height: 42%
        BlobSpec {
            left: -0.18,
            top: 0.46,
            w: 0.60,
            h: 0.42,
            tx: ax,
            ty: ay,
            scale: as_,
            color: pink,
        },
        // .ui-wa__blob--violet: right: -16%; top: 36%; width: 56%; height: 44%
        BlobSpec {
            left: 1.0 + 0.16 - 0.56,
            top: 0.36,
            w: 0.56,
            h: 0.44,
            tx: bx,
            ty: by,
            scale: bs,
            color: violet,
        },
        // .ui-wa__blob--blue: left: 22%; bottom: -16%; width: 64%; height: 42%
        BlobSpec {
            left: 0.22,
            top: 1.0 + 0.16 - 0.42,
            w: 0.64,
            h: 0.42,
            tx: cx,
            ty: cy,
            scale: cs,
            color: blue,
        },
    ];

    for blob in &blobs {
        render_blurred_ellipse(
            blob, sigma_x, sigma_y, opacity, &mut out_r, &mut out_g, &mut out_b, &mut out_a,
        );
    }

    let mut bgra = vec![0u8; GRID_W * GRID_H * 4];
    for i in 0..(GRID_W * GRID_H) {
        let a = out_a[i].clamp(0.0, 1.0);
        let (r, g, b) = if a > 1e-4 {
            (
                (out_r[i] / a).clamp(0.0, 1.0),
                (out_g[i] / a).clamp(0.0, 1.0),
                (out_b[i] / a).clamp(0.0, 1.0),
            )
        } else {
            (0.0, 0.0, 0.0)
        };
        let p = i * 4;
        bgra[p] = (b * 255.0).round() as u8;
        bgra[p + 1] = (g * 255.0).round() as u8;
        bgra[p + 2] = (r * 255.0).round() as u8;
        bgra[p + 3] = (a * 255.0).round() as u8;
    }

    let img = image::RgbaImage::from_raw(GRID_W as u32, GRID_H as u32, bgra)
        .expect("exact BGRA glow size");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}
