use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, mix, rgba};
use crate::theme::RiffTheme;

pub(crate) const COL_MIN_WIDTH: Pixels = px(224.);
pub(crate) const PAGE_SIZE: usize = 50;

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub surface: Hsla,
    pub tray: Hsla,
    pub card: Hsla,
    pub overlay: Hsla,
    pub line: Hsla,
    pub border_strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub placeholder: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub accent_ring: Hsla,
    pub hover: Hsla,
    pub star_on: Hsla,
    pub prio_on: Hsla,
    pub prio_off: Hsla,
    pub ring_track: Hsla,
    pub ring_fill: Hsla,
    pub soon_text: Hsla,
    pub soon_icon: Hsla,
    pub late_text: Hsla,
    pub late_bg: Hsla,
    pub late_ring: Hsla,
    pub late_icon: Hsla,
    pub danger: Hsla,
    pub danger_hover: Hsla,
    pub scrim: Hsla,
    pub outer_radius: Pixels,
    pub col_radius: Pixels,
    pub card_radius: Pixels,
    pub menu_radius: Pixels,
    pub search_radius: Pixels,
    pub chip_radius: Pixels,
    pub icon_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub card_hover_shadow: Vec<BoxShadow>,
    pub popover_shadow: Vec<BoxShadow>,
    pub panel_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let accent = if dark { theme.info } else { theme.blue };
        let danger = if dark { hex(0xff6b5f) } else { theme.red };
        let late_pink = if dark { hex(0xf06db5) } else { theme.pink };

        let card_hover_line = if dark {
            rgba(255, 255, 255, 0.14)
        } else {
            hex(0xdcdcdc)
        };
        let card_hover_shadow = vec![
            BoxShadow {
                color: card_hover_line,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.),
                inset: false,
            },
            BoxShadow {
                color: rgba(0, 0, 0, if dark { 0.5 } else { 0.14 }),
                offset: point(px(0.), px(6.)),
                blur_radius: px(16.),
                spread_radius: px(-8.),
                inset: false,
            },
        ];

        Self {
            surface: theme.surface,
            tray: theme.subtle,
            card: theme.surface,
            overlay: theme.overlay,
            line: theme.border,
            border_strong: theme.border_strong,
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            placeholder: theme.placeholder,
            accent,
            accent_soft: if dark {
                mix(Hsla::transparent_black(), theme.blue, 0.16)
            } else {
                hex(0xeef7ff)
            },
            accent_ring: if dark {
                mix(Hsla::transparent_black(), theme.blue, 0.45)
            } else {
                hex(0xcde9ff)
            },
            hover: theme.subtle,
            star_on: hex(0xe8b000),
            prio_on: if dark { hex(0xc4c4c4) } else { hex(0x525252) },
            prio_off: if dark { hex(0x4a4a4f) } else { hex(0xd4d4d4) },
            ring_track: if dark {
                rgba(255, 255, 255, 0.14)
            } else {
                hex(0xe0e0e0)
            },
            ring_fill: hex(0x2f6bff),
            soon_text: if dark { theme.amber } else { theme.warning },
            soon_icon: theme.amber,
            late_text: if dark { late_pink } else { hex(0xc21f78) },
            late_bg: if dark {
                mix(Hsla::transparent_black(), late_pink, 0.14)
            } else {
                hex(0xfff5f9)
            },
            late_ring: if dark {
                mix(Hsla::transparent_black(), late_pink, 0.28)
            } else {
                hex(0xfce1f0)
            },
            late_icon: late_pink,
            danger,
            danger_hover: if dark {
                mix(Hsla::transparent_black(), danger, 0.14)
            } else {
                hex(0xfff1f1)
            },
            scrim: if dark {
                rgba(0, 0, 0, 0.4)
            } else {
                rgba(23, 23, 23, 0.08)
            },
            outer_radius: theme.radius_lg + px(4.),
            col_radius: theme.radius_lg,
            card_radius: (theme.radius_lg - px(4.)).max(px(4.)),
            menu_radius: (theme.radius_lg - px(4.)).max(px(4.)),
            search_radius: (theme.radius - px(1.)).max(px(2.)),
            chip_radius: theme.radius_sm,
            icon_radius: theme.radius_sm + px(1.),
            card_shadow: theme.shadow_card.clone(),
            card_hover_shadow,
            popover_shadow: theme.shadow_popover.clone(),
            panel_shadow: theme.shadow_popover.clone(),
        }
    }
}
