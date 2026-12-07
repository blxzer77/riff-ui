use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, mix, rgba};
use crate::theme::RiffTheme;

pub(crate) const MAX_WIDTH: Pixels = px(520.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub card_line: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub chip: Hsla,
    pub chip_hover: Hsla,
    pub hover: Hsla,
    pub warn: Hsla,
    pub warn_bg: Hsla,
    pub ok: Hsla,
    pub ok_bg: Hsla,
    pub btn_top: Hsla,
    pub btn_bot: Hsla,
    pub btn_hover_top: Hsla,
    pub btn_hover_bot: Hsla,
    pub btn_fg: Hsla,
    pub focus: Hsla,
    pub overlay: Hsla,
    pub link_underline: Hsla,
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub chip_radius: Pixels,
    pub btn_radius: Pixels,
    pub body_radius: Pixels,
    pub menu_radius: Pixels,
    pub file_btn_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub chip_shadow: Vec<BoxShadow>,
    pub tone_active_shadow: Vec<BoxShadow>,
    pub secondary_shadow: Vec<BoxShadow>,
    pub primary_shadow: Vec<BoxShadow>,
    pub menu_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let inset_ring = |color: Hsla| BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: true,
        };
        let outer_ring = |color: Hsla| BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: false,
        };

        let chip = if dark { hex(0x2a2a2d) } else { hex(0xf5f5f5) };
        let btn_top = if dark { hex(0xf4f4f5) } else { hex(0x323137) };
        let btn_bot = if dark { hex(0xe4e4e7) } else { hex(0x201e25) };
        let btn_ring = if dark {
            rgba(0, 0, 0, 0.60)
        } else {
            hex(0x0d0d0d)
        };

        let card_shadow = vec![BoxShadow {
            color: rgba(0, 0, 0, if dark { 0.40 } else { 0.06 }),
            offset: point(px(0.), px(1.)),
            blur_radius: px(2.),
            spread_radius: px(0.),
            inset: false,
        }];

        let primary_shadow = vec![
            outer_ring(btn_ring),
            BoxShadow {
                color: rgba(255, 255, 255, 0.12),
                offset: point(px(0.), px(1.)),
                blur_radius: px(0.),
                spread_radius: px(0.),
                inset: true,
            },
        ];

        Self {
            tray: theme.subtle,
            card: theme.surface,
            card_line: theme.border,
            line: theme.border,
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            chip,
            chip_hover: mix(chip, theme.ink, 0.06),
            hover: theme.subtle,
            warn: if dark { theme.orange } else { theme.warning },
            warn_bg: if dark {
                mix(Hsla::transparent_black(), theme.orange, 0.14)
            } else {
                hex(0xfdeedd)
            },
            ok: theme.success,
            ok_bg: if dark {
                mix(Hsla::transparent_black(), theme.green, 0.14)
            } else {
                hex(0xe6f5ec)
            },
            btn_top,
            btn_bot,
            btn_hover_top: if dark { hex(0xffffff) } else { hex(0x3d3c43) },
            btn_hover_bot: if dark { hex(0xededf0) } else { hex(0x28262e) },
            btn_fg: if dark { hex(0x121213) } else { hex(0xffffff) },
            focus: theme.focus,
            overlay: theme.overlay,
            link_underline: mix(Hsla::transparent_black(), theme.ink, 0.35),
            tray_radius: theme.radius_lg + px(4.),
            card_radius: theme.radius_lg,
            chip_radius: theme.radius_sm + px(1.),
            btn_radius: theme.radius,
            body_radius: (theme.radius - px(2.)).max(px(0.)),
            menu_radius: (theme.radius_lg - px(4.)).max(px(0.)),
            file_btn_radius: (theme.radius_sm - px(1.)).max(px(0.)),
            card_shadow,
            chip_shadow: vec![inset_ring(theme.border)],
            tone_active_shadow: vec![inset_ring(theme.border)],
            secondary_shadow: vec![inset_ring(theme.border)],
            primary_shadow,
            menu_shadow: theme.shadow_popover.clone(),
        }
    }
}
