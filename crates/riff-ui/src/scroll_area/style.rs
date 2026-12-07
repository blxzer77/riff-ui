use gpui_kit::{Hsla, Pixels, px};

use crate::paint;
use crate::theme::{RiffTheme, ThemeMode};

pub(super) const BAR_THICKNESS: Pixels = px(10.);
pub(super) const THUMB_SIZE: Pixels = px(6.);
pub(super) const THUMB_SIZE_HOVER: Pixels = px(8.);
pub(super) const THUMB_INSET: Pixels = px(2.);
pub(super) const MIN_THUMB_LEN: Pixels = px(24.);
pub(super) const FADE_CAP: Pixels = px(28.);

#[derive(Clone, Debug)]
pub(super) struct Look {
    pub thumb: Hsla,
    pub thumb_hover: Hsla,
    pub thumb_active: Hsla,
    pub focus: Hsla,
    pub fade_bg: Hsla,
}

impl Look {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            thumb: if dark {
                paint::rgba(255, 255, 255, 0.22)
            } else {
                paint::rgba(0, 0, 0, 0.22)
            },
            thumb_hover: if dark {
                paint::rgba(255, 255, 255, 0.36)
            } else {
                paint::rgba(0, 0, 0, 0.36)
            },
            thumb_active: if dark {
                paint::rgba(255, 255, 255, 0.5)
            } else {
                paint::rgba(0, 0, 0, 0.48)
            },
            focus: theme.focus,
            fade_bg: theme.surface,
        }
    }
}
