//! riff-uiux `LeadSourcing`: 320 × 240 card illustration showing a glowing
//! ChatGPT tile linked by a shimmering line to Gmail and Grok tiles, framed by
//! four radially faded empty echo tiles.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    App, Bounds, ElementId, InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _,
    Pixels, RenderImage, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, TestSupportExt as _, Window, canvas, div, img,
    prelude::FluentBuilder as _, px,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Fill, Mask, Origin, Stroke, Style, Transform};

use crate::map_render::gaussian_blur_alpha;
use crate::theme::RiffTheme;
use style::{
    ASPECT_RATIO, CHATGPT_PATH, CHATGPT_VB_H, CHATGPT_VB_W, DEFAULT_LABEL, DEFAULT_WIDTH,
    ECHO_FADE_INNER, ECHO_FADE_RADIUS, ECHO_TILES, GLOW_STOPS, GMAIL_LEFT_BAR, GMAIL_LEFT_COLOR,
    GMAIL_RIGHT_BAR, GMAIL_RIGHT_STOPS, GMAIL_TOP_V, GMAIL_V_STOPS, GMAIL_VB_W, GROK_P1, GROK_P2,
    GROK_VB_H, GROK_VB_W, LEFT_TILE, LINE_STROKE_W, LINE_X0, LINE_X1, LINE_Y, Look, MID_TILE,
    RAST_H, RAST_W, RIGHT_TILE, TileRect, VIEW_H, VIEW_W, line_fade_mask, sample_bottom_edge_color,
    sample_line_color, sample_rgb_stops, shine_gradient_bounds,
};

/// Deterministic pin overrides for stories and visual tests.
#[derive(Clone, Debug, Default)]
pub struct LeadSourcingPin {
    pub freeze: Option<Duration>,
    pub reduced_motion: Option<bool>,
}

/// Card illustration of a ChatGPT tile connected to Gmail and Grok, surrounded
/// by four radially faded empty tiles.
#[derive(IntoElement)]
pub struct LeadSourcing {
    id: ElementId,
    label: Option<SharedString>,
    width: Option<Pixels>,
    reduced_motion: bool,
    pin: Option<LeadSourcingPin>,
}

impl LeadSourcing {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            width: None,
            reduced_motion: false,
            pin: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced_motion = reduced;
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: LeadSourcingPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FrameKey {
    dark: bool,
    reduced: bool,
    phase_ms_bucket: u32,
}

pub(crate) struct CachedBase {
    pub w: u32,
    pub h: u32,
    pub look: Look,
    pub base_bgra: Vec<u8>,
    pub line_y0: usize,
    pub line_y1: usize,
    pub line_cov: Vec<f32>,
    pub tiles_band_pm: Vec<[f32; 4]>,
}

struct LeadSourcingState {
    started: Instant,
    root_width: Cell<Pixels>,
    bases: HashMap<bool, CachedBase>,
    last_frame: Option<(FrameKey, Arc<RenderImage>)>,
}

#[inline]
fn over_pm(dst: &mut [f32; 4], src_rgb: [f32; 3], src_a: f32) {
    if src_a <= 0.0 {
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
    if src[3] <= 0.0 {
        return;
    }
    let inv = 1.0 - src[3];
    dst[0] = src[0] + dst[0] * inv;
    dst[1] = src[1] + dst[1] * inv;
    dst[2] = src[2] + dst[2] * inv;
    dst[3] = src[3] + dst[3] * inv;
}

fn rounded_rect_svg(r: TileRect) -> String {
    let rad = r.rx.min(r.w * 0.5).min(r.h * 0.5);
    let k = rad * 0.552_284_8;
    let x1 = r.x + r.w;
    let y1 = r.y + r.h;
    format!(
        "M{:.4} {:.4}H{:.4}C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}\
         V{:.4}C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}\
         H{:.4}C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}\
         V{:.4}C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}Z",
        r.x + rad,
        r.y,
        x1 - rad,
        x1 - rad + k,
        r.y,
        x1,
        r.y + rad - k,
        x1,
        r.y + rad,
        y1 - rad,
        x1,
        y1 - rad + k,
        x1 - rad + k,
        y1,
        x1 - rad,
        y1,
        r.x + rad,
        r.x + rad - k,
        y1,
        r.x,
        y1 - rad + k,
        r.x,
        y1 - rad,
        r.y + rad,
        r.x,
        r.y + rad - k,
        r.x + rad - k,
        r.y,
        r.x + rad,
        r.y,
    )
}

fn bottom_edge_svg(r: TileRect) -> String {
    let rad = r.rx.min(r.w * 0.5).min(r.h * 0.5);
    let k = rad * 0.552_284_8;
    let x1 = r.x + r.w;
    let y1 = r.y + r.h;
    format!(
        "M{:.4} {:.4}C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}\
         L{:.4} {:.4}C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}",
        r.x,
        y1 - rad,
        r.x,
        y1 - rad + k,
        r.x + rad - k,
        y1,
        r.x + rad,
        y1,
        x1 - rad,
        y1,
        x1 - rad + k,
        y1,
        x1,
        y1 - rad + k,
        x1,
        y1 - rad,
    )
}

fn ellipse_svg(cx: f32, cy: f32, rx: f32, ry: f32) -> String {
    let kx = rx * 0.552_284_8;
    let ky = ry * 0.552_284_8;
    format!(
        "M{:.4} {:.4}C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}\
         C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}\
         C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}\
         C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}Z",
        cx + rx,
        cy,
        cx + rx,
        cy + ky,
        cx + kx,
        cy + ry,
        cx,
        cy + ry,
        cx - kx,
        cy + ry,
        cx - rx,
        cy + ky,
        cx - rx,
        cy,
        cx - rx,
        cy - ky,
        cx - kx,
        cy - ry,
        cx,
        cy - ry,
        cx + kx,
        cy - ry,
        cx + rx,
        cy - ky,
        cx + rx,
        cy,
    )
}

fn rasterize_single(
    d: &str,
    style: Style<'_>,
    scale: (f32, f32),
    offset: (f32, f32),
    size: (u32, u32),
) -> Vec<u8> {
    let (w, h) = size;
    let mut buf = vec![0u8; (w as usize) * (h as usize)];
    let xform =
        Transform::scale(scale.0, scale.1).then(&Transform::translation(offset.0, offset.1));
    Mask::new(d)
        .size(w, h)
        .origin(Origin::TopLeft)
        .transform(Some(xform))
        .style(style)
        .render_into(&mut buf, None);
    buf
}

fn gaussian_blur_pm(src: &[[f32; 4]], w: u32, h: u32, sigma: f32) -> Vec<[f32; 4]> {
    let (wi, hi) = (w as usize, h as usize);
    if sigma < 0.25 || wi == 0 || hi == 0 {
        return src.to_vec();
    }

    let mut min_x = wi;
    let mut max_x = 0usize;
    let mut min_y = hi;
    let mut max_y = 0usize;
    for y in 0..hi {
        let row = &src[y * wi..(y + 1) * wi];
        for (x, p) in row.iter().enumerate() {
            if p[3] > 1e-4 {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    if min_x > max_x {
        return vec![[0.0; 4]; wi * hi];
    }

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

    let x0 = min_x.saturating_sub(rad);
    let x1 = (max_x + rad).min(wi - 1);
    let y0 = min_y.saturating_sub(rad);
    let y1 = (max_y + rad).min(hi - 1);

    let mut horiz = vec![[0.0f32; 4]; wi * hi];
    for y in min_y..=max_y {
        let row_off = y * wi;
        for x in x0..=x1 {
            let mut sum = [0.0f32; 4];
            let k_start = rad.saturating_sub(x);
            let k_end = ksize.min(rad + wi - x);
            for (k, &kw) in kernel.iter().enumerate().take(k_end).skip(k_start) {
                let p = src[row_off + x + k - rad];
                sum[0] += p[0] * kw;
                sum[1] += p[1] * kw;
                sum[2] += p[2] * kw;
                sum[3] += p[3] * kw;
            }
            horiz[row_off + x] = sum;
        }
    }

    let mut out = vec![[0.0f32; 4]; wi * hi];
    for y in y0..=y1 {
        let row_off = y * wi;
        let k_start = rad.saturating_sub(y);
        let k_end = ksize.min(rad + hi - y);
        for x in x0..=x1 {
            let mut sum = [0.0f32; 4];
            for (k, &kw) in kernel.iter().enumerate().take(k_end).skip(k_start) {
                let p = horiz[(y + k - rad) * wi + x];
                sum[0] += p[0] * kw;
                sum[1] += p[1] * kw;
                sum[2] += p[2] * kw;
                sum[3] += p[3] * kw;
            }
            out[row_off + x] = sum;
        }
    }
    out
}

fn paint_tile(
    dst: &mut [[f32; 4]],
    rect: TileRect,
    look: &Look,
    size: (u32, u32),
    scale: (f32, f32),
) {
    let (w, h) = size;
    let (sx, sy) = scale;
    let wi = w as usize;
    let hi = h as usize;
    let path = rounded_rect_svg(rect);

    // Drop shadow (dx=0, dy=3, stdDeviation=4)
    let shifted = rasterize_single(
        &path,
        Style::Fill(Fill::NonZero),
        (sx, sy),
        (0.0, 3.0 * sy),
        size,
    );
    let blurred = gaussian_blur_alpha(&shifted, w, h, 4.0 * sx);
    for (dst_p, &a) in dst.iter_mut().zip(blurred.iter()) {
        if a > 0 {
            over_pm(
                dst_p,
                [0.0, 0.0, 0.0],
                (a as f32 / 255.0) * look.tile_shadow_alpha,
            );
        }
    }

    // Tile body fill
    let fill_a = rasterize_single(
        &path,
        Style::Fill(Fill::NonZero),
        (sx, sy),
        (0.0, 0.0),
        size,
    );
    for (dst_p, &a) in dst.iter_mut().zip(fill_a.iter()) {
        if a > 0 {
            over_pm(dst_p, look.tile_fill, a as f32 / 255.0);
        }
    }

    // Bottom 4px inner sliver: SourceAlpha OUT (SourceAlpha shifted dy=-4)
    let dy_px = (4.0 * sy).round() as usize;
    for y in 0..hi {
        let row_off = y * wi;
        for x in 0..wi {
            let a = fill_a[row_off + x];
            if a == 0 {
                continue;
            }
            let below_a = if y + dy_px < hi {
                fill_a[(y + dy_px) * wi + x]
            } else {
                0
            };
            if below_a < 255 {
                let sliver = (a as f32 / 255.0) * (1.0 - below_a as f32 / 255.0);
                over_pm(&mut dst[row_off + x], look.tile_sliver, sliver);
            }
        }
    }

    // 0.5px border stroke
    let stroke_a = rasterize_single(
        &path,
        Style::Stroke(Stroke::new(0.5)),
        (sx, sy),
        (0.0, 0.0),
        size,
    );
    let st_rgb = [
        look.tile_stroke[0],
        look.tile_stroke[1],
        look.tile_stroke[2],
    ];
    let st_a = look.tile_stroke[3];
    for (dst_p, &a) in dst.iter_mut().zip(stroke_a.iter()) {
        if a > 0 {
            over_pm(dst_p, st_rgb, (a as f32 / 255.0) * st_a);
        }
    }
}

fn paint_gmail_logo(
    dst: &mut [[f32; 4]],
    ox: f32,
    oy: f32,
    width_vb: f32,
    size: (u32, u32),
    scale: (f32, f32),
) {
    let (w, _h) = size;
    let (sx, sy) = scale;
    let wi = w as usize;
    let logo_s = width_vb / GMAIL_VB_W;
    let s_tot = (logo_s * sx, logo_s * sy);
    let off = (ox * sx, oy * sy);

    // Right bar with vertical 6-stop gradient
    let right_a = rasterize_single(
        GMAIL_RIGHT_BAR,
        Style::Fill(Fill::NonZero),
        s_tot,
        off,
        size,
    );
    for (i, &a) in right_a.iter().enumerate() {
        if a == 0 {
            continue;
        }
        let vy = ((i / wi) as f32 + 0.5) / sy;
        let ly = (vy - oy) / logo_s;
        let t = ((ly - 5.767_27) / (44.870_1 - 5.767_27)).clamp(0.0, 1.0);
        over_pm(
            &mut dst[i],
            sample_rgb_stops(&GMAIL_RIGHT_STOPS, t),
            a as f32 / 255.0,
        );
    }

    // Left bar solid #FC413D
    let left_a = rasterize_single(GMAIL_LEFT_BAR, Style::Fill(Fill::NonZero), s_tot, off, size);
    for (dst_p, &a) in dst.iter_mut().zip(left_a.iter()) {
        if a > 0 {
            over_pm(dst_p, GMAIL_LEFT_COLOR, a as f32 / 255.0);
        }
    }

    // Top V with horizontal 7-stop gradient
    let v_a = rasterize_single(GMAIL_TOP_V, Style::Fill(Fill::NonZero), s_tot, off, size);
    for (i, &a) in v_a.iter().enumerate() {
        if a == 0 {
            continue;
        }
        let vx = ((i % wi) as f32 + 0.5) / sx;
        let lx = (vx - ox) / logo_s;
        let t = (lx / 56.410_7).clamp(0.0, 1.0);
        over_pm(
            &mut dst[i],
            sample_rgb_stops(&GMAIL_V_STOPS, t),
            a as f32 / 255.0,
        );
    }
}

fn pm_to_bgra_pixel(p: [f32; 4]) -> [u8; 4] {
    let a = p[3];
    if a <= 1e-4 {
        return [0, 0, 0, 0];
    }
    let inv = 1.0 / a;
    [
        ((p[2] * inv) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((p[1] * inv) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((p[0] * inv) * 255.0).round().clamp(0.0, 255.0) as u8,
        (a * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

pub(crate) fn build_base(dark: bool) -> CachedBase {
    let w = RAST_W;
    let h = RAST_H;
    let wi = w as usize;
    let hi = h as usize;
    let n = wi * hi;
    let sx = w as f32 / VIEW_W;
    let sy = h as f32 / VIEW_H;
    let look = Look::for_mode(dark);

    let mut tiles_pm = vec![[0.0f32; 4]; n];

    // 1. 4 diagonal empty echo tiles masked by radial fade centered at inner corner
    for (rect, ix, iy) in ECHO_TILES {
        let mut echo_buf = vec![[0.0f32; 4]; n];
        paint_tile(&mut echo_buf, rect, &look, (w, h), (sx, sy));
        for (i, &p) in echo_buf.iter().enumerate() {
            if p[3] <= 1e-4 {
                continue;
            }
            let vx = ((i % wi) as f32 + 0.5) / sx;
            let vy = ((i / wi) as f32 + 0.5) / sy;
            let d = ((vx - ix).powi(2) + (vy - iy).powi(2)).sqrt() / ECHO_FADE_RADIUS;
            let m = if d <= ECHO_FADE_INNER {
                1.0
            } else if d >= 1.0 {
                0.0
            } else {
                1.0 - (d - ECHO_FADE_INNER) / (1.0 - ECHO_FADE_INNER)
            };
            if m > 0.0 {
                over_pm_premul(&mut tiles_pm[i], [p[0] * m, p[1] * m, p[2] * m, p[3] * m]);
            }
        }
    }

    // 2. Left tile + Gmail logo
    paint_tile(&mut tiles_pm, LEFT_TILE, &look, (w, h), (sx, sy));
    paint_gmail_logo(&mut tiles_pm, 58.0, 110.45, 24.0, (w, h), (sx, sy));

    // 3. Right tile + Grok logo
    paint_tile(&mut tiles_pm, RIGHT_TILE, &look, (w, h), (sx, sy));
    {
        let logo_s = (26.0 / GROK_VB_W).min(26.0 / GROK_VB_H);
        let ox = 238.0 + (26.0 - GROK_VB_W * logo_s) * 0.5;
        let oy = 107.0 + (26.0 - GROK_VB_H * logo_s) * 0.5;
        let s_tot = (logo_s * sx, logo_s * sy);
        let off = (ox * sx, oy * sy);
        for path in [GROK_P1, GROK_P2] {
            let a_buf = rasterize_single(path, Style::Fill(Fill::NonZero), s_tot, off, (w, h));
            for (dst_p, &a) in tiles_pm.iter_mut().zip(a_buf.iter()) {
                if a > 0 {
                    over_pm(dst_p, look.ink, a as f32 / 255.0);
                }
            }
        }
    }

    // 4. Glow ellipse under middle tile (cx=160, cy=152, rx=22, ry=8, blur stdDev=10, opacity=0.6)
    {
        let ell = ellipse_svg(160.0, 152.0, 22.0, 8.0);
        let ell_a = rasterize_single(
            &ell,
            Style::Fill(Fill::NonZero),
            (sx, sy),
            (0.0, 0.0),
            (w, h),
        );
        let mut glow_raw = vec![[0.0f32; 4]; n];
        for (i, &a) in ell_a.iter().enumerate() {
            if a == 0 {
                continue;
            }
            let vx = ((i % wi) as f32 + 0.5) / sx;
            let t = ((vx - 138.0) / 44.0).clamp(0.0, 1.0);
            let rgb = sample_rgb_stops(&GLOW_STOPS, t);
            let alpha = (a as f32 / 255.0) * 0.6;
            glow_raw[i] = [rgb[0] * alpha, rgb[1] * alpha, rgb[2] * alpha, alpha];
        }
        let glow_blur = gaussian_blur_pm(&glow_raw, w, h, 10.0 * sx);
        for (dst_p, &p) in tiles_pm.iter_mut().zip(glow_blur.iter()) {
            over_pm_premul(dst_p, p);
        }
    }

    // 5. Middle tile + colored bottom edge + ChatGPT logo
    paint_tile(&mut tiles_pm, MID_TILE, &look, (w, h), (sx, sy));
    {
        let edge_path = bottom_edge_svg(MID_TILE);
        let edge_a = rasterize_single(
            &edge_path,
            Style::Stroke(Stroke::new(0.5)),
            (sx, sy),
            (0.0, 0.0),
            (w, h),
        );
        for (i, &a) in edge_a.iter().enumerate() {
            if a == 0 {
                continue;
            }
            let vx = ((i % wi) as f32 + 0.5) / sx;
            let col = sample_bottom_edge_color(vx, look.tile_stroke);
            over_pm(
                &mut tiles_pm[i],
                [col[0], col[1], col[2]],
                (a as f32 / 255.0) * col[3],
            );
        }
    }
    {
        let logo_s = (28.0 / CHATGPT_VB_W).min(28.0 / CHATGPT_VB_H);
        let ox = 146.0 + (28.0 - CHATGPT_VB_W * logo_s) * 0.5;
        let oy = 106.0 + (28.0 - CHATGPT_VB_H * logo_s) * 0.5;
        let a_buf = rasterize_single(
            CHATGPT_PATH,
            Style::Fill(Fill::NonZero),
            (logo_s * sx, logo_s * sy),
            (ox * sx, oy * sy),
            (w, h),
        );
        for (dst_p, &a) in tiles_pm.iter_mut().zip(a_buf.iter()) {
            if a > 0 {
                over_pm(dst_p, look.ink, a as f32 / 255.0);
            }
        }
    }

    // Pre-encode static base pixels as straight BGRA
    let mut base_bgra = vec![0u8; n * 4];
    for (i, &p) in tiles_pm.iter().enumerate() {
        let px_bytes = pm_to_bgra_pixel(p);
        base_bgra[i * 4..i * 4 + 4].copy_from_slice(&px_bytes);
    }

    // Pre-rasterize connecting line band (y = 120, x = 25..295, strokeWidth = 1.5)
    let line_svg = format!("M{LINE_X0} {LINE_Y} H{LINE_X1}");
    let line_raw = rasterize_single(
        &line_svg,
        Style::Stroke(Stroke::new(LINE_STROKE_W)),
        (sx, sy),
        (0.0, 0.0),
        (w, h),
    );
    let mut line_y0 = hi;
    let mut line_y1 = 0usize;
    for y in 0..hi {
        let row = &line_raw[y * wi..(y + 1) * wi];
        if row.iter().any(|&a| a > 0) {
            line_y0 = line_y0.min(y);
            line_y1 = line_y1.max(y + 1);
        }
    }
    if line_y0 >= line_y1 {
        line_y0 = 0;
        line_y1 = 0;
    }

    let band_len = (line_y1 - line_y0) * wi;
    let mut line_cov = vec![0.0f32; band_len];
    let mut tiles_band_pm = vec![[0.0f32; 4]; band_len];
    for y in line_y0..line_y1 {
        let band_row = (y - line_y0) * wi;
        let full_row = y * wi;
        for x in 0..wi {
            let a = line_raw[full_row + x];
            if a > 0 {
                let vx = (x as f32 + 0.5) / sx;
                line_cov[band_row + x] = (a as f32 / 255.0) * line_fade_mask(vx);
            }
            tiles_band_pm[band_row + x] = tiles_pm[full_row + x];
        }
    }

    CachedBase {
        w,
        h,
        look,
        base_bgra,
        line_y0,
        line_y1,
        line_cov,
        tiles_band_pm,
    }
}

pub(crate) fn compose_frame_bgra(
    base: &CachedBase,
    phase_secs: f32,
    reduced_motion: bool,
) -> Vec<u8> {
    let wi = base.w as usize;
    let sx = base.w as f32 / VIEW_W;
    let (x1, x2) = shine_gradient_bounds(phase_secs, reduced_motion);

    let mut bgra = base.base_bgra.clone();
    for y in base.line_y0..base.line_y1 {
        let band_row = (y - base.line_y0) * wi;
        let full_row = y * wi;
        for x in 0..wi {
            let cov = base.line_cov[band_row + x];
            if cov <= 1e-4 {
                continue;
            }
            let tile = base.tiles_band_pm[band_row + x];
            if tile[3] >= 0.999 {
                continue;
            }
            let vx = (x as f32 + 0.5) / sx;
            let rgb = sample_line_color(vx, x1, x2, base.look.line_gray);
            // Composite tiles OVER connecting line
            let inv_t = 1.0 - tile[3];
            let out = [
                tile[0] + rgb[0] * cov * inv_t,
                tile[1] + rgb[1] * cov * inv_t,
                tile[2] + rgb[2] * cov * inv_t,
                tile[3] + cov * inv_t,
            ];
            let dst_idx = (full_row + x) * 4;
            bgra[dst_idx..dst_idx + 4].copy_from_slice(&pm_to_bgra_pixel(out));
        }
    }
    bgra
}

pub(crate) fn compose_frame(
    base: &CachedBase,
    phase_secs: f32,
    reduced_motion: bool,
) -> Option<Arc<RenderImage>> {
    let bgra = compose_frame_bgra(base, phase_secs, reduced_motion);
    let img = RgbaImage::from_raw(base.w, base.h, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}

impl RenderOnce for LeadSourcing {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let dark = theme.mode.is_dark();
        let pin = self.pin.clone();
        let frozen = pin.as_ref().and_then(|p| p.freeze);
        let reduced = pin
            .as_ref()
            .and_then(|p| p.reduced_motion)
            .unwrap_or(self.reduced_motion);

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                LeadSourcingState {
                    started: Instant::now(),
                    root_width: Cell::new(px(0.)),
                    bases: HashMap::new(),
                    last_frame: None,
                }
            });

        let (root_w, started) = {
            let s = state.read(cx);
            (s.root_width.get().as_f32(), s.started)
        };

        let disp_w = if let Some(w) = self.width {
            w.as_f32().max(1.0)
        } else if root_w > 1.0 {
            root_w
        } else {
            DEFAULT_WIDTH
        };
        let disp_h = disp_w / ASPECT_RATIO;

        let phase_secs = match frozen {
            Some(d) => d.as_secs_f32(),
            None => started.elapsed().as_secs_f32(),
        };

        if frozen.is_none() && !reduced {
            let st_raf = state.clone();
            window.on_next_frame(move |_, cx| {
                st_raf.update(cx, |_, cx| cx.notify());
            });
        }

        let phase_bucket = if reduced {
            0
        } else if frozen.is_some() {
            (phase_secs * 1000.0).round() as u32
        } else {
            ((phase_secs * 60.0).floor() as u32) * 16
        };
        let frame_key = FrameKey {
            dark,
            reduced,
            phase_ms_bucket: phase_bucket,
        };

        let frame_img = state.update(cx, |s, _| {
            if let Some((k, ref im)) = s.last_frame
                && k == frame_key
            {
                return Some(im.clone());
            }
            let base = s.bases.entry(dark).or_insert_with(|| build_base(dark));
            let built = compose_frame(base, phase_secs, reduced);
            if let Some(ref im) = built {
                s.last_frame = Some((frame_key, im.clone()));
            }
            built
        });

        let aria_label = self
            .label
            .unwrap_or_else(|| SharedString::from(DEFAULT_LABEL));

        let st_w = state.clone();
        let st_notify = state.clone();
        let fixed_width = self.width;

        div()
            .id(self.id.clone())
            .role(Role::Image)
            .aria_label(aria_label)
            .test_support()
            .relative()
            .when_some(fixed_width, |d, w| d.w(w))
            .when(fixed_width.is_none(), |d| d.w_full())
            .h(px(disp_h))
            .when(fixed_width.is_none(), |d| {
                d.child(
                    canvas(
                        move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
                            let w = bounds.size.width;
                            let s = st_w.read(cx);
                            if w > px(1.) && (s.root_width.get() - w).abs() > px(1.) {
                                s.root_width.set(w);
                                let st = st_notify.clone();
                                window.on_next_frame(move |_, cx| {
                                    st.update(cx, |_, cx| cx.notify());
                                });
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                )
            })
            .when_some(frame_img, |d, im| {
                d.child(
                    img(im)
                        .absolute()
                        .inset_0()
                        .size_full()
                        .object_fit(ObjectFit::Contain),
                )
            })
    }
}
