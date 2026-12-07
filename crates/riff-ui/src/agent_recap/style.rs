//! Visual tokens and layout constants for [`crate::agent_recap`], matching
//! `riff-uiux`'s `agent-recap.tsx` CSS.

use gpui_kit::{BoxShadow, Hsla, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const DEFAULT_WIDTH: f32 = 900.0;
pub(crate) const STACK_BP: f32 = 640.0;
pub(crate) const DEFAULT_LIMIT: usize = 3;
pub(crate) const DEFAULT_REPLAY_MS: u64 = 1800;
pub(crate) const CHART_HEIGHT: f32 = 96.0;
pub(crate) const CARD_HEIGHT: f32 = 96.0;
pub(crate) const CARD_GAP: f32 = 4.0;
pub(crate) const CURVE_SAMPLES: usize = 121;
pub(crate) const GAUSSIAN_SIGMA: f64 = 0.022;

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
    pub soft: Hsla,
    pub grid: Hsla,
    pub stroke: Hsla,
    pub area: Hsla,
    pub dot: Hsla,
    pub dot_needs: Hsla,
    pub dot_failed: Hsla,
    pub cursor: Hsla,
    pub ok: Hsla,
    pub ok_bg: Hsla,
    pub primary: Hsla,
    pub primary_hover: Hsla,
    pub primary_ink: Hsla,
    pub tip: Hsla,
    pub tip_text: Hsla,
    pub lane_n_bg: Hsla,
    pub ring: Vec<BoxShadow>,
    pub hover_card_shadow: Vec<BoxShadow>,
    pub primary_shadow: Vec<BoxShadow>,
}

fn solid_ring(color: Hsla) -> BoxShadow {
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
        let line = if dark { hex(0x2c2c31) } else { hex(0xececec) };
        let hover_ring = if dark { hex(0x3a3a40) } else { hex(0xdcdcdc) };
        let drop_alpha = if dark { 0.30 } else { 0.04 };

        let ring = vec![
            solid_ring(line),
            css_shadow(1., 2., 0., rgba(0, 0, 0, drop_alpha)),
        ];
        let hover_card_shadow = vec![
            solid_ring(hover_ring),
            css_shadow(1., 2., 0., rgba(0, 0, 0, drop_alpha)),
        ];
        let primary_shadow = vec![css_shadow(1., 2., 0., rgba(0, 0, 0, 0.12))];

        if dark {
            Self {
                dark: true,
                tray: hex(0x141416),
                card: hex(0x1f1f22),
                strong: hex(0xfafafa),
                ink: hex(0xededed),
                text: hex(0xa1a1aa),
                muted: hex(0x8a8a93),
                faint: hex(0x5a5a62),
                line,
                soft: hex(0x2a2a2e),
                grid: hex(0x2a2a2e),
                stroke: hex(0x8a8a93),
                area: rgba(255, 255, 255, 0.07),
                dot: hex(0xd4d4d8),
                dot_needs: hex(0xf2a15c),
                dot_failed: hex(0xf2a15c),
                cursor: hex(0x45454c),
                ok: hex(0x5fc88a),
                ok_bg: rgba(125, 207, 159, 0.14),
                primary: hex(0xfafafa),
                primary_hover: hex(0xe4e4e7),
                primary_ink: hex(0x111113),
                tip: hex(0xfafafa),
                tip_text: hex(0x111113),
                lane_n_bg: rgba(255, 255, 255, 0.08),
                ring,
                hover_card_shadow,
                primary_shadow,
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
                faint: hex(0xb5b5b5),
                line,
                soft: hex(0xf4f4f4),
                grid: hex(0xf0f0f0),
                stroke: hex(0x8a8a8a),
                area: rgba(23, 23, 23, 0.06),
                dot: hex(0x525252),
                dot_needs: hex(0xe6730e),
                dot_failed: hex(0xb25e00),
                cursor: hex(0xd4d4d4),
                ok: hex(0x1e8a4f),
                ok_bg: hex(0xe6f6ed),
                primary: hex(0x171717),
                primary_hover: hex(0x2e2e2e),
                primary_ink: hex(0xffffff),
                tip: hex(0x171717),
                tip_text: hex(0xfafafa),
                lane_n_bg: rgba(0, 0, 0, 0.06),
                ring,
                hover_card_shadow,
                primary_shadow,
            }
        }
    }
}
