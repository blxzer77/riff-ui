//! `agent-chat-progress` — AI Chat / Progress screen.
//!
//! Matches upstream `AIChatProgress`: plain assistant conversation with
//! expandable tool-call cards (`notion.search`, `drive.read_file`,
//! `directory.match_people`) paired with an inline right-side Progress,
//! Outputs, and Used-in-this-session pane.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, CursorStyle, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, svg,
};
use riff_ui::button::{Button, ButtonIcon, ButtonSize};
use riff_ui::chat_composer::ChatComposer;
use riff_ui::empty_state::EmptyState;
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::agent_shared::{app_tile, hex};
use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellChat, ShellLayout};

struct ProgressState {
    expanded_tool: Option<&'static str>,
    progress_open: bool,
    outputs_open: bool,
    used_open: bool,
    sent: Option<SharedString>,
}

impl Default for ProgressState {
    fn default() -> Self {
        Self {
            expanded_tool: None,
            progress_open: true,
            outputs_open: true,
            used_open: true,
            sent: None,
        }
    }
}

/// Full-page AI Chat / Progress screen.
#[derive(IntoElement)]
pub struct AgentChatProgressScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl AgentChatProgressScreen {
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

impl RenderOnce for AgentChatProgressScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| ProgressState::default());
        let snap = state.read(cx);
        let expanded_tool = snap.expanded_tool;
        let progress_open = snap.progress_open;
        let outputs_open = snap.outputs_open;
        let used_open = snap.used_open;
        let sent = snap.sent.clone();

        let is_empty = self.empty && !self.loading;

        let chats = if is_empty {
            Vec::new()
        } else {
            vec![
                ShellChat::new("c-pin", "Q3 launch messaging").pinned(true),
                ShellChat::new("c-sales", "Follow-up after sales calls").folder("Q3 Campaign"),
                ShellChat::new("c-hooks", "Ad hooks for the linen overshirt")
                    .folder("Q3 Campaign")
                    .unread(true),
                ShellChat::new("c-budget", "Q3 budget split by channel").folder("Q3 Campaign"),
                ShellChat::new("c-onb", "Onboarding email draft"),
                ShellChat::new("c-cal", "August content calendar"),
            ]
        };

        let tool_card = |tid: &'static str,
                         app: &'static str,
                         name: &'static str,
                         summary: &'static str,
                         dur: &'static str,
                         detail: &'static str| {
            let open = expanded_tool == Some(tid);
            let st_t = state.clone();
            div()
                .id(SharedString::from(format!("{id_str}-tool-{tid}")))
                .px(px(12.))
                .py(px(9.))
                .rounded(px(10.))
                .border_1()
                .border_color(look.line)
                .bg(look.card)
                .cursor(CursorStyle::PointingHand)
                .hover(|s| s.border_color(look.line_strong))
                .on_click(move |_, _, cx| {
                    st_t.update(cx, |s, cx| {
                        s.expanded_tool = if s.expanded_tool == Some(tid) {
                            None
                        } else {
                            Some(tid)
                        };
                        cx.notify();
                    });
                })
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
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
                                .gap(px(8.))
                                .child(app_tile(app, 18., &look))
                                .child(
                                    div()
                                        .flex_none()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child(name),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .text_size(px(12.))
                                        .text_color(look.muted)
                                        .child(summary),
                                ),
                        )
                        .child(
                            div()
                                .flex_none()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(div().size(px(9.)).rounded_full().bg(hex(0x3b82f6)))
                                .child(div().text_size(px(11.5)).text_color(look.muted).child(dur))
                                .child(
                                    svg()
                                        .path(if open {
                                            "icons/chevron-down.svg"
                                        } else {
                                            "icons/chevron-right.svg"
                                        })
                                        .size(px(12.))
                                        .text_color(look.faint),
                                ),
                        ),
                )
                .when(open, |el| {
                    el.child(
                        div()
                            .p(px(8.))
                            .rounded(px(6.))
                            .bg(look.subtle)
                            .text_size(px(11.5))
                            .text_color(look.muted)
                            .child(detail),
                    )
                })
        };

        // Left chat column.
        let thread = if self.loading {
            div()
                .flex_1()
                .p(px(24.))
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(Skeleton::new().height(px(40.)).radius(px(10.)))
                .child(Skeleton::new().width(px(360.)).height(px(14.)))
                .child(Skeleton::new().width(px(260.)).height(px(14.)))
                .child(Skeleton::new().height(px(40.)).radius(px(10.)))
                .child(Skeleton::new().width(px(320.)).height(px(14.)))
        } else if is_empty {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p(px(32.))
                .child(
                    EmptyState::new("No chats yet")
                        .icon(ButtonIcon::path("icons/message-square.svg"))
                        .text("Ask the assistant to work through a task — its progress and outputs stay beside the chat.")
                        .action(
                            Button::new(SharedString::from(format!("{id_str}-start")))
                                .label("Start a chat")
                                .size(ButtonSize::Sm),
                        ),
                )
        } else {
            div()
                .flex_1()
                .px(px(22.))
                .py(px(18.))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(tool_card(
                    "t1",
                    "notion",
                    "notion.search",
                    "Searched your call notes in Notion",
                    "4.2s",
                    "query: \"Sales calls\" · 12 pages read · newest: Northwind – demo call",
                ))
                .child(
                    div()
                        .text_size(px(13.5))
                        .line_height(px(21.))
                        .text_color(look.ink)
                        .child("I read your last twelve call notes. Every follow-up has the same three parts: a thank-you, the next step you agreed on and the offer as a link."),
                )
                .child(tool_card(
                    "t2",
                    "drive",
                    "drive.read_file",
                    "Read Team Directory (Meetings)",
                    "1.8s",
                    "sheet: People · 14 rows · columns: name, email, team",
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(look.ink)
                                .child("What happens after each call now:"),
                        )
                        .children([
                            "The notes are read as soon as the call ends in Notion",
                            "Everyone in the Team Directory counts as your side, the rest as the customer",
                            "A follow-up email is drafted from the offer template and waits in Slack for your OK",
                        ].into_iter().map(|b| {
                            div()
                                .pl(px(8.))
                                .flex()
                                .gap(px(8.))
                                .text_size(px(13.))
                                .line_height(px(20.))
                                .text_color(look.ink)
                                .child(div().text_color(look.muted).child("•"))
                                .child(div().flex_1().min_w_0().child(b))
                        })),
                )
                .child(
                    div().flex().justify_end().child(
                        div()
                            .max_w(px(360.))
                            .px(px(14.))
                            .py(px(10.))
                            .rounded(px(14.))
                            .bg(look.chip)
                            .text_size(px(13.))
                            .line_height(px(19.))
                            .text_color(look.ink)
                            .child("Why did the first draft treat Jo from our team as the customer?"),
                    ),
                )
                .child(tool_card(
                    "t3",
                    "web",
                    "directory.match_people",
                    "Checked the call's people against the team directory",
                    "2.6s",
                    "Matched personal Gmail address for Jo → mapped to internal team",
                ))
                .child(
                    div()
                        .text_size(px(13.5))
                        .line_height(px(21.))
                        .text_color(look.ink)
                        .child("Jo joined the call with a personal Gmail address, and only work addresses were in the Team Directory. I added Jo's Gmail there – the next draft counts Jo as your side."),
                )
                .when_some(sent, |el, msg| {
                    el.child(
                        div().flex().justify_end().child(
                            div()
                                .px(px(14.))
                                .py(px(8.))
                                .rounded(px(14.))
                                .bg(look.chip)
                                .text_size(px(13.))
                                .text_color(look.ink)
                                .child(msg),
                        ),
                    )
                })
        };

        let st_send = state.clone();
        let chat_col = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(thread)
            .child(
                div().flex_none().px(px(20.)).pb(px(16.)).child(
                    ChatComposer::new(SharedString::from(format!("{id_str}-composer")))
                        .placeholder("Reply…")
                        .on_send(move |text, _m, _w, cx| {
                            let t = text.trim().to_owned();
                            if !t.is_empty() {
                                st_send.update(cx, |s, cx| {
                                    s.sent = Some(t.into());
                                    cx.notify();
                                });
                            }
                        }),
                ),
            );

        // Right inline Progress / Outputs / Used pane (part of the page).
        let st_p = state.clone();
        let st_o = state.clone();
        let st_u = state.clone();
        let right_pane = div()
            .w(px(292.))
            .flex_none()
            .h_full()
            .border_l_1()
            .border_color(look.line)
            .p(px(16.))
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(18.))
            .when(self.loading, |el| {
                el.child(Skeleton::new().width(px(110.)).height(px(14.)))
                    .child(Skeleton::new().height(px(74.)).radius(px(8.)))
                    .child(Skeleton::new().height(px(110.)).radius(px(8.)))
                    .child(Skeleton::new().height(px(80.)).radius(px(8.)))
            })
            .when(!self.loading && !is_empty, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .child(
                            div()
                                .id(SharedString::from(format!("{id_str}-sec-prog")))
                                .cursor(CursorStyle::PointingHand)
                                .on_click(move |_, _, cx| {
                                    st_p.update(cx, |s, cx| {
                                        s.progress_open = !s.progress_open;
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
                                        .gap(px(5.))
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child("Progress")
                                        .child(svg().path("icons/chevron-down.svg").size(px(12.)).text_color(look.muted)),
                                )
                                .child(svg().path("icons/x.svg").size(px(13.)).text_color(look.muted)),
                        )
                        .when(progress_open, |el| {
                            el.child(
                                div()
                                    .pl(px(4.))
                                    .flex()
                                    .flex_col()
                                    .gap(px(9.))
                                    .child(div().pl(px(16.)).text_size(px(12.)).text_color(look.faint).child("3 earlier steps"))
                                    .child(div().pl(px(16.)).text_size(px(12.)).text_color(look.muted).child("Draft a test email for Northwind"))
                                    .child(
                                        div()
                                            .flex()
                                            .items_start()
                                            .gap(px(8.))
                                            .child(
                                                svg()
                                                    .path("icons/circle-check.svg")
                                                    .size(px(14.))
                                                    .text_color(look.muted),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .text_size(px(12.))
                                                    .line_height(px(17.))
                                                    .text_color(look.ink)
                                                    .child("Fix how team and customer are told apart"),
                                            ),
                                    ),
                            )
                        }),
                )
                .child(
                    div()
                        .pt(px(12.))
                        .border_t_1()
                        .border_color(look.line)
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .child(
                            div()
                                .id(SharedString::from(format!("{id_str}-sec-out")))
                                .cursor(CursorStyle::PointingHand)
                                .on_click(move |_, _, cx| {
                                    st_o.update(cx, |s, cx| {
                                        s.outputs_open = !s.outputs_open;
                                        cx.notify();
                                    });
                                })
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child("Outputs")
                                .child(svg().path("icons/chevron-down.svg").size(px(12.)).text_color(look.muted)),
                        )
                        .when(outputs_open, |el| {
                            el.child(
                                div()
                                    .p(px(12.))
                                    .rounded(px(10.))
                                    .border_1()
                                    .border_color(look.line)
                                    .bg(look.card)
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(look.ink)
                                            .child("Northwind: follow-up"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .line_height(px(16.))
                                            .text_color(look.muted)
                                            .child("Thanks for the demo today – here is what we agreed on and the offer we promised."),
                                    )
                                    .child(div().h(px(4.)).w(px(180.)).rounded_full().bg(look.subtle))
                                    .child(div().h(px(4.)).w(px(130.)).rounded_full().bg(look.subtle)),
                            )
                            .child(
                                div().flex().flex_col().gap(px(8.)).children(
                                    [
                                        ("Northwind – follow-up email", "Google Docs", hex(0x2563eb)),
                                        ("Team Directory", "Google Sheets", hex(0x16a34a)),
                                        ("Offer template.docx", "Word", hex(0x1d4ed8)),
                                        ("call-notes-summary.md", "Markdown", look.ink),
                                    ]
                                    .into_iter()
                                    .map(|(name, kind, tint)| {
                                        div()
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
                                                    .gap(px(8.))
                                                    .child(svg().path("icons/file-text.svg").size(px(14.)).text_color(tint))
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .overflow_hidden()
                                                            .text_size(px(12.))
                                                            .text_color(look.ink)
                                                            .child(name),
                                                    ),
                                            )
                                            .child(div().flex_none().text_size(px(11.)).text_color(look.faint).child(kind))
                                    }),
                                ),
                            )
                        }),
                )
                .child(
                    div()
                        .pt(px(12.))
                        .border_t_1()
                        .border_color(look.line)
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(
                            div()
                                .id(SharedString::from(format!("{id_str}-sec-used")))
                                .cursor(CursorStyle::PointingHand)
                                .on_click(move |_, _, cx| {
                                    st_u.update(cx, |s, cx| {
                                        s.used_open = !s.used_open;
                                        cx.notify();
                                    });
                                })
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child("Used in this session")
                                .child(svg().path("icons/chevron-down.svg").size(px(12.)).text_color(look.muted)),
                        )
                        .when(used_open, |el| {
                            el.child(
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
                                                div().flex().items_center().gap(px(6.)).text_size(px(12.)).text_color(look.muted)
                                                    .child(svg().path("icons/paperclip.svg").size(px(12.)).text_color(look.faint))
                                                    .child("Uploads"),
                                            )
                                            .child(div().text_size(px(12.)).text_color(look.ink).child("call-screenshot.png +1")),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div().flex().items_center().gap(px(6.)).text_size(px(12.)).text_color(look.muted)
                                                    .child(svg().path("icons/plug.svg").size(px(12.)).text_color(look.faint))
                                                    .child("Connectors"),
                                            )
                                            .child(
                                                div().flex().gap(px(4.))
                                                    .child(app_tile("notion", 18., &look))
                                                    .child(app_tile("drive", 18., &look))
                                                    .child(app_tile("slack", 18., &look)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div().flex().items_center().gap(px(6.)).text_size(px(12.)).text_color(look.muted)
                                                    .child(svg().path("icons/globe.svg").size(px(12.)).text_color(look.faint))
                                                    .child("Web search"),
                                            )
                                            .child(div().text_size(px(12.)).text_color(look.ink).child("2 pages")),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div().flex().items_center().gap(px(6.)).text_size(px(12.)).text_color(look.muted)
                                                    .child(svg().path("icons/sparkles.svg").size(px(12.)).text_color(look.faint))
                                                    .child("Skills"),
                                            )
                                            .child(div().text_size(px(12.)).text_color(look.ink).child("sales-follow-up")),
                                    ),
                            )
                        }),
                )
            })
            .when(is_empty, |el| {
                el.child(
                    EmptyState::new("No progress yet")
                        .icon(ButtonIcon::path("icons/list-todo.svg"))
                        .text("Steps, files, and connected apps appear here once a run starts."),
                )
            });

        let main_content = div()
            .size_full()
            .flex()
            .overflow_hidden()
            .child(chat_col)
            .child(right_pane);

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .active("Follow-up after sales calls")
            .chats(chats)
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
            AgentChatProgressScreen::new("agent_chat_progress-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_agent_chat_progress_states(cx: &mut TestAppContext) {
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
