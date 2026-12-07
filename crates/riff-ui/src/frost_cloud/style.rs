//! Exact palettes (light/dark × blue/orange × background on/off), cloud puff
//! geometry, and floating shadow math for [`super::FrostCloud`].

use crate::theme::RiffTheme;

pub(crate) const VIEW_SIZE: f32 = 240.0;
pub(crate) const MAX_SVG_PX: f32 = 320.0;

pub(crate) const PUFFS: [(f32, f32, f32); 5] = [
    (115.0, 93.0, 43.0),
    (163.0, 111.0, 39.0),
    (156.0, 155.0, 31.0),
    (107.0, 155.0, 35.0),
    (72.0, 126.0, 34.0),
];
pub(crate) const CORE_RECT: [f32; 4] = [80.0, 100.0, 80.0, 65.0];

pub(crate) const EYE_Y: f32 = 106.0;
pub(crate) const EYE_W: f32 = 18.0;
pub(crate) const EYE_H: f32 = 31.0;
pub(crate) const EYE_RX: f32 = 9.0;
pub(crate) const EYE_LEFT_X: f32 = 96.5;
pub(crate) const EYE_RIGHT_X: f32 = 127.5;

/// Color variant matching `color` in riff-uiux `FrostCloud`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FrostCloudColor {
    #[default]
    Blue,
    Orange,
}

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
    pub frost: [f32; 4],
    pub tint: [f32; 4],
    pub hole_1: [f32; 4],
    pub hole_2: [f32; 4],
    pub eye_drop: [f32; 4],
    pub eye_shade: [f32; 4],
    pub halo: [f32; 4],
    pub edge: [f32; 4],
    pub shadow: [f32; 4],
    pub sky_top: [f32; 4],
    pub sky_bottom: [f32; 4],
    pub sky_light: [f32; 4],
}

impl Palette {
    pub(crate) fn resolve(color: FrostCloudColor, background: bool, theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        match color {
            FrostCloudColor::Blue => {
                let mut p = Self {
                    frost: rgb(0xee, 0xf8, 0xff),
                    tint: rgba(70, 165, 235, 0.2),
                    hole_1: rgb(0x3a, 0xae, 0xf2),
                    hole_2: rgb(0x62, 0xcd, 0xfa),
                    eye_drop: rgba(40, 130, 210, 0.1),
                    eye_shade: rgba(10, 90, 190, 0.24),
                    halo: rgba(30, 150, 255, 0.2),
                    edge: rgba(20, 120, 240, 0.4),
                    shadow: rgba(10, 90, 200, 0.55),
                    sky_top: rgb(0x24, 0x75, 0xea),
                    sky_bottom: rgb(0x4a, 0xc8, 0xf5),
                    sky_light: rgba(110, 225, 255, 0.55),
                };
                if background {
                    p.halo = rgba(255, 255, 255, 0.75);
                    p.edge = rgba(255, 255, 255, 0.5);
                    if dark {
                        p.sky_top = rgb(0x16, 0x59, 0xc8);
                        p.sky_bottom = rgb(0x2a, 0xa6, 0xe6);
                        p.sky_light = rgba(90, 205, 255, 0.45);
                        p.shadow = rgba(5, 50, 140, 0.5);
                    } else {
                        p.shadow = rgba(10, 80, 190, 0.4);
                    }
                } else if dark {
                    p.halo = rgba(255, 255, 255, 0.35);
                    p.edge = rgba(255, 255, 255, 0.25);
                }
                p
            }
            FrostCloudColor::Orange => {
                let mut p = Self {
                    frost: rgb(0xff, 0xf5, 0xf0),
                    tint: rgba(235, 110, 70, 0.2),
                    hole_1: rgb(0xf0, 0x5f, 0x42),
                    hole_2: rgb(0xfb, 0xa0, 0x5b),
                    eye_drop: rgba(200, 70, 40, 0.1),
                    eye_shade: rgba(170, 40, 20, 0.24),
                    halo: rgba(240, 100, 60, 0.2),
                    edge: rgba(220, 80, 40, 0.4),
                    shadow: rgba(170, 50, 20, 0.5),
                    sky_top: rgb(0xe9, 0x41, 0x35),
                    sky_bottom: rgb(0xfa, 0x98, 0x42),
                    sky_light: rgba(255, 205, 150, 0.5),
                };
                if background {
                    p.halo = rgba(255, 255, 255, 0.75);
                    p.edge = rgba(255, 255, 255, 0.5);
                    if dark {
                        p.sky_top = rgb(0xbf, 0x27, 0x22);
                        p.sky_bottom = rgb(0xed, 0x70, 0x1d);
                        p.sky_light = rgba(255, 175, 120, 0.42);
                        p.shadow = rgba(110, 15, 5, 0.5);
                    } else {
                        p.shadow = rgba(150, 30, 10, 0.36);
                    }
                } else if dark {
                    p.halo = rgba(255, 255, 255, 0.35);
                    p.edge = rgba(255, 255, 255, 0.25);
                }
                p
            }
        }
    }
}

/// Evaluates ground shadow `(scale_x, opacity)` from the cloud's vertical float
/// offset `float_y` (`sin(t * 1.1) * 5.0`). At `float_y = 0.0`, returns `(0.94, 0.29)`.
#[inline]
pub(crate) fn float_shadow(float_y: f32) -> (f32, f32) {
    let lift = (float_y + 5.0) / 10.0;
    let scale_x = 1.0 - lift * 0.12;
    let opacity = 0.34 - lift * 0.10;
    (scale_x, opacity)
}

/// Evaluates vertical float offset in `viewBox` units at time `t_secs`.
#[inline]
pub(crate) fn float_offset(t_secs: f32) -> f32 {
    (t_secs * 1.1).sin() * 5.0
}
