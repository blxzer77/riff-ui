use std::time::Duration;

use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint;
use crate::theme::{RiffTheme, ThemeMode, css_shadow};

pub(super) const AREA_HEIGHT: Pixels = px(152.);
pub(super) const PANEL_WIDTH: Pixels = px(236.);
pub(super) const SLIDER_HEIGHT: Pixels = px(12.);
pub(super) const PRESET_SIZE: Pixels = px(22.);
pub(super) const DRIFT: Pixels = px(4.);
pub(super) const VIEWPORT_MARGIN: Pixels = px(8.);
pub(super) const ENTER_DURATION: Duration = Duration::from_millis(220);

/// Button height preset for [`super::ColorPicker`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ColorPickerSize {
    Sm,
    #[default]
    Md,
}

#[derive(Clone, Copy)]
pub(super) struct ColorTriggerMetrics {
    pub height: Pixels,
    pub pad_left: Pixels,
    pub pad_right: Pixels,
    pub swatch: Pixels,
    pub swatch_radius: Pixels,
    pub radius: Pixels,
}

impl ColorTriggerMetrics {
    pub fn for_size(size: ColorPickerSize, theme: &RiffTheme) -> Self {
        match size {
            ColorPickerSize::Sm => Self {
                height: px(28.),
                pad_left: px(6.),
                pad_right: px(10.),
                swatch: px(16.),
                swatch_radius: px(5.),
                radius: theme.radius - px(1.),
            },
            ColorPickerSize::Md => Self {
                height: px(32.),
                pad_left: px(8.),
                pad_right: px(12.),
                swatch: px(18.),
                swatch_radius: px(6.),
                radius: theme.radius,
            },
        }
    }
}

#[derive(Clone)]
pub(super) struct ColorPickerLook {
    pub strong: Hsla,
    pub muted: Hsla,
    pub surface: Hsla,
    pub overlay: Hsla,
    pub hairline: Hsla,
    pub checker_dark: Hsla,
    pub checker_light: Hsla,
    pub line: Hsla,
    pub line_hover: Hsla,
    pub line_focus: Hsla,
    pub danger_edge: Hsla,
    pub focus: Hsla,
    pub pop_shadows: Vec<BoxShadow>,
}

impl ColorPickerLook {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            strong: theme.ink,
            muted: theme.muted,
            surface: theme.surface,
            overlay: theme.overlay,
            hairline: if dark {
                paint::rgba(255, 255, 255, 0.14)
            } else {
                paint::rgba(0, 0, 0, 0.08)
            },
            checker_dark: paint::hex(0xe6e6e6),
            checker_light: paint::hex(0xffffff),
            line: theme.border,
            line_hover: theme.border_strong,
            line_focus: if dark {
                paint::hex(0x4e4e55)
            } else {
                paint::hex(0xb4b4bb)
            },
            danger_edge: paint::hex(0xf04438),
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
