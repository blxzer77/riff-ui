use std::time::Duration;

use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint;
use crate::theme::{RiffTheme, ThemeMode, css_shadow};

pub(super) const ROW_GAP: Pixels = px(7.);
pub(super) const DRIFT: Pixels = px(4.);
pub(super) const VIEWPORT_MARGIN: Pixels = px(8.);
pub(super) const MENU_MIN_WIDTH: Pixels = px(180.);
pub(super) const MENU_MAX_HEIGHT: Pixels = px(288.);
pub(super) const MENU_RADIUS: Pixels = px(14.);
pub(super) const MENU_PADDING: Pixels = px(5.);
pub(super) const OPTION_MIN_HEIGHT: Pixels = px(34.);
pub(super) const OPTION_RADIUS: Pixels = px(9.);
pub(super) const GLOW_DURATION: Duration = Duration::from_millis(180);
pub(super) const ENTER_DURATION: Duration = Duration::from_millis(200);

/// Height and font preset for [`super::Select`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SelectSize {
    Sm,
    #[default]
    Md,
    Lg,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SelectMetrics {
    pub height: Pixels,
    pub pad_left: Pixels,
    pub pad_right: Pixels,
    pub font_size: Pixels,
    pub radius: Pixels,
}

impl SelectMetrics {
    pub fn for_size(size: SelectSize, riff_radius: f32) -> Self {
        match size {
            SelectSize::Sm => Self {
                height: px(32.),
                pad_left: px(10.),
                pad_right: px(8.),
                font_size: px(13.),
                radius: px((riff_radius - 1.).max(0.)),
            },
            SelectSize::Md => Self {
                height: px(36.),
                pad_left: px(12.),
                pad_right: px(10.),
                font_size: px(13.5),
                radius: px(riff_radius),
            },
            SelectSize::Lg => Self {
                height: px(40.),
                pad_left: px(14.),
                pad_right: px(12.),
                font_size: px(14.),
                radius: px(riff_radius + 2.),
            },
        }
    }
}

#[derive(Clone)]
pub(super) struct SelectLook {
    pub menu: Hsla,
    pub glow: Hsla,
    pub menu_shadows: Vec<BoxShadow>,
}

impl SelectLook {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            menu: theme.surface,
            glow: if dark {
                paint::hex(0x26262a)
            } else {
                paint::hex(0xf4f4f5)
            },
            menu_shadows: if dark {
                vec![
                    css_shadow(0., 0., 1., paint::rgba(255, 255, 255, 0.06)),
                    css_shadow(18., 40., -12., paint::rgba(0, 0, 0, 0.6)),
                ]
            } else {
                vec![
                    css_shadow(0., 0., 1., paint::rgba(0, 0, 0, 0.06)),
                    css_shadow(18., 40., -12., paint::rgba(0, 0, 0, 0.18)),
                    css_shadow(4., 12., -4., paint::rgba(0, 0, 0, 0.06)),
                ]
            },
        }
    }
}
