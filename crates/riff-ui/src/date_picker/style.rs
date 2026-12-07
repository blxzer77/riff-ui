use std::time::Duration;

use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint;
use crate::theme::{RiffTheme, ThemeMode, css_shadow};

pub(super) const ROW_GAP: Pixels = px(7.);
pub(super) const CELL_SIZE: Pixels = px(34.);
pub(super) const CARD_PAD: Pixels = px(10.);
pub(super) const CARD_RADIUS: Pixels = px(16.);
pub(super) const DRIFT: Pixels = px(4.);
pub(super) const VIEWPORT_MARGIN: Pixels = px(8.);
pub(super) const ENTER_DURATION: Duration = Duration::from_millis(220);

/// Height and font preset for [`super::DatePicker`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DatePickerSize {
    Sm,
    #[default]
    Md,
    Lg,
}

#[derive(Clone, Copy)]
pub(super) struct DatePickerMetrics {
    pub height: Pixels,
    pub pad_x: Pixels,
    pub font_size: Pixels,
    pub radius: Pixels,
}

impl DatePickerMetrics {
    pub fn for_size(size: DatePickerSize, theme: &RiffTheme) -> Self {
        match size {
            DatePickerSize::Sm => Self {
                height: px(32.),
                pad_x: px(10.),
                font_size: px(13.),
                radius: theme.radius - px(1.),
            },
            DatePickerSize::Md => Self {
                height: px(36.),
                pad_x: px(12.),
                font_size: px(13.5),
                radius: theme.radius,
            },
            DatePickerSize::Lg => Self {
                height: px(40.),
                pad_x: px(14.),
                font_size: px(14.),
                radius: theme.radius + px(2.),
            },
        }
    }
}

#[derive(Clone)]
pub(super) struct DatePickerLook {
    pub strong: Hsla,
    pub ink: Hsla,
    pub subtle: Hsla,
    pub faint: Hsla,
    pub icon: Hsla,
    pub card: Hsla,
    pub hover: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub focus: Hsla,
    pub pop_shadows: Vec<BoxShadow>,
}

impl DatePickerLook {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            strong: theme.ink,
            ink: theme.ink,
            subtle: theme.muted,
            faint: theme.placeholder,
            icon: theme.muted,
            card: theme.overlay,
            hover: theme.subtle,
            accent: theme.blue,
            on_accent: if dark {
                paint::hex(0x0d0d10)
            } else {
                paint::hex(0xffffff)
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
