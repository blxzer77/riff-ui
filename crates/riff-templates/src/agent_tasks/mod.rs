//! `agent-tasks` — Agent / Tasks project-grouped work list screen.
//!
//! Matches upstream `AgentTasks`: `Active` / `Done` tabs, project-grouped task
//! rows (`Northwind`, `Platform`, `Evalkit`) with progress rings, status text,
//! amber `Needs you` pills, and a right-side task inspector with pending
//! decision callout (`Decide`), steps checklist, history, and artifact chips.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, CursorStyle, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, svg,
};
use riff_ui::button::{Button, ButtonIcon, ButtonSize, ButtonVariant};
use riff_ui::empty_state::EmptyState;
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::agent_shared::{hex, kv_row, rgba};
use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellGroup, ShellLayout, ShellNavItem};

struct TaskSeed {
    id: &'static str,
    project: &'static str,
    title: &'static str,
    status_text: &'static str,
    needs_you: bool,
    updated: &'static str,
    done: bool,
    progress_label: &'static str,
    ring_color: u32,
    goal: &'static str,
    started: &'static str,
    decision: Option<&'static str>,
    steps: &'static [(&'static str, &'static str)],
    history: &'static [&'static str],
    artifacts: &'static [(&'static str, &'static str, u32)],
}

const TASKS: &[TaskSeed] = &[
    TaskSeed {
        id: "ingest",
        project: "Northwind",
        title: "Ingest pipeline",
        status_text: "Picking a queue",
        needs_you: true,
        updated: "4m",
        done: false,
        progress_label: "Picking a queue  2/4",
        ring_color: 0xd97706,
        goal: "Take in Northwind's order events and keep a day of them to replay after a bad deploy.",
        started: "Mon, Nov 3",
        decision: Some("Which queue should the ingest service use?"),
        steps: &[
            ("Draft the event schema", "done"),
            ("Load test at 20k a minute", "done"),
            ("Pick a queue", "you"),
            ("Deploy to staging", "later"),
        ],
        history: &[
            "Asked you which queue to use",
            "Load test passed at 20k events a minute",
            "Wrote the design doc and the event schema",
        ],
        artifacts: &[
            ("ingest-design.md", "icons/file-text.svg", 0x2563eb),
            ("load-test-results.csv", "icons/table.svg", 0x16a34a),
            ("event-schema.json", "icons/code.svg", 0xd97706),
            ("staging", "icons/folder.svg", 0xf59e0b),
        ],
    },
    TaskSeed {
        id: "dashboard",
        project: "Northwind",
        title: "Client dashboard",
        status_text: "Choosing an empty state",
        needs_you: true,
        updated: "18m",
        done: false,
        progress_label: "Choosing an empty state  1/3",
        ring_color: 0xd97706,
        goal: "A usage dashboard Northwind's team opens every morning.",
        started: "Tue, Oct 28",
        decision: Some("Which empty state for the dashboard?"),
        steps: &[
            ("Usage page", "done"),
            ("Empty state", "you"),
            ("Alerts page", "later"),
        ],
        history: &[
            "Drew three empty states for you to pick from",
            "Usage page shipped with daily bars",
        ],
        artifacts: &[
            ("dashboard-spec.md", "icons/file-text.svg", 0x2563eb),
            ("usage-sample.csv", "icons/table.svg", 0x16a34a),
        ],
    },
    TaskSeed {
        id: "weekly",
        project: "Northwind",
        title: "Weekly update",
        status_text: "Ready to send",
        needs_you: true,
        updated: "42m",
        done: false,
        progress_label: "Ready to send  2/3",
        ring_color: 0x10b981,
        goal: "Compile week 46 progress for Priya Shah and highlight the v1 cutoff date.",
        started: "Fri, Nov 14",
        decision: Some("Send the weekly update to Northwind?"),
        steps: &[
            ("Collect shipped items", "done"),
            ("Draft email in Brand voice", "done"),
            ("Approve & send", "you"),
        ],
        history: &["Waiting on approval before sending to priya.shah@northwind.com"],
        artifacts: &[("week-46-draft.md", "icons/file-text.svg", 0x2563eb)],
    },
    TaskSeed {
        id: "onboarding",
        project: "Northwind",
        title: "Onboarding emails",
        status_text: "Writing the draft",
        needs_you: false,
        updated: "12m",
        done: false,
        progress_label: "Writing the draft  1/3",
        ring_color: 0xd97706,
        goal: "Three welcome emails in British English for new Northwind seats.",
        started: "Thu, Nov 13",
        decision: None,
        steps: &[
            ("Outline 3 emails", "done"),
            ("Draft copy", "you"),
            ("Send to Priya for review", "later"),
        ],
        history: &["Applied British spelling memory to email #2"],
        artifacts: &[("onboarding-copy.md", "icons/file-text.svg", 0x2563eb)],
    },
    TaskSeed {
        id: "webhooks",
        project: "Platform",
        title: "Billing webhooks",
        status_text: "Deploying to staging",
        needs_you: false,
        updated: "6m",
        done: false,
        progress_label: "Deploying to staging  3/4",
        ring_color: 0x10b981,
        goal: "Add exponential backoff for failed Stripe webhook deliveries.",
        started: "Wed, Nov 12",
        decision: None,
        steps: &[
            ("Reproduce retry storm", "done"),
            ("Implement backoff queue", "done"),
            ("Run 48 tests", "done"),
            ("Deploy to staging", "you"),
        ],
        history: &["Posted staging link in #platform"],
        artifacts: &[("pr-482.diff", "icons/code.svg", 0x6366f1)],
    },
    TaskSeed {
        id: "api",
        project: "Platform",
        title: "API migration",
        status_text: "Deciding the v1 end date",
        needs_you: true,
        updated: "3h",
        done: false,
        progress_label: "Deciding v1 end date  1/4",
        ring_color: 0xd97706,
        goal: "Move remaining internal apps from API v1 to v2 before deprecation.",
        started: "Mon, Nov 10",
        decision: Some("Keep the old API until March or drop it in January?"),
        steps: &[
            ("Audit v1 traffic", "done"),
            ("Choose sunset date", "you"),
            ("Notify partners", "later"),
            ("Remove v1 routes", "later"),
        ],
        history: &["Merged #479 – Move our apps to API v2"],
        artifacts: &[("v1-traffic.csv", "icons/table.svg", 0x16a34a)],
    },
    TaskSeed {
        id: "triage",
        project: "Platform",
        title: "Support triage",
        status_text: "Rolling out to all queues",
        needs_you: false,
        updated: "25m",
        done: false,
        progress_label: "Rolling out  2/3",
        ring_color: 0x10b981,
        goal: "Auto-label and draft replies for routine support tickets.",
        started: "Tue, Nov 11",
        decision: None,
        steps: &[
            ("Connect Gmail", "done"),
            ("Verify rules", "done"),
            ("Enable all queues", "you"),
        ],
        history: &["Answered 6, labeled 11 in last run"],
        artifacts: &[],
    },
    TaskSeed {
        id: "launch",
        project: "Evalkit",
        title: "Launch post",
        status_text: "Picking the tone",
        needs_you: true,
        updated: "1h",
        done: false,
        progress_label: "Picking tone  1/3",
        ring_color: 0xf97316,
        goal: "Announce Evalkit v2 with real latency benchmarks.",
        started: "Thu, Nov 13",
        decision: Some("What tone should the launch post have?"),
        steps: &[
            ("Gather benchmarks", "done"),
            ("Pick tone", "you"),
            ("Publish post", "later"),
        ],
        history: &["Drafted three tone variants for Inbox"],
        artifacts: &[("launch-post.md", "icons/file-text.svg", 0x2563eb)],
    },
    TaskSeed {
        id: "bench",
        project: "Evalkit",
        title: "Benchmark suite",
        status_text: "Running the evals",
        needs_you: false,
        updated: "2m",
        done: false,
        progress_label: "Running evals  2/3",
        ring_color: 0x10b981,
        goal: "Compare pass rate and latency across 25 support prompt cases.",
        started: "Today",
        decision: None,
        steps: &[
            ("Load dataset", "done"),
            ("Run v12", "done"),
            ("Compare vs v11", "you"),
        ],
        history: &["Pass rate reached 92% (+4% vs v11)"],
        artifacts: &[("eval-v12.csv", "icons/table.svg", 0x16a34a)],
    },
    TaskSeed {
        id: "auth",
        project: "Platform",
        title: "Auth refactor",
        status_text: "Done · Tue",
        needs_you: false,
        updated: "Tue",
        done: true,
        progress_label: "Done  2/2",
        ring_color: 0x10b981,
        goal: "Merged session token refresh fix and deployed to staging.",
        started: "Mon, Nov 3",
        decision: None,
        steps: &[("Fix expiry", "done"), ("Deploy staging", "done")],
        history: &["Merged and verified on staging"],
        artifacts: &[],
    },
];

struct TasksState {
    tab: &'static str,
    selected_id: &'static str,
}

impl Default for TasksState {
    fn default() -> Self {
        Self {
            tab: "active",
            selected_id: "ingest",
        }
    }
}

/// Full-page Agent / Tasks screen.
#[derive(IntoElement)]
pub struct AgentTasksScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl AgentTasksScreen {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            workspace: "Fieldwork".into(),
            loading: false,
            empty: false,
            layout: ShellLayout::Inset,
            width: None,
            height: None,
            freeze: None,
        }
    }

    pub fn workspace(mut self, workspace: impl Into<SharedString>) -> Self {
        self.workspace = workspace.into();
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn empty(mut self, empty: bool) -> Self {
        self.empty = empty;
        self
    }

    pub fn layout(mut self, layout: ShellLayout) -> Self {
        self.layout = layout;
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze = Some(at);
        self
    }
}

impl RenderOnce for AgentTasksScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| TasksState::default());
        let snap = state.read(cx);
        let tab = snap.tab;
        let selected_id = snap.selected_id;

        let is_empty = self.empty && !self.loading;

        let mut inbox = ShellNavItem::new("Inbox", "icons/inbox.svg");
        if !is_empty && !self.loading {
            inbox = inbox.count(5);
        }
        let nav = vec![
            ShellNavItem::new("Thread", "icons/message-square.svg"),
            inbox,
            ShellNavItem::new("Tasks", "icons/list-todo.svg"),
            ShellNavItem::new("Memory", "icons/brain.svg"),
        ];
        let groups = vec![ShellGroup::new(
            "Workspace",
            vec![ShellNavItem::new("Settings", "icons/settings.svg")],
        )];

        let visible: Vec<&TaskSeed> = if is_empty {
            Vec::new()
        } else {
            TASKS
                .iter()
                .filter(|t| if tab == "done" { t.done } else { !t.done })
                .collect()
        };
        let active_total = TASKS.iter().filter(|t| !t.done).count();
        let selected = if is_empty {
            None
        } else {
            visible
                .iter()
                .copied()
                .find(|t| t.id == selected_id)
                .or_else(|| visible.first().copied())
        };

        let st_act = state.clone();
        let st_done = state.clone();
        let top_bar = div()
            .h(px(48.))
            .flex_none()
            .px(px(16.))
            .border_b_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.ink)
                            .child("Tasks"),
                    )
                    .when(!is_empty && !self.loading, |el| {
                        el.child(
                            div()
                                .text_size(px(12.))
                                .text_color(look.faint)
                                .child(active_total.to_string()),
                        )
                    })
                    .child(
                        div()
                            .id(SharedString::from(format!("{id_str}-t-act")))
                            .h(px(26.))
                            .px(px(9.))
                            .rounded(px(6.))
                            .cursor(CursorStyle::PointingHand)
                            .when(tab == "active", |el| el.bg(look.chip))
                            .on_click(move |_, _, cx| {
                                st_act.update(cx, |s, cx| {
                                    s.tab = "active";
                                    cx.notify();
                                });
                            })
                            .flex()
                            .items_center()
                            .text_size(px(12.))
                            .font_weight(if tab == "active" {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if tab == "active" {
                                look.ink
                            } else {
                                look.muted
                            })
                            .child("Active"),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("{id_str}-t-done")))
                            .h(px(26.))
                            .px(px(9.))
                            .rounded(px(6.))
                            .cursor(CursorStyle::PointingHand)
                            .when(tab == "done", |el| el.bg(look.chip))
                            .on_click(move |_, _, cx| {
                                st_done.update(cx, |s, cx| {
                                    s.tab = "done";
                                    cx.notify();
                                });
                            })
                            .flex()
                            .items_center()
                            .text_size(px(12.))
                            .font_weight(if tab == "done" {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if tab == "done" { look.ink } else { look.muted })
                            .child("Done"),
                    ),
            )
            .child(
                Button::new(SharedString::from(format!("{id_str}-new")))
                    .label("New task")
                    .icon(ButtonIcon::path("icons/plus.svg"))
                    .variant(ButtonVariant::Secondary)
                    .size(ButtonSize::Sm),
            );

        let needs_bg = if look.is_dark {
            rgba(245, 158, 11, 0.2)
        } else {
            rgba(245, 158, 11, 0.14)
        };

        let body = if self.loading {
            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(Skeleton::new().width(px(120.)).height(px(14.)))
                .child(Skeleton::new().height(px(46.)).radius(px(8.)))
                .child(Skeleton::new().height(px(46.)).radius(px(8.)))
                .child(Skeleton::new().height(px(46.)).radius(px(8.)))
        } else if is_empty {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p(px(32.))
                .child(
                    EmptyState::new("No tasks yet")
                        .icon(ButtonIcon::path("icons/list-todo.svg"))
                        .text("Start a task and your orchestrator will organize the steps, decisions, and artifacts here.")
                        .action(
                            Button::new(SharedString::from(format!("{id_str}-empty-new")))
                                .label("New task")
                                .size(ButtonSize::Sm),
                        ),
                )
        } else {
            let mut list = div().p(px(10.)).flex().flex_col().gap(px(14.));
            for project in ["Northwind", "Platform", "Evalkit"] {
                let rows: Vec<&TaskSeed> = visible
                    .iter()
                    .copied()
                    .filter(|t| t.project == project)
                    .collect();
                if rows.is_empty() {
                    continue;
                }
                let mut sec = div().flex().flex_col().gap(px(2.)).child(
                    div()
                        .px(px(10.))
                        .py(px(5.))
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .child(
                            svg()
                                .path("icons/chevron-down.svg")
                                .size(px(11.))
                                .text_color(look.faint),
                        )
                        .child(
                            svg()
                                .path("icons/folder.svg")
                                .size(px(13.))
                                .text_color(look.muted),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(project),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(look.faint)
                                .child(rows.len().to_string()),
                        ),
                );

                for (idx, t) in rows.into_iter().enumerate() {
                    let is_sel = selected.is_some_and(|s| s.id == t.id);
                    let st_pick = state.clone();
                    let tid = t.id;
                    sec = sec.child(
                        div()
                            .id((SharedString::from(format!("{id_str}-task-{project}")), idx))
                            .px(px(12.))
                            .py(px(9.))
                            .rounded(px(9.))
                            .cursor(CursorStyle::PointingHand)
                            .when(is_sel, |el| el.bg(look.chip))
                            .when(!is_sel, |el| el.hover(|s| s.bg(look.hover)))
                            .on_click(move |_, _, cx| {
                                st_pick.update(cx, |s, cx| {
                                    s.selected_id = tid;
                                    cx.notify();
                                });
                            })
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
                                    .gap(px(10.))
                                    .child(
                                        div()
                                            .size(px(14.))
                                            .flex_none()
                                            .rounded_full()
                                            .border_2()
                                            .border_color(hex(t.ring_color)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap(px(1.))
                                            .child(
                                                div()
                                                    .text_size(px(13.))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(look.ink)
                                                    .child(t.title),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(look.muted)
                                                    .child(t.status_text),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .when(t.needs_you, |el| {
                                        el.child(
                                            div()
                                                .px(px(7.))
                                                .py(px(2.))
                                                .rounded(px(5.))
                                                .bg(needs_bg)
                                                .text_size(px(11.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.warning)
                                                .child("Needs you"),
                                        )
                                    })
                                    .child(
                                        div()
                                            .w(px(28.))
                                            .flex()
                                            .justify_end()
                                            .text_size(px(11.5))
                                            .text_color(look.faint)
                                            .child(t.updated),
                                    ),
                            ),
                    );
                }
                list = list.child(sec);
            }
            list
        };

        let main_content = div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(top_bar)
            .child(div().flex_1().overflow_hidden().child(body));

        let panel_title: SharedString = selected.map(|t| t.title).unwrap_or("Task").into();
        let panel_body = if self.loading {
            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(Skeleton::new().height(px(56.)).radius(px(10.)))
                .child(Skeleton::new().height(px(120.)).radius(px(10.)))
        } else if let Some(t) = selected {
            let mut steps_box = div()
                .p(px(10.))
                .rounded(px(10.))
                .bg(look.subtle)
                .flex()
                .flex_col()
                .gap(px(8.));
            for (lbl, st) in t.steps {
                let icon = match *st {
                    "done" => svg()
                        .path("icons/circle-check.svg")
                        .size(px(14.))
                        .text_color(hex(0x0190fe))
                        .into_any_element(),
                    "you" => div()
                        .size(px(13.))
                        .rounded_full()
                        .border_2()
                        .border_color(hex(0xf97316))
                        .into_any_element(),
                    _ => div()
                        .size(px(13.))
                        .rounded_full()
                        .border_1()
                        .border_color(look.line_strong)
                        .into_any_element(),
                };
                steps_box = steps_box.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div().flex().items_center().gap(px(8.)).child(icon).child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(if *st == "you" {
                                        FontWeight::MEDIUM
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if *st == "you" { look.ink } else { look.muted })
                                    .child(*lbl),
                            ),
                        )
                        .when(*st == "you", |el| {
                            el.child(
                                div()
                                    .size(px(20.))
                                    .rounded(px(5.))
                                    .bg(needs_bg)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        svg()
                                            .path("icons/triangle-alert.svg")
                                            .size(px(11.))
                                            .text_color(look.warning),
                                    ),
                            )
                        }),
                );
            }

            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(19.))
                        .text_color(look.text)
                        .child(t.goal),
                )
                .when_some(t.decision, |el, q| {
                    el.child(
                        div()
                            .p(px(12.))
                            .rounded(px(10.))
                            .border_1()
                            .border_color(look.line)
                            .bg(look.card)
                            .shadow(look.card_shadow.clone())
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .px(px(7.))
                                            .py(px(2.))
                                            .rounded(px(5.))
                                            .bg(needs_bg)
                                            .text_size(px(11.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.warning)
                                            .child("Needs you"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(look.muted)
                                            .child("1 decision waiting"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(10.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.ink)
                                            .child(q),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("{id_str}-decide")))
                                            .label("Decide")
                                            .size(ButtonSize::Sm),
                                    ),
                            ),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(kv_row(
                            "Status",
                            div()
                                .text_size(px(12.5))
                                .text_color(look.ink)
                                .child(t.progress_label)
                                .into_any_element(),
                            &look,
                        ))
                        .child(kv_row(
                            "Project",
                            div()
                                .text_size(px(12.5))
                                .text_color(look.ink)
                                .child(t.project)
                                .into_any_element(),
                            &look,
                        ))
                        .child(kv_row(
                            "Started",
                            div()
                                .text_size(px(12.5))
                                .text_color(look.ink)
                                .child(t.started)
                                .into_any_element(),
                            &look,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.muted)
                                .child("Steps"),
                        )
                        .child(steps_box),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.muted)
                                .child("What happened so far"),
                        )
                        .children(t.history.iter().enumerate().map(|(i, h)| {
                            div()
                                .flex()
                                .gap(px(8.))
                                .text_size(px(12.))
                                .text_color(if i == 0 { look.ink } else { look.muted })
                                .child(div().text_color(look.faint).child("•"))
                                .child(div().flex_1().min_w_0().child(*h))
                        })),
                )
                .when(!t.artifacts.is_empty(), |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.muted)
                                    .child("Artifacts")
                                    .child(
                                        div()
                                            .text_color(look.faint)
                                            .child(t.artifacts.len().to_string()),
                                    ),
                            )
                            .child(div().flex().flex_wrap().gap(px(6.)).children(
                                t.artifacts.iter().map(|(n, ic, col)| {
                                    div()
                                        .h(px(27.))
                                        .px(px(9.))
                                        .rounded(px(7.))
                                        .bg(look.subtle)
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(svg().path(*ic).size(px(12.)).text_color(hex(*col)))
                                        .child(
                                            div().text_size(px(12.)).text_color(look.ink).child(*n),
                                        )
                                }),
                            )),
                    )
                })
        } else {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p(px(20.))
                .child(
                    EmptyState::new("No task open")
                        .icon(ButtonIcon::path("icons/list-todo.svg"))
                        .text("Pick any task on the left to inspect its progress and artifacts."),
                )
        };

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .active("Tasks")
            .nav(nav)
            .groups(groups)
            .side_cards(false)
            .no_header()
            .panel_width(355.)
            .panel(panel_title, panel_body)
            .child(main_content);
        if let Some(w) = self.width {
            shell = shell.width(w);
        }
        if let Some(h) = self.height {
            shell = shell.height(h);
        }
        shell
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Context, Render, TestAppContext, Window};
    use riff_ui::theme::{ThemeMode, set_mode};

    use super::*;

    struct Host {
        empty: bool,
        loading: bool,
    }

    impl Render for Host {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            AgentTasksScreen::new("at-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_agent_tasks_states(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| set_mode(mode, cx));
            for (empty, loading) in [(false, false), (true, false), (false, true)] {
                let (_view, vcx) = cx.add_window_view(|_, _| Host { empty, loading });
                vcx.run_until_parked();
            }
        }
    }
}
