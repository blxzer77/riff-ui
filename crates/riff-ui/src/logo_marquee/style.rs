use gpui_kit::{Hsla, Pixels, px};

use crate::paint::hex;
use crate::theme::RiffTheme;

pub(crate) const NARROW_BP: Pixels = px(520.);
pub(crate) const ROW_GAP: Pixels = px(20.);
pub(crate) const DIM_OPACITY: f32 = 0.75;

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub muted: Hsla,
    pub ink: Hsla,
    pub label: Hsla,
    pub fade_bg: Hsla,
}

impl Look {
    pub fn resolve(theme: &RiffTheme, fade_bg: Option<Hsla>) -> Self {
        let dark = theme.mode.is_dark();
        Self {
            muted: if dark { hex(0x7a7a82) } else { hex(0x9a9a9a) },
            ink: if dark { hex(0xededed) } else { hex(0x171717) },
            label: theme.muted,
            fade_bg: fade_bg.unwrap_or(theme.surface),
        }
    }
}
