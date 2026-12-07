//! riff-uiux `CostWaterfall`: hierarchical agent run cost & token breakdown
//! with stepped waterfall bars, Cost/Tokens switcher, sub-agent folding with
//! indent guides, running sheen/spinner, Top badge, and expandable step details.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};
use std::f32::consts::TAU;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, ContentMask, CursorStyle, ElementId, Entity, FocusHandle, FontWeight,
    Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _,
    PathBuilder, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, canvas, div, font, point,
    prelude::FluentBuilder as _, px, relative,
};

use crate::paint::{format_grouped, paint_rounded, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    COL_COST, COL_IN, COL_OUT, COL_TIME, INDENT_STEP, KindPalette, Look, MEDIUM_BP, NAME_COL_MED,
    NAME_COL_WIDE, NARROW_BP, NARROW_ROW_HEIGHT, ROW_HEIGHT,
};

/// Active metric view for [`CostWaterfall`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WaterfallMode {
    #[default]
    Cost,
    Tokens,
}

impl WaterfallMode {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "cost" => Some(Self::Cost),
            "tokens" => Some(Self::Tokens),
            _ => None,
        }
    }
}

/// Kind of step in an agent run tree.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StepKind {
    Agent,
    #[default]
    Llm,
    Tool,
}

impl StepKind {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "agent" => Some(Self::Agent),
            "llm" => Some(Self::Llm),
            "tool" => Some(Self::Tool),
            _ => None,
        }
    }

    pub fn detail_labels(self) -> (&'static str, &'static str) {
        match self {
            Self::Agent => ("Task", "Result"),
            Self::Llm => ("Prompt", "Response"),
            Self::Tool => ("Input", "Output"),
        }
    }
}

/// Execution status of one step or the overall run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StepStatus {
    Running,
    #[default]
    Done,
    Failed,
}

impl StepStatus {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "running" => Some(Self::Running),
            "done" => Some(Self::Done),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }
}

/// One node in a [`CostWaterfall`] run hierarchy.
#[derive(Clone, Debug)]
pub struct WaterfallStep {
    pub id: SharedString,
    pub label: SharedString,
    pub kind: StepKind,
    pub model: Option<SharedString>,
    pub cost: f64,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub duration_ms: u64,
    pub status: StepStatus,
    pub input: Option<SharedString>,
    pub output: Option<SharedString>,
    pub error: Option<SharedString>,
    pub children: Vec<WaterfallStep>,
}

impl WaterfallStep {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        kind: StepKind,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind,
            model: None,
            cost: 0.0,
            tokens_in: 0,
            tokens_out: 0,
            duration_ms: 0,
            status: StepStatus::Done,
            input: None,
            output: None,
            error: None,
            children: Vec::new(),
        }
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        let m = model.into();
        self.model = (!m.is_empty()).then_some(m);
        self
    }

    pub fn cost(mut self, cost: f64) -> Self {
        self.cost = if cost.is_finite() { cost } else { 0.0 };
        self
    }

    pub fn tokens(mut self, tokens_in: u64, tokens_out: u64) -> Self {
        self.tokens_in = tokens_in;
        self.tokens_out = tokens_out;
        self
    }

    pub fn duration_ms(mut self, ms: u64) -> Self {
        self.duration_ms = ms;
        self
    }

    pub fn status(mut self, status: StepStatus) -> Self {
        self.status = status;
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

    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        let s = error.into();
        self.error = (!s.is_empty()).then_some(s);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = WaterfallStep>) -> Self {
        self.children = children.into_iter().collect();
        self
    }
}

/// Deterministic pin overrides for stories and visual verification.
#[derive(Clone, Debug, Default)]
pub struct CostWaterfallPin {
    pub freeze: Option<Duration>,
}

/// Formats USD cost matching upstream riff-uiux `format_cost`.
pub fn format_cost(n: f64) -> String {
    if !n.is_finite() || n == 0.0 {
        return "$0".to_owned();
    }
    if n < 0.0 {
        return format!("\u{2212}{}", format_cost(-n));
    }
    if n < 0.001 {
        "<$0.001".to_owned()
    } else if n < 0.01 {
        format!("${n:.3}")
    } else if n < 10.0 {
        format!("${n:.2}")
    } else {
        format!("${}", format_grouped(n.round() as u64))
    }
}

/// Formats token counts matching upstream riff-uiux `format_tokens`.
pub fn format_tokens(n: u64) -> String {
    if n < 1000 {
        format!("{n}")
    } else if n < 100_000 {
        format!("{:.1}k", n as f64 / 1000.0)
    } else if n < 999_500 {
        format!("{}k", (n as f64 / 1000.0).round() as u64)
    } else {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    }
}

/// Formats durations in milliseconds matching upstream riff-uiux `format_duration`.
pub fn format_duration(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms}ms")
    } else if ms < 10_000 {
        format!("{:.1}s", ms as f64 / 1000.0)
    } else if ms < 60_000 {
        format!("{}s", (ms as f64 / 1000.0).round() as u64)
    } else if ms < 3_600_000 {
        let total_s = (ms as f64 / 1000.0).round() as u64;
        format!("{}m {:02}s", total_s / 60, total_s % 60)
    } else if ms < 86_400_000 {
        let total_m = (ms as f64 / 60_000.0).round() as u64;
        format!("{}h {:02}m", total_m / 60, total_m % 60)
    } else {
        let total_h = (ms as f64 / 3_600_000.0).round() as u64;
        format!("{}d {}h", total_h / 24, total_h % 24)
    }
}

/// Nice axis ceiling matching upstream `y(...)`.
pub(crate) fn nice_ceiling(max_val: f64, mode: WaterfallMode) -> f64 {
    let floor = match mode {
        WaterfallMode::Cost => 0.1,
        WaterfallMode::Tokens => 10_000.0,
    };
    let e = (max_val * 1.08).max(floor);
    let mag = 10f64.powf(e.log10().floor());
    for mult in [1.0, 1.2, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0] {
        if mult * mag >= e - 1e-12 {
            return mult * mag;
        }
    }
    10.0 * mag
}

/// Axis tick step matching upstream `re(range, target)`.
pub(crate) fn tick_step(range: f64, track_width_px: f32) -> f64 {
    let w = if track_width_px > 1.0 {
        track_width_px
    } else {
        400.0
    };
    let target = (w / 90.0).round().clamp(2.0, 6.0) as usize;
    let raw = (range / target as f64).max(1e-9);
    let mag = 10f64.powf(raw.log10().floor());
    for mult in [1.0, 2.0, 5.0, 10.0] {
        if mult * mag >= raw - 1e-12 {
            return mult * mag;
        }
    }
    10.0 * mag
}

pub(crate) fn compute_ticks(range: f64, track_width_px: f32) -> Vec<f64> {
    let step = tick_step(range, track_width_px);
    let mut ticks = Vec::new();
    let mut cur = 0.0;
    let limit = range - step * 0.01;
    for _ in 0..12 {
        if cur >= limit {
            break;
        }
        ticks.push(cur);
        cur += step;
    }
    ticks
}

#[derive(Clone, Debug)]
pub(crate) struct FlattenedRow {
    pub step: WaterfallStep,
    pub depth: usize,
    pub parent_id: Option<SharedString>,
    pub ancestors: Vec<SharedString>,
    pub has_children: bool,
    pub descendant_count: usize,
    pub total_cost: f64,
    pub total_in: u64,
    pub total_out: u64,
    pub bar_lo: f64,
    pub bar_hi: f64,
    pub is_credit: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct WaterfallLayout {
    pub rows: Vec<FlattenedRow>,
    pub total_cost: f64,
    pub total_in: u64,
    pub total_out: u64,
    pub max_cum: f64,
    pub top_id: Option<SharedString>,
    pub top_label: Option<SharedString>,
    pub top_cost: f64,
    pub top_tokens: u64,
    pub show_top_badge: bool,
    pub derived_status: StepStatus,
}

struct Rollup {
    cost: f64,
    tokens_in: u64,
    tokens_out: u64,
    descendants: usize,
}

fn rollup_step(step: &WaterfallStep, map: &mut HashMap<SharedString, Rollup>) -> Rollup {
    let mut cost = step.cost;
    let mut tokens_in = step.tokens_in;
    let mut tokens_out = step.tokens_out;
    let mut descendants = 0usize;
    for child in &step.children {
        let r = rollup_step(child, map);
        cost += r.cost;
        tokens_in += r.tokens_in;
        tokens_out += r.tokens_out;
        descendants += 1 + r.descendants;
    }
    map.insert(
        step.id.clone(),
        Rollup {
            cost,
            tokens_in,
            tokens_out,
            descendants,
        },
    );
    Rollup {
        cost,
        tokens_in,
        tokens_out,
        descendants,
    }
}

pub(crate) fn compute_waterfall(steps: &[WaterfallStep], mode: WaterfallMode) -> WaterfallLayout {
    let mut rollups = HashMap::new();
    let mut total_cost = 0.0;
    let mut total_in = 0u64;
    let mut total_out = 0u64;
    for s in steps {
        let r = rollup_step(s, &mut rollups);
        total_cost += r.cost;
        total_in += r.tokens_in;
        total_out += r.tokens_out;
    }

    let mut rows = Vec::new();
    let mut cursor = 0.0f64;
    let mut max_cum = 0.0f64;
    let mut any_running = false;
    let mut any_failed = false;
    let mut priced_leaves = 0usize;
    let mut top_metric = -1.0f64;
    let mut top_id: Option<SharedString> = None;
    let mut top_label: Option<SharedString> = None;
    let mut top_cost = 0.0f64;
    let mut top_tokens = 0u64;

    #[allow(clippy::too_many_arguments)]
    fn walk(
        list: &[WaterfallStep],
        depth: usize,
        parent: Option<SharedString>,
        ancestors: &[SharedString],
        mode: WaterfallMode,
        rollups: &HashMap<SharedString, Rollup>,
        cursor: &mut f64,
        max_cum: &mut f64,
        rows: &mut Vec<FlattenedRow>,
        any_running: &mut bool,
        any_failed: &mut bool,
        priced_leaves: &mut usize,
        top_metric: &mut f64,
        top_id: &mut Option<SharedString>,
        top_label: &mut Option<SharedString>,
        top_cost: &mut f64,
        top_tokens: &mut u64,
    ) {
        for s in list {
            match s.status {
                StepStatus::Running => *any_running = true,
                StepStatus::Failed => *any_failed = true,
                StepStatus::Done => {}
            }
            let r = &rollups[&s.id];
            let start = *cursor;
            let own_val = match mode {
                WaterfallMode::Cost => s.cost,
                WaterfallMode::Tokens => (s.tokens_in + s.tokens_out) as f64,
            };
            *cursor += own_val;
            let idx = rows.len();
            rows.push(FlattenedRow {
                step: s.clone(),
                depth,
                parent_id: parent.clone(),
                ancestors: ancestors.to_vec(),
                has_children: !s.children.is_empty(),
                descendant_count: r.descendants,
                total_cost: r.cost,
                total_in: r.tokens_in,
                total_out: r.tokens_out,
                bar_lo: start,
                bar_hi: *cursor,
                is_credit: mode == WaterfallMode::Cost && r.cost < 0.0,
            });

            if !s.children.is_empty() {
                let mut next_anc = ancestors.to_vec();
                next_anc.push(s.id.clone());
                walk(
                    &s.children,
                    depth + 1,
                    Some(s.id.clone()),
                    &next_anc,
                    mode,
                    rollups,
                    cursor,
                    max_cum,
                    rows,
                    any_running,
                    any_failed,
                    priced_leaves,
                    top_metric,
                    top_id,
                    top_label,
                    top_cost,
                    top_tokens,
                );
            }

            let end = *cursor;
            let lo = start.min(end).max(0.0);
            let hi = start.max(end).max(0.0);
            rows[idx].bar_lo = lo;
            rows[idx].bar_hi = hi;
            *max_cum = max_cum.max(hi);

            if s.kind != StepKind::Agent {
                let leaf_tok = s.tokens_in + s.tokens_out;
                let metric = match mode {
                    WaterfallMode::Cost => s.cost,
                    WaterfallMode::Tokens => leaf_tok as f64,
                };
                if metric > 0.0 {
                    *priced_leaves += 1;
                    if metric > *top_metric {
                        *top_metric = metric;
                        *top_id = Some(s.id.clone());
                        *top_label = Some(s.label.clone());
                        *top_cost = s.cost;
                        *top_tokens = leaf_tok;
                    }
                }
            }
        }
    }

    walk(
        steps,
        0,
        None,
        &[],
        mode,
        &rollups,
        &mut cursor,
        &mut max_cum,
        &mut rows,
        &mut any_running,
        &mut any_failed,
        &mut priced_leaves,
        &mut top_metric,
        &mut top_id,
        &mut top_label,
        &mut top_cost,
        &mut top_tokens,
    );

    let derived_status = if any_running {
        StepStatus::Running
    } else if any_failed && steps.last().is_some_and(|s| s.status == StepStatus::Failed) {
        StepStatus::Failed
    } else {
        StepStatus::Done
    };

    WaterfallLayout {
        rows,
        total_cost,
        total_in,
        total_out,
        max_cum,
        top_id,
        top_label,
        top_cost,
        top_tokens,
        show_top_badge: priced_leaves > 1,
        derived_status,
    }
}

/// Built-in sample run matching riff-uiux `CostWaterfall` stories & demos.
pub fn default_steps() -> Vec<WaterfallStep> {
    vec![
        WaterfallStep::new("plan", "Plan migration", StepKind::Llm)
            .model("claude-sonnet-4")
            .cost(0.018)
            .tokens(3_400, 920)
            .duration_ms(1_420)
            .input("Inspect billing schema diff and plan zero-downtime migration steps.")
            .output(
                "Identified 3 tables to backfill, 1 index to add concurrently, and 2 API adapters.",
            ),
        WaterfallStep::new("research", "Codebase researcher", StepKind::Agent)
            .duration_ms(6_840)
            .input("Find every checkout caller reading legacy tax_rate columns.")
            .output("Found 14 references across 5 files; verified read-only fallback path.")
            .children([
                WaterfallStep::new("grep", "search_code", StepKind::Tool)
                    .cost(0.002)
                    .tokens(620, 180)
                    .duration_ms(410)
                    .input("pattern: \"tax_rate\", path: \"services/checkout\"")
                    .output("14 matches across 5 files"),
                WaterfallStep::new("read-diff", "Analyze callers", StepKind::Llm)
                    .model("claude-opus-4")
                    .cost(0.084)
                    .tokens(14_200, 2_850)
                    .duration_ms(4_120)
                    .input("Summarize nullable tax_rate call sites and flag unsafe assumptions.")
                    .output("checkout_total.rs:88 unwraps tax_rate directly; guard with fallback."),
                WaterfallStep::new("schema-check", "validate_schema", StepKind::Tool)
                    .cost(0.004)
                    .tokens(480, 140)
                    .duration_ms(890)
                    .status(StepStatus::Failed)
                    .input("env: \"staging-eu\", migration: \"20261207_tax_rate\"")
                    .error("Timeout waiting for staging lock on billing_invoices after 800ms"),
                WaterfallStep::new("cache-credit", "Prompt cache credit", StepKind::Llm)
                    .model("claude-sonnet-4")
                    .cost(-0.009)
                    .tokens(4_100, 0)
                    .duration_ms(180)
                    .input("Cached repository context prefix (4.1k tokens)")
                    .output("Applied prompt cache read discount"),
            ]),
        WaterfallStep::new("write-patch", "Draft migration patch", StepKind::Llm)
            .model("claude-sonnet-4")
            .cost(0.042)
            .tokens(9_800, 1_960)
            .duration_ms(2_650)
            .input("Generate safe fallback in checkout_total.rs and lock_timeout migration.")
            .output("Updated 2 files with 3s lock_timeout and unit coverage."),
        WaterfallStep::new("run-tests", "run_test_suite", StepKind::Tool)
            .cost(0.003)
            .tokens(510, 220)
            .duration_ms(3_180)
            .input("cargo nextest run -p checkout-billing")
            .output("42 passed, 0 failed in 3.1s"),
    ]
}

type ModeCb = Arc<dyn Fn(WaterfallMode, &mut Window, &mut App)>;
type CollapsedCb = Arc<dyn Fn(BTreeSet<SharedString>, &mut Window, &mut App)>;
type OpenCb = Arc<dyn Fn(Option<SharedString>, &mut Window, &mut App)>;
type CostFormatFn = Arc<dyn Fn(f64) -> String>;

struct WaterfallState {
    mode: WaterfallMode,
    collapsed: BTreeSet<SharedString>,
    open_id: Option<SharedString>,
    focused_id: Option<SharedString>,
    hovered_id: Option<SharedString>,
    focus: FocusHandle,
    root_width: Cell<Pixels>,
    track_width: Cell<Pixels>,
    started: Instant,
}

/// Interactive stepped cost & token waterfall for hierarchical agent runs.
#[derive(IntoElement)]
pub struct CostWaterfall {
    id: ElementId,
    title: SharedString,
    task: Option<SharedString>,
    steps: Vec<WaterfallStep>,
    status: Option<StepStatus>,
    mode: Option<WaterfallMode>,
    default_mode: WaterfallMode,
    collapsed: Option<BTreeSet<SharedString>>,
    default_collapsed: BTreeSet<SharedString>,
    open_id: Option<Option<SharedString>>,
    default_open_id: Option<SharedString>,
    max_height: Option<Pixels>,
    width: Option<Pixels>,
    format_cost: Option<CostFormatFn>,
    on_mode_change: Option<ModeCb>,
    on_collapsed_change: Option<CollapsedCb>,
    on_open_change: Option<OpenCb>,
    pin: Option<CostWaterfallPin>,
}

impl CostWaterfall {
    pub fn new(id: impl Into<ElementId>, steps: impl IntoIterator<Item = WaterfallStep>) -> Self {
        Self {
            id: id.into(),
            title: "Run cost".into(),
            task: None,
            steps: steps.into_iter().collect(),
            status: None,
            mode: None,
            default_mode: WaterfallMode::Cost,
            collapsed: None,
            default_collapsed: BTreeSet::new(),
            open_id: None,
            default_open_id: None,
            max_height: None,
            width: None,
            format_cost: None,
            on_mode_change: None,
            on_collapsed_change: None,
            on_open_change: None,
            pin: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        let t = title.into();
        if !t.is_empty() {
            self.title = t;
        }
        self
    }

    pub fn task(mut self, task: impl Into<SharedString>) -> Self {
        let t = task.into();
        self.task = (!t.is_empty()).then_some(t);
        self
    }

    pub fn status(mut self, status: StepStatus) -> Self {
        self.status = Some(status);
        self
    }

    pub fn mode(mut self, mode: WaterfallMode) -> Self {
        self.mode = Some(mode);
        self
    }

    pub fn default_mode(mut self, mode: WaterfallMode) -> Self {
        self.default_mode = mode;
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

    pub fn open_id(mut self, id: Option<impl Into<SharedString>>) -> Self {
        self.open_id = Some(id.map(Into::into));
        self
    }

    pub fn default_open_id(mut self, id: impl Into<SharedString>) -> Self {
        self.default_open_id = Some(id.into());
        self
    }

    pub fn max_height(mut self, max_h: Pixels) -> Self {
        self.max_height = Some(max_h);
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn format_cost(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.format_cost = Some(Arc::new(f));
        self
    }

    pub fn on_mode_change(
        mut self,
        cb: impl Fn(WaterfallMode, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_mode_change = Some(Arc::new(cb));
        self
    }

    pub fn on_collapsed_change(
        mut self,
        cb: impl Fn(BTreeSet<SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_collapsed_change = Some(Arc::new(cb));
        self
    }

    pub fn on_open_change(
        mut self,
        cb: impl Fn(Option<SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Arc::new(cb));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: CostWaterfallPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

fn icon_sparkle(color: Hsla) -> AnyElement {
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
                    let mut pb = PathBuilder::fill();
                    pb.move_to(pt(7.0, 1.0));
                    pb.line_to(pt(8.6, 5.4));
                    pb.line_to(pt(13.0, 7.0));
                    pb.line_to(pt(8.6, 8.6));
                    pb.line_to(pt(7.0, 13.0));
                    pb.line_to(pt(5.4, 8.6));
                    pb.line_to(pt(1.0, 7.0));
                    pb.line_to(pt(5.4, 5.4));
                    pb.close();
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_chevron(color: Hsla, expanded: bool) -> AnyElement {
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
                    let mut pb = PathBuilder::stroke(px(1.4));
                    if expanded {
                        pb.move_to(pt(3.0, 4.5));
                        pb.line_to(pt(6.0, 7.8));
                        pb.line_to(pt(9.0, 4.5));
                    } else {
                        pb.move_to(pt(4.5, 3.0));
                        pb.line_to(pt(7.8, 6.0));
                        pb.line_to(pt(4.5, 9.0));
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

fn icon_spinner_mini(color: Hsla, track: Hsla, elapsed_ms: f32) -> AnyElement {
    let angle = ((elapsed_ms % 800.0) / 800.0) * TAU;
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let c = b.center();
                    let r = (b.size.width.as_f32() * 0.36).max(2.0);
                    let mut ring = PathBuilder::stroke(px(1.4));
                    for i in 0..=20 {
                        let a = (i as f32 / 20.0) * TAU;
                        let p = point(c.x + px(a.cos() * r), c.y + px(a.sin() * r));
                        if i == 0 {
                            ring.move_to(p);
                        } else {
                            ring.line_to(p);
                        }
                    }
                    if let Ok(p) = ring.build() {
                        window.paint_path(p, track);
                    }
                    let mut arc = PathBuilder::stroke(px(1.5));
                    let span = TAU * 0.28;
                    for i in 0..=10 {
                        let a = angle + (i as f32 / 10.0) * span;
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

struct BarDrawSpec {
    lo_frac: f32,
    hi_frac: f32,
    out_share: f32,
    palette: KindPalette,
    is_credit: bool,
    is_running: bool,
    show_out_split: bool,
    shine: Hsla,
    grid: Hsla,
    tick_fracs: Vec<f32>,
    elapsed_ms: f32,
    height: Pixels,
}

fn waterfall_bar(spec: BarDrawSpec) -> AnyElement {
    let h = spec.height;
    div()
        .relative()
        .w_full()
        .h(h)
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    if b.size.width <= px(0.) || b.size.height <= px(0.) {
                        return;
                    }
                    // Background vertical grid lines at axis ticks
                    for &tf in &spec.tick_fracs {
                        let gx = b.left() + b.size.width * tf;
                        let mut gb = PathBuilder::stroke(px(1.));
                        gb.move_to(point(gx, b.top()));
                        gb.line_to(point(gx, b.bottom()));
                        if let Ok(p) = gb.build() {
                            window.paint_path(p, spec.grid);
                        }
                    }

                    let bar_h = if h <= px(12.) {
                        b.size.height
                    } else {
                        px(14.).min(b.size.height)
                    };
                    let bar_y = b.top() + (b.size.height - bar_h) * 0.5;
                    let raw_left = b.left() + b.size.width * spec.lo_frac;
                    let raw_right = b.left() + b.size.width * spec.hi_frac;
                    let bar_w = (raw_right - raw_left).max(px(4.));
                    let bar_x = raw_left.min(b.right() - bar_w).max(b.left());
                    let bar_bounds = Bounds::new(point(bar_x, bar_y), gpui_kit::size(bar_w, bar_h));
                    let rad = px(4.).min(bar_h * 0.5);

                    paint_rounded(bar_bounds, rad, spec.palette.bg, window);

                    // Tokens output share split on right half of bar
                    if spec.show_out_split && spec.out_share > 0.01 && bar_w > px(4.) {
                        let out_w = bar_w * spec.out_share.clamp(0.0, 1.0);
                        let out_clip = Bounds::new(
                            point(bar_bounds.right() - out_w, bar_bounds.top()),
                            gpui_kit::size(out_w, bar_h),
                        );
                        window.with_content_mask(
                            Some(ContentMask { bounds: out_clip }),
                            |window| {
                                paint_rounded(bar_bounds, rad, spec.palette.out, window);
                            },
                        );
                    }

                    // Diagonal stripes for negative cost credits
                    if spec.is_credit {
                        window.with_content_mask(
                            Some(ContentMask { bounds: bar_bounds }),
                            |window| {
                                let step = 6.0f32;
                                let bh = bar_h.as_f32();
                                let bw = bar_w.as_f32();
                                let x_start = bar_bounds.left().as_f32() - bh;
                                let x_end = bar_bounds.left().as_f32() + bw + bh;
                                let mut cur = x_start;
                                let mut pb = PathBuilder::stroke(px(1.5));
                                while cur < x_end {
                                    pb.move_to(point(px(cur), bar_bounds.bottom()));
                                    pb.line_to(point(px(cur + bh), bar_bounds.top()));
                                    cur += step;
                                }
                                if let Ok(p) = pb.build() {
                                    window.paint_path(p, spec.palette.edge.opacity(0.7));
                                }
                            },
                        );
                    }

                    // Running sheen sweep
                    if spec.is_running {
                        let phase = (spec.elapsed_ms % 1400.0) / 1400.0;
                        let sweep_w = (bar_w.as_f32() * 0.45).max(16.0);
                        let sx = bar_bounds.left().as_f32() - sweep_w
                            + (bar_w.as_f32() + sweep_w * 2.0) * phase;
                        let sheen_b = Bounds::new(
                            point(px(sx), bar_bounds.top()),
                            gpui_kit::size(px(sweep_w), bar_h),
                        );
                        window.with_content_mask(
                            Some(ContentMask { bounds: bar_bounds }),
                            |window| {
                                paint_rounded(sheen_b, px(2.), spec.shine.opacity(0.32), window);
                            },
                        );
                    }

                    // 1px stroke outline around bar
                    window.paint_quad(gpui_kit::quad(
                        bar_bounds,
                        gpui_kit::Corners::all(rad),
                        Hsla::transparent_black(),
                        gpui_kit::Edges::all(px(1.)),
                        spec.palette.edge,
                        gpui_kit::BorderStyle::Solid,
                    ));
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn kind_palette(kind: StepKind, status: StepStatus, look: &Look) -> KindPalette {
    if status == StepStatus::Failed {
        return look.error;
    }
    match kind {
        StepKind::Agent => look.agent,
        StepKind::Llm => look.llm,
        StepKind::Tool => look.tool,
    }
}

impl RenderOnce for CostWaterfall {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let init_mode = self.default_mode;
        let init_collapsed = self.default_collapsed.clone();
        let init_open = self.default_open_id.clone();
        let init_w = self.width.unwrap_or(px(0.));

        let state: Entity<WaterfallState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                WaterfallState {
                    mode: init_mode,
                    collapsed: init_collapsed,
                    open_id: init_open,
                    focused_id: None,
                    hovered_id: None,
                    focus: cx.focus_handle().tab_stop(true),
                    root_width: Cell::new(init_w),
                    track_width: Cell::new(px(400.)),
                    started: Instant::now(),
                }
            });

        let (
            own_mode,
            own_collapsed,
            own_open,
            focused_id,
            hovered_id,
            focus_handle,
            measured_w,
            measured_track_w,
            started,
        ) = {
            let s = state.read(cx);
            (
                s.mode,
                s.collapsed.clone(),
                s.open_id.clone(),
                s.focused_id.clone(),
                s.hovered_id.clone(),
                s.focus.clone(),
                s.root_width.get(),
                s.track_width.get(),
                s.started,
            )
        };

        let mode = self.mode.unwrap_or(own_mode);
        let collapsed = self.collapsed.clone().unwrap_or(own_collapsed);
        let open_id = match &self.open_id {
            Some(ctrl) => ctrl.clone(),
            None => own_open,
        };

        let eff_w = self.width.unwrap_or(measured_w);
        let narrow = eff_w > px(0.) && eff_w <= NARROW_BP;
        let medium = eff_w > NARROW_BP && eff_w <= MEDIUM_BP;

        let layout = compute_waterfall(&self.steps, mode);
        let run_status = self.status.unwrap_or(layout.derived_status);

        let reduce_motion = cx.reduce_motion();
        let frozen = self.pin.as_ref().and_then(|p| p.freeze);
        let elapsed_ms = if reduce_motion {
            0.0
        } else if let Some(at) = frozen {
            at.as_secs_f32() * 1000.0
        } else {
            if run_status == StepStatus::Running {
                window.request_animation_frame();
            }
            started.elapsed().as_secs_f32() * 1000.0
        };

        let fmt_cost: CostFormatFn = self
            .format_cost
            .clone()
            .unwrap_or_else(|| Arc::new(format_cost));

        let range = nice_ceiling(layout.max_cum, mode);
        let ticks = compute_ticks(range, measured_track_w.as_f32());
        let tick_fracs: Vec<f32> = ticks
            .iter()
            .map(|t| (*t / range).clamp(0.0, 1.0) as f32)
            .collect();

        // Filter visible rows (skip descendants of collapsed parents)
        let visible_rows: Vec<&FlattenedRow> = layout
            .rows
            .iter()
            .filter(|r| !r.ancestors.iter().any(|anc| collapsed.contains(anc)))
            .collect();

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let mode_controlled = self.mode.is_some();
        let collapsed_controlled = self.collapsed.is_some();
        let open_controlled = self.open_id.is_some();

        // Header (.ui-cwf__head)
        let mode_switch = {
            let make_tab = |target: WaterfallMode, lbl: &'static str| {
                let active = mode == target;
                let st_m = state.clone();
                let on_mode = self.on_mode_change.clone();
                div()
                    .id(ElementId::from((self.id.clone(), format!("mode-{lbl}"))))
                    .role(Role::Button)
                    .aria_label(lbl)
                    .test_support()
                    .h(px(24.))
                    .px(px(9.))
                    .rounded_full()
                    .when(active, |d| {
                        d.bg(look.card)
                            .shadow(look.card_shadow.clone())
                            .text_color(look.strong)
                    })
                    .when(!active, |d| d.text_color(look.muted))
                    .flex()
                    .items_center()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        if !mode_controlled {
                            st_m.update(cx, |s, cx| {
                                s.mode = target;
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &on_mode {
                            cb(target, window, cx);
                        }
                    })
                    .child(lbl)
            };

            div()
                .flex_none()
                .p(px(2.))
                .rounded_full()
                .bg(look.track)
                .flex()
                .items_center()
                .gap(px(2.))
                .child(make_tab(WaterfallMode::Cost, "Cost"))
                .child(make_tab(WaterfallMode::Tokens, "Tokens"))
        };

        let status_pill = {
            let (bg, fg, lbl) = match run_status {
                StepStatus::Running => (look.brand_bg, look.brand_fg, "Live"),
                StepStatus::Done => (look.ok_bg, look.ok_fg, "Done"),
                StepStatus::Failed => (look.error.bg, look.error_ink, "Failed"),
            };
            let pulse_alpha = if run_status == StepStatus::Running {
                let p = ((elapsed_ms % 1400.0) / 1400.0) * TAU;
                0.5 + 0.5 * p.cos()
            } else {
                0.0
            };
            div()
                .flex_none()
                .h(px(22.))
                .px(px(8.))
                .rounded_full()
                .bg(bg)
                .flex()
                .items_center()
                .gap(px(5.))
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(fg)
                .when(run_status == StepStatus::Running, |d| {
                    d.child(
                        div()
                            .flex_none()
                            .w(px(6.))
                            .h(px(6.))
                            .rounded_full()
                            .bg(fg.opacity(0.45 + 0.55 * pulse_alpha)),
                    )
                })
                .child(lbl)
        };

        let head = div()
            .w_full()
            .pt(px(8.))
            .px(px(12.))
            .pb(px(10.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(8.))
            .gap_y(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(icon_sparkle(look.accent))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(20.))
                            .text_color(look.strong)
                            .child(self.title.clone()),
                    ),
            )
            .when_some(self.task.clone(), |d, task| {
                d.child(
                    div()
                        .when(narrow, |el| el.w_full())
                        .when(!narrow, |el| el.flex_1().min_w_0())
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .child(task),
                )
            })
            .child(
                div()
                    .when(!narrow, |el| el.ml_auto())
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(mode_switch)
                    .child(status_pill),
            );

        // Summary 3-column stats bar
        let total_tokens = layout.total_in + layout.total_out;
        let top_btn: AnyElement =
            if let (Some(tid), Some(tlbl)) = (layout.top_id.clone(), layout.top_label.clone()) {
                let ancestors_to_unfold: Vec<SharedString> = layout
                    .rows
                    .iter()
                    .find(|r| r.step.id == tid)
                    .map(|r| r.ancestors.clone())
                    .unwrap_or_default();
                let st_top = state.clone();
                let on_open_top = self.on_open_change.clone();
                let on_col_top = self.on_collapsed_change.clone();
                let col_snap = collapsed.clone();
                let top_val_str = match mode {
                    WaterfallMode::Cost => fmt_cost(layout.top_cost),
                    WaterfallMode::Tokens => format_tokens(layout.top_tokens),
                };
                let hover_bg = look.hover;

                div()
                    .id(ElementId::from((self.id.clone(), "most-expensive")))
                    .role(Role::Button)
                    .aria_label(format!("Most expensive: {tlbl}"))
                    .test_support()
                    .w_full()
                    .py(px(12.))
                    .px(px(16.))
                    .hover(move |s| s.bg(hover_bg))
                    .cursor(CursorStyle::PointingHand)
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        let mut next_col = col_snap.clone();
                        let mut col_changed = false;
                        for anc in &ancestors_to_unfold {
                            if next_col.remove(anc) {
                                col_changed = true;
                            }
                        }
                        if col_changed {
                            if !collapsed_controlled {
                                st_top.update(cx, |s, _| s.collapsed = next_col.clone());
                            }
                            if let Some(cb) = &on_col_top {
                                cb(next_col, window, cx);
                            }
                        }
                        if !open_controlled {
                            st_top.update(cx, |s, cx| {
                                s.open_id = Some(tid.clone());
                                s.focused_id = Some(tid.clone());
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &on_open_top {
                            cb(Some(tid.clone()), window, cx);
                        }
                    })
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(look.muted)
                            .child("Most expensive"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(6.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(look.strong)
                                    .child(tlbl),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .font(tnum_font.clone())
                                    .text_size(px(12.))
                                    .text_color(look.muted)
                                    .child(top_val_str),
                            ),
                    )
                    .into_any_element()
            } else {
                div()
                    .w_full()
                    .py(px(12.))
                    .px(px(16.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(look.muted)
                            .child("Most expensive"),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.faint)
                            .child("—"),
                    )
                    .into_any_element()
            };

        let stat_cost = div()
            .flex_1()
            .min_w_0()
            .py(px(12.))
            .px(px(16.))
            .border_r_1()
            .border_color(look.line)
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(look.muted)
                    .child("Total cost"),
            )
            .child(
                div()
                    .font(tnum_font.clone())
                    .text_size(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(24.))
                    .text_color(look.strong)
                    .child(fmt_cost(layout.total_cost)),
            );

        let stat_tokens = div()
            .flex_1()
            .min_w_0()
            .py(px(12.))
            .px(px(16.))
            .when(!narrow, |d| d.border_r_1().border_color(look.line))
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(look.muted)
                    .child("Total tokens"),
            )
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(6.))
                    .child(
                        div()
                            .font(tnum_font.clone())
                            .text_size(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(24.))
                            .text_color(look.strong)
                            .child(format_tokens(total_tokens)),
                    )
                    .child(
                        div()
                            .font(tnum_font.clone())
                            .text_size(px(11.5))
                            .text_color(look.muted)
                            .child(format!(
                                "{} in · {} out",
                                format_tokens(layout.total_in),
                                format_tokens(layout.total_out)
                            )),
                    ),
            );

        let stats_bar: AnyElement = if narrow {
            div()
                .w_full()
                .border_b_1()
                .border_color(look.line)
                .flex()
                .flex_col()
                .child(
                    div()
                        .w_full()
                        .border_b_1()
                        .border_color(look.line)
                        .flex()
                        .child(stat_cost)
                        .child(stat_tokens),
                )
                .child(top_btn)
                .into_any_element()
        } else {
            div()
                .w_full()
                .border_b_1()
                .border_color(look.line)
                .flex()
                .child(stat_cost)
                .child(stat_tokens)
                .child(div().flex_1().min_w_0().child(top_btn))
                .into_any_element()
        };

        // Table body
        let mut card = div()
            .w_full()
            .overflow_hidden()
            .rounded(px(16.))
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .flex()
            .flex_col()
            .child(stats_bar);

        if self.steps.is_empty() {
            card = card.child(
                div()
                    .w_full()
                    .py(px(36.))
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.))
                    .text_color(look.muted)
                    .child("No steps recorded yet"),
            );
        } else {
            // Column header (wide & medium)
            if !narrow {
                let name_w = if medium { NAME_COL_MED } else { NAME_COL_WIDE };
                let st_track = state.clone();
                let mut axis_labels = div().relative().flex_1().min_w_0().h(px(28.)).child(
                    canvas(
                        move |b: Bounds<Pixels>, window, cx| {
                            if b.size.width > px(1.) {
                                let s = st_track.read(cx);
                                if (s.track_width.get() - b.size.width).abs() > px(2.) {
                                    s.track_width.set(b.size.width);
                                    let st_n = st_track.clone();
                                    window.on_next_frame(move |_, cx| {
                                        st_n.update(cx, |_, cx| cx.notify());
                                    });
                                }
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                );

                for (&tv, &tf) in ticks.iter().zip(tick_fracs.iter()) {
                    let lbl = match mode {
                        WaterfallMode::Cost => fmt_cost(tv),
                        WaterfallMode::Tokens => format_tokens(tv.round() as u64),
                    };
                    axis_labels = axis_labels.child(
                        div()
                            .absolute()
                            .top(px(6.))
                            .left(relative(tf))
                            .ml(px(6.))
                            .font(tnum_font.clone())
                            .text_size(px(11.5))
                            .text_color(look.muted)
                            .child(lbl),
                    );
                }

                let val_col_title = if medium && mode == WaterfallMode::Tokens {
                    "Tokens"
                } else {
                    "Cost"
                };

                let col_head = div()
                    .w_full()
                    .h(px(28.))
                    .pl(px(10.))
                    .pr(px(16.))
                    .border_b_1()
                    .border_color(look.line)
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.muted)
                    .child(div().flex_none().w(name_w).pl(px(6.)).child("Step"))
                    .child(axis_labels)
                    .when(!medium, |d| {
                        d.child(div().flex_none().w(COL_IN).text_right().child("In"))
                            .child(div().flex_none().w(COL_OUT).text_right().child("Out"))
                    })
                    .child(
                        div()
                            .flex_none()
                            .w(COL_COST)
                            .text_right()
                            .child(val_col_title),
                    )
                    .child(div().flex_none().w(COL_TIME).text_right().child("Time"));

                card = card.child(col_head);
            }

            // Rows list
            let mut rows_wrap = div()
                .id(ElementId::from((self.id.clone(), "rows")))
                .w_full()
                .flex()
                .flex_col()
                .when_some(self.max_height, |d, mh| d.max_h(mh).overflow_y_scroll());

            let name_w = if medium { NAME_COL_MED } else { NAME_COL_WIDE };

            for row in &visible_rows {
                let step = &row.step;
                let is_open = open_id.as_ref() == Some(&step.id);
                let is_hov = hovered_id.as_ref() == Some(&step.id);
                let is_foc = focused_id.as_ref() == Some(&step.id);
                let is_collapsed = collapsed.contains(&step.id);
                let is_top = layout.show_top_badge && layout.top_id.as_ref() == Some(&step.id);
                let pal = kind_palette(step.kind, step.status, &look);

                let lo_frac = (row.bar_lo / range).clamp(0.0, 1.0) as f32;
                let hi_frac = (row.bar_hi / range).clamp(0.0, 1.0) as f32;
                let tot_tok = row.total_in + row.total_out;
                let out_share = if tot_tok > 0 {
                    row.total_out as f32 / tot_tok as f32
                } else {
                    0.0
                };

                // Indent guides + chevron + mark + name + Top badge + (+N folded)
                let mut name_cell = div()
                    .when(!narrow, |d| d.flex_none().w(name_w))
                    .when(narrow, |d| d.flex_1())
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(5.));

                for _ in 0..row.depth {
                    name_cell = name_cell.child(
                        div()
                            .flex_none()
                            .w(INDENT_STEP)
                            .h_full()
                            .flex()
                            .justify_center()
                            .child(div().w(px(1.)).h_full().bg(look.guide)),
                    );
                }

                if row.has_children {
                    let st_tog = state.clone();
                    let sid_tog = step.id.clone();
                    let col_snap = collapsed.clone();
                    let on_col = self.on_collapsed_change.clone();
                    name_cell = name_cell.child(
                        div()
                            .id(ElementId::from((
                                self.id.clone(),
                                format!("tog-{}", step.id),
                            )))
                            .role(Role::Button)
                            .aria_label(format!(
                                "{} {}",
                                if is_collapsed { "Expand" } else { "Collapse" },
                                step.label
                            ))
                            .test_support()
                            .flex_none()
                            .w(px(18.))
                            .h(px(18.))
                            .rounded(px(4.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                let mut next = col_snap.clone();
                                if next.contains(&sid_tog) {
                                    next.remove(&sid_tog);
                                } else {
                                    next.insert(sid_tog.clone());
                                }
                                if !collapsed_controlled {
                                    st_tog.update(cx, |s, cx| {
                                        s.collapsed = next.clone();
                                        cx.notify();
                                    });
                                }
                                if let Some(cb) = &on_col {
                                    cb(next, window, cx);
                                }
                            })
                            .child(icon_chevron(look.muted, !is_collapsed)),
                    );
                } else {
                    name_cell = name_cell.child(div().flex_none().w(px(6.)));
                }

                // Kind swatch tile (20x20 rounded 6px card containing 8x8 swatch)
                let mark_el: AnyElement = div()
                    .flex_none()
                    .size(px(20.))
                    .rounded(px(6.))
                    .bg(look.card)
                    .border_1()
                    .border_color(look.line)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(div().size(px(8.)).rounded(px(2.5)).bg(pal.mark))
                    .into_any_element();

                let meta_sub = step.model.clone();
                let label_wrap = div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .flex()
                    .items_baseline()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex_none()
                            .max_w_full()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(13.))
                            .when(row.has_children || is_open, |d| {
                                d.font_weight(FontWeight::MEDIUM)
                            })
                            .text_color(look.ink)
                            .child(step.label.clone()),
                    )
                    .when(!narrow, |d| {
                        d.when_some(meta_sub, |d, m| {
                            d.child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(12.))
                                    .text_color(look.muted)
                                    .child(m),
                            )
                        })
                    });

                name_cell = name_cell
                    .child(mark_el)
                    .child(label_wrap)
                    .when(
                        step.status == StepStatus::Running && !row.has_children,
                        |d| d.child(icon_spinner_mini(look.brand_fg, look.track, elapsed_ms)),
                    )
                    .when(step.status == StepStatus::Failed, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(look.error_ink)
                                .child("▲"),
                        )
                    })
                    .when(is_top, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .h(px(17.))
                                .px(px(5.))
                                .rounded_full()
                                .bg(look.top_bg)
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .line_height(px(17.))
                                .text_color(look.top_fg)
                                .child("Top"),
                        )
                    })
                    .when(is_collapsed && row.descendant_count > 0, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .h(px(17.))
                                .px(px(5.))
                                .rounded_full()
                                .bg(look.fill)
                                .font(tnum_font.clone())
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .line_height(px(17.))
                                .text_color(look.muted)
                                .child(format!("+{}", row.descendant_count)),
                        )
                    });

                let bar_el = waterfall_bar(BarDrawSpec {
                    lo_frac,
                    hi_frac,
                    out_share,
                    palette: pal,
                    is_credit: row.is_credit,
                    is_running: step.status == StepStatus::Running,
                    show_out_split: mode == WaterfallMode::Tokens,
                    shine: look.shine,
                    grid: look.grid,
                    tick_fracs: tick_fracs.clone(),
                    elapsed_ms,
                    height: if narrow { px(10.) } else { ROW_HEIGHT },
                });

                let val_str = if (medium || narrow) && mode == WaterfallMode::Tokens {
                    if tot_tok > 0 {
                        format_tokens(tot_tok)
                    } else {
                        "—".to_owned()
                    }
                } else {
                    fmt_cost(row.total_cost)
                };
                let in_str = if row.total_in > 0 {
                    format_tokens(row.total_in)
                } else {
                    "—".to_owned()
                };
                let out_str = if row.total_out > 0 {
                    format_tokens(row.total_out)
                } else {
                    "—".to_owned()
                };
                let time_str = format_duration(step.duration_ms);

                let st_hv = state.clone();
                let st_cl = state.clone();
                let sid_hv = step.id.clone();
                let sid_cl = step.id.clone();
                let on_open = self.on_open_change.clone();
                let cur_open_id = open_id.clone();

                let row_bg = if is_open || is_foc {
                    look.selected
                } else if is_hov {
                    look.hover
                } else {
                    Hsla::transparent_black()
                };

                let row_el = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("row-{}", step.id),
                    )))
                    .role(Role::Button)
                    .aria_label(step.label.clone())
                    .test_support()
                    .flex_none()
                    .w_full()
                    .bg(row_bg)
                    .border_b_1()
                    .border_color(look.line)
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(move |h, _, cx| {
                        st_hv.update(cx, |s, cx| {
                            let next = if *h {
                                Some(sid_hv.clone())
                            } else if s.hovered_id.as_ref() == Some(&sid_hv) {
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
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        let next = if cur_open_id.as_ref() == Some(&sid_cl) {
                            None
                        } else {
                            Some(sid_cl.clone())
                        };
                        if !open_controlled {
                            st_cl.update(cx, |s, cx| {
                                s.open_id = next.clone();
                                s.focused_id = Some(sid_cl.clone());
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &on_open {
                            cb(next, window, cx);
                        }
                    });

                let row_el = if narrow {
                    row_el
                        .h(NARROW_ROW_HEIGHT)
                        .px(px(12.))
                        .py(px(5.))
                        .flex()
                        .flex_col()
                        .justify_center()
                        .gap(px(4.))
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(name_cell)
                                .child(
                                    div()
                                        .flex_none()
                                        .font(tnum_font.clone())
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child(val_str.clone()),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .font(tnum_font.clone())
                                        .text_size(px(11.5))
                                        .text_color(look.muted)
                                        .child(time_str.clone()),
                                ),
                        )
                        .child(div().w_full().child(bar_el))
                } else {
                    row_el
                        .h(ROW_HEIGHT)
                        .pl(px(10.))
                        .pr(px(16.))
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(name_cell)
                        .child(div().flex_1().min_w_0().h_full().child(bar_el))
                        .when(!medium, |el| {
                            el.child(
                                div()
                                    .flex_none()
                                    .w(COL_IN)
                                    .text_right()
                                    .font(tnum_font.clone())
                                    .text_size(px(12.))
                                    .text_color(if row.total_in > 0 {
                                        look.text
                                    } else {
                                        look.faint
                                    })
                                    .child(in_str),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .w(COL_OUT)
                                    .text_right()
                                    .font(tnum_font.clone())
                                    .text_size(px(12.))
                                    .text_color(if row.total_out > 0 {
                                        look.text
                                    } else {
                                        look.faint
                                    })
                                    .child(out_str),
                            )
                        })
                        .child(
                            div()
                                .flex_none()
                                .w(COL_COST)
                                .text_right()
                                .font(tnum_font.clone())
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if row.is_credit { look.ok_fg } else { look.ink })
                                .child(val_str),
                        )
                        .child(
                            div()
                                .flex_none()
                                .w(COL_TIME)
                                .text_right()
                                .font(tnum_font.clone())
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child(time_str),
                        )
                };

                rows_wrap = rows_wrap.child(row_el);

                // Expanded details panel below open row (must be flex_none inside scroll)
                if is_open {
                    let (in_lbl, out_lbl) = step.kind.detail_labels();
                    let pad_left = px(16.) + INDENT_STEP * row.depth as f32;
                    let mut detail = div()
                        .flex_none()
                        .w_full()
                        .bg(look.selected)
                        .border_b_1()
                        .border_color(look.line)
                        .pl(if narrow { px(14.) } else { pad_left })
                        .pr(px(16.))
                        .py(px(10.))
                        .flex()
                        .flex_col()
                        .gap(px(8.));

                    if let Some(model) = &step.model {
                        detail = detail.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .text_size(px(11.5))
                                .text_color(look.muted)
                                .child(
                                    div()
                                        .px(px(6.))
                                        .py(px(1.))
                                        .rounded(px(4.))
                                        .bg(look.fill)
                                        .font_family(theme.font_mono.clone())
                                        .text_color(look.text)
                                        .child(model.clone()),
                                )
                                .child(div().font(tnum_font.clone()).child(format!(
                                    "{} in · {} out · {}",
                                    format_tokens(row.total_in),
                                    format_tokens(row.total_out),
                                    fmt_cost(row.total_cost)
                                ))),
                        );
                    }

                    if let Some(err) = &step.error {
                        detail = detail.child(
                            div()
                                .w_full()
                                .py(px(7.))
                                .px(px(10.))
                                .rounded(px(8.))
                                .bg(look.error.bg)
                                .border_1()
                                .border_color(look.error.edge)
                                .text_size(px(12.))
                                .line_height(px(17.))
                                .text_color(look.error_ink)
                                .child(err.clone()),
                        );
                    }

                    let mut pair_wrap = div()
                        .w_full()
                        .flex()
                        .when(narrow, |d| d.flex_col())
                        .gap(px(10.));

                    if let Some(inp) = &step.input {
                        pair_wrap = pair_wrap.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .p(px(8.))
                                .rounded(px(8.))
                                .bg(look.card)
                                .border_1()
                                .border_color(look.line)
                                .flex()
                                .flex_col()
                                .gap(px(3.))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.muted)
                                        .child(in_lbl),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .line_height(px(17.))
                                        .text_color(look.ink)
                                        .child(inp.clone()),
                                ),
                        );
                    }

                    if let Some(out) = &step.output {
                        pair_wrap = pair_wrap.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .p(px(8.))
                                .rounded(px(8.))
                                .bg(look.card)
                                .border_1()
                                .border_color(look.line)
                                .flex()
                                .flex_col()
                                .gap(px(3.))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.muted)
                                        .child(out_lbl),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .line_height(px(17.))
                                        .text_color(look.ink)
                                        .child(out.clone()),
                                ),
                        );
                    }

                    if step.input.is_some() || step.output.is_some() {
                        detail = detail.child(pair_wrap);
                    }

                    rows_wrap = rows_wrap.child(detail);
                }
            }

            card = card.child(rows_wrap);
        }

        // Keyboard navigation metadata
        let nav_rows: Vec<(
            SharedString,
            Option<SharedString>,
            bool,
            Option<SharedString>,
        )> = visible_rows
            .iter()
            .map(|r| {
                let first_child = r.step.children.first().map(|c| c.id.clone());
                (
                    r.step.id.clone(),
                    r.parent_id.clone(),
                    r.has_children,
                    first_child,
                )
            })
            .collect();

        let st_key = state.clone();
        let col_key = collapsed;
        let open_key = open_id;
        let on_col_key = self.on_collapsed_change.clone();
        let on_open_key = self.on_open_change.clone();
        let st_measure = state;

        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .track_focus(&focus_handle)
            .relative()
            .w_full()
            .when_some(self.width, |d, w| d.w(w))
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                if nav_rows.is_empty() {
                    return;
                }
                let cur_focus = st_key
                    .read(cx)
                    .focused_id
                    .clone()
                    .or_else(|| open_key.clone());
                let cur_pos = cur_focus
                    .as_ref()
                    .and_then(|id| nav_rows.iter().position(|(rid, _, _, _)| rid == id))
                    .unwrap_or(0);
                let key = ev.keystroke.key.as_str();

                match key {
                    "down" => {
                        cx.stop_propagation();
                        let next_id = nav_rows[(cur_pos + 1).min(nav_rows.len() - 1)].0.clone();
                        st_key.update(cx, |s, cx| {
                            s.focused_id = Some(next_id);
                            cx.notify();
                        });
                    }
                    "up" => {
                        cx.stop_propagation();
                        let prev_id = nav_rows[cur_pos.saturating_sub(1)].0.clone();
                        st_key.update(cx, |s, cx| {
                            s.focused_id = Some(prev_id);
                            cx.notify();
                        });
                    }
                    "home" => {
                        cx.stop_propagation();
                        let first_id = nav_rows[0].0.clone();
                        st_key.update(cx, |s, cx| {
                            s.focused_id = Some(first_id);
                            cx.notify();
                        });
                    }
                    "end" => {
                        cx.stop_propagation();
                        let last_id = nav_rows[nav_rows.len() - 1].0.clone();
                        st_key.update(cx, |s, cx| {
                            s.focused_id = Some(last_id);
                            cx.notify();
                        });
                    }
                    "right" => {
                        let (ref rid, _, has_ch, ref first_ch) = nav_rows[cur_pos];
                        if has_ch {
                            cx.stop_propagation();
                            if col_key.contains(rid) {
                                let mut next = col_key.clone();
                                next.remove(rid);
                                if !collapsed_controlled {
                                    st_key.update(cx, |s, cx| {
                                        s.collapsed = next.clone();
                                        cx.notify();
                                    });
                                }
                                if let Some(cb) = &on_col_key {
                                    cb(next, window, cx);
                                }
                            } else if let Some(fc) = first_ch {
                                st_key.update(cx, |s, cx| {
                                    s.focused_id = Some(fc.clone());
                                    cx.notify();
                                });
                            }
                        }
                    }
                    "left" => {
                        let (ref rid, ref pid, has_ch, _) = nav_rows[cur_pos];
                        if has_ch && !col_key.contains(rid) {
                            cx.stop_propagation();
                            let mut next = col_key.clone();
                            next.insert(rid.clone());
                            if !collapsed_controlled {
                                st_key.update(cx, |s, cx| {
                                    s.collapsed = next.clone();
                                    cx.notify();
                                });
                            }
                            if let Some(cb) = &on_col_key {
                                cb(next, window, cx);
                            }
                        } else if let Some(parent_id) = pid {
                            cx.stop_propagation();
                            st_key.update(cx, |s, cx| {
                                s.focused_id = Some(parent_id.clone());
                                cx.notify();
                            });
                        }
                    }
                    "enter" | "space" => {
                        cx.stop_propagation();
                        let rid = nav_rows[cur_pos].0.clone();
                        let next = if open_key.as_ref() == Some(&rid) {
                            None
                        } else {
                            Some(rid)
                        };
                        if !open_controlled {
                            st_key.update(cx, |s, cx| {
                                s.open_id = next.clone();
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &on_open_key {
                            cb(next, window, cx);
                        }
                    }
                    "escape" if open_key.is_some() => {
                        cx.stop_propagation();
                        if !open_controlled {
                            st_key.update(cx, |s, cx| {
                                s.open_id = None;
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &on_open_key {
                            cb(None, window, cx);
                        }
                    }
                    _ => {}
                }
            })
            .child(
                canvas(
                    move |b: Bounds<Pixels>, window, cx| {
                        let w = b.size.width;
                        if w > px(0.) {
                            let s = st_measure.read(cx);
                            if (s.root_width.get() - w).abs() > px(1.) {
                                s.root_width.set(w);
                                let st_n = st_measure.clone();
                                window.on_next_frame(move |_, cx| {
                                    st_n.update(cx, |_, cx| cx.notify());
                                });
                            }
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .child(head)
            .child(card)
    }
}
