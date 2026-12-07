use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const MAX_WIDTH: Pixels = px(392.);
pub(crate) const HEADER_HEIGHT: Pixels = px(36.);
pub(crate) const ROW_HEIGHT: Pixels = px(32.);
pub(crate) const SUB_HEIGHT: Pixels = px(24.);
pub(crate) const MARKER_WIDTH: Pixels = px(18.);
pub(crate) const MARKER_HEIGHT: Pixels = px(16.);
pub(crate) const TOOL_SIZE: Pixels = px(20.);
pub(crate) const TOOL_ICON_SIZE: Pixels = px(11.);
pub(crate) const AGENT_BADGE_HEIGHT: Pixels = px(22.);
pub(crate) const AGENT_LOGO_SIZE: Pixels = px(12.);
pub(crate) const CHEVRON_SIZE: Pixels = px(12.);
pub(crate) const BRANCH_WIRE_LEFT: Pixels = px(8.);
pub(crate) const BRANCH_WIRE_WIDTH: Pixels = px(28.);
pub(crate) const BRANCH_CURVE_H: Pixels = px(14.);
pub(crate) const SPINE_LEFT: Pixels = px(16.25);
pub(crate) const SPINE_WIDTH: Pixels = px(1.5);
pub(crate) const SPINE_HALF_H: Pixels = px(8.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub divider: Hsla,
    pub hover: Hsla,
    pub accent: Hsla,
    pub wash: Hsla,
    pub orange: Hsla,
    pub badge: Hsla,
    pub badge_wash: Hsla,
    pub red: Hsla,
    pub red_wash: Hsla,
    pub shine: Hsla,
    pub focus: Hsla,
    pub primary_bg: Hsla,
    pub primary_fg: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub btn_shadow: Vec<BoxShadow>,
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
        let divider = if dark { hex(0x2e2e33) } else { hex(0xececec) };
        let card_shadow = if dark {
            vec![
                ring(rgba(255, 255, 255, 0.06)),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.36)),
            ]
        } else {
            vec![
                ring(rgba(0, 0, 0, 0.05)),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
            ]
        };
        let btn_shadow = vec![
            ring(divider),
            css_shadow(1., 2., 0., rgba(0, 0, 0, if dark { 0.35 } else { 0.04 })),
        ];

        Self {
            tray: if dark { hex(0x19191b) } else { hex(0xf0f0f0) },
            card: if dark { hex(0x232326) } else { hex(0xffffff) },
            strong: if dark { hex(0xededed) } else { hex(0x171717) },
            ink: if dark { hex(0xededed) } else { hex(0x171717) },
            text: if dark { hex(0xa1a1a6) } else { hex(0x6b6b6b) },
            muted: if dark { hex(0x7c7c82) } else { hex(0x8a8a8a) },
            faint: if dark { hex(0x5a5a60) } else { hex(0xb8b8b8) },
            line: if dark { hex(0x3a3a3f) } else { hex(0xe4e4e4) },
            divider,
            hover: if dark {
                rgba(255, 255, 255, 0.04)
            } else {
                rgba(0, 0, 0, 0.03)
            },
            accent: if dark { hex(0x4fb0fe) } else { hex(0x0190fe) },
            wash: if dark { hex(0x1d3850) } else { hex(0xe3f3ff) },
            orange: if dark { hex(0xf2a15c) } else { hex(0xf28a2e) },
            badge: if dark { hex(0xffb35c) } else { hex(0xb25e00) },
            badge_wash: if dark {
                rgba(242, 161, 92, 0.14)
            } else {
                rgba(242, 138, 46, 0.12)
            },
            red: if dark { hex(0xff6b5f) } else { hex(0xf04438) },
            red_wash: if dark { hex(0x40261f) } else { hex(0xfdecea) },
            shine: if dark {
                rgba(255, 255, 255, 0.9)
            } else {
                rgba(255, 255, 255, 0.85)
            },
            focus: theme.focus,
            primary_bg: theme.primary,
            primary_fg: theme.on_primary,
            card_shadow,
            btn_shadow,
        }
    }
}
