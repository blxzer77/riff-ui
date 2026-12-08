//! Exact geometry, light/dark palette, cubic-bezier easing, 3D bottom-hinge
//! perspective homography, and 2× HiDPI software frosted-glass compositor for
//! riff-uiux's `.ui-fd` (`GlassFolder`).

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::RenderImage;
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Command, Fill, Mask, Origin, Style, Transform};

pub(crate) const DEFAULT_WIDTH: f32 = 360.0;
pub(crate) const ASPECT_H_OVER_W: f32 = 2.0 / 3.0;
pub(crate) const ICON_WIDTH_RATIO: f32 = 0.40;
pub(crate) const VIEW_W: f32 = 600.0;
pub(crate) const VIEW_H: f32 = 500.0;

pub(crate) const ICON_DURATION: Duration = Duration::from_millis(600);
pub(crate) const DOC_DURATION: Duration = Duration::from_millis(550);
pub(crate) const HOVER_ICON_SCALE: f32 = 1.03;

// 1cqw = 1% of .ui-fd-icon width = 6.0 SVG units.
const CQW: f32 = VIEW_W * 0.01;
const PERSPECTIVE_SVG: f32 = 220.0 * CQW; // 1320.0
const PERSP_OX: f32 = VIEW_W * 0.50; // 300.0
const PERSP_OY: f32 = VIEW_H * 0.60; // 300.0
const HOVER_TZ_SVG: f32 = 2.33 * CQW; // 13.98
const HOVER_ROT_X_DEG: f32 = -9.0;
const FROST_BLUR_SVG: f32 = 3.3 * CQW; // 19.8

const DOC_W: f32 = 280.0;
const DOC_H: f32 = 350.0;
const DOC_RX: f32 = 19.4;
const DOC_LINE_WIDTHS: [f32; 7] = [78.0, 180.0, 140.0, 175.0, 126.0, 168.0, 110.0];

pub(crate) const BACK_PATH: &str = "M38 0H176Q196 0 204 14L218 30Q224 38 246 38H562Q600 38 600 76V462Q600 500 562 500H38Q0 500 0 462V38Q0 0 38 0Z";

#[derive(Clone, Copy, Debug)]
struct Palette {
    back_rgb: [f32; 3],
    back_shadow_rgb: [f32; 3],
    back_shadows: [(f32, f32, f32); 3],
    paper_top: [f32; 3],
    paper_bot: [f32; 3],
    paper_stroke: [f32; 4],
    line_fill: [f32; 4],
    doc_shadow_rgb: [f32; 3],
    doc_shadow_alpha: f32,
    front_top: [f32; 4],
    front_bot: [f32; 4],
    shade_rgb: [f32; 3],
    shade_start: f32,
    shade_alpha: f32,
    rim_alpha: f32,
    top_hi_alpha: f32,
}

fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            back_rgb: [0x3d as f32 / 255., 0x8f as f32 / 255., 0xc6 as f32 / 255.],
            back_shadow_rgb: [0.0, 0.0, 0.0],
            back_shadows: [
                (4.0 * CQW, 2.3 * CQW, 0.45),
                (1.3 * CQW, 1.0 * CQW, 0.30),
                (0.0, 0.0, 0.0),
            ],
            paper_top: [0x34 as f32 / 255., 0x36 as f32 / 255., 0x3c as f32 / 255.],
            paper_bot: [0x26 as f32 / 255., 0x29 as f32 / 255., 0x2f as f32 / 255.],
            paper_stroke: [1.0, 1.0, 1.0, 0.10],
            line_fill: [1.0, 1.0, 1.0, 0.16],
            doc_shadow_rgb: [0.0, 0.0, 0.0],
            doc_shadow_alpha: 0.45,
            front_top: [100. / 255., 190. / 255., 235. / 255., 0.42],
            front_bot: [45. / 255., 130. / 255., 190. / 255., 0.50],
            shade_rgb: [0.0, 20. / 255., 40. / 255.],
            shade_start: 0.70,
            shade_alpha: 0.40,
            rim_alpha: 0.14,
            top_hi_alpha: 0.30,
        }
    } else {
        Palette {
            back_rgb: [0x5b as f32 / 255., 0xb7 as f32 / 255., 0xea as f32 / 255.],
            back_shadow_rgb: [60. / 255., 130. / 255., 180. / 255.],
            back_shadows: [
                (4.0 * CQW, 2.3 * CQW, 0.28),
                (1.3 * CQW, 1.0 * CQW, 0.16),
                (0.3 * CQW, 0.35 * CQW, 0.10),
            ],
            paper_top: [1.0, 1.0, 1.0],
            paper_bot: [0xea as f32 / 255., 0xf2 as f32 / 255., 0xf8 as f32 / 255.],
            paper_stroke: [0.0, 0.0, 0.0, 0.12],
            line_fill: [0.0, 0.0, 0.0, 0.12],
            doc_shadow_rgb: [0.0, 30. / 255., 60. / 255.],
            doc_shadow_alpha: 0.18,
            front_top: [132. / 255., 214. / 255., 248. / 255., 0.45],
            front_bot: [69. / 255., 170. / 255., 220. / 255., 0.45],
            shade_rgb: [0.0, 40. / 255., 75. / 255.],
            shade_start: 0.74,
            shade_alpha: 0.28,
            rim_alpha: 0.30,
            top_hi_alpha: 0.55,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DocPose {
    pub tx: f32,
    pub ty: f32,
    pub rot_deg: f32,
}

/// Evaluates the 3 document sheet transforms (`left`, `right`, `middle`) in
/// draw order at normalized hover progress `t in 0..=1`.
pub(crate) fn doc_poses(t: f32) -> [DocPose; 3] {
    let t = t.clamp(0.0, 1.0);
    let lerp = |a: f32, b: f32| a + (b - a) * t;
    [
        DocPose {
            tx: lerp(40.0, 32.0),
            ty: lerp(80.0, 70.0),
            rot_deg: lerp(6.0, 9.0),
        },
        DocPose {
            tx: lerp(280.0, 286.0),
            ty: lerp(80.0, 76.0),
            rot_deg: lerp(6.0, 5.0),
        },
        DocPose {
            tx: lerp(160.0, 166.0),
            ty: lerp(66.0, 52.0),
            rot_deg: lerp(-4.0, -7.0),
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
        if d.abs() > 1e-6 {
            let next = t - err / d;
            t = if next > lo && next < hi {
                next
            } else {
                0.5 * (lo + hi)
            };
        } else {
            t = 0.5 * (lo + hi);
        }
    }
    sample_y(t).clamp(0.0, 1.0)
}

pub(crate) struct RenderParams {
    pub rw: u32,
    pub rh: u32,
    pub t_icon: f32,
    pub t_doc: f32,
    pub dark: bool,
}

fn premul_over(dst: &mut [f32; 4], src: [f32; 4]) {
    let inv = 1.0 - src[3];
    dst[0] = src[0] + dst[0] * inv;
    dst[1] = src[1] + dst[1] * inv;
    dst[2] = src[2] + dst[2] * inv;
    dst[3] = src[3] + dst[3] * inv;
}

fn rounded_rect_sdf(px: f32, py: f32, w: f32, h: f32, r_top: f32, r_bot: f32) -> f32 {
    let cx = w * 0.5;
    let cy = h * 0.5;
    let x = px - cx;
    let y = py - cy;
    let r = if y < 0.0 { r_top } else { r_bot };
    let qx = x.abs() - (cx - r);
    let qy = y.abs() - (cy - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

fn box_blur_alpha(src: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    if radius == 0 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let mut tmp = vec![0.0f32; w * h];
    let mut dst = vec![0.0f32; w * h];
    let inv = 1.0 / (2 * radius + 1) as f32;
    for y in 0..h {
        let row = y * w;
        let mut sum = src[row] * (radius + 1) as f32;
        for dx in 1..=radius {
            sum += src[row + dx.min(w - 1)];
        }
        tmp[row] = sum * inv;
        for x in 1..w {
            let add = src[row + (x + radius).min(w - 1)];
            let sub = src[row + x.saturating_sub(radius + 1)];
            sum += add - sub;
            tmp[row + x] = sum * inv;
        }
    }
    for x in 0..w {
        let mut sum = tmp[x] * (radius + 1) as f32;
        for dy in 1..=radius {
            sum += tmp[dy.min(h - 1) * w + x];
        }
        dst[x] = sum * inv;
        for y in 1..h {
            let add = tmp[(y + radius).min(h - 1) * w + x];
            let sub = tmp[y.saturating_sub(radius + 1) * w + x];
            sum += add - sub;
            dst[y * w + x] = sum * inv;
        }
    }
    dst
}

fn gaussian_blur_alpha(src: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    if sigma < 0.4 {
        return src.to_vec();
    }
    let r = (((12.0 * sigma * sigma / 3.0 + 1.0).sqrt() - 1.0) * 0.5).round() as usize;
    let r = r.max(1);
    let p1 = box_blur_alpha(src, w, h, r);
    let p2 = box_blur_alpha(&p1, w, h, r);
    box_blur_alpha(&p2, w, h, r)
}

fn gaussian_blur_rgba(src: &[[f32; 4]], w: usize, h: usize, sigma: f32) -> Vec<[f32; 4]> {
    if sigma < 0.4 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let r = (((12.0 * sigma * sigma / 3.0 + 1.0).sqrt() - 1.0) * 0.5)
        .round()
        .max(1.0) as usize;
    let mut cur = src.to_vec();
    let mut tmp = vec![[0.0f32; 4]; w * h];
    let inv = 1.0 / (2 * r + 1) as f32;

    for _ in 0..3 {
        for y in 0..h {
            let row = y * w;
            let mut sum = [0.0f32; 4];
            for c in 0..4 {
                sum[c] = cur[row][c] * (r + 1) as f32;
            }
            for dx in 1..=r {
                let p = cur[row + dx.min(w - 1)];
                for c in 0..4 {
                    sum[c] += p[c];
                }
            }
            for c in 0..4 {
                tmp[row][c] = sum[c] * inv;
            }
            for x in 1..w {
                let add = cur[row + (x + r).min(w - 1)];
                let sub = cur[row + x.saturating_sub(r + 1)];
                for c in 0..4 {
                    sum[c] += add[c] - sub[c];
                    tmp[row + x][c] = sum[c] * inv;
                }
            }
        }
        for x in 0..w {
            let mut sum = [0.0f32; 4];
            for c in 0..4 {
                sum[c] = tmp[x][c] * (r + 1) as f32;
            }
            for dy in 1..=r {
                let p = tmp[dy.min(h - 1) * w + x];
                for c in 0..4 {
                    sum[c] += p[c];
                }
            }
            for c in 0..4 {
                cur[x][c] = sum[c] * inv;
            }
            for y in 1..h {
                let add = tmp[(y + r).min(h - 1) * w + x];
                let sub = tmp[y.saturating_sub(r + 1) * w + x];
                for c in 0..4 {
                    sum[c] += add[c] - sub[c];
                    cur[y * w + x][c] = sum[c] * inv;
                }
            }
        }
    }
    cur
}

fn rasterize_back_mask(w: usize, h: usize, ox: f32, oy: f32, scale: f32) -> Vec<f32> {
    let cmds: Vec<Command> = crate::paint::parse_svg_path(BACK_PATH);
    let mut mask = Mask::new(&cmds);
    mask.style(Style::Fill(Fill::NonZero))
        .origin(Origin::TopLeft)
        .size(w as u32, h as u32)
        .transform(Some(Transform::scale(scale, scale).then_translate(ox, oy)));
    let mut bytes = vec![0u8; w * h];
    let _ = mask.render_into(&mut bytes, None);
    bytes.into_iter().map(|b| b as f32 / 255.0).collect()
}

pub(crate) fn render_glass_folder_image(params: RenderParams) -> Arc<RenderImage> {
    let w = params.rw.max(4) as usize;
    let h = params.rh.max(4) as usize;
    let pal = palette(params.dark);

    let icon_scale = 1.0 + (HOVER_ICON_SCALE - 1.0) * params.t_icon;
    let icon_w = w as f32 * ICON_WIDTH_RATIO * icon_scale;
    let scale = icon_w / VIEW_W;
    let icon_h = VIEW_H * scale;
    let ox = w as f32 * 0.5 - icon_w * 0.5;
    let oy = h as f32 * 0.5 - icon_h * 0.48;

    let mut canvas = vec![[0.0f32; 4]; w * h];

    // 1. Back folder mask + triple drop shadows + fill + inner top bevel highlight.
    let back_mask = rasterize_back_mask(w, h, ox, oy, scale);

    for (dy_svg, sigma_svg, alpha) in pal.back_shadows {
        if alpha <= 0.0 {
            continue;
        }
        let blurred = gaussian_blur_alpha(&back_mask, w, h, sigma_svg * scale);
        let dy_px = (dy_svg * scale).round() as isize;
        for y in 0..h {
            let sy = y as isize - dy_px;
            if sy < 0 || sy >= h as isize {
                continue;
            }
            let srow = sy as usize * w;
            let drow = y * w;
            for x in 0..w {
                let a = blurred[srow + x] * alpha;
                if a > 1e-4 {
                    premul_over(
                        &mut canvas[drow + x],
                        [
                            pal.back_shadow_rgb[0] * a,
                            pal.back_shadow_rgb[1] * a,
                            pal.back_shadow_rgb[2] * a,
                            a,
                        ],
                    );
                }
            }
        }
    }

    let hl_blur = gaussian_blur_alpha(&back_mask, w, h, 4.0 * scale);
    let hl_dy = (3.0 * scale).round() as isize;
    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            let a = back_mask[idx];
            if a <= 1e-4 {
                continue;
            }
            premul_over(
                &mut canvas[idx],
                [
                    pal.back_rgb[0] * a,
                    pal.back_rgb[1] * a,
                    pal.back_rgb[2] * a,
                    a,
                ],
            );
            let sy = y as isize - hl_dy;
            let shifted = if sy >= 0 && sy < h as isize {
                hl_blur[sy as usize * w + x]
            } else {
                0.0
            };
            let diff = (hl_blur[idx] - shifted).max(0.0);
            let ha = diff * 0.65 * a;
            if ha > 1e-4 {
                premul_over(&mut canvas[idx], [ha, ha, ha, ha]);
            }
        }
    }

    // 2. Three document sheets (left, right, middle).
    let poses = doc_poses(params.t_doc);
    let doc_shadow_sigma = 2.0 * scale;
    let doc_shadow_dy = 3.0 * scale;
    for pose in poses {
        let rad = pose.rot_deg.to_radians();
        let cos_r = rad.cos();
        let sin_r = rad.sin();
        let cx_svg = pose.tx + DOC_W * 0.5;
        let cy_svg = pose.ty + DOC_H * 0.5;

        // First accumulate doc alpha mask for its drop shadow.
        let mut dmask = vec![0.0f32; w * h];
        let mut doc_rgba = vec![[0.0f32; 4]; w * h];

        let half_diag = (DOC_W * 0.5).hypot(DOC_H * 0.5) + 8.0;
        let min_x =
            ((ox + (cx_svg - half_diag) * scale).floor() as isize).clamp(0, w as isize) as usize;
        let max_x =
            ((ox + (cx_svg + half_diag) * scale).ceil() as isize).clamp(0, w as isize) as usize;
        let min_y =
            ((oy + (cy_svg - half_diag) * scale).floor() as isize).clamp(0, h as isize) as usize;
        let max_y =
            ((oy + (cy_svg + half_diag) * scale).ceil() as isize).clamp(0, h as isize) as usize;

        for y in min_y..max_y {
            let sy = (y as f32 + 0.5 - oy) / scale;
            for x in min_x..max_x {
                let sx = (x as f32 + 0.5 - ox) / scale;
                let dx = sx - cx_svg;
                let dy = sy - cy_svg;
                let lx = dx * cos_r + dy * sin_r + DOC_W * 0.5;
                let ly = -dx * sin_r + dy * cos_r + DOC_H * 0.5;

                let sdf = rounded_rect_sdf(lx - 0.6, ly - 0.6, 278.8, 348.8, DOC_RX, DOC_RX);
                let aa = (0.5 - sdf * scale).clamp(0.0, 1.0);
                if aa <= 1e-4 {
                    continue;
                }
                let idx = y * w + x;
                dmask[idx] = aa;

                let grad_t = ((ly - 0.6) / 348.8).clamp(0.0, 1.0);
                let mut r = pal.paper_top[0] + (pal.paper_bot[0] - pal.paper_top[0]) * grad_t;
                let mut g = pal.paper_top[1] + (pal.paper_bot[1] - pal.paper_top[1]) * grad_t;
                let mut b = pal.paper_top[2] + (pal.paper_bot[2] - pal.paper_top[2]) * grad_t;

                // Stroke ring (~1.2 SVG units)
                let stroke_cov = (1.0 - (sdf.abs() / 0.9)).clamp(0.0, 1.0) * pal.paper_stroke[3];
                if stroke_cov > 1e-4 {
                    r = pal.paper_stroke[0] * stroke_cov + r * (1.0 - stroke_cov);
                    g = pal.paper_stroke[1] * stroke_cov + g * (1.0 - stroke_cov);
                    b = pal.paper_stroke[2] * stroke_cov + b * (1.0 - stroke_cov);
                }

                // Placeholder text bars
                for (li, &lw) in DOC_LINE_WIDTHS.iter().enumerate() {
                    let top = 87.0 + li as f32 * 28.0;
                    if ly >= top - 2.0 && ly <= top + 11.0 && lx >= 28.0 && lx <= 32.0 + lw {
                        let lsdf = rounded_rect_sdf(lx - 30.0, ly - top, lw, 9.0, 4.5, 4.5);
                        let la = (0.5 - lsdf * scale).clamp(0.0, 1.0) * pal.line_fill[3];
                        if la > 1e-4 {
                            r = pal.line_fill[0] * la + r * (1.0 - la);
                            g = pal.line_fill[1] * la + g * (1.0 - la);
                            b = pal.line_fill[2] * la + b * (1.0 - la);
                        }
                        break;
                    }
                }

                doc_rgba[idx] = [r * aa, g * aa, b * aa, aa];
            }
        }

        let blurred = gaussian_blur_alpha(&dmask, w, h, doc_shadow_sigma);
        let dy_px = doc_shadow_dy.round() as isize;
        for y in 0..h {
            let sy = y as isize - dy_px;
            if sy < 0 || sy >= h as isize {
                continue;
            }
            let srow = sy as usize * w;
            let drow = y * w;
            for x in 0..w {
                let a = blurred[srow + x] * pal.doc_shadow_alpha;
                if a > 1e-4 {
                    premul_over(
                        &mut canvas[drow + x],
                        [
                            pal.doc_shadow_rgb[0] * a,
                            pal.doc_shadow_rgb[1] * a,
                            pal.doc_shadow_rgb[2] * a,
                            a,
                        ],
                    );
                }
            }
        }
        for y in min_y..max_y {
            let row = y * w;
            for x in min_x..max_x {
                let p = doc_rgba[row + x];
                if p[3] > 1e-4 {
                    premul_over(&mut canvas[row + x], p);
                }
            }
        }
    }

    // 3. Frosted translucent front pocket (bottom-hinged 3D tip forward on hover).
    let blurred_bg = gaussian_blur_rgba(&canvas, w, h, FROST_BLUR_SVG * scale * 0.65);

    let top_frac = 0.216 + (0.248 - 0.216) * params.t_icon;
    let pocket_top = VIEW_H * top_frac;
    let pocket_h = VIEW_H - pocket_top;
    let r_top = (6.333 + (3.0 - 6.333) * params.t_icon) * CQW;
    let r_bot = 6.333 * CQW;
    let rot_rad = (HOVER_ROT_X_DEG * params.t_icon).to_radians();
    let tz = HOVER_TZ_SVG * params.t_icon;
    let cos_x = rot_rad.cos();
    let sin_x = rot_rad.sin();

    // Inverse-map screen SVG coords (sx, sy) onto pocket plane (u in 0..VIEW_W, v in 0..pocket_h).
    // Forward transform with transform-origin (300, 500), perspective D at (PERSP_OX, PERSP_OY):
    //   y_rel = (pocket_top + v) - VIEW_H  (<= 0)
    //   y3 = VIEW_H + y_rel * cos_x
    //   z3 = tz - y_rel * sin_x
    //   k = D / (D - z3)
    //   sx = PERSP_OX + (u - PERSP_OX) * k
    //   sy = PERSP_OY + (y3 - PERSP_OY) * k
    // Solve for y_rel directly from sy:
    //   (sy - PERSP_OY) * (D - tz + y_rel * sin_x) = D * (VIEW_H - PERSP_OY + y_rel * cos_x)
    let d_persp = PERSPECTIVE_SVG;
    let rim_w = 0.67 * CQW;
    let top_hi_w = 0.35 * CQW;

    for y in 0..h {
        let sy = (y as f32 + 0.5 - oy) / scale;
        let dy_p = sy - PERSP_OY;
        let denom = d_persp * cos_x - dy_p * sin_x;
        if denom.abs() < 1e-5 {
            continue;
        }
        let y_rel = (dy_p * (d_persp - tz) - d_persp * (VIEW_H - PERSP_OY)) / denom;
        let v = y_rel + pocket_h;
        if v < -4.0 || v > pocket_h + 4.0 {
            continue;
        }
        let z3 = tz - y_rel * sin_x;
        let k = d_persp / (d_persp - z3).max(1.0);

        for x in 0..w {
            let sx = (x as f32 + 0.5 - ox) / scale;
            let u = PERSP_OX + (sx - PERSP_OX) / k;
            if u < -4.0 || u > VIEW_W + 4.0 {
                continue;
            }
            let sdf = rounded_rect_sdf(u, v, VIEW_W, pocket_h, r_top, r_bot);
            let aa = (0.5 - sdf * scale).clamp(0.0, 1.0);
            if aa <= 1e-4 {
                continue;
            }

            let idx = y * w + x;
            // Backdrop blur + subtle 1.1x saturation boost inside the frosted pocket.
            let mut bg = blurred_bg[idx];
            if bg[3] > 1e-4 {
                let inv_a = 1.0 / bg[3];
                let r = bg[0] * inv_a;
                let g = bg[1] * inv_a;
                let b = bg[2] * inv_a;
                let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                let sat = 1.1;
                bg[0] = (lum + (r - lum) * sat).clamp(0.0, 1.0) * bg[3];
                bg[1] = (lum + (g - lum) * sat).clamp(0.0, 1.0) * bg[3];
                bg[2] = (lum + (b - lum) * sat).clamp(0.0, 1.0) * bg[3];
            }

            let vt = (v / pocket_h).clamp(0.0, 1.0);
            let fr = pal.front_top[0] + (pal.front_bot[0] - pal.front_top[0]) * vt;
            let fg = pal.front_top[1] + (pal.front_bot[1] - pal.front_top[1]) * vt;
            let fb = pal.front_top[2] + (pal.front_bot[2] - pal.front_top[2]) * vt;
            let fa = pal.front_top[3] + (pal.front_bot[3] - pal.front_top[3]) * vt;

            let mut pocket = bg;
            premul_over(&mut pocket, [fr * fa, fg * fa, fb * fa, fa]);

            if vt > pal.shade_start {
                let st = (vt - pal.shade_start) / (1.0 - pal.shade_start);
                let sa = st * pal.shade_alpha;
                premul_over(
                    &mut pocket,
                    [
                        pal.shade_rgb[0] * sa,
                        pal.shade_rgb[1] * sa,
                        pal.shade_rgb[2] * sa,
                        sa,
                    ],
                );
            }

            // Inner white frosted rim + crisp top specular line.
            let dist_in = -sdf;
            if dist_in < rim_w + 1.5 {
                let rim_cov = (1.0 - (dist_in / rim_w).clamp(0.0, 1.0)) * pal.rim_alpha;
                premul_over(&mut pocket, [rim_cov, rim_cov, rim_cov, rim_cov]);
            }
            if v < top_hi_w + 1.5 && u > r_top * 0.5 && u < VIEW_W - r_top * 0.5 {
                let hi_cov = (1.0 - (v / top_hi_w).clamp(0.0, 1.0)) * pal.top_hi_alpha;
                premul_over(&mut pocket, [hi_cov, hi_cov, hi_cov, hi_cov]);
            }

            // Blend frosted pocket over unblurred canvas with anti-aliased edge `aa`.
            let orig = canvas[idx];
            canvas[idx] = [
                orig[0] * (1.0 - aa) + pocket[0] * aa,
                orig[1] * (1.0 - aa) + pocket[1] * aa,
                orig[2] * (1.0 - aa) + pocket[2] * aa,
                orig[3] * (1.0 - aa) + pocket[3] * aa,
            ];
        }
    }

    // Convert premultiplied linear-ish sRGB to GPUI BGRA8 (straight alpha).
    let mut bgra = vec![0u8; w * h * 4];
    for (i, p) in canvas.iter().enumerate() {
        let a = p[3].clamp(0.0, 1.0);
        let (r, g, b) = if a > 1e-4 {
            (
                (p[0] / a).clamp(0.0, 1.0),
                (p[1] / a).clamp(0.0, 1.0),
                (p[2] / a).clamp(0.0, 1.0),
            )
        } else {
            (0.0, 0.0, 0.0)
        };
        let o = i * 4;
        bgra[o] = (b * 255.0).round() as u8;
        bgra[o + 1] = (g * 255.0).round() as u8;
        bgra[o + 2] = (r * 255.0).round() as u8;
        bgra[o + 3] = (a * 255.0).round() as u8;
    }

    let img = RgbaImage::from_raw(w as u32, h as u32, bgra).expect("valid bgra buffer");
    let frames: SmallVec<[Frame; 1]> = smallvec::smallvec![Frame::new(img)];
    Arc::new(RenderImage::new(frames))
}
