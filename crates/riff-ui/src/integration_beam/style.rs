//! Theme tokens, layout metrics, timing constants, and rasterized brand SVGs
//! for [`super::IntegrationBeam`].

use std::sync::{Arc, OnceLock};

use gpui_kit::{BoxShadow, Hsla, RenderImage, SharedString, point, px};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Fill, Mask, Origin, Style, Transform};

use crate::paint::{hex, parse_svg_path, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const NARROW_BP: f32 = 460.0;

pub(crate) const WIDE_PAD_Y: f32 = 6.0;
pub(crate) const WIDE_TILE_SIZE: f32 = 60.0;
pub(crate) const WIDE_TILE_RADIUS: f32 = 18.0;
pub(crate) const WIDE_GROUP_GAP: f32 = 26.0;
pub(crate) const WIDE_MIN_SPACER: f32 = 40.0;
pub(crate) const WIDE_HUB_SIZE: f32 = 80.0;
pub(crate) const WIDE_HUB_RADIUS: f32 = 24.0;
pub(crate) const WIDE_LOGO_SIZE: f32 = 28.0;

pub(crate) const NARROW_ROW_GAP: f32 = 78.0;
pub(crate) const NARROW_PAD_BOTTOM: f32 = 4.0;
pub(crate) const NARROW_TILE_MIN: f32 = 36.0;
pub(crate) const NARROW_TILE_MAX: f32 = 56.0;
pub(crate) const NARROW_TILE_RADIUS: f32 = 17.0;
pub(crate) const NARROW_HUB_SIZE: f32 = 76.0;
pub(crate) const NARROW_HUB_RADIUS: f32 = 23.0;

pub(crate) const HUB_MARK_SIZE: f32 = 36.0;
pub(crate) const CHIP_OFFSET_Y: f32 = 12.0;
pub(crate) const CHIP_HEIGHT: f32 = 26.0;
pub(crate) const CHIP_DOT_SIZE: f32 = 6.0;

pub(crate) const BEAM_STROKE_W: f32 = 1.5;
pub(crate) const PULSE_GLOW_W: f32 = 6.0;
pub(crate) const PULSE_CORE_W: f32 = 2.0;
pub(crate) const PULSE_GLOW_ALPHA: f32 = 0.45;
pub(crate) const PULSE_MAX_DASH: f32 = 84.0;
pub(crate) const PULSE_LEN_RATIO: f32 = 0.42;

pub(crate) const TRAVEL_MS: f32 = 1500.0;
pub(crate) const STAGGER_MS: f32 = 280.0;
pub(crate) const REST_MS: f32 = 1500.0;
pub(crate) const INITIAL_DELAY_MS: f32 = 400.0;

pub(crate) const DIM_OPACITY: f32 = 0.35;
pub(crate) const PAUSED_BEAM_OPACITY: f32 = 0.75;
pub(crate) const PAUSED_LOGO_OPACITY: f32 = 0.40;

pub(crate) const TIP_GAP: f32 = 10.0;
pub(crate) const TIP_RADIUS: f32 = 8.0;
pub(crate) const TIP_HEIGHT: f32 = 26.0;

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub line_hi: Hsla,
    pub card: Hsla,
    pub tray: Hsla,
    pub accent: Hsla,
    pub pulse: Hsla,
    pub tip_color: Hsla,
    pub ring: Hsla,
    pub glow: Hsla,
    pub hub: Hsla,
    pub hub_mark: Hsla,
    pub hub_edge: Hsla,
    pub tooltip: Hsla,
    pub tooltip_text: Hsla,
    pub tile_shadow: Vec<BoxShadow>,
    pub tile_hover_shadow: Vec<BoxShadow>,
    pub tile_paused_ring: Hsla,
    pub hub_shadow: Vec<BoxShadow>,
    pub chip_shadow: Vec<BoxShadow>,
    pub tip_shadow: Vec<BoxShadow>,
}

fn ring_shadow(color: Hsla, spread: f32) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(spread),
        inset: false,
    }
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();

        let hub_edge = if dark {
            rgba(255, 255, 255, 0.12)
        } else {
            rgba(0, 0, 0, 0.9)
        };

        let tile_shadow = if dark {
            vec![
                ring_shadow(rgba(255, 255, 255, 0.08), 1.0),
                css_shadow(1.0, 2.0, 0.0, rgba(0, 0, 0, 0.35)),
                css_shadow(6.0, 16.0, -6.0, rgba(0, 0, 0, 0.45)),
            ]
        } else {
            vec![
                ring_shadow(rgba(0, 0, 0, 0.06), 1.0),
                css_shadow(1.0, 2.0, 0.0, rgba(0, 0, 0, 0.04)),
                css_shadow(6.0, 16.0, -6.0, rgba(0, 0, 0, 0.08)),
            ]
        };

        let tile_hover_shadow = if dark {
            vec![
                ring_shadow(rgba(255, 255, 255, 0.14), 1.0),
                css_shadow(2.0, 4.0, 0.0, rgba(0, 0, 0, 0.42)),
                css_shadow(10.0, 22.0, -8.0, rgba(0, 0, 0, 0.55)),
            ]
        } else {
            vec![
                ring_shadow(rgba(0, 0, 0, 0.10), 1.0),
                css_shadow(2.0, 4.0, 0.0, rgba(0, 0, 0, 0.05)),
                css_shadow(10.0, 22.0, -8.0, rgba(0, 0, 0, 0.12)),
            ]
        };

        let tile_paused_ring = if dark {
            rgba(255, 255, 255, 0.06)
        } else {
            rgba(0, 0, 0, 0.06)
        };

        let hub_shadow = vec![
            ring_shadow(hub_edge, 1.0),
            css_shadow(14.0, 28.0, -12.0, rgba(0, 0, 0, 0.38)),
        ];

        let chip_shadow = if dark {
            vec![
                ring_shadow(hex(0x2a2a2e), 1.0),
                css_shadow(1.0, 2.0, 0.0, rgba(0, 0, 0, 0.35)),
            ]
        } else {
            vec![
                ring_shadow(rgba(0, 0, 0, 0.07), 1.0),
                css_shadow(1.0, 2.0, 0.0, rgba(0, 0, 0, 0.04)),
            ]
        };

        let tip_shadow = vec![css_shadow(
            4.0,
            12.0,
            -2.0,
            rgba(0, 0, 0, if dark { 0.45 } else { 0.18 }),
        )];

        if dark {
            Self {
                dark: true,
                ink: hex(0xededed),
                text: hex(0xc8c8cc),
                muted: hex(0x8b8b92),
                faint: hex(0x5c5c63),
                line: hex(0x2e2e33),
                line_hi: hex(0x4b5f9e),
                card: hex(0x19191b),
                tray: hex(0x111113),
                accent: hex(0x6d8bff),
                pulse: hex(0x6d8bff),
                tip_color: hex(0xffffff),
                ring: rgba(109, 139, 255, 0.24),
                glow: rgba(109, 139, 255, 0.3),
                hub: hex(0x26262a),
                hub_mark: hex(0xffffff),
                hub_edge,
                tooltip: hex(0xededed),
                tooltip_text: hex(0x111113),
                tile_shadow,
                tile_hover_shadow,
                tile_paused_ring,
                hub_shadow,
                chip_shadow,
                tip_shadow,
            }
        } else {
            Self {
                dark: false,
                ink: hex(0x171717),
                text: hex(0x404040),
                muted: hex(0x8f8f8f),
                faint: hex(0xb5b5b5),
                line: hex(0xe2e2e2),
                line_hi: hex(0xa9c0ff),
                card: hex(0xffffff),
                tray: hex(0xf0f0f0),
                accent: hex(0x2f6bff),
                pulse: hex(0x2f6bff),
                tip_color: hex(0xb9cdff),
                ring: rgba(47, 107, 255, 0.2),
                glow: rgba(47, 107, 255, 0.26),
                hub: hex(0x171717),
                hub_mark: hex(0xffffff),
                hub_edge,
                tooltip: hex(0x171717),
                tooltip_text: hex(0xffffff),
                tile_shadow,
                tile_hover_shadow,
                tile_paused_ring,
                hub_shadow,
                chip_shadow,
                tip_shadow,
            }
        }
    }
}

/// Brand mark or custom artwork displayed in a tool tile or center hub of
/// [`super::IntegrationBeam`].
#[derive(Clone)]
pub enum BeamLogo {
    Slack,
    Notion,
    Gmail,
    HubSpot,
    Linear,
    GoogleDrive,
    Stripe,
    GitHub,
    Figma,
    Vercel,
    ProductMark,
    Initial(SharedString),
    Image(Arc<RenderImage>),
}

impl std::fmt::Debug for BeamLogo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Slack => write!(f, "BeamLogo::Slack"),
            Self::Notion => write!(f, "BeamLogo::Notion"),
            Self::Gmail => write!(f, "BeamLogo::Gmail"),
            Self::HubSpot => write!(f, "BeamLogo::HubSpot"),
            Self::Linear => write!(f, "BeamLogo::Linear"),
            Self::GoogleDrive => write!(f, "BeamLogo::GoogleDrive"),
            Self::Stripe => write!(f, "BeamLogo::Stripe"),
            Self::GitHub => write!(f, "BeamLogo::GitHub"),
            Self::Figma => write!(f, "BeamLogo::Figma"),
            Self::Vercel => write!(f, "BeamLogo::Vercel"),
            Self::ProductMark => write!(f, "BeamLogo::ProductMark"),
            Self::Initial(s) => write!(f, "BeamLogo::Initial({s:?})"),
            Self::Image(_) => write!(f, "BeamLogo::Image(..)"),
        }
    }
}

impl PartialEq for BeamLogo {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Slack, Self::Slack)
            | (Self::Notion, Self::Notion)
            | (Self::Gmail, Self::Gmail)
            | (Self::HubSpot, Self::HubSpot)
            | (Self::Linear, Self::Linear)
            | (Self::GoogleDrive, Self::GoogleDrive)
            | (Self::Stripe, Self::Stripe)
            | (Self::GitHub, Self::GitHub)
            | (Self::Figma, Self::Figma)
            | (Self::Vercel, Self::Vercel)
            | (Self::ProductMark, Self::ProductMark) => true,
            (Self::Initial(a), Self::Initial(b)) => a == b,
            (Self::Image(a), Self::Image(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/* ---------- Exact brand vector paths & swash::zeno rasterizers ---------- */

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

const NOTION_PATH: &str = "M4.459 4.208c.746.606 1.026.56 2.428.466l13.215-.793c.28 0 .047-.28-.046-.326L17.86 1.968c-.42-.326-.981-.7-2.055-.607L3.01 2.295c-.466.046-.56.28-.374.466zm.793 3.08v13.904c0 .747.373 1.027 1.214.98l14.523-.84c.841-.046.935-.56.935-1.167V6.354c0-.606-.233-.933-.748-.887l-15.177.887c-.56.047-.747.327-.747.933zm14.337.745c.093.42 0 .84-.42.888l-.7.14v10.264c-.608.327-1.168.514-1.635.514-.748 0-.935-.234-1.495-.933l-4.577-7.186v6.952L12.21 19s0 .84-1.168.84l-3.222.186c-.093-.186 0-.653.327-.746l.84-.233V9.854L7.822 9.76c-.094-.42.14-1.026.793-1.073l3.456-.233 4.764 7.279v-6.44l-1.215-.139c-.093-.514.28-.887.747-.933zM1.936 1.035l13.31-.98c1.634-.14 2.055-.047 3.082.7l4.249 2.986c.7.513.934.653.934 1.213v16.378c0 1.026-.373 1.634-1.68 1.726l-15.458.934c-.98.047-1.448-.093-1.962-.747l-3.129-4.06c-.56-.747-.793-1.306-.793-1.96V2.667c0-.839.374-1.54 1.447-1.632z";

const GMAIL_PATHS: [(&str, [f32; 3]); 5] = [
    (
        "M1.636 21h3.819v-9.273L0 7.636v11.728C0 20.268.732 21 1.636 21z",
        [0x42 as f32 / 255., 0x85 as f32 / 255., 0xf4 as f32 / 255.],
    ),
    (
        "M18.545 21h3.819C23.268 21 24 20.268 24 19.364V7.636l-5.455 4.091V21z",
        [0x34 as f32 / 255., 0xa8 as f32 / 255., 0x53 as f32 / 255.],
    ),
    (
        "M18.545 4.636v7.091L24 7.636V5.455c0-2.023-2.309-3.177-3.927-1.964l-1.528 1.145z",
        [0xfb as f32 / 255., 0xbc as f32 / 255., 0x04 as f32 / 255.],
    ),
    (
        "M5.455 11.727V4.636L12 9.545l6.545-4.909v7.091L12 16.636l-6.545-4.909z",
        [0xea as f32 / 255., 0x43 as f32 / 255., 0x35 as f32 / 255.],
    ),
    (
        "M0 5.455v2.181l5.455 4.091V4.636L3.927 3.491C2.309 2.278 0 3.432 0 5.455z",
        [0xc5 as f32 / 255., 0x22 as f32 / 255., 0x1f as f32 / 255.],
    ),
];

const HUBSPOT_PATH: &str = "M18.164 7.93V5.084a2.198 2.198 0 001.267-1.978v-.067A2.2 2.2 0 0017.238.845h-.067a2.2 2.2 0 00-2.193 2.193v.067a2.196 2.196 0 001.252 1.973l.013.006v2.852a6.22 6.22 0 00-2.969 1.31l.012-.01-7.828-6.095A2.497 2.497 0 104.3 4.656l-.012.006 7.697 5.991a6.176 6.176 0 00-1.038 3.446c0 1.343.425 2.588 1.147 3.607l-.013-.02-2.342 2.343a1.968 1.968 0 00-.58-.095h-.002a2.033 2.033 0 102.033 2.033 1.978 1.978 0 00-.1-.595l.005.014 2.317-2.317a6.247 6.247 0 104.782-11.134l-.036-.005zm-.964 9.378a3.206 3.206 0 113.215-3.207v.002a3.206 3.206 0 01-3.207 3.207z";

const LINEAR_PATH: &str = "M2.886 4.18A11.982 11.982 0 0 1 11.99 0C18.624 0 24 5.376 24 12.009c0 3.64-1.62 6.903-4.18 9.105L2.887 4.18ZM1.817 5.626l16.556 16.556c-.524.33-1.075.62-1.65.866L.951 7.277c.247-.575.537-1.126.866-1.65ZM.322 9.163l14.515 14.515c-.71.172-1.443.282-2.195.322L0 11.358a12 12 0 0 1 .322-2.195Zm-.17 4.862 9.823 9.824a12.02 12.02 0 0 1-9.824-9.824Z";

const GOOGLE_DRIVE_PATHS: [(&str, [f32; 3]); 6] = [
    (
        "M6.6 66.85l3.85 6.65c.8 1.4 1.95 2.5 3.3 3.3l13.75-23.8H0c0 1.55.4 3.1 1.2 4.5z",
        [0.0, 0x66 as f32 / 255., 0xda as f32 / 255.],
    ),
    (
        "M43.65 25L29.9 1.2c-1.35.8-2.5 1.9-3.3 3.3L1.2 48.5a9.06 9.06 0 0 0-1.2 4.5h27.5z",
        [0.0, 0xac as f32 / 255., 0x47 as f32 / 255.],
    ),
    (
        "M73.55 76.8c1.35-.8 2.5-1.9 3.3-3.3l1.6-2.75 7.65-13.25c.8-1.4 1.2-2.95 1.2-4.5H59.8l5.85 11.5z",
        [0xea as f32 / 255., 0x43 as f32 / 255., 0x35 as f32 / 255.],
    ),
    (
        "M43.65 25L57.4 1.2C56.05.4 54.5 0 52.9 0H34.4c-1.6 0-3.15.45-4.5 1.2z",
        [0.0, 0x83 as f32 / 255., 0x2d as f32 / 255.],
    ),
    (
        "M59.8 53H27.5L13.75 76.8c1.35.8 2.9 1.2 4.5 1.2h50.8c1.6 0 3.15-.45 4.5-1.2z",
        [0x26 as f32 / 255., 0x84 as f32 / 255., 0xfc as f32 / 255.],
    ),
    (
        "M73.4 26.5l-12.7-22c-.8-1.4-1.95-2.5-3.3-3.3L43.65 25l16.15 28h27.45c0-1.55-.4-3.1-1.2-4.5z",
        [1.0, 0xba as f32 / 255., 0.0],
    ),
];

const STRIPE_PATH: &str = "M13.976 9.15c-2.172-.806-3.356-1.426-3.356-2.409 0-.831.683-1.305 1.901-1.305 2.227 0 4.515.858 6.09 1.631l.89-5.494C18.252.975 15.697 0 12.165 0 9.667 0 7.589.654 6.104 1.872 4.56 3.147 3.757 4.992 3.757 7.218c0 4.039 2.467 5.76 6.476 7.219 2.585.92 3.445 1.574 3.445 2.583 0 .98-.84 1.545-2.354 1.545-1.875 0-4.965-.921-6.99-2.109l-.9 5.555C5.175 22.99 8.385 24 11.714 24c2.641 0 4.843-.624 6.328-1.813 1.664-1.305 2.525-3.236 2.525-5.732 0-4.128-2.524-5.851-6.594-7.305h.003z";

const GITHUB_PATH: &str = "M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12";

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

const VERCEL_PATH: &str = "M12 1.608L24 22.392H0Z";

#[inline]
fn maybe_gray(rgb: [f32; 3], grayscale: bool) -> [f32; 3] {
    if !grayscale {
        return rgb;
    }
    let y = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2];
    [y, y, y]
}

#[inline]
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
    let img = RgbaImage::from_raw(size_px, size_px, bgra).expect("valid beam icon buffer");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

fn raster_fill(
    paths: &[(&str, [f32; 3])],
    view_w: f32,
    view_h: f32,
    size_px: u32,
    grayscale: bool,
) -> Arc<RenderImage> {
    let s = size_px as f32;
    let scale = (s / view_w).min(s / view_h);
    let dx = (s - view_w * scale) * 0.5;
    let dy = (s - view_h * scale) * 0.5;
    let xform = Transform::scale(scale, scale).then(&Transform::translation(dx, dy));
    let n = (size_px * size_px) as usize;
    let mut pm = vec![[0.0f32; 4]; n];
    let mut mask = vec![0u8; n];
    for &(d, rgb) in paths {
        mask.fill(0);
        let cmds = parse_svg_path(d);
        Mask::new(cmds.as_slice())
            .size(size_px, size_px)
            .origin(Origin::TopLeft)
            .transform(Some(xform))
            .style(Style::Fill(Fill::NonZero))
            .render_into(&mut mask, None);
        let col = maybe_gray(rgb, grayscale);
        for (i, &cov) in mask.iter().enumerate() {
            if cov > 0 {
                over_pm(&mut pm[i], col, f32::from(cov) / 255.0);
            }
        }
    }
    pm_to_image(&pm, size_px)
}

fn rotated_petal_path(deg: f32) -> String {
    let rad = deg.to_radians();
    let (s, c) = rad.sin_cos();
    let rot = |x: f32, y: f32| -> (f32, f32) {
        let dx = x - 24.0;
        let dy = y - 24.0;
        (24.0 + dx * c - dy * s, 24.0 + dx * s + dy * c)
    };
    let (p0x, p0y) = rot(24.0, 24.0);
    let (c1x, c1y) = rot(17.6, 19.6);
    let (c2x, c2y) = rot(16.4, 9.4);
    let (p1x, p1y) = rot(24.0, 3.5);
    let (c3x, c3y) = rot(31.6, 9.4);
    let (c4x, c4y) = rot(30.4, 19.6);
    format!(
        "M{p0x:.3} {p0y:.3}C{c1x:.3} {c1y:.3} {c2x:.3} {c2y:.3} {p1x:.3} {p1y:.3}\
         C{c3x:.3} {c3y:.3} {c4x:.3} {c4y:.3} {p0x:.3} {p0y:.3}Z"
    )
}

fn rasterize_petals_union(angles: &[f32], size_px: u32) -> Vec<u8> {
    let n = (size_px as usize) * (size_px as usize);
    let s = size_px as f32 / 48.0;
    let mut acc = vec![0u8; n];
    let mut tmp = vec![0u8; n];
    for &deg in angles {
        let d = rotated_petal_path(deg);
        let cmds = parse_svg_path(&d);
        tmp.fill(0);
        Mask::new(cmds.as_slice())
            .size(size_px, size_px)
            .origin(Origin::TopLeft)
            .transform(Some(Transform::scale(s, s)))
            .style(Style::Fill(Fill::NonZero))
            .render_into(&mut tmp, None);
        for (a, &b) in acc.iter_mut().zip(tmp.iter()) {
            if b > 0 {
                let af = u32::from(*a);
                let bf = u32::from(b);
                *a = (af + bf - (af * bf) / 255).min(255) as u8;
            }
        }
    }
    acc
}

/// 8-petal `ProductMark`: 4 diagonal petals at 0.36 opacity behind 4 cardinal
/// petals at 1.0 opacity in `--ui-ibm-hub-mark` (`#ffffff`).
pub(crate) fn product_mark_image() -> Arc<RenderImage> {
    static MARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
    MARK.get_or_init(|| {
        let sz = 80u32;
        let n = (sz as usize) * (sz as usize);
        let mut pm = vec![[0.0f32; 4]; n];
        let white = [1.0, 1.0, 1.0];

        let diag = rasterize_petals_union(&[45.0, 135.0, 225.0, 315.0], sz);
        for (dst, &a) in pm.iter_mut().zip(diag.iter()) {
            if a > 0 {
                over_pm(dst, white, (f32::from(a) / 255.0) * 0.36);
            }
        }

        let card = rasterize_petals_union(&[0.0, 90.0, 180.0, 270.0], sz);
        for (dst, &a) in pm.iter_mut().zip(card.iter()) {
            if a > 0 {
                over_pm(dst, white, f32::from(a) / 255.0);
            }
        }

        pm_to_image(&pm, sz)
    })
    .clone()
}

/// Returns the cached rasterized [`RenderImage`] for a built-in [`BeamLogo`].
pub(crate) fn beam_logo_image(
    logo: &BeamLogo,
    dark: bool,
    grayscale: bool,
) -> Option<Arc<RenderImage>> {
    const LOGO_PX: u32 = 64;
    let ink_rgb = if dark {
        [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
    } else {
        [0x17 as f32 / 255., 0x17 as f32 / 255., 0x17 as f32 / 255.]
    };

    match logo {
        BeamLogo::Slack => {
            static COL: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static GRAY: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if grayscale { &GRAY } else { &COL };
            Some(
                slot.get_or_init(|| raster_fill(&SLACK_PATHS, 24.0, 24.0, LOGO_PX, grayscale))
                    .clone(),
            )
        }
        BeamLogo::Notion => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            Some(
                slot.get_or_init(|| {
                    raster_fill(&[(NOTION_PATH, ink_rgb)], 24.0, 24.0, LOGO_PX, false)
                })
                .clone(),
            )
        }
        BeamLogo::Gmail => {
            static COL: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static GRAY: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if grayscale { &GRAY } else { &COL };
            Some(
                slot.get_or_init(|| raster_fill(&GMAIL_PATHS, 24.0, 24.0, LOGO_PX, grayscale))
                    .clone(),
            )
        }
        BeamLogo::HubSpot => {
            static COL: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static GRAY: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if grayscale { &GRAY } else { &COL };
            Some(
                slot.get_or_init(|| {
                    raster_fill(
                        &[(HUBSPOT_PATH, [1.0, 0x7a as f32 / 255., 0x59 as f32 / 255.])],
                        24.0,
                        24.0,
                        LOGO_PX,
                        grayscale,
                    )
                })
                .clone(),
            )
        }
        BeamLogo::Linear => {
            static COL: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static GRAY: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if grayscale { &GRAY } else { &COL };
            Some(
                slot.get_or_init(|| {
                    raster_fill(
                        &[(
                            LINEAR_PATH,
                            [0x5e as f32 / 255., 0x6a as f32 / 255., 0xd2 as f32 / 255.],
                        )],
                        24.0,
                        24.0,
                        LOGO_PX,
                        grayscale,
                    )
                })
                .clone(),
            )
        }
        BeamLogo::GoogleDrive => {
            static COL: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static GRAY: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if grayscale { &GRAY } else { &COL };
            Some(
                slot.get_or_init(|| {
                    raster_fill(&GOOGLE_DRIVE_PATHS, 87.3, 78.0, LOGO_PX, grayscale)
                })
                .clone(),
            )
        }
        BeamLogo::Stripe => {
            static COL: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static GRAY: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if grayscale { &GRAY } else { &COL };
            Some(
                slot.get_or_init(|| {
                    raster_fill(
                        &[(STRIPE_PATH, [0x63 as f32 / 255., 0x5b as f32 / 255., 1.0])],
                        24.0,
                        24.0,
                        LOGO_PX,
                        grayscale,
                    )
                })
                .clone(),
            )
        }
        BeamLogo::GitHub => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            Some(
                slot.get_or_init(|| {
                    raster_fill(&[(GITHUB_PATH, ink_rgb)], 24.0, 24.0, LOGO_PX, false)
                })
                .clone(),
            )
        }
        BeamLogo::Figma => {
            static COL: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static GRAY: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if grayscale { &GRAY } else { &COL };
            Some(
                slot.get_or_init(|| raster_fill(&FIGMA_PATHS, 38.0, 57.0, LOGO_PX, grayscale))
                    .clone(),
            )
        }
        BeamLogo::Vercel => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            Some(
                slot.get_or_init(|| {
                    raster_fill(&[(VERCEL_PATH, ink_rgb)], 24.0, 24.0, LOGO_PX, false)
                })
                .clone(),
            )
        }
        BeamLogo::ProductMark => Some(product_mark_image()),
        BeamLogo::Initial(_) => None,
        BeamLogo::Image(im) => Some(im.clone()),
    }
}
