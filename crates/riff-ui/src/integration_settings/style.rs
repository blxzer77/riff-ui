use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, mix, rgba};
use crate::theme::RiffTheme;

pub(crate) const MAX_WIDTH: Pixels = px(560.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub accent_text: Hsla,
    pub ok: Hsla,
    pub danger: Hsla,
    pub border: Hsla,
    pub ring: Hsla,
    pub raised: Hsla,
    pub raised_hover: Hsla,
    pub well: Hsla,
    pub well_hover: Hsla,
    pub field: Hsla,
    pub hover: Hsla,
    pub switch_off: Hsla,
    pub ok_soft: Hsla,
    pub ok_ring: Hsla,
    pub placeholder: Hsla,
    pub menu: Hsla,
    pub menu_hover: Hsla,
    pub menu_search: Hsla,
    pub primary_top: Hsla,
    pub primary_bot: Hsla,
    pub primary_hover_top: Hsla,
    pub primary_hover_bot: Hsla,
    pub primary_fg: Hsla,
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub field_radius: Pixels,
    pub mini_radius: Pixels,
    pub count_radius: Pixels,
    pub menu_radius: Pixels,
    pub btn_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub logo_shadow: Vec<BoxShadow>,
    pub field_shadow: Vec<BoxShadow>,
    pub field_hover_shadow: Vec<BoxShadow>,
    pub field_invalid_shadow: Vec<BoxShadow>,
    pub knob_shadow: Vec<BoxShadow>,
    pub btn_shadow: Vec<BoxShadow>,
    pub regen_shadow: Vec<BoxShadow>,
    pub primary_shadow: Vec<BoxShadow>,
    pub menu_shadow: Vec<BoxShadow>,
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
        let border = theme.border;
        let ring = theme.border;
        let ring_strong = theme.border_strong;
        let danger = if dark { hex(0xff6b5f) } else { theme.red };

        let card_shadow = vec![BoxShadow {
            color: rgba(0, 0, 0, if dark { 0.4 } else { 0.06 }),
            offset: point(px(0.), px(1.)),
            blur_radius: px(2.),
            spread_radius: px(0.),
            inset: false,
        }];
        let logo_shadow = vec![
            ring_shadow(border, 1.),
            BoxShadow {
                color: rgba(0, 0, 0, 0.04),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
                inset: false,
            },
        ];
        let field_drop = BoxShadow {
            color: rgba(0, 0, 0, 0.03),
            offset: point(px(0.), px(1.)),
            blur_radius: px(2.),
            spread_radius: px(0.),
            inset: false,
        };
        let field_shadow = vec![ring_shadow(ring, 1.), field_drop.clone()];
        let field_hover_shadow = vec![ring_shadow(ring_strong, 1.), field_drop];
        let field_invalid_shadow = vec![
            ring_shadow(danger, 1.),
            ring_shadow(
                mix(
                    Hsla::transparent_black(),
                    danger,
                    if dark { 0.16 } else { 0.10 },
                ),
                4.,
            ),
        ];
        let knob_shadow = vec![BoxShadow {
            color: rgba(0, 0, 0, if dark { 0.45 } else { 0.18 }),
            offset: point(px(0.), px(1.)),
            blur_radius: px(3.),
            spread_radius: px(0.),
            inset: false,
        }];
        let btn_shadow = vec![
            ring_shadow(border, 1.),
            BoxShadow {
                color: rgba(0, 0, 0, 0.04),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
                inset: false,
            },
        ];
        let regen_shadow = vec![ring_shadow(border, 1.)];
        let primary_shadow = if dark {
            vec![
                ring_shadow(rgba(0, 0, 0, 0.6), 1.),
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
                ring_shadow(hex(0x0d0d0d), 1.),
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
            line: theme.border,
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            accent: theme.blue,
            accent_text: if dark { theme.info } else { theme.blue },
            ok: if dark { hex(0x3fb971) } else { theme.success },
            danger,
            border,
            ring,
            raised: if dark { hex(0x2a2a2d) } else { hex(0xffffff) },
            raised_hover: if dark { hex(0x313135) } else { hex(0xf7f7f7) },
            well: theme.subtle,
            well_hover: if dark { hex(0x313135) } else { hex(0xefefef) },
            field: theme.surface,
            hover: theme.subtle,
            switch_off: if dark { hex(0x3a3a3e) } else { hex(0xd9d9d9) },
            ok_soft: if dark {
                mix(Hsla::transparent_black(), theme.green, 0.14)
            } else {
                hex(0xf3faf6)
            },
            ok_ring: if dark {
                mix(Hsla::transparent_black(), theme.green, 0.30)
            } else {
                hex(0xd0eddc)
            },
            placeholder: theme.placeholder,
            menu: theme.overlay,
            menu_hover: theme.subtle,
            menu_search: theme.subtle,
            primary_top: if dark { hex(0xf4f4f5) } else { hex(0x323137) },
            primary_bot: if dark { hex(0xe4e4e7) } else { hex(0x201e25) },
            primary_hover_top: if dark { hex(0xffffff) } else { hex(0x3b3a41) },
            primary_hover_bot: if dark { hex(0xececef) } else { hex(0x26242b) },
            primary_fg: if dark { hex(0x121213) } else { hex(0xffffff) },
            tray_radius: theme.radius_lg + px(6.),
            card_radius: theme.radius_lg,
            field_radius: theme.radius + px(1.),
            mini_radius: theme.radius_sm + px(1.),
            count_radius: (theme.radius_sm - px(1.)).max(px(0.)),
            menu_radius: (theme.radius_lg - px(2.)).max(px(0.)),
            btn_radius: theme.radius,
            card_shadow,
            logo_shadow,
            field_shadow,
            field_hover_shadow,
            field_invalid_shadow,
            knob_shadow,
            btn_shadow,
            regen_shadow,
            primary_shadow,
            menu_shadow: theme.shadow_popover.clone(),
        }
    }
}
