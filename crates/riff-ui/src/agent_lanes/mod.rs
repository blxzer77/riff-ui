//! riff-uiux `AgentLanes`: live multi-agent timeline with one lane per agent,
//! tasks growing into "now", curved dashed hand-offs between agents, inline
//! approval popovers on waiting blocks, and summary tooltips.

mod style;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::base::Easing;
use gpui_kit::{
    AnyElement, App, Bounds, Context, CursorStyle, ElementId, Entity, FocusHandle, FontWeight,
    Hsla, ImageSource, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ObjectFit,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, Window,
    canvas, div, font, img, linear_color_stop, linear_gradient, point, prelude::FluentBuilder as _,
    px,
};

use crate::paint::{paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    DEFAULT_SPAN_MS, Look, MAX_WIDTH, MIN_MS, NARROW_BP, PULSE_PERIOD_MS, ROW_H, SHIMMER_PERIOD_MS,
    logo_image, tool_image,
};
pub use style::{LaneLogo, LaneToolIcon};

const TICK_MINUTES: [u64; 11] = [1, 5, 10, 15, 30, 60, 120, 180, 360, 720, 1440];

pub type LaneTaskCallback = Rc<dyn Fn(&LaneTask, &mut Window, &mut App) + 'static>;

/// One agent lane in [`AgentLanes`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaneAgent {
    pub id: SharedString,
    pub name: SharedString,
    pub model: Option<SharedString>,
    pub avatar: Option<LaneLogo>,
}

impl LaneAgent {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            model: None,
            avatar: None,
        }
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        let s = model.into();
        self.model = (!s.is_empty()).then_some(s);
        self
    }

    pub fn avatar(mut self, logo: LaneLogo) -> Self {
        self.avatar = Some(logo);
        self
    }
}

/// Execution status of a [`LaneTask`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LaneTaskStatus {
    #[default]
    Done,
    Running,
    Waiting,
    Failed,
}

impl LaneTaskStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Done => "Done",
            Self::Running => "Running",
            Self::Waiting => "Needs you",
            Self::Failed => "Failed",
        }
    }
}

/// One task block positioned along an agent's lane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaneTask {
    pub id: SharedString,
    pub agent_id: SharedString,
    pub title: SharedString,
    pub status: LaneTaskStatus,
    pub start: i64,
    pub end: Option<i64>,
    pub handoff_to: Option<SharedString>,
    pub ask: Option<SharedString>,
    pub summary: Vec<SharedString>,
    pub tools: Vec<LaneToolIcon>,
}

impl LaneTask {
    pub fn new(
        id: impl Into<SharedString>,
        agent_id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        status: LaneTaskStatus,
        start: i64,
    ) -> Self {
        Self {
            id: id.into(),
            agent_id: agent_id.into(),
            title: title.into(),
            status,
            start,
            end: None,
            handoff_to: None,
            ask: None,
            summary: Vec::new(),
            tools: Vec::new(),
        }
    }

    pub fn end(mut self, end: i64) -> Self {
        self.end = Some(end);
        self
    }

    pub fn handoff_to(mut self, target_task_id: impl Into<SharedString>) -> Self {
        let s = target_task_id.into();
        self.handoff_to = (!s.is_empty()).then_some(s);
        self
    }

    pub fn ask(mut self, ask: impl Into<SharedString>) -> Self {
        let s = ask.into();
        self.ask = (!s.is_empty()).then_some(s);
        self
    }

    pub fn summary(mut self, lines: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.summary = lines.into_iter().map(Into::into).collect();
        self
    }

    pub fn tools(mut self, tools: impl IntoIterator<Item = LaneToolIcon>) -> Self {
        self.tools = tools.into_iter().collect();
        self
    }
}

/// Deterministic overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct AgentLanesPin {
    pub open_task: Option<SharedString>,
    pub freeze: Option<Duration>,
}

/// Formats millisecond duration matching `agent-lanes.tsx`'s `o$1(ms)`.
pub fn format_duration(ms: i64) -> String {
    let mins = ((ms as f64) / 60_000.0).round().max(0.0) as u64;
    if mins < 60 {
        return format!("{mins}m");
    }
    let hours = mins / 60;
    let rem_m = mins % 60;
    if hours < 24 {
        if rem_m > 0 {
            format!("{hours}h {rem_m}m")
        } else {
            format!("{hours}h")
        }
    } else {
        let days = hours / 24;
        let rem_h = hours % 24;
        if rem_h > 0 {
            format!("{days}d {rem_h}h")
        } else {
            format!("{days}d")
        }
    }
}

/// Computes up to 2 uppercase initials matching `agent-lanes.tsx`'s `s$1(name)`.
pub fn agent_initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}

/// Computes `(left_fraction, label)` ticks for a timeline span in milliseconds.
pub fn compute_ticks(span_ms: u64) -> Vec<(f32, String)> {
    let span = span_ms.max(MIN_MS);
    let step_min = TICK_MINUTES
        .iter()
        .copied()
        .find(|&m| (span as f64) / ((m * MIN_MS) as f64) <= 6.0)
        .unwrap_or_else(|| {
            let days = ((span as f64) / (8640.0 * MIN_MS as f64)).ceil().max(1.0) as u64;
            days * 1440
        });
    let step_ms = step_min * MIN_MS;
    let mut out = Vec::new();
    let mut ago = span.saturating_sub(step_ms);
    while ago > 0 {
        let frac = 1.0 - (ago as f64 / span as f64);
        out.push((
            frac as f32,
            format!("\u{2212}{}", format_duration(ago as i64)),
        ));
        ago = ago.saturating_sub(step_ms);
    }
    out
}

fn current_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Clone, Copy)]
struct LocalDecision {
    status: LaneTaskStatus,
    end: Option<i64>,
}

struct LanesState {
    focus_handle: FocusHandle,
    open_task: Option<SharedString>,
    overrides: BTreeMap<SharedString, LocalDecision>,
    measured_width: Option<f32>,
    started: Instant,
    pin_applied: bool,
}

impl LanesState {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            open_task: None,
            overrides: BTreeMap::new(),
            measured_width: None,
            started: Instant::now(),
            pin_applied: false,
        }
    }
}

#[derive(Clone, Copy)]
struct HandoffCurve {
    x1_frac: f32,
    y1: f32,
    x2_frac: f32,
    y2: f32,
    running: bool,
    faded: bool,
}

/// Live multi-agent lane timeline matching riff-uiux `AgentLanes`.
#[derive(IntoElement)]
pub struct AgentLanes {
    id: ElementId,
    agents: Vec<LaneAgent>,
    tasks: Vec<LaneTask>,
    span_ms: u64,
    now_ms: Option<i64>,
    title: SharedString,
    highlight: Option<SharedString>,
    width: Option<Pixels>,
    on_approve: Option<LaneTaskCallback>,
    on_reject: Option<LaneTaskCallback>,
    on_open: Option<LaneTaskCallback>,
    pin: Option<AgentLanesPin>,
}

impl AgentLanes {
    pub fn new(
        id: impl Into<ElementId>,
        agents: impl IntoIterator<Item = LaneAgent>,
        tasks: impl IntoIterator<Item = LaneTask>,
    ) -> Self {
        Self {
            id: id.into(),
            agents: agents.into_iter().collect(),
            tasks: tasks.into_iter().collect(),
            span_ms: DEFAULT_SPAN_MS,
            now_ms: None,
            title: "Agents".into(),
            highlight: None,
            width: None,
            on_approve: None,
            on_reject: None,
            on_open: None,
            pin: None,
        }
    }

    pub fn span_ms(mut self, span_ms: u64) -> Self {
        self.span_ms = span_ms.max(MIN_MS);
        self
    }

    pub fn now_ms(mut self, now_ms: i64) -> Self {
        self.now_ms = Some(now_ms);
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn highlight(mut self, agent_id: impl Into<SharedString>) -> Self {
        let s = agent_id.into();
        self.highlight = (!s.is_empty()).then_some(s);
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_approve(mut self, f: impl Fn(&LaneTask, &mut Window, &mut App) + 'static) -> Self {
        self.on_approve = Some(Rc::new(f));
        self
    }

    pub fn on_reject(mut self, f: impl Fn(&LaneTask, &mut Window, &mut App) + 'static) -> Self {
        self.on_reject = Some(Rc::new(f));
        self
    }

    pub fn on_open(mut self, f: impl Fn(&LaneTask, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: AgentLanesPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for AgentLanes {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone().unwrap_or_default();
        let is_frozen = pin.freeze.is_some();

        let state: Entity<LanesState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                LanesState::new(cx)
            });

        state.update(cx, |s, _| {
            if !s.pin_applied {
                s.pin_applied = true;
                if let Some(open_id) = &pin.open_task {
                    s.open_task = Some(open_id.clone());
                }
            }
        });

        let (focus_handle, open_task_id, overrides, measured_w, started) = {
            let s = state.read(cx);
            (
                s.focus_handle.clone(),
                s.open_task.clone(),
                s.overrides.clone(),
                s.measured_width,
                s.started,
            )
        };

        let now = self.now_ms.unwrap_or_else(current_epoch_ms);
        let span = self.span_ms.max(MIN_MS);
        let win_start = now - span as i64;

        // Apply local uncontrolled status overrides
        let live_tasks: Vec<LaneTask> = self
            .tasks
            .iter()
            .map(|t| {
                if let Some(ov) = overrides.get(&t.id) {
                    let mut cloned = t.clone();
                    cloned.status = ov.status;
                    if ov.end.is_some() {
                        cloned.end = ov.end;
                    }
                    cloned
                } else {
                    t.clone()
                }
            })
            .collect();

        let running_count = live_tasks
            .iter()
            .filter(|t| t.status == LaneTaskStatus::Running)
            .count();
        let waiting_count = live_tasks
            .iter()
            .filter(|t| t.status == LaneTaskStatus::Waiting)
            .count();

        let has_live_anim = running_count > 0 || waiting_count > 0;
        if has_live_anim && !is_frozen {
            window.request_animation_frame();
        }
        let anim_ms = pin
            .freeze
            .map(|d| d.as_secs_f32() * 1000.0)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.0);

        let pulse_alpha = if waiting_count > 0 && !is_frozen {
            let p = (anim_ms % PULSE_PERIOD_MS) / PULSE_PERIOD_MS;
            let wave = if p < 0.5 { p * 2.0 } else { (1.0 - p) * 2.0 };
            0.35 + 0.65 * Easing::EaseInOut.sample(wave)
        } else {
            1.0
        };
        let shimmer_frac = if running_count > 0 && !is_frozen {
            Some((anim_ms % SHIMMER_PERIOD_MS) / SHIMMER_PERIOD_MS)
        } else {
            None
        };
        let flow_offset = if running_count > 0 && !is_frozen {
            (anim_ms * 0.015) % 6.0
        } else {
            0.0
        };

        let root_w_px = self
            .width
            .map(f32::from)
            .or(measured_w)
            .unwrap_or(f32::from(MAX_WIDTH));
        let narrow = px(root_w_px) <= NARROW_BP;
        let left_col_w = if narrow { 48.0 } else { 168.0 };
        // Tray padding 8px + card right padding 16px + left col
        let track_w = (root_w_px - 8.0 - 16.0 - left_col_w).max(120.0);
        let row_count = self.agents.len();
        let track_h = (row_count as f32 * ROW_H).max(ROW_H);

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();
        let mut tnum_med = tnum_font.clone();
        tnum_med.weight = FontWeight::MEDIUM;

        // Top header bar (.ui-al__bar)
        let running_summary = (!narrow).then(|| {
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .child(dot_6px(look.run_fg))
                .child(
                    div()
                        .font(tnum_font.clone())
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.text)
                        .whitespace_nowrap()
                        .child(format!("{running_count} running")),
                )
        });

        let waiting_summary = (waiting_count > 0).then(|| {
            let verb = if waiting_count == 1 { "needs" } else { "need" };
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .child(dot_6px(look.warn_fg.opacity(pulse_alpha)))
                .child(
                    div()
                        .font(tnum_font.clone())
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.warn_fg)
                        .whitespace_nowrap()
                        .child(format!("{waiting_count} {verb} you")),
                )
        });

        let header_bar = div()
            .w_full()
            .pt(px(8.))
            .px(px(12.))
            .pb(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex_none()
                    .size(px(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon_spark(look.spark)),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.strong)
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .ml(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .when_some(running_summary, |d, r| d.child(r))
                    .when_some(waiting_summary, |d, w| d.child(w)),
            )
            .child(
                div()
                    .flex_none()
                    .py(px(3.))
                    .px(px(10.))
                    .rounded_full()
                    .bg(look.card)
                    .shadow(look.tile_shadow.clone())
                    .font(tnum_med.clone())
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(look.text)
                    .whitespace_nowrap()
                    .child(format!("Last {}", format_duration(span as i64))),
            );

        // Agent index map for fast lookup
        let agent_rows: BTreeMap<SharedString, usize> = self
            .agents
            .iter()
            .enumerate()
            .map(|(i, a)| (a.id.clone(), i))
            .collect();
        let agent_names: BTreeMap<SharedString, SharedString> = self
            .agents
            .iter()
            .map(|a| (a.id.clone(), a.name.clone()))
            .collect();

        // Left column: agent identities (.ui-al__agents)
        let mut agent_els = Vec::with_capacity(self.agents.len());
        for agent in &self.agents {
            let faded = self.highlight.as_ref().is_some_and(|hl| hl != &agent.id);
            let agent_running = live_tasks
                .iter()
                .any(|t| t.agent_id == agent.id && t.status == LaneTaskStatus::Running);
            let agent_waiting = live_tasks
                .iter()
                .any(|t| t.agent_id == agent.id && t.status == LaneTaskStatus::Waiting);

            let avatar_el: AnyElement = if let Some(logo) = agent.avatar {
                div()
                    .flex_none()
                    .size(px(26.))
                    .rounded_full()
                    .bg(look.card)
                    .shadow(look.tile_shadow.clone())
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        img(ImageSource::Render(logo_image(logo, look.dark)))
                            .flex_none()
                            .size(px(14.))
                            .object_fit(ObjectFit::Contain),
                    )
                    .into_any_element()
            } else {
                div()
                    .flex_none()
                    .size(px(26.))
                    .rounded_full()
                    .bg(look.fill)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.))
                    .line_height(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.text)
                    .child(agent_initials(agent.name.as_ref()))
                    .into_any_element()
            };

            let state_tag = (!agent_running).then(|| {
                let (label, bg, fg) = if agent_waiting {
                    ("Needs you", look.warn_bg, look.warn_fg)
                } else {
                    ("Idle", look.fill, look.text)
                };
                div()
                    .flex_none()
                    .ml(px(6.))
                    .px(px(5.))
                    .rounded(px(3.))
                    .bg(bg)
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg)
                    .whitespace_nowrap()
                    .child(label)
            });

            let who_el = (!narrow).then(|| {
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(14.))
                                    .line_height(px(18.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child(agent.name.clone()),
                            )
                            .when_some(state_tag, |d, tag| d.child(tag)),
                    )
                    .when_some(agent.model.clone(), |d, m| {
                        d.child(
                            div()
                                .w_full()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .text_color(look.muted)
                                .child(m),
                        )
                    })
            });

            agent_els.push(
                div()
                    .w_full()
                    .h(px(ROW_H))
                    .when(narrow, |d| d.px(px(11.)))
                    .when(!narrow, |d| d.pl(px(16.)).pr(px(12.)))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .when(faded, |d| d.opacity(0.4))
                    .child(avatar_el)
                    .when_some(who_el, |d, who| d.child(who)),
            );
        }

        let agents_col = div()
            .flex_none()
            .w(px(left_col_w))
            .flex()
            .flex_col()
            .children(agent_els);

        // Ticks & labels
        let ticks = compute_ticks(span);
        let tick_fracs: Vec<f32> = ticks.iter().map(|(f, _)| *f).collect();

        // Hand-off curves between tasks
        let task_by_id: BTreeMap<SharedString, &LaneTask> =
            live_tasks.iter().map(|t| (t.id.clone(), t)).collect();
        let mut curves: Vec<HandoffCurve> = Vec::new();
        for src in &live_tasks {
            let Some(target_id) = &src.handoff_to else {
                continue;
            };
            let Some(&dst) = task_by_id.get(target_id) else {
                continue;
            };
            let (Some(&row1), Some(&row2)) =
                (agent_rows.get(&src.agent_id), agent_rows.get(&dst.agent_id))
            else {
                continue;
            };
            let t1 = src.end.unwrap_or(now);
            let t2 = dst.start;
            let x1_frac = (t1 - win_start) as f32 / span as f32;
            let x2_frac = (t2 - win_start) as f32 / span as f32;
            if x1_frac.max(x2_frac) < 0.0 || x1_frac.min(x2_frac) > 1.0 {
                continue;
            }
            let faded = self
                .highlight
                .as_ref()
                .is_some_and(|hl| hl != &src.agent_id && hl != &dst.agent_id);
            curves.push(HandoffCurve {
                x1_frac,
                y1: row1 as f32 * ROW_H + ROW_H * 0.5,
                x2_frac,
                y2: row2 as f32 * ROW_H + ROW_H * 0.5,
                running: dst.status == LaneTaskStatus::Running,
                faded,
            });
        }

        // Track background canvas: horizontal row lines, vertical dashed ticks, hand-off curves
        let line_col = look.line;
        let rail_col = look.rail;
        let run_edge_col = look.run_edge;
        let grid_and_curves = canvas(
            |_, _, _| {},
            move |b: Bounds<Pixels>, (), window, _| {
                let w = f32::from(b.size.width);
                let h = f32::from(b.size.height);

                // Horizontal row dividers (0.5px)
                for row in 1..=row_count {
                    let y = b.origin.y + px(row as f32 * ROW_H);
                    let mut pb = PathBuilder::stroke(px(0.5));
                    pb.move_to(point(b.origin.x, y));
                    pb.line_to(point(b.origin.x + px(w), y));
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, line_col);
                    }
                }

                // Vertical dashed tick lines
                for &frac in &tick_fracs {
                    let x = b.origin.x + px(frac * w);
                    let mut y = 0.0f32;
                    while y < h {
                        let y_end = (y + 3.0).min(h);
                        let mut pb = PathBuilder::stroke(px(0.5));
                        pb.move_to(point(x, b.origin.y + px(y)));
                        pb.line_to(point(x, b.origin.y + px(y_end)));
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, line_col);
                        }
                        y += 6.0;
                    }
                }

                // Curved dashed hand-off paths
                for curve in &curves {
                    let x1 = curve.x1_frac * w;
                    let x2 = curve.x2_frac * w;
                    let s = (w * 0.024).max((x2 - x1).abs() * 0.5);
                    let p0 = (x1, curve.y1);
                    let p1 = (x1 + s, curve.y1);
                    let p2 = (x2 - s, curve.y2);
                    let p3 = (x2, curve.y2);
                    let base = if curve.running {
                        run_edge_col
                    } else {
                        rail_col
                    };
                    let col = if curve.faded { base.opacity(0.4) } else { base };
                    let phase = if curve.running { flow_offset } else { 0.0 };
                    paint_dashed_cubic(b.origin, p0, p1, p2, p3, col, phase, window);
                }
            },
        )
        .size_full();

        // Tick labels above track + "now" badge
        let mut axis_labels: Vec<AnyElement> = Vec::with_capacity(ticks.len() + 1);
        for (frac, lbl) in &ticks {
            let x = (*frac * track_w).round();
            axis_labels.push(
                div()
                    .absolute()
                    .left(px((x - 28.0).max(-10.0)))
                    .top(px(-20.))
                    .w(px(56.))
                    .flex()
                    .justify_center()
                    .font(tnum_font.clone())
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .text_color(look.faint)
                    .whitespace_nowrap()
                    .child(lbl.clone())
                    .into_any_element(),
            );
        }
        axis_labels.push(
            div()
                .absolute()
                .right(px(0.))
                .top(px(-20.))
                .px(px(5.))
                .rounded(px(4.))
                .bg(look.run_bg)
                .font(tnum_med.clone())
                .text_size(px(10.))
                .line_height(px(14.))
                .text_color(look.run_fg)
                .child("now")
                .into_any_element(),
        );

        // Task block elements
        let mut block_els: Vec<AnyElement> = Vec::new();
        let mut open_anchor: Option<(LaneTask, usize, f32, f32)> = None;

        for task in &live_tasks {
            let Some(&row) = agent_rows.get(&task.agent_id) else {
                continue;
            };
            let t_end = task.end.unwrap_or(now);
            if t_end <= win_start || task.start >= now {
                continue;
            }

            let raw_left_frac = (task.start - win_start) as f32 / span as f32;
            let raw_right_frac = (t_end - win_start) as f32 / span as f32;
            let clipped_left = task.start < win_start;

            let x_left = (raw_left_frac.max(0.0)) * track_w;
            let x_right = (raw_right_frac.min(1.0)) * track_w;
            let min_w = if matches!(
                task.status,
                LaneTaskStatus::Running | LaneTaskStatus::Waiting
            ) {
                0.0
            } else {
                6.0
            };
            let blk_w = (x_right - x_left).max(min_w);
            let pad_left = if clipped_left && task.end.is_none() {
                40.0
            } else {
                10.0
            };

            let faded = self
                .highlight
                .as_ref()
                .is_some_and(|hl| hl != &task.agent_id);
            let is_open = open_task_id.as_ref() == Some(&task.id);
            if is_open {
                open_anchor = Some((task.clone(), row, x_left, blk_w));
            }

            let (bg, fg, hover_bg) = match task.status {
                LaneTaskStatus::Done => (look.done, look.text, Some(look.fill)),
                LaneTaskStatus::Running => (look.run_bg, look.run_fg, None),
                LaneTaskStatus::Waiting => (look.warn_bg, look.warn_fg, None),
                LaneTaskStatus::Failed => (look.danger_bg, look.danger_fg, None),
            };

            let tools_el = (!task.tools.is_empty()).then(|| {
                div()
                    .flex_none()
                    .mr(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .children(task.tools.iter().take(3).copied().map(|tool| {
                        img(ImageSource::Render(tool_image(tool, look.dark)))
                            .flex_none()
                            .size(px(12.))
                            .object_fit(ObjectFit::Contain)
                    }))
            });

            let waiting_flag = (task.status == LaneTaskStatus::Waiting).then(|| {
                div()
                    .flex_none()
                    .ml(px(6.))
                    .mr(px(-6.))
                    .h(px(20.))
                    .px(px(6.))
                    .rounded(px(6.))
                    .bg(look.card)
                    .shadow(look.tile_shadow.clone())
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(icon_warn_triangle(look.warn_fg))
                    .child(
                        div()
                            .text_size(px(11.))
                            .line_height(px(18.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.warn_fg)
                            .whitespace_nowrap()
                            .child("Needs you"),
                    )
            });

            let running_edge = (task.status == LaneTaskStatus::Running).then(|| {
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right_0()
                    .w(px(2.))
                    .bg(look.run_edge)
            });

            let shimmer_el = (task.status == LaneTaskStatus::Running)
                .then_some(shimmer_frac)
                .flatten()
                .map(|frac| {
                    let sw = (blk_w * 0.45).max(36.0);
                    let sx = -sw + (blk_w + sw) * frac;
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(px(sx))
                        .w(px(sw))
                        .bg(linear_gradient(
                            90.,
                            linear_color_stop(look.shimmer.opacity(0.), 0.),
                            linear_color_stop(look.shimmer, 0.5),
                        ))
                });

            let st_blk = state.clone();
            let fh_blk = focus_handle.clone();
            let tid = task.id.clone();

            block_els.push(
                div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("task-{}", task.id),
                    )))
                    .role(Role::Button)
                    .aria_label(task.title.clone())
                    .test_support()
                    .absolute()
                    .left(px(x_left))
                    .top(px(row as f32 * ROW_H + 10.0))
                    .w(px(blk_w))
                    .h(px(ROW_H - 20.0))
                    .pl(px(pad_left))
                    .pr(px(10.))
                    .rounded(px(8.))
                    .bg(bg)
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .cursor(CursorStyle::PointingHand)
                    .when(faded, |d| d.opacity(0.4))
                    .when_some(hover_bg, |d, hb| d.hover(move |s| s.bg(hb)))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        fh_blk.focus(window, cx);
                        st_blk.update(cx, |s, cx| {
                            if s.open_task.as_ref() == Some(&tid) {
                                s.open_task = None;
                            } else {
                                s.open_task = Some(tid.clone());
                            }
                            cx.notify();
                        });
                    })
                    .when_some(shimmer_el, |d, sh| d.child(sh))
                    .when_some(tools_el, |d, tl| d.child(tl))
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
                            .text_color(fg)
                            .child(task.title.clone()),
                    )
                    .when_some(waiting_flag, |d, fl| d.child(fl))
                    .when_some(running_edge, |d, ed| d.child(ed))
                    .into_any_element(),
            );
        }

        // Left-edge 40px fade mask overlay (mimics CSS mask-image)
        let left_fade =
            div()
                .absolute()
                .left_0()
                .top_0()
                .bottom_0()
                .w(px(40.))
                .bg(linear_gradient(
                    90.,
                    linear_color_stop(look.card, 0.),
                    linear_color_stop(look.card.opacity(0.), 1.),
                ));

        // Open popover: decision dialog for Waiting, dark summary tooltip for others
        let popover_el: Option<AnyElement> = open_anchor.map(|(task, row, x_left, blk_w)| {
            let pop_w = if task.status == LaneTaskStatus::Waiting {
                290.0f32
            } else {
                230.0f32
            };
            let est_h = if task.status == LaneTaskStatus::Waiting {
                112.0f32
            } else {
                92.0f32
            };
            let center_x = x_left + blk_w * 0.5;
            let pop_left = (center_x - pop_w * 0.5).clamp(8.0, (track_w - pop_w - 8.0).max(8.0));
            let blk_top = row as f32 * ROW_H + 10.0;
            let blk_bottom = row as f32 * ROW_H + ROW_H - 10.0;
            let pop_top = if blk_top - est_h - 6.0 >= 0.0 {
                blk_top - est_h - 6.0
            } else {
                blk_bottom + 6.0
            };

            if task.status == LaneTaskStatus::Waiting {
                let st_rej = state.clone();
                let fh_rej = focus_handle.clone();
                let on_rej = self.on_reject.clone();
                let t_rej = task.clone();
                let wash = look.wash;

                let st_app = state.clone();
                let fh_app = focus_handle.clone();
                let on_app = self.on_approve.clone();
                let t_app = task.clone();

                div()
                    .id(ElementId::from((self.id.clone(), "ask-dialog")))
                    .role(Role::Dialog)
                    .aria_label(format!("Approval for {}", task.title))
                    .absolute()
                    .left(px(pop_left))
                    .top(px(pop_top))
                    .w(px(pop_w))
                    .p(px(14.))
                    .rounded(px(14.))
                    .bg(look.overlay)
                    .shadow(look.pop_shadow.clone())
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .text_size(px(13.5))
                            .line_height(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.strong)
                            .child(task.title.clone()),
                    )
                    .when_some(task.ask.clone(), |d, ask_txt| {
                        d.child(
                            div()
                                .mt(px(4.))
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .text_color(look.text)
                                .child(ask_txt),
                        )
                    })
                    .child(
                        div()
                            .mt(px(12.))
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(8.))
                            .child(
                                div()
                                    .id(ElementId::from((self.id.clone(), "ask-reject")))
                                    .role(Role::Button)
                                    .aria_label("Reject")
                                    .test_support()
                                    .h(px(30.))
                                    .px(px(12.))
                                    .rounded(px(8.))
                                    .bg(look.card)
                                    .border_1()
                                    .border_color(look.line)
                                    .hover(move |s| s.bg(wash))
                                    .flex()
                                    .items_center()
                                    .cursor(CursorStyle::PointingHand)
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(move |_, window, cx| {
                                        fh_rej.focus(window, cx);
                                        if let Some(cb) = &on_rej {
                                            cb(&t_rej, window, cx);
                                            st_rej.update(cx, |s, cx| {
                                                s.open_task = None;
                                                cx.notify();
                                            });
                                        } else {
                                            st_rej.update(cx, |s, cx| {
                                                s.overrides.insert(
                                                    t_rej.id.clone(),
                                                    LocalDecision {
                                                        status: LaneTaskStatus::Failed,
                                                        end: Some(now),
                                                    },
                                                );
                                                s.open_task = None;
                                                cx.notify();
                                            });
                                        }
                                    })
                                    .child("Reject"),
                            )
                            .child(
                                div()
                                    .id(ElementId::from((self.id.clone(), "ask-approve")))
                                    .role(Role::Button)
                                    .aria_label("Approve")
                                    .test_support()
                                    .h(px(30.))
                                    .px(px(12.))
                                    .rounded(px(8.))
                                    .bg(look.solid)
                                    .hover(|s| s.opacity(0.9))
                                    .flex()
                                    .items_center()
                                    .cursor(CursorStyle::PointingHand)
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.on_solid)
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(move |_, window, cx| {
                                        fh_app.focus(window, cx);
                                        if let Some(cb) = &on_app {
                                            cb(&t_app, window, cx);
                                            st_app.update(cx, |s, cx| {
                                                s.open_task = None;
                                                cx.notify();
                                            });
                                        } else {
                                            st_app.update(cx, |s, cx| {
                                                s.overrides.insert(
                                                    t_app.id.clone(),
                                                    LocalDecision {
                                                        status: LaneTaskStatus::Running,
                                                        end: None,
                                                    },
                                                );
                                                s.open_task = None;
                                                cx.notify();
                                            });
                                        }
                                    })
                                    .child("Approve"),
                            ),
                    )
                    .into_any_element()
            } else {
                let agent_name = agent_names
                    .get(&task.agent_id)
                    .map(SharedString::as_ref)
                    .unwrap_or("Agent");
                let dur = format_duration(task.end.unwrap_or(now) - task.start);
                let meta_line = format!("{agent_name} · {} · {dur}", task.status.label());

                let body_el: AnyElement = if !task.summary.is_empty() {
                    div()
                        .mt(px(6.))
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .children(task.summary.iter().map(|line| {
                            div()
                                .flex()
                                .items_start()
                                .gap(px(5.))
                                .text_size(px(12.))
                                .line_height(px(17.))
                                .text_color(look.tip_ink)
                                .child("•")
                                .child(div().flex_1().min_w_0().child(line.clone()))
                        }))
                        .into_any_element()
                } else {
                    div()
                        .mt(px(4.))
                        .text_size(px(12.5))
                        .line_height(px(17.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.tip_ink)
                        .child(task.title.clone())
                        .into_any_element()
                };

                let open_btn = self.on_open.clone().map(|cb| {
                    let t_open = task.clone();
                    let fh_open = focus_handle.clone();
                    div().mt(px(8.)).flex().items_center().child(
                        div()
                            .id(ElementId::from((self.id.clone(), "tip-open")))
                            .role(Role::Button)
                            .aria_label("Open")
                            .test_support()
                            .border_b_1()
                            .border_color(look.tip_ink)
                            .cursor(CursorStyle::PointingHand)
                            .text_size(px(12.))
                            .line_height(px(15.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.tip_ink)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                fh_open.focus(window, cx);
                                cb(&t_open, window, cx);
                            })
                            .child("Open"),
                    )
                });

                div()
                    .id(ElementId::from((self.id.clone(), "task-tip")))
                    .role(Role::Tooltip)
                    .aria_label(format!("Details for {}", task.title))
                    .absolute()
                    .left(px(pop_left))
                    .top(px(pop_top))
                    .w(px(pop_w))
                    .py(px(10.))
                    .px(px(12.))
                    .rounded(px(12.))
                    .bg(look.tip_bg)
                    .shadow(look.pop_shadow.clone())
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .font(tnum_font.clone())
                            .text_size(px(11.5))
                            .line_height(px(16.))
                            .text_color(look.tip_muted)
                            .child(meta_line),
                    )
                    .child(body_el)
                    .when_some(open_btn, |d, btn| d.child(btn))
                    .into_any_element()
            }
        });

        let track_col = div()
            .relative()
            .flex_1()
            .min_w_0()
            .h(px(track_h))
            .child(div().absolute().inset_0().child(grid_and_curves))
            .children(axis_labels)
            .children(block_els)
            .child(left_fade)
            .when_some(popover_el, |d, pop| d.child(pop));

        let card = div()
            .w_full()
            .pt(px(26.))
            .pr(px(16.))
            .pb(px(12.))
            .rounded(px(16.))
            .bg(look.card)
            .shadow(look.card_shadow)
            .flex()
            .items_start()
            .child(agents_col)
            .child(track_col);

        // Width probe for responsive narrow breakpoint
        let st_measure = state.clone();
        let measure_overlay = canvas(
            move |b: Bounds<Pixels>, _, cx| {
                let w = f32::from(b.size.width);
                if w > 0. {
                    let prev = st_measure.read(cx).measured_width;
                    if prev.map(|p| (p - w).abs() > 0.5).unwrap_or(true) {
                        let st = st_measure.clone();
                        cx.defer(move |cx| {
                            st.update(cx, |s, cx| {
                                s.measured_width = Some(w);
                                cx.notify();
                            });
                        });
                    }
                }
            },
            |_, _, _, _| {},
        )
        .size_full();

        let st_bg = state.clone();
        let fh_bg = focus_handle.clone();
        let st_key = state;

        let mut root = div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .track_focus(&focus_handle)
            .relative()
            .w_full()
            .max_w(MAX_WIDTH)
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(look.ink)
            .on_click(move |_, window, cx| {
                fh_bg.focus(window, cx);
                st_bg.update(cx, |s, cx| {
                    if s.open_task.is_some() {
                        s.open_task = None;
                        cx.notify();
                    }
                });
            })
            .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.key.as_str() == "escape" && st_key.read(cx).open_task.is_some() {
                    st_key.update(cx, |s, cx| {
                        s.open_task = None;
                        cx.notify();
                    });
                    cx.stop_propagation();
                }
            });

        if let Some(w) = self.width {
            root = root.w(w);
        }

        root.child(div().absolute().inset_0().child(measure_overlay))
            .child(header_bar)
            .child(card)
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_dashed_cubic(
    origin: Point<Pixels>,
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    p3: (f32, f32),
    color: Hsla,
    phase: f32,
    window: &mut Window,
) {
    const STEPS: usize = 64;
    const DASH: f32 = 3.0;
    const GAP: f32 = 3.0;
    let period = DASH + GAP;

    let eval = |t: f32| -> (f32, f32) {
        let u = 1.0 - t;
        let u2 = u * u;
        let t2 = t * t;
        let x = u2 * u * p0.0 + 3.0 * u2 * t * p1.0 + 3.0 * u * t2 * p2.0 + t2 * t * p3.0;
        let y = u2 * u * p0.1 + 3.0 * u2 * t * p1.1 + 3.0 * u * t2 * p2.1 + t2 * t * p3.1;
        (x, y)
    };

    let mut dist = phase;
    let mut prev = eval(0.0);
    for step in 1..=STEPS {
        let cur = eval(step as f32 / STEPS as f32);
        let dx = cur.0 - prev.0;
        let dy = cur.1 - prev.1;
        let seg_len = (dx * dx + dy * dy).sqrt();
        if seg_len > 1e-4 {
            let mut walked = 0.0f32;
            while walked < seg_len {
                let cycle = (dist + walked) % period;
                let in_dash = cycle < DASH;
                let rem_phase = if in_dash {
                    DASH - cycle
                } else {
                    period - cycle
                };
                let chunk = rem_phase.min(seg_len - walked);
                if in_dash && chunk > 0.15 {
                    let f0 = walked / seg_len;
                    let f1 = (walked + chunk) / seg_len;
                    let a = point(
                        origin.x + px(prev.0 + dx * f0),
                        origin.y + px(prev.1 + dy * f0),
                    );
                    let b = point(
                        origin.x + px(prev.0 + dx * f1),
                        origin.y + px(prev.1 + dy * f1),
                    );
                    let mut pb = PathBuilder::stroke(px(1.0));
                    pb.move_to(a);
                    pb.line_to(b);
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, color);
                    }
                }
                walked += chunk;
            }
            dist += seg_len;
        }
        prev = cur;
    }
}

fn dot_6px(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            paint_circle(b.center(), b.size.width * 0.5, color, window);
        },
    )
    .flex_none()
    .size(px(6.))
    .into_any_element()
}

fn p_box(b: Bounds<Pixels>, grid: f32, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / grid),
        b.origin.y + b.size.height * (y / grid),
    )
}

fn icon_spark(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let mut pb = PathBuilder::fill();
            pb.move_to(p(7.0, 1.0));
            pb.cubic_bezier_to(p(13.0, 7.0), p(7.6, 5.4), p(8.6, 6.4));
            pb.cubic_bezier_to(p(7.0, 13.0), p(8.6, 7.6), p(7.6, 8.6));
            pb.cubic_bezier_to(p(1.0, 7.0), p(6.4, 8.6), p(5.4, 7.6));
            pb.cubic_bezier_to(p(7.0, 1.0), p(5.4, 6.4), p(6.4, 5.4));
            pb.close();
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn icon_warn_triangle(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.2 / 12.0);
            let mut tri = PathBuilder::stroke(sw);
            tri.move_to(p(6.0, 1.8));
            tri.line_to(p(10.6, 9.8));
            tri.line_to(p(1.4, 9.8));
            tri.close();
            if let Ok(path) = tri.build() {
                window.paint_path(path, color);
            }
            let mut bar = PathBuilder::stroke(sw);
            bar.move_to(p(6.0, 4.7));
            bar.line_to(p(6.0, 6.9));
            if let Ok(path) = bar.build() {
                window.paint_path(path, color);
            }
            paint_circle(p(6.0, 8.4), b.size.width * (0.65 / 12.0), color, window);
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}
