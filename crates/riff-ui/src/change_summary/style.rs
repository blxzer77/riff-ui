use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, mix, rgba};
use crate::theme::RiffTheme;

pub(crate) const MAX_WIDTH: Pixels = px(480.);
pub(crate) const NARROW_BP: Pixels = px(400.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub row_hover: Hsla,
    pub good_bg: Hsla,
    pub good_fg: Hsla,
    pub bad_bg: Hsla,
    pub bad_fg: Hsla,
    pub neutral_bg: Hsla,
    pub neutral_fg: Hsla,
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let card_shadow = if dark {
            theme.shadow_card.clone()
        } else {
            vec![BoxShadow {
                color: rgba(0, 0, 0, 0.06),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
                inset: false,
            }]
        };

        Self {
            tray: theme.subtle,
            card: theme.surface,
            line: theme.border,
            ink: theme.ink,
            muted: theme.muted,
            accent: theme.blue,
            row_hover: theme.subtle,
            good_bg: if dark {
                mix(Hsla::transparent_black(), theme.green, 0.18)
            } else {
                hex(0xeef9f3)
            },
            good_fg: if dark { hex(0x41bd74) } else { theme.success },
            bad_bg: if dark {
                mix(Hsla::transparent_black(), theme.red, 0.16)
            } else {
                hex(0xfff0f0)
            },
            bad_fg: theme.red,
            neutral_bg: theme.subtle,
            neutral_fg: theme.muted,
            tray_radius: theme.radius_lg + px(6.),
            card_radius: theme.radius_lg,
            card_shadow,
        }
    }
}
