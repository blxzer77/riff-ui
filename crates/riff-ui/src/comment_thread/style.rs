use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::{hex, mix, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const MAX_WIDTH: Pixels = px(420.);
pub(crate) const HEAD_MIN_HEIGHT: Pixels = px(46.);
pub(crate) const ICON_BTN_SIZE: Pixels = px(28.);
pub(crate) const AVATAR_SIZE: Pixels = px(24.);
pub(crate) const STATUS_BTN_HEIGHT: Pixels = px(26.);
pub(crate) const CHECK_BADGE_SIZE: Pixels = px(16.);
pub(crate) const SCROLL_MAX_HEIGHT: Pixels = px(340.);
pub(crate) const INPUT_HEIGHT: Pixels = px(32.);
pub(crate) const SEND_SIZE: Pixels = px(30.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub subtle: Hsla,
    pub accent_text: Hsla,
    pub ok: Hsla,
    pub border: Hsla,
    pub hover: Hsla,
    pub row_hover: Hsla,
    pub initials_bg: Hsla,
    pub dot: Hsla,
    pub avatar_ring: Hsla,
    pub send_top: Hsla,
    pub send_bot: Hsla,
    pub send_fg: Hsla,
    pub focus: Hsla,
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub icon_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub send_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let ring = |color: Hsla| BoxShadow {
            color,
            offset: gpui_kit::point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: false,
        };

        let card_shadow = if dark {
            vec![css_shadow(1., 2., 0., rgba(0, 0, 0, 0.4))]
        } else {
            vec![css_shadow(1., 2., 0., rgba(0, 0, 0, 0.06))]
        };

        let send_shadow = if dark {
            vec![
                ring(rgba(0, 0, 0, 0.6)),
                css_shadow(2., 4., 0., rgba(0, 0, 0, 0.35)),
            ]
        } else {
            vec![
                ring(hex(0x0d0d0d)),
                css_shadow(2., 4., 0., rgba(0, 0, 0, 0.10)),
            ]
        };

        Self {
            tray: theme.subtle,
            card: theme.surface,
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            subtle: theme.placeholder,
            accent_text: if dark { theme.info } else { theme.blue },
            ok: if dark { hex(0x1e8a4f) } else { theme.success },
            border: theme.border,
            hover: theme.subtle,
            row_hover: theme.subtle,
            initials_bg: if dark {
                mix(Hsla::transparent_black(), theme.blue, 0.16)
            } else {
                hex(0xeef7ff)
            },
            dot: if dark {
                rgba(255, 255, 255, 0.14)
            } else {
                hex(0xd4d4d4)
            },
            avatar_ring: if dark {
                rgba(255, 255, 255, 0.08)
            } else {
                rgba(0, 0, 0, 0.06)
            },
            send_top: if dark { hex(0xf4f4f5) } else { hex(0x323137) },
            send_bot: if dark { hex(0xe4e4e7) } else { hex(0x201e25) },
            send_fg: if dark { hex(0x121213) } else { hex(0xffffff) },
            focus: theme.focus,
            // calc(var(--riff-radius-lg) + 6px) = 16px
            tray_radius: theme.radius_lg + px(6.),
            // var(--riff-radius-lg) = 10px
            card_radius: theme.radius_lg,
            // calc(var(--riff-radius-sm) + 1px) = 6px
            icon_radius: theme.radius_sm + px(1.),
            card_shadow,
            send_shadow,
        }
    }
}
