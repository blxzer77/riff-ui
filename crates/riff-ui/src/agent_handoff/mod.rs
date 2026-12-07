//! riff-uiux `AgentHandoff`: multi-agent relay visualization showing agent
//! cards in relay order, orthogonal rounded connectors with endpoint rings,
//! handoff columns between consecutive agents, expandable context item lists,
//! lost-item reasons with restore action, and interactive task peek popovers.

mod style;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, BorderStyle, Bounds, Context, Corners, CursorStyle, Edges, ElementId, Entity,
    FocusHandle, Focusable, FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent,
    MouseButton, ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, TextRun, Window, canvas,
    deferred, div, font, linear_color_stop, linear_gradient, point, px, quad, size, svg,
};

use crate::paint::{paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    AGENT_MAX_W, COL_HEIGHT_DESKTOP, COL_HEIGHT_NARROW, COL_MAX_W, CONNECTOR_CORNER_R,
    CONNECTOR_OFFSET_X, DESKTOP_ROW_GAP, ENDPOINT_INNER_R, ENDPOINT_OUTER_R, Look, NARROW_BP,
};

const SPIN_PERIOD_MS: f32 = 900.0;

pub type AssignHandler = Rc<dyn Fn(&HandoffTask, &HandoffAgent, &mut Window, &mut App) + 'static>;
pub type RestoreHandler = Rc<dyn Fn(&Handoff, &HandoffItem, &mut Window, &mut App) + 'static>;

/// Icon asset reference used for agent avatars, task logos, and tool icons.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum HandoffIcon {
    Svg(SharedString),
}

/// One agent participating in the [`AgentHandoff`] relay.
#[derive(Clone, Debug, PartialEq)]
pub struct HandoffAgent {
    pub id: SharedString,
    pub name: SharedString,
    pub model: Option<SharedString>,
    pub avatar: Option<HandoffIcon>,
    pub description: Option<SharedString>,
    pub cost: Option<f64>,
}

impl HandoffAgent {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            model: None,
            avatar: None,
            description: None,
            cost: None,
        }
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        let m = model.into();
        self.model = (!m.is_empty()).then_some(m);
        self
    }

    pub fn avatar_svg(mut self, path: impl Into<SharedString>) -> Self {
        self.avatar = Some(HandoffIcon::Svg(path.into()));
        self
    }

    pub fn description(mut self, desc: impl Into<SharedString>) -> Self {
        let d = desc.into();
        self.description = (!d.is_empty()).then_some(d);
        self
    }

    pub fn cost(mut self, usd: f64) -> Self {
        self.cost = Some(usd);
        self
    }

    fn initial(&self) -> String {
        self.name
            .trim()
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "A".to_owned())
    }
}

/// Lifecycle status of a [`HandoffTask`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HandoffTaskStatus {
    #[default]
    Todo,
    Working,
    Done,
    Warning,
}

/// Tool attached to a [`HandoffTask`], shown in the agent peek popover.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandoffTool {
    pub id: SharedString,
    pub name: SharedString,
    pub logo: Option<HandoffIcon>,
    pub detail: Option<SharedString>,
}

impl HandoffTool {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            logo: None,
            detail: None,
        }
    }

    pub fn logo_svg(mut self, path: impl Into<SharedString>) -> Self {
        self.logo = Some(HandoffIcon::Svg(path.into()));
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        let d = detail.into();
        self.detail = (!d.is_empty()).then_some(d);
        self
    }
}

/// One task flowing through the [`AgentHandoff`] relay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandoffTask {
    pub id: SharedString,
    pub title: SharedString,
    pub logo: Option<HandoffIcon>,
    pub description: Option<SharedString>,
    pub status: HandoffTaskStatus,
    pub agent: Option<SharedString>,
    pub note: Option<SharedString>,
    pub tools: Vec<HandoffTool>,
}

impl HandoffTask {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            logo: None,
            description: None,
            status: HandoffTaskStatus::Todo,
            agent: None,
            note: None,
            tools: Vec::new(),
        }
    }

    pub fn logo_svg(mut self, path: impl Into<SharedString>) -> Self {
        self.logo = Some(HandoffIcon::Svg(path.into()));
        self
    }

    pub fn description(mut self, desc: impl Into<SharedString>) -> Self {
        let d = desc.into();
        self.description = (!d.is_empty()).then_some(d);
        self
    }

    pub fn status(mut self, status: HandoffTaskStatus) -> Self {
        self.status = status;
        self
    }

    pub fn agent(mut self, agent_id: impl Into<SharedString>) -> Self {
        let a = agent_id.into();
        self.agent = (!a.is_empty()).then_some(a);
        self
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        let n = note.into();
        self.note = (!n.is_empty()).then_some(n);
        self
    }

    pub fn tools(mut self, tools: impl IntoIterator<Item = HandoffTool>) -> Self {
        self.tools = tools.into_iter().collect();
        self
    }

    pub fn tool(mut self, tool: HandoffTool) -> Self {
        self.tools.push(tool);
        self
    }
}

/// Kind of context item carried across a handoff.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HandoffItemKind {
    File,
    Source,
    Fact,
    Decision,
    #[default]
    Note,
}

/// One piece of context transferred (or lost) in a [`Handoff`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandoffItem {
    pub id: SharedString,
    pub label: SharedString,
    pub kind: Option<HandoffItemKind>,
    pub lost: bool,
    pub why: Option<SharedString>,
}

impl HandoffItem {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: None,
            lost: false,
            why: None,
        }
    }

    pub fn kind(mut self, kind: HandoffItemKind) -> Self {
        self.kind = Some(kind);
        self
    }

    pub fn lost(mut self, lost: bool) -> Self {
        self.lost = lost;
        self
    }

    pub fn why(mut self, why: impl Into<SharedString>) -> Self {
        let w = why.into();
        self.why = (!w.is_empty()).then_some(w);
        self
    }
}

/// One recorded transfer of a task and its context items between two agents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handoff {
    pub id: SharedString,
    pub from: SharedString,
    pub to: SharedString,
    pub task: SharedString,
    pub items: Vec<HandoffItem>,
}

impl Handoff {
    pub fn new(
        id: impl Into<SharedString>,
        from: impl Into<SharedString>,
        to: impl Into<SharedString>,
        task: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            from: from.into(),
            to: to.into(),
            task: task.into(),
            items: Vec::new(),
        }
    }

    pub fn items(mut self, items: impl IntoIterator<Item = HandoffItem>) -> Self {
        self.items = items.into_iter().collect();
        self
    }

    pub fn item(mut self, item: HandoffItem) -> Self {
        self.items.push(item);
        self
    }
}

/// Deterministic pin overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct AgentHandoffPin {
    pub freeze: Option<Duration>,
    pub open_handoff: Option<SharedString>,
    pub open_lost_item: Option<(SharedString, SharedString)>,
    pub peek_agent: Option<SharedString>,
}

/// Formats agent USD cost matching upstream (`<$0.001`, `$0.004`, `$1.24`).
pub fn format_cost(cost: f64) -> String {
    let c = if cost.is_finite() { cost.max(0.0) } else { 0.0 };
    if c > 0.0 && c < 0.001 {
        "<$0.001".to_owned()
    } else if c < 1.0 {
        format!("${c:.3}")
    } else {
        format!("${c:.2}")
    }
}

/// Collects handoffs between `from_id` and `to_id`, reversed so newest is first.
pub(crate) fn handoffs_between<'a>(
    handoffs: &'a [Handoff],
    from_id: &str,
    to_id: &str,
) -> Vec<&'a Handoff> {
    handoffs
        .iter()
        .filter(|h| h.from.as_ref() == from_id && h.to.as_ref() == to_id)
        .rev()
        .collect()
}

/// Orders handoff items with kept (non-lost) items first and lost items after.
pub(crate) fn partition_items(items: &[HandoffItem]) -> (Vec<&HandoffItem>, Vec<&HandoffItem>) {
    let kept = items.iter().filter(|i| !i.lost).collect();
    let lost = items.iter().filter(|i| i.lost).collect();
    (kept, lost)
}

struct HandoffState {
    open_handoff: Option<SharedString>,
    open_lost_item: Option<(SharedString, SharedString)>,
    peek_agent: Option<SharedString>,
    measured_width: Cell<Pixels>,
    started: Instant,
    focus_handle: FocusHandle,
}

impl HandoffState {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            open_handoff: None,
            open_lost_item: None,
            peek_agent: None,
            measured_width: Cell::new(px(920.)),
            started: Instant::now(),
            focus_handle: cx.focus_handle().tab_stop(true),
        }
    }
}

impl Focusable for HandoffState {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// Multi-agent relay visualization matching riff-uiux `AgentHandoff`.
#[derive(IntoElement)]
pub struct AgentHandoff {
    id: ElementId,
    agents: Vec<HandoffAgent>,
    handoffs: Vec<Handoff>,
    tasks: Vec<HandoffTask>,
    width: Option<Pixels>,
    on_assign: Option<AssignHandler>,
    on_restore: Option<RestoreHandler>,
    pin: Option<AgentHandoffPin>,
}

impl AgentHandoff {
    pub fn new(
        id: impl Into<ElementId>,
        agents: impl IntoIterator<Item = HandoffAgent>,
        handoffs: impl IntoIterator<Item = Handoff>,
    ) -> Self {
        Self {
            id: id.into(),
            agents: agents.into_iter().collect(),
            handoffs: handoffs.into_iter().collect(),
            tasks: Vec::new(),
            width: None,
            on_assign: None,
            on_restore: None,
            pin: None,
        }
    }

    pub fn tasks(mut self, tasks: impl IntoIterator<Item = HandoffTask>) -> Self {
        self.tasks = tasks.into_iter().collect();
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_assign(
        mut self,
        handler: impl Fn(&HandoffTask, &HandoffAgent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_assign = Some(Rc::new(handler));
        self
    }

    pub fn on_restore(
        mut self,
        handler: impl Fn(&Handoff, &HandoffItem, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_restore = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: AgentHandoffPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for AgentHandoff {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone().unwrap_or_default();
        let is_frozen = pin.freeze.is_some();

        let state_entity: Entity<HandoffState> = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            |_window, cx| HandoffState::new(cx),
        );

        let (open_handoff, open_lost_item, peek_agent, measured_w, started, focus_handle) = {
            let snap = state_entity.read(cx);
            (
                pin.open_handoff
                    .clone()
                    .or_else(|| snap.open_handoff.clone()),
                pin.open_lost_item
                    .clone()
                    .or_else(|| snap.open_lost_item.clone()),
                pin.peek_agent.clone().or_else(|| snap.peek_agent.clone()),
                self.width.unwrap_or_else(|| snap.measured_width.get()),
                snap.started,
                snap.focus_handle.clone(),
            )
        };

        let narrow = measured_w <= NARROW_BP;
        let compact_pill = !narrow && self.agents.len() >= 3 && measured_w < px(760.);

        let any_working = self
            .tasks
            .iter()
            .any(|t| t.status == HandoffTaskStatus::Working);
        if any_working && !is_frozen {
            window.request_animation_frame();
        }
        let anim_ms = pin
            .freeze
            .map(|d| d.as_secs_f32() * 1000.0)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.0);
        let spin_angle = if any_working && !is_frozen {
            ((anim_ms % SPIN_PERIOD_MS) / SPIN_PERIOD_MS) * TAU
        } else {
            0.0
        };

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();
        let mut tnum_medium = tnum_font.clone();
        tnum_medium.weight = FontWeight::MEDIUM;

        let agent_count = self.agents.len();
        let col_count = agent_count.saturating_sub(1);

        let agent_bounds: Rc<RefCell<Vec<Option<Bounds<Pixels>>>>> =
            Rc::new(RefCell::new(vec![None; agent_count]));
        let col_bounds: Rc<RefCell<Vec<Option<Bounds<Pixels>>>>> =
            Rc::new(RefCell::new(vec![None; col_count]));
        let col_has_handoffs: Vec<bool> = (0..col_count)
            .map(|i| {
                !handoffs_between(&self.handoffs, &self.agents[i].id, &self.agents[i + 1].id)
                    .is_empty()
            })
            .collect();

        let render_agent_card = |idx: usize, agent: &HandoffAgent| -> AnyElement {
            let working_task = self.tasks.iter().find(|t| {
                t.status == HandoffTaskStatus::Working
                    && t.agent.as_deref() == Some(agent.id.as_ref())
            });
            let todo_tasks: Vec<&HandoffTask> = self
                .tasks
                .iter()
                .filter(|t| t.status == HandoffTaskStatus::Todo)
                .collect();
            let up_next_task = if working_task.is_none() && idx == 0 {
                todo_tasks.first().copied()
            } else {
                None
            };
            let peek_task = working_task.or(up_next_task);
            let is_peeking = peek_agent.as_ref() == Some(&agent.id) && peek_task.is_some();

            let face = div()
                .flex_none()
                .size(px(26.))
                .rounded(px(8.))
                .bg(look.well)
                .border_1()
                .border_color(look.line)
                .flex()
                .items_center()
                .justify_center()
                .child(render_agent_face(agent, px(14.), look.strong));

            let name_col = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(13.5))
                        .line_height(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.strong)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(agent.name.clone()),
                )
                .when_some(agent.model.clone(), |d, m| {
                    d.child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(15.))
                            .text_color(look.muted)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(m),
                    )
                });

            let cost_el = agent.cost.map(|c| {
                div()
                    .flex_none()
                    .font(tnum_medium.clone())
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(look.muted)
                    .whitespace_nowrap()
                    .child(format_cost(c))
            });

            let status_pill = if working_task.is_some() {
                div()
                    .flex_none()
                    .h(px(22.))
                    .px(if compact_pill { px(6.) } else { px(8.) })
                    .rounded_full()
                    .bg(look.accent_bg)
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(icon_spinner(px(10.), look.blue, spin_angle))
                    .when(!compact_pill, |d| {
                        d.child(
                            div()
                                .text_size(px(11.5))
                                .line_height(px(15.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.blue)
                                .whitespace_nowrap()
                                .child("Working"),
                        )
                    })
            } else {
                div()
                    .flex_none()
                    .h(px(22.))
                    .px(if compact_pill { px(6.) } else { px(8.) })
                    .rounded_full()
                    .bg(look.well)
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(dot_el(px(5.), look.muted))
                    .when(!compact_pill, |d| {
                        d.child(
                            div()
                                .text_size(px(11.5))
                                .line_height(px(15.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.muted)
                                .whitespace_nowrap()
                                .child("Idle"),
                        )
                    })
            };

            let top_row = div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(face)
                .child(name_col)
                .when_some(cost_el, |d, el| d.child(el))
                .child(status_pill);

            let desc_el = agent.description.as_ref().map(|desc| {
                div()
                    .w_full()
                    .h(px(40.))
                    .overflow_hidden()
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(look.text)
                    .child(desc.clone())
            });

            let now_bar = if let Some(task) = working_task {
                div()
                    .w_full()
                    .h(px(34.))
                    .px(px(10.))
                    .rounded(px(10.))
                    .bg(look.lane)
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .child(render_task_logo(task.logo.as_ref(), px(16.), look.strong))
                    .child(
                        div()
                            .min_w_0()
                            .text_size(px(12.5))
                            .line_height(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.strong)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(task.title.clone()),
                    )
                    .when_some(task.note.clone(), |d, note| {
                        d.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .text_color(look.muted)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(note),
                        )
                    })
            } else if let Some(task) = up_next_task {
                let more = todo_tasks.len().saturating_sub(1);
                div()
                    .w_full()
                    .h(px(34.))
                    .px(px(10.))
                    .rounded(px(10.))
                    .bg(look.lane)
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.5))
                            .line_height(px(15.))
                            .text_color(look.faint)
                            .whitespace_nowrap()
                            .child("Up next"),
                    )
                    .child(render_task_logo(task.logo.as_ref(), px(16.), look.strong))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.5))
                            .line_height(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.strong)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(task.title.clone()),
                    )
                    .when(more > 0, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .font(tnum_medium.clone())
                                .text_size(px(11.5))
                                .text_color(look.muted)
                                .whitespace_nowrap()
                                .child(format!("+{more}")),
                        )
                    })
            } else {
                div()
                    .w_full()
                    .h(px(34.))
                    .px(px(10.))
                    .rounded(px(10.))
                    .bg(look.lane)
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(12.5))
                            .line_height(px(16.))
                            .text_color(look.faint)
                            .child("Ready for a task"),
                    )
            };

            let ab_ref = agent_bounds.clone();
            let measure = canvas(
                move |b, _, _| {
                    if let Some(slot) = ab_ref.borrow_mut().get_mut(idx) {
                        *slot = Some(b);
                    }
                },
                |_, (), _, _| {},
            )
            .size_full();

            let st_peek = state_entity.clone();
            let fh_peek = focus_handle.clone();
            let aid_click = agent.id.clone();
            let can_peek = peek_task.is_some();

            let mut card_btn = div()
                .id(ElementId::from((
                    self.id.clone(),
                    format!("agent-{}", agent.id),
                )))
                .role(Role::Button)
                .aria_label(format!("Inspect {}", agent.name))
                .test_support()
                .w_full()
                .p(px(12.))
                .rounded(px(16.))
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .flex()
                .flex_col()
                .gap(px(10.))
                .when(can_peek, |d| d.cursor(CursorStyle::PointingHand))
                .child(top_row)
                .when_some(desc_el, |d, desc| d.child(desc))
                .child(now_bar);

            if can_peek {
                card_btn = card_btn
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        fh_peek.focus(window, cx);
                        st_peek.update(cx, |s, cx| {
                            if s.peek_agent.as_ref() == Some(&aid_click) {
                                s.peek_agent = None;
                            } else {
                                s.peek_agent = Some(aid_click.clone());
                            }
                            cx.notify();
                        });
                    });
            }

            let peek_overlay = is_peeking.then_some(peek_task).flatten().map(|task| {
                render_peek_popover(&self, agent, task, &state_entity, &focus_handle, &look)
            });

            div()
                .relative()
                .w_full()
                .when(!narrow, |d| d.max_w(AGENT_MAX_W))
                .child(card_btn)
                .child(div().absolute().inset_0().child(measure))
                .when_some(peek_overlay, |d, pop| d.child(pop))
                .into_any_element()
        };

        let render_handoff_col = |col_idx: usize,
                                  from_agent: &HandoffAgent,
                                  to_agent: &HandoffAgent,
                                  window: &mut Window|
         -> AnyElement {
            let items_in_col = handoffs_between(&self.handoffs, &from_agent.id, &to_agent.id);

            let head = div()
                .w_full()
                .h(px(30.))
                .pl(px(8.))
                .pr(px(6.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.))
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .child(
                            div()
                                .flex_none()
                                .size(px(16.))
                                .rounded(px(5.))
                                .bg(look.card)
                                .border_1()
                                .border_color(look.line)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(render_agent_face(from_agent, px(10.), look.strong)),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.text)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(from_agent.name.clone()),
                        )
                        .child(icon_arrow_right(look.muted))
                        .child(
                            div()
                                .flex_none()
                                .size(px(16.))
                                .rounded(px(5.))
                                .bg(look.card)
                                .border_1()
                                .border_color(look.line)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(render_agent_face(to_agent, px(10.), look.strong)),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.text)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(to_agent.name.clone()),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .min_w(px(20.))
                        .h(px(18.))
                        .px(px(5.))
                        .rounded(px(7.))
                        .bg(look.lane_badge_bg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .font(tnum_medium.clone())
                        .text_size(px(11.5))
                        .text_color(look.text)
                        .child(items_in_col.len().to_string()),
                );

            let col_has_open = open_handoff
                .as_ref()
                .is_some_and(|oid| items_in_col.iter().any(|h| &h.id == oid));

            let body: AnyElement = if items_in_col.is_empty() {
                div()
                    .flex_1()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.5))
                    .text_color(look.muted)
                    .child("Nothing handed over yet")
                    .into_any_element()
            } else {
                let mut cards = Vec::with_capacity(items_in_col.len());
                for handoff in &items_in_col {
                    cards.push(render_handoff_card(
                        &self,
                        handoff,
                        to_agent,
                        open_handoff.as_ref() == Some(&handoff.id),
                        open_lost_item.as_ref(),
                        spin_angle,
                        &state_entity,
                        &focus_handle,
                        &look,
                        &theme,
                        window,
                    ));
                }

                let fade_solid = look.lane;
                let fade_clear = Hsla {
                    a: 0.0,
                    ..fade_solid
                };

                if col_has_open {
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .children(cards)
                        .into_any_element()
                } else {
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(
                            div()
                                .id(ElementId::from((
                                    self.id.clone(),
                                    format!("col-cards-{col_idx}"),
                                )))
                                .size_full()
                                .overflow_y_scroll()
                                .pb(px(24.))
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .children(cards),
                        )
                        .child(
                            div()
                                .absolute()
                                .bottom_0()
                                .left_0()
                                .right_0()
                                .h(px(64.))
                                .child(
                                    canvas(
                                        |_, _, _| {},
                                        move |b: Bounds<Pixels>, (), window, _| {
                                            window.paint_quad(quad(
                                                b,
                                                Corners::default(),
                                                linear_gradient(
                                                    180.,
                                                    linear_color_stop(fade_clear, 0.),
                                                    linear_color_stop(fade_solid, 1.),
                                                ),
                                                Edges::all(px(0.)),
                                                Hsla::transparent_black(),
                                                BorderStyle::Solid,
                                            ));
                                        },
                                    )
                                    .size_full(),
                                ),
                        )
                        .into_any_element()
                }
            };

            let cb_ref = col_bounds.clone();
            let measure = canvas(
                move |b, _, _| {
                    if let Some(slot) = cb_ref.borrow_mut().get_mut(col_idx) {
                        *slot = Some(b);
                    }
                },
                |_, (), _, _| {},
            )
            .size_full();

            let col_h = if narrow {
                COL_HEIGHT_NARROW
            } else {
                COL_HEIGHT_DESKTOP
            };

            div()
                .relative()
                .w_full()
                .when(!narrow, |d| d.max_w(COL_MAX_W))
                .when(col_has_open, |d| d.min_h(col_h))
                .when(!col_has_open, |d| d.h(col_h).overflow_hidden())
                .p(px(4.))
                .rounded(px(16.))
                .bg(look.lane)
                .flex()
                .flex_col()
                .child(head)
                .child(body)
                .child(div().absolute().inset_0().child(measure))
                .into_any_element()
        };

        let content: AnyElement = if narrow {
            let mut stack = div().w_full().flex().flex_col().gap(px(12.));
            for (i, agent) in self.agents.iter().enumerate() {
                stack = stack.child(render_agent_card(i, agent));
                if i + 1 < agent_count {
                    stack = stack.child(div().w_full().px(px(16.)).child(render_handoff_col(
                        i,
                        agent,
                        &self.agents[i + 1],
                        window,
                    )));
                }
            }
            stack.into_any_element()
        } else {
            // Desktop: row 1 has N agents in 2-slot spans; row 2 has N-1 handoff cols offset by 1 slot.
            let mut row1 = div().w_full().flex().items_start();
            for (i, agent) in self.agents.iter().enumerate() {
                row1 = row1.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .px(px(8.))
                        .flex()
                        .justify_center()
                        .child(render_agent_card(i, agent)),
                );
            }

            let row2 = (col_count > 0).then(|| {
                let mut left_spacer = div().flex_basis(px(0.)).min_w_0();
                left_spacer.style().flex_grow = Some(0.5);
                let mut right_spacer = div().flex_basis(px(0.)).min_w_0();
                right_spacer.style().flex_grow = Some(0.5);

                let mut r2 = div()
                    .w_full()
                    .mt(DESKTOP_ROW_GAP)
                    .flex()
                    .items_start()
                    .child(left_spacer);

                for i in 0..col_count {
                    let mut slot = div()
                        .flex_basis(px(0.))
                        .min_w_0()
                        .px(px(8.))
                        .flex()
                        .justify_center()
                        .child(render_handoff_col(
                            i,
                            &self.agents[i],
                            &self.agents[i + 1],
                            window,
                        ));
                    slot.style().flex_grow = Some(1.0);
                    r2 = r2.child(slot);
                }

                r2.child(right_spacer)
            });

            // Orthogonal connector overlay painted ON TOP after cards/columns prepaint.
            let ab_paint = agent_bounds.clone();
            let cb_paint = col_bounds.clone();
            let line_col = look.link;
            let line_muted = look.link_muted;
            let card_bg = look.card;
            let connector_overlay = (col_count > 0).then(|| {
                div().absolute().inset_0().child(
                    canvas(
                        |_, _, _| {},
                        move |_b: Bounds<Pixels>, (), window, _| {
                            let ab = ab_paint.borrow();
                            let cb = cb_paint.borrow();
                            for (i, &active) in col_has_handoffs.iter().enumerate() {
                                let (Some(a_left), Some(a_right), Some(col)) = (
                                    ab.get(i).copied().flatten(),
                                    ab.get(i + 1).copied().flatten(),
                                    cb.get(i).copied().flatten(),
                                ) else {
                                    continue;
                                };
                                let color = if active { line_col } else { line_muted };
                                let l = a_left.center().x;
                                let u = a_left.bottom();
                                let d = a_right.center().x;
                                let f = a_right.bottom();
                                let cx_col = col.center().x;
                                let p = col.top();
                                let h = cx_col - px(CONNECTOR_OFFSET_X);
                                let g = cx_col + px(CONNECTOR_OFFSET_X);
                                let m = u + (p - u) * 0.5;

                                paint_orthogonal_path(
                                    point(l, u),
                                    point(h, p),
                                    m,
                                    px(CONNECTOR_CORNER_R),
                                    color,
                                    window,
                                );
                                paint_orthogonal_path(
                                    point(g, p),
                                    point(d, f),
                                    m,
                                    px(CONNECTOR_CORNER_R),
                                    color,
                                    window,
                                );

                                // Hollow endpoint rings on top of card borders
                                for ep in [point(l, u), point(d, f), point(h, p), point(g, p)] {
                                    paint_circle(ep, px(ENDPOINT_OUTER_R), color, window);
                                    paint_circle(ep, px(ENDPOINT_INNER_R), card_bg, window);
                                }
                            }
                        },
                    )
                    .size_full(),
                )
            });

            div()
                .relative()
                .w_full()
                .flex()
                .flex_col()
                .child(row1)
                .when_some(row2, |d, r| d.child(r))
                .when_some(connector_overlay, |d, ov| d.child(ov))
                .into_any_element()
        };

        let st_measure = state_entity.clone();
        let root_measure = canvas(
            move |b, _, cx| {
                if b.size.width > px(0.) {
                    st_measure.update(cx, |s, _| s.measured_width.set(b.size.width));
                }
            },
            |_, (), _, _| {},
        )
        .size_full();

        let st_key = state_entity;
        let mut root = div()
            .id(self.id)
            .role(Role::Region)
            .aria_label("Agent handoff relay")
            .test_support()
            .track_focus(&focus_handle)
            .relative()
            .w_full()
            .font_family(theme.font_family)
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(look.ink)
            .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.key == "escape" {
                    st_key.update(cx, |s, cx| {
                        if s.peek_agent.is_some()
                            || s.open_lost_item.is_some()
                            || s.open_handoff.is_some()
                        {
                            s.peek_agent = None;
                            s.open_lost_item = None;
                            s.open_handoff = None;
                            cx.notify();
                            cx.stop_propagation();
                        }
                    });
                }
            });

        if let Some(w) = self.width {
            root = root.w(w);
        }

        root.child(div().absolute().inset_0().child(root_measure))
            .child(content)
            .into_any_element()
    }
}

fn render_peek_popover(
    this: &AgentHandoff,
    agent: &HandoffAgent,
    task: &HandoffTask,
    state_entity: &Entity<HandoffState>,
    focus_handle: &FocusHandle,
    look: &Look,
) -> AnyElement {
    let st_close = state_entity.clone();
    let fh_close = focus_handle.clone();
    let close_hover = look.well;

    let assign_btn = (task.status == HandoffTaskStatus::Todo)
        .then_some(this.on_assign.clone())
        .flatten()
        .map(|cb| {
            let task_c = task.clone();
            let agent_c = agent.clone();
            let st_a = state_entity.clone();
            let fh_a = focus_handle.clone();
            div()
                .id(ElementId::from((
                    this.id.clone(),
                    format!("assign-{}-{}", agent.id, task.id),
                )))
                .role(Role::Button)
                .aria_label("Assign")
                .test_support()
                .self_start()
                .h(px(28.))
                .px(px(10.))
                .rounded(px(8.))
                .bg(look.strong)
                .flex()
                .items_center()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.tip_fg)
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    fh_a.focus(window, cx);
                    cb(&task_c, &agent_c, window, cx);
                    st_a.update(cx, |s, cx| {
                        s.peek_agent = None;
                        cx.notify();
                    });
                })
                .child("Assign")
        });

    let tools_el = (!task.tools.is_empty()).then(|| {
        let mut list = div()
            .w_full()
            .pt(px(8.))
            .border_t_1()
            .border_color(look.line)
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(
                div()
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.muted)
                    .child("Tools"),
            );

        for tool in &task.tools {
            list = list.child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .child(
                        div()
                            .flex_none()
                            .size(px(18.))
                            .rounded(px(5.))
                            .bg(look.well)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(render_task_logo(tool.logo.as_ref(), px(11.), look.strong)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.strong)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(tool.name.clone()),
                    )
                    .when_some(tool.detail.clone(), |d, det| {
                        d.child(
                            div()
                                .flex_none()
                                .text_size(px(11.5))
                                .text_color(look.muted)
                                .whitespace_nowrap()
                                .child(det),
                        )
                    }),
            );
        }
        list
    });

    deferred(
        div()
            .absolute()
            .top_full()
            .left_0()
            .right_0()
            .mt(px(6.))
            .occlude()
            .p(px(12.))
            .rounded(px(14.))
            .bg(look.card)
            .shadow(look.peek_shadow.clone())
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .child(render_task_logo(task.logo.as_ref(), px(16.), look.strong))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(13.5))
                            .line_height(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.strong)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(task.title.clone()),
                    )
                    .child(
                        div()
                            .id(ElementId::from((
                                this.id.clone(),
                                format!("peek-close-{}", agent.id),
                            )))
                            .role(Role::Button)
                            .aria_label("Close task peek")
                            .test_support()
                            .flex_none()
                            .size(px(22.))
                            .rounded(px(6.))
                            .hover(move |s| s.bg(close_hover))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                fh_close.focus(window, cx);
                                st_close.update(cx, |s, cx| {
                                    s.peek_agent = None;
                                    cx.notify();
                                });
                            })
                            .child(icon_x(look.muted)),
                    ),
            )
            .when_some(task.note.clone(), |d, note| {
                d.child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if task.status == HandoffTaskStatus::Working {
                            look.blue
                        } else {
                            look.muted
                        })
                        .child(note),
                )
            })
            .when_some(task.description.clone(), |d, desc| {
                d.child(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .text_color(look.text)
                        .child(desc),
                )
            })
            .when_some(tools_el, |d, t| d.child(t))
            .when_some(assign_btn, |d, b| d.child(b)),
    )
    .with_priority(10)
    .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_handoff_card(
    this: &AgentHandoff,
    handoff: &Handoff,
    to_agent: &HandoffAgent,
    is_open: bool,
    open_lost_item: Option<&(SharedString, SharedString)>,
    spin_angle: f32,
    state_entity: &Entity<HandoffState>,
    focus_handle: &FocusHandle,
    look: &Look,
    theme: &RiffTheme,
    window: &mut Window,
) -> AnyElement {
    let task = this.tasks.iter().find(|t| t.id == handoff.task);
    let task_title = task
        .map(|t| t.title.clone())
        .unwrap_or_else(|| handoff.task.clone());

    let (kept_items, lost_items) = partition_items(&handoff.items);
    let desc_text = if !kept_items.is_empty() {
        kept_items
            .iter()
            .map(|i| i.label.as_ref())
            .collect::<Vec<_>>()
            .join(", ")
    } else if !handoff.items.is_empty() {
        "All lost".to_owned()
    } else {
        "No items".to_owned()
    };

    let task_status = task.map(|t| t.status).unwrap_or(HandoffTaskStatus::Done);
    let status_icon: AnyElement = match task_status {
        HandoffTaskStatus::Todo => icon_half_circle(look.muted),
        HandoffTaskStatus::Working => icon_spinner(px(11.), look.blue, spin_angle),
        HandoffTaskStatus::Done => dot_el(px(7.), look.green),
        HandoffTaskStatus::Warning => icon_warn_triangle(look.board_amber),
    };

    let status_text: String = match task {
        Some(t) => match t.status {
            HandoffTaskStatus::Working => {
                if t.agent.as_deref() == Some(to_agent.id.as_ref()) {
                    format!("With {}", to_agent.name)
                } else {
                    t.note.as_deref().unwrap_or("Handing on").to_owned()
                }
            }
            HandoffTaskStatus::Todo => "Ready".to_owned(),
            HandoffTaskStatus::Done => t.note.as_deref().unwrap_or("Done").to_owned(),
            HandoffTaskStatus::Warning => t.note.as_deref().unwrap_or("Needs attention").to_owned(),
        },
        None => "Handing on".to_owned(),
    };
    let status_color = if task_status == HandoffTaskStatus::Warning {
        look.amber
    } else {
        look.muted
    };

    let st_toggle = state_entity.clone();
    let fh_toggle = focus_handle.clone();
    let hid_click = handoff.id.clone();

    let header_btn = div()
        .id(ElementId::from((
            this.id.clone(),
            format!("handoff-{}", handoff.id),
        )))
        .role(Role::Button)
        .aria_label(format!("Inspect handoff {task_title}"))
        .test_support()
        .w_full()
        .p(px(10.))
        .flex()
        .flex_col()
        .gap(px(2.))
        .cursor(CursorStyle::PointingHand)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            fh_toggle.focus(window, cx);
            st_toggle.update(cx, |s, cx| {
                if s.open_handoff.as_ref() == Some(&hid_click) {
                    s.open_handoff = None;
                    s.open_lost_item = None;
                } else {
                    s.open_handoff = Some(hid_click.clone());
                    s.open_lost_item = None;
                }
                cx.notify();
            });
        })
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_none()
                        .w(px(14.))
                        .h(px(18.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(render_task_logo(
                            task.and_then(|t| t.logo.as_ref()),
                            px(14.),
                            look.strong,
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(14.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.strong)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(task_title),
                ),
        )
        .child(
            div()
                .w_full()
                .pl(px(22.))
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(look.text)
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(desc_text),
        )
        .child(
            div()
                .w_full()
                .pl(px(22.))
                .mt(px(3.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(status_icon)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(status_color)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(status_text),
                ),
        );

    let expanded_items = is_open.then(|| {
        let mut items_box = div()
            .mx(px(10.))
            .mb(px(10.))
            .pt(px(8.))
            .border_t_1()
            .border_color(look.line)
            .flex()
            .flex_col()
            .gap(px(4.));

        for item in &kept_items {
            items_box = items_box.child(
                div()
                    .w_full()
                    .h(px(26.))
                    .px(px(8.))
                    .rounded(px(7.))
                    .bg(look.well)
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(render_item_kind_icon(
                        item.kind.unwrap_or(HandoffItemKind::Note),
                        look.muted,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.ink)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(item.label.clone()),
                    ),
            );
        }

        for item in &lost_items {
            let is_why_open =
                open_lost_item.is_some_and(|(hid, iid)| hid == &handoff.id && iid == &item.id);
            let st_lost = state_entity.clone();
            let fh_lost = focus_handle.clone();
            let hid_l = handoff.id.clone();
            let iid_l = item.id.clone();

            let mut strike_font = font(theme.font_family.clone());
            strike_font.weight = FontWeight::SEMIBOLD;
            let run = TextRun {
                len: item.label.len(),
                font: strike_font,
                color: look.red,
                ..Default::default()
            };
            let tw = window
                .text_system()
                .shape_line(item.label.clone(), px(13.), &[run], None)
                .width;
            let strike_color = look.red;

            let lost_row = div()
                .id(ElementId::from((
                    this.id.clone(),
                    format!("lost-{}-{}", handoff.id, item.id),
                )))
                .role(Role::Button)
                .aria_label(format!("Inspect lost item {}", item.label))
                .test_support()
                .w_full()
                .h(px(26.))
                .px(px(8.))
                .rounded(px(7.))
                .bg(look.red_bg)
                .border_1()
                .border_color(look.red_line)
                .flex()
                .items_center()
                .gap(px(6.))
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    fh_lost.focus(window, cx);
                    st_lost.update(cx, |s, cx| {
                        let key = (hid_l.clone(), iid_l.clone());
                        if s.open_lost_item.as_ref() == Some(&key) {
                            s.open_lost_item = None;
                        } else {
                            s.open_lost_item = Some(key);
                        }
                        cx.notify();
                    });
                })
                .child(icon_slashed_circle(look.red))
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.red)
                        .child(item.label.clone())
                        .child(
                            div().absolute().inset_0().child(
                                canvas(
                                    |_, _, _| {},
                                    move |b: Bounds<Pixels>, (), window, _| {
                                        let w = tw.min(b.size.width);
                                        let y = b.top() + b.size.height * 0.54;
                                        window.paint_quad(quad(
                                            Bounds::new(point(b.left(), y), size(w, px(1.2))),
                                            Corners::default(),
                                            strike_color,
                                            Edges::all(px(0.)),
                                            Hsla::transparent_black(),
                                            BorderStyle::Solid,
                                        ));
                                    },
                                )
                                .size_full(),
                            ),
                        ),
                );

            items_box = items_box.child(lost_row);

            if is_why_open {
                let why_text = item
                    .why
                    .clone()
                    .unwrap_or_else(|| "Dropped during handoff".into());
                let restore_btn = this.on_restore.clone().map(|cb| {
                    let h_c = handoff.clone();
                    let i_c = (*item).clone();
                    let fh_r = focus_handle.clone();
                    let st_r = state_entity.clone();
                    let btn_bg = look.tip_fg.opacity(0.14);
                    let btn_hover = look.tip_fg.opacity(0.24);
                    div()
                        .id(ElementId::from((
                            this.id.clone(),
                            format!("restore-{}-{}", handoff.id, item.id),
                        )))
                        .role(Role::Button)
                        .aria_label("Add back")
                        .test_support()
                        .self_start()
                        .h(px(26.))
                        .px(px(9.))
                        .rounded(px(7.))
                        .bg(btn_bg)
                        .hover(move |s| s.bg(btn_hover))
                        .flex()
                        .items_center()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.tip_fg)
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            fh_r.focus(window, cx);
                            cb(&h_c, &i_c, window, cx);
                            st_r.update(cx, |s, cx| {
                                s.open_lost_item = None;
                                cx.notify();
                            });
                        })
                        .child("Add back")
                });

                items_box = items_box.child(
                    div()
                        .w_full()
                        .p(px(10.))
                        .rounded(px(10.))
                        .bg(look.tip)
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(17.))
                                .text_color(look.tip_fg)
                                .child(why_text),
                        )
                        .when_some(restore_btn, |d, b| d.child(b)),
                );
            }
        }

        items_box
    });

    div()
        .w_full()
        .rounded(px(12.))
        .bg(look.card)
        .shadow(look.card_shadow.clone())
        .flex()
        .flex_col()
        .child(header_btn)
        .when_some(expanded_items, |d, items| d.child(items))
        .into_any_element()
}

/// Paints an orthogonal connector with quadratic-equivalent rounded corners
/// from `start` vertically to `y_mid`, horizontally to `end.x`, and vertically
/// to `end`.
fn paint_orthogonal_path(
    start: Point<Pixels>,
    end: Point<Pixels>,
    y_mid: Pixels,
    radius: Pixels,
    color: Hsla,
    window: &mut Window,
) {
    let dx = end.x - start.x;
    let dy1 = y_mid - start.y;
    let dy2 = end.y - y_mid;

    let mut pb = PathBuilder::stroke(px(1.5));
    pb.move_to(start);

    if dx.abs() < px(0.5) {
        pb.line_to(end);
    } else {
        let r = radius
            .min(dx.abs() * 0.5)
            .min(dy1.abs())
            .min(dy2.abs())
            .max(px(0.));
        let sx = if dx > px(0.) { 1.0 } else { -1.0 };
        let sy1 = if dy1 >= px(0.) { 1.0 } else { -1.0 };
        let sy2 = if dy2 >= px(0.) { 1.0 } else { -1.0 };

        // First corner: (start.x, y_mid)
        let p0 = point(start.x, y_mid - r * sy1);
        let c1 = point(start.x, y_mid);
        let p1 = point(start.x + r * sx, y_mid);
        pb.line_to(p0);
        push_quad_corner(&mut pb, p0, c1, p1);

        // Second corner: (end.x, y_mid)
        let p2 = point(end.x - r * sx, y_mid);
        let c2 = point(end.x, y_mid);
        let p3 = point(end.x, y_mid + r * sy2);
        pb.line_to(p2);
        push_quad_corner(&mut pb, p2, c2, p3);

        pb.line_to(end);
    }

    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

/// Exact degree-elevation of quadratic Bezier `(p0, ctrl, p2)` to cubic Bezier.
fn push_quad_corner(
    pb: &mut PathBuilder,
    p0: Point<Pixels>,
    ctrl: Point<Pixels>,
    p2: Point<Pixels>,
) {
    let k = 2.0 / 3.0;
    let c1 = point(p0.x + (ctrl.x - p0.x) * k, p0.y + (ctrl.y - p0.y) * k);
    let c2 = point(p2.x + (ctrl.x - p2.x) * k, p2.y + (ctrl.y - p2.y) * k);
    pb.cubic_bezier_to(p2, c1, c2);
}

fn render_agent_face(agent: &HandoffAgent, sz: Pixels, color: Hsla) -> AnyElement {
    if let Some(HandoffIcon::Svg(path)) = &agent.avatar {
        svg()
            .path(path.clone())
            .size(sz)
            .text_color(color)
            .into_any_element()
    } else {
        let font_sz = if sz <= px(11.) { px(9.) } else { px(12.) };
        div()
            .text_size(font_sz)
            .line_height(sz)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color)
            .child(agent.initial())
            .into_any_element()
    }
}

fn render_task_logo(logo: Option<&HandoffIcon>, sz: Pixels, color: Hsla) -> AnyElement {
    if let Some(HandoffIcon::Svg(path)) = logo {
        svg()
            .path(path.clone())
            .size(sz)
            .text_color(color)
            .into_any_element()
    } else {
        icon_sparkle(sz, color)
    }
}

fn render_item_kind_icon(kind: HandoffItemKind, color: Hsla) -> AnyElement {
    match kind {
        HandoffItemKind::File => icon_file(color),
        HandoffItemKind::Source => icon_link(color),
        HandoffItemKind::Fact => icon_sparkle(px(12.), color),
        HandoffItemKind::Decision => icon_decision(color),
        HandoffItemKind::Note => icon_note(color),
    }
}

fn dot_el(sz: Pixels, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            paint_circle(b.center(), b.size.width * 0.5, color, window);
        },
    )
    .flex_none()
    .size(sz)
    .into_any_element()
}

fn p_box(b: Bounds<Pixels>, grid: f32, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / grid),
        b.origin.y + b.size.height * (y / grid),
    )
}

fn icon_spinner(sz: Pixels, color: Hsla, angle: f32) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let r = b.size.width * (5.0 / 12.0);
            let c = b.center();
            let sw = b.size.width * (1.7 / 12.0);
            let pt = |theta: f32| {
                let (s, cs) = theta.sin_cos();
                point(c.x + r * cs, c.y + r * s)
            };
            let start = -FRAC_PI_2 + angle;
            let mut pb = PathBuilder::stroke(sw);
            pb.move_to(pt(start));
            let radii = point(r, r);
            pb.arc_to(radii, px(0.), false, true, pt(start + FRAC_PI_2));
            pb.arc_to(radii, px(0.), false, true, pt(start + 2.0 * FRAC_PI_2));
            pb.arc_to(radii, px(0.), false, true, pt(start + 3.0 * FRAC_PI_2));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(sz)
    .into_any_element()
}

fn icon_sparkle(sz: Pixels, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 16., x, y);
            let mut pb = PathBuilder::fill();
            pb.move_to(p(8.0, 1.8));
            pb.cubic_bezier_to(p(14.2, 8.0), p(8.6, 6.2), p(9.8, 7.4));
            pb.cubic_bezier_to(p(8.0, 14.2), p(9.8, 8.6), p(8.6, 9.8));
            pb.cubic_bezier_to(p(1.8, 8.0), p(7.4, 9.8), p(6.2, 8.6));
            pb.cubic_bezier_to(p(8.0, 1.8), p(6.2, 7.4), p(7.4, 6.2));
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

fn icon_arrow_right(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.4 / 12.0);
            let mut stem = PathBuilder::stroke(sw);
            stem.move_to(p(2.2, 6.0));
            stem.line_to(p(9.6, 6.0));
            if let Ok(path) = stem.build() {
                window.paint_path(path, color);
            }
            let mut head = PathBuilder::stroke(sw);
            head.move_to(p(6.8, 3.2));
            head.line_to(p(9.6, 6.0));
            head.line_to(p(6.8, 8.8));
            if let Ok(path) = head.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(11.))
    .into_any_element()
}

fn icon_half_circle(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let c = b.center();
            let r = b.size.width * (4.5 / 12.0);
            let sw = b.size.width * (1.3 / 12.0);
            let mut ring = PathBuilder::stroke(sw);
            ring.move_to(point(c.x + r, c.y));
            ring.arc_to(point(r, r), px(0.), false, true, point(c.x - r, c.y));
            ring.arc_to(point(r, r), px(0.), false, true, point(c.x + r, c.y));
            if let Ok(path) = ring.build() {
                window.paint_path(path, color);
            }
            let mut half = PathBuilder::fill();
            half.move_to(point(c.x, c.y - r));
            half.arc_to(point(r, r), px(0.), false, false, point(c.x, c.y + r));
            half.close();
            if let Ok(path) = half.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(11.))
    .into_any_element()
}

fn icon_warn_triangle(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.3 / 12.0);
            let mut tri = PathBuilder::stroke(sw);
            tri.move_to(p(6.0, 2.0));
            tri.line_to(p(10.6, 10.0));
            tri.line_to(p(1.4, 10.0));
            tri.close();
            if let Ok(path) = tri.build() {
                window.paint_path(path, color);
            }
            let mut stem = PathBuilder::stroke(sw);
            stem.move_to(p(6.0, 5.0));
            stem.line_to(p(6.0, 7.2));
            if let Ok(path) = stem.build() {
                window.paint_path(path, color);
            }
            paint_circle(p(6.0, 8.6), b.size.width * (0.65 / 12.0), color, window);
        },
    )
    .flex_none()
    .size(px(11.))
    .into_any_element()
}

fn icon_slashed_circle(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let c = b.center();
            let r = b.size.width * (4.6 / 12.0);
            let sw = b.size.width * (1.35 / 12.0);
            let mut ring = PathBuilder::stroke(sw);
            ring.move_to(point(c.x + r, c.y));
            ring.arc_to(point(r, r), px(0.), false, true, point(c.x - r, c.y));
            ring.arc_to(point(r, r), px(0.), false, true, point(c.x + r, c.y));
            if let Ok(path) = ring.build() {
                window.paint_path(path, color);
            }
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let mut slash = PathBuilder::stroke(sw);
            slash.move_to(p(3.0, 9.0));
            slash.line_to(p(9.0, 3.0));
            if let Ok(path) = slash.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_file(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.25 / 12.0);
            let mut pb = PathBuilder::stroke(sw);
            pb.move_to(p(3.0, 2.0));
            pb.line_to(p(7.4, 2.0));
            pb.line_to(p(9.5, 4.1));
            pb.line_to(p(9.5, 10.2));
            pb.line_to(p(3.0, 10.2));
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

fn icon_link(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.25 / 12.0);
            let mut a = PathBuilder::stroke(sw);
            a.move_to(p(4.8, 7.2));
            a.line_to(p(7.2, 4.8));
            if let Ok(path) = a.build() {
                window.paint_path(path, color);
            }
            let mut l1 = PathBuilder::stroke(sw);
            l1.move_to(p(6.4, 8.2));
            l1.line_to(p(4.8, 9.8));
            l1.line_to(p(2.2, 7.2));
            l1.line_to(p(3.8, 5.6));
            if let Ok(path) = l1.build() {
                window.paint_path(path, color);
            }
            let mut l2 = PathBuilder::stroke(sw);
            l2.move_to(p(5.6, 3.8));
            l2.line_to(p(7.2, 2.2));
            l2.line_to(p(9.8, 4.8));
            l2.line_to(p(8.2, 6.4));
            if let Ok(path) = l2.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_decision(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.25 / 12.0);
            let mut pb = PathBuilder::stroke(sw);
            pb.move_to(p(6.0, 2.0));
            pb.line_to(p(10.0, 6.0));
            pb.line_to(p(6.0, 10.0));
            pb.line_to(p(2.0, 6.0));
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

fn icon_note(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.25 / 12.0);
            for (y, x1) in [(3.5, 9.5), (6.0, 9.5), (8.5, 7.2)] {
                let mut ln = PathBuilder::stroke(sw);
                ln.move_to(p(2.5, y));
                ln.line_to(p(x1, y));
                if let Ok(path) = ln.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_x(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.5 / 12.0);
            let mut a = PathBuilder::stroke(sw);
            a.move_to(p(3.2, 3.2));
            a.line_to(p(8.8, 8.8));
            if let Ok(path) = a.build() {
                window.paint_path(path, color);
            }
            let mut c = PathBuilder::stroke(sw);
            c.move_to(p(8.8, 3.2));
            c.line_to(p(3.2, 8.8));
            if let Ok(path) = c.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}
