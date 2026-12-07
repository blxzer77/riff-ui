use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const MAX_WIDTH: Pixels = px(560.);
pub(crate) const NARROW_BP: Pixels = px(480.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub card_line: Hsla,
    pub line: Hsla,
    pub inset: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub hover: Hsla,
    pub grad_text: Hsla,
    pub overlay: Hsla,
    pub primary: Hsla,
    pub on_primary: Hsla,
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub inset_radius: Pixels,
    pub ctrl_radius: Pixels,
    pub sm_radius: Pixels,
    pub menu_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub ctrl_shadow: Vec<BoxShadow>,
    pub menu_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let card_line = theme.border;
        let card_shadow = vec![BoxShadow {
            color: rgba(0, 0, 0, if dark { 0.4 } else { 0.06 }),
            offset: point(px(0.), px(1.)),
            blur_radius: px(2.),
            spread_radius: px(0.),
            inset: false,
        }];
        let ctrl_shadow = vec![
            BoxShadow {
                color: card_line,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.),
                inset: true,
            },
            BoxShadow {
                color: rgba(0, 0, 0, 0.03),
                offset: point(px(0.), px(1.)),
                blur_radius: px(1.),
                spread_radius: px(0.),
                inset: false,
            },
        ];

        Self {
            tray: theme.subtle,
            card: theme.surface,
            card_line,
            line: theme.border,
            inset: theme.subtle,
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            hover: theme.subtle,
            grad_text: if dark { hex(0xc9e7ff) } else { theme.info },
            overlay: theme.overlay,
            primary: theme.primary,
            on_primary: theme.on_primary,
            tray_radius: theme.radius_lg + px(4.),
            card_radius: theme.radius_lg,
            inset_radius: (theme.radius_lg - px(4.)).max(px(0.)),
            ctrl_radius: theme.radius,
            sm_radius: theme.radius_sm,
            menu_radius: (theme.radius_lg - px(4.)).max(px(0.)),
            card_shadow,
            ctrl_shadow,
            menu_shadow: theme.shadow_popover.clone(),
        }
    }
}
