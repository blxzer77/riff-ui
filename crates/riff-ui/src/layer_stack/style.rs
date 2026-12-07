use gpui_kit::Hsla;

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

/// Built-in 24×24 stroke icon drawn on the active isometric face of
/// [`LayerStack`](super::LayerStack).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LayerStackIcon {
    Bolt,
    Database,
    Plug,
    Spark,
    Pulse,
}

impl LayerStackIcon {
    pub fn id(self) -> &'static str {
        match self {
            Self::Bolt => "bolt",
            Self::Database => "database",
            Self::Plug => "plug",
            Self::Spark => "spark",
            Self::Pulse => "pulse",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "bolt" => Some(Self::Bolt),
            "database" => Some(Self::Database),
            "plug" => Some(Self::Plug),
            "spark" => Some(Self::Spark),
            "pulse" => Some(Self::Pulse),
            _ => None,
        }
    }

    pub(crate) fn paths(self) -> &'static [&'static str] {
        match self {
            Self::Bolt => &["M13 3 5 13.5h6L10 21l8-10.5h-6L13 3Z"],
            Self::Database => &[
                "M19 6C19 7.6569 15.866 9 12 9C8.134 9 5 7.6569 5 6C5 4.3431 8.134 3 12 3C15.866 3 19 4.3431 19 6Z",
                "M5 6v12c0 1.7 3.1 3 7 3s7-1.3 7-3V6M5 12c0 1.7 3.1 3 7 3s7-1.3 7-3",
            ],
            Self::Plug => &["M9 3v5M15 3v5M6.5 8h11v3a5.5 5.5 0 0 1-11 0V8ZM12 16.5V21"],
            Self::Spark => &[
                "M12 3c.6 4.6 2.4 6.4 7 7-4.6.6-6.4 2.4-7 7-.6-4.6-2.4-6.4-7-7 4.6-.6 6.4-2.4 7-7ZM18.5 15.5c.2 1.5.8 2.1 2.3 2.3-1.5.2-2.1.8-2.3 2.3-.2-1.5-.8-2.1-2.3-2.3 1.5-.2 2.1-.8 2.3-2.3Z",
            ],
            Self::Pulse => &["M3 12h4l2.5-6 5 12 2.5-6h4"],
        }
    }
}

pub(crate) const VIEW_W: f32 = 600.0;
pub(crate) const VIEW_H: f32 = 400.0;
pub(crate) const STACK_VIEW_W: f32 = 320.0;

pub(crate) const SIZE: f32 = 104.0;
pub(crate) const RADIUS: f32 = 9.0;
pub(crate) const STEP: f32 = 26.0;
pub(crate) const GAP: f32 = 34.0;
pub(crate) const ABOVE: f32 = 24.0;
pub(crate) const THICK: f32 = 9.0;
pub(crate) const CX: f32 = 168.0;
pub(crate) const TOP: f32 = 109.0;

pub(crate) const MENU_LEFT: f32 = 326.0;
pub(crate) const MENU_W: f32 = 248.0;
pub(crate) const MENU_PAD: f32 = 8.0;
pub(crate) const MENU_RADIUS: f32 = 18.0;
pub(crate) const ROW_H: f32 = 52.0;
pub(crate) const PILL_RADIUS: f32 = 12.0;

pub(crate) const DEFAULT_INTERVAL_MS: u64 = 2600;

#[derive(Clone, Copy, Debug)]
pub(crate) struct StackLook {
    pub dark: bool,
    pub glow: Hsla,
    pub side_below: Hsla,
    pub side_above: Hsla,
    pub side_active: Hsla,
    pub edge: Hsla,
    pub top_below: Hsla,
    pub top_above: Hsla,
    pub top_active: Hsla,
    pub accent: Hsla,
    pub menu_bg: Hsla,
    pub pill_bg: Hsla,
    pub pill_ring: Hsla,
    pub pill_shadow: Hsla,
    pub title: Hsla,
    pub hint: Hsla,
    pub focus: Hsla,
}

impl StackLook {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        if dark {
            Self {
                dark: true,
                glow: rgba(47, 107, 255, 0.30),
                side_below: hex(0x26262a),
                side_above: rgba(38, 38, 42, 0.50),
                side_active: hex(0x2f6bff),
                edge: rgba(255, 255, 255, 0.13),
                top_below: rgba(255, 255, 255, 0.04),
                top_above: rgba(255, 255, 255, 0.025),
                top_active: hex(0x1f2c4d),
                accent: hex(0x6b95ff),
                menu_bg: hex(0x161618),
                pill_bg: hex(0x232326),
                pill_ring: rgba(255, 255, 255, 0.08),
                pill_shadow: rgba(0, 0, 0, 0.05),
                title: hex(0xededed),
                hint: hex(0x8f8f8f),
                focus: theme.focus,
            }
        } else {
            Self {
                dark: false,
                glow: rgba(47, 107, 255, 0.28),
                side_below: hex(0xececef),
                side_above: rgba(236, 236, 239, 0.55),
                side_active: hex(0x2557d9),
                edge: rgba(10, 10, 10, 0.11),
                top_below: rgba(255, 255, 255, 0.6),
                top_above: rgba(255, 255, 255, 0.3),
                top_active: hex(0xe9f0ff),
                accent: hex(0x2f6bff),
                menu_bg: hex(0xf5f5f5),
                pill_bg: hex(0xffffff),
                pill_ring: hex(0xe5e5e5),
                pill_shadow: rgba(0, 0, 0, 0.05),
                title: hex(0x171717),
                hint: hex(0x8f8f8f),
                focus: theme.focus,
            }
        }
    }
}
