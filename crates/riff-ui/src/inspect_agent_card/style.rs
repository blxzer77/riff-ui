//! Exact geometry, light/dark token palette, 3D projective homography, brand
//! SVG rasterization, `swash` Inter glyph rendering, and 2× HiDPI software
//! compositor for [`super::InspectAgentCard`].

use std::sync::Arc;

use gpui_kit::{FontWeight, Hsla, RenderImage};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::FontRef;
use swash::scale::{Render, ScaleContext, Source, image::Image as SwashImage};
use swash::zeno::{Cap, Fill, Format, Join, Mask, Origin, Stroke, Style, Transform, Vector};

use crate::paint::{hex, parse_svg_path, rgba};
use crate::theme::RiffTheme;

use super::{InspectAgent, InspectAgentStatus, InspectRow};

pub(crate) const OUTER_W: f32 = 394.0;
pub(crate) const OUTER_H: f32 = 395.0;
pub(crate) const PAD_TOP: f32 = 168.0;
pub(crate) const PAD_SIDE: f32 = 64.0;
pub(crate) const CARD_W: f32 = 320.0;
pub(crate) const CARD_RADIUS: f32 = 8.0;
pub(crate) const CONTENT_MAX_W: f32 = 236.0;
pub(crate) const CARD_PAD_TOP: f32 = 10.0;
pub(crate) const CARD_PAD_SIDE: f32 = 10.0;
pub(crate) const CARD_PAD_BOTTOM: f32 = 72.0;
pub(crate) const CARD_ROW_GAP: f32 = 14.0;
pub(crate) const ABOVE_PAD_BOTTOM: f32 = 10.0;
pub(crate) const ABOVE_ROW_GAP: f32 = 10.0;
pub(crate) const ABOVE_CARD_GAP: f32 = 10.0;

pub(crate) const PERSPECTIVE_PX: f32 = 1100.0;
pub(crate) const TILT_X_DEG: f32 = 30.0;
pub(crate) const TILT_Y_DEG: f32 = -14.0;
pub(crate) const TILT_Z_DEG: f32 = 7.0;

pub(crate) const DEFAULT_HOLD_MS: u64 = 1600;
pub(crate) const DEFAULT_DELAY_MS: u64 = 600;
pub(crate) const SPINNER_PERIOD_MS: f32 = 750.0;

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub card: Hsla,
    pub card_border: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub avatar_bg: Hsla,
    pub avatar_border: Hsla,
    pub tool_bg: Hsla,
    pub tool_border: Hsla,
    pub run_bg: Hsla,
    pub run_fg: Hsla,
    pub ok_bg: Hsla,
    pub ok_fg: Hsla,
    pub blue: Hsla,
    pub red: Hsla,
    pub handle: Hsla,
    pub hatch: Hsla,
    pub dash: Hsla,
    pub shadow_a: f32,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        if theme.mode.is_dark() {
            Self {
                dark: true,
                card: hex(0x1c1c1f),
                card_border: rgba(255, 255, 255, 0.09),
                strong: hex(0xffffff),
                ink: rgba(255, 255, 255, 0.92),
                text: rgba(255, 255, 255, 0.62),
                muted: rgba(255, 255, 255, 0.45),
                avatar_bg: rgba(255, 255, 255, 0.06),
                avatar_border: rgba(255, 255, 255, 0.10),
                tool_bg: hex(0x232327),
                tool_border: rgba(255, 255, 255, 0.12),
                run_bg: rgba(59, 130, 246, 0.18),
                run_fg: hex(0x7ab4ff),
                ok_bg: rgba(34, 197, 94, 0.16),
                ok_fg: hex(0x5fd38a),
                blue: hex(0x3b82f6),
                red: hex(0xff3b30),
                handle: hex(0x19191b),
                hatch: rgba(96, 165, 250, 0.32),
                dash: rgba(96, 165, 250, 0.85),
                shadow_a: 0.36,
            }
        } else {
            Self {
                dark: false,
                card: hex(0xffffff),
                card_border: rgba(0, 0, 0, 0.08),
                strong: hex(0x000000),
                ink: rgba(0, 0, 0, 0.88),
                text: rgba(0, 0, 0, 0.61),
                muted: rgba(0, 0, 0, 0.45),
                avatar_bg: rgba(0, 0, 0, 0.04),
                avatar_border: rgba(0, 0, 0, 0.07),
                tool_bg: hex(0xffffff),
                tool_border: rgba(0, 0, 0, 0.09),
                run_bg: rgba(0, 143, 245, 0.10),
                run_fg: rgba(0, 109, 203, 0.95),
                ok_bg: rgba(0, 164, 51, 0.10),
                ok_fg: rgba(0, 125, 46, 0.88),
                blue: hex(0x4f8ff7),
                red: hex(0xff3b30),
                handle: hex(0xffffff),
                hatch: rgba(79, 143, 247, 0.30),
                dash: rgba(79, 143, 247, 0.85),
                shadow_a: 0.08,
            }
        }
    }
}

/// Built-in model/tool brand marks shared 1:1 with
/// `tools/reference/adapters/inspect-agent-card.jsx`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InspectBrand {
    Claude,
    OpenAi,
    Notion,
    GitHub,
    Slack,
    Stripe,
}

impl InspectBrand {
    pub const ALL: [Self; 6] = [
        Self::Claude,
        Self::OpenAi,
        Self::Notion,
        Self::GitHub,
        Self::Slack,
        Self::Stripe,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::OpenAi => "openai",
            Self::Notion => "notion",
            Self::GitHub => "github",
            Self::Slack => "slack",
            Self::Stripe => "stripe",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "claude" => Some(Self::Claude),
            "openai" => Some(Self::OpenAi),
            "notion" => Some(Self::Notion),
            "github" => Some(Self::GitHub),
            "slack" => Some(Self::Slack),
            "stripe" => Some(Self::Stripe),
            _ => None,
        }
    }
}

/* ---------- Exact 3D CSS Perspective Homography ---------- */

/// Exact projective homography for CSS
/// `perspective(1100px) rotateX(30deg) rotateY(±14deg) rotateZ(±7deg)`
/// (or identity when `flat = true`).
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

        // Column 0 of R = Rx * Ry * Rz
        // Rz * [1, 0, 0]^T = [cz, sz, 0]^T
        // Ry * [cz, sz, 0]^T = [cy * cz, sz, -sy * cz]^T
        // Rx * [cy*cz, sz, -sy*cz]^T:
        let r00 = cy * cz;
        let r10 = cx * sz + sx * sy * cz;
        let r20 = sx * sz - cx * sy * cz;

        // Column 1 of R = Rx * Ry * Rz
        // Rz * [0, 1, 0]^T = [-sz, cz, 0]^T
        // Ry * [-sz, cz, 0]^T = [-cy * sz, cz, sy * sz]^T
        // Rx * [-cy*sz, cz, sy*sz]^T:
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
        let sx = self.ox + (self.a * u + self.b * v) / w;
        let sy = self.oy + (self.c * u + self.d * v) / w;
        Some((sx, sy))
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
        let u = (self.d * dx - self.b * dy) / q;
        let v = (-self.c * dx + self.a * dy) / q;
        Some((u, v))
    }
}

/* ---------- 2D Offscreen Software Canvas (Premultiplied RGBA) ---------- */

const NOTION_PATH: &str = "M4.459 4.208c.746.606 1.026.56 2.428.466l13.215-.793c.28 0 .047-.28-.046-.326L17.86 1.968c-.42-.326-.981-.7-2.055-.607L3.01 2.295c-.466.046-.56.28-.374.466zm.793 3.08v13.904c0 .747.373 1.027 1.214.98l14.523-.84c.841-.046.935-.56.935-1.167V6.354c0-.606-.233-.933-.748-.887l-15.177.887c-.56.047-.747.327-.747.933zm14.337.745c.093.42 0 .84-.42.888l-.7.14v10.264c-.608.327-1.168.514-1.635.514-.748 0-.935-.234-1.495-.933l-4.577-7.186v6.952L12.21 19s0 .84-1.168.84l-3.222.186c-.093-.186 0-.653.327-.746l.84-.233V9.854L7.822 9.76c-.094-.42.14-1.026.793-1.073l3.456-.233 4.764 7.279v-6.44l-1.215-.139c-.093-.514.28-.887.747-.933zM1.936 1.035l13.31-.98c1.634-.14 2.055-.047 3.082.7l4.249 2.986c.7.513.934.653.934 1.213v16.378c0 1.026-.373 1.634-1.68 1.726l-15.458.934c-.98.047-1.448-.093-1.962-.747l-3.129-4.06c-.56-.747-.793-1.306-.793-1.96V2.667c0-.839.374-1.54 1.447-1.632z";

const GITHUB_PATH: &str = "M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12z";

const STRIPE_PATH: &str = "M13.976 9.15c-2.172-.806-3.356-1.426-3.356-2.409 0-.831.683-1.305 1.901-1.305 2.227 0 4.515.858 6.09 1.631l.89-5.494C18.252.975 15.697 0 12.165 0 9.667 0 7.589.654 6.104 1.872 4.56 3.147 3.757 4.992 3.757 7.218c0 4.039 2.467 5.76 6.476 7.219 2.585.92 3.445 1.574 3.445 2.583 0 .98-.84 1.545-2.354 1.545-1.875 0-4.965-.921-6.99-2.109l-.9 5.555C5.175 22.99 8.385 24 11.714 24c2.641 0 4.843-.624 6.328-1.813 1.664-1.305 2.525-3.236 2.525-5.732 0-4.128-2.524-5.851-6.594-7.305h.003z";

const OPENAI_PATH: &str = "M22.282 9.821a5.985 5.985 0 0 0-.516-4.91 6.046 6.046 0 0 0-6.51-2.9A6.065 6.065 0 0 0 4.981 4.18a5.985 5.985 0 0 0-3.998 2.9 6.046 6.046 0 0 0 .743 7.097 5.98 5.98 0 0 0 .51 4.911 6.051 6.051 0 0 0 6.515 2.9A5.985 5.985 0 0 0 13.26 24a6.056 6.056 0 0 0 5.772-4.206 5.99 5.99 0 0 0 3.997-2.9 6.056 6.056 0 0 0-.747-7.073zM13.26 22.43a4.476 4.476 0 0 1-2.876-1.04l.141-.081 4.779-2.758a.795.795 0 0 0 .392-.681v-6.737l2.02 1.168a.071.071 0 0 1 .038.052v5.583a4.504 4.504 0 0 1-4.494 4.494zM3.6 18.304a4.47 4.47 0 0 1-.535-3.014l.142.085 4.783 2.759a.771.771 0 0 0 .78 0l5.843-3.369v2.332a.08.08 0 0 1-.033.062L9.74 19.95a4.5 4.5 0 0 1-6.14-1.646zM2.34 7.896a4.485 4.485 0 0 1 2.366-1.973V11.6a.766.766 0 0 0 .388.676l5.815 3.355-2.02 1.168a.076.076 0 0 1-.071 0l-4.83-2.786A4.504 4.504 0 0 1 2.34 7.872zm16.597 3.855-5.833-3.387L15.119 7.2a.076.076 0 0 1 .071 0l4.83 2.791a4.494 4.494 0 0 1-.676 8.105v-5.678a.79.79 0 0 0-.407-.667zm2.01-3.023-.141-.085-4.774-2.782a.776.776 0 0 0-.785 0L9.409 9.23V6.897a.066.066 0 0 1 .028-.061l4.83-2.787a4.5 4.5 0 0 1 6.68 4.66zm-12.64 4.135-2.02-1.164a.08.08 0 0 1-.038-.057V6.075a4.5 4.5 0 0 1 7.375-3.453l-.142.08-4.778 2.758a.795.795 0 0 0-.393.681zm1.097-2.365 2.602-1.5 2.607 1.5v2.999l-2.597 1.5-2.607-1.5z";

const SLACK_PATHS: [(&str, [f32; 3]); 4] = [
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

const CLAUDE_PATH: &str = "M12 2.2L13.35 8.85L17.9 3.9L14.95 9.95L21.5 8.35L15.65 11.75L21.8 14.55L15.1 13.75L18.45 19.65L13.45 15.15L12.3 21.85L10.75 15.2L6.1 20.1L9.05 14.05L2.5 15.65L8.35 12.25L2.2 9.45L8.9 10.25L5.55 4.35L10.55 8.85Z";

const HAND_CURSOR_PATH: &str = "M8.5 2.2c0-.95.75-1.7 1.7-1.7s1.7.75 1.7 1.7v6.6h.35c.85 0 1.55.65 1.65 1.48.88.12 1.55.86 1.55 1.77v.28c.82.22 1.42.96 1.42 1.85v3.2c0 3.1-2.35 5.42-5.45 5.42H9.6c-2.05 0-3.8-1.18-4.7-3.02L2.15 14.2c-.45-.88-.12-1.95.74-2.42.82-.45 1.85-.18 2.34.62L7.2 15.4V2.2h1.3z";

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
    alpha_mul: f32,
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
            alpha_mul: 1.0,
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
        let (rgb, ca) = hsla_rgba(color);
        let alpha = ca * self.alpha_mul;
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
        let (rgb, ca) = hsla_rgba(color);
        let alpha = ca * self.alpha_mul;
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
                    let half = stroke_w * 0.5;
                    (0.5 - (d.abs() - half) * s).clamp(0.0, 1.0)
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
        let (rgb, ca) = hsla_rgba(color);
        let alpha = ca * self.alpha_mul;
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

    fn fill_card_shadow(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, shadow_a: f32) {
        let alpha = shadow_a * self.alpha_mul;
        if alpha <= 1e-5 {
            return;
        }
        let spread = 12.0_f32;
        let sy_off = 4.0_f32;
        let (x0, y0, x1, y1) = self.bbox_px(x, y + sy_off, w, h, spread);
        let s = self.scale;
        for py in y0..y1 {
            let vy = self.origin_y + (py as f32 + 0.5) / s;
            let row = py * self.w;
            for px in x0..x1 {
                let vx = self.origin_x + (px as f32 + 0.5) / s;
                let d = rounded_rect_sdf(vx, vy, x, y + sy_off, w, h, r);
                if d < spread {
                    let t = (d.max(0.0) / spread).clamp(0.0, 1.0);
                    let falloff = (1.0 - t) * (1.0 - t);
                    let a = alpha * falloff;
                    if a > 1e-4 {
                        over_pm(&mut self.pm[row + px], [0.0, 0.0, 0.0], a);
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
        let (rgb, ca) = hsla_rgba(color);
        let alpha = ca * self.alpha_mul;
        if alpha <= 1e-5 {
            return;
        }
        let (x0, y0, x1, y1) = self.bbox_px(x, y, w, h, 1.0);
        let s = self.scale;
        let ix0 = x + pad;
        let iy0 = y + pad;
        let ix1 = x + w - pad;
        let iy1 = y + h - pad;
        let inv_s = 1.0 / s;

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
                // 135deg diagonal hatch (x + y constant along stripe)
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

    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Hsla) {
        self.fill_rounded_rect(x, y, w, h, 0.0, color);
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

    fn draw_brand(&mut self, brand: InspectBrand, x: f32, y: f32, size: f32, dark: bool) {
        let s = size / 24.0;
        let mono = if dark {
            [
                0xed as f32 / 255.0,
                0xed as f32 / 255.0,
                0xed as f32 / 255.0,
            ]
        } else {
            [
                0x17 as f32 / 255.0,
                0x17 as f32 / 255.0,
                0x17 as f32 / 255.0,
            ]
        };
        let a = self.alpha_mul;
        match brand {
            InspectBrand::Claude => {
                let col = [
                    0xd9 as f32 / 255.0,
                    0x77 as f32 / 255.0,
                    0x57 as f32 / 255.0,
                ];
                self.raster_path(CLAUDE_PATH, Style::Fill(Fill::NonZero), s, x, y, col, a);
            }
            InspectBrand::OpenAi => {
                self.raster_path(OPENAI_PATH, Style::Fill(Fill::NonZero), s, x, y, mono, a);
            }
            InspectBrand::Notion => {
                self.raster_path(NOTION_PATH, Style::Fill(Fill::NonZero), s, x, y, mono, a);
            }
            InspectBrand::GitHub => {
                self.raster_path(GITHUB_PATH, Style::Fill(Fill::NonZero), s, x, y, mono, a);
            }
            InspectBrand::Slack => {
                for &(path, rgb) in &SLACK_PATHS {
                    self.raster_path(path, Style::Fill(Fill::NonZero), s, x, y, rgb, a);
                }
            }
            InspectBrand::Stripe => {
                let col = [0x63 as f32 / 255.0, 0x5b as f32 / 255.0, 1.0];
                self.raster_path(STRIPE_PATH, Style::Fill(Fill::NonZero), s, x, y, col, a);
            }
        }
    }

    fn draw_spinner(&mut self, cx: f32, cy: f32, r: f32, angle_deg: f32, color: Hsla) {
        let (rgb, ca) = hsla_rgba(color);
        let alpha = ca * self.alpha_mul;
        if alpha <= 1e-5 {
            return;
        }
        let s = self.scale;
        let stroke_w = 1.4_f32;
        let (x0, y0, x1, y1) = self.bbox_px(cx - r, cy - r, r * 2.0, r * 2.0, stroke_w + 1.5);
        let start_rad = angle_deg.to_radians() - std::f32::consts::FRAC_PI_2;
        let sweep = std::f32::consts::FRAC_PI_2 * 1.35;

        for py in y0..y1 {
            let vy = self.origin_y + (py as f32 + 0.5) / s;
            let row = py * self.w;
            for px in x0..x1 {
                let vx = self.origin_x + (px as f32 + 0.5) / s;
                let dx = vx - cx;
                let dy = vy - cy;
                let rad = dx.hypot(dy);
                let ring_cov = (0.5 - ((rad - r).abs() - stroke_w * 0.5) * s).clamp(0.0, 1.0);
                if ring_cov <= 1e-4 {
                    continue;
                }
                // Background faint track
                over_pm(&mut self.pm[row + px], rgb, ring_cov * alpha * 0.25);

                // Leading arc
                let ang = (dy.atan2(dx) - start_rad).rem_euclid(std::f32::consts::TAU);
                if ang <= sweep {
                    over_pm(&mut self.pm[row + px], rgb, ring_cov * alpha);
                }
            }
        }
    }

    fn draw_check(&mut self, x: f32, y: f32, size: f32, color: Hsla) {
        let (rgb, ca) = hsla_rgba(color);
        let alpha = ca * self.alpha_mul;
        let mut st = Stroke::new(2.2);
        st.cap(Cap::Round).join(Join::Round);
        self.raster_path(
            "M4 12.5L9.2 17.5L20 6.5",
            Style::Stroke(st),
            size / 24.0,
            x,
            y,
            rgb,
            alpha,
        );
    }

    fn draw_tag_icon(&mut self, x: f32, y: f32, size: f32) {
        let mut st = Stroke::new(2.0);
        st.cap(Cap::Round).join(Join::Round);
        self.raster_path(
            "M4 8H20M4 16H20M8 4V20M16 4V20",
            Style::Stroke(st),
            size / 24.0,
            x,
            y,
            [1.0, 1.0, 1.0],
            self.alpha_mul,
        );
    }

    fn draw_hand_cursor(&mut self, x: f32, y: f32, size: f32) {
        let scale = size / 24.0;
        let a = self.alpha_mul;
        // Soft drop shadow
        self.raster_path(
            HAND_CURSOR_PATH,
            Style::Fill(Fill::NonZero),
            scale,
            x + 0.6,
            y + 1.2,
            [0.0, 0.0, 0.0],
            0.22 * a,
        );
        // White fill
        self.raster_path(
            HAND_CURSOR_PATH,
            Style::Fill(Fill::NonZero),
            scale,
            x,
            y,
            [1.0, 1.0, 1.0],
            a,
        );
        // Crisp black outline
        let mut st = Stroke::new(1.5);
        st.join(Join::Round).cap(Cap::Round);
        self.raster_path(
            HAND_CURSOR_PATH,
            Style::Stroke(st),
            scale,
            x,
            y,
            [0.08, 0.08, 0.09],
            a,
        );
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
        let (rgb, ca) = hsla_rgba(color);
        let alpha = ca * self.alpha_mul;
        let bytes = crate::inter_font_bytes(weight);
        let Some(font) = FontRef::from_index(bytes, 0) else {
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
    let mut lines: Vec<String> = Vec::new();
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
            // Clamp to 2 lines with trailing ellipsis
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

#[derive(Clone, Copy, Debug)]
struct RowSpan {
    top: f32,
    height: f32,
}

#[allow(clippy::too_many_arguments)]
fn paint_agent_card(
    canvas: &mut FlatCanvas,
    agent: &InspectAgent,
    card_x: f32,
    card_y: f32,
    mirror: bool,
    is_main: bool,
    spin_deg: f32,
    look: &Look,
    scale_ctx: &mut ScaleContext,
) -> (f32, [RowSpan; 3]) {
    let row_gap = if is_main { CARD_ROW_GAP } else { ABOVE_ROW_GAP };
    let pad_bottom = if is_main {
        CARD_PAD_BOTTOM
    } else {
        ABOVE_PAD_BOTTOM
    };
    let content_x = if mirror {
        card_x + CARD_W - CARD_PAD_SIDE - CONTENT_MAX_W
    } else {
        card_x + CARD_PAD_SIDE
    };

    // Measure task wrapping first so we know exact card height
    let tool_count = agent.tools.len().min(4);
    let tools_w = if tool_count == 0 {
        0.0
    } else {
        16.0 + (tool_count - 1) as f32 * 12.0 + 8.0
    };
    let task_max_w = (CONTENT_MAX_W - tools_w).max(60.0);
    let task_lines = wrap_two_lines(agent.task.as_ref(), task_max_w, 12.0, FontWeight::NORMAL);
    let task_h = (task_lines.len().max(1) as f32 * 16.0).max(18.0);

    let header_h = 28.0_f32;
    let meta_h = 14.0_f32;

    let r0_top = card_y + CARD_PAD_TOP;
    let r1_top = r0_top + header_h + row_gap;
    let r2_top = r1_top + task_h + row_gap;
    let card_h = (r2_top + meta_h + pad_bottom) - card_y;

    // 1. Card shadow, fill, and hairline border
    canvas.fill_card_shadow(card_x, card_y, CARD_W, card_h, CARD_RADIUS, look.shadow_a);
    canvas.fill_rounded_rect(card_x, card_y, CARD_W, card_h, CARD_RADIUS, look.card);
    canvas.stroke_rounded_rect(
        card_x,
        card_y,
        CARD_W,
        card_h,
        CARD_RADIUS,
        1.0,
        look.card_border,
        true,
    );

    // 2. Row 0: Header (22x22 avatar + name/model + status pill)
    let av_y = r0_top + 3.0;
    canvas.fill_rounded_rect(content_x, av_y, 22.0, 22.0, 6.0, look.avatar_bg);
    canvas.stroke_rounded_rect(
        content_x,
        av_y,
        22.0,
        22.0,
        6.0,
        0.75,
        look.avatar_border,
        true,
    );
    canvas.draw_brand(agent.avatar, content_x + 4.0, av_y + 4.0, 14.0, look.dark);

    let name_x = content_x + 30.0;
    canvas.draw_text(
        agent.name.as_ref(),
        name_x,
        r0_top,
        13.0,
        15.0,
        FontWeight::MEDIUM,
        look.strong,
        scale_ctx,
    );
    canvas.draw_text(
        agent.model.as_ref(),
        name_x,
        r0_top + 15.0,
        11.0,
        13.0,
        FontWeight::NORMAL,
        look.muted,
        scale_ctx,
    );

    // Status pill right-aligned in 236px content column
    let (status_label, pill_bg, pill_fg) = match agent.status {
        InspectAgentStatus::Running => ("Running", look.run_bg, look.run_fg),
        InspectAgentStatus::Done => ("Done", look.ok_bg, look.ok_fg),
    };
    let label_w = measure_text_width(status_label, 11.0, FontWeight::MEDIUM);
    let pill_w = 5.0 + 10.0 + 4.0 + label_w + 7.0;
    let pill_h = 20.0;
    let pill_x = content_x + CONTENT_MAX_W - pill_w;
    let pill_y = r0_top + (header_h - pill_h) * 0.5;
    canvas.fill_rounded_rect(pill_x, pill_y, pill_w, pill_h, 10.0, pill_bg);
    match agent.status {
        InspectAgentStatus::Running => {
            canvas.draw_spinner(pill_x + 10.0, pill_y + 10.0, 4.0, spin_deg, pill_fg);
        }
        InspectAgentStatus::Done => {
            canvas.draw_check(pill_x + 5.0, pill_y + 5.0, 10.0, pill_fg);
        }
    }
    canvas.draw_text(
        status_label,
        pill_x + 19.0,
        pill_y,
        11.0,
        pill_h,
        FontWeight::MEDIUM,
        pill_fg,
        scale_ctx,
    );

    // 3. Row 1: Task (overlapping 16x16 tool icon tiles + 2-line task text)
    for (ti, &tool) in agent.tools.iter().take(4).enumerate() {
        let tx = content_x + ti as f32 * 12.0;
        let ty = r1_top + 1.0;
        canvas.fill_rounded_rect(tx, ty, 16.0, 16.0, 4.0, look.tool_bg);
        canvas.stroke_rounded_rect(tx, ty, 16.0, 16.0, 4.0, 0.85, look.tool_border, true);
        canvas.draw_brand(tool, tx + 3.0, ty + 3.0, 10.0, look.dark);
    }
    let task_x = content_x + tools_w;
    for (li, line) in task_lines.iter().enumerate() {
        canvas.draw_text(
            line,
            task_x,
            r1_top + li as f32 * 16.0,
            12.0,
            16.0,
            FontWeight::NORMAL,
            look.text,
            scale_ctx,
        );
    }

    // 4. Row 2: Meta (cost + " · " + time)
    let cost_w = canvas.draw_text(
        agent.cost.as_ref(),
        content_x,
        r2_top,
        11.0,
        meta_h,
        FontWeight::MEDIUM,
        look.ink,
        scale_ctx,
    );
    let sep_text = format!(" · {}", agent.time);
    canvas.draw_text(
        &sep_text,
        content_x + cost_w,
        r2_top,
        11.0,
        meta_h,
        FontWeight::NORMAL,
        look.muted,
        scale_ctx,
    );

    (
        card_h,
        [
            RowSpan {
                top: r0_top,
                height: header_h,
            },
            RowSpan {
                top: r1_top,
                height: task_h,
            },
            RowSpan {
                top: r2_top,
                height: meta_h,
            },
        ],
    )
}

#[allow(clippy::too_many_arguments)]
fn paint_inspect_overlay(
    canvas: &mut FlatCanvas,
    card_x: f32,
    row: InspectRow,
    rows: &[RowSpan; 3],
    mirror: bool,
    look: &Look,
    scale_ctx: &mut ScaleContext,
) {
    let span = rows[row.index()];
    let sel_x = card_x;
    let sel_y = span.top - 10.0;
    let sel_w = CARD_W;
    let sel_h = span.height + 20.0;

    let content_x = if mirror {
        card_x + CARD_W - CARD_PAD_SIDE - CONTENT_MAX_W
    } else {
        card_x + CARD_PAD_SIDE
    };

    // 1. 10px diagonal 135deg hatched padding margin (3.5px pitch)
    canvas.fill_hatch_band(sel_x, sel_y, sel_w, sel_h, 10.0, 3.5, 0.85, look.hatch);

    // 2. Dashed inner 0.6px border at inset: 10px, radius 4px
    canvas.stroke_rounded_rect_dashed(
        sel_x + 10.0,
        sel_y + 10.0,
        sel_w - 20.0,
        sel_h - 20.0,
        4.0,
        0.65,
        3.0,
        2.5,
        look.dash,
    );

    // 3. Outer 1px blue selection frame
    canvas.stroke_rounded_rect(sel_x, sel_y, sel_w, sel_h, 0.0, 1.0, look.blue, true);

    // 4. Four 4x4 corner square handles (0.75px blue border, handle fill)
    for (hx, hy) in [
        (sel_x, sel_y),
        (sel_x + sel_w, sel_y),
        (sel_x, sel_y + sel_h),
        (sel_x + sel_w, sel_y + sel_h),
    ] {
        canvas.fill_rect(hx - 2.0, hy - 2.0, 4.0, 4.0, look.handle);
        canvas.stroke_rounded_rect(hx - 2.0, hy - 2.0, 4.0, 4.0, 0.0, 0.75, look.blue, true);
    }

    // 5. Blue tag pill above top-left (or top-right when mirror)
    let tag_label = row.label();
    let tag_text_w = measure_text_width(tag_label, 10.0, FontWeight::MEDIUM);
    let tag_w = 5.0 + 9.0 + 4.0 + tag_text_w + 5.0;
    let tag_h = 16.0;
    let tag_x = if mirror { sel_x + sel_w - tag_w } else { sel_x };
    let tag_y = sel_y - tag_h - 4.0;
    canvas.fill_rounded_rect(tag_x, tag_y, tag_w, tag_h, 3.5, look.blue);
    canvas.draw_tag_icon(tag_x + 5.0, tag_y + 3.5, 9.0);
    canvas.draw_text(
        tag_label,
        tag_x + 18.0,
        tag_y,
        10.0,
        tag_h,
        FontWeight::MEDIUM,
        hex(0xffffff),
        scale_ctx,
    );

    // 6. Blue "10" padding badges (top band & side band)
    let draw_mini_badge =
        |c: &mut FlatCanvas, cx: f32, cy: f32, text: &str, bg: Hsla, sctx: &mut ScaleContext| {
            let tw = measure_text_width(text, 8.0, FontWeight::MEDIUM);
            let bw = (tw + 6.0).max(13.0);
            let bh = 11.0;
            let bx = cx - bw * 0.5;
            let by = cy - bh * 0.5;
            c.fill_rounded_rect(bx, by, bw, bh, 2.5, bg);
            c.draw_text(
                text,
                bx + (bw - tw) * 0.5,
                by,
                8.0,
                bh,
                FontWeight::MEDIUM,
                hex(0xffffff),
                sctx,
            );
        };

    // Top 10 badge at exact upstream x (`rx + rw - 50px` / mirror `- 74px`)
    let top_badge_x = if mirror {
        content_x + CONTENT_MAX_W - 74.0 + 6.5
    } else {
        content_x + CONTENT_MAX_W - 50.0 + 6.5
    };
    draw_mini_badge(canvas, top_badge_x, sel_y + 5.0, "10", look.blue, scale_ctx);
    // Side 10 badge centered inside the left (or right when mirror) 10px padding band
    let side_badge_x = if mirror {
        sel_x + sel_w - 5.0
    } else {
        sel_x + 5.0
    };
    draw_mini_badge(
        canvas,
        side_badge_x,
        sel_y + sel_h * 0.5,
        "10",
        look.blue,
        scale_ctx,
    );

    // 7. Vertical red dashed guide (3px dash / 3px gap) + 7px caps + red "0" badge
    //    (hidden on last row `Meta`)
    if row != InspectRow::Meta {
        let guide_x = if mirror {
            sel_x + sel_w + 14.0
        } else {
            sel_x - 14.0
        };
        let g_top = sel_y;
        let g_bot = sel_y + sel_h;
        // Top and bottom 7px horizontal end-caps
        canvas.fill_rect(guide_x - 3.5, g_top, 7.0, 1.0, look.red);
        canvas.fill_rect(guide_x - 3.5, g_bot - 1.0, 7.0, 1.0, look.red);
        // Dashed vertical segments (3px on / 3px off)
        let mut y_cur = g_top + 1.0;
        while y_cur < g_bot - 1.0 {
            let seg_h = (g_bot - 1.0 - y_cur).min(3.0);
            canvas.fill_rect(guide_x - 0.5, y_cur, 1.0, seg_h, look.red);
            y_cur += 6.0;
        }
        // Red "0" badge right outside the guide midpoint
        let zero_cx = if mirror {
            guide_x + 12.0
        } else {
            guide_x - 12.0
        };
        draw_mini_badge(
            canvas,
            zero_cx,
            (g_top + g_bot) * 0.5,
            "0",
            look.red,
            scale_ctx,
        );
    }

    // 8. Bottom blue "W Fill 236px" pill at exact upstream x (`rx + rw - 50px`)
    let size_label = "W Fill 236px";
    let size_tw = measure_text_width(size_label, 10.0, FontWeight::MEDIUM);
    let size_w = size_tw + 10.0;
    let size_h = 14.0;
    let size_x = if mirror {
        content_x + CONTENT_MAX_W - 6.0 - size_w
    } else {
        content_x + CONTENT_MAX_W - 50.0
    };
    let size_y = sel_y + sel_h + 7.0;
    canvas.fill_rounded_rect(size_x, size_y, size_w, size_h, 3.0, look.blue);
    canvas.draw_text(
        size_label,
        size_x + 5.0,
        size_y,
        9.0,
        size_h,
        FontWeight::MEDIUM,
        hex(0xffffff),
        scale_ctx,
    );

    // 9. White black-outlined pointer hand cursor
    let hand_x = if mirror {
        content_x + CONTENT_MAX_W - 70.0
    } else {
        content_x + CONTENT_MAX_W - 46.0
    };
    let hand_y = sel_y + sel_h - 20.0;
    canvas.draw_hand_cursor(hand_x, hand_y, 18.0);
}

pub(crate) struct RenderInspectParams<'a> {
    pub agent: &'a InspectAgent,
    pub above: Option<&'a InspectAgent>,
    pub row: InspectRow,
    pub spin_deg: f32,
    pub mirror: bool,
    pub flat: bool,
    pub look: &'a Look,
    pub sf: f32,
}

/// Renders the entire 3D-tilted (or flat) inspectable agent card into a crisp
/// 2× HiDPI BGRA `RenderImage` with exact CSS perspective warp and edge fade mask.
pub(crate) fn render_inspect_image(params: &RenderInspectParams<'_>) -> Option<Arc<RenderImage>> {
    let look = params.look;
    let mirror = params.mirror;
    let flat = params.flat;

    // Flat stage coordinate bounds relative to transform-origin (0, 0):
    // Normal: card at [0..320], left gutter [-50..0], above card at [-150..-10], main [0..220]
    // Mirror: card at [-320..0], right gutter [0..50]
    let card_x = if mirror { -CARD_W } else { 0.0 };
    let min_u = if mirror { -CARD_W - 24.0 } else { -56.0 };
    let max_u = if mirror { 56.0 } else { CARD_W + 24.0 };
    let min_v = -168.0_f32;
    let max_v = 240.0_f32;

    let flat_scale = (params.sf * 1.25).clamp(1.5, 2.5);
    let mut flat_canvas = FlatCanvas::new(min_u, min_v, max_u - min_u, max_v - min_v, flat_scale);
    let mut scale_ctx = ScaleContext::new();

    // 1. Optional faded `above` card sitting above the main card
    if let Some(above) = params.above {
        let tool_count = above.tools.len().min(4);
        let tools_w = if tool_count == 0 {
            0.0
        } else {
            16.0 + (tool_count - 1) as f32 * 12.0 + 8.0
        };
        let above_lines = wrap_two_lines(
            above.task.as_ref(),
            (CONTENT_MAX_W - tools_w).max(60.0),
            12.0,
            FontWeight::NORMAL,
        );
        let above_task_h = (above_lines.len().max(1) as f32 * 16.0).max(18.0);
        let above_h = CARD_PAD_TOP
            + 28.0
            + ABOVE_ROW_GAP
            + above_task_h
            + ABOVE_ROW_GAP
            + 14.0
            + ABOVE_PAD_BOTTOM;
        let above_y = -(above_h + ABOVE_CARD_GAP);

        flat_canvas.alpha_mul = if look.dark { 0.46 } else { 0.50 };
        paint_agent_card(
            &mut flat_canvas,
            above,
            card_x,
            above_y,
            mirror,
            false,
            params.spin_deg,
            look,
            &mut scale_ctx,
        );
        flat_canvas.alpha_mul = 1.0;
    }

    // 2. Main card + Figma inspect selection overlay
    let (_main_h, rows) = paint_agent_card(
        &mut flat_canvas,
        params.agent,
        card_x,
        0.0,
        mirror,
        true,
        params.spin_deg,
        look,
        &mut scale_ctx,
    );
    paint_inspect_overlay(
        &mut flat_canvas,
        card_x,
        params.row,
        &rows,
        mirror,
        look,
        &mut scale_ctx,
    );

    // 3. Warp flat 2D canvas into output 394x395 * sf buffer via exact 3D homography
    //    and apply dual-axis CSS mask-image fade:
    //    - horizontal: 74% -> 100% fade on right (normal) or left (mirror)
    //    - vertical: 40% -> 82% fade on bottom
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
        // Vertical fade: 1.0 until 40%, linearly 0.0 at 82%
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
            // Horizontal fade: 1.0 until 74%, 0.0 at 100% (reversed when mirror)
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
