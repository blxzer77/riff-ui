use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::{hex, mix, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const MAX_WIDTH: Pixels = px(400.);
pub(crate) const HEAD_MIN_HEIGHT: Pixels = px(46.);
pub(crate) const ICON_BTN_SIZE: Pixels = px(28.);
pub(crate) const TAB_HEIGHT: Pixels = px(30.);
pub(crate) const AVATAR_SIZE: Pixels = px(22.);
pub(crate) const RESOLVE_SIZE: Pixels = px(24.);
pub(crate) const SEND_SIZE: Pixels = px(30.);
pub(crate) const INPUT_HEIGHT: Pixels = px(32.);
pub(crate) const LIST_MAX_HEIGHT: Pixels = px(360.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub line: Hsla,
    pub border: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub placeholder: Hsla,
    pub accent_text: Hsla,
    pub ok: Hsla,
    pub ok_soft: Hsla,
    pub ok_tag: Hsla,
    pub hover: Hsla,
    pub tab: Hsla,
    pub tab_on: Hsla,
    pub menu: Hsla,
    pub menu_hover: Hsla,
    pub btn: Hsla,
    pub btn_hover: Hsla,
    pub initials_bg: Hsla,
    pub track: Hsla,
    pub strike: Hsla,
    pub on_ink: Hsla,
    pub send_top: Hsla,
    pub send_bot: Hsla,
    pub send_fg: Hsla,
    pub focus: Hsla,
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub icon_radius: Pixels,
    pub tab_radius: Pixels,
    pub menu_radius: Pixels,
    pub resolve_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub tab_on_shadow: Vec<BoxShadow>,
    pub menu_shadow: Vec<BoxShadow>,
    pub send_shadow: Vec<BoxShadow>,
    pub badge_ring_color: Hsla,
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

        let tab_on_shadow = vec![
            ring(theme.border),
            css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
        ];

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
            line: theme.border,
            border: theme.border,
            ink: theme.ink,
            text: theme.muted,
            muted: theme.muted,
            placeholder: theme.placeholder,
            accent_text: if dark { theme.info } else { theme.blue },
            ok: if dark { hex(0x3fb971) } else { theme.success },
            ok_soft: if dark {
                mix(Hsla::transparent_black(), theme.green, 0.14)
            } else {
                hex(0xf3faf6)
            },
            ok_tag: if dark {
                mix(Hsla::transparent_black(), theme.green, 0.16)
            } else {
                mix(Hsla::transparent_black(), theme.green, 0.10)
            },
            hover: theme.subtle,
            tab: theme.subtle,
            tab_on: if dark { hex(0x38383c) } else { hex(0xffffff) },
            menu: theme.overlay,
            menu_hover: theme.subtle,
            btn: theme.subtle,
            btn_hover: if dark { hex(0x313135) } else { hex(0xebebeb) },
            initials_bg: if dark {
                mix(Hsla::transparent_black(), theme.blue, 0.16)
            } else {
                hex(0xeef7ff)
            },
            track: if dark {
                rgba(255, 255, 255, 0.14)
            } else {
                hex(0xd4d4d4)
            },
            strike: if dark { hex(0x6b6b70) } else { hex(0xc4c4c4) },
            on_ink: if dark { hex(0x121213) } else { hex(0xffffff) },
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
            // calc(var(--riff-radius) - 1px) = 6px
            tab_radius: (theme.radius - px(1.)).max(px(0.)),
            // calc(var(--riff-radius-lg) - 4px) = 6px
            menu_radius: (theme.radius_lg - px(4.)).max(px(0.)),
            // var(--riff-radius-sm) = 5px
            resolve_radius: theme.radius_sm,
            card_shadow,
            tab_on_shadow,
            menu_shadow: theme.shadow_popover.clone(),
            send_shadow,
            badge_ring_color: theme.surface,
        }
    }
}
