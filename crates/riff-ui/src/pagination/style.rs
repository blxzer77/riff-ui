use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint;
use crate::theme::{RiffTheme, ThemeMode, css_shadow};

pub(super) const HEIGHT: Pixels = px(32.);
pub(super) const FONT_SIZE: Pixels = px(13.5);
pub(super) const LINE_HEIGHT: Pixels = px(20.);
pub(super) const ROW_GAP_X: Pixels = px(16.);
pub(super) const ROW_GAP_Y: Pixels = px(8.);
pub(super) const INFO_GAP: Pixels = px(16.);
pub(super) const SIZE_GAP: Pixels = px(8.);
pub(super) const PAGES_GAP: Pixels = px(4.);
pub(super) const GAP_MIN_WIDTH: Pixels = px(20.);
pub(super) const STEP_ICON_SIZE: Pixels = px(16.);
pub(super) const SELECT_ICON_SIZE: Pixels = px(14.);

#[derive(Clone, Debug)]
pub(super) struct Look {
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub wash: Hsla,
    pub active: Hsla,
    pub surface: Hsla,
    pub surface_hover: Hsla,
    pub line: Hsla,
    pub shadow: BoxShadow,
    pub focus: Hsla,
    pub radius: Pixels,
    pub menu_radius: Pixels,
    pub menu_item_radius: Pixels,
    pub menu_shadow: Vec<BoxShadow>,
    pub overlay: Hsla,
}

impl Look {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            ink: theme.ink,
            text: if dark {
                paint::hex(0xd4d4d8)
            } else {
                paint::hex(0x404040)
            },
            muted: theme.muted,
            faint: theme.placeholder,
            wash: if dark {
                paint::rgba(255, 255, 255, 0.06)
            } else {
                paint::hex(0xf0f0f0)
            },
            active: theme.subtle,
            surface: theme.surface,
            surface_hover: if dark {
                paint::hex(0x2a2a2d)
            } else {
                paint::hex(0xfafafa)
            },
            line: theme.border,
            shadow: css_shadow(
                1.,
                2.,
                0.,
                paint::rgba(0, 0, 0, if dark { 0.4 } else { 0.06 }),
            ),
            focus: theme.focus,
            // CSS: calc(var(--riff-radius, 12px) - 2px) -> 7 - 2 = 5px
            radius: theme.radius - px(2.),
            menu_radius: theme.radius_lg + px(2.),
            menu_item_radius: theme.radius_sm + px(2.),
            menu_shadow: theme.shadow_popover.clone(),
            overlay: theme.overlay,
        }
    }
}
