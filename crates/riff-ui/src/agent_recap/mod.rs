//! riff-uiux `AgentRecap`: overnight agent activity summary — a Gaussian-peak
//! timeline chart with area fade, hourly gridlines, and hover-linked event dots
//! above a 3-column board (`Needs you`, `Failed`, `Done`) with inline actions.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, ContentMask, CursorStyle, ElementId, FontWeight, Hsla, ImageSource,
    InteractiveElement as _, IntoElement, MouseButton, MouseMoveEvent, ObjectFit,
    ParentElement as _, PathBuilder, Pixels, Point, RenderImage, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, TextRun,
    Window, canvas, div, font, img, linear_color_stop, linear_gradient, point, px, size,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Fill, Mask, Origin, Style, Transform};

use crate::civil::CivilDate;
use crate::paint::{paint_circle, parse_svg_path, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    CARD_GAP, CARD_HEIGHT, CHART_HEIGHT, CURVE_SAMPLES, DEFAULT_LIMIT, DEFAULT_REPLAY_MS,
    DEFAULT_WIDTH, GAUSSIAN_SIGMA, Look, STACK_BP,
};

const GITHUB_PATH: &str = "M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12";

const LINEAR_PATH: &str = "M2.886 4.18A11.982 11.982 0 0 1 11.99 0C18.624 0 24 5.376 24 12.009c0 3.64-1.62 6.903-4.18 9.105L2.887 4.18ZM1.817 5.626l16.556 16.556c-.524.33-1.075.62-1.65.866L.951 7.277c.247-.575.537-1.126.866-1.65ZM.322 9.163l14.515 14.515c-.71.172-1.443.282-2.195.322L0 11.358a12 12 0 0 1 .322-2.195Zm-.17 4.862 9.823 9.824a12.02 12.02 0 0 1-9.824-9.824Z";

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

const DRIVE_PATHS: [(&str, [f32; 3]); 3] = [
    (
        "M12.01 1.485c-2.082 0-3.754.02-3.743.047.01.02 1.708 3.001 3.774 6.62l3.76 6.574h3.76c2.081 0 3.753-.02 3.742-.047-.005-.02-1.708-3.001-3.775-6.62l-3.76-6.574z",
        [0xff as f32 / 255., 0xba as f32 / 255., 0x00 as f32 / 255.],
    ),
    (
        "M7.25 3.215a789.828 789.861 0 0 0-3.63 6.319L0 15.868l1.89 3.298 1.885 3.297 3.62-6.335 3.618-6.33-1.88-3.287C8.1 4.704 7.255 3.22 7.25 3.214z",
        [0x00 as f32 / 255., 0xac as f32 / 255., 0x47 as f32 / 255.],
    ),
    (
        "M9.509 15.868l-.203.348c-.114.198-.96 1.672-1.88 3.287a423.93 423.948 0 0 1-1.698 2.97c-.01.026 3.24.042 7.222.042h7.244l1.796-3.157c.992-1.734 1.85-3.23 1.906-3.323l.104-.167h-7.249z",
        [0x42 as f32 / 255., 0x85 as f32 / 255., 0xf4 as f32 / 255.],
    ),
];

pub type RecapActionHandler =
    Rc<dyn Fn(&RecapEvent, RecapActionKind, &mut Window, &mut App) + 'static>;
pub type RecapEventHandler = Rc<dyn Fn(&RecapEvent, &mut Window, &mut App) + 'static>;

/// Lane / category of a [`RecapEvent`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RecapEventKind {
    Needs,
    Failed,
    Done,
}

/// Optional brand logo rendered in a card's 20×20 mark tile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RecapLogo {
    #[default]
    Initial,
    GitHub,
    Slack,
    Linear,
    Drive,
}

/// Action triggered on a `Needs` or `Failed` card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RecapActionKind {
    Primary,
    Review,
}

/// One timestamped agent event rendered on the timeline chart and board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecapEvent {
    pub id: SharedString,
    /// Epoch milliseconds (interpreted using `tz_offset_mins`).
    pub at: i64,
    pub kind: RecapEventKind,
    pub title: SharedString,
    pub detail: Option<SharedString>,
    pub logo: Option<RecapLogo>,
    pub count: Option<u64>,
    pub action: Option<SharedString>,
    pub done_label: Option<SharedString>,
}

impl RecapEvent {
    pub fn new(
        id: impl Into<SharedString>,
        at: i64,
        kind: RecapEventKind,
        title: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            at,
            kind,
            title: title.into(),
            detail: None,
            logo: None,
            count: None,
            action: None,
            done_label: None,
        }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn logo(mut self, logo: RecapLogo) -> Self {
        self.logo = Some(logo);
        self
    }

    pub fn count(mut self, count: u64) -> Self {
        self.count = Some(count);
        self
    }

    pub fn action(mut self, label: impl Into<SharedString>) -> Self {
        self.action = Some(label.into());
        self
    }

    pub fn done_label(mut self, label: impl Into<SharedString>) -> Self {
        self.done_label = Some(label.into());
        self
    }

    fn initial(&self) -> String {
        self.title
            .chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "•".to_owned())
    }
}

/// Deterministic state overrides for stories and visual regression tests.
#[derive(Clone, Debug, Default)]
pub struct AgentRecapPin {
    pub hovered_id: Option<SharedString>,
    pub resolved: Vec<SharedString>,
    pub undone: Vec<SharedString>,
    pub freeze: Option<Duration>,
}

/// Parses a wall-clock ISO timestamp (`"YYYY-MM-DDTHH:MM"` or `"YYYY-MM-DDTHH:MM:SS"`)
/// into UTC-epoch milliseconds so formatting with `tz_offset_mins = 0` is deterministic.
pub fn parse_wall_clock_ms(raw: &str) -> Option<i64> {
    let trimmed = raw.trim().trim_end_matches('Z');
    let (date_str, time_str) = trimmed.split_once('T')?;
    let date = CivilDate::parse_iso(date_str)?;
    let mut parts = time_str.split(':');
    let hour: i64 = parts.next()?.parse().ok()?;
    let min: i64 = parts.next()?.parse().ok()?;
    let sec: i64 = match parts.next() {
        Some(s) => s.split('.').next()?.parse().ok()?,
        None => 0,
    };
    if !(0..=23).contains(&hour) || !(0..=59).contains(&min) || !(0..=59).contains(&sec) {
        return None;
    }
    Some(date.days_since_epoch() * 86_400_000 + hour * 3_600_000 + min * 60_000 + sec * 1_000)
}

/// Formats an epoch-ms timestamp in 12-hour `en-US` clock format (e.g. `"2:14 AM"`).
pub fn format_recap_time(ts_ms: i64, tz_offset_mins: i32) -> String {
    let shifted = ts_ms + i64::from(tz_offset_mins) * 60_000;
    let total_mins = shifted.div_euclid(60_000);
    let mins_of_day = total_mins.rem_euclid(24 * 60);
    let hour24 = (mins_of_day / 60) as u32;
    let min = (mins_of_day % 60) as u32;
    let (hour12, suffix) = match hour24 {
        0 => (12, "AM"),
        1..=11 => (hour24, "AM"),
        12 => (12, "PM"),
        _ => (hour24 - 12, "PM"),
    };
    format!("{hour12}:{min:02} {suffix}")
}

/// Formats the elapsed span `until - since` (e.g. `"13h 30m"`, `"45m"`, `"1d 2h"`).
pub fn format_recap_duration(since: i64, until: i64) -> String {
    let mins = (until - since).max(0) / 60_000;
    if mins < 1 {
        "<1m".to_owned()
    } else if mins < 60 {
        format!("{mins}m")
    } else if mins < 24 * 60 {
        let h = mins / 60;
        let m = mins % 60;
        if m == 0 {
            format!("{h}h")
        } else {
            format!("{h}h {m}m")
        }
    } else {
        let d = mins / (24 * 60);
        let h = (mins % (24 * 60)) / 60;
        if h == 0 {
            format!("{d}d")
        } else {
            format!("{d}d {h}h")
        }
    }
}

/// Normalized `[0, 1]` horizontal positions of whole-hour boundaries strictly
/// between `since` and `until`.
pub(crate) fn hourly_ticks(since: i64, until: i64, tz_offset_mins: i32) -> Vec<f32> {
    let span = until - since;
    if span <= 0 {
        return Vec::new();
    }
    let hour_ms = 3_600_000i64;
    let offset_ms = i64::from(tz_offset_mins) * 60_000;
    let local_since = since + offset_ms;
    let local_until = until + offset_ms;
    let mut cur = (local_since.div_euclid(hour_ms) + 1) * hour_ms;
    let mut out = Vec::new();
    while cur < local_until && out.len() < 72 {
        out.push(((cur - local_since) as f64 / span as f64) as f32);
        cur += hour_ms;
    }
    out
}

#[derive(Clone, Debug)]
pub(crate) struct ChartDot {
    pub id: SharedString,
    pub title: SharedString,
    pub time_label: SharedString,
    pub kind: RecapEventKind,
    pub resolved: bool,
    pub t: f32,
    pub y_norm: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct ChartModel {
    pub curve: Vec<(f32, f32)>,
    pub dots: Vec<ChartDot>,
    pub ticks: Vec<f32>,
}

pub(crate) fn event_weight(kind: RecapEventKind, count: Option<u64>) -> f64 {
    if kind == RecapEventKind::Done {
        0.7 + ((count.unwrap_or(1) + 1) as f64).log10() * 0.45
    } else {
        1.05
    }
}

pub(crate) fn build_chart_model(
    events: &[RecapEvent],
    since: i64,
    until: i64,
    tz_offset_mins: i32,
    resolved: &HashSet<SharedString>,
) -> ChartModel {
    let span = (until - since).max(1) as f64;
    let mut weighted: Vec<(f64, f64, &RecapEvent)> = events
        .iter()
        .map(|ev| {
            let t = ((ev.at - since) as f64 / span).clamp(0.0, 1.0);
            let w = event_weight(ev.kind, ev.count);
            (t, w, ev)
        })
        .collect();
    weighted.sort_by(|a, b| a.0.total_cmp(&b.0));

    let two_sigma_sq = 2.0 * GAUSSIAN_SIGMA * GAUSSIAN_SIGMA;
    let eval = |x: f64| -> f64 {
        let mut sum = 0.04;
        for &(t, w, _) in &weighted {
            let d = x - t;
            sum += w * (-(d * d) / two_sigma_sq).exp();
        }
        sum
    };

    let mut raw = Vec::with_capacity(CURVE_SAMPLES);
    let mut peak = 0.2f64;
    for i in 0..CURVE_SAMPLES {
        let x = i as f64 / (CURVE_SAMPLES - 1) as f64;
        let v = eval(x);
        if v > peak {
            peak = v;
        }
        raw.push((x as f32, v));
    }

    let to_y_norm = |v: f64| -> f32 { ((98.0 - (v / peak) * 84.0) / 100.0) as f32 };
    let curve: Vec<(f32, f32)> = raw.into_iter().map(|(x, v)| (x, to_y_norm(v))).collect();

    let dots: Vec<ChartDot> = weighted
        .iter()
        .map(|&(t, _, ev)| {
            let y_norm = to_y_norm(eval(t));
            ChartDot {
                id: ev.id.clone(),
                title: ev.title.clone(),
                time_label: format_recap_time(ev.at, tz_offset_mins).into(),
                kind: ev.kind,
                resolved: resolved.contains(&ev.id),
                t: t as f32,
                y_norm,
            }
        })
        .collect();

    ChartModel {
        curve,
        dots,
        ticks: hourly_ticks(since, until, tz_offset_mins),
    }
}

/* ---------- Rasterized brand logos via swash::zeno ---------- */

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
    let img = RgbaImage::from_raw(size_px, size_px, bgra).expect("valid raster logo buffer");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

fn raster_paths_24(layers: &[(&str, [f32; 3])]) -> Arc<RenderImage> {
    let sz = 48u32;
    let n = (sz * sz) as usize;
    let scale = sz as f32 / 24.0;
    let mut pm = vec![[0.0f32; 4]; n];
    let mut mask = vec![0u8; n];
    for &(path, rgb) in layers {
        mask.fill(0);
        let cmds = parse_svg_path(path);
        Mask::new(cmds.as_slice())
            .size(sz, sz)
            .origin(Origin::TopLeft)
            .transform(Some(Transform::scale(scale, scale)))
            .style(Style::Fill(Fill::NonZero))
            .render_into(&mut mask, None);
        for (dst, &cov) in pm.iter_mut().zip(mask.iter()) {
            if cov > 0 {
                over_pm(dst, rgb, cov as f32 / 255.0);
            }
        }
    }
    pm_to_image(&pm, sz)
}

fn logo_image(logo: RecapLogo, dark: bool) -> Option<Arc<RenderImage>> {
    match logo {
        RecapLogo::Initial => None,
        RecapLogo::GitHub => {
            static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
            static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
            let slot = if dark { &DARK } else { &LIGHT };
            let rgb = if dark {
                [0xed as f32 / 255., 0xed as f32 / 255., 0xed as f32 / 255.]
            } else {
                [0x17 as f32 / 255., 0x17 as f32 / 255., 0x17 as f32 / 255.]
            };
            Some(
                slot.get_or_init(|| raster_paths_24(&[(GITHUB_PATH, rgb)]))
                    .clone(),
            )
        }
        RecapLogo::Linear => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(
                IMG.get_or_init(|| {
                    raster_paths_24(&[(
                        LINEAR_PATH,
                        [0x5e as f32 / 255., 0x6a as f32 / 255., 0xd2 as f32 / 255.],
                    )])
                })
                .clone(),
            )
        }
        RecapLogo::Slack => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(IMG.get_or_init(|| raster_paths_24(&SLACK_PATHS)).clone())
        }
        RecapLogo::Drive => {
            static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
            Some(IMG.get_or_init(|| raster_paths_24(&DRIVE_PATHS)).clone())
        }
    }
}

/* ---------- Vector kind & checkmark glyphs ---------- */

fn p_box(b: Bounds<Pixels>, x: f32, y: f32, vb: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / vb),
        b.origin.y + b.size.height * (y / vb),
    )
}

fn paint_ring(center: Point<Pixels>, r: Pixels, sw: Pixels, color: Hsla, window: &mut Window) {
    let radii = point(r, r);
    let mut pb = PathBuilder::stroke(sw);
    pb.move_to(point(center.x + r, center.y));
    pb.arc_to(radii, px(0.), false, true, point(center.x, center.y + r));
    pb.arc_to(radii, px(0.), false, true, point(center.x - r, center.y));
    pb.arc_to(radii, px(0.), false, true, point(center.x, center.y - r));
    pb.arc_to(radii, px(0.), false, true, point(center.x + r, center.y));
    pb.close();
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

fn icon_kind(kind: RecapEventKind, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(15.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 16.0);
                    let sw = b.size.width * (1.35 / 16.0);
                    let r = b.size.width * (5.8 / 16.0);
                    paint_ring(pt(8.0, 8.0), r, sw, color, window);

                    match kind {
                        RecapEventKind::Done => {
                            let mut pb = PathBuilder::stroke(sw);
                            pb.move_to(pt(5.5, 8.2));
                            pb.line_to(pt(7.3, 10.0));
                            pb.line_to(pt(10.8, 6.2));
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        RecapEventKind::Needs => {
                            let mut stem = PathBuilder::stroke(sw);
                            stem.move_to(pt(8.0, 5.0));
                            stem.line_to(pt(8.0, 8.5));
                            if let Ok(p) = stem.build() {
                                window.paint_path(p, color);
                            }
                            paint_circle(
                                pt(8.0, 10.8),
                                b.size.width * (0.85 / 16.0),
                                color,
                                window,
                            );
                        }
                        RecapEventKind::Failed => {
                            let mut a = PathBuilder::stroke(sw);
                            a.move_to(pt(5.8, 5.8));
                            a.line_to(pt(10.2, 10.2));
                            if let Ok(p) = a.build() {
                                window.paint_path(p, color);
                            }
                            let mut c = PathBuilder::stroke(sw);
                            c.move_to(pt(10.2, 5.8));
                            c.line_to(pt(5.8, 10.2));
                            if let Ok(p) = c.build() {
                                window.paint_path(p, color);
                            }
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_check_small(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 12.0);
                    let sw = b.size.width * (1.5 / 12.0);
                    let mut pb = PathBuilder::stroke(sw);
                    pb.move_to(pt(2.6, 6.2));
                    pb.line_to(pt(5.0, 8.6));
                    pb.line_to(pt(9.4, 3.6));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/* ---------- Component state & builder ---------- */

#[derive(Clone, PartialEq, Eq)]
enum BtnHover {
    Primary(SharedString),
    Review(SharedString),
    Undo(SharedString),
    Redo(SharedString),
}

struct RecapState {
    hovered_id: Option<SharedString>,
    resolved: HashSet<SharedString>,
    undone: HashSet<SharedString>,
    hovered_btn: Option<BtnHover>,
    measured_width: Cell<Pixels>,
    chart_bounds: Cell<Bounds<Pixels>>,
    started: Instant,
}

impl RecapState {
    fn new(init_w: Pixels) -> Self {
        Self {
            hovered_id: None,
            resolved: HashSet::new(),
            undone: HashSet::new(),
            hovered_btn: None,
            measured_width: Cell::new(init_w),
            chart_bounds: Cell::new(Bounds::default()),
            started: Instant::now(),
        }
    }
}

/// Overnight agent activity recap with a Gaussian-peak timeline chart and a
/// 3-column actionable board (`Needs you`, `Failed`, `Done`).
#[derive(IntoElement)]
pub struct AgentRecap {
    id: ElementId,
    since: i64,
    until: i64,
    events: Vec<RecapEvent>,
    title: SharedString,
    limit: usize,
    board: bool,
    replay: u64,
    tz_offset_mins: i32,
    on_action: Option<RecapActionHandler>,
    on_undo: Option<RecapEventHandler>,
    on_redo: Option<RecapEventHandler>,
    width: Option<Pixels>,
    pin: AgentRecapPin,
}

impl AgentRecap {
    pub fn new(
        id: impl Into<ElementId>,
        since: i64,
        until: i64,
        events: impl IntoIterator<Item = RecapEvent>,
    ) -> Self {
        Self {
            id: id.into(),
            since,
            until,
            events: events.into_iter().collect(),
            title: "While you were away".into(),
            limit: DEFAULT_LIMIT,
            board: true,
            replay: DEFAULT_REPLAY_MS,
            tz_offset_mins: 0,
            on_action: None,
            on_undo: None,
            on_redo: None,
            width: None,
            pin: AgentRecapPin::default(),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = limit.max(1);
        self
    }

    pub fn board(mut self, board: bool) -> Self {
        self.board = board;
        self
    }

    pub fn replay(mut self, ms: u64) -> Self {
        self.replay = ms;
        self
    }

    pub fn tz_offset_mins(mut self, offset: i32) -> Self {
        self.tz_offset_mins = offset;
        self
    }

    pub fn on_action(
        mut self,
        handler: impl Fn(&RecapEvent, RecapActionKind, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_action = Some(Rc::new(handler));
        self
    }

    pub fn on_undo(
        mut self,
        handler: impl Fn(&RecapEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_undo = Some(Rc::new(handler));
        self
    }

    pub fn on_redo(
        mut self,
        handler: impl Fn(&RecapEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_redo = Some(Rc::new(handler));
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: AgentRecapPin) -> Self {
        self.pin = pin;
        self
    }
}

impl RenderOnce for AgentRecap {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let reduce_motion = cx.reduce_motion();
        let init_w = self.width.unwrap_or(px(DEFAULT_WIDTH));

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                RecapState::new(init_w)
            });

        let (
            hovered_id_st,
            mut resolved_set,
            mut undone_set,
            hovered_btn,
            measured_w,
            chart_bounds_st,
            started,
        ) = {
            let s = state.read(cx);
            (
                s.hovered_id.clone(),
                s.resolved.clone(),
                s.undone.clone(),
                s.hovered_btn.clone(),
                s.measured_width.get(),
                s.chart_bounds.get(),
                s.started,
            )
        };

        for id in &self.pin.resolved {
            resolved_set.insert(id.clone());
        }
        for id in &self.pin.undone {
            undone_set.insert(id.clone());
        }

        let hovered_id = self.pin.hovered_id.clone().or(hovered_id_st);
        let width_now = self.width.unwrap_or(measured_w).as_f32();
        let stacked = width_now <= STACK_BP;

        let progress: f32 = if self.replay == 0 || reduce_motion {
            1.0
        } else if let Some(dur) = self.pin.freeze {
            (dur.as_secs_f32() * 1000.0 / self.replay as f32).clamp(0.0, 1.0)
        } else {
            let p = (started.elapsed().as_secs_f32() * 1000.0 / self.replay as f32).clamp(0.0, 1.0);
            if p < 1.0 {
                let st_raf = state.clone();
                window.on_next_frame(move |_, cx| {
                    st_raf.update(cx, |_, cx| cx.notify());
                });
            }
            p
        };

        // Live summary counts reflecting resolved Needs/Failed and undone Done cards.
        let mut done_count = 0usize;
        let mut needs_count = 0usize;
        let mut failed_count = 0usize;
        for ev in &self.events {
            match ev.kind {
                RecapEventKind::Done => {
                    if !undone_set.contains(&ev.id) {
                        done_count += 1;
                    }
                }
                RecapEventKind::Needs => {
                    if resolved_set.contains(&ev.id) {
                        done_count += 1;
                    } else {
                        needs_count += 1;
                    }
                }
                RecapEventKind::Failed => {
                    if resolved_set.contains(&ev.id) {
                        done_count += 1;
                    } else {
                        failed_count += 1;
                    }
                }
            }
        }

        let since_time = format_recap_time(self.since, self.tz_offset_mins);
        let until_time = format_recap_time(self.until, self.tz_offset_mins);
        let span_label = format_recap_duration(self.since, self.until);

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // ---- Top panel header ----
        let head_left = div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .text_size(px(15.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.strong)
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .font(tnum_font.clone())
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .text_color(look.muted)
                            .child(format!("Since {since_time}")),
                    )
                    .child(
                        div()
                            .px(px(7.))
                            .rounded(px(6.))
                            .bg(look.soft)
                            .font(tnum_font.clone())
                            .text_size(px(12.))
                            .line_height(px(20.))
                            .text_color(look.text)
                            .child(span_label),
                    ),
            );

        let counter = |kind: RecapEventKind, count: usize, label: &'static str| {
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .whitespace_nowrap()
                .child(icon_kind(kind, look.muted))
                .child(
                    div()
                        .font(tnum_font.clone())
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.ink)
                        .child(count.to_string()),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .child(label),
                )
        };

        let head_right = div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(14.))
            .child(counter(RecapEventKind::Done, done_count, "done"))
            .child(counter(RecapEventKind::Needs, needs_count, "need you"))
            .child(counter(RecapEventKind::Failed, failed_count, "failed"));

        let panel_head = div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_start()
            .justify_between()
            .gap(px(12.))
            .child(head_left)
            .child(head_right);

        // ---- Chart model & canvas ----
        let chart_model = Rc::new(build_chart_model(
            &self.events,
            self.since,
            self.until,
            self.tz_offset_mins,
            &resolved_set,
        ));
        let hovered_dot = hovered_id
            .as_ref()
            .and_then(|hid| {
                chart_model
                    .dots
                    .iter()
                    .find(|d| &d.id == hid && d.t <= progress)
            })
            .cloned();

        let model_paint = chart_model.clone();
        let look_paint = look.clone();
        let hovered_paint = hovered_id.clone();
        let st_cbounds = state.clone();

        let chart_canvas = canvas(
            move |b: Bounds<Pixels>, _, cx| {
                st_cbounds.read(cx).chart_bounds.set(b);
            },
            move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                let w = b.size.width;
                let h = b.size.height;

                // Top & bottom frame lines + 25% / 50% / 75% horizontal gridlines
                for frac in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
                    let y = b.origin.y + h * frac;
                    let mut pb = PathBuilder::stroke(px(1.));
                    pb.move_to(point(b.left(), y));
                    pb.line_to(point(b.right(), y));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, look_paint.grid);
                    }
                }

                // Vertical hourly gridlines
                for &tx in &model_paint.ticks {
                    let x = b.origin.x + w * tx;
                    let mut pb = PathBuilder::stroke(px(1.));
                    pb.move_to(point(x, b.top()));
                    pb.line_to(point(x, b.bottom()));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, look_paint.grid);
                    }
                }

                // Smooth Gaussian-peak area + stroke (clipped to replay progress)
                let pts: Vec<Point<Pixels>> = model_paint
                    .curve
                    .iter()
                    .map(|&(x, yn)| point(b.origin.x + w * x, b.origin.y + h * yn))
                    .collect();

                if pts.len() >= 2 && progress > 0.0 {
                    let clip_bounds = Bounds::new(
                        point(b.left() - px(1.), b.top() - px(1.)),
                        size(w * progress + px(2.), h + px(2.)),
                    );
                    window.with_content_mask(
                        Some(ContentMask {
                            bounds: clip_bounds,
                        }),
                        |window| {
                            let mut area_pb = PathBuilder::fill();
                            area_pb.move_to(pts[0]);
                            for pt in &pts[1..] {
                                area_pb.line_to(*pt);
                            }
                            area_pb.line_to(point(pts.last().unwrap().x, b.bottom()));
                            area_pb.line_to(point(pts[0].x, b.bottom()));
                            area_pb.close();
                            if let Ok(path) = area_pb.build() {
                                window.paint_path(
                                    path,
                                    linear_gradient(
                                        180.,
                                        linear_color_stop(look_paint.area, 0.),
                                        linear_color_stop(Hsla::transparent_black(), 1.),
                                    ),
                                );
                            }

                            let mut stroke_pb = PathBuilder::stroke(px(1.5));
                            stroke_pb.move_to(pts[0]);
                            for pt in &pts[1..] {
                                stroke_pb.line_to(*pt);
                            }
                            if let Ok(path) = stroke_pb.build() {
                                window.paint_path(path, look_paint.stroke);
                            }
                        },
                    );
                }

                // Vertical hover cursor line
                if let Some(hid) = &hovered_paint
                    && let Some(dot) = model_paint
                        .dots
                        .iter()
                        .find(|d| &d.id == hid && d.t <= progress)
                {
                    let cx_pos = b.origin.x + w * dot.t;
                    let mut cur_pb = PathBuilder::stroke(px(1.));
                    cur_pb.move_to(point(cx_pos, b.top()));
                    cur_pb.line_to(point(cx_pos, b.bottom()));
                    if let Ok(p) = cur_pb.build() {
                        window.paint_path(p, look_paint.cursor);
                    }
                }

                // Event dots (non-hovered first, hovered on top at 1.5x)
                let dot_color = |d: &ChartDot| -> Hsla {
                    if d.resolved {
                        look_paint.dot
                    } else {
                        match d.kind {
                            RecapEventKind::Needs => look_paint.dot_needs,
                            RecapEventKind::Failed => look_paint.dot_failed,
                            RecapEventKind::Done => look_paint.dot,
                        }
                    }
                };

                for dot in &model_paint.dots {
                    if dot.t > progress || hovered_paint.as_ref() == Some(&dot.id) {
                        continue;
                    }
                    let pos = point(b.origin.x + w * dot.t, b.origin.y + h * dot.y_norm);
                    paint_circle(pos, px(5.0), look_paint.card, window);
                    paint_circle(pos, px(3.0), dot_color(dot), window);
                }

                if let Some(hid) = &hovered_paint
                    && let Some(dot) = model_paint
                        .dots
                        .iter()
                        .find(|d| &d.id == hid && d.t <= progress)
                {
                    let pos = point(b.origin.x + w * dot.t, b.origin.y + h * dot.y_norm);
                    paint_circle(pos, px(6.5), look_paint.card, window);
                    paint_circle(pos, px(4.5), dot_color(dot), window);
                }
            },
        )
        .size_full();

        let tooltip_el = hovered_dot.map(|dot| {
            let label: SharedString = format!("{} · {}", dot.time_label, dot.title).into();
            let shaped = window.text_system().shape_line(
                label.clone(),
                px(11.5),
                &[TextRun {
                    len: label.len(),
                    font: tnum_font.clone(),
                    color: look.tip_text,
                    ..Default::default()
                }],
                None,
            );
            let chart_w = if chart_bounds_st.size.width > px(0.) {
                chart_bounds_st.size.width.as_f32()
            } else {
                (width_now - 40.0).max(160.0)
            };
            let tip_w = (shaped.width.as_f32().ceil() + 16.0).min(chart_w);
            let x = (dot.t * chart_w - tip_w * 0.5).clamp(0.0, (chart_w - tip_w).max(0.0));
            let y = (dot.y_norm * CHART_HEIGHT - 32.0).clamp(0.0, CHART_HEIGHT - 24.0);

            div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .max_w(px(chart_w))
                .px(px(8.))
                .py(px(4.))
                .rounded(px(7.))
                .bg(look.tip)
                .font(tnum_font.clone())
                .text_size(px(11.5))
                .line_height(px(16.))
                .text_color(look.tip_text)
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(label)
        });

        let model_move = chart_model;
        let st_cmove = state.clone();
        let st_cleave = state.clone();

        let chart_box = div()
            .id(ElementId::from((self.id.clone(), "chart")))
            .role(Role::Group)
            .aria_label("Activity timeline chart")
            .relative()
            .w_full()
            .h(px(CHART_HEIGHT))
            .mt(px(14.))
            .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| {
                let bounds = st_cmove.read(cx).chart_bounds.get();
                let w = bounds.size.width.as_f32();
                let h = bounds.size.height.as_f32();
                if w <= 0.0 || h <= 0.0 {
                    return;
                }
                let lx = (ev.position.x - bounds.origin.x).as_f32();
                let ly = (ev.position.y - bounds.origin.y).as_f32();
                let mut best: Option<(f32, SharedString)> = None;
                for dot in &model_move.dots {
                    if dot.t > progress {
                        continue;
                    }
                    let dx = dot.t * w - lx;
                    let dy = dot.y_norm * h - ly;
                    let dist = dx.hypot(dy);
                    if dx.abs() <= 24.0 && dist <= 32.0 {
                        match &best {
                            Some((bd, _)) if dist >= *bd => {}
                            _ => best = Some((dist, dot.id.clone())),
                        }
                    }
                }
                let next = best.map(|(_, id)| id);
                st_cmove.update(cx, |s, cx| {
                    if s.hovered_id != next {
                        s.hovered_id = next;
                        cx.notify();
                    }
                });
            })
            .on_hover(move |over, _, cx| {
                if !*over {
                    st_cleave.update(cx, |s, cx| {
                        if s.hovered_id.is_some() {
                            s.hovered_id = None;
                            cx.notify();
                        }
                    });
                }
            })
            .child(chart_canvas)
            .when_some(tooltip_el, |d, tip| d.child(tip));

        let ends_row = div()
            .w_full()
            .mt(px(4.))
            .flex()
            .justify_between()
            .font(tnum_font.clone())
            .text_size(px(11.))
            .line_height(px(14.))
            .text_color(look.faint)
            .child(since_time)
            .child(until_time);

        let top_panel = div()
            .w_full()
            .pt(px(16.))
            .px(px(16.))
            .pb(px(12.))
            .rounded(px(16.))
            .bg(look.card)
            .shadow(look.ring.clone())
            .flex()
            .flex_col()
            .child(panel_head)
            .child(chart_box)
            .child(ends_row);

        // ---- 3-column Board ----
        let board_el = self.board.then(|| {
            let lanes = [
                (RecapEventKind::Needs, "Needs you", "Nothing needs you"),
                (RecapEventKind::Failed, "Failed", "Nothing failed"),
                (RecapEventKind::Done, "Done", "Nothing done yet"),
            ];
            let min_lane_h = (self.limit as f32) * CARD_HEIGHT
                + (self.limit.saturating_sub(1) as f32) * CARD_GAP;

            let mut board = div()
                .w_full()
                .mt(px(4.))
                .flex()
                .when(stacked, |d| d.flex_col())
                .when(!stacked, |d| d.flex_row())
                .gap(px(4.));

            for (kind, lane_label, empty_copy) in lanes {
                let lane_events: Vec<&RecapEvent> =
                    self.events.iter().filter(|ev| ev.kind == kind).collect();

                let lane_badge_count = match kind {
                    RecapEventKind::Needs | RecapEventKind::Failed => lane_events
                        .iter()
                        .filter(|ev| !resolved_set.contains(&ev.id))
                        .count(),
                    RecapEventKind::Done => lane_events
                        .iter()
                        .filter(|ev| !undone_set.contains(&ev.id))
                        .count(),
                };

                let lane_head = div()
                    .w_full()
                    .h(px(38.))
                    .pl(px(10.))
                    .pr(px(12.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .flex_none()
                                    .w(px(20.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icon_kind(kind, look.muted)),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.text)
                                    .child(lane_label),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .min_w(px(22.))
                            .h(px(20.))
                            .px(px(6.))
                            .rounded_full()
                            .bg(look.lane_n_bg)
                            .flex()
                            .items_center()
                            .justify_center()
                            .font(tnum_font.clone())
                            .text_size(px(11.5))
                            .line_height(px(16.))
                            .text_color(look.text)
                            .child(lane_badge_count.to_string()),
                    );

                let mut cards_col = div()
                    .id(ElementId::from((self.id.clone(), format!("lane-{kind:?}"))))
                    .role(Role::List)
                    .w_full()
                    .min_h(px(min_lane_h))
                    .flex()
                    .flex_col()
                    .gap(px(CARD_GAP));

                if lane_events.is_empty() {
                    cards_col = cards_col.child(
                        div()
                            .flex_1()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(look.faint)
                            .child(empty_copy),
                    );
                } else {
                    for ev in lane_events.into_iter().take(self.limit) {
                        let is_hovered = hovered_id.as_ref() == Some(&ev.id);
                        let is_resolved =
                            kind != RecapEventKind::Done && resolved_set.contains(&ev.id);
                        let is_undone = kind == RecapEventKind::Done && undone_set.contains(&ev.id);
                        let muted_title = is_resolved || is_undone;

                        // 20×20 mark tile
                        let mark_tile = if is_resolved {
                            div()
                                .flex_none()
                                .size(px(20.))
                                .rounded(px(6.))
                                .bg(look.ok_bg)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon_check_small(look.ok))
                        } else {
                            let inner: AnyElement =
                                match ev.logo.and_then(|l| logo_image(l, look.dark)) {
                                    Some(image) => img(ImageSource::Render(image))
                                        .size(px(12.))
                                        .object_fit(ObjectFit::Contain)
                                        .into_any_element(),
                                    None => div()
                                        .text_size(px(11.))
                                        .line_height(px(14.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(look.text)
                                        .child(ev.initial())
                                        .into_any_element(),
                                };
                            div()
                                .flex_none()
                                .size(px(20.))
                                .rounded(px(6.))
                                .bg(look.card)
                                .border_1()
                                .border_color(look.line)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(inner)
                        };

                        let card_top = div()
                            .w_full()
                            .h(px(22.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(mark_tile)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(13.5))
                                    .line_height(px(20.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if muted_title { look.muted } else { look.ink })
                                    .child(ev.title.clone()),
                            );

                        let detail_color = if kind == RecapEventKind::Failed && !is_resolved {
                            look.dot_failed
                        } else {
                            look.muted
                        };
                        let ev_time = format_recap_time(ev.at, self.tz_offset_mins);

                        let card_meta = div()
                            .w_full()
                            .h(px(18.))
                            .pl(px(28.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(12.5))
                                    .line_height(px(18.))
                                    .text_color(detail_color)
                                    .child(ev.detail.clone().unwrap_or_default()),
                            )
                            .when_some(
                                (kind == RecapEventKind::Done).then_some(ev.count).flatten(),
                                |d, c| {
                                    d.child(
                                        div()
                                            .flex_none()
                                            .h(px(18.))
                                            .px(px(6.))
                                            .rounded_full()
                                            .bg(look.soft)
                                            .flex()
                                            .items_center()
                                            .font(tnum_font.clone())
                                            .text_size(px(11.))
                                            .line_height(px(14.))
                                            .text_color(look.text)
                                            .child(c.to_string()),
                                    )
                                },
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .font(tnum_font.clone())
                                    .text_size(px(11.5))
                                    .line_height(px(16.))
                                    .text_color(look.faint)
                                    .child(ev_time),
                            );

                        // Footer controls
                        let card_foot = match kind {
                            RecapEventKind::Done => {
                                let state_pill = if is_undone {
                                    div()
                                        .mr_auto()
                                        .h(px(22.))
                                        .px(px(8.))
                                        .rounded_full()
                                        .bg(look.soft)
                                        .flex()
                                        .items_center()
                                        .text_size(px(11.5))
                                        .line_height(px(16.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.text)
                                        .child("Undone")
                                } else {
                                    let done_text =
                                        ev.done_label.clone().unwrap_or_else(|| "Done".into());
                                    div()
                                        .mr_auto()
                                        .h(px(22.))
                                        .px(px(8.))
                                        .rounded_full()
                                        .bg(look.ok_bg)
                                        .flex()
                                        .items_center()
                                        .text_size(px(11.5))
                                        .line_height(px(16.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ok)
                                        .child(done_text)
                                };

                                let btn_target = if is_undone {
                                    BtnHover::Redo(ev.id.clone())
                                } else {
                                    BtnHover::Undo(ev.id.clone())
                                };
                                let btn_hov = hovered_btn.as_ref() == Some(&btn_target);
                                let btn_label = if is_undone { "Redo" } else { "Undo" };
                                let st_bh = state.clone();
                                let st_bc = state.clone();
                                let bt_h = btn_target;
                                let ev_cb = ev.clone();
                                let on_undo = self.on_undo.clone();
                                let on_redo = self.on_redo.clone();

                                let ghost_btn = div()
                                    .id(ElementId::from((
                                        self.id.clone(),
                                        format!("done-act-{}", ev.id),
                                    )))
                                    .role(Role::Button)
                                    .aria_label(SharedString::from(format!(
                                        "{btn_label} {}",
                                        ev.title
                                    )))
                                    .h(px(28.))
                                    .px(px(10.))
                                    .rounded(px(8.))
                                    .when(btn_hov, |d| d.bg(look.soft))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(12.5))
                                    .line_height(px(16.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if btn_hov { look.ink } else { look.text })
                                    .cursor(CursorStyle::PointingHand)
                                    .on_hover(move |over, _, cx| {
                                        st_bh.update(cx, |s, cx| {
                                            let next = if *over {
                                                Some(bt_h.clone())
                                            } else if s.hovered_btn.as_ref() == Some(&bt_h) {
                                                None
                                            } else {
                                                s.hovered_btn.clone()
                                            };
                                            if s.hovered_btn != next {
                                                s.hovered_btn = next;
                                                cx.notify();
                                            }
                                        });
                                    })
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(move |_, window, cx| {
                                        let eid = ev_cb.id.clone();
                                        st_bc.update(cx, |s, cx| {
                                            if is_undone {
                                                s.undone.remove(&eid);
                                            } else {
                                                s.undone.insert(eid);
                                            }
                                            cx.notify();
                                        });
                                        if is_undone {
                                            if let Some(cb) = &on_redo {
                                                cb(&ev_cb, window, cx);
                                            }
                                        } else if let Some(cb) = &on_undo {
                                            cb(&ev_cb, window, cx);
                                        }
                                    })
                                    .child(btn_label)
                                    .test_support();

                                div()
                                    .w_full()
                                    .h(px(28.))
                                    .mt(px(6.))
                                    .flex()
                                    .items_center()
                                    .justify_end()
                                    .gap(px(4.))
                                    .child(state_pill)
                                    .child(ghost_btn)
                            }
                            RecapEventKind::Needs | RecapEventKind::Failed => {
                                if is_resolved {
                                    let resolved_lbl = ev.done_label.clone().unwrap_or_else(|| {
                                        if kind == RecapEventKind::Failed {
                                            "Fixed".into()
                                        } else {
                                            "Approved".into()
                                        }
                                    });
                                    let pill = div()
                                        .mr_auto()
                                        .h(px(22.))
                                        .px(px(8.))
                                        .rounded_full()
                                        .bg(look.ok_bg)
                                        .flex()
                                        .items_center()
                                        .text_size(px(11.5))
                                        .line_height(px(16.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ok)
                                        .child(resolved_lbl);

                                    let bt = BtnHover::Undo(ev.id.clone());
                                    let hov = hovered_btn.as_ref() == Some(&bt);
                                    let st_uh = state.clone();
                                    let st_uc = state.clone();
                                    let ev_cb = ev.clone();
                                    let on_undo = self.on_undo.clone();

                                    let undo_btn = div()
                                        .id(ElementId::from((
                                            self.id.clone(),
                                            format!("undo-{}", ev.id),
                                        )))
                                        .role(Role::Button)
                                        .aria_label(SharedString::from(format!(
                                            "Undo {}",
                                            ev.title
                                        )))
                                        .h(px(28.))
                                        .px(px(10.))
                                        .rounded(px(8.))
                                        .when(hov, |d| d.bg(look.soft))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(12.5))
                                        .line_height(px(16.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if hov { look.ink } else { look.text })
                                        .cursor(CursorStyle::PointingHand)
                                        .on_hover(move |over, _, cx| {
                                            st_uh.update(cx, |s, cx| {
                                                let next = if *over {
                                                    Some(bt.clone())
                                                } else if s.hovered_btn.as_ref() == Some(&bt) {
                                                    None
                                                } else {
                                                    s.hovered_btn.clone()
                                                };
                                                if s.hovered_btn != next {
                                                    s.hovered_btn = next;
                                                    cx.notify();
                                                }
                                            });
                                        })
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation();
                                        })
                                        .on_click(move |_, window, cx| {
                                            let eid = ev_cb.id.clone();
                                            st_uc.update(cx, |s, cx| {
                                                s.resolved.remove(&eid);
                                                cx.notify();
                                            });
                                            if let Some(cb) = &on_undo {
                                                cb(&ev_cb, window, cx);
                                            }
                                        })
                                        .child("Undo")
                                        .test_support();

                                    div()
                                        .w_full()
                                        .h(px(28.))
                                        .mt(px(6.))
                                        .flex()
                                        .items_center()
                                        .justify_end()
                                        .gap(px(4.))
                                        .child(pill)
                                        .child(undo_btn)
                                } else {
                                    let review_btn = (kind == RecapEventKind::Needs).then(|| {
                                        let bt = BtnHover::Review(ev.id.clone());
                                        let hov = hovered_btn.as_ref() == Some(&bt);
                                        let st_rh = state.clone();
                                        let ev_cb = ev.clone();
                                        let on_action = self.on_action.clone();

                                        div()
                                            .id(ElementId::from((
                                                self.id.clone(),
                                                format!("review-{}", ev.id),
                                            )))
                                            .role(Role::Button)
                                            .aria_label(SharedString::from(format!(
                                                "Review {}",
                                                ev.title
                                            )))
                                            .h(px(28.))
                                            .px(px(10.))
                                            .rounded(px(8.))
                                            .when(hov, |d| d.bg(look.soft))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(12.5))
                                            .line_height(px(16.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(if hov { look.ink } else { look.text })
                                            .cursor(CursorStyle::PointingHand)
                                            .on_hover(move |over, _, cx| {
                                                st_rh.update(cx, |s, cx| {
                                                    let next = if *over {
                                                        Some(bt.clone())
                                                    } else if s.hovered_btn.as_ref() == Some(&bt) {
                                                        None
                                                    } else {
                                                        s.hovered_btn.clone()
                                                    };
                                                    if s.hovered_btn != next {
                                                        s.hovered_btn = next;
                                                        cx.notify();
                                                    }
                                                });
                                            })
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation();
                                            })
                                            .on_click(move |_, window, cx| {
                                                if let Some(cb) = &on_action {
                                                    cb(&ev_cb, RecapActionKind::Review, window, cx);
                                                }
                                            })
                                            .child("Review")
                                            .test_support()
                                    });

                                    let primary_label: SharedString =
                                        ev.action.clone().unwrap_or_else(|| {
                                            if kind == RecapEventKind::Needs {
                                                "Approve".into()
                                            } else {
                                                "Retry".into()
                                            }
                                        });
                                    let bt = BtnHover::Primary(ev.id.clone());
                                    let hov = hovered_btn.as_ref() == Some(&bt);
                                    let st_ph = state.clone();
                                    let st_pc = state.clone();
                                    let ev_cb = ev.clone();
                                    let on_action = self.on_action.clone();

                                    let primary_btn = div()
                                        .id(ElementId::from((
                                            self.id.clone(),
                                            format!("primary-{}", ev.id),
                                        )))
                                        .role(Role::Button)
                                        .aria_label(SharedString::from(format!(
                                            "{primary_label} {}",
                                            ev.title
                                        )))
                                        .h(px(28.))
                                        .px(px(10.))
                                        .rounded(px(8.))
                                        .bg(if hov {
                                            look.primary_hover
                                        } else {
                                            look.primary
                                        })
                                        .shadow(look.primary_shadow.clone())
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(12.5))
                                        .line_height(px(16.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.primary_ink)
                                        .cursor(CursorStyle::PointingHand)
                                        .on_hover(move |over, _, cx| {
                                            st_ph.update(cx, |s, cx| {
                                                let next = if *over {
                                                    Some(bt.clone())
                                                } else if s.hovered_btn.as_ref() == Some(&bt) {
                                                    None
                                                } else {
                                                    s.hovered_btn.clone()
                                                };
                                                if s.hovered_btn != next {
                                                    s.hovered_btn = next;
                                                    cx.notify();
                                                }
                                            });
                                        })
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation();
                                        })
                                        .on_click(move |_, window, cx| {
                                            let eid = ev_cb.id.clone();
                                            st_pc.update(cx, |s, cx| {
                                                s.resolved.insert(eid);
                                                cx.notify();
                                            });
                                            if let Some(cb) = &on_action {
                                                cb(&ev_cb, RecapActionKind::Primary, window, cx);
                                            }
                                        })
                                        .child(primary_label)
                                        .test_support();

                                    div()
                                        .w_full()
                                        .h(px(28.))
                                        .mt(px(6.))
                                        .flex()
                                        .items_center()
                                        .justify_end()
                                        .gap(px(4.))
                                        .when_some(review_btn, |d, b| d.child(b))
                                        .child(primary_btn)
                                }
                            }
                        };

                        let eid_hov = ev.id.clone();
                        let st_ehov = state.clone();

                        cards_col = cards_col.child(
                            div()
                                .id(ElementId::from((
                                    self.id.clone(),
                                    format!("card-{}", ev.id),
                                )))
                                .role(Role::ListItem)
                                .w_full()
                                .h(px(CARD_HEIGHT))
                                .pt(px(10.))
                                .pr(px(12.))
                                .pb(px(10.))
                                .pl(px(10.))
                                .rounded(px(14.))
                                .bg(look.card)
                                .shadow(if is_hovered {
                                    look.hover_card_shadow.clone()
                                } else {
                                    look.ring.clone()
                                })
                                .flex()
                                .flex_col()
                                .on_hover(move |over, _, cx| {
                                    st_ehov.update(cx, |s, cx| {
                                        let next = if *over {
                                            Some(eid_hov.clone())
                                        } else if s.hovered_id.as_ref() == Some(&eid_hov) {
                                            None
                                        } else {
                                            s.hovered_id.clone()
                                        };
                                        if s.hovered_id != next {
                                            s.hovered_id = next;
                                            cx.notify();
                                        }
                                    });
                                })
                                .child(card_top)
                                .child(card_meta)
                                .child(card_foot),
                        );
                    }
                }

                let lane_col = div()
                    .when(!stacked, |d| d.flex_1().min_w_0())
                    .when(stacked, |d| d.w_full())
                    .flex()
                    .flex_col()
                    .child(lane_head)
                    .child(cards_col);

                board = board.child(lane_col);
            }

            board
        });

        let st_measure = state;
        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .relative()
            .w_full()
            .when_some(self.width, |d, w| d.w(w))
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(look.text)
            .flex()
            .flex_col()
            .child(
                div().absolute().inset_0().child(
                    canvas(
                        move |b, _, cx| {
                            if b.size.width > px(0.) {
                                st_measure.read(cx).measured_width.set(b.size.width);
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .size_full(),
                ),
            )
            .child(top_panel)
            .when_some(board_el, |d, b| d.child(b))
            .test_support()
    }
}
