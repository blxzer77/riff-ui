//! riff-uiux `EmptyCalendar`: stacked 3-card empty calendar illustration with
//! crisp rotated Inter typography, shimmering placeholder bars, breathing
//! pastel under-glow, colored front bottom edge, and interactive hover fan-out.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use gpui_kit::{
    App, Bounds, ElementId, FontWeight, InteractiveElement as _, IntoElement, MouseMoveEvent,
    ObjectFit, ParentElement as _, Pixels, RenderImage, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, TextRun,
    Window, canvas, div, font, img, px,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::FontRef;
use swash::scale::{Render, ScaleContext, Source, image::Image as SwashImage};
use swash::zeno::{Format, Vector};

use crate::theme::RiffTheme;
use style::{
    ASPECT_H_OVER_W, CARD_H, CARD_RX, CARD_W, CARD_X, CARD_Y, CardTransform, FRONT_HOVER,
    FRONT_REST, HOVER_SPEED, LEFT_HOVER, LEFT_REST, OUTER_SCALE, OUTER_TX, OUTER_TY, Palette,
    RIGHT_HOVER, RIGHT_REST, VIEW_H, VIEW_W, breathe_state, lerp_rgba, sample_blob_gradient,
    sample_bottom_edge_gradient, shimmer_factor,
};

pub const DEFAULT_LABEL: &str =
    "Stacked calendar cards marked empty, with a disabled join meeting button";

/// Which of the three stacked cards is targeted by hover.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CalendarCardSlot {
    Left,
    Right,
    Front,
}

/// Deterministic pin state for stories and tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EmptyCalendarPin {
    pub freeze: Option<Duration>,
    pub hover_left: bool,
    pub hover_right: bool,
    pub hover_front: bool,
}

/* ---------- Geometry & compositing primitives ---------- */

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

#[inline]
fn stroke_cov(dist: f32, stroke_w: f32, ppu: f32) -> f32 {
    let half_px = 0.5 * stroke_w * ppu;
    let d_px = dist * ppu;
    ((d_px + 0.5).min(half_px) - (d_px - 0.5).max(-half_px)).clamp(0.0, 1.0)
}

#[inline]
fn segment_dist(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let abx = b.0 - a.0;
    let aby = b.1 - a.1;
    let len2 = abx * abx + aby * aby;
    let t = if len2 > 1e-6 {
        (((px - a.0) * abx + (py - a.1) * aby) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (px - (a.0 + abx * t)).hypot(py - (a.1 + aby * t))
}

#[inline]
fn bottom_edge_dist(cx: f32, cy: f32) -> f32 {
    // M40 150 A 10 10 0 0 0 50 160 L270 160 A 10 10 0 0 0 280 150
    if cx < 50.0 {
        if cy >= 150.0 {
            ((cx - 50.0).hypot(cy - 150.0) - 10.0).abs()
        } else {
            (cx - 40.0).hypot(cy - 150.0)
        }
    } else if cx > 270.0 {
        if cy >= 150.0 {
            ((cx - 270.0).hypot(cy - 150.0) - 10.0).abs()
        } else {
            (cx - 280.0).hypot(cy - 150.0)
        }
    } else {
        (cy - 160.0).abs()
    }
}

fn gaussian_blur_f32(src: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    if sigma < 0.1 || w == 0 || h == 0 {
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

/* ---------- Precomputed pastel under-glow blob (theme-independent) ---------- */

const BLOB_X0: f32 = -15.0;
const BLOB_Y0: f32 = 67.0;
const BLOB_W_VB: f32 = 350.0;
const BLOB_H_VB: f32 = 170.0;
const BLOB_SCALE: f32 = 0.5;

struct CachedBlob {
    w: usize,
    h: usize,
    pm: Vec<[f32; 4]>,
}

fn shared_blob() -> &'static CachedBlob {
    static BLOB: OnceLock<CachedBlob> = OnceLock::new();
    BLOB.get_or_init(|| {
        let w = (BLOB_W_VB * BLOB_SCALE).round() as usize;
        let h = (BLOB_H_VB * BLOB_SCALE).round() as usize;
        let n = w * h;
        let mut ch = [
            vec![0.0f32; n],
            vec![0.0f32; n],
            vec![0.0f32; n],
            vec![0.0f32; n],
        ];

        for py in 0..h {
            let gy = BLOB_Y0 + (py as f32 + 0.5) / BLOB_SCALE;
            for px_i in 0..w {
                let gx = BLOB_X0 + (px_i as f32 + 0.5) / BLOB_SCALE;
                let ex = (gx - 160.0) / 125.0;
                let ey = (gy - 152.0) / 35.0;
                let d = ex * ex + ey * ey;
                if d <= 1.06 {
                    let cov = ((1.0 - d.sqrt()) * 35.0 * BLOB_SCALE + 0.5).clamp(0.0, 1.0);
                    let u = ((gx - 35.0) / 250.0).clamp(0.0, 1.0);
                    let col = sample_blob_gradient(u);
                    let a = col[3] * cov;
                    let idx = py * w + px_i;
                    ch[0][idx] = col[0] * a;
                    ch[1][idx] = col[1] * a;
                    ch[2][idx] = col[2] * a;
                    ch[3][idx] = a;
                }
            }
        }

        let sigma = 14.0 * BLOB_SCALE;
        let r = gaussian_blur_f32(&ch[0], w, h, sigma);
        let g = gaussian_blur_f32(&ch[1], w, h, sigma);
        let b = gaussian_blur_f32(&ch[2], w, h, sigma);
        let a = gaussian_blur_f32(&ch[3], w, h, sigma);
        let mut pm = vec![[0.0f32; 4]; n];
        for i in 0..n {
            pm[i] = [r[i], g[i], b[i], a[i]];
        }
        CachedBlob { w, h, pm }
    })
}

/* ---------- Cached unrotated CalendarCard with crisp Inter text ---------- */

const CARD_BUF_X0: f32 = 20.0;
const CARD_BUF_Y0: f32 = 4.0;
const CARD_BUF_W_VB: f32 = 280.0;
const CARD_BUF_H_VB: f32 = 180.0;
const CARD_BUF_SCALE: f32 = 2.5;

struct CachedCardBase {
    w: usize,
    h: usize,
    scale: f32,
    pm: Vec<[f32; 4]>,
}

struct CardTextSpec<'a> {
    text: &'a str,
    font_size: f32,
    weight: FontWeight,
    letter_spacing: f32,
    baseline_x: f32,
    baseline_y: f32,
    centered: bool,
    color: [f32; 4],
}

fn stamp_card_text(
    card: &mut CachedCardBase,
    spec: &CardTextSpec<'_>,
    font_family: &SharedString,
    window: &mut Window,
) {
    let mut f = font(font_family.clone());
    f.weight = spec.weight;
    let text = SharedString::from(spec.text.to_owned());
    let run = TextRun {
        len: text.len(),
        font: f,
        color: gpui_kit::Hsla::black(),
        ..Default::default()
    };
    let line = window
        .text_system()
        .shape_line(text, px(spec.font_size), &[run], None);
    let glyph_count: usize = line.runs.iter().map(|r| r.glyphs.len()).sum();
    let total_w = line.width.as_f32() + spec.letter_spacing * glyph_count.saturating_sub(1) as f32;
    let start_x = if spec.centered {
        spec.baseline_x - total_w * 0.5
    } else {
        spec.baseline_x
    };

    let font_bytes = crate::inter_font_bytes(spec.weight);
    let Some(font_ref) = FontRef::from_index(font_bytes, 0) else {
        return;
    };
    let mut ctx = ScaleContext::new();
    let mut scaler = ctx
        .builder(font_ref)
        .size(spec.font_size * card.scale)
        .hint(false)
        .build();
    let mut glyph_img = SwashImage::new();
    let sources = [Source::Outline];
    let rgb = [spec.color[0], spec.color[1], spec.color[2]];

    let mut idx = 0usize;
    for run in &line.runs {
        for glyph in &run.glyphs {
            let gid = u16::try_from(glyph.id.0).unwrap_or(0);
            let gx = (start_x + glyph.position.x.as_f32() + spec.letter_spacing * idx as f32
                - CARD_BUF_X0)
                * card.scale;
            let gy = (spec.baseline_y + glyph.position.y.as_f32() - CARD_BUF_Y0) * card.scale;
            let fx = gx - gx.floor();
            let fy = -(gy - gy.floor());

            glyph_img.clear();
            let ok = Render::new(&sources)
                .format(Format::Alpha)
                .offset(Vector::new(fx, fy))
                .render_into(&mut scaler, gid, &mut glyph_img);
            if ok && glyph_img.placement.width > 0 && glyph_img.placement.height > 0 {
                let left = gx.floor() as i32 + glyph_img.placement.left;
                let top = gy.floor() as i32 - glyph_img.placement.top;
                let gw = glyph_img.placement.width as i32;
                let gh = glyph_img.placement.height as i32;

                for row in 0..gh {
                    let dy = top + row;
                    if dy < 0 || dy >= card.h as i32 {
                        continue;
                    }
                    let dst_row = dy as usize * card.w;
                    for col in 0..gw {
                        let dx = left + col;
                        if dx < 0 || dx >= card.w as i32 {
                            continue;
                        }
                        let cov = glyph_img.data[(row * gw + col) as usize];
                        if cov > 0 {
                            let a = (cov as f32 / 255.0) * spec.color[3];
                            over_pm(&mut card.pm[dst_row + dx as usize], rgb, a);
                        }
                    }
                }
            }
            idx += 1;
        }
    }
}

fn build_card_base(
    palette: &Palette,
    font_family: &SharedString,
    window: &mut Window,
) -> CachedCardBase {
    let scale = CARD_BUF_SCALE;
    let w = (CARD_BUF_W_VB * scale).round() as usize;
    let h = (CARD_BUF_H_VB * scale).round() as usize;
    let n = w * h;
    let mut pm = vec![[0.0f32; 4]; n];

    // 1. Drop shadow: dx=0, dy=3, stdDeviation=4, black @ shadow_alpha
    let mut shadow_mask = vec![0.0f32; n];
    let shadow_rect = [CARD_X, CARD_Y + 3.0, CARD_W, CARD_H];
    for py in 0..h {
        let cy = CARD_BUF_Y0 + (py as f32 + 0.5) / scale;
        let row = py * w;
        for px_i in 0..w {
            let cx = CARD_BUF_X0 + (px_i as f32 + 0.5) / scale;
            let d = rounded_rect_sdf(cx, cy, shadow_rect, CARD_RX);
            if d < 1.0 / scale {
                shadow_mask[row + px_i] = (0.5 - d * scale).clamp(0.0, 1.0);
            }
        }
    }
    let blurred_shadow = gaussian_blur_f32(&shadow_mask, w, h, 4.0 * scale);
    for i in 0..n {
        let a = blurred_shadow[i] * palette.shadow_alpha;
        if a > 1e-5 {
            over_pm(&mut pm[i], [0.0, 0.0, 0.0], a);
        }
    }

    // 2. Card rect fill + stroke, badge rect, disabled button rect + stroke + ban icon
    let card_rect = [CARD_X, CARD_Y, CARD_W, CARD_H];
    let badge_rect = [218.0, 34.0, 46.0, 18.0];
    let btn_rect = [56.0, 104.0, 208.0, 40.0];

    for py in 0..h {
        let cy = CARD_BUF_Y0 + (py as f32 + 0.5) / scale;
        let row = py * w;
        for px_i in 0..w {
            let cx = CARD_BUF_X0 + (px_i as f32 + 0.5) / scale;
            let dst = &mut pm[row + px_i];

            let cd = rounded_rect_sdf(cx, cy, card_rect, CARD_RX);
            let card_fill = (0.5 - cd * scale).clamp(0.0, 1.0);
            if card_fill > 0.0 {
                over_pm(
                    dst,
                    [palette.card_bg[0], palette.card_bg[1], palette.card_bg[2]],
                    card_fill * palette.card_bg[3],
                );
            }
            let card_stroke = stroke_cov(cd.abs(), 0.5, scale);
            if card_stroke > 0.0 {
                over_pm(
                    dst,
                    [
                        palette.card_border[0],
                        palette.card_border[1],
                        palette.card_border[2],
                    ],
                    card_stroke * palette.card_border[3],
                );
            }

            // Badge rect (218, 34, 46, 18, rx=5)
            if (216.0..=266.0).contains(&cx) && (32.0..=54.0).contains(&cy) {
                let bd = rounded_rect_sdf(cx, cy, badge_rect, 5.0);
                let bf = (0.5 - bd * scale).clamp(0.0, 1.0);
                if bf > 0.0 {
                    over_pm(
                        dst,
                        [
                            palette.badge_bg[0],
                            palette.badge_bg[1],
                            palette.badge_bg[2],
                        ],
                        bf * palette.badge_bg[3],
                    );
                }
            }

            // Disabled button rect (56, 104, 208, 40, rx=8) + ban icon at (120, 118)
            if (54.0..=266.0).contains(&cx) && (102.0..=146.0).contains(&cy) {
                let td = rounded_rect_sdf(cx, cy, btn_rect, 8.0);
                let tf = (0.5 - td * scale).clamp(0.0, 1.0);
                if tf > 0.0 {
                    over_pm(
                        dst,
                        [palette.btn_bg[0], palette.btn_bg[1], palette.btn_bg[2]],
                        tf * palette.btn_bg[3],
                    );
                }
                let ts = stroke_cov(td.abs(), 0.5, scale);
                if ts > 0.0 {
                    over_pm(
                        dst,
                        [
                            palette.btn_border[0],
                            palette.btn_border[1],
                            palette.btn_border[2],
                        ],
                        ts * palette.btn_border[3],
                    );
                }

                // Ban icon: translate(56+64, 104+14) = (120, 118), circle(6,6,r=5), line(2.5,9.5 -> 9.5,2.5)
                if (119.0..=133.0).contains(&cx) && (117.0..=131.0).contains(&cy) {
                    let circ_d = ((cx - 126.0).hypot(cy - 124.0) - 5.0).abs();
                    let line_d = segment_dist(cx, cy, (122.5, 127.5), (129.5, 120.5));
                    let icon_d = circ_d.min(line_d);
                    let ic = stroke_cov(icon_d, 1.3, scale);
                    if ic > 0.0 {
                        over_pm(
                            dst,
                            [palette.btn_fg[0], palette.btn_fg[1], palette.btn_fg[2]],
                            ic * palette.btn_fg[3],
                        );
                    }
                }
            }
        }
    }

    let mut card = CachedCardBase { w, h, scale, pm };

    // 3. Exact Inter text rasterized via swash
    stamp_card_text(
        &mut card,
        &CardTextSpec {
            text: "Calendar",
            font_size: 13.0,
            weight: FontWeight::MEDIUM,
            letter_spacing: 0.0,
            baseline_x: 56.0,
            baseline_y: 48.0,
            centered: false,
            color: palette.title,
        },
        font_family,
        window,
    );
    stamp_card_text(
        &mut card,
        &CardTextSpec {
            text: "EMPTY",
            font_size: 9.0,
            weight: FontWeight::SEMIBOLD,
            letter_spacing: 9.0 * 0.06,
            baseline_x: 218.0 + 23.0,
            baseline_y: 34.0 + 12.0,
            centered: true,
            color: palette.badge_fg,
        },
        font_family,
        window,
    );
    stamp_card_text(
        &mut card,
        &CardTextSpec {
            text: "Join meeting",
            font_size: 10.0,
            weight: FontWeight::MEDIUM,
            letter_spacing: 0.0,
            baseline_x: 56.0 + 84.0,
            baseline_y: 104.0 + 24.0,
            centered: false,
            color: palette.btn_fg,
        },
        font_family,
        window,
    );

    card
}

/* ---------- Frame compositor & hit-testing ---------- */

/// Hit-tests a point in SVG `viewBox` `(0..320, 0..240)` space against the
/// three stacked cards in front-to-back order.
pub(crate) fn hit_test_card(vx: f32, vy: f32, hover: [f32; 3]) -> Option<CalendarCardSlot> {
    let gx = (vx - OUTER_TX) / OUTER_SCALE;
    let gy = (vy - OUTER_TY) / OUTER_SCALE;
    let cards = [
        (
            CalendarCardSlot::Front,
            CardTransform::lerp(FRONT_REST, FRONT_HOVER, hover[2]),
        ),
        (
            CalendarCardSlot::Right,
            CardTransform::lerp(RIGHT_REST, RIGHT_HOVER, hover[1]),
        ),
        (
            CalendarCardSlot::Left,
            CardTransform::lerp(LEFT_REST, LEFT_HOVER, hover[0]),
        ),
    ];
    for (slot, tf) in cards {
        let (cx, cy) = tf.inverse(gx, gy);
        if (CARD_X..=CARD_X + CARD_W).contains(&cx) && (CARD_Y..=CARD_Y + CARD_H).contains(&cy) {
            return Some(slot);
        }
    }
    None
}

struct ComposeSpec<'a> {
    card: &'a CachedCardBase,
    palette: &'a Palette,
    w: u32,
    h: u32,
    elapsed_ms: f32,
    hover: [f32; 3],
}

fn sample_card_instance(
    card: &CachedCardBase,
    cx: f32,
    cy: f32,
    bar_color: [f32; 4],
    ppu: f32,
    with_bottom_edge: Option<[f32; 3]>,
) -> [f32; 4] {
    let fx = (cx - CARD_BUF_X0) * card.scale;
    let fy = (cy - CARD_BUF_Y0) * card.scale;
    if fx < -1.0 || fy < -1.0 || fx > card.w as f32 + 1.0 || fy > card.h as f32 + 1.0 {
        return [0.0; 4];
    }
    let mut px_col = sample_pm_bilinear(&card.pm, card.w, card.h, fx, fy);

    // 3 shimmering placeholder bars: (56, 64, 208, 7), (56, 74, 208, 7), (56, 84, 168, 7), rx=2
    if (54.5..=265.5).contains(&cx) && (62.5..=92.5).contains(&cy) {
        let bar_rects = [
            [56.0, 64.0, 208.0, 7.0],
            [56.0, 74.0, 208.0, 7.0],
            [56.0, 84.0, 168.0, 7.0],
        ];
        let mut bar_cov = 0.0f32;
        for rect in bar_rects {
            let d = rounded_rect_sdf(cx, cy, rect, 2.0);
            bar_cov = bar_cov.max((0.5 - d * ppu).clamp(0.0, 1.0));
        }
        if bar_cov > 0.0 {
            over_pm(
                &mut px_col,
                [bar_color[0], bar_color[1], bar_color[2]],
                bar_cov * bar_color[3],
            );
        }
    }

    // Colored bottom edge arc/line on front card
    if let Some(end_rgb) = with_bottom_edge
        && (39.0..=281.0).contains(&cx)
        && (149.0..=161.5).contains(&cy)
    {
        let cov = stroke_cov(bottom_edge_dist(cx, cy), 0.5, ppu);
        if cov > 0.0 {
            let u = ((cx - 40.0) / 240.0).clamp(0.0, 1.0);
            let rgb = sample_bottom_edge_gradient(u, end_rgb);
            over_pm(&mut px_col, rgb, cov);
        }
    }

    px_col
}

fn compose_frame(spec: &ComposeSpec<'_>) -> Option<Arc<RenderImage>> {
    let w = spec.w as usize;
    let h = spec.h as usize;
    let sx = w as f32 / VIEW_W;
    let sy = h as f32 / VIEW_H;
    let ppu = sx * OUTER_SCALE;

    let tf_left = CardTransform::lerp(LEFT_REST, LEFT_HOVER, spec.hover[0]);
    let tf_right = CardTransform::lerp(RIGHT_REST, RIGHT_HOVER, spec.hover[1]);
    let tf_front = CardTransform::lerp(FRONT_REST, FRONT_HOVER, spec.hover[2]);

    let bar_t = shimmer_factor(spec.elapsed_ms);
    let bar_color = lerp_rgba(spec.palette.bar_a, spec.palette.bar_b, bar_t);
    let (blob_opacity, blob_scale) = breathe_state(spec.elapsed_ms);
    let blob = shared_blob();

    let mut bgra = vec![0u8; w * h * 4];

    for py in 0..h {
        let vy = (py as f32 + 0.5) / sy;
        let gy = (vy - OUTER_TY) / OUTER_SCALE;
        let row_off = py * w * 4;

        for px_i in 0..w {
            let vx = (px_i as f32 + 0.5) / sx;
            let gx = (vx - OUTER_TX) / OUTER_SCALE;

            let mut acc = [0.0f32; 4];

            // 1. Left back card
            let (lx, ly) = tf_left.inverse(gx, gy);
            let left_px = sample_card_instance(spec.card, lx, ly, bar_color, ppu, None);
            over_pm_premul(&mut acc, left_px);

            // 2. Right back card
            let (rx, ry) = tf_right.inverse(gx, gy);
            let right_px = sample_card_instance(spec.card, rx, ry, bar_color, ppu, None);
            over_pm_premul(&mut acc, right_px);

            // 3. Front group: breathing blurred pastel blob under front card
            let (fx, fy) = tf_front.inverse(gx, gy);
            let bx = 160.0 + (fx - 160.0) / blob_scale;
            let by = 152.0 + (fy - 152.0) / blob_scale;
            let bfx = (bx - BLOB_X0) * BLOB_SCALE;
            let bfy = (by - BLOB_Y0) * BLOB_SCALE;
            if bfx >= -1.0
                && bfy >= -1.0
                && bfx <= blob.w as f32 + 1.0
                && bfy <= blob.h as f32 + 1.0
            {
                let mut bp = sample_pm_bilinear(&blob.pm, blob.w, blob.h, bfx, bfy);
                bp[0] *= blob_opacity;
                bp[1] *= blob_opacity;
                bp[2] *= blob_opacity;
                bp[3] *= blob_opacity;
                over_pm_premul(&mut acc, bp);
            }

            // 4. Front card + pastel bottom edge
            let front_px = sample_card_instance(
                spec.card,
                fx,
                fy,
                bar_color,
                ppu,
                Some(spec.palette.edge_end),
            );
            over_pm_premul(&mut acc, front_px);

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

    let img = RgbaImage::from_raw(spec.w, spec.h, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}

/* ---------- Component state & RenderOnce ---------- */

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FrameKey {
    dark: bool,
    w: u32,
    h: u32,
    time_bucket: u32,
    hover_q: [u16; 3],
}

struct CalendarState {
    started: Instant,
    last_tick: Instant,
    hovered_slot: Option<CalendarCardSlot>,
    hover_progress: [f32; 3],
    root_bounds: Cell<Bounds<Pixels>>,
    card_bases: HashMap<bool, CachedCardBase>,
    last_frame: Option<(FrameKey, Arc<RenderImage>)>,
}

/// Stacked calendar cards illustration matching riff-uiux `EmptyCalendar`.
#[derive(IntoElement)]
pub struct EmptyCalendar {
    id: ElementId,
    label: SharedString,
    pin: Option<EmptyCalendarPin>,
}

impl EmptyCalendar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: DEFAULT_LABEL.into(),
            pin: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: EmptyCalendarPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for EmptyCalendar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let dark = theme.mode.is_dark();
        let palette = Palette::from_theme(&theme);
        let reduce_motion = cx.reduce_motion();
        let pin = self.pin;
        let frozen = pin.and_then(|p| p.freeze);

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                let now = Instant::now();
                CalendarState {
                    started: now,
                    last_tick: now,
                    hovered_slot: None,
                    hover_progress: [0.0; 3],
                    root_bounds: Cell::new(Bounds::default()),
                    card_bases: HashMap::new(),
                    last_frame: None,
                }
            });

        let (disp_w, hover_vals, elapsed_ms, still_animating) = state.update(cx, |s, _| {
            let now = Instant::now();
            let dt = now
                .saturating_duration_since(s.last_tick)
                .as_secs_f32()
                .min(0.05);
            s.last_tick = now;

            let hover = if let Some(p) = pin {
                [
                    if p.hover_left { 1.0 } else { 0.0 },
                    if p.hover_right { 1.0 } else { 0.0 },
                    if p.hover_front { 1.0 } else { 0.0 },
                ]
            } else {
                let targets = [
                    if s.hovered_slot == Some(CalendarCardSlot::Left) {
                        1.0
                    } else {
                        0.0
                    },
                    if s.hovered_slot == Some(CalendarCardSlot::Right) {
                        1.0
                    } else {
                        0.0
                    },
                    if s.hovered_slot == Some(CalendarCardSlot::Front) {
                        1.0
                    } else {
                        0.0
                    },
                ];
                let step = if reduce_motion {
                    1.0
                } else {
                    1.0 - (-dt * HOVER_SPEED).exp()
                };
                for (slot, target) in s.hover_progress.iter_mut().zip(targets) {
                    let diff = target - *slot;
                    if diff.abs() < 0.004 {
                        *slot = target;
                    } else {
                        *slot += diff * step;
                    }
                }
                s.hover_progress
            };

            let elapsed_ms = if let Some(at) = frozen {
                at.as_secs_f32() * 1000.0
            } else if reduce_motion {
                0.0
            } else {
                s.started.elapsed().as_secs_f32() * 1000.0
            };

            let w = s.root_bounds.get().size.width.as_f32();
            let animating = frozen.is_none() && !reduce_motion;
            (w, hover, elapsed_ms, animating)
        });

        if still_animating {
            let st_raf = state.clone();
            window.on_next_frame(move |_, cx| {
                st_raf.update(cx, |_, cx| cx.notify());
            });
        }

        let disp_w = if disp_w > 1.0 { disp_w } else { 360.0 };
        let disp_h = disp_w * ASPECT_H_OVER_W;

        let scale = window.scale_factor().clamp(1.0, 2.0);
        let contained_w = disp_h * (VIEW_W / VIEW_H);
        let rast_w = ((contained_w * scale).round() as u32).clamp(320, 640);
        let rast_h = ((rast_w as f32 * (VIEW_H / VIEW_W)).round() as u32).max(240);

        let time_bucket = if frozen.is_some() {
            elapsed_ms.round() as u32
        } else {
            ((elapsed_ms / 33.0).floor() as u32) * 33
        };
        let hover_q = [
            (hover_vals[0] * 1000.0).round() as u16,
            (hover_vals[1] * 1000.0).round() as u16,
            (hover_vals[2] * 1000.0).round() as u16,
        ];
        let frame_key = FrameKey {
            dark,
            w: rast_w,
            h: rast_h,
            time_bucket,
            hover_q,
        };

        let frame_img = state.update(cx, |s, _| {
            if let Some((k, ref im)) = s.last_frame
                && k == frame_key
            {
                return Some(im.clone());
            }
            let card = s
                .card_bases
                .entry(dark)
                .or_insert_with(|| build_card_base(&palette, &theme.font_family, window));
            let built = compose_frame(&ComposeSpec {
                card,
                palette: &palette,
                w: rast_w,
                h: rast_h,
                elapsed_ms,
                hover: hover_vals,
            });
            if let Some(ref im) = built {
                s.last_frame = Some((frame_key, im.clone()));
            }
            built
        });

        let st_bounds = state.clone();
        let st_move = state.clone();
        let st_hover = state.clone();

        let mut root = div()
            .id(self.id)
            .role(Role::Image)
            .aria_label(self.label)
            .test_support()
            .relative()
            .w_full()
            .h(px(disp_h))
            .overflow_hidden()
            .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| {
                st_move.update(cx, |s, cx| {
                    let b = s.root_bounds.get();
                    if b.size.width <= px(1.) || b.size.height <= px(1.) {
                        return;
                    }
                    let bw = b.size.width.as_f32();
                    let bh = b.size.height.as_f32();
                    let rect_w = bh * (VIEW_W / VIEW_H);
                    let offset_x = (bw - rect_w) * 0.5;
                    let lx = ev.position.x.as_f32() - b.origin.x.as_f32();
                    let ly = ev.position.y.as_f32() - b.origin.y.as_f32();
                    let vx = (lx - offset_x) * (VIEW_W / rect_w);
                    let vy = ly * (VIEW_H / bh);
                    let hit = hit_test_card(vx, vy, s.hover_progress);
                    if s.hovered_slot != hit {
                        s.hovered_slot = hit;
                        cx.notify();
                    }
                });
            })
            .on_hover(move |hovered, _, cx| {
                if !hovered {
                    st_hover.update(cx, |s, cx| {
                        if s.hovered_slot.is_some() {
                            s.hovered_slot = None;
                            cx.notify();
                        }
                    });
                }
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

        if let Some(im) = frame_img {
            root = root.child(
                img(im)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            );
        }

        root
    }
}
