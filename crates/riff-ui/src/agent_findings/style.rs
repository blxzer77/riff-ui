//! Visual tokens and geometry for [`crate::agent_findings`], matching
//! `riff-uiux`'s `agent-findings.tsx` CSS.

use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const MAX_WIDTH: Pixels = px(640.);
pub(crate) const NARROW_BP: Pixels = px(480.);
pub(crate) const SHEEN_PERIOD_MS: f32 = 1500.0;
pub(crate) const BREATHE_PERIOD_MS: f32 = 1100.0;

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
    pub fill: Hsla,
    pub hover: Hsla,
    pub select: Hsla,
    pub spark: Hsla,
    pub run_bg: Hsla,
    pub run_edge: Hsla,
    pub done_bg: Hsla,
    pub done_edge: Hsla,
    pub fail_bg: Hsla,
    pub fail_edge: Hsla,
    pub crit: Hsla,
    pub warn: Hsla,
    pub note: Hsla,
    pub sheen: Hsla,
    pub card_shadow: Vec<BoxShadow>,
}

fn ring_shadow(color: Hsla) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(1.),
        inset: false,
    }
}

impl Look {
    pub(crate) fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        if dark {
            Self {
                dark: true,
                tray: hex(0x111113),
                card: hex(0x19191b),
                strong: hex(0xffffff),
                ink: rgba(255, 255, 255, 0.9),
                text: rgba(255, 255, 255, 0.62),
                muted: rgba(255, 255, 255, 0.45),
                faint: rgba(255, 255, 255, 0.28),
                fill: rgba(255, 255, 255, 0.08),
                hover: rgba(255, 255, 255, 0.04),
                select: rgba(255, 255, 255, 0.06),
                spark: hex(0x4fb0fe),
                run_bg: rgba(0, 119, 255, 58.0 / 255.0),
                run_edge: rgba(79, 176, 254, 0.60),
                done_bg: rgba(255, 255, 255, 0.10),
                done_edge: rgba(255, 255, 255, 0.16),
                fail_bg: rgba(255, 53, 35, 43.0 / 255.0),
                fail_edge: rgba(255, 107, 95, 0.45),
                crit: hex(0xff8a7a),
                warn: hex(0xffb35c),
                note: hex(0x4fb0fe),
                sheen: rgba(255, 255, 255, 0.28),
                card_shadow: vec![
                    ring_shadow(hex(0x2a2a2e)),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.3)),
                ],
            }
        } else {
            Self {
                dark: false,
                tray: hex(0xf0f0f0),
                card: hex(0xffffff),
                strong: hex(0x171717),
                ink: hex(0x171717),
                text: hex(0x6b6b6b),
                muted: hex(0x8a8a8a),
                faint: hex(0xb8b8b8),
                fill: hex(0xececec),
                hover: hex(0xf6f6f6),
                select: hex(0xf2f2f3),
                spark: rgba(0, 96, 226, 0.765),
                run_bg: rgba(1, 144, 254, 0.12),
                run_edge: rgba(1, 144, 254, 0.55),
                done_bg: hex(0xe4e4e6),
                done_edge: hex(0xd6d6d9),
                fail_bg: hex(0xfdecea),
                fail_edge: rgba(240, 68, 56, 0.45),
                crit: hex(0xc4320a),
                warn: hex(0xb25e00),
                note: hex(0x4fb0fe),
                sheen: rgba(255, 255, 255, 0.85),
                card_shadow: vec![
                    ring_shadow(hex(0xececec)),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
                ],
            }
        }
    }
}
