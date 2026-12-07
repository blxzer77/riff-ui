use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const TRIGGER_HEIGHT: Pixels = px(30.);
pub(crate) const POPOVER_WIDTH: Pixels = px(348.);
pub(crate) const POPOVER_OFFSET: Pixels = px(6.);
pub(crate) const HEAD_HEIGHT: Pixels = px(32.);
pub(crate) const ROW_HEIGHT: Pixels = px(52.);
pub(crate) const LIST_MAX_HEIGHT: Pixels = px(286.);
pub(crate) const FOOT_HEIGHT: Pixels = px(32.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub tray_hover: Hsla,
    pub card: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub icon: Hsla,
    pub hover: Hsla,
    pub press: Hsla,
    pub fill: Hsla,
    pub teal: Hsla,
    pub amber: Hsla,
    pub orange: Hsla,
    pub blue: Hsla,
    pub badge: Hsla,
    pub badge_wash: Hsla,
    pub card_shadow: Vec<BoxShadow>,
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

        let card_shadow = if dark {
            vec![
                ring(rgba(255, 255, 255, 0.06)),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.35)),
            ]
        } else {
            vec![
                ring(rgba(0, 0, 0, 0.05)),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
            ]
        };

        let pop_shadow = if dark {
            vec![
                ring(rgba(255, 255, 255, 0.09)),
                css_shadow(12., 32., -8., rgba(0, 0, 0, 0.6)),
            ]
        } else {
            vec![
                ring(rgba(0, 0, 0, 0.08)),
                css_shadow(12., 32., -8., rgba(0, 0, 0, 0.16)),
            ]
        };

        if dark {
            Self {
                tray: hex(0x19191c),
                tray_hover: hex(0x222226),
                card: hex(0x232326),
                strong: hex(0xededed),
                ink: hex(0xededed),
                text: hex(0xa1a1a6),
                muted: hex(0x7c7c82),
                faint: hex(0x4a4a50),
                icon: hex(0x8a8a90),
                hover: hex(0x2a2a2e),
                press: hex(0x323237),
                fill: hex(0x2c2c30),
                teal: hex(0x4fc3b4),
                amber: hex(0xe6c24d),
                orange: hex(0xf2a15c),
                blue: hex(0x4fb0fe),
                badge: hex(0xe6c24d),
                badge_wash: hex(0x332a0f),
                card_shadow,
                pop_shadow,
            }
        } else {
            Self {
                tray: hex(0xf0f0f0),
                tray_hover: hex(0xe8e8e8),
                card: hex(0xffffff),
                strong: hex(0x171717),
                ink: hex(0x171717),
                text: hex(0x6b6b6b),
                muted: hex(0x8a8a8a),
                faint: hex(0xb8b8b8),
                icon: hex(0x8a8a8a),
                hover: hex(0xf5f5f5),
                press: hex(0xededed),
                fill: hex(0xf2f2f2),
                teal: hex(0x13b3a0),
                amber: hex(0xe8b000),
                orange: hex(0xf28a2e),
                blue: hex(0x0190fe),
                badge: hex(0x8f6c00),
                badge_wash: hex(0xf9f1d6),
                card_shadow,
                pop_shadow,
            }
        }
    }
}
