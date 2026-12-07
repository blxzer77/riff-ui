//! Visual tokens and geometry for [`crate::approval_card`], matching
//! `riff-uiux`'s `approval-card.tsx` CSS.

use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const COMPACT_BP: Pixels = px(400.);
pub(crate) const NARROW_BP: Pixels = px(340.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub tray: Hsla,
    pub bg: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub line: Hsla,
    pub soft: Hsla,
    pub tile: Hsla,
    pub hover: Hsla,
    pub primary: Hsla,
    pub primary_hover: Hsla,
    pub primary_ink: Hsla,
    pub primary_kbd: Hsla,
    pub primary_kbd_ink: Hsla,
    pub kbd: Hsla,
    pub box_border: Hsla,
    pub box_hover: Hsla,
    pub timer_low: Hsla,
    pub low_bg: Hsla,
    pub low_ink: Hsla,
    pub med_bg: Hsla,
    pub med_ink: Hsla,
    pub high_bg: Hsla,
    pub high_ink: Hsla,
    pub ok_bg: Hsla,
    pub ok_ink: Hsla,
    pub no_bg: Hsla,
    pub no_ink: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub primary_shadow: Vec<BoxShadow>,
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
        let line = if dark { hex(0x2a2a2e) } else { hex(0xececec) };
        let card_shadow = vec![
            ring_shadow(line),
            css_shadow(1., 2., 0., rgba(0, 0, 0, if dark { 0.3 } else { 0.04 })),
        ];
        let primary_shadow = vec![css_shadow(1., 2., 0., rgba(0, 0, 0, 0.12))];

        if dark {
            Self {
                dark: true,
                tray: hex(0x111113),
                bg: hex(0x19191b),
                ink: hex(0xededed),
                text: hex(0xa1a1a1),
                muted: hex(0x8b8b92),
                line,
                soft: hex(0x1f1f22),
                tile: hex(0x1f1f22),
                hover: hex(0x222225),
                primary: hex(0xededed),
                primary_hover: hex(0xffffff),
                primary_ink: hex(0x19191b),
                primary_kbd: rgba(0, 0, 0, 0.08),
                primary_kbd_ink: rgba(25, 25, 27, 0.6),
                kbd: rgba(255, 255, 255, 0.07),
                box_border: rgba(255, 255, 255, 0.2),
                box_hover: rgba(255, 255, 255, 0.32),
                timer_low: hex(0xe6c24d),
                low_bg: rgba(255, 255, 255, 0.07),
                low_ink: hex(0xa1a1a1),
                med_bg: rgba(230, 194, 77, 0.12),
                med_ink: hex(0xe6c24d),
                high_bg: rgba(255, 107, 95, 0.12),
                high_ink: hex(0xff8a7a),
                ok_bg: rgba(125, 207, 159, 0.13),
                ok_ink: hex(0x5fc88a),
                no_bg: rgba(255, 255, 255, 0.07),
                no_ink: hex(0xa1a1a1),
                card_shadow,
                primary_shadow,
            }
        } else {
            Self {
                dark: false,
                tray: hex(0xf0f0f0),
                bg: hex(0xffffff),
                ink: hex(0x171717),
                text: hex(0x6b6b6b),
                muted: hex(0x8a8a8a),
                line,
                soft: hex(0xfafafa),
                tile: hex(0xf4f4f4),
                hover: hex(0xe4e4e5),
                primary: hex(0x171717),
                primary_hover: hex(0x2e2e2e),
                primary_ink: hex(0xffffff),
                primary_kbd: rgba(255, 255, 255, 0.14),
                primary_kbd_ink: rgba(255, 255, 255, 0.72),
                kbd: rgba(0, 0, 0, 0.055),
                box_border: hex(0xd4d4d4),
                box_hover: hex(0xb5b5b5),
                timer_low: hex(0xb25e00),
                low_bg: hex(0xf2f2f2),
                low_ink: hex(0x6b6b6b),
                med_bg: hex(0xfbf5e2),
                med_ink: hex(0x8f6c00),
                high_bg: hex(0xfdedeb),
                high_ink: hex(0xc4320a),
                ok_bg: hex(0xe9f6ee),
                ok_ink: hex(0x1e8a4f),
                no_bg: hex(0xf2f2f2),
                no_ink: hex(0x6b6b6b),
                card_shadow,
                primary_shadow,
            }
        }
    }
}
