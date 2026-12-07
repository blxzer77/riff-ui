//! riff-uiux `FanOutGrid`: dense canvas-rendered matrix of parallel worker
//! tasks with live ETA/cost header, hover/pin/keyboard cell inspection tooltip,
//! status legend filtering, and one-click failed-task retry.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, BorderStyle, Bounds, ContentMask, Context, Corners, CursorStyle, Edges,
    ElementId, FocusHandle, FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement as _, PathBuilder, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Toggled, Window, canvas, deferred, div, linear_color_stop,
    linear_gradient, point, px, quad, size,
};

use crate::paint::{format_grouped, paint_circle, paint_rounded, tabular_figures};
use crate::theme::RiffTheme;
use style::{Look, NARROW_BP};

const LEGEND_ORDER: [FanoutStatus; 4] = [
    FanoutStatus::Done,
    FanoutStatus::Running,
    FanoutStatus::Retrying,
    FanoutStatus::Failed,
];

const SHINE_PERIOD_MS: f32 = 1500.0;
const BREATHE_PERIOD_MS: f32 = 1600.0;

/// Status of one task cell in [`FanOutGrid`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FanoutStatus {
    #[default]
    Queued,
    Running,
    Retrying,
    Done,
    Failed,
}

impl FanoutStatus {
    pub fn pill_label(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Running => "Running",
            Self::Retrying => "Retrying",
            Self::Done => "Done",
            Self::Failed => "Failed",
        }
    }

    pub fn legend_label(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Retrying => "retrying",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }
}

/// One task cell in [`FanOutGrid`].
#[derive(Clone, Debug, PartialEq)]
pub struct FanoutTask {
    pub id: SharedString,
    pub label: SharedString,
    pub status: FanoutStatus,
    pub worker: Option<SharedString>,
    /// Start timestamp in milliseconds.
    pub start: Option<f64>,
    /// End timestamp in milliseconds.
    pub end: Option<f64>,
    pub cost: Option<f64>,
    pub attempts: Option<u32>,
    pub result: Option<SharedString>,
    pub error: Option<SharedString>,
}

impl FanoutTask {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        status: FanoutStatus,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            status,
            worker: None,
            start: None,
            end: None,
            cost: None,
            attempts: None,
            result: None,
            error: None,
        }
    }

    pub fn worker(mut self, worker: impl Into<SharedString>) -> Self {
        self.worker = Some(worker.into());
        self
    }

    pub fn start(mut self, ms: f64) -> Self {
        self.start = Some(ms);
        self
    }

    pub fn end(mut self, ms: f64) -> Self {
        self.end = Some(ms);
        self
    }

    pub fn cost(mut self, usd: f64) -> Self {
        self.cost = Some(usd);
        self
    }

    pub fn attempts(mut self, count: u32) -> Self {
        self.attempts = Some(count);
        self
    }

    pub fn result(mut self, result: impl Into<SharedString>) -> Self {
        self.result = Some(result.into());
        self
    }

    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.error = Some(error.into());
        self
    }
}

pub type RetryHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App) + 'static>;
pub type SelectHandler = Rc<dyn Fn(Option<&FanoutTask>, &mut Window, &mut App) + 'static>;
pub type CostFormatter = Rc<dyn Fn(f64) -> String + 'static>;

/// Deterministic state overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct FanOutGridPin {
    pub freeze: Option<Duration>,
    pub active_index: Option<usize>,
    pub pinned_index: Option<usize>,
    pub filter: Option<FanoutStatus>,
}

/// Formats USD cost matching `fan-out-grid.tsx`.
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

/// Formats milliseconds matching `fan-out-grid.tsx`.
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GridMetrics {
    pub total: usize,
    pub queued: usize,
    pub running: usize,
    pub retrying: usize,
    pub done: usize,
    pub failed: usize,
    pub total_cost: f64,
    pub all_done: bool,
    pub eta: Option<f64>,
    pub elapsed: f64,
}

impl GridMetrics {
    pub(crate) fn count(&self, status: FanoutStatus) -> usize {
        match status {
            FanoutStatus::Queued => self.queued,
            FanoutStatus::Running => self.running,
            FanoutStatus::Retrying => self.retrying,
            FanoutStatus::Done => self.done,
            FanoutStatus::Failed => self.failed,
        }
    }

    pub(crate) fn time_text(&self) -> String {
        if self.all_done {
            format!("Finished in {}", format_duration(self.elapsed))
        } else if let Some(eta_ms) = self.eta {
            format!("~{} left", format_duration(eta_ms))
        } else {
            format!("{} so far", format_duration(self.elapsed))
        }
    }
}

pub(crate) fn compute_metrics(
    tasks: &[FanoutTask],
    workers: Option<usize>,
    now: f64,
) -> GridMetrics {
    let mut queued = 0usize;
    let mut running = 0usize;
    let mut retrying = 0usize;
    let mut done = 0usize;
    let mut failed = 0usize;
    let mut total_cost = 0.0f64;
    let mut done_dur_sum = 0.0f64;
    let mut done_dur_count = 0usize;
    let mut max_end = 0.0f64;

    for t in tasks {
        match t.status {
            FanoutStatus::Queued => queued += 1,
            FanoutStatus::Running => running += 1,
            FanoutStatus::Retrying => retrying += 1,
            FanoutStatus::Done => {
                done += 1;
                if let (Some(s), Some(e)) = (t.start, t.end) {
                    done_dur_sum += (e - s).max(0.0);
                    done_dur_count += 1;
                }
            }
            FanoutStatus::Failed => failed += 1,
        }
        if let Some(c) = t.cost
            && c.is_finite()
        {
            total_cost += c;
        }
        if let Some(e) = t.end
            && e.is_finite()
            && e > max_end
        {
            max_end = e;
        }
    }

    let total = tasks.len();
    let finished = done + failed;
    let all_done = total > 0 && finished == total;
    let active = running + retrying;
    let remaining = total.saturating_sub(finished);
    let eff_workers = workers.unwrap_or(active).max(1);
    let eta = if done_dur_count >= 3 && remaining > 0 {
        let avg_dur = done_dur_sum / done_dur_count as f64;
        Some(avg_dur * remaining as f64 / eff_workers as f64)
    } else {
        None
    };
    let elapsed = if all_done { max_end } else { now };

    GridMetrics {
        total,
        queued,
        running,
        retrying,
        done,
        failed,
        total_cost,
        all_done,
        eta,
        elapsed,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GridGeom {
    pub cell: f32,
    pub gap: f32,
    pub cols: usize,
    pub rows: usize,
    pub col_step: f32,
    pub row_step: f32,
    pub height: f32,
}

impl GridGeom {
    pub(crate) fn compute(inner_w: f32, count: usize, narrow: bool) -> Self {
        let cell = if narrow { 10.0 } else { 12.0 };
        let gap = if narrow { 3.0 } else { 4.0 };
        let inner = inner_w.max(cell);
        let cols = (((inner + gap) / (cell + gap)).floor() as usize).max(1);
        let rows = if count == 0 { 0 } else { count.div_ceil(cols) };
        let col_step = if cols > 1 {
            (inner - cell) / (cols - 1) as f32
        } else {
            cell + gap
        };
        let row_step = cell + gap;
        let height = if rows == 0 {
            0.0
        } else {
            rows as f32 * cell + (rows - 1) as f32 * gap
        };
        Self {
            cell,
            gap,
            cols,
            rows,
            col_step,
            row_step,
            height,
        }
    }

    pub(crate) fn cell_origin(&self, idx: usize) -> (f32, f32) {
        let r = idx / self.cols;
        let c = idx % self.cols;
        (c as f32 * self.col_step, r as f32 * self.row_step)
    }

    pub(crate) fn hit_test(&self, local_x: f32, local_y: f32, count: usize) -> Option<usize> {
        if count == 0 || local_x < -1.0 || local_y < -1.0 {
            return None;
        }
        let r = ((local_y + 1.0) / self.row_step).floor().max(0.0) as usize;
        if r >= self.rows {
            return None;
        }
        let ry = local_y - r as f32 * self.row_step;
        if !(-1.0..=self.cell + 1.0).contains(&ry) {
            return None;
        }
        let c = ((local_x + (self.col_step - self.cell) * 0.5) / self.col_step)
            .floor()
            .max(0.0) as usize;
        if c >= self.cols {
            return None;
        }
        let rx = local_x - c as f32 * self.col_step;
        if !(-1.0..=self.cell + 1.0).contains(&rx) {
            return None;
        }
        let idx = r * self.cols + c;
        if idx < count { Some(idx) } else { None }
    }
}

fn status_colors(status: FanoutStatus, look: &Look) -> (Hsla, Hsla, Hsla) {
    match status {
        FanoutStatus::Queued => (look.queued_bg, look.queued_edge, look.queued_ink),
        FanoutStatus::Running => (look.running_bg, look.running_edge, look.running_ink),
        FanoutStatus::Retrying => (look.retrying_bg, look.retrying_edge, look.retrying_ink),
        FanoutStatus::Done => (look.done_bg, look.done_edge, look.done_ink),
        FanoutStatus::Failed => (look.failed_bg, look.failed_edge, look.failed_ink),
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

                    // 3 branching strokes
                    let branch_col = Hsla {
                        a: color.a * 0.55,
                        ..color
                    };
                    let mut pb = PathBuilder::stroke(sx * 1.25);
                    pb.move_to(pt(4.9, 8.0));
                    pb.cubic_bezier_to(pt(10.2, 3.4), pt(7.4, 8.0), pt(7.6, 3.4));
                    pb.move_to(pt(4.9, 8.0));
                    pb.line_to(pt(10.2, 8.0));
                    pb.move_to(pt(4.9, 8.0));
                    pb.cubic_bezier_to(pt(10.2, 12.6), pt(7.4, 8.0), pt(7.6, 12.6));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, branch_col);
                    }

                    // Source node circle (3, 8, r=1.9)
                    paint_circle(pt(3.0, 8.0), sx * 1.9, color, window);

                    // 3 target rounded rects at opacities 0.9, 0.6, 0.3
                    for (y, alpha) in [(1.6f32, 0.9f32), (6.2, 0.6), (10.8, 0.3)] {
                        let rect = Bounds::new(pt(10.2, y), size(sx * 3.6, sy * 3.6));
                        let col = Hsla {
                            a: color.a * alpha,
                            ..color
                        };
                        paint_rounded(rect, sx * 1.0, col, window);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn retry_icon_14(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(14.))
        .h(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 14.0),
                            b.origin.y + b.size.height * (y / 14.0),
                        )
                    };
                    let mut arc = PathBuilder::stroke(px(1.35));
                    let steps = 18;
                    let start = -0.25 * std::f32::consts::PI;
                    let sweep = 1.55 * std::f32::consts::PI;
                    for i in 0..=steps {
                        let a = start + sweep * (i as f32 / steps as f32);
                        let p = pt(7.0 + a.cos() * 4.4, 7.0 + a.sin() * 4.4);
                        if i == 0 {
                            arc.move_to(p);
                        } else {
                            arc.line_to(p);
                        }
                    }
                    if let Ok(p) = arc.build() {
                        window.paint_path(p, color);
                    }
                    // Arrowhead at top-right of arc
                    let mut head = PathBuilder::stroke(px(1.35));
                    head.move_to(pt(8.8, 2.2));
                    head.line_to(pt(10.6, 4.1));
                    head.line_to(pt(8.2, 4.9));
                    if let Ok(p) = head.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/* ---------- Component state & RenderOnce ---------- */

struct GridState {
    filter: Option<FanoutStatus>,
    hovered_idx: Option<usize>,
    pinned_idx: Option<usize>,
    focused_idx: Option<usize>,
    measured_width: Cell<Pixels>,
    grid_bounds: Cell<Bounds<Pixels>>,
    focus_handle: FocusHandle,
    started: Instant,
}

impl GridState {
    fn new(init_w: Pixels, cx: &mut Context<Self>) -> Self {
        Self {
            filter: None,
            hovered_idx: None,
            pinned_idx: None,
            focused_idx: None,
            measured_width: Cell::new(init_w),
            grid_bounds: Cell::new(Bounds::default()),
            focus_handle: cx.focus_handle().tab_stop(true),
            started: Instant::now(),
        }
    }
}

/// Dense status matrix for high-fan-out parallel agent runs.
#[derive(IntoElement)]
pub struct FanOutGrid {
    id: ElementId,
    tasks: Vec<FanoutTask>,
    job: Option<SharedString>,
    workers: Option<usize>,
    now: f64,
    on_retry: Option<RetryHandler>,
    on_select: Option<SelectHandler>,
    format_cost: Option<CostFormatter>,
    title: SharedString,
    width: Option<Pixels>,
    pin: Option<FanOutGridPin>,
}

impl FanOutGrid {
    pub fn new(id: impl Into<ElementId>, tasks: impl IntoIterator<Item = FanoutTask>) -> Self {
        Self {
            id: id.into(),
            tasks: tasks.into_iter().collect(),
            job: None,
            workers: None,
            now: 0.0,
            on_retry: None,
            on_select: None,
            format_cost: None,
            title: "Fan-out".into(),
            width: None,
            pin: None,
        }
    }

    pub fn job(mut self, job: impl Into<SharedString>) -> Self {
        self.job = Some(job.into());
        self
    }

    pub fn workers(mut self, workers: usize) -> Self {
        self.workers = Some(workers);
        self
    }

    /// Current elapsed clock in milliseconds (used for in-progress timing).
    pub fn now(mut self, now_ms: f64) -> Self {
        self.now = now_ms;
        self
    }

    pub fn on_retry(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_retry = Some(Rc::new(handler));
        self
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(Option<&FanoutTask>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    pub fn format_cost(mut self, formatter: impl Fn(f64) -> String + 'static) -> Self {
        self.format_cost = Some(Rc::new(formatter));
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
    pub fn pin(mut self, pin: FanOutGridPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for FanOutGrid {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let reduce_motion = cx.reduce_motion();
        let pin = self.pin.clone();
        let frozen = pin.as_ref().and_then(|p| p.freeze);
        let init_w = self.width.unwrap_or(px(640.));

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                GridState::new(init_w, cx)
            });

        let (filter_st, hovered_idx, pinned_st, focused_idx, measured_w, focus_handle, started) = {
            let s = state.read(cx);
            (
                s.filter,
                s.hovered_idx,
                s.pinned_idx,
                s.focused_idx,
                s.measured_width.get(),
                s.focus_handle.clone(),
                s.started,
            )
        };

        let filter = pin.as_ref().and_then(|p| p.filter).or(filter_st);
        let pinned_idx = pin.as_ref().and_then(|p| p.pinned_index).or(pinned_st);
        let active_idx = pin
            .as_ref()
            .and_then(|p| p.active_index)
            .or(pinned_idx)
            .or(hovered_idx)
            .or(focused_idx)
            .filter(|&i| i < self.tasks.len());

        let width_now = self.width.unwrap_or(measured_w);
        let narrow = width_now <= NARROW_BP;
        let panel_pad = if narrow { 14.0f32 } else { 18.0f32 };
        let panel_w = (width_now.as_f32() - 8.0).max(160.0);
        let inner_w = (panel_w - panel_pad * 2.0).max(20.0);

        let metrics = compute_metrics(&self.tasks, self.workers, self.now);
        let geom = GridGeom::compute(inner_w, self.tasks.len(), narrow);
        let has_live = metrics.running > 0 || metrics.retrying > 0;

        let anim_ms = if let Some(dur) = frozen {
            dur.as_secs_f32() * 1000.0
        } else if reduce_motion {
            0.0
        } else {
            if has_live {
                let st_raf = state.clone();
                window.on_next_frame(move |_, cx| {
                    st_raf.update(cx, |_, cx| cx.notify());
                });
            }
            started.elapsed().as_secs_f32() * 1000.0
        };
        let animate_live = !reduce_motion && frozen.is_none();

        let fmt_cost = |c: f64| -> String {
            match &self.format_cost {
                Some(f) => f(c),
                None => format_cost(c),
            }
        };

        // Header `.ui-fog__bar`
        let time_el = div()
            .whitespace_nowrap()
            .when(metrics.all_done, |d| {
                d.font_weight(FontWeight::MEDIUM).text_color(look.done_ink)
            })
            .when(!metrics.all_done, |d| d.text_color(look.muted))
            .child(metrics.time_text());

        let sum_el = div()
            .when(!narrow, |d| d.ml_auto().gap_x(px(14.)).gap_y(px(2.)))
            .when(narrow, |d| d.w_full().justify_between().gap_y(px(2.)))
            .flex()
            .flex_wrap()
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
                            .child(format_grouped(metrics.done as u64)),
                    )
                    .child(format!(" / {}", format_grouped(metrics.total as u64))),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.ink)
                    .whitespace_nowrap()
                    .child(fmt_cost(metrics.total_cost)),
            )
            .child(time_el);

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
            .when_some(self.job.clone(), |d, job| {
                d.child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(13.))
                        .text_color(look.muted)
                        .child(job),
                )
            })
            .child(sum_el);

        // Canvas matrix `.ui-fog__grid`
        let tasks_rc = Rc::new(self.tasks);
        let statuses_for_paint: Vec<FanoutStatus> = tasks_rc.iter().map(|t| t.status).collect();
        let st_grid_bounds = state.clone();
        let look_paint = look.clone();
        let is_pinned_active = pinned_idx.is_some() && active_idx == pinned_idx;

        let grid_canvas = canvas(
            move |bounds: Bounds<Pixels>, _, cx| {
                st_grid_bounds.read(cx).grid_bounds.set(bounds);
            },
            move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                let paint_geom =
                    GridGeom::compute(bounds.size.width.as_f32(), statuses_for_paint.len(), narrow);
                let cell_sz = px(paint_geom.cell);
                let radius = px(3.5);

                let paint_cell = |idx: usize,
                                  status: FanoutStatus,
                                  elevated: bool,
                                  pinned: bool,
                                  window: &mut Window| {
                    let (cx_rel, cy_rel) = paint_geom.cell_origin(idx);
                    let (mut bg, mut edge, ink) = status_colors(status, &look_paint);
                    let dimmed = filter.is_some_and(|f| f != status);
                    let mut alpha_mul = if dimmed { 0.20 } else { 1.0 };

                    if !dimmed
                        && status == FanoutStatus::Retrying
                        && (animate_live || anim_ms > 0.0)
                    {
                        let phase = (anim_ms / BREATHE_PERIOD_MS) * std::f32::consts::TAU;
                        alpha_mul *= 0.775 + 0.225 * phase.cos();
                    }
                    bg.a *= alpha_mul;
                    edge.a *= alpha_mul;

                    let base_b = Bounds::new(
                        point(bounds.origin.x + px(cx_rel), bounds.origin.y + px(cy_rel)),
                        size(cell_sz, cell_sz),
                    );
                    let rect = if elevated {
                        let grow = cell_sz * 0.15;
                        base_b.dilate(grow)
                    } else {
                        base_b
                    };
                    let r = if elevated { radius * 1.3 } else { radius };

                    if elevated && pinned {
                        let halo_b = rect.dilate(px(3.5));
                        window.paint_quad(quad(
                            halo_b,
                            Corners::all(r + px(3.5)),
                            Hsla::transparent_black(),
                            Edges::all(px(2.0)),
                            look_paint.pin_halo,
                            BorderStyle::Solid,
                        ));
                    }
                    if elevated {
                        let ring_b = rect.dilate(px(1.5));
                        window.paint_quad(quad(
                            ring_b,
                            Corners::all(r + px(1.5)),
                            Hsla::transparent_black(),
                            Edges::all(px(1.5)),
                            ink,
                            BorderStyle::Solid,
                        ));
                    }

                    window.paint_quad(quad(
                        rect,
                        Corners::all(r),
                        bg,
                        Edges::all(px(1.)),
                        edge,
                        BorderStyle::Solid,
                    ));

                    if !dimmed && status == FanoutStatus::Running && (animate_live || anim_ms > 0.0)
                    {
                        let t =
                            ((anim_ms + (idx as f32) * 90.0) % SHINE_PERIOD_MS) / SHINE_PERIOD_MS;
                        let band = rect.size.width * 0.55;
                        let x0 = rect.left() - band + (rect.size.width + band * 2.0) * t;
                        let mask = ContentMask { bounds: rect };
                        window.with_content_mask(Some(mask), |window| {
                            window.paint_quad(quad(
                                Bounds::new(point(x0, rect.top()), size(band, rect.size.height)),
                                Corners::default(),
                                linear_gradient(
                                    90.,
                                    linear_color_stop(Hsla::transparent_black(), 0.),
                                    linear_color_stop(look_paint.shine, 1.),
                                ),
                                Edges::all(px(0.)),
                                Hsla::transparent_black(),
                                BorderStyle::Solid,
                            ));
                        });
                    }
                };

                for (idx, &st) in statuses_for_paint.iter().enumerate() {
                    if active_idx == Some(idx) {
                        continue;
                    }
                    paint_cell(idx, st, false, false, window);
                }
                if let Some(idx) = active_idx
                    && let Some(&st) = statuses_for_paint.get(idx)
                {
                    paint_cell(idx, st, true, is_pinned_active, window);
                }
            },
        )
        .size_full();

        let st_move = state.clone();
        let st_leave = state.clone();
        let st_down = state.clone();
        let st_key = state.clone();
        let tasks_down = tasks_rc.clone();
        let tasks_key = tasks_rc.clone();
        let on_sel_down = self.on_select.clone();
        let on_sel_key = self.on_select.clone();
        let focus_down = focus_handle.clone();
        let count_move = tasks_rc.len();
        let count_down = tasks_rc.len();
        let count_key = tasks_rc.len();

        let grid_el = div()
            .id(ElementId::from((self.id.clone(), "grid")))
            .role(Role::Group)
            .aria_label("Tasks")
            .track_focus(&focus_handle)
            .w_full()
            .h(px(geom.height.max(12.0)))
            .cursor(CursorStyle::PointingHand)
            .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| {
                let bounds = st_move.read(cx).grid_bounds.get();
                let g = GridGeom::compute(bounds.size.width.as_f32(), count_move, narrow);
                let hit = g.hit_test(
                    (ev.position.x - bounds.origin.x).as_f32(),
                    (ev.position.y - bounds.origin.y).as_f32(),
                    count_move,
                );
                st_move.update(cx, |s, cx| {
                    if s.hovered_idx != hit {
                        s.hovered_idx = hit;
                        cx.notify();
                    }
                });
            })
            .on_hover(move |h, _, cx| {
                if !*h {
                    st_leave.update(cx, |s, cx| {
                        if s.hovered_idx.is_some() {
                            s.hovered_idx = None;
                            cx.notify();
                        }
                    });
                }
            })
            .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                focus_down.focus(window, cx);
                let bounds = st_down.read(cx).grid_bounds.get();
                let g = GridGeom::compute(bounds.size.width.as_f32(), count_down, narrow);
                let hit = g.hit_test(
                    (ev.position.x - bounds.origin.x).as_f32(),
                    (ev.position.y - bounds.origin.y).as_f32(),
                    count_down,
                );
                let next_pin = st_down.update(cx, |s, cx| {
                    let next = match hit {
                        Some(idx) if s.pinned_idx == Some(idx) => None,
                        Some(idx) => Some(idx),
                        None => None,
                    };
                    s.pinned_idx = next;
                    s.focused_idx = next;
                    cx.notify();
                    next
                });
                if let Some(cb) = &on_sel_down {
                    cb(next_pin.and_then(|i| tasks_down.get(i)), window, cx);
                }
            })
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                if count_key == 0 {
                    return;
                }
                let bounds = st_key.read(cx).grid_bounds.get();
                let g = GridGeom::compute(bounds.size.width.as_f32(), count_key, narrow);
                let key = ev.keystroke.key.as_str();
                match key {
                    "right" | "left" | "down" | "up" | "home" | "end" => {
                        cx.stop_propagation();
                        st_key.update(cx, |s, cx| {
                            let cur = s.focused_idx.or(s.pinned_idx).unwrap_or(0);
                            let next = match key {
                                "right" => (cur + 1).min(count_key - 1),
                                "left" => cur.saturating_sub(1),
                                "down" => (cur + g.cols).min(count_key - 1),
                                "up" => cur.saturating_sub(g.cols),
                                "home" => 0,
                                "end" => count_key - 1,
                                _ => cur,
                            };
                            s.focused_idx = Some(next);
                            cx.notify();
                        });
                    }
                    "enter" | "space" => {
                        cx.stop_propagation();
                        let next_pin = st_key.update(cx, |s, cx| {
                            let cur = s.focused_idx.or(s.pinned_idx).unwrap_or(0);
                            let next = if s.pinned_idx == Some(cur) {
                                None
                            } else {
                                Some(cur)
                            };
                            s.pinned_idx = next;
                            cx.notify();
                            next
                        });
                        if let Some(cb) = &on_sel_key {
                            cb(next_pin.and_then(|i| tasks_key.get(i)), window, cx);
                        }
                    }
                    "escape" => {
                        cx.stop_propagation();
                        let had = st_key.update(cx, |s, cx| {
                            let changed = s.pinned_idx.is_some()
                                || s.focused_idx.is_some()
                                || s.hovered_idx.is_some();
                            s.pinned_idx = None;
                            s.focused_idx = None;
                            s.hovered_idx = None;
                            if changed {
                                cx.notify();
                            }
                            changed
                        });
                        if had && let Some(cb) = &on_sel_key {
                            cb(None, window, cx);
                        }
                    }
                    _ => {}
                }
            })
            .child(grid_canvas)
            .test_support();

        // Floating tooltip `.ui-fog__tip`
        let tip_el: Option<AnyElement> = active_idx.and_then(|idx| {
            let task = tasks_rc.get(idx)?;
            let (pill_bg, _, pill_ink) = status_colors(task.status, &look);
            let mut meta_parts: Vec<String> = Vec::with_capacity(4);
            if let Some(ref w) = task.worker {
                meta_parts.push(w.to_string());
            }
            if let (Some(s), Some(e)) = (task.start, task.end) {
                meta_parts.push(format_duration((e - s).max(0.0)));
            } else if let Some(s) = task.start
                && matches!(task.status, FanoutStatus::Running | FanoutStatus::Retrying)
                && self.now > s
            {
                meta_parts.push(format_duration((self.now - s).max(0.0)));
            }
            if let Some(c) = task.cost {
                meta_parts.push(fmt_cost(c));
            }
            if let Some(att) = task.attempts
                && att > 1
            {
                meta_parts.push(format!("{} attempts", format_grouped(u64::from(att))));
            }
            let meta_line = if meta_parts.is_empty() {
                "Waiting for a worker".to_owned()
            } else {
                meta_parts.join(" · ")
            };

            let extra_msg: Option<(SharedString, Hsla)> = match task.status {
                FanoutStatus::Failed | FanoutStatus::Retrying => {
                    task.error.clone().map(|e| (e, look.failed_ink))
                }
                FanoutStatus::Done => task.result.clone().map(|r| (r, look.text)),
                _ => None,
            };

            let (cx_rel, cy_rel) = geom.cell_origin(idx);
            let cell_cx = panel_pad + cx_rel + geom.cell * 0.5;
            let cell_top = panel_pad + cy_rel;
            let cell_bot = cell_top + geom.cell;
            let tip_w = (panel_w - 16.0).clamp(160.0, 290.0);
            let est_h = if extra_msg.is_some() {
                86.0f32
            } else {
                62.0f32
            };
            let left = (cell_cx - tip_w * 0.5).clamp(8.0, (panel_w - tip_w - 8.0).max(8.0));
            let top = if cell_top - est_h - 8.0 >= 4.0 {
                cell_top - est_h - 8.0
            } else {
                cell_bot + 8.0
            };

            let tip_card = div()
                .id(ElementId::from((self.id.clone(), "tooltip")))
                .aria_label(task.label.clone())
                .w(px(tip_w))
                .pt(px(10.))
                .px(px(14.))
                .pb(px(11.))
                .rounded(look.tip_radius)
                .bg(look.tip_bg)
                .shadow(look.tip_shadow.clone())
                .flex()
                .flex_col()
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(13.5))
                                .line_height(px(19.))
                                .text_color(look.ink)
                                .child(task.label.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .h(px(20.))
                                .px(px(8.))
                                .rounded_full()
                                .bg(pill_bg)
                                .flex()
                                .items_center()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(pill_ink)
                                .whitespace_nowrap()
                                .child(task.status.pill_label()),
                        ),
                )
                .child(
                    div()
                        .mt(px(4.))
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .font_features(tabular_figures())
                        .text_color(look.muted)
                        .child(meta_line),
                )
                .when_some(extra_msg, |d, (msg, col)| {
                    d.child(
                        div()
                            .mt(px(4.))
                            .text_size(px(13.))
                            .line_height(px(19.))
                            .text_color(col)
                            .child(msg),
                    )
                })
                .test_support();

            Some(
                deferred(div().absolute().left(px(left)).top(px(top)).child(tip_card))
                    .with_priority(3)
                    .into_any_element(),
            )
        });

        let panel = div()
            .relative()
            .w_full()
            .p(px(panel_pad))
            .rounded(look.panel_radius)
            .bg(look.panel)
            .shadow(look.panel_shadow.clone())
            .child(grid_el)
            .when_some(tip_el, |d, t| d.child(t));

        // Footer `.ui-fog__foot`: legend + optional Retry failed button
        let make_key = |status: FanoutStatus| -> AnyElement {
            let cnt = metrics.count(status);
            let (sw_bg, sw_edge, _) = status_colors(status, &look);
            let pressed = filter == Some(status);
            let other_active = filter.is_some() && !pressed;
            let key_opacity = if other_active {
                0.50
            } else if narrow && cnt == 0 && !pressed {
                0.45
            } else {
                1.0
            };
            let st_btn = state.clone();

            div()
                .id(ElementId::from((
                    self.id.clone(),
                    format!("key-{}", status.legend_label()),
                )))
                .role(Role::Button)
                .aria_label(status.legend_label())
                .aria_toggled(if pressed {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .when(narrow, |d| d.flex_1().min_w_0())
                .h(px(28.))
                .px(px(9.))
                .rounded_full()
                .when(pressed, |d| {
                    d.bg(look.card)
                        .shadow(look.card_shadow.clone())
                        .text_color(look.ink)
                })
                .when(!pressed, |d| d.text_color(look.muted))
                .opacity(key_opacity)
                .flex()
                .items_center()
                .gap(px(7.))
                .text_size(px(13.))
                .line_height(px(18.))
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    st_btn.update(cx, |s, cx| {
                        s.filter = if s.filter == Some(status) {
                            None
                        } else {
                            Some(status)
                        };
                        cx.notify();
                    });
                })
                .child(
                    div()
                        .flex_none()
                        .w(px(9.))
                        .h(px(9.))
                        .rounded(px(3.))
                        .bg(sw_bg)
                        .border_1()
                        .border_color(sw_edge),
                )
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .font_features(tabular_figures())
                        .text_color(look.ink)
                        .whitespace_nowrap()
                        .child(format_grouped(cnt as u64)),
                )
                .child(div().whitespace_nowrap().child(status.legend_label()))
                .test_support()
                .into_any_element()
        };

        let legend_el: AnyElement = if narrow {
            div()
                .id(ElementId::from((self.id.clone(), "legend")))
                .role(Role::Group)
                .aria_label("Show only")
                .w_full()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .gap(px(4.))
                        .child(make_key(LEGEND_ORDER[0]))
                        .child(make_key(LEGEND_ORDER[1])),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .gap(px(4.))
                        .child(make_key(LEGEND_ORDER[2]))
                        .child(make_key(LEGEND_ORDER[3])),
                )
                .test_support()
                .into_any_element()
        } else {
            let mut row = div()
                .id(ElementId::from((self.id.clone(), "legend")))
                .role(Role::Group)
                .aria_label("Show only")
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(2.));
            for status in LEGEND_ORDER {
                if status == FanoutStatus::Done || metrics.count(status) > 0 {
                    row = row.child(make_key(status));
                }
            }
            row.test_support().into_any_element()
        };

        let retry_btn: Option<AnyElement> =
            self.on_retry.filter(|_| metrics.failed > 0).map(|cb| {
                let failed_ids: Vec<SharedString> = tasks_rc
                    .iter()
                    .filter(|t| t.status == FanoutStatus::Failed)
                    .map(|t| t.id.clone())
                    .collect();
                div()
                    .id(ElementId::from((self.id.clone(), "retry")))
                    .role(Role::Button)
                    .aria_label("Retry failed")
                    .ml_auto()
                    .h(px(30.))
                    .pl(px(10.))
                    .pr(px(12.))
                    .rounded_full()
                    .bg(look.card)
                    .shadow(look.card_shadow.clone())
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.failed_ink)
                    .whitespace_nowrap()
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        cb(&failed_ids, window, cx);
                    })
                    .child(retry_icon_14(look.failed_ink))
                    .child("Retry failed")
                    .test_support()
                    .into_any_element()
            });

        let foot = div()
            .w_full()
            .pt(px(8.))
            .pr(px(6.))
            .pb(px(4.))
            .pl(px(8.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(12.))
            .gap_y(px(4.))
            .child(legend_el)
            .when_some(retry_btn, |d, b| d.child(b));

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
            .child(foot)
            .test_support()
    }
}
