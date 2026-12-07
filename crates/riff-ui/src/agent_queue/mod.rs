//! riff-uiux `AgentQueue`: live job queue and backpressure monitor with 4-KPI
//! header strip, wide/narrow flow diagram (queued chips + overflow well ->
//! hatched worker rails -> Done/Failed outcome bins), clickable job detail
//! popover, Pause/Resume & worker stepper controls, and a monotone cubic
//! Bezier queue-depth area chart with rate-limit bands.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, canvas, deferred, div, fill, font, linear_color_stop,
    linear_gradient, point, px, size,
};

use crate::paint::{paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    CHART_H_NARROW, CHART_H_WIDE, DEFAULT_WIDTH, Look, NARROW_FLOW_BP, NARROW_STATS_BP, POPOVER_W,
    worker_tone,
};

const DEFAULT_WINDOW_MS: i64 = 5 * 60 * 1000;
const DEFAULT_BACKPRESSURE: usize = 8;
const DEFAULT_ESTIMATE_MS: i64 = 30_000;
const DEPTH_SAMPLES: usize = 96;
const NICE_YMAX: [usize; 25] = [
    4, 6, 8, 10, 12, 16, 20, 24, 30, 40, 50, 60, 80, 100, 120, 160, 200, 300, 400, 500, 600, 800,
    1000, 1500, 2000,
];

/// Category of a [`QueueJob`], controlling tint palette and icon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JobKind {
    #[default]
    Agent,
    Llm,
    Tool,
    Human,
}

impl JobKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Agent => "Agent",
            Self::Llm => "LLM",
            Self::Tool => "Tool",
            Self::Human => "Human",
        }
    }
}

/// Queue scheduling priority for a [`QueueJob`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JobPriority {
    High,
    #[default]
    Normal,
    Low,
}

impl JobPriority {
    pub(crate) fn rank(self) -> u8 {
        match self {
            Self::High => 0,
            Self::Normal => 1,
            Self::Low => 2,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::High => "High",
            Self::Normal => "Normal",
            Self::Low => "Low",
        }
    }
}

/// Execution status of a [`QueueJob`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JobStatus {
    #[default]
    Queued,
    Running,
    Done,
    Failed,
}

impl JobStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Running => "Running",
            Self::Done => "Done",
            Self::Failed => "Failed",
        }
    }
}

/// One worker lane in [`AgentQueue`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueueWorker {
    pub id: SharedString,
    pub name: SharedString,
}

impl QueueWorker {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
        }
    }
}

/// One job tracked by [`AgentQueue`].
#[derive(Clone, Debug, PartialEq)]
pub struct QueueJob {
    pub id: SharedString,
    pub name: SharedString,
    pub kind: JobKind,
    pub detail: Option<SharedString>,
    pub status: JobStatus,
    pub priority: JobPriority,
    /// Epoch ms when job entered the queue.
    pub enqueued_at: i64,
    /// Epoch ms when job started running.
    pub started_at: Option<i64>,
    /// Epoch ms when job finished (done/failed).
    pub finished_at: Option<i64>,
    /// Estimated execution duration in ms (used when `progress` is omitted).
    pub estimate_ms: Option<i64>,
    /// Explicit progress fraction `0.0..=1.0`.
    pub progress: Option<f32>,
    /// Worker id executing this job when `status == JobStatus::Running`.
    pub worker_id: Option<SharedString>,
    /// Retry attempt number (1-based).
    pub attempt: u32,
    /// Optional error description when failed or retrying.
    pub error: Option<SharedString>,
}

impl QueueJob {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        kind: JobKind,
        status: JobStatus,
        enqueued_at: i64,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind,
            detail: None,
            status,
            priority: JobPriority::Normal,
            enqueued_at,
            started_at: None,
            finished_at: None,
            estimate_ms: None,
            progress: None,
            worker_id: None,
            attempt: 1,
            error: None,
        }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        let d = detail.into();
        self.detail = (!d.is_empty()).then_some(d);
        self
    }

    pub fn priority(mut self, priority: JobPriority) -> Self {
        self.priority = priority;
        self
    }

    pub fn started_at(mut self, ts: i64) -> Self {
        self.started_at = Some(ts);
        self
    }

    pub fn finished_at(mut self, ts: i64) -> Self {
        self.finished_at = Some(ts);
        self
    }

    pub fn estimate_ms(mut self, ms: i64) -> Self {
        self.estimate_ms = Some(ms.max(1));
        self
    }

    pub fn progress(mut self, progress: f32) -> Self {
        self.progress = Some(progress.clamp(0.0, 1.0));
        self
    }

    pub fn worker_id(mut self, worker_id: impl Into<SharedString>) -> Self {
        let w = worker_id.into();
        self.worker_id = (!w.is_empty()).then_some(w);
        self
    }

    pub fn attempt(mut self, attempt: u32) -> Self {
        self.attempt = attempt.max(1);
        self
    }

    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        let e = error.into();
        self.error = (!e.is_empty()).then_some(e);
        self
    }
}

/// Time interval during which the queue experienced rate limiting (shaded on the depth chart).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateLimitBand {
    pub start: i64,
    pub end: i64,
}

impl RateLimitBand {
    pub fn new(start: i64, end: i64) -> Self {
        Self { start, end }
    }
}

pub type PauseHandler = Rc<dyn Fn(bool, &mut Window, &mut App) + 'static>;
pub type WorkersChangeHandler = Rc<dyn Fn(usize, &mut Window, &mut App) + 'static>;
pub type JobActionHandler = Rc<dyn Fn(&QueueJob, &mut Window, &mut App) + 'static>;

/// Deterministic overrides for stories and visual snapshots.
#[derive(Clone, Debug, Default)]
pub struct AgentQueuePin {
    pub open_id: Option<SharedString>,
}

/* ---------- Pure metrics, geometry & curve math ---------- */

/// Formats wait/elapsed duration matching upstream:
/// `<10s` => `4.2s`, `<60s` => `18s`, `<60m` => `2m 05s`, else `1h 05m`.
pub fn format_wait_duration(ms: i64) -> String {
    let clamped = ms.max(0);
    if clamped < 10_000 {
        return format!("{:.1}s", clamped as f64 / 1000.0);
    }
    let total_secs = (clamped + 500) / 1000;
    if total_secs < 60 {
        return format!("{total_secs}s");
    }
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    if mins < 60 {
        return format!("{mins}m {secs:02}s");
    }
    let hrs = mins / 60;
    format!("{hrs}h {:02}m", mins % 60)
}

/// Formats the chart window duration label (`5m ago`, `90s ago`, `1h ago`).
pub fn format_window_ago(window_ms: i64) -> String {
    let secs = (window_ms.max(1000) + 500) / 1000;
    if secs < 60 {
        format!("{secs}s ago")
    } else if secs % 3600 == 0 && secs >= 3600 {
        format!("{}h ago", secs / 3600)
    } else {
        format!("{}m ago", secs / 60)
    }
}

/// Computes 95th percentile wait time across all jobs (in ms).
pub fn compute_p95_wait(jobs: &[QueueJob], now: i64) -> Option<i64> {
    if jobs.is_empty() {
        return None;
    }
    let mut waits: Vec<i64> = jobs
        .iter()
        .map(|j| {
            let end = match j.status {
                JobStatus::Queued => now,
                JobStatus::Running | JobStatus::Done | JobStatus::Failed => {
                    j.started_at.or(j.finished_at).unwrap_or(now)
                }
            };
            (end - j.enqueued_at).max(0)
        })
        .collect();
    waits.sort_unstable();
    let idx = ((waits.len() as f64 * 0.95).ceil() as usize)
        .saturating_sub(1)
        .min(waits.len() - 1);
    Some(waits[idx])
}

/// Counts jobs completed within the trailing 60s window `[now - 60_000, now]`.
pub fn compute_throughput_per_min(jobs: &[QueueJob], now: i64) -> usize {
    let since = now - 60_000;
    jobs.iter()
        .filter(|j| {
            j.status == JobStatus::Done
                && j.finished_at
                    .or(j.started_at)
                    .is_some_and(|t| t >= since && t <= now)
        })
        .count()
}

/// Sorts queued job indices by promoted front list, then priority (`High < Normal < Low`),
/// then `enqueued_at` ascending, then `id` ascending.
pub(crate) fn sort_queued_indices(
    jobs: &[QueueJob],
    promoted_front: &[SharedString],
    cancelled: &HashSet<SharedString>,
) -> Vec<usize> {
    let mut out: Vec<usize> = jobs
        .iter()
        .enumerate()
        .filter(|(_, j)| j.status == JobStatus::Queued && !cancelled.contains(&j.id))
        .map(|(i, _)| i)
        .collect();

    out.sort_by(|&a, &b| {
        let ja = &jobs[a];
        let jb = &jobs[b];
        let pa = promoted_front.iter().position(|id| id == &ja.id);
        let pb = promoted_front.iter().position(|id| id == &jb.id);
        match (pa, pb) {
            (Some(ia), Some(ib)) => return ia.cmp(&ib),
            (Some(_), None) => return std::cmp::Ordering::Less,
            (None, Some(_)) => return std::cmp::Ordering::Greater,
            (None, None) => {}
        }
        ja.priority
            .rank()
            .cmp(&jb.priority.rank())
            .then_with(|| ja.enqueued_at.cmp(&jb.enqueued_at))
            .then_with(|| ja.id.cmp(&jb.id))
    });
    out
}

/// Sweep-line queue depth across `[now - window_ms, now]` sampled at 96 intervals (97 points).
pub fn compute_depth_series(jobs: &[QueueJob], now: i64, window_ms: i64) -> Vec<usize> {
    let win = window_ms.max(1000);
    let t0 = now - win;
    let mut starts: Vec<i64> = Vec::with_capacity(jobs.len());
    let mut ends: Vec<i64> = Vec::with_capacity(jobs.len());

    for j in jobs {
        let start = j.enqueued_at;
        let end = match j.status {
            JobStatus::Queued => i64::MAX,
            JobStatus::Running | JobStatus::Done | JobStatus::Failed => {
                j.started_at.or(j.finished_at).unwrap_or(now)
            }
        };
        if end > start {
            starts.push(start);
            if end < i64::MAX {
                ends.push(end);
            }
        }
    }
    starts.sort_unstable();
    ends.sort_unstable();

    let mut samples = Vec::with_capacity(DEPTH_SAMPLES + 1);
    let mut si = 0usize;
    let mut ei = 0usize;
    let mut depth: isize = 0;

    for k in 0..=DEPTH_SAMPLES {
        let t = t0 + ((win as f64) * (k as f64) / (DEPTH_SAMPLES as f64)).round() as i64;
        while si < starts.len() && starts[si] <= t {
            depth += 1;
            si += 1;
        }
        while ei < ends.len() && ends[ei] <= t {
            depth -= 1;
            ei += 1;
        }
        samples.push(depth.max(0) as usize);
    }
    samples
}

/// Chooses the smallest nice ceiling from `NICE_YMAX` >= `max(peak*1.15, backpressure*1.2, 4)`.
pub fn choose_nice_ymax(peak: usize, backpressure: usize) -> usize {
    let target = ((peak as f32) * 1.15)
        .max((backpressure as f32) * 1.2)
        .max(4.0);
    for &v in &NICE_YMAX {
        if (v as f32) >= target {
            return v;
        }
    }
    ((target / 500.0).ceil() as usize) * 500
}

/// Computes Fritsch-Carlson monotone cubic Bezier control point pairs `(cp1, cp2)` for each segment.
pub(crate) fn monotone_cubic_controls(pts: &[(f32, f32)]) -> Vec<((f32, f32), (f32, f32))> {
    let n = pts.len();
    if n < 2 {
        return Vec::new();
    }
    let mut d = vec![0.0f32; n - 1];
    for i in 0..(n - 1) {
        let dx = (pts[i + 1].0 - pts[i].0).max(1e-5);
        d[i] = (pts[i + 1].1 - pts[i].1) / dx;
    }
    let mut m = vec![0.0f32; n];
    m[0] = d[0];
    m[n - 1] = d[n - 2];
    for i in 1..(n - 1) {
        if d[i - 1] * d[i] <= 0.0 {
            m[i] = 0.0;
        } else {
            m[i] = (d[i - 1] + d[i]) * 0.5;
        }
    }
    // Fritsch-Carlson clamping prevents overshoot
    for i in 0..(n - 1) {
        if d[i].abs() < 1e-6 {
            m[i] = 0.0;
            m[i + 1] = 0.0;
        } else {
            let a = m[i] / d[i];
            let b = m[i + 1] / d[i];
            let h = (a * a + b * b).sqrt();
            if h > 3.0 {
                let t = 3.0 / h;
                m[i] = t * a * d[i];
                m[i + 1] = t * b * d[i];
            }
        }
    }

    let mut out = Vec::with_capacity(n - 1);
    for i in 0..(n - 1) {
        let dx = (pts[i + 1].0 - pts[i].0) / 3.0;
        let cp1 = (pts[i].0 + dx, pts[i].1 + m[i] * dx);
        let cp2 = (pts[i + 1].0 - dx, pts[i + 1].1 - m[i + 1] * dx);
        out.push((cp1, cp2));
    }
    out
}

/// Exact wide/narrow geometry matching upstream `fe(width, workers.len())`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FlowGeometry {
    pub wide: bool,
    pub width: f32,
    pub q_x: f32,
    pub q_w: f32,
    pub w_x: f32,
    pub w_w: f32,
    pub rail_x: f32,
    pub b_x: f32,
    pub b_w: f32,
    pub total_h: f32,
}

pub(crate) fn flow_geometry(width: f32, worker_count: usize) -> FlowGeometry {
    let w = width.max(240.0);
    if w >= NARROW_FLOW_BP {
        let q_x = 16.0;
        let q_w = (w * 0.26).round().clamp(188.0, 236.0);
        let b_w = 92.0;
        let b_x = w - 16.0 - b_w;
        let w_x = 16.0 + q_w + 24.0;
        let w_w = (w - 32.0 - q_w - b_w - 48.0).max(160.0);
        let rail_x = (w_w * 0.4).round().clamp(112.0, 164.0);
        let workers_h = 40.0 + (worker_count.max(1) as f32) * 46.0 + 10.0;
        let total_h = workers_h.max(210.0);
        FlowGeometry {
            wide: true,
            width: w,
            q_x,
            q_w,
            w_x,
            w_w,
            rail_x,
            b_x,
            b_w,
            total_h,
        }
    } else {
        FlowGeometry {
            wide: false,
            width: w,
            q_x: 16.0,
            q_w: w - 32.0,
            w_x: 16.0,
            w_w: w - 32.0,
            rail_x: 40.0,
            b_x: 16.0,
            b_w: w - 32.0,
            total_h: 0.0,
        }
    }
}

fn worker_initials(name: &str) -> String {
    let mut out = String::new();
    for part in name.split_whitespace().take(2) {
        if let Some(ch) = part.chars().find(|c| c.is_alphanumeric()) {
            for up in ch.to_uppercase() {
                out.push(up);
            }
        }
    }
    if out.is_empty() { "W".to_owned() } else { out }
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/* ---------- Internal State ---------- */

struct QueueState {
    paused: bool,
    worker_count: usize,
    open_id: Option<SharedString>,
    promoted_front: Vec<SharedString>,
    cancelled: HashSet<SharedString>,
    root_width: Cell<Pixels>,
}

impl QueueState {
    fn new(paused: bool, worker_count: usize, open_id: Option<SharedString>) -> Self {
        Self {
            paused,
            worker_count,
            open_id,
            promoted_front: Vec::new(),
            cancelled: HashSet::new(),
            root_width: Cell::new(DEFAULT_WIDTH),
        }
    }
}

/* ---------- Component ---------- */

/// Live job queue & backpressure monitor matching riff-uiux `AgentQueue`.
#[derive(IntoElement)]
pub struct AgentQueue {
    id: ElementId,
    title: SharedString,
    name: Option<SharedString>,
    workers: Vec<QueueWorker>,
    jobs: Vec<QueueJob>,
    now: Option<i64>,
    window_ms: i64,
    backpressure: usize,
    paused: Option<bool>,
    default_paused: bool,
    rate_limited_until: Option<i64>,
    rate_limits: Vec<RateLimitBand>,
    open_id: Option<SharedString>,
    default_open_id: Option<SharedString>,
    min_workers: usize,
    max_workers: usize,
    show_pause_control: bool,
    show_worker_stepper: bool,
    width: Option<Pixels>,
    on_pause_change: Option<PauseHandler>,
    on_workers_change: Option<WorkersChangeHandler>,
    on_move_to_front: Option<JobActionHandler>,
    on_cancel: Option<JobActionHandler>,
    pin: Option<AgentQueuePin>,
}

impl AgentQueue {
    pub fn new(
        id: impl Into<ElementId>,
        workers: impl IntoIterator<Item = QueueWorker>,
        jobs: impl IntoIterator<Item = QueueJob>,
    ) -> Self {
        Self {
            id: id.into(),
            title: "Queue".into(),
            name: None,
            workers: workers.into_iter().collect(),
            jobs: jobs.into_iter().collect(),
            now: None,
            window_ms: DEFAULT_WINDOW_MS,
            backpressure: DEFAULT_BACKPRESSURE,
            paused: None,
            default_paused: false,
            rate_limited_until: None,
            rate_limits: Vec::new(),
            open_id: None,
            default_open_id: None,
            min_workers: 1,
            max_workers: 8,
            show_pause_control: false,
            show_worker_stepper: false,
            width: None,
            on_pause_change: None,
            on_workers_change: None,
            on_move_to_front: None,
            on_cancel: None,
            pin: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        let n = name.into();
        self.name = (!n.is_empty()).then_some(n);
        self
    }

    pub fn now(mut self, now_ms: i64) -> Self {
        self.now = Some(now_ms);
        self
    }

    pub fn window_ms(mut self, ms: i64) -> Self {
        self.window_ms = ms.max(10_000);
        self
    }

    pub fn backpressure(mut self, threshold: usize) -> Self {
        self.backpressure = threshold.max(1);
        self
    }

    pub fn paused(mut self, paused: bool) -> Self {
        self.paused = Some(paused);
        self
    }

    pub fn default_paused(mut self, paused: bool) -> Self {
        self.default_paused = paused;
        self
    }

    pub fn rate_limited_until(mut self, ts: i64) -> Self {
        self.rate_limited_until = Some(ts);
        self
    }

    pub fn rate_limits(mut self, bands: impl IntoIterator<Item = RateLimitBand>) -> Self {
        self.rate_limits = bands.into_iter().collect();
        self
    }

    pub fn open_id(mut self, id: impl Into<SharedString>) -> Self {
        let s = id.into();
        self.open_id = (!s.is_empty()).then_some(s);
        self
    }

    pub fn default_open_id(mut self, id: impl Into<SharedString>) -> Self {
        let s = id.into();
        self.default_open_id = (!s.is_empty()).then_some(s);
        self
    }

    pub fn worker_bounds(mut self, min: usize, max: usize) -> Self {
        self.min_workers = min.max(1);
        self.max_workers = max.max(self.min_workers);
        self
    }

    pub fn show_pause_control(mut self, show: bool) -> Self {
        self.show_pause_control = show;
        self
    }

    pub fn show_worker_stepper(mut self, show: bool) -> Self {
        self.show_worker_stepper = show;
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

    pub fn on_pause_change(
        mut self,
        handler: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.show_pause_control = true;
        self.on_pause_change = Some(Rc::new(handler));
        self
    }

    pub fn on_workers_change(
        mut self,
        handler: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.show_worker_stepper = true;
        self.on_workers_change = Some(Rc::new(handler));
        self
    }

    pub fn on_move_to_front(
        mut self,
        handler: impl Fn(&QueueJob, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_move_to_front = Some(Rc::new(handler));
        self
    }

    pub fn on_cancel(
        mut self,
        handler: impl Fn(&QueueJob, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_cancel = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: AgentQueuePin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for AgentQueue {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone().unwrap_or_default();
        let now_ms = self.now.unwrap_or_else(now_millis);

        let init_paused = self.paused.unwrap_or(self.default_paused);
        let init_workers = self.workers.len().max(1);
        let init_open = self.default_open_id.clone();

        let state: Entity<QueueState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                QueueState::new(init_paused, init_workers, init_open)
            });

        let (state_paused, state_workers, state_open, promoted_front, cancelled, measured_w) = {
            let s = state.read(cx);
            (
                s.paused,
                s.worker_count,
                s.open_id.clone(),
                s.promoted_front.clone(),
                s.cancelled.clone(),
                self.width.unwrap_or_else(|| s.root_width.get()),
            )
        };

        let is_paused = self.paused.unwrap_or(state_paused);
        let controlled_pause = self.paused.is_some();
        let open_id = pin
            .open_id
            .clone()
            .or_else(|| self.open_id.clone())
            .or(state_open);

        // Effective workers list (when uncontrolled stepper grows/shrinks)
        let active_worker_count = if self.show_worker_stepper && self.on_workers_change.is_none() {
            state_workers.clamp(self.min_workers, self.max_workers)
        } else {
            self.workers.len()
        };
        let mut workers = self.workers.clone();
        if workers.len() > active_worker_count {
            workers.truncate(active_worker_count);
        } else {
            while workers.len() < active_worker_count {
                let n = workers.len() + 1;
                workers.push(QueueWorker::new(format!("w-{n}"), format!("Worker {n}")));
            }
        }

        // Active jobs after local cancellations
        let active_jobs: Vec<QueueJob> = self
            .jobs
            .iter()
            .filter(|j| !cancelled.contains(&j.id))
            .cloned()
            .collect();

        let queued_indices = sort_queued_indices(&self.jobs, &promoted_front, &cancelled);
        let running_jobs: Vec<&QueueJob> = active_jobs
            .iter()
            .filter(|j| j.status == JobStatus::Running)
            .collect();
        let done_count = active_jobs
            .iter()
            .filter(|j| j.status == JobStatus::Done)
            .count();
        let failed_count = active_jobs
            .iter()
            .filter(|j| j.status == JobStatus::Failed)
            .count();

        let queued_count = queued_indices.len();
        let running_count = running_jobs.len();
        let throughput = compute_throughput_per_min(&active_jobs, now_ms);
        let p95_wait = compute_p95_wait(&active_jobs, now_ms);

        let rate_limit_remaining_s = self
            .rate_limited_until
            .filter(|&until| until > now_ms)
            .map(|until| ((until - now_ms) + 999) / 1000);
        let is_rate_limited = rate_limit_remaining_s.is_some();

        let inner_w = (measured_w.as_f32() - 8.0).max(240.0);
        let geom = flow_geometry(inner_w, workers.len());
        let compact_stats = inner_w < NARROW_STATS_BP;

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();
        let mut tnum_medium = tnum_font.clone();
        tnum_medium.weight = FontWeight::MEDIUM;
        let mut tnum_semi = tnum_font.clone();
        tnum_semi.weight = FontWeight::SEMIBOLD;

        // --- Header ---
        let (pill_bg, pill_edge, pill_fg, pill_dot, pill_label) =
            if let Some(secs) = rate_limit_remaining_s {
                (
                    look.warn_bg,
                    Some(look.warn_edge),
                    look.warn_fg,
                    Some(look.warn_dot),
                    format!("Rate limited · {secs}s"),
                )
            } else if is_paused {
                (look.chip, None, look.muted, None, "Paused".to_owned())
            } else if running_count > 0 || queued_count > 0 {
                (
                    look.card,
                    None,
                    look.ink,
                    Some(look.accent),
                    "Live".to_owned(),
                )
            } else {
                (look.chip, None, look.muted, None, "Idle".to_owned())
            };

        let status_pill = div()
            .flex_none()
            .h(px(22.))
            .px(px(8.))
            .rounded_full()
            .bg(pill_bg)
            .when_some(pill_edge, |d, e| d.border_1().border_color(e))
            .when(pill_edge.is_none() && pill_dot.is_some(), |d| {
                d.shadow(look.tool_shadow.clone())
            })
            .flex()
            .items_center()
            .gap(px(5.))
            .font(tnum_medium.clone())
            .text_size(px(11.5))
            .line_height(px(14.))
            .text_color(pill_fg)
            .whitespace_nowrap()
            .when_some(pill_dot, |d, col| {
                d.child(div().flex_none().size(px(6.)).rounded_full().bg(col))
            })
            .child(pill_label);

        let pause_btn = self.show_pause_control.then(|| {
            let st_p = state.clone();
            let on_p = self.on_pause_change.clone();
            let label = if is_paused { "Resume" } else { "Pause" };
            let hover_bg = look.wash;
            div()
                .id(ElementId::from((self.id.clone(), "pause-toggle")))
                .role(Role::Button)
                .aria_label(label)
                .test_support()
                .flex_none()
                .h(px(28.))
                .px(px(10.))
                .rounded(px(8.))
                .bg(look.card)
                .shadow(look.tool_shadow.clone())
                .hover(move |s| s.bg(hover_bg))
                .flex()
                .items_center()
                .gap(px(5.))
                .cursor(CursorStyle::PointingHand)
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.ink)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    let next = !is_paused;
                    if !controlled_pause {
                        st_p.update(cx, |s, cx| {
                            s.paused = next;
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &on_p {
                        cb(next, window, cx);
                    }
                })
                .child(label)
        });

        let stepper_el = self.show_worker_stepper.then(|| {
            let count = workers.len();
            let can_dec = count > self.min_workers;
            let can_inc = count < self.max_workers;
            let st_dec = state.clone();
            let st_inc = state.clone();
            let on_w_dec = self.on_workers_change.clone();
            let on_w_inc = self.on_workers_change.clone();
            let hover_bg = look.wash;

            let mut dec_btn = div()
                .id(ElementId::from((self.id.clone(), "workers-dec")))
                .role(Role::Button)
                .aria_label("Remove worker")
                .test_support()
                .w(px(24.))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.))
                .text_color(if can_dec { look.ink } else { look.faint })
                .when(can_dec, |d| {
                    d.cursor(CursorStyle::PointingHand)
                        .hover(move |s| s.bg(hover_bg))
                })
                .child("−");
            if can_dec {
                dec_btn = dec_btn
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        let next = count.saturating_sub(1);
                        st_dec.update(cx, |s, cx| {
                            s.worker_count = next;
                            cx.notify();
                        });
                        if let Some(cb) = &on_w_dec {
                            cb(next, window, cx);
                        }
                    });
            }

            let mut inc_btn = div()
                .id(ElementId::from((self.id.clone(), "workers-inc")))
                .role(Role::Button)
                .aria_label("Add worker")
                .test_support()
                .w(px(24.))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.))
                .text_color(if can_inc { look.ink } else { look.faint })
                .when(can_inc, |d| {
                    d.cursor(CursorStyle::PointingHand)
                        .hover(move |s| s.bg(hover_bg))
                })
                .child("+");
            if can_inc {
                inc_btn = inc_btn
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        let next = count + 1;
                        st_inc.update(cx, |s, cx| {
                            s.worker_count = next;
                            cx.notify();
                        });
                        if let Some(cb) = &on_w_inc {
                            cb(next, window, cx);
                        }
                    });
            }

            div()
                .flex_none()
                .h(px(28.))
                .rounded(px(8.))
                .bg(look.card)
                .shadow(look.tool_shadow.clone())
                .overflow_hidden()
                .flex()
                .items_center()
                .child(dec_btn)
                .child(
                    div()
                        .px(px(6.))
                        .font(tnum_medium.clone())
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.ink)
                        .child(count.to_string()),
                )
                .child(inc_btn)
        });

        let header = div()
            .w_full()
            .min_h(px(44.))
            .pt(px(4.))
            .pr(px(4.))
            .pb(px(8.))
            .pl(px(12.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(icon_stack(look.accent))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .line_height(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.strong)
                            .whitespace_nowrap()
                            .child(self.title.clone()),
                    )
                    .when_some(self.name.clone(), |d, name| {
                        d.child(
                            div()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .text_color(look.muted)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(name),
                        )
                    })
                    .child(status_pill),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .when_some(pause_btn, |d, b| d.child(b))
                    .when_some(stepper_el, |d, s| d.child(s)),
            );

        // --- Section 1: 4-column KPI strip ---
        let waiting_color = if queued_count > self.backpressure {
            look.warn_fg
        } else {
            look.strong
        };
        let p95_str = p95_wait
            .map(format_wait_duration)
            .unwrap_or_else(|| "—".to_owned());

        let stat_cell =
            |label: &'static str, main: String, suffix: Option<String>, main_col: Hsla| {
                div()
                    .flex_1()
                    .min_w_0()
                    .px(px(16.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .line_height(px(16.))
                            .text_color(look.muted)
                            .child(label),
                    )
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(1.))
                            .child(
                                div()
                                    .font(tnum_semi.clone())
                                    .text_size(px(19.))
                                    .line_height(px(24.))
                                    .text_color(main_col)
                                    .child(main),
                            )
                            .when_some(suffix, |d, suf| {
                                d.child(
                                    div()
                                        .font(tnum_font.clone())
                                        .text_size(px(12.5))
                                        .line_height(px(18.))
                                        .text_color(look.muted)
                                        .child(suf),
                                )
                            }),
                    )
            };

        let stats_strip: AnyElement = if compact_stats {
            div()
                .w_full()
                .py(px(12.))
                .border_b_1()
                .border_color(look.line)
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .child(stat_cell(
                            "Waiting",
                            queued_count.to_string(),
                            None,
                            waiting_color,
                        ))
                        .child(stat_cell(
                            "Running",
                            running_count.to_string(),
                            Some(format!("/{}", workers.len())),
                            look.strong,
                        )),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .child(stat_cell(
                            "Throughput",
                            throughput.to_string(),
                            Some("/min".to_owned()),
                            look.strong,
                        ))
                        .child(stat_cell("Wait p95", p95_str, None, look.strong)),
                )
                .into_any_element()
        } else {
            div()
                .w_full()
                .py(px(14.))
                .border_b_1()
                .border_color(look.line)
                .flex()
                .items_center()
                .child(stat_cell(
                    "Waiting",
                    queued_count.to_string(),
                    None,
                    waiting_color,
                ))
                .child(div().w(px(1.)).h(px(30.)).bg(look.line))
                .child(stat_cell(
                    "Running",
                    running_count.to_string(),
                    Some(format!("/{}", workers.len())),
                    look.strong,
                ))
                .child(div().w(px(1.)).h(px(30.)).bg(look.line))
                .child(stat_cell(
                    "Throughput",
                    throughput.to_string(),
                    Some("/min".to_owned()),
                    look.strong,
                ))
                .child(div().w(px(1.)).h(px(30.)).bg(look.line))
                .child(stat_cell("Wait p95", p95_str, None, look.strong))
                .into_any_element()
        };

        // --- Section 2: Flow diagram ---
        let flow_el = render_flow_section(
            &self.id,
            &geom,
            &workers,
            &self.jobs,
            &queued_indices,
            &running_jobs,
            done_count,
            failed_count,
            now_ms,
            is_paused,
            is_rate_limited,
            open_id.as_ref(),
            &look,
            &tnum_font,
            &tnum_medium,
            &tnum_semi,
            state.clone(),
            self.on_move_to_front.clone(),
            self.on_cancel.clone(),
        );

        // --- Section 3: Queue depth area chart ---
        let chart_el = render_depth_chart(
            &active_jobs,
            now_ms,
            self.window_ms,
            self.backpressure,
            &self.rate_limits,
            self.rate_limited_until,
            !geom.wide,
            &look,
            &tnum_font,
        );

        let inner_card = div()
            .w_full()
            .rounded(px(16.))
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .flex()
            .flex_col()
            .child(stats_strip)
            .child(flow_el)
            .child(chart_el);

        let st_measure = state;
        let measure_overlay = canvas(
            move |b, _, cx| {
                if b.size.width > px(0.) {
                    st_measure.update(cx, |s, _| s.root_width.set(b.size.width));
                }
            },
            |_, _, _, _| {},
        )
        .size_full();

        let mut root = div()
            .id(self.id)
            .relative()
            .w_full()
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(look.ink)
            .flex()
            .flex_col();

        if let Some(w) = self.width {
            root = root.w(w);
        }

        root.child(div().absolute().inset_0().child(measure_overlay))
            .child(header)
            .child(inner_card)
    }
}

/* ---------- Flow Diagram Rendering ---------- */

#[allow(clippy::too_many_arguments)]
fn render_flow_section(
    root_id: &ElementId,
    geom: &FlowGeometry,
    workers: &[QueueWorker],
    all_jobs: &[QueueJob],
    queued_indices: &[usize],
    running_jobs: &[&QueueJob],
    done_count: usize,
    failed_count: usize,
    now_ms: i64,
    is_paused: bool,
    is_rate_limited: bool,
    open_id: Option<&SharedString>,
    look: &Look,
    tnum_font: &gpui_kit::Font,
    tnum_medium: &gpui_kit::Font,
    tnum_semi: &gpui_kit::Font,
    state: Entity<QueueState>,
    on_move_to_front: Option<JobActionHandler>,
    on_cancel: Option<JobActionHandler>,
) -> AnyElement {
    let busy_count = workers
        .iter()
        .filter(|w| {
            running_jobs
                .iter()
                .any(|j| j.worker_id.as_ref() == Some(&w.id))
        })
        .count();

    let open_job: Option<(&QueueJob, Option<usize>, Option<SharedString>)> =
        open_id.and_then(|oid| {
            let job = all_jobs.iter().find(|j| &j.id == oid)?;
            let q_pos = queued_indices
                .iter()
                .position(|&idx| all_jobs[idx].id == *oid)
                .map(|p| p + 1);
            let worker_name = job.worker_id.as_ref().and_then(|wid| {
                workers
                    .iter()
                    .find(|w| &w.id == wid)
                    .map(|w| w.name.clone())
            });
            Some((job, q_pos, worker_name))
        });

    let popover_el = open_job.map(|(job, q_pos, worker_name)| {
        render_job_popover(
            root_id,
            job,
            q_pos,
            worker_name,
            now_ms,
            is_rate_limited,
            geom,
            look,
            tnum_font,
            tnum_medium,
            state.clone(),
            on_move_to_front,
            on_cancel,
        )
    });

    if geom.wide {
        let chip_limit = 3usize;
        let top_chips = &queued_indices[..queued_indices.len().min(chip_limit)];
        let rest_queued = &queued_indices[queued_indices.len().min(chip_limit)..];

        // Connector lines canvas behind columns
        let line_col = look.line;
        let g = *geom;
        let w_count = workers.len();
        let connectors = canvas(
            |_, _, _| {},
            move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                let q_right = b.left() + px(g.q_x + g.q_w);
                let w_left = b.left() + px(g.w_x);
                let w_right = b.left() + px(g.w_x + g.w_w);
                let b_left = b.left() + px(g.b_x);
                let q_mid_y = b.top() + px(54.0);
                let done_y = b.top() + px(72.0);
                let fail_y = b.top() + px(142.0);

                for i in 0..w_count {
                    let wy = b.top() + px(40.0 + (i as f32) * 46.0 + 20.0);
                    let mut p1 = PathBuilder::stroke(px(1.));
                    p1.move_to(point(q_right, q_mid_y));
                    let cx1 = q_right + (w_left - q_right) * 0.5;
                    p1.cubic_bezier_to(point(w_left, wy), point(cx1, q_mid_y), point(cx1, wy));
                    if let Ok(path) = p1.build() {
                        window.paint_path(path, line_col);
                    }

                    let mut p2 = PathBuilder::stroke(px(1.));
                    p2.move_to(point(w_right, wy));
                    let cx2 = w_right + (b_left - w_right) * 0.5;
                    p2.cubic_bezier_to(point(b_left, done_y), point(cx2, wy), point(cx2, done_y));
                    if let Ok(path) = p2.build() {
                        window.paint_path(path, line_col);
                    }
                    if i == w_count.saturating_sub(1) {
                        let mut p3 = PathBuilder::stroke(px(1.));
                        p3.move_to(point(w_right, wy));
                        p3.cubic_bezier_to(
                            point(b_left, fail_y),
                            point(cx2, wy),
                            point(cx2, fail_y),
                        );
                        if let Ok(path) = p3.build() {
                            window.paint_path(path, line_col);
                        }
                    }
                }
            },
        )
        .size_full();

        let mut flow = div()
            .relative()
            .w_full()
            .h(px(geom.total_h))
            .border_b_1()
            .border_color(look.line)
            .child(div().absolute().inset_0().child(connectors));

        // Queue column header
        flow = flow.child(
            div()
                .absolute()
                .left(px(geom.q_x))
                .top(px(14.))
                .w(px(geom.q_w))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.muted)
                .child("Queue")
                .child(
                    div()
                        .font(tnum_medium.clone())
                        .text_color(look.ink)
                        .child(queued_indices.len().to_string()),
                ),
        );

        if queued_indices.is_empty() {
            flow = flow.child(
                div()
                    .absolute()
                    .left(px(geom.q_x))
                    .top(px(40.))
                    .w(px(geom.q_w))
                    .h(px(72.))
                    .rounded(px(12.))
                    .bg(look.well)
                    .border_1()
                    .border_color(look.line)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .text_color(look.muted)
                    .child("Nothing waiting"),
            );
        } else {
            for (slot_i, &job_idx) in top_chips.iter().enumerate() {
                let job = &all_jobs[job_idx];
                flow = flow.child(
                    div()
                        .absolute()
                        .left(px(geom.q_x))
                        .top(px(40.0 + (slot_i as f32) * 32.0))
                        .w(px(geom.q_w))
                        .h(px(28.))
                        .child(render_queued_chip(
                            root_id,
                            job,
                            open_id == Some(&job.id),
                            look,
                            state.clone(),
                        )),
                );
            }
            if !rest_queued.is_empty() {
                let well_h = (geom.total_h - 138.0 - 14.0).max(48.0);
                flow = flow.child(
                    div()
                        .absolute()
                        .left(px(geom.q_x))
                        .top(px(138.))
                        .w(px(geom.q_w))
                        .h(px(well_h))
                        .child(render_overflow_well(
                            root_id,
                            all_jobs,
                            rest_queued,
                            geom.q_w,
                            well_h,
                            look,
                            tnum_medium,
                            state.clone(),
                        )),
                );
            }
        }

        // Workers column header & slots
        flow = flow.child(
            div()
                .absolute()
                .left(px(geom.w_x))
                .top(px(14.))
                .w(px(geom.w_w))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.muted)
                .child("Workers")
                .child(
                    div()
                        .font(tnum_medium.clone())
                        .text_color(look.ink)
                        .child(format!("{busy_count}/{}", workers.len())),
                ),
        );

        for (w_i, worker) in workers.iter().enumerate() {
            let job = running_jobs
                .iter()
                .copied()
                .find(|j| j.worker_id.as_ref() == Some(&worker.id));
            flow = flow.child(
                div()
                    .absolute()
                    .left(px(geom.w_x))
                    .top(px(40.0 + (w_i as f32) * 46.0))
                    .w(px(geom.w_w))
                    .h(px(40.))
                    .child(render_worker_slot(
                        root_id,
                        worker,
                        job,
                        geom.rail_x,
                        true,
                        now_ms,
                        is_paused,
                        is_rate_limited,
                        open_id,
                        look,
                        tnum_font,
                        state.clone(),
                    )),
            );
        }

        // Right outcome bins
        flow = flow.child(
            div()
                .absolute()
                .left(px(geom.b_x))
                .top(px(40.))
                .w(px(geom.b_w))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(render_outcome_bin(true, done_count, false, look, tnum_semi))
                .child(render_outcome_bin(
                    false,
                    failed_count,
                    false,
                    look,
                    tnum_semi,
                )),
        );

        flow.when_some(popover_el, |d, pop| d.child(pop))
            .into_any_element()
    } else {
        // Narrow (<600px) stacked layout
        let top_chips = &queued_indices[..queued_indices.len().min(2)];
        let rest_queued = &queued_indices[queued_indices.len().min(2)..];

        let mut q_sec = div().w_full().flex().flex_col().gap(px(6.)).child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.muted)
                .child("Queue")
                .child(
                    div()
                        .font(tnum_medium.clone())
                        .text_color(look.ink)
                        .child(queued_indices.len().to_string()),
                ),
        );

        if queued_indices.is_empty() {
            q_sec = q_sec.child(
                div()
                    .w_full()
                    .h(px(44.))
                    .rounded(px(10.))
                    .bg(look.well)
                    .border_1()
                    .border_color(look.line)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .text_color(look.muted)
                    .child("Nothing waiting"),
            );
        } else {
            for &job_idx in top_chips {
                let job = &all_jobs[job_idx];
                q_sec = q_sec.child(div().w_full().h(px(28.)).child(render_queued_chip(
                    root_id,
                    job,
                    open_id == Some(&job.id),
                    look,
                    state.clone(),
                )));
            }
            if !rest_queued.is_empty() {
                q_sec = q_sec.child(div().w_full().h(px(44.)).child(render_overflow_well(
                    root_id,
                    all_jobs,
                    rest_queued,
                    geom.q_w,
                    44.0,
                    look,
                    tnum_medium,
                    state.clone(),
                )));
            }
        }

        let mut w_sec = div().w_full().flex().flex_col().gap(px(6.)).child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.muted)
                .child("Workers")
                .child(
                    div()
                        .font(tnum_medium.clone())
                        .text_color(look.ink)
                        .child(format!("{busy_count}/{}", workers.len())),
                ),
        );

        for worker in workers {
            let job = running_jobs
                .iter()
                .copied()
                .find(|j| j.worker_id.as_ref() == Some(&worker.id));
            w_sec = w_sec.child(div().w_full().h(px(40.)).child(render_worker_slot(
                root_id,
                worker,
                job,
                40.0,
                false,
                now_ms,
                is_paused,
                is_rate_limited,
                open_id,
                look,
                tnum_font,
                state.clone(),
            )));
        }

        let bins_row = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .child(render_outcome_bin(true, done_count, true, look, tnum_semi)),
            )
            .child(div().flex_1().child(render_outcome_bin(
                false,
                failed_count,
                true,
                look,
                tnum_semi,
            )));

        div()
            .relative()
            .w_full()
            .p(px(14.))
            .border_b_1()
            .border_color(look.line)
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(q_sec)
            .child(w_sec)
            .child(bins_row)
            .when_some(popover_el, |d, pop| d.child(pop))
            .into_any_element()
    }
}

fn render_queued_chip(
    root_id: &ElementId,
    job: &QueueJob,
    is_open: bool,
    look: &Look,
    state: Entity<QueueState>,
) -> AnyElement {
    let pal = look.kind_palette(job.kind);
    let jid = job.id.clone();
    div()
        .id(ElementId::from((root_id.clone(), format!("q-{}", job.id))))
        .role(Role::Button)
        .aria_label(job.name.clone())
        .test_support()
        .size_full()
        .px(px(8.))
        .rounded(px(8.))
        .bg(pal.bg)
        .border_1()
        .border_color(if is_open { pal.fg } else { pal.edge })
        .flex()
        .items_center()
        .gap(px(6.))
        .cursor(CursorStyle::PointingHand)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            state.update(cx, |s, cx| {
                s.open_id = if s.open_id.as_ref() == Some(&jid) {
                    None
                } else {
                    Some(jid.clone())
                };
                cx.notify();
            });
        })
        .child(icon_job_kind(job.kind, pal.fg))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.ink)
                .child(job.name.clone()),
        )
        .when(job.priority == JobPriority::High, |d| {
            d.child(
                div()
                    .flex_none()
                    .size(px(6.))
                    .rounded_full()
                    .bg(look.warn_dot),
            )
        })
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_overflow_well(
    root_id: &ElementId,
    all_jobs: &[QueueJob],
    rest: &[usize],
    width: f32,
    height: f32,
    look: &Look,
    tnum_medium: &gpui_kit::Font,
    state: Entity<QueueState>,
) -> AnyElement {
    let pad = 8.0f32;
    let pitch = 16.0f32;
    let cols = (((width - pad * 2.0 + 4.0) / pitch).floor() as usize).max(4);
    let rows = (((height - pad * 2.0 + 4.0) / pitch).floor() as usize).max(1);
    let capacity = cols * rows;
    let overflow = rest.len() > capacity;
    let shown = if overflow {
        capacity.saturating_sub(3)
    } else {
        rest.len()
    };
    let hidden = rest.len().saturating_sub(shown);

    let mut items: Vec<AnyElement> = Vec::with_capacity(shown + usize::from(overflow));
    for &idx in &rest[..shown] {
        let job = &all_jobs[idx];
        let pal = look.kind_palette(job.kind);
        let jid = job.id.clone();
        let st = state.clone();
        items.push(
            div()
                .id(ElementId::from((root_id.clone(), format!("sq-{}", job.id))))
                .role(Role::Button)
                .aria_label(job.name.clone())
                .test_support()
                .flex_none()
                .size(px(12.))
                .rounded(px(3.))
                .bg(pal.pill)
                .border_1()
                .border_color(pal.edge)
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    st.update(cx, |s, cx| {
                        s.open_id = if s.open_id.as_ref() == Some(&jid) {
                            None
                        } else {
                            Some(jid.clone())
                        };
                        cx.notify();
                    });
                })
                .into_any_element(),
        );
    }

    if overflow && hidden > 0 {
        items.push(
            div()
                .flex_none()
                .h(px(12.))
                .px(px(5.))
                .rounded(px(3.))
                .bg(look.chip)
                .flex()
                .items_center()
                .font(tnum_medium.clone())
                .text_size(px(10.))
                .line_height(px(12.))
                .text_color(look.muted)
                .child(format!("+{hidden}"))
                .into_any_element(),
        );
    }

    div()
        .size_full()
        .p(px(pad))
        .rounded(px(10.))
        .bg(look.well)
        .border_1()
        .border_color(look.line)
        .overflow_hidden()
        .flex()
        .flex_wrap()
        .content_start()
        .gap(px(4.))
        .children(items)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_worker_slot(
    root_id: &ElementId,
    worker: &QueueWorker,
    job: Option<&QueueJob>,
    rail_x: f32,
    show_name: bool,
    now_ms: i64,
    is_paused: bool,
    is_rate_limited: bool,
    open_id: Option<&SharedString>,
    look: &Look,
    tnum_font: &gpui_kit::Font,
    state: Entity<QueueState>,
) -> AnyElement {
    let (av_bg, av_fg) = worker_tone(&worker.name, look.dark);
    let hatch_col = look.line;

    let hatched_bg = canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, _, window: &mut Window, _| {
            let step = 8.0f32;
            let h = b.size.height.as_f32();
            let w = b.size.width.as_f32();
            let mut x = -h;
            while x < w + h {
                let mut pb = PathBuilder::stroke(px(1.));
                let x0 = x.max(0.0);
                let y0 = (x0 - x).clamp(0.0, h);
                let x1 = (x + h).min(w);
                let y1 = (x1 - x).clamp(0.0, h);
                if x1 > x0 {
                    pb.move_to(point(b.left() + px(x0), b.bottom() - px(y0)));
                    pb.line_to(point(b.left() + px(x1), b.bottom() - px(y1)));
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, hatch_col);
                    }
                }
                x += step;
            }
        },
    )
    .size_full();

    let rail_content: AnyElement = if let Some(j) = job {
        let pal = look.kind_palette(j.kind);
        let started = j.started_at.unwrap_or(j.enqueued_at);
        let elapsed = (now_ms - started).max(0);
        let est = j.estimate_ms.unwrap_or(DEFAULT_ESTIMATE_MS).max(1);
        let progress = j
            .progress
            .unwrap_or_else(|| (elapsed as f32 / est as f32).clamp(0.06, 0.96));
        let (bar_bg, bar_edge, fill_col, icon_col) = if is_rate_limited {
            (look.warn_bg, look.warn_edge, look.warn_edge, look.warn_fg)
        } else {
            (pal.bg, pal.edge, pal.pill, pal.fg)
        };
        let is_open = open_id == Some(&j.id);
        let jid = j.id.clone();

        let progress_canvas = canvas(
            |_, _, _| {},
            move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                let fw = b.size.width * progress;
                let mut col = fill_col;
                col.a *= 0.55;
                window.paint_quad(fill(
                    Bounds {
                        origin: b.origin,
                        size: size(fw, b.size.height),
                    },
                    col,
                ));
            },
        )
        .size_full();

        div()
            .id(ElementId::from((root_id.clone(), format!("run-{}", j.id))))
            .role(Role::Button)
            .aria_label(j.name.clone())
            .test_support()
            .relative()
            .size_full()
            .rounded(px(8.))
            .bg(bar_bg)
            .border_1()
            .border_color(if is_open { icon_col } else { bar_edge })
            .overflow_hidden()
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                state.update(cx, |s, cx| {
                    s.open_id = if s.open_id.as_ref() == Some(&jid) {
                        None
                    } else {
                        Some(jid.clone())
                    };
                    cx.notify();
                });
            })
            .child(div().absolute().inset_0().child(progress_canvas))
            .child(
                div()
                    .relative()
                    .size_full()
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(icon_job_kind(j.kind, icon_col))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(j.name.clone()),
                    )
                    .when(j.attempt > 1, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .px(px(5.))
                                .rounded(px(4.))
                                .bg(look.warn_bg)
                                .font(tnum_font.clone())
                                .text_size(px(10.5))
                                .text_color(look.warn_fg)
                                .child(format!("×{}", j.attempt)),
                        )
                    })
                    .when(j.priority == JobPriority::High, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .size(px(6.))
                                .rounded_full()
                                .bg(look.warn_dot),
                        )
                    })
                    .child(
                        div()
                            .flex_none()
                            .font(tnum_font.clone())
                            .text_size(px(11.5))
                            .line_height(px(16.))
                            .text_color(if is_rate_limited {
                                look.warn_fg
                            } else {
                                look.muted
                            })
                            .whitespace_nowrap()
                            .child(if is_rate_limited {
                                "Paused".to_owned()
                            } else {
                                format_wait_duration(elapsed)
                            }),
                    ),
            )
            .into_any_element()
    } else {
        div()
            .relative()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(11.5))
            .text_color(look.muted)
            .child(if is_paused || is_rate_limited {
                "Paused"
            } else {
                "Idle"
            })
            .into_any_element()
    };

    div()
        .size_full()
        .pl(px(8.))
        .pr(px(6.))
        .rounded(px(12.))
        .bg(look.wash)
        .flex()
        .items_center()
        .child(
            div()
                .flex_none()
                .w(px((rail_x - 8.0).max(28.0)))
                .pr(px(6.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_none()
                        .size(px(24.))
                        .rounded(px(7.))
                        .bg(av_bg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(10.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(av_fg)
                        .child(worker_initials(&worker.name)),
                )
                .when(show_name, |d| {
                    d.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(12.5))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(worker.name.clone()),
                    )
                }),
        )
        .child(
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .h(px(28.))
                .rounded(px(8.))
                .bg(look.well)
                .overflow_hidden()
                .child(div().absolute().inset_0().child(hatched_bg))
                .child(rail_content),
        )
        .into_any_element()
}

fn render_outcome_bin(
    is_done: bool,
    count: usize,
    compact_row: bool,
    look: &Look,
    tnum_semi: &gpui_kit::Font,
) -> AnyElement {
    let (badge_bg, badge_edge, badge_fg, label, count_col) = if is_done {
        (look.ok_bg, look.ok_edge, look.ok_fg, "Done", look.strong)
    } else {
        (
            look.error_bg,
            look.error_edge,
            look.error_fg,
            "Failed",
            if count > 0 { look.error_fg } else { look.muted },
        )
    };

    let badge = div()
        .flex_none()
        .size(px(20.))
        .rounded(px(6.))
        .bg(badge_bg)
        .border_1()
        .border_color(badge_edge)
        .flex()
        .items_center()
        .justify_center()
        .child(if is_done {
            icon_check(badge_fg)
        } else {
            icon_cross(badge_fg)
        });

    if compact_row {
        div()
            .w_full()
            .h(px(40.))
            .px(px(10.))
            .rounded(px(12.))
            .bg(look.well)
            .border_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(
                div().flex().items_center().gap(px(7.)).child(badge).child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.muted)
                        .child(label),
                ),
            )
            .child(
                div()
                    .font(tnum_semi.clone())
                    .text_size(px(16.))
                    .line_height(px(20.))
                    .text_color(count_col)
                    .child(count.to_string()),
            )
            .into_any_element()
    } else {
        div()
            .w_full()
            .p(px(10.))
            .rounded(px(12.))
            .bg(look.well)
            .border_1()
            .border_color(look.line)
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div().flex().items_center().gap(px(6.)).child(badge).child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.muted)
                        .child(label),
                ),
            )
            .child(
                div()
                    .font(tnum_semi.clone())
                    .text_size(px(20.))
                    .line_height(px(24.))
                    .text_color(count_col)
                    .child(count.to_string()),
            )
            .into_any_element()
    }
}

#[allow(clippy::too_many_arguments)]
fn render_job_popover(
    root_id: &ElementId,
    job: &QueueJob,
    queue_position: Option<usize>,
    worker_name: Option<SharedString>,
    now_ms: i64,
    is_rate_limited: bool,
    geom: &FlowGeometry,
    look: &Look,
    tnum_font: &gpui_kit::Font,
    tnum_medium: &gpui_kit::Font,
    state: Entity<QueueState>,
    on_move_to_front: Option<JobActionHandler>,
    on_cancel: Option<JobActionHandler>,
) -> AnyElement {
    let pal = look.kind_palette(job.kind);
    let wait_ms = match job.status {
        JobStatus::Queued => (now_ms - job.enqueued_at).max(0),
        _ => (job.started_at.or(job.finished_at).unwrap_or(now_ms) - job.enqueued_at).max(0),
    };
    let run_ms = job.started_at.map(|s| {
        let end = job.finished_at.unwrap_or(now_ms);
        (end - s).max(0)
    });

    let (st_bg, st_fg, st_lbl) = if is_rate_limited && job.status == JobStatus::Running {
        (look.warn_bg, look.warn_fg, "Rate limited")
    } else {
        match job.status {
            JobStatus::Queued => (look.chip, look.muted, job.status.label()),
            JobStatus::Running => (pal.bg, pal.fg, job.status.label()),
            JobStatus::Done => (look.ok_bg, look.ok_fg, job.status.label()),
            JobStatus::Failed => (look.error_bg, look.error_fg, job.status.label()),
        }
    };

    let stat_pair = |label: &'static str, val: String| {
        div()
            .w(px(120.))
            .flex()
            .flex_col()
            .gap(px(1.))
            .child(
                div()
                    .text_size(px(11.))
                    .line_height(px(15.))
                    .text_color(look.muted)
                    .child(label),
            )
            .child(
                div()
                    .font(tnum_medium.clone())
                    .text_size(px(12.5))
                    .line_height(px(17.))
                    .text_color(look.ink)
                    .child(val),
            )
    };

    let mut stats = div()
        .w_full()
        .flex()
        .flex_wrap()
        .gap_x(px(10.))
        .gap_y(px(8.));
    stats = stats.child(stat_pair(
        if job.status == JobStatus::Queued {
            "Waiting"
        } else {
            "Waited"
        },
        format_wait_duration(wait_ms),
    ));
    if let Some(rms) = run_ms {
        stats = stats.child(stat_pair("Running", format_wait_duration(rms)));
    }
    if let Some(pos) = queue_position {
        stats = stats.child(stat_pair("Position", format!("#{pos}")));
    }
    if let Some(wn) = worker_name {
        stats = stats.child(stat_pair("Worker", wn.to_string()));
    }
    stats = stats.child(stat_pair("Priority", job.priority.label().to_owned()));
    stats = stats.child(stat_pair("Attempt", format!("#{}", job.attempt)));

    let st_close = state.clone();
    let hover_bg = look.wash;

    let can_promote = job.status == JobStatus::Queued && queue_position.unwrap_or(1) > 1;
    let can_cancel = matches!(job.status, JobStatus::Queued | JobStatus::Running);

    let actions = (can_promote || can_cancel).then(|| {
        let mut row = div()
            .w_full()
            .pt(px(8.))
            .border_t_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .gap(px(8.));

        if can_promote {
            let st_p = state.clone();
            let job_p = job.clone();
            let cb_p = on_move_to_front;
            row = row.child(
                div()
                    .id(ElementId::from((root_id.clone(), "pop-front")))
                    .role(Role::Button)
                    .aria_label("Move to front")
                    .test_support()
                    .flex_1()
                    .h(px(30.))
                    .px(px(10.))
                    .rounded(px(8.))
                    .bg(look.wash)
                    .hover(move |s| s.bg(look.chip))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        st_p.update(cx, |s, cx| {
                            s.promoted_front.retain(|id| id != &job_p.id);
                            s.promoted_front.insert(0, job_p.id.clone());
                            cx.notify();
                        });
                        if let Some(cb) = &cb_p {
                            cb(&job_p, window, cx);
                        }
                    })
                    .child("Move to front"),
            );
        }

        if can_cancel {
            let st_c = state;
            let job_c = job.clone();
            let cb_c = on_cancel;
            let err_bg = look.error_bg;
            row = row.child(
                div()
                    .id(ElementId::from((root_id.clone(), "pop-cancel")))
                    .role(Role::Button)
                    .aria_label("Cancel job")
                    .test_support()
                    .flex_1()
                    .h(px(30.))
                    .px(px(10.))
                    .rounded(px(8.))
                    .bg(look.wash)
                    .hover(move |s| s.bg(err_bg))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.error_fg)
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        st_c.update(cx, |s, cx| {
                            s.cancelled.insert(job_c.id.clone());
                            s.open_id = None;
                            cx.notify();
                        });
                        if let Some(cb) = &cb_c {
                            cb(&job_c, window, cx);
                        }
                    })
                    .child("Cancel"),
            );
        }
        row
    });

    let left_pos = if geom.wide {
        if job.status == JobStatus::Queued {
            (geom.q_x + geom.q_w + 10.0).min((geom.width - POPOVER_W.as_f32() - 12.0).max(12.0))
        } else {
            (geom.w_x + 12.0).min((geom.width - POPOVER_W.as_f32() - 12.0).max(12.0))
        }
    } else {
        ((geom.width - POPOVER_W.as_f32()) * 0.5).max(12.0)
    };

    let pop_card = div()
        .absolute()
        .left(px(left_pos))
        .top(px(44.))
        .w(POPOVER_W)
        .p(px(14.))
        .rounded(px(16.))
        .bg(look.card)
        .border_1()
        .border_color(look.line)
        .shadow(look.pop_shadow.clone())
        .flex()
        .flex_col()
        .gap(px(10.))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .w_full()
                .flex()
                .items_start()
                .gap(px(8.))
                .child(
                    div()
                        .flex_none()
                        .size(px(26.))
                        .rounded(px(8.))
                        .bg(pal.bg)
                        .border_1()
                        .border_color(pal.edge)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon_job_kind(job.kind, pal.fg)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .line_height(px(17.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(look.ink)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(job.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .line_height(px(15.))
                                .text_color(look.muted)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(match &job.detail {
                                    Some(d) => format!("{} · {d}", job.kind.label()),
                                    None => job.kind.label().to_owned(),
                                }),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .h(px(20.))
                        .px(px(7.))
                        .rounded_full()
                        .bg(st_bg)
                        .flex()
                        .items_center()
                        .font(tnum_font.clone())
                        .text_size(px(11.))
                        .text_color(st_fg)
                        .child(st_lbl),
                )
                .child(
                    div()
                        .id(ElementId::from((root_id.clone(), "pop-close")))
                        .role(Role::Button)
                        .aria_label("Close job details")
                        .test_support()
                        .flex_none()
                        .size(px(22.))
                        .rounded(px(6.))
                        .hover(move |s| s.bg(hover_bg))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_close.update(cx, |s, cx| {
                                s.open_id = None;
                                cx.notify();
                            });
                        })
                        .child(icon_cross(look.muted)),
                ),
        )
        .child(stats)
        .when_some(job.error.clone(), |d, err| {
            d.child(
                div()
                    .w_full()
                    .p(px(8.))
                    .rounded(px(8.))
                    .bg(look.error_bg)
                    .border_1()
                    .border_color(look.error_edge)
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(look.error_fg)
                    .child(err),
            )
        })
        .when_some(actions, |d, row| d.child(row));

    deferred(pop_card).with_priority(2).into_any_element()
}

/* ---------- Queue Depth Chart Rendering ---------- */

#[allow(clippy::too_many_arguments)]
fn render_depth_chart(
    jobs: &[QueueJob],
    now_ms: i64,
    window_ms: i64,
    backpressure: usize,
    rate_limits: &[RateLimitBand],
    rate_limited_until: Option<i64>,
    narrow: bool,
    look: &Look,
    tnum_font: &gpui_kit::Font,
) -> AnyElement {
    let samples = compute_depth_series(jobs, now_ms, window_ms);
    let peak = samples.iter().copied().max().unwrap_or(0);
    let ymax = choose_nice_ymax(peak, backpressure);
    let plot_h = if narrow { CHART_H_NARROW } else { CHART_H_WIDE };

    let t0 = now_ms - window_ms;
    let mut bands: Vec<(f32, f32)> = rate_limits
        .iter()
        .filter_map(|b| {
            let s = b.start.max(t0);
            let e = b.end.min(now_ms);
            if e > s {
                Some((
                    (s - t0) as f32 / window_ms as f32,
                    (e - t0) as f32 / window_ms as f32,
                ))
            } else {
                None
            }
        })
        .collect();
    if let Some(until) = rate_limited_until
        && until > now_ms
        && bands.is_empty()
    {
        bands.push((0.82, 1.0));
    }

    let bp_frac = 1.0 - (backpressure as f32 / ymax as f32).clamp(0.0, 1.0);
    let depth_col = look.depth;
    let grid_col = look.grid;
    let warn_col = look.warn_dot;
    let warn_edge = look.warn_edge;
    let card_col = look.card;
    let samples_arc = Rc::new(samples);

    let plot_canvas = canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, _, window: &mut Window, _| {
            let pad_t = 6.0f32;
            let pad_b = 6.0f32;
            let pad_r = 5.0f32;
            let x0 = b.left().as_f32();
            let w = (b.size.width.as_f32() - pad_r).max(1.0);
            let y_top = b.top().as_f32() + pad_t;
            let y_bot = (b.bottom().as_f32() - pad_b).max(y_top + 1.0);
            let h = y_bot - y_top;

            // 1. Amber rate-limit bands
            for &(f0, f1) in &bands {
                let bx0 = x0 + w * f0.clamp(0.0, 1.0);
                let bx1 = x0 + w * f1.clamp(0.0, 1.0);
                if bx1 > bx0 {
                    window.paint_quad(fill(
                        Bounds {
                            origin: point(px(bx0), px(y_top)),
                            size: size(px(bx1 - bx0), px(h)),
                        },
                        Hsla {
                            a: 0.07,
                            ..warn_col
                        },
                    ));
                }
            }

            // 2. Horizontal 0 and ymax grid lines
            for y in [y_top, y_bot] {
                let mut gl = PathBuilder::stroke(px(1.));
                gl.move_to(point(px(x0), px(y)));
                gl.line_to(point(px(x0 + w), px(y)));
                if let Ok(path) = gl.build() {
                    window.paint_path(path, grid_col);
                }
            }

            // 3. Dashed horizontal backpressure threshold line
            let bp_y = y_top + h * bp_frac;
            let mut dx = 0.0f32;
            while dx < w {
                let seg_end = (dx + 4.0).min(w);
                let mut dl = PathBuilder::stroke(px(1.));
                dl.move_to(point(px(x0 + dx), px(bp_y)));
                dl.line_to(point(px(x0 + seg_end), px(bp_y)));
                if let Ok(path) = dl.build() {
                    window.paint_path(path, warn_edge);
                }
                dx += 8.0;
            }

            // 4. Build monotone cubic Bezier points
            let n = samples_arc.len();
            if n < 2 {
                return;
            }
            let pts: Vec<(f32, f32)> = samples_arc
                .iter()
                .enumerate()
                .map(|(i, &val)| {
                    let xf = i as f32 / (n - 1) as f32;
                    let yf = 1.0 - (val as f32 / ymax as f32).clamp(0.0, 1.0);
                    (x0 + w * xf, y_top + h * yf)
                })
                .collect();
            let controls = monotone_cubic_controls(&pts);

            // Area gradient fill under curve
            let mut area = PathBuilder::fill();
            area.move_to(point(px(pts[0].0), px(pts[0].1)));
            for (i, &(cp1, cp2)) in controls.iter().enumerate() {
                let end = pts[i + 1];
                area.cubic_bezier_to(
                    point(px(end.0), px(end.1)),
                    point(px(cp1.0), px(cp1.1)),
                    point(px(cp2.0), px(cp2.1)),
                );
            }
            area.line_to(point(px(pts[n - 1].0), px(y_bot)));
            area.line_to(point(px(pts[0].0), px(y_bot)));
            area.close();
            if let Ok(path) = area.build() {
                let top_c = Hsla {
                    a: 0.18,
                    ..depth_col
                };
                let bot_c = Hsla {
                    a: 0.0,
                    ..depth_col
                };
                window.paint_path(
                    path,
                    linear_gradient(
                        180.,
                        linear_color_stop(top_c, 0.),
                        linear_color_stop(bot_c, 1.),
                    ),
                );
            }

            // 5. Monotone cubic Bezier stroke (1.5px)
            let mut stroke = PathBuilder::stroke(px(1.5));
            stroke.move_to(point(px(pts[0].0), px(pts[0].1)));
            for (i, &(cp1, cp2)) in controls.iter().enumerate() {
                let end = pts[i + 1];
                stroke.cubic_bezier_to(
                    point(px(end.0), px(end.1)),
                    point(px(cp1.0), px(cp1.1)),
                    point(px(cp2.0), px(cp2.1)),
                );
            }
            if let Ok(path) = stroke.build() {
                window.paint_path(path, depth_col);
            }

            // 6. Right-edge purple live dot (7px diameter + card halo)
            let last = pts[n - 1];
            let c = point(px(last.0), px(last.1));
            paint_circle(c, px(5.0), card_col, window);
            paint_circle(c, px(3.5), depth_col, window);
        },
    )
    .size_full();

    let bp_top =
        (6.0 + (plot_h.as_f32() - 12.0) * bp_frac - 7.0).clamp(14.0, plot_h.as_f32() - 20.0);

    let y_axis = div()
        .relative()
        .flex_none()
        .w(px(28.))
        .h(plot_h)
        .font(tnum_font.clone())
        .text_size(px(11.))
        .line_height(px(14.))
        .child(
            div()
                .absolute()
                .top(px(0.))
                .right(px(6.))
                .text_color(look.muted)
                .child(ymax.to_string()),
        )
        .child(
            div()
                .absolute()
                .top(px(bp_top))
                .right(px(6.))
                .text_color(look.warn_fg)
                .child(backpressure.to_string()),
        )
        .child(
            div()
                .absolute()
                .bottom(px(0.))
                .right(px(6.))
                .text_color(look.muted)
                .child("0"),
        );

    div()
        .w_full()
        .pt(px(14.))
        .px(px(16.))
        .pb(px(12.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.muted)
                        .child("Queue depth"),
                ),
        )
        .child(
            div()
                .w_full()
                .flex()
                .items_stretch()
                .child(y_axis)
                .child(div().flex_1().min_w_0().h(plot_h).child(plot_canvas)),
        )
        .child(
            div()
                .w_full()
                .pl(px(28.))
                .flex()
                .items_center()
                .justify_between()
                .font(tnum_font.clone())
                .text_size(px(11.))
                .line_height(px(14.))
                .text_color(look.muted)
                .child(format_window_ago(window_ms))
                .child("now"),
        )
        .into_any_element()
}

/* ---------- Vector Icons ---------- */

fn icon_stack(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(16.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let sx = b.size.width / 16.;
                    let sy = b.size.height / 16.;
                    let p = |x: f32, y: f32| point(b.left() + sx * x, b.top() + sy * y);
                    let mut top = PathBuilder::stroke(sx * 1.4);
                    top.move_to(p(8.0, 2.5));
                    top.line_to(p(13.8, 5.5));
                    top.line_to(p(8.0, 8.5));
                    top.line_to(p(2.2, 5.5));
                    top.close();
                    if let Ok(path) = top.build() {
                        window.paint_path(path, color);
                    }
                    for dy in [3.0f32, 5.8] {
                        let mut layer = PathBuilder::stroke(sx * 1.35);
                        layer.move_to(p(2.5, 5.5 + dy));
                        layer.line_to(p(8.0, 8.3 + dy));
                        layer.line_to(p(13.5, 5.5 + dy));
                        if let Ok(path) = layer.build() {
                            window.paint_path(path, color);
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_job_kind(kind: JobKind, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let sx = b.size.width / 12.;
                    let sy = b.size.height / 12.;
                    let p = |x: f32, y: f32| point(b.left() + sx * x, b.top() + sy * y);
                    match kind {
                        JobKind::Agent => {
                            for (cx, cy) in
                                [(3.0, 3.0), (9.0, 3.0), (6.0, 6.0), (3.0, 9.0), (9.0, 9.0)]
                            {
                                paint_circle(p(cx, cy), sx * 1.15, color, window);
                            }
                        }
                        JobKind::Llm => {
                            let mut star = PathBuilder::fill();
                            star.move_to(p(6.0, 1.0));
                            star.line_to(p(7.3, 4.7));
                            star.line_to(p(11.0, 6.0));
                            star.line_to(p(7.3, 7.3));
                            star.line_to(p(6.0, 11.0));
                            star.line_to(p(4.7, 7.3));
                            star.line_to(p(1.0, 6.0));
                            star.line_to(p(4.7, 4.7));
                            star.close();
                            if let Ok(path) = star.build() {
                                window.paint_path(path, color);
                            }
                        }
                        JobKind::Tool => {
                            let mut pb = PathBuilder::stroke(sx * 1.35);
                            pb.move_to(p(2.5, 9.5));
                            pb.line_to(p(7.5, 4.5));
                            if let Ok(path) = pb.build() {
                                window.paint_path(path, color);
                            }
                            paint_circle(p(8.5, 3.5), sx * 1.9, color, window);
                        }
                        JobKind::Human => {
                            paint_circle(p(6.0, 3.6), sx * 1.8, color, window);
                            let mut arc = PathBuilder::stroke(sx * 1.4);
                            arc.move_to(p(2.3, 10.4));
                            arc.cubic_bezier_to(p(9.7, 10.4), p(3.2, 7.2), p(8.8, 7.2));
                            if let Ok(path) = arc.build() {
                                window.paint_path(path, color);
                            }
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_check(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(11.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let sx = b.size.width / 12.;
                    let sy = b.size.height / 12.;
                    let p = |x: f32, y: f32| point(b.left() + sx * x, b.top() + sy * y);
                    let mut pb = PathBuilder::stroke(sx * 1.6);
                    pb.move_to(p(2.3, 6.3));
                    pb.line_to(p(4.9, 8.9));
                    pb.line_to(p(9.8, 3.5));
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_cross(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(11.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let sx = b.size.width / 12.;
                    let sy = b.size.height / 12.;
                    let p = |x: f32, y: f32| point(b.left() + sx * x, b.top() + sy * y);
                    let mut a = PathBuilder::stroke(sx * 1.5);
                    a.move_to(p(3.0, 3.0));
                    a.line_to(p(9.0, 9.0));
                    if let Ok(path) = a.build() {
                        window.paint_path(path, color);
                    }
                    let mut b_line = PathBuilder::stroke(sx * 1.5);
                    b_line.move_to(p(9.0, 3.0));
                    b_line.line_to(p(3.0, 9.0));
                    if let Ok(path) = b_line.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}
