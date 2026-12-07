use std::sync::{Arc, OnceLock};

use gpui_kit::{BoxShadow, Hsla, Pixels, RenderImage, point, px};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Fill, Mask, Origin, Style, Transform};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const ROW_H: f32 = 48.0;
pub(crate) const MIN_MS: u64 = 60_000;
pub(crate) const DEFAULT_SPAN_MS: u64 = 30 * MIN_MS;
pub(crate) const MAX_WIDTH: Pixels = px(760.);
pub(crate) const NARROW_BP: Pixels = px(520.);
pub(crate) const SHIMMER_PERIOD_MS: f32 = 1800.0;
pub(crate) const PULSE_PERIOD_MS: f32 = 1600.0;

/// Built-in agent brand avatar logos rendered inside the 26x26 logo tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LaneLogo {
    Claude,
    OpenAi,
    Gemini,
}

impl LaneLogo {
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "claude" => Some(Self::Claude),
            "openai" => Some(Self::OpenAi),
            "gemini" => Some(Self::Gemini),
            _ => None,
        }
    }
}

/// Built-in 12x12 tool icons rendered inside task blocks (up to 3 per block).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LaneToolIcon {
    Google,
    Slack,
    GitHub,
    Notion,
    Stripe,
}

impl LaneToolIcon {
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "google" => Some(Self::Google),
            "slack" => Some(Self::Slack),
            "github" => Some(Self::GitHub),
            "notion" => Some(Self::Notion),
            "stripe" => Some(Self::Stripe),
            _ => None,
        }
    }
}

/// Resolved color and shadow tokens for [`super::AgentLanes`].
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub tray: Hsla,
    pub card: Hsla,
    pub overlay: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub rail: Hsla,
    pub wash: Hsla,
    pub fill: Hsla,
    pub done: Hsla,
    pub solid: Hsla,
    pub on_solid: Hsla,
    pub spark: Hsla,
    pub run_bg: Hsla,
    pub run_fg: Hsla,
    pub run_edge: Hsla,
    pub shimmer: Hsla,
    pub warn_bg: Hsla,
    pub warn_fg: Hsla,
    pub danger_bg: Hsla,
    pub danger_fg: Hsla,
    pub tip_bg: Hsla,
    pub tip_ink: Hsla,
    pub tip_muted: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub tile_shadow: Vec<BoxShadow>,
    pub pop_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let ring = |color: Hsla| BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: false,
        };

        if dark {
            Self {
                dark,
                tray: theme.subtle,
                card: theme.surface,
                overlay: theme.overlay,
                strong: hex(0xffffff),
                ink: rgba(255, 255, 255, 0.9),
                text: rgba(255, 255, 255, 0.62),
                muted: rgba(255, 255, 255, 0.45),
                faint: rgba(255, 255, 255, 0.28),
                line: rgba(255, 255, 255, 0.08),
                rail: rgba(255, 255, 255, 0.2),
                wash: rgba(255, 255, 255, 0.04),
                fill: rgba(255, 255, 255, 0.08),
                done: rgba(255, 255, 255, 0.06),
                solid: rgba(255, 255, 255, 0.92),
                on_solid: hex(0x141416),
                spark: rgba(0, 96, 226, 0.765),
                run_bg: rgba(0, 119, 255, 0x3a as f32 / 255.0),
                run_fg: theme.info,
                run_edge: theme.blue.opacity(0.60),
                shimmer: rgba(255, 255, 255, 0.12),
                warn_bg: rgba(251, 106, 0, 0x25 as f32 / 255.0),
                warn_fg: theme.warning,
                danger_bg: rgba(255, 53, 35, 0x2b as f32 / 255.0),
                danger_fg: theme.danger,
                tip_bg: rgba(250, 250, 250, 0.94),
                tip_ink: hex(0x171717),
                tip_muted: rgba(23, 23, 23, 0.62),
                card_shadow: theme.shadow_card.clone(),
                tile_shadow: vec![
                    ring(hex(0x2a2a2e)),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.3)),
                ],
                pop_shadow: theme.shadow_popover.clone(),
            }
        } else {
            Self {
                dark,
                tray: theme.subtle,
                card: theme.surface,
                overlay: theme.overlay,
                strong: hex(0x171717),
                ink: hex(0x171717),
                text: hex(0x6b6b6b),
                muted: hex(0x8a8a8a),
                faint: hex(0xb8b8b8),
                line: hex(0xececec),
                rail: hex(0xc4c4c8),
                wash: hex(0xf6f6f6),
                fill: hex(0xececec),
                done: hex(0xf2f2f3),
                solid: hex(0x171717),
                on_solid: hex(0xffffff),
                spark: rgba(0, 96, 226, 0.765),
                run_bg: rgba(1, 144, 254, 0.10),
                run_fg: theme.blue,
                run_edge: theme.blue.opacity(0.55),
                shimmer: rgba(255, 255, 255, 0.55),
                warn_bg: hex(0xfff1e0),
                warn_fg: theme.warning,
                danger_bg: hex(0xfdecea),
                danger_fg: theme.danger,
                tip_bg: rgba(23, 23, 23, 0.92),
                tip_ink: hex(0xffffff),
                tip_muted: rgba(255, 255, 255, 0.65),
                card_shadow: theme.shadow_card.clone(),
                tile_shadow: vec![
                    ring(hex(0xececec)),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
                ],
                pop_shadow: theme.shadow_popover.clone(),
            }
        }
    }
}

const CLAUDE_PATH: &str = "M12 2L13.6 8.2L19.1 4.9L15.8 10.4L22 12L15.8 13.6L19.1 19.1L13.6 15.8L12 22L10.4 15.8L4.9 19.1L8.2 13.6L2 12L8.2 10.4L4.9 4.9L10.4 8.2Z";

const OPENAI_PATH: &str = "M12 2.2C9.4 2.2 7.2 3.9 6.5 6.3C4.1 6.8 2.4 9 2.4 11.5C2.4 13.4 3.4 15.1 4.9 16.1C4.7 18.6 6.5 20.9 9 21.4C10.9 21.8 12.8 21.1 14 19.8C16.5 20.4 19.1 18.9 19.9 16.4C21.6 15.1 22.1 12.7 21.1 10.6C21.6 8.1 20 5.7 17.5 5.1C16.2 3.3 14.2 2.2 12 2.2ZM12 7.4L15.9 9.7V14.3L12 16.6L8.1 14.3V9.7L12 7.4Z";

const GEMINI_PATH: &str = "M12 2C12.7 7.2 16.8 11.3 22 12C16.8 12.7 12.7 16.8 12 22C11.3 16.8 7.2 12.7 2 12C7.2 11.3 11.3 7.2 12 2Z";

const GOOGLE_PATHS: [(&str, [f32; 3]); 4] = [
    (
        "M21.8 12.2c0-.7-.1-1.4-.2-2H12v3.8h5.5c-.2 1.2-.9 2.3-2 3v2.5h3.2c1.9-1.7 3.1-4.3 3.1-7.3z",
        [0x42 as f32 / 255., 0x85 as f32 / 255., 0xf4 as f32 / 255.],
    ),
    (
        "M12 22c2.7 0 5-.9 6.7-2.5l-3.2-2.5c-.9.6-2.1 1-3.5 1-2.7 0-5-1.8-5.8-4.3H2.9v2.6C4.6 19.7 8 22 12 22z",
        [0x34 as f32 / 255., 0xa8 as f32 / 255., 0x53 as f32 / 255.],
    ),
    (
        "M6.2 13.7c-.2-.6-.3-1.1-.3-1.7s.1-1.2.3-1.7V7.7H2.9C2.3 9 2 10.4 2 12s.3 3 .9 4.3l3.3-2.6z",
        [0xfb as f32 / 255., 0xbc as f32 / 255., 0x05 as f32 / 255.],
    ),
    (
        "M12 6c1.5 0 2.8.5 3.9 1.5l2.9-2.9C17 2.9 14.7 2 12 2 8 2 4.6 4.3 2.9 7.7l3.3 2.6C7 7.8 9.3 6 12 6z",
        [0xea as f32 / 255., 0x43 as f32 / 255., 0x35 as f32 / 255.],
    ),
];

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

const STRIPE_PATH: &str = "M13.976 9.15c-2.172-.806-3.356-1.426-3.356-2.409 0-.831.683-1.305 1.901-1.305 2.227 0 4.515.858 6.09 1.631l.89-5.494C18.252.975 15.697 0 12.165 0 9.667 0 7.589.654 6.104 1.872 4.56 3.147 3.757 4.992 3.757 7.218c0 4.039 2.467 5.76 6.476 7.219 2.585.92 3.445 1.574 3.445 2.583 0 .98-.84 1.545-2.354 1.545-1.875 0-4.965-.921-6.99-2.109l-.9 5.555C5.175 22.99 8.385 24 11.714 24c2.641 0 4.843-.624 6.328-1.813 1.664-1.305 2.525-3.236 2.525-5.732 0-4.128-2.524-5.851-6.594-7.305h.003z";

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

fn pm_to_image(pm: &[[f32; 4]], size: u32) -> Arc<RenderImage> {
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
    let img = RgbaImage::from_raw(size, size, bgra).expect("valid lane icon buffer");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

fn raster_multi(paths: &[(&str, [f32; 3])], fill: Fill) -> Arc<RenderImage> {
    let size = 48u32;
    let scale = size as f32 / 24.0;
    let xform = Transform::scale(scale, scale);
    let mut pm = vec![[0.0f32; 4]; (size * size) as usize];
    let mut mask = vec![0u8; (size * size) as usize];
    for &(d, rgb) in paths {
        mask.fill(0);
        let cmds = crate::paint::parse_svg_path(d);
        Mask::new(cmds.as_slice())
            .size(size, size)
            .origin(Origin::TopLeft)
            .transform(Some(xform))
            .style(Style::Fill(fill))
            .render_into(&mut mask, None);
        for (i, &cov) in mask.iter().enumerate() {
            if cov > 0 {
                over_pm(&mut pm[i], rgb, cov as f32 / 255.0);
            }
        }
    }
    pm_to_image(&pm, size)
}

pub(crate) fn logo_image(logo: LaneLogo, dark: bool) -> Arc<RenderImage> {
    match logo {
        LaneLogo::Claude => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            IMG.get_or_init(|| {
                raster_multi(
                    &[(
                        CLAUDE_PATH,
                        [0xd9 as f32 / 255., 0x77 as f32 / 255., 0x57 as f32 / 255.],
                    )],
                    Fill::NonZero,
                )
            })
            .clone()
        }
        LaneLogo::OpenAi => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            let rgb = if dark {
                [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
            } else {
                [0x17 as f32 / 255., 0x17 as f32 / 255., 0x17 as f32 / 255.]
            };
            slot.get_or_init(|| raster_multi(&[(OPENAI_PATH, rgb)], Fill::EvenOdd))
                .clone()
        }
        LaneLogo::Gemini => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            IMG.get_or_init(|| {
                raster_multi(
                    &[(
                        GEMINI_PATH,
                        [0x42 as f32 / 255., 0x85 as f32 / 255., 0xf4 as f32 / 255.],
                    )],
                    Fill::NonZero,
                )
            })
            .clone()
        }
    }
}

pub(crate) fn tool_image(icon: LaneToolIcon, dark: bool) -> Arc<RenderImage> {
    match icon {
        LaneToolIcon::Google => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            IMG.get_or_init(|| raster_multi(&GOOGLE_PATHS, Fill::NonZero))
                .clone()
        }
        LaneToolIcon::Slack => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            IMG.get_or_init(|| raster_multi(&SLACK_PATHS, Fill::NonZero))
                .clone()
        }
        LaneToolIcon::GitHub => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            let rgb = if dark {
                [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
            } else {
                [0x18 as f32 / 255., 0x17 as f32 / 255., 0x17 as f32 / 255.]
            };
            slot.get_or_init(|| raster_multi(&[(GITHUB_PATH, rgb)], Fill::NonZero))
                .clone()
        }
        LaneToolIcon::Notion => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            let rgb = if dark {
                [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
            } else {
                [0x17 as f32 / 255., 0x17 as f32 / 255., 0x17 as f32 / 255.]
            };
            slot.get_or_init(|| raster_multi(&[(NOTION_PATH, rgb)], Fill::NonZero))
                .clone()
        }
        LaneToolIcon::Stripe => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            IMG.get_or_init(|| {
                raster_multi(
                    &[(STRIPE_PATH, [0x63 as f32 / 255., 0x5b as f32 / 255., 1.0])],
                    Fill::NonZero,
                )
            })
            .clone()
        }
    }
}
