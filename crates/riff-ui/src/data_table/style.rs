//! Visual tokens and geometry for [`crate::data_table`], matching
//! `riff-uiux`'s `data-table.tsx` CSS.

use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const TRAY_PAD: Pixels = px(6.);
pub(crate) const HEAD_MIN_HEIGHT: Pixels = px(46.);
pub(crate) const HEAD_PAD_TOP: Pixels = px(9.);
pub(crate) const HEAD_PAD_RIGHT: Pixels = px(10.);
pub(crate) const HEAD_PAD_BOTTOM: Pixels = px(8.);
pub(crate) const HEAD_PAD_LEFT: Pixels = px(18.);
pub(crate) const HEAD_GAP: Pixels = px(10.);
pub(crate) const TITLE_FONT_SIZE: Pixels = px(15.);
pub(crate) const TITLE_LINE_HEIGHT: Pixels = px(22.);
pub(crate) const TITLE_ICON_SIZE: Pixels = px(18.);

pub(crate) const TOOL_SIZE: Pixels = px(28.);
pub(crate) const TOOL_ICON_SIZE: Pixels = px(15.);

pub(crate) const MIN_TABLE_WIDTH: f32 = 640.;
pub(crate) const CHECK_COL_WIDTH: f32 = 44.;
pub(crate) const ROW_HEIGHT: Pixels = px(44.);
pub(crate) const CELL_PAD_X: Pixels = px(14.);
pub(crate) const TH_PAD_X: Pixels = px(6.);
pub(crate) const TH_BTN_HEIGHT: Pixels = px(32.);
pub(crate) const TH_BTN_PAD_X: Pixels = px(8.);
pub(crate) const TH_BTN_GAP: Pixels = px(8.);
pub(crate) const TABLE_FONT_SIZE: Pixels = px(14.);
pub(crate) const TABLE_LINE_HEIGHT: Pixels = px(20.);
pub(crate) const COL_ICON_SIZE: Pixels = px(15.);
pub(crate) const SORT_ICON_SIZE: Pixels = px(11.);

pub(crate) const CHECK_SIZE: Pixels = px(16.);
pub(crate) const CHECK_RADIUS: Pixels = px(5.);
pub(crate) const CHECK_MARK_SIZE: Pixels = px(12.);

pub(crate) const LOGO_SIZE: Pixels = px(18.);
pub(crate) const LOGO_RADIUS: Pixels = px(5.);
pub(crate) const NAME_GAP: Pixels = px(10.);

pub(crate) const TAG_PAD_Y: Pixels = px(2.);
pub(crate) const TAG_PAD_X: Pixels = px(9.);
pub(crate) const TAG_FONT_SIZE: Pixels = px(13.);
pub(crate) const TAG_LINE_HEIGHT: Pixels = px(20.);

pub(crate) const FOOT_MIN_HEIGHT: Pixels = px(44.);
pub(crate) const FOOT_PAD_TOP: Pixels = px(6.);
pub(crate) const FOOT_PAD_RIGHT: Pixels = px(16.);
pub(crate) const FOOT_PAD_BOTTOM: Pixels = px(7.);
pub(crate) const FOOT_PAD_LEFT: Pixels = px(8.);
pub(crate) const ADD_HEIGHT: Pixels = px(30.);
pub(crate) const ADD_PAD_X: Pixels = px(10.);
pub(crate) const ADD_GAP: Pixels = px(8.);
pub(crate) const SUMMARY_FONT_SIZE: Pixels = px(13.);

/// Semantic color tone for a tag pill cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TagTone {
    #[default]
    Blue,
    Violet,
    Pink,
    Green,
    Amber,
    Gray,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TagLook {
    pub bg: Hsla,
    pub fg: Hsla,
    pub ring: Hsla,
}

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub tray_radius: Pixels,
    pub card: Hsla,
    pub card_border: Hsla,
    pub card_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub grid_border: Hsla,
    pub grid_empty: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
    pub range: Hsla,
    pub accent: Hsla,
    pub accent_ink: Hsla,
    pub active_blur: Hsla,
    pub col_active: Hsla,
    pub th_hover: Hsla,
    pub edit_bg: Hsla,
    pub pop_bg: Hsla,
    pub pop_radius: Pixels,
    pub pop_shadow: Vec<BoxShadow>,
    pub option_hover: Hsla,
    pub check_bg: Hsla,
    pub check_border: Hsla,
    pub check_border_hover: Hsla,
    pub check_fill: Hsla,
    pub check_mark: Hsla,
    pub underline: Hsla,
    pub wash: Hsla,
    pub wash_soft: Hsla,
    pub danger: Hsla,
    pub danger_hover: Hsla,
    pub danger_wash: Hsla,
    pub control_radius: Pixels,
    pub tag_radius: Pixels,
    pub focus: Hsla,
    pub dark: bool,
    pub blue: Hsla,
    pub purple: Hsla,
    pub pink: Hsla,
    pub green: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub amber: Hsla,
}

impl Look {
    pub(crate) fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        Self {
            tray: theme.subtle,
            tray_radius: theme.radius_lg + px(6.),
            card: theme.surface,
            card_border: theme.border,
            card_radius: theme.radius_lg,
            card_shadow: vec![css_shadow(
                1.,
                2.,
                0.,
                rgba(0, 0, 0, if dark { 0.4 } else { 0.06 }),
            )],
            grid_border: theme.border,
            grid_empty: if dark {
                rgba(255, 255, 255, 0.07)
            } else {
                hex(0xf0f0f0)
            },
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            faint: theme.placeholder,
            hover: theme.subtle,
            selected: if dark {
                theme.blue.opacity(0.12)
            } else {
                hex(0xf5f8ff)
            },
            range: if dark {
                theme.blue.opacity(0.16)
            } else {
                theme.blue.opacity(0.07)
            },
            accent: theme.blue,
            accent_ink: if dark { theme.info } else { theme.blue },
            active_blur: if dark {
                theme.blue.opacity(0.55)
            } else {
                hex(0xa9d9ff)
            },
            col_active: if dark {
                theme.blue.opacity(0.08)
            } else {
                hex(0xfafbff)
            },
            th_hover: theme.subtle,
            edit_bg: theme.surface,
            pop_bg: theme.overlay,
            pop_radius: (theme.radius_lg - px(4.)).max(px(6.)),
            pop_shadow: theme.shadow_popover.clone(),
            option_hover: theme.subtle,
            check_bg: theme.surface,
            check_border: theme.border_strong,
            check_border_hover: if dark {
                rgba(255, 255, 255, 0.36)
            } else {
                hex(0xa3a3a3)
            },
            check_fill: theme.primary,
            check_mark: theme.on_primary,
            underline: if dark {
                rgba(255, 255, 255, 0.22)
            } else {
                hex(0xd4d4d4)
            },
            wash: theme.subtle,
            wash_soft: theme.subtle,
            danger: theme.red,
            danger_hover: if dark { theme.danger } else { theme.red },
            danger_wash: theme.red.opacity(if dark { 0.14 } else { 0.08 }),
            control_radius: theme.radius_sm + px(1.),
            tag_radius: theme.radius_sm,
            focus: theme.focus,
            dark,
            blue: theme.blue,
            purple: theme.purple,
            pink: theme.pink,
            green: theme.green,
            success: theme.success,
            warning: theme.warning,
            amber: theme.amber,
        }
    }

    pub(crate) fn tag(&self, tone: TagTone) -> TagLook {
        if self.dark {
            match tone {
                TagTone::Blue => TagLook {
                    bg: self.blue.opacity(0.16),
                    fg: hex(0x8bcbfe),
                    ring: self.blue.opacity(0.28),
                },
                TagTone::Violet => TagLook {
                    bg: self.purple.opacity(0.18),
                    fg: self.purple,
                    ring: self.purple.opacity(0.30),
                },
                TagTone::Pink => TagLook {
                    bg: self.pink.opacity(0.16),
                    fg: self.pink,
                    ring: self.pink.opacity(0.28),
                },
                TagTone::Green => TagLook {
                    bg: self.green.opacity(0.14),
                    fg: self.green,
                    ring: self.green.opacity(0.26),
                },
                TagTone::Amber => TagLook {
                    bg: self.amber.opacity(0.14),
                    fg: self.amber,
                    ring: self.amber.opacity(0.26),
                },
                TagTone::Gray => TagLook {
                    bg: hex(0x2a2a2d),
                    fg: hex(0xc4c4c4),
                    ring: rgba(255, 255, 255, 0.08),
                },
            }
        } else {
            match tone {
                TagTone::Blue => TagLook {
                    bg: hex(0xeef7ff),
                    fg: self.blue,
                    ring: hex(0xdcefff),
                },
                TagTone::Violet => TagLook {
                    bg: hex(0xf4f0ff),
                    fg: self.purple,
                    ring: hex(0xeee3fb),
                },
                TagTone::Pink => TagLook {
                    bg: hex(0xfff0f6),
                    fg: hex(0xc21f78),
                    ring: hex(0xfce1f0),
                },
                TagTone::Green => TagLook {
                    bg: hex(0xeef9f3),
                    fg: self.success,
                    ring: hex(0xd7f0e1),
                },
                TagTone::Amber => TagLook {
                    bg: hex(0xfff4e8),
                    fg: self.warning,
                    ring: hex(0xf8eecd),
                },
                TagTone::Gray => TagLook {
                    bg: hex(0xf5f5f5),
                    fg: hex(0x525252),
                    ring: hex(0xebebeb),
                },
            }
        }
    }
}
