use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const DEFAULT_SKEL_CHART_H: Pixels = px(44.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub card: Hsla,
    pub ink: Hsla,
    pub muted: Hsla,
    pub line: Hsla,
    pub skel: Hsla,
    pub good: Hsla,
    pub bad: Hsla,
    pub radius: Pixels,
    pub shadow: Vec<BoxShadow>,
    pub shadow_hover: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let shadow = if dark {
            vec![
                BoxShadow {
                    color: rgba(0, 0, 0, 0.40),
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(2.),
                    spread_radius: px(0.),
                    inset: false,
                },
                BoxShadow {
                    color: rgba(0, 0, 0, 0.35),
                    offset: point(px(0.), px(8.)),
                    blur_radius: px(24.),
                    spread_radius: px(0.),
                    inset: false,
                },
            ]
        } else {
            vec![
                BoxShadow {
                    color: rgba(0, 0, 0, 0.03),
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(2.),
                    spread_radius: px(0.),
                    inset: false,
                },
                BoxShadow {
                    color: rgba(0, 0, 0, 0.035),
                    offset: point(px(0.), px(8.)),
                    blur_radius: px(24.),
                    spread_radius: px(0.),
                    inset: false,
                },
            ]
        };
        let shadow_hover = if dark {
            vec![
                BoxShadow {
                    color: rgba(0, 0, 0, 0.45),
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(2.),
                    spread_radius: px(0.),
                    inset: false,
                },
                BoxShadow {
                    color: rgba(0, 0, 0, 0.50),
                    offset: point(px(0.), px(12.)),
                    blur_radius: px(32.),
                    spread_radius: px(0.),
                    inset: false,
                },
            ]
        } else {
            vec![
                BoxShadow {
                    color: rgba(0, 0, 0, 0.04),
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(2.),
                    spread_radius: px(0.),
                    inset: false,
                },
                BoxShadow {
                    color: rgba(0, 0, 0, 0.07),
                    offset: point(px(0.), px(12.)),
                    blur_radius: px(32.),
                    spread_radius: px(0.),
                    inset: false,
                },
            ]
        };

        Self {
            card: theme.surface,
            ink: theme.ink,
            muted: theme.muted,
            line: theme.border,
            skel: if dark {
                rgba(255, 255, 255, 0.06)
            } else {
                hex(0xf0f0f0)
            },
            good: if dark { theme.green } else { theme.success },
            bad: theme.red,
            radius: theme.radius_lg + px(4.),
            shadow,
            shadow_hover,
        }
    }
}
