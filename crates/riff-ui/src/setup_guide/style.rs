use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const MAX_WIDTH: Pixels = px(320.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub card: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub icon: Hsla,
    pub track: Hsla,
    pub accent: Hsla,
    pub edit_fg: Hsla,
    pub open_bg: Hsla,
    pub dot: Hsla,
    pub dot_hover: Hsla,
    pub locked_mark: Hsla,
    pub icon_hover_bg: Hsla,
    pub panel_radius: Pixels,
    pub group_radius: Pixels,
    pub edit_radius: Pixels,
    pub icon_btn_radius: Pixels,
    pub task_radius: Pixels,
    pub shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let shadow = vec![
            BoxShadow {
                color: rgba(0, 0, 0, if dark { 0.40 } else { 0.03 }),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
                inset: false,
            },
            BoxShadow {
                color: rgba(0, 0, 0, if dark { 0.35 } else { 0.035 }),
                offset: point(px(0.), px(8.)),
                blur_radius: px(24.),
                spread_radius: px(0.),
                inset: false,
            },
        ];

        Self {
            card: theme.surface,
            line: theme.border,
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            icon: theme.muted,
            track: if dark {
                rgba(255, 255, 255, 0.10)
            } else {
                hex(0xececec)
            },
            accent: theme.blue,
            edit_fg: if dark { theme.info } else { theme.blue },
            open_bg: theme.subtle,
            dot: if dark { hex(0x3a3a3f) } else { hex(0xe1e3e8) },
            dot_hover: if dark { hex(0x4a4a50) } else { hex(0xd3d7de) },
            locked_mark: theme.placeholder,
            icon_hover_bg: theme.subtle,
            panel_radius: theme.radius_lg + px(4.),
            group_radius: (theme.radius_lg - px(4.)).max(px(0.)),
            edit_radius: (theme.radius_sm - px(1.)).max(px(0.)),
            icon_btn_radius: theme.radius_sm,
            task_radius: theme.radius_sm + px(3.),
            shadow,
        }
    }
}
