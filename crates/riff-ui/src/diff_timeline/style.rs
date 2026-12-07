use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const NARROW_BP: Pixels = px(440.);
pub(crate) const PLOT_HEIGHT: Pixels = px(156.);
pub(crate) const X_AXIS_HEIGHT: Pixels = px(24.);
pub(crate) const ROW_HEIGHT: Pixels = px(32.);
pub(crate) const TOOLTIP_WIDTH: Pixels = px(236.);

/// Resolved color and shadow tokens for [`super::DiffTimeline`].
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub pop: Hsla,
    pub ink: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub hair: Hsla,
    pub grid: Hsla,
    pub subtle: Hsla,
    pub add: Hsla,
    pub add_ink: Hsla,
    pub add_bg: Hsla,
    pub add_fill: Hsla,
    pub del: Hsla,
    pub del_ink: Hsla,
    pub del_bg: Hsla,
    pub del_fill: Hsla,
    pub net: Hsla,
    pub bin: Hsla,
    pub blue: Hsla,
    pub pink: Hsla,
    pub amber: Hsla,
    pub mark: Hsla,
    pub focus: Hsla,
    pub panel_shadow: Vec<BoxShadow>,
    pub pop_shadow: Vec<BoxShadow>,
}

fn ring_1px(color: Hsla) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(1.),
        inset: false,
    }
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        if theme.mode.is_dark() {
            Self {
                tray: hex(0x111113),
                card: hex(0x19191b),
                pop: hex(0x19191b),
                ink: hex(0xededed),
                muted: hex(0x8b8b92),
                faint: hex(0x5c5c63),
                line: hex(0x2a2a2e),
                hair: hex(0x3a3a40),
                grid: hex(0x2a2a2e),
                subtle: hex(0x111113),
                add: hex(0x7dcf9f),
                add_ink: hex(0x7dcf9f),
                add_bg: rgba(125, 207, 159, 0.14),
                add_fill: rgba(125, 207, 159, 0.22),
                del: hex(0xff6b5f),
                del_ink: hex(0xff8a7a),
                del_bg: rgba(255, 107, 95, 0.14),
                del_fill: rgba(255, 107, 95, 0.18),
                net: hex(0x8b8b92),
                bin: hex(0x5c5c63),
                blue: hex(0x4fb0fe),
                pink: hex(0xf06db5),
                amber: hex(0xe6c24d),
                mark: rgba(77, 141, 255, 0.85),
                focus: theme.focus,
                panel_shadow: vec![
                    ring_1px(hex(0x2a2a2e)),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.2)),
                ],
                pop_shadow: theme.shadow_popover.clone(),
            }
        } else {
            Self {
                tray: hex(0xf0f0f0),
                card: hex(0xffffff),
                pop: hex(0xffffff),
                ink: hex(0x171717),
                muted: hex(0x8f8f8f),
                faint: hex(0xb5b5b5),
                line: hex(0xe6e6e8),
                hair: hex(0xd4d4d8),
                grid: hex(0xe6e6e8),
                subtle: hex(0xf0f0f0),
                add: hex(0x5fc88a),
                add_ink: hex(0x1e8a4f),
                add_bg: rgba(95, 200, 138, 0.14),
                add_fill: rgba(95, 200, 138, 0.22),
                del: hex(0xf04438),
                del_ink: hex(0xc4320a),
                del_bg: rgba(240, 68, 56, 0.10),
                del_fill: rgba(240, 68, 56, 0.16),
                net: hex(0x8f8f8f),
                bin: hex(0xb5b5b5),
                blue: hex(0x0190fe),
                pink: hex(0xee3e9e),
                amber: hex(0xe8b000),
                mark: rgba(0, 96, 226, 0.78),
                focus: theme.focus,
                panel_shadow: vec![
                    ring_1px(hex(0xececec)),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
                ],
                pop_shadow: theme.shadow_popover.clone(),
            }
        }
    }
}
