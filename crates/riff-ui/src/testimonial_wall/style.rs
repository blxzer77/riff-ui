use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const CARD_GAP: Pixels = px(16.);
pub(crate) const NARROW_CARD_GAP: Pixels = px(14.);
pub(crate) const FADE_HEIGHT: Pixels = px(96.);
pub(crate) const DIM_OPACITY: f32 = 0.62;
pub(crate) const DEFAULT_HEIGHT: Pixels = px(600.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub card: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub star: Hsla,
    pub star_off: Hsla,
    pub initials_bg: Hsla,
    pub avatar_ring: Hsla,
    pub fade_bg: Hsla,
    pub card_radius: Pixels,
    pub shadow: Vec<BoxShadow>,
    pub lift: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme, fade_bg: Option<Hsla>) -> Self {
        let dark = theme.mode.is_dark();
        let line = theme.border;
        let lift = if dark {
            vec![
                BoxShadow {
                    color: hex(0x34343a),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(1.),
                    inset: false,
                },
                BoxShadow {
                    color: rgba(0, 0, 0, 0.6),
                    offset: point(px(0.), px(12.)),
                    blur_radius: px(28.),
                    spread_radius: px(-10.),
                    inset: false,
                },
            ]
        } else {
            vec![
                BoxShadow {
                    color: line,
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(1.),
                    inset: false,
                },
                BoxShadow {
                    color: rgba(0, 0, 0, 0.03),
                    offset: point(px(0.), px(2.)),
                    blur_radius: px(4.),
                    spread_radius: px(0.),
                    inset: false,
                },
                BoxShadow {
                    color: rgba(0, 0, 0, 0.14),
                    offset: point(px(0.), px(12.)),
                    blur_radius: px(28.),
                    spread_radius: px(-10.),
                    inset: false,
                },
            ]
        };

        Self {
            card: theme.surface,
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            faint: theme.placeholder,
            star: if dark { hex(0x7a7a82) } else { hex(0xa3a3a8) },
            star_off: if dark { hex(0x2f2f34) } else { hex(0xe2e2e5) },
            initials_bg: if dark { hex(0x232327) } else { hex(0xf0f0f1) },
            avatar_ring: if dark {
                rgba(255, 255, 255, 0.06)
            } else {
                rgba(0, 0, 0, 0.05)
            },
            fade_bg: fade_bg.unwrap_or(theme.surface),
            card_radius: theme.radius_lg,
            shadow: theme.shadow_card.clone(),
            lift,
        }
    }
}
