//! `agent-inbox-board` — Agent / Inbox Board screen.
//!
//! Matches upstream `AgentInboxBoard`: background agent tasks organized into
//! `NEEDS YOU`, `RUNNING`, and `DONE` groups with filter tabs, pixel marks,
//! source/tool call counts, and a right-side task inspector with live
//! `Approve`, `Reject`, and `Retry` transitions.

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

use crate::agent_shared::{fieldwork_full_nav, hex, kv_row, pixel_mark_bare};
use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellLayout};

#[derive(Clone, Copy, PartialEq, Eq)]
enum TaskStatus {
    Waiting,
    Failed,
    Running,
    Done,
}

impl TaskStatus {
    fn group(self) -> &'static str {
        match self {
            Self::Waiting | Self::Failed => "needs",
            Self::Running => "running",
            Self::Done => "done",
        }
    }
}

struct TaskSeed {
    id: &'static str,
    title: &'static str,
    description: &'static str,
    agent_id: &'static str,
    agent_name: &'static str,
    agent_color: u32,
    status: TaskStatus,
    elapsed: &'static str,
    sources: u32,
    tools: u32,
    steps: &'static [(&'static str, &'static str)],
}

const TASKS: &[TaskSeed] = &[
    TaskSeed {
        id: "migrate",
        title: "Migrate users table",
        description: "Split users into accounts and profiles on Postgres 17. The dry run on staging passed.",
        agent_id: "builder",
        agent_name: "Builder",
        agent_color: 0x0190fe,
        status: TaskStatus::Waiting,
        elapsed: "6m 12s",
        sources: 9,
        tools: 14,
        steps: &[
            ("Read the schema and 14 migrations", "6m ago"),
            ("Wrote migration 0042_split_users", "4m ago"),
            ("Dry run on staging – no errors", "2m ago"),
            ("Wants to run it on production", "1m ago"),
        ],
    },
    TaskSeed {
        id: "crm",
        title: "Clean up CRM contacts",
        description: "Matched 1,312 likely duplicates, then the merge hit the API rate limit.",
        agent_id: "ops",
        agent_name: "Ops",
        agent_color: 0x10b981,
        status: TaskStatus::Failed,
        elapsed: "2m 41s",
        sources: 2,
        tools: 6,
        steps: &[
            ("Loaded 18,240 contacts", "9m ago"),
            ("Matched 1,312 likely duplicates", "8m ago"),
            ("Merge stopped – API rate limit (429)", "7m ago"),
        ],
    },
    TaskSeed {
        id: "review",
        title: "Review PR #482",
        description: "Billing webhooks: reading the diff and the test run, writing comments.",
        agent_id: "reviewer",
        agent_name: "Reviewer",
        agent_color: 0xa651f0,
        status: TaskStatus::Running,
        elapsed: "3m 40s",
        sources: 12,
        tools: 21,
        steps: &[
            ("Read 12 changed files", "2m ago"),
            ("Ran the test suite – 214 passed", "1m ago"),
            ("Writing review comments", "now"),
        ],
    },
    TaskSeed {
        id: "notes",
        title: "Release notes v2.4",
        description: "Grouping 23 merged pull requests into features and fixes.",
        agent_id: "writer",
        agent_name: "Writer",
        agent_color: 0xee3e9e,
        status: TaskStatus::Running,
        elapsed: "1m 18s",
        sources: 23,
        tools: 5,
        steps: &[
            ("Collected 23 merged pull requests", "1m ago"),
            ("Drafting user-facing highlights", "now"),
        ],
    },
    TaskSeed {
        id: "scan",
        title: "Dependency audit",
        description: "Checking 214 packages for known vulnerabilities and outdated majors.",
        agent_id: "ops",
        agent_name: "Ops",
        agent_color: 0x10b981,
        status: TaskStatus::Running,
        elapsed: "48s",
        sources: 4,
        tools: 9,
        steps: &[
            ("Parsed lockfiles across 3 workspaces", "48s ago"),
            ("Scanning advisories", "now"),
        ],
    },
    TaskSeed {
        id: "checkout",
        title: "Fix flaky checkout test",
        description: "Stabilised webhook timeout race in integration suite; PR #480 merged.",
        agent_id: "builder",
        agent_name: "Builder",
        agent_color: 0x0190fe,
        status: TaskStatus::Done,
        elapsed: "4m 05s",
        sources: 7,
        tools: 16,
        steps: &[
            ("Reproduced failure 3/10 runs", "3h ago"),
            ("Patched mock clock setup", "3h ago"),
            ("All 48 runs green", "2h ago"),
        ],
    },
    TaskSeed {
        id: "brief",
        title: "Q4 competitor pricing brief",
        description: "Summarised 9 makers' pricing changes and saved brief to Drive.",
        agent_id: "researcher",
        agent_name: "Researcher",
        agent_color: 0xf59e0b,
        status: TaskStatus::Done,
        elapsed: "2m 19s",
        sources: 18,
        tools: 11,
        steps: &[
            ("Fetched 9 pricing pages", "4h ago"),
            ("Saved cited brief in Drive", "4h ago"),
        ],
    },
];

struct BoardState {
    filter: &'static str,
    selected_id: &'static str,
    overrides: Vec<(&'static str, TaskStatus)>,
}

impl Default for BoardState {
    fn default() -> Self {
        Self {
            filter: "all",
            selected_id: "migrate",
            overrides: Vec::new(),
        }
    }
}

/// Full-page Agent / Inbox Board screen.
#[derive(IntoElement)]
pub struct AgentInboxBoardScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl AgentInboxBoardScreen {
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

impl RenderOnce for AgentInboxBoardScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| BoardState::default());
        let snap = state.read(cx);
        let filter = snap.filter;
        let selected_id = snap.selected_id;
        let overrides = snap.overrides.clone();

        let is_empty = self.empty && !self.loading;

        let eff = |t: &TaskSeed| -> TaskStatus {
            overrides
                .iter()
                .rev()
                .find(|(id, _)| *id == t.id)
                .map(|(_, st)| *st)
                .unwrap_or(t.status)
        };

        let needs_n = TASKS.iter().filter(|t| eff(t).group() == "needs").count();
        let running_n = TASKS.iter().filter(|t| eff(t).group() == "running").count();
        let done_n = TASKS.iter().filter(|t| eff(t).group() == "done").count();

        let (nav, groups) = fieldwork_full_nav(if is_empty { None } else { Some(needs_n) });

        let selected = if is_empty {
            None
        } else {
            TASKS
                .iter()
                .find(|t| t.id == selected_id)
                .or_else(|| TASKS.first())
        };

        // Top tabs + toolbar.
        let tabs = [
            ("all", "All tasks", TASKS.len()),
            ("needs", "Needs you", needs_n),
            ("running", "Running", running_n),
            ("done", "Done", done_n),
        ];
        let mut tab_row = div().flex().items_center().gap(px(4.));
        for (tid, lbl, cnt) in tabs {
            let active = filter == tid;
            let st = state.clone();
            tab_row = tab_row.child(
                div()
                    .id(SharedString::from(format!("{id_str}-tab-{tid}")))
                    .h(px(28.))
                    .px(px(10.))
                    .rounded(px(7.))
                    .cursor(CursorStyle::PointingHand)
                    .when(active, |el| el.bg(look.chip))
                    .when(!active, |el| el.hover(|s| s.bg(look.hover)))
                    .on_click(move |_, _, cx| {
                        st.update(cx, |s, cx| {
                            s.filter = tid;
                            cx.notify();
                        });
                    })
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.5))
                    .child(
                        div()
                            .font_weight(if active {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if active { look.ink } else { look.muted })
                            .child(lbl),
                    )
                    .when(!is_empty && !self.loading, |el| {
                        el.child(
                            div()
                                .text_size(px(11.5))
                                .text_color(look.faint)
                                .child(cnt.to_string()),
                        )
                    }),
            );
        }

        let toolbar = div()
            .px(px(16.))
            .pt(px(12.))
            .pb(px(10.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(6.))
                    .child(
                        div()
                            .size(px(28.))
                            .rounded(px(7.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                svg()
                                    .path("icons/sliders-horizontal.svg")
                                    .size(px(14.))
                                    .text_color(look.muted),
                            ),
                    )
                    .child(
                        div()
                            .size(px(28.))
                            .rounded(px(7.))
                            .bg(look.chip)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                svg()
                                    .path("icons/layout-grid.svg")
                                    .size(px(14.))
                                    .text_color(look.ink),
                            ),
                    )
                    .child(
                        div()
                            .size(px(28.))
                            .rounded(px(7.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                svg()
                                    .path("icons/list.svg")
                                    .size(px(14.))
                                    .text_color(look.muted),
                            ),
                    )
                    .child(
                        Button::new(SharedString::from(format!("{id_str}-new")))
                            .icon(ButtonIcon::path("icons/plus.svg"))
                            .size(ButtonSize::Sm),
                    ),
            )
            .child(tab_row);

        let sections = [
            (
                "needs",
                "NEEDS YOU",
                "icons/triangle-alert.svg",
                hex(0xd97706),
            ),
            ("running", "RUNNING", "icons/circle-dot.svg", hex(0x0190fe)),
            ("done", "DONE", "icons/circle-check.svg", look.success),
        ];

        let body = if self.loading {
            div()
                .px(px(16.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(Skeleton::new().height(px(110.)).radius(px(12.)))
                .child(Skeleton::new().height(px(110.)).radius(px(12.)))
                .child(Skeleton::new().height(px(110.)).radius(px(12.)))
        } else if is_empty {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p(px(32.))
                .child(
                    EmptyState::new("No tasks yet")
                        .icon(ButtonIcon::path("icons/inbox.svg"))
                        .text("Background work your agents pick up lands here, grouped by what needs you, what runs, and what is done.")
                        .action(
                            Button::new(SharedString::from(format!("{id_str}-empty-new")))
                                .label("New task")
                                .size(ButtonSize::Sm),
                        ),
                )
        } else {
            let mut board = div().px(px(16.)).pb(px(18.)).flex().flex_col().gap(px(14.));
            for (gid, title, icon, tint) in sections {
                if filter != "all" && filter != gid {
                    continue;
                }
                let group_tasks: Vec<&TaskSeed> =
                    TASKS.iter().filter(|t| eff(t).group() == gid).collect();
                if group_tasks.is_empty() {
                    continue;
                }
                let mut col = div()
                    .p(px(10.))
                    .rounded(px(12.))
                    .bg(look.subtle)
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .px(px(6.))
                            .py(px(2.))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(7.))
                                    .child(svg().path(icon).size(px(13.)).text_color(tint))
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(look.muted)
                                            .child(title),
                                    ),
                            )
                            .child(
                                div()
                                    .px(px(6.))
                                    .py(px(1.))
                                    .rounded(px(5.))
                                    .bg(look.card)
                                    .text_size(px(11.))
                                    .text_color(look.muted)
                                    .child(group_tasks.len().to_string()),
                            ),
                    );

                for (idx, t) in group_tasks.into_iter().enumerate() {
                    let st = eff(t);
                    let is_sel = selected.is_some_and(|s| s.id == t.id);
                    let st_pick = state.clone();
                    let tid = t.id;
                    let (st_icon, st_color, st_text) = match st {
                        TaskStatus::Waiting => (
                            "icons/triangle-alert.svg",
                            hex(0xd97706),
                            format!("Waiting · {}", t.elapsed),
                        ),
                        TaskStatus::Failed => {
                            ("icons/circle-alert.svg", look.danger, "Failed".to_owned())
                        }
                        TaskStatus::Running => (
                            "icons/circle-dot.svg",
                            hex(0x0190fe),
                            format!("Running · {}", t.elapsed),
                        ),
                        TaskStatus::Done => (
                            "icons/circle-check.svg",
                            look.success,
                            format!("Done · {}", t.elapsed),
                        ),
                    };
                    col = col.child(
                        div()
                            .id((SharedString::from(format!("{id_str}-card-{gid}")), idx))
                            .p(px(12.))
                            .rounded(px(10.))
                            .bg(look.card)
                            .border_1()
                            .border_color(if is_sel { look.line_strong } else { look.line })
                            .cursor(CursorStyle::PointingHand)
                            .hover(|s| s.border_color(look.line_strong))
                            .on_click(move |_, _, cx| {
                                st_pick.update(cx, |s, cx| {
                                    s.selected_id = tid;
                                    cx.notify();
                                });
                            })
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(pixel_mark_bare(t.agent_id, hex(t.agent_color), 3.))
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.ink)
                                            .child(t.title),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .line_height(px(17.))
                                    .text_color(look.muted)
                                    .child(t.description),
                            )
                            .child(
                                div()
                                    .pt(px(4.))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(
                                                svg()
                                                    .path(st_icon)
                                                    .size(px(12.))
                                                    .text_color(st_color),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(look.muted)
                                                    .child(st_text),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(10.))
                                            .text_size(px(11.5))
                                            .text_color(look.faint)
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(3.))
                                                    .child(
                                                        svg()
                                                            .path("icons/search.svg")
                                                            .size(px(11.))
                                                            .text_color(look.faint),
                                                    )
                                                    .child(t.sources.to_string()),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(3.))
                                                    .child(
                                                        svg()
                                                            .path("icons/wrench.svg")
                                                            .size(px(11.))
                                                            .text_color(look.faint),
                                                    )
                                                    .child(t.tools.to_string()),
                                            ),
                                    ),
                            ),
                    );
                }
                board = board.child(col);
            }
            board
        };

        let main_content = div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(toolbar)
            .child(div().flex_1().overflow_hidden().child(body));

        let panel_title: SharedString = selected.map(|t| t.title).unwrap_or("Task").into();
        let panel_body = if self.loading {
            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(Skeleton::new().width(px(180.)).height(px(18.)))
                .child(Skeleton::new().height(px(48.)).radius(px(8.)))
                .child(Skeleton::new().height(px(110.)).radius(px(8.)))
        } else if let Some(t) = selected {
            let st = eff(t);
            let tid = t.id;
            let st_app = state.clone();
            let st_rej = state.clone();
            let st_ret = state.clone();

            let actions = match st {
                TaskStatus::Waiting => div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Button::new(SharedString::from(format!("{id_str}-approve")))
                            .label("Approve")
                            .size(ButtonSize::Sm)
                            .on_click(move |_, _, cx| {
                                st_app.update(cx, |s, cx| {
                                    s.overrides.push((tid, TaskStatus::Running));
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new(SharedString::from(format!("{id_str}-reject")))
                            .label("Reject")
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Sm)
                            .on_click(move |_, _, cx| {
                                st_rej.update(cx, |s, cx| {
                                    s.overrides.push((tid, TaskStatus::Done));
                                    cx.notify();
                                });
                            }),
                    )
                    .into_any_element(),
                TaskStatus::Failed => Button::new(SharedString::from(format!("{id_str}-retry")))
                    .label("Retry")
                    .icon(ButtonIcon::path("icons/refresh-cw.svg"))
                    .size(ButtonSize::Sm)
                    .on_click(move |_, _, cx| {
                        st_ret.update(cx, |s, cx| {
                            s.overrides.push((tid, TaskStatus::Running));
                            cx.notify();
                        });
                    })
                    .into_any_element(),
                _ => Button::new(SharedString::from(format!("{id_str}-open")))
                    .label("Open run")
                    .variant(ButtonVariant::Secondary)
                    .size(ButtonSize::Sm)
                    .into_any_element(),
            };

            let (st_icon, st_color, st_lbl) = match st {
                TaskStatus::Waiting => {
                    ("icons/triangle-alert.svg", hex(0xd97706), "Waiting for you")
                }
                TaskStatus::Failed => ("icons/circle-alert.svg", look.danger, "Failed"),
                TaskStatus::Running => ("icons/circle-dot.svg", hex(0x0190fe), "Running"),
                TaskStatus::Done => ("icons/circle-check.svg", look.success, "Done"),
            };

            let mut step_card = div()
                .p(px(12.))
                .rounded(px(10.))
                .bg(look.subtle)
                .flex()
                .flex_col()
                .gap(px(10.));
            for (i, (label, when)) in t.steps.iter().enumerate() {
                let last = i + 1 == t.steps.len();
                step_card = step_card.child(
                    div()
                        .flex()
                        .items_start()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(div().size(px(6.)).flex_none().rounded_full().bg(if last {
                                    look.ink
                                } else {
                                    look.faint
                                }))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(12.))
                                        .text_color(if last { look.ink } else { look.muted })
                                        .child(*label),
                                ),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_size(px(11.))
                                .text_color(look.faint)
                                .child(*when),
                        ),
                );
            }

            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(look.ink)
                                .child(t.title),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .line_height(px(18.))
                                .text_color(look.muted)
                                .child(t.description),
                        ),
                )
                .child(actions)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(5.))
                        .child(kv_row(
                            "Status",
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(svg().path(st_icon).size(px(12.)).text_color(st_color))
                                .child(div().text_size(px(12.5)).text_color(look.ink).child(st_lbl))
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(look.faint)
                                        .child(t.elapsed),
                                )
                                .into_any_element(),
                            &look,
                        ))
                        .child(kv_row(
                            "Agent",
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.))
                                .child(pixel_mark_bare(t.agent_id, hex(t.agent_color), 2.8))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(look.ink)
                                        .child(t.agent_name),
                                )
                                .into_any_element(),
                            &look,
                        ))
                        .child(kv_row(
                            "Sources",
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(
                                    svg()
                                        .path("icons/search.svg")
                                        .size(px(12.))
                                        .text_color(look.muted),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(look.ink)
                                        .child(format!("{} read", t.sources)),
                                )
                                .into_any_element(),
                            &look,
                        ))
                        .child(kv_row(
                            "Tools",
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(
                                    svg()
                                        .path("icons/wrench.svg")
                                        .size(px(12.))
                                        .text_color(look.muted),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(look.ink)
                                        .child(format!("{} calls", t.tools)),
                                )
                                .into_any_element(),
                            &look,
                        )),
                )
                .child(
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
                                .child("What it did")
                                .child(
                                    div()
                                        .text_color(look.faint)
                                        .child(t.steps.len().to_string()),
                                ),
                        )
                        .child(step_card),
                )
        } else {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p(px(20.))
                .child(
                    EmptyState::new("No task open")
                        .icon(ButtonIcon::path("icons/inbox.svg"))
                        .text(
                            "Pick any card on the board to approve, retry, or inspect its steps.",
                        ),
                )
        };

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .active("Inbox")
            .nav(nav)
            .groups(groups)
            .side_cards(false)
            .no_header()
            .panel_width(340.)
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
            AgentInboxBoardScreen::new("agent_inbox_board-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_agent_inbox_board_states(cx: &mut TestAppContext) {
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
