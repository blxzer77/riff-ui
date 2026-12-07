//! Visual tokens and geometry for [`crate::tree_view`], matching
//! `riff-uiux`'s `tree-view.tsx` CSS.

use gpui_kit::{Hsla, Pixels, px};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const ROW_HEIGHT: Pixels = px(32.);
pub(crate) const PAD_X: f32 = 8.;
pub(crate) const INDENT_STEP: f32 = 18.;
pub(crate) const CHEV_SIZE: f32 = 16.;
pub(crate) const CHEV_GLYPH: Pixels = px(14.);
pub(crate) const ROW_GAP: Pixels = px(5.);
pub(crate) const ICON_SIZE: Pixels = px(16.);
pub(crate) const ICON_MARGIN_END: Pixels = px(4.);
pub(crate) const FONT_SIZE: Pixels = px(13.5);
pub(crate) const LINE_HEIGHT: Pixels = px(20.);
pub(crate) const META_FONT_SIZE: Pixels = px(12.5);
pub(crate) const META_LINE_HEIGHT: Pixels = px(16.);
pub(crate) const META_MARGIN_START: Pixels = px(8.);
pub(crate) const EMPTY_FONT_SIZE: Pixels = px(12.5);
pub(crate) const DISABLED_OPACITY: f32 = 0.4;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    pub ink: Hsla,
    pub text: Hsla,
    pub icon: Hsla,
    pub meta: Hsla,
    pub faint: Hsla,
    pub wash: Hsla,
    pub fill: Hsla,
    pub guide: Hsla,
    pub guide_on: Hsla,
    pub focus: Hsla,
    pub radius: Pixels,
}

impl Look {
    pub(crate) fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        Self {
            ink: theme.ink,
            text: theme.ink,
            icon: theme.muted,
            meta: theme.muted,
            faint: theme.placeholder,
            wash: if dark {
                rgba(255, 255, 255, 0.05)
            } else {
                hex(0xf4f4f5)
            },
            fill: if dark { hex(0x26262a) } else { hex(0xededed) },
            guide: theme.border,
            guide_on: if dark { hex(0x4a4a50) } else { hex(0xc8c8c8) },
            focus: theme.focus,
            radius: theme.radius_sm + px(3.),
        }
    }
}
