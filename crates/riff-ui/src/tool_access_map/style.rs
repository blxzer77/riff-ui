use std::sync::{Arc, OnceLock};

use gpui_kit::{BoxShadow, Hsla, RenderImage, SharedString, point, px};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Cap, Fill, Join, Mask, Origin, Stroke, Style, Transform};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const TOOL_W: f32 = 130.0;
pub(crate) const TOOL_H: f32 = 46.0;
pub(crate) const TOOL_GAP: f32 = 12.0;
pub(crate) const AGENT_W: f32 = 200.0;
pub(crate) const CORNER_R: f32 = 8.0;
pub(crate) const NARROW_BP: f32 = 540.0;
pub(crate) const SPIN_PERIOD_MS: f32 = 900.0;
pub(crate) const GLINT_PERIOD_MS: f32 = 1600.0;

/// Visual icon displayed in a tool card's 16×16 tile.
#[derive(Clone)]
pub enum ToolIcon {
    Slack,
    GitHub,
    Notion,
    Figma,
    Stripe,
    Postgres,
    Terminal,
    Browser,
    Initial(SharedString),
    Image(Arc<RenderImage>),
}

impl std::fmt::Debug for ToolIcon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Slack => write!(f, "ToolIcon::Slack"),
            Self::GitHub => write!(f, "ToolIcon::GitHub"),
            Self::Notion => write!(f, "ToolIcon::Notion"),
            Self::Figma => write!(f, "ToolIcon::Figma"),
            Self::Stripe => write!(f, "ToolIcon::Stripe"),
            Self::Postgres => write!(f, "ToolIcon::Postgres"),
            Self::Terminal => write!(f, "ToolIcon::Terminal"),
            Self::Browser => write!(f, "ToolIcon::Browser"),
            Self::Initial(s) => write!(f, "ToolIcon::Initial({s:?})"),
            Self::Image(_) => write!(f, "ToolIcon::Image(..)"),
        }
    }
}

impl PartialEq for ToolIcon {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Slack, Self::Slack)
            | (Self::GitHub, Self::GitHub)
            | (Self::Notion, Self::Notion)
            | (Self::Figma, Self::Figma)
            | (Self::Stripe, Self::Stripe)
            | (Self::Postgres, Self::Postgres)
            | (Self::Terminal, Self::Terminal)
            | (Self::Browser, Self::Browser) => true,
            (Self::Initial(a), Self::Initial(b)) => a == b,
            (Self::Image(a), Self::Image(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// Visual avatar mark for an agent pill and center agent card.
#[derive(Clone)]
pub enum AgentAvatar {
    Claude,
    OpenAi,
    Gemini,
    Grok,
    Initials(SharedString),
    Image(Arc<RenderImage>),
}

impl std::fmt::Debug for AgentAvatar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Claude => write!(f, "AgentAvatar::Claude"),
            Self::OpenAi => write!(f, "AgentAvatar::OpenAi"),
            Self::Gemini => write!(f, "AgentAvatar::Gemini"),
            Self::Grok => write!(f, "AgentAvatar::Grok"),
            Self::Initials(s) => write!(f, "AgentAvatar::Initials({s:?})"),
            Self::Image(_) => write!(f, "AgentAvatar::Image(..)"),
        }
    }
}

impl PartialEq for AgentAvatar {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Claude, Self::Claude)
            | (Self::OpenAi, Self::OpenAi)
            | (Self::Gemini, Self::Gemini)
            | (Self::Grok, Self::Grok) => true,
            (Self::Initials(a), Self::Initials(b)) => a == b,
            (Self::Image(a), Self::Image(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub tray: Hsla,
    pub card: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub fill: Hsla,
    pub well: Hsla,
    pub accent: Hsla,
    pub used: Hsla,
    pub glint: Hsla,
    pub off: Hsla,
    pub brand_bg: Hsla,
    pub brand_fg: Hsla,
    pub ok_bg: Hsla,
    pub ok_fg: Hsla,
    pub warn_bg: Hsla,
    pub warn_fg: Hsla,
    pub danger_bg: Hsla,
    pub danger_fg: Hsla,
    pub solid: Hsla,
    pub on_solid: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub tab_shadow: Vec<BoxShadow>,
    pub agent_shadow: Vec<BoxShadow>,
    pub tool_shadow: Vec<BoxShadow>,
    pub panel_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let ring = |color: Hsla, spread: f32| BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(spread),
            inset: false,
        };

        let card_shadow = if dark {
            vec![
                ring(rgba(255, 255, 255, 0.08), 0.5),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.4)),
            ]
        } else {
            vec![
                ring(rgba(0, 0, 0, 0.06), 0.5),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.05)),
            ]
        };

        let tab_shadow = if dark {
            vec![
                ring(rgba(255, 255, 255, 0.1), 0.5),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.35)),
            ]
        } else {
            vec![
                ring(rgba(0, 0, 0, 0.07), 0.5),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.06)),
            ]
        };

        let agent_shadow = if dark {
            vec![
                ring(rgba(255, 255, 255, 0.1), 0.5),
                css_shadow(4., 14., -4., rgba(0, 0, 0, 0.5)),
            ]
        } else {
            vec![
                ring(rgba(0, 0, 0, 0.07), 0.5),
                css_shadow(2., 8., -2., rgba(0, 0, 0, 0.08)),
            ]
        };

        let tool_shadow = if dark {
            vec![
                ring(rgba(255, 255, 255, 0.09), 0.5),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.35)),
            ]
        } else {
            vec![
                ring(rgba(0, 0, 0, 0.06), 0.5),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
                css_shadow(1., 1., -1., rgba(0, 0, 0, 0.06)),
            ]
        };

        let panel_shadow = if dark {
            vec![
                ring(rgba(255, 255, 255, 0.1), 0.5),
                css_shadow(6., 20., -6., rgba(0, 0, 0, 0.55)),
            ]
        } else {
            vec![
                ring(rgba(0, 0, 0, 0.07), 0.5),
                css_shadow(6., 20., -6., rgba(0, 0, 0, 0.12)),
            ]
        };

        if dark {
            Self {
                dark,
                tray: hex(0x19191c),
                card: hex(0x232326),
                strong: hex(0xededed),
                ink: hex(0xededed),
                text: hex(0xa1a1a6),
                muted: hex(0x7c7c82),
                faint: hex(0x4a4a50),
                line: hex(0x2f2f34),
                fill: hex(0x2c2c30),
                well: hex(0x28282b),
                accent: hex(0x4fb0fe),
                used: hex(0x0190fe),
                glint: hex(0xb9e0ff),
                off: hex(0x3a3a40),
                brand_bg: hex(0x1b2b4a),
                brand_fg: hex(0x8ab4ff),
                ok_bg: hex(0x163022),
                ok_fg: hex(0x5fc88a),
                warn_bg: hex(0x3a2712),
                warn_fg: hex(0xffb35c),
                danger_bg: hex(0x3b1c14),
                danger_fg: hex(0xff8a7a),
                solid: hex(0xededed),
                on_solid: hex(0x141416),
                card_shadow,
                tab_shadow,
                agent_shadow,
                tool_shadow,
                panel_shadow,
            }
        } else {
            Self {
                dark,
                tray: hex(0xf0f0f0),
                card: hex(0xffffff),
                strong: hex(0x171717),
                ink: hex(0x171717),
                text: hex(0x6b6b6b),
                muted: hex(0x8a8a8a),
                faint: hex(0xb8b8b8),
                line: hex(0xececec),
                fill: hex(0xf2f2f2),
                well: hex(0xf7f7f7),
                accent: hex(0x4fb0fe),
                used: hex(0x83c7fe),
                glint: hex(0x4fb0fe),
                off: hex(0xd6d6d6),
                brand_bg: hex(0xeaf1ff),
                brand_fg: hex(0x2f6bff),
                ok_bg: hex(0xe8f6ee),
                ok_fg: hex(0x1e8a4f),
                warn_bg: hex(0xfff1e0),
                warn_fg: hex(0xb25e00),
                danger_bg: hex(0xfdecea),
                danger_fg: hex(0xc4320a),
                solid: hex(0x171717),
                on_solid: hex(0xffffff),
                card_shadow,
                tab_shadow,
                agent_shadow,
                tool_shadow,
                panel_shadow,
            }
        }
    }
}

/* ---------- Rasterized tool & agent icons via swash::zeno ---------- */

const SLACK_PATHS: [(&str, [f32; 3]); 4] = [
    (
        "M8.834 5.042a2.528 2.528 0 0 1-2.521-2.52A2.528 2.528 0 0 1 8.834 0a2.528 2.528 0 0 1 2.521 2.522v2.52H8.834zm0 1.271a2.528 2.528 0 0 1 2.521 2.521 2.528 2.528 0 0 1-2.521 2.521H2.522A2.528 2.528 0 0 1 0 8.834a2.528 2.528 0 0 1 2.522-2.521h6.312z",
        [0x36 as f32 / 255., 0xc5 as f32 / 255., 0xf0 as f32 / 255.],
    ),
    (
        "M18.956 8.834a2.528 2.528 0 0 1 2.522-2.521A2.528 2.528 0 0 1 24 8.834a2.528 2.528 0 0 1-2.522 2.521h-2.522V8.834zm-1.268 0a2.528 2.528 0 0 1-2.523 2.521 2.527 2.527 0 0 1-2.52-2.521V2.522A2.527 2.527 0 0 1 15.165 0a2.528 2.528 0 0 1 2.523 2.522v6.312z",
        [0x2e as f32 / 255., 0xb6 as f32 / 255., 0x7d as f32 / 255.],
    ),
    (
        "M15.165 18.956a2.528 2.528 0 0 1 2.523 2.522A2.528 2.528 0 0 1 15.165 24a2.527 2.527 0 0 1-2.52-2.522v-2.522h2.52zm0-1.268a2.527 2.527 0 0 1-2.52-2.523 2.526 2.526 0 0 1 2.52-2.52h6.313A2.527 2.527 0 0 1 24 15.165a2.528 2.528 0 0 1-2.522 2.523h-6.313z",
        [0xec as f32 / 255., 0xb2 as f32 / 255., 0x2e as f32 / 255.],
    ),
    (
        "M5.042 15.165a2.528 2.528 0 0 1-2.52 2.523A2.528 2.528 0 0 1 0 15.165a2.527 2.527 0 0 1 2.522-2.52h2.52v2.52zm1.271 0a2.527 2.527 0 0 1 2.521-2.52 2.527 2.527 0 0 1 2.521 2.52v6.313A2.528 2.528 0 0 1 8.834 24a2.528 2.528 0 0 1-2.521-2.522v-6.313z",
        [0xe0 as f32 / 255., 0x1e as f32 / 255., 0x5a as f32 / 255.],
    ),
];

const GITHUB_PATH: &str = "M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12";

const NOTION_PATH: &str = "M4.459 4.208c.746.606 1.026.56 2.428.466l13.215-.793c.28 0 .047-.28-.046-.326L17.86 1.968c-.42-.326-.981-.7-2.055-.607L3.01 2.295c-.466.046-.56.28-.374.466zm.793 3.08v13.904c0 .747.373 1.027 1.214.98l14.523-.84c.841-.046.935-.56.935-1.167V6.354c0-.606-.233-.933-.748-.887l-15.177.887c-.56.047-.747.327-.747.933zm14.337.745c.093.42 0 .84-.42.888l-.7.14v10.264c-.608.327-1.168.514-1.635.514-.748 0-.935-.234-1.495-.933l-4.577-7.186v6.952L12.21 19s0 .84-1.168.84l-3.222.186c-.093-.186 0-.653.327-.746l.84-.233V9.854L7.822 9.76c-.094-.42.14-1.026.793-1.073l3.456-.233 4.764 7.279v-6.44l-1.215-.139c-.093-.514.28-.887.747-.933zM1.936 1.035l13.31-.98c1.634-.14 2.055-.047 3.082.7l4.249 2.986c.7.513.934.653.934 1.213v16.378c0 1.026-.373 1.634-1.68 1.726l-15.458.934c-.98.047-1.448-.093-1.962-.747l-3.129-4.06c-.56-.747-.793-1.306-.793-1.96V2.667c0-.839.374-1.54 1.447-1.632z";

const FIGMA_PATHS: [(&str, [f32; 3]); 5] = [
    (
        "M9.5 57C14.7467 57 19 52.7467 19 47.5V38H9.5C4.25329 38 0 42.2533 0 47.5C0 52.7467 4.25329 57 9.5 57Z",
        [0x0a as f32 / 255., 0xcf as f32 / 255., 0x83 as f32 / 255.],
    ),
    (
        "M0 28.5C0 23.2533 4.25329 19 9.5 19H19V38H9.5C4.25329 38 0 33.7467 0 28.5Z",
        [0xa2 as f32 / 255., 0x59 as f32 / 255., 1.0],
    ),
    (
        "M0 9.5C0 4.25329 4.25329 0 9.5 0H19V19H9.5C4.25329 19 0 14.7467 0 9.5Z",
        [0xf2 as f32 / 255., 0x4e as f32 / 255., 0x1e as f32 / 255.],
    ),
    (
        "M19 0H28.5C33.7467 0 38 4.25329 38 9.5C38 14.7467 33.7467 19 28.5 19H19V0Z",
        [1.0, 0x72 as f32 / 255., 0x62 as f32 / 255.],
    ),
    (
        "M38 28.5C38 33.7467 33.7467 38 28.5 38C23.2533 38 19 33.7467 19 28.5C19 23.2533 23.2533 19 28.5 19C33.7467 19 38 23.2533 38 28.5Z",
        [0x1a as f32 / 255., 0xbc as f32 / 255., 0xfe as f32 / 255.],
    ),
];

const STRIPE_PATH: &str = "M13.976 9.15c-2.172-.806-3.356-1.426-3.356-2.409 0-.831.683-1.305 1.901-1.305 2.227 0 4.515.858 6.09 1.631l.89-5.494C18.252.975 15.697 0 12.165 0 9.667 0 7.589.654 6.104 1.872 4.56 3.147 3.757 4.992 3.757 7.218c0 4.039 2.467 5.76 6.476 7.219 2.585.92 3.445 1.574 3.445 2.583 0 .98-.84 1.545-2.354 1.545-1.875 0-4.965-.921-6.99-2.109l-.9 5.555C5.175 22.99 8.385 24 11.714 24c2.641 0 4.843-.624 6.328-1.813 1.664-1.305 2.525-3.236 2.525-5.732 0-4.128-2.524-5.851-6.594-7.305h.003z";

const POSTGRES_PATH: &str = "M4 6.5C4 4.567 7.582 3 12 3s8 1.567 8 3.5S16.418 10 12 10 4 8.433 4 6.5ZM4 6.5v11C4 19.433 7.582 21 12 21s8-1.567 8-3.5v-11M4 12c0 1.933 3.582 3.5 8 3.5s8-1.567 8-3.5";

const TERMINAL_PATH: &str = "M4 17l6-6-6-6M12 19h8";

const BROWSER_PATH: &str = "M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20ZM2 12h20M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10Z";

const CLAUDE_RAYS_PATH: &str = "M600 600L1083 515M600 600L1018 752M600 600L912 972M600 600L679 1048M600 600L431 1065M600 600L263 883M600 600L117 685M600 600L177 446M600 600L288 228M600 600L523 162M600 600L769 135M600 600L945 311";

const OPENAI_KNOT_PATH: &str = "M13.47 14.55L16.29 9.68A4.96 4.96 0 0 0 7.76 4.65M10.53 14.55L16.16 14.55A4.96 4.96 0 0 0 16.24 4.65M9.06 12.00L11.87 16.88A4.96 4.96 0 0 0 20.49 12.00M10.53 9.45L7.71 14.33A4.96 4.96 0 0 0 16.24 19.35M13.47 9.45L7.84 9.45A4.96 4.96 0 0 0 7.76 19.35M14.94 12.00L12.13 7.13A4.96 4.96 0 0 0 3.51 12.00";

const GEMINI_STAR_PATH: &str = "M12 1C12 7.075 16.925 12 23 12C16.925 12 12 16.925 12 23C12 16.925 7.075 12 1 12C7.075 12 12 7.075 12 1Z";

const GROK_ARC_PATH: &str = "M16.8 12A4.8 4.8 0 1 1 12 7.2M8.6 16.2L16.2 7.8";

fn maybe_gray(rgb: [f32; 3], grayscale: bool) -> [f32; 3] {
    if !grayscale {
        return rgb;
    }
    let y = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2];
    [y, y, y]
}

fn over_pm(dst: &mut [f32; 4], rgb: [f32; 3], a: f32) {
    if a <= 0.0 {
        return;
    }
    let inv = 1.0 - a;
    dst[0] = rgb[0] * a + dst[0] * inv;
    dst[1] = rgb[1] * a + dst[1] * inv;
    dst[2] = rgb[2] * a + dst[2] * inv;
    dst[3] = a + dst[3] * inv;
}

fn pm_to_image(pm: &[[f32; 4]], size_px: u32) -> Arc<RenderImage> {
    let mut bgra = vec![0u8; pm.len() * 4];
    for (i, &[r, g, b, a]) in pm.iter().enumerate() {
        if a <= 1e-4 {
            continue;
        }
        let inv = 1.0 / a;
        let p = i * 4;
        bgra[p] = ((b * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[p + 1] = ((g * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[p + 2] = ((r * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[p + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    let img = RgbaImage::from_raw(size_px, size_px, bgra).expect("valid tool map icon buffer");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

fn raster_fill(
    paths: &[(&str, [f32; 3])],
    view_w: f32,
    view_h: f32,
    grayscale: bool,
) -> Arc<RenderImage> {
    let size_px = 48u32;
    let s = size_px as f32;
    let scale = (s / view_w).min(s / view_h);
    let dx = (s - view_w * scale) * 0.5;
    let dy = (s - view_h * scale) * 0.5;
    let xform = Transform::scale(scale, scale).then(&Transform::translation(dx, dy));
    let mut pm = vec![[0.0f32; 4]; (size_px * size_px) as usize];
    let mut mask = vec![0u8; (size_px * size_px) as usize];
    for &(d, rgb) in paths {
        mask.fill(0);
        let cmds = crate::paint::parse_svg_path(d);
        Mask::new(cmds.as_slice())
            .size(size_px, size_px)
            .origin(Origin::TopLeft)
            .transform(Some(xform))
            .style(Style::Fill(Fill::NonZero))
            .render_into(&mut mask, None);
        let col = maybe_gray(rgb, grayscale);
        for (i, &cov) in mask.iter().enumerate() {
            if cov > 0 {
                over_pm(&mut pm[i], col, cov as f32 / 255.0);
            }
        }
    }
    pm_to_image(&pm, size_px)
}

fn raster_stroke(
    d: &str,
    view: f32,
    stroke_w: f32,
    rgb: [f32; 3],
    grayscale: bool,
) -> Arc<RenderImage> {
    let size_px = 48u32;
    let scale = size_px as f32 / view;
    let mut st = Stroke::new(stroke_w);
    st.cap(Cap::Round).join(Join::Round);
    let mut mask = vec![0u8; (size_px * size_px) as usize];
    let cmds = crate::paint::parse_svg_path(d);
    Mask::new(cmds.as_slice())
        .size(size_px, size_px)
        .origin(Origin::TopLeft)
        .transform(Some(Transform::scale(scale, scale)))
        .style(Style::Stroke(st))
        .render_into(&mut mask, None);
    let col = maybe_gray(rgb, grayscale);
    let mut pm = vec![[0.0f32; 4]; (size_px * size_px) as usize];
    for (i, &cov) in mask.iter().enumerate() {
        if cov > 0 {
            over_pm(&mut pm[i], col, cov as f32 / 255.0);
        }
    }
    pm_to_image(&pm, size_px)
}

pub(crate) fn tool_icon_image(
    icon: &ToolIcon,
    dark: bool,
    grayscale: bool,
) -> Option<Arc<RenderImage>> {
    match icon {
        ToolIcon::Slack => {
            static COL: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static GRAY: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if grayscale { &GRAY } else { &COL };
            Some(
                slot.get_or_init(|| raster_fill(&SLACK_PATHS, 24.0, 24.0, grayscale))
                    .clone(),
            )
        }
        ToolIcon::GitHub => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            let rgb = if dark {
                [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
            } else {
                [0x18 as f32 / 255., 0x17 as f32 / 255., 0x17 as f32 / 255.]
            };
            Some(
                slot.get_or_init(|| raster_fill(&[(GITHUB_PATH, rgb)], 24.0, 24.0, false))
                    .clone(),
            )
        }
        ToolIcon::Notion => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            let rgb = if dark {
                [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
            } else {
                [0x17 as f32 / 255., 0x17 as f32 / 255., 0x17 as f32 / 255.]
            };
            Some(
                slot.get_or_init(|| raster_fill(&[(NOTION_PATH, rgb)], 24.0, 24.0, false))
                    .clone(),
            )
        }
        ToolIcon::Figma => {
            static COL: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static GRAY: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if grayscale { &GRAY } else { &COL };
            Some(
                slot.get_or_init(|| raster_fill(&FIGMA_PATHS, 38.0, 57.0, grayscale))
                    .clone(),
            )
        }
        ToolIcon::Stripe => {
            static COL: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static GRAY: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if grayscale { &GRAY } else { &COL };
            Some(
                slot.get_or_init(|| {
                    raster_fill(
                        &[(STRIPE_PATH, [0x63 as f32 / 255., 0x5b as f32 / 255., 1.0])],
                        24.0,
                        24.0,
                        grayscale,
                    )
                })
                .clone(),
            )
        }
        ToolIcon::Postgres => {
            static COL: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static GRAY: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if grayscale { &GRAY } else { &COL };
            Some(
                slot.get_or_init(|| {
                    raster_stroke(
                        POSTGRES_PATH,
                        24.0,
                        1.9,
                        [0x33 as f32 / 255., 0x67 as f32 / 255., 0x91 as f32 / 255.],
                        grayscale,
                    )
                })
                .clone(),
            )
        }
        ToolIcon::Terminal => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            let rgb = if dark {
                [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
            } else {
                [0x17 as f32 / 255., 0x17 as f32 / 255., 0x17 as f32 / 255.]
            };
            Some(
                slot.get_or_init(|| raster_stroke(TERMINAL_PATH, 24.0, 2.0, rgb, false))
                    .clone(),
            )
        }
        ToolIcon::Browser => {
            static COL: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static GRAY: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if grayscale { &GRAY } else { &COL };
            Some(
                slot.get_or_init(|| {
                    raster_stroke(
                        BROWSER_PATH,
                        24.0,
                        1.8,
                        [0x2f as f32 / 255., 0x6b as f32 / 255., 1.0],
                        grayscale,
                    )
                })
                .clone(),
            )
        }
        ToolIcon::Initial(_) => None,
        ToolIcon::Image(img) => Some(img.clone()),
    }
}

fn raster_gemini() -> Arc<RenderImage> {
    static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
    IMG.get_or_init(|| {
        let size_px = 48u32;
        let scale = size_px as f32 / 24.0;
        let mut mask = vec![0u8; (size_px * size_px) as usize];
        let cmds = crate::paint::parse_svg_path(GEMINI_STAR_PATH);
        Mask::new(cmds.as_slice())
            .size(size_px, size_px)
            .origin(Origin::TopLeft)
            .transform(Some(Transform::scale(scale, scale)))
            .style(Style::Fill(Fill::NonZero))
            .render_into(&mut mask, None);
        let mut pm = vec![[0.0f32; 4]; (size_px * size_px) as usize];
        let c0 = [0x1c as f32 / 255., 0x7d as f32 / 255., 1.0];
        let c1 = [0x1c as f32 / 255., 0x69 as f32 / 255., 1.0];
        let c2 = [0xb0 as f32 / 255., 0x4d as f32 / 255., 1.0];
        for y in 0..size_px {
            for x in 0..size_px {
                let idx = (y * size_px + x) as usize;
                let cov = mask[idx];
                if cov == 0 {
                    continue;
                }
                let t = ((x + y) as f32 / (2.0 * (size_px - 1) as f32)).clamp(0.0, 1.0);
                let rgb = if t < 0.5 {
                    let u = t * 2.0;
                    [
                        c0[0] + (c1[0] - c0[0]) * u,
                        c0[1] + (c1[1] - c0[1]) * u,
                        c0[2] + (c1[2] - c0[2]) * u,
                    ]
                } else {
                    let u = (t - 0.5) * 2.0;
                    [
                        c1[0] + (c2[0] - c1[0]) * u,
                        c1[1] + (c2[1] - c1[1]) * u,
                        c1[2] + (c2[2] - c1[2]) * u,
                    ]
                };
                over_pm(&mut pm[idx], rgb, cov as f32 / 255.0);
            }
        }
        pm_to_image(&pm, size_px)
    })
    .clone()
}

pub(crate) fn avatar_image(avatar: &AgentAvatar, dark: bool) -> Option<Arc<RenderImage>> {
    match avatar {
        AgentAvatar::Claude => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(
                IMG.get_or_init(|| {
                    raster_stroke(
                        CLAUDE_RAYS_PATH,
                        1200.0,
                        82.0,
                        [0xd9 as f32 / 255., 0x77 as f32 / 255., 0x57 as f32 / 255.],
                        false,
                    )
                })
                .clone(),
            )
        }
        AgentAvatar::OpenAi => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            let rgb = if dark {
                [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
            } else {
                [0x17 as f32 / 255., 0x17 as f32 / 255., 0x17 as f32 / 255.]
            };
            Some(
                slot.get_or_init(|| raster_stroke(OPENAI_KNOT_PATH, 24.0, 1.75, rgb, false))
                    .clone(),
            )
        }
        AgentAvatar::Gemini => Some(raster_gemini()),
        AgentAvatar::Grok => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            let rgb = if dark {
                [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
            } else {
                [0x18 as f32 / 255., 0x18 as f32 / 255., 0x1b as f32 / 255.]
            };
            Some(
                slot.get_or_init(|| raster_stroke(GROK_ARC_PATH, 24.0, 2.0, rgb, false))
                    .clone(),
            )
        }
        AgentAvatar::Initials(_) => None,
        AgentAvatar::Image(img) => Some(img.clone()),
    }
}
