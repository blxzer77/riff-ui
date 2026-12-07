//! riff-uiux `IntegrationPicker`: searchable split-pane integration directory
//! with Connected / Available groups, animated concentric connection art,
//! brand vector logos, connection toggle switch, and explore action.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, CursorStyle, Edges, ElementId, Entity, FocusHandle,
    FontWeight, Hsla, ImageSource, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ObjectFit, ParentElement as _, PathBuilder, Pixels, RenderImage, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _, Subscription,
    TestSupportExt as _, Window, canvas, div, font, img, point, prelude::FluentBuilder as _, px,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Fill, Mask, Origin, Style, Transform};

use crate::paint::{format_grouped, hex, tabular_figures};
use crate::theme::RiffTheme;
use style::{COMPACT_BP, Look, MAX_WIDTH, NARROW_BP};

const SPREAD_PERIOD_SECS: f32 = 2.8;

const RIFF_APP_PATH: &str = "M106.447 67.3367C106.447 69.7104 104.523 71.6348 102.149 71.6348H75.928C73.5542 71.6348 71.6299 73.5591 71.6299 75.9329V102.16C71.6299 104.534 69.7056 106.458 67.3318 106.458H35.8198C35.8185 106.458 35.8174 106.459 35.8174 106.46C35.8174 106.462 35.8163 106.463 35.8149 106.463H4.29811C1.92433 106.463 0 104.539 0 102.165V39.1262C0 36.7525 1.92433 34.8281 4.29811 34.8281H30.5193C32.8931 34.8281 34.8174 32.9038 34.8174 30.53V4.29812C34.8174 1.92433 36.7417 0 39.1155 0H102.149C104.523 0 106.447 1.92433 106.447 4.29811V67.3367ZM35.8174 66.3425C35.8174 68.7163 37.7417 70.6406 40.1155 70.6406H66.3318C68.7056 70.6406 70.6299 68.7163 70.6299 66.3425V40.1155C70.6299 37.7417 68.7056 35.8174 66.3318 35.8174H40.1155C37.7417 35.8174 35.8174 37.7417 35.8174 40.1155V66.3425Z";

const LINEAR_PATH: &str = "M2.886 4.18A11.982 11.982 0 0 1 11.99 0C18.624 0 24 5.376 24 12.009c0 3.64-1.62 6.903-4.18 9.105L2.887 4.18ZM1.817 5.626l16.556 16.556c-.524.33-1.075.62-1.65.866L.951 7.277c.247-.575.537-1.126.866-1.65ZM.322 9.163l14.515 14.515c-.71.172-1.443.282-2.195.322L0 11.358a12 12 0 0 1 .322-2.195Zm-.17 4.862 9.823 9.824a12.02 12.02 0 0 1-9.824-9.824Z";

const NOTION_PATH: &str = "M4.459 4.208c.746.606 1.026.56 2.428.466l13.215-.793c.28 0 .047-.28-.046-.326L17.86 1.968c-.42-.326-.981-.7-2.055-.607L3.01 2.295c-.466.046-.56.28-.374.466zm.793 3.08v13.904c0 .747.373 1.027 1.214.98l14.523-.84c.841-.046.935-.56.935-1.167V6.354c0-.606-.233-.933-.748-.887l-15.177.887c-.56.047-.747.327-.747.933zm14.337.745c.093.42 0 .84-.42.888l-.7.14v10.264c-.608.327-1.168.514-1.635.514-.748 0-.935-.234-1.495-.933l-4.577-7.186v6.952L12.21 19s0 .84-1.168.84l-3.222.186c-.093-.186 0-.653.327-.746l.84-.233V9.854L7.822 9.76c-.094-.42.14-1.026.793-1.073l3.456-.233 4.764 7.279v-6.44l-1.215-.139c-.093-.514.28-.887.747-.933zM1.936 1.035l13.31-.98c1.634-.14 2.055-.047 3.082.7l4.249 2.986c.7.513.934.653.934 1.213v16.378c0 1.026-.373 1.634-1.68 1.726l-15.458.934c-.98.047-1.448-.093-1.962-.747l-3.129-4.06c-.56-.747-.793-1.306-.793-1.96V2.667c0-.839.374-1.54 1.447-1.632z";

const STRIPE_PATH: &str = "M13.976 9.15c-2.172-.806-3.356-1.426-3.356-2.409 0-.831.683-1.305 1.901-1.305 2.227 0 4.515.858 6.09 1.631l.89-5.494C18.252.975 15.697 0 12.165 0 9.667 0 7.589.654 6.104 1.872 4.56 3.147 3.757 4.992 3.757 7.218c0 4.039 2.467 5.76 6.476 7.219 2.585.92 3.445 1.574 3.445 2.583 0 .98-.84 1.545-2.354 1.545-1.875 0-4.965-.921-6.99-2.109l-.9 5.555C5.175 22.99 8.385 24 11.714 24c2.641 0 4.843-.624 6.328-1.813 1.664-1.305 2.525-3.236 2.525-5.732 0-4.128-2.524-5.851-6.594-7.305h.003z";

const HUBSPOT_PATH: &str = "M18.164 7.93V5.084a2.198 2.198 0 001.267-1.978v-.067A2.2 2.2 0 0017.238.845h-.067a2.2 2.2 0 00-2.193 2.193v.067a2.196 2.196 0 001.252 1.973l.013.006v2.852a6.22 6.22 0 00-2.969 1.31l.012-.01-7.828-6.095A2.497 2.497 0 104.3 4.656l-.012.006 7.697 5.991a6.176 6.176 0 00-1.038 3.446c0 1.343.425 2.588 1.147 3.607l-.013-.02-2.342 2.343a1.968 1.968 0 00-.58-.095h-.002a2.033 2.033 0 102.033 2.033 1.978 1.978 0 00-.1-.595l.005.014 2.317-2.317a6.247 6.247 0 104.782-11.134l-.036-.005zm-.964 9.378a3.206 3.206 0 113.215-3.207v.002a3.206 3.206 0 01-3.207 3.207z";

const SHOPIFY_PATH: &str = "M15.337 23.979l7.216-1.561s-2.604-17.613-2.625-17.73c-.018-.116-.114-.192-.211-.192s-1.929-.136-1.929-.136-1.275-1.274-1.439-1.411c-.045-.037-.075-.057-.121-.074l-.914 21.104h.023zM11.71 11.305s-.81-.424-1.774-.424c-1.447 0-1.504.906-1.504 1.141 0 1.232 3.24 1.715 3.24 4.629 0 2.295-1.44 3.76-3.406 3.76-2.354 0-3.54-1.465-3.54-1.465l.646-2.086s1.245 1.066 2.28 1.066c.675 0 .975-.545.975-.932 0-1.619-2.654-1.694-2.654-4.359-.034-2.237 1.571-4.416 4.827-4.416 1.257 0 1.875.361 1.875.361l-.945 2.715-.02.01zM11.17.83c.136 0 .271.038.405.135-.984.465-2.064 1.639-2.508 3.992-.656.213-1.293.405-1.889.578C7.697 3.75 8.951.84 11.17.84V.83zm1.235 2.949v.135c-.754.232-1.583.484-2.394.736.466-1.777 1.333-2.645 2.085-2.971.193.501.309 1.176.309 2.1zm.539-2.234c.694.074 1.141.867 1.429 1.755-.349.114-.735.231-1.158.366v-.252c0-.752-.096-1.371-.271-1.871v.002zm2.992 1.289c-.02 0-.06.021-.078.021s-.289.075-.714.21c-.423-1.233-1.176-2.37-2.508-2.37h-.115C12.135.209 11.669 0 11.265 0 8.159 0 6.675 3.877 6.21 5.846c-1.194.365-2.063.636-2.16.674-.675.213-.694.232-.772.87-.075.462-1.83 14.063-1.83 14.063L15.009 24l.927-21.166z";

const WEBFLOW_PATH: &str = "M24 4.515l-7.658 14.97H9.149l3.205-6.204h-.144C9.566 16.713 5.621 18.973 0 19.485v-6.118s3.596-.213 5.71-2.435H0V4.515h6.417v5.278l.144-.001 2.622-5.277h4.854v5.244h.144l2.72-5.244H24Z";

const VERCEL_PATH: &str = "M12 1.608L24 22.392H0Z";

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

const AIRTABLE_PATHS: [(&str, [f32; 3]); 3] = [
    (
        "M11.09 2.38L2.02 6.13c-.56.23-.56 1.03 0 1.26l9.07 3.75c.58.24 1.24.24 1.82 0l9.07-3.75c.56-.23.56-1.03 0-1.26l-9.07-3.75a2.38 2.38 0 0 0-1.82 0Z",
        [0xfc as f32 / 255., 0xb4 as f32 / 255., 0.0],
    ),
    (
        "M12.95 12.88v8.43c0 .58.59.98 1.12.75l8.94-3.7c.39-.16.64-.54.64-.96V8.97c0-.58-.59-.98-1.12-.75l-8.94 3.7a1.04 1.04 0 0 0-.64.96Z",
        [0x18 as f32 / 255., 0xbf as f32 / 255., 1.0],
    ),
    (
        "M10.8 13.09L1.65 8.67c-.54-.26-1.17.13-1.17.73v8.09c0 .4.23.77.59.94l8.84 4.26c.56.27 1.21-.14 1.21-.76v-7.95c0-.38-.22-.73-.56-.89Z",
        [0xf8 as f32 / 255., 0x2b as f32 / 255., 0x60 as f32 / 255.],
    ),
];

const CLICKUP_BOTTOM_PATH: &str = "M2 18.439l3.69-2.828c1.961 2.56 4.044 3.739 6.363 3.739 2.307 0 4.33-1.166 6.203-3.704L22 18.405C19.298 22.065 15.941 24 12.053 24 8.178 24 4.788 22.078 2 18.439Z";
const CLICKUP_TOP_PATH: &str =
    "M12.04 6.15l-6.568 5.66-3.036-3.52L12.055 0l9.543 8.296-3.05 3.509L12.04 6.15Z";

/// Built-in vector brand icon in [`IntegrationPicker`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IntegrationBrand {
    Linear,
    Figma,
    Notion,
    Stripe,
    HubSpot,
    Shopify,
    Airtable,
    Webflow,
    Vercel,
    ClickUp,
    Initial,
}

/// One integration entry in [`IntegrationPicker`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntegrationItem {
    pub id: SharedString,
    pub name: SharedString,
    pub domain: SharedString,
    pub category: SharedString,
    pub description: SharedString,
    pub features: Vec<SharedString>,
    pub tile: Option<SharedString>,
    pub brand: IntegrationBrand,
    pub connected: bool,
}

impl IntegrationItem {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        domain: impl Into<SharedString>,
        category: impl Into<SharedString>,
        description: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            domain: domain.into(),
            category: category.into(),
            description: description.into(),
            features: Vec::new(),
            tile: None,
            brand: IntegrationBrand::Initial,
            connected: false,
        }
    }

    pub fn features(mut self, items: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.features = items.into_iter().map(Into::into).collect();
        self
    }

    pub fn tile(mut self, hex_str: impl Into<SharedString>) -> Self {
        self.tile = Some(hex_str.into());
        self
    }

    pub fn brand(mut self, brand: IntegrationBrand) -> Self {
        self.brand = brand;
        self
    }

    pub fn connected(mut self, yes: bool) -> Self {
        self.connected = yes;
        self
    }
}

/// Built-in 10 sample integrations matching riff-uiux's `IntegrationPicker`.
pub fn default_integrations() -> Vec<IntegrationItem> {
    vec![
        IntegrationItem::new(
            "linear",
            "Linear",
            "linear.app",
            "Project management",
            "Turn requests from chat into issues and keep their status in sync both ways.",
        )
        .tile("#5E6AD2")
        .brand(IntegrationBrand::Linear)
        .connected(true)
        .features([
            "Create issues from any message",
            "Two-way status sync",
            "Link issues to customers",
        ]),
        IntegrationItem::new(
            "figma",
            "Figma",
            "figma.com",
            "Design",
            "Preview frames where you talk about them and link designs to their tasks.",
        )
        .tile("#ffffff")
        .brand(IntegrationBrand::Figma)
        .features([
            "Live frame previews",
            "Comment threads in one place",
            "Link frames to tasks",
        ]),
        IntegrationItem::new(
            "notion",
            "Notion",
            "notion.so",
            "Docs & wiki",
            "Search your workspace while you write and save answers as pages.",
        )
        .tile("#ffffff")
        .brand(IntegrationBrand::Notion)
        .connected(true)
        .features([
            "Search pages and databases",
            "Save answers as pages",
            "Keep docs in sync",
        ]),
        IntegrationItem::new(
            "stripe",
            "Stripe",
            "stripe.com",
            "Payments",
            "See customers, invoices and subscriptions next to every conversation.",
        )
        .tile("#635BFF")
        .brand(IntegrationBrand::Stripe)
        .connected(true)
        .features([
            "Customer and invoice lookup",
            "Subscription changes as events",
            "Revenue per account",
        ]),
        IntegrationItem::new(
            "hubspot",
            "HubSpot",
            "hubspot.com",
            "CRM",
            "Keep contacts and deals current – notes and calls are logged for you.",
        )
        .tile("#FF7A59")
        .brand(IntegrationBrand::HubSpot)
        .features([
            "Sync contacts and companies",
            "Log activity on deals",
            "Trigger workflows",
        ]),
        IntegrationItem::new(
            "shopify",
            "Shopify",
            "shopify.com",
            "Commerce",
            "Answer customer questions with the real order, product and stock in view.",
        )
        .tile("#95BF47")
        .brand(IntegrationBrand::Shopify)
        .features([
            "Order and refund lookup",
            "Low-stock alerts",
            "Product catalog search",
        ]),
        IntegrationItem::new(
            "airtable",
            "Airtable",
            "airtable.com",
            "Databases",
            "Read and update any base – rows and fields stay linked to your projects.",
        )
        .tile("#ffffff")
        .brand(IntegrationBrand::Airtable)
        .features([
            "Read and write records",
            "Watch views for changes",
            "Map fields to properties",
        ]),
        IntegrationItem::new(
            "webflow",
            "Webflow",
            "webflow.com",
            "Website",
            "Publish CMS items and collect form submissions right from your workspace.",
        )
        .tile("#146EF5")
        .brand(IntegrationBrand::Webflow)
        .features([
            "Publish CMS items",
            "Collect form submissions",
            "Schedule site updates",
        ]),
        IntegrationItem::new(
            "vercel",
            "Vercel",
            "vercel.com",
            "Developer tools",
            "Follow deployments, previews and failed builds without switching tabs.",
        )
        .tile("#000000")
        .brand(IntegrationBrand::Vercel)
        .features([
            "Deployment status",
            "Preview links in threads",
            "Build failure alerts",
        ]),
        IntegrationItem::new(
            "clickup",
            "ClickUp",
            "clickup.com",
            "Project management",
            "Create tasks, assign owners and track due dates across your spaces.",
        )
        .tile("#ffffff")
        .brand(IntegrationBrand::ClickUp)
        .features([
            "Create and assign tasks",
            "Due date reminders",
            "Sync across spaces",
        ]),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TileTone {
    Ink,
    Light,
    Brand(Hsla),
}

pub(crate) fn parse_hex_color(s: &str) -> Option<Hsla> {
    let raw = s.trim().strip_prefix('#')?;
    let val = match raw.len() {
        3 => {
            let r = u32::from_str_radix(&raw[0..1], 16).ok()?;
            let g = u32::from_str_radix(&raw[1..2], 16).ok()?;
            let b = u32::from_str_radix(&raw[2..3], 16).ok()?;
            ((r * 17) << 16) | ((g * 17) << 8) | (b * 17)
        }
        6 => u32::from_str_radix(raw, 16).ok()?,
        _ => return None,
    };
    Some(hex(val))
}

pub(crate) fn classify_tile_tone(tile: Option<&str>) -> TileTone {
    let Some(t) = tile.map(str::trim).filter(|s| !s.is_empty()) else {
        return TileTone::Ink;
    };
    let low = t.to_ascii_lowercase();
    if low == "#000" || low == "#000000" {
        return TileTone::Ink;
    }
    if low == "#fff" || low == "#ffffff" {
        return TileTone::Light;
    }
    parse_hex_color(&low).map_or(TileTone::Ink, TileTone::Brand)
}

pub(crate) fn filter_integrations<'a>(
    items: &'a [IntegrationItem],
    query: &str,
) -> Vec<&'a IntegrationItem> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return items.iter().collect();
    }
    items
        .iter()
        .filter(|item| {
            let hay = format!("{} {} {}", item.name, item.domain, item.category).to_lowercase();
            hay.contains(&q)
        })
        .collect()
}

/// Evaluates CSS `cubic-bezier(x1, y1, x2, y2)` at progress `x` in `[0, 1]`.
pub(crate) fn cubic_bezier_y(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    let sample = |a: f32, b: f32, t: f32| -> f32 {
        let mt = 1.0 - t;
        3.0 * mt * mt * t * a + 3.0 * mt * t * t * b + t * t * t
    };
    let deriv = |a: f32, b: f32, t: f32| -> f32 {
        let mt = 1.0 - t;
        3.0 * mt * mt * a + 6.0 * mt * t * (b - a) + 3.0 * t * t * (1.0 - b)
    };
    let mut t = x;
    for _ in 0..6 {
        let err = sample(x1, x2, t) - x;
        let d = deriv(x1, x2, t);
        if d.abs() < 1e-6 {
            break;
        }
        t = (t - err / d).clamp(0.0, 1.0);
    }
    sample(y1, y2, t).clamp(0.0, 1.0)
}

/* ---------- Vector logo rasterization via swash::zeno ---------- */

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
    let img = RgbaImage::from_raw(size, size, bgra).expect("valid raster icon buffer");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

fn raster_single(d: &str, view: f32, rule: Fill, rgb: [f32; 3]) -> Arc<RenderImage> {
    let size = 64u32;
    let scale = size as f32 / view;
    let mut mask = vec![0u8; (size * size) as usize];
    Mask::new(d)
        .size(size, size)
        .origin(Origin::TopLeft)
        .transform(Some(Transform::scale(scale, scale)))
        .style(Style::Fill(rule))
        .render_into(&mut mask, None);
    let mut pm = vec![[0.0f32; 4]; (size * size) as usize];
    for (i, &cov) in mask.iter().enumerate() {
        if cov > 0 {
            over_pm(&mut pm[i], rgb, cov as f32 / 255.0);
        }
    }
    pm_to_image(&pm, size)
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
        Mask::new(d)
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

fn raster_clickup() -> Arc<RenderImage> {
    let size = 64u32;
    let scale = size as f32 / 24.0;
    let xform = Transform::scale(scale, scale);
    let mut pm = vec![[0.0f32; 4]; (size * size) as usize];
    let mut mask = vec![0u8; (size * size) as usize];
    let layers: [(&str, [f32; 3], [f32; 3]); 2] = [
        (
            CLICKUP_BOTTOM_PATH,
            [0x89 as f32 / 255., 0x30 as f32 / 255., 0xfd as f32 / 255.],
            [0x49 as f32 / 255., 0xcc as f32 / 255., 0xf9 as f32 / 255.],
        ),
        (
            CLICKUP_TOP_PATH,
            [1.0, 0x02 as f32 / 255., 0xf0 as f32 / 255.],
            [1.0, 0xc8 as f32 / 255., 0.0],
        ),
    ];
    let w = size as usize;
    for (d, c0, c1) in layers {
        mask.fill(0);
        Mask::new(d)
            .size(size, size)
            .origin(Origin::TopLeft)
            .transform(Some(xform))
            .style(Style::Fill(Fill::NonZero))
            .render_into(&mut mask, None);
        for (i, &cov) in mask.iter().enumerate() {
            if cov > 0 {
                let t = ((i % w) as f32 + 0.5) / size as f32;
                let rgb = [
                    c0[0] + (c1[0] - c0[0]) * t,
                    c0[1] + (c1[1] - c0[1]) * t,
                    c0[2] + (c1[2] - c0[2]) * t,
                ];
                over_pm(&mut pm[i], rgb, cov as f32 / 255.0);
            }
        }
    }
    pm_to_image(&pm, size)
}

fn riff_app_image() -> Arc<RenderImage> {
    static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
    IMG.get_or_init(|| raster_single(RIFF_APP_PATH, 107.0, Fill::EvenOdd, [1.0, 1.0, 1.0]))
        .clone()
}

fn brand_image(brand: IntegrationBrand, dark: bool) -> Option<Arc<RenderImage>> {
    match brand {
        IntegrationBrand::Linear => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(
                IMG.get_or_init(|| {
                    raster_single(LINEAR_PATH, 24.0, Fill::NonZero, [1.0, 1.0, 1.0])
                })
                .clone(),
            )
        }
        IntegrationBrand::Figma => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(
                IMG.get_or_init(|| raster_multi(&FIGMA_PATHS, 38.0, 57.0))
                    .clone(),
            )
        }
        IntegrationBrand::Notion => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            let rgb = if dark {
                [0.92, 0.92, 0.93]
            } else {
                [0.09, 0.09, 0.09]
            };
            Some(
                slot.get_or_init(|| raster_single(NOTION_PATH, 24.0, Fill::NonZero, rgb))
                    .clone(),
            )
        }
        IntegrationBrand::Stripe => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(
                IMG.get_or_init(|| {
                    raster_single(STRIPE_PATH, 24.0, Fill::NonZero, [1.0, 1.0, 1.0])
                })
                .clone(),
            )
        }
        IntegrationBrand::HubSpot => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(
                IMG.get_or_init(|| {
                    raster_single(HUBSPOT_PATH, 24.0, Fill::NonZero, [1.0, 1.0, 1.0])
                })
                .clone(),
            )
        }
        IntegrationBrand::Shopify => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(
                IMG.get_or_init(|| {
                    raster_single(SHOPIFY_PATH, 24.0, Fill::NonZero, [1.0, 1.0, 1.0])
                })
                .clone(),
            )
        }
        IntegrationBrand::Airtable => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(
                IMG.get_or_init(|| raster_multi(&AIRTABLE_PATHS, 24.0, 24.0))
                    .clone(),
            )
        }
        IntegrationBrand::Webflow => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(
                IMG.get_or_init(|| {
                    raster_single(WEBFLOW_PATH, 24.0, Fill::NonZero, [1.0, 1.0, 1.0])
                })
                .clone(),
            )
        }
        IntegrationBrand::Vercel => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            let rgb = if dark {
                [0x11 as f32 / 255., 0x11 as f32 / 255., 0x13 as f32 / 255.]
            } else {
                [1.0, 1.0, 1.0]
            };
            Some(
                slot.get_or_init(|| raster_single(VERCEL_PATH, 24.0, Fill::NonZero, rgb))
                    .clone(),
            )
        }
        IntegrationBrand::ClickUp => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(IMG.get_or_init(raster_clickup).clone())
        }
        IntegrationBrand::Initial => None,
    }
}

/* ---------- Stroke UI icons ---------- */

fn search_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(17.))
        .h(px(17.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (y / 24.0),
                        )
                    };
                    let mut c = PathBuilder::stroke(px(1.6));
                    for i in 0..=24 {
                        let a = (i as f32 / 24.0) * std::f32::consts::TAU;
                        let p = pt(11.0 + a.cos() * 7.0, 11.0 + a.sin() * 7.0);
                        if i == 0 {
                            c.move_to(p);
                        } else {
                            c.line_to(p);
                        }
                    }
                    if let Ok(p) = c.build() {
                        window.paint_path(p, color);
                    }
                    let mut tail = PathBuilder::stroke(px(1.6));
                    tail.move_to(pt(20.0, 20.0));
                    tail.line_to(pt(16.5, 16.5));
                    if let Ok(p) = tail.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn chevron_icon(left: bool, size_px: f32, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(size_px))
        .h(px(size_px))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (y / 24.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.7));
                    if left {
                        pb.move_to(pt(15.0, 6.0));
                        pb.line_to(pt(9.0, 12.0));
                        pb.line_to(pt(15.0, 18.0));
                    } else {
                        pb.move_to(pt(9.0, 6.0));
                        pb.line_to(pt(15.0, 12.0));
                        pb.line_to(pt(9.0, 18.0));
                    }
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn check_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(13.))
        .h(px(13.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (y / 24.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(2.2));
                    pb.move_to(pt(5.0, 12.5));
                    pb.line_to(pt(9.5, 17.0));
                    pb.line_to(pt(19.0, 7.5));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn link_arrows_icon(connected: bool, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(30.))
        .h(px(30.))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div().w(px(20.)).h(px(20.)).child(
                canvas(
                    |_, _, _| {},
                    move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                        let pt = |x: f32, y: f32| {
                            let (rx, ry) = if connected {
                                (24.0 - x, 24.0 - y)
                            } else {
                                (x, y)
                            };
                            point(
                                b.origin.x + b.size.width * (rx / 24.0),
                                b.origin.y + b.size.height * (ry / 24.0),
                            )
                        };
                        let mut top = PathBuilder::stroke(px(1.8));
                        top.move_to(pt(4.0, 9.0));
                        top.line_to(pt(19.0, 9.0));
                        if let Ok(p) = top.build() {
                            window.paint_path(p, color);
                        }
                        let mut top_head = PathBuilder::stroke(px(1.8));
                        top_head.move_to(pt(15.0, 5.0));
                        top_head.line_to(pt(19.0, 9.0));
                        top_head.line_to(pt(15.0, 13.0));
                        if let Ok(p) = top_head.build() {
                            window.paint_path(p, color);
                        }
                        let mut bot = PathBuilder::stroke(px(1.8));
                        bot.move_to(pt(20.0, 15.0));
                        bot.line_to(pt(5.0, 15.0));
                        if let Ok(p) = bot.build() {
                            window.paint_path(p, color);
                        }
                        let mut bot_head = PathBuilder::stroke(px(1.8));
                        bot_head.move_to(pt(9.0, 19.0));
                        bot_head.line_to(pt(5.0, 15.0));
                        bot_head.line_to(pt(9.0, 11.0));
                        if let Ok(p) = bot_head.build() {
                            window.paint_path(p, color);
                        }
                    },
                )
                .size_full(),
            ),
        )
        .into_any_element()
}

fn brand_tile_el(
    item: &IntegrationItem,
    tile_px: f32,
    radius_px: f32,
    icon_px: f32,
    with_shadow: bool,
    look: &Look,
) -> AnyElement {
    let tone = classify_tile_tone(item.tile.as_deref());
    let (bg, ring, fg) = match tone {
        TileTone::Ink => (look.ink_tile_bg, look.app_tile_ring, look.ink_tile_fg),
        TileTone::Light => (look.light_tile_bg, look.light_tile_ring, look.ink),
        TileTone::Brand(col) => (col, look.brand_tile_ring, hex(0xffffff)),
    };

    let content: AnyElement = if let Some(im) = brand_image(item.brand, look.dark) {
        img(ImageSource::Render(im))
            .flex_none()
            .w(px(icon_px))
            .h(px(icon_px))
            .object_fit(ObjectFit::Contain)
            .into_any_element()
    } else {
        let initial = item
            .name
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "?".to_owned());
        div()
            .text_size(px(icon_px * 0.72))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(fg)
            .child(initial)
            .into_any_element()
    };

    div()
        .flex_none()
        .w(px(tile_px))
        .h(px(tile_px))
        .rounded(px(radius_px))
        .bg(bg)
        .border_1()
        .border_color(ring)
        .when(with_shadow, |d| d.shadow(look.tile_shadow.clone()))
        .flex()
        .items_center()
        .justify_center()
        .child(content)
        .into_any_element()
}

fn rings_canvas(
    connected: bool,
    phase_secs: f32,
    reduce_motion: bool,
    ring_col: Hsla,
    accent: Hsla,
) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, _, window: &mut Window, _| {
            let center = b.center();
            let draw_ring = |radius: f32, col: Hsla, w: &mut Window| {
                let mut pb = PathBuilder::stroke(px(1.));
                let steps = 48;
                for i in 0..=steps {
                    let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
                    let p = point(
                        center.x + px(a.cos() * radius),
                        center.y + px(a.sin() * radius),
                    );
                    if i == 0 {
                        pb.move_to(p);
                    } else {
                        pb.line_to(p);
                    }
                }
                if let Ok(p) = pb.build() {
                    w.paint_path(p, col);
                }
            };
            for diam in [90.0f32, 146.0, 202.0] {
                draw_ring(diam * 0.5, ring_col, window);
            }
            if connected && !reduce_motion {
                let p = (phase_secs / SPREAD_PERIOD_SECS).rem_euclid(1.0);
                let eased = cubic_bezier_y(0.22, 1.0, 0.36, 1.0, p);
                let scale = 0.9 + (2.6 - 0.9) * eased;
                let op = 0.9 * (1.0 - eased);
                if op > 0.004 {
                    draw_ring(45.0 * scale, accent.opacity(op * 0.45), window);
                }
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
    .into_any_element()
}

type ToggleCb = Arc<dyn Fn(&str, bool, &mut Window, &mut App)>;
type ExploreCb = Arc<dyn Fn(&str, &mut Window, &mut App)>;
type SimpleCb = Arc<dyn Fn(&mut Window, &mut App)>;

/// Deterministic pin overrides for stories and tests.
#[derive(Clone, Copy, Debug, Default)]
pub struct IntegrationPickerPin {
    pub freeze: Option<Duration>,
}

struct PickerState {
    connected: BTreeSet<String>,
    /// Snapshot of connected ids used for Connected / Available grouping;
    /// refreshed only when the search query changes so toggling never jumps rows.
    grouped_connected: BTreeSet<String>,
    last_query: String,
    selected_id: SharedString,
    search_input: Entity<InputState>,
    list_focus: FocusHandle,
    started: Instant,
    root_width: Cell<Pixels>,
    _sub: Subscription,
}

/// Searchable split-pane integration picker with connection preview art,
/// toggle switch, feature list, and explore button.
#[derive(IntoElement)]
pub struct IntegrationPicker {
    id: ElementId,
    integrations: Vec<IntegrationItem>,
    app_name: SharedString,
    default_selected: Option<SharedString>,
    width: Option<Pixels>,
    on_toggle: Option<ToggleCb>,
    on_explore: Option<ExploreCb>,
    on_back: Option<SimpleCb>,
    on_close: Option<SimpleCb>,
    pin: Option<IntegrationPickerPin>,
}

impl IntegrationPicker {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            integrations: default_integrations(),
            app_name: "riff-uiux".into(),
            default_selected: None,
            width: None,
            on_toggle: None,
            on_explore: None,
            on_back: None,
            on_close: None,
            pin: None,
        }
    }

    pub fn integrations(mut self, items: impl IntoIterator<Item = IntegrationItem>) -> Self {
        self.integrations = items.into_iter().collect();
        self
    }

    pub fn app_name(mut self, name: impl Into<SharedString>) -> Self {
        self.app_name = name.into();
        self
    }

    pub fn default_selected(mut self, id: impl Into<SharedString>) -> Self {
        self.default_selected = Some(id.into());
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_toggle(mut self, cb: impl Fn(&str, bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Arc::new(cb));
        self
    }

    pub fn on_explore(mut self, cb: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_explore = Some(Arc::new(cb));
        self
    }

    pub fn on_back(mut self, cb: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_back = Some(Arc::new(cb));
        self
    }

    pub fn on_close(mut self, cb: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Arc::new(cb));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: IntegrationPickerPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for IntegrationPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let reduce_motion = cx.reduce_motion();
        let frozen = self.pin.and_then(|p| p.freeze);

        let init_connected: BTreeSet<String> = self
            .integrations
            .iter()
            .filter(|i| i.connected)
            .map(|i| i.id.to_string())
            .collect();
        let init_selected = self
            .default_selected
            .clone()
            .or_else(|| self.integrations.first().map(|i| i.id.clone()))
            .unwrap_or_default();
        let look_init = look.clone();

        let state = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            |window, cx| {
                let search_input = cx.new(|cx| {
                    let mut st = InputState::new(window, cx).placeholder("Search integrations");
                    st.set_accessibility(
                        InputAccessibility::new(Some(Role::TextInput))
                            .with_label(Some("Search integrations".into()))
                            .with_value_exposed(true),
                    );
                    st.set_editor_paddings(Edges::all(px(0.)));
                    st.set_editor_style(InputEditorStyle {
                        foreground: look_init.ink,
                        muted_foreground: look_init.faint,
                        caret: look_init.ink,
                        selection: look_init.accent.opacity(0.22),
                        ..Default::default()
                    });
                    st
                });
                let sub = cx.subscribe(&search_input, |_: &mut PickerState, _, ev, cx| {
                    if matches!(ev, InputEvent::Change) {
                        cx.notify();
                    }
                });
                PickerState {
                    grouped_connected: init_connected.clone(),
                    connected: init_connected,
                    last_query: String::new(),
                    selected_id: init_selected,
                    search_input,
                    list_focus: cx.focus_handle(),
                    started: Instant::now(),
                    root_width: Cell::new(px(0.)),
                    _sub: sub,
                }
            },
        );

        let search_input = state.read(cx).search_input.clone();
        search_input.update(cx, |inp, _| {
            inp.set_editor_paddings(Edges::all(px(0.)));
            inp.set_editor_style(InputEditorStyle {
                foreground: look.ink,
                muted_foreground: look.faint,
                caret: look.ink,
                selection: look.accent.opacity(0.22),
                ..Default::default()
            });
        });

        let query = search_input.read(cx).value().to_string();
        let q_trim = query.trim().to_owned();

        // Refresh group membership snapshot only when the search query changes.
        let (connected, grouped_connected, selected_id, list_focus, started, measured_w) = state
            .update(cx, |s, _| {
                if s.last_query != query {
                    s.last_query = query.clone();
                    s.grouped_connected = s.connected.clone();
                }
                (
                    s.connected.clone(),
                    s.grouped_connected.clone(),
                    s.selected_id.clone(),
                    s.list_focus.clone(),
                    s.started,
                    s.root_width.get(),
                )
            });

        let eff_w = self.width.unwrap_or(measured_w);
        let narrow = eff_w > px(0.) && eff_w <= NARROW_BP;
        let compact = eff_w > px(0.) && eff_w <= COMPACT_BP;

        let visible = filter_integrations(&self.integrations, &q_trim);
        let connected_group: Vec<&IntegrationItem> = visible
            .iter()
            .copied()
            .filter(|i| grouped_connected.contains(i.id.as_ref()))
            .collect();
        let available_group: Vec<&IntegrationItem> = visible
            .iter()
            .copied()
            .filter(|i| !grouped_connected.contains(i.id.as_ref()))
            .collect();

        let flat_visible: Vec<&IntegrationItem> = connected_group
            .iter()
            .chain(available_group.iter())
            .copied()
            .collect();

        let active_item = flat_visible
            .iter()
            .copied()
            .find(|i| i.id == selected_id)
            .or_else(|| flat_visible.first().copied());

        let active_is_connected = active_item.is_some_and(|i| connected.contains(i.id.as_ref()));

        let phase_secs = match frozen {
            Some(d) => d.as_secs_f32(),
            None => started.elapsed().as_secs_f32(),
        };
        if active_is_connected && !reduce_motion && frozen.is_none() {
            let st_raf = state.clone();
            window.on_next_frame(move |_, cx| {
                st_raf.update(cx, |_, cx| cx.notify());
            });
        }

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let connected_total = self
            .integrations
            .iter()
            .filter(|i| connected.contains(i.id.as_ref()))
            .count();

        // Header bar
        let card_bg = look.card;
        let ink_c = look.ink;
        let back_btn = self.on_back.clone().map(|on_back| {
            div()
                .id(ElementId::from((self.id.clone(), "back")))
                .role(Role::Button)
                .aria_label("Back")
                .flex_none()
                .w(px(26.))
                .h(px(26.))
                .rounded(px(7.))
                .hover(move |s| s.bg(card_bg).text_color(ink_c))
                .flex()
                .items_center()
                .justify_center()
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| on_back(window, cx))
                .child(chevron_icon(true, 15., look.muted))
                .test_support()
        });

        let header = div()
            .w_full()
            .h(px(40.))
            .pl(px(12.))
            .pr(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .when_some(back_btn, |d, btn| d.child(btn))
            .child(
                div()
                    .text_size(px(13.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .child("Integrations"),
            )
            .when(!narrow, |d| {
                d.child(
                    div()
                        .ml_auto()
                        .font(tnum_font.clone())
                        .text_size(px(12.5))
                        .text_color(look.muted)
                        .child(format!(
                            "{} of {} connected",
                            format_grouped(connected_total as u64),
                            format_grouped(self.integrations.len() as u64)
                        )),
                )
            });

        // Search row
        let search_esc = search_input.clone();
        let on_close_esc = self.on_close.clone();
        let lf_down = list_focus.clone();
        let search_row = div()
            .w_full()
            .h(px(46.))
            .px(px(14.))
            .border_b_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .gap(px(10.))
            .on_key_down(
                move |ev: &KeyDownEvent, window, cx| match ev.keystroke.key.as_str() {
                    "escape" => {
                        let has_val = !search_esc.read(cx).value().is_empty();
                        if has_val {
                            search_esc.update(cx, |inp, cx| inp.set_value("", window, cx));
                        } else if let Some(cb) = &on_close_esc {
                            cb(window, cx);
                        }
                    }
                    "down" => lf_down.focus(window, cx),
                    _ => {}
                },
            )
            .child(search_icon(look.muted))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .font_family(theme.font_family.clone())
                    .text_size(px(14.))
                    .text_color(look.ink)
                    .child(Input::new(&search_input)),
            )
            .when(!compact, |d| {
                d.child(
                    div()
                        .flex_none()
                        .text_size(px(12.5))
                        .text_color(look.faint)
                        .child("⌘/"),
                )
            });

        // Left grouped list
        let flat_ids: Vec<SharedString> = flat_visible.iter().map(|i| i.id.clone()).collect();
        let cur_active_id = active_item.map(|i| i.id.clone()).unwrap_or_default();
        let st_list_key = state.clone();

        let body_inner_w = (eff_w.as_f32() - 8.0).max(0.0);
        let list_w = if body_inner_w > 0.0 {
            px((body_inner_w * 0.425).round())
        } else {
            px(268.)
        };

        let mut list_box = div()
            .id(ElementId::from((self.id.clone(), "list")))
            .role(Role::ListBox)
            .aria_label("Integrations")
            .track_focus(&list_focus)
            .when(narrow, |d| {
                d.w_full()
                    .max_h(px(196.))
                    .border_b_1()
                    .border_color(look.line)
            })
            .when(!narrow, |d| {
                d.flex_none()
                    .w(list_w)
                    .h_full()
                    .border_r_1()
                    .border_color(look.line)
            })
            .pt(px(6.))
            .px(px(8.))
            .pb(px(10.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                if flat_ids.is_empty() {
                    return;
                }
                let pos = flat_ids
                    .iter()
                    .position(|id| id == &cur_active_id)
                    .unwrap_or(0);
                let next_pos = match ev.keystroke.key.as_str() {
                    "down" => Some((pos + 1) % flat_ids.len()),
                    "up" => Some((pos + flat_ids.len() - 1) % flat_ids.len()),
                    "home" => Some(0),
                    "end" => Some(flat_ids.len() - 1),
                    _ => None,
                };
                if let Some(np) = next_pos {
                    cx.stop_propagation();
                    let next_id = flat_ids[np].clone();
                    st_list_key.update(cx, |s, cx| {
                        s.selected_id = next_id;
                        cx.notify();
                    });
                }
            });

        if flat_visible.is_empty() {
            list_box = list_box.child(
                div()
                    .w_full()
                    .py(px(28.))
                    .px(px(8.))
                    .text_size(px(13.))
                    .text_color(look.muted)
                    .child(format!("No integrations match “{q_trim}”")),
            );
        } else {
            for (group_label, group_items) in [
                ("Connected", &connected_group),
                ("Available", &available_group),
            ] {
                if group_items.is_empty() {
                    continue;
                }
                list_box = list_box.child(
                    div()
                        .flex_none()
                        .pt(px(10.))
                        .px(px(8.))
                        .pb(px(6.))
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.faint)
                        .child(group_label),
                );
                let mut group_col = div().flex_none().w_full().flex().flex_col().gap(px(2.));
                for item in group_items {
                    let is_sel = active_item.is_some_and(|a| a.id == item.id);
                    let st_row = state.clone();
                    let iid = item.id.clone();
                    let hov_bg = look.hover;

                    group_col = group_col.child(
                        div()
                            .id(ElementId::from((
                                self.id.clone(),
                                format!("row-{}", item.id),
                            )))
                            .role(Role::ListBoxOption)
                            .aria_label(item.name.clone())
                            .aria_toggled(if is_sel {
                                gpui_kit::accesskit::Toggled::True
                            } else {
                                gpui_kit::accesskit::Toggled::False
                            })
                            .flex_none()
                            .w_full()
                            .h(px(42.))
                            .px(px(8.))
                            .rounded(look.item_radius)
                            .when(is_sel, |d| d.bg(hov_bg))
                            .when(!is_sel, |d| d.hover(move |s| s.bg(hov_bg.opacity(0.6))))
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                st_row.update(cx, |s, cx| {
                                    s.selected_id = iid.clone();
                                    cx.notify();
                                });
                            })
                            .child(brand_tile_el(item, 28., 8., 14., false, &look))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .line_height(px(17.))
                                            .text_color(look.ink)
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .child(item.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .line_height(px(17.))
                                            .text_color(look.muted)
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .child(item.category.clone()),
                                    ),
                            )
                            .test_support(),
                    );
                }
                list_box = list_box.child(group_col);
            }
        }

        // Right detail pane
        let detail_pane: AnyElement = if let Some(item) = active_item {
            let is_on = connected.contains(item.id.as_ref());

            let app_tile = div()
                .flex_none()
                .w(px(46.))
                .h(px(46.))
                .rounded(px(12.))
                .bg(hex(0x000000))
                .border_1()
                .border_color(look.app_tile_ring)
                .shadow(look.tile_shadow.clone())
                .flex()
                .items_center()
                .justify_center()
                .child(
                    img(ImageSource::Render(riff_app_image()))
                        .flex_none()
                        .w(px(20.))
                        .h(px(20.))
                        .object_fit(ObjectFit::Contain),
                );

            let brand_tile = brand_tile_el(item, 46., 12., 22., true, &look);
            let link_col = if is_on { look.accent } else { look.faint };

            let art = div()
                .relative()
                .h(if narrow { px(88.) } else { px(104.) })
                .mt(px(8.))
                .mx(px(8.))
                .rounded(look.art_radius)
                .bg(look.soft)
                .border_1()
                .border_color(look.line)
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(18.))
                .child(rings_canvas(
                    is_on,
                    phase_secs,
                    reduce_motion,
                    look.ring_line,
                    look.accent,
                ))
                .child(app_tile)
                .child(link_arrows_icon(is_on, link_col))
                .child(brand_tile);

            let st_sw = state.clone();
            let on_tog = self.on_toggle.clone();
            let sw_id = item.id.clone();
            let switch_el = div()
                .id(ElementId::from((
                    self.id.clone(),
                    format!("sw-{}", item.id),
                )))
                .role(Role::Switch)
                .aria_label(SharedString::from(format!("Connect {}", item.name)))
                .aria_toggled(if is_on {
                    gpui_kit::accesskit::Toggled::True
                } else {
                    gpui_kit::accesskit::Toggled::False
                })
                .relative()
                .flex_none()
                .w(px(38.))
                .h(px(22.))
                .rounded_full()
                .bg(if is_on { look.accent } else { look.switch_off })
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    let next_on = st_sw.update(cx, |s, cx| {
                        let key = sw_id.to_string();
                        let now = if s.connected.contains(&key) {
                            s.connected.remove(&key);
                            false
                        } else {
                            s.connected.insert(key);
                            true
                        };
                        cx.notify();
                        now
                    });
                    if let Some(cb) = &on_tog {
                        cb(&sw_id, next_on, window, cx);
                    }
                })
                .child(
                    div()
                        .absolute()
                        .top(px(3.))
                        .left(if is_on { px(19.) } else { px(3.) })
                        .w(px(16.))
                        .h(px(16.))
                        .rounded_full()
                        .bg(hex(0xffffff))
                        .shadow(look.thumb_shadow.clone()),
                )
                .test_support();

            let title_row = div()
                .w_full()
                .flex()
                .items_start()
                .justify_between()
                .gap(px(12.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .line_height(px(22.))
                                .text_color(look.ink)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(format!("{} + {}", self.app_name, item.name)),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .text_color(look.muted)
                                .child(item.domain.clone()),
                        ),
                )
                .child(switch_el);

            let mut features_col = div().mt(px(10.)).mb(px(16.)).flex().flex_col().gap(px(4.));
            for feat in item.features.iter().take(3) {
                features_col = features_col.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(check_icon(look.faint))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(12.5))
                                .line_height(px(18.))
                                .text_color(look.muted)
                                .child(feat.clone()),
                        ),
                );
            }

            let on_exp = self.on_explore.clone();
            let exp_id = item.id.clone();
            let hov_btn = look.hover;
            let explore_btn = div()
                .id(ElementId::from((
                    self.id.clone(),
                    format!("explore-{}", item.id),
                )))
                .role(Role::Button)
                .aria_label(SharedString::from(format!("Explore {}", item.name)))
                .mt_auto()
                .w_full()
                .h(px(34.))
                .rounded(look.btn_radius)
                .bg(look.card)
                .border_1()
                .border_color(look.line)
                .hover(move |s| s.bg(hov_btn))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.ink)
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    if let Some(cb) = &on_exp {
                        cb(&exp_id, window, cx);
                    }
                })
                .child("Explore integration")
                .child(chevron_icon(false, 15., look.muted))
                .test_support();

            let info = div()
                .flex_1()
                .min_w_0()
                .pt(px(12.))
                .px(px(16.))
                .pb(px(14.))
                .flex()
                .flex_col()
                .child(title_row)
                .child(
                    div()
                        .mt(px(8.))
                        .text_size(px(13.))
                        .line_height(px(19.))
                        .text_color(look.text)
                        .child(item.description.clone()),
                )
                .when(!compact && !item.features.is_empty(), |d| {
                    d.child(features_col)
                })
                .child(explore_btn);

            div()
                .flex_1()
                .min_w_0()
                .when(!narrow, |d| d.h_full())
                .flex()
                .flex_col()
                .child(art)
                .child(info)
                .into_any_element()
        } else {
            div()
                .flex_1()
                .min_w_0()
                .p(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.))
                .text_color(look.muted)
                .child("Pick an integration to see what it does")
                .into_any_element()
        };

        let body = div()
            .w_full()
            .when(!narrow, |d| d.h(px(350.)).flex())
            .when(narrow, |d| d.flex().flex_col())
            .child(list_box)
            .child(detail_pane);

        let card = div()
            .w_full()
            .rounded(look.card_radius)
            .bg(look.card)
            .shadow(look.card_shadow)
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(search_row)
            .child(body);

        let st_root = state.clone();
        let width_probe = canvas(
            move |b, window, cx| {
                let prev = st_root.read(cx).root_width.get();
                if (prev - b.size.width).abs() > px(0.5) {
                    st_root.update(cx, |s, _| s.root_width.set(b.size.width));
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        let search_shortcut = search_input.clone();
        div()
            .id(self.id)
            .relative()
            .w_full()
            .max_w(MAX_WIDTH)
            .when_some(self.width, |d, w| d.w(w))
            .p(px(4.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .flex()
            .flex_col()
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                let mods = ev.keystroke.modifiers;
                if (mods.platform || mods.control) && ev.keystroke.key == "/" {
                    cx.stop_propagation();
                    search_shortcut.update(cx, |inp, cx| inp.focus(window, cx));
                }
            })
            .child(width_probe)
            .child(header)
            .child(card)
    }
}
