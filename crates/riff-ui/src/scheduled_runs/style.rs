use std::sync::{Arc, OnceLock};

use gpui_kit::{BoxShadow, Hsla, Pixels, RenderImage, point, px};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Cap, Fill, Join, Mask, Origin, Stroke, Style, Transform};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const NARROW_BP: Pixels = px(640.);
pub(crate) const STACK_WIDTH: Pixels = px(220.);
pub(crate) const STACK_MIN_HEIGHT: Pixels = px(240.);
pub(crate) const TILE_HEIGHT: Pixels = px(64.);
pub(crate) const CELL_HEIGHT: Pixels = px(156.);
pub(crate) const TIME_COL_WIDTH: Pixels = px(34.);
pub(crate) const DAY_MIN_WIDTH: Pixels = px(128.);
pub(crate) const POPOVER_WIDTH: Pixels = px(264.);

/// Visual mark for a task or agent in [`super::ScheduledRuns`].
#[derive(Clone)]
pub enum ScheduleLogo {
    Claude,
    OpenAi,
    Gemini,
    Grok,
    Slack,
    GitHub,
    Notion,
    Stripe,
    Initial(gpui_kit::SharedString),
    Image(Arc<RenderImage>),
}

impl std::fmt::Debug for ScheduleLogo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Claude => write!(f, "ScheduleLogo::Claude"),
            Self::OpenAi => write!(f, "ScheduleLogo::OpenAi"),
            Self::Gemini => write!(f, "ScheduleLogo::Gemini"),
            Self::Grok => write!(f, "ScheduleLogo::Grok"),
            Self::Slack => write!(f, "ScheduleLogo::Slack"),
            Self::GitHub => write!(f, "ScheduleLogo::GitHub"),
            Self::Notion => write!(f, "ScheduleLogo::Notion"),
            Self::Stripe => write!(f, "ScheduleLogo::Stripe"),
            Self::Initial(s) => write!(f, "ScheduleLogo::Initial({s:?})"),
            Self::Image(_) => write!(f, "ScheduleLogo::Image(..)"),
        }
    }
}

impl PartialEq for ScheduleLogo {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Claude, Self::Claude)
            | (Self::OpenAi, Self::OpenAi)
            | (Self::Gemini, Self::Gemini)
            | (Self::Grok, Self::Grok)
            | (Self::Slack, Self::Slack)
            | (Self::GitHub, Self::GitHub)
            | (Self::Notion, Self::Notion)
            | (Self::Stripe, Self::Stripe) => true,
            (Self::Initial(a), Self::Initial(b)) => a == b,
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
    pub lane: Hsla,
    pub well: Hsla,
    pub accent: Hsla,
    pub accent_bg: Hsla,
    pub meter: Hsla,
    pub track: Hsla,
    pub now: Hsla,
    pub track_2: Hsla,
    pub amber: Hsla,
    pub count_bg: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub tile_shadow: Vec<BoxShadow>,
    pub pill_shadow: Vec<BoxShadow>,
    pub seg_shadow: Vec<BoxShadow>,
    pub popover_shadow: Vec<BoxShadow>,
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

        let tile_shadow = if dark {
            vec![
                ring(rgba(255, 255, 255, 0.08), 0.5),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.35)),
            ]
        } else {
            vec![
                ring(rgba(0, 0, 0, 0.06), 0.5),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
                css_shadow(1., 1., -1., rgba(0, 0, 0, 0.06)),
            ]
        };

        let pill_shadow = if dark {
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

        let seg_shadow = if dark {
            vec![
                ring(rgba(255, 255, 255, 0.08), 0.5),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.35)),
            ]
        } else {
            vec![
                ring(rgba(0, 0, 0, 0.05), 0.5),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.07)),
            ]
        };

        let popover_shadow = vec![
            ring(
                if dark {
                    rgba(255, 255, 255, 0.1)
                } else {
                    rgba(0, 0, 0, 0.08)
                },
                1.,
            ),
            css_shadow(12., 32., -8., rgba(0, 0, 0, if dark { 0.6 } else { 0.16 })),
        ];

        if dark {
            Self {
                dark,
                tray: hex(0x141416),
                card: hex(0x1c1c1f),
                strong: hex(0xffffff),
                ink: rgba(255, 255, 255, 0.9),
                text: rgba(255, 255, 255, 0.62),
                muted: rgba(255, 255, 255, 0.45),
                faint: rgba(255, 255, 255, 0.28),
                line: rgba(255, 255, 255, 0.08),
                lane: hex(0x161618),
                well: rgba(255, 255, 255, 0.03),
                accent: hex(0x4fb0fe),
                accent_bg: rgba(79, 176, 254, 0.14),
                meter: hex(0x55555c),
                track: rgba(255, 255, 255, 0.06),
                now: hex(0xff6b5f),
                track_2: rgba(255, 255, 255, 0.07),
                amber: hex(0xe6c24d),
                count_bg: rgba(255, 255, 255, 0.08),
                card_shadow,
                tile_shadow,
                pill_shadow,
                seg_shadow,
                popover_shadow,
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
                faint: hex(0xb5b5b5),
                line: hex(0xececec),
                lane: hex(0xf4f4f4),
                well: hex(0xfafafa),
                accent: hex(0x4fb0fe),
                accent_bg: hex(0xedf7ff),
                meter: hex(0xc2c2c2),
                track: hex(0xededed),
                now: hex(0xf04438),
                track_2: rgba(0, 0, 0, 0.06),
                amber: hex(0xb25e00),
                count_bg: rgba(166, 81, 240, 0.06),
                card_shadow,
                tile_shadow,
                pill_shadow,
                seg_shadow,
                popover_shadow,
            }
        }
    }
}

/* ---------- Brand logo rasterization via swash::zeno ---------- */

const CLAUDE_RAYS_PATH: &str = "M600 600L1083 515M600 600L1018 752M600 600L912 972M600 600L679 1048M600 600L431 1065M600 600L263 883M600 600L117 685M600 600L177 446M600 600L288 228M600 600L523 162M600 600L769 135M600 600L945 311";

const OPENAI_KNOT_PATH: &str = "M13.47 14.55L16.29 9.68A4.96 4.96 0 0 0 7.76 4.65M10.53 14.55L16.16 14.55A4.96 4.96 0 0 0 16.24 4.65M9.06 12.00L11.87 16.88A4.96 4.96 0 0 0 20.49 12.00M10.53 9.45L7.71 14.33A4.96 4.96 0 0 0 16.24 19.35M13.47 9.45L7.84 9.45A4.96 4.96 0 0 0 7.76 19.35M14.94 12.00L12.13 7.13A4.96 4.96 0 0 0 3.51 12.00";

const GEMINI_STAR_PATH: &str = "M12 1C12 7.075 16.925 12 23 12C16.925 12 12 16.925 12 23C12 16.925 7.075 12 1 12C7.075 12 12 7.075 12 1Z";

const GROK_ARC_PATH: &str = "M16.8 12A4.8 4.8 0 1 1 12 7.2M8.6 16.2L16.2 7.8";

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
    let img = RgbaImage::from_raw(size_px, size_px, bgra).expect("valid schedule logo buffer");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

fn raster_fill_paths(paths: &[(&str, [f32; 3])], view_w: f32, view_h: f32) -> Arc<RenderImage> {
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
        for (i, &cov) in mask.iter().enumerate() {
            if cov > 0 {
                over_pm(&mut pm[i], rgb, cov as f32 / 255.0);
            }
        }
    }
    pm_to_image(&pm, size_px)
}

fn raster_stroke_path(d: &str, view: f32, stroke_w: f32, rgb: [f32; 3]) -> Arc<RenderImage> {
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
    let mut pm = vec![[0.0f32; 4]; (size_px * size_px) as usize];
    for (i, &cov) in mask.iter().enumerate() {
        if cov > 0 {
            over_pm(&mut pm[i], rgb, cov as f32 / 255.0);
        }
    }
    pm_to_image(&pm, size_px)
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

pub(crate) fn logo_image(logo: &ScheduleLogo, dark: bool) -> Option<Arc<RenderImage>> {
    match logo {
        ScheduleLogo::Claude => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(
                IMG.get_or_init(|| {
                    raster_stroke_path(
                        CLAUDE_RAYS_PATH,
                        1200.0,
                        82.0,
                        [0xd9 as f32 / 255., 0x77 as f32 / 255., 0x57 as f32 / 255.],
                    )
                })
                .clone(),
            )
        }
        ScheduleLogo::OpenAi => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            let rgb = if dark {
                [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
            } else {
                [0x17 as f32 / 255., 0x17 as f32 / 255., 0x17 as f32 / 255.]
            };
            Some(
                slot.get_or_init(|| raster_stroke_path(OPENAI_KNOT_PATH, 24.0, 1.75, rgb))
                    .clone(),
            )
        }
        ScheduleLogo::Gemini => Some(raster_gemini()),
        ScheduleLogo::Grok => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            let rgb = if dark {
                [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
            } else {
                [0x18 as f32 / 255., 0x18 as f32 / 255., 0x1b as f32 / 255.]
            };
            Some(
                slot.get_or_init(|| raster_stroke_path(GROK_ARC_PATH, 24.0, 2.0, rgb))
                    .clone(),
            )
        }
        ScheduleLogo::Slack => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(
                IMG.get_or_init(|| raster_fill_paths(&SLACK_PATHS, 24.0, 24.0))
                    .clone(),
            )
        }
        ScheduleLogo::GitHub => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            let rgb = if dark {
                [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
            } else {
                [0x18 as f32 / 255., 0x17 as f32 / 255., 0x17 as f32 / 255.]
            };
            Some(
                slot.get_or_init(|| raster_fill_paths(&[(GITHUB_PATH, rgb)], 24.0, 24.0))
                    .clone(),
            )
        }
        ScheduleLogo::Notion => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            let rgb = if dark {
                [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
            } else {
                [0x17 as f32 / 255., 0x17 as f32 / 255., 0x17 as f32 / 255.]
            };
            Some(
                slot.get_or_init(|| raster_fill_paths(&[(NOTION_PATH, rgb)], 24.0, 24.0))
                    .clone(),
            )
        }
        ScheduleLogo::Stripe => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(
                IMG.get_or_init(|| {
                    raster_fill_paths(
                        &[(STRIPE_PATH, [0x63 as f32 / 255., 0x5b as f32 / 255., 1.0])],
                        24.0,
                        24.0,
                    )
                })
                .clone(),
            )
        }
        ScheduleLogo::Initial(_) => None,
        ScheduleLogo::Image(img) => Some(img.clone()),
    }
}
