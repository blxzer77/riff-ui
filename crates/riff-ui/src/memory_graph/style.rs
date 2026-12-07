//! Resolved tokens, geometry constants, built-in brand SVG icon rasterization,
//! and vector artifact icons for `MemoryGraph`.

use std::sync::Arc;

use gpui_kit::{
    Bounds, BoxShadow, Hsla, PathBuilder, Pixels, RenderImage, Window, point, px, size,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Fill, Mask, Origin, Style, Transform};

use crate::paint::{hex, paint_circle, paint_rounded, parse_svg_path, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const CARD_H: f32 = 74.0;
pub(crate) const AGENT_W: f32 = 224.0;
pub(crate) const AGENT_H_WITH_TOOLS: f32 = 100.0;
pub(crate) const AGENT_H_NO_TOOLS: f32 = 66.0;
pub(crate) const SLOTS: usize = 6;
pub(crate) const ANGLES_DEG: [f32; SLOTS] = [30.0, 60.0, 80.0, 100.0, 120.0, 150.0];
pub(crate) const FILL_ORDER: [usize; SLOTS] = [2, 3, 1, 4, 0, 5];
pub(crate) const WIDE_BREAKPOINT: f32 = 640.0;
pub(crate) const CORNER_R: f32 = 8.0;
pub(crate) const WIRE_W: f32 = 1.5;
pub(crate) const RING_R: f32 = 3.0;
pub(crate) const NARROW_AGENT_MAX_W: f32 = 264.0;
pub(crate) const NARROW_INDENT: f32 = 28.0;
pub(crate) const NARROW_RAIL_X: f32 = 18.0;
pub(crate) const NARROW_STEP: f32 = 82.0;
pub(crate) const NARROW_HEADER_H: f32 = 24.0;
pub(crate) const POPOVER_W: f32 = 288.0;

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub card: Hsla,
    pub overlay: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub line: Hsla,
    pub tag: Hsla,
    pub link: Hsla,
    pub blue: Hsla,
    pub wire: Hsla,
    pub light: Hsla,
    pub brand_fg: Hsla,
    pub amber: Hsla,
    pub danger: Hsla,
    pub primary_bg: Hsla,
    pub primary_fg: Hsla,
    pub focus: Hsla,
    pub radius: Pixels,
    pub radius_lg: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub agent_shadow: Vec<BoxShadow>,
    pub popover_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        if theme.mode.is_dark() {
            let base_shadow = css_shadow(1.0, 2.0, 0.0, rgba(0, 0, 0, 0.3));
            let agent_shadow = vec![
                base_shadow.clone(),
                css_shadow(8.0, 20.0, -10.0, rgba(0, 0, 0, 0.45)),
            ];
            Self {
                dark: true,
                card: theme.surface,
                overlay: theme.overlay,
                strong: theme.ink,
                ink: theme.ink,
                text: theme.muted,
                muted: theme.muted,
                line: theme.border,
                tag: hex(0x2a2a2e),
                link: hex(0x3a3a3f),
                blue: rgba(77, 141, 255, 0.85),
                wire: rgba(79, 176, 254, 0.55),
                light: hex(0x4fb0fe),
                brand_fg: hex(0x8ab4ff),
                amber: hex(0xffb35c),
                danger: theme.danger,
                primary_bg: theme.primary,
                primary_fg: theme.on_primary,
                focus: theme.focus,
                radius: theme.radius,
                radius_lg: theme.radius_lg,
                card_shadow: vec![base_shadow],
                agent_shadow,
                popover_shadow: theme.shadow_popover.clone(),
            }
        } else {
            let base_shadow = css_shadow(1.0, 2.0, 0.0, rgba(0, 0, 0, 0.04));
            let agent_shadow = vec![
                base_shadow.clone(),
                css_shadow(8.0, 20.0, -10.0, rgba(0, 0, 0, 0.14)),
            ];
            Self {
                dark: false,
                card: theme.surface,
                overlay: theme.overlay,
                strong: theme.ink,
                ink: theme.ink,
                text: theme.muted,
                muted: theme.muted,
                line: theme.border,
                tag: hex(0xf5f5f5),
                link: hex(0xcfcfcf),
                blue: rgba(0, 96, 226, 0.78),
                wire: hex(0x83c7fe),
                light: theme.blue,
                brand_fg: hex(0x2456d6),
                amber: hex(0xc77700),
                danger: theme.danger,
                primary_bg: theme.primary,
                primary_fg: theme.on_primary,
                focus: theme.focus,
                radius: theme.radius,
                radius_lg: theme.radius_lg,
                card_shadow: vec![base_shadow],
                agent_shadow,
                popover_shadow: theme.shadow_popover.clone(),
            }
        }
    }
}

pub(crate) struct BrandIconSpec {
    pub path: &'static str,
    pub light_color: Option<u32>,
    pub dark_color: Option<u32>,
}

const GITHUB_PATH: &str = "M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12";
const NOTION_PATH: &str = "M4.459 4.208c.746.606 1.026.56 2.428.466l13.215-.793c.28 0 .047-.28-.046-.326L17.86 1.968c-.42-.326-.981-.7-2.055-.607L3.01 2.295c-.466.046-.56.28-.374.466zm.793 3.08v13.904c0 .747.373 1.027 1.214.98l14.523-.84c.841-.046.935-.56.935-1.167V6.354c0-.606-.233-.933-.748-.887l-15.177.887c-.56.047-.747.327-.747.933zm14.337.745c.093.42 0 .84-.42.888l-.7.14v10.264c-.608.327-1.168.514-1.635.514-.748 0-.935-.234-1.495-.933l-4.577-7.186v6.952L12.21 19s0 .84-1.168.84l-3.222.186c-.093-.186 0-.653.327-.746l.84-.233V9.854L7.822 9.76c-.094-.42.14-1.026.793-1.073l3.456-.233 4.764 7.279v-6.44l-1.215-.139c-.093-.514.28-.887.747-.933zM1.936 1.035l13.31-.98c1.634-.14 2.055-.047 3.082.7l4.249 2.986c.7.513.934.653.934 1.213v16.378c0 1.026-.373 1.634-1.68 1.726l-15.458.934c-.98.047-1.448-.093-1.962-.747l-3.129-4.06c-.56-.747-.793-1.306-.793-1.96V2.667c0-.839.374-1.54 1.447-1.632z";
const LINEAR_PATH: &str = "M2.886 4.18A11.982 11.982 0 0 1 11.99 0C18.624 0 24 5.376 24 12.009c0 3.64-1.62 6.903-4.18 9.105L2.887 4.18ZM1.817 5.626l16.556 16.556c-.524.33-1.075.62-1.65.866L.951 7.277c.247-.575.537-1.126.866-1.65ZM.322 9.163l14.515 14.515c-.71.172-1.443.282-2.195.322L0 11.358a12 12 0 0 1 .322-2.195Zm-.17 4.862 9.823 9.824a12.02 12.02 0 0 1-9.824-9.824Z";
const FIGMA_PATH: &str = "M15.852 8.981h-4.588V0h4.588c2.476 0 4.49 2.014 4.49 4.49s-2.014 4.491-4.49 4.491zM12.735 7.51h3.117c1.665 0 3.019-1.355 3.019-3.019s-1.355-3.019-3.019-3.019h-3.117V7.51zm0 1.471H8.148c-2.476 0-4.49-2.014-4.49-4.49S5.672 0 8.148 0h4.588v8.981zm-4.587-7.51c-1.665 0-3.019 1.355-3.019 3.019s1.354 3.02 3.019 3.02h3.117V1.471H8.148zm4.587 15.019H8.148c-2.476 0-4.49-2.014-4.49-4.49s2.014-4.49 4.49-4.49h4.588v8.98zM8.148 8.981c-1.665 0-3.019 1.355-3.019 3.019s1.355 3.019 3.019 3.019h3.117V8.981H8.148zM8.172 24c-2.489 0-4.515-2.014-4.515-4.49s2.014-4.49 4.49-4.49h4.588v4.441c0 2.503-2.047 4.539-4.563 4.539zm-.024-7.51a3.023 3.023 0 0 0-3.019 3.019c0 1.665 1.365 3.019 3.044 3.019 1.705 0 3.093-1.376 3.093-3.068v-2.97H8.148zm7.704 0h-.098c-2.476 0-4.49-2.014-4.49-4.49s2.014-4.49 4.49-4.49h.098c2.476 0 4.49 2.014 4.49 4.49s-2.014 4.49-4.49 4.49zm-.097-7.509c-1.665 0-3.019 1.355-3.019 3.019s1.355 3.019 3.019 3.019h.098c1.665 0 3.019-1.355 3.019-3.019s-1.355-3.019-3.019-3.019h-.098z";
const SLACK_PATH: &str = "M5.042 15.165a2.528 2.528 0 0 1-2.52 2.523A2.528 2.528 0 0 1 0 15.165a2.527 2.527 0 0 1 2.522-2.52h2.52v2.52zM6.313 15.165a2.527 2.527 0 0 1 2.521-2.52 2.527 2.527 0 0 1 2.521 2.52v6.313A2.528 2.528 0 0 1 8.834 24a2.528 2.528 0 0 1-2.521-2.522v-6.313zM8.834 5.042a2.528 2.528 0 0 1-2.521-2.52A2.528 2.528 0 0 1 8.834 0a2.528 2.528 0 0 1 2.521 2.522v2.52H8.834zM8.834 6.313a2.528 2.528 0 0 1 2.521 2.521 2.528 2.528 0 0 1-2.521 2.521H2.522A2.528 2.528 0 0 1 0 8.834a2.528 2.528 0 0 1 2.522-2.521h6.312zM18.956 8.834a2.528 2.528 0 0 1 2.522-2.521A2.528 2.528 0 0 1 24 8.834a2.528 2.528 0 0 1-2.522 2.521h-2.522V8.834zM17.688 8.834a2.528 2.528 0 0 1-2.523 2.521 2.527 2.527 0 0 1-2.52-2.521V2.522A2.527 2.527 0 0 1 15.165 0a2.528 2.528 0 0 1 2.523 2.522v6.312zM15.165 18.956a2.528 2.528 0 0 1 2.523 2.522A2.528 2.528 0 0 1 15.165 24a2.527 2.527 0 0 1-2.52-2.522v-2.522h2.52zM15.165 17.688a2.527 2.527 0 0 1-2.52-2.523 2.526 2.526 0 0 1 2.52-2.52h6.313A2.527 2.527 0 0 1 24 15.165a2.528 2.528 0 0 1-2.522 2.523h-6.313z";
const STRIPE_PATH: &str = "M13.976 9.15c-2.172-.806-3.356-1.426-3.356-2.409 0-.831.683-1.305 1.901-1.305 2.227 0 4.515.858 6.09 1.631l.89-5.494C18.252.975 15.697 0 12.165 0 9.667 0 7.589.654 6.104 1.872 4.56 3.147 3.757 4.992 3.757 7.218c0 4.039 2.467 5.76 6.476 7.219 2.585.92 3.445 1.574 3.445 2.583 0 .98-.84 1.545-2.354 1.545-1.875 0-4.965-.921-6.99-2.109l-.9 5.555C5.175 22.99 8.385 24 11.714 24c2.641 0 4.843-.624 6.328-1.813 1.664-1.305 2.525-3.236 2.525-5.732 0-4.128-2.524-5.851-6.594-7.305h.003z";
const VERCEL_PATH: &str = "M12 1.608L24 22.392H0Z";
const JIRA_PATH: &str = "M11.571 11.513H0a5.218 5.218 0 0 0 5.232 5.215h2.13v2.057A5.215 5.215 0 0 0 12.575 24V12.518a1.005 1.005 0 0 0-1.005-1.005zm5.723-5.756H5.736a5.215 5.215 0 0 0 5.215 5.214h2.129v2.058a5.218 5.218 0 0 0 5.215 5.214V6.758a1.001 1.001 0 0 0-1.001-1.001zM23.013 0H11.455a5.215 5.215 0 0 0 5.215 5.215h2.129v2.057A5.215 5.215 0 0 0 24 12.483V1.005A1.001 1.001 0 0 0 23.013 0Z";
const HUBSPOT_PATH: &str = "M18.164 7.93V5.084a2.198 2.198 0 001.267-1.978v-.067A2.2 2.2 0 0017.238.845h-.067a2.2 2.2 0 00-2.193 2.193v.067a2.196 2.196 0 001.252 1.973l.013.006v2.852a6.22 6.22 0 00-2.969 1.31l.012-.01-7.828-6.095A2.497 2.497 0 104.3 4.656l-.012.006 7.697 5.991a6.176 6.176 0 00-1.038 3.446c0 1.343.425 2.588 1.147 3.607l-.013-.02-2.342 2.343a1.968 1.968 0 00-.58-.095h-.002a2.033 2.033 0 102.033 2.033 1.978 1.978 0 00-.1-.595l.005.014 2.317-2.317a6.247 6.247 0 104.782-11.134l-.036-.005zm-.964 9.378a3.206 3.206 0 113.215-3.207v.002a3.206 3.206 0 01-3.207 3.207z";
const GMAIL_PATH: &str = "M24 5.457v13.909c0 .904-.732 1.636-1.636 1.636h-3.819V11.73L12 16.64l-6.545-4.91v9.273H1.636A1.636 1.636 0 0 1 0 19.366V5.457c0-2.023 2.309-3.178 3.927-1.964L5.455 4.64 12 9.548l6.545-4.91 1.528-1.145C21.69 2.28 24 3.434 24 5.457z";
const DRIVE_PATH: &str = "M12.01 1.485c-2.082 0-3.754.02-3.743.047.01.02 1.708 3.001 3.774 6.62l3.76 6.574h3.76c2.081 0 3.753-.02 3.742-.047-.005-.02-1.708-3.001-3.775-6.62l-3.76-6.574zm-4.76 1.73a789.828 789.861 0 0 0-3.63 6.319L0 15.868l1.89 3.298 1.885 3.297 3.62-6.335 3.618-6.33-1.88-3.287C8.1 4.704 7.255 3.22 7.25 3.214zm2.259 12.653-.203.348c-.114.198-.96 1.672-1.88 3.287a423.93 423.948 0 0 1-1.698 2.97c-.01.026 3.24.042 7.222.042h7.244l1.796-3.157c.992-1.734 1.85-3.23 1.906-3.323l.104-.167h-7.249z";

pub(crate) fn brand_icon_spec(slug: &str) -> Option<BrandIconSpec> {
    match slug.to_ascii_lowercase().as_str() {
        "github" => Some(BrandIconSpec {
            path: GITHUB_PATH,
            light_color: None,
            dark_color: None,
        }),
        "notion" => Some(BrandIconSpec {
            path: NOTION_PATH,
            light_color: None,
            dark_color: None,
        }),
        "linear" => Some(BrandIconSpec {
            path: LINEAR_PATH,
            light_color: Some(0x5e6ad2),
            dark_color: Some(0x8892f0),
        }),
        "figma" => Some(BrandIconSpec {
            path: FIGMA_PATH,
            light_color: Some(0xf24e1e),
            dark_color: Some(0xff7262),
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
        "vercel" => Some(BrandIconSpec {
            path: VERCEL_PATH,
            light_color: None,
            dark_color: None,
        }),
        "jira" => Some(BrandIconSpec {
            path: JIRA_PATH,
            light_color: Some(0x0052cc),
            dark_color: Some(0x4c9aff),
        }),
        "hubspot" => Some(BrandIconSpec {
            path: HUBSPOT_PATH,
            light_color: Some(0xff7a59),
            dark_color: Some(0xff9275),
        }),
        "gmail" | "mail" => Some(BrandIconSpec {
            path: GMAIL_PATH,
            light_color: Some(0xea4335),
            dark_color: Some(0xf26c61),
        }),
        "drive" | "gdrive" => Some(BrandIconSpec {
            path: DRIVE_PATH,
            light_color: Some(0x4285f4),
            dark_color: Some(0x6ba2ff),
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

/// Built-in visual artifact icon category matching upstream extension/kind mapping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArtifactVisual {
    Excel,
    Sheets,
    Word,
    Markdown,
    Pdf,
    Figma,
    Calendar,
    Mail,
    Chat,
    Link,
    Image,
    Folder,
    Code,
    File,
}

pub(crate) fn detect_artifact_visual(name: &str, kind: Option<&str>) -> ArtifactVisual {
    let lower = name.trim().to_ascii_lowercase();
    if lower.ends_with(".xlsx") || lower.ends_with(".xls") {
        return ArtifactVisual::Excel;
    }
    if lower.ends_with(".csv") {
        return ArtifactVisual::Sheets;
    }
    if lower.ends_with(".docx") || lower.ends_with(".doc") {
        return ArtifactVisual::Word;
    }
    if lower.ends_with(".md") || lower.ends_with(".mdx") {
        return ArtifactVisual::Markdown;
    }
    if lower.ends_with(".pdf") {
        return ArtifactVisual::Pdf;
    }
    if lower.ends_with(".fig") {
        return ArtifactVisual::Figma;
    }
    match kind.map(|k| k.to_ascii_lowercase()).as_deref() {
        Some("calendar") => ArtifactVisual::Calendar,
        Some("mail") => ArtifactVisual::Mail,
        Some("chat") => ArtifactVisual::Chat,
        Some("link") => ArtifactVisual::Link,
        Some("image") => ArtifactVisual::Image,
        Some("folder") => ArtifactVisual::Folder,
        Some("code") => ArtifactVisual::Code,
        _ => ArtifactVisual::File,
    }
}

pub(crate) fn paint_artifact_visual(
    kind: ArtifactVisual,
    bounds: Bounds<Pixels>,
    opacity: f32,
    look: &Look,
    window: &mut Window,
) {
    let pt = |x: f32, y: f32| {
        point(
            bounds.origin.x + bounds.size.width * (x / 16.0),
            bounds.origin.y + bounds.size.height * (y / 16.0),
        )
    };
    let rect = |x: f32, y: f32, w: f32, h: f32| {
        Bounds::new(
            pt(x, y),
            size(
                bounds.size.width * (w / 16.0),
                bounds.size.height * (h / 16.0),
            ),
        )
    };
    let s = bounds.size.width.as_f32() / 16.0;
    let fade = |c: Hsla| c.opacity(opacity);
    let blue_dark = fade(hex(0x00a1ff));
    let blue_light = fade(hex(0x3cc7ff));
    let white = fade(hex(0xffffff));

    match kind {
        ArtifactVisual::Excel => {
            paint_rounded(
                rect(1.0, 1.0, 14.0, 14.0),
                px(3.0 * s),
                fade(hex(0x1d6f42)),
                window,
            );
            let mut p1 = PathBuilder::stroke(px(1.6 * s));
            p1.move_to(pt(5.0, 5.0));
            p1.line_to(pt(11.0, 11.0));
            if let Ok(p) = p1.build() {
                window.paint_path(p, white);
            }
            let mut p2 = PathBuilder::stroke(px(1.6 * s));
            p2.move_to(pt(11.0, 5.0));
            p2.line_to(pt(5.0, 11.0));
            if let Ok(p) = p2.build() {
                window.paint_path(p, white);
            }
        }
        ArtifactVisual::Sheets => {
            paint_rounded(
                rect(2.0, 1.0, 12.0, 14.0),
                px(2.5 * s),
                fade(hex(0x0f9d58)),
                window,
            );
            let mut g = PathBuilder::stroke(px(1.1 * s));
            g.move_to(pt(4.5, 6.5));
            g.line_to(pt(11.5, 6.5));
            g.move_to(pt(4.5, 9.5));
            g.line_to(pt(11.5, 9.5));
            g.move_to(pt(7.8, 5.0));
            g.line_to(pt(7.8, 12.0));
            if let Ok(p) = g.build() {
                window.paint_path(p, white);
            }
        }
        ArtifactVisual::Word => {
            paint_rounded(
                rect(1.0, 1.0, 14.0, 14.0),
                px(3.0 * s),
                fade(hex(0x185abd)),
                window,
            );
            let mut w = PathBuilder::stroke(px(1.45 * s));
            w.move_to(pt(4.2, 5.2));
            w.line_to(pt(5.8, 11.0));
            w.line_to(pt(8.0, 6.8));
            w.line_to(pt(10.2, 11.0));
            w.line_to(pt(11.8, 5.2));
            if let Ok(p) = w.build() {
                window.paint_path(p, white);
            }
        }
        ArtifactVisual::Markdown => {
            paint_rounded(
                rect(1.0, 2.5, 14.0, 11.0),
                px(2.5 * s),
                fade(look.tag),
                window,
            );
            let mut border = PathBuilder::stroke(px(1.0 * s));
            border.move_to(pt(2.0, 3.0));
            border.line_to(pt(14.0, 3.0));
            border.line_to(pt(14.0, 13.0));
            border.line_to(pt(2.0, 13.0));
            border.close();
            if let Ok(p) = border.build() {
                window.paint_path(p, fade(look.link));
            }
            let mut m = PathBuilder::stroke(px(1.3 * s));
            m.move_to(pt(3.8, 10.6));
            m.line_to(pt(3.8, 5.4));
            m.line_to(pt(6.2, 8.2));
            m.line_to(pt(8.6, 5.4));
            m.line_to(pt(8.6, 10.6));
            if let Ok(p) = m.build() {
                window.paint_path(p, fade(look.ink));
            }
            let mut arr = PathBuilder::stroke(px(1.3 * s));
            arr.move_to(pt(11.6, 5.4));
            arr.line_to(pt(11.6, 10.4));
            arr.move_to(pt(10.1, 8.8));
            arr.line_to(pt(11.6, 10.4));
            arr.line_to(pt(13.1, 8.8));
            if let Ok(p) = arr.build() {
                window.paint_path(p, fade(look.ink));
            }
        }
        ArtifactVisual::Pdf => {
            paint_rounded(
                rect(1.5, 1.0, 13.0, 14.0),
                px(3.0 * s),
                fade(hex(0xe53935)),
                window,
            );
            let mut lines = PathBuilder::stroke(px(1.35 * s));
            lines.move_to(pt(4.5, 6.0));
            lines.line_to(pt(11.5, 6.0));
            lines.move_to(pt(4.5, 9.0));
            lines.line_to(pt(10.0, 9.0));
            lines.move_to(pt(4.5, 12.0));
            lines.line_to(pt(8.2, 12.0));
            if let Ok(p) = lines.build() {
                window.paint_path(p, white);
            }
        }
        ArtifactVisual::Figma => {
            let r = px(2.2 * s);
            paint_rounded(rect(3.5, 1.2, 4.5, 4.5), r, fade(hex(0xf24e1e)), window);
            paint_rounded(rect(8.0, 1.2, 4.5, 4.5), r, fade(hex(0xff7262)), window);
            paint_rounded(rect(3.5, 5.7, 4.5, 4.5), r, fade(hex(0xa259ff)), window);
            paint_circle(pt(10.25, 7.95), px(2.25 * s), fade(hex(0x1abcfe)), window);
            paint_rounded(rect(3.5, 10.2, 4.5, 4.5), r, fade(hex(0x0acf83)), window);
        }
        ArtifactVisual::Calendar => {
            paint_rounded(rect(1.5, 2.0, 13.0, 12.5), px(2.5 * s), white, window);
            paint_rounded(
                rect(1.5, 2.0, 13.0, 3.8),
                px(2.0 * s),
                fade(hex(0x4285f4)),
                window,
            );
            paint_rounded(
                rect(1.5, 11.2, 6.5, 3.3),
                px(1.0 * s),
                fade(hex(0x34a853)),
                window,
            );
            paint_rounded(
                rect(8.0, 11.2, 6.5, 3.3),
                px(1.0 * s),
                fade(hex(0xfbbc04)),
                window,
            );
            paint_rounded(
                rect(11.2, 5.8, 3.3, 5.4),
                px(1.0 * s),
                fade(hex(0xea4335)),
                window,
            );
            paint_circle(pt(6.6, 8.6), px(1.4 * s), fade(hex(0x4285f4)), window);
        }
        ArtifactVisual::Mail => {
            paint_rounded(rect(1.0, 2.8, 14.0, 10.4), px(2.2 * s), white, window);
            let mut env = PathBuilder::stroke(px(1.5 * s));
            env.move_to(pt(2.2, 4.4));
            env.line_to(pt(8.0, 8.8));
            env.line_to(pt(13.8, 4.4));
            if let Ok(p) = env.build() {
                window.paint_path(p, fade(hex(0xea4335)));
            }
            let mut l = PathBuilder::stroke(px(1.6 * s));
            l.move_to(pt(2.2, 4.4));
            l.line_to(pt(2.2, 12.0));
            if let Ok(p) = l.build() {
                window.paint_path(p, fade(hex(0x4285f4)));
            }
            let mut r_bar = PathBuilder::stroke(px(1.6 * s));
            r_bar.move_to(pt(13.8, 4.4));
            r_bar.line_to(pt(13.8, 12.0));
            if let Ok(p) = r_bar.build() {
                window.paint_path(p, fade(hex(0x34a853)));
            }
        }
        ArtifactVisual::Chat => {
            paint_rounded(rect(1.5, 2.2, 13.0, 9.6), px(3.0 * s), blue_light, window);
            let mut tail = PathBuilder::fill();
            tail.move_to(pt(4.0, 11.4));
            tail.line_to(pt(3.0, 14.4));
            tail.line_to(pt(7.2, 11.6));
            tail.close();
            if let Ok(p) = tail.build() {
                window.paint_path(p, blue_dark);
            }
            let mut bar = PathBuilder::stroke(px(1.3 * s));
            bar.move_to(pt(4.5, 6.2));
            bar.line_to(pt(11.5, 6.2));
            bar.move_to(pt(4.5, 8.8));
            bar.line_to(pt(9.0, 8.8));
            if let Ok(p) = bar.build() {
                window.paint_path(p, white);
            }
        }
        ArtifactVisual::Link => {
            let mut a = PathBuilder::stroke(px(1.6 * s));
            a.move_to(pt(6.8, 9.2));
            a.line_to(pt(4.6, 11.4));
            a.line_to(pt(3.4, 10.2));
            a.line_to(pt(5.6, 8.0));
            if let Ok(p) = a.build() {
                window.paint_path(p, blue_dark);
            }
            let mut b = PathBuilder::stroke(px(1.6 * s));
            b.move_to(pt(9.2, 6.8));
            b.line_to(pt(11.4, 4.6));
            b.line_to(pt(12.6, 5.8));
            b.line_to(pt(10.4, 8.0));
            if let Ok(p) = b.build() {
                window.paint_path(p, blue_light);
            }
            let mut bridge = PathBuilder::stroke(px(1.5 * s));
            bridge.move_to(pt(6.2, 9.8));
            bridge.line_to(pt(9.8, 6.2));
            if let Ok(p) = bridge.build() {
                window.paint_path(p, blue_dark);
            }
        }
        ArtifactVisual::Image => {
            paint_rounded(rect(1.5, 2.2, 13.0, 11.6), px(2.5 * s), blue_light, window);
            paint_circle(pt(5.2, 5.8), px(1.3 * s), white, window);
            let mut mnt = PathBuilder::fill();
            mnt.move_to(pt(2.6, 12.6));
            mnt.line_to(pt(7.0, 8.2));
            mnt.line_to(pt(9.6, 10.6));
            mnt.line_to(pt(11.6, 8.8));
            mnt.line_to(pt(13.6, 12.6));
            mnt.close();
            if let Ok(p) = mnt.build() {
                window.paint_path(p, blue_dark);
            }
        }
        ArtifactVisual::Folder => {
            paint_rounded(rect(1.5, 2.8, 6.2, 3.2), px(1.4 * s), blue_dark, window);
            paint_rounded(rect(1.5, 4.6, 13.0, 8.8), px(2.2 * s), blue_light, window);
        }
        ArtifactVisual::Code => {
            paint_rounded(
                rect(1.2, 2.0, 13.6, 12.0),
                px(2.5 * s),
                blue_light.opacity(0.24),
                window,
            );
            let mut left_b = PathBuilder::stroke(px(1.5 * s));
            left_b.move_to(pt(6.0, 5.2));
            left_b.line_to(pt(3.4, 8.0));
            left_b.line_to(pt(6.0, 10.8));
            if let Ok(p) = left_b.build() {
                window.paint_path(p, blue_dark);
            }
            let mut right_b = PathBuilder::stroke(px(1.5 * s));
            right_b.move_to(pt(10.0, 5.2));
            right_b.line_to(pt(12.6, 8.0));
            right_b.line_to(pt(10.0, 10.8));
            if let Ok(p) = right_b.build() {
                window.paint_path(p, blue_light);
            }
            let mut slash = PathBuilder::stroke(px(1.3 * s));
            slash.move_to(pt(8.8, 4.8));
            slash.line_to(pt(7.2, 11.2));
            if let Ok(p) = slash.build() {
                window.paint_path(p, blue_dark);
            }
        }
        ArtifactVisual::File => {
            paint_rounded(rect(2.4, 1.4, 11.2, 13.2), px(2.2 * s), blue_light, window);
            let mut fold = PathBuilder::fill();
            fold.move_to(pt(9.6, 1.4));
            fold.line_to(pt(13.6, 5.4));
            fold.line_to(pt(9.6, 5.4));
            fold.close();
            if let Ok(p) = fold.build() {
                window.paint_path(p, blue_dark);
            }
            let mut lines = PathBuilder::stroke(px(1.2 * s));
            lines.move_to(pt(4.8, 8.2));
            lines.line_to(pt(11.2, 8.2));
            lines.move_to(pt(4.8, 11.0));
            lines.line_to(pt(9.4, 11.0));
            if let Ok(p) = lines.build() {
                window.paint_path(p, white);
            }
        }
    }
}
