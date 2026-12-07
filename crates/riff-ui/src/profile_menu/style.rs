//! Visual tokens and geometry for [`crate::profile_menu`], matching
//! `riff-uiux`'s `profile-menu.tsx` CSS.

use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const MAX_WIDTH: Pixels = px(320.);
pub(crate) const TRAY_PAD: Pixels = px(6.);

pub(crate) const CARD_PAD_TOP: Pixels = px(16.);
pub(crate) const CARD_PAD_X: Pixels = px(8.);
pub(crate) const CARD_PAD_BOTTOM: Pixels = px(8.);

pub(crate) const USER_GAP: Pixels = px(14.);
pub(crate) const USER_PAD_X: Pixels = px(10.);
pub(crate) const USER_PAD_BOTTOM: Pixels = px(12.);
pub(crate) const AVATAR_SIZE: Pixels = px(42.);

pub(crate) const NAME_FONT_SIZE: Pixels = px(15.);
pub(crate) const NAME_LINE_HEIGHT: Pixels = px(22.);
pub(crate) const EMAIL_FONT_SIZE: Pixels = px(13.);
pub(crate) const EMAIL_LINE_HEIGHT: Pixels = px(20.);

pub(crate) const ITEMS_GAP: Pixels = px(2.);
pub(crate) const ITEMS_MAX_HEIGHT: Pixels = px(380.);

pub(crate) const ITEM_HEIGHT: Pixels = px(36.);
pub(crate) const ITEM_PAD_X: Pixels = px(12.);
pub(crate) const ITEM_GAP: Pixels = px(12.);
pub(crate) const ITEM_ICON_SIZE: Pixels = px(20.);
pub(crate) const ITEM_FONT_SIZE: Pixels = px(14.);
pub(crate) const ITEM_LINE_HEIGHT: Pixels = px(20.);

pub(crate) const BADGE_PAD_Y: Pixels = px(2.);
pub(crate) const BADGE_PAD_X: Pixels = px(8.);
pub(crate) const BADGE_FONT_SIZE: Pixels = px(12.);
pub(crate) const BADGE_LINE_HEIGHT: Pixels = px(18.);

pub(crate) const SETUP_PAD_TOP: Pixels = px(10.);
pub(crate) const SETUP_PAD_X: Pixels = px(18.);
pub(crate) const SETUP_PAD_BOTTOM: Pixels = px(12.);
pub(crate) const SETUP_HEAD_FONT_SIZE: Pixels = px(13.);
pub(crate) const SETUP_HEAD_LINE_HEIGHT: Pixels = px(18.);

pub(crate) const TRACK_HEIGHT: Pixels = px(4.);
pub(crate) const TRACK_MARGIN_TOP: Pixels = px(7.);
pub(crate) const TRACK_RADIUS: Pixels = px(2.);

pub(crate) const NEXT_MARGIN_TOP: Pixels = px(6.);
pub(crate) const NEXT_MARGIN_X: Pixels = px(-8.);
pub(crate) const NEXT_PAD_Y: Pixels = px(3.);
pub(crate) const NEXT_PAD_X: Pixels = px(8.);
pub(crate) const NEXT_GAP: Pixels = px(8.);
pub(crate) const NEXT_FONT_SIZE: Pixels = px(13.);
pub(crate) const NEXT_LINE_HEIGHT: Pixels = px(20.);
pub(crate) const NEXT_ARROW_SIZE: Pixels = px(14.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub tray_radius: Pixels,
    pub card: Hsla,
    pub card_border: Hsla,
    pub card_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub icon: Hsla,
    pub hover: Hsla,
    pub active: Hsla,
    pub fill: Hsla,
    pub avatar_tint: Hsla,
    pub badge_fg: Hsla,
    pub badge_bg: Hsla,
    pub track_bg: Hsla,
    pub item_radius: Pixels,
    pub next_radius: Pixels,
    pub next_hover: Hsla,
}

impl Look {
    pub(crate) fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        Self {
            tray: if dark { hex(0x161618) } else { hex(0xf0f0f0) },
            tray_radius: theme.radius_lg + px(6.),
            card: theme.overlay,
            card_border: theme.border,
            card_radius: theme.radius_lg,
            card_shadow: vec![css_shadow(
                1.,
                2.,
                0.,
                rgba(0, 0, 0, if dark { 0.4 } else { 0.06 }),
            )],
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            icon: theme.muted,
            hover: theme.subtle,
            active: if dark { hex(0x313135) } else { hex(0xefefef) },
            fill: theme.blue,
            avatar_tint: if dark { theme.info } else { theme.blue },
            badge_fg: if dark { theme.danger } else { hex(0xe12a1d) },
            badge_bg: if dark {
                theme.red.opacity(0.16)
            } else {
                hex(0xfff0f3)
            },
            track_bg: if dark {
                rgba(255, 255, 255, 0.1)
            } else {
                rgba(0, 0, 0, 0.07)
            },
            item_radius: theme.radius_sm + px(5.),
            next_radius: theme.radius_sm + px(1.),
            next_hover: theme.subtle,
        }
    }
}
