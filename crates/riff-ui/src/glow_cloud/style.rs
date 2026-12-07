/// Color theme of [`GlowCloud`](super::GlowCloud).
///
/// Defaults to [`GlowCloudColor::Orange`] (opposite of FrostCloud).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GlowCloudColor {
    #[default]
    Orange,
    Blue,
}

impl GlowCloudColor {
    pub fn id(self) -> &'static str {
        match self {
            Self::Orange => "orange",
            Self::Blue => "blue",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "orange" => Some(Self::Orange),
            "blue" => Some(Self::Blue),
            _ => None,
        }
    }
}

pub(crate) const VIEW_SIZE: f32 = 240.0;
pub(crate) const MAX_SVG_SIZE: f32 = 320.0;
pub(crate) const DEFAULT_SIZE: f32 = 240.0;

pub(crate) const PUFFS: [(f32, f32, f32); 5] = [
    (115.0, 93.0, 43.0),
    (163.0, 111.0, 39.0),
    (156.0, 155.0, 31.0),
    (107.0, 155.0, 35.0),
    (72.0, 126.0, 34.0),
];

pub(crate) const CORE: (f32, f32, f32, f32) = (80.0, 100.0, 80.0, 65.0);

pub(crate) const EYE_Y: f32 = 106.0;
pub(crate) const EYE_W: f32 = 18.0;
pub(crate) const EYE_H: f32 = 31.0;
pub(crate) const EYE_RX: f32 = 9.0;
pub(crate) const EYE_LEFT_X: f32 = 96.5;
pub(crate) const EYE_RIGHT_X: f32 = 127.5;

pub(crate) const DEFAULT_LABEL: &str =
    "A glowing cloud with eyes that floats, looks around and blinks";

#[inline]
fn rgb_u32(v: u32) -> [f32; 4] {
    [
        ((v >> 16) & 0xff) as f32 / 255.0,
        ((v >> 8) & 0xff) as f32 / 255.0,
        (v & 0xff) as f32 / 255.0,
        1.0,
    ]
}

#[inline]
fn rgba_u8(r: u8, g: u8, b: u8, a: f32) -> [f32; 4] {
    [
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
        a,
    ]
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CloudPalette {
    pub white: [f32; 4],
    pub rim: [f32; 4],
    pub body_1: [f32; 4],
    pub body_2: [f32; 4],
    pub body_3: [f32; 4],
    pub eye: [f32; 4],
    pub eye_shade: [f32; 4],
    pub halo: [f32; 4],
    pub edge: [f32; 4],
    pub shadow: [f32; 4],
    pub sky_top: [f32; 4],
    pub sky_bottom: [f32; 4],
    pub sky_light: [f32; 4],
}

impl CloudPalette {
    pub fn resolve(color: GlowCloudColor, dark: bool, background: bool) -> Self {
        match color {
            GlowCloudColor::Blue => Self {
                white: rgb_u32(0xffffff),
                rim: rgb_u32(0xf4fcff),
                body_1: rgb_u32(0x06a3ff),
                body_2: rgb_u32(0x18b2ff),
                body_3: rgb_u32(0x58cdff),
                eye: rgb_u32(0xcdeeff),
                eye_shade: rgba_u8(30, 140, 230, 0.3),
                halo: if background {
                    rgba_u8(255, 255, 255, 0.55)
                } else if dark {
                    rgba_u8(255, 255, 255, 0.35)
                } else {
                    rgba_u8(30, 150, 255, 0.2)
                },
                edge: if background {
                    rgba_u8(255, 255, 255, 0.3)
                } else if dark {
                    rgba_u8(255, 255, 255, 0.25)
                } else {
                    rgba_u8(20, 120, 240, 0.4)
                },
                shadow: if background {
                    if dark {
                        rgba_u8(5, 50, 140, 0.5)
                    } else {
                        rgba_u8(10, 80, 190, 0.4)
                    }
                } else {
                    rgba_u8(10, 90, 200, 0.55)
                },
                sky_top: if dark {
                    rgb_u32(0x1659c8)
                } else {
                    rgb_u32(0x2475ea)
                },
                sky_bottom: if dark {
                    rgb_u32(0x2aa6e6)
                } else {
                    rgb_u32(0x4ac8f5)
                },
                sky_light: if dark {
                    rgba_u8(90, 205, 255, 0.45)
                } else {
                    rgba_u8(110, 225, 255, 0.55)
                },
            },
            GlowCloudColor::Orange => Self {
                white: rgb_u32(0xffffff),
                rim: rgb_u32(0xfff9f5),
                body_1: rgb_u32(0xf45434),
                body_2: rgb_u32(0xfa7342),
                body_3: rgb_u32(0xffb175),
                eye: rgb_u32(0xffe8db),
                eye_shade: rgba_u8(230, 90, 50, 0.3),
                halo: if background {
                    rgba_u8(255, 255, 255, 0.55)
                } else if dark {
                    rgba_u8(255, 255, 255, 0.35)
                } else {
                    rgba_u8(240, 100, 60, 0.2)
                },
                edge: if background {
                    rgba_u8(255, 255, 255, 0.3)
                } else if dark {
                    rgba_u8(255, 255, 255, 0.25)
                } else {
                    rgba_u8(220, 80, 40, 0.4)
                },
                shadow: if background {
                    if dark {
                        rgba_u8(110, 15, 5, 0.5)
                    } else {
                        rgba_u8(150, 30, 10, 0.36)
                    }
                } else {
                    rgba_u8(170, 50, 20, 0.5)
                },
                sky_top: if dark {
                    rgb_u32(0xbf2722)
                } else {
                    rgb_u32(0xe94135)
                },
                sky_bottom: if dark {
                    rgb_u32(0xed701d)
                } else {
                    rgb_u32(0xfa9842)
                },
                sky_light: if dark {
                    rgba_u8(255, 175, 120, 0.42)
                } else {
                    rgba_u8(255, 205, 150, 0.5)
                },
            },
        }
    }
}
