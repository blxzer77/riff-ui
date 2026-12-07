//! riff-uiux `RateLimitPlanner`: interactive 24-hour API token-per-minute rate
//! limit planner with smooth aggregate & selected load curves, red-hatched
//! overflow regions, measured vs. planned comparison, draggable timeline bars,
//! inline run editing, spread-out optimization, and one-click overflow fixes.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, CursorStyle, Edges, ElementId, Entity, FocusHandle,
    FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, PathBuilder, Pixels, Point,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription,
    TestSupportExt as _, Window, canvas, deferred, div, font, linear_color_stop, linear_gradient,
    point, px, relative,
};

use crate::paint::{paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    AXIS_HEIGHT, BAR_HEIGHT, BAR_TOP, CHART_HEIGHT, Look, NARROW_BP, ROW_HEIGHT, WHO_NARROW,
    WHO_WIDE, Y_CEIL_FACTOR, run_palette,
};

const MINUTES_PER_DAY: usize = 1440;
const SNAP_MINUTES: f64 = 5.0;

static RUN_SEQ: AtomicU64 = AtomicU64::new(1);

fn next_run_id() -> SharedString {
    SharedString::from(format!("run-{}", RUN_SEQ.fetch_add(1, Ordering::Relaxed)))
}

/// Which day bucket the planner is currently displaying.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PlannerDay {
    #[default]
    Weekdays,
    Weekend,
}

impl PlannerDay {
    pub fn from_str_id(id: &str) -> Option<Self> {
        match id {
            "weekdays" => Some(Self::Weekdays),
            "weekend" => Some(Self::Weekend),
            _ => None,
        }
    }
}

/// Which days a scheduled run applies to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RunDays {
    #[default]
    EveryDay,
    Weekdays,
    Weekend,
}

impl RunDays {
    pub fn from_str_id(id: &str) -> Option<Self> {
        match id {
            "every" | "everyday" | "all" => Some(Self::EveryDay),
            "weekdays" => Some(Self::Weekdays),
            "weekend" => Some(Self::Weekend),
            _ => None,
        }
    }

    pub fn matches(self, today: PlannerDay) -> bool {
        match self {
            Self::EveryDay => true,
            Self::Weekdays => today == PlannerDay::Weekdays,
            Self::Weekend => today == PlannerDay::Weekend,
        }
    }
}

/// Optional vertical checkpoint marker on the 24-hour chart.
#[derive(Clone, Debug, PartialEq)]
pub struct PlannerCheckpoint {
    /// Clock minutes from midnight (`0..1440`).
    pub at: f64,
    pub label: SharedString,
}

impl PlannerCheckpoint {
    pub fn new(at: f64, label: impl Into<SharedString>) -> Self {
        Self {
            at,
            label: label.into(),
        }
    }
}

/// One scheduled daily agent run in [`RateLimitPlanner`].
#[derive(Clone, Debug, PartialEq)]
pub struct PlannedRun {
    pub id: SharedString,
    pub name: SharedString,
    /// Start time in minutes from midnight (`0..1440`).
    pub start: f64,
    /// Peak load in tokens per minute.
    pub peak: f64,
    /// Climb duration in minutes to reach peak.
    pub rise: f64,
    /// Decay half-life in minutes after peak.
    pub half_life: f64,
    pub days: RunDays,
    pub color: Option<Hsla>,
}

impl PlannedRun {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        start: f64,
        peak: f64,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            start: start.rem_euclid(1440.0),
            peak: peak.max(0.0),
            rise: 20.0,
            half_life: 40.0,
            days: RunDays::EveryDay,
            color: None,
        }
    }

    pub fn rise(mut self, minutes: f64) -> Self {
        self.rise = minutes.max(5.0);
        self
    }

    pub fn half_life(mut self, minutes: f64) -> Self {
        self.half_life = minutes.max(5.0);
        self
    }

    pub fn days(mut self, days: RunDays) -> Self {
        self.days = days;
        self
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

/// Evaluates one run's load curve at elapsed minutes `t >= 0` scaled by `scale`.
///
/// Exact upstream curve:
/// - `0 <= t < rise`: `peak * u^2 * (3 - 2u)` with `u = t / rise`
/// - `t >= rise`: `peak * 0.5 ^ ((sqrt(dt^2 + 784) - 28) / half_life)` where `dt = t - rise`
pub fn run_curve(run: &PlannedRun, elapsed_min: f64, peak_scale: f64) -> f64 {
    if elapsed_min < 0.0 || !elapsed_min.is_finite() {
        return 0.0;
    }
    let rise = run.rise.max(1.0);
    let half_life = run.half_life.max(1.0);
    if elapsed_min < rise {
        let u = elapsed_min / rise;
        peak_scale * u * u * (3.0 - 2.0 * u)
    } else {
        let dt = elapsed_min - rise;
        let eff = (dt * dt + 784.0).sqrt() - 28.0;
        peak_scale * 0.5_f64.powf(eff / half_life)
    }
}

/// Active bar span in minutes matching upstream `re(run)`: starts at `rise` and
/// advances by `5` while the unit curve stays above `0.12`.
pub fn run_span(run: &PlannedRun) -> f64 {
    let mut t = run.rise.max(5.0);
    while t < 1440.0 && run_curve(run, t, 1.0) > 0.12 {
        t += 5.0;
    }
    t.clamp(15.0, 1440.0)
}

/// Minute-by-minute aggregate planned token-per-minute load over the 24-hour
/// window starting at `start_hour` (length `1440`).
pub fn planned_load(runs: &[PlannedRun], start_hour: u8, today: PlannerDay) -> Vec<f64> {
    let origin = f64::from(start_hour % 24) * 60.0;
    let mut total = vec![0.0f64; MINUTES_PER_DAY];
    for run in runs {
        if !run.days.matches(today) {
            continue;
        }
        let s = (run.start - origin).rem_euclid(1440.0);
        let peak = if run.peak.is_finite() && run.peak > 0.0 {
            run.peak
        } else {
            0.0
        };
        if peak <= 0.0 {
            continue;
        }
        for (m, slot) in total.iter_mut().enumerate() {
            let t = m as f64 - s;
            if t >= 0.0 {
                *slot += run_curve(run, t, peak);
            }
        }
    }
    total
}

/// Formats clock minutes from midnight as `"HH:MM"`.
pub fn format_minutes(mins: f64) -> String {
    let total = (mins.round() as i64).rem_euclid(1440);
    format!("{:02}:{:02}", total / 60, total % 60)
}

/// Formats token counts and rates matching upstream `d(val)`:
/// `>= 1e7` -> `"12M"`, `>= 1e6` -> `"1.5M"`, `>= 1e3` -> `"82k"`, else `"450"`.
pub fn format_tokens(val: f64) -> String {
    if !val.is_finite() || val <= 0.0 {
        return "0".to_owned();
    }
    if val >= 1e7 {
        format!("{}M", (val / 1e6).round() as u64)
    } else if val >= 1e6 {
        let s = format!("{:.1}", val / 1e6);
        format!("{}M", s.strip_suffix(".0").unwrap_or(&s))
    } else if val >= 1e3 {
        format!("{}k", (val / 1e3).round() as u64)
    } else {
        format!("{}", val.round() as u64)
    }
}

/// Deterministic horizontally symmetric 3×3 pixel mark for an agent run id (`g(id)`).
pub fn pixel_mark_grid(id: &str) -> [[bool; 3]; 3] {
    let mut h: u32 = 2_166_136_261;
    for unit in id.encode_utf16() {
        h ^= u32::from(unit);
        h = h.wrapping_mul(16_777_619);
    }
    let mut grid = [[false; 3]; 3];
    let mut lit = 0usize;
    for (r, row) in grid.iter_mut().enumerate() {
        for (c, cell) in row.iter_mut().enumerate().take(2) {
            let bit = ((h >> (r * 2 + c)) & 1) == 1;
            *cell = bit;
            if bit {
                lit += 1;
            }
        }
        row[2] = row[0];
    }
    if lit < 2 {
        grid[0][1] = true;
        grid[1][0] = true;
        grid[1][2] = true;
        grid[2][1] = true;
    }
    grid
}

fn rel_minute(clock_min: f64, origin: f64) -> f64 {
    (clock_min - origin).rem_euclid(1440.0)
}

fn snap5(val: f64) -> f64 {
    (val / SNAP_MINUTES).round() * SNAP_MINUTES
}

fn clamp_rel_start(rel: f64, span: f64, min_rel: f64) -> f64 {
    let max_rel = (1440.0 - span.min(1380.0)).max(min_rel);
    snap5(rel).clamp(min_rel, max_rel)
}

/// Optimizes start times of movable runs to lower the peak aggregate rate.
pub fn spread_out_runs(
    runs: &[PlannedRun],
    start_hour: u8,
    today: PlannerDay,
    now: Option<f64>,
) -> Vec<PlannedRun> {
    let origin = f64::from(start_hour % 24) * 60.0;
    let now_rel = now.map(|n| rel_minute(n, origin));
    let mut out = runs.to_vec();

    // Separate fixed (inactive or already started) vs movable indices
    let mut fixed_load = vec![0.0f64; MINUTES_PER_DAY];
    let mut movable: Vec<usize> = Vec::new();
    for (idx, run) in out.iter().enumerate() {
        if !run.days.matches(today) {
            continue;
        }
        let s = rel_minute(run.start, origin);
        let locked = now_rel.is_some_and(|nr| s < nr);
        if locked {
            for (m, slot) in fixed_load.iter_mut().enumerate() {
                let t = m as f64 - s;
                if t >= 0.0 {
                    *slot += run_curve(run, t, run.peak);
                }
            }
        } else {
            movable.push(idx);
        }
    }

    // Place highest-peak runs first for best spreading
    movable.sort_by(|&a, &b| {
        out[b]
            .peak
            .partial_cmp(&out[a].peak)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let min_rel = now_rel.map(|n| (n / 15.0).ceil() * 15.0).unwrap_or(0.0);
    for idx in movable {
        let run = &out[idx];
        let orig_rel = rel_minute(run.start, origin);
        let span = run_span(run);
        let max_rel = (1440.0 - span).max(min_rel);

        let mut best_rel = orig_rel.clamp(min_rel, max_rel);
        let mut best_peak = f64::INFINITY;
        let mut best_dist = f64::INFINITY;

        let mut cand = min_rel;
        while cand <= max_rel + 0.1 {
            let mut trial_peak = 0.0f64;
            for (m, &base) in fixed_load.iter().enumerate() {
                let t = m as f64 - cand;
                let v = if t >= 0.0 {
                    base + run_curve(run, t, run.peak)
                } else {
                    base
                };
                if v > trial_peak {
                    trial_peak = v;
                }
            }
            let dist = (cand - orig_rel).abs();
            if trial_peak < best_peak - 1.0
                || ((trial_peak - best_peak).abs() <= 1.0 && dist < best_dist)
            {
                best_peak = trial_peak;
                best_dist = dist;
                best_rel = cand;
            }
            cand += 15.0;
        }

        out[idx].start = (origin + best_rel).rem_euclid(1440.0);
        for (m, slot) in fixed_load.iter_mut().enumerate() {
            let t = m as f64 - best_rel;
            if t >= 0.0 {
                *slot += run_curve(&out[idx], t, out[idx].peak);
            }
        }
    }

    out
}

/// Finds a single-run move suggestion that eliminates or minimizes an over-limit peak.
pub(crate) fn find_move_suggestion(
    runs: &[PlannedRun],
    selected_id: Option<&SharedString>,
    limit: f64,
    start_hour: u8,
    today: PlannerDay,
    now: Option<f64>,
) -> Option<(SharedString, SharedString, f64)> {
    let origin = f64::from(start_hour % 24) * 60.0;
    let now_rel = now.map(|n| rel_minute(n, origin));
    let total = planned_load(runs, start_hour, today);
    let (peak_m, cur_peak) =
        total.iter().enumerate().fold(
            (0usize, 0.0f64),
            |acc, (i, &v)| {
                if v > acc.1 { (i, v) } else { acc }
            },
        );
    if cur_peak <= limit {
        return None;
    }

    let is_movable = |r: &PlannedRun| {
        if !r.days.matches(today) {
            return false;
        }
        let s = rel_minute(r.start, origin);
        !now_rel.is_some_and(|nr| s < nr)
    };

    let target_idx = selected_id
        .and_then(|sid| {
            runs.iter().position(|r| {
                &r.id == sid
                    && is_movable(r)
                    && run_curve(r, peak_m as f64 - rel_minute(r.start, origin), r.peak) > 1.0
            })
        })
        .or_else(|| {
            runs.iter()
                .enumerate()
                .filter(|(_, r)| is_movable(r))
                .max_by(|(_, a), (_, b)| {
                    let ca = run_curve(a, peak_m as f64 - rel_minute(a.start, origin), a.peak);
                    let cb = run_curve(b, peak_m as f64 - rel_minute(b.start, origin), b.peak);
                    ca.partial_cmp(&cb).unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(i, _)| i)
        })?;

    let target = &runs[target_idx];
    let orig_rel = rel_minute(target.start, origin);
    let span = run_span(target);
    let min_rel = now_rel.map(|n| (n / 15.0).ceil() * 15.0).unwrap_or(0.0);
    let max_rel = (1440.0 - span).max(min_rel);

    // Base load without target
    let mut base = total;
    for (m, slot) in base.iter_mut().enumerate() {
        let t = m as f64 - orig_rel;
        if t >= 0.0 {
            *slot = (*slot - run_curve(target, t, target.peak)).max(0.0);
        }
    }

    let mut best_under: Option<(f64, f64)> = None; // (rel, dist)
    let mut best_any = (orig_rel, cur_peak, f64::INFINITY);

    let mut cand = min_rel;
    while cand <= max_rel + 0.1 {
        let mut max_v = 0.0f64;
        for (m, &b) in base.iter().enumerate() {
            let t = m as f64 - cand;
            let v = if t >= 0.0 {
                b + run_curve(target, t, target.peak)
            } else {
                b
            };
            if v > max_v {
                max_v = v;
            }
        }
        let dist = (cand - orig_rel).abs();
        if max_v <= limit && best_under.is_none_or(|(_, bd)| dist < bd) {
            best_under = Some((cand, dist));
        }
        if max_v < best_any.1 - 1.0 || ((max_v - best_any.1).abs() <= 1.0 && dist < best_any.2) {
            best_any = (cand, max_v, dist);
        }
        cand += 15.0;
    }

    let chosen_rel = best_under
        .map(|(r, _)| r)
        .or_else(|| (best_any.1 < cur_peak - 10.0).then_some(best_any.0))?;
    let next_clock = (origin + chosen_rel).rem_euclid(1440.0);
    Some((target.id.clone(), target.name.clone(), next_clock))
}

pub type RunsChangeHandler = Rc<dyn Fn(&[PlannedRun], &mut Window, &mut App) + 'static>;

#[derive(Clone)]
struct RunDrag {
    run_id: SharedString,
    start_x: f32,
    orig_rel: f64,
    slot_w: f32,
}

struct PlannerState {
    initialized: bool,
    runs: Vec<PlannedRun>,
    selected_id: Option<SharedString>,
    editing_id: Option<SharedString>,
    hovered_row: Option<SharedString>,
    hover_minute: Option<usize>,
    drag: Option<RunDrag>,
    root_width: Cell<Pixels>,
    chart_bounds: Cell<Bounds<Pixels>>,
    slot_bounds: Cell<Bounds<Pixels>>,
    focus_map: HashMap<SharedString, FocusHandle>,
    name_input: Entity<InputState>,
    _subs: Vec<Subscription>,
}

/// Interactive daily API rate limit planner matching riff-uiux's `RateLimitPlanner`.
#[derive(IntoElement)]
pub struct RateLimitPlanner {
    id: ElementId,
    title: SharedString,
    runs: Option<Vec<PlannedRun>>,
    default_runs: Vec<PlannedRun>,
    limit: f64,
    buffer: f64,
    start_hour: u8,
    today: PlannerDay,
    checkpoint: Option<PlannerCheckpoint>,
    now: Option<f64>,
    actual: Option<Vec<f64>>,
    width: Option<Pixels>,
    on_runs_change: Option<RunsChangeHandler>,
}

impl RateLimitPlanner {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            title: "Rate limit".into(),
            runs: None,
            default_runs: Vec::new(),
            limit: 120_000.0,
            buffer: 0.85,
            start_hour: 6,
            today: PlannerDay::Weekdays,
            checkpoint: None,
            now: None,
            actual: None,
            width: None,
            on_runs_change: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Controlled runs list.
    pub fn runs(mut self, runs: impl IntoIterator<Item = PlannedRun>) -> Self {
        self.runs = Some(runs.into_iter().collect());
        self
    }

    /// Uncontrolled initial runs list.
    pub fn default_runs(mut self, runs: impl IntoIterator<Item = PlannedRun>) -> Self {
        self.default_runs = runs.into_iter().collect();
        self
    }

    pub fn limit(mut self, tokens_per_min: f64) -> Self {
        self.limit = tokens_per_min.max(1_000.0);
        self
    }

    pub fn buffer(mut self, fraction: f64) -> Self {
        self.buffer = fraction.clamp(0.1, 0.99);
        self
    }

    pub fn start_hour(mut self, hour: u8) -> Self {
        self.start_hour = hour % 24;
        self
    }

    pub fn today(mut self, today: PlannerDay) -> Self {
        self.today = today;
        self
    }

    pub fn checkpoint(mut self, checkpoint: PlannerCheckpoint) -> Self {
        self.checkpoint = Some(checkpoint);
        self
    }

    /// Current time in clock minutes from midnight (`0..1440`).
    pub fn now(mut self, minutes_from_midnight: f64) -> Self {
        self.now = Some(minutes_from_midnight.rem_euclid(1440.0));
        self
    }

    /// Measured tokens-per-minute series indexed by minute from `start_hour`.
    pub fn actual(mut self, samples: impl IntoIterator<Item = f64>) -> Self {
        self.actual = Some(samples.into_iter().collect());
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_runs_change(
        mut self,
        handler: impl Fn(&[PlannedRun], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_runs_change = Some(Rc::new(handler));
        self
    }
}

fn wave_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(13.))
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
                    let mut pb = PathBuilder::stroke(px(1.35));
                    pb.move_to(pt(1.2, 8.2));
                    pb.line_to(pt(3.4, 4.2));
                    pb.line_to(pt(6.0, 9.8));
                    pb.line_to(pt(8.6, 4.2));
                    pb.line_to(pt(11.0, 8.8));
                    pb.line_to(pt(12.8, 6.2));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn pixel_mark(id: &str, color: Hsla) -> AnyElement {
    let grid = pixel_mark_grid(id);
    div()
        .flex_none()
        .size(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let cell = b.size.width.as_f32() / 3.5;
                    let gap = (b.size.width.as_f32() - cell * 3.0) * 0.5;
                    for (r, row) in grid.iter().enumerate() {
                        for (c, &on) in row.iter().enumerate() {
                            if !on {
                                continue;
                            }
                            let x = b.origin.x + px(c as f32 * (cell + gap));
                            let y = b.origin.y + px(r as f32 * (cell + gap));
                            let rect = Bounds::new(point(x, y), gpui_kit::size(px(cell), px(cell)));
                            crate::paint::paint_rounded(rect, px(1.0), color, window);
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn paint_dashed_line(
    p0: Point<Pixels>,
    p1: Point<Pixels>,
    stroke_w: Pixels,
    dash: f32,
    gap: f32,
    color: Hsla,
    window: &mut Window,
) {
    let dx = (p1.x - p0.x).as_f32();
    let dy = (p1.y - p0.y).as_f32();
    let len = dx.hypot(dy);
    if len < 0.5 {
        return;
    }
    let ux = dx / len;
    let uy = dy / len;
    let mut d = 0.0f32;
    while d < len {
        let end = (d + dash).min(len);
        let mut pb = PathBuilder::stroke(stroke_w);
        pb.move_to(point(p0.x + px(ux * d), p0.y + px(uy * d)));
        pb.line_to(point(p0.x + px(ux * end), p0.y + px(uy * end)));
        if let Ok(p) = pb.build() {
            window.paint_path(p, color);
        }
        d += dash + gap;
    }
}

fn paint_dashed_polyline(
    pts: &[Point<Pixels>],
    stroke_w: Pixels,
    dash: f32,
    gap: f32,
    color: Hsla,
    window: &mut Window,
) {
    if pts.len() < 2 {
        return;
    }
    let cycle = dash + gap;
    let mut phase = 0.0f32;
    for pair in pts.windows(2) {
        let (p0, p1) = (pair[0], pair[1]);
        let dx = (p1.x - p0.x).as_f32();
        let dy = (p1.y - p0.y).as_f32();
        let len = dx.hypot(dy);
        if len < 0.25 {
            continue;
        }
        let ux = dx / len;
        let uy = dy / len;
        let mut d = 0.0f32;
        while d < len {
            let in_cycle = phase % cycle;
            if in_cycle < dash {
                let seg_end = (d + (dash - in_cycle)).min(len);
                let mut pb = PathBuilder::stroke(stroke_w);
                pb.move_to(point(p0.x + px(ux * d), p0.y + px(uy * d)));
                pb.line_to(point(p0.x + px(ux * seg_end), p0.y + px(uy * seg_end)));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color);
                }
                phase += seg_end - d;
                d = seg_end;
            } else {
                let skip = (cycle - in_cycle).min(len - d);
                phase += skip;
                d += skip;
            }
        }
    }
}

fn commit_runs(
    state: &Entity<PlannerState>,
    controlled: bool,
    on_change: &Option<RunsChangeHandler>,
    next: Vec<PlannedRun>,
    window: &mut Window,
    cx: &mut App,
) {
    if !controlled {
        let inner = next.clone();
        state.update(cx, |s, cx| {
            s.runs = inner;
            cx.notify();
        });
    }
    if let Some(cb) = on_change {
        cb(&next, window, cx);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_edit_popover(
    root_id: &ElementId,
    run: &PlannedRun,
    runs_all: &[PlannedRun],
    controlled: bool,
    start_hour: u8,
    now: Option<f64>,
    state: &Entity<PlannerState>,
    name_input: &Entity<InputState>,
    look: &Look,
    tnum_font: &gpui_kit::Font,
    on_change: &Option<RunsChangeHandler>,
) -> AnyElement {
    let origin = f64::from(start_hour % 24) * 60.0;
    let min_rel = now.map(|n| rel_minute(n, origin)).unwrap_or(0.0);

    type ActionCb = Rc<dyn Fn(&mut Window, &mut App)>;
    let stepper =
        |id_sfx: &str, label: &str, val_str: String, on_dec: ActionCb, on_inc: ActionCb| {
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(look.muted)
                        .child(label.to_owned()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(
                            div()
                                .id(ElementId::from((root_id.clone(), format!("{id_sfx}-dec"))))
                                .role(Role::Button)
                                .aria_label(format!("Decrease {label}"))
                                .test_support()
                                .size(px(22.))
                                .rounded(px(6.))
                                .bg(look.subtle)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(13.))
                                .text_color(look.ink)
                                .cursor(CursorStyle::PointingHand)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    on_dec(window, cx);
                                })
                                .child("−"),
                        )
                        .child(
                            div()
                                .min_w(px(54.))
                                .text_center()
                                .font(tnum_font.clone())
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(val_str),
                        )
                        .child(
                            div()
                                .id(ElementId::from((root_id.clone(), format!("{id_sfx}-inc"))))
                                .role(Role::Button)
                                .aria_label(format!("Increase {label}"))
                                .test_support()
                                .size(px(22.))
                                .rounded(px(6.))
                                .bg(look.subtle)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(13.))
                                .text_color(look.ink)
                                .cursor(CursorStyle::PointingHand)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    on_inc(window, cx);
                                })
                                .child("+"),
                        ),
                )
        };

    let make_mut = |mutate: Rc<dyn Fn(&mut PlannedRun)>| -> ActionCb {
        let st = state.clone();
        let cb = on_change.clone();
        let rid = run.id.clone();
        let base = runs_all.to_vec();
        Rc::new(move |window, cx| {
            let mut next = if controlled {
                base.clone()
            } else {
                st.read(cx).runs.clone()
            };
            if let Some(r) = next.iter_mut().find(|r| r.id == rid) {
                mutate(r);
            }
            commit_runs(&st, controlled, &cb, next, window, cx);
        })
    };

    let span = run_span(run);
    let dec_start = make_mut(Rc::new(move |r| {
        let rel = clamp_rel_start(rel_minute(r.start, origin) - 15.0, span, min_rel);
        r.start = (origin + rel).rem_euclid(1440.0);
    }));
    let inc_start = make_mut(Rc::new(move |r| {
        let rel = clamp_rel_start(rel_minute(r.start, origin) + 15.0, span, min_rel);
        r.start = (origin + rel).rem_euclid(1440.0);
    }));
    let dec_peak = make_mut(Rc::new(|r| {
        r.peak = (r.peak - 10_000.0).max(5_000.0);
    }));
    let inc_peak = make_mut(Rc::new(|r| {
        r.peak = (r.peak + 10_000.0).min(500_000.0);
    }));
    let dec_rise = make_mut(Rc::new(|r| {
        r.rise = (r.rise - 5.0).max(5.0);
    }));
    let inc_rise = make_mut(Rc::new(|r| {
        r.rise = (r.rise + 5.0).min(180.0);
    }));
    let dec_hl = make_mut(Rc::new(|r| {
        r.half_life = (r.half_life - 10.0).max(10.0);
    }));
    let inc_hl = make_mut(Rc::new(|r| {
        r.half_life = (r.half_life + 10.0).min(240.0);
    }));

    let st_done = state.clone();

    div()
        .id(ElementId::from((root_id.clone(), "edit-pop")))
        .role(Role::Dialog)
        .aria_label(format!("Edit {}", run.name))
        .test_support()
        .w(px(248.))
        .p(px(12.))
        .rounded(px(12.))
        .bg(look.card)
        .border_1()
        .border_color(look.line)
        .shadow(look.popover_shadow.clone())
        .flex()
        .flex_col()
        .gap(px(8.))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(look.muted)
                        .child("Name"),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(28.))
                        .px(px(8.))
                        .rounded(px(7.))
                        .bg(look.subtle)
                        .border_1()
                        .border_color(look.line)
                        .flex()
                        .items_center()
                        .text_size(px(12.5))
                        .text_color(look.ink)
                        .child(Input::new(name_input)),
                ),
        )
        .child(stepper(
            "start",
            "Starts",
            format_minutes(run.start),
            dec_start,
            inc_start,
        ))
        .child(stepper(
            "peak",
            "Peak",
            format_tokens(run.peak),
            dec_peak,
            inc_peak,
        ))
        .child(stepper(
            "rise",
            "Climbs for",
            format!("{}m", run.rise.round() as u64),
            dec_rise,
            inc_rise,
        ))
        .child(stepper(
            "hl",
            "Halves every",
            format!("{}m", run.half_life.round() as u64),
            dec_hl,
            inc_hl,
        ))
        .child(
            div().pt(px(4.)).flex().justify_end().child(
                div()
                    .id(ElementId::from((root_id.clone(), "edit-done")))
                    .role(Role::Button)
                    .aria_label("Done editing")
                    .test_support()
                    .h(px(26.))
                    .px(px(12.))
                    .rounded(px(7.))
                    .bg(look.button)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.button_text)
                    .cursor(CursorStyle::PointingHand)
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        st_done.update(cx, |s, cx| {
                            s.editing_id = None;
                            cx.notify();
                        });
                    })
                    .child("Done"),
            ),
        )
        .into_any_element()
}

impl RenderOnce for RateLimitPlanner {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let look_init = look.clone();
        let palette = run_palette();
        let controlled = self.runs.is_some();
        let origin = f64::from(self.start_hour % 24) * 60.0;
        let now_rel = self.now.map(|n| rel_minute(n, origin));
        let limit = self.limit;
        let buffer = self.buffer;
        let today = self.today;
        let start_hour = self.start_hour;

        let state = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            |window, cx| {
                let name_input = cx.new(|cx| {
                    let mut st = InputState::new(window, cx).placeholder("Run name");
                    st.set_accessibility(
                        InputAccessibility::new(Some(Role::TextInput))
                            .with_label(Some("Run name".into()))
                            .with_value_exposed(true),
                    );
                    st.set_editor_paddings(Edges::all(px(0.)));
                    st.set_editor_style(InputEditorStyle {
                        foreground: look_init.ink,
                        muted_foreground: look_init.muted,
                        caret: look_init.ink,
                        selection: look_init.accent.opacity(0.22),
                        ..Default::default()
                    });
                    st
                });
                let sub = cx.subscribe(&name_input, |this: &mut PlannerState, inp, ev, cx| {
                    if matches!(ev, InputEvent::Change)
                        && let Some(eid) = this.editing_id.clone()
                    {
                        let val = inp.read(cx).value().to_string();
                        if let Some(r) = this.runs.iter_mut().find(|r| r.id == eid) {
                            r.name = val.into();
                            cx.notify();
                        }
                    }
                });
                PlannerState {
                    initialized: false,
                    runs: Vec::new(),
                    selected_id: None,
                    editing_id: None,
                    hovered_row: None,
                    hover_minute: None,
                    drag: None,
                    root_width: Cell::new(px(0.)),
                    chart_bounds: Cell::new(Bounds::default()),
                    slot_bounds: Cell::new(Bounds::default()),
                    focus_map: HashMap::new(),
                    name_input,
                    _subs: vec![sub],
                }
            },
        );

        state.update(cx, |s, cx| {
            if !s.initialized {
                s.initialized = true;
                s.runs = self
                    .runs
                    .clone()
                    .unwrap_or_else(|| self.default_runs.clone());
            } else if let Some(ctrl) = &self.runs {
                s.runs = ctrl.clone();
            }
            for r in &s.runs {
                s.focus_map
                    .entry(r.id.clone())
                    .or_insert_with(|| cx.focus_handle());
            }
            s.name_input.update(cx, |inp, _| {
                inp.set_editor_style(InputEditorStyle {
                    foreground: look.ink,
                    muted_foreground: look.muted,
                    caret: look.ink,
                    selection: look.accent.opacity(0.22),
                    ..Default::default()
                });
            });
        });

        let (
            runs,
            selected_id,
            editing_id,
            hovered_row,
            hover_minute,
            root_w,
            focus_map,
            name_input,
        ) = {
            let s = state.read(cx);
            (
                self.runs.clone().unwrap_or_else(|| s.runs.clone()),
                s.selected_id.clone(),
                s.editing_id.clone(),
                s.hovered_row.clone(),
                s.hover_minute,
                s.root_width.get().as_f32(),
                s.focus_map.clone(),
                s.name_input.clone(),
            )
        };

        let eff_w = self
            .width
            .map(f32::from)
            .or_else(|| (root_w > 1.0).then_some(root_w))
            .unwrap_or(680.0);
        let narrow = eff_w < NARROW_BP;
        let who_w = if narrow { WHO_NARROW } else { WHO_WIDE };

        let active_runs: Vec<(usize, &PlannedRun, Hsla)> = runs
            .iter()
            .enumerate()
            .filter(|(_, r)| r.days.matches(today))
            .enumerate()
            .map(|(slot_i, (orig_i, r))| {
                let col = r.color.unwrap_or(palette[slot_i % palette.len()]);
                (orig_i, r, col)
            })
            .collect();

        let total = planned_load(&runs, start_hour, today);
        let total_tokens: f64 = total.iter().sum();
        let (peak_m, peak_val) =
            total.iter().enumerate().fold(
                (0usize, 0.0f64),
                |acc, (i, &v)| {
                    if v > acc.1 { (i, v) } else { acc }
                },
            );
        let peak_pct = ((peak_val / limit) * 100.0).round() as u64;
        let over_limit = peak_val > limit;
        let close_limit = !over_limit && peak_val > limit * buffer;

        let over_span: Option<(usize, usize)> = if over_limit {
            total
                .iter()
                .position(|&v| v > limit)
                .zip(total.iter().rposition(|&v| v > limit))
        } else {
            None
        };

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Header
        let run_word = if active_runs.len() == 1 {
            "run"
        } else {
            "runs"
        };
        let subline = format!(
            "{} {run_word} · {} tokens · {} / min",
            active_runs.len(),
            format_tokens(total_tokens),
            format_tokens(limit),
        );

        let (badge_bg, badge_fg, badge_text) = if let Some((a, b)) = over_span {
            (
                look.warn_bg,
                look.warn_ink,
                format!(
                    "Over limit · {}–{}",
                    format_minutes(origin + a as f64),
                    format_minutes(origin + (b + 1) as f64)
                ),
            )
        } else if close_limit {
            (
                look.close_bg,
                look.close,
                format!("Close to limit · peak {peak_pct}%"),
            )
        } else {
            (
                look.ok_bg,
                look.ok,
                format!("Under limit · peak {peak_pct}%"),
            )
        };

        let can_spread = active_runs.len() >= 2;
        let st_spread = state.clone();
        let runs_spread = runs.clone();
        let cb_spread = self.on_runs_change.clone();
        let now_spread = self.now;

        let head = div()
            .w_full()
            .pt(px(16.))
            .px(px(16.))
            .flex()
            .flex_wrap()
            .items_start()
            .justify_between()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(22.))
                            .text_color(look.strong)
                            .child(self.title),
                    )
                    .child(
                        div()
                            .font(tnum_font.clone())
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .text_color(look.muted)
                            .child(subline),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .h(px(26.))
                            .px(px(10.))
                            .rounded_full()
                            .bg(badge_bg)
                            .flex()
                            .items_center()
                            .font(tnum_font.clone())
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(badge_fg)
                            .whitespace_nowrap()
                            .child(badge_text),
                    )
                    .child(
                        div()
                            .id(ElementId::from((self.id.clone(), "spread-out")))
                            .role(Role::Button)
                            .aria_label("Spread out")
                            .test_support()
                            .h(px(28.))
                            .px(px(10.))
                            .rounded(px(8.))
                            .bg(look.card)
                            .border_1()
                            .border_color(look.line)
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .when(!can_spread, |d| d.opacity(0.45))
                            .when(can_spread, |d| {
                                d.cursor(CursorStyle::PointingHand)
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(move |_, window, cx| {
                                        cx.stop_propagation();
                                        let next = spread_out_runs(
                                            &runs_spread,
                                            start_hour,
                                            today,
                                            now_spread,
                                        );
                                        commit_runs(
                                            &st_spread, controlled, &cb_spread, next, window, cx,
                                        );
                                    })
                            })
                            .child(wave_icon(look.ink))
                            .child("Spread out"),
                    ),
            );

        // Selected run curve (if any)
        let selected_curve: Option<(Hsla, Vec<f64>)> = selected_id.as_ref().and_then(|sid| {
            let (_, r, col) = active_runs.iter().find(|(_, r, _)| &r.id == sid)?;
            let s = rel_minute(r.start, origin);
            let mut vals = vec![0.0f64; MINUTES_PER_DAY];
            for (m, slot) in vals.iter_mut().enumerate() {
                let t = m as f64 - s;
                if t >= 0.0 {
                    *slot = run_curve(r, t, r.peak);
                }
            }
            Some((*col, vals))
        });

        // Chart canvas
        let y_max = limit * Y_CEIL_FACTOR;
        let y_frac = move |v: f64| -> f32 { (1.0 - (v / y_max).clamp(0.0, 1.0)) as f32 };
        let y_limit_f = y_frac(limit);
        let y_buf_f = y_frac(limit * buffer);

        let st_cb = state.clone();
        let total_draw = total.clone();
        let actual_draw = self.actual.clone();
        let sel_draw = selected_curve;
        let look_draw = look.clone();
        let cp_rel = self.checkpoint.as_ref().map(|c| rel_minute(c.at, origin));
        let hover_m = hover_minute;

        let chart_canvas = canvas(
            move |b: Bounds<Pixels>, _, cx| {
                st_cb.update(cx, |s, _| s.chart_bounds.set(b));
            },
            move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                let w = b.size.width.as_f32().max(1.0);
                let h = b.size.height.as_f32().max(1.0);
                let x_of = |m: f32| b.origin.x + px((m / 1440.0) * w);
                let y_of = |v: f64| b.origin.y + px(y_frac(v) * h);
                let base_y = b.bottom();
                let limit_y = y_of(limit);
                let buf_y = y_of(limit * buffer);

                // Vertical 3-hour gridlines
                for i in 0..=8 {
                    let x = x_of(i as f32 * 180.0);
                    let mut pb = PathBuilder::stroke(px(1.));
                    pb.move_to(point(x, b.top()));
                    pb.line_to(point(x, b.bottom()));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, look_draw.line.opacity(0.65));
                    }
                }

                // Buffer & limit dashed lines
                paint_dashed_line(
                    point(b.left(), buf_y),
                    point(b.right(), buf_y),
                    px(1.),
                    3.0,
                    4.0,
                    look_draw.hair,
                    window,
                );
                paint_dashed_line(
                    point(b.left(), limit_y),
                    point(b.right(), limit_y),
                    px(1.25),
                    4.0,
                    4.0,
                    look_draw.warn,
                    window,
                );

                // Total load area fill
                let step = 4usize;
                let mut total_pts: Vec<Point<Pixels>> =
                    Vec::with_capacity(MINUTES_PER_DAY / step + 2);
                for m in (0..MINUTES_PER_DAY).step_by(step) {
                    total_pts.push(point(x_of(m as f32), y_of(total_draw[m])));
                }
                total_pts.push(point(x_of(1439.0), y_of(total_draw[1439])));

                if total_pts.len() >= 2 {
                    let mut fill_pb = PathBuilder::fill();
                    fill_pb.move_to(point(total_pts[0].x, base_y));
                    for pt in &total_pts {
                        fill_pb.line_to(*pt);
                    }
                    fill_pb.line_to(point(total_pts.last().unwrap().x, base_y));
                    fill_pb.close();
                    if let Ok(path) = fill_pb.build() {
                        window.paint_path(
                            path,
                            linear_gradient(
                                180.,
                                linear_color_stop(look_draw.fill_gray.opacity(0.85), 0.),
                                linear_color_stop(look_draw.fill_gray.opacity(0.05), 1.),
                            ),
                        );
                    }
                }

                // Overflow regions (> limit): soft red wash + diagonal red hatching
                let mut m = 0usize;
                while m < MINUTES_PER_DAY {
                    if total_draw[m] <= limit {
                        m += 1;
                        continue;
                    }
                    let start_m = m;
                    while m < MINUTES_PER_DAY && total_draw[m] > limit {
                        m += 1;
                    }
                    let end_m = m - 1;
                    let mut ov_fill = PathBuilder::fill();
                    ov_fill.move_to(point(x_of(start_m as f32), limit_y));
                    for k in (start_m..=end_m).step_by(2) {
                        ov_fill.line_to(point(x_of(k as f32), y_of(total_draw[k])));
                    }
                    ov_fill.line_to(point(x_of(end_m as f32), y_of(total_draw[end_m])));
                    ov_fill.line_to(point(x_of(end_m as f32), limit_y));
                    ov_fill.close();
                    if let Ok(path) = ov_fill.build() {
                        window.paint_path(path, look_draw.warn.opacity(0.14));
                    }

                    // Exact curve-clipped 45-deg diagonal hatching
                    let x0 = x_of(start_m as f32).as_f32();
                    let x1 = x_of(end_m as f32).as_f32();
                    let ly = limit_y.as_f32();
                    let spacing = 7.0f32;
                    let mut hx = x0 - h;
                    while hx < x1 + h {
                        // Line y = ly - (x - hx) => x = hx + (ly - y)
                        let seg_x_start = hx.max(x0);
                        let seg_x_end = (hx + ly - b.top().as_f32()).min(x1);
                        if seg_x_end > seg_x_start {
                            let mut drawing = false;
                            let mut seg_pb = PathBuilder::stroke(px(1.));
                            let mut sx = seg_x_start;
                            while sx <= seg_x_end + 0.5 {
                                let clamped_x = sx.min(seg_x_end);
                                let sy = ly - (clamped_x - hx);
                                let frac = ((clamped_x - b.origin.x.as_f32()) / w).clamp(0.0, 1.0);
                                let mi = ((frac * 1439.0).round() as usize).min(1439);
                                let cy = y_of(total_draw[mi]).as_f32();
                                if sy >= cy && sy <= ly {
                                    if !drawing {
                                        seg_pb.move_to(point(px(clamped_x), px(sy)));
                                        drawing = true;
                                    } else {
                                        seg_pb.line_to(point(px(clamped_x), px(sy)));
                                    }
                                } else if drawing {
                                    if let Ok(p) = seg_pb.build() {
                                        window.paint_path(p, look_draw.warn.opacity(0.42));
                                    }
                                    seg_pb = PathBuilder::stroke(px(1.));
                                    drawing = false;
                                }
                                sx += 2.0;
                            }
                            if drawing && let Ok(p) = seg_pb.build() {
                                window.paint_path(p, look_draw.warn.opacity(0.42));
                            }
                        }
                        hx += spacing;
                    }
                }

                // Selected run colored fill + curve
                if let Some((sel_col, sel_vals)) = &sel_draw {
                    let mut s_pts: Vec<Point<Pixels>> =
                        Vec::with_capacity(MINUTES_PER_DAY / step + 2);
                    for m in (0..MINUTES_PER_DAY).step_by(step) {
                        s_pts.push(point(x_of(m as f32), y_of(sel_vals[m])));
                    }
                    s_pts.push(point(x_of(1439.0), y_of(sel_vals[1439])));
                    let mut sf = PathBuilder::fill();
                    sf.move_to(point(s_pts[0].x, base_y));
                    for pt in &s_pts {
                        sf.line_to(*pt);
                    }
                    sf.line_to(point(s_pts.last().unwrap().x, base_y));
                    sf.close();
                    if let Ok(path) = sf.build() {
                        window.paint_path(
                            path,
                            linear_gradient(
                                180.,
                                linear_color_stop(sel_col.opacity(0.15), 0.),
                                linear_color_stop(sel_col.opacity(0.0), 1.),
                            ),
                        );
                    }
                    let mut ss = PathBuilder::stroke(px(1.75));
                    for (i, pt) in s_pts.iter().enumerate() {
                        if i == 0 {
                            ss.move_to(*pt);
                        } else {
                            ss.line_to(*pt);
                        }
                    }
                    if let Ok(path) = ss.build() {
                        window.paint_path(path, *sel_col);
                    }
                }

                // Total planned stroke (dashed ahead of now when actual is provided)
                if let (Some(act), Some(nr)) = (&actual_draw, now_rel) {
                    let split = (nr.round() as usize).min(1439);
                    let past_pts: Vec<Point<Pixels>> = (0..=split)
                        .step_by(step)
                        .map(|m| point(x_of(m as f32), y_of(total_draw[m])))
                        .collect();
                    if past_pts.len() >= 2 {
                        let mut ps = PathBuilder::stroke(px(1.5));
                        for (i, pt) in past_pts.iter().enumerate() {
                            if i == 0 {
                                ps.move_to(*pt);
                            } else {
                                ps.line_to(*pt);
                            }
                        }
                        if let Ok(p) = ps.build() {
                            window.paint_path(p, look_draw.stroke.opacity(0.75));
                        }
                    }
                    let future_pts: Vec<Point<Pixels>> = (split..MINUTES_PER_DAY)
                        .step_by(step)
                        .map(|m| point(x_of(m as f32), y_of(total_draw[m])))
                        .collect();
                    paint_dashed_polyline(&future_pts, px(1.6), 4.0, 4.0, look_draw.stroke, window);

                    // Solid measured actual curve up to now
                    let act_end = split.min(act.len().saturating_sub(1));
                    if act_end >= 1 {
                        let mut ap = PathBuilder::stroke(px(2.0));
                        for m in (0..=act_end).step_by(step) {
                            let pt = point(x_of(m as f32), y_of(act[m]));
                            if m == 0 {
                                ap.move_to(pt);
                            } else {
                                ap.line_to(pt);
                            }
                        }
                        ap.line_to(point(x_of(act_end as f32), y_of(act[act_end])));
                        if let Ok(p) = ap.build() {
                            window.paint_path(p, look_draw.ink);
                        }
                    }
                } else {
                    let mut ts = PathBuilder::stroke(px(1.75));
                    for (i, pt) in total_pts.iter().enumerate() {
                        if i == 0 {
                            ts.move_to(*pt);
                        } else {
                            ts.line_to(*pt);
                        }
                    }
                    if let Ok(p) = ts.build() {
                        window.paint_path(p, look_draw.stroke);
                    }
                }

                // Red curve segments strictly above limit
                let mut k = 0usize;
                while k < MINUTES_PER_DAY {
                    if total_draw[k] <= limit {
                        k += 1;
                        continue;
                    }
                    let mut rp = PathBuilder::stroke(px(2.0));
                    let mut first = true;
                    while k < MINUTES_PER_DAY && total_draw[k] > limit {
                        let pt = point(x_of(k as f32), y_of(total_draw[k]));
                        if first {
                            rp.move_to(pt);
                            first = false;
                        } else {
                            rp.line_to(pt);
                        }
                        k += 2;
                    }
                    if let Ok(p) = rp.build() {
                        window.paint_path(p, look_draw.warn);
                    }
                }

                // Optional checkpoint vertical dashed line
                if let Some(cpr) = cp_rel {
                    let cx_px = x_of(cpr as f32);
                    paint_dashed_line(
                        point(cx_px, b.top()),
                        point(cx_px, b.bottom()),
                        px(1.25),
                        3.0,
                        3.0,
                        look_draw.hair,
                        window,
                    );
                }

                // Optional now vertical solid line
                if let Some(nr) = now_rel {
                    let nx = x_of(nr as f32);
                    let mut np = PathBuilder::stroke(px(1.5));
                    np.move_to(point(nx, b.top()));
                    np.line_to(point(nx, b.bottom()));
                    if let Ok(p) = np.build() {
                        window.paint_path(p, look_draw.accent);
                    }
                }

                // Peak dot
                if peak_val > 0.0 {
                    let pk = point(x_of(peak_m as f32), y_of(peak_val));
                    let dot_col = if over_limit {
                        look_draw.warn
                    } else {
                        look_draw.ink
                    };
                    paint_circle(pk, px(5.0), look_draw.card, window);
                    paint_circle(pk, px(3.25), dot_col, window);
                }

                // Hover vertical crosshair
                if let Some(hm) = hover_m {
                    let hx = x_of(hm as f32);
                    let mut hp = PathBuilder::stroke(px(1.));
                    hp.move_to(point(hx, b.top()));
                    hp.line_to(point(hx, b.bottom()));
                    if let Ok(p) = hp.build() {
                        window.paint_path(p, look_draw.hair);
                    }
                    let v = actual_draw
                        .as_ref()
                        .filter(|_| now_rel.is_some_and(|nr| (hm as f64) <= nr))
                        .and_then(|a| a.get(hm).copied())
                        .unwrap_or(total_draw[hm]);
                    let pt = point(hx, y_of(v));
                    paint_circle(pt, px(4.5), look_draw.card, window);
                    paint_circle(pt, px(3.0), look_draw.ink, window);
                }
            },
        )
        .size_full();

        let st_hm = state.clone();
        let st_hl = state.clone();

        // Top chart overlays: checkpoint flag, now flag, peak pill, hover tooltip
        let cp_flag = self.checkpoint.as_ref().map(|cp| {
            let frac = (rel_minute(cp.at, origin) / 1440.0) as f32;
            let on_left = frac > 0.75;
            let text = format!("{} {}", cp.label, format_minutes(cp.at));
            div()
                .absolute()
                .top(px(-22.))
                .when(on_left, |d| d.right(relative(1.0 - frac)).mr(px(4.)))
                .when(!on_left, |d| d.left(relative(frac)).ml(px(4.)))
                .px(px(6.))
                .py(px(1.))
                .rounded(px(5.))
                .bg(look.subtle)
                .font(tnum_font.clone())
                .text_size(px(10.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.muted)
                .whitespace_nowrap()
                .child(text)
        });

        let now_flag = self.now.map(|n| {
            let frac = (rel_minute(n, origin) / 1440.0) as f32;
            let on_left = frac > 0.78;
            let text = format!("Now {}", format_minutes(n));
            div()
                .absolute()
                .top(px(-22.))
                .when(on_left, |d| d.right(relative(1.0 - frac)).mr(px(4.)))
                .when(!on_left, |d| d.left(relative(frac)).ml(px(4.)))
                .px(px(6.))
                .py(px(1.))
                .rounded(px(5.))
                .bg(look.accent.opacity(0.14))
                .font(tnum_font.clone())
                .text_size(px(10.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.accent)
                .whitespace_nowrap()
                .child(text)
        });

        let peak_pill = (peak_val > 0.0).then(|| {
            let frac = (peak_m as f32 / 1440.0).clamp(0.05, 0.95);
            let on_left = frac > 0.62;
            let pk_top = (y_frac(peak_val) * f32::from(CHART_HEIGHT) - 24.0).max(2.0);
            let text = format!(
                "Peak {} · {}",
                format_tokens(peak_val),
                format_minutes(origin + peak_m as f64)
            );
            div()
                .absolute()
                .top(px(pk_top))
                .when(on_left, |d| d.right(relative(1.0 - frac)).mr(px(8.)))
                .when(!on_left, |d| d.left(relative(frac)).ml(px(8.)))
                .px(px(7.))
                .py(px(2.))
                .rounded_full()
                .bg(if over_limit {
                    look.warn_bg
                } else {
                    look.subtle
                })
                .font(tnum_font.clone())
                .text_size(px(11.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if over_limit { look.warn_ink } else { look.ink })
                .whitespace_nowrap()
                .child(text)
        });

        let hover_tip = hover_minute.map(|hm| {
            let is_measured = self.actual.is_some() && now_rel.is_some_and(|nr| (hm as f64) <= nr);
            let val = if is_measured {
                self.actual
                    .as_ref()
                    .and_then(|a| a.get(hm).copied())
                    .unwrap_or(total[hm])
            } else {
                total[hm]
            };
            let suffix = if is_measured { " measured" } else { "" };
            let txt = format!(
                "{} · {} / min{suffix}",
                format_minutes(origin + hm as f64),
                format_tokens(val)
            );
            let frac = (hm as f32 / 1440.0).clamp(0.04, 0.96);
            let on_left = frac > 0.6;
            deferred(
                div()
                    .absolute()
                    .top(px(6.))
                    .when(on_left, |d| d.right(relative(1.0 - frac)).mr(px(8.)))
                    .when(!on_left, |d| d.left(relative(frac)).ml(px(8.)))
                    .px(px(8.))
                    .py(px(4.))
                    .rounded(px(7.))
                    .bg(look.tip)
                    .font(tnum_font.clone())
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.tip_text)
                    .whitespace_nowrap()
                    .child(txt),
            )
            .with_priority(6)
        });

        let y_scale = div()
            .flex_none()
            .w(px(who_w))
            .h(CHART_HEIGHT)
            .relative()
            .font(tnum_font.clone())
            .text_size(px(11.))
            .line_height(px(14.))
            .child(
                div()
                    .absolute()
                    .right(px(10.))
                    .top(px((y_limit_f * f32::from(CHART_HEIGHT) - 7.0).max(0.0)))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.warn_ink)
                    .child(format_tokens(limit)),
            )
            .child(
                div()
                    .absolute()
                    .right(px(10.))
                    .top(px((y_buf_f * f32::from(CHART_HEIGHT) - 7.0).max(0.0)))
                    .text_color(look.faint)
                    .child(format_tokens(limit * buffer)),
            );

        let chart_plot = div()
            .id(ElementId::from((self.id.clone(), "chart")))
            .relative()
            .flex_1()
            .min_w_0()
            .h(CHART_HEIGHT)
            .cursor(CursorStyle::Crosshair)
            .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| {
                let b = st_hm.read(cx).chart_bounds.get();
                if b.size.width > px(0.) {
                    let frac = ((ev.position.x - b.origin.x) / b.size.width).clamp(0.0, 1.0);
                    let m = ((frac * 1439.0).round() as usize).min(1439);
                    st_hm.update(cx, |s, cx| {
                        if s.hover_minute != Some(m) {
                            s.hover_minute = Some(m);
                            cx.notify();
                        }
                    });
                }
            })
            .on_hover(move |inside, _, cx| {
                if !*inside {
                    st_hl.update(cx, |s, cx| {
                        if s.hover_minute.is_some() {
                            s.hover_minute = None;
                            cx.notify();
                        }
                    });
                }
            })
            .child(chart_canvas)
            .when_some(cp_flag, |d, f| d.child(f))
            .when_some(now_flag, |d, f| d.child(f))
            .when_some(peak_pill, |d, p| d.child(p))
            .when_some(hover_tip, |d, t| d.child(t));

        let chart_row = div()
            .w_full()
            .h(CHART_HEIGHT)
            .flex()
            .items_stretch()
            .child(y_scale)
            .child(chart_plot);

        // 3-hour axis row
        let mut axis_labels = div()
            .relative()
            .flex_1()
            .h(AXIS_HEIGHT)
            .font(tnum_font.clone())
            .text_size(px(11.))
            .line_height(AXIS_HEIGHT)
            .text_color(look.muted);
        for i in 0..8 {
            let clk = origin + (i as f64) * 180.0;
            axis_labels = axis_labels.child(
                div()
                    .absolute()
                    .top_0()
                    .left(relative(i as f32 / 8.0))
                    .whitespace_nowrap()
                    .child(format_minutes(clk)),
            );
        }
        let axis_row = div()
            .w_full()
            .h(AXIS_HEIGHT)
            .flex()
            .items_center()
            .child(div().flex_none().w(px(who_w)))
            .child(axis_labels);

        // Lanes background 3-hour gridlines
        let grid_line_col = look.line.opacity(0.65);
        let lanes_grid = div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(who_w))
            .right_0()
            .child(
                canvas(
                    |_, _, _| {},
                    move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                        let w = b.size.width.as_f32();
                        for i in 0..=8 {
                            let x = b.origin.x + px((i as f32 / 8.0) * w);
                            let mut pb = PathBuilder::stroke(px(1.));
                            pb.move_to(point(x, b.top()));
                            pb.line_to(point(x, b.bottom()));
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, grid_line_col);
                            }
                        }
                    },
                )
                .size_full(),
            );

        let mut lanes = div()
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .child(lanes_grid);

        if active_runs.is_empty() {
            lanes = lanes.child(
                div()
                    .w_full()
                    .h(px(56.))
                    .pl(px(who_w))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.))
                    .text_color(look.muted)
                    .child("No runs planned for today yet"),
            );
        } else {
            for (_orig_idx, run, color) in &active_runs {
                let s_rel = rel_minute(run.start, origin);
                let span = run_span(run);
                let left_f = (s_rel / 1440.0).clamp(0.0, 0.98) as f32;
                let width_f = ((span / 1440.0).min(1.0 - s_rel / 1440.0)).max(0.03) as f32;
                let is_sel = selected_id.as_ref() == Some(&run.id);
                let is_hov = hovered_row.as_ref() == Some(&run.id);
                let is_editing = editing_id.as_ref() == Some(&run.id);
                let is_running = now_rel.is_some_and(|nr| nr >= s_rel && nr <= s_rel + span);
                let locked = now_rel.is_some_and(|nr| s_rel < nr);

                let who_el = div()
                    .flex_none()
                    .w(px(who_w))
                    .h(ROW_HEIGHT)
                    .pl(if narrow { px(10.) } else { px(16.) })
                    .pr(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(pixel_mark(run.id.as_ref(), *color))
                    .when(!narrow, |d| {
                        d.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(12.5))
                                .font_weight(if is_sel {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .text_color(look.ink)
                                .child(run.name.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .font(tnum_font.clone())
                                .text_size(px(11.5))
                                .text_color(if is_running { look.accent } else { look.muted })
                                .child(if is_running {
                                    "Running".to_owned()
                                } else {
                                    format_minutes(run.start)
                                }),
                        )
                    });

                // Red-hatched overflow mask inside the bar where total[m] > limit
                let ov_bar_col = look.warn;
                let total_bar = total.clone();
                let bar_ov_canvas = canvas(
                    |_, _, _| {},
                    move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                        let start_i = (s_rel.round() as usize).min(1439);
                        let end_i = ((s_rel + span).round() as usize).min(1439);
                        let span_m = (end_i.saturating_sub(start_i)).max(1) as f32;
                        let bw = b.size.width.as_f32();
                        let bh = b.size.height.as_f32();

                        let mut i = start_i;
                        while i <= end_i {
                            if total_bar[i] <= limit {
                                i += 1;
                                continue;
                            }
                            let seg_a = i;
                            while i <= end_i && total_bar[i] > limit {
                                i += 1;
                            }
                            let seg_b = i - 1;
                            let x0 = b.origin.x.as_f32() + ((seg_a - start_i) as f32 / span_m) * bw;
                            let x1 = b.origin.x.as_f32()
                                + (((seg_b - start_i + 1) as f32 / span_m) * bw).min(bw);
                            let mut hx = x0 - bh;
                            while hx < x1 + bh {
                                let p0x = hx.max(x0);
                                let p1x = (hx + bh).min(x1);
                                if p1x > p0x {
                                    let p0y = b.bottom().as_f32() - (p0x - hx);
                                    let p1y = b.bottom().as_f32() - (p1x - hx);
                                    let mut pb = PathBuilder::stroke(px(1.2));
                                    pb.move_to(point(px(p0x), px(p0y)));
                                    pb.line_to(point(px(p1x), px(p1y)));
                                    if let Ok(p) = pb.build() {
                                        window.paint_path(p, ov_bar_col.opacity(0.65));
                                    }
                                }
                                hx += 6.0;
                            }
                        }
                    },
                )
                .absolute()
                .inset_0();

                let bar_fh = focus_map
                    .get(&run.id)
                    .cloned()
                    .unwrap_or_else(|| cx.focus_handle());
                let st_down = state.clone();
                let rid_down = run.id.clone();
                let fh_down = bar_fh.clone();

                let st_key = state.clone();
                let rid_key = run.id.clone();
                let runs_key = runs.clone();
                let cb_key = self.on_runs_change.clone();
                let min_rel_k = now_rel.unwrap_or(0.0);

                let bar = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("bar-{}", run.id),
                    )))
                    .role(Role::Button)
                    .aria_label(format!("{} at {}", run.name, format_minutes(run.start)))
                    .test_support()
                    .track_focus(&bar_fh)
                    .absolute()
                    .top(BAR_TOP)
                    .left(relative(left_f))
                    .w(relative(width_f))
                    .min_w(px(28.))
                    .h(BAR_HEIGHT)
                    .rounded(px(7.))
                    .overflow_hidden()
                    .bg(color.opacity(if is_sel { 0.30 } else { 0.18 }))
                    .border_1()
                    .border_color(color.opacity(if is_sel { 0.85 } else { 0.55 }))
                    .px(px(6.))
                    .flex()
                    .items_center()
                    .justify_end()
                    .cursor(if locked {
                        CursorStyle::PointingHand
                    } else {
                        CursorStyle::OpenHand
                    })
                    .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        fh_down.focus(window, cx);
                        let sw = st_down
                            .read(cx)
                            .slot_bounds
                            .get()
                            .size
                            .width
                            .as_f32()
                            .max(1.0);
                        st_down.update(cx, |s, cx| {
                            s.selected_id = Some(rid_down.clone());
                            if !locked {
                                s.drag = Some(RunDrag {
                                    run_id: rid_down.clone(),
                                    start_x: ev.position.x.as_f32(),
                                    orig_rel: s_rel,
                                    slot_w: sw,
                                });
                            }
                            cx.notify();
                        });
                    })
                    .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                        let key = ev.keystroke.key.as_str();
                        let step = if ev.keystroke.modifiers.shift {
                            60.0
                        } else {
                            15.0
                        };
                        match key {
                            "left" | "right" => {
                                if locked {
                                    return;
                                }
                                let delta = if key == "right" { step } else { -step };
                                let mut next = runs_key.clone();
                                if let Some(r) = next.iter_mut().find(|r| r.id == rid_key) {
                                    let rel = clamp_rel_start(
                                        rel_minute(r.start, origin) + delta,
                                        span,
                                        min_rel_k,
                                    );
                                    r.start = (origin + rel).rem_euclid(1440.0);
                                }
                                commit_runs(&st_key, controlled, &cb_key, next, window, cx);
                            }
                            "delete" | "backspace" => {
                                let next: Vec<PlannedRun> = runs_key
                                    .iter()
                                    .filter(|r| r.id != rid_key)
                                    .cloned()
                                    .collect();
                                commit_runs(&st_key, controlled, &cb_key, next, window, cx);
                            }
                            _ => {}
                        }
                    })
                    .child(bar_ov_canvas)
                    .child(
                        div()
                            .font(tnum_font.clone())
                            .text_size(px(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.ink)
                            .child(format_tokens(run.peak)),
                    );

                // Row tools (Edit & Remove)
                let st_edit = state.clone();
                let rid_edit = run.id.clone();
                let rname_edit = run.name.to_string();
                let ninp_edit = name_input.clone();

                let st_rem = state.clone();
                let rid_rem = run.id.clone();
                let runs_rem = runs.clone();
                let cb_rem = self.on_runs_change.clone();

                let edit_pop = is_editing.then(|| {
                    let pop = render_edit_popover(
                        &self.id,
                        run,
                        &runs,
                        controlled,
                        start_hour,
                        self.now,
                        &state,
                        &name_input,
                        &look,
                        &tnum_font,
                        &self.on_runs_change,
                    );
                    deferred(div().absolute().top_full().right_0().mt(px(4.)).child(pop))
                        .with_priority(10)
                });

                let tools = div()
                    .absolute()
                    .top(px(6.))
                    .right(px(2.))
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .when(!(is_hov || is_sel || is_editing), |d| d.opacity(0.01))
                    .child(
                        div()
                            .relative()
                            .child(
                                div()
                                    .id(ElementId::from((
                                        self.id.clone(),
                                        format!("edit-{}", run.id),
                                    )))
                                    .role(Role::Button)
                                    .aria_label(format!("Edit {}", run.name))
                                    .test_support()
                                    .size(px(22.))
                                    .rounded(px(6.))
                                    .bg(look.card)
                                    .border_1()
                                    .border_color(look.line)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(12.))
                                    .text_color(look.muted)
                                    .cursor(CursorStyle::PointingHand)
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(move |_, window, cx| {
                                        cx.stop_propagation();
                                        let opening =
                                            st_edit.read(cx).editing_id.as_ref() != Some(&rid_edit);
                                        if opening {
                                            ninp_edit.update(cx, |inp, cx| {
                                                inp.set_value(rname_edit.clone(), window, cx);
                                            });
                                        }
                                        st_edit.update(cx, |s, cx| {
                                            s.editing_id = if opening {
                                                Some(rid_edit.clone())
                                            } else {
                                                None
                                            };
                                            s.selected_id = Some(rid_edit.clone());
                                            cx.notify();
                                        });
                                    })
                                    .child("⋯"),
                            )
                            .when_some(edit_pop, |d, p| d.child(p)),
                    )
                    .child(
                        div()
                            .id(ElementId::from((
                                self.id.clone(),
                                format!("rem-{}", run.id),
                            )))
                            .role(Role::Button)
                            .aria_label(format!("Remove {}", run.name))
                            .test_support()
                            .size(px(22.))
                            .rounded(px(6.))
                            .bg(look.card)
                            .border_1()
                            .border_color(look.line)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.))
                            .text_color(look.muted)
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                let next: Vec<PlannedRun> = runs_rem
                                    .iter()
                                    .filter(|r| r.id != rid_rem)
                                    .cloned()
                                    .collect();
                                st_rem.update(cx, |s, _| {
                                    if s.selected_id.as_ref() == Some(&rid_rem) {
                                        s.selected_id = None;
                                    }
                                    if s.editing_id.as_ref() == Some(&rid_rem) {
                                        s.editing_id = None;
                                    }
                                });
                                commit_runs(&st_rem, controlled, &cb_rem, next, window, cx);
                            })
                            .child("×"),
                    );

                let st_sb = state.clone();
                let slot_probe = canvas(
                    move |b: Bounds<Pixels>, _, cx| {
                        st_sb.update(cx, |s, _| s.slot_bounds.set(b));
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0();

                let st_rh = state.clone();
                let rid_rh = run.id.clone();

                lanes = lanes.child(
                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("row-{}", run.id),
                        )))
                        .w_full()
                        .h(ROW_HEIGHT)
                        .flex()
                        .items_center()
                        .on_hover(move |inside, _, cx| {
                            st_rh.update(cx, |s, cx| {
                                let next = if *inside {
                                    Some(rid_rh.clone())
                                } else if s.hovered_row.as_ref() == Some(&rid_rh) {
                                    None
                                } else {
                                    s.hovered_row.clone()
                                };
                                if s.hovered_row != next {
                                    s.hovered_row = next;
                                    cx.notify();
                                }
                            });
                        })
                        .child(who_el)
                        .child(
                            div()
                                .relative()
                                .flex_1()
                                .min_w_0()
                                .h(ROW_HEIGHT)
                                .child(slot_probe)
                                .child(bar)
                                .child(tools),
                        ),
                );
            }
        }

        // "+ Add run" button row
        let st_add = state.clone();
        let runs_add = runs.clone();
        let cb_add = self.on_runs_change.clone();
        let min_rel_add = now_rel.map(|n| (n / 15.0).ceil() * 15.0).unwrap_or(60.0);
        lanes = lanes.child(
            div()
                .w_full()
                .h(ROW_HEIGHT)
                .pl(px(16.))
                .flex()
                .items_center()
                .child(
                    div()
                        .id(ElementId::from((self.id.clone(), "add-run")))
                        .role(Role::Button)
                        .aria_label("Add run")
                        .test_support()
                        .h(px(24.))
                        .px(px(8.))
                        .rounded(px(7.))
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.muted)
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            let id = next_run_id();
                            let num = runs_add.len() + 1;
                            let start_clk = (origin
                                + (min_rel_add + (num as f64) * 60.0).rem_euclid(1200.0))
                            .rem_euclid(1440.0);
                            let mut next = runs_add.clone();
                            next.push(
                                PlannedRun::new(
                                    id.clone(),
                                    format!("Agent run {num}"),
                                    start_clk,
                                    45_000.0,
                                )
                                .rise(20.0)
                                .half_life(40.0),
                            );
                            st_add.update(cx, |s, _| s.selected_id = Some(id));
                            commit_runs(&st_add, controlled, &cb_add, next, window, cx);
                        })
                        .child("+ Add run"),
                ),
        );

        let body = div()
            .w_full()
            .pt(px(30.))
            .pr(px(16.))
            .pb(px(4.))
            .flex()
            .flex_col()
            .child(chart_row)
            .child(axis_row)
            .child(lanes);

        // Footer verdict + optional "Move to HH:MM" fix button
        let move_fix = find_move_suggestion(
            &runs,
            selected_id.as_ref(),
            limit,
            start_hour,
            today,
            self.now,
        );

        let verdict_text = if over_limit {
            if let Some((_, ref name, _)) = move_fix {
                format!(
                    "Peak exceeds limit by {} / min — moving {name} clears the spike",
                    format_tokens(peak_val - limit)
                )
            } else {
                format!(
                    "Peak exceeds limit by {} / min",
                    format_tokens(peak_val - limit)
                )
            }
        } else if let (Some(act), Some(nr)) = (&self.actual, now_rel) {
            let cut = (nr.round() as usize)
                .min(act.len().saturating_sub(1))
                .min(1439);
            let act_sum: f64 = act[..=cut].iter().sum();
            let plan_sum: f64 = total[..=cut].iter().sum();
            if plan_sum > 1.0 {
                let diff_pct = (((act_sum - plan_sum) / plan_sum) * 100.0).round() as i64;
                if diff_pct > 2 {
                    format!("Running {diff_pct}% ahead of plan so far")
                } else if diff_pct < -2 {
                    format!("Running {}% below plan so far", diff_pct.abs())
                } else {
                    "Tracking right on plan".to_owned()
                }
            } else {
                "Tracking measured usage".to_owned()
            }
        } else if let Some(cp) = &self.checkpoint {
            let cm = (rel_minute(cp.at, origin).round() as usize).min(1439);
            let cv = total[cm];
            let cpct = ((cv / limit) * 100.0).round() as u64;
            format!(
                "{} ({}): {} / min · {cpct}% of limit",
                cp.label,
                format_minutes(cp.at),
                format_tokens(cv)
            )
        } else if active_runs.is_empty() {
            "Add a scheduled run to forecast rate limit load".to_owned()
        } else {
            "Stays under the limit all day".to_owned()
        };

        let fix_btn = move_fix.map(|(rid, _, next_clock)| {
            let hhmm = format_minutes(next_clock);
            let label = format!("Move to {hhmm}");
            let st_fix = state.clone();
            let runs_fix = runs.clone();
            let cb_fix = self.on_runs_change.clone();
            div()
                .id(ElementId::from((self.id.clone(), "fix-move")))
                .role(Role::Button)
                .aria_label(label.clone())
                .test_support()
                .flex_none()
                .h(px(28.))
                .px(px(12.))
                .rounded(px(8.))
                .bg(look.button)
                .flex()
                .items_center()
                .justify_center()
                .font(tnum_font.clone())
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.button_text)
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    let mut next = runs_fix.clone();
                    if let Some(r) = next.iter_mut().find(|r| r.id == rid) {
                        r.start = next_clock;
                    }
                    commit_runs(&st_fix, controlled, &cb_fix, next, window, cx);
                })
                .child(label)
        });

        let foot = div()
            .w_full()
            .min_h(px(48.))
            .px(px(16.))
            .py(px(10.))
            .border_t_1()
            .border_color(look.line)
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font(tnum_font)
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(if over_limit { look.ink } else { look.text })
                    .child(verdict_text),
            )
            .when_some(fix_btn, |d, b| d.child(b));

        // Root width measurement + drag move/up handlers
        let st_measure = state.clone();
        let width_probe = canvas(
            move |b: Bounds<Pixels>, window, cx| {
                let prev = st_measure.read(cx).root_width.get();
                if (prev - b.size.width).abs() > px(0.5) {
                    st_measure.update(cx, |s, _| s.root_width.set(b.size.width));
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        let st_drag_move = state.clone();
        let st_drag_up = state.clone();
        let st_bg_down = state.clone();
        let cb_drag = self.on_runs_change.clone();
        let min_rel_drag = now_rel.unwrap_or(0.0);

        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label("Rate limit planner")
            .relative()
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.w_full())
            .rounded(px(20.))
            .bg(look.card)
            .shadow(look.card_shadow)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                st_bg_down.update(cx, |s, cx| {
                    if s.editing_id.is_some() {
                        s.editing_id = None;
                        cx.notify();
                    }
                });
            })
            .on_mouse_move(move |ev: &MouseMoveEvent, window, cx| {
                let updated = st_drag_move.update(cx, |s, cx| {
                    let drag = s.drag.clone()?;
                    let dx = ev.position.x.as_f32() - drag.start_x;
                    let dmin = f64::from(dx / drag.slot_w) * 1440.0;
                    let mut next = s.runs.clone();
                    let run = next.iter_mut().find(|r| r.id == drag.run_id)?;
                    let span = run_span(run);
                    let next_rel = clamp_rel_start(drag.orig_rel + dmin, span, min_rel_drag);
                    let next_clock = (origin + next_rel).rem_euclid(1440.0);
                    if (run.start - next_clock).abs() >= 0.5 {
                        run.start = next_clock;
                        if !controlled {
                            s.runs = next.clone();
                        }
                        cx.notify();
                        Some(next)
                    } else {
                        None
                    }
                });
                if let (Some(next), Some(cb)) = (updated, &cb_drag) {
                    cb(&next, window, cx);
                }
            })
            .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, _, cx| {
                st_drag_up.update(cx, |s, cx| {
                    if s.drag.is_some() {
                        s.drag = None;
                        cx.notify();
                    }
                });
            })
            .child(width_probe)
            .child(head)
            .child(body)
            .child(foot)
    }
}
