use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, mix, rgba};
use crate::theme::RiffTheme;

pub(crate) const MAX_WIDTH: Pixels = px(440.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub accent_text: Hsla,
    pub ok: Hsla,
    pub amber: Hsla,
    pub border: Hsla,
    pub head_hover: Hsla,
    pub pill_bg: Hsla,
    pub pill_fg: Hsla,
    pub bar_off: Hsla,
    pub bar_zero: Hsla,
    pub btn_bg: Hsla,
    pub btn_hover: Hsla,
    pub primary_top: Hsla,
    pub primary_bot: Hsla,
    pub primary_hover_top: Hsla,
    pub primary_hover_bot: Hsla,
    pub primary_fg: Hsla,
    pub menu_bg: Hsla,
    pub option_hover: Hsla,
    pub option_on: Hsla,
    pub tag_bg: Hsla,
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub head_radius: Pixels,
    pub btn_radius: Pixels,
    pub menu_radius: Pixels,
    pub option_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub btn_shadow: Vec<BoxShadow>,
    pub primary_shadow: Vec<BoxShadow>,
    pub menu_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let ring = |color: Hsla| BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: false,
        };

        let card_shadow = vec![BoxShadow {
            color: rgba(0, 0, 0, if dark { 0.40 } else { 0.06 }),
            offset: point(px(0.), px(1.)),
            blur_radius: px(2.),
            spread_radius: px(0.),
            inset: false,
        }];

        let btn_shadow = vec![
            ring(theme.border),
            BoxShadow {
                color: rgba(0, 0, 0, 0.04),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
                inset: false,
            },
        ];

        let primary_shadow = if dark {
            vec![
                ring(rgba(0, 0, 0, 0.60)),
                BoxShadow {
                    color: rgba(0, 0, 0, 0.35),
                    offset: point(px(0.), px(2.)),
                    blur_radius: px(4.),
                    spread_radius: px(0.),
                    inset: false,
                },
                BoxShadow {
                    color: hex(0xffffff),
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(0.),
                    spread_radius: px(0.),
                    inset: true,
                },
            ]
        } else {
            vec![
                ring(hex(0x0d0d0d)),
                BoxShadow {
                    color: rgba(0, 0, 0, 0.10),
                    offset: point(px(0.), px(2.)),
                    blur_radius: px(4.),
                    spread_radius: px(0.),
                    inset: false,
                },
                BoxShadow {
                    color: rgba(255, 255, 255, 0.12),
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(0.),
                    spread_radius: px(0.),
                    inset: true,
                },
            ]
        };

        Self {
            tray: theme.subtle,
            card: theme.surface,
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            accent: theme.blue,
            accent_text: if dark { theme.info } else { theme.blue },
            ok: if dark { hex(0x3fb971) } else { theme.success },
            amber: theme.amber,
            border: theme.border,
            head_hover: theme.subtle,
            pill_bg: if dark {
                mix(Hsla::transparent_black(), theme.purple, 0.18)
            } else {
                hex(0xf4f0ff)
            },
            pill_fg: theme.purple,
            bar_off: if dark {
                rgba(255, 255, 255, 0.14)
            } else {
                hex(0xd4d4d4)
            },
            bar_zero: hex(0x8f8f8f),
            btn_bg: theme.surface,
            btn_hover: if dark { hex(0x313135) } else { hex(0xf7f7f7) },
            primary_top: if dark { hex(0xf4f4f5) } else { hex(0x323137) },
            primary_bot: if dark { hex(0xe4e4e7) } else { hex(0x201e25) },
            primary_hover_top: if dark { hex(0xffffff) } else { hex(0x3b3a41) },
            primary_hover_bot: if dark { hex(0xececef) } else { hex(0x26242b) },
            primary_fg: if dark { hex(0x121213) } else { hex(0xffffff) },
            menu_bg: theme.overlay,
            option_hover: theme.subtle,
            option_on: if dark {
                mix(Hsla::transparent_black(), theme.blue, 0.16)
            } else {
                hex(0xf5f8ff)
            },
            tag_bg: if dark {
                mix(Hsla::transparent_black(), theme.blue, 0.16)
            } else {
                hex(0xeef7ff)
            },
            tray_radius: theme.radius_lg + px(6.),
            card_radius: theme.radius_lg,
            head_radius: (theme.radius_lg - px(4.)).max(px(0.)),
            btn_radius: theme.radius,
            menu_radius: (theme.radius_lg - px(4.)).max(px(0.)),
            option_radius: theme.radius_sm + px(1.),
            card_shadow,
            btn_shadow,
            primary_shadow,
            menu_shadow: theme.shadow_popover.clone(),
        }
    }
}
