//! `agent-usage` — Agent / Usage monthly spend & budget breakdown screen.
//!
//! Matches upstream `AgentUsage`: hero spend card (`€270.40 of €500 · 54%`,
//! forecast line, budget threshold & cumulative spend chart, 2x2 metrics grid),
//! interactive `Projects` / `Models` breakdown list, and right-side project /
//! model detail panel with day-by-day bar chart and top-cost tasks.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, CursorStyle, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, svg,
};
use riff_ui::button::ButtonIcon;
use riff_ui::empty_state::EmptyState;
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::agent_shared::{fieldwork_compact_nav, hex};
use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellLayout};

struct BucketSeed {
    id: &'static str,
    name: &'static str,
    amount: &'static str,
    pct_label: &'static str,
    delta: &'static str,
    delta_up: bool,
    color: u32,
    days: &'static [u32],
    tasks: &'static [(&'static str, &'static str, &'static str)],
}

const PROJECTS: &[BucketSeed] = &[
    BucketSeed {
        id: "northwind",
        name: "Northwind",
        amount: "€118.40",
        pct_label: "44% of November",
        delta: "↑23%",
        delta_up: true,
        color: 0xf97316,
        days: &[5, 4, 2, 6, 2, 1, 6, 7, 3, 2, 5, 2, 1, 6, 5, 14, 6, 0, 0],
        tasks: &[
            ("Competitor scan", "6 runs", "€31.20"),
            ("Ingest pipeline", "41 runs", "€27.80"),
            ("Client dashboard", "18 runs", "€22.60"),
            ("Weekly update", "3 runs", "€4.10"),
        ],
    },
    BucketSeed {
        id: "platform",
        name: "Platform",
        amount: "€82.10",
        pct_label: "30% of November",
        delta: "↓7%",
        delta_up: false,
        color: 0xa855f7,
        days: &[4, 5, 4, 3, 5, 4, 6, 3, 5, 4, 4, 5, 3, 4, 5, 4, 4, 0, 0],
        tasks: &[
            ("Billing webhooks", "52 runs", "€29.40"),
            ("API migration", "23 runs", "€24.90"),
            ("Support triage", "118 runs", "€15.30"),
        ],
    },
    BucketSeed {
        id: "evalkit",
        name: "Evalkit",
        amount: "€46.30",
        pct_label: "17% of November",
        delta: "↑102%",
        delta_up: true,
        color: 0x10b981,
        days: &[1, 2, 1, 3, 2, 1, 4, 2, 3, 2, 5, 4, 3, 2, 4, 3, 4, 0, 0],
        tasks: &[
            ("Benchmark suite", "9 runs", "€30.70"),
            ("Launch post", "4 runs", "€6.20"),
        ],
    },
    BucketSeed {
        id: "internal",
        name: "Internal",
        amount: "€23.60",
        pct_label: "9% of November",
        delta: "↓22%",
        delta_up: false,
        color: 0x9ca3af,
        days: &[2, 1, 2, 1, 1, 2, 1, 2, 1, 1, 2, 1, 1, 2, 1, 1, 1, 0, 0],
        tasks: &[("Expense reports", "12 runs", "€9.80")],
    },
];

const MODELS: &[BucketSeed] = &[
    BucketSeed {
        id: "opus",
        name: "Claude Opus 5.5",
        amount: "€141.20",
        pct_label: "52% of November",
        delta: "↑26%",
        delta_up: true,
        color: 0xa855f7,
        days: &[6, 7, 5, 8, 6, 5, 9, 7, 6, 8, 7, 6, 8, 9, 10, 12, 7, 0, 0],
        tasks: &[
            ("Competitor scan", "6 runs", "€29.90"),
            ("Benchmark suite", "9 runs", "€27.10"),
        ],
    },
    BucketSeed {
        id: "sonnet",
        name: "Claude Sonnet 5.5",
        amount: "€96.80",
        pct_label: "36% of November",
        delta: "↓2%",
        delta_up: false,
        color: 0x0190fe,
        days: &[5, 4, 5, 6, 4, 5, 4, 5, 6, 4, 5, 5, 4, 5, 6, 5, 4, 0, 0],
        tasks: &[
            ("Billing webhooks", "52 runs", "€24.10"),
            ("Support triage", "118 runs", "€14.90"),
        ],
    },
    BucketSeed {
        id: "gpt",
        name: "GPT-6 Mini",
        amount: "€32.40",
        pct_label: "12% of November",
        delta: "↓11%",
        delta_up: false,
        color: 0x10b981,
        days: &[2, 2, 1, 2, 2, 1, 2, 2, 1, 2, 2, 1, 2, 2, 2, 1, 2, 0, 0],
        tasks: &[("Expense reports", "12 runs", "€9.80")],
    },
];

struct UsageState {
    view: &'static str,
    selected_id: &'static str,
}

impl Default for UsageState {
    fn default() -> Self {
        Self {
            view: "projects",
            selected_id: "northwind",
        }
    }
}

/// Full-page Agent / Usage screen.
#[derive(IntoElement)]
pub struct AgentUsageScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl AgentUsageScreen {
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

impl RenderOnce for AgentUsageScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| UsageState::default());
        let snap = state.read(cx);
        let view = snap.view;
        let selected_id = snap.selected_id;

        let is_empty = self.empty && !self.loading;
        let (nav, groups) = fieldwork_compact_nav(if is_empty { None } else { Some(5) });

        let buckets = if is_empty {
            &[][..]
        } else if view == "models" {
            MODELS
        } else {
            PROJECTS
        };
        let selected = buckets
            .iter()
            .find(|b| b.id == selected_id)
            .or_else(|| buckets.first());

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
                    .child("Usage"),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(look.faint)
                    .child("November"),
            );

        let body = if self.loading {
            div()
                .p(px(20.))
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(Skeleton::new().height(px(260.)).radius(px(12.)))
                .child(Skeleton::new().height(px(140.)).radius(px(12.)))
        } else if is_empty {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p(px(32.))
                .child(
                    EmptyState::new("No spend this month")
                        .icon(ButtonIcon::path("icons/chart-bar.svg"))
                        .text("Daily spend, budget pacing, and per-project totals appear here as your agents run."),
                )
        } else {
            // Cumulative monthly curve bars (clean visual curve up to Nov 19 + budget rule)
            let curve_h = [
                4., 7., 10., 14., 18., 21., 26., 31., 34., 37., 41., 45., 48., 53., 57., 62., 67.,
                71., 76.,
            ];
            let mut curve_bars = div()
                .h(px(96.))
                .w_full()
                .relative()
                .border_b_1()
                .border_color(look.line)
                .flex()
                .items_end()
                .gap(px(4.))
                .child(
                    div()
                        .absolute()
                        .top(px(14.))
                        .left_0()
                        .right_0()
                        .border_t_1()
                        .border_color(look.line_strong)
                        .flex()
                        .justify_end()
                        .child(
                            div()
                                .mt(px(-16.))
                                .text_size(px(11.))
                                .text_color(look.faint)
                                .child("Budget €500"),
                        ),
                );
            let bar_tint = Hsla {
                a: if look.is_dark { 0.35 } else { 0.22 },
                ..hex(0x0190fe)
            };
            for (i, h) in curve_h.iter().enumerate() {
                let last = i + 1 == curve_h.len();
                curve_bars =
                    curve_bars.child(div().w(px(10.)).h(px(*h)).rounded_t(px(2.)).bg(if last {
                        hex(0x0190fe)
                    } else {
                        bar_tint
                    }));
            }

            let st_proj = state.clone();
            let st_mod = state.clone();
            let mut rows_card = div()
                .rounded(px(12.))
                .border_1()
                .border_color(look.line)
                .bg(look.card)
                .overflow_hidden()
                .flex()
                .flex_col();
            for (idx, b) in buckets.iter().enumerate() {
                let is_sel = selected.is_some_and(|s| s.id == b.id);
                let st_pick = state.clone();
                let bid = b.id;
                rows_card = rows_card.child(
                    div()
                        .id((SharedString::from(format!("{id_str}-bkt")), idx))
                        .px(px(14.))
                        .py(px(11.))
                        .when(idx > 0, |el| el.border_t_1().border_color(look.line))
                        .cursor(CursorStyle::PointingHand)
                        .when(is_sel, |el| el.bg(look.subtle))
                        .when(!is_sel, |el| el.hover(|s| s.bg(look.hover)))
                        .on_click(move |_, _, cx| {
                            st_pick.update(cx, |s, cx| {
                                s.selected_id = bid;
                                cx.notify();
                            });
                        })
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(div().size(px(8.)).rounded(px(2.)).bg(hex(b.color)))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child(b.name),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(14.))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child(b.amount),
                                )
                                .child(
                                    div()
                                        .w(px(46.))
                                        .flex()
                                        .justify_end()
                                        .text_size(px(11.5))
                                        .text_color(if b.delta_up {
                                            look.warning
                                        } else {
                                            look.muted
                                        })
                                        .child(b.delta),
                                )
                                .child(
                                    svg()
                                        .path("icons/chevron-right.svg")
                                        .size(px(12.))
                                        .text_color(look.faint),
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
                        .p(px(16.))
                        .rounded(px(12.))
                        .border_1()
                        .border_color(look.line)
                        .bg(look.card)
                        .flex()
                        .flex_col()
                        .gap(px(14.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(look.muted)
                                        .child("Spent in November"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_baseline()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .text_size(px(28.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(look.ink)
                                                .child("€270.40"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .text_color(look.muted)
                                                .child("of €500 · 54%"),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(look.muted)
                                        .child("On track for €427 by Nov 30"),
                                ),
                        )
                        .child(curve_bars)
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .text_size(px(10.5))
                                .text_color(look.faint)
                                .child("Nov 1")
                                .child("Nov 8")
                                .child("Nov 15")
                                .child("Nov 23")
                                .child("Nov 30"),
                        )
                        .child(
                            div()
                                .pt(px(10.))
                                .border_t_1()
                                .border_color(look.line)
                                .flex()
                                .flex_col()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .flex()
                                        .child(
                                            div()
                                                .flex_1()
                                                .flex()
                                                .flex_col()
                                                .gap(px(2.))
                                                .child(
                                                    div()
                                                        .text_size(px(11.5))
                                                        .text_color(look.muted)
                                                        .child("Tasks"),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(14.))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(look.ink)
                                                        .child("186"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .flex()
                                                .flex_col()
                                                .gap(px(2.))
                                                .child(
                                                    div()
                                                        .text_size(px(11.5))
                                                        .text_color(look.muted)
                                                        .child("Runs"),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(14.))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(look.ink)
                                                        .child("1,284"),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .child(
                                            div()
                                                .flex_1()
                                                .flex()
                                                .flex_col()
                                                .gap(px(2.))
                                                .child(
                                                    div()
                                                        .text_size(px(11.5))
                                                        .text_color(look.muted)
                                                        .child("Per task"),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(14.))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(look.ink)
                                                        .child("€1.45"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .flex()
                                                .flex_col()
                                                .gap(px(2.))
                                                .child(
                                                    div()
                                                        .text_size(px(11.5))
                                                        .text_color(look.muted)
                                                        .child("Tokens"),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(14.))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(look.ink)
                                                        .child("48.2M"),
                                                ),
                                        ),
                                ),
                        ),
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
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.muted)
                                        .child("Where it went"),
                                )
                                .child(
                                    div()
                                        .p(px(2.))
                                        .rounded(px(8.))
                                        .bg(look.subtle)
                                        .flex()
                                        .gap(px(2.))
                                        .child(
                                            div()
                                                .id(SharedString::from(format!("{id_str}-v-proj")))
                                                .h(px(24.))
                                                .px(px(10.))
                                                .rounded(px(6.))
                                                .cursor(CursorStyle::PointingHand)
                                                .when(view == "projects", |el| {
                                                    el.bg(look.card)
                                                        .shadow(look.card_shadow.clone())
                                                })
                                                .on_click(move |_, _, cx| {
                                                    st_proj.update(cx, |s, cx| {
                                                        s.view = "projects";
                                                        s.selected_id = "northwind";
                                                        cx.notify();
                                                    });
                                                })
                                                .flex()
                                                .items_center()
                                                .text_size(px(11.5))
                                                .font_weight(if view == "projects" {
                                                    FontWeight::MEDIUM
                                                } else {
                                                    FontWeight::NORMAL
                                                })
                                                .text_color(if view == "projects" {
                                                    look.ink
                                                } else {
                                                    look.muted
                                                })
                                                .child("Projects"),
                                        )
                                        .child(
                                            div()
                                                .id(SharedString::from(format!("{id_str}-v-mod")))
                                                .h(px(24.))
                                                .px(px(10.))
                                                .rounded(px(6.))
                                                .cursor(CursorStyle::PointingHand)
                                                .when(view == "models", |el| {
                                                    el.bg(look.card)
                                                        .shadow(look.card_shadow.clone())
                                                })
                                                .on_click(move |_, _, cx| {
                                                    st_mod.update(cx, |s, cx| {
                                                        s.view = "models";
                                                        s.selected_id = "opus";
                                                        cx.notify();
                                                    });
                                                })
                                                .flex()
                                                .items_center()
                                                .text_size(px(11.5))
                                                .font_weight(if view == "models" {
                                                    FontWeight::MEDIUM
                                                } else {
                                                    FontWeight::NORMAL
                                                })
                                                .text_color(if view == "models" {
                                                    look.ink
                                                } else {
                                                    look.muted
                                                })
                                                .child("Models"),
                                        ),
                                ),
                        )
                        .child(rows_card),
                )
        };

        let main_content = div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(header)
            .child(div().flex_1().overflow_hidden().child(body));

        let panel_title: SharedString = selected.map(|b| b.name).unwrap_or("Usage").into();
        let panel_body = if self.loading {
            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(Skeleton::new().width(px(160.)).height(px(22.)))
                .child(Skeleton::new().height(px(84.)).radius(px(8.)))
                .child(Skeleton::new().height(px(120.)).radius(px(8.)))
        } else if let Some(b) = selected {
            let max_d = b.days.iter().copied().max().unwrap_or(1).max(1) as f32;
            let bar_col = Hsla {
                a: 0.78,
                ..hex(b.color)
            };
            let mut bars = div().h(px(76.)).flex().items_end().gap(px(4.)).pt(px(8.));
            for &d in b.days {
                let h = if d == 0 {
                    2.
                } else {
                    ((d as f32 / max_d) * 64.).max(5.)
                };
                bars = bars.child(div().w(px(10.)).h(px(h)).rounded_t(px(2.)).bg(if d == 0 {
                    look.subtle
                } else {
                    bar_col
                }));
            }

            let mut tasks_box = div()
                .rounded(px(10.))
                .border_1()
                .border_color(look.line)
                .bg(look.card)
                .flex()
                .flex_col();
            for (i, (title, runs, cost)) in b.tasks.iter().enumerate() {
                tasks_box = tasks_box.child(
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
                                .flex_col()
                                .gap(px(1.))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child(*title),
                                )
                                .child(
                                    div().text_size(px(11.)).text_color(look.muted).child(*runs),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(*cost),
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
                        .gap(px(4.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(div().size(px(8.)).rounded(px(2.)).bg(hex(b.color)))
                                .child(
                                    div()
                                        .text_size(px(14.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(look.ink)
                                        .child(b.name),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_baseline()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .text_size(px(22.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(look.ink)
                                        .child(b.amount),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(look.muted)
                                        .child(b.pct_label),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(if b.delta_up { look.warning } else { look.muted })
                                .child(format!("{} vs last month", b.delta)),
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
                                .child("Day by day"),
                        )
                        .child(bars)
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(look.faint)
                                .child(format!("Nov 1 – Nov 19 · {}", b.amount)),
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
                                .child("What cost the most"),
                        )
                        .child(tasks_box),
                )
        } else {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p(px(20.))
                .child(
                    EmptyState::new("Nothing selected")
                        .icon(ButtonIcon::path("icons/chart-bar.svg"))
                        .text("Pick a project or model to inspect its daily spend and top tasks."),
                )
        };

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .active("Usage")
            .nav(nav)
            .groups(groups)
            .side_cards(false)
            .no_header()
            .panel_width(350.)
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
            AgentUsageScreen::new("au-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_agent_usage_states(cx: &mut TestAppContext) {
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
