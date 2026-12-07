//! riff-uiux `ParallelAttempts`: side-by-side race of parallel model attempts
//! with live progress lanes, automatic best-score selection, cost/duration
//! totals, and radio pick switching once all attempts settle.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, BorderStyle, Bounds, ContentMask, Corners, CursorStyle, Edges, ElementId,
    FontWeight, Hsla, ImageSource, InteractiveElement as _, IntoElement, MouseButton, ObjectFit,
    ParentElement as _, PathBuilder, Pixels, RenderImage, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, Toggled,
    Window, canvas, div, img, linear_color_stop, linear_gradient, point, px, quad, relative, size,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Cap, Fill, Join, Mask, Origin, Stroke, Style, Transform};

use crate::paint::{format_grouped, paint_rounded, tabular_figures};
use crate::theme::RiffTheme;
use style::{Look, NARROW_BP};

const SHINE_PERIOD_MS: f32 = 1500.0;
const GLOW_PERIOD_MS: f32 = 1100.0;

// Shared SVG path data matching `tools/reference/adapters/parallel-attempts.jsx`.
const CLAUDE_RAYS_PATH: &str = "M600 600L1083 515M600 600L1018 752M600 600L912 972M600 600L679 1048M600 600L431 1065M600 600L263 883M600 600L117 685M600 600L177 446M600 600L288 228M600 600L523 162M600 600L769 135M600 600L945 311";

const OPENAI_KNOT_PATH: &str = "M13.47 14.55L16.29 9.68A4.96 4.96 0 0 0 7.76 4.65M10.53 14.55L16.16 14.55A4.96 4.96 0 0 0 16.24 4.65M9.06 12.00L11.87 16.88A4.96 4.96 0 0 0 20.49 12.00M10.53 9.45L7.71 14.33A4.96 4.96 0 0 0 16.24 19.35M13.47 9.45L7.84 9.45A4.96 4.96 0 0 0 7.76 19.35M14.94 12.00L12.13 7.13A4.96 4.96 0 0 0 3.51 12.00";

const GEMINI_STAR_PATH: &str = "M12 1C12 7.075 16.925 12 23 12C16.925 12 12 16.925 12 23C12 16.925 7.075 12 1 12C7.075 12 12 7.075 12 1Z";

/// Lifecycle status of a single [`Attempt`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AttemptStatus {
    #[default]
    Running,
    Done,
    Failed,
}

impl AttemptStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Running => "Working…",
            Self::Done => "Done",
            Self::Failed => "Failed",
        }
    }
}

/// Model or brand icon displayed inside an attempt's 32×32 icon tile.
#[derive(Clone)]
pub enum AttemptIcon {
    Claude,
    OpenAI,
    Gemini,
    Image(Arc<RenderImage>),
}

impl std::fmt::Debug for AttemptIcon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Claude => write!(f, "AttemptIcon::Claude"),
            Self::OpenAI => write!(f, "AttemptIcon::OpenAI"),
            Self::Gemini => write!(f, "AttemptIcon::Gemini"),
            Self::Image(_) => write!(f, "AttemptIcon::Image(..)"),
        }
    }
}

impl PartialEq for AttemptIcon {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Claude, Self::Claude)
            | (Self::OpenAI, Self::OpenAI)
            | (Self::Gemini, Self::Gemini) => true,
            (Self::Image(a), Self::Image(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// One model attempt in [`ParallelAttempts`].
#[derive(Clone, Debug, PartialEq)]
pub struct Attempt {
    pub id: SharedString,
    pub name: SharedString,
    pub approach: Option<SharedString>,
    pub model: Option<SharedString>,
    pub icon: Option<AttemptIcon>,
    pub status: AttemptStatus,
    pub progress: Option<f64>,
    pub step: Option<SharedString>,
    pub score: Option<f64>,
    pub note: Option<SharedString>,
    /// Duration in milliseconds.
    pub took: Option<f64>,
    pub cost: Option<f64>,
}

impl Attempt {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        status: AttemptStatus,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            approach: None,
            model: None,
            icon: None,
            status,
            progress: None,
            step: None,
            score: None,
            note: None,
            took: None,
            cost: None,
        }
    }

    pub fn approach(mut self, approach: impl Into<SharedString>) -> Self {
        self.approach = Some(approach.into());
        self
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    pub fn icon(mut self, icon: AttemptIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn progress(mut self, progress: f64) -> Self {
        self.progress = Some(progress);
        self
    }

    pub fn step(mut self, step: impl Into<SharedString>) -> Self {
        self.step = Some(step.into());
        self
    }

    pub fn score(mut self, score: f64) -> Self {
        self.score = Some(score);
        self
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    pub fn took(mut self, ms: f64) -> Self {
        self.took = Some(ms);
        self
    }

    pub fn cost(mut self, usd: f64) -> Self {
        self.cost = Some(usd);
        self
    }
}

pub type PickHandler = Rc<dyn Fn(&Attempt, &mut Window, &mut App) + 'static>;
pub type CostFormatter = Rc<dyn Fn(f64) -> String + 'static>;

/// Deterministic state overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct ParallelAttemptsPin {
    pub freeze: Option<Duration>,
    pub hovered_id: Option<SharedString>,
}

/// Formats USD cost matching `parallel-attempts.tsx`.
pub fn format_cost(n: f64) -> String {
    if !n.is_finite() || n == 0.0 {
        return "$0".to_owned();
    }
    if n < 0.0 {
        return format!("-{}", format_cost(-n));
    }
    if n < 0.001 {
        return "<$0.001".to_owned();
    }
    if n < 0.01 {
        return format!("${n:.3}");
    }
    if n < 100.0 {
        return format!("${n:.2}");
    }
    format!("${}", format_grouped(n.round() as u64))
}

/// Formats elapsed milliseconds matching `parallel-attempts.tsx`.
pub fn format_duration(ms: f64) -> String {
    let ms = if ms.is_finite() { ms.max(0.0) } else { 0.0 };
    if ms < 1000.0 {
        return format!("{}ms", ms.round() as u64);
    }
    if ms < 10_000.0 {
        return format!("{:.1}s", ms / 1000.0);
    }
    if ms < 60_000.0 {
        return format!("{}s", (ms / 1000.0).round() as u64);
    }
    if ms < 3_600_000.0 {
        let total_s = (ms / 1000.0).floor() as u64;
        return format!("{}m {:02}s", total_s / 60, total_s % 60);
    }
    if ms < 86_400_000.0 {
        let total_m = (ms / 60_000.0).floor() as u64;
        return format!("{}h {:02}m", total_m / 60, total_m % 60);
    }
    let total_h = (ms / 3_600_000.0).floor() as u64;
    format!("{}d {}h", total_h / 24, total_h % 24)
}

pub(crate) fn name_initial(name: &str) -> String {
    name.chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default()
}

pub(crate) fn resolve_best_id(attempts: &[Attempt]) -> Option<SharedString> {
    let mut best_id: Option<&SharedString> = None;
    let mut best_score = f64::NEG_INFINITY;
    for attempt in attempts {
        if attempt.status == AttemptStatus::Done {
            let s = attempt.score.unwrap_or(0.0);
            if s > best_score {
                best_score = s;
                best_id = Some(&attempt.id);
            }
        }
    }
    best_id.cloned()
}

/* ---------- Rasterized brand icons via swash::zeno ---------- */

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

fn raster_claude() -> Arc<RenderImage> {
    static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
    IMG.get_or_init(|| {
        let size_px = 64u32;
        let scale = size_px as f32 / 1200.0;
        let mut st = Stroke::new(76.0);
        st.cap(Cap::Round).join(Join::Round);
        let mut mask = vec![0u8; (size_px * size_px) as usize];
        let cmds = crate::paint::parse_svg_path(CLAUDE_RAYS_PATH);
        Mask::new(cmds.as_slice())
            .size(size_px, size_px)
            .origin(Origin::TopLeft)
            .transform(Some(Transform::scale(scale, scale)))
            .style(Style::Stroke(st))
            .render_into(&mut mask, None);
        let rgb = [0xD9 as f32 / 255., 0x77 as f32 / 255., 0x57 as f32 / 255.];
        let mut pm = vec![[0.0f32; 4]; (size_px * size_px) as usize];
        for (i, &cov) in mask.iter().enumerate() {
            if cov > 0 {
                over_pm(&mut pm[i], rgb, cov as f32 / 255.0);
            }
        }
        pm_to_image(&pm, size_px)
    })
    .clone()
}

fn raster_openai(dark: bool) -> Arc<RenderImage> {
    static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
    static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
    let slot = if dark { &DARK } else { &LIGHT };
    slot.get_or_init(|| {
        let size_px = 64u32;
        let scale = size_px as f32 / 24.0;
        let mut st = Stroke::new(1.65);
        st.cap(Cap::Round).join(Join::Round);
        let mut mask = vec![0u8; (size_px * size_px) as usize];
        let cmds = crate::paint::parse_svg_path(OPENAI_KNOT_PATH);
        Mask::new(cmds.as_slice())
            .size(size_px, size_px)
            .origin(Origin::TopLeft)
            .transform(Some(Transform::scale(scale, scale)))
            .style(Style::Stroke(st))
            .render_into(&mut mask, None);
        let rgb = if dark {
            [0.90, 0.90, 0.90]
        } else {
            [0.12, 0.12, 0.12]
        };
        let mut pm = vec![[0.0f32; 4]; (size_px * size_px) as usize];
        for (i, &cov) in mask.iter().enumerate() {
            if cov > 0 {
                over_pm(&mut pm[i], rgb, cov as f32 / 255.0);
            }
        }
        pm_to_image(&pm, size_px)
    })
    .clone()
}

fn raster_gemini() -> Arc<RenderImage> {
    static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
    IMG.get_or_init(|| {
        let size_px = 64u32;
        let scale = size_px as f32 / 24.0;
        let mut mask = vec![0u8; (size_px * size_px) as usize];
        let cmds = crate::paint::parse_svg_path(GEMINI_STAR_PATH);
        Mask::new(cmds.as_slice())
            .size(size_px, size_px)
            .origin(Origin::TopLeft)
            .transform(Some(Transform::scale(scale, scale)))
            .style(Style::Fill(Fill::NonZero))
            .render_into(&mut mask, None);
        let c0 = [0x1C as f32 / 255., 0x7D as f32 / 255., 1.0];
        let c1 = [0x1C as f32 / 255., 0x69 as f32 / 255., 1.0];
        let c2 = [0xB0 as f32 / 255., 0x4D as f32 / 255., 1.0];
        let w = size_px as usize;
        let denom = (2.0 * size_px as f32).max(1.0);
        let mut pm = vec![[0.0f32; 4]; w * w];
        for (i, &cov) in mask.iter().enumerate() {
            if cov > 0 {
                let x = (i % w) as f32 + 0.5;
                let y = (i / w) as f32 + 0.5;
                let t = ((x + y) / denom).clamp(0.0, 1.0);
                let rgb = if t <= 0.5 {
                    let f = t * 2.0;
                    [
                        c0[0] + (c1[0] - c0[0]) * f,
                        c0[1] + (c1[1] - c0[1]) * f,
                        c0[2] + (c1[2] - c0[2]) * f,
                    ]
                } else {
                    let f = (t - 0.5) * 2.0;
                    [
                        c1[0] + (c2[0] - c1[0]) * f,
                        c1[1] + (c2[1] - c1[1]) * f,
                        c1[2] + (c2[2] - c1[2]) * f,
                    ]
                };
                over_pm(&mut pm[i], rgb, cov as f32 / 255.0);
            }
        }
        pm_to_image(&pm, size_px)
    })
    .clone()
}

pub(crate) fn brand_icon_image(icon: &AttemptIcon, dark: bool) -> Arc<RenderImage> {
    match icon {
        AttemptIcon::Claude => raster_claude(),
        AttemptIcon::OpenAI => raster_openai(dark),
        AttemptIcon::Gemini => raster_gemini(),
        AttemptIcon::Image(im) => im.clone(),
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
                    let bars = [
                        (1.5f32, 2.5f32, 9.0f32, 2.4f32, 1.0f32),
                        (1.5, 6.8, 12.0, 2.4, 0.55),
                        (1.5, 11.1, 6.0, 2.4, 0.30),
                    ];
                    for (x, y, w, h, alpha) in bars {
                        let rect = Bounds::new(
                            point(b.origin.x + sx * x, b.origin.y + sy * y),
                            size(sx * w, sy * h),
                        );
                        let col = Hsla {
                            a: color.a * alpha,
                            ..color
                        };
                        paint_rounded(rect, sx * 1.2, col, window);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn check_icon_12(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 12.0),
                            b.origin.y + b.size.height * (y / 12.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.6));
                    pb.move_to(pt(2.4, 6.3));
                    pb.line_to(pt(4.8, 8.7));
                    pb.line_to(pt(9.6, 3.6));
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

struct AttemptsState {
    internal_pick: Option<SharedString>,
    hovered_id: Option<SharedString>,
    hovered_use_id: Option<SharedString>,
    measured_width: Cell<Pixels>,
    started: Instant,
}

/// Race view comparing multiple parallel model attempts with progress lanes and
/// winner selection.
#[derive(IntoElement)]
pub struct ParallelAttempts {
    id: ElementId,
    attempts: Vec<Attempt>,
    task: Option<SharedString>,
    picked: Option<Option<SharedString>>,
    on_pick: Option<PickHandler>,
    format_cost: Option<CostFormatter>,
    title: Option<SharedString>,
    width: Option<Pixels>,
    pin: Option<ParallelAttemptsPin>,
}

impl ParallelAttempts {
    pub fn new(id: impl Into<ElementId>, attempts: impl IntoIterator<Item = Attempt>) -> Self {
        Self {
            id: id.into(),
            attempts: attempts.into_iter().collect(),
            task: None,
            picked: None,
            on_pick: None,
            format_cost: None,
            title: None,
            width: None,
            pin: None,
        }
    }

    pub fn task(mut self, task: impl Into<SharedString>) -> Self {
        self.task = Some(task.into());
        self
    }

    /// Controlled picked attempt ID (`Some(None)` clears selection).
    pub fn picked(mut self, picked: Option<impl Into<SharedString>>) -> Self {
        self.picked = Some(picked.map(Into::into));
        self
    }

    pub fn on_pick(mut self, handler: impl Fn(&Attempt, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(handler));
        self
    }

    pub fn format_cost(mut self, formatter: impl Fn(f64) -> String + 'static) -> Self {
        self.format_cost = Some(Rc::new(formatter));
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: ParallelAttemptsPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for ParallelAttempts {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let reduce_motion = cx.reduce_motion();
        let pin = self.pin.clone();
        let frozen = pin.as_ref().and_then(|p| p.freeze);
        let init_w = self.width.unwrap_or(px(680.));

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                AttemptsState {
                    internal_pick: None,
                    hovered_id: None,
                    hovered_use_id: None,
                    measured_width: Cell::new(init_w),
                    started: Instant::now(),
                }
            });

        let (internal_pick, hovered_state, hovered_use, measured_w, started) = {
            let s = state.read(cx);
            (
                s.internal_pick.clone(),
                s.hovered_id.clone(),
                s.hovered_use_id.clone(),
                s.measured_width.get(),
                s.started,
            )
        };

        let hovered_id = pin
            .as_ref()
            .and_then(|p| p.hovered_id.clone())
            .or(hovered_state);
        let width_now = self.width.unwrap_or(measured_w);
        let narrow = width_now <= NARROW_BP;

        let total = self.attempts.len();
        let finished_count = self
            .attempts
            .iter()
            .filter(|a| a.status != AttemptStatus::Running)
            .count();
        let has_running = finished_count < total;
        let best_id = resolve_best_id(&self.attempts);
        let all_done = total > 0 && finished_count == total;
        let picked_id: Option<SharedString> = match &self.picked {
            Some(controlled) => controlled.clone(),
            None => internal_pick.or_else(|| if all_done { best_id.clone() } else { None }),
        };
        let total_cost: f64 = self.attempts.iter().map(|a| a.cost.unwrap_or(0.0)).sum();
        let fmt_cost = |c: f64| -> String {
            match &self.format_cost {
                Some(f) => f(c),
                None => format_cost(c),
            }
        };

        let title_str: SharedString = self
            .title
            .unwrap_or_else(|| format!("Best of {}", format_grouped(total as u64)).into());

        let anim_ms = if let Some(dur) = frozen {
            dur.as_secs_f32() * 1000.0
        } else if reduce_motion {
            0.0
        } else {
            if has_running {
                let st_raf = state.clone();
                window.on_next_frame(move |_, cx| {
                    st_raf.update(cx, |_, cx| cx.notify());
                });
            }
            started.elapsed().as_secs_f32() * 1000.0
        };
        let animate_running = !reduce_motion && frozen.is_none();

        // Header `.ui-pa__bar`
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
                            .child(format_grouped(finished_count as u64)),
                    )
                    .child(format!(" of {} done", format_grouped(total as u64))),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.ink)
                    .whitespace_nowrap()
                    .child(fmt_cost(total_cost)),
            );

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
                    .child(title_str.clone()),
            )
            .when_some(self.task.clone(), |d, task| {
                d.child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(13.))
                        .text_color(look.muted)
                        .child(task),
                )
            })
            .child(sum_el);

        // Panel `.ui-pa__panel`
        let controlled_pick = self.picked.is_some();
        let mut panel = div()
            .id(ElementId::from((self.id.clone(), "panel")))
            .role(Role::RadioGroup)
            .aria_label(title_str.clone())
            .w_full()
            .flex()
            .flex_col()
            .gap(px(4.))
            .test_support();

        for attempt in &self.attempts {
            let is_best = best_id.as_ref() == Some(&attempt.id);
            let is_picked = picked_id.as_ref() == Some(&attempt.id);
            let is_quiet = all_done && picked_id.is_some() && !is_picked;
            let is_hovered = hovered_id.as_ref() == Some(&attempt.id);
            let row_opacity = if is_quiet && !is_hovered { 0.55 } else { 1.0 };

            // Icon tile `.ui-pa__icon`
            let icon_content: AnyElement = if let Some(ref ic) = attempt.icon {
                let im = brand_icon_image(ic, look.dark);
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
                    .text_color(look.ink)
                    .child(name_initial(attempt.name.as_ref()))
                    .into_any_element()
            };

            let icon_tile = div()
                .flex_none()
                .w(px(32.))
                .h(px(32.))
                .rounded(px(9.))
                .bg(look.card)
                .shadow(look.icon_shadow.clone())
                .flex()
                .items_center()
                .justify_center()
                .child(icon_content);

            // `.ui-pa__who`
            let name_line = div()
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.ink)
                        .whitespace_nowrap()
                        .child(attempt.name.clone()),
                )
                .when_some(attempt.model.clone(), |d, model| {
                    d.child(
                        div()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(look.muted)
                            .whitespace_nowrap()
                            .child(model),
                    )
                })
                .when(!narrow, |d| {
                    d.when_some(attempt.approach.clone(), |d, approach| {
                        d.child(div().text_color(look.faint).whitespace_nowrap().child("·"))
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .font_weight(FontWeight::NORMAL)
                                    .text_color(look.muted)
                                    .child(approach),
                            )
                    })
                });

            let status_line_text: SharedString = match attempt.status {
                AttemptStatus::Running => attempt
                    .step
                    .clone()
                    .unwrap_or_else(|| AttemptStatus::Running.label().into()),
                AttemptStatus::Done | AttemptStatus::Failed => attempt
                    .note
                    .clone()
                    .unwrap_or_else(|| attempt.status.label().into()),
            };
            let status_line_color = match attempt.status {
                AttemptStatus::Running => look.running_ink,
                AttemptStatus::Failed => look.failed_ink,
                AttemptStatus::Done => look.text,
            };

            let line_el = div()
                .w_full()
                .min_w_0()
                .text_size(px(13.))
                .line_height(px(19.))
                .text_color(status_line_color)
                .when(!narrow, |d| {
                    d.overflow_hidden().whitespace_nowrap().text_ellipsis()
                })
                .when(narrow, |d| d.min_h(px(38.)))
                .child(status_line_text);

            let who_col = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(name_line)
                .child(line_el);

            // `.ui-pa__lane`
            let fill_frac: f32 = match attempt.status {
                AttemptStatus::Done => 1.0,
                AttemptStatus::Running | AttemptStatus::Failed => {
                    attempt.progress.unwrap_or(0.0).clamp(0.03, 1.0) as f32
                }
            };
            let (fill_bg, fill_edge) = match attempt.status {
                AttemptStatus::Done if is_best => (look.best_bg, look.best_edge),
                AttemptStatus::Done => (look.done_bg, look.done_edge),
                AttemptStatus::Running => (look.running_bg, look.running_edge),
                AttemptStatus::Failed => (look.failed_bg, look.failed_edge),
            };
            let is_running = attempt.status == AttemptStatus::Running;
            let shine_col = look.shine;

            let lane_canvas = canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                    let fill_w = (bounds.size.width * fill_frac).max(px(4.));
                    let fill_b = Bounds::new(bounds.origin, size(fill_w, bounds.size.height));
                    let r = px(5.);
                    window.paint_quad(quad(
                        fill_b,
                        Corners::all(r),
                        fill_bg,
                        Edges::all(px(1.)),
                        fill_edge,
                        BorderStyle::Solid,
                    ));
                    if is_running {
                        let mask = ContentMask { bounds: fill_b };
                        window.with_content_mask(Some(mask), |window| {
                            if animate_running || anim_ms > 0.0 {
                                // Linear 1500ms shine sweep across fill
                                let t = (anim_ms % SHINE_PERIOD_MS) / SHINE_PERIOD_MS;
                                let band_w = (fill_w * 0.42).max(px(28.));
                                let start_x = fill_b.left() - band_w + (fill_w + band_w * 2.0) * t;
                                let half = band_w * 0.5;
                                let left_b = Bounds::new(
                                    point(start_x, fill_b.top()),
                                    size(half, fill_b.size.height),
                                );
                                let right_b = Bounds::new(
                                    point(start_x + half, fill_b.top()),
                                    size(half, fill_b.size.height),
                                );
                                window.paint_quad(quad(
                                    left_b,
                                    Corners::default(),
                                    linear_gradient(
                                        90.,
                                        linear_color_stop(Hsla::transparent_black(), 0.),
                                        linear_color_stop(shine_col, 1.),
                                    ),
                                    Edges::all(px(0.)),
                                    Hsla::transparent_black(),
                                    BorderStyle::Solid,
                                ));
                                window.paint_quad(quad(
                                    right_b,
                                    Corners::default(),
                                    linear_gradient(
                                        90.,
                                        linear_color_stop(shine_col, 0.),
                                        linear_color_stop(Hsla::transparent_black(), 1.),
                                    ),
                                    Edges::all(px(0.)),
                                    Hsla::transparent_black(),
                                    BorderStyle::Solid,
                                ));
                            }
                            // 24px right-edge glow pulsing on 1100ms alternate cycle
                            let gp = (anim_ms % (GLOW_PERIOD_MS * 2.0)) / GLOW_PERIOD_MS;
                            let tri = if gp <= 1.0 { gp } else { 2.0 - gp };
                            let glow_alpha = if animate_running || anim_ms > 0.0 {
                                0.30 + 0.50 * tri
                            } else {
                                0.35
                            };
                            let glow_w = px(24.).min(fill_w);
                            let glow_b = Bounds::new(
                                point(fill_b.right() - glow_w, fill_b.top()),
                                size(glow_w, fill_b.size.height),
                            );
                            let glow_col = Hsla {
                                a: fill_edge.a * glow_alpha,
                                ..fill_edge
                            };
                            window.paint_quad(quad(
                                glow_b,
                                Corners::default(),
                                linear_gradient(
                                    90.,
                                    linear_color_stop(Hsla::transparent_black(), 0.),
                                    linear_color_stop(glow_col, 1.),
                                ),
                                Edges::all(px(0.)),
                                Hsla::transparent_black(),
                                BorderStyle::Solid,
                            ));
                        });
                    }
                },
            )
            .size_full();

            let lane_el = div()
                .h(px(10.))
                .rounded(px(5.))
                .bg(look.track)
                .overflow_hidden()
                .relative()
                .when(!narrow, |d| d.w(relative(0.36)).min_w(px(120.)).ml(px(6.)))
                .when(narrow, |d| d.w_full().mt(px(12.)))
                .child(lane_canvas);

            // `.ui-pa__end`
            let score_el: AnyElement = match attempt.status {
                AttemptStatus::Running => {
                    let pct =
                        (attempt.progress.unwrap_or(0.0).clamp(0.0, 1.0) * 100.0).round() as u32;
                    div()
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .font_weight(FontWeight::NORMAL)
                        .font_features(tabular_figures())
                        .text_color(look.muted)
                        .whitespace_nowrap()
                        .child(format!("{pct}%"))
                        .into_any_element()
                }
                AttemptStatus::Failed => div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.failed_ink)
                    .whitespace_nowrap()
                    .child("Failed")
                    .into_any_element(),
                AttemptStatus::Done => {
                    let score_text = attempt
                        .score
                        .map(|s| format!("{}", s.round() as i64))
                        .unwrap_or_else(|| "Done".to_owned());
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .font_features(tabular_figures())
                        .text_color(look.ink)
                        .whitespace_nowrap()
                        .when(is_best, |d| {
                            d.child(
                                div()
                                    .h(px(20.))
                                    .px(px(8.))
                                    .rounded_full()
                                    .bg(look.done_bg)
                                    .flex()
                                    .items_center()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.done_ink)
                                    .child("Best"),
                            )
                        })
                        .child(score_text)
                        .into_any_element()
                }
            };

            let can_pick = attempt.status == AttemptStatus::Done && all_done;
            let show_use = can_pick && (is_picked || is_hovered);
            let meta_slot: AnyElement = if show_use {
                let st_pick = state.clone();
                let st_use_hov = state.clone();
                let aid_pick = attempt.id.clone();
                let aid_hov = attempt.id.clone();
                let attempt_cb = attempt.clone();
                let on_pick = self.on_pick.clone();
                let is_use_hov = !is_picked && hovered_use.as_ref() == Some(&attempt.id);

                div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("use-{}", attempt.id),
                    )))
                    .role(Role::RadioButton)
                    .aria_label(if is_picked {
                        SharedString::from(format!("In use: {}", attempt.name))
                    } else {
                        SharedString::from(format!("Use {}", attempt.name))
                    })
                    .aria_toggled(if is_picked {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .h(px(26.))
                    .px(px(9.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_nowrap()
                    .cursor(CursorStyle::PointingHand)
                    .when(is_picked, |d| d.text_color(look.done_ink))
                    .when(!is_picked, |d| {
                        d.text_color(if is_use_hov { look.ink } else { look.text })
                            .when(is_use_hov, |d| d.bg(look.fill))
                    })
                    .on_hover(move |h, _, cx| {
                        st_use_hov.update(cx, |s, cx| {
                            let next = if *h {
                                Some(aid_hov.clone())
                            } else if s.hovered_use_id.as_ref() == Some(&aid_hov) {
                                None
                            } else {
                                s.hovered_use_id.clone()
                            };
                            if s.hovered_use_id != next {
                                s.hovered_use_id = next;
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        if !controlled_pick {
                            st_pick.update(cx, |s, cx| {
                                s.internal_pick = Some(aid_pick.clone());
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &on_pick {
                            cb(&attempt_cb, window, cx);
                        }
                    })
                    .when(is_picked, |d| d.child(check_icon_12(look.done_ink)))
                    .child(if is_picked { "In use" } else { "Use this one" })
                    .test_support()
                    .into_any_element()
            } else {
                let mut parts: Vec<String> = Vec::with_capacity(2);
                if let Some(took) = attempt.took {
                    parts.push(format_duration(took));
                }
                if let Some(cost) = attempt.cost {
                    parts.push(fmt_cost(cost));
                }
                div()
                    .text_size(px(13.))
                    .line_height(px(19.))
                    .font_features(tabular_figures())
                    .text_color(look.muted)
                    .whitespace_nowrap()
                    .child(parts.join(" · "))
                    .into_any_element()
            };

            let end_col = div()
                .flex_none()
                .min_w(if narrow { px(88.) } else { px(100.) })
                .flex()
                .flex_col()
                .items_end()
                .child(score_el)
                .child(
                    div()
                        .h(px(19.))
                        .flex()
                        .items_center()
                        .justify_end()
                        .child(meta_slot),
                );

            let st_row_hov = state.clone();
            let aid_row = attempt.id.clone();

            let row = div()
                .id(ElementId::from((
                    self.id.clone(),
                    format!("row-{}", attempt.id),
                )))
                .aria_label(attempt.name.clone())
                .w_full()
                .rounded(look.panel_radius)
                .bg(if is_picked { look.wash } else { look.panel })
                .shadow(if is_picked {
                    look.picked_shadow.clone()
                } else {
                    look.panel_shadow.clone()
                })
                .opacity(row_opacity)
                .on_hover(move |h, _, cx| {
                    st_row_hov.update(cx, |s, cx| {
                        let next = if *h {
                            Some(aid_row.clone())
                        } else if s.hovered_id.as_ref() == Some(&aid_row) {
                            None
                        } else {
                            s.hovered_id.clone()
                        };
                        if s.hovered_id != next {
                            s.hovered_id = next;
                            cx.notify();
                        }
                    });
                });
            let row = if narrow {
                row.pt(px(14.))
                    .pr(px(16.))
                    .pb(px(16.))
                    .pl(px(14.))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(icon_tile)
                            .child(who_col)
                            .child(end_col),
                    )
                    .child(lane_el)
            } else {
                row.pt(px(14.))
                    .pr(px(18.))
                    .pb(px(14.))
                    .pl(px(14.))
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .child(icon_tile)
                    .child(who_col)
                    .child(lane_el)
                    .child(end_col)
            }
            .test_support();

            panel = panel.child(row);
        }

        let st_measure = state;
        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(title_str)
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
