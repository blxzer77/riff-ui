use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::field::ring_shadow;
use crate::paint;
use crate::theme::{RiffTheme, ThemeMode, css_shadow};

pub(super) const PAD: Pixels = px(3.);
pub(super) const HEAD_HEIGHT: Pixels = px(32.);
pub(super) const HEAD_GAP: Pixels = px(8.);
pub(super) const HEAD_PAD_LEFT: Pixels = px(13.);
pub(super) const HEAD_PAD_RIGHT: Pixels = px(3.);
pub(super) const LABEL_FONT_SIZE: Pixels = px(12.5);
pub(super) const LABEL_LINE_HEIGHT: Pixels = px(16.);

pub(super) const COPY_SIZE: Pixels = px(26.);
pub(super) const COPY_ICON_SIZE: Pixels = px(15.);

pub(super) const PRE_PAD_Y: Pixels = px(12.);
pub(super) const CODE_FONT_SIZE: Pixels = px(12.5);
pub(super) const CODE_LINE_HEIGHT: Pixels = px(20.);
pub(super) const LINE_PAD_X: Pixels = px(16.);
pub(super) const LN_PAD_LEFT: Pixels = px(18.);
pub(super) const LN_PAD_RIGHT: Pixels = px(14.);
pub(super) const MARK_EDGE_WIDTH: Pixels = px(2.);

#[derive(Clone, Debug)]
pub(super) struct Look {
    pub tray: Hsla,
    pub bg: Hsla,
    pub ink: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub icon: Hsla,
    pub wash: Hsla,
    pub mark: Hsla,
    pub mark_edge: Hsla,
    pub focus: Hsla,
    pub radius: Pixels,
    pub copy_radius: Pixels,
    pub card_radius: Pixels,
    pub card_shadows: Vec<BoxShadow>,
    pub tok_com: Hsla,
    pub tok_str: Hsla,
    pub tok_kw: Hsla,
    pub tok_num: Hsla,
    pub tok_lit: Hsla,
    pub tok_fn: Hsla,
    pub tok_key: Hsla,
    pub tok_var: Hsla,
}

impl Look {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        // CSS: --ui-code-r: calc(var(--riff-radius, 10px) + 2px) -> 7 + 2 = 9px
        let radius = theme.radius + px(2.);
        let card_shadows = if dark {
            vec![ring_shadow(theme.border)]
        } else {
            vec![
                ring_shadow(theme.border),
                css_shadow(1., 2., 0., paint::rgba(0, 0, 0, 0.04)),
            ]
        };

        Self {
            tray: theme.subtle,
            bg: theme.surface,
            ink: theme.ink,
            muted: theme.muted,
            faint: if dark {
                paint::hex(0x55555b)
            } else {
                paint::hex(0xb4b4b4)
            },
            icon: theme.muted,
            wash: if dark {
                paint::rgba(255, 255, 255, 0.07)
            } else {
                paint::rgba(0, 0, 0, 0.05)
            },
            mark: if dark {
                paint::rgba(77, 141, 255, 0.1)
            } else {
                paint::rgba(0, 96, 226, 0.06)
            },
            mark_edge: if dark {
                paint::rgba(77, 141, 255, 0.6)
            } else {
                paint::rgba(0, 96, 226, 0.5)
            },
            focus: theme.focus,
            radius,
            copy_radius: radius - px(5.),
            card_radius: radius - PAD,
            card_shadows,
            tok_com: if dark {
                paint::hex(0x6e6e75)
            } else {
                paint::hex(0x9a9a9a)
            },
            tok_str: if dark {
                theme.teal
            } else {
                paint::hex(0x0b8576)
            },
            tok_kw: if dark {
                paint::hex(0xcfaef5)
            } else {
                paint::hex(0x8a35d6)
            },
            tok_num: if dark {
                theme.orange
            } else {
                paint::hex(0xb25e00)
            },
            tok_lit: if dark {
                theme.orange
            } else {
                paint::hex(0xb25e00)
            },
            tok_fn: if dark {
                paint::hex(0x7cb4ff)
            } else {
                paint::hex(0x1f63c9)
            },
            tok_key: if dark {
                paint::hex(0xededed)
            } else {
                paint::hex(0x171717)
            },
            tok_var: if dark {
                paint::hex(0x7cb4ff)
            } else {
                paint::hex(0x1f63c9)
            },
        }
    }
}
