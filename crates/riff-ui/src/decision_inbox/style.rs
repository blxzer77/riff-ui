use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const MAX_WIDTH: Pixels = px(440.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub alert: Hsla,
    pub ok: Hsla,
    pub btn_bg: Hsla,
    pub btn_hover: Hsla,
    pub primary_top: Hsla,
    pub primary_bot: Hsla,
    pub primary_hover_top: Hsla,
    pub primary_hover_bot: Hsla,
    pub primary_fg: Hsla,
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub btn_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub btn_shadow: Vec<BoxShadow>,
    pub primary_shadow: Vec<BoxShadow>,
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

        let btn_shadow = vec![
            ring(theme.border),
            BoxShadow {
                color: rgba(0, 0, 0, if dark { 0.40 } else { 0.04 }),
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
                    color: rgba(0, 0, 0, 0.30),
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
            line: theme.border,
            ink: theme.ink,
            muted: theme.muted,
            faint: theme.placeholder,
            alert: if dark { theme.orange } else { hex(0xe6730e) },
            ok: if dark { hex(0x41bd74) } else { theme.success },
            btn_bg: theme.surface,
            btn_hover: if dark { hex(0x313135) } else { hex(0xf7f7f7) },
            primary_top: if dark { hex(0xf4f4f5) } else { hex(0x323137) },
            primary_bot: if dark { hex(0xe4e4e7) } else { hex(0x201e25) },
            primary_hover_top: if dark { hex(0xffffff) } else { hex(0x3b3a41) },
            primary_hover_bot: if dark { hex(0xececef) } else { hex(0x26242b) },
            primary_fg: if dark { hex(0x121213) } else { hex(0xffffff) },
            tray_radius: theme.radius_lg + px(6.),
            card_radius: theme.radius_lg,
            btn_radius: (theme.radius - px(1.)).max(px(0.)),
            card_shadow,
            btn_shadow,
            primary_shadow,
        }
    }
}
