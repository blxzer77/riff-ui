use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const NARROW_BP: Pixels = px(420.);

/// Resolved color and shadow tokens for [`super::RunControls`].
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub pop: Hsla,
    pub ink: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub hair: Hsla,
    pub subtle: Hsla,
    pub solid: Hsla,
    pub on_solid: Hsla,
    pub info: Hsla,
    pub warn: Hsla,
    pub alert: Hsla,
    pub alert_soft: Hsla,
    pub mark: Hsla,
    pub focus: Hsla,
    pub wash: Hsla,
    pub steer_bg: Hsla,
    pub shadow: Vec<BoxShadow>,
    pub shadow_pop: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        if theme.mode.is_dark() {
            Self {
                tray: hex(0x111113),
                card: hex(0x19191b),
                pop: hex(0x19191b),
                ink: hex(0xededed),
                muted: hex(0x8b8b92),
                faint: hex(0x5c5c63),
                line: hex(0x2a2a2e),
                hair: hex(0x3a3a40),
                subtle: hex(0x111113),
                solid: hex(0xededed),
                on_solid: hex(0x161618),
                info: hex(0x4fb0fe),
                warn: hex(0xf2a15c),
                alert: hex(0xff8a7a),
                alert_soft: rgba(255, 107, 95, 0.14),
                mark: rgba(77, 141, 255, 0.85),
                focus: rgba(77, 141, 255, 0.8),
                wash: rgba(237, 237, 237, 0.06),
                steer_bg: rgba(79, 176, 254, 0.16),
                shadow: vec![
                    ring_1px(hex(0x2a2a2e)),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.2)),
                ],
                shadow_pop: vec![
                    ring_1px(rgba(255, 255, 255, 0.06)),
                    css_shadow(18., 40., -12., rgba(0, 0, 0, 0.6)),
                ],
            }
        } else {
            Self {
                tray: hex(0xf0f0f0),
                card: hex(0xffffff),
                pop: hex(0xffffff),
                ink: hex(0x171717),
                muted: hex(0x8f8f8f),
                faint: hex(0xb5b5b5),
                line: hex(0xe6e6e8),
                hair: hex(0xd4d4d8),
                subtle: hex(0xf0f0f0),
                solid: hex(0x171717),
                on_solid: hex(0xffffff),
                info: hex(0x0070d6),
                warn: hex(0xf28a2e),
                alert: hex(0xc4320a),
                alert_soft: rgba(240, 68, 56, 0.1),
                mark: rgba(0, 96, 226, 0.78),
                focus: rgba(0, 96, 226, 0.7),
                wash: rgba(23, 23, 23, 0.06),
                steer_bg: rgba(1, 144, 254, 0.11),
                shadow: vec![
                    ring_1px(hex(0xececec)),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
                ],
                shadow_pop: vec![
                    ring_1px(rgba(0, 0, 0, 0.06)),
                    css_shadow(18., 40., -12., rgba(0, 0, 0, 0.18)),
                    css_shadow(4., 12., -4., rgba(0, 0, 0, 0.06)),
                ],
            }
        }
    }
}

fn ring_1px(color: Hsla) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(1.),
        inset: false,
    }
}
