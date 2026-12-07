use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const NARROW_BP: Pixels = px(620.);
pub(crate) const DESKTOP_ROW_GAP: Pixels = px(72.);
pub(crate) const COL_HEIGHT_DESKTOP: Pixels = px(228.);
pub(crate) const COL_HEIGHT_NARROW: Pixels = px(220.);
pub(crate) const AGENT_MAX_W: Pixels = px(300.);
pub(crate) const COL_MAX_W: Pixels = px(360.);
pub(crate) const CONNECTOR_CORNER_R: f32 = 10.0;
pub(crate) const CONNECTOR_OFFSET_X: f32 = 14.0;
pub(crate) const ENDPOINT_OUTER_R: f32 = 4.0;
pub(crate) const ENDPOINT_INNER_R: f32 = 2.5;

/// Resolved palette and shadow tokens for [`super::AgentHandoff`].
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub card: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub well: Hsla,
    pub lane: Hsla,
    pub blue: Hsla,
    pub accent_bg: Hsla,
    pub link: Hsla,
    pub link_muted: Hsla,
    pub green: Hsla,
    pub amber: Hsla,
    pub board_amber: Hsla,
    pub red: Hsla,
    pub red_line: Hsla,
    pub red_bg: Hsla,
    pub tip: Hsla,
    pub tip_fg: Hsla,
    pub lane_badge_bg: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub peek_shadow: Vec<BoxShadow>,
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
            let line = hex(0x2e2e31);
            Self {
                card: hex(0x232326),
                strong: hex(0xf5f5f5),
                ink: hex(0xf0f0f0),
                text: hex(0xa1a1a1),
                muted: hex(0x8a8a8a),
                faint: hex(0x5c5c5c),
                line,
                well: hex(0x2c2c30),
                lane: hex(0x1a1a1c),
                blue: hex(0x4fb0fe),
                accent_bg: hex(0x1d364d),
                link: hex(0x4fb0fe),
                link_muted: hex(0x3a3a3e),
                green: hex(0x5fc88a),
                amber: hex(0xe6c24d),
                board_amber: hex(0xe6c24d),
                red: hex(0xffb35c),
                red_line: hex(0xb07635),
                red_bg: hex(0x432d14),
                tip: hex(0xfafafa),
                tip_fg: hex(0x111113),
                lane_badge_bg: rgba(166, 81, 240, 0.12),
                card_shadow: vec![
                    ring_shadow(line),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.30)),
                ],
                peek_shadow: vec![
                    ring_shadow(line),
                    css_shadow(10., 28., -6., rgba(0, 0, 0, 0.55)),
                ],
            }
        } else {
            let line = hex(0xececec);
            Self {
                card: hex(0xffffff),
                strong: hex(0x171717),
                ink: hex(0x171717),
                text: hex(0x6b6b6b),
                muted: hex(0x8a8a8a),
                faint: hex(0xc2c2c2),
                line,
                well: hex(0xf5f5f5),
                lane: hex(0xf0f0f0),
                blue: hex(0x4fb0fe),
                accent_bg: hex(0xedf7ff),
                link: hex(0xa9d9ff),
                link_muted: hex(0xd6d6d6),
                green: hex(0x1e8a4f),
                amber: hex(0xb25e00),
                board_amber: hex(0xe8b000),
                red: hex(0xb25e00),
                red_line: hex(0xffb35c),
                red_bg: hex(0xfdf1e3),
                tip: hex(0x171717),
                tip_fg: hex(0xffffff),
                lane_badge_bg: rgba(166, 81, 240, 0.06),
                card_shadow: vec![
                    ring_shadow(line),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
                ],
                peek_shadow: vec![
                    ring_shadow(line),
                    css_shadow(10., 28., -6., rgba(0, 0, 0, 0.14)),
                ],
            }
        }
    }
}
