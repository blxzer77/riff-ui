//! `agent-thread` — Agent / Thread orchestrator conversation screen.
//!
//! Matches upstream `AgentThread`: single centered conversation column with a
//! top-right live running/needs-you indicator, embedded task progress cards
//! (`Auth refactor`, `Usage page`, `Docs site`), inline decision-waiting lines,
//! an interactive visual Pick decision card (`Which empty state for the
//! dashboard?` with 3 wireframe thumbnails), and a bottom composer.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, CursorStyle, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px,
};
use riff_ui::button::{Button, ButtonIcon, ButtonSize};
use riff_ui::chat_composer::ChatComposer;
use riff_ui::empty_state::EmptyState;
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::agent_shared::{hex, rgba};
use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellGroup, ShellLayout, ShellNavItem};

struct ThreadState {
    picked_variant: usize,
    sent: Option<SharedString>,
}

impl Default for ThreadState {
    fn default() -> Self {
        Self {
            picked_variant: 1,
            sent: None,
        }
    }
}

/// Full-page Agent / Thread screen.
#[derive(IntoElement)]
pub struct AgentThreadScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl AgentThreadScreen {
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

impl RenderOnce for AgentThreadScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| ThreadState::default());
        let snap = state.read(cx);
        let picked = snap.picked_variant;
        let sent = snap.sent.clone();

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

        let needs_bg = if look.is_dark {
            rgba(245, 158, 11, 0.2)
        } else {
            rgba(245, 158, 11, 0.14)
        };

        let task_cards = [
            ("Auth refactor", "Merged and on staging", "2/2"),
            ("Usage page", "Shipped to Northwind", "3/3"),
            ("Docs site", "Published with four guides", "3/3"),
        ];

        let stream = if self.loading {
            div()
                .flex_1()
                .w(px(640.))
                .py(px(28.))
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(Skeleton::new().height(px(58.)).radius(px(10.)))
                .child(Skeleton::new().height(px(58.)).radius(px(10.)))
                .child(Skeleton::new().width(px(280.)).height(px(14.)))
                .child(Skeleton::new().height(px(170.)).radius(px(12.)))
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
                        .text("Ask your orchestrator anything — it launches sub-agents in the background and brings back decisions here.")
                        .action(
                            Button::new(SharedString::from(format!("{id_str}-start")))
                                .label("Start a chat")
                                .size(ButtonSize::Sm),
                        ),
                )
        } else {
            let mut cards_col = div().flex().flex_col().gap(px(8.));
            for (title, sub, count) in task_cards {
                cards_col = cards_col.child(
                    div()
                        .px(px(14.))
                        .py(px(8.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(look.line)
                        .bg(look.card)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .size(px(16.))
                                        .rounded_full()
                                        .border_2()
                                        .border_color(hex(0x60a5fa))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(div().size(px(8.)).rounded_full().bg(hex(0x3b82f6))),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(1.))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .child(title),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .text_color(look.muted)
                                                .child(sub),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(14.))
                                .text_size(px(12.))
                                .child(div().text_color(look.faint).child(count))
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.muted)
                                        .child("Open"),
                                ),
                        ),
                );
            }

            // Visual wireframe option cards
            let make_wireframe = |idx: usize| -> gpui_kit::AnyElement {
                let soft = look.line;
                let mid = look.line_strong;
                match idx {
                    0 => div()
                        .w(px(108.))
                        .h(px(64.))
                        .rounded(px(7.))
                        .bg(look.card)
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(5.))
                        .child(div().size(px(18.)).rounded(px(4.)).bg(mid))
                        .child(div().w(px(46.)).h(px(4.)).rounded_full().bg(mid))
                        .child(div().w(px(32.)).h(px(3.)).rounded_full().bg(soft))
                        .child(div().w(px(18.)).h(px(5.)).rounded_full().bg(look.muted))
                        .into_any_element(),
                    1 => div()
                        .w(px(108.))
                        .h(px(64.))
                        .rounded(px(7.))
                        .bg(look.card)
                        .p(px(10.))
                        .flex()
                        .flex_col()
                        .justify_center()
                        .gap(px(6.))
                        .child(div().w(px(40.)).h(px(4.)).rounded_full().bg(mid))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .child(div().size(px(6.)).rounded_full().bg(look.muted))
                                .child(div().w(px(58.)).h(px(3.)).rounded_full().bg(soft)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .child(div().size(px(6.)).rounded_full().bg(mid))
                                .child(div().w(px(48.)).h(px(3.)).rounded_full().bg(soft)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .child(div().size(px(6.)).rounded_full().bg(soft))
                                .child(div().w(px(52.)).h(px(3.)).rounded_full().bg(soft)),
                        )
                        .into_any_element(),
                    _ => div()
                        .w(px(108.))
                        .h(px(64.))
                        .rounded(px(7.))
                        .bg(look.card)
                        .p(px(10.))
                        .flex()
                        .flex_col()
                        .justify_end()
                        .gap(px(5.))
                        .child(
                            div()
                                .mx_auto()
                                .w(px(44.))
                                .h(px(8.))
                                .rounded(px(3.))
                                .bg(look.muted),
                        )
                        .child(
                            div()
                                .flex()
                                .items_end()
                                .justify_between()
                                .px(px(6.))
                                .child(div().w(px(10.)).h(px(16.)).rounded(px(2.)).bg(soft))
                                .child(div().w(px(10.)).h(px(24.)).rounded(px(2.)).bg(soft))
                                .child(div().w(px(10.)).h(px(28.)).rounded(px(2.)).bg(mid))
                                .child(div().w(px(10.)).h(px(20.)).rounded(px(2.)).bg(soft))
                                .child(div().w(px(10.)).h(px(32.)).rounded(px(2.)).bg(soft)),
                        )
                        .into_any_element(),
                }
            };

            let choices = [
                ("1", "Illustration", false),
                ("2", "Setup checklist", true),
                ("3", "Sample data", false),
            ];
            let mut choice_row = div().flex().gap(px(10.));
            for (i, (num, lbl, rec)) in choices.iter().enumerate() {
                let active = picked == i;
                let st_p = state.clone();
                choice_row = choice_row.child(
                    div()
                        .id((SharedString::from(format!("{id_str}-pick")), i))
                        .flex_1()
                        .cursor(CursorStyle::PointingHand)
                        .on_click(move |_, _, cx| {
                            st_p.update(cx, |s, cx| {
                                s.picked_variant = i;
                                cx.notify();
                            });
                        })
                        .flex()
                        .flex_col()
                        .gap(px(7.))
                        .child(
                            div()
                                .relative()
                                .h(px(68.))
                                .rounded(px(9.))
                                .bg(look.subtle)
                                .border_1()
                                .border_color(if active { look.ink } else { look.line })
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(make_wireframe(i))
                                .when(*rec, |el| {
                                    el.child(
                                        div()
                                            .absolute()
                                            .top(px(6.))
                                            .right(px(6.))
                                            .px(px(6.))
                                            .py(px(1.))
                                            .rounded(px(4.))
                                            .bg(look.card)
                                            .border_1()
                                            .border_color(look.line)
                                            .text_size(px(10.))
                                            .text_color(look.muted)
                                            .child("Recommended"),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .size(px(18.))
                                        .rounded(px(4.))
                                        .bg(if active { look.ink } else { look.subtle })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(10.5))
                                        .text_color(if active { look.on_ink } else { look.muted })
                                        .child(*num),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(if active {
                                            FontWeight::MEDIUM
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_color(look.ink)
                                        .child(*lbl),
                                ),
                        ),
                );
            }

            div()
                .flex_1()
                .w(px(640.))
                .py(px(6.))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(cards_col)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .text_color(look.ink)
                                .child("Two things need you before I can go on."),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child(div().size(px(5.)).rounded_full().bg(hex(0xd97706)))
                                .child("Asked: Which empty state for the dashboard? · waiting"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child(div().size(px(5.)).rounded_full().bg(hex(0xd97706)))
                                .child("Asked: Send the weekly update to Northwind? · waiting"),
                        ),
                )
                .child(
                    div()
                        .p(px(16.))
                        .rounded(px(12.))
                        .border_1()
                        .border_color(look.line)
                        .bg(look.card)
                        .shadow(look.card_shadow.clone())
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
                                                .text_size(px(12.))
                                                .text_color(look.muted)
                                                .child("Client dashboard"),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(12.))
                                        .text_size(px(11.5))
                                        .text_color(look.muted)
                                        .child("‹  1 of 2  ›")
                                        .child("Later"),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(look.ink)
                                .child("Which empty state for the dashboard?"),
                        )
                        .child(choice_row)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .size(px(18.))
                                        .rounded(px(4.))
                                        .bg(look.subtle)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(10.5))
                                        .text_color(look.muted)
                                        .child("4"),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(look.faint)
                                        .child("Something else…"),
                                ),
                        ),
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
        let main_content = div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .overflow_hidden()
            .when(!is_empty && !self.loading, |el| {
                el.child(
                    div()
                        .w_full()
                        .flex_none()
                        .px(px(22.))
                        .pt(px(12.))
                        .pb(px(4.))
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(12.))
                        .text_size(px(12.))
                        .text_color(look.muted)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .child(
                                    div()
                                        .size(px(7.))
                                        .rounded_full()
                                        .border_2()
                                        .border_color(look.success),
                                )
                                .child("9 running"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .child(div().size(px(6.)).rounded_full().bg(hex(0xd97706)))
                                .child("5 need you"),
                        ),
                )
            })
            .child(stream)
            .child(
                div().flex_none().w(px(640.)).pb(px(14.)).child(
                    ChatComposer::new(SharedString::from(format!("{id_str}-composer")))
                        .placeholder("Ask for anything…")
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

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .active("Thread")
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
            AgentThreadScreen::new("ath-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_agent_thread_states(cx: &mut TestAppContext) {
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
