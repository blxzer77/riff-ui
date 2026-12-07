use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint;
use crate::theme::{RiffTheme, ThemeMode};

pub(super) const FONT_SIZE: Pixels = px(13.5);
pub(super) const LINE_HEIGHT: Pixels = px(20.);
pub(super) const ITEM_GAP: Pixels = px(6.);
pub(super) const ICON_SIZE: Pixels = px(14.);
pub(super) const LABEL_MAX_WIDTH: Pixels = px(200.);
pub(super) const SEP_MIN_WIDTH: Pixels = px(20.);
pub(super) const SEP_PAD_X: Pixels = px(2.);
pub(super) const MORE_WIDTH: Pixels = px(26.);
pub(super) const MORE_HEIGHT: Pixels = px(22.);
pub(super) const MORE_ICON_SIZE: Pixels = px(16.);

pub(super) const MENU_MIN_WIDTH: Pixels = px(180.);
pub(super) const MENU_MAX_WIDTH: Pixels = px(320.);
pub(super) const MENU_PADDING: Pixels = px(5.);
pub(super) const MENU_GAP: Pixels = px(1.);
pub(super) const MENU_OFFSET: Pixels = px(6.);
pub(super) const MENU_ITEM_MIN_HEIGHT: Pixels = px(34.);
pub(super) const MENU_ITEM_GAP: Pixels = px(9.);
pub(super) const MENU_ITEM_PAD_X: Pixels = px(10.);
pub(super) const MENU_DEPTH_INDENT: Pixels = px(12.);
pub(super) const MENU_ICON_SIZE: Pixels = px(16.);

#[derive(Clone, Debug)]
pub(super) struct Look {
    pub ink: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub wash: Hsla,
    pub surface: Hsla,
    pub text: Hsla,
    pub icon: Hsla,
    pub glow: Hsla,
    pub shadow: Vec<BoxShadow>,
    pub focus: Hsla,
    pub radius: Pixels,
    pub menu_radius: Pixels,
    pub menu_item_radius: Pixels,
}

impl Look {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            ink: theme.ink,
            muted: theme.muted,
            faint: theme.placeholder,
            wash: if dark {
                paint::rgba(255, 255, 255, 0.06)
            } else {
                paint::hex(0xf0f0f0)
            },
            surface: theme.overlay,
            text: theme.ink,
            icon: theme.muted,
            glow: if dark {
                paint::hex(0x26262a)
            } else {
                paint::hex(0xf4f4f5)
            },
            shadow: theme.shadow_popover.clone(),
            focus: theme.focus,
            radius: theme.radius_sm + px(1.),
            menu_radius: theme.radius_lg + px(4.),
            menu_item_radius: theme.radius_sm + px(4.),
        }
    }
}
