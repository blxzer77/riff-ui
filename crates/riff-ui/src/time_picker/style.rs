use std::time::Duration;

use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint;
use crate::theme::{RiffTheme, ThemeMode, css_shadow};

pub(super) const ROW_GAP: Pixels = px(7.);
pub(super) const LIST_MIN_WIDTH: Pixels = px(120.);
pub(super) const LIST_MAX_HEIGHT: Pixels = px(264.);
pub(super) const LIST_RADIUS: Pixels = px(14.);
pub(super) const LIST_PAD: Pixels = px(5.);
pub(super) const OPTION_HEIGHT: Pixels = px(34.);
pub(super) const OPTION_RADIUS: Pixels = px(9.);
pub(super) const DRIFT: Pixels = px(4.);
pub(super) const VIEWPORT_MARGIN: Pixels = px(8.);
pub(super) const GLOW_DURATION: Duration = Duration::from_millis(180);
pub(super) const ENTER_DURATION: Duration = Duration::from_millis(200);

/// Height and font preset for [`super::TimePicker`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TimePickerSize {
    Sm,
    #[default]
    Md,
    Lg,
}

/// 12-hour (`9:30 AM`) or 24-hour (`09:30`) clock format.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HourCycle {
    #[default]
    H12,
    H24,
}

#[derive(Clone, Copy)]
pub(super) struct TimePickerMetrics {
    pub height: Pixels,
    pub pad_x: Pixels,
    pub font_size: Pixels,
    pub radius: Pixels,
}

impl TimePickerMetrics {
    pub fn for_size(size: TimePickerSize, theme: &RiffTheme) -> Self {
        match size {
            TimePickerSize::Sm => Self {
                height: px(32.),
                pad_x: px(10.),
                font_size: px(13.),
                radius: theme.radius - px(1.),
            },
            TimePickerSize::Md => Self {
                height: px(36.),
                pad_x: px(12.),
                font_size: px(13.5),
                radius: theme.radius,
            },
            TimePickerSize::Lg => Self {
                height: px(40.),
                pad_x: px(14.),
                font_size: px(14.),
                radius: theme.radius + px(2.),
            },
        }
    }
}

#[derive(Clone)]
pub(super) struct TimePickerLook {
    pub ink: Hsla,
    pub icon: Hsla,
    pub menu: Hsla,
    pub glow: Hsla,
    pub focus: Hsla,
    pub pop_shadows: Vec<BoxShadow>,
}

impl TimePickerLook {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            ink: theme.ink,
            icon: theme.muted,
            menu: theme.overlay,
            glow: if dark {
                paint::hex(0x26262a)
            } else {
                paint::hex(0xf4f4f5)
            },
            focus: theme.focus,
            pop_shadows: if dark {
                vec![
                    css_shadow(0., 0., 0., paint::rgba(255, 255, 255, 0.06)),
                    css_shadow(0., 18., 40., paint::rgba(0, 0, 0, 0.6)),
                ]
            } else {
                vec![
                    css_shadow(0., 0., 0., paint::rgba(0, 0, 0, 0.06)),
                    css_shadow(0., 18., 40., paint::rgba(0, 0, 0, 0.18)),
                    css_shadow(0., 4., 12., paint::rgba(0, 0, 0, 0.06)),
                ]
            },
        }
    }
}
