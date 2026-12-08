//! Visual tokens for [`super::DecisionCard`] (`.ui-dc`).

use gpui_kit::{BoxShadow, Hsla, Rgba, hsla, point, px};

use crate::theme::RiffTheme;

pub const NARROW_BP: f32 = 420.;

#[derive(Clone, Debug)]
pub struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub surface: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub line: Hsla,
    pub fill: Hsla,
    pub well: Hsla,
    pub wait_bg: Hsla,
    pub wait_fg: Hsla,
    pub wire_ink: Hsla,
    pub wire_mid: Hsla,
    pub wire_soft: Hsla,
    pub placeholder: Hsla,
    pub shadow_card: Vec<BoxShadow>,
    pub shadow_key: Vec<BoxShadow>,
    pub tray_radius: f32,
    pub body_radius: f32,
    pub row_radius: f32,
    pub key_radius: f32,
    pub badge_radius: f32,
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
        let r_sm = f32::from(theme.radius_sm);
        if theme.mode.is_dark() {
            let line = theme.border;
            Self {
                tray: theme.subtle,
                card: hex(0x232326),
                surface: theme.surface,
                ink: theme.ink,
                text: theme.muted,
                muted: hex(0x7c7c82),
                line,
                fill: theme.subtle,
                well: theme.subtle,
                wait_bg: hex(0x3a2712),
                wait_fg: theme.warning,
                wire_ink: hsla(0., 0., 1., 0.50),
                wire_mid: hsla(0., 0., 1., 0.20),
                wire_soft: hsla(0., 0., 1., 0.08),
                placeholder: theme.placeholder,
                shadow_card: theme.shadow_card.clone(),
                shadow_key: vec![ring(line, 1.), drop(1., 2., hsla(0., 0., 0., 0.30))],
                tray_radius: r_lg + 2.,
                body_radius: (r_lg - 2.).max(6.),
                row_radius: r_sm + 1.,
                key_radius: (r_sm - 1.).max(3.),
                badge_radius: (r_sm - 2.).max(3.),
            }
        } else {
            let line = theme.border;
            Self {
                tray: theme.subtle,
                card: hex(0xffffff),
                surface: theme.surface,
                ink: theme.ink,
                text: theme.muted,
                muted: hex(0x8a8a8a),
                line,
                fill: theme.subtle,
                well: theme.subtle,
                wait_bg: hex(0xfff1e0),
                wait_fg: theme.warning,
                wire_ink: hsla(0., 0., 0., 0.42),
                wire_mid: hsla(0., 0., 0., 0.16),
                wire_soft: hsla(0., 0., 0., 0.07),
                placeholder: theme.placeholder,
                shadow_card: theme.shadow_card.clone(),
                shadow_key: vec![ring(line, 1.), drop(1., 2., hsla(0., 0., 0., 0.04))],
                tray_radius: r_lg + 2.,
                body_radius: (r_lg - 2.).max(6.),
                row_radius: r_sm + 1.,
                key_radius: (r_sm - 1.).max(3.),
                badge_radius: (r_sm - 2.).max(3.),
            }
        }
    }
}
