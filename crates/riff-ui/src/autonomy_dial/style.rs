use std::sync::{Arc, OnceLock};

use gpui_kit::{BoxShadow, Hsla, Pixels, RenderImage, point, px};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Fill, Mask, Origin, Style, Transform};

use crate::paint::{hex, mix, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const MAX_WIDTH: Pixels = px(420.);
pub(crate) const NARROW_BP: Pixels = px(340.);

/// Built-in 16×16 action icon rendered at the start of an [`super::AgentAction`] row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ActionIcon {
    #[default]
    Dot,
    Notion,
    Gmail,
    HubSpot,
    Drive,
    Stripe,
}

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub tray: Hsla,
    pub card: Hsla,
    pub track: Hsla,
    pub thumb: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub accent: Hsla,
    pub chip: Hsla,
    pub empty_bg: Hsla,
    pub risky_bg: Hsla,
    pub risky_fg: Hsla,
    pub destructive_bg: Hsla,
    pub destructive_fg: Hsla,
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub track_radius: Pixels,
    pub seg_radius: Pixels,
    pub count_radius: Pixels,
    pub row_radius: Pixels,
    pub pin_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub thumb_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let thumb_shadow = if dark {
            vec![css_shadow(1., 2., 0., rgba(0, 0, 0, 0.4))]
        } else {
            vec![
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.08)),
                BoxShadow {
                    color: rgba(0, 0, 0, 0.04),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(1.),
                    inset: false,
                },
            ]
        };

        Self {
            dark,
            tray: theme.subtle,
            card: theme.surface,
            track: theme.subtle,
            thumb: if dark { hex(0x2c2c30) } else { hex(0xffffff) },
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            faint: theme.placeholder,
            accent: theme.blue,
            chip: theme.subtle,
            empty_bg: if dark {
                rgba(255, 255, 255, 0.04)
            } else {
                rgba(0, 0, 0, 0.035)
            },
            risky_bg: if dark {
                mix(Hsla::transparent_black(), hex(0xf2a15c), 0.14)
            } else {
                hex(0xfff1e0)
            },
            risky_fg: theme.warning,
            destructive_bg: if dark {
                mix(Hsla::transparent_black(), hex(0xff6b5f), 0.14)
            } else {
                hex(0xfdecea)
            },
            destructive_fg: theme.danger,
            tray_radius: theme.radius_lg + px(4.),
            card_radius: theme.radius_lg,
            track_radius: theme.radius + px(2.),
            seg_radius: (theme.radius - px(1.)).max(px(0.)),
            count_radius: (theme.radius_sm - px(1.)).max(px(0.)),
            row_radius: (theme.radius_lg - px(4.)).max(px(0.)),
            pin_radius: theme.radius_sm + px(2.),
            card_shadow: theme.shadow_card.clone(),
            thumb_shadow,
        }
    }
}

const NOTION_PATH: &str = "M4.459 4.208c.746.606 1.026.56 2.428.466l13.215-.793c.28 0 .047-.28-.046-.326L17.86 1.968c-.42-.326-.981-.7-2.055-.607L3.01 2.295c-.466.046-.56.28-.374.466zm.793 3.08v13.904c0 .747.373 1.027 1.214.98l14.523-.84c.841-.046.935-.56.935-1.167V6.354c0-.606-.233-.933-.748-.887l-15.177.887c-.56.047-.747.327-.747.933zm14.337.745c.093.42 0 .84-.42.888l-.7.14v10.264c-.608.327-1.168.514-1.635.514-.748 0-.935-.234-1.495-.933l-4.577-7.186v6.952L12.21 19s0 .84-1.168.84l-3.222.186c-.093-.186 0-.653.327-.746l.84-.233V9.854L7.822 9.76c-.094-.42.14-1.026.793-1.073l3.456-.233 4.764 7.279v-6.44l-1.215-.139c-.093-.514.28-.887.747-.933zM1.936 1.035l13.31-.98c1.634-.14 2.055-.047 3.082.7l4.249 2.986c.7.513.934.653.934 1.213v16.378c0 1.026-.373 1.634-1.68 1.726l-15.458.934c-.98.047-1.448-.093-1.962-.747l-3.129-4.06c-.56-.747-.793-1.306-.793-1.96V2.667c0-.839.374-1.54 1.447-1.632z";

const GMAIL_PATHS: [(&str, [f32; 3]); 5] = [
    (
        "M1.636 20.182h3.818V10.91L0 6.818v11.727c0 .903.733 1.637 1.636 1.637Z",
        [0x42 as f32 / 255., 0x85 as f32 / 255., 0xf4 as f32 / 255.],
    ),
    (
        "M18.545 20.182h3.819c.903 0 1.636-.734 1.636-1.637V6.818L18.545 10.91Z",
        [0x34 as f32 / 255., 0xa8 as f32 / 255., 0x53 as f32 / 255.],
    ),
    (
        "M18.545 4.364v6.545L24 6.818V4.636c0-2.023-2.31-3.177-3.927-1.963Z",
        [0xfb as f32 / 255., 0xbc as f32 / 255., 0x04 as f32 / 255.],
    ),
    (
        "M5.455 10.91V4.363L12 9.273l6.545-4.91v6.546L12 15.818Z",
        [0xea as f32 / 255., 0x43 as f32 / 255., 0x35 as f32 / 255.],
    ),
    (
        "M0 4.636v2.182l5.455 4.091V4.364L3.927 2.673C2.31 1.459 0 2.613 0 4.636Z",
        [0xc5 as f32 / 255., 0x22 as f32 / 255., 0x1f as f32 / 255.],
    ),
];

const HUBSPOT_PATH: &str = "M18.164 7.93V5.084a2.198 2.198 0 001.267-1.978v-.067A2.2 2.2 0 0017.238.845h-.067a2.2 2.2 0 00-2.193 2.193v.067a2.196 2.196 0 001.252 1.973l.013.006v2.852a6.22 6.22 0 00-2.969 1.31l.012-.01-7.828-6.095A2.497 2.497 0 104.3 4.656l-.012.006 7.697 5.991a6.176 6.176 0 00-1.038 3.446c0 1.343.425 2.588 1.147 3.607l-.013-.02-2.342 2.343a1.968 1.968 0 00-.58-.095h-.002a2.033 2.033 0 102.033 2.033 1.978 1.978 0 00-.1-.595l.005.014 2.317-2.317a6.247 6.247 0 104.782-11.134l-.036-.005zm-.964 9.378a3.206 3.206 0 113.215-3.207v.002a3.206 3.206 0 01-3.207 3.207z";

const DRIVE_PATHS: [(&str, [f32; 3]); 6] = [
    (
        "M6.6 66.85L10.45 73.5C11.25 74.9 12.4 76.0 13.75 76.8L27.5 53.0H0.0C0.0 54.55 0.4 56.1 1.2 57.5Z",
        [0x00 as f32 / 255., 0x66 as f32 / 255., 0xda as f32 / 255.],
    ),
    (
        "M43.65 25.0L29.9 1.2C28.55 2.0 27.4 3.1 26.6 4.5L1.2 48.5C0.4 49.9 0.0 51.45 0.0 53.0H27.5Z",
        [0x00 as f32 / 255., 0xac as f32 / 255., 0x47 as f32 / 255.],
    ),
    (
        "M73.55 76.8C74.9 76.0 76.05 74.9 76.85 73.5L78.45 70.75L86.1 57.5C86.9 56.1 87.3 54.55 87.3 53.0H59.798L65.65 64.5Z",
        [0xea as f32 / 255., 0x43 as f32 / 255., 0x35 as f32 / 255.],
    ),
    (
        "M43.65 25.0L57.4 1.2C56.05 0.4 54.5 0.0 52.9 0.0H34.4C32.8 0.0 31.25 0.45 29.9 1.2Z",
        [0x00 as f32 / 255., 0x83 as f32 / 255., 0x2d as f32 / 255.],
    ),
    (
        "M59.8 53.0H27.5L13.75 76.8C15.1 77.6 16.65 78.0 18.25 78.0H69.05C70.65 78.0 72.2 77.55 73.55 76.8Z",
        [0x26 as f32 / 255., 0x84 as f32 / 255., 0xfc as f32 / 255.],
    ),
    (
        "M73.4 26.5L60.7 4.5C59.9 3.1 58.75 2.0 57.4 1.2L43.65 25.0L59.8 53.0H87.25C87.25 51.45 86.85 49.9 86.05 48.5Z",
        [1.0, 0xba as f32 / 255., 0.0],
    ),
];

const STRIPE_PATH: &str = "M13.976 9.15c-2.172-.806-3.356-1.426-3.356-2.409 0-.831.683-1.305 1.901-1.305 2.227 0 4.515.858 6.09 1.631l.89-5.494C18.252.975 15.697 0 12.165 0 9.667 0 7.589.654 6.104 1.872 4.56 3.147 3.757 4.992 3.757 7.218c0 4.039 2.467 5.76 6.476 7.219 2.585.92 3.445 1.574 3.445 2.583 0 .98-.84 1.545-2.354 1.545-1.875 0-4.965-.921-6.99-2.109l-.9 5.555C5.175 22.99 8.385 24 11.714 24c2.641 0 4.843-.624 6.328-1.813 1.664-1.305 2.525-3.236 2.525-5.732 0-4.128-2.524-5.851-6.594-7.305h.003z";

fn over_pm(dst: &mut [f32; 4], rgb: [f32; 3], a: f32) {
    if a <= 0.0 {
        return;
    }
    let inv = 1.0 - a;
    dst[0] = rgb[0] * a + dst[0] * inv;
    dst[1] = rgb[1] * a + dst[1] * inv;
    dst[2] = rgb[2] * a + dst[2] * inv;
    dst[3] = a + dst[3] * inv;
}

fn pm_to_image(pm: &[[f32; 4]], size: u32) -> Arc<RenderImage> {
    let mut bgra = vec![0u8; pm.len() * 4];
    for (i, &[r, g, b, a]) in pm.iter().enumerate() {
        if a <= 1e-4 {
            continue;
        }
        let inv = 1.0 / a;
        let p = i * 4;
        bgra[p] = ((b * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[p + 1] = ((g * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[p + 2] = ((r * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[p + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    let img = RgbaImage::from_raw(size, size, bgra).expect("valid action icon buffer");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

fn raster_multi(paths: &[(&str, [f32; 3])], view_w: f32, view_h: f32) -> Arc<RenderImage> {
    let size = 64u32;
    let s = size as f32;
    let scale = (s / view_w).min(s / view_h);
    let dx = (s - view_w * scale) * 0.5;
    let dy = (s - view_h * scale) * 0.5;
    let xform = Transform::scale(scale, scale).then(&Transform::translation(dx, dy));
    let mut pm = vec![[0.0f32; 4]; (size * size) as usize];
    let mut mask = vec![0u8; (size * size) as usize];
    for &(d, rgb) in paths {
        mask.fill(0);
        let cmds = crate::paint::parse_svg_path(d);
        Mask::new(cmds.as_slice())
            .size(size, size)
            .origin(Origin::TopLeft)
            .transform(Some(xform))
            .style(Style::Fill(Fill::NonZero))
            .render_into(&mut mask, None);
        for (i, &cov) in mask.iter().enumerate() {
            if cov > 0 {
                over_pm(&mut pm[i], rgb, cov as f32 / 255.0);
            }
        }
    }
    pm_to_image(&pm, size)
}

pub(crate) fn brand_icon_image(icon: ActionIcon, dark: bool) -> Option<Arc<RenderImage>> {
    match icon {
        ActionIcon::Dot => None,
        ActionIcon::Notion => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            let rgb = if dark {
                [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
            } else {
                [0x17 as f32 / 255., 0x17 as f32 / 255., 0x17 as f32 / 255.]
            };
            Some(
                slot.get_or_init(|| raster_multi(&[(NOTION_PATH, rgb)], 24.0, 24.0))
                    .clone(),
            )
        }
        ActionIcon::Gmail => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(
                IMG.get_or_init(|| raster_multi(&GMAIL_PATHS, 24.0, 24.0))
                    .clone(),
            )
        }
        ActionIcon::HubSpot => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(
                IMG.get_or_init(|| {
                    raster_multi(
                        &[(HUBSPOT_PATH, [1.0, 0x7a as f32 / 255., 0x59 as f32 / 255.])],
                        24.0,
                        24.0,
                    )
                })
                .clone(),
            )
        }
        ActionIcon::Drive => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(
                IMG.get_or_init(|| raster_multi(&DRIVE_PATHS, 87.3, 78.0))
                    .clone(),
            )
        }
        ActionIcon::Stripe => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(
                IMG.get_or_init(|| {
                    raster_multi(
                        &[(STRIPE_PATH, [0x63 as f32 / 255., 0x5b as f32 / 255., 1.0])],
                        24.0,
                        24.0,
                    )
                })
                .clone(),
            )
        }
    }
}
