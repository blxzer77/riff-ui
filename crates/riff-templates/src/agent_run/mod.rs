//! `agent-run` — AI Chat / Run autonomous run detail screen.
//!
//! Matches upstream `AIChatRun`: Acme workspace shell with run header, app
//! tiles, step/tool/time/cost KPIs, numbered 5-step Plan with mono tool pills,
//! Activity feed, and right-side `Needs your input` + inline diff `Draft`
//! (`Board memo – Q3 · Revenue`) + `Files` chips.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ElementId, FontWeight, IntoElement, ParentElement as _, Pixels, RenderOnce, SharedString,
    Styled as _, Window, div, px, svg,
};
use riff_ui::button::{Button, ButtonIcon, ButtonSize, ButtonVariant};
use riff_ui::empty_state::EmptyState;
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::agent_shared::{app_tile, hex, rgba};
use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellGroup, ShellLayout, ShellNavItem};

#[derive(Default)]
struct RunState {
    stopped: bool,
    draft_accepted: Option<bool>,
}

/// Full-page AI Chat / Run screen.
#[derive(IntoElement)]
pub struct AgentRunScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl AgentRunScreen {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            workspace: "Acme".into(),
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

impl RenderOnce for AgentRunScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| RunState::default());
        let snap = state.read(cx);
        let stopped = snap.stopped;
        let draft_accepted = snap.draft_accepted;

        let is_empty = self.empty && !self.loading;

        let nav = vec![
            ShellNavItem::new("Home", "icons/house.svg"),
            ShellNavItem::new("Chat", "icons/message-square.svg"),
            ShellNavItem::new("Runs", "icons/play.svg").count(3),
            ShellNavItem::new("Analytics", "icons/chart-bar.svg"),
            ShellNavItem::new("Deliverables", "icons/folder.svg"),
        ];
        let groups = vec![ShellGroup::new(
            "Agents",
            vec![
                ShellNavItem::new("Board prep", "icons/bot.svg"),
                ShellNavItem::new("Revenue ops", "icons/coins.svg"),
                ShellNavItem::new("Inbox triage", "icons/inbox.svg"),
                ShellNavItem::new("Workflows", "icons/git-branch.svg"),
            ],
        )];

        let st_stop = state.clone();
        let run_pill_bg = if look.is_dark {
            rgba(1, 144, 254, 0.2)
        } else {
            rgba(1, 144, 254, 0.12)
        };
        let run_pill_fg = if look.is_dark {
            hex(0x60b4ff)
        } else {
            hex(0x006fd6)
        };

        let top_bar = div()
            .h(px(48.))
            .flex_none()
            .px(px(18.))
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
                    .text_size(px(12.5))
                    .child(
                        svg()
                            .path("icons/play.svg")
                            .size(px(13.))
                            .text_color(look.muted),
                    )
                    .child(div().text_color(look.muted).child("Runs"))
                    .child(div().text_color(look.faint).child("/"))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child("Prepare the Q3 board update"),
                    )
                    .when(!is_empty && !self.loading, |el| {
                        el.child(
                            div()
                                .h(px(21.))
                                .px(px(8.))
                                .rounded_full()
                                .bg(if stopped { look.subtle } else { run_pill_bg })
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if stopped { look.muted } else { run_pill_fg })
                                .child(div().size(px(5.)).rounded_full().bg(if stopped {
                                    look.faint
                                } else {
                                    run_pill_fg
                                }))
                                .child(if stopped { "Stopped" } else { "Running" }),
                        )
                    }),
            )
            .when(!is_empty && !self.loading, |el| {
                el.child(
                    Button::new(SharedString::from(format!("{id_str}-stop")))
                        .label(if stopped { "Resume run" } else { "Stop run" })
                        .icon(ButtonIcon::path(if stopped {
                            "icons/play.svg"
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
                )
            });

        let steps = [
            (
                "1",
                "Pull Q3 revenue and churn",
                "From Stripe, July to September",
                "stripe.query",
            ),
            (
                "2",
                "Read last quarter's board memo",
                "Keeps the structure the board knows",
                "search",
            ),
            (
                "3",
                "Update the memo draft",
                "Revenue, churn and the Q4 outlook",
                "docs.write",
            ),
            (
                "4",
                "Send the draft to Maya",
                "Needs your approval first",
                "gmail.send",
            ),
            (
                "5",
                "Book a review with Maya",
                "30 minutes before the board meeting",
                "calendar.create",
            ),
        ];

        let body = if self.loading {
            div()
                .p(px(22.))
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(Skeleton::new().width(px(260.)).height(px(22.)))
                .child(Skeleton::new().height(px(54.)).radius(px(10.)))
                .child(Skeleton::new().height(px(220.)).radius(px(12.)))
        } else if is_empty {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p(px(32.))
                .child(
                    EmptyState::new("No run selected")
                        .icon(ButtonIcon::path("icons/play.svg"))
                        .text("Start an autonomous run to watch its plan, tool calls, and draft appear here."),
                )
        } else {
            let mut plan_rows = div().flex().flex_col().gap(px(12.));
            for (n, title, detail, tool) in steps {
                plan_rows = plan_rows.child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(10.))
                        .child(
                            div()
                                .mt(px(2.))
                                .size(px(18.))
                                .flex_none()
                                .rounded_full()
                                .border_1()
                                .border_color(look.line_strong)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(10.))
                                .text_color(look.muted)
                                .child(n),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .text_color(look.muted)
                                                .child(detail),
                                        )
                                        .child(
                                            div()
                                                .px(px(6.))
                                                .py(px(1.))
                                                .rounded(px(4.))
                                                .bg(look.subtle)
                                                .text_size(px(10.5))
                                                .text_color(look.muted)
                                                .child(tool),
                                        ),
                                ),
                        ),
                );
            }

            div()
                .p(px(22.))
                .flex()
                .flex_col()
                .gap(px(18.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child(
                                    svg()
                                        .path("icons/bot.svg")
                                        .size(px(13.))
                                        .text_color(look.ink),
                                )
                                .child("Board prep · started by Alex Morgan at 11:33 AM"),
                        )
                        .child(
                            div()
                                .text_size(px(20.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(look.ink)
                                .child("Prepare the Q3 board update"),
                        )
                        .child(
                            div()
                                .mt(px(4.))
                                .h(px(3.))
                                .w_full()
                                .rounded_full()
                                .bg(look.subtle),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child("Uses"),
                        )
                        .child(app_tile("stripe", 20., &look))
                        .child(app_tile("drive", 20., &look))
                        .child(app_tile("notion", 20., &look))
                        .child(app_tile("gmail", 20., &look))
                        .child(app_tile("calendar", 20., &look)),
                )
                .child(
                    div().flex().items_center().gap(px(36.)).children(
                        [
                            ("Steps", "0 / 5"),
                            ("Tool calls", "8"),
                            ("Time", "0:00"),
                            ("Cost", "$0.14"),
                        ]
                        .into_iter()
                        .map(|(k, v)| {
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(div().text_size(px(11.5)).text_color(look.muted).child(k))
                                .child(
                                    div()
                                        .text_size(px(14.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(look.ink)
                                        .child(v),
                                )
                        }),
                    ),
                )
                .child(
                    div()
                        .p(px(14.))
                        .rounded(px(12.))
                        .bg(look.subtle)
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(look.ink)
                                        .child(
                                            svg()
                                                .path("icons/list-todo.svg")
                                                .size(px(13.))
                                                .text_color(look.muted),
                                        )
                                        .child("Plan"),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(look.faint)
                                        .child("5 steps"),
                                ),
                        )
                        .child(plan_rows)
                        .child(
                            div()
                                .pt(px(8.))
                                .border_t_1()
                                .border_color(look.line)
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_size(px(11.5))
                                .text_color(look.muted)
                                .child("Running · 1 of 5")
                                .child("1s"),
                        ),
                )
                .child(
                    div()
                        .p(px(14.))
                        .rounded(px(12.))
                        .bg(look.subtle)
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
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(look.ink)
                                        .child(
                                            svg()
                                                .path("icons/activity.svg")
                                                .size(px(13.))
                                                .text_color(look.muted),
                                        )
                                        .child("Activity"),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(look.faint)
                                        .child("0 of 5"),
                                ),
                        )
                        .child(
                            div()
                                .px(px(10.))
                                .py(px(7.))
                                .rounded(px(8.))
                                .bg(look.card)
                                .border_1()
                                .border_color(look.line)
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child("Pull Q3 revenue and churn"),
                        ),
                )
        };

        let main_content = div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(top_bar)
            .child(div().flex_1().overflow_hidden().child(body));

        // Right panel: Needs your input + inline diff Draft + Files.
        let del_bg = if look.is_dark {
            rgba(239, 68, 68, 0.22)
        } else {
            rgba(239, 68, 68, 0.12)
        };
        let del_fg = look.danger;
        let add_bg = if look.is_dark {
            rgba(16, 185, 129, 0.22)
        } else {
            rgba(16, 185, 129, 0.12)
        };
        let add_fg = look.success;

        let st_acc = state.clone();
        let st_rej = state.clone();

        let panel_body = if self.loading {
            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(Skeleton::new().height(px(90.)).radius(px(10.)))
                .child(Skeleton::new().height(px(160.)).radius(px(10.)))
        } else if is_empty {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p(px(20.))
                .child(
                    EmptyState::new("Nothing needs you yet")
                        .icon(ButtonIcon::path("icons/bell.svg"))
                        .text("Approvals and draft edits from the active run appear here."),
                )
        } else {
            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(18.))
                .child(
                    div()
                        .py(px(18.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .size(px(34.))
                                .rounded(px(9.))
                                .bg(look.subtle)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(svg().path("icons/bell.svg").size(px(16.)).text_color(look.muted)),
                        )
                        .child(div().text_size(px(13.)).font_weight(FontWeight::MEDIUM).text_color(look.ink).child("Nothing needs you yet"))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .text_center()
                                .child("The agent asks here before it sends or books anything."),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(div().text_size(px(12.)).font_weight(FontWeight::MEDIUM).text_color(look.muted).child("Draft"))
                        .child(
                            div()
                                .p(px(12.))
                                .rounded(px(10.))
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
                                        .gap(px(6.))
                                        .text_size(px(11.5))
                                        .text_color(look.muted)
                                        .child(svg().path("icons/sparkles.svg").size(px(12.)).text_color(hex(0x0190fe)))
                                        .child("Board memo – Q3 · Revenue"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .gap(px(4.))
                                        .text_size(px(12.5))
                                        .line_height(px(20.))
                                        .text_color(look.ink)
                                        .child("Revenue grew")
                                        .child(div().px(px(4.)).rounded(px(3.)).bg(del_bg).text_color(del_fg).line_through().child("18%"))
                                        .child(div().px(px(4.)).rounded(px(3.)).bg(add_bg).text_color(add_fg).child("21%"))
                                        .child("in Q3 to")
                                        .child(div().px(px(4.)).rounded(px(3.)).bg(del_bg).text_color(del_fg).line_through().child("$4.2M"))
                                        .child(div().px(px(4.)).rounded(px(3.)).bg(add_bg).text_color(add_fg).child("$4.3M,"))
                                        .child("driven by six new enterprise customers. Churn")
                                        .child(div().px(px(4.)).rounded(px(3.)).bg(del_bg).text_color(del_fg).line_through().child("stayed flat at 2.1%"))
                                        .child(div().px(px(4.)).rounded(px(3.)).bg(add_bg).text_color(add_fg).child("fell to 1.8%,"))
                                        .child("and the pipeline supports raising the Q4 target by 5%."),
                                )
                                .child(
                                    div()
                                        .pt(px(8.))
                                        .border_t_1()
                                        .border_color(look.line)
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .px(px(7.))
                                                .py(px(2.))
                                                .rounded(px(5.))
                                                .bg(look.subtle)
                                                .text_size(px(11.))
                                                .text_color(look.muted)
                                                .child(match draft_accepted {
                                                    Some(true) => "Accepted",
                                                    Some(false) => "Rejected",
                                                    None => "9 changes",
                                                }),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(6.))
                                                .child(
                                                    Button::new(SharedString::from(format!("{id_str}-rej")))
                                                        .label("Reject all")
                                                        .variant(ButtonVariant::Secondary)
                                                        .size(ButtonSize::Sm)
                                                        .on_click(move |_, _, cx| {
                                                            st_rej.update(cx, |s, cx| {
                                                                s.draft_accepted = Some(false);
                                                                cx.notify();
                                                            });
                                                        }),
                                                )
                                                .child(
                                                    Button::new(SharedString::from(format!("{id_str}-acc")))
                                                        .label("Accept all")
                                                        .size(ButtonSize::Sm)
                                                        .on_click(move |_, _, cx| {
                                                            st_acc.update(cx, |s, cx| {
                                                                s.draft_accepted = Some(true);
                                                                cx.notify();
                                                            });
                                                        }),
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
                        .child(div().text_size(px(12.)).font_weight(FontWeight::MEDIUM).text_color(look.muted).child("Files"))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(6.))
                                .children([
                                    ("board-memo-q3.md", "icons/file-text.svg", hex(0x2563eb)),
                                    ("q3-revenue.csv", "icons/table.svg", hex(0x16a34a)),
                                    ("churn-chart.png", "icons/chart-bar.svg", hex(0xec4899)),
                                ].into_iter().map(|(name, icon, tint)| {
                                    div()
                                        .h(px(28.))
                                        .px(px(10.))
                                        .rounded(px(7.))
                                        .bg(look.subtle)
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(svg().path(icon).size(px(12.)).text_color(tint))
                                        .child(div().text_size(px(12.)).text_color(look.ink).child(name))
                                })),
                        ),
                )
        };

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .active("Runs")
            .nav(nav)
            .groups(groups)
            .side_cards(true)
            .no_header()
            .panel_width(345.)
            .panel("Needs your input", panel_body)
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
            AgentRunScreen::new("ar-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_agent_run_states(cx: &mut TestAppContext) {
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
