use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const PANEL_WIDTH: Pixels = px(372.);
pub(crate) const STEP_ROW_H: f32 = 30.0;
pub(crate) const MAX_VISIBLE_STEPS: usize = 3;

/// Resolved palette and elevation tokens for [`super::AgentMonitor`].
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
    pub lane: Hsla,
    pub fill: Hsla,
    pub accent: Hsla,
    pub accent_bg: Hsla,
    pub green: Hsla,
    pub green_bg: Hsla,
    pub red: Hsla,
    pub red_bg: Hsla,
    pub amber: Hsla,
    pub amber_bg: Hsla,
    pub seg: Hsla,
    pub live: Hsla,
    pub hot: Hsla,
    pub on_ink: Hsla,
    pub shadow: Vec<BoxShadow>,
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
            let line = hex(0x2a2a2e);
            Self {
                tray: hex(0x111113),
                card: hex(0x19191b),
                strong: hex(0xededed),
                ink: hex(0xededed),
                text: hex(0xa1a1a1),
                muted: hex(0x8b8b92),
                faint: hex(0x5c5c63),
                line,
                lane: hex(0x232326),
                fill: hex(0x2a2a2e),
                accent: hex(0x4fb0fe),
                accent_bg: rgba(79, 176, 254, 0.14),
                green: hex(0x5fc88a),
                green_bg: rgba(125, 207, 159, 0.13),
                red: hex(0xff6b5f),
                red_bg: rgba(255, 107, 95, 0.12),
                amber: hex(0xe6c24d),
                amber_bg: rgba(230, 194, 77, 0.14),
                seg: hex(0x2c2c30),
                live: rgba(91, 140, 255, 0.30),
                hot: hex(0x6b6b72),
                on_ink: hex(0x19191b),
                shadow: vec![
                    ring_shadow(line),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.30)),
                ],
            }
        } else {
            let line = hex(0xececec);
            Self {
                tray: hex(0xf0f0f0),
                card: hex(0xffffff),
                strong: hex(0x171717),
                ink: hex(0x171717),
                text: hex(0x6b6b6b),
                muted: hex(0x8a8a8a),
                faint: hex(0xb8b8b8),
                line,
                lane: hex(0xf5f5f5),
                fill: hex(0xe4e4e5),
                accent: hex(0x4fb0fe),
                accent_bg: rgba(1, 144, 254, 0.08),
                green: hex(0x1e8a4f),
                green_bg: rgba(95, 200, 138, 0.10),
                red: hex(0xf04438),
                red_bg: rgba(240, 68, 56, 0.08),
                amber: hex(0xb25e00),
                amber_bg: rgba(232, 176, 0, 0.14),
                seg: hex(0xe6e6e7),
                live: rgba(47, 107, 255, 0.30),
                hot: hex(0xa3a3a8),
                on_ink: hex(0xffffff),
                shadow: vec![
                    ring_shadow(line),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
                ],
            }
        }
    }
}
