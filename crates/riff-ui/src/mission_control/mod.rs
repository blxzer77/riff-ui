//! riff-uiux `MissionControl`: all agents at a glance — activity recap curve
//! on top, parallel agent fleet in the middle, needs-you inbox on the side,
//! driven by one shared status filter (`All`, `Running`, `Needs you`, `Failed`).

pub(crate) mod style;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, CursorStyle, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px,
};

use crate::a11y::A11yLabel;

use crate::agent_fleet::{AgentFleet, AgentFleetPin, FleetAgent, FleetResolveAction, FleetStatus};
use crate::agent_inbox::{
    AgentInbox, AgentInboxLane, AgentInboxPin, AgentInboxView, AgentTask, AgentTaskStatus,
};
use crate::agent_lanes::{LaneLogo, LaneTaskStatus, LaneToolIcon};
use crate::agent_recap::{AgentRecap, AgentRecapPin, RecapEvent, RecapEventKind, RecapLogo};
use crate::theme::RiffTheme;
use style::{FLEET_COL_W, GAP, Look, STACK_BP};

/// Status filter shared across recap, fleet/lanes, and inbox.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum MissionFilter {
    #[default]
    All,
    Running,
    Waiting,
    Failed,
}

impl MissionFilter {
    pub const ALL: [Self; 4] = [Self::All, Self::Running, Self::Waiting, Self::Failed];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Running => "Running",
            Self::Waiting => "Needs you",
            Self::Failed => "Failed",
        }
    }

    pub fn matches(self, status: FleetStatus) -> bool {
        match self {
            Self::All => true,
            Self::Running => status == FleetStatus::Running,
            Self::Waiting => matches!(status, FleetStatus::Waiting | FleetStatus::Failed),
            Self::Failed => status == FleetStatus::Failed,
        }
    }
}

/// Optional timeline task attached to a [`MissionAgent`] (used by `MissionTimeline`).
#[derive(Clone, Debug)]
pub struct MissionTask {
    pub id: SharedString,
    pub title: SharedString,
    pub status: LaneTaskStatus,
    pub start: i64,
    pub end: Option<i64>,
    pub tools: Vec<LaneToolIcon>,
}

impl MissionTask {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        status: LaneTaskStatus,
        start: i64,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            status,
            start,
            end: None,
            tools: Vec::new(),
        }
    }

    pub fn end(mut self, end: i64) -> Self {
        self.end = Some(end);
        self
    }

    pub fn tools(mut self, tools: impl IntoIterator<Item = LaneToolIcon>) -> Self {
        self.tools = tools.into_iter().collect();
        self
    }
}

/// One agent (and optional sub-agents) managed by [`MissionControl`] and
/// [`crate::mission_timeline::MissionTimeline`].
#[derive(Clone, Debug)]
pub struct MissionAgent {
    pub id: SharedString,
    pub name: SharedString,
    pub model: Option<SharedString>,
    pub avatar: Option<LaneLogo>,
    pub status: FleetStatus,
    pub task: SharedString,
    pub ask: Option<SharedString>,
    pub error: Option<SharedString>,
    pub cost: Option<f64>,
    pub started: Option<i64>,
    pub ended: Option<i64>,
    pub tasks: Vec<MissionTask>,
    pub children: Vec<MissionAgent>,
}

impl MissionAgent {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        task: impl Into<SharedString>,
        status: FleetStatus,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            model: None,
            avatar: None,
            status,
            task: task.into(),
            ask: None,
            error: None,
            cost: None,
            started: None,
            ended: None,
            tasks: Vec::new(),
            children: Vec::new(),
        }
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    pub fn avatar(mut self, logo: LaneLogo) -> Self {
        self.avatar = Some(logo);
        self
    }

    pub fn ask(mut self, ask: impl Into<SharedString>) -> Self {
        self.ask = Some(ask.into());
        self
    }

    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.error = Some(error.into());
        self
    }

    pub fn cost(mut self, cost: f64) -> Self {
        self.cost = Some(cost);
        self
    }

    pub fn started(mut self, ts: i64) -> Self {
        self.started = Some(ts);
        self
    }

    pub fn ended(mut self, ts: i64) -> Self {
        self.ended = Some(ts);
        self
    }

    pub fn tasks(mut self, tasks: Vec<MissionTask>) -> Self {
        self.tasks = tasks;
        self
    }

    pub fn children(mut self, children: Vec<MissionAgent>) -> Self {
        self.children = children;
        self
    }
}

/// Activity event associated with a [`MissionAgent`].
#[derive(Clone, Debug)]
pub struct MissionEvent {
    pub id: SharedString,
    pub agent: SharedString,
    pub at: i64,
    pub kind: RecapEventKind,
    pub title: SharedString,
    pub detail: Option<SharedString>,
    pub logo: Option<RecapLogo>,
    pub count: Option<u64>,
}

impl MissionEvent {
    pub fn new(
        id: impl Into<SharedString>,
        agent: impl Into<SharedString>,
        at: i64,
        kind: RecapEventKind,
        title: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            agent: agent.into(),
            at,
            kind,
            title: title.into(),
            detail: None,
            logo: None,
            count: None,
        }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn logo(mut self, logo: RecapLogo) -> Self {
        self.logo = Some(logo);
        self
    }

    pub fn count(mut self, count: u64) -> Self {
        self.count = Some(count);
        self
    }
}

#[derive(Clone, Copy)]
pub(crate) struct StatusOverride {
    pub from: FleetStatus,
    pub to: FleetStatus,
}

#[derive(Default)]
pub(crate) struct MissionState {
    pub initialized: bool,
    pub filter: MissionFilter,
    pub overrides: HashMap<SharedString, StatusOverride>,
}

pub(crate) fn apply_override(
    agent: &MissionAgent,
    overrides: &HashMap<SharedString, StatusOverride>,
) -> MissionAgent {
    let status = overrides
        .get(&agent.id)
        .filter(|ov| ov.from == agent.status)
        .map_or(agent.status, |ov| ov.to);
    let changed = status != agent.status;
    let tasks = if changed {
        agent
            .tasks
            .iter()
            .map(|t| {
                if matches!(t.status, LaneTaskStatus::Waiting | LaneTaskStatus::Failed) {
                    let next = match status {
                        FleetStatus::Done => LaneTaskStatus::Done,
                        FleetStatus::Failed => LaneTaskStatus::Failed,
                        _ => LaneTaskStatus::Running,
                    };
                    MissionTask {
                        status: next,
                        end: if status == FleetStatus::Running {
                            None
                        } else {
                            t.end
                        },
                        ..t.clone()
                    }
                } else {
                    t.clone()
                }
            })
            .collect()
    } else {
        agent.tasks.clone()
    };
    MissionAgent {
        status,
        ask: if status == FleetStatus::Waiting {
            agent.ask.clone()
        } else {
            None
        },
        error: if status == FleetStatus::Failed {
            if changed {
                Some("You rejected the request".into())
            } else {
                agent.error.clone()
            }
        } else {
            None
        },
        tasks,
        children: agent
            .children
            .iter()
            .map(|c| apply_override(c, overrides))
            .collect(),
        ..agent.clone()
    }
}

pub(crate) fn flatten_agents<'a>(agents: &'a [MissionAgent], out: &mut Vec<&'a MissionAgent>) {
    for a in agents {
        out.push(a);
        flatten_agents(&a.children, out);
    }
}

pub(crate) fn prune_agent(agent: &MissionAgent, filter: MissionFilter) -> Option<MissionAgent> {
    let kids: Vec<MissionAgent> = agent
        .children
        .iter()
        .filter_map(|c| prune_agent(c, filter))
        .collect();
    if filter.matches(agent.status) || !kids.is_empty() {
        Some(MissionAgent {
            children: kids,
            ..agent.clone()
        })
    } else {
        None
    }
}

pub(crate) fn filter_events(
    events: &[MissionEvent],
    visible_ids: &HashSet<SharedString>,
    resolved_ids: &HashSet<SharedString>,
) -> Vec<RecapEvent> {
    events
        .iter()
        .filter(|e| visible_ids.contains(&e.agent))
        .map(|e| {
            let kind = if resolved_ids.contains(&e.agent)
                && matches!(e.kind, RecapEventKind::Needs | RecapEventKind::Failed)
            {
                RecapEventKind::Done
            } else {
                e.kind
            };
            let mut ev = RecapEvent::new(e.id.clone(), e.at, kind, e.title.clone());
            if let Some(d) = &e.detail {
                ev = ev.detail(d.clone());
            }
            if let Some(l) = e.logo {
                ev = ev.logo(l);
            }
            if let Some(c) = e.count {
                ev = ev.count(c);
            }
            ev
        })
        .collect()
}

pub(crate) fn inbox_tasks_from_agents(
    flat: &[&MissionAgent],
    visible_ids: &HashSet<SharedString>,
    now: i64,
) -> Vec<AgentTask> {
    flat.iter()
        .filter(|a| {
            visible_ids.contains(&a.id)
                && matches!(a.status, FleetStatus::Waiting | FleetStatus::Failed)
        })
        .map(|a| {
            let status = if a.status == FleetStatus::Waiting {
                AgentTaskStatus::Waiting
            } else {
                AgentTaskStatus::Failed
            };
            let agent_line = if a.status == FleetStatus::Waiting {
                format!("Asked by {}", a.name)
            } else {
                format!("Stopped in {}", a.name)
            };
            let mut task = AgentTask::new(a.id.clone(), a.task.clone(), agent_line, status);
            if let Some(desc) = a.ask.as_ref().or(a.error.as_ref()) {
                task = task.description(desc.clone());
            }
            if let Some(started) = a.started {
                let elapsed = (now - started).max(0) as u64;
                task = task.elapsed_ms(elapsed);
            }
            task
        })
        .collect()
}

pub(crate) type FilterCallback = Rc<dyn Fn(MissionFilter, &mut Window, &mut App)>;

pub(crate) fn render_mission_bar(
    id_prefix: &str,
    title: &str,
    active: MissionFilter,
    counts: [usize; 4],
    look: &Look,
    on_pick: FilterCallback,
) -> AnyElement {
    div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(
            div()
                .flex_1()
                .min_w(px(160.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(15.))
                .line_height(px(22.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.ink)
                .child(title.to_owned()),
        )
        .child(
            div()
                .p(px(3.))
                .rounded(px(999.))
                .bg(look.track)
                .flex()
                .items_center()
                .gap(px(2.))
                .children(MissionFilter::ALL.into_iter().enumerate().map(|(idx, f)| {
                    let count = counts[idx];
                    let checked = active == f;
                    let disabled = count == 0 && f != MissionFilter::All;
                    let cb = on_pick.clone();
                    div()
                        .id((SharedString::from(format!("{id_prefix}-flt")), idx))
                        .h(px(28.))
                        .px(px(12.))
                        .rounded(px(999.))
                        .when(checked, |s| {
                            s.bg(look.card)
                                .text_color(look.ink)
                                .shadow(look.chip_shadow.clone())
                        })
                        .when(!checked, |s| s.text_color(look.text))
                        .when(disabled, |s| s.opacity(0.45))
                        .when(!disabled, |s| s.cursor(CursorStyle::PointingHand))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .when(!disabled, |el| {
                            el.on_click(move |_, window, cx| cb(f, window, cx))
                        })
                        .child(f.label())
                        .child(div().text_color(look.muted).child(count.to_string()))
                })),
        )
        .into_any_element()
}

fn to_fleet_agent(agent: &MissionAgent) -> FleetAgent {
    let mut fa = FleetAgent::new(
        agent.id.clone(),
        agent.name.clone(),
        agent.task.clone(),
        agent.status,
    );
    if let Some(m) = &agent.model {
        fa = fa.model(m.clone());
    }
    if let Some(c) = agent.cost {
        fa = fa.cost(c);
    }
    if let Some(s) = agent.started {
        fa = fa.started(s);
    }
    if let Some(e) = agent.ended {
        fa = fa.ended(e);
    }
    if let Some(ask) = &agent.ask {
        fa = fa.ask(ask.clone());
    }
    if let Some(err) = &agent.error {
        fa = fa.error(err.clone());
    }
    if !agent.children.is_empty() {
        fa = fa.children(agent.children.iter().map(to_fleet_agent));
    }
    fa
}

/// A riff-uiux `MissionControl`.
#[derive(IntoElement)]
pub struct MissionControl {
    id: ElementId,
    agents: Vec<MissionAgent>,
    events: Vec<MissionEvent>,
    since: i64,
    now: i64,
    filter: Option<MissionFilter>,
    default_filter: MissionFilter,
    title: SharedString,
    width: Option<Pixels>,
    freeze: Option<Duration>,
    on_filter_change: Option<FilterCallback>,
}

impl MissionControl {
    pub fn new(
        id: impl Into<ElementId>,
        agents: Vec<MissionAgent>,
        events: Vec<MissionEvent>,
        since: i64,
        now: i64,
    ) -> Self {
        Self {
            id: id.into(),
            agents,
            events,
            since,
            now,
            filter: None,
            default_filter: MissionFilter::All,
            title: "Mission control".into(),
            width: None,
            freeze: None,
            on_filter_change: None,
        }
    }

    pub fn filter(mut self, filter: MissionFilter) -> Self {
        self.filter = Some(filter);
        self
    }

    pub fn default_filter(mut self, filter: MissionFilter) -> Self {
        self.default_filter = filter;
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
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

    pub fn on_filter_change(
        mut self,
        f: impl Fn(MissionFilter, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_filter_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for MissionControl {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let look = Look::from_theme(theme);
        let font_family = theme.font_family.clone();
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| MissionState::default());

        let init_filter = self.default_filter;
        state.update(cx, |st, _| {
            if !st.initialized {
                st.initialized = true;
                st.filter = init_filter;
            }
        });

        let snap = state.read(cx);
        let active_filter = self.filter.unwrap_or(snap.filter);
        let overrides = snap.overrides.clone();

        let effective_agents: Vec<MissionAgent> = self
            .agents
            .iter()
            .map(|a| apply_override(a, &overrides))
            .collect();

        let mut flat = Vec::new();
        flatten_agents(&effective_agents, &mut flat);

        let counts = [
            flat.iter()
                .filter(|a| MissionFilter::All.matches(a.status))
                .count(),
            flat.iter()
                .filter(|a| MissionFilter::Running.matches(a.status))
                .count(),
            flat.iter()
                .filter(|a| MissionFilter::Waiting.matches(a.status))
                .count(),
            flat.iter()
                .filter(|a| MissionFilter::Failed.matches(a.status))
                .count(),
        ];

        let pruned: Vec<MissionAgent> = effective_agents
            .iter()
            .filter_map(|a| prune_agent(a, active_filter))
            .collect();
        let mut pruned_flat = Vec::new();
        flatten_agents(&pruned, &mut pruned_flat);
        let visible_ids: HashSet<SharedString> = pruned_flat
            .iter()
            .filter(|a| active_filter.matches(a.status))
            .map(|a| a.id.clone())
            .collect();

        let resolved_ids: HashSet<SharedString> = overrides
            .keys()
            .filter(|id| {
                flat.iter().any(|a| {
                    &a.id == *id && !matches!(a.status, FleetStatus::Waiting | FleetStatus::Failed)
                })
            })
            .cloned()
            .collect();

        let recap_events = filter_events(&self.events, &visible_ids, &resolved_ids);
        let inbox_tasks = inbox_tasks_from_agents(&flat, &visible_ids, self.now);
        let fleet_agents: Vec<FleetAgent> = pruned.iter().map(to_fleet_agent).collect();

        let total_w = self.width.map(f32::from).unwrap_or(1060.);
        let stacked = total_w <= STACK_BP;
        let fleet_w = if stacked {
            total_w - 32.
        } else {
            FLEET_COL_W.min(total_w - 320. - GAP) - 32.
        };
        let side_w = if stacked {
            total_w
        } else {
            (total_w - FLEET_COL_W.min(total_w - 320. - GAP) - GAP).max(280.)
        };

        let st_pick = state.clone();
        let on_filter = self.on_filter_change.clone();
        let bar = render_mission_bar(
            &id_str,
            &self.title,
            active_filter,
            counts,
            &look,
            Rc::new(move |f, window, cx| {
                st_pick.update(cx, |st, cx| {
                    st.filter = f;
                    cx.notify();
                });
                if let Some(cb) = &on_filter {
                    cb(f, window, cx);
                }
            }),
        );

        let mut recap = AgentRecap::new(
            SharedString::from(format!("{id_str}-recap")),
            self.since,
            self.now,
            recap_events,
        )
        .board(false)
        .title("Since you looked")
        .replay(0)
        .w(px(total_w));
        if let Some(at) = self.freeze {
            recap = recap.pin(AgentRecapPin {
                freeze: Some(at),
                ..Default::default()
            });
        }

        let st_resolve = state.clone();
        let mut fleet =
            AgentFleet::new(SharedString::from(format!("{id_str}-fleet")), fleet_agents)
                .now(self.now)
                .title("Agents")
                .width(px(fleet_w.max(280.)))
                .on_resolve(move |agent, action, _, cx| {
                    let to = match action {
                        FleetResolveAction::Approve | FleetResolveAction::Retry => {
                            FleetStatus::Running
                        }
                        FleetResolveAction::Reject => FleetStatus::Failed,
                        FleetResolveAction::Dismiss => FleetStatus::Done,
                    };
                    st_resolve.update(cx, |st, cx| {
                        st.overrides.insert(
                            agent.id.clone(),
                            StatusOverride {
                                from: agent.status,
                                to,
                            },
                        );
                        cx.notify();
                    });
                });
        if let Some(at) = self.freeze {
            fleet = fleet.pin(AgentFleetPin {
                freeze: Some(at),
                ..Default::default()
            });
        }

        let st_app = state.clone();
        let st_rej = state.clone();
        let st_ret = state.clone();
        let mut inbox = AgentInbox::new(SharedString::from(format!("{id_str}-inbox")), inbox_tasks)
            .view(AgentInboxView::List)
            .lanes([AgentInboxLane::Needs])
            .hide_bar(true)
            .title("Inbox")
            .w(px(side_w))
            .on_approve(move |t, _, cx| {
                st_app.update(cx, |st, cx| {
                    st.overrides.insert(
                        t.id.clone(),
                        StatusOverride {
                            from: FleetStatus::Waiting,
                            to: FleetStatus::Running,
                        },
                    );
                    cx.notify();
                });
            })
            .on_reject(move |t, _, cx| {
                st_rej.update(cx, |st, cx| {
                    st.overrides.insert(
                        t.id.clone(),
                        StatusOverride {
                            from: FleetStatus::Waiting,
                            to: FleetStatus::Failed,
                        },
                    );
                    cx.notify();
                });
            })
            .on_retry(move |t, _, cx| {
                st_ret.update(cx, |st, cx| {
                    st.overrides.insert(
                        t.id.clone(),
                        StatusOverride {
                            from: FleetStatus::Failed,
                            to: FleetStatus::Running,
                        },
                    );
                    cx.notify();
                });
            });
        if let Some(at) = self.freeze {
            inbox = inbox.pin(AgentInboxPin {
                freeze: Some(at),
                ..Default::default()
            });
        }

        let grid = div()
            .w_full()
            .flex()
            .when(stacked, |s| s.flex_col())
            .when(!stacked, |s| s.flex_row().items_stretch())
            .gap(px(GAP))
            .child(
                div()
                    .when(!stacked, |s| s.w(px(fleet_w + 32.)).flex_none())
                    .when(stacked, |s| s.w_full())
                    .p(px(16.))
                    .rounded(px(look.r_lg))
                    .bg(look.panel)
                    .shadow(look.stroke.clone())
                    .child(fleet),
            )
            .child(
                div()
                    .when(!stacked, |s| s.flex_1().min_w_0())
                    .when(stacked, |s| s.w_full())
                    .child(inbox),
            );

        let root = div()
            .id(self.id)
            .when_some(self.width, |s, w| s.w(w))
            .when(self.width.is_none(), |s| s.w_full())
            .font_family(font_family)
            .text_color(look.ink)
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(bar)
            .child(recap)
            .child(grid);

        A11yLabel::with_role(root, Role::Region, Some(self.title))
    }
}
