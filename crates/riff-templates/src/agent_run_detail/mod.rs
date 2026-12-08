//! `agent-run-detail` — Agent / Run Detail step waterfall inspector screen.
//!
//! Matches upstream `AgentRunDetail`: run header (`Migrate users table`), 2x2
//! live summary cards (`Time 41s`, `Cost €0.76`, `Tokens 46.6K`, `Steps 15 · 1
//! failed`), step waterfall timeline with Thinking/Tool/Sub-agent/Failed bars
//! and blue `now` cursor, and right-side step inspector with Input / Output.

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

use crate::agent_shared::{app_tile, fieldwork_full_nav, hex, kv_row, pixel_mark_bare, rgba};
use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellLayout};

#[derive(Clone, Copy, PartialEq, Eq)]
enum StepKind {
    Llm,
    Tool,
    Agent,
    Failed,
}

struct StepSeed {
    id: &'static str,
    label: &'static str,
    kind: StepKind,
    app: Option<&'static str>,
    depth: usize,
    start: f32,
    dur: f32,
    dur_label: &'static str,
    tokens: Option<&'static str>,
    cost: &'static str,
    input: &'static str,
    output: &'static str,
}

const STEPS: &[StepSeed] = &[
    StepSeed {
        id: "plan",
        label: "Plan the migration",
        kind: StepKind::Llm,
        app: None,
        depth: 0,
        start: 0.0,
        dur: 3.2,
        dur_label: "3.2s",
        tokens: Some("4,120 in · 620 out"),
        cost: "€0.05",
        input: "Plan zero-downtime split of users into accounts and profiles.",
        output: "1. Inspect schema\n2. Write batched SQL migration\n3. Open PR & dry run on staging",
    },
    StepSeed {
        id: "schema",
        label: "Read the schema",
        kind: StepKind::Tool,
        app: Some("github"),
        depth: 0,
        start: 3.2,
        dur: 1.4,
        dur_label: "1.4s",
        tokens: None,
        cost: "€0.00",
        input: "GET /repos/fieldwork-labs/platform/contents/db/schema.sql",
        output: "users (id, email, name, avatar_url, bio, created_at) · 482k rows",
    },
    StepSeed {
        id: "migs",
        label: "Read 14 migrations",
        kind: StepKind::Tool,
        app: Some("github"),
        depth: 0,
        start: 4.6,
        dur: 3.2,
        dur_label: "3.2s",
        tokens: None,
        cost: "€0.00",
        input: "LIST db/migrations/0028..0041",
        output: "14 files read · latest 0041_add_webhook_retries.sql",
    },
    StepSeed {
        id: "write",
        label: "Write migration 0042",
        kind: StepKind::Llm,
        app: None,
        depth: 0,
        start: 7.8,
        dur: 6.3,
        dur_label: "6.3s",
        tokens: Some("18,640 in · 2,104 out"),
        cost: "€0.41",
        input: "Write 0042_split_users with an up and a down step. Copy in batches of 5,000 and keep a view named users for old reads.",
        output: "CREATE TABLE accounts (...);\nCREATE TABLE profiles (...);\nINSERT INTO accounts SELECT ... LIMIT 5000;\nCREATE VIEW users AS SELECT ... ;",
    },
    StepSeed {
        id: "pr",
        label: "Open pull request #491",
        kind: StepKind::Tool,
        app: Some("github"),
        depth: 0,
        start: 14.1,
        dur: 0.9,
        dur_label: "0.9s",
        tokens: None,
        cost: "€0.00",
        input: "POST /pulls · base main · head builder/split-users",
        output: "#491 opened · 3 files changed",
    },
    StepSeed {
        id: "review",
        label: "Reviewer checks the diff",
        kind: StepKind::Agent,
        app: None,
        depth: 0,
        start: 15.0,
        dur: 7.4,
        dur_label: "7.4s",
        tokens: Some("9,820 in · 940 out"),
        cost: "€0.12",
        input: "Review #491 – bugs and data loss first.",
        output: "Approved with one note: add an index on profiles.account_id.",
    },
    StepSeed {
        id: "tests",
        label: "Run the test suite",
        kind: StepKind::Tool,
        app: Some("github"),
        depth: 1,
        start: 15.6,
        dur: 5.2,
        dur_label: "5.2s",
        tokens: None,
        cost: "€0.00",
        input: "Actions · ci.yml",
        output: "214 passed · 0 failed",
    },
    StepSeed {
        id: "comment",
        label: "Write the review",
        kind: StepKind::Llm,
        app: None,
        depth: 1,
        start: 20.8,
        dur: 1.6,
        dur_label: "1.6s",
        tokens: Some("3,400 in · 380 out"),
        cost: "€0.03",
        input: "Summarise the review for #491.",
        output: "Looks good. Add an index on profiles.account_id before production.",
    },
    StepSeed {
        id: "dry1",
        label: "Dry run on staging",
        kind: StepKind::Failed,
        app: Some("postgres"),
        depth: 0,
        start: 22.4,
        dur: 1.6,
        dur_label: "failed",
        tokens: None,
        cost: "€0.00",
        input: "BEGIN; \\i db/migrations/0042_split_users.sql; ROLLBACK;",
        output: "ERROR: Lock timeout – another job held users for 30s",
    },
    StepSeed {
        id: "dry2",
        label: "Dry run on staging (retry)",
        kind: StepKind::Tool,
        app: Some("postgres"),
        depth: 0,
        start: 24.4,
        dur: 9.6,
        dur_label: "9.6s",
        tokens: None,
        cost: "€0.00",
        input: "SET lock_timeout = '5s'; \\i 0042_split_users.sql",
        output: "Dry run passed · 482k rows copied in 9.6s",
    },
    StepSeed {
        id: "idx",
        label: "Add the missing index",
        kind: StepKind::Llm,
        app: None,
        depth: 0,
        start: 34.0,
        dur: 2.5,
        dur_label: "2.5s",
        tokens: Some("6,200 in · 410 out"),
        cost: "€0.08",
        input: "Add CONCURRENTLY index on profiles(account_id).",
        output: "CREATE INDEX CONCURRENTLY idx_profiles_account_id ON profiles(account_id);",
    },
    StepSeed {
        id: "upd",
        label: "Update pull request",
        kind: StepKind::Tool,
        app: Some("github"),
        depth: 0,
        start: 36.5,
        dur: 0.9,
        dur_label: "0.9s",
        tokens: None,
        cost: "€0.00",
        input: "PATCH /pulls/491 · push commit a8f2e1",
        output: "Updated #491",
    },
    StepSeed {
        id: "tests2",
        label: "Run the test suite",
        kind: StepKind::Tool,
        app: Some("github"),
        depth: 0,
        start: 37.4,
        dur: 4.0,
        dur_label: "4.0s",
        tokens: None,
        cost: "€0.00",
        input: "Actions · ci.yml",
        output: "Running… 198 / 214 passed",
    },
];

struct DetailState {
    selected_id: &'static str,
    stopped: bool,
}

impl Default for DetailState {
    fn default() -> Self {
        Self {
            selected_id: "write",
            stopped: false,
        }
    }
}

/// Full-page Agent / Run Detail screen.
#[derive(IntoElement)]
pub struct AgentRunDetailScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl AgentRunDetailScreen {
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

impl RenderOnce for AgentRunDetailScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| DetailState::default());
        let snap = state.read(cx);
        let selected_id = snap.selected_id;
        let stopped = snap.stopped;

        let is_empty = self.empty && !self.loading;
        let (nav, groups) = fieldwork_full_nav(if is_empty { None } else { Some(2) });

        let selected = if is_empty {
            None
        } else {
            STEPS
                .iter()
                .find(|s| s.id == selected_id)
                .or_else(|| STEPS.first())
        };

        let st_stop = state.clone();
        let header = div()
            .px(px(18.))
            .py(px(14.))
            .border_b_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(pixel_mark_bare("builder", hex(0x0190fe), 3.4))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(look.ink)
                                    .child("Migrate users table"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(look.muted)
                                    .child("Builder · Opus 5.5 · started 11:33"),
                            ),
                    ),
            )
            .when(!is_empty && !self.loading, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .h(px(24.))
                                .px(px(9.))
                                .rounded(px(6.))
                                .bg(if look.is_dark {
                                    rgba(1, 144, 254, 0.2)
                                } else {
                                    rgba(1, 144, 254, 0.12)
                                })
                                .flex()
                                .items_center()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if look.is_dark {
                                    hex(0x60b4ff)
                                } else {
                                    hex(0x006fd6)
                                })
                                .child(if stopped { "Stopped" } else { "Running" }),
                        )
                        .child(
                            Button::new(SharedString::from(format!("{id_str}-stop")))
                                .label(if stopped { "Rerun" } else { "Stop" })
                                .icon(ButtonIcon::path(if stopped {
                                    "icons/refresh-cw.svg"
                                } else {
                                    "icons/square.svg"
                                }))
                                .variant(ButtonVariant::Secondary)
                                .size(ButtonSize::Sm)
                                .on_click(move |_, _, cx| {
                                    st_stop.update(cx, |s, cx| {
                                        s.stopped = !s.stopped;
                                        cx.notify();
                                    });
                                }),
                        ),
                )
            });

        let body = if self.loading {
            div()
                .p(px(18.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(Skeleton::new().height(px(110.)).radius(px(10.)))
                .child(Skeleton::new().height(px(32.)).radius(px(6.)))
                .child(Skeleton::new().height(px(32.)).radius(px(6.)))
                .child(Skeleton::new().height(px(32.)).radius(px(6.)))
        } else if is_empty {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p(px(32.))
                .child(
                    EmptyState::new("No steps yet")
                        .icon(ButtonIcon::path("icons/activity.svg"))
                        .text("Thinking, tool calls, and sub-agents appear on the timeline as the run begins."),
                )
        } else {
            let kpi = |lbl: &'static str, val: &'static str, danger: bool| {
                div()
                    .flex_1()
                    .p(px(12.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(look.line)
                    .bg(look.card)
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(div().text_size(px(11.5)).text_color(look.muted).child(lbl))
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if danger { look.danger } else { look.ink })
                            .child(val),
                    )
            };

            let axis_w = 240.0f32;
            let total_s = 70.0f32;
            let now_x = (41.0 / total_s) * axis_w;

            let mut rows = div().relative().flex().flex_col().gap(px(2.));
            for (idx, step) in STEPS.iter().enumerate() {
                let is_sel = selected.is_some_and(|s| s.id == step.id);
                let st_pick = state.clone();
                let sid = step.id;
                let (bar_bg, bar_border): (Hsla, Hsla) = match step.kind {
                    StepKind::Llm => (
                        if look.is_dark {
                            rgba(168, 85, 247, 0.25)
                        } else {
                            rgba(168, 85, 247, 0.16)
                        },
                        hex(0xa855f7),
                    ),
                    StepKind::Tool => (
                        if look.is_dark {
                            rgba(14, 165, 233, 0.24)
                        } else {
                            rgba(14, 165, 233, 0.14)
                        },
                        hex(0x0ea5e9),
                    ),
                    StepKind::Agent => (look.subtle, look.line_strong),
                    StepKind::Failed => (
                        if look.is_dark {
                            rgba(239, 68, 68, 0.25)
                        } else {
                            rgba(239, 68, 68, 0.14)
                        },
                        look.danger,
                    ),
                };
                let left_px = (step.start / total_s) * axis_w;
                let width_px = ((step.dur / total_s) * axis_w).max(6.);

                let lead_icon = if let Some(app) = step.app {
                    app_tile(app, 18., &look)
                } else if step.kind == StepKind::Agent {
                    pixel_mark_bare("reviewer", hex(0xa651f0), 2.8)
                } else {
                    svg()
                        .path("icons/brain.svg")
                        .size(px(14.))
                        .text_color(hex(0x9333ea))
                        .into_any_element()
                };

                rows = rows.child(
                    div()
                        .id((SharedString::from(format!("{id_str}-step")), idx))
                        .h(px(30.))
                        .px(px(8.))
                        .rounded(px(7.))
                        .cursor(CursorStyle::PointingHand)
                        .when(is_sel, |el| el.bg(look.chip))
                        .when(!is_sel, |el| el.hover(|s| s.bg(look.hover)))
                        .on_click(move |_, _, cx| {
                            st_pick.update(cx, |s, cx| {
                                s.selected_id = sid;
                                cx.notify();
                            });
                        })
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .w(px(184.))
                                .pl(px(step.depth as f32 * 16.))
                                .flex_none()
                                .overflow_hidden()
                                .flex()
                                .items_center()
                                .gap(px(7.))
                                .child(lead_icon)
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .text_size(px(12.))
                                        .text_color(look.ink)
                                        .child(step.label),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .h_full()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .ml(px(left_px))
                                        .w(px(width_px))
                                        .h(px(14.))
                                        .rounded(px(4.))
                                        .bg(bar_bg)
                                        .border_1()
                                        .border_color(bar_border),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(if step.kind == StepKind::Failed {
                                            look.danger
                                        } else {
                                            look.muted
                                        })
                                        .child(step.dur_label),
                                ),
                        ),
                );
            }

            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .child(kpi("Time", "41s", false))
                                .child(kpi("Cost", "€0.76", false)),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .child(kpi("Tokens", "46.6K", false))
                                .child(kpi("Steps", "15 · 1 failed", true)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(12.))
                        .text_size(px(11.))
                        .text_color(look.muted)
                        .children(
                            [
                                ("Thinking", hex(0xa855f7)),
                                ("Tool call", hex(0x0ea5e9)),
                                ("Sub-agent", look.line_strong),
                                ("Failed", look.danger),
                            ]
                            .into_iter()
                            .map(|(lbl, col)| {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .child(
                                        div()
                                            .size(px(8.))
                                            .rounded(px(2.))
                                            .border_1()
                                            .border_color(col),
                                    )
                                    .child(lbl)
                            }),
                        ),
                )
                .child(
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            div()
                                .pl(px(196.))
                                .flex()
                                .justify_between()
                                .text_size(px(10.5))
                                .text_color(look.faint)
                                .child("0s")
                                .child("10s")
                                .child("20s")
                                .child("30s")
                                .child("40s")
                                .child("50s")
                                .child("1m"),
                        )
                        .child(rows)
                        // Blue "now" cursor line at 41s
                        .child(
                            div()
                                .absolute()
                                .top(px(18.))
                                .bottom_0()
                                .left(px(196. + now_x))
                                .w(px(1.5))
                                .bg(hex(0x0190fe)),
                        ),
                )
        };

        let main_content = div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(header)
            .child(div().flex_1().overflow_hidden().child(body));

        let panel_title: SharedString = selected.map(|s| s.label).unwrap_or("Step").into();
        let panel_body = if self.loading {
            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(Skeleton::new().width(px(180.)).height(px(18.)))
                .child(Skeleton::new().height(px(80.)).radius(px(8.)))
                .child(Skeleton::new().height(px(90.)).radius(px(8.)))
        } else if let Some(step) = selected {
            let kind_lbl = match step.kind {
                StepKind::Llm => "Thinking",
                StepKind::Tool => "Tool call",
                StepKind::Agent => "Sub-agent",
                StepKind::Failed => "Failed tool",
            };
            let badge_bg = if step.kind == StepKind::Failed {
                if look.is_dark {
                    rgba(239, 68, 68, 0.2)
                } else {
                    rgba(239, 68, 68, 0.12)
                }
            } else if look.is_dark {
                rgba(16, 185, 129, 0.2)
            } else {
                rgba(16, 185, 129, 0.12)
            };
            let badge_fg = if step.kind == StepKind::Failed {
                look.danger
            } else {
                look.success
            };

            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(
                    div()
                        .flex()
                        .items_start()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .size(px(30.))
                                        .rounded(px(8.))
                                        .bg(look.subtle)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            svg()
                                                .path("icons/brain.svg")
                                                .size(px(15.))
                                                .text_color(hex(0x9333ea)),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_size(px(13.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(look.ink)
                                                .child(step.label),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .text_color(look.muted)
                                                .child(kind_lbl),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .px(px(8.))
                                .py(px(2.))
                                .rounded(px(5.))
                                .bg(badge_bg)
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(badge_fg)
                                .child(if step.kind == StepKind::Failed {
                                    "Failed"
                                } else {
                                    "Done"
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(kv_row(
                            "Started",
                            div()
                                .text_size(px(12.5))
                                .text_color(look.ink)
                                .child(format!("+{:.1}s", step.start))
                                .into_any_element(),
                            &look,
                        ))
                        .child(kv_row(
                            "Took",
                            div()
                                .text_size(px(12.5))
                                .text_color(look.ink)
                                .child(step.dur_label)
                                .into_any_element(),
                            &look,
                        ))
                        .when_some(step.tokens, |el, tok| {
                            el.child(kv_row(
                                "Tokens",
                                div()
                                    .text_size(px(12.5))
                                    .text_color(look.ink)
                                    .child(tok)
                                    .into_any_element(),
                                &look,
                            ))
                        })
                        .child(kv_row(
                            "Cost",
                            div()
                                .text_size(px(12.5))
                                .text_color(look.ink)
                                .child(step.cost)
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
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child("Input")
                                .child("Copy"),
                        )
                        .child(
                            div()
                                .p(px(12.))
                                .rounded(px(9.))
                                .bg(look.subtle)
                                .text_size(px(11.5))
                                .line_height(px(17.))
                                .text_color(look.text)
                                .child(step.input),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child("Output")
                                .child("Copy"),
                        )
                        .child(
                            div()
                                .p(px(12.))
                                .rounded(px(9.))
                                .bg(look.subtle)
                                .text_size(px(11.5))
                                .line_height(px(17.))
                                .text_color(look.text)
                                .child(step.output),
                        ),
                )
        } else {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p(px(20.))
                .child(
                    EmptyState::new("No step selected")
                        .icon(ButtonIcon::path("icons/activity.svg"))
                        .text("Pick any bar on the waterfall to inspect its inputs and outputs."),
                )
        };

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .active("Agents")
            .nav(nav)
            .groups(groups)
            .side_cards(false)
            .no_header()
            .panel_width(345.)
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
            AgentRunDetailScreen::new("ard-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_agent_run_detail_states(cx: &mut TestAppContext) {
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
