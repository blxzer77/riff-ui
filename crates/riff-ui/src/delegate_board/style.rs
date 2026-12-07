use std::sync::{Arc, OnceLock};

use gpui_kit::{BoxShadow, Hsla, Pixels, RenderImage, point, px};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Fill, Mask, Origin, Style, Transform};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const MAX_WIDTH: Pixels = px(720.);
pub(crate) const NARROW_BP: Pixels = px(560.);
pub(crate) const PILE_WIDTH: Pixels = px(236.);
pub(crate) const MAX_VISIBLE_CHIPS: usize = 3;
pub(crate) const MAX_TOOLTIP_OVERFLOW: usize = 8;
pub(crate) const MAX_TASK_TOOLS: usize = 3;

/// Built-in brand/tool icons used for agent avatars (15×15) and task tool badges (12×12).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DelegateIcon {
    Slack,
    GitHub,
    Notion,
    Figma,
    Stripe,
    Linear,
}

/// Resolved light/dark colors and shadows for [`super::DelegateBoard`].
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub tray: Hsla,
    pub card: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub wash: Hsla,
    pub lane: Hsla,
    pub switch_off: Hsla,
    pub fill: Hsla,
    pub accent: Hsla,
    pub brand_bg: Hsla,
    pub brand_fg: Hsla,
    pub ok_bg: Hsla,
    pub ok_fg: Hsla,
    pub target_bg: Hsla,
    pub shadow: Vec<BoxShadow>,
    pub target_shadow: Vec<BoxShadow>,
    pub thumb_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let ring = |color: Hsla, spread: f32, inset: bool| BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(spread),
            inset,
        };

        let thumb_shadow = vec![css_shadow(1., 2., 0., rgba(0, 0, 0, 0.18))];

        if dark {
            let target_edge = rgba(79, 176, 254, 0.35);
            Self {
                dark: true,
                tray: hex(0x111113),
                card: hex(0x19191b),
                strong: hex(0xffffff),
                ink: rgba(255, 255, 255, 0.9),
                text: rgba(255, 255, 255, 0.62),
                muted: rgba(255, 255, 255, 0.45),
                faint: rgba(255, 255, 255, 0.28),
                wash: rgba(255, 255, 255, 0.04),
                lane: hex(0x141416),
                switch_off: rgba(255, 255, 255, 0.16),
                fill: rgba(255, 255, 255, 0.08),
                accent: hex(0x4fb0fe),
                brand_bg: rgba(0, 119, 255, 0x3a as f32 / 255.0),
                brand_fg: hex(0x70b8ff),
                ok_bg: rgba(34, 255, 153, 0x1e as f32 / 255.0),
                ok_fg: rgba(70, 254, 165, 0xd4 as f32 / 255.0),
                target_bg: rgba(79, 176, 254, 0.08),
                shadow: vec![
                    ring(hex(0x2a2a2e), 1.0, false),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.3)),
                ],
                target_shadow: vec![ring(target_edge, 0.5, true)],
                thumb_shadow,
            }
        } else {
            let target_edge = rgba(1, 144, 254, 0.32);
            Self {
                dark: false,
                tray: hex(0xf0f0f0),
                card: hex(0xffffff),
                strong: hex(0x171717),
                ink: hex(0x171717),
                text: hex(0x6b6b6b),
                muted: hex(0x8a8a8a),
                faint: hex(0xb8b8b8),
                wash: hex(0xf6f6f6),
                lane: hex(0xf4f4f5),
                switch_off: hex(0xdcdcdf),
                fill: hex(0xececec),
                accent: hex(0x4fb0fe),
                brand_bg: rgba(47, 107, 255, 0.08),
                brand_fg: hex(0x2f6bff),
                ok_bg: hex(0xeaf6ef),
                ok_fg: hex(0x1e8a4f),
                target_bg: rgba(1, 144, 254, 0.045),
                shadow: vec![
                    ring(hex(0xececec), 1.0, false),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
                ],
                target_shadow: vec![ring(target_edge, 0.5, true)],
                thumb_shadow,
            }
        }
    }
}

const SLACK_PATHS: [(&str, [f32; 3]); 4] = [
    (
        "M8.834 5.042a2.528 2.528 0 0 1-2.521-2.52A2.528 2.528 0 0 1 8.834 0a2.528 2.528 0 0 1 2.521 2.522v2.52H8.834zm0 1.271a2.528 2.528 0 0 1 2.521 2.521 2.528 2.528 0 0 1-2.521 2.521H2.522A2.528 2.528 0 0 1 0 8.834a2.528 2.528 0 0 1 2.522-2.521h6.312z",
        [0x36 as f32 / 255., 0xc5 as f32 / 255., 0xf0 as f32 / 255.],
    ),
    (
        "M18.956 8.834a2.528 2.528 0 0 1 2.522-2.521A2.528 2.528 0 0 1 24 8.834a2.528 2.528 0 0 1-2.522 2.521h-2.522V8.834zm-1.268 0a2.528 2.528 0 0 1-2.523 2.521 2.527 2.527 0 0 1-2.52-2.521V2.522A2.527 2.527 0 0 1 15.165 0a2.528 2.528 0 0 1 2.523 2.522v6.312z",
        [0x2e as f32 / 255., 0xb6 as f32 / 255., 0x7d as f32 / 255.],
    ),
    (
        "M15.165 18.956a2.528 2.528 0 0 1 2.523 2.522A2.528 2.528 0 0 1 15.165 24a2.527 2.527 0 0 1-2.52-2.522v-2.522h2.52zm0-1.268a2.527 2.527 0 0 1-2.52-2.523 2.526 2.526 0 0 1 2.52-2.52h6.313A2.527 2.527 0 0 1 24 15.165a2.528 2.528 0 0 1-2.522 2.523h-6.313z",
        [0xec as f32 / 255., 0xb2 as f32 / 255., 0x2e as f32 / 255.],
    ),
    (
        "M5.042 15.165a2.528 2.528 0 0 1-2.52 2.523A2.528 2.528 0 0 1 0 15.165a2.527 2.527 0 0 1 2.522-2.52h2.52v2.52zm1.271 0a2.527 2.527 0 0 1 2.521-2.52 2.527 2.527 0 0 1 2.521 2.52v6.313A2.528 2.528 0 0 1 8.834 24a2.528 2.528 0 0 1-2.521-2.522v-6.313z",
        [0xe0 as f32 / 255., 0x1e as f32 / 255., 0x5a as f32 / 255.],
    ),
];

const GITHUB_PATH: &str = "M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12";

const NOTION_PATH: &str = "M4.459 4.208c.746.606 1.026.56 2.428.466l13.215-.793c.28 0 .047-.28-.046-.326L17.86 1.968c-.42-.326-.981-.7-2.055-.607L3.01 2.295c-.466.046-.56.28-.374.466zm.793 3.08v13.904c0 .747.373 1.027 1.214.98l14.523-.84c.841-.046.935-.56.935-1.167V6.354c0-.606-.233-.933-.748-.887l-15.177.887c-.56.047-.747.327-.747.933zm14.337.745c.093.42 0 .84-.42.888l-.7.14v10.264c-.608.327-1.168.514-1.635.514-.748 0-.935-.234-1.495-.933l-4.577-7.186v6.952L12.21 19s0 .84-1.168.84l-3.222.186c-.093-.186 0-.653.327-.746l.84-.233V9.854L7.822 9.76c-.094-.42.14-1.026.793-1.073l3.456-.233 4.764 7.279v-6.44l-1.215-.139c-.093-.514.28-.887.747-.933zM1.936 1.035l13.31-.98c1.634-.14 2.055-.047 3.082.7l4.249 2.986c.7.513.934.653.934 1.213v16.378c0 1.026-.373 1.634-1.68 1.726l-15.458.934c-.98.047-1.448-.093-1.962-.747l-3.129-4.06c-.56-.747-.793-1.306-.793-1.96V2.667c0-.839.374-1.54 1.447-1.632z";

const FIGMA_PATHS: [(&str, [f32; 3]); 5] = [
    (
        "M9.5 57C14.7467 57 19 52.7467 19 47.5V38H9.5C4.25329 38 0 42.2533 0 47.5C0 52.7467 4.25329 57 9.5 57Z",
        [0x0a as f32 / 255., 0xcf as f32 / 255., 0x83 as f32 / 255.],
    ),
    (
        "M0 28.5C0 23.2533 4.25329 19 9.5 19H19V38H9.5C4.25329 38 0 33.7467 0 28.5Z",
        [0xa2 as f32 / 255., 0x59 as f32 / 255., 1.0],
    ),
    (
        "M0 9.5C0 4.25329 4.25329 0 9.5 0H19V19H9.5C4.25329 19 0 14.7467 0 9.5Z",
        [0xf2 as f32 / 255., 0x4e as f32 / 255., 0x1e as f32 / 255.],
    ),
    (
        "M19 0H28.5C33.7467 0 38 4.25329 38 9.5C38 14.7467 33.7467 19 28.5 19H19V0Z",
        [1.0, 0x72 as f32 / 255., 0x62 as f32 / 255.],
    ),
    (
        "M38 28.5C38 33.7467 33.7467 38 28.5 38C23.2533 38 19 33.7467 19 28.5C19 23.2533 23.2533 19 28.5 19C33.7467 19 38 23.2533 38 28.5Z",
        [0x1a as f32 / 255., 0xbc as f32 / 255., 0xfe as f32 / 255.],
    ),
];

const STRIPE_PATH: &str = "M13.976 9.15c-2.172-.806-3.356-1.426-3.356-2.409 0-.831.683-1.305 1.901-1.305 2.227 0 4.515.858 6.09 1.631l.89-5.494C18.252.975 15.697 0 12.165 0 9.667 0 7.589.654 6.104 1.872 4.56 3.147 3.757 4.992 3.757 7.218c0 4.039 2.467 5.76 6.476 7.219 2.585.92 3.445 1.574 3.445 2.583 0 .98-.84 1.545-2.354 1.545-1.875 0-4.965-.921-6.99-2.109l-.9 5.555C5.175 22.99 8.385 24 11.714 24c2.641 0 4.843-.624 6.328-1.813 1.664-1.305 2.525-3.236 2.525-5.732 0-4.128-2.524-5.851-6.594-7.305h.003z";

const LINEAR_PATH: &str = "M1.22541 61.5228c-.2225-.9485.90748-1.5459 1.59638-.857L39.3342 97.1782c.6889.6889.0915 1.8189-.857 1.5964C20.0515 94.4522 5.54779 79.9485 1.22541 61.5228ZM.00189135 46.8891c-.01764375.2833.08887215.5599.28957165.7606L52.3503 99.7085c.2007.2007.4773.3075.7606.2896 2.3692-.1476 4.6938-.46 6.9624-.9259.7645-.157 1.0301-1.0963.4782-1.6481L2.57595 39.4485c-.55186-.5519-1.49117-.2863-1.648174.4782-.465915 2.2686-.77832 4.5932-.92588465 6.9624ZM4.21093 29.7054c-.16649.3738-.08169.8106.20765 1.1l64.77602 64.776c.2894.2894.7262.3742 1.1.2077 1.7861-.7956 3.5171-1.6927 5.1855-2.684.5521-.328.6373-1.0867.1832-1.5407L8.43566 24.3367c-.45409-.4541-1.21271-.3689-1.54074.1832-.99132 1.6684-1.88843 3.3994-2.68399 5.1855ZM12.6587 18.074c-.3701-.3701-.393-.9637-.0443-1.3541C21.7795 6.45931 35.1114 0 49.9519 0 77.5927 0 100 22.4073 100 50.0481c0 14.8405-6.4593 28.1724-16.7199 37.3375-.3903.3487-.984.3258-1.3542-.0443L12.6587 18.074Z";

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
    let img = RgbaImage::from_raw(size, size, bgra).expect("valid delegate icon buffer");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

fn raster_multi(paths: &[(&str, [f32; 3])], view_w: f32, view_h: f32) -> Arc<RenderImage> {
    let size = 48u32;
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

pub(crate) fn brand_icon_image(icon: DelegateIcon, dark: bool) -> Arc<RenderImage> {
    match icon {
        DelegateIcon::Slack => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            IMG.get_or_init(|| raster_multi(&SLACK_PATHS, 24.0, 24.0))
                .clone()
        }
        DelegateIcon::GitHub => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            let rgb = if dark {
                [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
            } else {
                [0x17 as f32 / 255., 0x17 as f32 / 255., 0x17 as f32 / 255.]
            };
            slot.get_or_init(|| raster_multi(&[(GITHUB_PATH, rgb)], 24.0, 24.0))
                .clone()
        }
        DelegateIcon::Notion => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            let rgb = if dark {
                [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
            } else {
                [0x17 as f32 / 255., 0x17 as f32 / 255., 0x17 as f32 / 255.]
            };
            slot.get_or_init(|| raster_multi(&[(NOTION_PATH, rgb)], 24.0, 24.0))
                .clone()
        }
        DelegateIcon::Figma => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            IMG.get_or_init(|| raster_multi(&FIGMA_PATHS, 38.0, 57.0))
                .clone()
        }
        DelegateIcon::Stripe => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            IMG.get_or_init(|| {
                raster_multi(
                    &[(STRIPE_PATH, [0x63 as f32 / 255., 0x5b as f32 / 255., 1.0])],
                    24.0,
                    24.0,
                )
            })
            .clone()
        }
        DelegateIcon::Linear => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            IMG.get_or_init(|| {
                raster_multi(
                    &[(
                        LINEAR_PATH,
                        [0x5e as f32 / 255., 0x6a as f32 / 255., 0xd2 as f32 / 255.],
                    )],
                    100.0,
                    100.0,
                )
            })
            .clone()
        }
    }
}
