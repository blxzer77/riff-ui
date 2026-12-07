use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, mix, rgba};
use crate::theme::RiffTheme;

pub(crate) const MEDIUM_BP: Pixels = px(820.);
pub(crate) const NARROW_BP: Pixels = px(560.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub card_line: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub accent_text: Hsla,
    pub ok: Hsla,
    pub ok_bg: Hsla,
    pub danger: Hsla,
    pub danger_bg: Hsla,
    pub field: Hsla,
    pub field_hover: Hsla,
    pub app: Hsla,
    pub app_hover_line: Hsla,
    pub tile: Hsla,
    pub tile_line: Hsla,
    pub tile_filled_line: Hsla,
    pub overlay: Hsla,
    pub menu_hover: Hsla,
    pub nav_hover: Hsla,
    pub nav_current: Hsla,
    pub count: Hsla,
    pub subtle: Hsla,
    pub underline: Hsla,
    pub dashed: Hsla,
    pub discover: Hsla,
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub field_radius: Pixels,
    pub menu_radius: Pixels,
    pub nav_radius: Pixels,
    pub connect_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub field_shadow: Vec<BoxShadow>,
    pub btn_shadow: Vec<BoxShadow>,
    pub active_btn_shadow: Vec<BoxShadow>,
    pub ok_btn_shadow: Vec<BoxShadow>,
    pub danger_btn_shadow: Vec<BoxShadow>,
    pub app_hover_shadow: Vec<BoxShadow>,
    pub menu_shadow: Vec<BoxShadow>,
}

fn ring_shadow(color: Hsla) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(1.),
        inset: false,
    }
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let ring = theme.border;
        let accent_ring = if dark {
            mix(Hsla::transparent_black(), theme.blue, 0.45)
        } else {
            hex(0xcde9ff)
        };
        let ok_ring = if dark {
            mix(Hsla::transparent_black(), theme.green, 0.28)
        } else {
            hex(0xd0eddc)
        };
        let danger = if dark { hex(0xff6b5f) } else { theme.red };
        let danger_edge = if dark {
            mix(Hsla::transparent_black(), danger, 0.32)
        } else {
            hex(0xf6d5d0)
        };

        let card_shadow = vec![BoxShadow {
            color: rgba(0, 0, 0, if dark { 0.4 } else { 0.06 }),
            offset: point(px(0.), px(1.)),
            blur_radius: px(2.),
            spread_radius: px(0.),
            inset: false,
        }];
        let field_shadow = vec![
            ring_shadow(ring),
            BoxShadow {
                color: rgba(0, 0, 0, 0.03),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
                inset: false,
            },
        ];
        let btn_shadow = vec![
            ring_shadow(ring),
            BoxShadow {
                color: rgba(0, 0, 0, 0.04),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
                inset: false,
            },
        ];
        let app_hover_shadow = vec![BoxShadow {
            color: rgba(0, 0, 0, if dark { 0.5 } else { 0.12 }),
            offset: point(px(0.), px(6.)),
            blur_radius: px(18.),
            spread_radius: px(-10.),
            inset: false,
        }];

        Self {
            tray: theme.subtle,
            card: theme.surface,
            card_line: theme.border,
            line: theme.border,
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            accent: theme.blue,
            accent_text: if dark { theme.info } else { theme.blue },
            ok: if dark { theme.green } else { theme.success },
            ok_bg: if dark {
                mix(Hsla::transparent_black(), theme.green, 0.12)
            } else {
                hex(0xf3faf6)
            },
            danger,
            danger_bg: if dark {
                mix(Hsla::transparent_black(), danger, 0.14)
            } else {
                hex(0xfff4f4)
            },
            field: if dark { hex(0x2a2a2d) } else { theme.surface },
            field_hover: if dark { hex(0x313135) } else { theme.subtle },
            app: theme.surface,
            app_hover_line: theme.border_strong,
            tile: if dark { hex(0x2a2a2d) } else { hex(0xffffff) },
            tile_line: if dark {
                rgba(255, 255, 255, 0.08)
            } else {
                hex(0xe8e8e8)
            },
            tile_filled_line: if dark {
                rgba(255, 255, 255, 0.10)
            } else {
                rgba(0, 0, 0, 0.06)
            },
            overlay: theme.overlay,
            menu_hover: theme.subtle,
            nav_hover: theme.subtle,
            nav_current: if dark { hex(0x2a2a2d) } else { hex(0xf0f0f0) },
            count: theme.placeholder,
            subtle: theme.placeholder,
            underline: if dark {
                rgba(255, 255, 255, 0.24)
            } else {
                hex(0xd4d4d4)
            },
            dashed: theme.border,
            discover: if dark { hex(0x1c1c1f) } else { hex(0xfcfcfc) },
            tray_radius: theme.radius_lg + px(6.),
            card_radius: theme.radius_lg,
            field_radius: theme.radius + px(1.),
            menu_radius: (theme.radius_lg - px(4.)).max(px(0.)),
            nav_radius: theme.radius_sm + px(3.),
            connect_radius: (theme.radius - px(1.)).max(px(0.)),
            card_shadow,
            field_shadow,
            btn_shadow,
            active_btn_shadow: vec![ring_shadow(accent_ring)],
            ok_btn_shadow: vec![ring_shadow(ok_ring)],
            danger_btn_shadow: vec![ring_shadow(danger_edge)],
            app_hover_shadow,
            menu_shadow: theme.shadow_popover.clone(),
        }
    }
}
