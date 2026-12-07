//! Exact 3D cylindrical drum projection (`rotateX`), theme tokens, all 8 AI
//! brand SVG paths, 2× HiDPI row strip rasterizer (`swash`), and software
//! perspective compositor for [`super::ModelWheel`].

use std::sync::Arc;

use gpui_kit::{FontWeight, Hsla, RenderImage, ShapedLine, SharedString, px};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::FontRef;
use swash::scale::{Render, ScaleContext, Source, image::Image as SwashImage};
use swash::zeno::{Fill, Format, Mask, Origin, Style, Transform, Vector};

use crate::paint::{hex, parse_svg_path, rgba, tracking};
use crate::theme::RiffTheme;

pub(crate) const ROW: f32 = 44.0;
pub(crate) const STAGE_H: f32 = ROW * 7.0;
pub(crate) const STAGE_CY: f32 = STAGE_H * 0.5;
pub(crate) const STEP_DEG: f32 = 20.0;
pub(crate) const VISIBLE: f32 = 4.0;
pub(crate) const PERSPECTIVE: f32 = 560.0;

pub(crate) const DEFAULT_WIDTH: f32 = 360.0;
pub(crate) const DEFAULT_HOLD_MS: u64 = 1500;

pub(crate) const PILL_HEIGHT: f32 = ROW - 6.0;
pub(crate) const PILL_RADIUS: f32 = 11.0;
pub(crate) const PILL_PAD_X: f32 = 28.0;

pub(crate) const ICON_SIZE: f32 = 18.0;
pub(crate) const LABEL_GAP: f32 = 10.0;
pub(crate) const FONT_SIZE: f32 = 16.0;
pub(crate) const STRIP_PAD_X: f32 = 2.0;
pub(crate) const EDGE_FADE_STOP: f32 = 0.22;

/// Cylinder radius `R = (ROW / 2) / tan(10°)` (`≈ 124.768 px`).
#[inline]
pub(crate) fn cylinder_radius() -> f32 {
    (ROW * 0.5) / (STEP_DEG * 0.5).to_radians().tan()
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub ink: Hsla,
    pub muted: Hsla,
    pub fill: Hsla,
    pub mark: Hsla,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        if theme.mode.is_dark() {
            Self {
                dark: true,
                ink: hex(0xededed),
                muted: hex(0x8a8a8f),
                fill: rgba(255, 255, 255, 0.07),
                mark: hex(0xededed),
            }
        } else {
            Self {
                dark: false,
                ink: hex(0x171717),
                muted: hex(0x8f8f8f),
                fill: rgba(0, 0, 0, 0.05),
                mark: hex(0x171717),
            }
        }
    }
}

/// Brand mark or custom vector SVG icon for one [`super::WheelModel`] row.
#[derive(Clone, Debug, PartialEq)]
pub enum WheelModelIcon {
    Claude,
    ChatGpt,
    Gemini,
    Perplexity,
    DeepSeek,
    Mistral,
    Qwen,
    Llama,
    CustomSvg {
        path: SharedString,
        view_box: (f32, f32),
        color: Option<Hsla>,
    },
    Initial(SharedString),
}

impl WheelModelIcon {
    pub(crate) fn cache_tag(&self) -> u64 {
        fn mix_u64(h: &mut u64, v: u64) {
            *h ^= v;
            *h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        fn mix_str(h: &mut u64, s: &str) {
            for &b in s.as_bytes() {
                mix_u64(h, u64::from(b));
            }
            mix_u64(h, 0xff);
        }
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        match self {
            Self::Claude => mix_u64(&mut h, 1),
            Self::ChatGpt => mix_u64(&mut h, 2),
            Self::Gemini => mix_u64(&mut h, 3),
            Self::Perplexity => mix_u64(&mut h, 4),
            Self::DeepSeek => mix_u64(&mut h, 5),
            Self::Mistral => mix_u64(&mut h, 6),
            Self::Qwen => mix_u64(&mut h, 7),
            Self::Llama => mix_u64(&mut h, 8),
            Self::CustomSvg {
                path,
                view_box,
                color,
            } => {
                mix_u64(&mut h, 9);
                mix_str(&mut h, path.as_ref());
                mix_u64(&mut h, u64::from(view_box.0.to_bits()));
                mix_u64(&mut h, u64::from(view_box.1.to_bits()));
                if let Some(c) = color {
                    let r = c.to_rgb();
                    mix_u64(&mut h, u64::from(r.r.to_bits()));
                    mix_u64(&mut h, u64::from(r.g.to_bits()));
                    mix_u64(&mut h, u64::from(r.b.to_bits()));
                    mix_u64(&mut h, u64::from(r.a.to_bits()));
                }
            }
            Self::Initial(s) => {
                mix_u64(&mut h, 10);
                mix_str(&mut h, s.as_ref());
            }
        }
        h
    }
}

/* ---------- Exact Brand SVG Paths (Simple Icons / Official Marks) ---------- */

const CLAUDE_PATH: &str = "M4.709 15.955l4.72-2.647.08-.23-.08-.128H9.2l-.79-.048-2.698-.073-2.339-.097-2.266-.122-.571-.121L0 11.784l.055-.352.48-.321.686.06 1.52.103 2.278.158 1.652.097 2.449.255h.389l.055-.157-.134-.098-.103-.097-2.358-1.596-2.552-1.688-1.336-.972-.724-.491-.364-.462-.158-1.008.656-.722.881.06.225.061.893.686 1.908 1.476 2.491 1.833.365.304.145-.103.019-.073-.164-.274-1.355-2.446-1.446-2.49-.644-1.032-.17-.619a2.97 2.97 0 01-.104-.729L6.283.134 6.696 0l.996.134.42.364.62 1.414 1.002 2.229 1.555 3.03.456.898.243.832.091.255h.158V9.01l.128-1.706.237-2.095.23-2.695.08-.76.376-.91.747-.492.584.28.48.685-.067.444-.286 1.851-.559 2.903-.364 1.942h.212l.243-.242.985-1.306 1.652-2.064.73-.82.85-.904.547-.431h1.033l.76 1.129-.34 1.166-1.064 1.347-.881 1.142-1.264 1.7-.79 1.36.073.11.188-.02 2.856-.606 1.543-.28 1.841-.315.833.388.091.395-.328.807-1.969.486-2.309.462-3.439.813-.042.03.049.061 1.549.146.662.036h1.622l3.02.225.79.522.474.638-.079.485-1.215.62-1.64-.389-3.829-.91-1.312-.329h-.182v.11l1.093 1.068 2.006 1.81 2.509 2.33.127.578-.322.455-.34-.049-2.205-1.657-.851-.747-1.926-1.62h-.128v.17l.444.649 2.345 3.521.122 1.08-.17.353-.608.213-.668-.122-1.374-1.925-1.415-2.167-1.143-1.943-.14.08-.674 7.254-.316.37-.729.28-.607-.461-.322-.747.322-1.476.389-1.924.315-1.53.286-1.9.17-.632-.012-.042-.14.018-1.434 1.967-2.18 2.945-1.726 1.845-.414.164-.717-.37.067-.662.401-.589 2.388-3.036 1.44-1.882.93-1.086-.006-.158h-.055L4.132 18.56l-1.13.146-.487-.456.061-.746.231-.243 1.908-1.312-.006.006z";

const CHATGPT_PATH: &str = "M22.2819 9.8211a5.9847 5.9847 0 0 0-.5157-4.9108 6.0462 6.0462 0 0 0-6.5098-2.9A6.0651 6.0651 0 0 0 4.9807 4.1818a5.9847 5.9847 0 0 0-3.9977 2.9 6.0462 6.0462 0 0 0 .7427 7.0966 5.98 5.98 0 0 0 .511 4.9107 6.051 6.051 0 0 0 6.5146 2.9001A5.9847 5.9847 0 0 0 13.2599 24a6.0557 6.0557 0 0 0 5.7718-4.2058 5.9894 5.9894 0 0 0 3.9977-2.9001 6.0557 6.0557 0 0 0-.7475-7.0729zm-9.022 12.6081a4.4755 4.4755 0 0 1-2.8764-1.0408l.1419-.0804 4.7783-2.7582a.7948.7948 0 0 0 .3927-.6813v-6.7369l2.02 1.1686a.071.071 0 0 1 .038.052v5.5826a4.504 4.504 0 0 1-4.4945 4.4944zm-9.6607-4.1254a4.4708 4.4708 0 0 1-.5346-3.0137l.142.0852 4.783 2.7582a.7712.7712 0 0 0 .7806 0l5.8428-3.3685v2.3324a.0804.0804 0 0 1-.0332.0615L9.74 19.9502a4.4992 4.4992 0 0 1-6.1408-1.6464zM2.3408 7.8956a4.485 4.485 0 0 1 2.3655-1.9728V11.6a.7664.7664 0 0 0 .3879.6765l5.8144 3.3543-2.0201 1.1685a.0757.0757 0 0 1-.071 0l-4.8303-2.7865A4.504 4.504 0 0 1 2.3408 7.872zm16.5963 3.8558L13.1038 8.364 15.1192 7.2a.0757.0757 0 0 1 .071 0l4.8303 2.7913a4.4944 4.4944 0 0 1-.6765 8.1042v-5.6772a.79.79 0 0 0-.407-.667zm2.0107-3.0231l-.142-.0852-4.7735-2.7818a.7759.7759 0 0 0-.7854 0L9.409 9.2297V6.8974a.0662.0662 0 0 1 .0284-.0615l4.8303-2.7866a4.4992 4.4992 0 0 1 6.6802 4.66zM8.3065 12.863l-2.02-1.1638a.0804.0804 0 0 1-.038-.0567V6.0742a4.4992 4.4992 0 0 1 7.3757-3.4537l-.142.0805L8.704 5.459a.7948.7948 0 0 0-.3927.6813zm1.0976-2.3654l2.602-1.4998 2.6069 1.4998v2.9994l-2.5974 1.4997-2.6067-1.4997Z";

const GEMINI_PATH: &str = "M11.04 19.32Q12 21.51 12 24q0-2.49.93-4.68.96-2.19 2.58-3.81t3.81-2.55Q21.51 12 24 12q-2.49 0-4.68-.93a12.3 12.3 0 0 1-3.81-2.58 12.3 12.3 0 0 1-2.58-3.81Q12 2.49 12 0q0 2.49-.96 4.68-.93 2.19-2.55 3.81a12.3 12.3 0 0 1-3.81 2.58Q2.49 12 0 12q2.49 0 4.68.96 2.19.93 3.81 2.55t2.55 3.81Z";

const PERPLEXITY_PATH: &str = "M22.3977 7.0896h-2.3106V.0676l-7.5094 6.3542V.1577h-1.1554v6.1966L4.4904 0v7.0896H1.6023v10.3976h2.8882V24l6.932-6.3591v6.2005h1.1554v-6.0469l6.9318 6.1807v-6.4879h2.8882V7.0896zm-3.4657-4.531v4.531h-5.355l5.355-4.531zm-13.2862.0676 4.8691 4.4634H5.6458V2.6262zM2.7576 16.332V8.245h7.8476l-6.1149 6.1147v1.9723H2.7576zm2.8882 5.0404v-3.8852h.0001v-2.6488l5.7763-5.7764v7.0111l-5.7764 5.2993zm12.7086.0248-5.7766-5.1509V9.0618l5.7766 5.7766v6.5588zm2.8882-5.0652h-1.733v-1.9723L13.3948 8.245h7.8478v8.087z";

const DEEPSEEK_PATH: &str = "M21.4 13.8C21.8 11.1 20.6 7.8 17.8 6.4C14.9 5.0 11.4 5.8 9.2 8.4C7.9 9.9 6.7 11.2 5.3 11.6C4.4 9.5 3.1 8.1 1.4 7.7C1.0 7.6 0.8 8.0 1.0 8.4C1.8 9.9 2.5 11.4 2.7 12.6C1.9 13.5 1.1 14.5 0.6 15.6C0.4 16.0 0.7 16.4 1.1 16.3C2.8 15.9 4.3 14.8 5.4 13.7C7.1 16.3 10.1 18.2 13.6 18.4C14.5 19.6 16.0 20.3 17.5 20.1C17.9 20.0 18.0 19.6 17.7 19.3C17.0 18.6 16.7 17.8 16.9 17.1C19.3 16.6 21.1 15.6 21.9 14.5C22.1 14.2 21.8 13.8 21.4 13.8ZM17.3 10.0A1.1 1.1 0 1 0 17.3 12.2A1.1 1.1 0 1 0 17.3 10.0Z";

const MISTRAL_PATH: &str = "M3.428 3.429h3.429v3.428H3.428V3.429zm13.715 0h3.428v3.428h-3.428V3.429zM3.428 6.857h6.858v3.429H3.428V6.857zm10.286 0h6.857v3.429h-6.857V6.857zM3.428 10.286h17.143v3.428H3.428v-3.428zm0 3.428h3.429v3.429H3.428v-3.429zm6.858 0h3.428v3.429h-3.428v-3.429zm6.857 0h3.428v3.429h-3.428v-3.429zM0 17.143h10.286v3.428H0v-3.428zm13.714 0H24v3.428H13.714v-3.428z";

const QWEN_PATH: &str = "M12.00 1.40L15.25 6.37L21.18 6.70L18.50 12.00L21.18 17.30L15.25 17.63L12.00 22.60L8.75 17.63L2.82 17.30L5.50 12.00L2.82 6.70L8.75 6.37ZM12.00 8.20L15.29 10.10L15.29 13.90L12.00 15.80L8.71 13.90L8.71 10.10Z";

const LLAMA_PATH: &str = "M6.915 4.03c-1.968 0-3.683 1.28-4.871 3.113C.704 9.208 0 11.883 0 14.449c0 .706.07 1.369.21 1.973a6.624 6.624 0 0 0 .265.86 5.297 5.297 0 0 0 .371.761c.696 1.159 1.818 1.927 3.593 1.927 1.497 0 2.633-.671 3.965-2.444.76-1.012 1.144-1.626 2.663-4.32l.756-1.339.186-.325c.061.1.121.196.183.3l2.152 3.595c.724 1.21 1.665 2.556 2.47 3.314 1.046.987 1.992 1.22 3.06 1.22 1.075 0 1.876-.355 2.455-.843a3.743 3.743 0 0 0 .81-.973c.542-.939.861-2.127.861-3.745 0-2.72-.681-5.357-2.084-7.45-1.282-1.912-2.957-2.93-4.716-2.93-1.047 0-2.088.467-3.053 1.308-.652.57-1.257 1.29-1.82 2.05-.69-.875-1.335-1.547-1.958-2.056-1.182-.966-2.315-1.303-3.454-1.303zm10.16 2.053c1.147 0 2.188.758 2.992 1.999 1.132 1.748 1.647 4.195 1.647 6.4 0 1.548-.368 2.9-1.839 2.9-.58 0-1.027-.23-1.664-1.004-.496-.601-1.343-1.878-2.832-4.358l-.617-1.028a44.908 44.908 0 0 0-1.255-1.98c.07-.109.141-.224.211-.327 1.12-1.667 2.118-2.602 3.358-2.602zm-10.201.553c1.265 0 2.058.791 2.675 1.446.307.327.737.871 1.234 1.579l-1.02 1.566c-.757 1.163-1.882 3.017-2.837 4.338-1.191 1.649-1.81 1.817-2.486 1.817-.524 0-1.038-.237-1.383-.794-.263-.426-.464-1.13-.464-2.046 0-2.221.63-4.535 1.66-6.088.454-.687.964-1.226 1.533-1.533a2.264 2.264 0 0 1 1.088-.285z";

fn icon_vector_spec(icon: &WheelModelIcon, mark: Hsla) -> Option<(&str, (f32, f32), Fill, Hsla)> {
    match icon {
        WheelModelIcon::Claude => Some((CLAUDE_PATH, (24.0, 24.0), Fill::NonZero, hex(0xd97757))),
        WheelModelIcon::ChatGpt => Some((CHATGPT_PATH, (24.0, 24.0), Fill::EvenOdd, mark)),
        WheelModelIcon::Gemini => Some((GEMINI_PATH, (24.0, 24.0), Fill::NonZero, hex(0x8e75b2))),
        WheelModelIcon::Perplexity => {
            Some((PERPLEXITY_PATH, (24.0, 24.0), Fill::EvenOdd, hex(0x1fb8cd)))
        }
        WheelModelIcon::DeepSeek => {
            Some((DEEPSEEK_PATH, (24.0, 24.0), Fill::EvenOdd, hex(0x5786fe)))
        }
        WheelModelIcon::Mistral => Some((MISTRAL_PATH, (24.0, 24.0), Fill::NonZero, hex(0xfa520f))),
        WheelModelIcon::Qwen => Some((QWEN_PATH, (24.0, 24.0), Fill::EvenOdd, hex(0x6950ef))),
        WheelModelIcon::Llama => Some((LLAMA_PATH, (24.0, 24.0), Fill::EvenOdd, hex(0x0467df))),
        WheelModelIcon::CustomSvg {
            path,
            view_box,
            color,
        } => Some((
            path.as_ref(),
            *view_box,
            Fill::EvenOdd,
            color.unwrap_or(mark),
        )),
        WheelModelIcon::Initial(_) => None,
    }
}

/* ---------- 3D Cylinder Geometry & Closed-Form Inverse Homography ---------- */

/// Wraps `index - offset` into `(-count/2, count/2]`.
#[inline]
pub(crate) fn wrap_rel(index: usize, offset: f32, count: usize) -> f32 {
    let n = count.max(1) as f32;
    let mut rel = (index as f32 - offset).rem_euclid(n);
    if rel > n * 0.5 {
        rel -= n;
    }
    rel
}

/// Vertical drum edge fade mask: `transparent -> #000 22% -> #000 78% -> transparent`.
#[inline]
pub(crate) fn edge_fade_mask(y_frac: f32) -> f32 {
    let y = y_frac.clamp(0.0, 1.0);
    if y < EDGE_FADE_STOP {
        y / EDGE_FADE_STOP
    } else if y > 1.0 - EDGE_FADE_STOP {
        (1.0 - y) / EDGE_FADE_STOP
    } else {
        1.0
    }
}

/// Exact CSS `translateZ(-R) rotateX(-theta) translateZ(+R)` transform for one
/// row on the 3D cylinder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RowTransform {
    pub rel: f32,
    pub theta: f32,
    pub sin_t: f32,
    pub cos_t: f32,
    pub opacity: f32,
    pub is_active: bool,
}

impl RowTransform {
    pub fn compute(index: usize, offset: f32, count: usize) -> Self {
        let rel = wrap_rel(index, offset, count);
        let theta = (rel * STEP_DEG).to_radians();
        let (sin_t, cos_t) = theta.sin_cos();
        let opacity = if rel.abs() > VISIBLE {
            0.0
        } else {
            cos_t.max(0.0).powf(1.6)
        };
        Self {
            rel,
            theta,
            sin_t,
            cos_t,
            opacity,
            is_active: rel.abs() < 0.5,
        }
    }

    /// Forward perspective projection from local row coords `(u, v)` to stage
    /// CSS coordinates `(sx, sy)`.
    #[inline]
    pub fn project_point(&self, u: f32, v: f32, ox: f32) -> Option<(f32, f32)> {
        let r = cylinder_radius();
        let y3 = r * self.sin_t + v * self.cos_t;
        let z3 = r * (self.cos_t - 1.0) - v * self.sin_t;
        let denom = PERSPECTIVE - z3;
        if denom <= PERSPECTIVE * 0.05 {
            return None;
        }
        let scale = PERSPECTIVE / denom;
        Some((ox + u * scale, STAGE_CY + y3 * scale))
    }

    /// Closed-form inverse homography along horizontal scanline `sy`.
    /// Returns `(v, w_clip)` where `u = (sx - ox) * w_clip`.
    #[inline]
    pub fn unproject_scanline(&self, sy: f32) -> Option<(f32, f32)> {
        let dy = f64::from(sy) - f64::from(STAGE_CY);
        let r = f64::from(cylinder_radius());
        let p = f64::from(PERSPECTIVE);
        let sin_t = f64::from(self.sin_t);
        let cos_t = f64::from(self.cos_t);
        let denom = p * cos_t - dy * sin_t;
        if denom.abs() <= 1e-6 {
            return None;
        }
        let v = (dy * (p - r * (cos_t - 1.0)) - p * r * sin_t) / denom;
        let z3 = r * (cos_t - 1.0) - v * sin_t;
        let w_clip = (p - z3) / p;
        if w_clip <= 0.05 {
            return None;
        }
        Some((v as f32, w_clip as f32))
    }

    /// Exact inverse projection from stage CSS coordinates `(sx, sy)` to local
    /// row coordinates `(u, v)`.
    #[cfg(test)]
    #[inline]
    pub fn unproject_point(&self, sx: f32, sy: f32, ox: f32) -> Option<(f32, f32)> {
        let (v, w_clip) = self.unproject_scanline(sy)?;
        Some(((sx - ox) * w_clip, v))
    }
}

/* ---------- 2× HiDPI Row Strip Rasterizer & 3D Drum Compositor ---------- */

#[inline]
fn over_pm(dst: &mut [f32; 4], rgb: [f32; 3], a: f32) {
    if a <= 1e-5 {
        return;
    }
    let a = a.clamp(0.0, 1.0);
    let inv = 1.0 - a;
    dst[0] = rgb[0] * a + dst[0] * inv;
    dst[1] = rgb[1] * a + dst[1] * inv;
    dst[2] = rgb[2] * a + dst[2] * inv;
    dst[3] = a + dst[3] * inv;
}

#[inline]
fn over_pm_premul(dst: &mut [f32; 4], src: [f32; 4], opacity: f32) {
    let a = (src[3] * opacity).clamp(0.0, 1.0);
    if a <= 1e-5 {
        return;
    }
    let inv = 1.0 - a;
    dst[0] = src[0] * opacity + dst[0] * inv;
    dst[1] = src[1] * opacity + dst[1] * inv;
    dst[2] = src[2] * opacity + dst[2] * inv;
    dst[3] = a + dst[3] * inv;
}

/// Pre-rasterized flat 2× HiDPI row strip (`18×18` brand SVG + `10px` gap +
/// tracked Inter model name) in premultiplied RGBA.
pub(crate) struct RowStrip {
    pub width_px: u32,
    pub height_px: u32,
    pub label_w: f32,
    pub sf: f32,
    pub pm: Vec<[f32; 4]>,
}

/// Rasterizes a standalone 18×18 icon into an 8-bit alpha mask (used by both
/// row-strip assembly and unit tests).
pub(crate) fn rasterize_icon_alpha(icon: &WheelModelIcon, size_px: u32) -> Vec<u8> {
    let sz = size_px.max(8);
    let n = (sz as usize) * (sz as usize);
    let mut alpha = vec![0u8; n];
    if let Some((path, (vw, vh), fill, _)) = icon_vector_spec(icon, hex(0x171717)) {
        let s = (sz as f32 / vw.max(1.0)).min(sz as f32 / vh.max(1.0));
        let dx = (sz as f32 - vw * s) * 0.5;
        let dy = (sz as f32 - vh * s) * 0.5;
        let xform = Transform::scale(s, s).then(&Transform::translation(dx, dy));
        let cmds = parse_svg_path(path);
        Mask::new(cmds.as_slice())
            .size(sz, sz)
            .origin(Origin::TopLeft)
            .transform(Some(xform))
            .style(Style::Fill(fill))
            .render_into(&mut alpha, None);
    }
    alpha
}

/// Rasterizes one flat row (`18×18` brand icon + `10px` gap + Inter `16px`
/// `-0.01em` tracked label) at HiDPI scale factor `sf`.
pub(crate) fn rasterize_row_strip(
    icon: &WheelModelIcon,
    line: &ShapedLine,
    look: &Look,
    is_active: bool,
    sf: f32,
) -> Arc<RowStrip> {
    let sf = sf.clamp(1.0, 3.0);
    let letter_spacing = tracking(px(FONT_SIZE)).as_f32();
    let glyph_count: usize = line.runs.iter().map(|r| r.glyphs.len()).sum();
    let text_w = (line.width.as_f32() + letter_spacing * glyph_count as f32).max(0.0);
    let label_w = ICON_SIZE + LABEL_GAP + text_w;
    let strip_w_css = label_w + STRIP_PAD_X * 2.0;

    let width_px = (strip_w_css * sf).ceil().max(1.0) as u32;
    let height_px = (ROW * sf).round().max(1.0) as u32;
    let wi = width_px as usize;
    let hi = height_px as usize;
    let mut pm = vec![[0.0f32; 4]; wi * hi];

    // 1. Brand SVG icon (18×18 centered vertically at y = (44 - 18) / 2 = 13)
    let icon_x_css = STRIP_PAD_X;
    let icon_y_css = (ROW - ICON_SIZE) * 0.5;
    if let Some((path, (vw, vh), fill, col)) = icon_vector_spec(icon, look.mark) {
        let icon_px = (ICON_SIZE * sf).round().max(8.0) as u32;
        let alpha = rasterize_icon_alpha(icon, icon_px);
        let _ = (path, vw, vh, fill);
        let rgb = col.to_rgb();
        let src_rgb = [rgb.r, rgb.g, rgb.b];
        let ox = (icon_x_css * sf).round() as i32;
        let oy = (icon_y_css * sf).round() as i32;
        let ipx = icon_px as i32;
        for ry in 0..ipx {
            let dy = oy + ry;
            if dy < 0 || dy >= hi as i32 {
                continue;
            }
            let dst_row = dy as usize * wi;
            let src_row = (ry * ipx) as usize;
            for rx in 0..ipx {
                let dx = ox + rx;
                if dx < 0 || dx >= wi as i32 {
                    continue;
                }
                let cov = alpha[src_row + rx as usize];
                if cov > 0 {
                    over_pm(
                        &mut pm[dst_row + dx as usize],
                        src_rgb,
                        (f32::from(cov) / 255.0) * rgb.a,
                    );
                }
            }
        }
    } else if let WheelModelIcon::Initial(text) = icon {
        let text_col = if is_active { look.ink } else { look.muted }.to_rgb();
        let badge_rgb = [text_col.r, text_col.g, text_col.b];
        let cx = (icon_x_css + ICON_SIZE * 0.5) * sf;
        let cy = (icon_y_css + ICON_SIZE * 0.5) * sf;
        let rad = (ICON_SIZE * 0.45) * sf;
        let y0 = ((cy - rad - 1.0).floor() as isize).clamp(0, hi as isize) as usize;
        let y1 = ((cy + rad + 1.0).ceil() as isize).clamp(0, hi as isize) as usize;
        let x0 = ((cx - rad - 1.0).floor() as isize).clamp(0, wi as isize) as usize;
        let x1 = ((cx + rad + 1.0).ceil() as isize).clamp(0, wi as isize) as usize;
        for py in y0..y1 {
            for px_i in x0..x1 {
                let d = ((px_i as f32 + 0.5 - cx).hypot(py as f32 + 0.5 - cy)) - rad;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    over_pm(&mut pm[py * wi + px_i], badge_rgb, cov * 0.14);
                }
            }
        }
        if let Some(ch) = text.chars().next()
            && let Some(font) = FontRef::from_index(crate::inter_font_bytes(FontWeight::MEDIUM), 0)
        {
            let gid = font.charmap().map(ch);
            let mut ctx = ScaleContext::new();
            let mut scaler = ctx.builder(font).size(11.0 * sf).hint(true).build();
            let mut glyph_img = SwashImage::new();
            let sources = [Source::Outline];
            if Render::new(&sources).format(Format::Alpha).render_into(
                &mut scaler,
                gid,
                &mut glyph_img,
            ) {
                let gw = glyph_img.placement.width as i32;
                let gh = glyph_img.placement.height as i32;
                let left = (cx - gw as f32 * 0.5).round() as i32;
                let top = (cy - gh as f32 * 0.5).round() as i32;
                for row in 0..gh {
                    let dy = top + row;
                    if dy < 0 || dy >= hi as i32 {
                        continue;
                    }
                    for col in 0..gw {
                        let dx = left + col;
                        if dx < 0 || dx >= wi as i32 {
                            continue;
                        }
                        let a = glyph_img.data[(row * gw + col) as usize];
                        if a > 0 {
                            over_pm(
                                &mut pm[dy as usize * wi + dx as usize],
                                badge_rgb,
                                f32::from(a) / 255.0,
                            );
                        }
                    }
                }
            }
        }
    }

    // 2. Inter Medium text with `-0.01em` tracking, rasterized via `swash`
    let text_x_css = STRIP_PAD_X + ICON_SIZE + LABEL_GAP;
    let ascent = line.ascent.as_f32().round();
    let descent = line.descent.as_f32().round();
    let baseline_y_css = (ROW - (ascent + descent)) * 0.5 + ascent;
    let text_col = if is_active { look.ink } else { look.muted }.to_rgb();
    let text_rgb = [text_col.r, text_col.g, text_col.b];

    let font_bytes = crate::inter_font_bytes(FontWeight::MEDIUM);
    if let Some(font) = FontRef::from_index(font_bytes, 0) {
        let mut ctx = ScaleContext::new();
        let mut scaler = ctx.builder(font).size(FONT_SIZE * sf).hint(true).build();
        let mut glyph_img = SwashImage::new();
        let sources = [Source::Outline];
        let mut idx = 0usize;

        for run in &line.runs {
            for glyph in &run.glyphs {
                let gid = u16::try_from(glyph.id.0).unwrap_or(0);
                let gx =
                    (text_x_css + glyph.position.x.as_f32() + letter_spacing * idx as f32) * sf;
                let gy = (baseline_y_css + glyph.position.y.as_f32()) * sf;
                idx += 1;

                let fx = gx - gx.floor();
                let fy = -(gy - gy.floor());

                glyph_img.clear();
                let ok = Render::new(&sources)
                    .format(Format::Alpha)
                    .offset(Vector::new(fx, fy))
                    .render_into(&mut scaler, gid, &mut glyph_img);
                if !ok || glyph_img.placement.width == 0 || glyph_img.placement.height == 0 {
                    continue;
                }

                let left = gx.floor() as i32 + glyph_img.placement.left;
                let top = gy.floor() as i32 - glyph_img.placement.top;
                let gw = glyph_img.placement.width as i32;
                let gh = glyph_img.placement.height as i32;

                for row in 0..gh {
                    let dy = top + row;
                    if dy < 0 || dy >= hi as i32 {
                        continue;
                    }
                    let dst_row = dy as usize * wi;
                    let src_row = (row * gw) as usize;
                    for col in 0..gw {
                        let dx = left + col;
                        if dx < 0 || dx >= wi as i32 {
                            continue;
                        }
                        let cov = glyph_img.data[src_row + col as usize];
                        if cov > 0 {
                            over_pm(
                                &mut pm[dst_row + dx as usize],
                                text_rgb,
                                (f32::from(cov) / 255.0) * text_col.a,
                            );
                        }
                    }
                }
            }
        }
    }

    Arc::new(RowStrip {
        width_px,
        height_px,
        label_w,
        sf,
        pm,
    })
}

#[inline]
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

/// Projects all visible rows (`|rel| <= 4.0`) onto the 3D cylinder at 2× HiDPI
/// using the exact closed-form `rotateX` inverse homography and applies the
/// `22%..78%` vertical edge fade mask.
pub(crate) fn render_wheel_stage(
    strips: &[(RowTransform, Arc<RowStrip>)],
    container_w: f32,
    sf: f32,
) -> Option<Arc<RenderImage>> {
    let sf = sf.clamp(1.0, 3.0);
    let wi = (container_w * sf).round().max(1.0) as usize;
    let hi = (STAGE_H * sf).round().max(1.0) as usize;
    let ox = container_w * 0.5;
    let half_row = ROW * 0.5;
    let mut pm = vec![[0.0f32; 4]; wi * hi];

    // Painter's order: furthest rows first, center row last on top.
    let mut order: Vec<usize> = (0..strips.len())
        .filter(|&i| strips[i].0.opacity > 1e-4)
        .collect();
    order.sort_by(|&a, &b| {
        strips[b]
            .0
            .rel
            .abs()
            .total_cmp(&strips[a].0.rel.abs())
            .then_with(|| a.cmp(&b))
    });

    for idx in order {
        let (xf, ref strip) = strips[idx];
        let strip_w_css = strip.width_px as f32 / strip.sf;
        let half_w = strip_w_css * 0.5;
        let sw = strip.width_px as usize;
        let sh = strip.height_px as usize;

        let (Some((_, sy_top)), Some((_, sy_bot))) = (
            xf.project_point(0.0, -half_row, ox),
            xf.project_point(0.0, half_row, ox),
        ) else {
            continue;
        };
        let y_min = sy_top.min(sy_bot) - 1.5;
        let y_max = sy_top.max(sy_bot) + 1.5;
        let y0 = ((y_min * sf).floor() as isize).clamp(0, hi as isize) as usize;
        let y1 = ((y_max * sf).ceil() as isize).clamp(0, hi as isize) as usize;

        for py_i in y0..y1 {
            let sy = (py_i as f32 + 0.5) / sf;
            let Some((v, w_clip)) = xf.unproject_scanline(sy) else {
                continue;
            };
            if v.abs() > half_row + 1.0 / strip.sf {
                continue;
            }
            let fy = (v + half_row) * strip.sf;
            let sx_half = half_w / w_clip + 1.5;
            let x0 = (((ox - sx_half) * sf).floor() as isize).clamp(0, wi as isize) as usize;
            let x1 = (((ox + sx_half) * sf).ceil() as isize).clamp(0, wi as isize) as usize;
            let dst_row = py_i * wi;

            for px_i in x0..x1 {
                let sx = (px_i as f32 + 0.5) / sf;
                let u = (sx - ox) * w_clip;
                let fx = (u + half_w) * strip.sf;
                let sample = sample_pm_bilinear(&strip.pm, sw, sh, fx, fy);
                if sample[3] > 1e-4 {
                    over_pm_premul(&mut pm[dst_row + px_i], sample, xf.opacity);
                }
            }
        }
    }

    // Apply vertical edge fade mask (`transparent -> #000 22% -> #000 78% -> transparent`)
    // and convert premultiplied RGBA -> straight BGRA for GPUI RenderImage.
    let mut bgra = vec![0u8; wi * hi * 4];
    let inv_hi = 1.0 / hi as f32;
    for py_i in 0..hi {
        let mask = edge_fade_mask((py_i as f32 + 0.5) * inv_hi);
        if mask <= 1e-4 {
            continue;
        }
        let row = py_i * wi;
        for px_i in 0..wi {
            let [r, g, b, a] = pm[row + px_i];
            if a <= 1e-4 {
                continue;
            }
            let out_a = a * mask;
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
