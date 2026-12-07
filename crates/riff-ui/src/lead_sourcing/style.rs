//! Geometry, SVG path data, color tokens, and gradient stops for [`super::LeadSourcing`].

pub(crate) const VIEW_W: f32 = 320.0;
pub(crate) const VIEW_H: f32 = 240.0;
pub(crate) const ASPECT_RATIO: f32 = 3.0 / 2.0;
pub(crate) const DEFAULT_WIDTH: f32 = 360.0;
pub(crate) const RAST_W: u32 = 640;
pub(crate) const RAST_H: u32 = 480;

pub(crate) const SHINE_PERIOD_SECS: f32 = 3.6;
pub(crate) const SHINE_SWEEP_FRAC: f32 = 0.3;

pub(crate) const DEFAULT_LABEL: &str =
    "A ChatGPT tile connected to Gmail and Grok, surrounded by empty tiles";

pub(crate) const LINE_X0: f32 = 25.0;
pub(crate) const LINE_X1: f32 = 295.0;
pub(crate) const LINE_Y: f32 = 120.0;
pub(crate) const LINE_STROKE_W: f32 = 1.5;

pub(crate) const ECHO_FADE_RADIUS: f32 = 78.0;
pub(crate) const ECHO_FADE_INNER: f32 = 0.38;

#[derive(Clone, Copy, Debug)]
pub(crate) struct TileRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub rx: f32,
}

pub(crate) const LEFT_TILE: TileRect = TileRect {
    x: 45.0,
    y: 95.0,
    w: 50.0,
    h: 50.0,
    rx: 10.0,
};

pub(crate) const RIGHT_TILE: TileRect = TileRect {
    x: 225.0,
    y: 95.0,
    w: 50.0,
    h: 50.0,
    rx: 10.0,
};

pub(crate) const MID_TILE: TileRect = TileRect {
    x: 128.0,
    y: 88.0,
    w: 64.0,
    h: 64.0,
    rx: 14.0,
};

/// 4 diagonal empty echo tiles with their radial fade inner-corner centers `(ix, iy)`.
pub(crate) const ECHO_TILES: [(TileRect, f32, f32); 4] = [
    (
        TileRect {
            x: 67.0,
            y: 27.0,
            w: 50.0,
            h: 50.0,
            rx: 10.0,
        },
        117.0,
        77.0,
    ),
    (
        TileRect {
            x: 203.0,
            y: 27.0,
            w: 50.0,
            h: 50.0,
            rx: 10.0,
        },
        203.0,
        77.0,
    ),
    (
        TileRect {
            x: 67.0,
            y: 163.0,
            w: 50.0,
            h: 50.0,
            rx: 10.0,
        },
        117.0,
        163.0,
    ),
    (
        TileRect {
            x: 203.0,
            y: 163.0,
            w: 50.0,
            h: 50.0,
            rx: 10.0,
        },
        203.0,
        163.0,
    ),
];

pub(crate) const GMAIL_VB_W: f32 = 56.4108;
pub(crate) const GMAIL_RIGHT_BAR: &str = "M44.2255 5.76727H56.4051V41.0239C56.4051 43.148 54.683 44.8701 52.5589 44.8701H46.1486C45.8961 44.8701 45.646 44.8204 45.4127 44.7237C45.1794 44.6271 44.9674 44.4854 44.7888 44.3069C44.6102 44.1283 44.4686 43.9163 44.3719 43.683C44.2753 43.4497 44.2255 43.1996 44.2255 42.947V5.76727Z";
pub(crate) const GMAIL_LEFT_BAR: &str = "M12.1796 5.76727H0V41.0239C0 43.148 1.72213 44.8701 3.84618 44.8701H10.2565C10.509 44.8701 10.7591 44.8204 10.9924 44.7237C11.2257 44.6271 11.4377 44.4854 11.6163 44.3069C11.7949 44.1283 11.9365 43.9163 12.0332 43.683C12.1298 43.4497 12.1796 43.1996 12.1796 42.947V5.76727Z";
pub(crate) const GMAIL_TOP_V: &str = "M10.0085 1.42778C7.43377 -0.736342 3.5924 -0.403647 1.42828 2.17105C-0.735843 4.74543 -0.403148 8.58681 2.17155 10.7512L26.5557 31.2479C27.0178 31.6362 27.602 31.8492 28.2056 31.8492C28.8091 31.8492 29.3934 31.6362 29.8554 31.2479L54.2396 10.7509C56.814 8.58681 57.1467 4.74543 54.9825 2.17073C52.8184 -0.403648 48.977 -0.736342 46.4027 1.42778L28.2054 16.724L10.0085 1.42778Z";

pub(crate) const GROK_VB_W: f32 = 33.4;
pub(crate) const GROK_VB_H: f32 = 32.0;
pub(crate) const GROK_P1: &str = "M12.8734 20.5407L23.9549 12.3506C24.4982 11.9491 25.2747 12.1057 25.5336 12.7294C26.896 16.0185 26.2873 19.9712 23.5766 22.6851C20.866 25.3989 17.0944 25.9941 13.6471 24.6386L9.88123 26.3843C15.2826 30.0806 21.8416 29.1665 25.9403 25.0601C29.1914 21.8051 30.1983 17.3683 29.2568 13.3673L29.2653 13.3758C27.9 7.49809 29.601 5.14871 33.0853 0.344576C33.1677 0.230667 33.2502 0.116757 33.3327 0L28.7476 4.59055V4.57631L12.8706 20.5436";
pub(crate) const GROK_P2: &str = "M10.5867 22.5312C6.70979 18.8234 7.37821 13.0852 10.6862 9.77618C13.1323 7.3271 17.14 6.32755 20.6385 7.79698L24.3959 6.05986C23.719 5.57005 22.8514 5.04322 21.8559 4.67301C17.3562 2.81914 11.969 3.7418 8.31115 7.40114C4.79271 10.9238 3.68626 16.3402 5.58628 20.9621C7.0056 24.4164 4.67893 26.8597 2.3352 29.3259C1.50465 30.2001 0.67126 31.0744 0 31.9999L10.5838 22.534";

pub(crate) const CHATGPT_VB_W: f32 = 68.614;
pub(crate) const CHATGPT_VB_H: f32 = 68.002;
pub(crate) const CHATGPT_PATH: &str = "M26.3166 24.7525V18.2923C26.3166 17.7482 26.5208 17.3401 26.9966 17.0684L39.9853 9.5882C41.7533 8.56821 43.8615 8.09244 46.0372 8.09244C54.1973 8.09244 59.3658 14.4167 59.3658 21.1486C59.3658 21.6245 59.3658 22.1686 59.2976 22.7127L45.8331 14.8243C45.0172 14.3486 44.2009 14.3486 43.385 14.8243L26.3166 24.7525ZM56.6454 49.9134V34.4766C56.6454 33.5244 56.2371 32.8444 55.4213 32.3685L38.3529 22.4403L43.9291 19.244C44.405 18.9723 44.8131 18.9723 45.289 19.244L58.2776 26.7242C62.018 28.9005 64.5338 33.5244 64.5338 38.0122C64.5338 43.1802 61.4739 47.9406 56.6454 49.9128V49.9134ZM22.3045 36.3131L16.7284 33.0492C16.2526 32.7775 16.0484 32.3692 16.0484 31.8251V16.8649C16.0484 9.58891 21.6245 4.08038 29.1729 4.08038C32.0293 4.08038 34.6809 5.03262 36.9255 6.7326L23.5292 14.485C22.7134 14.9608 22.3052 15.6408 22.3052 16.5932V36.3137L22.3045 36.3131ZM34.307 43.2491L26.3166 38.7611V29.2412L34.307 24.7532L42.2968 29.2412V38.7611L34.307 43.2491ZM39.4411 63.9219C36.5848 63.9219 33.9333 62.9697 31.6886 61.2699L45.0848 53.5173C45.9007 53.0415 46.3089 52.3615 46.3089 51.4091V31.6886L51.9533 34.9525C52.4291 35.2242 52.6333 35.6324 52.6333 36.1766V51.1369C52.6333 58.4128 46.9889 63.9214 39.4411 63.9214V63.9219ZM23.3245 48.7576L10.3358 41.2775C6.59541 39.1011 4.07967 34.4773 4.07967 29.9894C4.07967 24.7532 7.2078 20.0612 12.0356 18.0889V33.5933C12.0356 34.5455 12.4439 35.2255 13.2597 35.7014L30.2605 45.5613L24.6844 48.7576C24.2086 49.0293 23.8003 49.0293 23.3245 48.7576ZM22.5769 59.9099C14.8926 59.9099 9.24834 54.1297 9.24834 46.9895C9.24834 46.4454 9.31651 45.9013 9.38411 45.3572L22.7804 53.1097C23.5962 53.5856 24.4127 53.5856 25.2284 53.1097L42.2968 43.2498V49.71C42.2968 50.2541 42.0927 50.6622 41.6168 50.9339L28.6283 58.4141C26.8601 59.4341 24.752 59.9099 22.5762 59.9099H22.5769ZM39.4411 68.0017C47.6694 68.0017 54.5372 62.1538 56.1019 54.4013C63.718 52.4291 68.6141 45.2889 68.6141 38.0129C68.6141 33.2526 66.5743 28.6288 62.9021 25.2966C63.2421 23.8685 63.4462 22.4403 63.4462 21.0129C63.4462 11.2887 55.5578 4.01207 46.4454 4.01207C44.6098 4.01207 42.8416 4.28375 41.0735 4.89614C38.0129 1.90392 33.7968 0 29.1729 0C20.9447 0 14.0769 5.84782 12.5122 13.6003C4.89614 15.5725 0 22.7127 0 29.9887C0 34.749 2.03983 39.3728 5.71204 42.705C5.37205 44.1331 5.16797 45.5613 5.16797 46.9889C5.16797 56.713 13.0563 63.9895 22.1686 63.9895C24.0044 63.9895 25.7725 63.7179 27.5407 63.1055C30.6005 66.0977 34.8166 68.0017 39.4411 68.0017Z";

pub(crate) const fn rgb_u8(r: u8, g: u8, b: u8) -> [f32; 3] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

pub(crate) const GLOW_STOPS: [(f32, [f32; 3]); 4] = [
    (0.00, rgb_u8(0xFF, 0xA0, 0xAB)),
    (0.33, rgb_u8(0xFF, 0xB8, 0x9E)),
    (0.66, rgb_u8(0xC8, 0xA8, 0xE5)),
    (1.00, rgb_u8(0xA8, 0xB5, 0xFF)),
];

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

#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    pub tile_fill: [f32; 3],
    pub tile_stroke: [f32; 4],
    pub tile_shadow_alpha: f32,
    pub tile_sliver: [f32; 3],
    pub line_gray: [f32; 3],
    pub ink: [f32; 3],
}

impl Look {
    pub fn for_mode(dark: bool) -> Self {
        if dark {
            Self {
                tile_fill: rgb_u8(0x23, 0x23, 0x26),
                tile_stroke: [1.0, 1.0, 1.0, 0.08],
                tile_shadow_alpha: 0.40,
                tile_sliver: rgb_u8(0x1A, 0x1A, 0x1C),
                line_gray: rgb_u8(0x3A, 0x3A, 0x3F),
                ink: rgb_u8(0xED, 0xED, 0xED),
            }
        } else {
            Self {
                tile_fill: rgb_u8(0xFF, 0xFF, 0xFF),
                tile_stroke: [228.0 / 255.0, 231.0 / 255.0, 236.0 / 255.0, 1.0],
                tile_shadow_alpha: 0.06,
                tile_sliver: rgb_u8(0xEA, 0xEC, 0xEF),
                line_gray: rgb_u8(0xE4, 0xE7, 0xEC),
                ink: rgb_u8(0x17, 0x17, 0x17),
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

/// Evaluates the SMIL-animated connecting line gradient bounds `(x1, x2)` at `phase_secs`.
///
/// During `0..0.3` of the `3.6s` loop, `x1` sweeps `-195 -> 125` and `x2` sweeps
/// `195 -> 515` (so the 50% shine center sweeps across `x = 0..320`, hitting
/// dead center `x = 160` at `t = 540ms`).
pub(crate) fn shine_gradient_bounds(phase_secs: f32, reduced_motion: bool) -> (f32, f32) {
    if reduced_motion {
        return (-195.0, 195.0);
    }
    let phase = (phase_secs / SHINE_PERIOD_SECS).rem_euclid(1.0);
    let p = (phase / SHINE_SWEEP_FRAC).clamp(0.0, 1.0);
    (-195.0 + 320.0 * p, 195.0 + 320.0 * p)
}

/// Samples the connecting line stroke color at viewBox `vx` for gradient span `(x1, x2)`.
#[inline]
pub(crate) fn sample_line_color(vx: f32, x1: f32, x2: f32, gray: [f32; 3]) -> [f32; 3] {
    let t = ((vx - x1) / (x2 - x1).max(1.0)).clamp(0.0, 1.0);
    let stops: [(f32, [f32; 3]); 8] = [
        (0.00, gray),
        (0.43, gray),
        (0.46, rgb_u8(0xFF, 0x6B, 0x5C)),
        (0.48, rgb_u8(0xFF, 0xB8, 0x9E)),
        (0.50, rgb_u8(0xC8, 0xA8, 0xE5)),
        (0.52, rgb_u8(0xA8, 0xB5, 0xFF)),
        (0.56, gray),
        (1.00, gray),
    ];
    sample_rgb_stops(&stops, t)
}

/// Horizontal fade mask over the connecting line (`x = 25..295`: 0% -> 0, 22%..78% -> 1, 100% -> 0).
#[inline]
pub(crate) fn line_fade_mask(vx: f32) -> f32 {
    let u = ((vx - LINE_X0) / (LINE_X1 - LINE_X0)).clamp(0.0, 1.0);
    if u < 0.22 {
        u / 0.22
    } else if u > 0.78 {
        (1.0 - u) / 0.22
    } else {
        1.0
    }
}

/// Samples the middle tile colored bottom edge gradient across `x = 128..192`.
#[inline]
pub(crate) fn sample_bottom_edge_color(vx: f32, edge_gray: [f32; 4]) -> [f32; 4] {
    let t = ((vx - MID_TILE.x) / MID_TILE.w).clamp(0.0, 1.0);
    let stops: [(f32, [f32; 4]); 6] = [
        (0.00, edge_gray),
        (0.18, [1.0, 181.0 / 255.0, 188.0 / 255.0, 1.0]), // #FFB5BC
        (0.40, [1.0, 197.0 / 255.0, 171.0 / 255.0, 1.0]), // #FFC5AB
        (0.60, [213.0 / 255.0, 187.0 / 255.0, 239.0 / 255.0, 1.0]), // #D5BBEF
        (0.82, [181.0 / 255.0, 192.0 / 255.0, 1.0, 1.0]), // #B5C0FF
        (1.00, edge_gray),
    ];
    sample_rgba_stops(&stops, t)
}
