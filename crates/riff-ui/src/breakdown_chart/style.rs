use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, mix, rgba};
use crate::theme::RiffTheme;

pub(crate) const MAX_WIDTH: Pixels = px(560.);
pub(crate) const PLOT_HEIGHT: Pixels = px(200.);

pub(crate) const DEFAULT_PALETTE: [u32; 7] = [
    0x4fb0fe, 0xa651f0, 0xee3e9e, 0x7bc4fe, 0xd7bcf6, 0xa3a3a3, 0xf6abd4,
];

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub overlay: Hsla,
    pub line: Hsla,
    pub border: Hsla,
    pub grid: Hsla,
    pub zero: Hsla,
    pub rest: Hsla,
    pub head_bg: Hsla,
    pub row_active: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub accent_ink: Hsla,
    pub surface_hover: Hsla,
    pub option_hover: Hsla,
    pub wash: Hsla,
    pub accent_wash: Hsla,
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub select_radius: Pixels,
    pub menu_radius: Pixels,
    pub chip_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub btn_shadow: Vec<BoxShadow>,
    pub pop_shadow: Vec<BoxShadow>,
    pub pill_shadow: Vec<BoxShadow>,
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
                color: rgba(0, 0, 0, if dark { 0.35 } else { 0.04 }),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
                inset: false,
            },
        ];
        let pill_shadow = vec![
            ring(theme.border),
            BoxShadow {
                color: rgba(0, 0, 0, if dark { 0.40 } else { 0.06 }),
                offset: point(px(0.), px(2.)),
                blur_radius: px(6.),
                spread_radius: px(0.),
                inset: false,
            },
        ];

        Self {
            tray: theme.subtle,
            card: theme.surface,
            overlay: theme.overlay,
            line: theme.border,
            border: theme.border,
            grid: if dark {
                rgba(255, 255, 255, 0.09)
            } else {
                hex(0xebebeb)
            },
            zero: if dark {
                rgba(255, 255, 255, 0.16)
            } else {
                hex(0xdcdcdc)
            },
            rest: if dark {
                rgba(255, 255, 255, 0.06)
            } else {
                hex(0xf2f2f2)
            },
            head_bg: if dark { hex(0x262629) } else { hex(0xfcfcfc) },
            row_active: theme.subtle,
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            accent_ink: if dark { theme.info } else { theme.blue },
            surface_hover: if dark { hex(0x313135) } else { theme.subtle },
            option_hover: theme.subtle,
            wash: theme.subtle,
            accent_wash: mix(
                Hsla::transparent_black(),
                theme.blue,
                if dark { 0.16 } else { 0.08 },
            ),
            tray_radius: theme.radius_lg + px(6.),
            card_radius: theme.radius_lg,
            select_radius: theme.radius,
            menu_radius: (theme.radius_lg - px(4.)).max(px(0.)),
            chip_radius: theme.radius_sm + px(1.),
            card_shadow,
            btn_shadow,
            pop_shadow: theme.shadow_popover.clone(),
            pill_shadow,
        }
    }
}
