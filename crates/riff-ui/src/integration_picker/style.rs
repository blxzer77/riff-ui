use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const MAX_WIDTH: Pixels = px(640.);
pub(crate) const NARROW_BP: Pixels = px(560.);
pub(crate) const COMPACT_BP: Pixels = px(400.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub tray: Hsla,
    pub card: Hsla,
    pub soft: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub hover: Hsla,
    pub accent: Hsla,
    pub switch_off: Hsla,
    pub ring_line: Hsla,
    pub app_tile_ring: Hsla,
    pub light_tile_bg: Hsla,
    pub light_tile_ring: Hsla,
    pub ink_tile_bg: Hsla,
    pub ink_tile_fg: Hsla,
    pub brand_tile_ring: Hsla,
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub item_radius: Pixels,
    pub art_radius: Pixels,
    pub btn_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub tile_shadow: Vec<BoxShadow>,
    pub thumb_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let tile_shadow = vec![css_shadow(
            if dark { 14. } else { 12. },
            if dark { 16. } else { 14. },
            -10.,
            rgba(0, 0, 0, if dark { 0.6 } else { 0.18 }),
        )];
        let thumb_shadow = vec![BoxShadow {
            color: rgba(0, 0, 0, if dark { 0.45 } else { 0.16 }),
            offset: point(px(0.), px(1.)),
            blur_radius: px(1.),
            spread_radius: px(0.),
            inset: false,
        }];

        Self {
            dark,
            tray: theme.subtle,
            card: theme.surface,
            soft: theme.subtle,
            line: theme.border,
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            faint: theme.placeholder,
            hover: if dark { hex(0x26262a) } else { hex(0xf0f0f1) },
            accent: theme.blue,
            switch_off: if dark { hex(0x3a3a3f) } else { hex(0xd9d9d9) },
            ring_line: if dark {
                rgba(255, 255, 255, 0.07)
            } else {
                rgba(0, 0, 0, 0.06)
            },
            app_tile_ring: rgba(255, 255, 255, if dark { 0.14 } else { 0.08 }),
            light_tile_bg: if dark { hex(0x26262a) } else { hex(0xffffff) },
            light_tile_ring: if dark {
                rgba(255, 255, 255, 0.10)
            } else {
                rgba(0, 0, 0, 0.09)
            },
            ink_tile_bg: if dark { hex(0xf4f4f5) } else { hex(0x000000) },
            ink_tile_fg: if dark { hex(0x111113) } else { hex(0xffffff) },
            brand_tile_ring: rgba(255, 255, 255, 0.14),
            tray_radius: theme.radius_lg + px(4.),
            card_radius: theme.radius_lg,
            item_radius: theme.radius_sm + px(3.),
            art_radius: (theme.radius_lg - px(4.)).max(px(6.)),
            btn_radius: (theme.radius - px(1.)).max(px(0.)),
            card_shadow: theme.shadow_card.clone(),
            tile_shadow,
            thumb_shadow,
        }
    }
}
