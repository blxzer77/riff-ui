//! Visual tokens for [`super::MissionControl`] (`.ui-mc`) and
//! [`crate::mission_timeline::MissionTimeline`] (`.ui-mt`).

use gpui_kit::{BoxShadow, Hsla, Rgba, hsla, point, px};

use crate::theme::RiffTheme;

pub const GAP: f32 = 16.;
pub const FLEET_COL_W: f32 = 664.;
pub const TIMELINE_SIDE_W: f32 = 340.;
pub const STACK_BP: f32 = 860.;

#[derive(Clone, Debug)]
pub struct Look {
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub track: Hsla,
    pub card: Hsla,
    pub panel: Hsla,
    pub chip_shadow: Vec<BoxShadow>,
    pub stroke: Vec<BoxShadow>,
    pub r_lg: f32,
}

fn hex(rgb: u32) -> Hsla {
    Rgba {
        r: ((rgb >> 16) & 0xff) as f32 / 255.,
        g: ((rgb >> 8) & 0xff) as f32 / 255.,
        b: (rgb & 0xff) as f32 / 255.,
        a: 1.,
    }
    .into()
}

fn ring(color: Hsla, w: f32) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(w),
        inset: false,
    }
}

fn drop(y: f32, blur: f32, color: Hsla) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(0.),
        inset: false,
    }
}

impl Look {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let r_lg = f32::from(theme.radius_lg);
        if theme.mode.is_dark() {
            Self {
                ink: theme.ink,
                text: theme.muted,
                muted: hex(0x7c7c82),
                track: theme.subtle,
                card: hex(0x2e2e33),
                panel: theme.surface,
                chip_shadow: vec![
                    ring(hex(0x34343a), 1.),
                    drop(1., 2., hsla(0., 0., 0., 0.40)),
                ],
                stroke: theme.shadow_card.clone(),
                r_lg,
            }
        } else {
            Self {
                ink: theme.ink,
                text: theme.muted,
                muted: hex(0x8a8a8a),
                track: theme.subtle,
                card: hex(0xffffff),
                panel: theme.surface,
                chip_shadow: vec![
                    ring(hex(0xe6e6e6), 1.),
                    drop(1., 2., hsla(0., 0., 0., 0.05)),
                ],
                stroke: theme.shadow_card.clone(),
                r_lg,
            }
        }
    }
}
