//! riff-uiux `RunInspector`: inspect a multi-agent run on one screen — run
//! metrics summary card at top, orchestrator + optional dashed-line supervisor
//! and sub-agent tree below, with inline per-agent call timeline bars and
//! expandable call details/errors.

mod style;
#[cfg(test)]
mod tests;

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, point, px, relative, svg,
};

use crate::a11y::A11yLabel;
use crate::theme::RiffTheme;
use style::{
    BESIDE_GAP_X, CARD_W, COL_GAP_X, DETAILS_MAX_W, LEVEL_GAP_Y, Look, NARROW_BP, format_cost,
    format_duration, format_tokens, initials,
};

const MAX_COLLAPSED_CALLS: usize = 5;

/// Kind of a [`RunSpan`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum RunSpanKind {
    #[default]
    Agent,
    Llm,
    Tool,
}

/// Execution status of a [`RunSpan`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum RunSpanStatus {
    Queued,
    #[default]
    Running,
    Waiting,
    Done,
    Failed,
    Stopped,
}

impl RunSpanStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Running => "Running",
            Self::Waiting => "Needs you",
            Self::Done => "Done",
            Self::Failed => "Failed",
            Self::Stopped => "Stopped",
        }
    }
}

/// One node in a run tree (an orchestrator/sub-agent, LLM call, or tool call).
#[derive(Clone, Debug)]
pub struct RunSpan {
    pub id: SharedString,
    pub name: SharedString,
    pub kind: RunSpanKind,
    pub status: RunSpanStatus,
    /// Relative start time from run start in milliseconds.
    pub start_ms: u64,
    /// Relative end time in milliseconds (`None` while running).
    pub end_ms: Option<u64>,
    pub model: Option<SharedString>,
    pub task: Option<SharedString>,
    pub tool: Option<SharedString>,
    pub detail: Option<SharedString>,
    pub args: Option<SharedString>,
    pub result: Option<SharedString>,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub cost: f64,
    pub error: Option<SharedString>,
    pub children: Vec<RunSpan>,
}

impl RunSpan {
    pub fn agent(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: RunSpanKind::Agent,
            status: RunSpanStatus::Running,
            start_ms: 0,
            end_ms: None,
            model: None,
            task: None,
            tool: None,
            detail: None,
            args: None,
            result: None,
            tokens_in: 0,
            tokens_out: 0,
            cost: 0.0,
            error: None,
            children: Vec::new(),
        }
    }

    pub fn llm(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            kind: RunSpanKind::Llm,
            ..Self::agent(id, name)
        }
    }

    pub fn tool(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            kind: RunSpanKind::Tool,
            ..Self::agent(id, name)
        }
    }

    pub fn status(mut self, status: RunSpanStatus) -> Self {
        self.status = status;
        self
    }

    pub fn timing(mut self, start_ms: u64, end_ms: Option<u64>) -> Self {
        self.start_ms = start_ms;
        self.end_ms = end_ms;
        self
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    pub fn task(mut self, task: impl Into<SharedString>) -> Self {
        self.task = Some(task.into());
        self
    }

    pub fn tool_name(mut self, tool: impl Into<SharedString>) -> Self {
        self.tool = Some(tool.into());
        self
    }

    pub fn args(mut self, args: impl Into<SharedString>) -> Self {
        self.args = Some(args.into());
        self
    }

    pub fn result(mut self, result: impl Into<SharedString>) -> Self {
        self.result = Some(result.into());
        self
    }

    pub fn tokens(mut self, tokens_in: u64, tokens_out: u64) -> Self {
        self.tokens_in = tokens_in;
        self.tokens_out = tokens_out;
        self
    }

    pub fn cost(mut self, cost: f64) -> Self {
        self.cost = cost;
        self
    }

    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.error = Some(error.into());
        self.status = RunSpanStatus::Failed;
        self
    }

    pub fn children(mut self, children: Vec<RunSpan>) -> Self {
        self.children = children;
        self
    }

    fn flatten<'a>(&'a self, out: &mut Vec<&'a RunSpan>) {
        out.push(self);
        for c in &self.children {
            c.flatten(out);
        }
    }

    fn direct_calls(&self) -> Vec<&RunSpan> {
        let mut calls: Vec<&RunSpan> = self
            .children
            .iter()
            .filter(|c| c.kind != RunSpanKind::Agent)
            .collect();
        calls.sort_by_key(|c| c.start_ms);
        calls
    }

    fn sub_agents(&self) -> Vec<&RunSpan> {
        self.children
            .iter()
            .filter(|c| c.kind == RunSpanKind::Agent)
            .collect()
    }

    fn subtree_cost(&self) -> f64 {
        self.cost + self.children.iter().map(RunSpan::subtree_cost).sum::<f64>()
    }
}

#[derive(Default)]
struct InspectorState {
    initialized: bool,
    selected: Option<SharedString>,
    open_call: Option<SharedString>,
    expanded_agents: Vec<SharedString>,
}

type OptionalIdCallback = Rc<dyn Fn(Option<&str>, &mut Window, &mut App)>;

/// A riff-uiux `RunInspector`.
#[derive(IntoElement)]
pub struct RunInspector {
    id: ElementId,
    run: RunSpan,
    supervisor: Option<RunSpan>,
    now_ms: u64,
    selected: Option<SharedString>,
    call: Option<SharedString>,
    width: Option<Pixels>,
    freeze: Option<Duration>,
    on_selected_change: Option<OptionalIdCallback>,
    on_call_change: Option<OptionalIdCallback>,
}

impl RunInspector {
    pub fn new(id: impl Into<ElementId>, run: RunSpan) -> Self {
        Self {
            id: id.into(),
            run,
            supervisor: None,
            now_ms: 0,
            selected: None,
            call: None,
            width: None,
            freeze: None,
            on_selected_change: None,
            on_call_change: None,
        }
    }

    pub fn supervisor(mut self, supervisor: RunSpan) -> Self {
        self.supervisor = Some(supervisor);
        self
    }

    pub fn now_ms(mut self, now_ms: u64) -> Self {
        self.now_ms = now_ms;
        self
    }

    pub fn selected(mut self, id: Option<impl Into<SharedString>>) -> Self {
        self.selected = id.map(Into::into);
        self
    }

    pub fn call(mut self, id: Option<impl Into<SharedString>>) -> Self {
        self.call = id.map(Into::into);
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn freeze_motion_at(mut self, elapsed: Duration) -> Self {
        self.freeze = Some(elapsed);
        self
    }

    pub fn on_selected_change(
        mut self,
        f: impl Fn(Option<&str>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_selected_change = Some(Rc::new(f));
        self
    }

    pub fn on_call_change(
        mut self,
        f: impl Fn(Option<&str>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_call_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for RunInspector {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let look = Look::from_theme(theme);
        let font_family = theme.font_family.clone();
        let mono = theme.font_mono.clone();
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| InspectorState::default());

        let init_sel = self.selected.clone();
        let init_call = self.call.clone();
        state.update(cx, |st, _| {
            if !st.initialized {
                st.initialized = true;
                st.selected = init_sel.clone();
                st.open_call = init_call.clone();
            }
        });

        let snap = state.read(cx);
        let selected_id = self.selected.clone().or_else(|| snap.selected.clone());
        let open_call_id = self.call.clone().or_else(|| snap.open_call.clone());
        let expanded_agents = snap.expanded_agents.clone();

        let mut all_spans = Vec::new();
        self.run.flatten(&mut all_spans);
        if let Some(sup) = &self.supervisor {
            sup.flatten(&mut all_spans);
        }

        let max_end = all_spans
            .iter()
            .filter_map(|s| s.end_ms)
            .max()
            .unwrap_or(0)
            .max(self.now_ms);
        let span_end = |s: &RunSpan| -> u64 {
            s.end_ms.unwrap_or_else(|| {
                if s.status == RunSpanStatus::Queued {
                    s.start_ms
                } else {
                    max_end.max(s.start_ms)
                }
            })
        };

        let picked_agent: &RunSpan = selected_id
            .as_deref()
            .and_then(|sid| {
                all_spans
                    .iter()
                    .copied()
                    .find(|s| s.id.as_ref() == sid && s.kind == RunSpanKind::Agent)
            })
            .unwrap_or(&self.run);
        let picking = picked_agent.id != self.run.id;
        let mut kept_ids = Vec::new();
        if picking {
            let mut sub = Vec::new();
            picked_agent.flatten(&mut sub);
            kept_ids = sub.into_iter().map(|s| s.id.clone()).collect();
        }

        // Compute header counts across all agent spans.
        let all_agents: Vec<&RunSpan> = all_spans
            .iter()
            .copied()
            .filter(|s| s.kind == RunSpanKind::Agent)
            .collect();
        let running_agents = all_agents
            .iter()
            .filter(|a| a.status == RunSpanStatus::Running)
            .count();
        let waiting_agents = all_agents
            .iter()
            .filter(|a| a.status == RunSpanStatus::Waiting)
            .count();
        let failed_agents = all_agents
            .iter()
            .filter(|a| a.status == RunSpanStatus::Failed)
            .count();
        let total_cost = self.run.subtree_cost();

        // Compute 6 summary metrics for picked_agent subtree.
        let mut scope_spans = Vec::new();
        picked_agent.flatten(&mut scope_spans);
        let scope_calls: Vec<&RunSpan> = scope_spans
            .iter()
            .copied()
            .filter(|s| s.kind != RunSpanKind::Agent)
            .collect();
        let m_duration =
            format_duration(span_end(picked_agent).saturating_sub(picked_agent.start_ms));
        let m_cost = format_cost(scope_spans.iter().map(|s| s.cost).sum());
        let m_tokens = format_tokens(scope_spans.iter().map(|s| s.tokens_in + s.tokens_out).sum());
        let m_llms = scope_calls
            .iter()
            .filter(|s| s.kind == RunSpanKind::Llm)
            .count()
            .to_string();
        let m_tools = scope_calls
            .iter()
            .filter(|s| s.kind == RunSpanKind::Tool)
            .count()
            .to_string();
        let err_count = scope_spans
            .iter()
            .filter(|s| s.status == RunSpanStatus::Failed)
            .count();
        let m_errors = err_count.to_string();

        let narrow = self.width.is_some_and(|w| f32::from(w) <= NARROW_BP);
        let root_id = self.run.id.clone();

        let render_agent_card = |agent: &RunSpan, card_w: Option<f32>| -> AnyElement {
            let calls = agent.direct_calls();
            let expanded_more = expanded_agents.contains(&agent.id);
            let shown_calls: &[&RunSpan] = if expanded_more || calls.len() <= MAX_COLLAPSED_CALLS {
                &calls
            } else {
                &calls[..4]
            };
            let agent_start = agent.start_ms;
            let agent_dur = span_end(agent).saturating_sub(agent_start).max(1);
            let dimmed = picking && !kept_ids.contains(&agent.id);
            let branch_cost = agent.subtree_cost();
            let elapsed_str = format_duration(span_end(agent).saturating_sub(agent.start_ms));

            let (st_bg, st_fg, st_icon) = match agent.status {
                RunSpanStatus::Running => (look.brand_bg, look.brand_fg, "icons/loader.svg"),
                RunSpanStatus::Done => (look.ok_bg, look.ok_fg, "icons/check.svg"),
                RunSpanStatus::Failed => (look.error_bg, look.error_fg, "icons/triangle-alert.svg"),
                RunSpanStatus::Waiting => (look.warn_bg, look.warn_fg, "icons/clock.svg"),
                RunSpanStatus::Queued | RunSpanStatus::Stopped => {
                    (look.chip, look.text, "icons/square.svg")
                }
            };

            let st_sel = state.clone();
            let aid = agent.id.clone();
            let rid = root_id.clone();
            let on_sel = self.on_selected_change.clone();

            let trace_el = if !calls.is_empty() {
                let st_more = state.clone();
                let aid_more = agent.id.clone();
                Some(
                    div()
                        .mt(px(4.))
                        .p(px(4.))
                        .rounded(px((look.r_lg - 4.).max(6.)))
                        .bg(look.card)
                        .shadow(look.shadow_card.clone())
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .children(shown_calls.iter().enumerate().map(|(ci, call)| {
                            let is_open = open_call_id.as_deref() == Some(call.id.as_ref());
                            let c_end = span_end(call);
                            let left_pct = ((call.start_ms.saturating_sub(agent_start)) as f32
                                / agent_dur as f32)
                                .clamp(0.0, 0.975);
                            let width_pct = ((c_end.saturating_sub(call.start_ms)) as f32
                                / agent_dur as f32)
                                .clamp(0.025, 1.0 - left_pct);
                            let (bar_bg, bar_edge) = if call.status == RunSpanStatus::Failed {
                                (look.error_bg, look.error_edge)
                            } else if call.kind == RunSpanKind::Llm {
                                (look.llm_bg, look.llm_edge)
                            } else {
                                (look.tool_bg, look.tool_edge)
                            };
                            let took = if call.status == RunSpanStatus::Running {
                                "…".to_owned()
                            } else {
                                format_duration(c_end.saturating_sub(call.start_ms))
                            };
                            let st_call = state.clone();
                            let cid = call.id.clone();
                            let on_call = self.on_call_change.clone();
                            let icon_path = if call.kind == RunSpanKind::Llm {
                                "icons/sparkles.svg"
                            } else {
                                "icons/terminal.svg"
                            };

                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .id((
                                            SharedString::from(format!(
                                                "{id_str}-call-{}",
                                                agent.id
                                            )),
                                            ci,
                                        ))
                                        .h(px(26.))
                                        .px(px(6.))
                                        .rounded(px(look.r_sm + 1.))
                                        .when(is_open, |s| s.bg(look.picked).text_color(look.ink))
                                        .when(!is_open, |s| {
                                            s.text_color(look.text)
                                                .hover(|h| h.bg(look.fill).text_color(look.ink))
                                        })
                                        .cursor(CursorStyle::PointingHand)
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .text_size(px(12.5))
                                        .on_click(move |_, window, cx| {
                                            cx.stop_propagation();
                                            let next = st_call.update(cx, |s, cx| {
                                                let n = if s.open_call.as_ref() == Some(&cid) {
                                                    None
                                                } else {
                                                    Some(cid.clone())
                                                };
                                                s.open_call = n.clone();
                                                cx.notify();
                                                n
                                            });
                                            if let Some(cb) = &on_call {
                                                cb(next.as_deref(), window, cx);
                                            }
                                        })
                                        .child(
                                            svg()
                                                .path(icon_path)
                                                .size(px(12.))
                                                .flex_none()
                                                .text_color(look.muted),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .child(call.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .relative()
                                                .w(px(56.))
                                                .h(px(8.))
                                                .flex_none()
                                                .rounded(px(3.))
                                                .bg(look.track)
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .absolute()
                                                        .top_0()
                                                        .bottom_0()
                                                        .left(relative(left_pct))
                                                        .w(relative(width_pct))
                                                        .rounded(px(3.))
                                                        .bg(bar_bg)
                                                        .border_1()
                                                        .border_color(bar_edge),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .w(px(46.))
                                                .flex_none()
                                                .flex()
                                                .justify_end()
                                                .text_color(
                                                    if call.status == RunSpanStatus::Failed {
                                                        look.error_fg
                                                    } else {
                                                        look.muted
                                                    },
                                                )
                                                .child(took),
                                        ),
                                )
                                .when(is_open, |el| {
                                    let what = if call.kind == RunSpanKind::Tool {
                                        call.tool
                                            .clone()
                                            .or_else(|| call.detail.clone())
                                            .unwrap_or_else(|| "Tool".into())
                                    } else {
                                        call.model.clone().unwrap_or_else(|| "Model".into())
                                    };
                                    let state_txt = match call.status {
                                        RunSpanStatus::Failed => "Failed",
                                        RunSpanStatus::Running => "Running…",
                                        RunSpanStatus::Done => "Done",
                                        _ => "Queued",
                                    };
                                    el.child(
                                        div()
                                            .mt(px(2.))
                                            .mb(px(6.))
                                            .py(px(8.))
                                            .px(px(10.))
                                            .rounded(px((look.r_lg - 6.).max(4.)))
                                            .bg(look.fill)
                                            .flex()
                                            .flex_col()
                                            .gap(px(3.))
                                            .text_size(px(12.5))
                                            .line_height(px(18.))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_baseline()
                                                    .justify_between()
                                                    .gap(px(8.))
                                                    .child(
                                                        div()
                                                            .font_family(mono.clone())
                                                            .text_size(px(11.))
                                                            .text_color(look.muted)
                                                            .child(what),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(11.))
                                                            .when(
                                                                call.status
                                                                    == RunSpanStatus::Failed,
                                                                |s| {
                                                                    s.font_weight(
                                                                        FontWeight::MEDIUM,
                                                                    )
                                                                    .text_color(look.error_fg)
                                                                },
                                                            )
                                                            .when(
                                                                call.status
                                                                    != RunSpanStatus::Failed,
                                                                |s| s.text_color(look.muted),
                                                            )
                                                            .child(state_txt),
                                                    ),
                                            )
                                            .child(if let Some(err) = &call.error {
                                                div().text_color(look.error_fg).child(err.clone())
                                            } else {
                                                div().text_color(look.ink).child(
                                                    call.result.clone().unwrap_or_else(|| {
                                                        if call.status == RunSpanStatus::Running {
                                                            "Still running…".into()
                                                        } else {
                                                            "No output".into()
                                                        }
                                                    }),
                                                )
                                            })
                                            .when_some(call.args.clone(), |el, args| {
                                                el.child(
                                                    div()
                                                        .flex()
                                                        .items_baseline()
                                                        .gap(px(5.))
                                                        .overflow_hidden()
                                                        .whitespace_nowrap()
                                                        .child(
                                                            div()
                                                                .text_size(px(11.))
                                                                .text_color(look.faint)
                                                                .child(
                                                                    if call.kind
                                                                        == RunSpanKind::Tool
                                                                    {
                                                                        "Called with"
                                                                    } else {
                                                                        "Prompt"
                                                                    },
                                                                ),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .overflow_hidden()
                                                                .whitespace_nowrap()
                                                                .text_ellipsis()
                                                                .font_family(mono.clone())
                                                                .text_size(px(11.))
                                                                .text_color(look.muted)
                                                                .child(args),
                                                        ),
                                                )
                                            }),
                                    )
                                })
                        }))
                        .when(calls.len() > MAX_COLLAPSED_CALLS, |el| {
                            let label = if expanded_more {
                                "Show less".to_owned()
                            } else {
                                format!("+{} more", calls.len() - MAX_COLLAPSED_CALLS + 1)
                            };
                            el.child(
                                div()
                                    .id(SharedString::from(format!("{id_str}-more-{}", agent.id)))
                                    .h(px(24.))
                                    .px(px(6.))
                                    .flex()
                                    .items_center()
                                    .text_size(px(12.))
                                    .text_color(look.muted)
                                    .hover(|s| s.text_color(look.ink))
                                    .cursor(CursorStyle::PointingHand)
                                    .on_click(move |_, _, cx| {
                                        cx.stop_propagation();
                                        st_more.update(cx, |s, cx| {
                                            if let Some(p) = s
                                                .expanded_agents
                                                .iter()
                                                .position(|x| x == &aid_more)
                                            {
                                                s.expanded_agents.remove(p);
                                            } else {
                                                s.expanded_agents.push(aid_more.clone());
                                            }
                                            cx.notify();
                                        });
                                    })
                                    .child(label),
                            )
                        }),
                )
            } else {
                None
            };

            div()
                .id(SharedString::from(format!("{id_str}-agent-{}", agent.id)))
                .when_some(card_w, |s, w| s.w(px(w)))
                .when(card_w.is_none(), |s| s.w_full())
                .p(px(4.))
                .rounded(px(look.r_lg))
                .bg(look.tray)
                .when(dimmed, |s| s.opacity(0.4))
                .cursor(CursorStyle::PointingHand)
                .flex()
                .flex_col()
                .on_click(move |_, window, cx| {
                    let next = st_sel.update(cx, |s, cx| {
                        let n = if aid == rid || s.selected.as_ref() == Some(&aid) {
                            None
                        } else {
                            Some(aid.clone())
                        };
                        s.selected = n.clone();
                        cx.notify();
                        n
                    });
                    if let Some(cb) = &on_sel {
                        cb(next.as_deref(), window, cx);
                    }
                })
                .child(
                    div()
                        .p(px(10.))
                        .rounded(px((look.r_lg - 4.).max(6.)))
                        .bg(look.card)
                        .shadow(look.shadow_card.clone())
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .size(px(24.))
                                        .flex_none()
                                        .rounded(px(8.))
                                        .bg(look.card)
                                        .shadow(look.shadow_avatar.clone())
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(10.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(look.text)
                                        .child(initials(&agent.name)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .text_size(px(13.))
                                                .line_height(px(17.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(look.ink)
                                                .child(agent.name.clone()),
                                        )
                                        .when_some(agent.model.clone(), |el, m| {
                                            el.child(
                                                div()
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_ellipsis()
                                                    .text_size(px(11.5))
                                                    .line_height(px(15.))
                                                    .text_color(look.muted)
                                                    .child(m),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .h(px(20.))
                                        .pl(px(5.))
                                        .pr(px(7.))
                                        .rounded(px(999.))
                                        .bg(st_bg)
                                        .text_color(st_fg)
                                        .flex()
                                        .items_center()
                                        .gap(px(3.))
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(svg().path(st_icon).size(px(11.)).text_color(st_fg))
                                        .child(agent.status.label()),
                                ),
                        )
                        .when_some(agent.task.clone(), |el, task| {
                            el.child(
                                div()
                                    .text_size(px(12.5))
                                    .line_height(px(17.))
                                    .text_color(look.text)
                                    .child(task),
                            )
                        }),
                )
                .when_some(trace_el, |el, t| el.child(t))
                .child(
                    div()
                        .min_h(px(30.))
                        .pl(px(8.))
                        .pr(px(4.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .text_size(px(12.))
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(look.ink)
                                        .child(format_cost(branch_cost)),
                                )
                                .child(
                                    div()
                                        .text_color(look.muted)
                                        .child(format!(" · {elapsed_str}")),
                                ),
                        )
                        .when(!agent.sub_agents().is_empty(), |el| {
                            el.child(
                                div()
                                    .px(px(6.))
                                    .h(px(22.))
                                    .rounded(px(999.))
                                    .flex()
                                    .items_center()
                                    .gap(px(2.))
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.text)
                                    .child(agent.sub_agents().len().to_string())
                                    .child(
                                        svg()
                                            .path("icons/chevron-down.svg")
                                            .size(px(12.))
                                            .text_color(look.text),
                                    ),
                            )
                        }),
                )
                .into_any_element()
        };

        // Header bar (680px centered)
        let title_str = self
            .run
            .task
            .clone()
            .unwrap_or_else(|| self.run.name.clone());
        let header_bar = div()
            .w_full()
            .max_w(px(DETAILS_MAX_W))
            .mx_auto()
            .mb(px(18.))
            .px(px(4.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                svg()
                    .path("icons/sparkles.svg")
                    .size(px(14.))
                    .flex_none()
                    .text_color(look.accent),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.ink)
                    .child(title_str.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .text_size(px(12.5))
                    .text_color(look.muted)
                    .child(if all_agents.len() == 1 {
                        "1 agent".to_owned()
                    } else {
                        format!("{} agents", all_agents.len())
                    })
                    .when(running_agents > 0, |el| {
                        el.child(
                            div()
                                .text_color(look.brand_fg)
                                .child(format!("{running_agents} running")),
                        )
                    })
                    .when(waiting_agents > 0, |el| {
                        el.child(
                            div()
                                .h(px(24.))
                                .px(px(8.))
                                .rounded(px(999.))
                                .bg(look.warn_bg)
                                .text_color(look.warn_fg)
                                .font_weight(FontWeight::MEDIUM)
                                .flex()
                                .items_center()
                                .child(format!("{waiting_agents} needs you")),
                        )
                    })
                    .when(failed_agents > 0, |el| {
                        el.child(
                            div()
                                .h(px(24.))
                                .px(px(8.))
                                .rounded(px(999.))
                                .bg(look.error_bg)
                                .text_color(look.error_fg)
                                .font_weight(FontWeight::MEDIUM)
                                .flex()
                                .items_center()
                                .child(format!("{failed_agents} failed")),
                        )
                    })
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.ink)
                            .child(format_cost(total_cost)),
                    ),
            );

        // Top 6-metric summary card (680px centered)
        let metrics = [
            ("Duration", m_duration, false),
            ("Cost", m_cost, false),
            ("Tokens", m_tokens, false),
            ("Model calls", m_llms, false),
            ("Tool calls", m_tools, false),
            ("Errors", m_errors, err_count > 0),
        ];

        let render_metric_row = |slice: &[(&'static str, String, bool)]| {
            div()
                .w_full()
                .flex()
                .gap(px(24.))
                .children(slice.iter().map(|(label, val, bad)| {
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .text_color(look.muted)
                                .child(*label),
                        )
                        .child(
                            div()
                                .text_size(px(14.))
                                .line_height(px(20.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if *bad { look.error_fg } else { look.ink })
                                .child(val.clone()),
                        )
                }))
        };

        let metrics_card = div()
            .w_full()
            .max_w(px(DETAILS_MAX_W))
            .mx_auto()
            .mb(px(24.))
            .p(px(4.))
            .rounded(px(look.r_lg))
            .bg(look.tray)
            .child(
                div()
                    .py(px(12.))
                    .px(px(18.))
                    .rounded(px((look.r_lg - 4.).max(6.)))
                    .bg(look.card)
                    .shadow(look.shadow_card.clone())
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .when(!narrow, |el| el.child(render_metric_row(&metrics)))
                    .when(narrow, |el| {
                        el.child(render_metric_row(&metrics[0..3]))
                            .child(render_metric_row(&metrics[3..6]))
                    }),
            );

        // Tree area
        let sub_agents = self.run.sub_agents();
        let sub_count = sub_agents.len();
        let link_color = look.link;
        let dot_fill = look.dot_fill;

        let tree_el: AnyElement = if narrow {
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(render_agent_card(&self.run, None))
                .when_some(self.supervisor.as_ref(), |el, sup| {
                    el.child(div().pl(px(20.)).child(render_agent_card(sup, None)))
                })
                .when(!sub_agents.is_empty(), |el| {
                    el.child(
                        div()
                            .pl(px(20.))
                            .flex()
                            .flex_col()
                            .gap(px(12.))
                            .children(sub_agents.iter().map(|a| render_agent_card(a, None))),
                    )
                })
                .into_any_element()
        } else {
            let root_row = if let Some(sup) = &self.supervisor {
                let dash_col = look.link;
                div()
                    .w_full()
                    .flex()
                    .items_start()
                    .justify_center()
                    .child(div().w(px(CARD_W + BESIDE_GAP_X)))
                    .child(render_agent_card(&self.run, Some(CARD_W)))
                    .child(
                        div()
                            .w(px(BESIDE_GAP_X))
                            .h(px(64.))
                            .flex()
                            .items_center()
                            .child(
                                canvas(
                                    |b, _, _| b,
                                    move |b: Bounds<Pixels>, _, win, _| {
                                        let y =
                                            f32::from(b.origin.y) + f32::from(b.size.height) * 0.5;
                                        let mut x = f32::from(b.origin.x) + 2.0;
                                        let end =
                                            f32::from(b.origin.x) + f32::from(b.size.width) - 2.0;
                                        while x < end {
                                            let seg_end = (x + 4.0).min(end);
                                            let mut pb = PathBuilder::stroke(px(1.75));
                                            pb.move_to(point(px(x), px(y)));
                                            pb.line_to(point(px(seg_end), px(y)));
                                            if let Ok(path) = pb.build() {
                                                win.paint_path(path, dash_col);
                                            }
                                            x += 8.0;
                                        }
                                    },
                                )
                                .size_full(),
                            ),
                    )
                    .child(render_agent_card(sup, Some(CARD_W)))
                    .into_any_element()
            } else {
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(render_agent_card(&self.run, Some(CARD_W)))
                    .into_any_element()
            };

            let connector_bar = if sub_count > 0 {
                let total_row_w = sub_count as f32 * CARD_W + (sub_count - 1) as f32 * COL_GAP_X;
                Some(
                    div().w(px(total_row_w)).h(px(LEVEL_GAP_Y)).mx_auto().child(
                        canvas(
                            |b, _, _| b,
                            move |b: Bounds<Pixels>, _, win, _| {
                                let ox = f32::from(b.origin.x);
                                let oy = f32::from(b.origin.y);
                                let w = f32::from(b.size.width);
                                let h = f32::from(b.size.height);
                                let mid_x = ox + w * 0.5;
                                let mid_y = oy + h * 0.5;

                                // Vertical stem from root center to mid_y
                                let mut stem = PathBuilder::stroke(px(1.75));
                                stem.move_to(point(px(mid_x), px(oy)));
                                stem.line_to(point(px(mid_x), px(mid_y)));
                                if let Ok(p) = stem.build() {
                                    win.paint_path(p, link_color);
                                }

                                // Horizontal bus + vertical drops to each child center
                                for i in 0..sub_count {
                                    let cx = ox + i as f32 * (CARD_W + COL_GAP_X) + CARD_W * 0.5;
                                    let mut pb = PathBuilder::stroke(px(1.75));
                                    pb.move_to(point(px(mid_x), px(mid_y)));
                                    pb.line_to(point(px(cx), px(mid_y)));
                                    pb.line_to(point(px(cx), px(oy + h)));
                                    if let Ok(p) = pb.build() {
                                        win.paint_path(p, link_color);
                                    }
                                }

                                // Joint dot at root bottom center (ring + fill)
                                let dot_center = point(px(mid_x), px(oy + 1.0));
                                crate::paint::paint_circle(dot_center, px(4.0), link_color, win);
                                crate::paint::paint_circle(dot_center, px(2.4), dot_fill, win);
                            },
                        )
                        .size_full(),
                    ),
                )
            } else {
                None
            };

            div()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .child(root_row)
                .when_some(connector_bar, |el, bar| el.child(bar))
                .when(sub_count > 0, |el| {
                    el.child(
                        div()
                            .w_full()
                            .flex()
                            .items_start()
                            .justify_center()
                            .gap(px(COL_GAP_X))
                            .children(
                                sub_agents
                                    .iter()
                                    .map(|a| render_agent_card(a, Some(CARD_W))),
                            ),
                    )
                })
                .into_any_element()
        };

        let root = div()
            .id(self.id)
            .when_some(self.width, |s, w| s.w(w))
            .when(self.width.is_none(), |s| s.w_full())
            .py(px(4.))
            .font_family(font_family)
            .text_color(look.ink)
            .flex()
            .flex_col()
            .child(header_bar)
            .child(metrics_card)
            .child(tree_el);

        A11yLabel::with_role(root, Role::Region, Some(format!("Run: {title_str}").into()))
    }
}
