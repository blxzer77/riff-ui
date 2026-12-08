//! riff-uiux `MissionTimeline`: all agents on one shared clock — activity
//! recap curve on top, per-agent timeline lanes in the middle, needs-you inbox
//! on the side, and one shared status filter (`All`, `Running`, `Needs you`,
//! `Failed`).

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce,
    Role, SharedString, Styled as _, Window, div, px,
};

use crate::a11y::A11yLabel;

use crate::agent_fleet::FleetStatus;
use crate::agent_inbox::{AgentInbox, AgentInboxLane, AgentInboxPin, AgentInboxView};
use crate::agent_lanes::{AgentLanes, AgentLanesPin, LaneAgent, LaneTask, LaneTaskStatus};
use crate::agent_recap::{AgentRecap, AgentRecapPin};
use crate::mission_control::style::{GAP, Look, STACK_BP, TIMELINE_SIDE_W};
use crate::mission_control::{
    MissionState, StatusOverride, apply_override, filter_events, flatten_agents,
    inbox_tasks_from_agents, prune_agent, render_mission_bar,
};
use crate::theme::RiffTheme;

pub use crate::mission_control::{MissionAgent, MissionEvent, MissionFilter, MissionTask};

const DEFAULT_SPAN_MS: u64 = 30 * 60_000;

/// A riff-uiux `MissionTimeline`.
#[derive(IntoElement)]
pub struct MissionTimeline {
    id: ElementId,
    agents: Vec<MissionAgent>,
    events: Vec<MissionEvent>,
    since: i64,
    now: i64,
    span_ms: u64,
    filter: Option<MissionFilter>,
    default_filter: MissionFilter,
    title: SharedString,
    width: Option<Pixels>,
    freeze: Option<Duration>,
    on_filter_change: Option<crate::mission_control::FilterCallback>,
}

impl MissionTimeline {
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
            span_ms: DEFAULT_SPAN_MS,
            filter: None,
            default_filter: MissionFilter::All,
            title: "Mission timeline".into(),
            width: None,
            freeze: None,
            on_filter_change: None,
        }
    }

    pub fn span_ms(mut self, span_ms: u64) -> Self {
        self.span_ms = span_ms.max(60_000);
        self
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

impl RenderOnce for MissionTimeline {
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

        let lane_agents_src: Vec<&MissionAgent> = pruned_flat
            .iter()
            .copied()
            .filter(|a| visible_ids.contains(&a.id))
            .collect();

        let lane_agents: Vec<LaneAgent> = lane_agents_src
            .iter()
            .map(|a| {
                let mut la = LaneAgent::new(a.id.clone(), a.name.clone());
                if let Some(m) = &a.model {
                    la = la.model(m.clone());
                }
                if let Some(av) = a.avatar {
                    la = la.avatar(av);
                }
                la
            })
            .collect();

        let lane_tasks: Vec<LaneTask> = lane_agents_src
            .iter()
            .flat_map(|a| {
                a.tasks.iter().map(move |t| {
                    let mut lt = LaneTask::new(
                        t.id.clone(),
                        a.id.clone(),
                        t.title.clone(),
                        t.status,
                        t.start,
                    );
                    if let Some(end) = t.end {
                        lt = lt.end(end);
                    }
                    if !t.tools.is_empty() {
                        lt = lt.tools(t.tools.clone());
                    }
                    if t.status == LaneTaskStatus::Waiting
                        && let Some(ask) = &a.ask
                    {
                        lt = lt.ask(ask.clone());
                    }
                    lt
                })
            })
            .collect();

        let total_w = self.width.map(f32::from).unwrap_or(1060.);
        let stacked = total_w <= STACK_BP;
        let side_w = if stacked { total_w } else { TIMELINE_SIDE_W };
        let lanes_w = if stacked {
            total_w
        } else {
            (total_w - TIMELINE_SIDE_W - GAP).max(320.)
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

        let st_l_app = state.clone();
        let st_l_rej = state.clone();
        let mut lanes = AgentLanes::new(
            SharedString::from(format!("{id_str}-lanes")),
            lane_agents,
            lane_tasks,
        )
        .span_ms(self.span_ms)
        .now_ms(self.now)
        .title("Agents")
        .w(px(lanes_w))
        .on_approve(move |t, _, cx| {
            st_l_app.update(cx, |st, cx| {
                st.overrides.insert(
                    t.agent_id.clone(),
                    StatusOverride {
                        from: FleetStatus::Waiting,
                        to: FleetStatus::Running,
                    },
                );
                cx.notify();
            });
        })
        .on_reject(move |t, _, cx| {
            st_l_rej.update(cx, |st, cx| {
                st.overrides.insert(
                    t.agent_id.clone(),
                    StatusOverride {
                        from: FleetStatus::Waiting,
                        to: FleetStatus::Failed,
                    },
                );
                cx.notify();
            });
        });
        if let Some(at) = self.freeze {
            lanes = lanes.pin(AgentLanesPin {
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
                    .when(!stacked, |s| s.flex_1().min_w_0())
                    .when(stacked, |s| s.w_full())
                    .child(lanes),
            )
            .child(
                div()
                    .when(!stacked, |s| s.w(px(TIMELINE_SIDE_W)).flex_none())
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
