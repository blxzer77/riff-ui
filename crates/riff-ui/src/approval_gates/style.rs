use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const MAX_WIDTH: Pixels = px(560.);
pub(crate) const NARROW_BP: Pixels = px(560.);
pub(crate) const PEEK: Pixels = px(11.);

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
    pub fill: Hsla,
    pub well: Hsla,
    pub wait_bg: Hsla,
    pub wait_fg: Hsla,
    pub ok_bg: Hsla,
    pub ok_fg: Hsla,
    pub danger_bg: Hsla,
    pub danger_fg: Hsla,
    pub brand_bg: Hsla,
    pub brand_fg: Hsla,
    pub add_bg: Hsla,
    pub add_fg: Hsla,
    pub del_bg: Hsla,
    pub del_fg: Hsla,
    pub solid: Hsla,
    pub on_solid: Hsla,
    pub focus: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub float_shadow: Vec<BoxShadow>,
    pub tile_shadow: Vec<BoxShadow>,
    pub btn_shadow: Vec<BoxShadow>,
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
        let line = if dark { hex(0x2f2f34) } else { hex(0xececec) };

        let card_shadow = if dark {
            vec![
                ring_shadow(line),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.36)),
            ]
        } else {
            vec![
                ring_shadow(rgba(0, 0, 0, 0.06)),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
            ]
        };

        let float_shadow = if dark {
            vec![
                ring_shadow(rgba(255, 255, 255, 0.08)),
                css_shadow(8., 24., -6., rgba(0, 0, 0, 0.55)),
            ]
        } else {
            vec![
                ring_shadow(rgba(0, 0, 0, 0.06)),
                css_shadow(8., 24., -6., rgba(0, 0, 0, 0.12)),
            ]
        };

        let tile_shadow = vec![
            ring_shadow(if dark {
                rgba(255, 255, 255, 0.08)
            } else {
                rgba(0, 0, 0, 0.08)
            }),
            css_shadow(1., 2., 0., rgba(0, 0, 0, if dark { 0.35 } else { 0.05 })),
        ];

        let btn_shadow = vec![
            ring_shadow(line),
            css_shadow(1., 2., 0., rgba(0, 0, 0, if dark { 0.35 } else { 0.04 })),
        ];

        Self {
            tray: if dark { hex(0x19191c) } else { hex(0xf0f0f0) },
            card: if dark { hex(0x232326) } else { hex(0xffffff) },
            strong: if dark { hex(0xededed) } else { hex(0x171717) },
            ink: if dark { hex(0xededed) } else { hex(0x171717) },
            text: if dark { hex(0xa1a1a6) } else { hex(0x6b6b6b) },
            muted: if dark { hex(0x7c7c82) } else { hex(0x8a8a8a) },
            faint: if dark { hex(0x4a4a50) } else { hex(0xb8b8b8) },
            line,
            fill: if dark { hex(0x2c2c30) } else { hex(0xf2f2f2) },
            well: if dark { hex(0x28282b) } else { hex(0xf7f7f7) },
            wait_bg: if dark { hex(0x3a2712) } else { hex(0xfff1e0) },
            wait_fg: if dark { hex(0xffb35c) } else { hex(0xb25e00) },
            ok_bg: if dark { hex(0x163022) } else { hex(0xe8f6ee) },
            ok_fg: if dark { hex(0x5fc88a) } else { hex(0x1e8a4f) },
            danger_bg: if dark { hex(0x3b1c14) } else { hex(0xfdecea) },
            danger_fg: if dark { hex(0xff8a7a) } else { hex(0xc4320a) },
            brand_bg: if dark { hex(0x1b2b4a) } else { hex(0xeaf1ff) },
            brand_fg: if dark { hex(0x8ab4ff) } else { hex(0x2f6bff) },
            add_bg: if dark { hex(0x163022) } else { hex(0xeaf7ef) },
            add_fg: if dark { hex(0x5fc88a) } else { hex(0x1e8a4f) },
            del_bg: if dark { hex(0x3b1c14) } else { hex(0xfdeeec) },
            del_fg: if dark { hex(0xff8a7a) } else { hex(0xc4320a) },
            solid: if dark { hex(0xededed) } else { hex(0x171717) },
            on_solid: if dark { hex(0x141416) } else { hex(0xffffff) },
            focus: theme.focus,
            card_shadow,
            float_shadow,
            tile_shadow,
            btn_shadow,
        }
    }
}
