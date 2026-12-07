//! riff-uiux `DiffTimeline`: cumulative additions/deletions/net timeline chart
//! paired with a per-file proportional diff breakdown, live editing indicator,
//! deterministic 3×3 agent pixel mark, and interactive edit inspection tooltip.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, Entity, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, TextRun, Window, canvas,
    deferred, div, font, linear_color_stop, linear_gradient, point, px, relative, size,
};

use crate::paint::{format_grouped, paint_circle, paint_rounded, tabular_figures};
use crate::theme::RiffTheme;
use style::{Look, NARROW_BP, PLOT_HEIGHT, ROW_HEIGHT, TOOLTIP_WIDTH, X_AXIS_HEIGHT};

const MINUS: char = '\u{2212}';
const DEFAULT_MAX_ROWS: usize = 7;
const PLOT_SAMPLES: usize = 120;

pub type InspectHandler = Rc<dyn Fn(Option<usize>, &mut Window, &mut App) + 'static>;

/// Agent identity rendered in the [`DiffTimeline`] header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffAgent {
    pub id: SharedString,
    pub name: SharedString,
}

impl DiffAgent {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
        }
    }
}

/// Kind of a single diff preview line inside an edit tooltip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffLineKind {
    Add,
    Del,
    Ctx,
}

/// One line in an edit's compact diff preview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub text: SharedString,
}

impl DiffLine {
    pub fn new(kind: DiffLineKind, text: impl Into<SharedString>) -> Self {
        Self {
            kind,
            text: text.into(),
        }
    }

    pub fn add(text: impl Into<SharedString>) -> Self {
        Self::new(DiffLineKind::Add, text)
    }

    pub fn del(text: impl Into<SharedString>) -> Self {
        Self::new(DiffLineKind::Del, text)
    }

    pub fn ctx(text: impl Into<SharedString>) -> Self {
        Self::new(DiffLineKind::Ctx, text)
    }
}

/// A single timestamped edit recorded by the agent.
#[derive(Clone, Debug, PartialEq)]
pub struct DiffEdit {
    pub at: f64,
    pub file: SharedString,
    pub added: u64,
    pub removed: u64,
    pub diff: Vec<DiffLine>,
}

impl DiffEdit {
    pub fn new(at: f64, file: impl Into<SharedString>, added: u64, removed: u64) -> Self {
        Self {
            at,
            file: file.into(),
            added,
            removed,
            diff: Vec::new(),
        }
    }

    pub fn diff(mut self, lines: impl IntoIterator<Item = DiffLine>) -> Self {
        self.diff = lines.into_iter().collect();
        self
    }
}

/// File icon category derived from a file path's extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffFileKind {
    Sheet,
    Image,
    Code,
    Doc,
    Folder,
}

/// Deterministic overrides for stories and snapshot tests.
#[derive(Clone, Debug, Default)]
pub struct DiffTimelinePin {
    pub freeze: Option<Duration>,
    pub hover_edit: Option<usize>,
    pub hover_file: Option<SharedString>,
}

/// Formats seconds as `"{m}:{s:02}"` (clamped at 0 and rounded).
pub fn fmt_time(sec: f64) -> String {
    let total = if sec.is_finite() && sec > 0.0 {
        sec.round() as u64
    } else {
        0
    };
    format!("{}:{:02}", total / 60, total % 60)
}

/// Formats a count with sign (`+` or U+2212 `−`) and thousands grouping.
pub fn fmt_full(n: u64, sign: char) -> String {
    format!("{sign}{}", format_grouped(n))
}

fn format_k_trimmed(v: f64, decimals: usize) -> String {
    if decimals == 0 {
        format!("{}k", v.round() as u64)
    } else {
        let rounded = (v * 10.0).round() / 10.0;
        let s = format!("{rounded:.1}");
        format!("{}k", s.strip_suffix(".0").unwrap_or(&s))
    }
}

/// Compact signed count (`>= 10_000` -> `12k`, `>= 1_000` -> `1.2k`, else `n`).
pub fn fmt_brief(n: u64, sign: char) -> String {
    if n >= 10_000 {
        format!("{sign}{}", format_k_trimmed(n as f64 / 1000.0, 0))
    } else if n >= 1_000 {
        format!("{sign}{}", format_k_trimmed(n as f64 / 1000.0, 1))
    } else {
        format!("{sign}{n}")
    }
}

/// Y-axis tick formatter matching `fmtAxisY(v, forceK)`.
pub fn fmt_axis_y(v: f64, force_k: bool) -> String {
    let v = if v.is_finite() && v > 0.0 { v } else { 0.0 };
    if v >= 10_000.0 || (force_k && v > 0.0) {
        let dec = if v >= 100_000.0 { 0 } else { 1 };
        format_k_trimmed(v / 1000.0, dec)
    } else {
        format_grouped(v.round() as u64)
    }
}

/// Nice Y-axis `(step, rows)` matching `yScale(maxCum)`.
pub fn y_scale(max_cum: f64) -> (f64, usize) {
    let safe = if max_cum.is_finite() && max_cum > 0.0 {
        max_cum
    } else {
        0.0
    };
    let t = safe.max(30.0) * 1.04;
    let n = 10f64.powf((t / 4.0).log10().floor()).max(1.0);
    let mut step = 10.0 * n;
    for e in [1.0, 2.0, 2.5, 5.0, 10.0] {
        let cand = e * n;
        if (t / cand).ceil() <= 4.0 {
            step = cand;
            break;
        }
    }
    let rows = ((t / step).ceil() as usize).max(3);
    (step, rows)
}

/// Nice X-axis interval matching `xStep(duration)`.
pub fn x_step(duration: f64) -> f64 {
    let d = if duration.is_finite() && duration > 0.0 {
        duration
    } else {
        60.0
    };
    const STEPS: [f64; 10] = [
        15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 900.0, 1800.0, 3600.0, 7200.0,
    ];
    STEPS
        .into_iter()
        .find(|&step| d / step <= 6.0)
        .unwrap_or(14_400.0)
}

/// Default timeline duration matching `max(60, ceil((last_at * 1.04 + 1) / 60) * 60)`.
pub fn default_duration(edits: &[DiffEdit]) -> f64 {
    let last_at = edits
        .iter()
        .map(|e| e.at)
        .filter(|t| t.is_finite() && *t >= 0.0)
        .fold(0.0_f64, f64::max);
    (((last_at * 1.04 + 1.0) / 60.0).ceil() * 60.0).max(60.0)
}

/// Cubic Hermite smoothstep clamped to `[0, 1]`.
pub fn smoothstep(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// Deterministic 3×3 horizontally symmetric pixel mark matching `f(id)`.
pub fn pixel_mark(id: &str) -> [bool; 9] {
    let mut t: i32 = 0;
    for unit in id.encode_utf16() {
        t = t.wrapping_mul(31).wrapping_add(i32::from(unit));
    }
    for _ in 0..32 {
        t = t.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let bits = ((t as u32) >> 16) & 0x3f;
        let mut grid = [false; 9];
        let mut lit = 0usize;
        for row in 0..3 {
            let side = ((bits >> (row * 2)) & 1) != 0;
            let mid = ((bits >> (row * 2 + 1)) & 1) != 0;
            grid[row * 3] = side;
            grid[row * 3 + 1] = mid;
            grid[row * 3 + 2] = side;
            lit += usize::from(side) * 2 + usize::from(mid);
        }
        if lit >= 5 {
            return grid;
        }
    }
    [true, false, true, false, true, false, true, false, true]
}

/// Splits a file path into `(dir_with_slash, basename)`.
pub fn split_file_path(file: &str) -> (&str, &str) {
    match file.rfind('/') {
        Some(idx) => (&file[..=idx], &file[idx + 1..]),
        None => ("", file),
    }
}

/// Classifies a file path into one of the five [`DiffFileKind`] icons.
pub fn file_kind(file: &str) -> DiffFileKind {
    let (_, name) = split_file_path(file);
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return DiffFileKind::Folder;
    };
    if stem.is_empty() || ext.is_empty() {
        return DiffFileKind::Folder;
    }
    match ext.to_ascii_lowercase().as_str() {
        "csv" | "xls" | "xlsx" | "ods" | "tsv" => DiffFileKind::Sheet,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "avif" | "ico" => DiffFileKind::Image,
        "json" | "yaml" | "yml" | "js" | "ts" | "tsx" | "jsx" | "mjs" | "py" | "sh" | "toml"
        | "sql" | "css" | "scss" | "html" => DiffFileKind::Code,
        _ => DiffFileKind::Doc,
    }
}

fn eval_cumulative(edits: &[&DiffEdit], t: f64, ramp_w: f64) -> (f64, f64, f64) {
    let mut add = 0.0_f64;
    let mut del = 0.0_f64;
    for e in edits {
        let s = smoothstep((t - e.at) / ramp_w);
        add += e.added as f64 * s;
        del += e.removed as f64 * s;
    }
    (add, del, add - del)
}

struct TimelineState {
    hovered_edit: Option<usize>,
    hovered_file: Option<SharedString>,
    plot_bounds: Cell<Bounds<Pixels>>,
    root_width: Cell<Pixels>,
    focus: FocusHandle,
    started: Instant,
}

struct FileAggregate {
    file: SharedString,
    added: u64,
    removed: u64,
    segments: Vec<(u64, u64)>,
}

struct PlotData {
    y_rows: usize,
    y_max: f64,
    duration: f64,
    r_end: f64,
    live: bool,
    glow_alpha: f32,
    samples: Vec<(f32, f32, f32, f32)>,
    dot_pos: Option<(f32, f32, f32, f32)>,
    inspected_x: Option<f32>,
    pin_xs: Vec<f32>,
    focused: bool,
    grid_col: Hsla,
    hair_col: Hsla,
    line_col: Hsla,
    card_col: Hsla,
    ink_col: Hsla,
    add_col: Hsla,
    add_fill: Hsla,
    del_col: Hsla,
    del_fill: Hsla,
    net_col: Hsla,
    focus_col: Hsla,
}

/// Interactive diff timeline matching riff-uiux `DiffTimeline`.
#[derive(IntoElement)]
pub struct DiffTimeline {
    id: ElementId,
    agent: DiffAgent,
    context: Option<SharedString>,
    edits: Vec<DiffEdit>,
    elapsed: Option<f64>,
    live: bool,
    duration: Option<f64>,
    max_rows: usize,
    width: Option<Pixels>,
    on_inspect: Option<InspectHandler>,
    pin: Option<DiffTimelinePin>,
}

impl DiffTimeline {
    pub fn new(
        id: impl Into<ElementId>,
        agent: DiffAgent,
        edits: impl IntoIterator<Item = DiffEdit>,
    ) -> Self {
        Self {
            id: id.into(),
            agent,
            context: None,
            edits: edits.into_iter().collect(),
            elapsed: None,
            live: false,
            duration: None,
            max_rows: DEFAULT_MAX_ROWS,
            width: None,
            on_inspect: None,
            pin: None,
        }
    }

    pub fn context(mut self, context: impl Into<SharedString>) -> Self {
        let s = context.into();
        self.context = (!s.is_empty()).then_some(s);
        self
    }

    pub fn elapsed(mut self, seconds: f64) -> Self {
        if seconds.is_finite() {
            self.elapsed = Some(seconds.max(0.0));
        }
        self
    }

    pub fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }

    pub fn duration(mut self, seconds: f64) -> Self {
        if seconds.is_finite() && seconds > 0.0 {
            self.duration = Some(seconds);
        }
        self
    }

    pub fn max_rows(mut self, rows: usize) -> Self {
        self.max_rows = rows.max(1);
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_inspect(
        mut self,
        handler: impl Fn(Option<usize>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_inspect = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: DiffTimelinePin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for DiffTimeline {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone().unwrap_or_default();
        let is_frozen = pin.freeze.is_some();

        let state: Entity<TimelineState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                TimelineState {
                    hovered_edit: None,
                    hovered_file: None,
                    plot_bounds: Cell::new(Bounds::default()),
                    root_width: Cell::new(px(560.)),
                    focus: cx.focus_handle(),
                    started: Instant::now(),
                }
            });

        let (state_hover_edit, state_hover_file, measured_w, focus, started) = {
            let snap = state.read(cx);
            (
                snap.hovered_edit,
                snap.hovered_file.clone(),
                self.width.unwrap_or_else(|| snap.root_width.get()),
                snap.focus.clone(),
                snap.started,
            )
        };

        let narrow = measured_w <= NARROW_BP;
        let is_focused = focus.is_focused(window);

        let anim_ms = pin
            .freeze
            .map(|d| d.as_secs_f32() * 1000.0)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.0);
        if self.live && !is_frozen {
            window.request_animation_frame();
        }

        // Scales come from ALL edits (even those beyond `elapsed`).
        let duration = self
            .duration
            .unwrap_or_else(|| default_duration(&self.edits))
            .max(1.0);
        let ramp_w = (duration * 0.03).max(1e-6);

        let all_added: u64 = self.edits.iter().map(|e| e.added).sum();
        let all_removed: u64 = self.edits.iter().map(|e| e.removed).sum();
        let (y_step, y_rows) = y_scale(all_added.max(all_removed) as f64);
        let y_max = (y_step * y_rows as f64).max(1.0);
        let force_k = y_max >= 10_000.0;

        let mut all_file_totals: HashMap<SharedString, u64> = HashMap::new();
        for e in &self.edits {
            *all_file_totals.entry(e.file.clone()).or_insert(0) += e.added + e.removed;
        }
        let max_file_total = all_file_totals.values().copied().max().unwrap_or(1).max(1);

        let last_all_at = self
            .edits
            .iter()
            .map(|e| e.at)
            .filter(|t| t.is_finite() && *t >= 0.0)
            .fold(0.0_f64, f64::max);
        let elapsed_val = self.elapsed.unwrap_or(last_all_at);

        let mut visible_edits: Vec<&DiffEdit> = self
            .edits
            .iter()
            .filter(|e| e.at <= elapsed_val + 1e-9)
            .collect();
        visible_edits.sort_by(|a, b| a.at.total_cmp(&b.at));

        let last_visible_at = visible_edits.last().map(|e| e.at).unwrap_or(0.0);
        let r_end = if let Some(el) = self.elapsed {
            el.clamp(0.0, duration)
        } else if visible_edits.is_empty() {
            0.0
        } else {
            last_visible_at.min(duration)
        };

        let total_added: u64 = visible_edits.iter().map(|e| e.added).sum();
        let total_removed: u64 = visible_edits.iter().map(|e| e.removed).sum();
        let total_net: i64 = total_added as i64 - total_removed as i64;

        // Unique visible files in first-touch order.
        let mut file_index: HashMap<SharedString, usize> = HashMap::new();
        let mut visible_files: Vec<FileAggregate> = Vec::new();
        for e in &visible_edits {
            if let Some(&idx) = file_index.get(&e.file) {
                let agg = &mut visible_files[idx];
                agg.added += e.added;
                agg.removed += e.removed;
                agg.segments.push((e.added, e.removed));
            } else {
                let idx = visible_files.len();
                file_index.insert(e.file.clone(), idx);
                visible_files.push(FileAggregate {
                    file: e.file.clone(),
                    added: e.added,
                    removed: e.removed,
                    segments: vec![(e.added, e.removed)],
                });
            }
        }

        let active_edit_idx = pin
            .hover_edit
            .or(state_hover_edit)
            .filter(|&i| i < visible_edits.len());
        let active_hover_file = pin.hover_file.or(state_hover_file);

        let inspected_edit = active_edit_idx.map(|i| visible_edits[i]);
        let inspected_q = inspected_edit.map(|e| (e.at + ramp_w).min(r_end).clamp(0.0, duration));

        // Build smoothstep-sampled curves up to `r_end`.
        let mut ts = Vec::with_capacity(PLOT_SAMPLES + visible_edits.len() * 2 + 2);
        if r_end > 0.0 && !visible_edits.is_empty() {
            for i in 0..=PLOT_SAMPLES {
                ts.push(r_end * (i as f64 / PLOT_SAMPLES as f64));
            }
            for e in &visible_edits {
                ts.push(e.at.clamp(0.0, r_end));
                ts.push((e.at + ramp_w).clamp(0.0, r_end));
            }
            ts.sort_by(|a, b| a.total_cmp(b));
            ts.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        }

        let y_frac = |v: f64| -> f32 { (1.0 - (v / y_max).clamp(0.0, 1.0)) as f32 };
        let x_frac = |t: f64| -> f32 { (t / duration).clamp(0.0, 1.0) as f32 };

        let samples: Vec<(f32, f32, f32, f32)> = ts
            .iter()
            .map(|&t| {
                let (a, d, n) = eval_cumulative(&visible_edits, t, ramp_w);
                (x_frac(t), y_frac(a), y_frac(d), y_frac(n.max(0.0)))
            })
            .collect();

        let dot_pos = if !visible_edits.is_empty() {
            let t_dot = inspected_q.unwrap_or(r_end);
            let (a, d, n) = eval_cumulative(&visible_edits, t_dot, ramp_w);
            Some((x_frac(t_dot), y_frac(a), y_frac(d), y_frac(n.max(0.0))))
        } else {
            None
        };

        let pin_xs: Vec<f32> = if let Some(hf) = &active_hover_file {
            visible_edits
                .iter()
                .filter(|e| &e.file == hf)
                .map(|e| x_frac(e.at))
                .collect()
        } else {
            Vec::new()
        };

        let glow_alpha = if self.live && !is_frozen {
            let phase = (anim_ms / 1400.0) * std::f32::consts::TAU;
            0.22 + 0.14 * (0.5 + 0.5 * phase.sin())
        } else {
            0.26
        };

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();
        let mut tnum_semibold = tnum_font.clone();
        tnum_semibold.weight = FontWeight::SEMIBOLD;
        let mut tnum_medium = tnum_font.clone();
        tnum_medium.weight = FontWeight::MEDIUM;

        // --- Header ---
        let mark_grid = pixel_mark(&self.agent.id);
        let mark_el = pixel_mark_el(mark_grid, look.mark, self.live && !is_frozen, anim_ms);

        let last_visible = visible_edits.last().copied();
        let status_el: AnyElement = if self.live
            && let Some(last) = last_visible
        {
            let (dir, name) = split_file_path(&last.file);
            div()
                .flex()
                .items_center()
                .overflow_hidden()
                .text_size(px(12.5))
                .line_height(px(16.))
                .child(
                    div()
                        .flex_none()
                        .text_color(look.muted)
                        .whitespace_nowrap()
                        .child("Editing "),
                )
                .when(!dir.is_empty(), |d| {
                    d.child(
                        div()
                            .flex_none()
                            .text_color(look.faint)
                            .whitespace_nowrap()
                            .child(dir.to_owned()),
                    )
                })
                .child(
                    div()
                        .min_w_0()
                        .text_color(look.ink)
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(name.to_owned()),
                )
                .into_any_element()
        } else if !visible_edits.is_empty() {
            let n = visible_edits.len();
            let noun = if n == 1 { "edit" } else { "edits" };
            div()
                .text_size(px(12.5))
                .line_height(px(16.))
                .text_color(look.muted)
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(format!("Done · {n} {noun} in {}", fmt_time(elapsed_val)))
                .into_any_element()
        } else if self.live {
            div()
                .text_size(px(12.5))
                .line_height(px(16.))
                .text_color(look.muted)
                .whitespace_nowrap()
                .child("Waiting for the first edit…")
                .into_any_element()
        } else {
            div()
                .text_size(px(12.5))
                .line_height(px(16.))
                .text_color(look.muted)
                .whitespace_nowrap()
                .child("No edits")
                .into_any_element()
        };

        let heading_col = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(1.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .text_size(px(14.))
                    .line_height(px(18.))
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.ink)
                            .whitespace_nowrap()
                            .child(self.agent.name.clone()),
                    )
                    .when_some(self.context.clone(), |d, ctx| {
                        d.child(
                            div()
                                .min_w_0()
                                .font_weight(FontWeight::NORMAL)
                                .text_color(look.muted)
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .text_ellipsis()
                                .child(format!(" · {ctx}")),
                        )
                    }),
            )
            .child(status_el);

        let file_count = visible_files.len();
        let totals_el = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .h(px(22.))
                    .px(px(8.))
                    .rounded_full()
                    .bg(look.add_bg)
                    .flex()
                    .items_center()
                    .font(tnum_semibold.clone())
                    .text_size(px(12.5))
                    .line_height(px(16.))
                    .text_color(look.add_ink)
                    .whitespace_nowrap()
                    .child(fmt_full(total_added, '+')),
            )
            .child(
                div()
                    .h(px(22.))
                    .px(px(8.))
                    .rounded_full()
                    .bg(look.del_bg)
                    .flex()
                    .items_center()
                    .font(tnum_semibold.clone())
                    .text_size(px(12.5))
                    .line_height(px(16.))
                    .text_color(look.del_ink)
                    .whitespace_nowrap()
                    .child(fmt_full(total_removed, MINUS)),
            )
            .when(!narrow && file_count > 0, |d| {
                let noun = if file_count == 1 { "file" } else { "files" };
                d.child(
                    div()
                        .pl(px(2.))
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.muted)
                        .whitespace_nowrap()
                        .child(format!("across {file_count} {noun}")),
                )
            });

        let header = div()
            .w_full()
            .pt(px(16.))
            .px(px(16.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(mark_el)
            .child(heading_col)
            .child(totals_el);

        // --- Chart Body ---
        let y_col_w = if narrow { px(34.) } else { px(40.) };
        let mut y_axis = div()
            .relative()
            .flex_none()
            .w(y_col_w)
            .h(PLOT_HEIGHT)
            .font(tnum_font.clone())
            .text_size(px(11.))
            .line_height(px(12.))
            .text_color(look.faint);

        for i in 0..=y_rows {
            let v = y_step * i as f64;
            let frac = 1.0 - (i as f32 / y_rows as f32);
            let top = PLOT_HEIGHT * frac - px(6.);
            y_axis = y_axis.child(
                div()
                    .absolute()
                    .top(top)
                    .right_0()
                    .pr(px(8.))
                    .whitespace_nowrap()
                    .child(fmt_axis_y(v, force_k)),
            );
        }

        let plot_data = PlotData {
            y_rows,
            y_max,
            duration,
            r_end,
            live: self.live,
            glow_alpha,
            samples,
            dot_pos,
            inspected_x: inspected_q.map(x_frac),
            pin_xs,
            focused: is_focused,
            grid_col: look.grid,
            hair_col: look.hair,
            line_col: look.line,
            card_col: look.card,
            ink_col: look.ink,
            add_col: look.add,
            add_fill: look.add_fill,
            del_col: look.del,
            del_fill: look.del_fill,
            net_col: look.net,
            focus_col: look.focus,
        };

        let st_bounds = state.clone();
        let plot_canvas = canvas(
            move |b, _, cx| {
                st_bounds.read(cx).plot_bounds.set(b);
            },
            move |b, (), window, _| {
                paint_plot(b, &plot_data, window);
            },
        )
        .size_full();

        let edit_xs: Vec<f32> = visible_edits.iter().map(|e| x_frac(e.at)).collect();
        let edit_count = visible_edits.len();

        let pick_nearest =
            move |x: Pixels, st: &Entity<TimelineState>, cx: &App| -> Option<usize> {
                if edit_xs.is_empty() {
                    return None;
                }
                let b = st.read(cx).plot_bounds.get();
                if b.size.width <= px(0.) {
                    return None;
                }
                let ratio = ((x - b.origin.x) / b.size.width).clamp(0.0, 1.0);
                edit_xs
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| (**a - ratio).abs().total_cmp(&(**b - ratio).abs()))
                    .map(|(idx, _)| idx)
            };

        let st_move = state.clone();
        let st_down = state.clone();
        let st_leave = state.clone();
        let st_key = state.clone();
        let focus_down = focus.clone();
        let focus_leave = focus.clone();
        let on_insp_move = self.on_inspect.clone();
        let on_insp_down = self.on_inspect.clone();
        let on_insp_leave = self.on_inspect.clone();
        let on_insp_key = self.on_inspect.clone();
        let pick_move = pick_nearest.clone();
        let pick_down = pick_nearest;

        let mut plot = div()
            .id(ElementId::from((self.id.clone(), "plot")))
            .role(Role::Group)
            .aria_label("Diff timeline chart")
            .test_support()
            .relative()
            .w_full()
            .h(PLOT_HEIGHT)
            .when(edit_count > 0, |d| {
                d.track_focus(&focus)
                    .cursor(CursorStyle::Crosshair)
                    .on_mouse_move(move |ev: &MouseMoveEvent, window, cx| {
                        let next = pick_move(ev.position.x, &st_move, cx);
                        let changed = st_move.update(cx, |s, cx| {
                            if s.hovered_edit != next {
                                s.hovered_edit = next;
                                cx.notify();
                                true
                            } else {
                                false
                            }
                        });
                        if changed && let Some(cb) = &on_insp_move {
                            cb(next, window, cx);
                        }
                    })
                    .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, window, cx| {
                        focus_down.focus(window, cx);
                        cx.stop_propagation();
                        let next = pick_down(ev.position.x, &st_down, cx);
                        let changed = st_down.update(cx, |s, cx| {
                            if s.hovered_edit != next {
                                s.hovered_edit = next;
                                cx.notify();
                                true
                            } else {
                                false
                            }
                        });
                        if changed && let Some(cb) = &on_insp_down {
                            cb(next, window, cx);
                        }
                    })
                    .on_hover(move |inside, window, cx| {
                        if !*inside && !focus_leave.is_focused(window) {
                            let changed = st_leave.update(cx, |s, cx| {
                                if s.hovered_edit.is_some() {
                                    s.hovered_edit = None;
                                    cx.notify();
                                    true
                                } else {
                                    false
                                }
                            });
                            if changed && let Some(cb) = &on_insp_leave {
                                cb(None, window, cx);
                            }
                        }
                    })
                    .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                        let cur = st_key.read(cx).hovered_edit;
                        let next = match ev.keystroke.key.as_str() {
                            "right" => Some(cur.map(|i| (i + 1).min(edit_count - 1)).unwrap_or(0)),
                            "left" => {
                                Some(cur.map(|i| i.saturating_sub(1)).unwrap_or(edit_count - 1))
                            }
                            "home" => Some(0),
                            "end" => Some(edit_count - 1),
                            "escape" => None,
                            _ => return,
                        };
                        cx.stop_propagation();
                        let changed = st_key.update(cx, |s, cx| {
                            if s.hovered_edit != next {
                                s.hovered_edit = next;
                                cx.notify();
                                true
                            } else {
                                false
                            }
                        });
                        if changed && let Some(cb) = &on_insp_key {
                            cb(next, window, cx);
                        }
                    })
            })
            .child(plot_canvas);

        // Tooltip for hovered/focused edit
        if let (Some(edit), Some(q)) = (inspected_edit, inspected_q) {
            let (cum_a, cum_d, _) = eval_cumulative(&visible_edits, q, ramp_w);
            let q_frac = x_frac(q);
            let (dir, name) = split_file_path(&edit.file);

            let mut tip_card = div()
                .id(ElementId::from((self.id.clone(), "tooltip")))
                .role(Role::Region)
                .aria_label(SharedString::from(format!("Edit tooltip: {}", edit.file)))
                .test_support()
                .w(TOOLTIP_WIDTH)
                .rounded(px(16.))
                .bg(look.pop)
                .shadow(look.pop_shadow.clone())
                .p(px(12.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .overflow_hidden()
                                .text_size(px(12.5))
                                .line_height(px(16.))
                                .when(!dir.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .flex_none()
                                            .text_color(look.faint)
                                            .whitespace_nowrap()
                                            .child(dir.to_owned()),
                                    )
                                })
                                .child(
                                    div()
                                        .min_w_0()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .whitespace_nowrap()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .child(name.to_owned()),
                                ),
                        )
                        .child(
                            div()
                                .flex_none()
                                .font(tnum_font.clone())
                                .text_size(px(11.5))
                                .line_height(px(16.))
                                .text_color(look.muted)
                                .whitespace_nowrap()
                                .child(fmt_time(edit.at)),
                        ),
                );

            if edit.added + edit.removed == 0 {
                tip_card = tip_card.child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.muted)
                        .child("Binary file changed"),
                );
            } else {
                tip_card = tip_card.child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(tooltip_metric_row(
                            "Added",
                            look.add,
                            format_grouped(cum_a.round() as u64),
                            fmt_full(edit.added, '+'),
                            look.add_ink,
                            &look,
                            &tnum_semibold,
                            &tnum_medium,
                        ))
                        .child(tooltip_metric_row(
                            "Removed",
                            look.del,
                            format_grouped(cum_d.round() as u64),
                            fmt_full(edit.removed, MINUS),
                            look.del_ink,
                            &look,
                            &tnum_semibold,
                            &tnum_medium,
                        )),
                );
            }

            if !edit.diff.is_empty() {
                let mut diff_box = div()
                    .w_full()
                    .rounded(px(8.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(look.line)
                    .font_family(theme.font_mono.clone())
                    .text_size(px(10.5))
                    .line_height(px(15.))
                    .flex()
                    .flex_col();

                for line in edit.diff.iter().take(4) {
                    let (bg, gutter, gutter_col, text_col) = match line.kind {
                        DiffLineKind::Add => (look.add_bg, "+", look.add_ink, look.ink),
                        DiffLineKind::Del => (look.del_bg, "\u{2212}", look.del_ink, look.ink),
                        DiffLineKind::Ctx => {
                            (Hsla::transparent_black(), " ", look.faint, look.muted)
                        }
                    };
                    diff_box = diff_box.child(
                        div()
                            .w_full()
                            .px(px(6.))
                            .py(px(1.5))
                            .bg(bg)
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .flex_none()
                                    .w(px(8.))
                                    .text_color(gutter_col)
                                    .child(gutter),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_color(text_col)
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(line.text.clone()),
                            ),
                    );
                }
                tip_card = tip_card.child(diff_box);
            }

            let on_left = q_frac > 0.55;
            let anchor = if on_left {
                div()
                    .absolute()
                    .top(px(-10.))
                    .right(relative(1.0 - q_frac))
                    .mr(px(12.))
                    .child(tip_card)
            } else {
                div()
                    .absolute()
                    .top(px(-10.))
                    .left(relative(q_frac))
                    .ml(px(12.))
                    .child(tip_card)
            };
            plot = plot.child(deferred(anchor).with_priority(2));
        }

        // X Axis
        let step_x = x_step(duration);
        let mut x_axis = div()
            .relative()
            .w_full()
            .h(X_AXIS_HEIGHT)
            .pt(px(6.))
            .font(tnum_font.clone())
            .text_size(px(11.))
            .line_height(px(14.))
            .text_color(look.faint);

        let mut tick = 0.0_f64;
        while tick <= duration + 1e-6 {
            let lbl = SharedString::from(fmt_time(tick));
            let frac = x_frac(tick);
            if tick <= 1e-6 {
                x_axis = x_axis.child(
                    div()
                        .absolute()
                        .top(px(6.))
                        .left_0()
                        .whitespace_nowrap()
                        .child(lbl),
                );
            } else if (duration - tick).abs() <= 1e-3 {
                x_axis = x_axis.child(
                    div()
                        .absolute()
                        .top(px(6.))
                        .right_0()
                        .whitespace_nowrap()
                        .child(lbl),
                );
            } else {
                let shaped = window.text_system().shape_line(
                    lbl.clone(),
                    px(11.),
                    &[TextRun {
                        len: lbl.len(),
                        font: tnum_font.clone(),
                        color: look.faint,
                        ..Default::default()
                    }],
                    None,
                );
                let half_w = px(shaped.width.as_f32() * 0.5);
                x_axis = x_axis.child(
                    div()
                        .absolute()
                        .top(px(6.))
                        .left(relative(frac))
                        .ml(-half_w)
                        .whitespace_nowrap()
                        .child(lbl),
                );
            }
            tick += step_x;
        }

        let chart_body = div()
            .w_full()
            .pt(px(22.))
            .pr(px(16.))
            .pb(px(4.))
            .flex()
            .items_start()
            .child(y_axis)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(plot)
                    .child(x_axis),
            );

        let chart_panel = div()
            .w_full()
            .rounded(px(16.))
            .bg(look.card)
            .shadow(look.panel_shadow.clone())
            .flex()
            .flex_col()
            .child(header)
            .child(chart_body);

        // --- Files Panel ---
        let current_live_file = if self.live {
            last_visible.map(|e| e.file.clone())
        } else {
            None
        };

        let files_content: AnyElement = if visible_files.is_empty() {
            div()
                .w_full()
                .py(px(20.))
                .px(px(12.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .child("No files changed"),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.muted)
                        .child("Files show up here as the agent edits them"),
                )
                .into_any_element()
        } else {
            let list_h = ROW_HEIGHT * (visible_files.len().min(self.max_rows).max(1) as f32);
            let bar_w = if narrow { px(68.) } else { px(112.) };
            let row_px = if narrow { px(6.) } else { px(10.) };
            let count_min_w = if narrow { px(68.) } else { px(92.) };

            let mut list = div()
                .id(ElementId::from((self.id.clone(), "files")))
                .role(Role::List)
                .aria_label("Changed files")
                .w_full()
                .h(list_h)
                .overflow_y_scroll()
                .flex()
                .flex_col();

            for (idx, f) in visible_files.iter().enumerate() {
                let is_current = current_live_file.as_ref() == Some(&f.file);
                let is_hovered = active_hover_file.as_ref() == Some(&f.file);
                let kind = file_kind(&f.file);
                let (dir, name) = split_file_path(&f.file);
                let file_total = f.added + f.removed;

                let st_row = state.clone();
                let fname_hover = f.file.clone();
                let hover_bg = look.subtle;

                let counts_el: AnyElement = if f.added == 0 && f.removed == 0 {
                    div()
                        .flex_none()
                        .min_w(count_min_w)
                        .flex()
                        .items_center()
                        .justify_end()
                        .font(tnum_font.clone())
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.faint)
                        .child("binary")
                        .into_any_element()
                } else {
                    let add_str = if narrow {
                        fmt_brief(f.added, '+')
                    } else {
                        fmt_full(f.added, '+')
                    };
                    let del_str = if narrow {
                        fmt_brief(f.removed, MINUS)
                    } else {
                        fmt_full(f.removed, MINUS)
                    };
                    div()
                        .flex_none()
                        .min_w(count_min_w)
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(6.))
                        .font(tnum_font.clone())
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .child(
                            div()
                                .text_color(if f.added == 0 {
                                    look.faint
                                } else {
                                    look.add_ink
                                })
                                .whitespace_nowrap()
                                .child(add_str),
                        )
                        .child(
                            div()
                                .text_color(if f.removed == 0 {
                                    look.faint
                                } else {
                                    look.del_ink
                                })
                                .whitespace_nowrap()
                                .child(del_str),
                        )
                        .into_any_element()
                };

                let row = div()
                    .id(ElementId::from((self.id.clone(), format!("file-{idx}"))))
                    .role(Role::ListItem)
                    .aria_label(f.file.clone())
                    .test_support()
                    .flex_none()
                    .w_full()
                    .h(ROW_HEIGHT)
                    .px(row_px)
                    .rounded(px(10.))
                    .when(is_current || is_hovered, |d| d.bg(look.subtle))
                    .hover(move |s| s.bg(hover_bg))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .on_hover(move |inside, _, cx| {
                        st_row.update(cx, |s, cx| {
                            let next = if *inside {
                                Some(fname_hover.clone())
                            } else if s.hovered_file.as_ref() == Some(&fname_hover) {
                                None
                            } else {
                                return;
                            };
                            if s.hovered_file != next {
                                s.hovered_file = next;
                                cx.notify();
                            }
                        });
                    })
                    .child(icon_file_kind(kind, &look))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .overflow_hidden()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .when(!narrow && !dir.is_empty(), |d| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .text_color(look.faint)
                                        .whitespace_nowrap()
                                        .child(dir.to_owned()),
                                )
                            })
                            .child(
                                div()
                                    .min_w_0()
                                    .text_color(look.ink)
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(name.to_owned()),
                            ),
                    )
                    .child(file_bar_el(
                        f.segments.clone(),
                        file_total,
                        max_file_total,
                        bar_w,
                        (look.add, look.del, look.bin),
                    ))
                    .child(counts_el);

                list = list.child(row);
            }

            list.into_any_element()
        };

        let files_panel = div()
            .w_full()
            .rounded(px(16.))
            .bg(look.card)
            .shadow(look.panel_shadow.clone())
            .p(px(6.))
            .child(files_content);

        // --- Footer Legend ---
        let net_sign = if total_net < 0 { MINUS } else { '+' };
        let net_label = fmt_full(total_net.unsigned_abs(), net_sign);

        let footer = div()
            .w_full()
            .pt(px(10.))
            .pr(px(12.))
            .pb(px(7.))
            .pl(px(12.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(16.))
            .text_size(px(12.5))
            .line_height(px(16.))
            .text_color(look.muted)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().w(px(12.)).h(px(2.)).rounded_full().bg(look.add))
                    .child("Added"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().w(px(12.)).h(px(2.)).rounded_full().bg(look.del))
                    .child("Removed"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(legend_dashed_swatch(look.net))
                    .child(
                        div().flex().items_center().child("Net ").child(
                            div()
                                .font(tnum_semibold)
                                .text_color(look.ink)
                                .child(net_label),
                        ),
                    ),
            );

        // Width probe for responsive narrow breakpoint (`<= 440px`)
        let st_probe = state;
        let width_probe = canvas(
            move |b, window, cx| {
                let prev = st_probe.read(cx).root_width.get();
                if b.size.width > px(0.) && (prev - b.size.width).abs() > px(0.5) {
                    st_probe.read(cx).root_width.set(b.size.width);
                    window.refresh();
                }
            },
            |_, (), _, _| {},
        )
        .size_full();

        let mut root = div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(SharedString::from(format!(
                "Diff timeline for {}",
                self.agent.name
            )))
            .relative()
            .w_full()
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .flex()
            .flex_col()
            .gap(px(4.))
            .font_family(theme.font_family)
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(look.ink);

        if let Some(w) = self.width {
            root = root.w(w);
        }

        root.child(div().absolute().inset_0().child(width_probe))
            .child(chart_panel)
            .child(files_panel)
            .child(footer)
    }
}

#[allow(clippy::too_many_arguments)]
fn tooltip_metric_row(
    label: &'static str,
    bar_color: Hsla,
    cumulative: String,
    delta: String,
    delta_color: Hsla,
    look: &Look,
    tnum_semibold: &gpui_kit::Font,
    tnum_medium: &gpui_kit::Font,
) -> AnyElement {
    div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .flex_none()
                .w(px(2.))
                .h(px(12.))
                .rounded_full()
                .bg(bar_color),
        )
        .child(
            div()
                .flex_1()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(look.muted)
                .child(label),
        )
        .child(
            div()
                .font(tnum_semibold.clone())
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(look.ink)
                .whitespace_nowrap()
                .child(cumulative),
        )
        .child(
            div()
                .font(tnum_medium.clone())
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(delta_color)
                .whitespace_nowrap()
                .child(delta),
        )
        .into_any_element()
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
    let period = (dash + gap).max(1.0);
    let mut dist = 0.0_f32;
    for pair in pts.windows(2) {
        let p0 = pair[0];
        let p1 = pair[1];
        let dx = (p1.x - p0.x).as_f32();
        let dy = (p1.y - p0.y).as_f32();
        let seg_len = (dx * dx + dy * dy).sqrt();
        if seg_len < 1e-4 {
            continue;
        }
        let ux = dx / seg_len;
        let uy = dy / seg_len;
        let mut cursor = 0.0_f32;
        while cursor < seg_len {
            let phase = dist % period;
            let drawing = phase < dash;
            let remain = if drawing {
                dash - phase
            } else {
                period - phase
            };
            let step = remain.min(seg_len - cursor);
            if drawing && step > 0.25 {
                let a = point(p0.x + px(ux * cursor), p0.y + px(uy * cursor));
                let b = point(
                    p0.x + px(ux * (cursor + step)),
                    p0.y + px(uy * (cursor + step)),
                );
                let mut pb = PathBuilder::stroke(stroke_w);
                pb.move_to(a);
                pb.line_to(b);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color);
                }
            }
            cursor += step;
            dist += step;
        }
    }
}

fn paint_plot(b: Bounds<Pixels>, data: &PlotData, window: &mut Window) {
    if b.size.width <= px(0.) || b.size.height <= px(0.) {
        return;
    }

    // Horizontal dashed gridlines (`i = 1..=y_rows`)
    for i in 1..=data.y_rows {
        let frac = 1.0 - (i as f32 / data.y_rows as f32);
        let y = b.origin.y + b.size.height * frac;
        paint_dashed_polyline(
            &[point(b.left(), y), point(b.right(), y)],
            px(1.),
            2.0,
            4.0,
            data.grid_col,
            window,
        );
    }

    // Solid baseline (`i = 0`)
    let base_y = b.bottom();
    let mut base = PathBuilder::stroke(px(1.));
    base.move_to(point(b.left(), base_y));
    base.line_to(point(b.right(), base_y));
    if let Ok(p) = base.build() {
        window.paint_path(p, data.hair_col);
    }

    let _ = data.y_max;

    // Area fills + lines
    if data.samples.len() >= 2 {
        let add_pts: Vec<Point<Pixels>> = data
            .samples
            .iter()
            .map(|&(xf, ya, _, _)| {
                point(
                    b.origin.x + b.size.width * xf,
                    b.origin.y + b.size.height * ya,
                )
            })
            .collect();
        let del_pts: Vec<Point<Pixels>> = data
            .samples
            .iter()
            .map(|&(xf, _, yd, _)| {
                point(
                    b.origin.x + b.size.width * xf,
                    b.origin.y + b.size.height * yd,
                )
            })
            .collect();
        let net_pts: Vec<Point<Pixels>> = data
            .samples
            .iter()
            .map(|&(xf, _, _, yn)| {
                point(
                    b.origin.x + b.size.width * xf,
                    b.origin.y + b.size.height * yn,
                )
            })
            .collect();

        for (pts, fill_top) in [(&add_pts, data.add_fill), (&del_pts, data.del_fill)] {
            let mut area = PathBuilder::fill();
            area.move_to(pts[0]);
            for pt in &pts[1..] {
                area.line_to(*pt);
            }
            area.line_to(point(pts.last().unwrap().x, base_y));
            area.line_to(point(pts[0].x, base_y));
            area.close();
            if let Ok(path) = area.build() {
                let mut fill_bot = fill_top;
                fill_bot.a = 0.0;
                window.paint_path(
                    path,
                    linear_gradient(
                        180.,
                        linear_color_stop(fill_top, 0.),
                        linear_color_stop(fill_bot, 1.),
                    ),
                );
            }
        }

        // Net dashed line (`1px`, `3 3`)
        paint_dashed_polyline(&net_pts, px(1.), 3.0, 3.0, data.net_col, window);

        // Del & Add curves (`1.5px`)
        for (pts, col) in [(&del_pts, data.del_col), (&add_pts, data.add_col)] {
            let mut pb = PathBuilder::stroke(px(1.5));
            pb.move_to(pts[0]);
            for pt in &pts[1..] {
                pb.line_to(*pt);
            }
            if let Ok(path) = pb.build() {
                window.paint_path(path, col);
            }
        }
    }

    // Live vertical dashed `now` line (`hair`, `2 3`) at `x = F(R)`
    if data.live && data.r_end > 0.0 {
        let now_x =
            b.origin.x + b.size.width * ((data.r_end / data.duration).clamp(0.0, 1.0) as f32);
        paint_dashed_polyline(
            &[point(now_x, b.top()), point(now_x, base_y)],
            px(1.),
            2.0,
            3.0,
            data.hair_col,
            window,
        );
    }

    // Inspected edit vertical guide line
    if let Some(ix) = data.inspected_x {
        let gx = b.origin.x + b.size.width * ix;
        let mut guide = PathBuilder::stroke(px(1.));
        guide.move_to(point(gx, b.top()));
        guide.line_to(point(gx, base_y));
        if let Ok(path) = guide.build() {
            window.paint_path(path, data.line_col);
        }
    }

    // Hovered file 5px baseline pins
    for &px_frac in &data.pin_xs {
        let pt = point(b.origin.x + b.size.width * px_frac, base_y);
        paint_circle(pt, px(4.0), data.card_col, window);
        paint_circle(pt, px(2.5), data.ink_col, window);
    }

    // End dots (at `R` or at inspected edit `q = min(edit.at + w, R)`)
    if let Some((xf, ya, yd, yn)) = data.dot_pos {
        let dx = b.origin.x + b.size.width * xf;
        let p_net = point(dx, b.origin.y + b.size.height * yn);
        let p_del = point(dx, b.origin.y + b.size.height * yd);
        let p_add = point(dx, b.origin.y + b.size.height * ya);

        if data.live && data.inspected_x.is_none() {
            paint_circle(
                p_del,
                px(6.5),
                data.del_col.opacity(data.glow_alpha),
                window,
            );
            paint_circle(
                p_add,
                px(6.5),
                data.add_col.opacity(data.glow_alpha),
                window,
            );
        }

        // Net dot: 5px + 1.5px card ring
        paint_circle(p_net, px(4.0), data.card_col, window);
        paint_circle(p_net, px(2.5), data.net_col, window);

        // Del dot: 6px + 1.5px card ring
        paint_circle(p_del, px(4.5), data.card_col, window);
        paint_circle(p_del, px(3.0), data.del_col, window);

        // Add dot: 6px + 1.5px card ring
        paint_circle(p_add, px(4.5), data.card_col, window);
        paint_circle(p_add, px(3.0), data.add_col, window);
    }

    // Keyboard focus outline inside plot bounds
    if data.focused {
        let mut outline = PathBuilder::stroke(px(1.5));
        let inset = b.dilate(px(-1.));
        outline.move_to(inset.origin);
        outline.line_to(point(inset.right(), inset.top()));
        outline.line_to(point(inset.right(), inset.bottom()));
        outline.line_to(point(inset.left(), inset.bottom()));
        outline.close();
        if let Ok(path) = outline.build() {
            window.paint_path(path, data.focus_col);
        }
    }
}

fn pixel_mark_el(grid: [bool; 9], color: Hsla, twinkle: bool, anim_ms: f32) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let cell = 3.0_f32;
            let gap = 1.5_f32;
            let total = cell * 3.0 + gap * 2.0;
            let ox = b.origin.x.as_f32() + (b.size.width.as_f32() - total) * 0.5;
            let oy = b.origin.y.as_f32() + (b.size.height.as_f32() - total) * 0.5;
            for (idx, &lit) in grid.iter().enumerate() {
                if !lit {
                    continue;
                }
                let r = (idx / 3) as f32;
                let c = (idx % 3) as f32;
                let alpha = if twinkle {
                    let phase = (anim_ms / 1100.0 + idx as f32 * 0.37) * std::f32::consts::TAU;
                    0.55 + 0.45 * (0.5 + 0.5 * phase.sin())
                } else {
                    1.0
                };
                let rect = Bounds::new(
                    point(px(ox + c * (cell + gap)), px(oy + r * (cell + gap))),
                    size(px(cell), px(cell)),
                );
                paint_rounded(rect, px(0.6), color.opacity(alpha), window);
            }
        },
    )
    .flex_none()
    .w(px(16.))
    .h(px(32.))
    .into_any_element()
}

fn file_bar_el(
    segments: Vec<(u64, u64)>,
    file_total: u64,
    max_file_total: u64,
    bar_w: Pixels,
    colors: (Hsla, Hsla, Hsla),
) -> AnyElement {
    let (add_col, del_col, bin_col) = colors;
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let track_w = b.size.width.as_f32();
            let h = b.size.height;
            if track_w <= 0.0 || segments.is_empty() {
                return;
            }
            let ratio = (file_total.max(1) as f32 / max_file_total.max(1) as f32).clamp(0.0, 1.0);
            let target_w = (track_w * ratio).max(6.0).min(track_w);
            let gap = 2.0_f32;
            let total_gaps = gap * segments.len().saturating_sub(1) as f32;
            let avail_w = (target_w - total_gaps).max(4.0);
            let denom = file_total.max(1) as f32;

            let mut x = b.origin.x.as_f32();
            for &(add, del) in &segments {
                let seg_total = add + del;
                if seg_total == 0 {
                    let w = 6.0_f32.min((b.right().as_f32() - x).max(0.0));
                    if w > 0.5 {
                        paint_rounded(
                            Bounds::new(point(px(x), b.origin.y), size(px(w), h)),
                            px(3.),
                            bin_col,
                            window,
                        );
                    }
                    x += w + gap;
                    continue;
                }
                let seg_w = (avail_w * (seg_total as f32 / denom)).max(3.0);
                let add_w = if add > 0 {
                    seg_w * (add as f32 / seg_total as f32)
                } else {
                    0.0
                };
                let del_w = if del > 0 {
                    (seg_w - add_w).max(2.0)
                } else {
                    0.0
                };
                let mut cx = x;
                if add_w > 0.5 {
                    let w = add_w.min((b.right().as_f32() - cx).max(0.0));
                    if w > 0.5 {
                        paint_rounded(
                            Bounds::new(point(px(cx), b.origin.y), size(px(w), h)),
                            px(3.),
                            add_col.opacity(0.75),
                            window,
                        );
                    }
                    cx += w;
                }
                if del_w > 0.5 {
                    let sub_gap = if add_w > 0.5 { 1.0 } else { 0.0 };
                    cx += sub_gap;
                    let w = (del_w - sub_gap)
                        .max(1.5)
                        .min((b.right().as_f32() - cx).max(0.0));
                    if w > 0.5 {
                        paint_rounded(
                            Bounds::new(point(px(cx), b.origin.y), size(px(w), h)),
                            px(3.),
                            del_col.opacity(0.75),
                            window,
                        );
                    }
                }
                x += seg_w + gap;
            }
        },
    )
    .flex_none()
    .w(bar_w)
    .h(px(8.))
    .into_any_element()
}

fn legend_dashed_swatch(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let y = b.center().y;
            paint_dashed_polyline(
                &[point(b.left(), y), point(b.right(), y)],
                px(1.5),
                3.0,
                2.5,
                color,
                window,
            );
        },
    )
    .flex_none()
    .w(px(12.))
    .h(px(6.))
    .into_any_element()
}

fn p_box(b: Bounds<Pixels>, grid: f32, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / grid),
        b.origin.y + b.size.height * (y / grid),
    )
}

fn icon_file_kind(kind: DiffFileKind, look: &Look) -> AnyElement {
    let color = match kind {
        DiffFileKind::Sheet => look.add_ink,
        DiffFileKind::Image => look.pink,
        DiffFileKind::Code | DiffFileKind::Doc => look.blue,
        DiffFileKind::Folder => look.amber,
    };

    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let sw = b.size.width * (1.25 / 14.0);
            match kind {
                DiffFileKind::Folder => {
                    let mut pb = PathBuilder::stroke(sw);
                    pb.move_to(p(1.8, 3.2));
                    pb.line_to(p(5.4, 3.2));
                    pb.line_to(p(6.8, 4.8));
                    pb.line_to(p(12.2, 4.8));
                    pb.line_to(p(12.2, 11.2));
                    pb.line_to(p(1.8, 11.2));
                    pb.close();
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, color);
                    }
                }
                DiffFileKind::Image => {
                    let mut frame = PathBuilder::stroke(sw);
                    frame.move_to(p(2.0, 2.4));
                    frame.line_to(p(12.0, 2.4));
                    frame.line_to(p(12.0, 11.6));
                    frame.line_to(p(2.0, 11.6));
                    frame.close();
                    if let Ok(path) = frame.build() {
                        window.paint_path(path, color);
                    }
                    paint_circle(p(4.8, 5.2), b.size.width * (1.0 / 14.0), color, window);
                    let mut hill = PathBuilder::stroke(sw);
                    hill.move_to(p(2.5, 10.4));
                    hill.line_to(p(5.8, 7.2));
                    hill.line_to(p(8.2, 9.4));
                    hill.line_to(p(10.0, 7.8));
                    hill.line_to(p(11.8, 10.2));
                    if let Ok(path) = hill.build() {
                        window.paint_path(path, color);
                    }
                }
                DiffFileKind::Sheet => {
                    let mut frame = PathBuilder::stroke(sw);
                    frame.move_to(p(2.2, 2.2));
                    frame.line_to(p(11.8, 2.2));
                    frame.line_to(p(11.8, 11.8));
                    frame.line_to(p(2.2, 11.8));
                    frame.close();
                    if let Ok(path) = frame.build() {
                        window.paint_path(path, color);
                    }
                    for (a, c) in [
                        (p(2.2, 5.6), p(11.8, 5.6)),
                        (p(2.2, 8.8), p(11.8, 8.8)),
                        (p(6.2, 2.2), p(6.2, 11.8)),
                    ] {
                        let mut line = PathBuilder::stroke(sw);
                        line.move_to(a);
                        line.line_to(c);
                        if let Ok(path) = line.build() {
                            window.paint_path(path, color);
                        }
                    }
                }
                DiffFileKind::Code => {
                    let mut left = PathBuilder::stroke(sw);
                    left.move_to(p(4.8, 4.0));
                    left.line_to(p(2.0, 7.0));
                    left.line_to(p(4.8, 10.0));
                    if let Ok(path) = left.build() {
                        window.paint_path(path, color);
                    }
                    let mut right = PathBuilder::stroke(sw);
                    right.move_to(p(9.2, 4.0));
                    right.line_to(p(12.0, 7.0));
                    right.line_to(p(9.2, 10.0));
                    if let Ok(path) = right.build() {
                        window.paint_path(path, color);
                    }
                    let mut slash = PathBuilder::stroke(sw);
                    slash.move_to(p(8.0, 3.0));
                    slash.line_to(p(6.0, 11.0));
                    if let Ok(path) = slash.build() {
                        window.paint_path(path, color);
                    }
                }
                DiffFileKind::Doc => {
                    let mut page = PathBuilder::stroke(sw);
                    page.move_to(p(3.0, 1.8));
                    page.line_to(p(8.6, 1.8));
                    page.line_to(p(11.2, 4.4));
                    page.line_to(p(11.2, 12.2));
                    page.line_to(p(3.0, 12.2));
                    page.close();
                    if let Ok(path) = page.build() {
                        window.paint_path(path, color);
                    }
                    for (a, c) in [(p(4.8, 6.8), p(9.4, 6.8)), (p(4.8, 9.4), p(8.4, 9.4))] {
                        let mut line = PathBuilder::stroke(sw);
                        line.move_to(a);
                        line.line_to(c);
                        if let Ok(path) = line.build() {
                            window.paint_path(path, color);
                        }
                    }
                }
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}
