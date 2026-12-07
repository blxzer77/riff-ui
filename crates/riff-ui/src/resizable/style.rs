use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::field::ring_shadow;
use crate::paint;
use crate::theme::{RiffTheme, ThemeMode, css_shadow};

pub(super) const LINE_WIDTH: Pixels = px(1.);
pub(super) const GRAB_STRIP: Pixels = px(12.);
pub(super) const GRIP_SHORT: Pixels = px(8.);
pub(super) const GRIP_LONG: Pixels = px(28.);

#[derive(Clone, Debug)]
pub(super) struct Look {
    pub line: Hsla,
    pub line_active: Hsla,
    pub grip: Hsla,
    pub grip_shadows: Vec<BoxShadow>,
    pub focus: Hsla,
}

impl Look {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        let grip_edge = if dark {
            paint::hex(0x34343a)
        } else {
            paint::hex(0xe1e1e4)
        };
        Self {
            line: theme.border,
            line_active: if dark {
                paint::hex(0x4a4a50)
            } else {
                paint::hex(0xc4c4c8)
            },
            grip: theme.surface,
            grip_shadows: vec![
                ring_shadow(grip_edge),
                css_shadow(1., 2., 0., paint::rgba(0, 0, 0, 0.06)),
            ],
            focus: theme.focus,
        }
    }
}
