//! Geometry, SVG paths, colors, gradients, and pulse timing for [`super::OutreachBranches`].

use gpui_kit::base::Easing;

pub(crate) const VIEW_W: f32 = 320.0;
pub(crate) const VIEW_H: f32 = 240.0;
pub(crate) const ASPECT_RATIO: f32 = 3.0 / 2.0;
pub(crate) const DEFAULT_WIDTH: f32 = 360.0;
pub(crate) const RAST_W: u32 = 640;
pub(crate) const RAST_H: u32 = 480;

pub(crate) const PULSE_PERIOD_SECS: f32 = 4.2;
pub(crate) const BRANCH_STAGGER_SECS: f32 = 0.6;
pub(crate) const BRANCH_END_FRAC: f32 = 0.40;
pub(crate) const WRAP_START_FRAC: f32 = 0.233;
pub(crate) const WRAP_END_FRAC: f32 = 0.618;

pub(crate) const PULSE_DASHES: [(f32, f32); 4] =
    [(36.0, 0.18), (25.0, 0.38), (15.0, 0.70), (7.0, 1.0)];

pub(crate) const DEFAULT_LABEL: &str = "Lines branching out to Gmail, Slack and Notion tiles";

pub(crate) const BRANCH_CENTER: &str = "M160 52 V120";
pub(crate) const BRANCH_LEFT: &str = "M160 52 C 160 86, 72 86, 72 130";
pub(crate) const BRANCH_RIGHT: &str = "M160 52 C 160 86, 248 86, 248 130";

#[derive(Clone, Copy, Debug)]
pub(crate) struct TileRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub rx: f32,
}

pub(crate) const LEFT_TILE: TileRect = TileRect {
    x: 44.0,
    y: 130.0,
    w: 56.0,
    h: 56.0,
    rx: 12.0,
};

pub(crate) const RIGHT_TILE: TileRect = TileRect {
    x: 220.0,
    y: 130.0,
    w: 56.0,
    h: 56.0,
    rx: 12.0,
};

pub(crate) const MID_TILE: TileRect = TileRect {
    x: 128.0,
    y: 120.0,
    w: 64.0,
    h: 64.0,
    rx: 14.0,
};

/// Ordered `[branch_0_center, branch_1_left, branch_2_right]`.
pub(crate) const BRANCH_SPECS: [(&str, TileRect); 3] = [
    (BRANCH_CENTER, MID_TILE),
    (BRANCH_LEFT, LEFT_TILE),
    (BRANCH_RIGHT, RIGHT_TILE),
];

pub(crate) const GMAIL_VB_W: f32 = 56.4108;
pub(crate) const GMAIL_RIGHT_BAR: &str = "M44.2255 5.76727H56.4051V41.0239C56.4051 43.148 54.683 44.8701 52.5589 44.8701H46.1486C45.8961 44.8701 45.646 44.8204 45.4127 44.7237C45.1794 44.6271 44.9674 44.4854 44.7888 44.3069C44.6102 44.1283 44.4686 43.9163 44.3719 43.683C44.2753 43.4497 44.2255 43.1996 44.2255 42.947V5.76727Z";
pub(crate) const GMAIL_LEFT_BAR: &str = "M12.1796 5.76727H0V41.0239C0 43.148 1.72213 44.8701 3.84618 44.8701H10.2565C10.509 44.8701 10.7591 44.8204 10.9924 44.7237C11.2257 44.6271 11.4377 44.4854 11.6163 44.3069C11.7949 44.1283 11.9365 43.9163 12.0332 43.683C12.1298 43.4497 12.1796 43.1996 12.1796 42.947V5.76727Z";
pub(crate) const GMAIL_TOP_V: &str = "M10.0085 1.42778C7.43377 -0.736342 3.5924 -0.403647 1.42828 2.17105C-0.735843 4.74543 -0.403148 8.58681 2.17155 10.7512L26.5557 31.2479C27.0178 31.6362 27.602 31.8492 28.2056 31.8492C28.8091 31.8492 29.3934 31.6362 29.8554 31.2479L54.2396 10.7509C56.814 8.58681 57.1467 4.74543 54.9825 2.17073C52.8184 -0.403648 48.977 -0.736342 46.4027 1.42778L28.2054 16.724L10.0085 1.42778Z";

pub(crate) const NOTION_VB_W: f32 = 70.808;
pub(crate) const NOTION_VB_H: f32 = 74.12;
pub(crate) const NOTION_PAGE: &str = "M4.49207 3.25638L45.393 0.182895C50.3579 -0.289949 51.6582 0.0646841 54.8499 2.31069L67.9713 11.5311C70.0991 13.0679 70.8084 13.5407 70.8084 15.3139V65.7899C70.8084 68.9816 69.6263 70.873 65.6071 71.1094L18.0863 73.9465C15.0128 74.0647 13.5943 73.7101 12.0576 71.7005L2.48248 59.2883C0.709318 56.9241 5.27941e-05 55.2692 5.27941e-05 53.2596V8.33945C5.27941e-05 5.73881 1.18216 3.4928 4.49207 3.25638Z";
pub(crate) const NOTION_MARK: &str = "M45.393 0.182995L4.49201 3.25648C1.18211 3.4929 0 5.73891 0 8.33954V53.2597C0 55.2693 0.709265 57.0424 2.48243 59.2884L12.0575 71.8188C13.5942 73.8284 15.131 74.3012 18.0863 74.0648L65.607 71.2277C69.6262 70.9913 70.8083 69.0999 70.8083 65.9082V15.314C70.8083 13.659 70.2173 13.1862 68.2077 11.7677C68.0895 11.6494 67.9712 11.6494 67.853 11.5312L54.8498 2.429C51.7764 0.0647844 50.476 -0.171637 45.393 0.182995ZM19.1502 14.4865C15.2492 14.7229 14.4217 14.8411 12.1757 12.9498L6.61981 8.57597C6.02875 7.98491 6.26518 7.27565 7.80192 7.15744L47.1661 4.32038C50.476 4.08395 52.131 5.14785 53.4313 6.21175L60.1693 11.0584C60.524 11.1766 61.2332 12.0041 60.2875 12.0041L19.623 14.4865H19.1502ZM14.6581 65.4354V22.5248C14.6581 20.6335 15.2492 19.806 16.9042 19.6878L63.5974 16.9689C65.1342 16.8507 65.8435 17.7964 65.8435 19.6878V62.2437C65.8435 64.1351 65.4888 65.6718 63.0064 65.79L18.3227 68.3907C15.8403 68.6271 14.6581 67.6814 14.6581 65.4354ZM58.7508 24.8891C58.9872 26.1894 58.7508 27.4897 57.4505 27.6079L55.3227 28.0808V59.7613C53.4313 60.8252 51.7764 61.298 50.3578 61.298C48.1118 61.298 47.5208 60.5887 45.7476 58.461L31.5623 36.2373V57.6335L36.0543 58.6974C36.0543 58.6974 36.0543 61.298 32.508 61.298L22.5783 61.8891C22.3419 61.298 22.5783 59.8795 23.524 59.6431L26.1246 58.9338V30.5632L22.5783 30.2086C22.3419 28.9082 23.0511 27.0169 25.0607 26.8987L35.6997 26.1894L50.3578 48.6494V28.79L46.5751 28.3172C46.3387 26.7804 47.4026 25.5983 48.8211 25.4801L58.7508 24.8891Z";

pub(crate) const SLACK_VB_W: f32 = 49.883;
pub(crate) const SLACK_VB_H: f32 = 49.877;

pub(crate) const fn rgb_u8(r: u8, g: u8, b: u8) -> [f32; 3] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

pub(crate) const SLACK_BLUE: [f32; 3] = rgb_u8(0x36, 0xC5, 0xF0);
pub(crate) const SLACK_GREEN: [f32; 3] = rgb_u8(0x2E, 0xB6, 0x7D);
pub(crate) const SLACK_RED: [f32; 3] = rgb_u8(0xE0, 0x1E, 0x5A);
pub(crate) const SLACK_YELLOW: [f32; 3] = rgb_u8(0xEC, 0xB2, 0x2E);

pub(crate) const GMAIL_LEFT_COLOR: [f32; 3] = rgb_u8(0xFC, 0x41, 0x3D);

pub(crate) const GMAIL_RIGHT_STOPS: [(f32, [f32; 3]); 6] = [
    (0.00, rgb_u8(0x60, 0xD6, 0x73)),
    (0.17, rgb_u8(0x42, 0xC8, 0x68)),
    (0.39, rgb_u8(0x0E, 0xBC, 0x5F)),
    (0.62, rgb_u8(0x00, 0xA9, 0xBB)),
    (0.86, rgb_u8(0x3C, 0x90, 0xFF)),
    (1.00, rgb_u8(0x31, 0x86, 0xFF)),
];

pub(crate) const GMAIL_V_STOPS: [(f32, [f32; 3]); 7] = [
    (0.08, rgb_u8(0xFF, 0x63, 0xA0)),
    (0.30, rgb_u8(0xFC, 0x41, 0x3D)),
    (0.65, rgb_u8(0xFC, 0x41, 0x3D)),
    (0.72, rgb_u8(0xFC, 0x5C, 0x30)),
    (0.86, rgb_u8(0xFE, 0xB1, 0x0C)),
    (0.91, rgb_u8(0xFE, 0xC7, 0x00)),
    (0.96, rgb_u8(0xFF, 0xDB, 0x0F)),
];

pub(crate) const GLOW_STOPS: [(f32, [f32; 3]); 4] = [
    (0.00, rgb_u8(0xFF, 0xA0, 0xAB)),
    (0.33, rgb_u8(0xFF, 0xB8, 0x9E)),
    (0.66, rgb_u8(0xC8, 0xA8, 0xE5)),
    (1.00, rgb_u8(0xA8, 0xB5, 0xFF)),
];

pub(crate) const PULSE_STOPS: [(f32, [f32; 3]); 4] = [
    (0.000, rgb_u8(0xFF, 0x8A, 0x96)),
    (0.333, rgb_u8(0xFF, 0xA7, 0x7F)),
    (0.667, rgb_u8(0xB9, 0x8E, 0xE5)),
    (1.000, rgb_u8(0x8E, 0x9D, 0xFF)),
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    pub branch_stroke: [f32; 4],
    pub tile_fill: [f32; 3],
    pub tile_stroke: [f32; 4],
    pub tile_shadow_alpha: f32,
    pub tile_sliver: [f32; 3],
    pub notion_page: [f32; 3],
    pub notion_mark: [f32; 3],
}

impl Look {
    pub fn for_mode(dark: bool) -> Self {
        if dark {
            Self {
                branch_stroke: [1.0, 1.0, 1.0, 0.14],
                tile_fill: rgb_u8(0x23, 0x23, 0x26),
                tile_stroke: [1.0, 1.0, 1.0, 0.08],
                tile_shadow_alpha: 0.40,
                tile_sliver: rgb_u8(0x1A, 0x1A, 0x1C),
                notion_page: rgb_u8(0x19, 0x19, 0x19),
                notion_mark: rgb_u8(0xED, 0xED, 0xED),
            }
        } else {
            Self {
                branch_stroke: [228.0 / 255.0, 231.0 / 255.0, 236.0 / 255.0, 1.0],
                tile_fill: rgb_u8(0xFF, 0xFF, 0xFF),
                tile_stroke: [228.0 / 255.0, 231.0 / 255.0, 236.0 / 255.0, 1.0],
                tile_shadow_alpha: 0.06,
                tile_sliver: rgb_u8(0xEA, 0xEC, 0xEF),
                notion_page: rgb_u8(0xFF, 0xFF, 0xFF),
                notion_mark: rgb_u8(0x17, 0x17, 0x17),
            }
        }
    }
}

#[inline]
pub(crate) fn sample_rgb_stops(stops: &[(f32, [f32; 3])], t: f32) -> [f32; 3] {
    if t <= stops[0].0 {
        return stops[0].1;
    }
    for pair in stops.windows(2) {
        let (t0, c0) = pair[0];
        let (t1, c1) = pair[1];
        if t <= t1 {
            let f = ((t - t0) / (t1 - t0).max(1e-6)).clamp(0.0, 1.0);
            return [
                c0[0] + (c1[0] - c0[0]) * f,
                c0[1] + (c1[1] - c0[1]) * f,
                c0[2] + (c1[2] - c0[2]) * f,
            ];
        }
    }
    stops[stops.len() - 1].1
}

#[inline]
pub(crate) fn sample_rgba_stops(stops: &[(f32, [f32; 4])], t: f32) -> [f32; 4] {
    if t <= stops[0].0 {
        return stops[0].1;
    }
    for pair in stops.windows(2) {
        let (t0, c0) = pair[0];
        let (t1, c1) = pair[1];
        if t <= t1 {
            let f = ((t - t0) / (t1 - t0).max(1e-6)).clamp(0.0, 1.0);
            return [
                c0[0] + (c1[0] - c0[0]) * f,
                c0[1] + (c1[1] - c0[1]) * f,
                c0[2] + (c1[2] - c0[2]) * f,
                c0[3] + (c1[3] - c0[3]) * f,
            ];
        }
    }
    stops[stops.len() - 1].1
}

/// Samples the horizontal pastel pulse gradient across `x = 40..280`.
#[inline]
pub(crate) fn sample_pulse_color(vx: f32) -> [f32; 3] {
    let t = ((vx - 40.0) / 240.0).clamp(0.0, 1.0);
    sample_rgb_stops(&PULSE_STOPS, t)
}

/// Samples the middle tile colored bottom edge gradient across `x = 128..192`.
#[inline]
pub(crate) fn sample_bottom_edge_color(vx: f32, edge_gray: [f32; 4]) -> [f32; 4] {
    let t = ((vx - MID_TILE.x) / MID_TILE.w).clamp(0.0, 1.0);
    let stops: [(f32, [f32; 4]); 6] = [
        (0.00, edge_gray),
        (0.18, [1.0, 181.0 / 255.0, 188.0 / 255.0, 1.0]),
        (0.40, [1.0, 197.0 / 255.0, 171.0 / 255.0, 1.0]),
        (0.60, [213.0 / 255.0, 187.0 / 255.0, 239.0 / 255.0, 1.0]),
        (0.82, [181.0 / 255.0, 192.0 / 255.0, 1.0, 1.0]),
        (1.00, edge_gray),
    ];
    sample_rgba_stops(&stops, t)
}

/// Evaluates the normalized (`pathLength = 100`) pulse center position `s_center`
/// (`-18 -> +118`) along a branch or tile perimeter wrap for `branch` (`0..=2`).
pub(crate) fn pulse_center_u(
    t_secs: f32,
    branch: usize,
    start_frac: f32,
    end_frac: f32,
) -> Option<f32> {
    let delay = branch as f32 * BRANCH_STAGGER_SECS;
    if t_secs < delay {
        return None;
    }
    let phase = ((t_secs - delay) / PULSE_PERIOD_SECS).rem_euclid(1.0);
    if !(start_frac..=end_frac).contains(&phase) {
        return None;
    }
    let u = ((phase - start_frac) / (end_frac - start_frac)).clamp(0.0, 1.0);
    let ease = Easing::cubic_bezier(0.7, 0.0, 0.3, 1.0).expect("valid control points");
    Some(-18.0 + 136.0 * ease.sample(u))
}
