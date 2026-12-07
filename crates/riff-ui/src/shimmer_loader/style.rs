use gpui_kit::{Hsla, Pixels, px};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const DEFAULT_HEIGHT: Pixels = px(12.);
pub(crate) const DEFAULT_RADIUS: Pixels = px(6.);
pub(crate) const SKELETON_DURATION_MS: f32 = 2200.;
pub(crate) const DEFAULT_TEXT_DURATION_SECS: f32 = 2.0;

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub base: Hsla,
    pub glow: Hsla,
    pub text: Hsla,
    pub text_glow: Hsla,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        if theme.mode.is_dark() {
            Self {
                base: hex(0x2f2f33),
                glow: rgba(255, 255, 255, 0.08),
                text: hex(0x6e6e73),
                text_glow: hex(0xf5f5f5),
            }
        } else {
            Self {
                base: hex(0xececec),
                glow: rgba(255, 255, 255, 0.90),
                text: hex(0xa3a3a3),
                text_glow: hex(0xffffff),
            }
        }
    }
}
