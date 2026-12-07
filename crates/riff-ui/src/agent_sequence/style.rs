use std::sync::{Arc, OnceLock};

use gpui_kit::{BoxShadow, Hsla, Pixels, RenderImage, px};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Fill, Mask, Origin, Style, Transform};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const NARROW_BP: Pixels = px(480.);
pub(crate) const ROW_H: f32 = 36.0;
pub(crate) const SELF_H: f32 = 44.0;
pub(crate) const ARROW_Y: f32 = 25.0;
pub(crate) const FRAME_HEAD: f32 = 22.0;
pub(crate) const FRAME_FOOT: f32 = 8.0;
pub(crate) const TOP_PAD: f32 = 8.0;
pub(crate) const BOT_PAD: f32 = 12.0;
pub(crate) const CARD_WIDTH: Pixels = px(256.);

const GITHUB_PATH: &str = "M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12";
const VERCEL_PATH: &str = "M12 1.608L24 22.392H0Z";

/// Resolved color and shadow tokens for [`super::AgentSequence`].
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub card: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub life: Hsla,
    pub tag: Hsla,
    pub blue: Hsla,
    pub person: Hsla,
    pub tool: Hsla,
    pub brand_fg: Hsla,
    pub amber: Hsla,
    pub red: Hsla,
    pub focus: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub pop_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        if theme.mode.is_dark() {
            Self {
                card: hex(0x232326),
                strong: hex(0xededed),
                ink: hex(0xededed),
                text: hex(0xa1a1a6),
                muted: hex(0x7c7c82),
                faint: hex(0x5c5c62),
                line: hex(0x2a2a2e),
                life: hex(0x3a3a3f),
                tag: hex(0x2a2a2e),
                blue: rgba(77, 141, 255, 0.85),
                person: hex(0xededed),
                tool: hex(0x8e8e94),
                brand_fg: hex(0x8ab4ff),
                amber: hex(0xffb35c),
                red: hex(0xff6b61),
                focus: theme.focus,
                card_shadow: theme.shadow_card.clone(),
                pop_shadow: theme.shadow_popover.clone(),
            }
        } else {
            Self {
                card: hex(0xffffff),
                strong: hex(0x171717),
                ink: hex(0x171717),
                text: hex(0x6b6b6b),
                muted: hex(0x8a8a8a),
                faint: hex(0xb0b0b0),
                line: hex(0xececec),
                life: hex(0xd9d9d9),
                tag: hex(0xf5f5f5),
                blue: rgba(0, 96, 226, 0.78),
                person: hex(0x171717),
                tool: hex(0x8a8a8a),
                brand_fg: hex(0x2456d6),
                amber: hex(0xe08a00),
                red: hex(0xf04438),
                focus: theme.focus,
                card_shadow: theme.shadow_card.clone(),
                pop_shadow: theme.shadow_popover.clone(),
            }
        }
    }
}

/// Color cycle for 2nd and subsequent agent participants.
pub(crate) fn agent_palette() -> [Hsla; 6] {
    [
        rgba(166, 81, 240, 0.85),
        rgba(20, 179, 240, 0.85),
        rgba(95, 200, 138, 0.90),
        rgba(238, 62, 158, 0.80),
        rgba(94, 106, 210, 0.85),
        rgba(20, 160, 150, 0.85),
    ]
}

fn raster_single(d: &str, view: f32, rgb: [f32; 3]) -> Arc<RenderImage> {
    let size_px = 56u32;
    let scale = size_px as f32 / view;
    let mut mask = vec![0u8; (size_px * size_px) as usize];
    let cmds = crate::paint::parse_svg_path(d);
    Mask::new(cmds.as_slice())
        .size(size_px, size_px)
        .origin(Origin::TopLeft)
        .transform(Some(Transform::scale(scale, scale)))
        .style(Style::Fill(Fill::NonZero))
        .render_into(&mut mask, None);

    let mut bgra = vec![0u8; (size_px * size_px * 4) as usize];
    let r = (rgb[0] * 255.0).round().clamp(0.0, 255.0) as u8;
    let g = (rgb[1] * 255.0).round().clamp(0.0, 255.0) as u8;
    let b = (rgb[2] * 255.0).round().clamp(0.0, 255.0) as u8;
    for (i, &cov) in mask.iter().enumerate() {
        if cov == 0 {
            continue;
        }
        let p = i * 4;
        bgra[p] = b;
        bgra[p + 1] = g;
        bgra[p + 2] = r;
        bgra[p + 3] = cov;
    }
    let img = RgbaImage::from_raw(size_px, size_px, bgra).expect("valid raster icon buffer");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

pub(crate) fn logo_image(logo: &super::SeqLogo, dark: bool) -> Arc<RenderImage> {
    let rgb = if dark {
        [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
    } else {
        [0x17 as f32 / 255., 0x17 as f32 / 255., 0x17 as f32 / 255.]
    };
    match logo {
        super::SeqLogo::GitHub => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            slot.get_or_init(|| raster_single(GITHUB_PATH, 24.0, rgb))
                .clone()
        }
        super::SeqLogo::Vercel => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            slot.get_or_init(|| raster_single(VERCEL_PATH, 24.0, rgb))
                .clone()
        }
        super::SeqLogo::Image(img) => img.clone(),
    }
}
