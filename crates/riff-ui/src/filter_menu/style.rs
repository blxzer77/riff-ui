use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint;
use crate::theme::{RiffTheme, ThemeMode, css_shadow};

pub(super) const MAX_WIDTH: Pixels = px(420.);

#[derive(Clone)]
pub(super) struct FilterMenuLook {
    pub tray: Hsla,
    pub card: Hsla,
    pub card_line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub chip: Hsla,
    pub chip_hover: Hsla,
    pub box_bg: Hsla,
    pub box_line: Hsla,
    pub primary: Hsla,
    pub check: Hsla,
    pub row_hover: Hsla,
    pub kbd: Hsla,
    pub focus: Hsla,
    pub card_shadow: BoxShadow,
}

impl FilterMenuLook {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            tray: if dark {
                paint::hex(0x161618)
            } else {
                paint::hex(0xf0f0f0)
            },
            card: if dark {
                paint::hex(0x232326)
            } else {
                paint::hex(0xffffff)
            },
            card_line: theme.border,
            ink: theme.ink,
            text: if dark {
                paint::hex(0xc4c4c4)
            } else {
                paint::hex(0x404040)
            },
            muted: theme.muted,
            chip: if dark {
                paint::hex(0x2a2a2d)
            } else {
                paint::hex(0xf3f3f3)
            },
            chip_hover: if dark {
                paint::hex(0x313135)
            } else {
                paint::hex(0xebebeb)
            },
            box_bg: if dark {
                paint::hex(0x2a2a2d)
            } else {
                paint::hex(0xf0f0f0)
            },
            box_line: theme.border_strong,
            primary: theme.primary,
            check: theme.on_primary,
            row_hover: if dark {
                paint::rgba(255, 255, 255, 0.05)
            } else {
                paint::hex(0xf7f7f7)
            },
            kbd: if dark {
                paint::hex(0x232326)
            } else {
                paint::hex(0xffffff)
            },
            focus: theme.focus,
            card_shadow: css_shadow(
                0.,
                1.,
                2.,
                paint::rgba(0, 0, 0, if dark { 0.4 } else { 0.06 }),
            ),
        }
    }
}
