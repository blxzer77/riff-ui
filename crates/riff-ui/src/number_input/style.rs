use std::time::Duration;

use gpui_kit::{Hsla, Pixels, px};

use crate::paint;
use crate::theme::{RiffTheme, ThemeMode};

pub(super) const ROW_GAP: Pixels = px(7.);
pub(super) const BOX_GAP: Pixels = px(4.);
pub(super) const STEP_ICON_SIZE: Pixels = px(12.);
pub(super) const AFFIX_ICON_SIZE: Pixels = px(16.);
pub(super) const STEP_DISABLED_OPACITY: f32 = 0.35;
pub(super) const REPEAT_INITIAL_DELAY: Duration = Duration::from_millis(400);
pub(super) const REPEAT_INTERVAL: Duration = Duration::from_millis(60);
pub(super) const PRESS_SCALE: f32 = 0.86;
pub(super) const STEP_PRESS_DURATION: Duration = Duration::from_millis(120);

/// Height and font preset for [`super::NumberInput`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NumberInputSize {
    Sm,
    #[default]
    Md,
    Lg,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct NumberMetrics {
    pub height: Pixels,
    pub pad_left: Pixels,
    pub pad_right: Pixels,
    pub font_size: Pixels,
    pub radius: Pixels,
    pub btn_size: Pixels,
    pub btn_radius: Pixels,
}

impl NumberMetrics {
    pub fn for_size(size: NumberInputSize, riff_radius: f32) -> Self {
        match size {
            NumberInputSize::Sm => {
                let r = (riff_radius - 1.).max(0.);
                Self {
                    height: px(32.),
                    pad_left: px(10.),
                    pad_right: px(5.),
                    font_size: px(13.),
                    radius: px(r),
                    btn_size: px(22.),
                    btn_radius: px((r - 4.).max(2.)),
                }
            }
            NumberInputSize::Md => Self {
                height: px(36.),
                pad_left: px(12.),
                pad_right: px(5.),
                font_size: px(13.5),
                radius: px(riff_radius),
                btn_size: px(26.),
                btn_radius: px((riff_radius - 4.).max(2.)),
            },
            NumberInputSize::Lg => {
                let r = riff_radius + 2.;
                Self {
                    height: px(40.),
                    pad_left: px(14.),
                    pad_right: px(5.),
                    font_size: px(14.),
                    radius: px(r),
                    btn_size: px(28.),
                    btn_radius: px((r - 4.).max(2.)),
                }
            }
        }
    }
}

#[derive(Clone)]
pub(super) struct NumberLook {
    pub press: Hsla,
}

impl NumberLook {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            press: if dark {
                paint::hex(0x2e2e33)
            } else {
                paint::hex(0xebebed)
            },
        }
    }
}
