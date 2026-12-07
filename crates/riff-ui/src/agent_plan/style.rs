use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const MAX_WIDTH: Pixels = px(460.);
pub(crate) const NARROW_HINT_BP: Pixels = px(400.);
pub(crate) const NARROW_GUTTER_BP: Pixels = px(340.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub raise: Hsla,
    pub hover: Hsla,
    pub quiet_hover: Hsla,
    pub press: Hsla,
    pub chip: Hsla,
    pub chip_text: Hsla,
    pub marker: Hsla,
    pub rail: Hsla,
    pub on_ink: Hsla,
    pub red: Hsla,
    pub red_bg: Hsla,
    pub red_ring: Hsla,
    pub focus: Hsla,
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub step_radius: Pixels,
    pub chip_radius: Pixels,
    pub btn_radius: Pixels,
    pub retry_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub retry_shadow: Vec<BoxShadow>,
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
                ring_shadow(line),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
            ]
        };

        let retry_shadow = vec![
            ring_shadow(line),
            css_shadow(1., 2., 0., rgba(0, 0, 0, if dark { 0.35 } else { 0.04 })),
        ];

        Self {
            tray: if dark { hex(0x111113) } else { hex(0xf0f0f0) },
            card: if dark { hex(0x19191b) } else { hex(0xffffff) },
            ink: if dark { hex(0xededed) } else { hex(0x171717) },
            text: if dark { hex(0xa1a1a1) } else { hex(0x6b6b6b) },
            muted: if dark { hex(0x8b8b92) } else { hex(0x8a8a8a) },
            faint: if dark { hex(0x5c5c63) } else { hex(0xb8b8b8) },
            line,
            raise: if dark { hex(0x1f1f22) } else { hex(0xffffff) },
            hover: if dark { hex(0x1f1f22) } else { hex(0xf6f6f6) },
            quiet_hover: if dark { hex(0x222225) } else { hex(0xe4e4e5) },
            press: if dark {
                rgba(255, 255, 255, 0.07)
            } else {
                rgba(23, 23, 23, 0.05)
            },
            chip: if dark { hex(0x232326) } else { hex(0xf3f3f3) },
            chip_text: if dark { hex(0xb4b4b4) } else { hex(0x555555) },
            marker: if dark { hex(0x26262a) } else { hex(0xf0f0f0) },
            rail: if dark { hex(0x4a4a50) } else { hex(0xc4c4c8) },
            on_ink: if dark { hex(0x19191b) } else { hex(0xffffff) },
            red: if dark { hex(0xff6b5f) } else { hex(0xc4320a) },
            red_bg: if dark {
                rgba(255, 107, 95, 0.08)
            } else {
                hex(0xfdf2f1)
            },
            red_ring: if dark {
                rgba(255, 107, 95, 0.40)
            } else {
                rgba(240, 68, 56, 0.32)
            },
            focus: theme.focus,
            tray_radius: px(20.),
            card_radius: px(16.),
            step_radius: px(10.),
            chip_radius: px(6.),
            btn_radius: px(9.),
            retry_radius: px(8.),
            card_shadow,
            retry_shadow,
        }
    }
}
