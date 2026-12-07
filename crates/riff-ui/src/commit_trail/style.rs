use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::{hex, mix, rgba};
use crate::theme::RiffTheme;

pub(crate) const MAX_WIDTH: Pixels = px(452.);
pub(crate) const HEAD_HEIGHT: Pixels = px(36.);
pub(crate) const ROW_HEIGHT: Pixels = px(32.);
pub(crate) const SUB_ROW_HEIGHT: Pixels = px(24.);
pub(crate) const BEND_HEIGHT: Pixels = px(14.);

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
    pub divider: Hsla,
    pub hover: Hsla,
    pub accent: Hsla,
    pub wash: Hsla,
    pub tip: Hsla,
    pub tip_ink: Hsla,
    pub mark: Hsla,
    pub green: Hsla,
    pub red: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub popover_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        if dark {
            Self {
                dark,
                tray: hex(0x19191b),
                card: hex(0x232326),
                strong: hex(0xededed),
                ink: hex(0xededed),
                text: hex(0xa1a1a6),
                muted: hex(0x7c7c82),
                faint: hex(0x5a5a60),
                line: hex(0x3a3a3f),
                divider: hex(0x2e2e33),
                hover: rgba(255, 255, 255, 0.04),
                accent: hex(0x4fb0fe),
                wash: hex(0x1d3850),
                tip: hex(0x3a3a3e),
                tip_ink: hex(0xffffff),
                mark: rgba(77, 141, 255, 0.85),
                green: hex(0x3ccb7f),
                red: hex(0xff6b5f),
                card_shadow: theme.shadow_card.clone(),
                popover_shadow: theme.shadow_popover.clone(),
            }
        } else {
            Self {
                dark,
                tray: hex(0xf0f0f0),
                card: hex(0xffffff),
                strong: hex(0x171717),
                ink: hex(0x171717),
                text: hex(0x6b6b6b),
                muted: hex(0x8a8a8a),
                faint: hex(0xb8b8b8),
                line: hex(0xe4e4e4),
                divider: hex(0xececec),
                hover: rgba(0, 0, 0, 0.03),
                accent: hex(0x0190fe),
                wash: hex(0xe3f3ff),
                tip: rgba(24, 24, 27, 0.94),
                tip_ink: hex(0xffffff),
                mark: rgba(0, 96, 226, 0.78),
                green: hex(0x12a150),
                red: hex(0xf04438),
                card_shadow: theme.shadow_card.clone(),
                popover_shadow: theme.shadow_popover.clone(),
            }
        }
    }

    pub fn kind_colors(&self, kind: &str) -> Option<(&'static str, Hsla, Hsla)> {
        let (label, fg) = if self.dark {
            match kind {
                "feat" => ("Feature", hex(0x3ccb7f)),
                "fix" => ("Fix", hex(0xffa04d)),
                "refactor" => ("Refactor", hex(0xa78bfa)),
                "perf" => ("Perf", hex(0x2dd4bf)),
                "docs" => ("Docs", hex(0x5aa9ff)),
                "test" => ("Tests", hex(0xe3b341)),
                "chore" => ("Chore", rgba(255, 255, 255, 0.55)),
                "release" => ("Release", hex(0xf472b6)),
                "merge" => ("Merge", hex(0x9b9bff)),
                _ => return None,
            }
        } else {
            match kind {
                "feat" => ("Feature", hex(0x12a150)),
                "fix" => ("Fix", hex(0xe8730c)),
                "refactor" => ("Refactor", hex(0x7c4dff)),
                "perf" => ("Perf", hex(0x0e9f8e)),
                "docs" => ("Docs", hex(0x0a84ff)),
                "test" => ("Tests", hex(0xb8860b)),
                "chore" => ("Chore", rgba(0, 0, 0, 0.5)),
                "release" => ("Release", hex(0xe0388f)),
                "merge" => ("Merge", hex(0x5b5bd6)),
                _ => return None,
            }
        };
        let bg = mix(Hsla::transparent_black(), fg, 0.12);
        Some((label, fg, bg))
    }
}
