use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const MAX_WIDTH: Pixels = px(420.);
pub(crate) const NARROW_BP: Pixels = px(360.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub line: Hsla,
    pub chip: Hsla,
    pub track: Hsla,
    pub ok_fg: Hsla,
    pub warn_bg: Hsla,
    pub warn_fg: Hsla,
    pub danger_bg: Hsla,
    pub danger_fg: Hsla,
    pub primary: Hsla,
    pub on_primary: Hsla,
    pub destructive_primary: Hsla,
    pub on_destructive: Hsla,
    pub kbd_on_primary: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub avatar_shadow: Vec<BoxShadow>,
    pub btn_shadow: Vec<BoxShadow>,
    pub scope_shadow: Vec<BoxShadow>,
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
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let line = if dark { hex(0x2a2a2e) } else { hex(0xececec) };

        let card_shadow = if dark {
            theme.shadow_card.clone()
        } else {
            vec![
                ring_shadow(rgba(0, 0, 0, 0.06)),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.05)),
            ]
        };

        let avatar_shadow = vec![
            ring_shadow(if dark {
                rgba(255, 255, 255, 0.10)
            } else {
                rgba(0, 0, 0, 0.08)
            }),
            css_shadow(1., 2., 0., rgba(0, 0, 0, if dark { 0.35 } else { 0.05 })),
        ];

        let btn_shadow = vec![
            ring_shadow(line),
            css_shadow(1., 2., 0., rgba(0, 0, 0, if dark { 0.35 } else { 0.04 })),
        ];

        let scope_shadow = vec![
            ring_shadow(if dark {
                rgba(255, 255, 255, 0.06)
            } else {
                rgba(0, 0, 0, 0.05)
            }),
            css_shadow(1., 2., 0., rgba(0, 0, 0, if dark { 0.30 } else { 0.06 })),
        ];

        Self {
            tray: if dark { hex(0x111113) } else { hex(0xf0f0f0) },
            card: if dark { hex(0x1c1c1f) } else { hex(0xffffff) },
            ink: if dark { hex(0xededed) } else { hex(0x171717) },
            text: if dark { hex(0xa1a1a6) } else { hex(0x6b6b6b) },
            muted: if dark { hex(0x7c7c82) } else { hex(0x8a8a8a) },
            line,
            chip: if dark { hex(0x26262a) } else { hex(0xf5f5f5) },
            track: if dark { hex(0x1f1f22) } else { hex(0xe6e6e6) },
            ok_fg: if dark { hex(0x5fc88a) } else { hex(0x1e8a4f) },
            warn_bg: if dark { hex(0x3a2610) } else { hex(0xfff1e0) },
            warn_fg: if dark { hex(0xffb35c) } else { hex(0xb25e00) },
            danger_bg: if dark { hex(0x3b1c14) } else { hex(0xfdecea) },
            danger_fg: if dark { hex(0xff8a7a) } else { hex(0xc4320a) },
            primary: if dark { hex(0xededed) } else { hex(0x171717) },
            on_primary: if dark { hex(0x111113) } else { hex(0xffffff) },
            destructive_primary: if dark { hex(0xf04438) } else { hex(0xc4320a) },
            on_destructive: hex(0xffffff),
            kbd_on_primary: if dark {
                rgba(17, 17, 19, 0.14)
            } else {
                rgba(255, 255, 255, 0.16)
            },
            card_shadow,
            avatar_shadow,
            btn_shadow,
            scope_shadow,
        }
    }
}
