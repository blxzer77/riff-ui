//! Resolved tokens, dimensions, branch palette, and built-in brand SVG icon
//! rasterization for `AgentCrew`.

use std::sync::Arc;

use gpui_kit::{BoxShadow, Hsla, Pixels, RenderImage, px};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Fill, Mask, Origin, Style, Transform};

use crate::paint::{hex, mix, parse_svg_path, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const CARD_W: f32 = 222.0;
pub(crate) const INDENT: f32 = 24.0;
pub(crate) const COL_GAP: f32 = 8.0;
pub(crate) const LEVEL_TOP_GAP: f32 = 40.0;
pub(crate) const STACK_GAP: f32 = 10.0;
pub(crate) const ELBOW_RAIL_X: f32 = 17.0;
pub(crate) const ELBOW_TARGET_Y: f32 = 25.0;
pub(crate) const ELBOW_RADIUS: f32 = 8.0;
pub(crate) const STROKE_W: f32 = 1.75;
pub(crate) const DOT_RADIUS: f32 = 3.0;
pub(crate) const RESTING_OPACITY: f32 = 0.55;
pub(crate) const PROJ_POPOVER_W: Pixels = px(310.0);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub tray: Hsla,
    pub card: Hsla,
    pub overlay: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub line: Hsla,
    pub fill: Hsla,
    pub tag: Hsla,
    pub dot: Hsla,
    pub blue: Hsla,
    pub brand_bg: Hsla,
    pub brand_fg: Hsla,
    pub ok_bg: Hsla,
    pub ok_fg: Hsla,
    pub warn_bg: Hsla,
    pub warn_fg: Hsla,
    pub danger_bg: Hsla,
    pub danger_fg: Hsla,
    pub orange: Hsla,
    pub red: Hsla,
    pub primary_bg: Hsla,
    pub primary_fg: Hsla,
    pub focus: Hsla,
    pub radius: Pixels,
    pub radius_lg: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub popover_shadow: Vec<BoxShadow>,
    pub avatar_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let avatar_shadow = vec![css_shadow(1.0, 2.0, 0.0, rgba(0, 0, 0, 0.06))];

        if dark {
            Self {
                dark: true,
                tray: theme.subtle,
                card: theme.surface,
                overlay: theme.overlay,
                ink: theme.ink,
                text: theme.muted,
                muted: theme.muted,
                line: theme.border,
                fill: theme.subtle,
                tag: hex(0x2a2a2e),
                dot: hex(0x111113),
                blue: rgba(77, 141, 255, 0.85),
                brand_bg: hex(0x16243f),
                brand_fg: hex(0x8ab4ff),
                ok_bg: hex(0x123020),
                ok_fg: hex(0x6fd398),
                warn_bg: hex(0x3a2610),
                warn_fg: hex(0xffb35c),
                danger_bg: hex(0x3b1c14),
                danger_fg: hex(0xff7a6b),
                orange: hex(0xf2a15c),
                red: hex(0xff6b61),
                primary_bg: theme.primary,
                primary_fg: theme.on_primary,
                focus: theme.focus,
                radius: theme.radius,
                radius_lg: theme.radius_lg,
                card_shadow: theme.shadow_card.clone(),
                popover_shadow: theme.shadow_popover.clone(),
                avatar_shadow,
            }
        } else {
            Self {
                dark: false,
                tray: theme.subtle,
                card: theme.surface,
                overlay: theme.overlay,
                ink: theme.ink,
                text: theme.muted,
                muted: theme.muted,
                line: theme.border,
                fill: theme.subtle,
                tag: hex(0xf7f7f7),
                dot: hex(0xffffff),
                blue: rgba(0, 96, 226, 0.78),
                brand_bg: hex(0xeaf1ff),
                brand_fg: hex(0x2456d6),
                ok_bg: hex(0xe6f6ed),
                ok_fg: theme.success,
                warn_bg: hex(0xfff1e0),
                warn_fg: theme.warning,
                danger_bg: hex(0xfdecea),
                danger_fg: theme.danger,
                orange: theme.orange,
                red: theme.red,
                primary_bg: theme.primary,
                primary_fg: theme.on_primary,
                focus: theme.focus,
                radius: theme.radius,
                radius_lg: theme.radius_lg,
                card_shadow: theme.shadow_card.clone(),
                popover_shadow: theme.shadow_popover.clone(),
                avatar_shadow,
            }
        }
    }
}

pub(crate) fn branch_palette() -> [Hsla; 6] {
    [
        rgba(166, 81, 240, 0.85),
        rgba(20, 179, 240, 0.85),
        rgba(95, 200, 138, 0.90),
        rgba(238, 62, 158, 0.80),
        rgba(94, 106, 210, 0.85),
        rgba(20, 160, 150, 0.85),
    ]
}

pub(crate) fn branch_color(branch_index: Option<usize>, look: &Look) -> Hsla {
    match branch_index {
        None => look.blue,
        Some(idx) => {
            let palette = branch_palette();
            palette[idx % palette.len()]
        }
    }
}

pub(crate) fn connector_stroke(branch_col: Hsla, card: Hsla, resting: bool) -> Hsla {
    let mixed = mix(branch_col, card, 0.5);
    if resting {
        mixed.opacity(RESTING_OPACITY)
    } else {
        mixed
    }
}

pub(crate) struct BrandIconSpec {
    pub path: &'static str,
    pub light_color: Option<u32>,
    pub dark_color: Option<u32>,
}

const GITHUB_PATH: &str = "M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12";
const LINEAR_PATH: &str = "M2.886 4.18A11.982 11.982 0 0 1 11.99 0C18.624 0 24 5.376 24 12.009c0 3.64-1.62 6.903-4.18 9.105L2.887 4.18ZM1.817 5.626l16.556 16.556c-.524.33-1.075.62-1.65.866L.951 7.277c.247-.575.537-1.126.866-1.65ZM.322 9.163l14.515 14.515c-.71.172-1.443.282-2.195.322L0 11.358a12 12 0 0 1 .322-2.195Zm-.17 4.862 9.823 9.824a12.02 12.02 0 0 1-9.824-9.824Z";
const VERCEL_PATH: &str = "M12 1.608L24 22.392H0Z";
const NOTION_PATH: &str = "M4.459 4.208c.746.606 1.026.56 2.428.466l13.215-.793c.28 0 .047-.28-.046-.326L17.86 1.968c-.42-.326-.981-.7-2.055-.607L3.01 2.295c-.466.046-.56.28-.374.466zm.793 3.08v13.904c0 .747.373 1.027 1.214.98l14.523-.84c.841-.046.935-.56.935-1.167V6.354c0-.606-.233-.933-.748-.887l-15.177.887c-.56.047-.747.327-.747.933zm14.337.745c.093.42 0 .84-.42.888l-.7.14v10.264c-.608.327-1.168.514-1.635.514-.748 0-.935-.234-1.495-.933l-4.577-7.186v6.952L12.21 19s0 .84-1.168.84l-3.222.186c-.093-.186 0-.653.327-.746l.84-.233V9.854L7.822 9.76c-.094-.42.14-1.026.793-1.073l3.456-.233 4.764 7.279v-6.44l-1.215-.139c-.093-.514.28-.887.747-.933zM1.936 1.035l13.31-.98c1.634-.14 2.055-.047 3.082.7l4.249 2.986c.7.513.934.653.934 1.213v16.378c0 1.026-.373 1.634-1.68 1.726l-15.458.934c-.98.047-1.448-.093-1.962-.747l-3.129-4.06c-.56-.747-.793-1.306-.793-1.96V2.667c0-.839.374-1.54 1.447-1.632z";
const SLACK_PATH: &str = "M5.042 15.165a2.528 2.528 0 0 1-2.52 2.523A2.528 2.528 0 0 1 0 15.165a2.527 2.527 0 0 1 2.522-2.52h2.52v2.52zM6.313 15.165a2.527 2.527 0 0 1 2.521-2.52 2.527 2.527 0 0 1 2.521 2.52v6.313A2.528 2.528 0 0 1 8.834 24a2.528 2.528 0 0 1-2.521-2.522v-6.313zM8.834 5.042a2.528 2.528 0 0 1-2.521-2.52A2.528 2.528 0 0 1 8.834 0a2.528 2.528 0 0 1 2.521 2.522v2.52H8.834zM8.834 6.313a2.528 2.528 0 0 1 2.521 2.521 2.528 2.528 0 0 1-2.521 2.521H2.522A2.528 2.528 0 0 1 0 8.834a2.528 2.528 0 0 1 2.522-2.521h6.312zM18.956 8.834a2.528 2.528 0 0 1 2.522-2.521A2.528 2.528 0 0 1 24 8.834a2.528 2.528 0 0 1-2.522 2.521h-2.522V8.834zM17.688 8.834a2.528 2.528 0 0 1-2.523 2.521 2.527 2.527 0 0 1-2.52-2.521V2.522A2.527 2.527 0 0 1 15.165 0a2.528 2.528 0 0 1 2.523 2.522v6.312zM15.165 18.956a2.528 2.528 0 0 1 2.523 2.522A2.528 2.528 0 0 1 15.165 24a2.527 2.527 0 0 1-2.52-2.522v-2.522h2.52zM15.165 17.688a2.527 2.527 0 0 1-2.52-2.523 2.526 2.526 0 0 1 2.52-2.52h6.313A2.527 2.527 0 0 1 24 15.165a2.528 2.528 0 0 1-2.522 2.523h-6.313z";
const STRIPE_PATH: &str = "M13.976 9.15c-2.172-.806-3.356-1.426-3.356-2.409 0-.831.683-1.305 1.901-1.305 2.227 0 4.515.858 6.09 1.631l.89-5.494C18.252.975 15.697 0 12.165 0 9.667 0 7.589.654 6.104 1.872 4.56 3.147 3.757 4.992 3.757 7.218c0 4.039 2.467 5.76 6.476 7.219 2.585.92 3.445 1.574 3.445 2.583 0 .98-.84 1.545-2.354 1.545-1.875 0-4.965-.921-6.99-2.109l-.9 5.555C5.175 22.99 8.385 24 11.714 24c2.641 0 4.843-.624 6.328-1.813 1.664-1.305 2.525-3.236 2.525-5.732 0-4.128-2.524-5.851-6.594-7.305h.003z";
const FIGMA_PATH: &str = "M15.852 8.981h-4.588V0h4.588c2.476 0 4.49 2.014 4.49 4.49s-2.014 4.491-4.49 4.491zM12.735 7.51h3.117c1.665 0 3.019-1.355 3.019-3.019s-1.355-3.019-3.019-3.019h-3.117V7.51zm0 1.471H8.148c-2.476 0-4.49-2.014-4.49-4.49S5.672 0 8.148 0h4.588v8.981zm-4.587-7.51c-1.665 0-3.019 1.355-3.019 3.019s1.354 3.02 3.019 3.02h3.117V1.471H8.148zm4.587 15.019H8.148c-2.476 0-4.49-2.014-4.49-4.49s2.014-4.49 4.49-4.49h4.588v8.98zM8.148 8.981c-1.665 0-3.019 1.355-3.019 3.019s1.355 3.019 3.019 3.019h3.117V8.981H8.148zM8.172 24c-2.489 0-4.515-2.014-4.515-4.49s2.014-4.49 4.49-4.49h4.588v4.441c0 2.503-2.047 4.539-4.563 4.539zm-.024-7.51a3.023 3.023 0 0 0-3.019 3.019c0 1.665 1.365 3.019 3.044 3.019 1.705 0 3.093-1.376 3.093-3.068v-2.97H8.148zm7.704 0h-.098c-2.476 0-4.49-2.014-4.49-4.49s2.014-4.49 4.49-4.49h.098c2.476 0 4.49 2.014 4.49 4.49s-2.014 4.49-4.49 4.49zm-.097-7.509c-1.665 0-3.019 1.355-3.019 3.019s1.355 3.019 3.019 3.019h.098c1.665 0 3.019-1.355 3.019-3.019s-1.355-3.019-3.019-3.019h-.098z";
const JIRA_PATH: &str = "M11.571 11.513H0a5.218 5.218 0 0 0 5.232 5.215h2.13v2.057A5.215 5.215 0 0 0 12.575 24V12.518a1.005 1.005 0 0 0-1.005-1.005zm5.723-5.756H5.736a5.215 5.215 0 0 0 5.215 5.214h2.129v2.058a5.218 5.218 0 0 0 5.215 5.214V6.758a1.001 1.001 0 0 0-1.001-1.001zM23.013 0H11.455a5.215 5.215 0 0 0 5.215 5.215h2.129v2.057A5.215 5.215 0 0 0 24 12.483V1.005A1.001 1.001 0 0 0 23.013 0Z";

pub(crate) fn brand_icon_spec(slug: &str) -> Option<BrandIconSpec> {
    match slug.to_ascii_lowercase().as_str() {
        "github" => Some(BrandIconSpec {
            path: GITHUB_PATH,
            light_color: None,
            dark_color: None,
        }),
        "linear" => Some(BrandIconSpec {
            path: LINEAR_PATH,
            light_color: Some(0x5e6ad2),
            dark_color: Some(0x8892f0),
        }),
        "vercel" => Some(BrandIconSpec {
            path: VERCEL_PATH,
            light_color: None,
            dark_color: None,
        }),
        "notion" => Some(BrandIconSpec {
            path: NOTION_PATH,
            light_color: None,
            dark_color: None,
        }),
        "slack" => Some(BrandIconSpec {
            path: SLACK_PATH,
            light_color: Some(0x4a154b),
            dark_color: Some(0xededed),
        }),
        "stripe" => Some(BrandIconSpec {
            path: STRIPE_PATH,
            light_color: Some(0x635bff),
            dark_color: Some(0x8a84ff),
        }),
        "figma" => Some(BrandIconSpec {
            path: FIGMA_PATH,
            light_color: Some(0xf24e1e),
            dark_color: Some(0xff7262),
        }),
        "jira" => Some(BrandIconSpec {
            path: JIRA_PATH,
            light_color: Some(0x0052cc),
            dark_color: Some(0x4c9aff),
        }),
        _ => None,
    }
}

pub(crate) fn rasterize_svg_icon(
    path: &str,
    color: Hsla,
    size_px: u32,
) -> Option<Arc<RenderImage>> {
    let sz = size_px.max(8);
    let n = (sz as usize) * (sz as usize);
    let s = sz as f32 / 24.0;
    let mut alpha = vec![0u8; n];
    let cmds = parse_svg_path(path);
    Mask::new(cmds.as_slice())
        .size(sz, sz)
        .origin(Origin::TopLeft)
        .transform(Some(Transform::scale(s, s)))
        .style(Style::Fill(Fill::NonZero))
        .render_into(&mut alpha, None);

    let c = color.to_rgb();
    let cr = (c.r.clamp(0.0, 1.0) * 255.0).round() as u8;
    let cg = (c.g.clamp(0.0, 1.0) * 255.0).round() as u8;
    let cb = (c.b.clamp(0.0, 1.0) * 255.0).round() as u8;

    let mut bgra = vec![0u8; n * 4];
    for (i, &a) in alpha.iter().enumerate() {
        if a == 0 {
            continue;
        }
        let out_a = ((f32::from(a) * c.a).round().clamp(0.0, 255.0)) as u8;
        if out_a == 0 {
            continue;
        }
        let idx = i * 4;
        bgra[idx] = cb;
        bgra[idx + 1] = cg;
        bgra[idx + 2] = cr;
        bgra[idx + 3] = out_a;
    }

    let img = RgbaImage::from_raw(sz, sz, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}
