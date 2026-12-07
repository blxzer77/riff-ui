use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, mix, rgba};
use crate::theme::RiffTheme;

pub(crate) const MEDIUM_BP: Pixels = px(820.);
pub(crate) const NARROW_BP: Pixels = px(600.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub card: Hsla,
    pub overlay: Hsla,
    pub line: Hsla,
    pub border_strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub well: Hsla,
    pub accent: Hsla,
    pub soft: Hsla,
    pub good: Hsla,
    pub bad: Hsla,
    pub card_radius: Pixels,
    pub pick_radius: Pixels,
    pub menu_radius: Pixels,
    pub option_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub pick_shadow: Vec<BoxShadow>,
    pub action_shadow: Vec<BoxShadow>,
    pub menu_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let purple_tint = |a: f32| mix(Hsla::transparent_black(), theme.purple, a);
        let card_shadow = vec![BoxShadow {
            color: purple_tint(0.04),
            offset: point(px(0.), px(1.)),
            blur_radius: px(2.),
            spread_radius: px(0.),
            inset: false,
        }];
        let pick_shadow = vec![BoxShadow {
            color: purple_tint(0.04),
            offset: point(px(0.), px(1.)),
            blur_radius: px(1.),
            spread_radius: px(0.),
            inset: false,
        }];
        let action_shadow = vec![BoxShadow {
            color: purple_tint(0.06),
            offset: point(px(0.), px(1.)),
            blur_radius: px(2.),
            spread_radius: px(0.),
            inset: false,
        }];
        let menu_shadow = if dark {
            theme.shadow_popover.clone()
        } else {
            vec![
                BoxShadow {
                    color: rgba(0, 0, 0, 0.12),
                    offset: point(px(0.), px(8.)),
                    blur_radius: px(24.),
                    spread_radius: px(-6.),
                    inset: false,
                },
                BoxShadow {
                    color: rgba(0, 0, 0, 0.04),
                    offset: point(px(0.), px(2.)),
                    blur_radius: px(6.),
                    spread_radius: px(0.),
                    inset: false,
                },
            ]
        };

        Self {
            card: theme.surface,
            overlay: theme.overlay,
            line: theme.border,
            border_strong: theme.border_strong,
            ink: theme.ink,
            text: theme.muted,
            muted: theme.muted,
            well: if dark { hex(0x202024) } else { theme.subtle },
            accent: theme.blue,
            soft: if dark { hex(0x0070d6) } else { hex(0xa9d9ff) },
            good: if dark { theme.green } else { theme.success },
            bad: if dark { theme.danger } else { theme.red },
            card_radius: theme.radius_lg + px(4.),
            pick_radius: (theme.radius - px(2.)).max(px(0.)),
            menu_radius: (theme.radius_lg - px(6.)).max(px(0.)),
            option_radius: theme.radius_sm,
            card_shadow,
            pick_shadow,
            action_shadow,
            menu_shadow,
        }
    }
}
