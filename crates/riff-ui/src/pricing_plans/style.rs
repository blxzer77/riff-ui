use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, mix, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const NARROW_BP: Pixels = px(828.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub page: Hsla,
    pub card: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub wash: Hsla,
    pub switch_bg: Hsla,
    pub thumb: Hsla,
    pub accent_soft: Hsla,
    pub accent_text: Hsla,
    pub featured_border: Hsla,
    pub primary: Hsla,
    pub on_primary: Hsla,
    pub tile: Hsla,
    pub tile_ring: Hsla,
    pub tile_filled_ring: Hsla,
    pub switch_radius: Pixels,
    pub thumb_radius: Pixels,
    pub card_radius: Pixels,
    pub cta_radius: Pixels,
    pub thumb_shadow: Vec<BoxShadow>,
    pub featured_shadow: Vec<BoxShadow>,
    pub cta_shadow: Vec<BoxShadow>,
}

fn ring_shadow(color: Hsla, spread: f32) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(spread),
        inset: false,
    }
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let transparent = Hsla::transparent_black();

        let thumb_shadow = if dark {
            vec![
                ring_shadow(rgba(255, 255, 255, 0.08), 1.),
                css_shadow(1., 3., 0., rgba(0, 0, 0, 0.45)),
            ]
        } else {
            vec![
                ring_shadow(rgba(23, 23, 23, 0.06), 1.),
                css_shadow(1., 3., 0., rgba(23, 23, 23, 0.10)),
            ]
        };

        let featured_shadow = vec![ring_shadow(
            mix(transparent, theme.blue, if dark { 0.14 } else { 0.06 }),
            3.,
        )];

        let cta_shadow = vec![
            ring_shadow(theme.primary, 1.),
            css_shadow(
                1.,
                3.,
                0.,
                if dark {
                    rgba(0, 0, 0, 0.60)
                } else {
                    rgba(23, 23, 23, 0.08)
                },
            ),
        ];

        Self {
            dark,
            page: theme.subtle,
            card: theme.surface,
            line: theme.border,
            ink: theme.ink,
            text: theme.muted,
            muted: theme.muted,
            faint: theme.placeholder,
            wash: theme.subtle,
            switch_bg: if dark {
                rgba(255, 255, 255, 0.06)
            } else {
                hex(0xebebeb)
            },
            thumb: if dark { hex(0x313135) } else { hex(0xffffff) },
            accent_soft: if dark {
                mix(transparent, theme.blue, 0.16)
            } else {
                hex(0xeef7ff)
            },
            accent_text: theme.blue,
            featured_border: mix(transparent, theme.blue, if dark { 0.42 } else { 0.28 }),
            primary: theme.primary,
            on_primary: theme.on_primary,
            tile: if dark { hex(0x2a2a2d) } else { hex(0xffffff) },
            tile_ring: if dark {
                rgba(255, 255, 255, 0.10)
            } else {
                rgba(0, 0, 0, 0.08)
            },
            tile_filled_ring: rgba(255, 255, 255, 0.14),
            switch_radius: theme.radius,
            thumb_radius: (theme.radius - px(2.)).max(px(2.)),
            card_radius: (theme.radius_lg - px(2.)).max(px(4.)),
            cta_radius: (theme.radius - px(2.)).max(px(2.)),
            thumb_shadow,
            featured_shadow,
            cta_shadow,
        }
    }
}
