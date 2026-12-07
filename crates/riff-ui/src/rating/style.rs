use std::time::Duration;

use gpui_kit::{Hsla, Pixels, px};

use crate::paint;
use crate::theme::{RiffTheme, ThemeMode};

pub(super) const DISABLED_OPACITY: f32 = 0.5;
pub(super) const READONLY_THUMB_OFF_OPACITY: f32 = 0.45;
pub(super) const HOVER_SCALE: f32 = 1.12;
pub(super) const ACTIVE_SCALE: f32 = 0.9;
pub(super) const SCALE_DURATION: Duration = Duration::from_millis(160);
pub(super) const COLOR_DURATION: Duration = Duration::from_millis(140);

/// Size preset for [`super::Rating`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RatingSize {
    Sm,
    #[default]
    Md,
    Lg,
}

/// Visual mode of [`super::Rating`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RatingVariant {
    #[default]
    Stars,
    Thumbs,
}

/// Choice for thumbs mode of [`super::Rating`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThumbChoice {
    Up,
    Down,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct RatingMetrics {
    pub star_size: Pixels,
    pub star_pad: Pixels,
    pub star_gap: Pixels,
    pub thumb_btn: Pixels,
    pub thumb_icon: Pixels,
}

impl RatingMetrics {
    pub fn for_size(size: RatingSize, read_only: bool) -> Self {
        match size {
            RatingSize::Sm => Self {
                star_size: px(16.),
                star_pad: if read_only { px(0.) } else { px(2.) },
                star_gap: px(1.),
                thumb_btn: px(28.),
                thumb_icon: px(16.),
            },
            RatingSize::Md => Self {
                star_size: px(20.),
                star_pad: if read_only { px(0.) } else { px(3.) },
                star_gap: px(2.),
                thumb_btn: px(32.),
                thumb_icon: px(18.),
            },
            RatingSize::Lg => Self {
                star_size: px(26.),
                star_pad: if read_only { px(0.) } else { px(3.) },
                star_gap: px(2.),
                thumb_btn: px(36.),
                thumb_icon: px(20.),
            },
        }
    }
}

#[derive(Clone)]
pub(super) struct RatingLook {
    pub star: Hsla,
    pub empty: Hsla,
    pub empty_hover: Hsla,
    pub icon: Hsla,
    pub ink: Hsla,
    pub wash: Hsla,
    pub wash_on: Hsla,
    pub focus: Hsla,
}

impl RatingLook {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            star: if dark {
                paint::hex(0xf0bd1a)
            } else {
                paint::hex(0xf5b000)
            },
            empty: if dark {
                paint::hex(0x2e2e33)
            } else {
                paint::hex(0xe4e4e7)
            },
            empty_hover: if dark {
                paint::hex(0x3a3a40)
            } else {
                paint::hex(0xd4d4d8)
            },
            icon: theme.muted,
            ink: theme.ink,
            wash: if dark {
                paint::hex(0x232326)
            } else {
                paint::hex(0xf4f4f5)
            },
            wash_on: if dark {
                paint::hex(0x2a2a2e)
            } else {
                paint::hex(0xececee)
            },
            focus: theme.focus,
        }
    }
}
