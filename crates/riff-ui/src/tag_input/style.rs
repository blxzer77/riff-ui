use std::time::Duration;

use gpui_kit::{Hsla, Pixels, px};

use crate::paint;
use crate::theme::{RiffTheme, ThemeMode};

pub(super) const ROW_GAP: Pixels = px(7.);
pub(super) const BOX_MIN_HEIGHT: Pixels = px(36.);
pub(super) const BOX_MAX_HEIGHT: Pixels = px(168.);
pub(super) const BOX_PAD_Y: Pixels = px(5.);
pub(super) const BOX_PAD_X: Pixels = px(6.);
pub(super) const BOX_GAP: Pixels = px(4.);
pub(super) const CHIP_HEIGHT: Pixels = px(24.);
pub(super) const CHIP_RADIUS: Pixels = px(7.);
pub(super) const CHIP_FONT_SIZE: Pixels = px(13.);
pub(super) const AVATAR_SIZE: Pixels = px(18.);
pub(super) const REMOVE_BTN_SIZE: Pixels = px(18.);
pub(super) const FLASH_DURATION: Duration = Duration::from_millis(700);

#[derive(Clone)]
pub(super) struct TagLook {
    pub muted: Hsla,
    pub chip: Hsla,
    pub chip_edge: Hsla,
    pub chip_armed: Hsla,
    pub avatar: Hsla,
    pub flash: Hsla,
}

impl TagLook {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            muted: if dark {
                paint::hex(0xc8c8cc)
            } else {
                paint::hex(0x404040)
            },
            chip: if dark {
                paint::hex(0x232326)
            } else {
                paint::hex(0xf4f4f5)
            },
            chip_edge: if dark {
                paint::hex(0x2f2f34)
            } else {
                paint::hex(0xe6e6e8)
            },
            chip_armed: if dark {
                paint::hex(0x303035)
            } else {
                paint::hex(0xe4e4e7)
            },
            avatar: if dark {
                paint::hex(0x2c2c31)
            } else {
                paint::hex(0xe9e9ec)
            },
            flash: if dark {
                paint::rgba(77, 141, 255, 0.28)
            } else {
                paint::rgba(0, 96, 226, 0.14)
            },
        }
    }
}
