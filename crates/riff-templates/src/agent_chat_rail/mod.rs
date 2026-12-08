//! `agent-chat-rail` — AI Chat / Double Sidebar screen.
//!
//! Matches upstream `AIChatDoubleSidebar`: far-left 52px icon rail (`AppShell::rail`),
//! inner light-gray project/chats sidebar with project switcher, center assistant
//! web-search conversation with folded tool summary and artifact chips, and a
//! right-side work area with interactive `fabric-comparison.csv` spreadsheet and
//! `sources.md` tabs.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, CursorStyle, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, svg,
};
use riff_ui::button::ButtonIcon;
use riff_ui::chat_composer::ChatComposer;
use riff_ui::empty_state::EmptyState;
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::agent_shared::{hex, pixel_mark_bare, rgba};
use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellLayout, ShellRailItem};

struct ChatRailState {
    project: &'static str,
    active_chat: &'static str,
    active_tab: &'static str,
    sent: Option<SharedString>,
}

impl Default for ChatRailState {
    fn default() -> Self {
        Self {
            project: "All projects",
            active_chat: "Best fabric for a summer overshirt",
            active_tab: "csv",
            sent: None,
        }
    }
}

/// Full-page AI Chat / Double Sidebar screen.
#[derive(IntoElement)]
pub struct AgentChatRailScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl AgentChatRailScreen {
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

impl RenderOnce for AgentChatRailScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| ChatRailState::default());
        let snap = state.read(cx);
        let project = snap.project;
        let active_chat = snap.active_chat;
        let active_tab = snap.active_tab;
        let sent = snap.sent.clone();

        let is_empty = self.empty && !self.loading;

        let rail = vec![
            ShellRailItem::new("Chats", "icons/message-square.svg").active(true),
            ShellRailItem::new("Tasks", "icons/list-todo.svg"),
            ShellRailItem::new("Runs", "icons/play.svg"),
            ShellRailItem::new("Files", "icons/folder.svg"),
            ShellRailItem::new("Apps", "icons/plug.svg"),
        ];

        // Inner chat sidebar column (light gray inside the main rounded card).
        let st_proj = state.clone();
        let mut inner_sidebar = div()
            .w(px(220.))
            .flex_none()
            .h_full()
            .bg(look.subtle)
            .border_r_1()
            .border_color(look.line)
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(6.))
                    .child(
                        div()
                            .id(SharedString::from(format!("{id_str}-proj")))
                            .cursor(CursorStyle::PointingHand)
                            .on_click(move |_, _, cx| {
                                st_proj.update(cx, |s, cx| {
                                    s.project = if s.project == "All projects" {
                                        "Summer collection"
                                    } else {
                                        "All projects"
                                    };
                                    cx.notify();
                                });
                            })
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.ink)
                            .child(project)
                            .child(
                                svg()
                                    .path("icons/chevron-down.svg")
                                    .size(px(12.))
                                    .text_color(look.muted),
                            ),
                    )
                    .child(
                        svg()
                            .path("icons/search.svg")
                            .size(px(13.))
                            .text_color(look.muted),
                    ),
            )
            .child(
                div()
                    .px(px(8.))
                    .py(px(6.))
                    .rounded(px(7.))
                    .hover(|s| s.bg(look.hover))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(12.5))
                    .text_color(look.text)
                    .child(
                        svg()
                            .path("icons/square-pen.svg")
                            .size(px(14.))
                            .text_color(look.muted),
                    )
                    .child("New chat"),
            );

        if is_empty {
            inner_sidebar = inner_sidebar.child(
                div()
                    .pt(px(24.))
                    .px(px(8.))
                    .text_size(px(12.))
                    .text_color(look.faint)
                    .child("No chats yet"),
            );
        } else {
            let chat_item = |cid: usize, label: &'static str, indent: bool| {
                let active = active_chat == label;
                let st_c = state.clone();
                div()
                    .id((SharedString::from(format!("{id_str}-chat")), cid))
                    .pl(px(if indent { 18. } else { 8. }))
                    .pr(px(8.))
                    .py(px(6.))
                    .rounded(px(7.))
                    .cursor(CursorStyle::PointingHand)
                    .when(active, |el| el.bg(look.chip))
                    .when(!active, |el| el.hover(|s| s.bg(look.hover)))
                    .on_click(move |_, _, cx| {
                        st_c.update(cx, |s, cx| {
                            s.active_chat = label;
                            cx.notify();
                        });
                    })
                    .overflow_hidden()
                    .text_size(px(12.))
                    .font_weight(if active {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if active { look.ink } else { look.muted })
                    .child(label)
            };

            inner_sidebar = inner_sidebar
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(
                            div()
                                .px(px(8.))
                                .text_size(px(11.))
                                .text_color(look.faint)
                                .child("Pinned"),
                        )
                        .child(chat_item(0, "Tone of voice, in five rules", false)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(
                            div()
                                .px(px(8.))
                                .text_size(px(11.))
                                .text_color(look.faint)
                                .child("Projects"),
                        )
                        .child(
                            div()
                                .px(px(8.))
                                .py(px(5.))
                                .flex()
                                .items_center()
                                .gap(px(7.))
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(
                                    svg()
                                        .path("icons/folder.svg")
                                        .size(px(13.))
                                        .text_color(look.muted),
                                )
                                .child("Summer collection"),
                        )
                        .child(chat_item(1, "Best fabric for a summer overshirt", true))
                        .child(chat_item(2, "Colour names for the linen line", true))
                        .child(chat_item(3, "Size chart for relaxed fits", true))
                        .children(["Brand", "Hiring", "Research"].into_iter().map(|p| {
                            div()
                                .px(px(8.))
                                .py(px(5.))
                                .flex()
                                .items_center()
                                .gap(px(7.))
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child(
                                    svg()
                                        .path("icons/folder.svg")
                                        .size(px(13.))
                                        .text_color(look.faint),
                                )
                                .child(p)
                        })),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(
                            div()
                                .px(px(8.))
                                .text_size(px(11.))
                                .text_color(look.faint)
                                .child("Chats"),
                        )
                        .child(chat_item(4, "Packing list for Lisbon", false))
                        .child(chat_item(5, "Reply to the agency", false)),
                );
        }

        // Center chat thread column.
        let thread = if self.loading {
            div()
                .flex_1()
                .p(px(22.))
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(Skeleton::new().width(px(140.)).height(px(14.)))
                .child(Skeleton::new().height(px(14.)))
                .child(Skeleton::new().width(px(280.)).height(px(14.)))
                .child(
                    div().flex().justify_end().child(
                        Skeleton::new()
                            .width(px(220.))
                            .height(px(40.))
                            .radius(px(14.)),
                    ),
                )
                .child(Skeleton::new().height(px(14.)))
        } else if is_empty {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p(px(28.))
                .child(
                    EmptyState::new("No chats yet")
                        .icon(ButtonIcon::path("icons/message-square.svg"))
                        .text("Ask anything below — the assistant searches the web and opens what it finds on the right."),
                )
        } else {
            let st_csv = state.clone();
            let st_md = state.clone();
            div()
                .flex_1()
                .px(px(22.))
                .py(px(18.))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(pixel_mark_bare("assistant", hex(0x8b5cf6), 2.8))
                        .child(div().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).text_color(look.ink).child("Assistant"))
                        .child(div().text_size(px(11.5)).text_color(look.faint).child("11:27 AM")),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(12.))
                        .text_color(look.muted)
                        .child(svg().path("icons/check.svg").size(px(12.)).text_color(look.success))
                        .child("Ran 3 tools · 3.1s"),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .text_color(look.ink)
                        .child("Linen breathes best – it pulls moisture off the skin and dries fast, which is why it feels cool on a hot day. The trade-off is creasing: a pure linen overshirt looks lived-in after an hour."),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .text_color(look.ink)
                        .child("For an overshirt I'd take a linen-cotton blend around 55/45 at 160–180 gsm: it keeps most of the coolness, creases far less and is soft from the first wear. Pure linen if the relaxed look is the point; seersucker if it has to look sharp all day."),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .id(SharedString::from(format!("{id_str}-chip-csv")))
                                .h(px(28.))
                                .px(px(10.))
                                .rounded(px(7.))
                                .bg(look.subtle)
                                .border_1()
                                .border_color(if active_tab == "csv" { look.line_strong } else { look.line })
                                .cursor(CursorStyle::PointingHand)
                                .on_click(move |_, _, cx| {
                                    st_csv.update(cx, |s, cx| {
                                        s.active_tab = "csv";
                                        cx.notify();
                                    });
                                })
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(svg().path("icons/table.svg").size(px(12.)).text_color(hex(0x16a34a)))
                                .child(div().text_size(px(12.)).text_color(look.ink).child("fabric-comparison.csv")),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("{id_str}-chip-md")))
                                .h(px(28.))
                                .px(px(10.))
                                .rounded(px(7.))
                                .bg(look.subtle)
                                .border_1()
                                .border_color(if active_tab == "md" { look.line_strong } else { look.line })
                                .cursor(CursorStyle::PointingHand)
                                .on_click(move |_, _, cx| {
                                    st_md.update(cx, |s, cx| {
                                        s.active_tab = "md";
                                        cx.notify();
                                    });
                                })
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(svg().path("icons/file-text.svg").size(px(12.)).text_color(hex(0x2563eb)))
                                .child(div().text_size(px(12.)).text_color(look.ink).child("sources.md")),
                        ),
                )
                .child(
                    div().flex().justify_end().child(
                        div()
                            .max_w(px(330.))
                            .px(px(14.))
                            .py(px(10.))
                            .rounded(px(14.))
                            .bg(look.chip)
                            .text_size(px(13.))
                            .line_height(px(19.))
                            .text_color(look.ink)
                            .child("Which weight for a shirt you can wear open over a T-shirt?"),
                    ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(pixel_mark_bare("assistant", hex(0x8b5cf6), 2.8))
                        .child(div().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).text_color(look.ink).child("Assistant"))
                        .child(div().text_size(px(11.5)).text_color(look.faint).child("11:31 AM")),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(12.))
                        .text_color(look.muted)
                        .child(svg().path("icons/check.svg").size(px(12.)).text_color(look.success))
                        .child("Ran 1 tool · 1.2s"),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .text_color(look.ink)
                        .child("Go a little heavier than a shirt: 180–200 gsm. It hangs straight when it's open, doesn't cling to the T-shirt underneath and still breathes – under 160 gsm it starts to look like a shirt you forgot to button."),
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
                div().flex_none().px(px(18.)).pb(px(14.)).child(
                    ChatComposer::new(SharedString::from(format!("{id_str}-composer")))
                        .placeholder("Ask anything – it searches the web")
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

        let main_content = div()
            .size_full()
            .flex()
            .overflow_hidden()
            .child(inner_sidebar)
            .child(chat_col);

        // Right work area panel (fabric-comparison.csv / sources.md).
        let panel_title = if active_tab == "csv" {
            "fabric-comparison.csv"
        } else {
            "sources.md"
        };
        let panel_body = if self.loading {
            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(Skeleton::new().width(px(170.)).height(px(16.)))
                .child(Skeleton::new().height(px(180.)).radius(px(8.)))
        } else if is_empty {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p(px(20.))
                .child(
                    EmptyState::new("No files yet")
                        .icon(ButtonIcon::path("icons/table.svg"))
                        .text("Tables, notes and cited sources appear here as the assistant researches."),
                )
        } else {
            let st_tcsv = state.clone();
            let st_tmd = state.clone();
            let tab_bar = div()
                .px(px(12.))
                .pt(px(8.))
                .pb(px(8.))
                .border_b_1()
                .border_color(look.line)
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .id(SharedString::from(format!("{id_str}-pt-csv")))
                        .h(px(26.))
                        .px(px(9.))
                        .rounded(px(6.))
                        .cursor(CursorStyle::PointingHand)
                        .when(active_tab == "csv", |el| el.bg(look.chip))
                        .on_click(move |_, _, cx| {
                            st_tcsv.update(cx, |s, cx| {
                                s.active_tab = "csv";
                                cx.notify();
                            });
                        })
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .text_size(px(11.5))
                        .text_color(if active_tab == "csv" {
                            look.ink
                        } else {
                            look.muted
                        })
                        .child(
                            svg()
                                .path("icons/table.svg")
                                .size(px(11.))
                                .text_color(hex(0x16a34a)),
                        )
                        .child("fabric-comparison.csv"),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("{id_str}-pt-md")))
                        .h(px(26.))
                        .px(px(9.))
                        .rounded(px(6.))
                        .cursor(CursorStyle::PointingHand)
                        .when(active_tab == "md", |el| el.bg(look.chip))
                        .on_click(move |_, _, cx| {
                            st_tmd.update(cx, |s, cx| {
                                s.active_tab = "md";
                                cx.notify();
                            });
                        })
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .text_size(px(11.5))
                        .text_color(if active_tab == "md" {
                            look.ink
                        } else {
                            look.muted
                        })
                        .child(
                            svg()
                                .path("icons/file-text.svg")
                                .size(px(11.))
                                .text_color(hex(0x2563eb)),
                        )
                        .child("sources.md"),
                );

            let content = if active_tab == "csv" {
                let rows = [
                    ("1", "Fabric", "Weight (gsm)", "Breathes", "Creases", true),
                    ("2", "Linen", "150–190", "Best", "A lot", false),
                    (
                        "3",
                        "Linen-cotton 55/45",
                        "160–180",
                        "Very well",
                        "Some",
                        false,
                    ),
                    ("4", "Cotton poplin", "110–130", "Well", "Little", false),
                    (
                        "5",
                        "Cotton seersucker",
                        "140–160",
                        "Very well",
                        "Hardly",
                        false,
                    ),
                ];
                let sel_bg = if look.is_dark {
                    rgba(59, 130, 246, 0.16)
                } else {
                    rgba(59, 130, 246, 0.08)
                };
                let mut grid = div().border_t_1().border_color(look.line).flex().flex_col();
                grid = grid.child(
                    div()
                        .h(px(24.))
                        .bg(look.subtle)
                        .border_b_1()
                        .border_color(look.line)
                        .flex()
                        .items_center()
                        .text_size(px(11.))
                        .text_color(look.muted)
                        .child(div().w(px(22.)).flex_none().text_center().child(""))
                        .child(
                            div()
                                .w(px(110.))
                                .flex_none()
                                .h_full()
                                .bg(sel_bg)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child("A"),
                        )
                        .child(div().w(px(68.)).flex_none().text_center().child("B"))
                        .child(div().w(px(62.)).flex_none().text_center().child("C"))
                        .child(div().flex_1().min_w_0().text_center().child("D")),
                );
                for (num, a, b, c, d, header) in rows {
                    let is_a2 = num == "2";
                    grid = grid.child(
                        div()
                            .h(px(28.))
                            .border_b_1()
                            .border_color(look.line)
                            .flex()
                            .items_center()
                            .text_size(px(11.))
                            .font_weight(if header {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(look.ink)
                            .child(
                                div()
                                    .w(px(22.))
                                    .flex_none()
                                    .text_size(px(10.5))
                                    .text_color(look.faint)
                                    .text_center()
                                    .child(num),
                            )
                            .child(
                                div()
                                    .w(px(110.))
                                    .flex_none()
                                    .h_full()
                                    .px(px(5.))
                                    .border_r_1()
                                    .border_color(if is_a2 { look.ink } else { look.line })
                                    .when(is_a2, |el| el.border_1().border_color(look.ink))
                                    .flex()
                                    .items_center()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(a),
                            )
                            .child(
                                div()
                                    .w(px(68.))
                                    .flex_none()
                                    .px(px(5.))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(b),
                            )
                            .child(
                                div()
                                    .w(px(62.))
                                    .flex_none()
                                    .px(px(5.))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(c),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .px(px(5.))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(d),
                            ),
                    );
                }
                div()
                    .p(px(14.))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                div()
                                    .size(px(28.))
                                    .rounded(px(7.))
                                    .bg(if look.is_dark {
                                        rgba(22, 163, 74, 0.18)
                                    } else {
                                        rgba(22, 163, 74, 0.1)
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        svg()
                                            .path("icons/table.svg")
                                            .size(px(14.))
                                            .text_color(hex(0x16a34a)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.ink)
                                            .child("fabric-comparison.csv"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .text_color(look.muted)
                                            .child("Just now"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .h(px(28.))
                            .px(px(10.))
                            .rounded(px(7.))
                            .border_1()
                            .border_color(look.line)
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .text_size(px(11.5))
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child("A2"),
                            )
                            .child(div().text_color(look.faint).child("fx"))
                            .child(div().text_color(look.text).child("Linen")),
                    )
                    .child(grid)
            } else {
                div()
                    .p(px(14.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.ink)
                            .child("Sources checked"),
                    )
                    .children(
                        [
                            (
                                "1. Portuguese Linen Mills – GSM Guide",
                                "160–200 gsm shirting vs overshirt weights",
                            ),
                            (
                                "2. Textile Exchange Breathability Report",
                                "Moisture regain comparison: flax vs combed cotton",
                            ),
                            (
                                "3. Fieldwork Summer '25 Fit Notes",
                                "Customer feedback on pure linen creasing",
                            ),
                        ]
                        .into_iter()
                        .map(|(t, s)| {
                            div()
                                .p(px(10.))
                                .rounded(px(8.))
                                .border_1()
                                .border_color(look.line)
                                .flex()
                                .flex_col()
                                .gap(px(3.))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child(t),
                                )
                                .child(div().text_size(px(11.5)).text_color(look.muted).child(s))
                        }),
                    )
            };

            div().flex().flex_col().child(tab_bar).child(content)
        };

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .rail(rail)
            .sidebar_width(0.)
            .side_cards(false)
            .no_header()
            .panel_width(365.)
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
            AgentChatRailScreen::new("agent_chat_rail-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_agent_chat_rail_states(cx: &mut TestAppContext) {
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
