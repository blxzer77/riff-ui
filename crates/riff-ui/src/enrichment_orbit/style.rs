//! Exact SVG paths, geometry constants, light/dark palettes, and orbital math
//! for [`super::EnrichmentOrbit`].

use std::f32::consts::TAU;

use crate::theme::RiffTheme;

pub(crate) const VIEW_W: f32 = 320.0;
pub(crate) const VIEW_H: f32 = 240.0;
pub(crate) const ASPECT_H_OVER_W: f32 = 2.0 / 3.0;

pub(crate) const CENTER_X: f32 = 160.0;
pub(crate) const CENTER_Y: f32 = 120.0;
pub(crate) const INNER_RING_R: f32 = 56.0;
pub(crate) const OUTER_RING_R: f32 = 80.0;

pub(crate) const COMET_PERIOD_SECS: f32 = 7.0;
pub(crate) const ORBIT_PERIOD_SECS: f32 = 22.0;
pub(crate) const NODE_DELAYS_SECS: [f32; 3] = [0.0, -7.33, -14.66];
pub(crate) const NODE_RADIUS: f32 = 17.0;

pub(crate) const TILE_RECT: [f32; 4] = [134.0, 94.0, 52.0, 52.0];
pub(crate) const TILE_RX: f32 = 12.0;

pub(crate) const GROK_PATH_1: &str = "M12.8734 20.5407L23.9549 12.3506C24.4982 11.9491 25.2747 12.1057 25.5336 12.7294C26.896 16.0185 26.2873 19.9712 23.5766 22.6851C20.866 25.3989 17.0944 25.9941 13.6471 24.6386L9.88123 26.3843C15.2826 30.0806 21.8416 29.1665 25.9403 25.0601C29.1914 21.8051 30.1983 17.3683 29.2568 13.3673L29.2653 13.3758C27.9 7.49809 29.601 5.14871 33.0853 0.344576C33.1677 0.230667 33.2502 0.116757 33.3327 0L28.7476 4.59055V4.57631L12.8706 20.5436";

pub(crate) const GROK_PATH_2: &str = "M10.5867 22.5312C6.70979 18.8234 7.37821 13.0852 10.6862 9.77618C13.1323 7.3271 17.14 6.32755 20.6385 7.79698L24.3959 6.05986C23.719 5.57005 22.8514 5.04322 21.8559 4.67301C17.3562 2.81914 11.969 3.7418 8.31115 7.40114C4.79271 10.9238 3.68626 16.3402 5.58628 20.9621C7.0056 24.4164 4.67893 26.8597 2.3352 29.3259C1.50465 30.2001 0.67126 31.0744 0 31.9999L10.5838 22.534";

pub(crate) const NODE_ICON_PATH: &str = "M278 88C278 115.614 300.386 138 328 138H366C393.614 138 416 160.386 416 188V228C416 255.614 393.614 278 366 278H328C300.386 278 278 300.386 278 328V366C278 393.614 255.614 416 228 416H188C160.386 416 138 393.614 138 366V328C138 300.386 115.614 278 88 278H50C22.3858 278 0 255.614 0 228V188C0 160.386 22.3858 138 50 138H88C115.614 138 138 115.614 138 88V50C138 22.3858 160.386 0 188 0H228C255.614 0 278 22.3858 278 50V88ZM140 226C140 253.614 162.386 276 190 276H226C253.614 276 276 253.614 276 226V190C276 162.386 253.614 140 226 140H190C162.386 140 140 162.386 140 190V226Z";

#[inline]
const fn rgb(r: u8, g: u8, b: u8) -> [f32; 4] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0]
}

#[inline]
const fn rgba(r: u8, g: u8, b: u8, a: f32) -> [f32; 4] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a]
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Palette {
    pub ring: [f32; 4],
    pub tile_bg: [f32; 4],
    pub tile_border: [f32; 4],
    pub tile_shadow_a: f32,
    pub node_shadow_a: f32,
    pub sliver: [f32; 4],
    pub logo: [f32; 4],
    pub node_icon: [f32; 4],
}

impl Palette {
    pub(crate) fn from_theme(theme: &RiffTheme) -> Self {
        if theme.mode.is_dark() {
            Self {
                ring: rgba(255, 255, 255, 0.14),
                tile_bg: rgb(0x23, 0x23, 0x26),
                tile_border: rgba(255, 255, 255, 0.08),
                tile_shadow_a: 0.40,
                node_shadow_a: 0.40,
                sliver: rgb(0x1a, 0x1a, 0x1c),
                logo: rgb(0xed, 0xed, 0xed),
                node_icon: rgba(0xc4, 0xc4, 0xc4, 0.55),
            }
        } else {
            Self {
                ring: rgb(0xe4, 0xe7, 0xec),
                tile_bg: rgb(0xff, 0xff, 0xff),
                tile_border: rgb(0xe4, 0xe7, 0xec),
                tile_shadow_a: 0.06,
                node_shadow_a: 0.07,
                sliver: rgb(0xea, 0xec, 0xef),
                logo: rgb(0x17, 0x17, 0x17),
                node_icon: rgba(0x6b, 0x6f, 0x76, 0.55),
            }
        }
    }
}

/// Evaluates the 5-stop horizontal pastel comet gradient (`u` in `0.0..=1.0`).
#[inline]
pub(crate) fn sample_comet_gradient(u: f32) -> [f32; 4] {
    const STOPS: [(f32, [f32; 4]); 5] = [
        (0.00, [1.0, 107.0 / 255.0, 92.0 / 255.0, 0.0]),
        (0.22, [1.0, 184.0 / 255.0, 158.0 / 255.0, 0.9]),
        (0.50, [200.0 / 255.0, 168.0 / 255.0, 229.0 / 255.0, 0.9]),
        (0.78, [168.0 / 255.0, 181.0 / 255.0, 1.0, 0.9]),
        (1.00, [168.0 / 255.0, 181.0 / 255.0, 1.0, 0.0]),
    ];
    let t = u.clamp(0.0, 1.0);
    for pair in STOPS.windows(2) {
        let (t0, c0) = pair[0];
        let (t1, c1) = pair[1];
        if t <= t1 {
            let f = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
            return [
                c0[0] + (c1[0] - c0[0]) * f,
                c0[1] + (c1[1] - c0[1]) * f,
                c0[2] + (c1[2] - c0[2]) * f,
                c0[3] + (c1[3] - c0[3]) * f,
            ];
        }
    }
    STOPS[4].1
}

/// Returns `(outer_cw_rad, inner_ccw_rad)` comet rotation angles at `t_secs`.
#[inline]
pub(crate) fn comet_angles(t_secs: f32) -> (f32, f32) {
    let angle = (t_secs / COMET_PERIOD_SECS).rem_euclid(1.0) * TAU;
    (angle, -angle)
}

/// Returns the upright center `(nx, ny)` in `viewBox` space of orbiting node `index`
/// (`0..3`) at elapsed time `t_secs`.
#[inline]
pub(crate) fn node_position(index: usize, t_secs: f32) -> (f32, f32) {
    let delay = NODE_DELAYS_SECS[index];
    let theta = ((t_secs - delay) / ORBIT_PERIOD_SECS).rem_euclid(1.0) * TAU;
    let (s, c) = theta.sin_cos();
    (CENTER_X + OUTER_RING_R * s, CENTER_Y - OUTER_RING_R * c)
}
