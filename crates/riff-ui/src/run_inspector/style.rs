//! Visual tokens and formatting helpers for [`super::RunInspector`] (`.ui-rin`).

use gpui_kit::{BoxShadow, Hsla, Rgba, hsla, point, px};

use crate::theme::RiffTheme;

pub const DETAILS_MAX_W: f32 = 680.;
pub const CARD_W: f32 = 300.;
pub const LEVEL_GAP_Y: f32 = 40.;
pub const COL_GAP_X: f32 = 12.;
pub const BESIDE_GAP_X: f32 = 56.;
pub const NARROW_BP: f32 = 720.;

#[derive(Clone, Debug)]
pub struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub track: Hsla,
    pub fill: Hsla,
    pub chip: Hsla,
    pub picked: Hsla,
    pub accent: Hsla,
    pub link: Hsla,
    pub dot_fill: Hsla,
    pub llm_bg: Hsla,
    pub llm_edge: Hsla,
    pub tool_bg: Hsla,
    pub tool_edge: Hsla,
    pub error_bg: Hsla,
    pub error_edge: Hsla,
    pub error_fg: Hsla,
    pub brand_bg: Hsla,
    pub brand_fg: Hsla,
    pub ok_bg: Hsla,
    pub ok_fg: Hsla,
    pub warn_bg: Hsla,
    pub warn_fg: Hsla,
    pub shadow_card: Vec<BoxShadow>,
    pub shadow_avatar: Vec<BoxShadow>,
    pub r_lg: f32,
    pub r_sm: f32,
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
                ink: theme.ink,
                text: theme.muted,
                muted: hex(0x7c7c82),
                faint: theme.placeholder,
                track: hex(0x2a2a2e),
                fill: theme.subtle,
                chip: hex(0x26262a),
                picked: hex(0x162b3f),
                accent: theme.blue,
                link: theme.info,
                dot_fill: hex(0x111113),
                llm_bg: hex(0x39244c),
                llm_edge: hex(0x6f4793),
                tool_bg: hex(0x15303b),
                tool_edge: hex(0x0a85b8),
                error_bg: hex(0x3b1c14),
                error_edge: hex(0x7a3725),
                error_fg: theme.danger,
                brand_bg: hex(0x16243f),
                brand_fg: hex(0x8ab4ff),
                ok_bg: hex(0x123020),
                ok_fg: theme.green,
                warn_bg: hex(0x3a2610),
                warn_fg: theme.warning,
                shadow_card: theme.shadow_card.clone(),
                shadow_avatar: vec![ring(line, 1.), drop(1., 2., hsla(0., 0., 0., 0.35))],
                r_lg,
                r_sm,
            }
        } else {
            let line = theme.border;
            Self {
                tray: theme.subtle,
                card: hex(0xffffff),
                ink: theme.ink,
                text: theme.muted,
                muted: hex(0x8a8a8a),
                faint: theme.placeholder,
                track: hex(0xf3f3f3),
                fill: theme.subtle,
                chip: hex(0xf5f5f5),
                picked: hex(0xeaf6ff),
                accent: theme.blue,
                link: hex(0x83c7fe),
                dot_fill: hex(0xffffff),
                llm_bg: hex(0xf1e9fb),
                llm_edge: hex(0xd0b7ee),
                tool_bg: hex(0xe2f1f6),
                tool_edge: hex(0xa9d2e2),
                error_bg: hex(0xfdecea),
                error_edge: hex(0xff8a7a),
                error_fg: theme.danger,
                brand_bg: hex(0xeaf1ff),
                brand_fg: hex(0x2456d6),
                ok_bg: hex(0xe6f6ed),
                ok_fg: theme.success,
                warn_bg: hex(0xfff1e0),
                warn_fg: theme.warning,
                shadow_card: theme.shadow_card.clone(),
                shadow_avatar: vec![ring(line, 1.), drop(1., 2., hsla(0., 0., 0., 0.06))],
                r_lg,
                r_sm,
            }
        }
    }
}

pub fn format_cost(amount: f64) -> String {
    if amount <= 0.0 {
        "$0".to_owned()
    } else if amount < 0.01 {
        format!("${amount:.3}")
    } else {
        format!("${amount:.2}")
    }
}

pub fn format_duration(ms: u64) -> String {
    if ms < 10_000 {
        format!("{:.1}s", ms as f64 / 1000.0)
    } else {
        let secs = ((ms as f64) / 1000.0).round() as u64;
        if secs < 60 {
            format!("{secs}s")
        } else if secs < 600 {
            format!("{}m {:02}s", secs / 60, secs % 60)
        } else if secs < 3600 {
            format!("{}m", secs / 60)
        } else {
            format!("{}h {:02}m", secs / 3600, (secs / 60) % 60)
        }
    }
}

pub fn format_tokens(count: u64) -> String {
    if count >= 1_000_000 {
        if count >= 10_000_000 {
            format!("{}M", ((count as f64) / 1_000_000.0).round() as u64)
        } else {
            format!("{:.1}M", count as f64 / 1_000_000.0)
        }
    } else if count >= 1_000 {
        if count >= 10_000 {
            format!("{}k", ((count as f64) / 1_000.0).round() as u64)
        } else {
            format!("{:.1}k", count as f64 / 1_000.0)
        }
    } else {
        count.to_string()
    }
}

pub fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|part| part.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}
