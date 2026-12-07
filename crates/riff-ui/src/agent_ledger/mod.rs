//! riff-uiux `AgentLedger`: reverse-chronological audit trail of agent actions
//! across external systems, with dependency-aware undo/redo cascades, live
//! cascade preview chips (`Also undone` / `Can't undo`), and strikethrough
//! undone styling.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, BorderStyle, Bounds, Corners, CursorStyle, Edges, ElementId, FontWeight, Hsla,
    ImageSource, InteractiveElement as _, IntoElement, MouseButton, ObjectFit, ParentElement as _,
    PathBuilder, Pixels, RenderImage, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, TextRun,
    Window, canvas, div, font, img, point, px, quad, size,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Fill, Mask, Origin, Style, Transform};

use crate::civil::CivilDate;
use crate::paint::{format_grouped, tabular_figures};
use crate::theme::RiffTheme;
use style::{Look, NARROW_BP};

// Shared SVG path data matching `tools/reference/adapters/agent-ledger.jsx`.
const GITHUB_PATH: &str = "M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12";

const VERCEL_PATH: &str = "M12 1.608L24 22.392H0Z";

const STRIPE_BG_PATH: &str =
    "M6 0H18A6 6 0 0 1 24 6V18A6 6 0 0 1 18 24H6A6 6 0 0 1 0 18V6A6 6 0 0 1 6 0Z";
const STRIPE_S_PATH: &str = "M13.976 9.15c-2.172-.806-3.356-1.426-3.356-2.409 0-.831.683-1.305 1.901-1.305 2.227 0 4.515.858 6.09 1.631l.89-5.494C18.252.975 15.697 0 12.165 0 9.667 0 7.589.654 6.104 1.872 4.56 3.147 3.757 4.992 3.757 7.218c0 4.039 2.467 5.76 6.476 7.219 2.585.92 3.445 1.574 3.445 2.583 0 .98-.84 1.545-2.354 1.545-1.875 0-4.965-.921-6.99-2.109l-.9 5.555C5.175 22.99 8.385 24 11.714 24c2.641 0 4.843-.624 6.328-1.813 1.664-1.305 2.525-3.236 2.525-5.732 0-4.128-2.524-5.851-6.594-7.305h.003z";

const NOTION_PATH: &str = "M4.459 4.208c.746.606 1.026.56 2.428.466l13.215-.793c.28 0 .047-.28-.046-.326L17.86 1.968c-.42-.326-.981-.7-2.055-.607L3.01 2.295c-.466.046-.56.28-.374.466zm.793 3.08v13.904c0 .747.373 1.027 1.214.98l14.523-.84c.841-.046.935-.56.935-1.167V6.354c0-.606-.233-.933-.748-.887l-15.177.887c-.56.047-.747.327-.747.933zm14.337.745c.093.42 0 .84-.42.888l-.7.14v10.264c-.608.327-1.168.514-1.635.514-.748 0-.935-.234-1.495-.933l-4.577-7.186v6.952L12.21 19s0 .84-1.168.84l-3.222.186c-.093-.186 0-.653.327-.746l.84-.233V9.854L7.822 9.76c-.094-.42.14-1.026.793-1.073l3.456-.233 4.764 7.279v-6.44l-1.215-.139c-.093-.514.28-.887.747-.933zM1.936 1.035l13.31-.98c1.634-.14 2.055-.047 3.082.7l4.249 2.986c.7.513.934.653.934 1.213v16.378c0 1.026-.373 1.634-1.68 1.726l-15.458.934c-.98.047-1.448-.093-1.962-.747l-3.129-4.06c-.56-.747-.793-1.306-.793-1.96V2.667c0-.839.374-1.54 1.447-1.632z";

const HUBSPOT_PATH: &str = "M18.164 7.93V5.084a2.198 2.198 0 001.267-1.978v-.067A2.2 2.2 0 0017.238.845h-.067a2.2 2.2 0 00-2.193 2.193v.067a2.196 2.196 0 001.252 1.973l.013.006v2.852a6.22 6.22 0 00-2.969 1.31l.012-.01-7.828-6.095A2.497 2.497 0 104.3 4.656l-.012.006 7.697 5.991a6.176 6.176 0 00-1.038 3.446c0 1.343.425 2.588 1.147 3.607l-.013-.02-2.342 2.343a1.968 1.968 0 00-.58-.095h-.002a2.033 2.033 0 102.033 2.033 1.978 1.978 0 00-.1-.595l.005.014 2.317-2.317a6.247 6.247 0 104.782-11.134l-.036-.005zm-.964 9.378a3.206 3.206 0 113.215-3.207v.002a3.206 3.206 0 01-3.207 3.207z";

const SLACK_PATHS: [(&str, [f32; 3]); 8] = [
    (
        "M5.24 13.13H18.38A5.24 5.24 0 0 1 23.62 18.37A5.24 5.24 0 0 1 18.38 23.61H5.24A5.24 5.24 0 0 1 0 18.37A5.24 5.24 0 0 1 5.24 13.13Z",
        [0x36 as f32 / 255., 0xC5 as f32 / 255., 0xF0 as f32 / 255.],
    ),
    (
        "M18.37 0A5.24 5.24 0 0 1 23.61 5.24V10.48H18.37A5.24 5.24 0 0 1 13.13 5.24A5.24 5.24 0 0 1 18.37 0Z",
        [0x36 as f32 / 255., 0xC5 as f32 / 255., 0xF0 as f32 / 255.],
    ),
    (
        "M31.50 0A5.24 5.24 0 0 1 36.74 5.24V18.38A5.24 5.24 0 0 1 31.50 23.62A5.24 5.24 0 0 1 26.26 18.38V5.24A5.24 5.24 0 0 1 31.50 0Z",
        [0x2E as f32 / 255., 0xB6 as f32 / 255., 0x7D as f32 / 255.],
    ),
    (
        "M44.64 13.13A5.24 5.24 0 0 1 49.88 18.37A5.24 5.24 0 0 1 44.64 23.61H39.40V18.37A5.24 5.24 0 0 1 44.64 13.13Z",
        [0x2E as f32 / 255., 0xB6 as f32 / 255., 0x7D as f32 / 255.],
    ),
    (
        "M31.50 26.26H44.64A5.24 5.24 0 0 1 49.88 31.50A5.24 5.24 0 0 1 44.64 36.74H31.50A5.24 5.24 0 0 1 26.26 31.50A5.24 5.24 0 0 1 31.50 26.26Z",
        [0xEC as f32 / 255., 0xB2 as f32 / 255., 0x2E as f32 / 255.],
    ),
    (
        "M26.26 39.40H31.50A5.24 5.24 0 0 1 36.74 44.64A5.24 5.24 0 0 1 31.50 49.88A5.24 5.24 0 0 1 26.26 44.64V39.40Z",
        [0xEC as f32 / 255., 0xB2 as f32 / 255., 0x2E as f32 / 255.],
    ),
    (
        "M18.37 26.26A5.24 5.24 0 0 1 23.61 31.50V44.64A5.24 5.24 0 0 1 18.37 49.88A5.24 5.24 0 0 1 13.13 44.64V31.50A5.24 5.24 0 0 1 18.37 26.26Z",
        [0xE0 as f32 / 255., 0x1E as f32 / 255., 0x5A as f32 / 255.],
    ),
    (
        "M5.24 26.26H10.48V31.50A5.24 5.24 0 0 1 5.24 36.74A5.24 5.24 0 0 1 0 31.50A5.24 5.24 0 0 1 5.24 26.26Z",
        [0xE0 as f32 / 255., 0x1E as f32 / 255., 0x5A as f32 / 255.],
    ),
];

/// Built-in system icon displayed in a [`LedgerEntry`]'s 32×32 icon tile.
#[derive(Clone)]
pub enum LedgerIcon {
    GitHub,
    Vercel,
    Stripe,
    Notion,
    HubSpot,
    Slack,
    Image(Arc<RenderImage>),
}

impl std::fmt::Debug for LedgerIcon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::GitHub => write!(f, "LedgerIcon::GitHub"),
            Self::Vercel => write!(f, "LedgerIcon::Vercel"),
            Self::Stripe => write!(f, "LedgerIcon::Stripe"),
            Self::Notion => write!(f, "LedgerIcon::Notion"),
            Self::HubSpot => write!(f, "LedgerIcon::HubSpot"),
            Self::Slack => write!(f, "LedgerIcon::Slack"),
            Self::Image(_) => write!(f, "LedgerIcon::Image(..)"),
        }
    }
}

impl PartialEq for LedgerIcon {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::GitHub, Self::GitHub)
            | (Self::Vercel, Self::Vercel)
            | (Self::Stripe, Self::Stripe)
            | (Self::Notion, Self::Notion)
            | (Self::HubSpot, Self::HubSpot)
            | (Self::Slack, Self::Slack) => true,
            (Self::Image(a), Self::Image(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Eq for LedgerIcon {}

/// One recorded agent action in [`AgentLedger`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LedgerEntry {
    pub id: SharedString,
    pub action: SharedString,
    pub target: Option<SharedString>,
    pub system: SharedString,
    pub icon: Option<LedgerIcon>,
    /// Epoch milliseconds.
    pub at: i64,
    pub change: Option<[SharedString; 2]>,
    pub detail: Option<SharedString>,
    pub reversible: bool,
    pub depends_on: Vec<SharedString>,
}

impl LedgerEntry {
    pub fn new(
        id: impl Into<SharedString>,
        action: impl Into<SharedString>,
        system: impl Into<SharedString>,
        at: i64,
    ) -> Self {
        Self {
            id: id.into(),
            action: action.into(),
            target: None,
            system: system.into(),
            icon: None,
            at,
            change: None,
            detail: None,
            reversible: true,
            depends_on: Vec::new(),
        }
    }

    pub fn target(mut self, target: impl Into<SharedString>) -> Self {
        self.target = Some(target.into());
        self
    }

    pub fn icon(mut self, icon: LedgerIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn change(
        mut self,
        before: impl Into<SharedString>,
        after: impl Into<SharedString>,
    ) -> Self {
        self.change = Some([before.into(), after.into()]);
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn reversible(mut self, reversible: bool) -> Self {
        self.reversible = reversible;
        self
    }

    pub fn depends_on(mut self, ids: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.depends_on = ids.into_iter().map(Into::into).collect();
        self
    }
}

pub type LedgerIdsHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App) + 'static>;

/// Deterministic state overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct AgentLedgerPin {
    pub hovered_row: Option<SharedString>,
    pub hovered_undo: Option<SharedString>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChainFlag {
    Also,
    Kept,
}

/* ---------- Formatting & Dependency Graph ---------- */

pub(crate) fn system_initial(system: &str) -> String {
    system
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "·".to_owned())
}

/// Formats an entry timestamp relative to `now` (both epoch milliseconds),
/// matching `agent-ledger.tsx`.
pub fn format_at(at: i64, now: i64) -> String {
    let diff = now - at;
    if diff > -60_000 && diff < 2_592_000_000 {
        let s = ((diff as f64 / 1000.0).round() as i64).max(0);
        if s < 10 {
            return "just now".to_owned();
        }
        if s < 60 {
            return format!("{s}s ago");
        }
        if s < 3600 {
            return format!("{}m ago", s / 60);
        }
        if s < 86_400 {
            return format!("{}h ago", s / 3600);
        }
        return format!("{}d ago", s / 86_400);
    }
    let d_at = CivilDate::from_days_since_epoch(at.div_euclid(86_400_000));
    let d_now = CivilDate::from_days_since_epoch(now.div_euclid(86_400_000));
    if d_at.year == d_now.year {
        d_at.format_short_no_year()
    } else {
        d_at.format_short_year()
    }
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub(crate) fn build_dependents_map(
    entries: &[LedgerEntry],
) -> HashMap<SharedString, Vec<SharedString>> {
    let mut map: HashMap<SharedString, Vec<SharedString>> = HashMap::new();
    for entry in entries {
        for dep in &entry.depends_on {
            map.entry(dep.clone()).or_default().push(entry.id.clone());
        }
    }
    map
}

pub(crate) fn collect_dependents(
    start: &SharedString,
    forward_map: &HashMap<SharedString, Vec<SharedString>>,
) -> Vec<SharedString> {
    let mut visited: HashSet<SharedString> = HashSet::new();
    let mut queue: VecDeque<SharedString> = VecDeque::new();
    let mut out: Vec<SharedString> = Vec::new();
    visited.insert(start.clone());
    queue.push_back(start.clone());

    while let Some(cur) = queue.pop_front() {
        if let Some(children) = forward_map.get(&cur) {
            for child in children {
                if visited.insert(child.clone()) {
                    out.push(child.clone());
                    queue.push_back(child.clone());
                }
            }
        }
    }
    out
}

pub(crate) fn chain_flags_for(
    preview_id: &SharedString,
    entries: &[LedgerEntry],
    forward_map: &HashMap<SharedString, Vec<SharedString>>,
    undone: &HashSet<SharedString>,
) -> HashMap<SharedString, ChainFlag> {
    let mut flags = HashMap::new();
    if undone.contains(preview_id) {
        return flags;
    }
    let by_id: HashMap<&SharedString, &LedgerEntry> = entries.iter().map(|e| (&e.id, e)).collect();
    for dep_id in collect_dependents(preview_id, forward_map) {
        if !undone.contains(&dep_id)
            && let Some(entry) = by_id.get(&dep_id)
        {
            let flag = if entry.reversible {
                ChainFlag::Also
            } else {
                ChainFlag::Kept
            };
            flags.insert(dep_id, flag);
        }
    }
    flags
}

pub(crate) fn undo_ids_for(
    target_id: &SharedString,
    entries: &[LedgerEntry],
    forward_map: &HashMap<SharedString, Vec<SharedString>>,
    undone: &HashSet<SharedString>,
) -> Vec<SharedString> {
    let by_id: HashMap<&SharedString, &LedgerEntry> = entries.iter().map(|e| (&e.id, e)).collect();
    let mut ids = Vec::new();
    if let Some(root) = by_id.get(target_id)
        && root.reversible
        && !undone.contains(target_id)
    {
        ids.push(target_id.clone());
    } else {
        return ids;
    }
    for dep_id in collect_dependents(target_id, forward_map) {
        if !undone.contains(&dep_id)
            && let Some(entry) = by_id.get(&dep_id)
            && entry.reversible
        {
            ids.push(dep_id);
        }
    }
    ids
}

pub(crate) fn redo_ids_for(
    target_id: &SharedString,
    forward_map: &HashMap<SharedString, Vec<SharedString>>,
    undone: &HashSet<SharedString>,
) -> Vec<SharedString> {
    let mut ids = Vec::new();
    if !undone.contains(target_id) {
        return ids;
    }
    ids.push(target_id.clone());
    for dep_id in collect_dependents(target_id, forward_map) {
        if undone.contains(&dep_id) {
            ids.push(dep_id);
        }
    }
    ids
}

/* ---------- Rasterized system brand icons via swash::zeno ---------- */

fn to_luma(rgb: [f32; 3]) -> [f32; 3] {
    let y = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
    [y, y, y]
}

fn maybe_gray(rgb: [f32; 3], grayscale: bool) -> [f32; 3] {
    if grayscale { to_luma(rgb) } else { rgb }
}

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

fn pm_to_image(pm: &[[f32; 4]], size_px: u32) -> Arc<RenderImage> {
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
    let img = RgbaImage::from_raw(size_px, size_px, bgra).expect("valid raster icon buffer");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

fn raster_single(d: &str, view: f32, rgb: [f32; 3]) -> Arc<RenderImage> {
    let size_px = 64u32;
    let scale = size_px as f32 / view;
    let mut mask = vec![0u8; (size_px * size_px) as usize];
    let cmds = crate::paint::parse_svg_path(d);
    Mask::new(cmds.as_slice())
        .size(size_px, size_px)
        .origin(Origin::TopLeft)
        .transform(Some(Transform::scale(scale, scale)))
        .style(Style::Fill(Fill::NonZero))
        .render_into(&mut mask, None);
    let mut pm = vec![[0.0f32; 4]; (size_px * size_px) as usize];
    for (i, &cov) in mask.iter().enumerate() {
        if cov > 0 {
            over_pm(&mut pm[i], rgb, cov as f32 / 255.0);
        }
    }
    pm_to_image(&pm, size_px)
}

fn raster_stripe(grayscale: bool) -> Arc<RenderImage> {
    let size_px = 64u32;
    let scale = size_px as f32 / 24.0;
    let mut pm = vec![[0.0f32; 4]; (size_px * size_px) as usize];
    let mut mask = vec![0u8; (size_px * size_px) as usize];

    let bg_cmds = crate::paint::parse_svg_path(STRIPE_BG_PATH);
    Mask::new(bg_cmds.as_slice())
        .size(size_px, size_px)
        .origin(Origin::TopLeft)
        .transform(Some(Transform::scale(scale, scale)))
        .style(Style::Fill(Fill::NonZero))
        .render_into(&mut mask, None);
    let bg_rgb = maybe_gray([0x63 as f32 / 255., 0x5B as f32 / 255., 1.0], grayscale);
    for (i, &cov) in mask.iter().enumerate() {
        if cov > 0 {
            over_pm(&mut pm[i], bg_rgb, cov as f32 / 255.0);
        }
    }

    mask.fill(0);
    let inner_xform = Transform::scale(scale * 0.56, scale * 0.56)
        .then(&Transform::translation(5.28 * scale, 5.28 * scale));
    let s_cmds = crate::paint::parse_svg_path(STRIPE_S_PATH);
    Mask::new(s_cmds.as_slice())
        .size(size_px, size_px)
        .origin(Origin::TopLeft)
        .transform(Some(inner_xform))
        .style(Style::Fill(Fill::NonZero))
        .render_into(&mut mask, None);
    for (i, &cov) in mask.iter().enumerate() {
        if cov > 0 {
            over_pm(&mut pm[i], [1.0, 1.0, 1.0], cov as f32 / 255.0);
        }
    }
    pm_to_image(&pm, size_px)
}

fn raster_slack(grayscale: bool) -> Arc<RenderImage> {
    let size_px = 64u32;
    let s = size_px as f32;
    let scale = (s / 49.883).min(s / 49.877);
    let dx = (s - 49.883 * scale) * 0.5;
    let dy = (s - 49.877 * scale) * 0.5;
    let xform = Transform::scale(scale, scale).then(&Transform::translation(dx, dy));
    let mut pm = vec![[0.0f32; 4]; (size_px * size_px) as usize];
    let mut mask = vec![0u8; (size_px * size_px) as usize];
    for &(d, rgb) in &SLACK_PATHS {
        mask.fill(0);
        let cmds = crate::paint::parse_svg_path(d);
        Mask::new(cmds.as_slice())
            .size(size_px, size_px)
            .origin(Origin::TopLeft)
            .transform(Some(xform))
            .style(Style::Fill(Fill::NonZero))
            .render_into(&mut mask, None);
        let c = maybe_gray(rgb, grayscale);
        for (i, &cov) in mask.iter().enumerate() {
            if cov > 0 {
                over_pm(&mut pm[i], c, cov as f32 / 255.0);
            }
        }
    }
    pm_to_image(&pm, size_px)
}

pub(crate) fn system_icon_image(
    icon: &LedgerIcon,
    dark: bool,
    grayscale: bool,
) -> Arc<RenderImage> {
    let ink_rgb = if dark {
        [0.92, 0.92, 0.93]
    } else {
        [0.09, 0.09, 0.09]
    };
    match icon {
        LedgerIcon::GitHub => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            slot.get_or_init(|| raster_single(GITHUB_PATH, 24.0, ink_rgb))
                .clone()
        }
        LedgerIcon::Vercel => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            slot.get_or_init(|| raster_single(VERCEL_PATH, 24.0, ink_rgb))
                .clone()
        }
        LedgerIcon::Notion => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            slot.get_or_init(|| raster_single(NOTION_PATH, 24.0, ink_rgb))
                .clone()
        }
        LedgerIcon::Stripe => {
            static COLOR: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static GRAY: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if grayscale { &GRAY } else { &COLOR };
            slot.get_or_init(|| raster_stripe(grayscale)).clone()
        }
        LedgerIcon::HubSpot => {
            static COLOR: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static GRAY: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if grayscale { &GRAY } else { &COLOR };
            let rgb = maybe_gray([1.0, 0x7A as f32 / 255., 0x59 as f32 / 255.], grayscale);
            slot.get_or_init(|| raster_single(HUBSPOT_PATH, 24.0, rgb))
                .clone()
        }
        LedgerIcon::Slack => {
            static COLOR: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static GRAY: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if grayscale { &GRAY } else { &COLOR };
            slot.get_or_init(|| raster_slack(grayscale)).clone()
        }
        LedgerIcon::Image(im) => im.clone(),
    }
}

/* ---------- Vector glyphs ---------- */

fn header_mark(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let sx = b.size.width / 16.0;
                    let sy = b.size.height / 16.0;
                    let pt = |x: f32, y: f32| point(b.origin.x + sx * x, b.origin.y + sy * y);
                    let sw = sx * 1.3;
                    // Document outer rounded rect(2, 1.8, 12, 12.4, rx=2.6)
                    window.paint_quad(quad(
                        Bounds::new(pt(2.0, 1.8), size(sx * 12.0, sy * 12.4)),
                        Corners::all(sx * 2.6),
                        Hsla::transparent_black(),
                        Edges::all(sw),
                        color,
                        BorderStyle::Solid,
                    ));
                    // 3 lines: M5 5.4h6 M5 8h6 M5 10.6h3.6
                    let mut pb = PathBuilder::stroke(sw);
                    pb.move_to(pt(5.0, 5.4));
                    pb.line_to(pt(11.0, 5.4));
                    pb.move_to(pt(5.0, 8.0));
                    pb.line_to(pt(11.0, 8.0));
                    pb.move_to(pt(5.0, 10.6));
                    pb.line_to(pt(8.6, 10.6));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn lock_icon_12(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let sx = b.size.width / 12.0;
                    let sy = b.size.height / 12.0;
                    let pt = |x: f32, y: f32| point(b.origin.x + sx * x, b.origin.y + sy * y);
                    // Lock body
                    window.paint_quad(quad(
                        Bounds::new(pt(2.4, 5.4), size(sx * 7.2, sy * 5.2)),
                        Corners::all(sx * 1.4),
                        Hsla::transparent_black(),
                        Edges::all(sx * 1.2),
                        color,
                        BorderStyle::Solid,
                    ));
                    // Shackle arch
                    let mut pb = PathBuilder::stroke(sx * 1.2);
                    pb.move_to(pt(4.0, 5.4));
                    pb.line_to(pt(4.0, 3.8));
                    pb.cubic_bezier_to(pt(8.0, 3.8), pt(4.0, 1.5), pt(8.0, 1.5));
                    pb.line_to(pt(8.0, 5.4));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn undo_redo_icon_13(redo: bool, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(13.))
        .h(px(13.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let map = |x: f32, y: f32| {
                        let mx = if redo { 14.0 - x } else { x };
                        point(
                            b.origin.x + b.size.width * (mx / 14.0),
                            b.origin.y + b.size.height * (y / 14.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.35));
                    // Arrowhead
                    pb.move_to(map(5.2, 2.5));
                    pb.line_to(map(2.5, 5.2));
                    pb.line_to(map(5.2, 7.9));
                    // Curved shaft
                    pb.move_to(map(2.7, 5.2));
                    pb.line_to(map(8.4, 5.2));
                    pb.cubic_bezier_to(map(8.4, 11.2), map(12.2, 5.2), map(12.2, 11.2));
                    pb.line_to(map(5.6, 11.2));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/* ---------- Component state & RenderOnce ---------- */

struct LedgerState {
    undone: HashSet<SharedString>,
    hovered_row: Option<SharedString>,
    hovered_undo: Option<SharedString>,
    measured_width: Cell<Pixels>,
}

/// Reverse-chronological agent action ledger with dependency-aware undo/redo
/// cascade preview and execution.
#[derive(IntoElement)]
pub struct AgentLedger {
    id: ElementId,
    entries: Vec<LedgerEntry>,
    agent: Option<SharedString>,
    now: Option<i64>,
    undone: Option<Vec<SharedString>>,
    default_undone: Vec<SharedString>,
    on_undo: Option<LedgerIdsHandler>,
    on_redo: Option<LedgerIdsHandler>,
    point_at: Option<SharedString>,
    title: SharedString,
    width: Option<Pixels>,
    pin: Option<AgentLedgerPin>,
}

impl AgentLedger {
    pub fn new(id: impl Into<ElementId>, entries: impl IntoIterator<Item = LedgerEntry>) -> Self {
        Self {
            id: id.into(),
            entries: entries.into_iter().collect(),
            agent: None,
            now: None,
            undone: None,
            default_undone: Vec::new(),
            on_undo: None,
            on_redo: None,
            point_at: None,
            title: "Ledger".into(),
            width: None,
            pin: None,
        }
    }

    pub fn agent(mut self, agent: impl Into<SharedString>) -> Self {
        self.agent = Some(agent.into());
        self
    }

    pub fn now(mut self, epoch_ms: i64) -> Self {
        self.now = Some(epoch_ms);
        self
    }

    pub fn undone(mut self, ids: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.undone = Some(ids.into_iter().map(Into::into).collect());
        self
    }

    pub fn default_undone(
        mut self,
        ids: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.default_undone = ids.into_iter().map(Into::into).collect();
        self
    }

    pub fn on_undo(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_undo = Some(Rc::new(handler));
        self
    }

    pub fn on_redo(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_redo = Some(Rc::new(handler));
        self
    }

    pub fn point_at(mut self, entry_id: Option<impl Into<SharedString>>) -> Self {
        self.point_at = entry_id.map(Into::into);
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: AgentLedgerPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for AgentLedger {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone();
        let init_w = self.width.unwrap_or(px(640.));
        let init_undone: HashSet<SharedString> = self.default_undone.iter().cloned().collect();

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                LedgerState {
                    undone: init_undone,
                    hovered_row: None,
                    hovered_undo: None,
                    measured_width: Cell::new(init_w),
                }
            });

        let (inner_undone, hov_row_st, hov_undo_st, measured_w) = {
            let s = state.read(cx);
            (
                s.undone.clone(),
                s.hovered_row.clone(),
                s.hovered_undo.clone(),
                s.measured_width.get(),
            )
        };

        let controlled_undone = self.undone.is_some();
        let undone_set: HashSet<SharedString> = match &self.undone {
            Some(list) => list.iter().cloned().collect(),
            None => inner_undone,
        };
        let hovered_row = pin
            .as_ref()
            .and_then(|p| p.hovered_row.clone())
            .or(hov_row_st);
        let hovered_undo = pin
            .as_ref()
            .and_then(|p| p.hovered_undo.clone())
            .or(hov_undo_st);

        let width_now = self.width.unwrap_or(measured_w);
        let narrow = width_now <= NARROW_BP;
        let now_ms = self.now.unwrap_or_else(now_millis);

        // Sort newest first
        let mut sorted = self.entries;
        sorted.sort_by_key(|a| std::cmp::Reverse(a.at));
        let forward_map = build_dependents_map(&sorted);

        let preview_id: Option<SharedString> = hovered_undo
            .or_else(|| self.point_at.clone())
            .filter(|id| !undone_set.contains(id));

        let chain_flags: HashMap<SharedString, ChainFlag> = preview_id
            .as_ref()
            .map(|pid| chain_flags_for(pid, &sorted, &forward_map, &undone_set))
            .unwrap_or_default();

        let total_count = sorted.len();
        let undone_count = sorted.iter().filter(|e| undone_set.contains(&e.id)).count();

        // Header `.ui-ldg__bar`
        let sum_el = div()
            .when(!narrow, |d| d.ml_auto().gap(px(14.)))
            .when(narrow, |d| d.w_full().justify_between())
            .flex()
            .items_center()
            .text_size(px(13.))
            .line_height(px(18.))
            .font_features(tabular_figures())
            .text_color(look.muted)
            .child(
                div()
                    .flex()
                    .items_center()
                    .whitespace_nowrap()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.ink)
                            .child(format_grouped(total_count as u64)),
                    )
                    .child(if total_count == 1 {
                        " change"
                    } else {
                        " changes"
                    }),
            )
            .when(undone_count > 0, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .whitespace_nowrap()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(look.ink)
                                .child(format_grouped(undone_count as u64)),
                        )
                        .child(" undone"),
                )
            });

        let bar = div()
            .w_full()
            .pt(px(8.))
            .px(px(12.))
            .pb(px(12.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(8.))
            .gap_y(px(4.))
            .child(header_mark(look.accent))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.strong)
                    .whitespace_nowrap()
                    .child(self.title.clone()),
            )
            .when_some(self.agent.clone(), |d, agent| {
                d.child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(13.))
                        .text_color(look.muted)
                        .child(agent),
                )
            })
            .child(sum_el);

        // Panel `.ui-ldg__panel`
        let sorted_rc = Rc::new(sorted);
        let forward_rc = Rc::new(forward_map);
        let undone_rc = Rc::new(undone_set);

        let mut panel = div()
            .id(ElementId::from((self.id.clone(), "panel")))
            .role(Role::List)
            .aria_label(self.title.clone())
            .w_full()
            .p(px(6.))
            .rounded(look.panel_radius)
            .bg(look.panel)
            .shadow(look.panel_shadow.clone())
            .flex()
            .flex_col()
            .test_support();

        let row_flags: Vec<(bool, Option<ChainFlag>)> = sorted_rc
            .iter()
            .map(|e| {
                let is_prev = preview_id.as_ref() == Some(&e.id);
                let ch = chain_flags.get(&e.id).copied();
                (is_prev, ch)
            })
            .collect();

        for (idx, entry) in sorted_rc.iter().enumerate() {
            let is_undone = undone_rc.contains(&entry.id);
            let (is_preview, chain) = row_flags[idx];
            let is_hovered = hovered_row.as_ref() == Some(&entry.id);
            let prev_highlighted =
                idx > 0 && (row_flags[idx - 1].0 || row_flags[idx - 1].1.is_some());
            let cur_highlighted = is_preview || chain.is_some();
            let show_divider = idx > 0 && !cur_highlighted && !prev_highlighted;

            let row_bg = if is_preview {
                look.undo_bg
            } else if chain == Some(ChainFlag::Also) {
                look.also_bg
            } else if chain == Some(ChainFlag::Kept) {
                look.kept_bg
            } else if is_hovered {
                look.row_hover
            } else {
                Hsla::transparent_black()
            };

            // Icon tile `.ui-ldg__icon`
            let icon_inner: AnyElement = if let Some(ref ic) = entry.icon {
                let im = system_icon_image(ic, look.dark, is_undone);
                img(ImageSource::Render(im))
                    .flex_none()
                    .w(px(16.))
                    .h(px(16.))
                    .object_fit(ObjectFit::Contain)
                    .into_any_element()
            } else {
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if is_undone { look.muted } else { look.ink })
                    .child(system_initial(entry.system.as_ref()))
                    .into_any_element()
            };

            let icon_tile = div()
                .flex_none()
                .w(px(32.))
                .h(px(32.))
                .rounded(px(9.))
                .bg(look.card)
                .shadow(look.icon_shadow.clone())
                .when(is_undone, |d| d.opacity(0.5))
                .flex()
                .items_center()
                .justify_center()
                .child(icon_inner);

            // Measure headline text width for exact strikethrough when undone
            let strike_w: Pixels = if is_undone {
                let mut f_semi = font(theme.font_family.clone());
                f_semi.weight = FontWeight::SEMIBOLD;
                let r_act = TextRun {
                    len: entry.action.len(),
                    font: f_semi,
                    color: look.muted,
                    ..Default::default()
                };
                let w_act = window
                    .text_system()
                    .shape_line(entry.action.clone(), px(14.), &[r_act], None)
                    .width;
                if let Some(ref target) = entry.target {
                    let f_norm = font(theme.font_family.clone());
                    let r_tgt = TextRun {
                        len: target.len(),
                        font: f_norm,
                        color: look.muted,
                        ..Default::default()
                    };
                    let w_tgt = window
                        .text_system()
                        .shape_line(target.clone(), px(14.), &[r_tgt], None)
                        .width;
                    w_act + px(6.) + w_tgt
                } else {
                    w_act
                }
            } else {
                px(0.)
            };

            let strike_col = look.strike;
            let what_line = div()
                .relative()
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if is_undone { look.muted } else { look.ink })
                        .whitespace_nowrap()
                        .child(entry.action.clone()),
                )
                .when_some(entry.target.clone(), |d, target| {
                    d.child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(if is_undone { look.muted } else { look.text })
                            .child(target),
                    )
                })
                .when(is_undone, |d| {
                    d.child(
                        div().absolute().inset_0().child(
                            canvas(
                                |_, _, _| {},
                                move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                                    let sw = strike_w.min(bounds.size.width);
                                    let y = bounds.top() + bounds.size.height * 0.54;
                                    window.paint_quad(quad(
                                        Bounds::new(point(bounds.left(), y), size(sw, px(1.5))),
                                        Corners::default(),
                                        strike_col,
                                        Edges::all(px(0.)),
                                        Hsla::transparent_black(),
                                        BorderStyle::Solid,
                                    ));
                                },
                            )
                            .size_full(),
                        ),
                    )
                });

            let change_line: AnyElement = if let Some([before, after]) = &entry.change {
                let faint = look.faint;
                div()
                    .w_full()
                    .min_w_0()
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .line_height(px(19.))
                    .text_color(look.muted)
                    .child(
                        div()
                            .relative()
                            .text_color(look.faint)
                            .whitespace_nowrap()
                            .child(before.clone())
                            .child(
                                div().absolute().inset_0().child(
                                    canvas(
                                        |_, _, _| {},
                                        move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                                            let y = b.top() + b.size.height * 0.54;
                                            window.paint_quad(quad(
                                                Bounds::new(
                                                    point(b.left(), y),
                                                    size(b.size.width, px(1.)),
                                                ),
                                                Corners::default(),
                                                faint,
                                                Edges::all(px(0.)),
                                                Hsla::transparent_black(),
                                                BorderStyle::Solid,
                                            ));
                                        },
                                    )
                                    .size_full(),
                                ),
                            ),
                    )
                    .child(div().text_color(look.faint).whitespace_nowrap().child("→"))
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(if is_undone { look.muted } else { look.text })
                            .child(after.clone()),
                    )
                    .into_any_element()
            } else {
                div()
                    .w_full()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(13.))
                    .line_height(px(19.))
                    .text_color(look.muted)
                    .child(entry.detail.clone().unwrap_or_default())
                    .into_any_element()
            };

            let main_col = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(what_line)
                .child(change_line);

            // End column `.ui-ldg__end`
            let can_act = is_undone || entry.reversible;
            let end_inner: AnyElement = if chain == Some(ChainFlag::Also) {
                div()
                    .h(px(24.))
                    .px(px(10.))
                    .rounded_full()
                    .bg(look.also_chip)
                    .flex()
                    .items_center()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.also_fg)
                    .whitespace_nowrap()
                    .child("Also undone")
                    .into_any_element()
            } else if chain == Some(ChainFlag::Kept) {
                div()
                    .h(px(24.))
                    .px(px(10.))
                    .rounded_full()
                    .bg(look.kept_chip)
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.kept_fg)
                    .whitespace_nowrap()
                    .child(lock_icon_12(look.kept_fg))
                    .child("Can't undo")
                    .into_any_element()
            } else if can_act && (is_hovered || is_preview) {
                let st_act_hov = state.clone();
                let st_act_click = state.clone();
                let eid_hov = entry.id.clone();
                let eid_click = entry.id.clone();
                let entries_click = sorted_rc.clone();
                let fwd_click = forward_rc.clone();
                let undone_click = undone_rc.clone();
                let on_undo = self.on_undo.clone();
                let on_redo = self.on_redo.clone();
                let act_color = if is_preview { look.also_fg } else { look.ink };

                div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("act-{}", entry.id),
                    )))
                    .role(Role::Button)
                    .aria_label(if is_undone {
                        SharedString::from(format!("Redo {}", entry.action))
                    } else {
                        SharedString::from(format!("Undo {}", entry.action))
                    })
                    .when(!narrow, |d| d.h(px(28.)).pl(px(9.)).pr(px(11.)).gap(px(6.)))
                    .when(narrow, |d| d.w(px(28.)).h(px(28.)).justify_center())
                    .rounded_full()
                    .bg(look.card)
                    .shadow(look.act_shadow.clone())
                    .flex()
                    .items_center()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(act_color)
                    .whitespace_nowrap()
                    .cursor(CursorStyle::PointingHand)
                    .when(!is_undone, |d| {
                        d.on_hover(move |h, _, cx| {
                            st_act_hov.update(cx, |s, cx| {
                                let next = if *h {
                                    Some(eid_hov.clone())
                                } else if s.hovered_undo.as_ref() == Some(&eid_hov) {
                                    None
                                } else {
                                    s.hovered_undo.clone()
                                };
                                if s.hovered_undo != next {
                                    s.hovered_undo = next;
                                    cx.notify();
                                }
                            });
                        })
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        if is_undone {
                            let ids = redo_ids_for(&eid_click, &fwd_click, &undone_click);
                            if !ids.is_empty() {
                                if !controlled_undone {
                                    let ids_u = ids.clone();
                                    st_act_click.update(cx, |s, cx| {
                                        for id in &ids_u {
                                            s.undone.remove(id);
                                        }
                                        s.hovered_undo = None;
                                        cx.notify();
                                    });
                                }
                                if let Some(cb) = &on_redo {
                                    cb(&ids, window, cx);
                                }
                            }
                        } else {
                            let ids =
                                undo_ids_for(&eid_click, &entries_click, &fwd_click, &undone_click);
                            if !ids.is_empty() {
                                if !controlled_undone {
                                    let ids_u = ids.clone();
                                    st_act_click.update(cx, |s, cx| {
                                        for id in ids_u {
                                            s.undone.insert(id);
                                        }
                                        s.hovered_undo = None;
                                        cx.notify();
                                    });
                                }
                                if let Some(cb) = &on_undo {
                                    cb(&ids, window, cx);
                                }
                            }
                        }
                    })
                    .child(undo_redo_icon_13(is_undone, act_color))
                    .when(!narrow, |d| {
                        d.child(if is_undone { "Redo" } else { "Undo" })
                    })
                    .test_support()
                    .into_any_element()
            } else if is_undone {
                div()
                    .text_size(px(13.))
                    .text_color(look.faint)
                    .whitespace_nowrap()
                    .child("Undone")
                    .into_any_element()
            } else {
                let rel = format_at(entry.at, now_ms);
                let label = if narrow {
                    rel
                } else {
                    format!("{rel} · {}", entry.system)
                };
                div()
                    .text_size(px(13.))
                    .font_features(tabular_figures())
                    .text_color(look.muted)
                    .whitespace_nowrap()
                    .child(label)
                    .into_any_element()
            };

            let end_col = div()
                .flex_none()
                .min_w(if narrow { px(76.) } else { px(120.) })
                .h(px(28.))
                .flex()
                .items_center()
                .justify_end()
                .child(end_inner);

            let st_row_hov = state.clone();
            let eid_row = entry.id.clone();

            let row = div()
                .id(ElementId::from((
                    self.id.clone(),
                    format!("row-{}", entry.id),
                )))
                .role(Role::ListItem)
                .aria_label(entry.action.clone())
                .relative()
                .w_full()
                .h(px(62.))
                .when(!narrow, |d| {
                    d.pt(px(10.))
                        .pr(px(12.))
                        .pb(px(10.))
                        .pl(px(10.))
                        .gap(px(12.))
                })
                .when(narrow, |d| d.py(px(10.)).px(px(8.)).gap(px(10.)))
                .rounded(look.row_radius)
                .bg(row_bg)
                .flex()
                .items_center()
                .on_hover(move |h, _, cx| {
                    st_row_hov.update(cx, |s, cx| {
                        let next = if *h {
                            Some(eid_row.clone())
                        } else if s.hovered_row.as_ref() == Some(&eid_row) {
                            None
                        } else {
                            s.hovered_row.clone()
                        };
                        let clear_undo = !*h && s.hovered_undo.as_ref() == Some(&eid_row);
                        if s.hovered_row != next || clear_undo {
                            s.hovered_row = next;
                            if clear_undo {
                                s.hovered_undo = None;
                            }
                            cx.notify();
                        }
                    });
                })
                .when(show_divider, |d| {
                    d.child(
                        div()
                            .absolute()
                            .top_0()
                            .left(if narrow { px(50.) } else { px(54.) })
                            .right(if narrow { px(8.) } else { px(12.) })
                            .h(px(1.))
                            .bg(look.line),
                    )
                })
                .child(icon_tile)
                .child(main_col)
                .child(end_col)
                .test_support();

            panel = panel.child(row);
        }

        let st_measure = state;
        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .relative()
            .w_full()
            .when_some(self.width, |d, w| d.w(w))
            .p(px(4.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(look.text)
            .child(
                div().absolute().inset_0().child(
                    canvas(
                        move |b: Bounds<Pixels>, _, cx| {
                            if b.size.width > px(0.) {
                                let s = st_measure.read(cx);
                                if (s.measured_width.get() - b.size.width).abs() > px(1.) {
                                    s.measured_width.set(b.size.width);
                                }
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .size_full(),
                ),
            )
            .child(bar)
            .child(panel)
            .test_support()
    }
}
