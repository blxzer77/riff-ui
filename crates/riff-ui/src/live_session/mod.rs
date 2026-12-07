//! riff-uiux `LiveSession`: responsive two-column workspace composing
//! [`CollaborationStream`], [`AgentSteering`] ("Team plan"), and an optional
//! [`ContextWindow`] ("Shared context"). Focusing an agent in the stream
//! simultaneously filters the feed and highlights that agent's steps in the
//! Team plan.

mod style;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Bounds, ElementId, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, canvas, div, px,
};

use crate::agent_steering::{AgentSteering, AgentSteeringPin};
use crate::collaboration_stream::{CollaborationStream, CollaborationStreamPin};
use crate::context_window::{ContextWindow, ContextWindowPin};
use style::{
    CONTEXT_CELLS, CONTEXT_COLUMNS, DEFAULT_MAX_HEIGHT, DEFAULT_WIDTH, GAP, MIN_MAIN_HEIGHT,
    MIN_SCROLL_HEIGHT, SIDE_W, STACK_BP, STREAM_CHROME_NO_COMPOSER, STREAM_CHROME_WITH_COMPOSER,
    STREAM_MAX_W,
};

pub use crate::agent_steering::{
    AgentSteeringStatus, SteerNote, SteerPicked, SteerStep, SteerStepStatus, VoidHandler,
};
pub use crate::collaboration_stream::{
    FocusAgentHandler, SendHandler, StreamAgent, StreamAttachment, StreamAttachmentKind,
    StreamBrandLogo, StreamDetailItem, StreamDetails, StreamDraft, StreamFact, StreamIcon,
    StreamMessage, StreamMessageKind,
};
pub use crate::context_window::{ContextItem, ContextModelIcon, ContextPart};

/// One step in a [`LiveSession`] Team plan, extending [`SteerStep`] with an
/// optional responsible agent id (or `"you"` for user-owned steps).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionStep {
    pub id: SharedString,
    pub title: SharedString,
    pub status: SteerStepStatus,
    pub duration_ms: Option<u64>,
    pub elapsed_ms: Option<u64>,
    pub notes: Vec<SteerNote>,
    pub agent: Option<SharedString>,
}

impl SessionStep {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            status: SteerStepStatus::Pending,
            duration_ms: None,
            elapsed_ms: None,
            notes: Vec::new(),
            agent: None,
        }
    }

    pub fn from_steer_step(step: SteerStep) -> Self {
        Self {
            id: step.id,
            title: step.title,
            status: step.status,
            duration_ms: step.duration_ms,
            elapsed_ms: step.elapsed_ms,
            notes: step.notes,
            agent: None,
        }
    }

    pub fn agent(mut self, agent: impl Into<SharedString>) -> Self {
        let a = agent.into();
        self.agent = (!a.is_empty()).then_some(a);
        self
    }

    pub fn status(mut self, status: SteerStepStatus) -> Self {
        self.status = status;
        self
    }

    pub fn done(mut self) -> Self {
        self.status = SteerStepStatus::Done;
        self
    }

    pub fn active(mut self) -> Self {
        self.status = SteerStepStatus::Active;
        self
    }

    pub fn pending(mut self) -> Self {
        self.status = SteerStepStatus::Pending;
        self
    }

    pub fn duration_ms(mut self, ms: u64) -> Self {
        self.duration_ms = Some(ms);
        self
    }

    pub fn elapsed_ms(mut self, ms: u64) -> Self {
        self.elapsed_ms = Some(ms);
        self
    }

    pub fn notes(mut self, notes: impl IntoIterator<Item = SteerNote>) -> Self {
        self.notes = notes.into_iter().collect();
        self
    }

    pub fn note(mut self, note: SteerNote) -> Self {
        self.notes.push(note);
        self
    }

    pub fn into_steer_step(self) -> SteerStep {
        SteerStep {
            id: self.id,
            title: self.title,
            status: self.status,
            duration_ms: self.duration_ms,
            elapsed_ms: self.elapsed_ms,
            notes: self.notes,
        }
    }
}

impl From<SteerStep> for SessionStep {
    fn from(step: SteerStep) -> Self {
        Self::from_steer_step(step)
    }
}

/// Shared context window data rendered beneath the Team plan in [`LiveSession`].
#[derive(Clone, Debug, PartialEq)]
pub struct SessionContext {
    pub parts: Vec<ContextPart>,
    pub limit: u64,
    pub model: Option<SharedString>,
    pub model_icon: Option<ContextModelIcon>,
}

impl SessionContext {
    pub fn new(limit: u64, parts: impl IntoIterator<Item = ContextPart>) -> Self {
        Self {
            parts: parts.into_iter().collect(),
            limit,
            model: None,
            model_icon: None,
        }
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        let m = model.into();
        self.model = (!m.is_empty()).then_some(m);
        self
    }

    pub fn model_icon(mut self, icon: ContextModelIcon) -> Self {
        self.model_icon = Some(icon);
        self
    }
}

/// Deterministic overrides for stories and visual regression tests.
#[derive(Clone, Debug, Default)]
pub struct LiveSessionPin {
    pub freeze: Option<Duration>,
    pub focus_agent: Option<SharedString>,
    pub draft: Option<SharedString>,
}

/// Counts distinct non-empty agent ids in `steps`, excluding `"you"`,
/// matching upstream `new Set(steps.filter(s => s.agent && s.agent !== "you").map(s => s.agent)).size`.
pub(crate) fn count_plan_agents(steps: &[SessionStep]) -> usize {
    steps
        .iter()
        .filter_map(|s| s.agent.as_deref())
        .filter(|a| !a.is_empty() && *a != "you")
        .collect::<HashSet<&str>>()
        .len()
}

/// Formats the Team plan agent subtitle (`"1 agent"` or `"{n} agents"`).
pub(crate) fn plan_agent_label(count: usize) -> String {
    if count == 1 {
        "1 agent".to_owned()
    } else {
        format!("{count} agents")
    }
}

/// Computes the highlighted step ids for `focus_agent`:
/// - `None` when no agent is focused (no dimming).
/// - `Some(ids)` when an agent is focused (possibly empty, meaning every step dims).
pub(crate) fn highlighted_step_ids(
    steps: &[SessionStep],
    focus_agent: Option<&str>,
) -> Option<Vec<SharedString>> {
    let target = focus_agent?;
    Some(
        steps
            .iter()
            .filter(|s| s.agent.as_deref() == Some(target))
            .map(|s| s.id.clone())
            .collect(),
    )
}

/// Produces a step id guaranteed not to match any step in `steps`, used so
/// [`AgentSteering::highlight`] dims every step when a focused agent owns zero steps.
pub(crate) fn unmatched_step_sentinel(steps: &[SessionStep]) -> SharedString {
    let mut candidate = String::from("\0__live_session_none__");
    while steps.iter().any(|s| s.id.as_ref() == candidate.as_str()) {
        candidate.push('_');
    }
    candidate.into()
}

fn estimate_side_height(steps: &[SessionStep], context: Option<&SessionContext>) -> Pixels {
    let note_count: usize = steps.iter().map(|s| s.notes.len()).sum();
    let plan_h = 133.0 + steps.len() as f32 * 32.0 + note_count as f32 * 38.0;
    let total = if let Some(ctx) = context {
        let ctx_h = 178.0 + ctx.parts.len() as f32 * 30.0;
        plan_h + GAP.as_f32() + ctx_h
    } else {
        plan_h
    };
    px(total.max(MIN_MAIN_HEIGHT.as_f32()))
}

struct LiveSessionState {
    focus_agent: Option<SharedString>,
    measured_width: Option<Pixels>,
    measured_side_h: Option<Pixels>,
    measured_chrome_h: Option<Pixels>,
    last_scroll_h: Pixels,
    last_has_composer: bool,
}

impl LiveSessionState {
    fn new() -> Self {
        Self {
            focus_agent: None,
            measured_width: None,
            measured_side_h: None,
            measured_chrome_h: None,
            last_scroll_h: DEFAULT_MAX_HEIGHT,
            last_has_composer: false,
        }
    }
}

/// Multi-agent live session workspace matching riff-uiux `LiveSession`.
#[derive(IntoElement)]
pub struct LiveSession {
    id: ElementId,
    task: SharedString,
    agents: Vec<StreamAgent>,
    messages: Vec<StreamMessage>,
    steps: Vec<SessionStep>,
    status: AgentSteeringStatus,
    elapsed_ms: Option<u64>,
    context: Option<SessionContext>,
    live: bool,
    logos: Vec<(SharedString, StreamBrandLogo)>,
    focus_agent: Option<Option<SharedString>>,
    on_focus_agent_change: Option<FocusAgentHandler>,
    on_send: Option<SendHandler>,
    on_pause: Option<VoidHandler>,
    on_resume: Option<VoidHandler>,
    max_height: Pixels,
    width: Option<Pixels>,
    pin: Option<LiveSessionPin>,
}

impl LiveSession {
    pub fn new(
        id: impl Into<ElementId>,
        task: impl Into<SharedString>,
        agents: impl IntoIterator<Item = StreamAgent>,
        messages: impl IntoIterator<Item = StreamMessage>,
        steps: impl IntoIterator<Item = SessionStep>,
    ) -> Self {
        Self {
            id: id.into(),
            task: task.into(),
            agents: agents.into_iter().collect(),
            messages: messages.into_iter().collect(),
            steps: steps.into_iter().collect(),
            status: AgentSteeringStatus::Running,
            elapsed_ms: None,
            context: None,
            live: false,
            logos: Vec::new(),
            focus_agent: None,
            on_focus_agent_change: None,
            on_send: None,
            on_pause: None,
            on_resume: None,
            max_height: DEFAULT_MAX_HEIGHT,
            width: None,
            pin: None,
        }
    }

    pub fn status(mut self, status: AgentSteeringStatus) -> Self {
        self.status = status;
        self
    }

    pub fn elapsed_ms(mut self, ms: u64) -> Self {
        self.elapsed_ms = Some(ms);
        self
    }

    pub fn context(mut self, context: SessionContext) -> Self {
        self.context = Some(context);
        self
    }

    pub fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }

    pub fn logos(
        mut self,
        logos: impl IntoIterator<Item = (impl Into<SharedString>, StreamBrandLogo)>,
    ) -> Self {
        self.logos = logos.into_iter().map(|(k, b)| (k.into(), b)).collect();
        self
    }

    pub fn focus_agent(mut self, focus_agent: Option<SharedString>) -> Self {
        self.focus_agent = Some(focus_agent);
        self
    }

    pub fn on_focus_agent_change(
        mut self,
        handler: impl Fn(Option<&str>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_focus_agent_change = Some(Rc::new(handler));
        self
    }

    pub fn on_send(
        mut self,
        handler: impl Fn(&StreamDraft, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_send = Some(Rc::new(handler));
        self
    }

    pub fn on_pause(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_pause = Some(Rc::new(handler));
        self
    }

    pub fn on_resume(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_resume = Some(Rc::new(handler));
        self
    }

    pub fn max_height(mut self, height: Pixels) -> Self {
        self.max_height = height;
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: LiveSessionPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for LiveSession {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pin = self.pin.unwrap_or_default();
        let state_entity: Entity<LiveSessionState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                LiveSessionState::new()
            });

        let has_composer = self.on_send.is_some();
        let (state_focus, measured_w, measured_side_h, measured_chrome_h) = {
            let snap = state_entity.read(cx);
            let chrome = if snap.last_has_composer == has_composer {
                snap.measured_chrome_h
            } else {
                None
            };
            (
                snap.focus_agent.clone(),
                snap.measured_width,
                snap.measured_side_h,
                chrome,
            )
        };

        let container_w = self
            .width
            .unwrap_or_else(|| measured_w.unwrap_or(DEFAULT_WIDTH));
        let stacked = container_w <= STACK_BP;

        let active_focus = pin
            .focus_agent
            .clone()
            .map(Some)
            .or(self.focus_agent)
            .unwrap_or(state_focus);

        let est_side_h = estimate_side_height(&self.steps, self.context.as_ref());
        let target_main_h = measured_side_h.unwrap_or(est_side_h).max(MIN_MAIN_HEIGHT);
        let default_chrome = if has_composer {
            STREAM_CHROME_WITH_COMPOSER
        } else {
            STREAM_CHROME_NO_COMPOSER
        };
        let effective_chrome = if has_composer {
            measured_chrome_h.unwrap_or(default_chrome)
        } else {
            default_chrome
        };
        let scroll_h = if stacked {
            self.max_height
        } else {
            (target_main_h - effective_chrome).max(MIN_SCROLL_HEIGHT)
        };

        state_entity.update(cx, |s, _| {
            if s.last_has_composer != has_composer {
                s.measured_chrome_h = None;
                s.last_has_composer = has_composer;
            }
            s.last_scroll_h = scroll_h;
        });

        // --- Left column: CollaborationStream ---
        let st_focus = state_entity.clone();
        let on_focus_change = self.on_focus_agent_change;
        let mut stream = CollaborationStream::new(
            ElementId::from((self.id.clone(), "stream")),
            self.agents,
            self.messages,
        )
        .live(self.live)
        .max_height(scroll_h)
        .focus_agent(active_focus.clone())
        .on_focus_agent(move |next, window, cx| {
            let owned = next.map(|s| SharedString::from(s.to_owned()));
            st_focus.update(cx, |s, cx| {
                if s.focus_agent != owned {
                    s.focus_agent = owned.clone();
                    cx.notify();
                }
            });
            if let Some(cb) = &on_focus_change {
                cb(next, window, cx);
            }
        })
        .pin(CollaborationStreamPin {
            freeze: pin.freeze,
            draft: pin.draft,
            preview_attachment: None,
        });

        if !self.logos.is_empty() {
            stream = stream.logos(self.logos);
        }
        if let Some(cb) = self.on_send {
            stream = stream.on_send(move |draft, window, cx| cb(draft, window, cx));
        }

        // --- Right column: AgentSteering ("Team plan") + optional ContextWindow ---
        let agent_count = count_plan_agents(&self.steps);
        let highlight_ids = highlighted_step_ids(&self.steps, active_focus.as_deref());
        let empty_sentinel = highlight_ids
            .as_ref()
            .filter(|ids| ids.is_empty())
            .map(|_| unmatched_step_sentinel(&self.steps));
        let steer_steps: Vec<SteerStep> = self
            .steps
            .into_iter()
            .map(SessionStep::into_steer_step)
            .collect();

        let side_col_w = if stacked { container_w } else { SIDE_W };

        let mut plan = AgentSteering::new(
            ElementId::from((self.id.clone(), "plan")),
            "Team plan",
            steer_steps,
        )
        .agent(plan_agent_label(agent_count))
        .queue(std::iter::empty())
        .compose(false)
        .status(self.status)
        .w(side_col_w)
        .pin(AgentSteeringPin {
            elapsed_ms: self.elapsed_ms,
            freeze: pin.freeze,
            ..Default::default()
        });

        if let Some(ms) = self.elapsed_ms {
            plan = plan.elapsed_ms(ms);
        }
        if let Some(ids) = highlight_ids {
            if let Some(sentinel) = empty_sentinel {
                plan = plan.highlight([sentinel]);
            } else {
                plan = plan.highlight(ids);
            }
        }
        if let Some(cb) = self.on_pause {
            plan = plan.on_pause(move |window, cx| cb(window, cx));
        }
        if let Some(cb) = self.on_resume {
            plan = plan.on_resume(move |window, cx| cb(window, cx));
        }

        let context_el = self.context.map(|ctx| {
            let mut cw = ContextWindow::new(
                ElementId::from((self.id.clone(), "context")),
                ctx.limit,
                ctx.parts,
            )
            .title("Shared context")
            .cells(CONTEXT_CELLS)
            .columns(CONTEXT_COLUMNS)
            .w(side_col_w)
            .pin(ContextWindowPin {
                freeze: pin.freeze,
                ..Default::default()
            });
            if let Some(model) = ctx.model {
                cw = cw.model(model);
            }
            if let Some(icon) = ctx.model_icon {
                cw = cw.model_icon(icon);
            }
            cw
        });

        // --- Measurement canvases (first child so pointer hit-testing stays unobstructed) ---
        let st_side = state_entity.clone();
        let side_measure = canvas(
            move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
                if bounds.size.height > px(0.) {
                    let changed = st_side.update(cx, |s, _| {
                        let diff = s.measured_side_h.is_none_or(|prev| {
                            (prev.as_f32() - bounds.size.height.as_f32()).abs() > 0.5
                        });
                        if diff {
                            s.measured_side_h = Some(bounds.size.height);
                        }
                        diff
                    });
                    if changed {
                        let st_next = st_side.clone();
                        window.on_next_frame(move |_, cx| {
                            st_next.update(cx, |_, cx| cx.notify());
                        });
                    }
                }
            },
            |_, _, _, _| {},
        )
        .size_full();

        let st_main = state_entity.clone();
        let main_measure = canvas(
            move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
                if !stacked
                    && has_composer
                    && bounds.size.height > px(0.)
                    && (bounds.size.height.as_f32() - target_main_h.as_f32()).abs() > 1.0
                {
                    let changed = st_main.update(cx, |s, _| {
                        if s.measured_side_h.is_none() {
                            return false;
                        }
                        let raw_chrome = (bounds.size.height.as_f32() - s.last_scroll_h.as_f32())
                            .clamp(40., 320.);
                        let new_chrome = px(raw_chrome);
                        let diff = s
                            .measured_chrome_h
                            .is_none_or(|prev| (prev.as_f32() - new_chrome.as_f32()).abs() > 0.5);
                        if diff {
                            s.measured_chrome_h = Some(new_chrome);
                        }
                        diff
                    });
                    if changed {
                        let st_next = st_main.clone();
                        window.on_next_frame(move |_, cx| {
                            st_next.update(cx, |_, cx| cx.notify());
                        });
                    }
                }
            },
            |_, _, _, _| {},
        )
        .size_full();

        let root_measure = self.width.is_none().then(|| {
            let st_root = state_entity.clone();
            div().absolute().inset_0().child(
                canvas(
                    move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
                        if bounds.size.width > px(0.) {
                            let changed = st_root.update(cx, |s, _| {
                                let diff = s.measured_width.is_none_or(|prev| {
                                    (prev.as_f32() - bounds.size.width.as_f32()).abs() > 0.5
                                });
                                if diff {
                                    s.measured_width = Some(bounds.size.width);
                                }
                                diff
                            });
                            if changed {
                                let st_next = st_root.clone();
                                window.on_next_frame(move |_, cx| {
                                    st_next.update(cx, |_, cx| cx.notify());
                                });
                            }
                        }
                    },
                    |_, _, _, _| {},
                )
                .size_full(),
            )
        });

        let main_col = if stacked {
            div().w_full().min_w_0().child(stream)
        } else {
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .max_w(STREAM_MAX_W)
                .min_h(MIN_MAIN_HEIGHT)
                .child(div().absolute().inset_0().child(main_measure))
                .child(stream)
        };

        // Inner natural-height wrapper prevents `items_stretch` from creating a
        // height feedback loop when `ContextWindow` expands or collapses.
        let side_content = div()
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .gap(GAP)
            .child(div().absolute().inset_0().child(side_measure))
            .child(plan)
            .when_some(context_el, |d, cw| d.child(cw));

        let side_col = if stacked {
            div().w_full().min_w_0().child(side_content)
        } else {
            div().flex_none().w(SIDE_W).min_w_0().child(side_content)
        };

        let grid = if stacked {
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(GAP)
                .child(main_col)
                .child(side_col)
        } else {
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_start()
                .justify_center()
                .gap(GAP)
                .child(main_col)
                .child(side_col)
        };

        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.task)
            .test_support()
            .relative()
            .w_full()
            .when_some(self.width, |d, w| d.w(w))
            .when_some(root_measure, |d, m| d.child(m))
            .child(grid)
    }
}
