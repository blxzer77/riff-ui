use std::time::Duration;

use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint;
use crate::theme::{RiffTheme, ThemeMode, css_shadow};

pub(super) const DISABLED_OPACITY: f32 = 0.5;
pub(super) const OPTION_DISABLED_OPACITY: f32 = 0.4;
pub(super) const LEAD_DURATION: Duration = Duration::from_millis(270);
pub(super) const TRAIL_DURATION: Duration = Duration::from_millis(400);
pub(super) const COLOR_DURATION: Duration = Duration::from_millis(200);
pub(super) const PRESS_DURATION: Duration = Duration::from_millis(200);
pub(super) const PRESSED_SCALE: f32 = 0.97;

/// Height and spacing preset for [`super::SegmentedControl`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SegmentedControlSize {
    Sm,
    #[default]
    Md,
    Lg,
}

/// Visual style of [`super::SegmentedControl`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SegmentedControlVariant {
    /// Light gray track with a raised sliding pill (default).
    #[default]
    Tray,
    /// Text tabs over a hairline border with a sliding bottom bar.
    Underline,
}

/// Accessible role semantics of [`super::SegmentedControl`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SegmentedControlKind {
    #[default]
    Radio,
    Tabs,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SegMetrics {
    pub opt_h: Pixels,
    pub pad_x: Pixels,
    pub font_size: Pixels,
    pub outer_radius: Pixels,
    pub pad: Pixels,
    pub icon_size: Pixels,
    pub underline_gap: Pixels,
    pub count_size: Pixels,
    pub count_px: Pixels,
    pub count_fs: Pixels,
    pub badge_radius: Pixels,
}

impl SegMetrics {
    pub fn for_size(size: SegmentedControlSize, radius: f32, radius_sm: f32) -> Self {
        match size {
            SegmentedControlSize::Sm => Self {
                opt_h: px(26.),
                pad_x: px(10.),
                font_size: px(12.5),
                outer_radius: px((radius - 1.).max(0.)),
                pad: px(2.),
                icon_size: px(14.),
                underline_gap: px(16.),
                count_size: px(16.),
                count_px: px(4.),
                count_fs: px(10.5),
                badge_radius: px((radius_sm - 1.).max(0.)),
            },
            SegmentedControlSize::Md => Self {
                opt_h: px(30.),
                pad_x: px(12.),
                font_size: px(13.5),
                outer_radius: px(radius + 1.),
                pad: px(3.),
                icon_size: px(15.),
                underline_gap: px(20.),
                count_size: px(18.),
                count_px: px(5.),
                count_fs: px(11.),
                badge_radius: px((radius_sm - 1.).max(0.)),
            },
            SegmentedControlSize::Lg => Self {
                opt_h: px(36.),
                pad_x: px(16.),
                font_size: px(14.),
                outer_radius: px(radius + 3.),
                pad: px(4.),
                icon_size: px(16.),
                underline_gap: px(24.),
                count_size: px(18.),
                count_px: px(5.),
                count_fs: px(11.),
                badge_radius: px((radius_sm - 1.).max(0.)),
            },
        }
    }
}

#[derive(Clone)]
pub(super) struct SegLook {
    pub tray: Hsla,
    pub pill: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub soft: Hsla,
    pub count_bg: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub pill_shadows: Vec<BoxShadow>,
    pub focus: Hsla,
}

impl SegLook {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            tray: theme.subtle,
            pill: theme.surface,
            line: theme.border,
            ink: theme.ink,
            text: theme.ink,
            soft: theme.muted,
            count_bg: if dark {
                paint::rgba(255, 255, 255, 0.08)
            } else {
                paint::rgba(0, 0, 0, 0.06)
            },
            accent: theme.blue,
            accent_soft: theme.blue.opacity(if dark { 0.14 } else { 0.10 }),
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
            focus: theme.focus,
        }
    }
}
