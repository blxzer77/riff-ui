//! Exact geometry, light/dark CSS tokens, 3D projective homography, vector
//! toolbar & app brand icons, `swash` Inter glyph rendering, and 2× HiDPI
//! software compositor for [`super::InspectComposer`].

use std::sync::Arc;

use gpui_kit::{FontWeight, Hsla, RenderImage};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::FontRef;
use swash::scale::{Render, ScaleContext, Source, image::Image as SwashImage};
use swash::zeno::{Cap, Fill, Format, Join, Mask, Origin, Stroke, Style, Transform, Vector};

use crate::paint::{hex, parse_svg_path, rgba};
use crate::theme::RiffTheme;

use super::InspectComposerRow;

pub(crate) const OUTER_W: f32 = 394.0;
pub(crate) const OUTER_H: f32 = 388.0;
pub(crate) const PAD_TOP: f32 = 168.0;
pub(crate) const PAD_SIDE: f32 = 64.0;
pub(crate) const STAGE_PAD_TOP: f32 = 22.0;
pub(crate) const STAGE_PAD_SIDE: f32 = 10.0;

pub(crate) const CARD_W: f32 = 320.0;
pub(crate) const WRITE_H: f32 = 106.0;
pub(crate) const FOOT_H: f32 = 36.0;
pub(crate) const CARD_H: f32 = WRITE_H + FOOT_H;
pub(crate) const CARD_RADIUS: f32 = 16.0;
pub(crate) const ABOVE_GAP: f32 = 6.0;

pub(crate) const PERSPECTIVE_PX: f32 = 1100.0;
pub(crate) const TILT_X_DEG: f32 = 30.0;
pub(crate) const TILT_Y_DEG: f32 = -14.0;
pub(crate) const TILT_Z_DEG: f32 = 7.0;

pub(crate) const DEFAULT_HOLD_MS: u64 = 1600;
pub(crate) const DEFAULT_DELAY_MS: u64 = 600;

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub card: Hsla,
    pub tray: Hsla,
    pub hint: Hsla,
    pub icon: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub fill: Hsla,
    pub line: Hsla,
    pub blue: Hsla,
    pub red: Hsla,
    pub hatch: Hsla,
    pub dash: Hsla,
    pub handle: Hsla,
    pub outer_ring: Hsla,
    pub shadow_near: f32,
    pub shadow_far: f32,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        if theme.mode.is_dark() {
            Self {
                dark: true,
                card: hex(0x1c1c1f),
                tray: hex(0x141416),
                hint: rgba(255, 255, 255, 0.38),
                icon: rgba(255, 255, 255, 0.55),
                muted: rgba(255, 255, 255, 0.50),
                faint: rgba(255, 255, 255, 0.30),
                fill: rgba(255, 255, 255, 0.08),
                line: rgba(255, 255, 255, 0.08),
                blue: hex(0x3b82f6),
                red: hex(0xff3b30),
                hatch: rgba(96, 165, 250, 0.32),
                dash: rgba(96, 165, 250, 0.85),
                handle: hex(0x19191b),
                outer_ring: rgba(255, 255, 255, 0.10),
                shadow_near: 0.36,
                shadow_far: 0.28,
            }
        } else {
            Self {
                dark: false,
                card: hex(0xffffff),
                tray: hex(0xf5f5f5),
                hint: rgba(0, 0, 0, 0.36),
                icon: rgba(0, 0, 0, 0.447),
                muted: rgba(0, 0, 0, 0.45),
                faint: rgba(0, 0, 0, 0.27),
                fill: rgba(0, 0, 0, 0.06),
                line: rgba(0, 0, 0, 0.06),
                blue: hex(0x4f8ff7),
                red: hex(0xff3b30),
                hatch: rgba(79, 143, 247, 0.30),
                dash: rgba(79, 143, 247, 0.85),
                handle: hex(0xffffff),
                outer_ring: rgba(0, 0, 0, 0.06),
                shadow_near: 0.06,
                shadow_far: 0.11,
            }
        }
    }
}

/* ---------- Exact 3D CSS Perspective Homography ---------- */

#[derive(Clone, Copy, Debug)]
pub(crate) struct PlaneHomography {
    pub ox: f32,
    pub oy: f32,
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    g: f32,
    h: f32,
    det: f32,
}

impl PlaneHomography {
    pub fn build(mirror: bool, flat: bool) -> Self {
        let ox = if mirror { OUTER_W - PAD_SIDE } else { PAD_SIDE };
        let oy = PAD_TOP;
        if flat {
            return Self {
                ox,
                oy,
                a: 1.0,
                b: 0.0,
                c: 0.0,
                d: 1.0,
                g: 0.0,
                h: 0.0,
                det: 1.0,
            };
        }

        let rx = TILT_X_DEG.to_radians();
        let ry = (if mirror { -TILT_Y_DEG } else { TILT_Y_DEG }).to_radians();
        let rz = (if mirror { -TILT_Z_DEG } else { TILT_Z_DEG }).to_radians();

        let (sx, cx) = rx.sin_cos();
        let (sy, cy) = ry.sin_cos();
        let (sz, cz) = rz.sin_cos();

        let r00 = cy * cz;
        let r10 = cx * sz + sx * sy * cz;
        let r20 = sx * sz - cx * sy * cz;

        let r01 = -cy * sz;
        let r11 = cx * cz - sx * sy * sz;
        let r21 = sx * cz + cx * sy * sz;

        let g = -r20 / PERSPECTIVE_PX;
        let h = -r21 / PERSPECTIVE_PX;
        let det = r00 * r11 - r01 * r10;

        Self {
            ox,
            oy,
            a: r00,
            b: r01,
            c: r10,
            d: r11,
            g,
            h,
            det,
        }
    }

    #[cfg(test)]
    #[inline]
    pub fn project(&self, u: f32, v: f32) -> Option<(f32, f32)> {
        let w = self.g * u + self.h * v + 1.0;
        if w <= 0.05 {
            return None;
        }
        Some((
            self.ox + (self.a * u + self.b * v) / w,
            self.oy + (self.c * u + self.d * v) / w,
        ))
    }

    #[inline]
    pub fn unproject(&self, sx: f32, sy: f32) -> Option<(f32, f32)> {
        let dx = sx - self.ox;
        let dy = sy - self.oy;
        let q = (self.c * self.h - self.d * self.g) * dx
            + (self.b * self.g - self.a * self.h) * dy
            + self.det;
        if q.abs() <= 1e-4 {
            return None;
        }
        Some((
            (self.d * dx - self.b * dy) / q,
            (-self.c * dx + self.a * dy) / q,
        ))
    }
}

/* ---------- Exact Row Geometry ---------- */

/// Exact geometry of one inspectable row (`Message`, `Toolbar`, or `Footer`)
/// relative to its owning card's top-left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RowSpec {
    pub rx: f32,
    pub ry: f32,
    pub rw: f32,
    pub rh: f32,
    pub on_above_card: bool,
}

pub(crate) fn row_spec(row: InspectComposerRow, has_above: bool) -> RowSpec {
    match row {
        InspectComposerRow::Message => RowSpec {
            rx: 14.0,
            ry: 14.0,
            rw: 292.0,
            rh: 40.0,
            on_above_card: false,
        },
        InspectComposerRow::Toolbar => RowSpec {
            rx: 10.0,
            ry: 68.0,
            rw: 300.0,
            rh: 28.0,
            on_above_card: false,
        },
        InspectComposerRow::Footer => RowSpec {
            rx: 6.0,
            ry: WRITE_H,
            rw: 308.0,
            rh: FOOT_H,
            on_above_card: has_above,
        },
    }
}

/* ---------- SVG Paths for Toolbar, Folder, Mini Brand Logos & Cursor ---------- */

const PLUS_PATH_16: &str = "M8 2.5c.28 0 .5.22.5.5v4.5H13a.5.5 0 0 1 0 1H8.5V13a.5.5 0 0 1-1 0V8.5H3a.5.5 0 0 1 0-1h4.5V3c0-.28.22-.5.5-.5Z";

const HAND_ICON_PATHS_24: [&str; 2] = [
    "M18 11V6a2 2 0 0 0-2-2a2 2 0 0 0-2 2M14 10V4a2 2 0 0 0-2-2a2 2 0 0 0-2 2v2M10 10.5V6a2 2 0 0 0-2-2a2 2 0 0 0-2 2v8",
    "M18 8a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-5.99-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15",
];

const CHEVRON_DOWN_24: &str = "M6 9l6 6 6-6";

const MIC_PATHS_24: [&str; 2] = [
    "M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z",
    "M19 10v2a7 7 0 0 1-14 0v-2M12 19v3",
];

const SEND_UP_24: &str = "M12 19V5M6 11l6-6 6 6";

const FOLDER_BACK_67: &str = "M11.17 15.35V32H55.84V23.73C55.84 19.87 52.71 16.75 48.86 16.75H33.50L29.58 10.86C28.54 9.31 26.80 8.37 24.93 8.37H18.15C14.30 8.37 11.17 11.50 11.17 15.35Z";
const FOLDER_FRONT_67: &str = "M6.59 42.38C5.20 35.40 8.48 30.71 17.27 30.71H49.73C58.52 30.71 61.80 35.40 60.41 42.38C58.90 49.93 58.15 53.71 54.71 56.49C51.69 58.63 47.48 58.63 39.05 58.63H27.95C19.52 58.63 15.31 58.63 12.30 56.49C8.85 53.71 8.10 49.93 6.59 42.38Z";

const GMAIL_PATHS_24: [(&str, [f32; 3]); 5] = [
    (
        "M1.636 20.182h3.818V10.91L0 6.818v11.727c0 .903.733 1.637 1.636 1.637Z",
        [
            0x42 as f32 / 255.0,
            0x85 as f32 / 255.0,
            0xf4 as f32 / 255.0,
        ],
    ),
    (
        "M18.545 20.182h3.819c.903 0 1.636-.734 1.636-1.637V6.818L18.545 10.91Z",
        [
            0x34 as f32 / 255.0,
            0xa8 as f32 / 255.0,
            0x53 as f32 / 255.0,
        ],
    ),
    (
        "M18.545 4.364v6.545L24 6.818V4.636c0-2.023-2.31-3.177-3.927-1.963Z",
        [
            0xfb as f32 / 255.0,
            0xbc as f32 / 255.0,
            0x04 as f32 / 255.0,
        ],
    ),
    (
        "M5.455 10.91V4.363L12 9.273l6.545-4.91v6.546L12 15.818Z",
        [
            0xea as f32 / 255.0,
            0x43 as f32 / 255.0,
            0x35 as f32 / 255.0,
        ],
    ),
    (
        "M0 4.636v2.182l5.455 4.091V4.364L3.927 2.673C2.31 1.459 0 2.613 0 4.636Z",
        [
            0xc5 as f32 / 255.0,
            0x22 as f32 / 255.0,
            0x1f as f32 / 255.0,
        ],
    ),
];

const SLACK_PATHS_24: [(&str, [f32; 3]); 4] = [
    (
        "M8.834 5.042a2.528 2.528 0 0 1-2.521-2.52A2.528 2.528 0 0 1 8.834 0a2.528 2.528 0 0 1 2.521 2.522v2.52H8.834zM8.834 6.313a2.528 2.528 0 0 1 2.521 2.521 2.528 2.528 0 0 1-2.521 2.521H2.522A2.528 2.528 0 0 1 0 8.834a2.528 2.528 0 0 1 2.522-2.521h6.312z",
        [
            0x36 as f32 / 255.0,
            0xc5 as f32 / 255.0,
            0xf0 as f32 / 255.0,
        ],
    ),
    (
        "M18.956 8.834a2.528 2.528 0 0 1 2.522-2.521A2.528 2.528 0 0 1 24 8.834a2.528 2.528 0 0 1-2.522 2.521h-2.522V8.834zM17.688 8.834a2.528 2.528 0 0 1-2.523 2.521 2.527 2.527 0 0 1-2.52-2.521V2.522A2.527 2.527 0 0 1 15.165 0a2.528 2.528 0 0 1 2.523 2.522v6.312z",
        [
            0x2e as f32 / 255.0,
            0xb6 as f32 / 255.0,
            0x7d as f32 / 255.0,
        ],
    ),
    (
        "M5.042 15.165a2.528 2.528 0 0 1-2.52 2.523A2.528 2.528 0 0 1 0 15.165a2.527 2.527 0 0 1 2.522-2.52h2.52v2.52zM6.313 15.165a2.527 2.527 0 0 1 2.521-2.52 2.527 2.527 0 0 1 2.521 2.52v6.313A2.528 2.528 0 0 1 8.834 24a2.528 2.528 0 0 1-2.521-2.522v-6.313z",
        [
            0xe0 as f32 / 255.0,
            0x1e as f32 / 255.0,
            0x5a as f32 / 255.0,
        ],
    ),
    (
        "M15.165 18.956a2.528 2.528 0 0 1 2.523 2.522A2.528 2.528 0 0 1 15.165 24a2.527 2.527 0 0 1-2.52-2.522v-2.522h2.52zM15.165 17.688a2.527 2.527 0 0 1-2.52-2.523 2.526 2.526 0 0 1 2.52-2.52h6.313A2.527 2.527 0 0 1 24 15.165a2.528 2.528 0 0 1-2.522 2.523h-6.313z",
        [
            0xec as f32 / 255.0,
            0xb2 as f32 / 255.0,
            0x2e as f32 / 255.0,
        ],
    ),
];

const CLICKUP_STROKES_24: [(&str, [f32; 3]); 4] = [
    (
        "M4 10.5L12 3.8",
        [1.0, 0x02 as f32 / 255.0, 0xf0 as f32 / 255.0],
    ),
    ("M12 3.8L20 10.5", [1.0, 0xc8 as f32 / 255.0, 0.0]),
    (
        "M3.5 16.8C6.2 19.8 9.0 20.6 12.0 20.6",
        [
            0x89 as f32 / 255.0,
            0x30 as f32 / 255.0,
            0xfd as f32 / 255.0,
        ],
    ),
    (
        "M12.0 20.6C15.0 20.6 17.8 19.8 20.5 16.8",
        [
            0x49 as f32 / 255.0,
            0xcc as f32 / 255.0,
            0xf9 as f32 / 255.0,
        ],
    ),
];

const HAND_CURSOR_PATH_24: &str = "M8.5 2.2c0-.95.75-1.7 1.7-1.7s1.7.75 1.7 1.7v6.6h.35c.85 0 1.55.65 1.65 1.48.88.12 1.55.86 1.55 1.77v.28c.82.22 1.42.96 1.42 1.85v3.2c0 3.1-2.35 5.42-5.45 5.42H9.6c-2.05 0-3.8-1.18-4.7-3.02L2.15 14.2c-.45-.88-.12-1.95.74-2.42.82-.45 1.85-.18 2.34.62L7.2 15.4V2.2h1.3z";

/* ---------- Offscreen Premultiplied RGBA 2D Canvas ---------- */

#[inline]
fn hsla_rgba(c: Hsla) -> ([f32; 3], f32) {
    let r = c.to_rgb();
    ([r.r, r.g, r.b], r.a)
}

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
fn over_pm_premul(dst: &mut [f32; 4], src: [f32; 4], alpha_scale: f32) {
    let a = src[3] * alpha_scale;
    if a <= 1e-5 {
        return;
    }
    let inv = 1.0 - a;
    dst[0] = src[0] * alpha_scale + dst[0] * inv;
    dst[1] = src[1] * alpha_scale + dst[1] * inv;
    dst[2] = src[2] * alpha_scale + dst[2] * inv;
    dst[3] = a + dst[3] * inv;
}

#[inline]
fn rounded_rect_sdf(x: f32, y: f32, rx: f32, ry: f32, rw: f32, rh: f32, rad: f32) -> f32 {
    let r = rad.min(rw * 0.5).min(rh * 0.5).max(0.0);
    let cx = rx + rw * 0.5;
    let cy = ry + rh * 0.5;
    let qx = (x - cx).abs() - (rw * 0.5 - r);
    let qy = (y - cy).abs() - (rh * 0.5 - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

struct FlatCanvas {
    w: usize,
    h: usize,
    origin_x: f32,
    origin_y: f32,
    scale: f32,
    pm: Vec<[f32; 4]>,
}

impl FlatCanvas {
    fn new(min_u: f32, min_v: f32, span_u: f32, span_v: f32, scale: f32) -> Self {
        let w = (span_u * scale).ceil().max(1.0) as usize;
        let h = (span_v * scale).ceil().max(1.0) as usize;
        Self {
            w,
            h,
            origin_x: min_u,
            origin_y: min_v,
            scale,
            pm: vec![[0.0; 4]; w * h],
        }
    }

    #[inline]
    fn to_px(&self, u: f32, v: f32) -> (f32, f32) {
        (
            (u - self.origin_x) * self.scale,
            (v - self.origin_y) * self.scale,
        )
    }

    #[inline]
    fn bbox_px(&self, x: f32, y: f32, w: f32, h: f32, pad: f32) -> (usize, usize, usize, usize) {
        let (x0f, y0f) = self.to_px(x - pad, y - pad);
        let (x1f, y1f) = self.to_px(x + w + pad, y + h + pad);
        let x0 = (x0f.floor() as isize).clamp(0, self.w as isize) as usize;
        let y0 = (y0f.floor() as isize).clamp(0, self.h as isize) as usize;
        let x1 = (x1f.ceil() as isize).clamp(0, self.w as isize) as usize;
        let y1 = (y1f.ceil() as isize).clamp(0, self.h as isize) as usize;
        (x0, y0, x1, y1)
    }

    fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, color: Hsla) {
        let (rgb, alpha) = hsla_rgba(color);
        if alpha <= 1e-5 {
            return;
        }
        let (x0, y0, x1, y1) = self.bbox_px(x, y, w, h, 2.0);
        let s = self.scale;
        for py in y0..y1 {
            let vy = self.origin_y + (py as f32 + 0.5) / s;
            let row = py * self.w;
            for px in x0..x1 {
                let vx = self.origin_x + (px as f32 + 0.5) / s;
                let d = rounded_rect_sdf(vx, vy, x, y, w, h, r);
                let cov = (0.5 - d * s).clamp(0.0, 1.0);
                if cov > 1e-4 {
                    over_pm(&mut self.pm[row + px], rgb, cov * alpha);
                }
            }
        }
    }

    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Hsla) {
        self.fill_rounded_rect(x, y, w, h, 0.0, color);
    }

    #[allow(clippy::too_many_arguments)]
    fn stroke_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        stroke_w: f32,
        color: Hsla,
        inset: bool,
    ) {
        let (rgb, alpha) = hsla_rgba(color);
        if alpha <= 1e-5 {
            return;
        }
        let (x0, y0, x1, y1) = self.bbox_px(x, y, w, h, stroke_w + 2.0);
        let s = self.scale;
        for py in y0..y1 {
            let vy = self.origin_y + (py as f32 + 0.5) / s;
            let row = py * self.w;
            for px in x0..x1 {
                let vx = self.origin_x + (px as f32 + 0.5) / s;
                let d = rounded_rect_sdf(vx, vy, x, y, w, h, r);
                let cov = if inset {
                    let outer = (0.5 - d * s).clamp(0.0, 1.0);
                    let inner = (0.5 - (d + stroke_w) * s).clamp(0.0, 1.0);
                    (outer - inner).max(0.0)
                } else {
                    (0.5 - (d.abs() - stroke_w * 0.5) * s).clamp(0.0, 1.0)
                };
                if cov > 1e-4 {
                    over_pm(&mut self.pm[row + px], rgb, cov * alpha);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn stroke_rounded_rect_dashed(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        stroke_w: f32,
        dash: f32,
        gap: f32,
        color: Hsla,
    ) {
        let (rgb, alpha) = hsla_rgba(color);
        if alpha <= 1e-5 {
            return;
        }
        let path_str = format!(
            "M{:.2} {:.2}H{:.2}A{r:.2} {r:.2} 0 0 1 {:.2} {:.2}V{:.2}A{r:.2} {r:.2} 0 0 1 {:.2} {:.2}H{:.2}A{r:.2} {r:.2} 0 0 1 {:.2} {:.2}V{:.2}A{r:.2} {r:.2} 0 0 1 {:.2} {:.2}Z",
            x + r,
            y,
            x + w - r,
            x + w,
            y + r,
            y + h - r,
            x + w - r,
            y + h,
            x + r,
            x,
            y + h - r,
            y + r,
            x + r,
            y
        );
        let mut st = Stroke::new(stroke_w);
        let dashes = [dash, gap];
        st.join(Join::Round).dash(&dashes, 0.0);
        self.raster_path(&path_str, Style::Stroke(st), 1.0, 0.0, 0.0, rgb, alpha);
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_shadow(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        dy: f32,
        spread: f32,
        a: f32,
    ) {
        if a <= 1e-5 {
            return;
        }
        let (x0, y0, x1, y1) = self.bbox_px(x, y + dy, w, h, spread);
        let s = self.scale;
        for py in y0..y1 {
            let vy = self.origin_y + (py as f32 + 0.5) / s;
            let row = py * self.w;
            for px in x0..x1 {
                let vx = self.origin_x + (px as f32 + 0.5) / s;
                let d = rounded_rect_sdf(vx, vy, x, y + dy, w, h, r);
                if d < spread {
                    let t = (d.max(0.0) / spread).clamp(0.0, 1.0);
                    let falloff = (1.0 - t) * (1.0 - t);
                    let alpha = a * falloff;
                    if alpha > 1e-4 {
                        over_pm(&mut self.pm[row + px], [0.0, 0.0, 0.0], alpha);
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_hatch_band(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        pad: f32,
        pitch: f32,
        line_w: f32,
        color: Hsla,
    ) {
        let (rgb, alpha) = hsla_rgba(color);
        if alpha <= 1e-5 {
            return;
        }
        let (x0, y0, x1, y1) = self.bbox_px(x, y, w, h, 1.0);
        let s = self.scale;
        let inv_s = 1.0 / s;
        let ix0 = x + pad;
        let iy0 = y + pad;
        let ix1 = x + w - pad;
        let iy1 = y + h - pad;

        for py in y0..y1 {
            let vy = self.origin_y + (py as f32 + 0.5) * inv_s;
            if vy < y || vy > y + h {
                continue;
            }
            let row = py * self.w;
            for px in x0..x1 {
                let vx = self.origin_x + (px as f32 + 0.5) * inv_s;
                if vx < x || vx > x + w {
                    continue;
                }
                if vx > ix0 && vx < ix1 && vy > iy0 && vy < iy1 {
                    continue;
                }
                let diag = (vx + vy) * std::f32::consts::FRAC_1_SQRT_2;
                let phase = diag.rem_euclid(pitch);
                let dist = phase.min(pitch - phase);
                let cov = (0.5 - (dist - line_w * 0.5) * s).clamp(0.0, 1.0);
                if cov > 1e-4 {
                    over_pm(&mut self.pm[row + px], rgb, cov * alpha);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn raster_path(
        &mut self,
        d: &str,
        style: Style<'_>,
        path_scale: f32,
        tx: f32,
        ty: f32,
        rgb: [f32; 3],
        alpha: f32,
    ) {
        if alpha <= 1e-5 {
            return;
        }
        let cmds = parse_svg_path(d);
        if cmds.is_empty() {
            return;
        }
        let s = self.scale;
        let total_s = path_scale * s;
        let (dx, dy) = self.to_px(tx, ty);
        let xform = Transform::scale(total_s, total_s).then(&Transform::translation(dx, dy));
        let mut mask = vec![0u8; self.w * self.h];
        Mask::new(cmds.as_slice())
            .size(self.w as u32, self.h as u32)
            .origin(Origin::TopLeft)
            .transform(Some(xform))
            .style(style)
            .render_into(&mut mask, None);
        for (dst, &cov) in self.pm.iter_mut().zip(mask.iter()) {
            if cov > 0 {
                over_pm(dst, rgb, (f32::from(cov) / 255.0) * alpha);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text(
        &mut self,
        text: &str,
        x: f32,
        y_top: f32,
        font_size: f32,
        line_height: f32,
        weight: FontWeight,
        color: Hsla,
        scale_ctx: &mut ScaleContext,
    ) -> f32 {
        let (rgb, alpha) = hsla_rgba(color);
        let Some(font) = FontRef::from_index(crate::inter_font_bytes(weight), 0) else {
            return 0.0;
        };
        let raw_metrics = font.metrics(&[]);
        let upem = f32::from(raw_metrics.units_per_em.max(1));
        let px_per_unit = font_size / upem;
        let ascent = raw_metrics.ascent * px_per_unit;
        let descent = raw_metrics.descent * px_per_unit;
        let baseline_y = y_top + (line_height - (ascent + descent)) * 0.5 + ascent;

        let charmap = font.charmap();
        let gm = font.glyph_metrics(&[]);
        let s = self.scale;
        let mut scaler = scale_ctx
            .builder(font)
            .size(font_size * s)
            .hint(true)
            .build();
        let mut glyph_img = SwashImage::new();
        let sources = [Source::Outline];

        let mut cursor_x = x;
        for ch in text.chars() {
            let gid = charmap.map(ch);
            let adv = gm.advance_width(gid) * px_per_unit;
            if !ch.is_whitespace() && alpha > 1e-5 {
                let (gx, gy) = self.to_px(cursor_x, baseline_y);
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
                        if dy < 0 || dy >= self.h as i32 {
                            continue;
                        }
                        let dst_row = (dy as usize) * self.w;
                        let src_row = (row * gw) as usize;
                        for col in 0..gw {
                            let dx = left + col;
                            if dx < 0 || dx >= self.w as i32 {
                                continue;
                            }
                            let cov = glyph_img.data[src_row + col as usize];
                            if cov > 0 {
                                over_pm(
                                    &mut self.pm[dst_row + dx as usize],
                                    rgb,
                                    (f32::from(cov) / 255.0) * alpha,
                                );
                            }
                        }
                    }
                }
            }
            cursor_x += adv;
        }
        cursor_x - x
    }

    fn composite_layer_with_vertical_mask(
        &mut self,
        src: &FlatCanvas,
        card_top: f32,
        card_h: f32,
        start_frac: f32,
        end_frac: f32,
    ) {
        let span = (end_frac - start_frac).max(1e-4);
        for py in 0..self.h.min(src.h) {
            let vy = self.origin_y + (py as f32 + 0.5) / self.scale;
            let f = (vy - card_top) / card_h.max(1.0);
            let mask = ((f - start_frac) / span).clamp(0.0, 1.0);
            if mask <= 1e-4 {
                continue;
            }
            let row = py * self.w;
            let srow = py * src.w;
            for px in 0..self.w.min(src.w) {
                over_pm_premul(&mut self.pm[row + px], src.pm[srow + px], mask);
            }
        }
    }

    fn sample_bilinear(&self, u: f32, v: f32) -> [f32; 4] {
        let (fx, fy) = self.to_px(u, v);
        let x = fx - 0.5;
        let y = fy - 0.5;
        if x < -1.0 || y < -1.0 || x >= self.w as f32 || y >= self.h as f32 {
            return [0.0; 4];
        }
        let x0 = x.floor() as isize;
        let y0 = y.floor() as isize;
        let tx = x - x0 as f32;
        let ty = y - y0 as f32;

        let fetch = |ix: isize, iy: isize| -> [f32; 4] {
            if ix < 0 || iy < 0 || ix >= self.w as isize || iy >= self.h as isize {
                [0.0; 4]
            } else {
                self.pm[iy as usize * self.w + ix as usize]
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
}

fn measure_text_width(text: &str, font_size: f32, weight: FontWeight) -> f32 {
    let Some(font) = FontRef::from_index(crate::inter_font_bytes(weight), 0) else {
        return text.len() as f32 * font_size * 0.55;
    };
    let upem = f32::from(font.metrics(&[]).units_per_em.max(1));
    let px_per_unit = font_size / upem;
    let charmap = font.charmap();
    let gm = font.glyph_metrics(&[]);
    text.chars()
        .map(|ch| gm.advance_width(charmap.map(ch)) * px_per_unit)
        .sum()
}

fn wrap_two_lines(text: &str, max_w: f32, font_size: f32, weight: FontWeight) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in words {
        let candidate = if current.is_empty() {
            word.to_owned()
        } else {
            format!("{current} {word}")
        };
        if measure_text_width(&candidate, font_size, weight) <= max_w || current.is_empty() {
            current = candidate;
        } else if lines.is_empty() {
            lines.push(current);
            current = word.to_owned();
        } else {
            let mut ellip = format!("{current}…");
            while ellip.len() > 3 && measure_text_width(&ellip, font_size, weight) > max_w {
                current.pop();
                ellip = format!("{}…", current.trim_end());
            }
            lines.push(ellip);
            return lines;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/* ---------- Card & Figma Selection Rendering ---------- */

#[allow(clippy::too_many_arguments)]
fn draw_composer_card(
    canvas: &mut FlatCanvas,
    card_x: f32,
    card_y: f32,
    message: &str,
    mode: &str,
    with_elevation: bool,
    look: &Look,
    scale_ctx: &mut ScaleContext,
) {
    // 1. Main card shadows + tray container (.ui-icp__body)
    if with_elevation {
        canvas.fill_shadow(
            card_x,
            card_y,
            CARD_W,
            CARD_H,
            CARD_RADIUS,
            18.0,
            28.0,
            look.shadow_far,
        );
        canvas.fill_shadow(
            card_x,
            card_y,
            CARD_W,
            CARD_H,
            CARD_RADIUS,
            2.0,
            4.0,
            look.shadow_near,
        );
    }
    canvas.fill_rounded_rect(card_x, card_y, CARD_W, CARD_H, CARD_RADIUS, look.tray);
    canvas.stroke_rounded_rect(
        card_x,
        card_y,
        CARD_W,
        CARD_H,
        CARD_RADIUS,
        0.75,
        look.outer_ring,
        false,
    );

    // 2. Inner white write card (.ui-icp__write)
    canvas.fill_shadow(
        card_x,
        card_y,
        CARD_W,
        WRITE_H,
        CARD_RADIUS,
        1.0,
        2.5,
        if look.dark { 0.28 } else { 0.04 },
    );
    canvas.fill_rounded_rect(card_x, card_y, CARD_W, WRITE_H, CARD_RADIUS, look.card);
    canvas.stroke_rounded_rect(
        card_x,
        card_y,
        CARD_W,
        WRITE_H,
        CARD_RADIUS,
        0.65,
        look.line,
        true,
    );

    // 3. Row 0: Message (.ui-icp__field, rx=14, ry=14, rw=292, rh=40)
    let lines = wrap_two_lines(message, 292.0, 13.0, FontWeight::NORMAL);
    for (li, line) in lines.iter().enumerate() {
        canvas.draw_text(
            line,
            card_x + 14.0,
            card_y + 14.0 + li as f32 * 20.0,
            13.0,
            20.0,
            FontWeight::NORMAL,
            look.hint,
            scale_ctx,
        );
    }

    // 4. Row 1: Toolbar (.ui-icp__tools, rx=10, ry=68, rw=300, rh=28)
    let tools_y = card_y + 68.0;
    let (icon_rgb, icon_a) = hsla_rgba(look.icon);
    let (faint_rgb, faint_a) = hsla_rgba(look.faint);

    // Left: 28x28 '+' button
    canvas.raster_path(
        PLUS_PATH_16,
        Style::Fill(Fill::NonZero),
        1.0,
        card_x + 10.0 + 6.0,
        tools_y + 6.0,
        icon_rgb,
        icon_a,
    );

    // Left: Approval/mode button (after 28 + 4 gap = 32 -> x = card_x + 42, pad_left = 8 -> 50)
    let mode_x = card_x + 10.0 + 28.0 + 4.0 + 8.0;
    let mut hand_stroke = Stroke::new(1.65);
    hand_stroke.cap(Cap::Round).join(Join::Round);
    for d in HAND_ICON_PATHS_24 {
        canvas.raster_path(
            d,
            Style::Stroke(hand_stroke),
            16.0 / 24.0,
            mode_x,
            tools_y + 6.0,
            icon_rgb,
            icon_a,
        );
    }
    let mode_text_x = mode_x + 16.0 + 6.0;
    let mode_w = canvas.draw_text(
        mode,
        mode_text_x,
        tools_y,
        13.0,
        28.0,
        FontWeight::NORMAL,
        look.muted,
        scale_ctx,
    );
    let mut chev_stroke = Stroke::new(1.75);
    chev_stroke.cap(Cap::Round).join(Join::Round);
    canvas.raster_path(
        CHEVRON_DOWN_24,
        Style::Stroke(chev_stroke),
        14.0 / 24.0,
        mode_text_x + mode_w + 4.0,
        tools_y + 7.0,
        faint_rgb,
        faint_a,
    );

    // Right: mic (28x28) + 6px gap (4+2) + circular send (28x28) aligned to card_x + 310
    let send_x = card_x + 310.0 - 28.0;
    let mic_x = send_x - 6.0 - 28.0;
    let mut mic_stroke = Stroke::new(1.65);
    mic_stroke.cap(Cap::Round).join(Join::Round);
    for d in MIC_PATHS_24 {
        canvas.raster_path(
            d,
            Style::Stroke(mic_stroke),
            16.0 / 24.0,
            mic_x + 6.0,
            tools_y + 6.0,
            icon_rgb,
            icon_a,
        );
    }
    canvas.fill_rounded_rect(send_x, tools_y, 28.0, 28.0, 14.0, look.fill);
    let mut send_stroke = Stroke::new(1.85);
    send_stroke.cap(Cap::Round).join(Join::Round);
    canvas.raster_path(
        SEND_UP_24,
        Style::Stroke(send_stroke),
        16.0 / 24.0,
        send_x + 6.0,
        tools_y + 6.0,
        faint_rgb,
        faint_a,
    );

    // 5. Row 2: Footer (.ui-icp__foot, rx=6, ry=106, rw=308, rh=36)
    let foot_y = card_y + WRITE_H;
    let folder_x = card_x + 6.0 + 7.0;
    let folder_y = foot_y + (FOOT_H - 16.0) * 0.5;
    canvas.raster_path(
        FOLDER_BACK_67,
        Style::Fill(Fill::NonZero),
        16.0 / 67.0,
        folder_x,
        folder_y,
        [0.0, 0xa1 as f32 / 255.0, 1.0],
        1.0,
    );
    canvas.raster_path(
        FOLDER_FRONT_67,
        Style::Fill(Fill::NonZero),
        16.0 / 67.0,
        folder_x,
        folder_y,
        [0x3c as f32 / 255.0, 0xc7 as f32 / 255.0, 1.0],
        1.0,
    );
    canvas.draw_text(
        "Work in a folder",
        folder_x + 16.0 + 7.0,
        foot_y,
        12.0,
        FOOT_H,
        FontWeight::NORMAL,
        look.muted,
        scale_ctx,
    );

    // Right footer: "Connect apps" + 10px gap + Gmail, Slack, ClickUp (13x13, gap 6px)
    let apps_right = card_x + 314.0 - 7.0;
    let logos_w = 13.0 * 3.0 + 6.0 * 2.0;
    let logos_x = apps_right - logos_w;
    let connect_label = "Connect apps";
    let connect_w = measure_text_width(connect_label, 12.0, FontWeight::NORMAL);
    canvas.draw_text(
        connect_label,
        logos_x - 10.0 - connect_w,
        foot_y,
        12.0,
        FOOT_H,
        FontWeight::NORMAL,
        look.muted,
        scale_ctx,
    );

    let logo_y = foot_y + (FOOT_H - 13.0) * 0.5;
    // Gmail
    for &(d, rgb) in &GMAIL_PATHS_24 {
        canvas.raster_path(
            d,
            Style::Fill(Fill::NonZero),
            13.0 / 24.0,
            logos_x,
            logo_y,
            rgb,
            1.0,
        );
    }
    // Slack
    let slack_x = logos_x + 13.0 + 6.0;
    for &(d, rgb) in &SLACK_PATHS_24 {
        canvas.raster_path(
            d,
            Style::Fill(Fill::NonZero),
            13.0 / 24.0,
            slack_x,
            logo_y,
            rgb,
            1.0,
        );
    }
    // ClickUp
    let clickup_x = slack_x + 13.0 + 6.0;
    let mut cu_stroke = Stroke::new(3.6);
    cu_stroke.cap(Cap::Round).join(Join::Round);
    for &(d, rgb) in &CLICKUP_STROKES_24 {
        canvas.raster_path(
            d,
            Style::Stroke(cu_stroke),
            13.0 / 24.0,
            clickup_x,
            logo_y,
            rgb,
            1.0,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_selection_marks(
    canvas: &mut FlatCanvas,
    card_x: f32,
    card_y: f32,
    row: InspectComposerRow,
    spec: RowSpec,
    mirror: bool,
    look: &Look,
    scale_ctx: &mut ScaleContext,
) {
    let ft = card_y + spec.ry - 10.0;
    let fh = spec.rh + 20.0;

    // 1. 10px 135deg hatched border band (0.6px every 3.5px)
    canvas.fill_hatch_band(card_x, ft, CARD_W, fh, 10.0, 3.5, 0.65, look.hatch);

    // 2. Dashed inner 0.6px border at inset: 10px, radius: 4px
    canvas.stroke_rounded_rect_dashed(
        card_x + 10.0,
        ft + 10.0,
        CARD_W - 20.0,
        spec.rh,
        4.0,
        0.65,
        3.0,
        2.5,
        look.dash,
    );

    // 3. Outer 1px inset blue outline
    canvas.stroke_rounded_rect(card_x, ft, CARD_W, fh, 0.0, 1.0, look.blue, true);

    // 4. Four 4x4 corner square handles (0.75px blue border, --ui-icp-handle fill)
    for (hx, hy) in [
        (card_x, ft),
        (card_x + CARD_W, ft),
        (card_x, ft + fh),
        (card_x + CARD_W, ft + fh),
    ] {
        canvas.fill_rect(hx - 2.0, hy - 2.0, 4.0, 4.0, look.handle);
        canvas.stroke_rounded_rect(hx - 2.0, hy - 2.0, 4.0, 4.0, 0.0, 0.75, look.blue, true);
    }

    // 5. Tag pill (h=14, padding 0 5 0 4, radius 3, 9x9 two-stacked-bars icon + 9px label)
    let tag_label = row.label();
    let tag_tw = measure_text_width(tag_label, 9.0, FontWeight::MEDIUM);
    let tag_w = 4.0 + 9.0 + 3.0 + tag_tw + 5.0;
    let tag_h = 14.0;
    let tag_y = ft - 3.0 - tag_h;
    let tag_x = if mirror {
        card_x + CARD_W + 0.5 - tag_w
    } else {
        card_x - 0.5
    };
    canvas.fill_rounded_rect(tag_x, tag_y, tag_w, tag_h, 3.0, look.blue);
    // Two stacked horizontal white bars inside 9x9 glyph box
    let bar_x = tag_x + 4.5;
    canvas.fill_rounded_rect(bar_x, tag_y + 4.0, 8.0, 2.2, 0.8, hex(0xffffff));
    canvas.fill_rounded_rect(bar_x, tag_y + 7.8, 8.0, 2.2, 0.8, hex(0xffffff));
    canvas.draw_text(
        tag_label,
        tag_x + 4.0 + 9.0 + 3.0,
        tag_y,
        9.0,
        tag_h,
        FontWeight::MEDIUM,
        hex(0xffffff),
        scale_ctx,
    );

    // Helper for 13px blue/red mini badges ("10" and "0")
    let draw_badge = |c: &mut FlatCanvas,
                      x: f32,
                      y: f32,
                      text: &str,
                      bg: Hsla,
                      sctx: &mut ScaleContext|
     -> f32 {
        let tw = measure_text_width(text, 8.5, FontWeight::MEDIUM);
        let bw = (tw + 5.0).max(13.0);
        let bh = 13.0;
        c.fill_rounded_rect(x, y, bw, bh, 3.0, bg);
        c.draw_text(
            text,
            x + (bw - tw) * 0.5,
            y,
            8.5,
            bh,
            FontWeight::MEDIUM,
            hex(0xffffff),
            sctx,
        );
        bw
    };

    let ten_w = (measure_text_width("10", 8.5, FontWeight::MEDIUM) + 5.0).max(13.0);
    // pad-top: top = ft - 1.5, left = rx + rw - 50 (mirror: rx + rw - 74)
    let pad_top_x = card_x + spec.rx + spec.rw - if mirror { 74.0 } else { 50.0 };
    draw_badge(canvas, pad_top_x, ft - 1.5, "10", look.blue, scale_ctx);

    // pad-side: top = ft + fh/2 - 6.5, left = -1.5 (mirror: right = -1.5)
    let pad_side_x = if mirror {
        card_x + CARD_W + 1.5 - ten_w
    } else {
        card_x - 1.5
    };
    draw_badge(
        canvas,
        pad_side_x,
        ft + fh * 0.5 - 6.5,
        "10",
        look.blue,
        scale_ctx,
    );

    // 6. Red "0" edge badge (hidden on last row `Footer`)
    if row != InspectComposerRow::Footer {
        let zero_w = (measure_text_width("0", 8.5, FontWeight::MEDIUM) + 5.0).max(13.0);
        let zero_x = if mirror {
            card_x + CARD_W + 1.5 - zero_w
        } else {
            card_x - 1.5
        };
        draw_badge(
            canvas,
            zero_x,
            ft + fh + 12.0 - 6.5,
            "0",
            look.red,
            scale_ctx,
        );
    }

    // 7. Red vertical dashed guide (spans owning card_y..card_y+CARD_H, 3px red / 3px gap,
    //    7x1 caps at top and bottom; masked 10%->75% when on above card)
    let guide_x = card_x + if mirror { spec.rx + spec.rw } else { spec.rx };
    let guide_alpha_at = |y: f32| -> f32 {
        if !spec.on_above_card {
            return 1.0;
        }
        let f = (y - card_y) / CARD_H;
        ((f - 0.10) / 0.65).clamp(0.0, 1.0)
    };
    let top_cap_a = guide_alpha_at(card_y);
    if top_cap_a > 1e-4 {
        let c = Hsla {
            a: look.red.a * top_cap_a,
            ..look.red
        };
        canvas.fill_rect(guide_x - 3.5, card_y, 7.0, 1.0, c);
    }
    let bot_cap_a = guide_alpha_at(card_y + CARD_H - 1.0);
    if bot_cap_a > 1e-4 {
        let c = Hsla {
            a: look.red.a * bot_cap_a,
            ..look.red
        };
        canvas.fill_rect(guide_x - 3.5, card_y + CARD_H - 1.0, 7.0, 1.0, c);
    }
    let mut gy = card_y + 1.0;
    while gy < card_y + CARD_H - 1.0 {
        let seg_h = (card_y + CARD_H - 1.0 - gy).min(3.0);
        let a = guide_alpha_at(gy + seg_h * 0.5);
        if a > 1e-4 {
            let c = Hsla {
                a: look.red.a * a,
                ..look.red
            };
            canvas.fill_rect(guide_x - 0.5, gy, 1.0, seg_h, c);
        }
        gy += 6.0;
    }

    // 8. Bottom blue size pill: "W Fill {rw}px"
    let prefix = "W Fill ";
    let val_str = format!("{}px", spec.rw.round() as i32);
    let pre_w = measure_text_width(prefix, 9.0, FontWeight::NORMAL);
    let val_w = measure_text_width(&val_str, 9.0, FontWeight::MEDIUM);
    let pill_w = 5.0 + pre_w + val_w + 5.0;
    let pill_h = 14.0;
    let pill_y = ft + fh + 7.0;
    let pill_x = if mirror {
        card_x + spec.rx + spec.rw - 6.0 - pill_w
    } else {
        card_x + spec.rx + spec.rw - 50.0
    };
    canvas.fill_rounded_rect(pill_x, pill_y, pill_w, pill_h, 3.0, look.blue);
    canvas.draw_text(
        prefix,
        pill_x + 5.0,
        pill_y,
        9.0,
        pill_h,
        FontWeight::NORMAL,
        rgba(255, 255, 255, 0.75),
        scale_ctx,
    );
    canvas.draw_text(
        &val_str,
        pill_x + 5.0 + pre_w,
        pill_y,
        9.0,
        pill_h,
        FontWeight::MEDIUM,
        hex(0xffffff),
        scale_ctx,
    );

    // 9. White black-outlined hand pointer cursor (18x18)
    let hand_x = card_x + spec.rx + spec.rw - if mirror { 70.0 } else { 46.0 };
    let hand_y = ft + fh - 20.0;
    let hand_s = 18.0 / 24.0;
    canvas.raster_path(
        HAND_CURSOR_PATH_24,
        Style::Fill(Fill::NonZero),
        hand_s,
        hand_x + 0.6,
        hand_y + 1.2,
        [0.0, 0.0, 0.0],
        0.22,
    );
    canvas.raster_path(
        HAND_CURSOR_PATH_24,
        Style::Fill(Fill::NonZero),
        hand_s,
        hand_x,
        hand_y,
        [1.0, 1.0, 1.0],
        1.0,
    );
    let mut cur_stroke = Stroke::new(1.5);
    cur_stroke.join(Join::Round).cap(Cap::Round);
    canvas.raster_path(
        HAND_CURSOR_PATH_24,
        Style::Stroke(cur_stroke),
        hand_s,
        hand_x,
        hand_y,
        [0.07, 0.07, 0.07],
        1.0,
    );
}

pub(crate) struct RenderComposerParams<'a> {
    pub message: &'a str,
    pub above: Option<&'a str>,
    pub mode: &'a str,
    pub row: InspectComposerRow,
    pub mirror: bool,
    pub flat: bool,
    pub look: &'a Look,
    pub sf: f32,
}

/// Renders the full 3D-tilted (or flat) `InspectComposer` into a crisp 2× HiDPI
/// BGRA `RenderImage` with exact projective homography and dual-axis edge fade.
pub(crate) fn render_composer_image(params: &RenderComposerParams<'_>) -> Option<Arc<RenderImage>> {
    let mirror = params.mirror;
    let flat = params.flat;
    let look = params.look;

    // Stage coordinate space relative to transform-origin (0, 0):
    // Normal: origin = (64, 168), main card at x = +10..+330, y = +22..+164
    // Mirror: origin = (330, 168), main card at x = -330..-10, y = +22..+164
    let card_x = if mirror {
        -(STAGE_PAD_SIDE + CARD_W)
    } else {
        STAGE_PAD_SIDE
    };
    let main_y = STAGE_PAD_TOP;
    let above_y = main_y - ABOVE_GAP - CARD_H;

    let min_u = if mirror { -CARD_W - 60.0 } else { -50.0 };
    let max_u = if mirror { 50.0 } else { CARD_W + 60.0 };
    let min_v = above_y - 36.0;
    let max_v = main_y + CARD_H + 64.0;
    let flat_scale = params.sf.clamp(1.5, 2.0);

    let mut flat_canvas = FlatCanvas::new(min_u, min_v, max_u - min_u, max_v - min_v, flat_scale);
    let mut scale_ctx = ScaleContext::new();

    // 1. Optional faded above card, masked 15% -> 85% vertically
    if let Some(above_msg) = params.above {
        let mut above_layer =
            FlatCanvas::new(min_u, min_v, max_u - min_u, max_v - min_v, flat_scale);
        draw_composer_card(
            &mut above_layer,
            card_x,
            above_y,
            above_msg,
            params.mode,
            false,
            look,
            &mut scale_ctx,
        );
        flat_canvas.composite_layer_with_vertical_mask(&above_layer, above_y, CARD_H, 0.15, 0.85);
    }

    // 2. Main composer card
    draw_composer_card(
        &mut flat_canvas,
        card_x,
        main_y,
        params.message,
        params.mode,
        true,
        look,
        &mut scale_ctx,
    );

    // 3. Figma selection marks on the active row's owning card
    let spec = row_spec(params.row, params.above.is_some());
    let target_card_y = if spec.on_above_card { above_y } else { main_y };
    draw_selection_marks(
        &mut flat_canvas,
        card_x,
        target_card_y,
        params.row,
        spec,
        mirror,
        look,
        &mut scale_ctx,
    );

    // 4. Warp via exact 3D homography into 394x388 * sf BGRA buffer with dual-axis fade mask
    let sf = params.sf.max(1.0);
    let wi = (OUTER_W * sf).round() as usize;
    let hi = (OUTER_H * sf).round() as usize;
    let hom = PlaneHomography::build(mirror, flat);
    let mut bgra = vec![0u8; wi * hi * 4];
    let inv_w = 1.0 / OUTER_W;
    let inv_h = 1.0 / OUTER_H;

    for py in 0..hi {
        let sy = (py as f32 + 0.5) / sf;
        let y_frac = sy * inv_h;
        let mask_y = if y_frac <= 0.40 {
            1.0
        } else if y_frac >= 0.82 {
            0.0
        } else {
            (0.82 - y_frac) / (0.82 - 0.40)
        };
        if mask_y <= 1e-4 {
            continue;
        }
        let row = py * wi;
        for px in 0..wi {
            let sx = (px as f32 + 0.5) / sf;
            let x_frac = sx * inv_w;
            let horiz_pos = if mirror { 1.0 - x_frac } else { x_frac };
            let mask_x = if horiz_pos <= 0.74 {
                1.0
            } else if horiz_pos >= 1.0 {
                0.0
            } else {
                (1.0 - horiz_pos) / (1.0 - 0.74)
            };
            let mask = mask_x * mask_y;
            if mask <= 1e-4 {
                continue;
            }

            let Some((u, v)) = hom.unproject(sx, sy) else {
                continue;
            };
            let s = flat_canvas.sample_bilinear(u, v);
            let a = s[3];
            if a <= 1e-4 {
                continue;
            }
            let out_a = a * mask;
            if out_a <= 1e-4 {
                continue;
            }
            let inv = 1.0 / a;
            let dst = (row + px) * 4;
            bgra[dst] = ((s[2] * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
            bgra[dst + 1] = ((s[1] * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
            bgra[dst + 2] = ((s[0] * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
            bgra[dst + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    let img = RgbaImage::from_raw(wi as u32, hi as u32, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}
