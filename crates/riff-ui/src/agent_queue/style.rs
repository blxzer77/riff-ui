use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const DEFAULT_WIDTH: Pixels = px(780.);
pub(crate) const NARROW_FLOW_BP: f32 = 600.0;
pub(crate) const NARROW_STATS_BP: f32 = 560.0;
pub(crate) const CHART_H_WIDE: Pixels = px(112.);
pub(crate) const CHART_H_NARROW: Pixels = px(88.);
pub(crate) const POPOVER_W: Pixels = px(280.);

/// Color quartet for one [`super::JobKind`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct KindPalette {
    pub bg: Hsla,
    pub edge: Hsla,
    pub fg: Hsla,
    pub pill: Hsla,
}

/// Resolved color and shadow tokens for [`super::AgentQueue`].
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub tray: Hsla,
    pub card: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub grid: Hsla,
    pub chip: Hsla,
    pub wash: Hsla,
    pub well: Hsla,
    pub accent: Hsla,
    pub depth: Hsla,
    pub agent: KindPalette,
    pub llm: KindPalette,
    pub tool: KindPalette,
    pub human: KindPalette,
    pub error_bg: Hsla,
    pub error_edge: Hsla,
    pub error_fg: Hsla,
    pub ok_bg: Hsla,
    pub ok_edge: Hsla,
    pub ok_fg: Hsla,
    pub warn_dot: Hsla,
    pub warn_bg: Hsla,
    pub warn_edge: Hsla,
    pub warn_fg: Hsla,
    pub brand_fg: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub tool_shadow: Vec<BoxShadow>,
    pub pop_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let ring = |color: Hsla| BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(0.5),
            inset: false,
        };
        let tool_shadow = if dark {
            vec![
                ring(rgba(255, 255, 255, 0.09)),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.35)),
            ]
        } else {
            vec![
                ring(rgba(0, 0, 0, 0.06)),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.05)),
            ]
        };

        if dark {
            Self {
                dark: true,
                tray: hex(0x19191c),
                card: hex(0x232326),
                strong: hex(0xededed),
                ink: hex(0xededed),
                text: hex(0xa1a1a6),
                muted: hex(0x7c7c82),
                faint: hex(0x55555b),
                line: hex(0x2e2e33),
                grid: hex(0x2a2a2e),
                chip: hex(0x2c2c30),
                wash: hex(0x1d1d20),
                well: hex(0x1f1f22),
                accent: hex(0x4fb0fe),
                depth: hex(0xb98af0),
                agent: KindPalette {
                    bg: hex(0x2c2f35),
                    edge: hex(0x41464f),
                    fg: hex(0xb8c0cc),
                    pill: hex(0x3a3e46),
                },
                llm: KindPalette {
                    bg: hex(0x362248),
                    edge: hex(0x723fa0),
                    fg: hex(0xd1b3f5),
                    pill: hex(0x533270),
                },
                tool: KindPalette {
                    bg: hex(0x16302d),
                    edge: hex(0x0b8576),
                    fg: hex(0x4fc3b4),
                    pill: hex(0x0b8576),
                },
                human: KindPalette {
                    bg: hex(0x162b3f),
                    edge: hex(0x0070d6),
                    fg: hex(0x8bcbfe),
                    pill: hex(0x224666),
                },
                error_bg: hex(0x3b1c14),
                error_edge: hex(0x743a2a),
                error_fg: hex(0xff8a7a),
                ok_bg: hex(0x123020),
                ok_edge: hex(0x1e8a4f),
                ok_fg: hex(0x5fc88a),
                warn_dot: hex(0xffb35c),
                warn_bg: hex(0x3a2610),
                warn_edge: hex(0x6e4518),
                warn_fg: hex(0xffb35c),
                brand_fg: hex(0x8ab4ff),
                card_shadow: theme.shadow_card.clone(),
                tool_shadow,
                pop_shadow: theme.shadow_popover.clone(),
            }
        } else {
            Self {
                dark: false,
                tray: hex(0xf0f0f0),
                card: hex(0xffffff),
                strong: hex(0x171717),
                ink: hex(0x171717),
                text: hex(0x6b6b6b),
                muted: hex(0x8a8a8a),
                faint: hex(0xb8b8b8),
                line: hex(0xececec),
                grid: hex(0xf1f1f1),
                chip: hex(0xf5f5f5),
                wash: hex(0xf7f7f7),
                well: hex(0xfafafa),
                accent: hex(0x4fb0fe),
                depth: hex(0x8a35d6),
                agent: KindPalette {
                    bg: hex(0xeef0f3),
                    edge: hex(0xd3d8e0),
                    fg: hex(0x4b5363),
                    pill: hex(0xd9dde4),
                },
                llm: KindPalette {
                    bg: hex(0xf5eefd),
                    edge: hex(0xddc5f8),
                    fg: hex(0x8a35d6),
                    pill: hex(0xe2cef9),
                },
                tool: KindPalette {
                    bg: hex(0xe4f5f3),
                    edge: hex(0xa9ddd6),
                    fg: hex(0x0b8576),
                    pill: hex(0xbfe6e1),
                },
                human: KindPalette {
                    bg: hex(0xeaf6ff),
                    edge: hex(0xbcdffb),
                    fg: hex(0x0190fe),
                    pill: hex(0xcde8fd),
                },
                error_bg: hex(0xfde8e5),
                error_edge: hex(0xff8a7a),
                error_fg: hex(0xc4320a),
                ok_bg: hex(0xe6f6ed),
                ok_edge: hex(0xa6dcbc),
                ok_fg: hex(0x1e8a4f),
                warn_dot: hex(0xe8b000),
                warn_bg: hex(0xfff1e0),
                warn_edge: hex(0xf5c894),
                warn_fg: hex(0xb25e00),
                brand_fg: hex(0x2456d6),
                card_shadow: theme.shadow_card.clone(),
                tool_shadow,
                pop_shadow: theme.shadow_popover.clone(),
            }
        }
    }

    pub fn kind_palette(&self, kind: super::JobKind) -> KindPalette {
        match kind {
            super::JobKind::Agent => self.agent,
            super::JobKind::Llm => self.llm,
            super::JobKind::Tool => self.tool,
            super::JobKind::Human => self.human,
        }
    }
}

/// Deterministic pastel tile colors for a worker avatar.
pub(crate) fn worker_tone(seed: &str, dark: bool) -> (Hsla, Hsla) {
    let mut h: u32 = 13;
    for ch in seed.chars() {
        h = h.wrapping_mul(31).wrapping_add(ch as u32);
    }
    const LIGHT: [(u32, u32); 5] = [
        (0xeaf6ff, 0x0b6bcb),
        (0xf5eefd, 0x7c3aed),
        (0xe4f5f3, 0x0b8576),
        (0xeef0f3, 0x4b5363),
        (0xe6f6ed, 0x1e8a4f),
    ];
    const DARK: [(u32, u32); 5] = [
        (0x162b3f, 0x8bcbfe),
        (0x362248, 0xd1b3f5),
        (0x16302d, 0x4fc3b4),
        (0x2c2f35, 0xb8c0cc),
        (0x123020, 0x5fc88a),
    ];
    let idx = (h as usize) % LIGHT.len();
    let (bg, fg) = if dark { DARK[idx] } else { LIGHT[idx] };
    (hex(bg), hex(fg))
}
