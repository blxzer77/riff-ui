//! `agent-orchestration` — Agent / Orchestration multi-agent run canvas screen.
//!
//! Matches upstream `AgentOrchestration`: top run breadcrumb (`Market research /
//! run_8f3a2c PAUSED`) with `Resume`/`Stop` controls, a multi-agent tree canvas
//! (Orchestrator → Researcher / Data analyst / Writer / Fact-checker / Reviewer
//! and child workers) with zoom pill, and a docked bottom Run Panel (`Trace`,
//! `Tokens & cost`, `Events`) with live summary counters (`10/17`, `01:34`,
//! `578.9K`, `$2.17`).

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, CursorStyle, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, svg,
};
use riff_ui::button::{Button, ButtonIcon, ButtonSize, ButtonVariant};
use riff_ui::empty_state::EmptyState;
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::agent_shared::{hex, rgba};
use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellGroup, ShellLayout, ShellNavItem};

#[derive(Clone, Copy, PartialEq, Eq)]
enum NodeStatus {
    Running,
    Done,
    Waiting,
    Failed,
    Queued,
}

struct NodeSeed {
    id: &'static str,
    role_tag: &'static str,
    name: &'static str,
    task: &'static str,
    model: &'static str,
    cost: &'static str,
    dur: &'static str,
    status: NodeStatus,
    maker_color: u32,
}

const ROW2: &[NodeSeed] = &[
    NodeSeed {
        id: "researcher",
        role_tag: "RESEARCH",
        name: "Researcher",
        task: "Check what each maker sold…",
        model: "Sonnet 5.5",
        cost: "$0.41",
        dur: "41s",
        status: NodeStatus::Done,
        maker_color: 0xd97757,
    },
    NodeSeed {
        id: "analyst",
        role_tag: "ANALYSIS",
        name: "Data analyst",
        task: "Size the market and model gro…",
        model: "GPT-6 Sol",
        cost: "$0.62",
        dur: "59s",
        status: NodeStatus::Done,
        maker_color: 0x374151,
    },
    NodeSeed {
        id: "writer",
        role_tag: "WRITING",
        name: "Writer",
        task: "Draft the report from findings…",
        model: "Opus 5.5",
        cost: "$0.39",
        dur: "50s",
        status: NodeStatus::Waiting,
        maker_color: 0xd97757,
    },
    NodeSeed {
        id: "checker",
        role_tag: "REVIEW",
        name: "Fact-checker",
        task: "Check every number and quote…",
        model: "Sonnet 5.5",
        cost: "$0.13",
        dur: "22s",
        status: NodeStatus::Running,
        maker_color: 0xd97757,
    },
    NodeSeed {
        id: "reviewer",
        role_tag: "REVIEW",
        name: "Reviewer",
        task: "Read the draft end to end…",
        model: "Opus 5.5",
        cost: "",
        dur: "",
        status: NodeStatus::Queued,
        maker_color: 0xd97757,
    },
];

const ROW3: &[NodeSeed] = &[
    NodeSeed {
        id: "websearch",
        role_tag: "RESEARCH",
        name: "Web search",
        task: "2025 sales figures for the tw…",
        model: "Gemini 3.8 Flash",
        cost: "$0.06",
        dur: "12s",
        status: NodeStatus::Done,
        maker_color: 0x2563eb,
    },
    NodeSeed {
        id: "filings",
        role_tag: "ANALYSIS",
        name: "Filings reader",
        task: "Pull revenue and margins from…",
        model: "Sonnet 5.5",
        cost: "$0.19",
        dur: "20s",
        status: NodeStatus::Done,
        maker_color: 0xd97757,
    },
    NodeSeed {
        id: "outline",
        role_tag: "WRITING",
        name: "Outline",
        task: "Outline six sections and execu…",
        model: "Sonnet 5.5",
        cost: "$0.05",
        dur: "7.7s",
        status: NodeStatus::Done,
        maker_color: 0xd97757,
    },
    NodeSeed {
        id: "claim",
        role_tag: "REVIEW",
        name: "Claim check",
        task: "Check 58 claims against sour…",
        model: "GPT-6 Mini",
        cost: "$0.03",
        dur: "8.5s",
        status: NodeStatus::Failed,
        maker_color: 0x374151,
    },
    NodeSeed {
        id: "claim_retry",
        role_tag: "REVIEW · RETRY",
        name: "Claim check · r…",
        task: "Check the 17 claims that are l…",
        model: "Sonnet 5.5",
        cost: "$0.04",
        dur: "9s",
        status: NodeStatus::Running,
        maker_color: 0xd97757,
    },
];

struct OrchState {
    paused: bool,
    bottom_tab: &'static str,
    selected_node: Option<&'static str>,
    zoom_pct: u32,
}

impl Default for OrchState {
    fn default() -> Self {
        Self {
            paused: true,
            bottom_tab: "trace",
            selected_node: None,
            zoom_pct: 70,
        }
    }
}

/// Full-page Agent / Orchestration screen.
#[derive(IntoElement)]
pub struct AgentOrchestrationScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl AgentOrchestrationScreen {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            workspace: "Northwind".into(),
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

fn node_pill(status: NodeStatus, look: &ShellLook) -> impl IntoElement {
    let (bg, fg, lbl): (Hsla, Hsla, &str) = match status {
        NodeStatus::Running => (
            if look.is_dark {
                rgba(1, 144, 254, 0.2)
            } else {
                rgba(1, 144, 254, 0.12)
            },
            if look.is_dark {
                hex(0x60b4ff)
            } else {
                hex(0x006fd6)
            },
            "Running",
        ),
        NodeStatus::Done => (
            if look.is_dark {
                rgba(16, 185, 129, 0.18)
            } else {
                rgba(16, 185, 129, 0.12)
            },
            look.success,
            "✓ Done",
        ),
        NodeStatus::Waiting => (
            if look.is_dark {
                rgba(245, 158, 11, 0.2)
            } else {
                rgba(245, 158, 11, 0.14)
            },
            look.warning,
            "Needs you",
        ),
        NodeStatus::Failed => (
            if look.is_dark {
                rgba(239, 68, 68, 0.2)
            } else {
                rgba(239, 68, 68, 0.12)
            },
            look.danger,
            "Failed",
        ),
        NodeStatus::Queued => (look.subtle, look.faint, "Queued"),
    };
    div()
        .h(px(19.))
        .px(px(6.))
        .rounded(px(5.))
        .bg(bg)
        .flex()
        .items_center()
        .text_size(px(10.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(lbl)
}

fn agent_node_card(
    id_prefix: &str,
    node: &NodeSeed,
    selected: bool,
    look: &ShellLook,
    on_pick: impl Fn(&mut App) + 'static,
) -> impl IntoElement {
    let border_col = match node.status {
        NodeStatus::Running => hex(0x0190fe),
        NodeStatus::Waiting => hex(0xf59e0b),
        NodeStatus::Failed => look.danger,
        _ if selected => look.line_strong,
        _ => look.line,
    };
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .px(px(5.))
                .py(px(1.))
                .rounded(px(4.))
                .bg(look.subtle)
                .text_size(px(9.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(look.muted)
                .child(node.role_tag),
        )
        .child(
            div()
                .id(SharedString::from(format!("{id_prefix}-node-{}", node.id)))
                .w(px(164.))
                .p(px(9.))
                .rounded(px(10.))
                .bg(look.card)
                .border_1()
                .border_color(border_col)
                .shadow(look.card_shadow.clone())
                .cursor(CursorStyle::PointingHand)
                .on_click(move |_, _, cx| on_pick(cx))
                .flex()
                .flex_col()
                .gap(px(5.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(4.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .child(
                                    svg()
                                        .path("icons/sparkles.svg")
                                        .size(px(11.))
                                        .text_color(hex(node.maker_color)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(look.ink)
                                        .child(node.name),
                                ),
                        )
                        .child(node_pill(node.status, look)),
                )
                .child(
                    div()
                        .overflow_hidden()
                        .text_size(px(10.5))
                        .text_color(look.muted)
                        .child(node.task),
                )
                .child(
                    div()
                        .pt(px(3.))
                        .px(px(6.))
                        .py(px(3.))
                        .rounded(px(6.))
                        .bg(look.subtle)
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(10.))
                        .child(div().text_color(look.muted).child(node.model))
                        .when(!node.cost.is_empty(), |el| {
                            el.child(
                                div()
                                    .flex()
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(look.ink)
                                            .child(node.cost),
                                    )
                                    .child(div().text_color(look.faint).child(node.dur)),
                            )
                        }),
                ),
        )
}

impl RenderOnce for AgentOrchestrationScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| OrchState::default());
        let snap = state.read(cx);
        let paused = snap.paused;
        let bottom_tab = snap.bottom_tab;
        let selected_node = snap.selected_node;
        let zoom_pct = snap.zoom_pct;

        let is_empty = self.empty && !self.loading;

        let nav = vec![
            ShellNavItem::new("Orchestrations", "icons/network.svg"),
            ShellNavItem::new("Runs", "icons/play.svg").count(3),
            ShellNavItem::new("Agents", "icons/users.svg"),
            ShellNavItem::new("Traces", "icons/chart-bar.svg"),
            ShellNavItem::new("Datasets", "icons/database.svg"),
        ];
        let groups = vec![ShellGroup::new(
            "Workspace",
            vec![
                ShellNavItem::new("Knowledge", "icons/book-open.svg"),
                ShellNavItem::new("Settings", "icons/settings.svg"),
            ],
        )];

        // Top floating header inside canvas.
        let st_run = state.clone();
        let top_bar = div()
            .h(px(48.))
            .flex_none()
            .px(px(16.))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .h(px(32.))
                    .px(px(12.))
                    .rounded(px(9.))
                    .bg(look.subtle)
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(12.5))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child("Market research"),
                    )
                    .child(div().text_color(look.faint).child("/"))
                    .child(div().text_color(look.ink).child("run_8f3a2c"))
                    .when(!is_empty && !self.loading, |el| {
                        el.child(
                            div()
                                .text_size(px(10.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if paused { look.muted } else { hex(0x0190fe) })
                                .child(if paused { "PAUSED" } else { "RUNNING" }),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Button::new(SharedString::from(format!("{id_str}-toggle")))
                            .label(if is_empty {
                                "Start run"
                            } else if paused {
                                "Resume"
                            } else {
                                "Pause"
                            })
                            .icon(ButtonIcon::path(if paused || is_empty {
                                "icons/play.svg"
                            } else {
                                "icons/pause.svg"
                            }))
                            .size(ButtonSize::Sm)
                            .on_click(move |_, _, cx| {
                                st_run.update(cx, |s, cx| {
                                    s.paused = !s.paused;
                                    cx.notify();
                                });
                            }),
                    )
                    .when(!is_empty, |el| {
                        el.child(
                            Button::new(SharedString::from(format!("{id_str}-stop")))
                                .label("Stop")
                                .icon(ButtonIcon::path("icons/square.svg"))
                                .variant(ButtonVariant::Secondary)
                                .size(ButtonSize::Sm),
                        )
                    }),
            );

        // Tree canvas.
        let root_node = NodeSeed {
            id: "orch",
            role_tag: "ORCHESTRATOR",
            name: "Orchestrator",
            task: "Write the Q4 market report on Eur…",
            model: "Opus 5.5",
            cost: "$2.17",
            dur: "1m 34s",
            status: NodeStatus::Running,
            maker_color: 0xd97757,
        };

        let st_zminus = state.clone();
        let st_zplus = state.clone();
        let canvas = if self.loading {
            div()
                .flex_1()
                .p(px(24.))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(20.))
                .child(
                    Skeleton::new()
                        .width(px(180.))
                        .height(px(80.))
                        .radius(px(10.)),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(14.))
                        .child(
                            Skeleton::new()
                                .width(px(164.))
                                .height(px(80.))
                                .radius(px(10.)),
                        )
                        .child(
                            Skeleton::new()
                                .width(px(164.))
                                .height(px(80.))
                                .radius(px(10.)),
                        )
                        .child(
                            Skeleton::new()
                                .width(px(164.))
                                .height(px(80.))
                                .radius(px(10.)),
                        )
                        .child(
                            Skeleton::new()
                                .width(px(164.))
                                .height(px(80.))
                                .radius(px(10.)),
                        ),
                )
        } else if is_empty {
            div().flex_1().flex().items_center().justify_center().child(
                EmptyState::new("Start the run")
                    .icon(ButtonIcon::path("icons/network.svg"))
                    .text("Agents appear on the canvas as the orchestrator delegates work.")
                    .action(
                        Button::new(SharedString::from(format!("{id_str}-start-empty")))
                            .label("Start run")
                            .icon(ButtonIcon::path("icons/play.svg"))
                            .size(ButtonSize::Sm),
                    ),
            )
        } else {
            let st_root = state.clone();
            let mut r2 = div().flex().items_start().gap(px(14.));
            for n in ROW2 {
                let st_n = state.clone();
                let nid = n.id;
                r2 = r2.child(agent_node_card(
                    &id_str,
                    n,
                    selected_node == Some(nid),
                    &look,
                    move |cx| {
                        st_n.update(cx, |s, cx| {
                            s.selected_node = Some(nid);
                            cx.notify();
                        });
                    },
                ));
            }
            let mut r3 = div().flex().items_start().gap(px(14.));
            for n in ROW3 {
                let st_n = state.clone();
                let nid = n.id;
                r3 = r3.child(agent_node_card(
                    &id_str,
                    n,
                    selected_node == Some(nid),
                    &look,
                    move |cx| {
                        st_n.update(cx, |s, cx| {
                            s.selected_node = Some(nid);
                            cx.notify();
                        });
                    },
                ));
            }

            let line_col = if look.is_dark {
                rgba(96, 180, 255, 0.35)
            } else {
                rgba(1, 144, 254, 0.35)
            };
            div()
                .flex_1()
                .relative()
                .overflow_hidden()
                .px(px(16.))
                .pb(px(12.))
                .flex()
                .flex_col()
                .items_center()
                .child(agent_node_card(
                    &id_str,
                    &root_node,
                    selected_node == Some("orch"),
                    &look,
                    move |cx| {
                        st_root.update(cx, |s, cx| {
                            s.selected_node = Some("orch");
                            cx.notify();
                        });
                    },
                ))
                // Tree connector bar
                .child(div().w(px(1.5)).h(px(14.)).bg(line_col))
                .child(div().w(px(700.)).h(px(1.5)).bg(line_col))
                .child(div().h(px(12.)))
                .child(r2)
                .child(div().h(px(12.)))
                .child(r3)
                // Floating zoom toolbar
                .child(
                    div()
                        .absolute()
                        .bottom(px(10.))
                        .h(px(30.))
                        .px(px(10.))
                        .rounded_full()
                        .bg(look.card)
                        .border_1()
                        .border_color(look.line)
                        .shadow(look.card_shadow.clone())
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .text_size(px(11.5))
                        .text_color(look.muted)
                        .child(
                            svg()
                                .path("icons/locate-fixed.svg")
                                .size(px(13.))
                                .text_color(look.muted),
                        )
                        .child(
                            svg()
                                .path("icons/maximize-2.svg")
                                .size(px(12.))
                                .text_color(look.muted),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("{id_str}-zm")))
                                .cursor(CursorStyle::PointingHand)
                                .on_click(move |_, _, cx| {
                                    st_zminus.update(cx, |s, cx| {
                                        s.zoom_pct = s.zoom_pct.saturating_sub(10).max(40);
                                        cx.notify();
                                    });
                                })
                                .child("−"),
                        )
                        .child(div().text_color(look.ink).child(format!("{zoom_pct}%")))
                        .child(
                            div()
                                .id(SharedString::from(format!("{id_str}-zp")))
                                .cursor(CursorStyle::PointingHand)
                                .on_click(move |_, _, cx| {
                                    st_zplus.update(cx, |s, cx| {
                                        s.zoom_pct = (s.zoom_pct + 10).min(140);
                                        cx.notify();
                                    });
                                })
                                .child("+"),
                        ),
                )
        };

        // Docked bottom Run Panel (Trace / Tokens & cost / Events).
        let btabs = [
            ("trace", "Trace", "icons/layers.svg", None),
            ("cost", "Tokens & cost", "icons/coins.svg", None),
            ("events", "Events", "icons/list.svg", Some("1")),
        ];
        let mut btab_row = div().flex().items_center().gap(px(4.));
        for (tid, lbl, icon, badge) in btabs {
            let active = bottom_tab == tid;
            let st_b = state.clone();
            btab_row = btab_row.child(
                div()
                    .id(SharedString::from(format!("{id_str}-btab-{tid}")))
                    .h(px(28.))
                    .px(px(10.))
                    .rounded(px(7.))
                    .cursor(CursorStyle::PointingHand)
                    .when(active, |el| el.bg(look.chip))
                    .on_click(move |_, _, cx| {
                        st_b.update(cx, |s, cx| {
                            s.bottom_tab = tid;
                            cx.notify();
                        });
                    })
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .font_weight(if active {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if active { look.ink } else { look.muted })
                    .child(svg().path(icon).size(px(12.)).text_color(if active {
                        look.ink
                    } else {
                        look.muted
                    }))
                    .child(lbl)
                    .when_some(badge, |el, b| {
                        el.when(!is_empty && !self.loading, |el| {
                            el.child(
                                div()
                                    .px(px(5.))
                                    .py(px(1.))
                                    .rounded(px(5.))
                                    .bg(if look.is_dark {
                                        rgba(239, 68, 68, 0.22)
                                    } else {
                                        rgba(239, 68, 68, 0.14)
                                    })
                                    .text_size(px(10.5))
                                    .text_color(look.danger)
                                    .child(b),
                            )
                        })
                    }),
            );
        }

        let trace_rows = [
            (
                "Orchestrator",
                0usize,
                0.0f32,
                0.96f32,
                "1m 34s",
                hex(0xd97757),
            ),
            ("Researcher", 1, 0.02, 0.42, "41s", hex(0xd97757)),
            ("Web search", 2, 0.04, 0.14, "12s", hex(0x2563eb)),
            ("Page reader", 3, 0.08, 0.09, "7.1s", hex(0x2563eb)),
            ("Competitor scan", 2, 0.05, 0.36, "36s", hex(0x374151)),
            ("Pricing scraper", 3, 0.10, 0.17, "17s", hex(0x2563eb)),
        ];

        let panel_content = if self.loading {
            div()
                .p(px(14.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(Skeleton::new().height(px(18.)))
                .child(Skeleton::new().height(px(18.)))
                .child(Skeleton::new().height(px(18.)))
        } else if is_empty {
            div()
                .py(px(36.))
                .flex()
                .justify_center()
                .text_size(px(12.))
                .text_color(look.faint)
                .child("Trace, token usage, and events stream here once the run starts.")
        } else if bottom_tab == "cost" {
            div()
                .px(px(16.))
                .py(px(12.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .children(
                    [
                        ("Orchestrator", "Opus 5.5", "184K tokens", "$0.82"),
                        ("Data analyst", "GPT-6 Sol", "142K tokens", "$0.62"),
                        ("Researcher", "Sonnet 5.5", "126K tokens", "$0.41"),
                        ("Writer", "Opus 5.5", "88K tokens", "$0.39"),
                    ]
                    .into_iter()
                    .map(|(a, m, tok, c)| {
                        div()
                            .h(px(28.))
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(12.))
                            .child(
                                div()
                                    .w(px(180.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child(a),
                            )
                            .child(div().w(px(120.)).text_color(look.muted).child(m))
                            .child(div().w(px(120.)).text_color(look.muted).child(tok))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(look.ink)
                                    .child(c),
                            )
                    }),
                )
        } else if bottom_tab == "events" {
            div()
                .px(px(16.))
                .py(px(12.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .children(
                    [
                        (
                            "01:12",
                            "error",
                            "Claim check failed on source #14 – retrying 17 remaining claims",
                        ),
                        (
                            "00:54",
                            "approval",
                            "Writer waiting for approval on Q4 outlook section",
                        ),
                        (
                            "00:41",
                            "done",
                            "Researcher finished gathering 2025 sales figures",
                        ),
                    ]
                    .into_iter()
                    .map(|(at, kind, txt)| {
                        div()
                            .h(px(26.))
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .text_size(px(12.))
                            .child(div().w(px(46.)).text_color(look.faint).child(at))
                            .child(
                                div()
                                    .px(px(6.))
                                    .py(px(1.))
                                    .rounded(px(4.))
                                    .bg(look.subtle)
                                    .text_size(px(10.5))
                                    .text_color(if kind == "error" {
                                        look.danger
                                    } else {
                                        look.muted
                                    })
                                    .child(kind),
                            )
                            .child(div().text_color(look.ink).child(txt))
                    }),
                )
        } else {
            let mut rows = div().flex().flex_col();
            rows = rows.child(
                div()
                    .h(px(26.))
                    .px(px(16.))
                    .border_b_1()
                    .border_color(look.line)
                    .flex()
                    .items_center()
                    .text_size(px(10.5))
                    .text_color(look.faint)
                    .child(div().w(px(220.)).child("AGENT · CALL"))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .justify_between()
                            .pr(px(60.))
                            .child("0s")
                            .child("30s")
                            .child("1m")
                            .child("1m 30s"),
                    )
                    .child(div().w(px(54.))),
            );
            let bar_purple = if look.is_dark {
                rgba(168, 85, 247, 0.45)
            } else {
                rgba(168, 85, 247, 0.28)
            };
            let bar_cyan = if look.is_dark {
                rgba(56, 189, 248, 0.5)
            } else {
                rgba(56, 189, 248, 0.35)
            };
            for (name, depth, start, len, dur, tint) in trace_rows {
                let left_px = start * 420.;
                let width_px = (len * 420.).max(24.);
                rows = rows.child(
                    div()
                        .h(px(29.))
                        .px(px(16.))
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .w(px(220.))
                                .pl(px(depth as f32 * 14.))
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(
                                    svg()
                                        .path("icons/sparkles.svg")
                                        .size(px(11.))
                                        .text_color(tint),
                                )
                                .child(div().text_size(px(12.)).text_color(look.ink).child(name)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .h_full()
                                .relative()
                                .flex()
                                .items_center()
                                .child(
                                    div()
                                        .ml(px(left_px))
                                        .w(px(width_px))
                                        .h(px(10.))
                                        .rounded(px(4.))
                                        .bg(bar_purple)
                                        .overflow_hidden()
                                        .flex()
                                        .child(div().w(px(width_px * 0.45)).h_full().bg(bar_purple))
                                        .child(div().w(px(width_px * 0.25)).h_full().bg(bar_cyan)),
                                ),
                        )
                        .child(
                            div()
                                .w(px(54.))
                                .flex()
                                .justify_end()
                                .text_size(px(11.5))
                                .text_color(look.muted)
                                .child(dur),
                        ),
                );
            }
            rows
        };

        let bottom_panel = div()
            .h(px(248.))
            .flex_none()
            .border_t_1()
            .border_color(look.line)
            .bg(look.card)
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(42.))
                    .flex_none()
                    .px(px(14.))
                    .border_b_1()
                    .border_color(look.line)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(btab_row)
                    .when(!is_empty && !self.loading, |el| {
                        el.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(14.))
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child("10/17")
                                .child("01:34")
                                .child("578.9K")
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(look.ink)
                                        .child("$2.17"),
                                ),
                        )
                    }),
            )
            .child(div().flex_1().overflow_hidden().child(panel_content));

        let main_content = div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(top_bar)
            .child(canvas)
            .child(bottom_panel);

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .active("Orchestrations")
            .nav(nav)
            .groups(groups)
            .side_cards(false)
            .no_header()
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
            AgentOrchestrationScreen::new("agent_orchestration-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_agent_orchestration_states(cx: &mut TestAppContext) {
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
