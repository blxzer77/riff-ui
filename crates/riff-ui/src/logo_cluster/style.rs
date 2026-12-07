//! Geometry, brand slot table, SVG paths, and theme tokens for [`super::LogoCluster`].

use std::f32::consts::TAU;

use gpui_kit::{BoxShadow, Hsla, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const BASE_SIZE: f32 = 320.0;
pub(crate) const MAX_WIDTH: f32 = 420.0;
pub(crate) const CENTER_DIAMETER: f32 = 132.0;
pub(crate) const CENTER_MARK_RATIO: f32 = 0.34;
pub(crate) const CENTER_MARK_VB: (f32, f32, f32, f32) = (0.0, 126.0, 1000.0, 749.0);
pub(crate) const BUBBLE_ICON_RATIO: f32 = 0.50;
pub(crate) const HOVER_SCALE: f32 = 1.12;

pub(crate) const ENTRANCE_SECS: f32 = 0.8;
pub(crate) const ORBIT_PERIOD_SECS: f32 = 48.0;

pub(crate) const DEFAULT_LABEL: &str =
    "The riff-uiux mark with company logos bouncing out around it";

/// Company logo rendered in one surrounding bubble of [`super::LogoCluster`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClusterBrand {
    Notion,
    Spotify,
    Stripe,
    GoogleCalendar,
    Linear,
    GitHub,
    Figma,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LogoSlot {
    pub brand: ClusterBrand,
    pub name: &'static str,
    pub dx: f32,
    pub dy: f32,
    pub diameter: f32,
    pub brand_color: Option<u32>,
}

/// Seven surrounding logo bubbles relative to center `(160, 160)` in 320×320 design units.
pub(crate) const SLOTS: [LogoSlot; 7] = [
    LogoSlot {
        brand: ClusterBrand::Notion,
        name: "Notion",
        dx: -29.0,
        dy: -97.0,
        diameter: 56.0,
        brand_color: None,
    },
    LogoSlot {
        brand: ClusterBrand::Spotify,
        name: "Spotify",
        dx: 82.0,
        dy: -67.0,
        diameter: 48.0,
        brand_color: Some(0x1ED760),
    },
    LogoSlot {
        brand: ClusterBrand::Stripe,
        name: "Stripe",
        dx: 96.0,
        dy: -14.0,
        diameter: 72.0,
        brand_color: Some(0x635BFF),
    },
    LogoSlot {
        brand: ClusterBrand::GoogleCalendar,
        name: "Google Calendar",
        dx: 53.0,
        dy: 86.0,
        diameter: 60.0,
        brand_color: Some(0x4285F4),
    },
    LogoSlot {
        brand: ClusterBrand::Linear,
        name: "Linear",
        dx: -63.0,
        dy: 70.0,
        diameter: 42.0,
        brand_color: Some(0x5E6AD2),
    },
    LogoSlot {
        brand: ClusterBrand::GitHub,
        name: "GitHub",
        dx: -88.0,
        dy: 64.0,
        diameter: 20.0,
        brand_color: None,
    },
    LogoSlot {
        brand: ClusterBrand::Figma,
        name: "Figma",
        dx: -93.0,
        dy: -1.0,
        diameter: 72.0,
        brand_color: Some(0xF24E1E),
    },
];

pub(crate) const RIFF_MARK_PATH: &str = "M249.658 595.345C249.658 611.89 263.072 625.303 279.617 625.303H499.315V844.996C499.315 861.541 485.901 874.954 469.356 874.954H29.9588C13.413 874.954 0 861.541 0 844.996V405.609C0 389.064 13.413 375.651 29.9588 375.651H249.658V595.345ZM998.63 844.996C998.63 861.541 985.216 874.954 968.671 874.954H778.93C762.385 874.954 748.971 861.541 748.971 844.996V625.303H968.671C985.216 625.303 998.63 638.717 998.63 655.261V844.996ZM748.971 625.303H499.315V405.609C499.315 389.064 485.901 375.651 469.356 375.651H249.658V155.958C249.658 139.413 263.072 126 279.617 126H719.012C735.557 126 748.971 139.413 748.971 155.958V625.303Z";

pub(crate) const NOTION_PATH: &str = "M45.393 0.182995L4.49201 3.25648C1.18211 3.4929 0 5.73891 0 8.33954V53.2597C0 55.2693 0.709265 57.0424 2.48243 59.2884L12.0575 71.8188C13.5942 73.8284 15.131 74.3012 18.0863 74.0648L65.607 71.2277C69.6262 70.9913 70.8083 69.0999 70.8083 65.9082V15.314C70.8083 13.659 70.2173 13.1862 68.2077 11.7677C68.0895 11.6494 67.9712 11.6494 67.853 11.5312L54.8498 2.429C51.7764 0.0647844 50.476 -0.171637 45.393 0.182995ZM19.1502 14.4865C15.2492 14.7229 14.4217 14.8411 12.1757 12.9498L6.61981 8.57597C6.02875 7.98491 6.26518 7.27565 7.80192 7.15744L47.1661 4.32038C50.476 4.08395 52.131 5.14785 53.4313 6.21175L60.1693 11.0584C60.524 11.1766 61.2332 12.0041 60.2875 12.0041L19.623 14.4865H19.1502ZM14.6581 65.4354V22.5248C14.6581 20.6335 15.2492 19.806 16.9042 19.6878L63.5974 16.9689C65.1342 16.8507 65.8435 17.7964 65.8435 19.6878V62.2437C65.8435 64.1351 65.4888 65.6718 63.0064 65.79L18.3227 68.3907C15.8403 68.6271 14.6581 67.6814 14.6581 65.4354ZM58.7508 24.8891C58.9872 26.1894 58.7508 27.4897 57.4505 27.6079L55.3227 28.0808V59.7613C53.4313 60.8252 51.7764 61.298 50.3578 61.298C48.1118 61.298 47.5208 60.5887 45.7476 58.461L31.5623 36.2373V57.6335L36.0543 58.6974C36.0543 58.6974 36.0543 61.298 32.508 61.298L22.5783 61.8891C22.3419 61.298 22.5783 59.8795 23.524 59.6431L26.1246 58.9338V30.5632L22.5783 30.2086C22.3419 28.9082 23.0511 27.0169 25.0607 26.8987L35.6997 26.1894L50.3578 48.6494V28.79L46.5751 28.3172C46.3387 26.7804 47.4026 25.5983 48.8211 25.4801L58.7508 24.8891Z";

pub(crate) const SPOTIFY_PATH: &str = "M12 0C5.4 0 0 5.4 0 12s5.4 12 12 12 12-5.4 12-12S18.66 0 12 0zm5.521 17.34c-.24.359-.66.48-1.021.24-2.82-1.74-6.36-2.101-10.561-1.141-.418.122-.779-.179-.899-.539-.12-.421.18-.78.54-.9 4.56-1.021 8.52-.6 11.64 1.32.42.18.479.659.301 1.02zm1.44-3.3c-.301.42-.841.6-1.262.3-3.239-1.98-8.159-2.58-11.939-1.38-.479.12-1.02-.12-1.14-.6-.12-.48.12-1.021.6-1.141C9.6 9.9 15 10.561 18.72 12.84c.361.181.54.78.241 1.2zm.12-3.36C15.24 8.4 8.82 8.16 5.16 9.301c-.6.179-1.2-.181-1.38-.721-.18-.601.18-1.2.72-1.381 4.26-1.26 11.28-1.02 15.721 1.621.539.3.719 1.02.419 1.56-.299.421-1.02.599-1.559.3z";

pub(crate) const STRIPE_PATH: &str = "M13.976 9.15c-2.172-.806-3.356-1.426-3.356-2.409 0-.831.683-1.305 1.901-1.305 2.227 0 4.515.858 6.09 1.631l.89-5.494C18.252.975 15.697 0 12.165 0 9.667 0 7.589.654 6.104 1.872 4.56 3.147 3.757 4.992 3.757 7.218c0 4.039 2.467 5.76 6.476 7.219 2.585.92 3.445 1.574 3.445 2.583 0 .98-.84 1.545-2.354 1.545-1.875 0-4.965-.921-6.99-2.109l-.9 5.555C5.175 22.99 8.385 24 11.714 24c2.641 0 4.843-.624 6.328-1.813 1.664-1.305 2.525-3.236 2.525-5.732 0-4.128-2.524-5.851-6.591-7.305z";

pub(crate) const GOOGLE_CALENDAR_PATH: &str = "M18.316 5.684H24v12.632h-5.684V5.684zM5.684 24h12.632v-5.684H5.684V24zM18.316 5.684V0H1.895A1.894 1.894 0 0 0 0 1.895v16.421h5.684V5.684h12.632zm-7.207 6.25v-.065c.272-.144.5-.349.687-.617s.279-.595.279-.982c0-.379-.099-.72-.3-1.025a2.05 2.05 0 0 0 -.832 -.714 2.703 2.703 0 0 0 -1.197 -.257c-.6 0-1.094.156-1.481.467-.386.311-.65.671-.793 1.078l1.085.452c.086-.249.224-.461.413-.633.189-.172.445-.257.767-.257.33 0 .602.088.816.264a.86 .86 0 0 1 .322 .703c0 .33-.12.589-.36.778-.24.19-.535.284-.886.284h-.567v1.085h.633c.407 0 .748.109 1.02.327.272.218.407.499.407.843 0 .336-.129.614-.387.832s-.565.327-.924.327c-.351 0-.651-.103-.897-.311-.248-.208-.422-.502-.521-.881l-1.096.452c.178.616.505 1.082.977 1.401.472.319.984.478 1.538.477a2.84 2.84 0 0 0 1.293 -.291c.382-.193.684-.458.902-.794.218-.336.327-.72.327-1.149 0-.429-.115-.797-.344-1.105a2.067 2.067 0 0 0 -.881 -.689zm2.093-1.931l.602.913L15 10.045v5.744h1.187V8.446h-.827l-2.158 1.557zM22.105 0h-3.289v5.184H24V1.895A1.894 1.894 0 0 0 22.105 0zm-3.289 23.5l4.684-4.684h-4.684V23.5zM0 22.105C0 23.152.848 24 1.895 24h3.289v-5.184H0v3.289z";

pub(crate) const LINEAR_PATHS: [&str; 4] = [
    "M1.22541 61.5228c-.2225-.9485.90748-1.5459 1.59638-.857L39.3342 97.1782c.6889.6889.0915 1.8189-.857 1.5964C20.0515 94.4522 5.54779 79.9485 1.22541 61.5228Z",
    "M0.00189135 46.8891c-.01764375.2833.08887215.5599.28957165.7606L52.3503 99.7085c.2007.2007.4773.3075.7606.2896 2.3692-.1476 4.6938-.46 6.9624-.9259.7645-.157 1.0301-1.0963.4782-1.6481L2.57595 39.4485c-.55186-.5519-1.49117-.2863-1.648174.4782-.465915 2.2686-.77832 4.5932-.92588465 6.9624Z",
    "M4.21093 29.7054c-.16649.3738-.08169.8106.20765 1.1l64.77602 64.776c.2894.2894.7262.3742 1.1.2077 1.7861-.7956 3.5171-1.6927 5.1855-2.684.5521-.328.6373-1.0867.1832-1.5407L8.43566 24.3367c-.45409-.4541-1.21271-.3689-1.54074.1832-.99132 1.6684-1.88843 3.3994-2.68399 5.1855Z",
    "M12.6587 18.074c-.3701-.3701-.393-.9637-.0443-1.3541C21.7795 6.45931 35.1114 0 49.9519 0 77.5927 0 100 22.4073 100 50.0481c0 14.8405-6.4593 28.1724-16.7199 37.3375-.3903.3487-.984.3258-1.3542-.0443L12.6587 18.074Z",
];

pub(crate) const GITHUB_PATH: &str = "M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12";

pub(crate) const FIGMA_PATH: &str = "M15.852 8.981h-4.588V0h4.588c2.476 0 4.49 2.014 4.49 4.49s-2.014 4.491-4.49 4.491zM12.735 7.51h3.117c1.665 0 3.019-1.355 3.019-3.019s-1.355-3.019-3.019-3.019h-3.117V7.51zM15.852 16.491c-2.476 0-4.49-2.014-4.49-4.49s2.014-4.491 4.49-4.491 4.49 2.014 4.49 4.491-2.014 4.49-4.49 4.49zm0-7.51c-1.665 0-3.019 1.355-3.019 3.019s1.355 3.019 3.019 3.019 3.019-1.355 3.019-3.019-1.355-3.019-3.019-3.019zM8.148 24c-2.476 0-4.49-2.014-4.49-4.49s2.014-4.491 4.49-4.491h4.49v4.491c0 2.476-2.014 4.49-4.49 4.49zm0-7.51c-1.665 0-3.019 1.355-3.019 3.019s1.355 3.019 3.019 3.019 3.019-1.355 3.019-3.019v-3.019H8.148zM8.148 8.981c-2.476 0-4.49-2.014-4.49-4.49S5.672 0 8.148 0h4.588v8.981H8.148zm0-7.51c-1.665 0-3.019 1.355-3.019 3.019s1.355 3.019 3.019 3.019h3.117V1.471H8.148zM8.148 16.491c-2.476 0-4.49-2.014-4.49-4.49s2.014-4.491 4.49-4.491h4.588v8.981H8.148zm0-7.51c-1.665 0-3.019 1.355-3.019 3.019s1.355 3.019 3.019 3.019h3.117V8.981H8.148z";

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub center_bg: Hsla,
    pub bubble_bg: Hsla,
    pub ink: Hsla,
    pub base_shadows: Vec<BoxShadow>,
    pub hover_shadows: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let ring_color = if dark {
            rgba(255, 255, 255, 0.08)
        } else {
            rgba(0, 0, 0, 0.06)
        };
        let ring = BoxShadow {
            color: ring_color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: false,
        };
        let base_shadows = vec![
            ring.clone(),
            css_shadow(1., 2., 0., rgba(0, 0, 0, if dark { 0.4 } else { 0.05 })),
            css_shadow(8., 20., -8., rgba(0, 0, 0, if dark { 0.6 } else { 0.12 })),
        ];
        let hover_shadows = vec![
            ring,
            css_shadow(2., 4., 0., rgba(0, 0, 0, if dark { 0.45 } else { 0.07 })),
            css_shadow(12., 28., -6., rgba(0, 0, 0, if dark { 0.72 } else { 0.16 })),
        ];
        Self {
            center_bg: if dark { hex(0x2A2A2E) } else { hex(0xFFFFFF) },
            bubble_bg: if dark { hex(0x232326) } else { hex(0xFFFFFF) },
            ink: if dark { hex(0xEDEDED) } else { hex(0x171717) },
            base_shadows,
            hover_shadows,
        }
    }
}

/// Clockwise orbit rotation angle in radians (`360°` per `48s` after `0.8s` entrance).
pub(crate) fn orbit_angle_rad(phase_secs: f32, reduced_motion: bool, frozen: bool) -> f32 {
    if reduced_motion {
        return 0.0;
    }
    if frozen {
        return (phase_secs / ORBIT_PERIOD_SECS).rem_euclid(1.0) * TAU;
    }
    if phase_secs <= ENTRANCE_SECS {
        0.0
    } else {
        ((phase_secs - ENTRANCE_SECS) / ORBIT_PERIOD_SECS).rem_euclid(1.0) * TAU
    }
}

/// Rotates `(dx, dy)` clockwise by `angle_rad` in Y-down screen coordinates.
pub(crate) fn orbit_position(dx: f32, dy: f32, angle_rad: f32) -> (f32, f32) {
    let (sin_a, cos_a) = angle_rad.sin_cos();
    (dx * cos_a - dy * sin_a, dx * sin_a + dy * cos_a)
}

/// Entrance progress `(pos_factor, scale, opacity)` for a bubble during `0..0.8s`.
pub(crate) fn bubble_entrance(
    phase_secs: f32,
    slot_idx: usize,
    reduced_motion: bool,
    frozen: bool,
) -> (f32, f32, f32) {
    if reduced_motion || frozen || phase_secs >= ENTRANCE_SECS {
        return (1.0, 1.0, 1.0);
    }
    let delay = 0.04 * slot_idx as f32;
    let dur = (ENTRANCE_SECS - delay).max(0.2);
    let t = ((phase_secs - delay) / dur).clamp(0.0, 1.0);
    let ease = 1.0 - (1.0 - t).powi(3);
    (ease, 0.65 + 0.35 * ease, (t * 2.5).clamp(0.0, 1.0))
}

/// Entrance progress `(scale, opacity)` for the center disc.
pub(crate) fn center_entrance(phase_secs: f32, reduced_motion: bool, frozen: bool) -> (f32, f32) {
    if reduced_motion || frozen || phase_secs >= 0.45 {
        return (1.0, 1.0);
    }
    let t = (phase_secs / 0.45).clamp(0.0, 1.0);
    let ease = 1.0 - (1.0 - t).powi(3);
    (0.84 + 0.16 * ease, ease)
}
