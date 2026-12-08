//! riff-uiux `AgentInbox`: multi-lane board and list inbox for active, blocked,
//! failed, and completed agent tasks with expandable step timelines and inline
//! Approve / Reject / Retry / Open actions.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, Context, CursorStyle, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder, Pixels,
    Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, canvas, div, font, point, prelude::FluentBuilder as _, px,
};

use crate::paint::{paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use style::{CARD_COMPACT_BP, COMPACT_BP, DEFAULT_WIDTH, Look};

const SPIN_PERIOD_MS: f32 = 900.;

pub type TaskHandler = Rc<dyn Fn(&AgentTask, &mut Window, &mut App) + 'static>;
pub type ViewChangeHandler = Rc<dyn Fn(AgentInboxView, &mut Window, &mut App) + 'static>;
pub type VoidHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Execution status of an [`AgentTask`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentTaskStatus {
    Running,
    Waiting,
    Done,
    Failed,
}

/// Board vs single-column list layout for [`AgentInbox`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AgentInboxView {
    #[default]
    Board,
    List,
}

/// Lane grouping for [`AgentInbox`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentInboxLane {
    Needs,
    Running,
    Done,
}

impl AgentInboxLane {
    pub fn label(self) -> &'static str {
        match self {
            Self::Needs => "Needs you",
            Self::Running => "Running",
            Self::Done => "Done",
        }
    }

    fn matches(self, status: AgentTaskStatus) -> bool {
        match self {
            Self::Needs => matches!(status, AgentTaskStatus::Waiting | AgentTaskStatus::Failed),
            Self::Running => status == AgentTaskStatus::Running,
            Self::Done => status == AgentTaskStatus::Done,
        }
    }
}

/// One timeline entry inside an expanded [`AgentTask`] card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentTaskStep {
    pub label: SharedString,
    pub time: Option<SharedString>,
}

impl AgentTaskStep {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            time: None,
        }
    }

    pub fn time(mut self, time: impl Into<SharedString>) -> Self {
        let t = time.into();
        self.time = (!t.is_empty()).then_some(t);
        self
    }
}

/// One task card displayed inside [`AgentInbox`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentTask {
    pub id: SharedString,
    pub title: SharedString,
    pub description: Option<SharedString>,
    pub agent: SharedString,
    pub status: AgentTaskStatus,
    pub elapsed_ms: Option<u64>,
    pub tools: Option<u64>,
    pub sources: Option<u64>,
    pub steps: Vec<AgentTaskStep>,
}

impl AgentTask {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        agent: impl Into<SharedString>,
        status: AgentTaskStatus,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: None,
            agent: agent.into(),
            status,
            elapsed_ms: None,
            tools: None,
            sources: None,
            steps: Vec::new(),
        }
    }

    pub fn description(mut self, desc: impl Into<SharedString>) -> Self {
        let d = desc.into();
        self.description = (!d.is_empty()).then_some(d);
        self
    }

    pub fn elapsed_ms(mut self, ms: u64) -> Self {
        self.elapsed_ms = Some(ms);
        self
    }

    pub fn tools(mut self, count: u64) -> Self {
        self.tools = Some(count);
        self
    }

    pub fn sources(mut self, count: u64) -> Self {
        self.sources = Some(count);
        self
    }

    pub fn steps(mut self, steps: impl IntoIterator<Item = AgentTaskStep>) -> Self {
        self.steps = steps.into_iter().collect();
        self
    }

    pub fn step(mut self, step: AgentTaskStep) -> Self {
        self.steps.push(step);
        self
    }
}

/// Deterministic overrides for stories and visual snapshots.
#[derive(Clone, Debug, Default)]
pub struct AgentInboxPin {
    pub expanded_id: Option<SharedString>,
    pub view: Option<AgentInboxView>,
    pub freeze: Option<Duration>,
}

/// Formats elapsed milliseconds matching upstream (`48s`, `2m 06s`, `1h 05m`, `1d 3h`).
pub fn format_clock(ms: u64) -> String {
    let total_secs = ms / 1000;
    if total_secs < 60 {
        return format!("{total_secs}s");
    }
    let m = total_secs / 60;
    if m < 60 {
        return format!("{m}m {:02}s", total_secs % 60);
    }
    let h = m / 60;
    if h < 24 {
        format!("{h}h {:02}m", m % 60)
    } else {
        format!("{}d {}h", h / 24, h % 24)
    }
}

/// Formats compact source/tool counts (`12`, `1.2k`, `1.4M`).
pub fn format_compact(n: u64) -> String {
    if n < 1_000 {
        return n.to_string();
    }
    if n < 1_000_000 {
        let s = format!("{:.1}", n as f64 / 1_000.0);
        return format!("{}k", s.trim_end_matches(".0"));
    }
    let s = format!("{:.1}", n as f64 / 1_000_000.0);
    format!("{}M", s.trim_end_matches(".0"))
}

/// Formats a lane counter with a `"999+"` cap.
pub fn format_lane_count(n: usize) -> String {
    if n > 999 {
        "999+".to_owned()
    } else {
        n.to_string()
    }
}

#[derive(Clone, Debug)]
struct TaskOverride {
    status: AgentTaskStatus,
    extra_steps: Vec<AgentTaskStep>,
    elapsed_ms: Option<u64>,
}

struct InboxState {
    view: AgentInboxView,
    expanded_id: Option<SharedString>,
    overrides: HashMap<SharedString, TaskOverride>,
    started: Instant,
    root_width: Cell<Pixels>,
}

impl InboxState {
    fn new(default_view: AgentInboxView, expanded_id: Option<SharedString>) -> Self {
        Self {
            view: default_view,
            expanded_id,
            overrides: HashMap::new(),
            started: Instant::now(),
            root_width: Cell::new(DEFAULT_WIDTH),
        }
    }

    fn apply_uncontrolled(
        &mut self,
        task_id: SharedString,
        next_status: AgentTaskStatus,
        note: &'static str,
        reset_elapsed: Option<u64>,
        cx: &mut Context<Self>,
    ) {
        let entry = self
            .overrides
            .entry(task_id)
            .or_insert_with(|| TaskOverride {
                status: next_status,
                extra_steps: Vec::new(),
                elapsed_ms: reset_elapsed,
            });
        entry.status = next_status;
        if reset_elapsed.is_some() {
            entry.elapsed_ms = reset_elapsed;
        }
        entry.extra_steps.push(AgentTaskStep::new(note));
        cx.notify();
    }
}

/// Multi-lane agent task inbox matching riff-uiux `AgentInbox`.
#[derive(IntoElement)]
pub struct AgentInbox {
    id: ElementId,
    tasks: Vec<AgentTask>,
    title: SharedString,
    action_label: Option<SharedString>,
    on_action: Option<VoidHandler>,
    view: Option<AgentInboxView>,
    default_view: AgentInboxView,
    lanes: Vec<AgentInboxLane>,
    highlight: Option<SharedString>,
    hide_bar: bool,
    width: Option<Pixels>,
    on_approve: Option<TaskHandler>,
    on_reject: Option<TaskHandler>,
    on_retry: Option<TaskHandler>,
    on_open: Option<TaskHandler>,
    on_view_change: Option<ViewChangeHandler>,
    pin: Option<AgentInboxPin>,
}

impl AgentInbox {
    pub fn new(id: impl Into<ElementId>, tasks: impl IntoIterator<Item = AgentTask>) -> Self {
        Self {
            id: id.into(),
            tasks: tasks.into_iter().collect(),
            title: "Agent inbox".into(),
            action_label: None,
            on_action: None,
            view: None,
            default_view: AgentInboxView::Board,
            lanes: vec![
                AgentInboxLane::Needs,
                AgentInboxLane::Running,
                AgentInboxLane::Done,
            ],
            highlight: None,
            hide_bar: false,
            width: None,
            on_approve: None,
            on_reject: None,
            on_retry: None,
            on_open: None,
            on_view_change: None,
            pin: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        on_click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        let lbl = label.into();
        if !lbl.is_empty() {
            self.action_label = Some(lbl);
            self.on_action = Some(Rc::new(on_click));
        }
        self
    }

    pub fn view(mut self, view: AgentInboxView) -> Self {
        self.view = Some(view);
        self
    }

    pub fn default_view(mut self, view: AgentInboxView) -> Self {
        self.default_view = view;
        self
    }

    pub fn lanes(mut self, lanes: impl IntoIterator<Item = AgentInboxLane>) -> Self {
        let collected: Vec<_> = lanes.into_iter().collect();
        if !collected.is_empty() {
            self.lanes = collected;
        }
        self
    }

    pub fn highlight(mut self, task_id: impl Into<SharedString>) -> Self {
        let h = task_id.into();
        self.highlight = (!h.is_empty()).then_some(h);
        self
    }

    pub fn hide_bar(mut self, hide: bool) -> Self {
        self.hide_bar = hide;
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_approve(
        mut self,
        handler: impl Fn(&AgentTask, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_approve = Some(Rc::new(handler));
        self
    }

    pub fn on_reject(
        mut self,
        handler: impl Fn(&AgentTask, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reject = Some(Rc::new(handler));
        self
    }

    pub fn on_retry(
        mut self,
        handler: impl Fn(&AgentTask, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_retry = Some(Rc::new(handler));
        self
    }

    pub fn on_open(
        mut self,
        handler: impl Fn(&AgentTask, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }

    pub fn on_view_change(
        mut self,
        handler: impl Fn(AgentInboxView, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_view_change = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: AgentInboxPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for AgentInbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone().unwrap_or_default();
        let is_frozen = pin.freeze.is_some();

        let init_view = self.default_view;
        let init_expanded = pin.expanded_id.clone();
        let state: Entity<InboxState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                InboxState::new(init_view, init_expanded)
            });

        let (state_view, state_expanded, overrides, started, measured_w) = {
            let snap = state.read(cx);
            (
                snap.view,
                snap.expanded_id.clone(),
                snap.overrides.clone(),
                snap.started,
                self.width.unwrap_or_else(|| snap.root_width.get()),
            )
        };

        let resolved_tasks: Vec<AgentTask> = self
            .tasks
            .iter()
            .map(|t| {
                let mut task = t.clone();
                if let Some(ov) = overrides.get(&t.id) {
                    task.status = ov.status;
                    if let Some(ms) = ov.elapsed_ms {
                        task.elapsed_ms = Some(ms);
                    }
                    task.steps.extend(ov.extra_steps.iter().cloned());
                }
                task
            })
            .collect();

        let any_running = resolved_tasks
            .iter()
            .any(|t| t.status == AgentTaskStatus::Running);
        let anim_ms = pin
            .freeze
            .map(|d| d.as_secs_f32() * 1000.)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.);

        if any_running && !is_frozen {
            window.request_animation_frame();
        }
        let spin_angle = if any_running && !is_frozen {
            ((anim_ms % SPIN_PERIOD_MS) / SPIN_PERIOD_MS) * TAU
        } else {
            0.
        };

        let is_compact = measured_w < COMPACT_BP;
        let active_view = pin.view.or(self.view).unwrap_or(state_view);
        let is_board = !is_compact && active_view == AgentInboxView::Board;
        let expanded_id = pin.expanded_id.clone().or(state_expanded);

        let lane_count = self.lanes.len().max(1);
        let card_w = if is_board {
            (measured_w - px(8.) - px(4. * (lane_count - 1) as f32)) / lane_count as f32
        } else {
            measured_w - px(8.)
        };
        let card_compact = card_w <= CARD_COMPACT_BP;

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();
        let mut tnum_medium = tnum_font.clone();
        tnum_medium.weight = FontWeight::MEDIUM;

        // Top bar
        let action_btn = self.action_label.clone().map(|label| {
            let cb = self.on_action.clone();
            let base = div()
                .id(ElementId::from((self.id.clone(), "action")))
                .role(Role::Button)
                .aria_label(label.clone())
                .test_support()
                .flex_none()
                .h(px(30.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    if let Some(f) = &cb {
                        f(window, cx);
                    }
                });

            if is_compact {
                base.w(px(30.)).bg(look.track).child(icon_plus(look.ink))
            } else {
                base.pl(px(10.))
                    .pr(px(12.))
                    .gap(px(5.))
                    .bg(look.card)
                    .shadow(look.card_shadow.clone())
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .child(icon_plus(look.ink))
                    .child(label)
            }
        });

        let view_switch = (!is_compact && (self.view.is_none() || self.on_view_change.is_some()))
            .then(|| {
                let is_controlled_view = self.view.is_some();
                let render_tab = |target: AgentInboxView, label: &'static str| {
                    let selected = active_view == target;
                    let st = state.clone();
                    let on_vc = self.on_view_change.clone();
                    let icon_col = if selected { look.ink } else { look.muted };
                    div()
                        .id(ElementId::from((self.id.clone(), format!("view-{label}"))))
                        .role(Role::Button)
                        .aria_label(label)
                        .test_support()
                        .h(px(28.))
                        .px(px(12.))
                        .rounded(px(9.))
                        .when(selected, |d| {
                            d.bg(look.card).shadow(look.card_shadow.clone())
                        })
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .cursor(CursorStyle::PointingHand)
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if selected { look.ink } else { look.muted })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            if !is_controlled_view {
                                st.update(cx, |s, cx| {
                                    s.view = target;
                                    cx.notify();
                                });
                            }
                            if let Some(cb) = &on_vc {
                                cb(target, window, cx);
                            }
                        })
                        .child(match target {
                            AgentInboxView::Board => icon_board(icon_col),
                            AgentInboxView::List => icon_list(icon_col),
                        })
                        .child(label)
                };

                div()
                    .flex_none()
                    .p(px(3.))
                    .rounded(px(12.))
                    .bg(look.track)
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .child(render_tab(AgentInboxView::Board, "Board"))
                    .child(render_tab(AgentInboxView::List, "List"))
            });

        let top_bar = div()
            .w_full()
            .pt(px(8.))
            .pr(px(8.))
            .pb(px(10.))
            .pl(px(14.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.muted)
                            .child("Agents"),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .text_color(look.faint)
                            .child("/"),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.ink)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(self.title.clone()),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .when_some(action_btn, |d, b| d.child(b))
                    .when_some(view_switch, |d, sw| d.child(sw)),
            );

        // Lanes
        let mut lanes_container = if is_board {
            div().w_full().flex().items_start().gap(px(4.))
        } else {
            div().w_full().flex().flex_col().gap(px(8.))
        };

        for lane in &self.lanes {
            let lane_tasks: Vec<&AgentTask> = resolved_tasks
                .iter()
                .filter(|t| lane.matches(t.status))
                .collect();

            let spark_col = match lane {
                AgentInboxLane::Needs => look.amber,
                AgentInboxLane::Running => look.blue,
                AgentInboxLane::Done => look.green,
            };

            let lane_header = div()
                .w_full()
                .h(px(32.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(icon_spark(spark_col, px(14.)))
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.ink)
                        .whitespace_nowrap()
                        .child(lane.label()),
                )
                .child(
                    div()
                        .min_w(px(20.))
                        .h(px(20.))
                        .px(px(6.))
                        .rounded_full()
                        .bg(look.card)
                        .border_1()
                        .border_color(look.line)
                        .flex()
                        .items_center()
                        .justify_center()
                        .font(tnum_medium.clone())
                        .text_size(px(11.5))
                        .line_height(px(14.))
                        .text_color(look.text)
                        .child(format_lane_count(lane_tasks.len())),
                );

            let mut cards_stack = div().w_full().flex().flex_col().gap(px(4.));
            if lane_tasks.is_empty() {
                cards_stack = cards_stack.child(
                    div()
                        .w_full()
                        .pt(px(18.))
                        .pb(px(20.))
                        .rounded(px(16.))
                        .border_1()
                        .border_color(look.track)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .child("Nothing here"),
                );
            } else {
                for task in lane_tasks {
                    let is_open = expanded_id.as_ref() == Some(&task.id);
                    let dimmed = self.highlight.as_ref().is_some_and(|h| h != &task.id);
                    cards_stack = cards_stack.child(render_task_card(
                        &self.id,
                        task,
                        is_open,
                        dimmed,
                        card_compact,
                        spin_angle,
                        &look,
                        &tnum_font,
                        &tnum_medium,
                        state.clone(),
                        self.on_approve.clone(),
                        self.on_reject.clone(),
                        self.on_retry.clone(),
                        self.on_open.clone(),
                    ));
                }
            }

            let mut lane_col = div()
                .flex()
                .flex_col()
                .child(lane_header)
                .child(cards_stack);

            if is_board {
                lane_col = lane_col.flex_1().min_w_0();
            } else {
                lane_col = lane_col.w_full();
            }

            lanes_container = lanes_container.child(lane_col);
        }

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
            .when(!self.hide_bar, |el| el.child(top_bar))
            .child(lanes_container)
    }
}

#[allow(clippy::too_many_arguments)]
fn render_task_card(
    root_id: &ElementId,
    task: &AgentTask,
    is_open: bool,
    dimmed: bool,
    card_compact: bool,
    spin_angle: f32,
    look: &Look,
    tnum_font: &gpui_kit::Font,
    tnum_medium: &gpui_kit::Font,
    state: Entity<InboxState>,
    on_approve: Option<TaskHandler>,
    on_reject: Option<TaskHandler>,
    on_retry: Option<TaskHandler>,
    on_open: Option<TaskHandler>,
) -> AnyElement {
    let spark_color = match task.status {
        AgentTaskStatus::Running => look.blue,
        AgentTaskStatus::Waiting => look.amber,
        AgentTaskStatus::Done => look.green,
        AgentTaskStatus::Failed => look.red,
    };

    let (pill_bg, pill_fg, pill_icon) = match task.status {
        AgentTaskStatus::Running => (
            look.brand_bg,
            look.brand_fg,
            icon_spinner(look.brand_fg, px(12.), spin_angle),
        ),
        AgentTaskStatus::Waiting => (look.warn_bg, look.warn_fg, icon_warn_tri(look.warn_fg)),
        AgentTaskStatus::Done => (look.ok_bg, look.ok_fg, icon_filled_dot(look.ok_fg)),
        AgentTaskStatus::Failed => (
            look.danger_bg,
            look.danger_fg,
            icon_circle_bang(look.danger_fg),
        ),
    };

    let formatted_time = match task.status {
        AgentTaskStatus::Running | AgentTaskStatus::Waiting => {
            Some(format_clock(task.elapsed_ms.unwrap_or(0)))
        }
        AgentTaskStatus::Done => task.elapsed_ms.map(format_clock),
        AgentTaskStatus::Failed => None,
    };

    let pill_text = if card_compact && task.status != AgentTaskStatus::Failed {
        if let Some(t) = &formatted_time {
            t.clone()
        } else {
            "Done".to_owned()
        }
    } else {
        match (task.status, &formatted_time) {
            (AgentTaskStatus::Running, Some(t)) => format!("Running · {t}"),
            (AgentTaskStatus::Running, None) => "Running".to_owned(),
            (AgentTaskStatus::Waiting, Some(t)) => format!("Waiting for you · {t}"),
            (AgentTaskStatus::Waiting, None) => "Waiting for you".to_owned(),
            (AgentTaskStatus::Done, Some(t)) => format!("Done in {t}"),
            (AgentTaskStatus::Done, None) => "Done".to_owned(),
            (AgentTaskStatus::Failed, _) => "Failed".to_owned(),
        }
    };

    let status_pill = div()
        .flex_none()
        .h(px(24.))
        .pl(px(8.))
        .pr(px(10.))
        .rounded_full()
        .bg(pill_bg)
        .flex()
        .items_center()
        .gap(px(6.))
        .child(pill_icon)
        .child(
            div()
                .font(tnum_medium.clone())
                .text_size(px(12.5))
                .line_height(px(16.))
                .text_color(pill_fg)
                .whitespace_nowrap()
                .child(pill_text),
        );

    let has_meta = task.sources.is_some() || task.tools.is_some();
    let meta_counts = has_meta.then(|| {
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
            .font(tnum_font.clone())
            .text_size(px(12.5))
            .line_height(px(16.))
            .text_color(look.muted)
            .when_some(task.sources, |d, n| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(icon_search(look.muted))
                        .child(format_compact(n)),
                )
            })
            .when(task.sources.is_some() && task.tools.is_some(), |d| {
                d.child(div().w(px(1.)).h(px(12.)).bg(look.line))
            })
            .when_some(task.tools, |d, n| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(icon_wrench(look.muted))
                        .child(format_compact(n)),
                )
            })
    });

    let st_toggle = state.clone();
    let tid_toggle = task.id.clone();

    let main_btn = div()
        .id(ElementId::from((
            root_id.clone(),
            format!("card-{}", task.id),
        )))
        .role(Role::Button)
        .aria_label(task.title.clone())
        .test_support()
        .w_full()
        .pt(px(14.))
        .px(px(14.))
        .pb(px(12.))
        .flex()
        .flex_col()
        .gap(px(6.))
        .cursor(CursorStyle::PointingHand)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            st_toggle.update(cx, |s, cx| {
                if s.expanded_id.as_ref() == Some(&tid_toggle) {
                    s.expanded_id = None;
                } else {
                    s.expanded_id = Some(tid_toggle.clone());
                }
                cx.notify();
            });
        })
        .child(
            div()
                .w_full()
                .flex()
                .items_start()
                .gap(px(10.))
                .child(
                    div()
                        .flex_none()
                        .w(px(16.))
                        .h(px(20.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon_spark(spark_color, px(16.))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.ink)
                        .when(!is_open, |d| {
                            d.overflow_hidden().whitespace_nowrap().text_ellipsis()
                        })
                        .child(task.title.clone()),
                ),
        )
        .when_some(task.description.clone(), |d, desc| {
            d.child(
                div()
                    .w_full()
                    .when(!card_compact, |el| el.pl(px(26.)))
                    .text_size(px(13.))
                    .line_height(px(19.))
                    .text_color(look.text)
                    .when(!is_open, |el| el.max_h(px(38.)).overflow_hidden())
                    .child(desc),
            )
        })
        .child(
            div()
                .w_full()
                .mt(px(6.))
                .when(!card_compact, |el| el.pl(px(26.)))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(status_pill)
                .when_some(meta_counts, |el, m| el.child(m)),
        );

    let fold_el = is_open.then(|| {
        let shown_steps = &task.steps[task.steps.len().saturating_sub(4)..];
        let steps_el = (!shown_steps.is_empty()).then(|| {
            let mut col = div().w_full().mt(px(8.)).flex().flex_col().gap(px(6.));
            for (idx, step) in shown_steps.iter().enumerate() {
                let is_last = idx + 1 == shown_steps.len();
                let dot_col = if is_last { look.ink } else { look.faint };
                col = col.child(
                    div()
                        .relative()
                        .w_full()
                        .pl(px(14.))
                        .flex()
                        .items_baseline()
                        .justify_between()
                        .gap(px(8.))
                        .when(!is_last, |d| {
                            d.child(
                                div()
                                    .absolute()
                                    .left(px(2.5))
                                    .top(px(11.))
                                    .bottom(px(-11.))
                                    .w(px(1.))
                                    .bg(look.line),
                            )
                        })
                        .child(
                            div()
                                .absolute()
                                .left(px(0.))
                                .top(px(6.))
                                .size(px(6.))
                                .child(
                                    canvas(
                                        |_, _, _| {},
                                        move |b: Bounds<Pixels>, (), window, _| {
                                            paint_circle(
                                                b.center(),
                                                b.size.width * 0.5,
                                                dot_col,
                                                window,
                                            );
                                        },
                                    )
                                    .size_full(),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .text_color(look.text)
                                .child(step.label.clone()),
                        )
                        .when_some(step.time.clone(), |d, tm| {
                            d.child(
                                div()
                                    .flex_none()
                                    .text_size(px(12.))
                                    .line_height(px(18.))
                                    .text_color(look.muted)
                                    .whitespace_nowrap()
                                    .child(tm),
                            )
                        }),
                );
            }
            col
        });

        let mut actions_row = div()
            .w_full()
            .mt(px(12.))
            .flex()
            .items_center()
            .justify_end()
            .gap(px(6.));
        let mut has_actions = false;

        match task.status {
            AgentTaskStatus::Waiting => {
                has_actions = true;
                let st_rej = state.clone();
                let st_app = state.clone();
                let task_rej = task.clone();
                let task_app = task.clone();
                let track_bg = look.track;

                actions_row = actions_row
                    .child(
                        div()
                            .id(ElementId::from((
                                root_id.clone(),
                                format!("reject-{}", task.id),
                            )))
                            .role(Role::Button)
                            .aria_label("Reject")
                            .test_support()
                            .h(px(32.))
                            .px(px(14.))
                            .rounded(px(10.))
                            .bg(look.chip)
                            .hover(move |s| s.bg(track_bg))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::PointingHand)
                            .text_size(px(13.5))
                            .line_height(px(18.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                if let Some(cb) = &on_reject {
                                    cb(&task_rej, window, cx);
                                } else {
                                    st_rej.update(cx, |s, cx| {
                                        s.apply_uncontrolled(
                                            task_rej.id.clone(),
                                            AgentTaskStatus::Failed,
                                            "You rejected the request",
                                            None,
                                            cx,
                                        );
                                    });
                                }
                            })
                            .child("Reject"),
                    )
                    .child(
                        div()
                            .id(ElementId::from((
                                root_id.clone(),
                                format!("approve-{}", task.id),
                            )))
                            .role(Role::Button)
                            .aria_label("Approve")
                            .test_support()
                            .h(px(32.))
                            .px(px(14.))
                            .rounded(px(10.))
                            .bg(look.ink)
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::PointingHand)
                            .text_size(px(13.5))
                            .line_height(px(18.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.on_ink)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                if let Some(cb) = &on_approve {
                                    cb(&task_app, window, cx);
                                } else {
                                    st_app.update(cx, |s, cx| {
                                        s.apply_uncontrolled(
                                            task_app.id.clone(),
                                            AgentTaskStatus::Running,
                                            "You approved – continuing",
                                            Some(0),
                                            cx,
                                        );
                                    });
                                }
                            })
                            .child("Approve"),
                    );
            }
            AgentTaskStatus::Failed => {
                has_actions = true;
                let st_ret = state.clone();
                let task_ret = task.clone();
                actions_row = actions_row.child(
                    div()
                        .id(ElementId::from((
                            root_id.clone(),
                            format!("retry-{}", task.id),
                        )))
                        .role(Role::Button)
                        .aria_label("Retry")
                        .test_support()
                        .h(px(32.))
                        .px(px(14.))
                        .rounded(px(10.))
                        .bg(look.ink)
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor(CursorStyle::PointingHand)
                        .text_size(px(13.5))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.on_ink)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            if let Some(cb) = &on_retry {
                                cb(&task_ret, window, cx);
                            } else {
                                st_ret.update(cx, |s, cx| {
                                    s.apply_uncontrolled(
                                        task_ret.id.clone(),
                                        AgentTaskStatus::Running,
                                        "Retrying",
                                        Some(0),
                                        cx,
                                    );
                                });
                            }
                        })
                        .child("Retry"),
                );
            }
            AgentTaskStatus::Running | AgentTaskStatus::Done => {
                if let Some(cb) = on_open {
                    has_actions = true;
                    let task_open = task.clone();
                    let track_bg = look.track;
                    actions_row = actions_row.child(
                        div()
                            .id(ElementId::from((
                                root_id.clone(),
                                format!("open-{}", task.id),
                            )))
                            .role(Role::Button)
                            .aria_label("Open")
                            .test_support()
                            .h(px(32.))
                            .px(px(14.))
                            .rounded(px(10.))
                            .bg(look.chip)
                            .hover(move |s| s.bg(track_bg))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::PointingHand)
                            .text_size(px(13.5))
                            .line_height(px(18.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                cb(&task_open, window, cx);
                            })
                            .child("Open"),
                    );
                }
            }
        }

        div()
            .mx(px(14.))
            .pt(px(12.))
            .pb(px(14.))
            .border_t_1()
            .border_color(look.line)
            .flex()
            .flex_col()
            .when(!task.agent.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.muted)
                        .child(task.agent.clone()),
                )
            })
            .when_some(steps_el, |d, s| d.child(s))
            .when(has_actions, |d| d.child(actions_row))
    });

    div()
        .w_full()
        .rounded(px(16.))
        .bg(look.card)
        .shadow(look.card_shadow.clone())
        .overflow_hidden()
        .flex()
        .flex_col()
        .when(dimmed, |d| d.opacity(0.4))
        .child(main_btn)
        .when_some(fold_el, |d, f| d.child(f))
        .into_any_element()
}

fn p_grid(b: Bounds<Pixels>, grid: f32, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / grid),
        b.origin.y + b.size.height * (y / grid),
    )
}

fn icon_spark(color: Hsla, sz: Pixels) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_grid(b, 16., x, y);
            let mut pb = PathBuilder::fill();
            pb.move_to(p(8., 1.2));
            pb.cubic_bezier_to(p(14.8, 8.), p(8.6, 6.2), p(9.8, 7.4));
            pb.cubic_bezier_to(p(8., 14.8), p(9.8, 8.6), p(8.6, 9.8));
            pb.cubic_bezier_to(p(1.2, 8.), p(7.4, 9.8), p(6.2, 8.6));
            pb.cubic_bezier_to(p(8., 1.2), p(6.2, 7.4), p(7.4, 6.2));
            pb.close();
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(sz)
    .into_any_element()
}

fn icon_plus(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_grid(b, 14., x, y);
            let sw = b.size.width * (1.6 / 14.0);
            let mut v = PathBuilder::stroke(sw);
            v.move_to(p(7., 2.5));
            v.line_to(p(7., 11.5));
            if let Ok(path) = v.build() {
                window.paint_path(path, color);
            }
            let mut h = PathBuilder::stroke(sw);
            h.move_to(p(2.5, 7.));
            h.line_to(p(11.5, 7.));
            if let Ok(path) = h.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(13.))
    .into_any_element()
}

fn icon_board(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_grid(b, 14., x, y);
            let sw = b.size.width * (1.3 / 14.0);
            for (x, h) in [(2.0, 9.0), (5.8, 6.2), (9.6, 8.0)] {
                let mut pb = PathBuilder::stroke(sw);
                pb.move_to(p(x, 2.2));
                pb.line_to(p(x + 2.4, 2.2));
                pb.line_to(p(x + 2.4, 2.2 + h));
                pb.line_to(p(x, 2.2 + h));
                pb.close();
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn icon_list(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_grid(b, 14., x, y);
            let sw = b.size.width * (1.4 / 14.0);
            for y in [3.5, 7.0, 10.5] {
                let mut pb = PathBuilder::stroke(sw);
                pb.move_to(p(2.0, y));
                pb.line_to(p(12.0, y));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn icon_spinner(color: Hsla, sz: Pixels, angle: f32) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let r = b.size.width * 0.38;
            let c = b.center();
            let sw = b.size.width * 0.15;
            let pt = |theta: f32| {
                let (s, cs) = theta.sin_cos();
                point(c.x + r * cs, c.y + r * s)
            };
            let start = -FRAC_PI_2 + angle;
            let radii = point(r, r);
            let mut pb = PathBuilder::stroke(sw);
            pb.move_to(pt(start));
            pb.arc_to(radii, px(0.), false, true, pt(start + FRAC_PI_2));
            pb.arc_to(radii, px(0.), false, true, pt(start + 2. * FRAC_PI_2));
            pb.arc_to(radii, px(0.), false, true, pt(start + 3. * FRAC_PI_2));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(sz)
    .into_any_element()
}

fn icon_warn_tri(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_grid(b, 12., x, y);
            let mut pb = PathBuilder::fill();
            pb.move_to(p(6.0, 1.5));
            pb.line_to(p(10.8, 10.2));
            pb.line_to(p(1.2, 10.2));
            pb.close();
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_filled_dot(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            paint_circle(b.center(), b.size.width * 0.30, color, window);
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_circle_bang(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let r = b.size.width * 0.40;
            let c = b.center();
            let sw = b.size.width * 0.12;
            let radii = point(r, r);
            let mut ring = PathBuilder::stroke(sw);
            ring.move_to(point(c.x + r, c.y));
            ring.arc_to(radii, px(0.), false, true, point(c.x, c.y + r));
            ring.arc_to(radii, px(0.), false, true, point(c.x - r, c.y));
            ring.arc_to(radii, px(0.), false, true, point(c.x, c.y - r));
            ring.arc_to(radii, px(0.), false, true, point(c.x + r, c.y));
            ring.close();
            if let Ok(path) = ring.build() {
                window.paint_path(path, color);
            }
            let p = |x: f32, y: f32| p_grid(b, 12., x, y);
            let mut stem = PathBuilder::stroke(sw);
            stem.move_to(p(6.0, 3.6));
            stem.line_to(p(6.0, 6.7));
            if let Ok(path) = stem.build() {
                window.paint_path(path, color);
            }
            paint_circle(p(6.0, 8.5), b.size.width * 0.075, color, window);
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_search(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_grid(b, 12., x, y);
            let sw = b.size.width * (1.25 / 12.0);
            let r = b.size.width * (3.2 / 12.0);
            let radii = point(r, r);
            let mut lens = PathBuilder::stroke(sw);
            lens.move_to(p(8.4, 5.2));
            lens.arc_to(radii, px(0.), false, true, p(5.2, 8.4));
            lens.arc_to(radii, px(0.), false, true, p(2.0, 5.2));
            lens.arc_to(radii, px(0.), false, true, p(5.2, 2.0));
            lens.arc_to(radii, px(0.), false, true, p(8.4, 5.2));
            lens.close();
            if let Ok(path) = lens.build() {
                window.paint_path(path, color);
            }
            let mut handle = PathBuilder::stroke(sw);
            handle.move_to(p(7.6, 7.6));
            handle.line_to(p(10.2, 10.2));
            if let Ok(path) = handle.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_wrench(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_grid(b, 12., x, y);
            let sw = b.size.width * (1.25 / 12.0);
            let mut pb = PathBuilder::stroke(sw);
            pb.move_to(p(9.6, 2.6));
            pb.line_to(p(8.0, 4.2));
            pb.line_to(p(7.8, 4.0));
            pb.line_to(p(9.4, 2.4));
            pb.move_to(p(7.4, 4.6));
            pb.line_to(p(2.6, 9.4));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
            let r = b.size.width * (2.0 / 12.0);
            let mut head = PathBuilder::stroke(sw);
            head.move_to(p(9.8, 3.8));
            head.arc_to(point(r, r), px(0.), false, true, p(6.6, 4.8));
            if let Ok(path) = head.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}
