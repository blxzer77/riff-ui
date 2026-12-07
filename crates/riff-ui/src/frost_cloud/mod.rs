//! riff-uiux `FrostCloud`: frosted goo-merged cloud mascot with cut-out sky
//! eyes, top specular shine, soft halo and ground shadow, smooth floating,
//! pointer-tracking gaze, and click-to-squish + wink interactivity.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    App, Bounds, ClickEvent, CursorStyle, ElementId, InteractiveElement as _, IntoElement,
    MouseMoveEvent, ObjectFit, ParentElement as _, Pixels, RenderImage, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _,
    TestSupportExt as _, Window, canvas, div, img, px,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;

use crate::theme::RiffTheme;
pub use style::FrostCloudColor;
use style::{
    CORE_RECT, EYE_H, EYE_LEFT_X, EYE_RIGHT_X, EYE_RX, EYE_W, EYE_Y, MAX_SVG_PX, PUFFS, Palette,
    VIEW_SIZE, float_offset, float_shadow,
};

pub const DEFAULT_LABEL: &str =
    "A frosted white cloud with eyes that floats, looks around and blinks";

/// Deterministic pin state for stories and tests.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrostCloudPin {
    pub freeze: Option<Duration>,
    pub look: Option<(f32, f32)>,
    pub blink: Option<(f32, f32)>,
}

/* ---------- Compositing, SDF & Gaussian blur helpers ---------- */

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
fn inside_puffs(x: f32, y: f32) -> bool {
    let in_rect = (CORE_RECT[0]..=CORE_RECT[0] + CORE_RECT[2]).contains(&x)
        && (CORE_RECT[1]..=CORE_RECT[1] + CORE_RECT[3]).contains(&y);
    in_rect
        || PUFFS.iter().any(|&(cx, cy, r)| {
            let dx = x - cx;
            let dy = y - cy;
            dx * dx + dy * dy <= r * r
        })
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

fn gaussian_blur_f32(src: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    if sigma < 0.08 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let rad = (sigma * 3.0).ceil() as isize;
    let mut kernel = Vec::with_capacity((rad * 2 + 1) as usize);
    let mut sum = 0.0f32;
    for i in -rad..=rad {
        let v = (-0.5 * (i as f32 / sigma).powi(2)).exp();
        kernel.push(v);
        sum += v;
    }
    for v in &mut kernel {
        *v /= sum;
    }

    let mut tmp = vec![0.0f32; w * h];
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut acc = 0.0f32;
            for (ki, &kv) in kernel.iter().enumerate() {
                let sx = x as isize + ki as isize - rad;
                if sx >= 0 && sx < w as isize {
                    acc += src[row + sx as usize] * kv;
                }
            }
            tmp[row + x] = acc;
        }
    }

    let mut out = vec![0.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut acc = 0.0f32;
            for (ki, &kv) in kernel.iter().enumerate() {
                let sy = y as isize + ki as isize - rad;
                if sy >= 0 && sy < h as isize {
                    acc += tmp[sy as usize * w + x] * kv;
                }
            }
            out[y * w + x] = acc;
        }
    }
    out
}

fn sample_f32_bilinear(buf: &[f32], w: usize, h: usize, fx: f32, fy: f32) -> f32 {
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

    let c00 = fetch(x0, y0);
    let c10 = fetch(x0 + 1, y0);
    let c01 = fetch(x0, y0 + 1);
    let c11 = fetch(x0 + 1, y0 + 1);
    c00 * (1.0 - tx) * (1.0 - ty) + c10 * tx * (1.0 - ty) + c01 * (1.0 - tx) * ty + c11 * tx * ty
}

fn sample_pm_bilinear(buf: &[[f32; 4]], w: usize, h: usize, fx: f32, fy: f32) -> [f32; 4] {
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

/* ---------- Cached sky backdrop + cloud static layers ---------- */

fn build_sky_image(palette: &Palette) -> Option<Arc<RenderImage>> {
    const DIM: u32 = 256;
    let d = DIM as usize;
    let mut bgra = vec![0u8; d * d * 4];

    for py in 0..d {
        let v = (py as f32 + 0.5) / d as f32;
        let base_r = palette.sky_top[0] + (palette.sky_bottom[0] - palette.sky_top[0]) * v;
        let base_g = palette.sky_top[1] + (palette.sky_bottom[1] - palette.sky_top[1]) * v;
        let base_b = palette.sky_top[2] + (palette.sky_bottom[2] - palette.sky_top[2]) * v;
        let row_off = py * d * 4;

        for px_i in 0..d {
            let u = (px_i as f32 + 0.5) / d as f32;
            // radial-gradient(60% 55% at 62% 42%, sky_light 0%, transparent 70%)
            let rx = (u - 0.62) / 0.60;
            let ry = (v - 0.42) / 0.55;
            let dist = rx.hypot(ry);
            let light_t = (1.0 - dist / 0.70).clamp(0.0, 1.0);
            let la = palette.sky_light[3] * light_t;
            let inv = 1.0 - la;
            let r = base_r * inv + palette.sky_light[0] * la;
            let g = base_g * inv + palette.sky_light[1] * la;
            let b = base_b * inv + palette.sky_light[2] * la;

            let idx = row_off + px_i * 4;
            bgra[idx] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
            bgra[idx + 1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
            bgra[idx + 2] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
            bgra[idx + 3] = 255;
        }
    }

    let img = RgbaImage::from_raw(DIM, DIM, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}

const EYE_PAD_VB: f32 = 10.0;
const EYE_BOX_W_VB: f32 = EYE_W + EYE_PAD_VB * 2.0;
const EYE_BOX_H_VB: f32 = EYE_H + EYE_PAD_VB * 2.0;

struct EyeSprite {
    w: usize,
    h: usize,
    scale: f32,
    pm: Vec<[f32; 4]>,
}

fn build_eye_sprite(palette: &Palette, scale: f32) -> EyeSprite {
    let w = (EYE_BOX_W_VB * scale).round() as usize;
    let h = (EYE_BOX_H_VB * scale).round() as usize;
    let n = w * h;

    // 5a: soft drop around hole: rect(-1.5, -1, w+3, h+3, rx=10.5), blur stdDev=1.6
    let drop_rect = [-1.5, -1.0, EYE_W + 3.0, EYE_H + 3.0];
    let pill_rect = [0.0, 0.0, EYE_W, EYE_H];
    let shade_rect = [0.0, 2.5, EYE_W, EYE_H];

    let mut drop_raw = vec![0.0f32; n];
    let mut shade_raw = vec![0.0f32; n];
    let mut pill_cov = vec![0.0f32; n];

    for py in 0..h {
        let ly = (py as f32 + 0.5) / scale - EYE_PAD_VB;
        let row = py * w;
        for px_i in 0..w {
            let lx = (px_i as f32 + 0.5) / scale - EYE_PAD_VB;
            let idx = row + px_i;

            let dd = rounded_rect_sdf(lx, ly, drop_rect, 10.5);
            drop_raw[idx] = (0.5 - dd * scale).clamp(0.0, 1.0);

            let pd = rounded_rect_sdf(lx, ly, pill_rect, EYE_RX);
            pill_cov[idx] = (0.5 - pd * scale).clamp(0.0, 1.0);

            // Clipped inner top shade: shifted down y+2.5, strokeWidth=5 -> half width 2.5
            let sd = rounded_rect_sdf(lx, ly, shade_rect, EYE_RX).abs() - 2.5;
            shade_raw[idx] = (0.5 - sd * scale).clamp(0.0, 1.0);
        }
    }

    let drop_blur = gaussian_blur_f32(&drop_raw, w, h, 1.6 * scale);
    let shade_blur = gaussian_blur_f32(&shade_raw, w, h, 1.6 * scale);

    let drop_rgb = [
        palette.eye_drop[0],
        palette.eye_drop[1],
        palette.eye_drop[2],
    ];
    let shade_rgb = [
        palette.eye_shade[0],
        palette.eye_shade[1],
        palette.eye_shade[2],
    ];

    let mut pm = vec![[0.0f32; 4]; n];
    for py in 0..h {
        let ly = (py as f32 + 0.5) / scale - EYE_PAD_VB;
        let gt = (ly / EYE_H).clamp(0.0, 1.0);
        let hole_rgb = [
            palette.hole_1[0] + (palette.hole_2[0] - palette.hole_1[0]) * gt,
            palette.hole_1[1] + (palette.hole_2[1] - palette.hole_1[1]) * gt,
            palette.hole_1[2] + (palette.hole_2[2] - palette.hole_1[2]) * gt,
        ];
        let row = py * w;
        for px_i in 0..w {
            let idx = row + px_i;
            let dst = &mut pm[idx];

            // 5a: soft outer drop
            over_pm(dst, drop_rgb, drop_blur[idx] * palette.eye_drop[3]);

            // 5b: sky-colored hole fill
            let pc = pill_cov[idx];
            if pc > 0.0 {
                over_pm(dst, hole_rgb, pc);
                // 5c: clipped inner top shade
                let sc = shade_blur[idx] * pc * palette.eye_shade[3];
                over_pm(dst, shade_rgb, sc);
            }
        }
    }

    EyeSprite { w, h, scale, pm }
}

struct CachedCloudBase {
    dim: usize,
    scale: f32,
    shape: Vec<f32>,
    body_pm: Vec<[f32; 4]>,
    shine_alpha: Vec<f32>,
    shadow_alpha: Vec<f32>,
    eye: EyeSprite,
}

fn build_cloud_base(dim: u32, palette: &Palette) -> CachedCloudBase {
    let d = dim as usize;
    let n = d * d;
    let scale = d as f32 / VIEW_SIZE;

    // 1. 4x4 supersampled raw puffs+core and inner-tint transformed puffs+core
    let mut raw = vec![0.0f32; n];
    let mut tint_raw = vec![0.0f32; n];
    let mut shine_raw = vec![0.0f32; n];
    let mut shadow_raw = vec![0.0f32; n];

    for py in 0..d {
        let row = py * d;
        for px_i in 0..d {
            let mut hits = 0u32;
            let mut tint_hits = 0u32;
            for sy in 0..4 {
                let vy = (py as f32 + (sy as f32 + 0.5) * 0.25) / scale;
                let ty = (vy - 18.0 - 120.0) / 0.78 + 120.0;
                for sx in 0..4 {
                    let vx = (px_i as f32 + (sx as f32 + 0.5) * 0.25) / scale;
                    if inside_puffs(vx, vy) {
                        hits += 1;
                    }
                    let tx = (vx + 6.0 - 120.0) / 0.84 + 120.0;
                    if inside_puffs(tx, ty) {
                        tint_hits += 1;
                    }
                }
            }
            let idx = row + px_i;
            raw[idx] = hits as f32 / 16.0;
            tint_raw[idx] = tint_hits as f32 / 16.0;

            let vx = (px_i as f32 + 0.5) / scale;
            let vy = (py as f32 + 0.5) / scale;
            // Top specular shine ellipse: cx=108, cy=78, rx=34, ry=14
            let sd = ((vx - 108.0) / 34.0).hypot((vy - 78.0) / 14.0);
            if sd <= 1.05 {
                shine_raw[idx] = ((1.0 - sd) * 14.0 * scale + 0.5).clamp(0.0, 1.0);
            }
            // Ground shadow ellipse: cx=120, cy=210, rx=54, ry=7
            let gd = ((vx - 120.0) / 54.0).hypot((vy - 210.0) / 7.0);
            if gd <= 1.15 {
                shadow_raw[idx] = ((1.0 - gd) * 7.0 * scale + 0.5).clamp(0.0, 1.0);
            }
        }
    }

    // 2. Goo threshold: blur stdDev=3.5 -> alpha' = clamp(28 * alpha - 12, 0, 1)
    let goo_blur = gaussian_blur_f32(&raw, d, d, 3.5 * scale);
    let shape: Vec<f32> = goo_blur
        .into_iter()
        .map(|a| (28.0 * a - 12.0).clamp(0.0, 1.0))
        .collect();

    // 3. Halo (stdDev=9), Edge (stdDev=1.6), Inner tint (stdDev=12), Shine (stdDev=5), Shadow (stdDev=5)
    let halo_a = gaussian_blur_f32(&shape, d, d, 9.0 * scale);
    let edge_a = gaussian_blur_f32(&shape, d, d, 1.6 * scale);
    let tint_a = gaussian_blur_f32(&tint_raw, d, d, 12.0 * scale);
    let shine_alpha = gaussian_blur_f32(&shine_raw, d, d, 5.0 * scale);
    let shadow_alpha = gaussian_blur_f32(&shadow_raw, d, d, 5.0 * scale);

    let halo_rgb = [palette.halo[0], palette.halo[1], palette.halo[2]];
    let edge_rgb = [palette.edge[0], palette.edge[1], palette.edge[2]];
    let tint_rgb = [palette.tint[0], palette.tint[1], palette.tint[2]];
    let frost_rgb = [palette.frost[0], palette.frost[1], palette.frost[2]];

    let mut body_pm = vec![[0.0f32; 4]; n];
    for py in 0..d {
        let vy = (py as f32 + 0.5) / scale;
        let gt = ((vy - 50.0) / (192.0 - 50.0)).clamp(0.0, 1.0);
        let grad_rgb = [
            1.0 + (frost_rgb[0] - 1.0) * gt,
            1.0 + (frost_rgb[1] - 1.0) * gt,
            1.0 + (frost_rgb[2] - 1.0) * gt,
        ];
        let grad_a = 1.0 - 0.03 * gt;
        let row = py * d;

        for px_i in 0..d {
            let idx = row + px_i;
            let dst = &mut body_pm[idx];
            // Layer 2: Halo
            over_pm(dst, halo_rgb, halo_a[idx] * palette.halo[3]);
            // Layer 3: Edge
            over_pm(dst, edge_rgb, edge_a[idx] * palette.edge[3]);
            // Layer 4a + 4b: Masked interior gradient + soft inner tint
            let sa = shape[idx];
            if sa > 1e-4 {
                over_pm(dst, grad_rgb, grad_a * sa);
                over_pm(dst, tint_rgb, tint_a[idx] * palette.tint[3] * sa);
            }
        }
    }

    let eye = build_eye_sprite(palette, scale);
    CachedCloudBase {
        dim: d,
        scale,
        shape,
        body_pm,
        shine_alpha,
        shadow_alpha,
        eye,
    }
}

#[derive(Clone, Copy, Debug)]
struct CloudPose {
    float_y: f32,
    look: (f32, f32),
    blink: (f32, f32),
    squish: f32,
}

fn compose_cloud_frame(
    base: &CachedCloudBase,
    palette: &Palette,
    pose: CloudPose,
) -> Option<Arc<RenderImage>> {
    let d = base.dim;
    let s = base.scale;
    let (shadow_sx, shadow_op) = float_shadow(pose.float_y);
    let shadow_rgb = [palette.shadow[0], palette.shadow[1], palette.shadow[2]];
    let shadow_a_scale = shadow_op * palette.shadow[3];

    let body_tx = pose.look.0 * 4.0;
    let body_ty = pose.float_y + pose.look.1 * 2.0;
    let body_rot_rad = (pose.look.0 * 2.5).to_radians();
    let (sin_r, cos_r) = body_rot_rad.sin_cos();
    let body_sx = (1.0 - pose.look.0.abs() * 0.025) * (1.0 + pose.squish * 0.07);
    let body_sy = 1.0 - pose.squish * 0.06;

    let is_body_identity = body_tx.abs() < 1e-4
        && body_ty.abs() < 1e-4
        && body_rot_rad.abs() < 1e-4
        && (body_sx - 1.0).abs() < 1e-4
        && (body_sy - 1.0).abs() < 1e-4;

    let eye_dx = pose.look.0 * 12.0;
    let eye_dy = pose.look.1 * 7.0;
    let shine_dx = -pose.look.0 * 7.0;
    let shine_dy = -pose.look.1 * 3.0;

    let mut bgra = vec![0u8; d * d * 4];

    for py in 0..d {
        let vy = (py as f32 + 0.5) / s;
        let row_off = py * d * 4;

        for px_i in 0..d {
            let vx = (px_i as f32 + 0.5) / s;
            let mut acc = [0.0f32; 4];

            // 1. Ground shadow ellipse (scaled horizontally by shadow_sx around x=120)
            if vy >= 182.0 {
                let sh_x = 120.0 + (vx - 120.0) / shadow_sx;
                let sh_a = sample_f32_bilinear(&base.shadow_alpha, d, d, sh_x * s, vy * s);
                if sh_a > 1e-4 {
                    over_pm(&mut acc, shadow_rgb, sh_a * shadow_a_scale);
                }
            }

            // 2. Inverse-transform into body-local coordinates (bx, by)
            let (bx, by) = if is_body_identity {
                (vx, vy)
            } else {
                let ux = vx - 120.0 - body_tx;
                let uy = vy - 120.0 - body_ty;
                let rx = ux * cos_r + uy * sin_r;
                let ry = -ux * sin_r + uy * cos_r;
                (120.0 + rx / body_sx, 120.0 + ry / body_sy)
            };

            // 3. Body + halo + edge + inner tint + top specular shine
            let (body_px, shape_a) = if is_body_identity {
                let idx = py * d + px_i;
                (base.body_pm[idx], base.shape[idx])
            } else {
                (
                    sample_pm_bilinear(&base.body_pm, d, d, bx * s, by * s),
                    sample_f32_bilinear(&base.shape, d, d, bx * s, by * s),
                )
            };
            over_pm_premul(&mut acc, body_px);

            if shape_a > 1e-4 {
                let shine_a = if is_body_identity && shine_dx.abs() < 1e-4 && shine_dy.abs() < 1e-4
                {
                    base.shine_alpha[py * d + px_i]
                } else {
                    sample_f32_bilinear(
                        &base.shine_alpha,
                        d,
                        d,
                        (bx - shine_dx) * s,
                        (by - shine_dy) * s,
                    )
                };
                if shine_a > 1e-4 {
                    over_pm(&mut acc, [1.0, 1.0, 1.0], shine_a * 0.75 * shape_a);
                }
            }

            // 4. Cut-out sky eyes (left & right) in body-local space
            let eyes = [
                (EYE_LEFT_X + eye_dx, EYE_Y + eye_dy, pose.blink.0.max(0.08)),
                (EYE_RIGHT_X + eye_dx, EYE_Y + eye_dy, pose.blink.1.max(0.08)),
            ];
            for (ex0, ey0, blink_y) in eyes {
                let lx = bx - ex0;
                let ly = 15.5 + (by - ey0 - 15.5) / blink_y;
                if (-EYE_PAD_VB..=EYE_W + EYE_PAD_VB).contains(&lx)
                    && (-EYE_PAD_VB..=EYE_H + EYE_PAD_VB).contains(&ly)
                {
                    let efx = (lx + EYE_PAD_VB) * base.eye.scale;
                    let efy = (ly + EYE_PAD_VB) * base.eye.scale;
                    let ep = sample_pm_bilinear(&base.eye.pm, base.eye.w, base.eye.h, efx, efy);
                    over_pm_premul(&mut acc, ep);
                }
            }

            if acc[3] > 1e-4 {
                let inv = 1.0 / acc[3];
                let idx = row_off + px_i * 4;
                bgra[idx] = ((acc[2] * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
                bgra[idx + 1] = ((acc[1] * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
                bgra[idx + 2] = ((acc[0] * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
                bgra[idx + 3] = (acc[3] * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    let img = RgbaImage::from_raw(d as u32, d as u32, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}

/* ---------- Autonomous blink & live state ---------- */

fn autonomous_blink(t_secs: f32) -> (f32, f32) {
    let bt = t_secs.rem_euclid(5.2) / 5.2;
    let b = if (0.88..0.905).contains(&bt) {
        let u = (bt - 0.88) / 0.025;
        1.0 - 0.9 * u
    } else if (0.905..=0.93).contains(&bt) {
        let u = (bt - 0.905) / 0.025;
        0.1 + 0.9 * u
    } else {
        1.0
    };
    (b, b)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct BaseKey {
    color: FrostCloudColor,
    background: bool,
    dark: bool,
    dim: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct SkyKey {
    color: FrostCloudColor,
    dark: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FrameKey {
    base: BaseKey,
    float_q: i16,
    look_q: (i16, i16),
    blink_q: (u16, u16),
    squish_q: i16,
}

struct CloudState {
    started: Instant,
    last_tick: Instant,
    look: (f32, f32),
    target_look: (f32, f32),
    pointer_inside: bool,
    click_elapsed: Option<f32>,
    root_bounds: Cell<Bounds<Pixels>>,
    bases: HashMap<BaseKey, CachedCloudBase>,
    skies: HashMap<SkyKey, Arc<RenderImage>>,
    last_frame: Option<(FrameKey, Arc<RenderImage>)>,
}

/// Interactive frosted cloud illustration matching riff-uiux `FrostCloud`.
#[derive(IntoElement)]
pub struct FrostCloud {
    id: ElementId,
    color: FrostCloudColor,
    background: bool,
    follow_pointer: bool,
    label: SharedString,
    pin: Option<FrostCloudPin>,
}

impl FrostCloud {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            color: FrostCloudColor::default(),
            background: true,
            follow_pointer: true,
            label: DEFAULT_LABEL.into(),
            pin: None,
        }
    }

    pub fn color(mut self, color: FrostCloudColor) -> Self {
        self.color = color;
        self
    }

    pub fn blue(self) -> Self {
        self.color(FrostCloudColor::Blue)
    }

    pub fn orange(self) -> Self {
        self.color(FrostCloudColor::Orange)
    }

    pub fn background(mut self, background: bool) -> Self {
        self.background = background;
        self
    }

    pub fn follow_pointer(mut self, follow: bool) -> Self {
        self.follow_pointer = follow;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: FrostCloudPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for FrostCloud {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let dark = theme.mode.is_dark();
        let palette = Palette::resolve(self.color, self.background, &theme);
        let reduce_motion = cx.reduce_motion();
        let pin = self.pin;
        let frozen = pin.and_then(|p| p.freeze);
        let follow_pointer = self.follow_pointer;

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                let now = Instant::now();
                CloudState {
                    started: now,
                    last_tick: now,
                    look: (0.0, 0.0),
                    target_look: (0.0, 0.0),
                    pointer_inside: false,
                    click_elapsed: None,
                    root_bounds: Cell::new(Bounds::default()),
                    bases: HashMap::new(),
                    skies: HashMap::new(),
                    last_frame: None,
                }
            });

        let (disp_w, pose, animating) = state.update(cx, |s, _| {
            let now = Instant::now();
            let dt = now
                .saturating_duration_since(s.last_tick)
                .as_secs_f32()
                .min(0.05);
            s.last_tick = now;

            let t_secs = if let Some(at) = frozen {
                at.as_secs_f32()
            } else if reduce_motion {
                0.0
            } else {
                s.started.elapsed().as_secs_f32()
            };

            let float_y = float_offset(t_secs);

            let (look, blink, squish) = if let Some(p) = pin {
                (
                    p.look.unwrap_or((0.0, 0.0)),
                    p.blink.unwrap_or((1.0, 1.0)),
                    0.0,
                )
            } else if reduce_motion {
                ((0.0, 0.0), (1.0, 1.0), 0.0)
            } else {
                let goal = if follow_pointer && s.pointer_inside {
                    s.target_look
                } else {
                    // Subtle autonomous idle glance
                    let gx = (t_secs * 0.45).sin() * 0.25;
                    let gy = (t_secs * 0.31).cos() * 0.14;
                    (gx, gy)
                };
                let ease_k = 1.0 - (-dt * 7.5).exp();
                s.look.0 += (goal.0 - s.look.0) * ease_k;
                s.look.1 += (goal.1 - s.look.1) * ease_k;

                let mut blink = autonomous_blink(t_secs);
                let mut squish = 0.0f32;
                if let Some(ce) = s.click_elapsed.as_mut() {
                    *ce += dt;
                    if *ce < 0.55 {
                        squish = (*ce * 22.0).sin() * (-*ce * 7.0).exp();
                    }
                    if *ce < 0.24 {
                        let w = if *ce < 0.12 {
                            1.0 - 0.9 * (*ce / 0.12)
                        } else {
                            0.1 + 0.9 * ((*ce - 0.12) / 0.12)
                        };
                        blink.1 = blink.1.min(w);
                    }
                    if *ce >= 0.55 {
                        s.click_elapsed = None;
                    }
                }
                (s.look, blink, squish)
            };

            let w = s.root_bounds.get().size.width.as_f32();
            (
                w,
                CloudPose {
                    float_y,
                    look,
                    blink,
                    squish,
                },
                frozen.is_none() && !reduce_motion,
            )
        });

        if animating {
            let st_raf = state.clone();
            window.on_next_frame(move |_, cx| {
                st_raf.update(cx, |_, cx| cx.notify());
            });
        }

        let disp_w = if disp_w > 1.0 { disp_w } else { VIEW_SIZE };
        let svg_px = disp_w.min(MAX_SVG_PX);
        let scale = window.scale_factor().clamp(1.0, 2.0);
        let rast_dim = ((svg_px * scale).round() as u32).clamp(240, 480);

        let base_key = BaseKey {
            color: self.color,
            background: self.background,
            dark,
            dim: rast_dim,
        };
        let frame_key = FrameKey {
            base: base_key,
            float_q: (pose.float_y * 20.0).round() as i16,
            look_q: (
                (pose.look.0 * 100.0).round() as i16,
                (pose.look.1 * 100.0).round() as i16,
            ),
            blink_q: (
                (pose.blink.0 * 100.0).round() as u16,
                (pose.blink.1 * 100.0).round() as u16,
            ),
            squish_q: (pose.squish * 100.0).round() as i16,
        };

        let (sky_img, cloud_img) = state.update(cx, |s, _| {
            let sky = if self.background {
                let sk = SkyKey {
                    color: self.color,
                    dark,
                };
                s.skies.get(&sk).cloned().or_else(|| {
                    let built = build_sky_image(&palette)?;
                    s.skies.insert(sk, built.clone());
                    Some(built)
                })
            } else {
                None
            };

            if let Some((k, ref im)) = s.last_frame
                && k == frame_key
            {
                return (sky, Some(im.clone()));
            }
            let base = s
                .bases
                .entry(base_key)
                .or_insert_with(|| build_cloud_base(rast_dim, &palette));
            let built = compose_cloud_frame(base, &palette, pose);
            if let Some(ref im) = built {
                s.last_frame = Some((frame_key, im.clone()));
            }
            (sky, built)
        });

        let st_bounds = state.clone();
        let st_move = state.clone();
        let st_hover = state.clone();
        let st_click = state.clone();

        let mut root = div()
            .id(self.id)
            .role(Role::Image)
            .aria_label(self.label)
            .test_support()
            .relative()
            .w_full()
            .h(px(disp_w))
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .cursor(CursorStyle::PointingHand)
            .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| {
                if !follow_pointer {
                    return;
                }
                st_move.update(cx, |s, cx| {
                    let b = s.root_bounds.get();
                    if b.size.width <= px(1.) || b.size.height <= px(1.) {
                        return;
                    }
                    let hw = b.size.width.as_f32() * 0.5;
                    let hh = b.size.height.as_f32() * 0.5;
                    let nx =
                        ((ev.position.x.as_f32() - b.origin.x.as_f32() - hw) / hw).clamp(-1.0, 1.0);
                    let ny =
                        ((ev.position.y.as_f32() - b.origin.y.as_f32() - hh) / hh).clamp(-1.0, 1.0);
                    s.pointer_inside = true;
                    s.target_look = (nx, ny);
                    cx.notify();
                });
            })
            .on_hover(move |hovered, _, cx| {
                if !hovered {
                    st_hover.update(cx, |s, cx| {
                        if s.pointer_inside {
                            s.pointer_inside = false;
                            s.target_look = (0.0, 0.0);
                            cx.notify();
                        }
                    });
                }
            })
            .on_click(move |_: &ClickEvent, _, cx| {
                st_click.update(cx, |s, cx| {
                    s.click_elapsed = Some(0.0);
                    cx.notify();
                });
            })
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, _, cx| {
                        let s = st_bounds.read(cx);
                        if s.root_bounds.get() != bounds {
                            s.root_bounds.set(bounds);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            );

        if let Some(sky) = sky_img {
            root = root.child(
                img(sky)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Fill),
            );
        }

        if let Some(cloud) = cloud_img {
            root = root.child(
                img(cloud)
                    .relative()
                    .flex_none()
                    .w(px(svg_px))
                    .h(px(svg_px))
                    .object_fit(ObjectFit::Contain),
            );
        }

        root
    }
}
