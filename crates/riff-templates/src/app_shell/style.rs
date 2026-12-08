//! Visual tokens and geometry constants for [`super::AppShell`] (`.ui-as`).

use gpui_kit::{BoxShadow, Hsla, Pixels, Rgba, hsla, point, px};
use riff_ui::theme::RiffTheme;

pub const DEFAULT_SIDEBAR_WIDTH: f32 = 272.;
pub const MIN_SIDEBAR_WIDTH: f32 = 220.;
pub const MAX_SIDEBAR_WIDTH: f32 = 380.;
pub const COLLAPSED_SIDEBAR_WIDTH: f32 = 48.;
pub const RAIL_WIDTH: f32 = 52.;

pub const DEFAULT_PANEL_WIDTH: f32 = 360.;
pub const MIN_PANEL_WIDTH: f32 = 280.;
pub const MAX_PANEL_WIDTH: f32 = 560.;

pub const FRAME_GAP: f32 = 8.;
pub const HEAD_HEIGHT: f32 = 48.;
pub const PANEL_RADIUS: f32 = 12.;

#[derive(Clone, Debug)]
pub struct ShellLook {
    pub is_dark: bool,
    pub page: Hsla,
    pub frame: Hsla,
    pub panel: Hsla,
    pub card: Hsla,
    pub tray: Hsla,
    pub ws_tray: Hsla,
    pub side_tint: Hsla,
    pub subtle: Hsla,
    pub line: Hsla,
    pub line_soft: Hsla,
    pub line_strong: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub placeholder: Hsla,
    pub chip: Hsla,
    pub chip_hover: Hsla,
    pub hover: Hsla,
    pub select: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub button: Hsla,
    pub on_ink: Hsla,
    pub logo_bg: Hsla,
    pub danger: Hsla,
    pub danger_solid_hover: Hsla,
    pub success: Hsla,
    pub success_soft: Hsla,
    pub warning: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub popover_shadow: Vec<BoxShadow>,
    pub radius_sm: Pixels,
    pub radius: Pixels,
    pub radius_lg: Pixels,
}

fn hex(rgb: u32) -> Hsla {
    Rgba {
        r: ((rgb >> 16) & 0xff) as f32 / 255.,
        g: ((rgb >> 8) & 0xff) as f32 / 255.,
        b: (rgb & 0xff) as f32 / 255.,
        a: 1.,
    }
    .into()
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Hsla {
    Rgba {
        r: r as f32 / 255.,
        g: g as f32 / 255.,
        b: b as f32 / 255.,
        a,
    }
    .into()
}

pub fn ring_shadow(color: Hsla, width: f32) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(width),
        inset: false,
    }
}

pub fn drop_shadow(y: f32, blur: f32, spread: f32, color: Hsla) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    }
}

impl ShellLook {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let is_dark = theme.mode.is_dark();
        if is_dark {
            Self {
                is_dark: true,
                page: hex(0x0e0e10),
                frame: rgba(255, 255, 255, 0.035),
                panel: hex(0x141416),
                card: hex(0x1b1b1e),
                tray: hex(0x1d1d20),
                ws_tray: hex(0x121214),
                side_tint: hex(0x111113),
                subtle: rgba(255, 255, 255, 0.04),
                line: rgba(255, 255, 255, 0.08),
                line_soft: rgba(255, 255, 255, 0.05),
                line_strong: rgba(255, 255, 255, 0.14),
                strong: hex(0xffffff),
                ink: rgba(255, 255, 255, 0.90),
                text: rgba(255, 255, 255, 0.62),
                muted: rgba(255, 255, 255, 0.45),
                faint: rgba(255, 255, 255, 0.28),
                placeholder: rgba(255, 255, 255, 0.28),
                chip: rgba(255, 255, 255, 0.06),
                chip_hover: rgba(255, 255, 255, 0.10),
                hover: rgba(255, 255, 255, 0.05),
                select: rgba(255, 255, 255, 0.08),
                accent: hex(0x4fb0fe),
                accent_soft: rgba(79, 176, 254, 0.16),
                button: hex(0xf4f4f5),
                on_ink: hex(0x111113),
                logo_bg: hex(0x2a2a2e),
                danger: hex(0xff6b5f),
                danger_solid_hover: hex(0xe0483a),
                success: hex(0x5fc88a),
                success_soft: rgba(95, 200, 138, 0.14),
                warning: hex(0xffb35c),
                card_shadow: vec![
                    ring_shadow(rgba(255, 255, 255, 0.08), 0.5),
                    drop_shadow(1., 2., 0., hsla(0., 0., 0., 0.35)),
                ],
                popover_shadow: theme.shadow_popover.clone(),
                radius_sm: theme.radius_sm,
                radius: theme.radius,
                radius_lg: theme.radius_lg,
            }
        } else {
            Self {
                is_dark: false,
                page: hex(0xf8f8f8),
                frame: rgba(0, 0, 0, 0.025),
                panel: hex(0xffffff),
                card: hex(0xffffff),
                tray: hex(0xf4f4f4),
                ws_tray: hex(0xfcfcfc),
                side_tint: hex(0xfcfcfc),
                subtle: hex(0xfafafa),
                line: rgba(0, 0, 0, 0.06),
                line_soft: rgba(0, 0, 0, 0.04),
                line_strong: rgba(0, 0, 0, 0.10),
                strong: hex(0x000000),
                ink: rgba(0, 0, 0, 0.88),
                text: rgba(0, 0, 0, 0.61),
                muted: rgba(0, 0, 0, 0.45),
                faint: rgba(0, 0, 0, 0.27),
                placeholder: rgba(0, 0, 0, 0.27),
                chip: rgba(0, 0, 0, 0.04),
                chip_hover: rgba(0, 0, 0, 0.06),
                hover: rgba(0, 0, 0, 0.03),
                select: rgba(0, 0, 0, 0.055),
                accent: hex(0x0070d6),
                accent_soft: rgba(0, 96, 226, 0.08),
                button: rgba(0, 0, 0, 0.88),
                on_ink: hex(0xffffff),
                logo_bg: hex(0xffffff),
                danger: hex(0xf04438),
                danger_solid_hover: hex(0xc4320a),
                success: hex(0x1e8a4f),
                success_soft: rgba(95, 200, 138, 0.12),
                warning: hex(0xb25e00),
                card_shadow: vec![
                    ring_shadow(rgba(0, 0, 0, 0.06), 0.5),
                    drop_shadow(1., 1., -1., hsla(0., 0., 0., 0.10)),
                    drop_shadow(1., 2., 0., hsla(0., 0., 0., 0.05)),
                ],
                popover_shadow: theme.shadow_popover.clone(),
                radius_sm: theme.radius_sm,
                radius: theme.radius,
                radius_lg: theme.radius_lg,
            }
        }
    }
}
