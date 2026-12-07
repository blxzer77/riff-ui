//! riff-uiux `OutreachBranches`: 320 × 240 card illustration showing three
//! curved branch lines feeding Gmail, Slack, and Notion tiles with staggered
//! pastel pulses flowing down each branch and wrapping around each tile.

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
use swash::zeno::{Cap, Command, Fill, Join, Mask, Origin, PathData, Stroke, Style, Transform};

use crate::map_render::gaussian_blur_alpha;
use crate::theme::RiffTheme;
use style::{
    ASPECT_RATIO, BRANCH_END_FRAC, BRANCH_SPECS, DEFAULT_LABEL, DEFAULT_WIDTH, GLOW_STOPS,
    GMAIL_LEFT_BAR, GMAIL_LEFT_COLOR, GMAIL_RIGHT_BAR, GMAIL_RIGHT_STOPS, GMAIL_TOP_V,
    GMAIL_V_STOPS, GMAIL_VB_W, LEFT_TILE, Look, MID_TILE, NOTION_MARK, NOTION_PAGE, NOTION_VB_H,
    NOTION_VB_W, PULSE_DASHES, RAST_H, RAST_W, RIGHT_TILE, SLACK_BLUE, SLACK_GREEN, SLACK_RED,
    SLACK_VB_H, SLACK_VB_W, SLACK_YELLOW, TileRect, VIEW_H, VIEW_W, WRAP_END_FRAC, WRAP_START_FRAC,
    pulse_center_u, sample_bottom_edge_color, sample_pulse_color, sample_rgb_stops,
};

/// Deterministic pin overrides for stories and visual tests.
#[derive(Clone, Debug, Default)]
pub struct OutreachBranchesPin {
    pub freeze: Option<Duration>,
    pub reduced_motion: Option<bool>,
}

/// Card illustration of three lines branching out to Gmail, Slack, and Notion
/// tiles with staggered pastel pulses.
#[derive(IntoElement)]
pub struct OutreachBranches {
    id: ElementId,
    label: Option<SharedString>,
    width: Option<Pixels>,
    reduced_motion: bool,
    pin: Option<OutreachBranchesPin>,
}

impl OutreachBranches {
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
    pub fn pin(mut self, pin: OutreachBranchesPin) -> Self {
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

struct BranchGeometry {
    branch_path: &'static str,
    branch_len: f32,
    wrap_left: String,
    wrap_right: String,
    wrap_len: f32,
}

pub(crate) struct CachedBase {
    pub w: u32,
    pub h: u32,
    pub branches_pm: Vec<[f32; 4]>,
    pub tiles_pm: Vec<[f32; 4]>,
    branches: Vec<BranchGeometry>,
}

struct OutreachState {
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

fn rounded_rect_corners_svg(x: f32, y: f32, w: f32, h: f32, radii: [f32; 4]) -> String {
    let max_r = (w * 0.5).min(h * 0.5);
    let [r_tl, r_tr, r_br, r_bl] = radii.map(|r| r.clamp(0.0, max_r));
    let k = 0.552_284_8;
    let x1 = x + w;
    let y1 = y + h;
    let mut s = format!("M{:.4} {:.4}H{:.4}", x + r_tl, y, x1 - r_tr);
    if r_tr > 0.0 {
        let kt = r_tr * k;
        s.push_str(&format!(
            "C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}",
            x1 - r_tr + kt,
            y,
            x1,
            y + r_tr - kt,
            x1,
            y + r_tr
        ));
    }
    s.push_str(&format!("V{:.4}", y1 - r_br));
    if r_br > 0.0 {
        let kb = r_br * k;
        s.push_str(&format!(
            "C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}",
            x1,
            y1 - r_br + kb,
            x1 - r_br + kb,
            y1,
            x1 - r_br,
            y1
        ));
    }
    s.push_str(&format!("H{:.4}", x + r_bl));
    if r_bl > 0.0 {
        let kl = r_bl * k;
        s.push_str(&format!(
            "C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}",
            x + r_bl - kl,
            y1,
            x,
            y1 - r_bl + kl,
            x,
            y1 - r_bl
        ));
    }
    s.push_str(&format!("V{:.4}", y + r_tl));
    if r_tl > 0.0 {
        let kt = r_tl * k;
        s.push_str(&format!(
            "C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}",
            x,
            y + r_tl - kt,
            x + r_tl - kt,
            y,
            x + r_tl,
            y
        ));
    }
    s.push('Z');
    s
}

fn rounded_rect_svg(r: TileRect) -> String {
    rounded_rect_corners_svg(r.x, r.y, r.w, r.h, [r.rx; 4])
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

pub(crate) fn half_perimeter_svgs(r: TileRect) -> (String, String) {
    let rad = r.rx.min(r.w * 0.5).min(r.h * 0.5);
    let k = rad * 0.552_284_8;
    let cx = r.x + r.w * 0.5;
    let x1 = r.x + r.w;
    let y1 = r.y + r.h;

    let left = format!(
        "M{:.4} {:.4}L{:.4} {:.4}\
         C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}\
         L{:.4} {:.4}\
         C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}\
         L{:.4} {:.4}",
        cx,
        r.y,
        r.x + rad,
        r.y,
        r.x + rad - k,
        r.y,
        r.x,
        r.y + rad - k,
        r.x,
        r.y + rad,
        r.x,
        y1 - rad,
        r.x,
        y1 - rad + k,
        r.x + rad - k,
        y1,
        r.x + rad,
        y1,
        cx,
        y1,
    );
    let right = format!(
        "M{:.4} {:.4}L{:.4} {:.4}\
         C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}\
         L{:.4} {:.4}\
         C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}\
         L{:.4} {:.4}",
        cx,
        r.y,
        x1 - rad,
        r.y,
        x1 - rad + k,
        r.y,
        x1,
        r.y + rad - k,
        x1,
        r.y + rad,
        x1,
        y1 - rad,
        x1,
        y1 - rad + k,
        x1 - rad + k,
        y1,
        x1 - rad,
        y1,
        cx,
        y1,
    );
    (left, right)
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

/// Computes an accurate arc length for any SVG path (64-step cubic subdivision).
pub(crate) fn exact_path_arc_length(d: &str) -> f32 {
    let mut len = 0.0f32;
    let mut start = (0.0f32, 0.0f32);
    let mut cur = (0.0f32, 0.0f32);
    for cmd in d.commands() {
        match cmd {
            Command::MoveTo(p) => {
                start = (p.x, p.y);
                cur = start;
            }
            Command::LineTo(p) => {
                len += ((p.x - cur.0).powi(2) + (p.y - cur.1).powi(2)).sqrt();
                cur = (p.x, p.y);
            }
            Command::Close => {
                len += ((start.0 - cur.0).powi(2) + (start.1 - cur.1).powi(2)).sqrt();
                cur = start;
            }
            Command::QuadTo(c, p) => {
                let mut prev = cur;
                for step in 1..=32 {
                    let t = step as f32 / 32.0;
                    let mt = 1.0 - t;
                    let nx = mt * mt * cur.0 + 2.0 * mt * t * c.x + t * t * p.x;
                    let ny = mt * mt * cur.1 + 2.0 * mt * t * c.y + t * t * p.y;
                    len += ((nx - prev.0).powi(2) + (ny - prev.1).powi(2)).sqrt();
                    prev = (nx, ny);
                }
                cur = (p.x, p.y);
            }
            Command::CurveTo(c1, c2, p) => {
                let mut prev = cur;
                for step in 1..=64 {
                    let t = step as f32 / 64.0;
                    let mt = 1.0 - t;
                    let nx = mt * mt * mt * cur.0
                        + 3.0 * mt * mt * t * c1.x
                        + 3.0 * mt * t * t * c2.x
                        + t * t * t * p.x;
                    let ny = mt * mt * mt * cur.1
                        + 3.0 * mt * mt * t * c1.y
                        + 3.0 * mt * t * t * c2.y
                        + t * t * t * p.y;
                    len += ((nx - prev.0).powi(2) + (ny - prev.1).powi(2)).sqrt();
                    prev = (nx, ny);
                }
                cur = (p.x, p.y);
            }
        }
    }
    len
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

    // Tile fill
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

    // Bottom 4px inner sliver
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

    let left_a = rasterize_single(GMAIL_LEFT_BAR, Style::Fill(Fill::NonZero), s_tot, off, size);
    for (dst_p, &a) in dst.iter_mut().zip(left_a.iter()) {
        if a > 0 {
            over_pm(dst_p, GMAIL_LEFT_COLOR, a as f32 / 255.0);
        }
    }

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

fn paint_slack_logo(
    dst: &mut [[f32; 4]],
    ox: f32,
    oy: f32,
    box_size: f32,
    size: (u32, u32),
    scale: (f32, f32),
) {
    let (sx, sy) = scale;
    let logo_s = (box_size / SLACK_VB_W).min(box_size / SLACK_VB_H);
    let ax = ox + (box_size - SLACK_VB_W * logo_s) * 0.5;
    let ay = oy + (box_size - SLACK_VB_H * logo_s) * 0.5;
    let s_tot = (logo_s * sx, logo_s * sy);
    let off = (ax * sx, ay * sy);

    let r = 5.24f32;
    let shapes: [(String, [f32; 3]); 8] = [
        // Top-left blue
        (
            rounded_rect_corners_svg(13.12, 0.0, 10.48, 10.48, [r, r, 0.0, r]),
            SLACK_BLUE,
        ),
        (
            rounded_rect_corners_svg(0.0, 13.12, 23.60, 10.48, [r, r, r, r]),
            SLACK_BLUE,
        ),
        // Top-right green
        (
            rounded_rect_corners_svg(26.28, 0.0, 10.48, 23.60, [r, r, r, r]),
            SLACK_GREEN,
        ),
        (
            rounded_rect_corners_svg(39.40, 13.12, 10.48, 10.48, [r, r, r, 0.0]),
            SLACK_GREEN,
        ),
        // Bottom-left red
        (
            rounded_rect_corners_svg(0.0, 26.28, 10.48, 10.48, [r, 0.0, r, r]),
            SLACK_RED,
        ),
        (
            rounded_rect_corners_svg(13.12, 26.28, 10.48, 23.60, [r, r, r, r]),
            SLACK_RED,
        ),
        // Bottom-right yellow
        (
            rounded_rect_corners_svg(26.28, 26.28, 23.60, 10.48, [r, r, r, r]),
            SLACK_YELLOW,
        ),
        (
            rounded_rect_corners_svg(26.28, 39.40, 10.48, 10.48, [0.0, r, r, r]),
            SLACK_YELLOW,
        ),
    ];

    for (path, color) in shapes {
        let a_buf = rasterize_single(&path, Style::Fill(Fill::NonZero), s_tot, off, size);
        for (dst_p, &a) in dst.iter_mut().zip(a_buf.iter()) {
            if a > 0 {
                over_pm(dst_p, color, a as f32 / 255.0);
            }
        }
    }
}

pub(crate) fn build_base(dark: bool) -> CachedBase {
    let w = RAST_W;
    let h = RAST_H;
    let wi = w as usize;
    let n = wi * (h as usize);
    let sx = w as f32 / VIEW_W;
    let sy = h as f32 / VIEW_H;
    let look = Look::for_mode(dark);

    // 1. Static gray branch lines (underneath pulses & tiles)
    let mut branches_pm = vec![[0.0f32; 4]; n];
    let mut branch_st = Stroke::new(1.2);
    branch_st.cap(Cap::Round).join(Join::Round);
    let br_rgb = [
        look.branch_stroke[0],
        look.branch_stroke[1],
        look.branch_stroke[2],
    ];
    let br_a = look.branch_stroke[3];
    for &(path, _) in &BRANCH_SPECS {
        let a_buf = rasterize_single(path, Style::Stroke(branch_st), (sx, sy), (0.0, 0.0), (w, h));
        for (dst_p, &a) in branches_pm.iter_mut().zip(a_buf.iter()) {
            if a > 0 {
                over_pm(dst_p, br_rgb, (a as f32 / 255.0) * br_a);
            }
        }
    }

    // 2. Tiles + glow + logos (over branch pulses, under tile-wrap pulses)
    let mut tiles_pm = vec![[0.0f32; 4]; n];

    // Left tile + Gmail logo (x=57, y=146.07, w=30)
    paint_tile(&mut tiles_pm, LEFT_TILE, &look, (w, h), (sx, sy));
    paint_gmail_logo(&mut tiles_pm, 57.0, 146.07, 30.0, (w, h), (sx, sy));

    // Right tile + Notion 2-path logo (x=235, y=143, size=30)
    paint_tile(&mut tiles_pm, RIGHT_TILE, &look, (w, h), (sx, sy));
    {
        let logo_s = (30.0 / NOTION_VB_W).min(30.0 / NOTION_VB_H);
        let ox = 235.0 + (30.0 - NOTION_VB_W * logo_s) * 0.5;
        let oy = 143.0 + (30.0 - NOTION_VB_H * logo_s) * 0.5;
        let s_tot = (logo_s * sx, logo_s * sy);
        let off = (ox * sx, oy * sy);
        let page_a = rasterize_single(NOTION_PAGE, Style::Fill(Fill::NonZero), s_tot, off, (w, h));
        for (dst_p, &a) in tiles_pm.iter_mut().zip(page_a.iter()) {
            if a > 0 {
                over_pm(dst_p, look.notion_page, a as f32 / 255.0);
            }
        }
        let mark_a = rasterize_single(NOTION_MARK, Style::Fill(Fill::EvenOdd), s_tot, off, (w, h));
        for (dst_p, &a) in tiles_pm.iter_mut().zip(mark_a.iter()) {
            if a > 0 {
                over_pm(dst_p, look.notion_mark, a as f32 / 255.0);
            }
        }
    }

    // Glow under middle tile: cx=160, cy=184, rx=40, ry=13, blur stdDev=11, opacity=0.55
    {
        let ell = ellipse_svg(160.0, 184.0, 40.0, 13.0);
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
            let t = ((vx - 120.0) / 80.0).clamp(0.0, 1.0);
            let rgb = sample_rgb_stops(&GLOW_STOPS, t);
            let alpha = (a as f32 / 255.0) * 0.55;
            glow_raw[i] = [rgb[0] * alpha, rgb[1] * alpha, rgb[2] * alpha, alpha];
        }
        let glow_blur = gaussian_blur_pm(&glow_raw, w, h, 11.0 * sx);
        for (dst_p, &p) in tiles_pm.iter_mut().zip(glow_blur.iter()) {
            over_pm_premul(dst_p, p);
        }
    }

    // Middle tile + colored bottom edge + 4-color Slack logo (x=146, y=138, size=28)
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
    paint_slack_logo(&mut tiles_pm, 146.0, 138.0, 28.0, (w, h), (sx, sy));

    let branches = BRANCH_SPECS
        .iter()
        .map(|&(branch_path, tile)| {
            let (wrap_left, wrap_right) = half_perimeter_svgs(tile);
            let wrap_len = exact_path_arc_length(&wrap_left).max(1.0);
            BranchGeometry {
                branch_path,
                branch_len: exact_path_arc_length(branch_path).max(1.0),
                wrap_left,
                wrap_right,
                wrap_len,
            }
        })
        .collect();

    CachedBase {
        w,
        h,
        branches_pm,
        tiles_pm,
        branches,
    }
}

fn paint_pulse_layers(
    dst: &mut [[f32; 4]],
    path: &str,
    arc_len: f32,
    s_center: f32,
    stroke_w: f32,
    base_opacity: f32,
    size: (u32, u32),
) {
    let (w, h) = size;
    let wi = w as usize;
    let sx = w as f32 / VIEW_W;
    let sy = h as f32 / VIEW_H;
    let scale_u = arc_len / 100.0;

    for (dash_len, layer_op) in PULSE_DASHES {
        if s_center + dash_len * 0.5 <= 0.0 || s_center - dash_len * 0.5 >= 100.0 {
            continue;
        }
        let on = dash_len * scale_u;
        let off = 200.0 * scale_u;
        let period = on + off;
        let offset = ((dash_len * 0.5 - s_center) * scale_u).rem_euclid(period);
        let dashes = [on, off];
        let mut st = Stroke::new(stroke_w);
        st.cap(Cap::Round).join(Join::Round).dash(&dashes, offset);
        let a_buf = rasterize_single(path, Style::Stroke(st), (sx, sy), (0.0, 0.0), (w, h));
        let op = base_opacity * layer_op;
        for (i, &a) in a_buf.iter().enumerate() {
            if a == 0 {
                continue;
            }
            let vx = ((i % wi) as f32 + 0.5) / sx;
            over_pm(&mut dst[i], sample_pulse_color(vx), (a as f32 / 255.0) * op);
        }
    }
}

pub(crate) fn compose_frame_bgra(
    base: &CachedBase,
    phase_secs: f32,
    reduced_motion: bool,
) -> Vec<u8> {
    let size = (base.w, base.h);
    let n = (base.w as usize) * (base.h as usize);
    let mut frame_pm = base.branches_pm.clone();

    // 1. Branch pulses (0%..40%, strokeWidth=1.0, opacity=0.8) over gray branches
    if !reduced_motion {
        for (idx, br) in base.branches.iter().enumerate() {
            if let Some(s_center) = pulse_center_u(phase_secs, idx, 0.0, BRANCH_END_FRAC) {
                paint_pulse_layers(
                    &mut frame_pm,
                    br.branch_path,
                    br.branch_len,
                    s_center,
                    1.0,
                    0.8,
                    size,
                );
            }
        }
    }

    // 2. Composite glow + 3 tiles + 3 logos over branches & branch pulses
    for (dst_p, &tile_p) in frame_pm.iter_mut().zip(base.tiles_pm.iter()) {
        if tile_p[3] > 0.0 {
            over_pm_premul(dst_p, tile_p);
        }
    }

    // 3. Tile perimeter wrap pulses (23.3%..61.8%, strokeWidth=0.8, opacity=0.45)
    if !reduced_motion {
        for (idx, br) in base.branches.iter().enumerate() {
            if let Some(s_center) = pulse_center_u(phase_secs, idx, WRAP_START_FRAC, WRAP_END_FRAC)
            {
                for wrap_path in [&br.wrap_left, &br.wrap_right] {
                    paint_pulse_layers(
                        &mut frame_pm,
                        wrap_path,
                        br.wrap_len,
                        s_center,
                        0.8,
                        0.45,
                        size,
                    );
                }
            }
        }
    }

    // Premultiplied RGBA -> straight BGRA for GPUI RenderImage
    let mut bgra = vec![0u8; n * 4];
    for (i, &[r, g, b, a]) in frame_pm.iter().enumerate() {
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

impl RenderOnce for OutreachBranches {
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
                OutreachState {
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
            ((phase_secs * 30.0).floor() as u32) * 33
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
