//! `agent-schedules` — Agent / Schedules recurring jobs screen.
//!
//! Matches upstream `AgentSchedules`: `Around now` timeline card showing recent
//! and upcoming scheduled runs, list of schedules with cadence, next-run label,
//! and interactive pause switches, plus right-side schedule detail panel with
//! `Run now`, `Pause`, prompt, upcoming runs (`Skip`), and recent run history.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, CursorStyle, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px,
};
use riff_ui::button::{Button, ButtonIcon, ButtonSize, ButtonVariant};
use riff_ui::empty_state::EmptyState;
use riff_ui::skeleton::Skeleton;
use riff_ui::switch::Switch;
use riff_ui::theme::RiffTheme;

use crate::agent_shared::{fieldwork_compact_nav, hex, rgba};
use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellLayout};

struct ScheduleSeed {
    id: &'static str,
    name: &'static str,
    project: &'static str,
    color: u32,
    cadence: &'static str,
    next_run: &'static str,
    cost: &'static str,
    prompt: &'static str,
    default_paused: bool,
    upcoming: &'static [(&'static str, &'static str)],
    history: &'static [(&'static str, &'static str, &'static str)],
}

const SCHEDULES: &[ScheduleSeed] = &[
    ScheduleSeed {
        id: "scan",
        name: "Competitor scan",
        project: "Northwind",
        color: 0xf97316,
        cadence: "Every Monday at 11:33",
        next_run: "Today 11:33",
        cost: "€3.10 per run",
        prompt: "Check the nine makers' sites and shops for new prices, models and campaigns – and tell me what changed since last week.",
        default_paused: false,
        upcoming: &[
            ("Today 11:33", "in a moment"),
            ("Dec 14 11:33", "in 7 days"),
        ],
        history: &[
            (
                "2 makers cut prices, 1 new model",
                "Nov 30 11:33 · €3.42",
                "Done",
            ),
            ("Nothing changed", "Nov 23 11:33 · €2.80", "Done"),
            (
                "Three shops blocked the browser",
                "Nov 16 11:33 · €1.20",
                "Failed",
            ),
        ],
    },
    ScheduleSeed {
        id: "triage",
        name: "Inbox triage",
        project: "Platform",
        color: 0xa855f7,
        cadence: "Every 2 hours, 8:00 – 20:00",
        next_run: "Today 12:00",
        cost: "€0.18 per run",
        prompt: "Sort new support emails: answer the easy ones, label the rest and put anything urgent in my Inbox.",
        default_paused: false,
        upcoming: &[("Today 12:00", "in 27 min"), ("Today 14:00", "in 2 hours")],
        history: &[
            ("Answered 6, labeled 11", "Today 10:00 · €0.21", "Done"),
            (
                "1 refund over 50 € waits for you",
                "Today 08:00 · €0.16",
                "Needs you",
            ),
        ],
    },
    ScheduleSeed {
        id: "standup",
        name: "Standup notes",
        project: "Platform",
        color: 0xa855f7,
        cadence: "Every weekday at 16:30",
        next_run: "Today 16:30",
        cost: "€0.24 per run",
        prompt: "Summarise merged PRs and open blockers and post them in #platform before standup.",
        default_paused: false,
        upcoming: &[
            ("Today 16:30", "in 5 hours"),
            ("Tomorrow 16:30", "in 1 day"),
        ],
        history: &[(
            "Posted 4 merged PRs and 1 blocker",
            "Fri 16:30 · €0.22",
            "Done",
        )],
    },
    ScheduleSeed {
        id: "numbers",
        name: "Northwind numbers",
        project: "Northwind",
        color: 0xf97316,
        cadence: "Every weekday at 7:45",
        next_run: "Tomorrow 07:45",
        cost: "€0.42 per run",
        prompt: "Refresh the client dashboard so it's ready before their team opens it at 8:30.",
        default_paused: false,
        upcoming: &[
            ("Tomorrow 07:45", "in 20 hours"),
            ("Wed 07:45", "in 2 days"),
        ],
        history: &[(
            "Dashboard ready 4 minutes later",
            "Today 07:45 · €0.40",
            "Done",
        )],
    },
    ScheduleSeed {
        id: "weekly",
        name: "Weekly update",
        project: "Northwind",
        color: 0xf97316,
        cadence: "Every Friday at 16:00",
        next_run: "Fri 16:00",
        cost: "€0.35 per run",
        prompt: "Draft the Friday summary for Northwind and queue it in Inbox for approval.",
        default_paused: false,
        upcoming: &[("Fri 16:00", "in 4 days")],
        history: &[(
            "Sent week 46 update after approval",
            "Nov 28 16:00 · €0.38",
            "Done",
        )],
    },
    ScheduleSeed {
        id: "invoices",
        name: "Invoice reminders",
        project: "Internal",
        color: 0x9ca3af,
        cadence: "On the 1st of every month",
        next_run: "Jan 1 09:00",
        cost: "€0.12 per run",
        prompt: "Check overdue invoices in Stripe and draft polite reminders.",
        default_paused: false,
        upcoming: &[("Jan 1 09:00", "in 25 days")],
        history: &[(
            "Checked 18 invoices – 2 reminders drafted",
            "Dec 1 09:00 · €0.11",
            "Done",
        )],
    },
    ScheduleSeed {
        id: "evals",
        name: "Nightly evals",
        project: "Evalkit",
        color: 0x10b981,
        cadence: "Every night at 2:00",
        next_run: "Paused",
        cost: "€1.45 per run",
        prompt: "Run the 25 support prompt test cases against the latest staging model.",
        default_paused: true,
        upcoming: &[],
        history: &[("23 / 25 passed (92%)", "Dec 3 02:00 · €1.42", "Done")],
    },
];

struct SchedulesState {
    selected_id: &'static str,
    paused_ids: Vec<&'static str>,
    run_now_toast: Option<SharedString>,
}

impl Default for SchedulesState {
    fn default() -> Self {
        Self {
            selected_id: "scan",
            paused_ids: vec!["evals"],
            run_now_toast: None,
        }
    }
}

/// Full-page Agent / Schedules screen.
#[derive(IntoElement)]
pub struct AgentSchedulesScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl AgentSchedulesScreen {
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

impl RenderOnce for AgentSchedulesScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| SchedulesState::default());
        let snap = state.read(cx);
        let selected_id = snap.selected_id;
        let paused_ids = snap.paused_ids.clone();
        let toast = snap.run_now_toast.clone();

        let is_empty = self.empty && !self.loading;
        let (nav, groups) = fieldwork_compact_nav(if is_empty { None } else { Some(5) });

        let is_paused = |id: &str| paused_ids.contains(&id);
        let active_count = SCHEDULES.iter().filter(|s| !is_paused(s.id)).count();
        let selected = if is_empty {
            None
        } else {
            SCHEDULES
                .iter()
                .find(|s| s.id == selected_id)
                .or_else(|| SCHEDULES.first())
        };

        let header = div()
            .h(px(48.))
            .flex_none()
            .px(px(20.))
            .border_b_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.ink)
                    .child("Schedules"),
            )
            .when(!is_empty && !self.loading, |el| {
                el.child(
                    div()
                        .text_size(px(12.5))
                        .text_color(look.faint)
                        .child(format!("{active_count} / {}", SCHEDULES.len())),
                )
            });

        let body = if self.loading {
            div()
                .p(px(20.))
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(Skeleton::new().height(px(150.)).radius(px(12.)))
                .child(Skeleton::new().height(px(36.)).radius(px(8.)))
                .child(Skeleton::new().height(px(36.)).radius(px(8.)))
                .child(Skeleton::new().height(px(36.)).radius(px(8.)))
        } else if is_empty {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p(px(32.))
                .child(
                    EmptyState::new("No schedules yet")
                        .icon(ButtonIcon::path("icons/calendar.svg"))
                        .text("Ask your agent in Thread to repeat any task on a rhythm — every morning, every two hours, or monthly.")
                        .action(
                            Button::new(SharedString::from(format!("{id_str}-ask")))
                                .label("Ask in Thread")
                                .size(ButtonSize::Sm),
                        ),
                )
        } else {
            // Around now timeline card
            let markers = [
                (14.0f32, hex(0xf97316), true),
                (26.0, hex(0xa855f7), true),
                (118.0, hex(0xa855f7), true),
                (190.0, hex(0xf97316), false),
                (212.0, hex(0xa855f7), false),
                (295.0, hex(0xa855f7), false),
                (372.0, hex(0xa855f7), false),
                (394.0, hex(0xa855f7), false),
                (452.0, hex(0xa855f7), false),
            ];
            let mut timeline = div()
                .h(px(74.))
                .w_full()
                .relative()
                .border_t_1()
                .border_b_1()
                .border_color(look.line);
            for (x, col, filled) in markers {
                timeline = timeline.child(
                    div()
                        .absolute()
                        .left(px(x))
                        .top_0()
                        .bottom_0()
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(
                            div()
                                .mt(px(-3.))
                                .size(px(6.))
                                .rounded_full()
                                .when(filled, |el| el.bg(col))
                                .when(!filled, |el| el.bg(look.card).border_1().border_color(col)),
                        )
                        .child(div().flex_1().w(px(1.)).bg(look.line)),
                );
            }
            // Live "now" dot
            timeline = timeline.child(
                div()
                    .absolute()
                    .left(px(184.))
                    .bottom(px(10.))
                    .size(px(8.))
                    .rounded_full()
                    .bg(hex(0x0190fe)),
            );

            let mut list = div().flex().flex_col().gap(px(2.));
            for (idx, sc) in SCHEDULES.iter().enumerate() {
                let paused = is_paused(sc.id) || (sc.default_paused && paused_ids.contains(&sc.id));
                let is_sel = selected.is_some_and(|s| s.id == sc.id);
                let st_pick = state.clone();
                let st_sw = state.clone();
                let sid = sc.id;
                list = list.child(
                    div()
                        .id((SharedString::from(format!("{id_str}-sc")), idx))
                        .px(px(12.))
                        .py(px(10.))
                        .rounded(px(9.))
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
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(9.))
                                .child(
                                    div()
                                        .size(px(7.))
                                        .flex_none()
                                        .rounded(px(2.))
                                        .when(!paused, |el| el.bg(hex(sc.color)))
                                        .when(paused, |el| {
                                            el.border_1().border_color(hex(sc.color))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if paused { look.muted } else { look.ink })
                                        .child(sc.name),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .text_size(px(12.))
                                        .text_color(look.faint)
                                        .child(sc.cadence),
                                ),
                        )
                        .child(
                            div()
                                .flex_none()
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(if paused { look.faint } else { look.ink })
                                        .child(if paused { "Paused" } else { sc.next_run }),
                                )
                                .child(
                                    Switch::new(SharedString::from(format!("{id_str}-sw-{idx}")))
                                        .checked(!paused)
                                        .on_change(move |enabled, _, cx| {
                                            st_sw.update(cx, |s, cx| {
                                                if enabled {
                                                    s.paused_ids.retain(|p| *p != sid);
                                                } else if !s.paused_ids.contains(&sid) {
                                                    s.paused_ids.push(sid);
                                                }
                                                cx.notify();
                                            });
                                        }),
                                ),
                        ),
                );
            }

            div()
                .p(px(20.))
                .flex()
                .flex_col()
                .gap(px(18.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.muted)
                                .child("Around now"),
                        )
                        .child(
                            div()
                                .p(px(14.))
                                .rounded(px(12.))
                                .border_1()
                                .border_color(look.line)
                                .bg(look.card)
                                .flex()
                                .flex_col()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .text_size(px(12.))
                                        .child(div().text_color(look.muted).child("Agent activity"))
                                        .child(
                                            div()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .child("2 actions / 10 min"),
                                        ),
                                )
                                .child(timeline)
                                .child(
                                    div()
                                        .flex()
                                        .justify_between()
                                        .text_size(px(10.5))
                                        .text_color(look.faint)
                                        .child("08:00")
                                        .child("10:00")
                                        .child("12:00")
                                        .child("14:00")
                                        .child("16:00")
                                        .child("18:00"),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(look.muted)
                                        .child("Next: Competitor scan · 11:33, in a moment"),
                                ),
                        ),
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
                                .child("Schedules"),
                        )
                        .child(list),
                )
        };

        let main_content = div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(header)
            .child(div().flex_1().overflow_hidden().child(body));

        let panel_title: SharedString = selected.map(|s| s.name).unwrap_or("Schedule").into();
        let panel_body = if self.loading {
            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(Skeleton::new().width(px(170.)).height(px(18.)))
                .child(Skeleton::new().height(px(64.)).radius(px(10.)))
                .child(Skeleton::new().height(px(90.)).radius(px(10.)))
        } else if let Some(sc) = selected {
            let paused = is_paused(sc.id);
            let sid = sc.id;
            let sname = sc.name;
            let st_run = state.clone();
            let st_pause = state.clone();

            let mut next_box = div()
                .rounded(px(10.))
                .border_1()
                .border_color(look.line)
                .bg(look.card)
                .flex()
                .flex_col();
            if sc.upcoming.is_empty() || paused {
                next_box = next_box.child(
                    div()
                        .p(px(12.))
                        .text_size(px(12.))
                        .text_color(look.muted)
                        .child("Paused — no upcoming runs queued."),
                );
            } else {
                for (i, (at, rel)) in sc.upcoming.iter().enumerate() {
                    next_box = next_box.child(
                        div()
                            .px(px(12.))
                            .py(px(10.))
                            .when(i > 0, |el| el.border_t_1().border_color(look.line))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .text_size(px(12.5))
                                    .child(
                                        div()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.ink)
                                            .child(*at),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(look.faint)
                                            .child(*rel),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(look.muted)
                                    .child("Skip"),
                            ),
                    );
                }
            }

            let mut hist_box = div()
                .rounded(px(10.))
                .border_1()
                .border_color(look.line)
                .bg(look.card)
                .flex()
                .flex_col();
            for (i, (summary, meta, status)) in sc.history.iter().enumerate() {
                let (bg, fg) = match *status {
                    "Failed" => (
                        if look.is_dark {
                            rgba(239, 68, 68, 0.2)
                        } else {
                            rgba(239, 68, 68, 0.12)
                        },
                        look.danger,
                    ),
                    "Needs you" => (
                        if look.is_dark {
                            rgba(245, 158, 11, 0.2)
                        } else {
                            rgba(245, 158, 11, 0.14)
                        },
                        look.warning,
                    ),
                    _ => (look.subtle, look.muted),
                };
                hist_box = hist_box.child(
                    div()
                        .px(px(12.))
                        .py(px(10.))
                        .when(i > 0, |el| el.border_t_1().border_color(look.line))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child(*summary),
                                )
                                .child(
                                    div().text_size(px(11.)).text_color(look.muted).child(*meta),
                                ),
                        )
                        .child(
                            div()
                                .flex_none()
                                .px(px(7.))
                                .py(px(2.))
                                .rounded(px(5.))
                                .bg(bg)
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(fg)
                                .child(*status),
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
                        .gap(px(3.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(div().size(px(8.)).rounded(px(2.)).bg(hex(sc.color)))
                                .child(
                                    div()
                                        .text_size(px(14.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(look.ink)
                                        .child(sc.name),
                                ),
                        )
                        .child(
                            div()
                                .pl(px(16.))
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child(format!("{} · {}", sc.cadence, sc.project)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    Button::new(SharedString::from(format!("{id_str}-run-now")))
                                        .label("Run now")
                                        .icon(ButtonIcon::path("icons/play.svg"))
                                        .size(ButtonSize::Sm)
                                        .on_click(move |_, _, cx| {
                                            st_run.update(cx, |s, cx| {
                                                s.run_now_toast =
                                                    Some(format!("Started {sname}").into());
                                                cx.notify();
                                            });
                                        }),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("{id_str}-pause")))
                                        .label(if paused { "Resume" } else { "Pause" })
                                        .icon(ButtonIcon::path(if paused {
                                            "icons/play.svg"
                                        } else {
                                            "icons/pause.svg"
                                        }))
                                        .variant(ButtonVariant::Secondary)
                                        .size(ButtonSize::Sm)
                                        .on_click(move |_, _, cx| {
                                            st_pause.update(cx, |s, cx| {
                                                if s.paused_ids.contains(&sid) {
                                                    s.paused_ids.retain(|p| *p != sid);
                                                } else {
                                                    s.paused_ids.push(sid);
                                                }
                                                cx.notify();
                                            });
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(look.muted)
                                .child(sc.cost),
                        ),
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
                                .child("What it does"),
                        )
                        .child(
                            div()
                                .pl(px(12.))
                                .border_l_2()
                                .border_color(look.line_strong)
                                .text_size(px(12.5))
                                .line_height(px(19.))
                                .text_color(look.text)
                                .child(sc.prompt),
                        ),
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
                                .child("Next runs"),
                        )
                        .child(next_box),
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
                                .child("Last runs"),
                        )
                        .child(hist_box),
                )
        } else {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p(px(20.))
                .child(
                    EmptyState::new("No schedule open")
                        .icon(ButtonIcon::path("icons/calendar.svg"))
                        .text("Pick any schedule to run it now, pause it, or check its last runs."),
                )
        };

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .active("Schedules")
            .nav(nav)
            .groups(groups)
            .side_cards(false)
            .no_header()
            .panel_width(355.)
            .panel(panel_title, panel_body)
            .child(main_content);
        if let Some(msg) = toast {
            shell = shell.toast(msg);
        }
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
            AgentSchedulesScreen::new("as-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_agent_schedules_states(cx: &mut TestAppContext) {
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
