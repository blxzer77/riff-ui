//! Visual tokens and geometry for [`crate::usage_meter`], matching
//! `riff-uiux`'s `usage-meter.tsx` CSS.

use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const MAX_WIDTH: Pixels = px(460.);
pub(crate) const COMPACT_BREAKPOINT: f32 = 400.;
pub(crate) const NARROW_BREAKPOINT: f32 = 300.;

pub(crate) const TRAY_PAD: Pixels = px(4.);
pub(crate) const INNER_PAD_TOP: Pixels = px(14.);
pub(crate) const INNER_PAD_X: Pixels = px(16.);
pub(crate) const INNER_PAD_BOTTOM: Pixels = px(18.);
pub(crate) const INNER_PAD_TOP_COMPACT: Pixels = px(12.);
pub(crate) const INNER_PAD_X_COMPACT: Pixels = px(14.);
pub(crate) const INNER_PAD_BOTTOM_COMPACT: Pixels = px(16.);

pub(crate) const TITLE_FONT_SIZE: Pixels = px(14.);
pub(crate) const TITLE_LINE_HEIGHT: Pixels = px(20.);
pub(crate) const SUB_FONT_SIZE: Pixels = px(12.5);
pub(crate) const SUB_LINE_HEIGHT: Pixels = px(18.125);

pub(crate) const SWITCH_PAD: Pixels = px(2.);
pub(crate) const OPTION_HEIGHT: Pixels = px(26.);
pub(crate) const OPTION_PAD_X: Pixels = px(9.);
pub(crate) const OPTION_PAD_X_COMPACT: Pixels = px(6.);
pub(crate) const OPTION_FONT_SIZE: Pixels = px(12.);

pub(crate) const FIGURE_MARGIN_TOP: Pixels = px(18.);
pub(crate) const BIG_FONT_SIZE: Pixels = px(28.);
pub(crate) const BIG_FONT_SIZE_COMPACT: Pixels = px(26.);
pub(crate) const BIG_LINE_HEIGHT: Pixels = px(34.);
pub(crate) const OF_FONT_SIZE: Pixels = px(13.);
pub(crate) const OF_FONT_SIZE_NARROW: Pixels = px(12.);
pub(crate) const PCT_FONT_SIZE: Pixels = px(13.);
pub(crate) const DOT_SIZE: Pixels = px(6.);

pub(crate) const BAR_MARGIN_TOP: Pixels = px(10.);
pub(crate) const BAR_PAD_Y: Pixels = px(4.);
pub(crate) const TRACK_HEIGHT: Pixels = px(10.);
pub(crate) const TRACK_RADIUS: Pixels = px(5.);
pub(crate) const SEG_DIVIDER: Pixels = px(2.);

pub(crate) const LEGEND_MARGIN_TOP: Pixels = px(10.);
pub(crate) const LEGEND_ROW_HEIGHT: Pixels = px(30.);
pub(crate) const LEGEND_ROW_PAD_X: Pixels = px(8.);
pub(crate) const LEGEND_GAP: Pixels = px(10.);
pub(crate) const SWATCH_SIZE: Pixels = px(8.);
pub(crate) const SWATCH_RADIUS: Pixels = px(2.5);
pub(crate) const SHARE_WIDTH: Pixels = px(40.);
pub(crate) const SHARE_WIDTH_NARROW: Pixels = px(34.);

pub(crate) const DAILY_MARGIN_TOP: Pixels = px(12.);
pub(crate) const DAILY_HEAD_FONT_SIZE: Pixels = px(12.);
pub(crate) const SPARK_HEIGHT: Pixels = px(34.);
pub(crate) const SPARK_MARGIN_TOP: Pixels = px(8.);
pub(crate) const SPARK_FUTURE_HEIGHT: Pixels = px(2.);

pub(crate) const LIMITS_MARGIN_TOP: Pixels = px(16.);
pub(crate) const LIMITS_PAD_TOP: Pixels = px(14.);
pub(crate) const LIMITS_GAP_Y: Pixels = px(12.);
pub(crate) const LIMITS_GAP_X: Pixels = px(18.);
pub(crate) const LIMIT_LABEL_SIZE: Pixels = px(12.);
pub(crate) const LIMIT_VALUE_SIZE: Pixels = px(13.);
pub(crate) const THIN_HEIGHT: Pixels = px(4.);
pub(crate) const THIN_MARGIN_TOP: Pixels = px(7.);

pub(crate) const FOOT_MIN_HEIGHT: Pixels = px(44.);
pub(crate) const FOOT_PAD_TOP: Pixels = px(6.);
pub(crate) const FOOT_PAD_RIGHT: Pixels = px(2.);
pub(crate) const FOOT_PAD_BOTTOM: Pixels = px(2.);
pub(crate) const FOOT_PAD_LEFT: Pixels = px(12.);
pub(crate) const FOOT_FONT_SIZE: Pixels = px(12.5);
pub(crate) const ACTION_HEIGHT: Pixels = px(32.);
pub(crate) const ACTION_PAD_X: Pixels = px(14.);
pub(crate) const ACTION_FONT_SIZE: Pixels = px(13.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub tray_radius: Pixels,
    pub card: Hsla,
    pub card_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub well: Hsla,
    pub hover: Hsla,
    pub track: Hsla,
    pub fill: Hsla,
    pub spark: Hsla,
    pub accent: Hsla,
    pub warn: Hsla,
    pub warn_halo: BoxShadow,
    pub warn_text: Hsla,
    pub palette: [Hsla; 5],
    pub switch_radius: Pixels,
    pub pill_radius: Pixels,
    pub pill_bg: Hsla,
    pub pill_shadow: Vec<BoxShadow>,
    pub item_radius: Pixels,
    pub tip_bg: Hsla,
    pub tip_border: Hsla,
    pub tip_radius: Pixels,
    pub tip_shadow: Vec<BoxShadow>,
    pub action_radius: Pixels,
    pub action_shadow: Vec<BoxShadow>,
    pub action_strong_bg: Hsla,
    pub action_strong_fg: Hsla,
    pub action_strong_shadow: Vec<BoxShadow>,
    pub focus: Hsla,
}

impl Look {
    pub(crate) fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let warn = theme.amber;
        let line = theme.border;
        let card = theme.surface;

        let pill_bg = if dark { hex(0x2a2a2e) } else { card };
        let pill_shadow = if dark {
            vec![ring_shadow(rgba(255, 255, 255, 0.06))]
        } else {
            vec![
                ring_shadow(line),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.06)),
            ]
        };

        let tip_shadow = if dark {
            vec![
                css_shadow(8., 24., -6., rgba(0, 0, 0, 0.5)),
                css_shadow(2., 6., 0., rgba(0, 0, 0, 0.35)),
            ]
        } else {
            vec![
                css_shadow(8., 24., -6., rgba(0, 0, 0, 0.16)),
                css_shadow(2., 6., 0., rgba(0, 0, 0, 0.06)),
            ]
        };

        let action_shadow = vec![
            ring_shadow(line),
            css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
        ];
        let action_strong_shadow = vec![
            css_shadow(1., 2., 0., rgba(0, 0, 0, 0.12)),
            css_shadow(6., 14., -6., rgba(0, 0, 0, 0.35)),
        ];

        Self {
            tray: theme.subtle,
            tray_radius: theme.radius_lg + px(4.),
            card,
            card_radius: theme.radius_lg,
            card_shadow: theme.shadow_card.clone(),
            line,
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            faint: theme.placeholder,
            well: theme.subtle,
            hover: theme.subtle,
            track: if dark { hex(0x2a2a2e) } else { hex(0xefeff1) },
            fill: if dark { hex(0xb4b4ba) } else { hex(0x4a4a4f) },
            spark: if dark { hex(0x3a3a40) } else { hex(0xdcdce0) },
            accent: theme.blue,
            warn,
            warn_halo: BoxShadow {
                color: warn.opacity(0.22),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(3.),
                inset: false,
            },
            warn_text: if dark { theme.orange } else { theme.warning },
            palette: if dark {
                [
                    theme.blue,
                    theme.blue,
                    hex(0x0070d6),
                    hex(0x6b6b72),
                    hex(0x45454b),
                ]
            } else {
                [
                    theme.blue,
                    theme.blue,
                    hex(0xb4deff),
                    hex(0xa8a8ae),
                    hex(0xd4d4d8),
                ]
            },
            switch_radius: theme.radius,
            pill_radius: theme.radius - px(2.),
            pill_bg,
            pill_shadow,
            item_radius: theme.radius_sm + px(1.),
            tip_bg: theme.overlay,
            tip_border: line,
            tip_radius: (theme.radius_lg - px(6.)).max(px(4.)),
            tip_shadow,
            action_radius: theme.radius + px(4.),
            action_shadow,
            action_strong_bg: theme.primary,
            action_strong_fg: theme.on_primary,
            action_strong_shadow,
            focus: theme.focus,
        }
    }
}

fn ring_shadow(color: Hsla) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(1.),
        inset: false,
    }
}
