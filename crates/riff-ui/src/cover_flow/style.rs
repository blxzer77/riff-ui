//! Exact 3D perspective geometry, light/dark token palette, deterministic
//! procedural album cover artwork, and 2× HiDPI software perspective renderer
//! for [`super::CoverFlow`].

use std::fmt;
use std::sync::Arc;

use gpui_kit::{Hsla, RenderImage};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

use super::CoverFlowItem;

pub(crate) const DEFAULT_ITEM_WIDTH: f32 = 280.0;
pub(crate) const DEFAULT_ITEM_HEIGHT: f32 = 280.0;
pub(crate) const DEFAULT_ANGLE: f32 = 50.0;
pub(crate) const DEFAULT_WIDTH: f32 = 680.0;

pub(crate) const CORNER_RADIUS: f32 = 12.0;
pub(crate) const REFLECTION_GAP: f32 = 2.0;
pub(crate) const REFLECTION_HEIGHT_RATIO: f32 = 0.32;
pub(crate) const REFLECTION_FADE_END: f32 = 0.85;
pub(crate) const EDGE_FADE_RATIO: f32 = 0.09;
pub(crate) const MAX_VISIBLE_DISTANCE: f32 = 8.0;

pub(crate) const NAV_BUTTON_SIZE: f32 = 32.0;
pub(crate) const TICK_HIT_SIZE: f32 = 14.0;
pub(crate) const TICK_PILL_HEIGHT: f32 = 5.0;
pub(crate) const TICK_PILL_IDLE_W: f32 = 5.0;
pub(crate) const TICK_PILL_ACTIVE_W: f32 = 14.0;

pub(crate) const SPRING_K: f32 = 190.0;
pub(crate) const SPRING_DAMPING_RATIO: f32 = 0.92;

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub ink: Hsla,
    pub muted: Hsla,
    pub card: Hsla,
    pub edge: Hsla,
    pub dim: Hsla,
    pub reflect: f32,
    pub ground: Hsla,
    pub tick: Hsla,
    pub nav: Hsla,
    pub nav_line: Hsla,
    pub focus: Hsla,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        if theme.mode.is_dark() {
            Self {
                dark: true,
                ink: hex(0xededed),
                muted: hex(0x8f8f8f),
                card: hex(0x1d1d20),
                edge: rgba(255, 255, 255, 0.10),
                dim: rgba(0, 0, 0, 0.50),
                reflect: 0.30,
                ground: rgba(0, 0, 0, 0.45),
                tick: rgba(255, 255, 255, 0.20),
                nav: hex(0x1d1d20),
                nav_line: rgba(255, 255, 255, 0.10),
                focus: rgba(255, 255, 255, 0.35),
            }
        } else {
            Self {
                dark: false,
                ink: hex(0x171717),
                muted: hex(0x8a8a8a),
                card: hex(0xf1f1f1),
                edge: rgba(0, 0, 0, 0.08),
                dim: rgba(255, 255, 255, 0.24),
                reflect: 0.22,
                ground: rgba(0, 0, 0, 0.16),
                tick: rgba(0, 0, 0, 0.16),
                nav: hex(0xffffff),
                nav_line: hex(0xe7e7e7),
                focus: rgba(23, 23, 23, 0.25),
            }
        }
    }
}

/// Built-in deterministic geometric album covers shared 1:1 with the reference
/// story adapter (`tools/reference/adapters/cover-flow.jsx`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CoverPreset {
    LowTide,
    NightDrive,
    PaperMoon,
    Alpenglow,
    Cobalt,
    AmberDrift,
    Moss,
}

impl CoverPreset {
    pub const ALL: [Self; 7] = [
        Self::LowTide,
        Self::NightDrive,
        Self::PaperMoon,
        Self::Alpenglow,
        Self::Cobalt,
        Self::AmberDrift,
        Self::Moss,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::LowTide => "low-tide",
            Self::NightDrive => "night-drive",
            Self::PaperMoon => "paper-moon",
            Self::Alpenglow => "alpenglow",
            Self::Cobalt => "cobalt",
            Self::AmberDrift => "amber-drift",
            Self::Moss => "moss",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "low-tide" => Some(Self::LowTide),
            "night-drive" => Some(Self::NightDrive),
            "paper-moon" => Some(Self::PaperMoon),
            "alpenglow" => Some(Self::Alpenglow),
            "cobalt" => Some(Self::Cobalt),
            "amber-drift" => Some(Self::AmberDrift),
            "moss" => Some(Self::Moss),
            _ => None,
        }
    }
}

/// Cover artwork source rendered onto a 3D perspective card in [`super::CoverFlow`].
#[derive(Clone)]
pub enum CoverArt {
    Preset(CoverPreset),
    Gradient([Hsla; 2]),
    Solid(Hsla),
    Image(Arc<RgbaImage>),
}

impl fmt::Debug for CoverArt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Preset(p) => f.debug_tuple("Preset").field(p).finish(),
            Self::Gradient(g) => f.debug_tuple("Gradient").field(g).finish(),
            Self::Solid(c) => f.debug_tuple("Solid").field(c).finish(),
            Self::Image(im) => f
                .debug_struct("Image")
                .field("width", &im.width())
                .field("height", &im.height())
                .finish(),
        }
    }
}

impl CoverArt {
    pub(crate) fn cache_tag(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        let mut mix_u64 = |v: u64| {
            h ^= v;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        };
        match self {
            Self::Preset(p) => {
                mix_u64(1);
                mix_u64(*p as u64);
            }
            Self::Gradient([a, b]) => {
                mix_u64(2);
                for c in [a.to_rgb(), b.to_rgb()] {
                    mix_u64(u64::from(c.r.to_bits()));
                    mix_u64(u64::from(c.g.to_bits()));
                    mix_u64(u64::from(c.b.to_bits()));
                    mix_u64(u64::from(c.a.to_bits()));
                }
            }
            Self::Solid(a) => {
                mix_u64(3);
                let c = a.to_rgb();
                mix_u64(u64::from(c.r.to_bits()));
                mix_u64(u64::from(c.g.to_bits()));
                mix_u64(u64::from(c.b.to_bits()));
                mix_u64(u64::from(c.a.to_bits()));
            }
            Self::Image(im) => {
                mix_u64(4);
                mix_u64(Arc::as_ptr(im) as usize as u64);
                mix_u64(u64::from(im.width()));
                mix_u64(u64::from(im.height()));
            }
        }
        h
    }
}

/* ---------- 3D Stage Layout & Projective Homography ---------- */

/// Responsive stage dimensions matching `cover-flow.tsx`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StageMetrics {
    pub container_w: f32,
    pub scale: f32,
    pub w: f32,
    pub h: f32,
    pub perspective: f32,
    pub gap: f32,
    pub step: f32,
    pub depth: f32,
    pub pad_top: f32,
    pub viewport_h: f32,
    pub ox: f32,
    pub oy: f32,
}

impl StageMetrics {
    pub fn compute(container_w: f32, item_width: f32, item_height: f32, reflection: bool) -> Self {
        let cw = container_w.max(1.0);
        let iw = item_width.max(1.0);
        let ih = item_height.max(1.0);
        let scale = (cw / (iw * 3.2)).clamp(0.5, 1.0);
        let w = (iw * scale).round();
        let h = (ih * scale).round();
        let perspective = (1000.0 * scale).round();
        let gap = iw * 0.78 * scale;
        let step = iw * 0.27 * scale;
        let depth = iw * 0.70 * scale;
        let pad_top = h * 0.08;
        let viewport_h = if reflection { h * 1.40 } else { h * 1.08 };
        let ox = cw * 0.5;
        let oy = pad_top + h * 0.5;
        Self {
            container_w: cw,
            scale,
            w,
            h,
            perspective,
            gap,
            step,
            depth,
            pad_top,
            viewport_h,
            ox,
            oy,
        }
    }
}

/// Exact CSS `perspective(P) translate3d(tx, 0, tz) rotateY(rot_y) scale(k)`
/// transform for a single cover card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CardTransform {
    pub d: f32,
    pub ad: f32,
    pub t: f32,
    pub dir: f32,
    pub tx: f32,
    pub tz: f32,
    pub rot_y_deg: f32,
    pub cos_a: f32,
    pub sin_a: f32,
    pub k: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ColumnInverse {
    pub u: f32,
    pub w_clip: f32,
    pub du_dsx: f32,
    pub dv_dsy: f32,
}

impl CardTransform {
    pub fn compute(index: usize, pos: f32, metrics: &StageMetrics, angle_deg: f32) -> Self {
        let d = index as f32 - pos;
        let ad = d.abs();
        let t = ad.min(1.0);
        let dir = if d > 0.0 {
            1.0
        } else if d < 0.0 {
            -1.0
        } else {
            0.0
        };
        let tx = dir * (t * metrics.gap + (ad - 1.0).max(0.0) * metrics.step);
        let tz = -t * metrics.depth;
        let rot_y_deg = -dir * t * angle_deg;
        let (sin_a, cos_a) = rot_y_deg.to_radians().sin_cos();
        let k = 1.0 - t * 0.08 - (ad - 1.0).clamp(0.0, 4.0) * 0.015;
        Self {
            d,
            ad,
            t,
            dir,
            tx,
            tz,
            rot_y_deg,
            cos_a,
            sin_a,
            k,
        }
    }

    /// Forward projective mapping from local card coordinates `(u, v)` to
    /// viewport CSS pixels `(sx, sy)`.
    #[inline]
    pub fn project_point(&self, u: f32, v: f32, metrics: &StageMetrics) -> Option<(f32, f32)> {
        let xw = self.tx + self.k * self.cos_a * u;
        let yw = self.k * v;
        let zw = self.tz - self.k * self.sin_a * u;
        let w_clip = (metrics.perspective - zw) / metrics.perspective;
        if w_clip <= 0.05 {
            return None;
        }
        Some((metrics.ox + xw / w_clip, metrics.oy + yw / w_clip))
    }

    /// Exact closed-form inverse homography along a screen column `sx`.
    /// Because `rotateY` only tilts around the vertical axis, `u`, `w_clip`,
    /// `du/dsx`, and `dv/dsy` are constant along every vertical pixel column.
    #[inline]
    pub fn unproject_column(&self, sx: f32, metrics: &StageMetrics) -> Option<ColumnInverse> {
        let dx = sx - metrics.ox;
        let p = metrics.perspective;
        let denom = self.k * (p * self.cos_a - dx * self.sin_a);
        if denom <= 1e-4 {
            return None;
        }
        let u = (dx * (p - self.tz) - p * self.tx) / denom;
        let w_clip = (p - self.tz + self.k * self.sin_a * u) / p;
        if w_clip <= 0.05 {
            return None;
        }
        let du_dsx = (p * w_clip) / denom;
        let dv_dsy = w_clip / self.k;
        Some(ColumnInverse {
            u,
            w_clip,
            du_dsx,
            dv_dsy,
        })
    }

    /// Exact inverse mapping from viewport CSS pixel `(sx, sy)` to local card
    /// coordinates `(u, v)`.
    #[inline]
    pub fn unproject_point(&self, sx: f32, sy: f32, metrics: &StageMetrics) -> Option<(f32, f32)> {
        let col = self.unproject_column(sx, metrics)?;
        let v = (sy - metrics.oy) * col.dv_dsy;
        Some((col.u, v))
    }
}

/// Signed distance + unit outward normal to a centered rounded rectangle of
/// half-extents `(half_w, half_h)` and corner radius `r`.
#[inline]
fn rounded_rect_sdf_and_normal(
    u: f32,
    v: f32,
    half_w: f32,
    half_h: f32,
    r: f32,
) -> (f32, f32, f32) {
    let bx = (half_w - r).max(0.0);
    let by = (half_h - r).max(0.0);
    let qx = u.abs() - bx;
    let qy = v.abs() - by;
    let su = if u >= 0.0 { 1.0 } else { -1.0 };
    let sv = if v >= 0.0 { 1.0 } else { -1.0 };
    if qx > 0.0 && qy > 0.0 {
        let len = qx.hypot(qy).max(1e-6);
        (len - r, su * qx / len, sv * qy / len)
    } else if qx > qy {
        (qx - r, su, 0.0)
    } else {
        (qy - r, 0.0, sv)
    }
}

/// Front-to-back 3D hit-test for clicks on the cover viewport.
pub(crate) fn hit_test_card(
    local_x: f32,
    local_y: f32,
    count: usize,
    pos: f32,
    metrics: &StageMetrics,
    angle_deg: f32,
) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let half_w = metrics.w * 0.5;
    let half_h = metrics.h * 0.5;
    let radius = CORNER_RADIUS.min(half_w).min(half_h);

    let mut order: Vec<(usize, f32)> = (0..count)
        .filter_map(|i| {
            let ad = (i as f32 - pos).abs();
            (ad <= MAX_VISIBLE_DISTANCE).then_some((i, ad))
        })
        .collect();
    order.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));

    for (i, _) in order {
        let xf = CardTransform::compute(i, pos, metrics, angle_deg);
        if let Some((u, v)) = xf.unproject_point(local_x, local_y, metrics) {
            let (sdf, _, _) = rounded_rect_sdf_and_normal(u, v, half_w, half_h, radius);
            if sdf <= 0.0 {
                return Some(i);
            }
        }
    }
    None
}

/* ---------- Procedural Album Cover Artwork (1:1 with cover-flow.jsx) ---------- */

#[inline]
const fn rgb_u8(r: u8, g: u8, b: u8) -> [f32; 3] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

#[inline]
fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[inline]
fn grad3_diag(x: f32, y: f32, c0: [f32; 3], c1: [f32; 3], c2: [f32; 3]) -> [f32; 3] {
    let t = ((x + y) / 560.0).clamp(0.0, 1.0);
    if t <= 0.5 {
        lerp_rgb(c0, c1, t * 2.0)
    } else {
        lerp_rgb(c1, c2, (t - 0.5) * 2.0)
    }
}

#[inline]
fn grad3_vert(y: f32, c0: [f32; 3], c1: [f32; 3], c2: [f32; 3]) -> [f32; 3] {
    let t = (y / 280.0).clamp(0.0, 1.0);
    if t <= 0.5 {
        lerp_rgb(c0, c1, t * 2.0)
    } else {
        lerp_rgb(c1, c2, (t - 0.5) * 2.0)
    }
}

#[inline]
fn blend_rgb(dst: &mut [f32; 3], src: [f32; 3], a: f32) {
    if a <= 0.0 {
        return;
    }
    let a = a.clamp(0.0, 1.0);
    let inv = 1.0 - a;
    dst[0] = src[0] * a + dst[0] * inv;
    dst[1] = src[1] * a + dst[1] * inv;
    dst[2] = src[2] * a + dst[2] * inv;
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn blend_circle(
    dst: &mut [f32; 3],
    x: f32,
    y: f32,
    cx: f32,
    cy: f32,
    r: f32,
    color: [f32; 3],
    opacity: f32,
    px_step: f32,
) {
    let dist = (x - cx).hypot(y - cy) - r;
    let cov = (0.5 - dist / px_step).clamp(0.0, 1.0);
    if cov > 0.0 {
        blend_rgb(dst, color, cov * opacity);
    }
}

#[allow(clippy::too_many_arguments)]
#[inline]
fn blend_ring(
    dst: &mut [f32; 3],
    x: f32,
    y: f32,
    cx: f32,
    cy: f32,
    r: f32,
    stroke_w: f32,
    color: [f32; 3],
    opacity: f32,
    px_step: f32,
) {
    let dist = ((x - cx).hypot(y - cy) - r).abs();
    let half_sw = stroke_w * 0.5;
    let cov = (0.5 - (dist - half_sw) / px_step).clamp(0.0, 1.0);
    if cov > 0.0 {
        blend_rgb(dst, color, cov * opacity);
    }
}

#[inline]
fn blend_band_y(
    dst: &mut [f32; 3],
    y: f32,
    y0: f32,
    y1: f32,
    color: [f32; 3],
    opacity: f32,
    px_step: f32,
) {
    let top_cov = (0.5 + (y - y0) / px_step).clamp(0.0, 1.0);
    let bot_cov = (0.5 + (y1 - y) / px_step).clamp(0.0, 1.0);
    let cov = top_cov.min(bot_cov);
    if cov > 0.0 {
        blend_rgb(dst, color, cov * opacity);
    }
}

fn sample_preset(preset: CoverPreset, u: f32, v: f32, px_step_280: f32) -> [f32; 3] {
    let x = u * 280.0;
    let y = v * 280.0;
    let step = px_step_280.max(0.25);

    match preset {
        CoverPreset::LowTide => {
            let mut col = grad3_diag(
                x,
                y,
                rgb_u8(0x0f, 0x29, 0x42),
                rgb_u8(0x2b, 0x67, 0x77),
                rgb_u8(0x84, 0xb6, 0xb8),
            );
            blend_circle(
                &mut col,
                x,
                y,
                140.0,
                118.0,
                62.0,
                rgb_u8(0xe8, 0xf1, 0xf2),
                0.22,
                step,
            );
            let hz_t = ((y - 176.0) / 104.0).clamp(0.0, 1.0);
            let hz_col = lerp_rgb(rgb_u8(0x0b, 0x1e, 0x30), rgb_u8(0x07, 0x13, 0x1f), hz_t);
            let hz_op = 0.55 + (0.82 - 0.55) * hz_t;
            blend_band_y(&mut col, y, 176.0, 280.0, hz_col, hz_op, step);
            blend_circle(
                &mut col,
                x,
                y,
                140.0,
                118.0,
                34.0,
                rgb_u8(0xf3, 0xec, 0xe1),
                0.92,
                step,
            );
            col
        }
        CoverPreset::NightDrive => {
            let mut col = grad3_diag(
                x,
                y,
                rgb_u8(0x10, 0x13, 0x22),
                rgb_u8(0x26, 0x21, 0x4a),
                rgb_u8(0x5d, 0x34, 0x6b),
            );
            blend_circle(
                &mut col,
                x,
                y,
                196.0,
                92.0,
                74.0,
                rgb_u8(0xf4, 0x72, 0xb6),
                0.24,
                step,
            );
            blend_circle(
                &mut col,
                x,
                y,
                86.0,
                206.0,
                86.0,
                rgb_u8(0x38, 0xbd, 0xf8),
                0.20,
                step,
            );
            blend_circle(
                &mut col,
                x,
                y,
                196.0,
                92.0,
                28.0,
                rgb_u8(0xfd, 0xe6, 0x8a),
                0.90,
                step,
            );
            col
        }
        CoverPreset::PaperMoon => {
            let mut col = grad3_vert(
                y,
                rgb_u8(0xec, 0xe7, 0xdf),
                rgb_u8(0xd8, 0xcf, 0xc2),
                rgb_u8(0xb7, 0xaa, 0x99),
            );
            blend_ring(
                &mut col,
                x,
                y,
                140.0,
                140.0,
                78.0,
                1.5,
                rgb_u8(0x26, 0x23, 0x20),
                0.28,
                step,
            );
            blend_circle(
                &mut col,
                x,
                y,
                140.0,
                140.0,
                52.0,
                rgb_u8(0x26, 0x23, 0x20),
                0.88,
                step,
            );
            blend_circle(
                &mut col,
                x,
                y,
                162.0,
                124.0,
                46.0,
                rgb_u8(0xe7, 0xe1, 0xd7),
                0.95,
                step,
            );
            col
        }
        CoverPreset::Alpenglow => {
            let mut col = grad3_diag(
                x,
                y,
                rgb_u8(0x24, 0x17, 0x34),
                rgb_u8(0x8b, 0x2f, 0x5c),
                rgb_u8(0xf0, 0x8a, 0x5d),
            );
            blend_circle(
                &mut col,
                x,
                y,
                140.0,
                134.0,
                78.0,
                rgb_u8(0xff, 0xd3, 0xa5),
                0.28,
                step,
            );
            blend_circle(
                &mut col,
                x,
                y,
                140.0,
                134.0,
                44.0,
                rgb_u8(0xff, 0xf1, 0xdc),
                0.94,
                step,
            );
            blend_band_y(
                &mut col,
                y,
                186.0,
                280.0,
                rgb_u8(0x1c, 0x10, 0x26),
                0.72,
                step,
            );
            blend_band_y(
                &mut col,
                y,
                186.0,
                190.0,
                rgb_u8(0xf7, 0xb2, 0x77),
                0.45,
                step,
            );
            col
        }
        CoverPreset::Cobalt => {
            let mut col = grad3_diag(
                x,
                y,
                rgb_u8(0x0c, 0x1b, 0x47),
                rgb_u8(0x1d, 0x4e, 0xd8),
                rgb_u8(0x60, 0xa5, 0xfa),
            );
            blend_circle(
                &mut col,
                x,
                y,
                96.0,
                174.0,
                74.0,
                rgb_u8(0xdb, 0xea, 0xfe),
                0.22,
                step,
            );
            blend_circle(
                &mut col,
                x,
                y,
                186.0,
                98.0,
                46.0,
                rgb_u8(0xef, 0xf6, 0xff),
                0.88,
                step,
            );
            blend_circle(
                &mut col,
                x,
                y,
                186.0,
                98.0,
                16.0,
                rgb_u8(0x1e, 0x3a, 0x8a),
                0.92,
                step,
            );
            col
        }
        CoverPreset::AmberDrift => {
            let mut col = grad3_diag(
                x,
                y,
                rgb_u8(0x3b, 0x1d, 0x0f),
                rgb_u8(0xb4, 0x53, 0x09),
                rgb_u8(0xf5, 0x9e, 0x0b),
            );
            blend_ring(
                &mut col,
                x,
                y,
                140.0,
                140.0,
                84.0,
                2.0,
                rgb_u8(0xfe, 0xf3, 0xc7),
                0.35,
                step,
            );
            blend_circle(
                &mut col,
                x,
                y,
                140.0,
                140.0,
                56.0,
                rgb_u8(0xfd, 0xe6, 0x8a),
                0.26,
                step,
            );
            blend_circle(
                &mut col,
                x,
                y,
                140.0,
                140.0,
                30.0,
                rgb_u8(0xff, 0xfb, 0xeb),
                0.92,
                step,
            );
            col
        }
        CoverPreset::Moss => {
            let mut col = grad3_diag(
                x,
                y,
                rgb_u8(0x10, 0x24, 0x1c),
                rgb_u8(0x1f, 0x51, 0x3f),
                rgb_u8(0x6e, 0xa3, 0x88),
            );
            blend_circle(
                &mut col,
                x,
                y,
                104.0,
                102.0,
                66.0,
                rgb_u8(0xd1, 0xfa, 0xe5),
                0.22,
                step,
            );
            blend_circle(
                &mut col,
                x,
                y,
                184.0,
                188.0,
                58.0,
                rgb_u8(0x0b, 0x1c, 0x15),
                0.45,
                step,
            );
            blend_circle(
                &mut col,
                x,
                y,
                140.0,
                140.0,
                36.0,
                rgb_u8(0xec, 0xfd, 0xf5),
                0.90,
                step,
            );
            col
        }
    }
}

fn sample_rgba_bilinear(img: &RgbaImage, u: f32, v: f32) -> [f32; 4] {
    let w = img.width();
    let h = img.height();
    if w == 0 || h == 0 {
        return [0.0; 4];
    }
    let fx = (u.clamp(0.0, 1.0) * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
    let fy = (v.clamp(0.0, 1.0) * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
    let x0 = fx.floor() as u32;
    let y0 = fy.floor() as u32;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;

    let fetch = |x: u32, y: u32| -> [f32; 4] {
        let p = img.get_pixel(x, y).0;
        [
            f32::from(p[0]) / 255.0,
            f32::from(p[1]) / 255.0,
            f32::from(p[2]) / 255.0,
            f32::from(p[3]) / 255.0,
        ]
    };
    let c00 = fetch(x0, y0);
    let c10 = fetch(x1, y0);
    let c01 = fetch(x0, y1);
    let c11 = fetch(x1, y1);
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

#[allow(clippy::too_many_arguments)]
fn sample_art_rgb(
    art: &CoverArt,
    u_card: f32,
    v_card: f32,
    drift_u: f32,
    box_w: f32,
    box_h: f32,
    card_per_rast_px: f32,
    card_bg: [f32; 3],
) -> [f32; 3] {
    let side = box_w.max(box_h).max(1.0);
    let art_u = (u_card - drift_u) / side + 0.5;
    let art_v = v_card / side + 0.5;

    match art {
        CoverArt::Preset(preset) => {
            let px_step_280 = (280.0 / side) * card_per_rast_px;
            sample_preset(*preset, art_u, art_v, px_step_280)
        }
        CoverArt::Gradient([a, b]) => {
            let ca = a.to_rgb();
            let cb = b.to_rgb();
            let t = ((art_u + art_v) * 0.5).clamp(0.0, 1.0);
            let mut out = card_bg;
            let rgb = lerp_rgb([ca.r, ca.g, ca.b], [cb.r, cb.g, cb.b], t);
            let alpha = ca.a + (cb.a - ca.a) * t;
            blend_rgb(&mut out, rgb, alpha);
            out
        }
        CoverArt::Solid(c) => {
            let cr = c.to_rgb();
            let mut out = card_bg;
            blend_rgb(&mut out, [cr.r, cr.g, cr.b], cr.a);
            out
        }
        CoverArt::Image(img) => {
            let iw = img.width().max(1) as f32;
            let ih = img.height().max(1) as f32;
            let scale_cover = (box_w / iw).max(box_h / ih);
            let disp_w = iw * scale_cover;
            let disp_h = ih * scale_cover;
            let iu = (u_card - drift_u) / disp_w + 0.5;
            let iv = v_card / disp_h + 0.5;
            let s = sample_rgba_bilinear(img, iu, iv);
            let mut out = card_bg;
            blend_rgb(&mut out, [s[0], s[1], s[2]], s[3]);
            out
        }
    }
}

/* ---------- 2× HiDPI Software 3D Stage Compositor ---------- */

#[inline]
fn over_pm(dst: &mut [f32; 4], src_rgb: [f32; 3], src_a: f32) {
    if src_a <= 1e-5 {
        return;
    }
    let a = src_a.clamp(0.0, 1.0);
    let inv = 1.0 - a;
    dst[0] = src_rgb[0] * a + dst[0] * inv;
    dst[1] = src_rgb[1] * a + dst[1] * inv;
    dst[2] = src_rgb[2] * a + dst[2] * inv;
    dst[3] = a + dst[3] * inv;
}

#[inline]
fn hsla_rgb_a(c: Hsla) -> ([f32; 3], f32) {
    let r = c.to_rgb();
    ([r.r, r.g, r.b], r.a)
}

pub(crate) struct RenderStageParams<'a> {
    pub items: &'a [CoverFlowItem],
    pub pos: f32,
    pub metrics: &'a StageMetrics,
    pub angle_deg: f32,
    pub reflection: bool,
    pub look: &'a Look,
    pub sf: f32,
}

#[allow(clippy::too_many_arguments)]
#[inline]
fn shade_surface_rgb(
    art: &CoverArt,
    u: f32,
    v: f32,
    xf: &CardTransform,
    metrics: &StageMetrics,
    drift_u: f32,
    box_w: f32,
    box_h: f32,
    card_per_rast_px: f32,
    border_cov: f32,
    card_bg: [f32; 3],
    dim_rgb: [f32; 3],
    dim_a: f32,
    edge_rgb: [f32; 3],
    edge_a: f32,
) -> [f32; 3] {
    let mut rgb = sample_art_rgb(art, u, v, drift_u, box_w, box_h, card_per_rast_px, card_bg);

    // Turning dim overlay (--ui-cf-dim at opacity t)
    if xf.t > 1e-4 {
        blend_rgb(&mut rgb, dim_rgb, dim_a * xf.t);

        // Directional white sheen facing the center:
        // linear-gradient(90deg/270deg, rgba(255,255,255,0.22), transparent 45%) at opacity t * 0.9
        let frac_x = (u / metrics.w + 0.5).clamp(0.0, 1.0);
        let sheen_t = if xf.d > 0.0 {
            (1.0 - frac_x / 0.45).clamp(0.0, 1.0)
        } else {
            (1.0 - (1.0 - frac_x) / 0.45).clamp(0.0, 1.0)
        };
        let sheen_a = 0.22 * sheen_t * (xf.t * 0.9);
        if sheen_a > 1e-4 {
            blend_rgb(&mut rgb, [1.0, 1.0, 1.0], sheen_a);
        }
    }

    // Hairline 1px inset border (--ui-cf-edge)
    if border_cov > 1e-4 {
        blend_rgb(&mut rgb, edge_rgb, edge_a * border_cov);
    }

    rgb
}

pub(crate) fn render_stage_image(params: &RenderStageParams<'_>) -> Option<Arc<RenderImage>> {
    let metrics = params.metrics;
    let sf = params.sf.max(0.5);
    let wi = (metrics.container_w * sf).round().max(1.0) as usize;
    let hi = (metrics.viewport_h * sf).round().max(1.0) as usize;
    let mut pm = vec![[0.0f32; 4]; wi * hi];

    let half_w = metrics.w * 0.5;
    let half_h = metrics.h * 0.5;
    let radius = CORNER_RADIUS.min(half_w).min(half_h);
    let box_w = metrics.w * 1.16;
    let box_h = metrics.h;
    let ref_top = half_h + REFLECTION_GAP;
    let ref_h = metrics.h * REFLECTION_HEIGHT_RATIO;
    let ref_visible_bot = ref_top + ref_h * REFLECTION_FADE_END;

    let (card_bg, _) = hsla_rgb_a(params.look.card);
    let (dim_rgb, dim_a) = hsla_rgb_a(params.look.dim);
    let (edge_rgb, edge_a) = hsla_rgb_a(params.look.edge);
    let (ground_rgb, ground_a) = hsla_rgb_a(params.look.ground);

    // Painter's order: furthest (largest |d|) first, center painted last on top.
    let mut order: Vec<(usize, f32)> = (0..params.items.len())
        .filter_map(|i| {
            let ad = (i as f32 - params.pos).abs();
            (ad <= MAX_VISIBLE_DISTANCE).then_some((i, ad))
        })
        .collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    for (idx, _) in order {
        let item = &params.items[idx];
        let xf = CardTransform::compute(idx, params.pos, metrics, params.angle_deg);
        let drift_u = xf.d.clamp(-1.5, 1.5) * -0.05 * box_w;

        // 1. Soft ground contact shadow ellipse beneath each card (.ui-cf__ground)
        if let (Some((lx, _)), Some((rx_pt, _)), Some((gx, gy))) = (
            xf.project_point(-half_w, half_h, metrics),
            xf.project_point(half_w, half_h, metrics),
            xf.project_point(0.0, half_h, metrics),
        ) {
            let shadow_rx = ((rx_pt - lx).abs() * 0.5 * 0.92).max(8.0);
            let shadow_ry = (10.0 * metrics.scale).max(4.5);
            let shadow_cy = gy
                + if params.reflection {
                    2.5 * metrics.scale
                } else {
                    -1.5 * metrics.scale
                };
            let fade_card = (1.0 - xf.t * 0.7).max(0.0);
            let base_a = ground_a * fade_card;
            if base_a > 1e-4 {
                let gx0 =
                    (((gx - shadow_rx * 2.2) * sf).floor() as isize).clamp(0, wi as isize) as usize;
                let gx1 =
                    (((gx + shadow_rx * 2.2) * sf).ceil() as isize).clamp(0, wi as isize) as usize;
                let gy0 = (((shadow_cy - shadow_ry * 2.2) * sf).floor() as isize)
                    .clamp(0, hi as isize) as usize;
                let gy1 = (((shadow_cy + shadow_ry * 2.2) * sf).ceil() as isize)
                    .clamp(0, hi as isize) as usize;

                for py_i in gy0..gy1 {
                    let sy = (py_i as f32 + 0.5) / sf;
                    let ny = (sy - shadow_cy) / shadow_ry;
                    let ny2 = ny * ny;
                    if ny2 > 4.6 {
                        continue;
                    }
                    let bot_fade = if params.reflection {
                        1.0
                    } else {
                        ((metrics.viewport_h - sy) / (4.0 * metrics.scale)).clamp(0.0, 1.0)
                    };
                    let row = py_i * wi;
                    for px_i in gx0..gx1 {
                        let sx = (px_i as f32 + 0.5) / sf;
                        let nx = (sx - gx) / shadow_rx;
                        let r2 = nx * nx + ny2;
                        if r2 < 4.6 {
                            let a = base_a * (-r2 * 1.15).exp() * bot_fade;
                            if a > 1e-4 {
                                over_pm(&mut pm[row + px_i], ground_rgb, a);
                            }
                        }
                    }
                }
            }
        }

        // Compute tight horizontal raster range from projected left/right edges
        let (Some((sx_l, _)), Some((sx_r, _))) = (
            xf.project_point(-half_w, 0.0, metrics),
            xf.project_point(half_w, 0.0, metrics),
        ) else {
            continue;
        };
        let sx_min = sx_l.min(sx_r) - 3.0;
        let sx_max = sx_l.max(sx_r) + 3.0;
        let x0 = ((sx_min * sf).floor() as isize).clamp(0, wi as isize) as usize;
        let x1 = ((sx_max * sf).ceil() as isize).clamp(0, wi as isize) as usize;

        for px_i in x0..x1 {
            let sx = (px_i as f32 + 0.5) / sf;
            let Some(col) = xf.unproject_column(sx, metrics) else {
                continue;
            };
            let col_pad = (col.du_dsx / sf).max(1.0) * 2.0;
            if col.u.abs() > half_w + col_pad {
                continue;
            }
            let k_over_w = xf.k / col.w_clip;

            // 2. Mirror reflection directly below the card (transformed in same 3D plane)
            if params.reflection && params.look.reflect > 1e-4 {
                let sy_ref_top = metrics.oy + ref_top * k_over_w;
                let sy_ref_bot = metrics.oy + ref_visible_bot * k_over_w;
                let ry0 = ((sy_ref_top * sf).floor() as isize - 2).clamp(0, hi as isize) as usize;
                let ry1 = ((sy_ref_bot * sf).ceil() as isize + 2).clamp(0, hi as isize) as usize;

                for py_i in ry0..ry1 {
                    let sy = (py_i as f32 + 0.5) / sf;
                    let dy = sy - metrics.oy;
                    let v_world = dy * col.dv_dsy;
                    let ref_y = v_world - ref_top;
                    if ref_y < -2.0 * (col.dv_dsy / sf) {
                        continue;
                    }
                    let rf = (ref_y / ref_h).max(0.0);
                    if rf >= REFLECTION_FADE_END {
                        continue;
                    }
                    let fade = (1.0 - rf / REFLECTION_FADE_END).clamp(0.0, 1.0);
                    let src_v = half_h - ref_y;

                    let (sdf, nx, ny) =
                        rounded_rect_sdf_and_normal(col.u, src_v, half_w, half_h, radius);
                    let dv_dsx = (dy * xf.sin_a * col.du_dsx) / metrics.perspective;
                    // For src_v = half_h - (v_world - ref_top), d(src_v)/d(v_world) = -1.
                    let grad_sx = nx * col.du_dsx - ny * dv_dsx;
                    let grad_sy = -ny * col.dv_dsy;
                    let card_per_rast_px = (grad_sx.hypot(grad_sy) / sf).max(1e-4);

                    let outer_cov = (0.5 - sdf / card_per_rast_px).clamp(0.0, 1.0);
                    if outer_cov <= 1e-4 {
                        continue;
                    }
                    let inner_cov = (0.5 - (sdf + 1.0) / card_per_rast_px).clamp(0.0, 1.0);
                    let border_cov = (outer_cov - inner_cov).max(0.0);

                    let rgb = shade_surface_rgb(
                        &item.art,
                        col.u,
                        src_v,
                        &xf,
                        metrics,
                        drift_u,
                        box_w,
                        box_h,
                        card_per_rast_px,
                        border_cov,
                        card_bg,
                        dim_rgb,
                        dim_a,
                        edge_rgb,
                        edge_a,
                    );
                    let alpha = outer_cov * params.look.reflect * fade;
                    over_pm(&mut pm[py_i * wi + px_i], rgb, alpha);
                }
            }

            // 3. Main card face
            let sy_top = metrics.oy - half_h * k_over_w;
            let sy_bot = metrics.oy + half_h * k_over_w;
            let y0 = ((sy_top * sf).floor() as isize - 2).clamp(0, hi as isize) as usize;
            let y1 = ((sy_bot * sf).ceil() as isize + 2).clamp(0, hi as isize) as usize;

            for py_i in y0..y1 {
                let sy = (py_i as f32 + 0.5) / sf;
                let dy = sy - metrics.oy;
                let v = dy * col.dv_dsy;
                let (sdf, nx, ny) = rounded_rect_sdf_and_normal(col.u, v, half_w, half_h, radius);
                let dv_dsx = (dy * xf.sin_a * col.du_dsx) / metrics.perspective;
                let grad_sx = nx * col.du_dsx + ny * dv_dsx;
                let grad_sy = ny * col.dv_dsy;
                let card_per_rast_px = (grad_sx.hypot(grad_sy) / sf).max(1e-4);

                let outer_cov = (0.5 - sdf / card_per_rast_px).clamp(0.0, 1.0);
                if outer_cov <= 1e-4 {
                    continue;
                }
                let inner_cov = (0.5 - (sdf + 1.0) / card_per_rast_px).clamp(0.0, 1.0);
                let border_cov = (outer_cov - inner_cov).max(0.0);

                let rgb = shade_surface_rgb(
                    &item.art,
                    col.u,
                    v,
                    &xf,
                    metrics,
                    drift_u,
                    box_w,
                    box_h,
                    card_per_rast_px,
                    border_cov,
                    card_bg,
                    dim_rgb,
                    dim_a,
                    edge_rgb,
                    edge_a,
                );
                over_pm(&mut pm[py_i * wi + px_i], rgb, outer_cov);
            }
        }
    }

    // Apply 9% left/right horizontal viewport fade mask and convert premultiplied
    // RGBA -> straight BGRA for GPUI RenderImage.
    let mut bgra = vec![0u8; wi * hi * 4];
    let inv_wi = 1.0 / wi as f32;
    for py_i in 0..hi {
        let row = py_i * wi;
        for px_i in 0..wi {
            let [r, g, b, a] = pm[row + px_i];
            if a <= 1e-4 {
                continue;
            }
            let x_frac = (px_i as f32 + 0.5) * inv_wi;
            let edge_mask = (x_frac / EDGE_FADE_RATIO)
                .min((1.0 - x_frac) / EDGE_FADE_RATIO)
                .clamp(0.0, 1.0);
            let out_a = a * edge_mask;
            if out_a <= 1e-4 {
                continue;
            }
            let inv = 1.0 / a;
            let dst = (row + px_i) * 4;
            bgra[dst] = ((b * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
            bgra[dst + 1] = ((g * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
            bgra[dst + 2] = ((r * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
            bgra[dst + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    let img = RgbaImage::from_raw(wi as u32, hi as u32, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}
