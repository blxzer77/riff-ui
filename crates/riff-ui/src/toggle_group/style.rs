use std::time::Duration;

use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint;
use crate::theme::{RiffTheme, ThemeMode, css_shadow};

pub(super) const DISABLED_OPACITY: f32 = 0.5;
pub(super) const ITEM_DISABLED_OPACITY: f32 = 0.4;
pub(super) const PRESSED_SCALE: f32 = 0.96;
pub(super) const COLOR_DURATION: Duration = Duration::from_millis(200);
pub(super) const BOX_DURATION: Duration = Duration::from_millis(160);
pub(super) const PILL_DURATION: Duration = Duration::from_millis(320);

/// Height and spacing preset for [`super::ToggleGroup`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToggleGroupSize {
    Sm,
    #[default]
    Md,
    Lg,
}

/// Visual style of [`super::ToggleGroup`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToggleGroupVariant {
    /// Light gray track; pressed items rise as surface pills (default).
    #[default]
    Tray,
    /// Separate surface chips with 1px border; pressed items sink into filled chip.
    Buttons,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ToggleMetrics {
    pub height: Pixels,
    pub pad_x: Pixels,
    pub font_size: Pixels,
    pub icon_size: Pixels,
    pub gap: Pixels,
    pub pad: Pixels,
    pub radius: Pixels,
}

impl ToggleMetrics {
    pub fn for_size(size: ToggleGroupSize, riff_radius: f32) -> Self {
        match size {
            ToggleGroupSize::Sm => Self {
                height: px(26.),
                pad_x: px(10.),
                font_size: px(12.5),
                icon_size: px(14.),
                gap: px(6.),
                pad: px(2.),
                radius: px((riff_radius - 1.).max(0.)),
            },
            ToggleGroupSize::Md => Self {
                height: px(30.),
                pad_x: px(12.),
                font_size: px(13.5),
                icon_size: px(15.),
                gap: px(8.),
                pad: px(3.),
                radius: px(riff_radius + 1.),
            },
            ToggleGroupSize::Lg => Self {
                height: px(36.),
                pad_x: px(16.),
                font_size: px(14.),
                icon_size: px(16.),
                gap: px(8.),
                pad: px(4.),
                radius: px(riff_radius + 3.),
            },
        }
    }
}

#[derive(Clone)]
pub(super) struct ToggleLook {
    pub tray: Hsla,
    pub pill: Hsla,
    pub pill_shadows: Vec<BoxShadow>,
    pub line: Hsla,
    pub line_strong: Hsla,
    pub chip: Hsla,
    pub chip_hover: Hsla,
    pub fill: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub hover_text: Hsla,
    pub focus: Hsla,
    pub chip_shadow: Option<BoxShadow>,
}

impl ToggleLook {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            tray: theme.subtle,
            pill: theme.surface,
            pill_shadows: if dark {
                vec![
                    css_shadow(0., 0., 1., paint::rgba(255, 255, 255, 0.06)),
                    css_shadow(1., 2., 0., paint::rgba(0, 0, 0, 0.4)),
                ]
            } else {
                vec![
                    css_shadow(0., 0., 0.5, paint::rgba(0, 0, 0, 0.08)),
                    css_shadow(1., 2., 0., paint::rgba(0, 0, 0, 0.08)),
                    css_shadow(2., 8., -2., paint::rgba(0, 0, 0, 0.06)),
                ]
            },
            line: theme.border,
            line_strong: if dark {
                paint::hex(0x3a3a3f)
            } else {
                paint::hex(0xd4d4d4)
            },
            chip: theme.surface,
            chip_hover: theme.subtle,
            fill: if dark {
                paint::hex(0x26262a)
            } else {
                paint::hex(0xf0f0f0)
            },
            ink: theme.ink,
            text: theme.muted,
            hover_text: theme.ink,
            focus: theme.focus,
            chip_shadow: if dark {
                None
            } else {
                Some(css_shadow(1., 2., 0., paint::rgba(0, 0, 0, 0.04)))
            },
        }
    }
}
