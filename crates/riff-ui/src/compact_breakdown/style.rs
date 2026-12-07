use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, mix, rgba};
use crate::theme::RiffTheme;

pub(crate) const MAX_WIDTH: Pixels = px(360.);
pub(crate) const NARROW_BP: Pixels = px(250.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub well: Hsla,
    pub hover: Hsla,
    pub pill_bg: Hsla,
    pub up_fg: Hsla,
    pub up_bg: Hsla,
    pub down_fg: Hsla,
    pub down_bg: Hsla,
    pub palette: [Hsla; 5],
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub switch_radius: Pixels,
    pub option_radius: Pixels,
    pub row_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub switch_shadow: Vec<BoxShadow>,
    pub pill_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let ring = |color: Hsla, inset: bool| BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset,
        };

        let palette = if dark {
            [
                theme.blue,
                theme.blue,
                hex(0x0070d6),
                hex(0x6b6b73),
                hex(0x3d3d42),
            ]
        } else {
            [
                theme.blue,
                theme.blue,
                hex(0xb4deff),
                hex(0xa8a8ae),
                hex(0xd4d4d8),
            ]
        };

        let pill_shadow = if dark {
            vec![ring(rgba(255, 255, 255, 0.06), false)]
        } else {
            vec![
                ring(theme.border, false),
                BoxShadow {
                    color: rgba(0, 0, 0, 0.06),
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(2.),
                    spread_radius: px(0.),
                    inset: false,
                },
            ]
        };

        Self {
            tray: theme.subtle,
            card: theme.surface,
            ink: theme.ink,
            text: theme.muted,
            muted: theme.muted,
            well: theme.subtle,
            hover: theme.subtle,
            pill_bg: if dark { hex(0x2a2a2e) } else { theme.surface },
            up_fg: theme.success,
            up_bg: mix(
                Hsla::transparent_black(),
                theme.green,
                if dark { 0.12 } else { 0.10 },
            ),
            down_fg: theme.danger,
            down_bg: mix(
                Hsla::transparent_black(),
                theme.red,
                if dark { 0.12 } else { 0.08 },
            ),
            palette,
            tray_radius: theme.radius_lg + px(4.),
            card_radius: theme.radius_lg,
            switch_radius: theme.radius,
            option_radius: (theme.radius - px(2.)).max(px(0.)),
            row_radius: theme.radius_sm + px(1.),
            card_shadow: theme.shadow_card.clone(),
            switch_shadow: vec![ring(theme.border, true)],
            pill_shadow,
        }
    }
}
