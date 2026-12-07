//! riff-uiux `TraceWaterfall`: live execution trace timeline of an agent run
//! tree with 6-column summary stats, adaptive time axis, collapsible span rows,
//! folded child timeline marks, slowest-call badge, keyboard tree navigation,
//! and floating span details popover dialog.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashSet;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, Entity, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _,
    PathBuilder, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, canvas, deferred, div, font, linear_color_stop,
    linear_gradient, point, px, relative,
};

use crate::paint::{format_grouped, paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    AXIS_HEIGHT, BAR_H, COMPACT_DETAIL_BP, INDENT_PX, KindPalette, Look, NAME_COL_W, NARROW_BP,
    POPOVER_W, ROW_H_NARROW, ROW_H_WIDE,
};

/// Category of a [`TraceSpan`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TraceSpanKind {
    #[default]
    Agent,
    Subagent,
    Llm,
    Tool,
}

impl TraceSpanKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Agent => "Agent",
            Self::Subagent => "Subagent",
            Self::Llm => "LLM",
            Self::Tool => "Tool",
        }
    }

    pub fn from_str_id(id: &str) -> Option<Self> {
        match id {
            "agent" => Some(Self::Agent),
            "subagent" => Some(Self::Subagent),
            "llm" => Some(Self::Llm),
            "tool" => Some(Self::Tool),
            _ => None,
        }
    }
}

/// Execution status of a [`TraceSpan`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TraceSpanStatus {
    Running,
    Done,
    Failed,
}

impl TraceSpanStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Running => "Live",
            Self::Done => "Done",
            Self::Failed => "Failed",
        }
    }

    pub fn from_str_id(id: &str) -> Option<Self> {
        match id {
            "running" | "live" => Some(Self::Running),
            "done" | "ok" | "success" => Some(Self::Done),
            "failed" | "error" => Some(Self::Failed),
            _ => None,
        }
    }
}

/// One execution span in [`TraceWaterfall`].
#[derive(Clone, Debug, PartialEq)]
pub struct TraceSpan {
    pub id: SharedString,
    pub name: SharedString,
    pub kind: TraceSpanKind,
    pub detail: Option<SharedString>,
    pub model: Option<SharedString>,
    /// Start offset in milliseconds (usually relative to trace start `0`).
    pub start: f64,
    /// End offset in milliseconds (`None` means currently running up to `now`).
    pub end: Option<f64>,
    pub status: Option<TraceSpanStatus>,
    pub cost: Option<f64>,
    pub tokens_in: Option<u64>,
    pub tokens_out: Option<u64>,
    pub error: Option<SharedString>,
    pub input: Option<SharedString>,
    pub output: Option<SharedString>,
    pub children: Vec<TraceSpan>,
}

impl TraceSpan {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        kind: TraceSpanKind,
        start: f64,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind,
            detail: None,
            model: None,
            start,
            end: None,
            status: None,
            cost: None,
            tokens_in: None,
            tokens_out: None,
            error: None,
            input: None,
            output: None,
            children: Vec::new(),
        }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        let d = detail.into();
        self.detail = (!d.is_empty()).then_some(d);
        self
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        let m = model.into();
        self.model = (!m.is_empty()).then_some(m);
        self
    }

    pub fn end(mut self, end_ms: f64) -> Self {
        self.end = Some(end_ms);
        self
    }

    pub fn status(mut self, status: TraceSpanStatus) -> Self {
        self.status = Some(status);
        self
    }

    pub fn cost(mut self, cost: f64) -> Self {
        self.cost = cost.is_finite().then_some(cost.max(0.0));
        self
    }

    pub fn tokens(mut self, tokens_in: u64, tokens_out: u64) -> Self {
        self.tokens_in = Some(tokens_in);
        self.tokens_out = Some(tokens_out);
        self
    }

    pub fn error(mut self, err: impl Into<SharedString>) -> Self {
        let e = err.into();
        self.error = (!e.is_empty()).then_some(e);
        self
    }

    pub fn input(mut self, input: impl Into<SharedString>) -> Self {
        let s = input.into();
        self.input = (!s.is_empty()).then_some(s);
        self
    }

    pub fn output(mut self, output: impl Into<SharedString>) -> Self {
        let s = output.into();
        self.output = (!s.is_empty()).then_some(s);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = TraceSpan>) -> Self {
        self.children = children.into_iter().collect();
        self
    }

    pub fn resolved_status(&self) -> TraceSpanStatus {
        if let Some(st) = self.status {
            return st;
        }
        if self.error.is_some() {
            TraceSpanStatus::Failed
        } else if self.end.is_none() {
            TraceSpanStatus::Running
        } else {
            TraceSpanStatus::Done
        }
    }
}

/// Deterministic overrides for stories and visual tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TraceWaterfallPin {
    pub freeze: Option<Duration>,
}

pub type TraceCollapsedHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App) + 'static>;
pub type TraceOpenHandler = Rc<dyn Fn(Option<&SharedString>, &mut Window, &mut App) + 'static>;
pub type TraceCostFormatter = Rc<dyn Fn(f64) -> String + 'static>;

/// Formats span or trace cost (`f(cost)`):
/// `0` -> `"$0"`, `< 0.001` -> `"<$0.001"`, `< 0.01` -> `"$0.002"`, `< 10` -> `"$0.42"`, else `"$12"`.
pub fn format_trace_cost(cost: f64) -> String {
    if !cost.is_finite() || cost <= 0.0 {
        return "$0".to_owned();
    }
    if cost < 0.001 {
        return "<$0.001".to_owned();
    }
    if cost < 0.01 {
        return format!("${cost:.3}");
    }
    if cost < 10.0 {
        return format!("${cost:.2}");
    }
    format!("${}", cost.round() as u64)
}

/// Formats span duration (`p(ms)`): `420ms`, `2.4s`, `14s`, `1m 14s`.
pub fn format_trace_duration(ms: f64) -> String {
    if !ms.is_finite() || ms <= 0.0 {
        return "0ms".to_owned();
    }
    if ms < 1_000.0 {
        return format!("{}ms", ms.round() as u64);
    }
    if ms < 10_000.0 {
        return format!("{:.1}s", ms / 1_000.0);
    }
    let total_s = (ms / 1_000.0).round() as u64;
    if total_s < 60 {
        return format!("{total_s}s");
    }
    let mins = total_s / 60;
    if mins < 60 {
        return format!("{mins}m {:02}s", total_s % 60);
    }
    let hours = mins / 60;
    if hours < 24 {
        format!("{hours}h {:02}m", mins % 60)
    } else {
        format!("{}d {}h", hours / 24, hours % 24)
    }
}

/// Formats axis ticks (`m(ms)`): `0s`, `5s`, `10s`, `1m`, `1m 30s`.
pub fn format_axis_tick(ms: f64) -> String {
    if !ms.is_finite() || ms <= 0.0 {
        return "0s".to_owned();
    }
    if ms < 1_000.0 {
        return format!("{}ms", ms.round() as u64);
    }
    if ms < 60_000.0 {
        let secs = ms / 1_000.0;
        if (secs - secs.round()).abs() < 1e-3 {
            return format!("{}s", secs.round() as u64);
        }
        return format!("{secs:.1}s");
    }
    let total_s = (ms / 1_000.0).round() as u64;
    let mins = total_s / 60;
    let rem = total_s % 60;
    if rem == 0 {
        format!("{mins}m")
    } else {
        format!("{mins}m {rem}s")
    }
}

/// Compact token counter (`h(tokens)`): `850`, `4.2k`, `28k`, `1.4M`.
pub fn format_compact_tokens(tokens: u64) -> String {
    let trim1 = |v: f64| -> String {
        let rounded = (v * 10.0).round() / 10.0;
        let s = format!("{rounded:.1}");
        s.strip_suffix(".0").unwrap_or(&s).to_owned()
    };
    if tokens >= 10_000_000 {
        format!("{}M", (tokens as f64 / 1e6).round() as u64)
    } else if tokens >= 1_000_000 {
        format!("{}M", trim1(tokens as f64 / 1e6))
    } else if tokens >= 10_000 {
        format!("{}k", (tokens as f64 / 1e3).round() as u64)
    } else if tokens >= 1_000 {
        format!("{}k", trim1(tokens as f64 / 1e3))
    } else {
        tokens.to_string()
    }
}

const STEP_TABLE_MS: [f64; 14] = [
    100.0, 200.0, 250.0, 500.0, 1_000.0, 2_000.0, 5_000.0, 10_000.0, 15_000.0, 30_000.0, 60_000.0,
    120_000.0, 300_000.0, 600_000.0,
];

/// Computes nice timeline `(range_ms, step_ms)` from `max(min_range, max_end * 1.2)`.
pub fn compute_timeline_scale(max_end_ms: f64, min_range_ms: f64) -> (f64, f64) {
    let raw = min_range_ms.max(max_end_ms * 1.2).max(1_000.0);
    let step = STEP_TABLE_MS
        .into_iter()
        .find(|&s| (raw / s).ceil() <= 6.0)
        .unwrap_or(600_000.0);
    let range = (raw / step).ceil().max(1.0) * step;
    (range, step)
}

#[derive(Clone, Debug)]
pub(crate) struct TraceStats {
    pub duration_ms: f64,
    pub cost: f64,
    pub tokens: u64,
    pub llm_calls: u64,
    pub tool_calls: u64,
    pub errors: u64,
    pub any_running: bool,
    pub max_end_ms: f64,
    pub slowest_id: Option<SharedString>,
}

pub(crate) fn compute_trace_stats(root: &TraceSpan, now_ms: f64) -> TraceStats {
    let base = root.start;
    let mut cost = 0.0;
    let mut tokens = 0u64;
    let mut llm_calls = 0u64;
    let mut tool_calls = 0u64;
    let mut errors = 0u64;
    let mut any_running = false;
    let mut max_end = 0.0f64;
    let mut finished_calls = 0usize;
    let mut slowest: Option<(SharedString, f64)> = None;

    #[allow(clippy::too_many_arguments)]
    fn walk(
        span: &TraceSpan,
        base: f64,
        now_ms: f64,
        cost: &mut f64,
        tokens: &mut u64,
        llm_calls: &mut u64,
        tool_calls: &mut u64,
        errors: &mut u64,
        any_running: &mut bool,
        max_end: &mut f64,
        finished_calls: &mut usize,
        slowest: &mut Option<(SharedString, f64)>,
    ) {
        let st = span.resolved_status();
        let rel_s = (span.start - base).max(0.0);
        let rel_e = match span.end {
            Some(e) => (e - base).max(rel_s),
            None => (now_ms - base).max(rel_s),
        };
        if rel_e > *max_end {
            *max_end = rel_e;
        }
        if st == TraceSpanStatus::Running {
            *any_running = true;
        }
        if st == TraceSpanStatus::Failed {
            *errors += 1;
        }
        if let Some(c) = span.cost
            && c.is_finite()
            && c > 0.0
        {
            *cost += c;
        }
        *tokens += span.tokens_in.unwrap_or(0) + span.tokens_out.unwrap_or(0);
        match span.kind {
            TraceSpanKind::Llm => *llm_calls += 1,
            TraceSpanKind::Tool => *tool_calls += 1,
            TraceSpanKind::Agent | TraceSpanKind::Subagent => {}
        }
        if matches!(span.kind, TraceSpanKind::Llm | TraceSpanKind::Tool) && span.end.is_some() {
            *finished_calls += 1;
            let dur = rel_e - rel_s;
            if slowest.as_ref().is_none_or(|(_, best)| dur > *best) {
                *slowest = Some((span.id.clone(), dur));
            }
        }
        for c in &span.children {
            walk(
                c,
                base,
                now_ms,
                cost,
                tokens,
                llm_calls,
                tool_calls,
                errors,
                any_running,
                max_end,
                finished_calls,
                slowest,
            );
        }
    }

    walk(
        root,
        base,
        now_ms,
        &mut cost,
        &mut tokens,
        &mut llm_calls,
        &mut tool_calls,
        &mut errors,
        &mut any_running,
        &mut max_end,
        &mut finished_calls,
        &mut slowest,
    );

    let root_end = match root.end {
        Some(e) => (e - base).max(0.0),
        None => max_end.max((now_ms - base).max(0.0)),
    };
    let slowest_id = if finished_calls > 1 {
        slowest.map(|(id, _)| id)
    } else {
        None
    };

    TraceStats {
        duration_ms: root_end,
        cost,
        tokens,
        llm_calls,
        tool_calls,
        errors,
        any_running,
        max_end_ms: max_end.max(root_end),
        slowest_id,
    }
}

pub(crate) fn span_subtree_count(span: &TraceSpan) -> usize {
    1 + span.children.iter().map(span_subtree_count).sum::<usize>()
}

pub(crate) fn span_descendant_cost(span: &TraceSpan) -> f64 {
    let own = span
        .cost
        .filter(|c| c.is_finite() && *c > 0.0)
        .unwrap_or(0.0);
    own + span.children.iter().map(span_descendant_cost).sum::<f64>()
}

pub(crate) fn collect_folded_marks(
    span: &TraceSpan,
    base: f64,
    now_ms: f64,
) -> Vec<(f64, f64, TraceSpanKind, bool)> {
    fn walk(
        node: &TraceSpan,
        base: f64,
        now_ms: f64,
        out: &mut Vec<(f64, f64, TraceSpanKind, bool)>,
    ) {
        for c in &node.children {
            let failed = c.resolved_status() == TraceSpanStatus::Failed;
            if matches!(c.kind, TraceSpanKind::Llm | TraceSpanKind::Tool) || failed {
                let s = (c.start - base).max(0.0);
                let e = c
                    .end
                    .map(|end| (end - base).max(s))
                    .unwrap_or_else(|| (now_ms - base).max(s));
                out.push((s, e, c.kind, failed));
            }
            walk(c, base, now_ms, out);
        }
    }
    let mut out = Vec::new();
    walk(span, base, now_ms, &mut out);
    out
}

#[derive(Clone)]
struct VisibleRow<'a> {
    span: &'a TraceSpan,
    depth: usize,
    parent_id: Option<SharedString>,
    has_children: bool,
    is_collapsed: bool,
    hidden_count: usize,
}

fn flatten_visible<'a>(
    span: &'a TraceSpan,
    depth: usize,
    parent_id: Option<SharedString>,
    collapsed: &HashSet<SharedString>,
    out: &mut Vec<VisibleRow<'a>>,
) {
    let has_children = !span.children.is_empty();
    let is_collapsed = has_children && collapsed.contains(&span.id);
    let hidden_count = if is_collapsed {
        span_subtree_count(span).saturating_sub(1)
    } else {
        0
    };
    out.push(VisibleRow {
        span,
        depth,
        parent_id,
        has_children,
        is_collapsed,
        hidden_count,
    });
    if has_children && !is_collapsed {
        for child in &span.children {
            flatten_visible(child, depth + 1, Some(span.id.clone()), collapsed, out);
        }
    }
}

struct WaterfallState {
    initialized: bool,
    collapsed: Vec<SharedString>,
    open_id: Option<SharedString>,
    focused_id: Option<SharedString>,
    hovered_id: Option<SharedString>,
    root_width: Cell<Pixels>,
    started: Instant,
    focus: FocusHandle,
}

impl WaterfallState {
    fn new(cx: &mut gpui_kit::Context<Self>) -> Self {
        Self {
            initialized: false,
            collapsed: Vec::new(),
            open_id: None,
            focused_id: None,
            hovered_id: None,
            root_width: Cell::new(px(0.)),
            started: Instant::now(),
            focus: cx.focus_handle(),
        }
    }
}

/// Live execution trace waterfall matching riff-uiux's `TraceWaterfall`.
#[derive(IntoElement)]
pub struct TraceWaterfall {
    id: ElementId,
    root: TraceSpan,
    title: SharedString,
    collapsed: Option<Vec<SharedString>>,
    default_collapsed: Vec<SharedString>,
    on_collapsed_change: Option<TraceCollapsedHandler>,
    open_id: Option<Option<SharedString>>,
    default_open_id: Option<SharedString>,
    on_open_change: Option<TraceOpenHandler>,
    mark_slowest: bool,
    min_range: f64,
    now: Option<f64>,
    width: Option<Pixels>,
    format_cost: TraceCostFormatter,
    pin: TraceWaterfallPin,
}

impl TraceWaterfall {
    pub fn new(id: impl Into<ElementId>, root: TraceSpan) -> Self {
        Self {
            id: id.into(),
            root,
            title: "Trace".into(),
            collapsed: None,
            default_collapsed: Vec::new(),
            on_collapsed_change: None,
            open_id: None,
            default_open_id: None,
            on_open_change: None,
            mark_slowest: true,
            min_range: 5_000.0,
            now: None,
            width: None,
            format_cost: Rc::new(format_trace_cost),
            pin: TraceWaterfallPin::default(),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn collapsed(mut self, ids: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.collapsed = Some(ids.into_iter().map(Into::into).collect());
        self
    }

    pub fn default_collapsed(
        mut self,
        ids: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.default_collapsed = ids.into_iter().map(Into::into).collect();
        self
    }

    pub fn on_collapsed_change(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_collapsed_change = Some(Rc::new(handler));
        self
    }

    pub fn open_id(mut self, id: Option<impl Into<SharedString>>) -> Self {
        self.open_id = Some(id.map(Into::into));
        self
    }

    pub fn default_open_id(mut self, id: impl Into<SharedString>) -> Self {
        self.default_open_id = Some(id.into());
        self
    }

    pub fn on_open_change(
        mut self,
        handler: impl Fn(Option<&SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    pub fn mark_slowest(mut self, mark: bool) -> Self {
        self.mark_slowest = mark;
        self
    }

    pub fn min_range(mut self, ms: f64) -> Self {
        self.min_range = ms.max(500.0);
        self
    }

    pub fn now(mut self, ms: f64) -> Self {
        self.now = Some(ms);
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn format_cost(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.format_cost = Rc::new(f);
        self
    }

    pub fn pin(mut self, pin: TraceWaterfallPin) -> Self {
        self.pin = pin;
        self
    }
}

fn kind_palette(kind: TraceSpanKind, failed: bool, look: &Look) -> KindPalette {
    if failed {
        return look.error;
    }
    match kind {
        TraceSpanKind::Agent | TraceSpanKind::Subagent => look.agent,
        TraceSpanKind::Llm => look.llm,
        TraceSpanKind::Tool => look.tool,
    }
}

fn sparkle_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let cx = b.center().x.as_f32();
                    let cy = b.center().y.as_f32();
                    let rx = b.size.width.as_f32() * 0.44;
                    let ry = b.size.height.as_f32() * 0.44;
                    let inner = 0.24;
                    let pts = [
                        (0.0, -1.0),
                        (inner, -inner),
                        (1.0, 0.0),
                        (inner, inner),
                        (0.0, 1.0),
                        (-inner, inner),
                        (-1.0, 0.0),
                        (-inner, -inner),
                    ];
                    let mut pb = PathBuilder::fill();
                    for (i, &(x, y)) in pts.iter().enumerate() {
                        let p = point(px(cx + x * rx), px(cy + y * ry));
                        if i == 0 {
                            pb.move_to(p);
                        } else {
                            pb.line_to(p);
                        }
                    }
                    pb.close();
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn fold_chevron(color: Hsla, collapsed: bool) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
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
                    let mut pb = PathBuilder::stroke(px(1.4));
                    if collapsed {
                        pb.move_to(pt(4.5, 3.0));
                        pb.line_to(pt(8.0, 6.0));
                        pb.line_to(pt(4.5, 9.0));
                    } else {
                        pb.move_to(pt(3.0, 4.5));
                        pb.line_to(pt(6.0, 8.0));
                        pb.line_to(pt(9.0, 4.5));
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

fn kind_icon_tile(kind: TraceSpanKind, failed: bool, size: Pixels, look: &Look) -> AnyElement {
    let pal = kind_palette(kind, failed, look);
    div()
        .flex_none()
        .size(size)
        .rounded(px(6.))
        .bg(look.card)
        .border_1()
        .border_color(look.line)
        .flex()
        .items_center()
        .justify_center()
        .child(div().size(px(8.)).rounded(px(2.5)).bg(pal.mark))
        .into_any_element()
}

fn mini_spinner(color: Hsla, spin_angle: f32) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let c = b.center();
                    let r = b.size.width.as_f32() * 0.34;
                    let mut track = PathBuilder::stroke(px(1.3));
                    for i in 0..=16 {
                        let a = (i as f32 / 16.0) * TAU;
                        let p = point(c.x + px(a.cos() * r), c.y + px(a.sin() * r));
                        if i == 0 {
                            track.move_to(p);
                        } else {
                            track.line_to(p);
                        }
                    }
                    if let Ok(p) = track.build() {
                        window.paint_path(p, color.opacity(0.24));
                    }
                    let mut arc = PathBuilder::stroke(px(1.4));
                    let start = spin_angle - FRAC_PI_2;
                    for i in 0..=10 {
                        let a = start + TAU * 0.34 * (i as f32 / 10.0);
                        let p = point(c.x + px(a.cos() * r), c.y + px(a.sin() * r));
                        if i == 0 {
                            arc.move_to(p);
                        } else {
                            arc.line_to(p);
                        }
                    }
                    if let Ok(p) = arc.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn warn_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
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
                    let mut tri = PathBuilder::stroke(px(1.3));
                    tri.move_to(pt(6.0, 2.0));
                    tri.line_to(pt(10.3, 9.6));
                    tri.line_to(pt(1.7, 9.6));
                    tri.close();
                    if let Ok(p) = tri.build() {
                        window.paint_path(p, color);
                    }
                    let mut stem = PathBuilder::stroke(px(1.3));
                    stem.move_to(pt(6.0, 4.6));
                    stem.line_to(pt(6.0, 7.0));
                    if let Ok(p) = stem.build() {
                        window.paint_path(p, color);
                    }
                    paint_circle(pt(6.0, 8.4), px(0.75), color, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn close_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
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
                    let mut p1 = PathBuilder::stroke(px(1.4));
                    p1.move_to(pt(3.0, 3.0));
                    p1.line_to(pt(9.0, 9.0));
                    if let Ok(p) = p1.build() {
                        window.paint_path(p, color);
                    }
                    let mut p2 = PathBuilder::stroke(px(1.4));
                    p2.move_to(pt(9.0, 3.0));
                    p2.line_to(pt(3.0, 9.0));
                    if let Ok(p) = p2.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_details_popover(
    root_id: &ElementId,
    span: &TraceSpan,
    base: f64,
    now_ms: f64,
    controlled_open: bool,
    state: &Entity<WaterfallState>,
    on_open_change: &Option<TraceOpenHandler>,
    format_cost: &TraceCostFormatter,
    look: &Look,
    tnum_font: &gpui_kit::Font,
) -> AnyElement {
    let st = span.resolved_status();
    let failed = st == TraceSpanStatus::Failed;
    let rel_s = (span.start - base).max(0.0);
    let rel_e = span
        .end
        .map(|e| (e - base).max(rel_s))
        .unwrap_or_else(|| (now_ms - base).max(rel_s));
    let dur = (rel_e - rel_s).max(0.0);
    let cost = span_descendant_cost(span);
    let sub_str = match (span.model.as_ref(), span.detail.as_ref()) {
        (Some(m), _) => format!("{} · {m}", span.kind.label()),
        (None, Some(d)) => format!("{} · {d}", span.kind.label()),
        (None, None) => span.kind.label().to_owned(),
    };

    let (pill_bg, pill_fg) = match st {
        TraceSpanStatus::Running => (look.brand_bg, look.brand_fg),
        TraceSpanStatus::Done => (look.ok_bg, look.ok_fg),
        TraceSpanStatus::Failed => (look.error.bg, look.error.ink),
    };

    let st_close = state.clone();
    let cb_close = on_open_change.clone();

    let stat_cell = |label: &'static str, value: String| {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(1.))
            .child(
                div()
                    .text_size(px(10.5))
                    .line_height(px(14.))
                    .text_color(look.muted)
                    .child(label),
            )
            .child(
                div()
                    .font(tnum_font.clone())
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(16.))
                    .text_color(look.ink)
                    .child(value),
            )
    };

    let well = div()
        .w_full()
        .p(px(10.))
        .rounded(px(10.))
        .bg(look.wash)
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .w_full()
                .flex()
                .gap(px(8.))
                .child(stat_cell("Duration", format_trace_duration(dur)))
                .child(stat_cell(
                    "Started",
                    format!("+{}", format_trace_duration(rel_s)),
                ))
                .child(stat_cell("Cost", format_cost(cost))),
        )
        .child(
            div()
                .w_full()
                .flex()
                .gap(px(8.))
                .child(stat_cell(
                    "Tokens in",
                    format_grouped(span.tokens_in.unwrap_or(0)),
                ))
                .child(stat_cell(
                    "Tokens out",
                    format_grouped(span.tokens_out.unwrap_or(0)),
                ))
                .child(stat_cell(
                    "Spans",
                    format_grouped(span_subtree_count(span) as u64),
                )),
        );

    let io_block = |heading: &'static str, text: SharedString| {
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.muted)
                    .child(heading),
            )
            .child(
                div()
                    .w_full()
                    .p(px(8.))
                    .rounded(px(8.))
                    .bg(look.wash)
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(look.text)
                    .child(text),
            )
    };

    div()
        .id(ElementId::from((root_id.clone(), "pop-details")))
        .role(Role::Dialog)
        .aria_label(format!("{} details", span.name))
        .test_support()
        .w(POPOVER_W)
        .p(px(12.))
        .rounded(px(14.))
        .bg(look.card)
        .border_1()
        .border_color(look.line)
        .shadow(look.popover_shadow.clone())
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
                .child(kind_icon_tile(span.kind, failed, px(24.), look))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .line_height(px(17.))
                                .text_color(look.ink)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(span.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .line_height(px(15.))
                                .text_color(look.muted)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(sub_str),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .h(px(20.))
                        .px(px(7.))
                        .rounded_full()
                        .bg(pill_bg)
                        .flex()
                        .items_center()
                        .text_size(px(11.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(pill_fg)
                        .child(st.label()),
                )
                .child(
                    div()
                        .id(ElementId::from((root_id.clone(), "pop-close")))
                        .role(Role::Button)
                        .aria_label("Close details")
                        .test_support()
                        .flex_none()
                        .size(px(22.))
                        .rounded(px(6.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor(CursorStyle::PointingHand)
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            if !controlled_open {
                                st_close.update(cx, |s, cx| {
                                    s.open_id = None;
                                    cx.notify();
                                });
                            }
                            if let Some(cb) = &cb_close {
                                cb(None, window, cx);
                            }
                        })
                        .child(close_icon(look.muted)),
                ),
        )
        .child(well)
        .when_some(span.error.clone(), |d, err| {
            d.child(
                div()
                    .w_full()
                    .p(px(8.))
                    .rounded(px(8.))
                    .bg(look.error.bg)
                    .border_1()
                    .border_color(look.error.edge)
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(look.error.ink)
                    .child(err),
            )
        })
        .when_some(span.input.clone(), |d, inp| d.child(io_block("Input", inp)))
        .when_some(span.output.clone(), |d, out| {
            d.child(io_block("Output", out))
        })
        .into_any_element()
}

impl RenderOnce for TraceWaterfall {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let reduce_motion = cx.reduce_motion();

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                WaterfallState::new(cx)
            });

        state.update(cx, |s, _| {
            if !s.initialized {
                s.initialized = true;
                s.collapsed = self.default_collapsed.clone();
                s.open_id = self.default_open_id.clone();
                s.focused_id = Some(self.root.id.clone());
            }
        });

        let controlled_collapsed = self.collapsed.is_some();
        let controlled_open = self.open_id.is_some();

        let (collapsed_list, open_id, focused_id, hovered_id, measured_w, started, focus) = {
            let s = state.read(cx);
            let col = self
                .collapsed
                .clone()
                .unwrap_or_else(|| s.collapsed.clone());
            let open = self.open_id.clone().unwrap_or_else(|| s.open_id.clone());
            (
                col,
                open,
                s.focused_id.clone(),
                s.hovered_id.clone(),
                s.root_width.get().as_f32(),
                s.started,
                s.focus.clone(),
            )
        };

        let eff_w = self
            .width
            .map(f32::from)
            .or_else(|| (measured_w > 1.0).then_some(measured_w))
            .unwrap_or(720.0);
        let narrow = eff_w < NARROW_BP;
        let hide_detail = eff_w < COMPACT_DETAIL_BP;

        let base = self.root.start;
        let now_ms = self
            .now
            .unwrap_or_else(|| base + started.elapsed().as_secs_f64() * 1_000.0);
        let stats = compute_trace_stats(&self.root, now_ms);
        let (range_ms, step_ms) = compute_timeline_scale(stats.max_end_ms, self.min_range);
        let tick_count = (range_ms / step_ms).round().max(1.0) as usize;

        let anim_secs = if let Some(at) = self.pin.freeze {
            at.as_secs_f64()
        } else if stats.any_running && !reduce_motion {
            window.request_animation_frame();
            started.elapsed().as_secs_f64()
        } else {
            0.0
        };
        let spin_angle = ((anim_secs % 0.85) / 0.85) as f32 * TAU;
        let pulse_alpha = if stats.any_running && !reduce_motion {
            0.55 + 0.45 * ((anim_secs * 3.5).cos() as f32 * 0.5 + 0.5)
        } else {
            1.0
        };
        let sheen_frac = ((anim_secs % 1.6) / 1.6) as f32;

        let collapsed_set: HashSet<SharedString> = collapsed_list.iter().cloned().collect();
        let mut visible = Vec::new();
        flatten_visible(&self.root, 0, None, &collapsed_set, &mut visible);

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Top tray header
        let task_text = self
            .root
            .input
            .clone()
            .unwrap_or_else(|| self.root.name.clone());

        let (hdr_bg, hdr_fg, hdr_lbl, show_live_dot) = if stats.any_running {
            (look.brand_bg, look.brand_fg, "Live", true)
        } else if self.root.resolved_status() == TraceSpanStatus::Failed {
            (look.error.bg, look.error.ink, "Failed", false)
        } else {
            (look.ok_bg, look.ok_fg, "Done", false)
        };

        let header = div()
            .w_full()
            .pt(px(8.))
            .pr(px(8.))
            .pb(px(12.))
            .pl(px(12.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(sparkle_icon(look.accent))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(20.))
                            .text_color(look.strong)
                            .child(self.title),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .text_color(look.muted)
                            .child(task_text),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .h(px(22.))
                    .px(px(8.))
                    .rounded_full()
                    .bg(hdr_bg)
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(hdr_fg)
                    .when(show_live_dot, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .size(px(6.))
                                .rounded_full()
                                .bg(hdr_fg.opacity(pulse_alpha)),
                        )
                    })
                    .child(hdr_lbl),
            );

        // 6-column stats strip (3x2 below 560px)
        let stat_items: [(&str, String, Hsla); 6] = [
            (
                "Duration",
                format_trace_duration(stats.duration_ms),
                look.ink,
            ),
            ("Cost", (self.format_cost)(stats.cost), look.ink),
            ("Tokens", format_compact_tokens(stats.tokens), look.ink),
            ("LLM calls", format_grouped(stats.llm_calls), look.ink),
            ("Tool calls", format_grouped(stats.tool_calls), look.ink),
            (
                "Errors",
                format_grouped(stats.errors),
                if stats.errors > 0 {
                    look.error.ink
                } else {
                    look.ink
                },
            ),
        ];

        let make_stat = |lbl: &'static str, val: String, val_col: Hsla, border_l: bool| {
            div()
                .flex_1()
                .min_w_0()
                .py(px(10.))
                .px(px(12.))
                .when(border_l, |d| d.border_l_1().border_color(look.line))
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(11.))
                        .line_height(px(14.))
                        .text_color(look.muted)
                        .whitespace_nowrap()
                        .child(lbl),
                )
                .child(
                    div()
                        .font(tnum_font.clone())
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(px(18.))
                        .text_color(val_col)
                        .whitespace_nowrap()
                        .child(val),
                )
        };

        let stats_strip: AnyElement = if narrow {
            let mut r1 = div().w_full().flex();
            for (i, (lbl, val, col)) in stat_items[0..3].iter().enumerate() {
                r1 = r1.child(make_stat(lbl, val.clone(), *col, i > 0));
            }
            let mut r2 = div().w_full().border_t_1().border_color(look.line).flex();
            for (i, (lbl, val, col)) in stat_items[3..6].iter().enumerate() {
                r2 = r2.child(make_stat(lbl, val.clone(), *col, i > 0));
            }
            div()
                .w_full()
                .flex()
                .flex_col()
                .child(r1)
                .child(r2)
                .into_any_element()
        } else {
            let mut row = div().w_full().flex();
            for (i, (lbl, val, col)) in stat_items.iter().enumerate() {
                row = row.child(make_stat(lbl, val.clone(), *col, i > 0));
            }
            row.into_any_element()
        };

        // Axis header
        let now_frac = stats
            .any_running
            .then(|| (((now_ms - base).max(0.0)) / range_ms).clamp(0.0, 1.0) as f32);

        let mut ticks_el = div()
            .relative()
            .flex_1()
            .min_w_0()
            .h(AXIS_HEIGHT)
            .font(tnum_font.clone())
            .text_size(px(11.))
            .line_height(AXIS_HEIGHT)
            .text_color(look.muted);

        for i in 0..=tick_count {
            let frac = (i as f32 / tick_count as f32).clamp(0.0, 1.0);
            let txt = format_axis_tick(i as f64 * step_ms);
            if i == tick_count {
                ticks_el = ticks_el.child(
                    div()
                        .absolute()
                        .top_0()
                        .right(px(6.))
                        .whitespace_nowrap()
                        .child(txt),
                );
            } else {
                ticks_el = ticks_el.child(
                    div()
                        .absolute()
                        .top_0()
                        .left(relative(frac))
                        .ml(if i == 0 { px(4.) } else { px(-10.) })
                        .whitespace_nowrap()
                        .child(txt),
                );
            }
        }
        if let Some(nf) = now_frac {
            ticks_el = ticks_el.child(
                div()
                    .absolute()
                    .bottom(px(-3.))
                    .left(relative(nf))
                    .ml(px(-3.))
                    .size(px(6.))
                    .rounded_full()
                    .bg(look.accent),
            );
        }

        let axis_header = div()
            .w_full()
            .h(AXIS_HEIGHT)
            .border_t_1()
            .border_b_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .when(!narrow, |d| {
                d.child(
                    div()
                        .flex_none()
                        .w(NAME_COL_W)
                        .h_full()
                        .px(px(12.))
                        .border_r_1()
                        .border_color(look.line)
                        .flex()
                        .items_center()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.muted)
                        .child("Span"),
                )
            })
            .child(ticks_el);

        // Background vertical gridlines + now vertical line for the rows area
        let grid_col = look.grid;
        let now_col = look.now;
        let grid_bg = div()
            .absolute()
            .top_0()
            .bottom_0()
            .when(!narrow, |d| d.left(NAME_COL_W))
            .when(narrow, |d| d.left_0())
            .right_0()
            .child(
                canvas(
                    |_, _, _| {},
                    move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                        let w = b.size.width.as_f32();
                        for i in 1..tick_count {
                            let x = b.origin.x + px((i as f32 / tick_count as f32) * w);
                            let mut pb = PathBuilder::stroke(px(1.));
                            pb.move_to(point(x, b.top()));
                            pb.line_to(point(x, b.bottom()));
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, grid_col);
                            }
                        }
                        if let Some(nf) = now_frac {
                            let nx = b.origin.x + px(nf * w);
                            let mut np = PathBuilder::stroke(px(1.25));
                            np.move_to(point(nx, b.top()));
                            np.line_to(point(nx, b.bottom()));
                            if let Ok(p) = np.build() {
                                window.paint_path(p, now_col);
                            }
                        }
                    },
                )
                .size_full(),
            );

        // Build rows
        let collapsed_rc = Rc::new(collapsed_list);
        let collapsed_set_rc = Rc::new(collapsed_set);
        type NavRow = (
            SharedString,
            Option<SharedString>,
            bool,
            bool,
            Option<SharedString>,
        );
        let nav_rows: Rc<Vec<NavRow>> = Rc::new(
            visible
                .iter()
                .map(|r| {
                    let first_child = r.span.children.first().map(|c| c.id.clone());
                    (
                        r.span.id.clone(),
                        r.parent_id.clone(),
                        r.has_children,
                        r.is_collapsed,
                        first_child,
                    )
                })
                .collect(),
        );

        let mut rows_wrap = div().relative().w_full().flex().flex_col().child(grid_bg);

        for row in &visible {
            let span = row.span;
            let st = span.resolved_status();
            let failed = st == TraceSpanStatus::Failed;
            let running = st == TraceSpanStatus::Running;
            let pal = kind_palette(span.kind, failed, &look);
            let is_open = open_id.as_ref() == Some(&span.id);
            let is_hov = hovered_id.as_ref() == Some(&span.id);
            let is_focused = focus.is_focused(window) && focused_id.as_ref() == Some(&span.id);
            let is_slowest = self.mark_slowest && stats.slowest_id.as_ref() == Some(&span.id);

            let rel_s = (span.start - base).max(0.0);
            let rel_e = span
                .end
                .map(|e| (e - base).max(rel_s))
                .unwrap_or_else(|| (now_ms - base).max(rel_s));
            let dur = (rel_e - rel_s).max(0.0);
            let left_f = (rel_s / range_ms).clamp(0.0, 0.995) as f32;
            let width_f = (dur / range_ms).clamp(0.0, 1.0 - left_f as f64) as f32;

            // Name cell with indent guides, fold chevron, kind icon, name/detail, hidden badge, status
            let mut guides = div().flex_none().h_full().flex().items_stretch();
            for _ in 0..row.depth {
                guides = guides.child(
                    div()
                        .flex_none()
                        .w(px(INDENT_PX))
                        .h_full()
                        .relative()
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .left(px(6.))
                                .w(px(1.))
                                .bg(look.guide),
                        ),
                );
            }

            let chev_slot: AnyElement = if row.has_children {
                let st_f = state.clone();
                let sid_f = span.id.clone();
                let col_l = collapsed_rc.clone();
                let col_s = collapsed_set_rc.clone();
                let cb_f = self.on_collapsed_change.clone();
                let aria = if row.is_collapsed {
                    format!("Expand {}", span.name)
                } else {
                    format!("Collapse {}", span.name)
                };
                div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("fold-{}", span.id),
                    )))
                    .role(Role::Button)
                    .aria_label(aria)
                    .test_support()
                    .flex_none()
                    .size(px(16.))
                    .rounded(px(4.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        let mut next = (*col_l).clone();
                        if col_s.contains(&sid_f) {
                            next.retain(|x| x != &sid_f);
                        } else {
                            next.push(sid_f.clone());
                        }
                        if !controlled_collapsed {
                            let inner = next.clone();
                            st_f.update(cx, |s, cx| {
                                s.collapsed = inner;
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &cb_f {
                            cb(&next, window, cx);
                        }
                    })
                    .child(fold_chevron(look.muted, row.is_collapsed))
                    .into_any_element()
            } else {
                div().flex_none().size(px(16.)).into_any_element()
            };

            let detail_text = span.detail.clone().or_else(|| span.model.clone());
            let name_cell = div()
                .when(!narrow, |d| {
                    d.flex_none()
                        .w(NAME_COL_W)
                        .h_full()
                        .border_r_1()
                        .border_color(look.line)
                })
                .when(narrow, |d| d.w_full().h(px(24.)))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(5.))
                .overflow_hidden()
                .child(guides)
                .child(chev_slot)
                .child(kind_icon_tile(span.kind, failed, px(20.), &look))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if failed { look.error.ink } else { look.ink })
                        .child(span.name.clone()),
                )
                .when(!hide_detail, |d| {
                    d.when_some(detail_text, |d, det| {
                        d.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(11.5))
                                .text_color(look.muted)
                                .child(det),
                        )
                    })
                })
                .when(row.hidden_count > 0, |d| {
                    d.child(
                        div()
                            .flex_none()
                            .px(px(5.))
                            .py(px(1.))
                            .rounded_full()
                            .bg(look.chip)
                            .font(tnum_font.clone())
                            .text_size(px(10.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.muted)
                            .child(format!("+{}", row.hidden_count)),
                    )
                })
                .when(running, |d| {
                    d.child(mini_spinner(look.brand_fg, spin_angle))
                })
                .when(failed, |d| d.child(warn_icon(look.error.ink)));

            // Track bar + folded child marks + smart duration/cost label + Slowest badge
            let rolled_cost = if row.has_children {
                let c = span_descendant_cost(span);
                (c > 0.0).then_some(c)
            } else {
                span.cost.filter(|c| c.is_finite() && *c > 0.0)
            };
            let dur_tag = match rolled_cost {
                Some(c) => format!("{} · {}", format_trace_duration(dur), (self.format_cost)(c)),
                None => format_trace_duration(dur),
            };
            let track_px = if narrow {
                (eff_w - 24.0).max(160.0)
            } else {
                (eff_w - f32::from(NAME_COL_W) - 8.0).max(180.0)
            };
            let tag_px = dur_tag.len() as f32 * 6.4 + if is_slowest { 58.0 } else { 0.0 } + 8.0;
            let bar_end_px = (left_f + width_f) * track_px;
            let bar_w_px = width_f * track_px;
            let bar_start_px = left_f * track_px;
            let place_after = bar_end_px + 6.0 + tag_px <= track_px;
            let place_inside = !place_after && bar_w_px >= tag_px + 10.0 && !row.is_collapsed;
            let place_before = !place_after && !place_inside && bar_start_px >= tag_px + 6.0;

            let bar_top = if narrow { px(4.) } else { px(8.) };
            let mut bar = div()
                .absolute()
                .top(bar_top)
                .left(relative(left_f))
                .w(relative(width_f))
                .min_w(px(3.))
                .h(BAR_H)
                .rounded(px(5.))
                .overflow_hidden()
                .bg(pal.bg)
                .border_1()
                .border_color(pal.edge)
                .flex()
                .items_center();

            if running {
                let sheen_left = -0.3 + sheen_frac * 1.3;
                bar = bar
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(relative(sheen_left))
                            .w(relative(0.35))
                            .bg(linear_gradient(
                                90.,
                                linear_color_stop(look.accent.opacity(0.0), 0.),
                                linear_color_stop(look.accent.opacity(0.18), 0.5),
                            )),
                    )
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .right_0()
                            .w(px(3.))
                            .bg(look.accent.opacity(0.75)),
                    );
            }

            if place_inside {
                bar = bar.child(
                    div()
                        .px(px(6.))
                        .font(tnum_font.clone())
                        .text_size(px(10.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(pal.ink)
                        .whitespace_nowrap()
                        .child(dur_tag.clone()),
                );
            }

            let mut track = div()
                .relative()
                .when(!narrow, |d| d.flex_1().min_w_0().h_full())
                .when(narrow, |d| d.w_full().h(px(24.)))
                .child(bar);

            // Folded child 6px marks overlaid at exact child time intervals
            if row.is_collapsed {
                let marks = collect_folded_marks(span, base, now_ms);
                for (ms, me, mk_kind, mk_failed) in marks {
                    let ml = (ms / range_ms).clamp(0.0, 0.995) as f32;
                    let mw = ((me - ms).max(0.0) / range_ms).clamp(0.0, 1.0 - ml as f64) as f32;
                    let mk_col = kind_palette(mk_kind, mk_failed, &look).mark;
                    track = track.child(
                        div()
                            .absolute()
                            .top(bar_top + px(5.))
                            .left(relative(ml))
                            .w(relative(mw))
                            .min_w(px(3.))
                            .h(px(6.))
                            .rounded(px(2.))
                            .bg(mk_col),
                    );
                }
            }

            if !place_inside {
                let tag_row = div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .whitespace_nowrap()
                    .child(
                        div()
                            .font(tnum_font.clone())
                            .text_size(px(11.))
                            .text_color(look.muted)
                            .child(dur_tag),
                    )
                    .when(is_slowest, |d| {
                        d.child(
                            div()
                                .h(px(17.))
                                .px(px(5.))
                                .rounded_full()
                                .bg(look.slow_bg)
                                .flex()
                                .items_center()
                                .text_size(px(10.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.slow_fg)
                                .child("Slowest"),
                        )
                    });

                let tag_pos = if place_before {
                    div()
                        .absolute()
                        .top(bar_top)
                        .h(BAR_H)
                        .right(relative(1.0 - left_f))
                        .mr(px(6.))
                        .flex()
                        .items_center()
                        .child(tag_row)
                } else {
                    div()
                        .absolute()
                        .top(bar_top)
                        .h(BAR_H)
                        .left(relative((left_f + width_f).min(0.98)))
                        .ml(px(6.))
                        .flex()
                        .items_center()
                        .child(tag_row)
                };
                track = track.child(tag_pos);
            } else if is_slowest {
                track = track.child(
                    div()
                        .absolute()
                        .top(bar_top)
                        .h(BAR_H)
                        .left(relative((left_f + width_f).min(0.92)))
                        .ml(px(6.))
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .h(px(17.))
                                .px(px(5.))
                                .rounded_full()
                                .bg(look.slow_bg)
                                .flex()
                                .items_center()
                                .text_size(px(10.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.slow_fg)
                                .child("Slowest"),
                        ),
                );
            }

            // Floating details popover anchored to open row
            let details_pop = is_open.then(|| {
                let pop = render_details_popover(
                    &self.id,
                    span,
                    base,
                    now_ms,
                    controlled_open,
                    &state,
                    &self.on_open_change,
                    &self.format_cost,
                    &look,
                    &tnum_font,
                );
                deferred(
                    div()
                        .absolute()
                        .top_full()
                        .right(px(12.))
                        .mt(px(4.))
                        .child(pop),
                )
                .with_priority(10)
            });

            let st_h = state.clone();
            let sid_h = span.id.clone();
            let st_c = state.clone();
            let sid_c = span.id.clone();
            let cb_open = self.on_open_change.clone();
            let fh_row = focus.clone();

            let row_bg = if is_open {
                look.selected
            } else if is_hov {
                look.hover
            } else {
                Hsla::transparent_black()
            };

            let row_el = div()
                .id(ElementId::from((
                    self.id.clone(),
                    format!("row-{}", span.id),
                )))
                .role(Role::TreeItem)
                .aria_label(span.name.clone())
                .aria_selected(is_open)
                .when(row.has_children, |d| d.aria_expanded(!row.is_collapsed))
                .test_support()
                .relative()
                .w_full()
                .h(if narrow { ROW_H_NARROW } else { ROW_H_WIDE })
                .border_b_1()
                .border_color(look.grid)
                .bg(row_bg)
                .when(is_focused, |d| d.border_1().border_color(look.accent))
                .flex()
                .when(!narrow, |d| d.flex_row().items_center())
                .when(narrow, |d| d.flex_col())
                .cursor(CursorStyle::PointingHand)
                .on_hover(move |inside, _, cx| {
                    st_h.update(cx, |s, cx| {
                        let next = if *inside {
                            Some(sid_h.clone())
                        } else if s.hovered_id.as_ref() == Some(&sid_h) {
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
                .on_click(move |_, window, cx| {
                    fh_row.focus(window, cx);
                    let next = if is_open { None } else { Some(sid_c.clone()) };
                    st_c.update(cx, |s, cx| {
                        s.focused_id = Some(sid_c.clone());
                        if !controlled_open {
                            s.open_id = next.clone();
                        }
                        cx.notify();
                    });
                    if let Some(cb) = &cb_open {
                        cb(next.as_ref(), window, cx);
                    }
                })
                .child(name_cell)
                .child(track)
                .when_some(details_pop, |d, p| d.child(p));

            rows_wrap = rows_wrap.child(row_el);
        }

        // Keyboard navigation on tree container
        let st_key = state.clone();
        let nav_k = nav_rows;
        let col_l_k = collapsed_rc;
        let col_s_k = collapsed_set_rc;
        let cb_col_k = self.on_collapsed_change;
        let cb_open_k = self.on_open_change;
        let cur_open_k = open_id;

        let tree_body = div()
            .id(ElementId::from((self.id.clone(), "tree")))
            .role(Role::Tree)
            .aria_label("Execution trace spans")
            .test_support()
            .track_focus(&focus)
            .w_full()
            .flex()
            .flex_col()
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                let key = ev.keystroke.key.as_str();
                if key == "escape" {
                    if cur_open_k.is_some() {
                        if !controlled_open {
                            st_key.update(cx, |s, cx| {
                                s.open_id = None;
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &cb_open_k {
                            cb(None, window, cx);
                        }
                    }
                    return;
                }
                if nav_k.is_empty() {
                    return;
                }
                let cur_id = st_key
                    .read(cx)
                    .focused_id
                    .clone()
                    .unwrap_or_else(|| nav_k[0].0.clone());
                let idx = nav_k
                    .iter()
                    .position(|(id, _, _, _, _)| id == &cur_id)
                    .unwrap_or(0);

                match key {
                    "down" => {
                        let next_id = nav_k[(idx + 1).min(nav_k.len() - 1)].0.clone();
                        st_key.update(cx, |s, cx| {
                            s.focused_id = Some(next_id);
                            cx.notify();
                        });
                    }
                    "up" => {
                        let next_id = nav_k[idx.saturating_sub(1)].0.clone();
                        st_key.update(cx, |s, cx| {
                            s.focused_id = Some(next_id);
                            cx.notify();
                        });
                    }
                    "home" => {
                        let next_id = nav_k[0].0.clone();
                        st_key.update(cx, |s, cx| {
                            s.focused_id = Some(next_id);
                            cx.notify();
                        });
                    }
                    "end" => {
                        let next_id = nav_k[nav_k.len() - 1].0.clone();
                        st_key.update(cx, |s, cx| {
                            s.focused_id = Some(next_id);
                            cx.notify();
                        });
                    }
                    "right" => {
                        let (ref id, _, has_kids, is_col, ref first_child) = nav_k[idx];
                        if has_kids && is_col {
                            let mut next = (*col_l_k).clone();
                            next.retain(|x| x != id);
                            if !controlled_collapsed {
                                let inner = next.clone();
                                st_key.update(cx, |s, cx| {
                                    s.collapsed = inner;
                                    cx.notify();
                                });
                            }
                            if let Some(cb) = &cb_col_k {
                                cb(&next, window, cx);
                            }
                        } else if let Some(fc) = first_child {
                            let fc = fc.clone();
                            st_key.update(cx, |s, cx| {
                                s.focused_id = Some(fc);
                                cx.notify();
                            });
                        }
                    }
                    "left" => {
                        let (ref id, ref parent_id, has_kids, is_col, _) = nav_k[idx];
                        if has_kids && !is_col {
                            let mut next = (*col_l_k).clone();
                            if !col_s_k.contains(id) {
                                next.push(id.clone());
                            }
                            if !controlled_collapsed {
                                let inner = next.clone();
                                st_key.update(cx, |s, cx| {
                                    s.collapsed = inner;
                                    cx.notify();
                                });
                            }
                            if let Some(cb) = &cb_col_k {
                                cb(&next, window, cx);
                            }
                        } else if let Some(pid) = parent_id {
                            let pid = pid.clone();
                            st_key.update(cx, |s, cx| {
                                s.focused_id = Some(pid);
                                cx.notify();
                            });
                        }
                    }
                    "enter" | "space" => {
                        let id = nav_k[idx].0.clone();
                        let next = if cur_open_k.as_ref() == Some(&id) {
                            None
                        } else {
                            Some(id)
                        };
                        if !controlled_open {
                            let inner = next.clone();
                            st_key.update(cx, |s, cx| {
                                s.open_id = inner;
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &cb_open_k {
                            cb(next.as_ref(), window, cx);
                        }
                    }
                    _ => {}
                }
            })
            .child(axis_header)
            .child(rows_wrap);

        let card = div()
            .w_full()
            .rounded(px(16.))
            .bg(look.card)
            .shadow(look.card_shadow)
            .flex()
            .flex_col()
            .child(stats_strip)
            .child(tree_body);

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

        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label("Trace waterfall")
            .relative()
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.w_full())
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .flex()
            .flex_col()
            .child(width_probe)
            .child(header)
            .child(card)
    }
}
