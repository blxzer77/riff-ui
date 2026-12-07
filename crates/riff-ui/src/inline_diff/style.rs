use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const NARROW_BP: Pixels = px(400.);

/// Resolved color and shadow tokens for [`super::InlineDiff`].
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub tray: Hsla,
    pub line: Hsla,
    pub bg: Hsla,
    pub soft: Hsla,
    pub add: Hsla,
    pub add_strong: Hsla,
    pub add_ink: Hsla,
    pub del: Hsla,
    pub del_strong: Hsla,
    pub del_ink: Hsla,
    pub strike: Hsla,
    pub ok: Hsla,
    pub pop: Hsla,
    pub pop_ink: Hsla,
    pub pop_soft: Hsla,
    pub pop_kbd: Hsla,
    pub primary: Hsla,
    pub primary_ink: Hsla,
    pub focus: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub pop_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let pop_shadow = vec![
            css_shadow(6., 20., -6., rgba(0, 0, 0, 0.35)),
            css_shadow(1., 2., 0., rgba(0, 0, 0, 0.2)),
        ];
        if dark {
            let line = hex(0x2a2a2e);
            Self {
                ink: hex(0xededed),
                text: hex(0xb4b4b8),
                muted: hex(0x8b8b92),
                tray: hex(0x111113),
                line,
                bg: hex(0x19191b),
                soft: hex(0x232326),
                add: rgba(125, 207, 159, 0.13),
                add_strong: rgba(125, 207, 159, 0.22),
                add_ink: hex(0x7dcf9f),
                del: rgba(255, 107, 95, 0.12),
                del_strong: rgba(255, 107, 95, 0.20),
                del_ink: hex(0xff8a7a),
                strike: rgba(255, 107, 95, 0.60),
                ok: hex(0x5fc88a),
                pop: hex(0xf4f4f5),
                pop_ink: hex(0x171717),
                pop_soft: rgba(0, 0, 0, 0.08),
                pop_kbd: rgba(0, 0, 0, 0.5),
                primary: hex(0xededed),
                primary_ink: hex(0x19191b),
                focus: rgba(77, 141, 255, 0.8),
                card_shadow: vec![ring_1px(line), css_shadow(1., 2., 0., rgba(0, 0, 0, 0.3))],
                pop_shadow,
            }
        } else {
            let line = hex(0xececec);
            Self {
                ink: hex(0x171717),
                text: hex(0x525252),
                muted: hex(0x8a8a8a),
                tray: hex(0xf0f0f0),
                line,
                bg: hex(0xffffff),
                soft: hex(0xf5f5f5),
                add: rgba(95, 200, 138, 0.10),
                add_strong: rgba(95, 200, 138, 0.18),
                add_ink: hex(0x1e8a4f),
                del: rgba(240, 68, 56, 0.08),
                del_strong: rgba(240, 68, 56, 0.15),
                del_ink: hex(0xc4320a),
                strike: rgba(240, 68, 56, 0.55),
                ok: hex(0x1e8a4f),
                pop: hex(0x171717),
                pop_ink: hex(0xffffff),
                pop_soft: rgba(255, 255, 255, 0.14),
                pop_kbd: rgba(255, 255, 255, 0.55),
                primary: hex(0x171717),
                primary_ink: hex(0xffffff),
                focus: rgba(0, 96, 226, 0.7),
                card_shadow: vec![ring_1px(line), css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04))],
                pop_shadow,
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
