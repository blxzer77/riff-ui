//! riff-uiux `Agent Inbox` (`inbox`): two-pane orchestrator decision inbox
//! with Open / Done list, numbered decision options with pros/cons, visual
//! pick wireframes, approval fact cards, question suggestions, and a Task
//! context panel on the right.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, CursorStyle, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, Rgba, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, svg,
};
use riff_ui::button::{Button, ButtonIcon, ButtonSize, ButtonVariant};
use riff_ui::empty_state::EmptyState;
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellGroup, ShellLayout, ShellNavItem, ShellUser};

#[derive(Clone, Copy, PartialEq, Eq)]
enum InboxKind {
    Decision,
    Pick,
    Approval,
    Question,
}

impl InboxKind {
    fn icon(self) -> &'static str {
        match self {
            Self::Decision => "icons/git-branch.svg",
            Self::Pick => "icons/layout-grid.svg",
            Self::Approval => "icons/circle-check.svg",
            Self::Question => "icons/message-circle.svg",
        }
    }

    fn color(self, dark: bool) -> Hsla {
        match self {
            Self::Decision => hex(if dark { 0xb98af0 } else { 0xa651f0 }),
            Self::Pick => hex(if dark { 0x4fb0fe } else { 0x0190fe }),
            Self::Approval => hex(if dark { 0x7dcf9f } else { 0x1e8a4f }),
            Self::Question => hex(if dark { 0xf2a15c } else { 0xf28a2e }),
        }
    }
}

struct InboxOption {
    id: &'static str,
    title: &'static str,
    summary: &'static str,
    recommended: bool,
    pros: &'static [&'static str],
    cons: &'static [&'static str],
}

struct InboxItemSeed {
    id: &'static str,
    kind: InboxKind,
    question: &'static str,
    context: &'static str,
    task: &'static str,
    short_time: &'static str,
    long_time: &'static str,
    unread: bool,
    options: &'static [InboxOption],
    facts: &'static [(&'static str, &'static str)],
    suggestions: &'static [&'static str],
    done_answer: Option<(&'static str, &'static str)>,
}

const OPEN_ITEMS: &[InboxItemSeed] = &[
    InboxItemSeed {
        id: "queue",
        kind: InboxKind::Decision,
        question: "Which queue should the ingest service use?",
        context: "Events arrive in bursts of up to 20k a minute. The service needs retries, and a way to replay a day of events after a bad deploy.",
        task: "Ingest pipeline",
        short_time: "4m",
        long_time: "4 minutes ago",
        unread: true,
        options: &[
            InboxOption {
                id: "kafka",
                title: "Kafka",
                summary: "A durable log – replay is built in",
                recommended: true,
                pros: &[
                    "Replays any day after a bad deploy",
                    "Takes the bursts with room to spare",
                ],
                cons: &[
                    "One more cluster to run",
                    "Overkill below a thousand events a minute",
                ],
            },
            InboxOption {
                id: "sqs",
                title: "SQS",
                summary: "Managed, nothing to operate",
                recommended: false,
                pros: &[
                    "No servers, pay per message",
                    "Retries and dead letters built in",
                ],
                cons: &[
                    "No replay – a message is gone once read",
                    "Ordering only in FIFO queues",
                ],
            },
            InboxOption {
                id: "pg",
                title: "Postgres queue",
                summary: "Use the database you already have",
                recommended: false,
                pros: &["Nothing new to deploy", "Jobs and data in one transaction"],
                cons: &[
                    "Won't keep up with the bursts",
                    "Replay means writing it yourself",
                ],
            },
        ],
        facts: &[],
        suggestions: &[],
        done_answer: None,
    },
    InboxItemSeed {
        id: "empty-state",
        kind: InboxKind::Pick,
        question: "Which empty state for the dashboard?",
        context: "New accounts land on an empty dashboard until their first sync finishes, about ten minutes.",
        task: "Client dashboard",
        short_time: "18m",
        long_time: "18 minutes ago",
        unread: true,
        options: &[
            InboxOption {
                id: "illustration",
                title: "Illustration",
                summary: "",
                recommended: true,
                pros: &[],
                cons: &[],
            },
            InboxOption {
                id: "checklist",
                title: "Setup checklist",
                summary: "",
                recommended: false,
                pros: &[],
                cons: &[],
            },
            InboxOption {
                id: "sample",
                title: "Sample data",
                summary: "",
                recommended: false,
                pros: &[],
                cons: &[],
            },
        ],
        facts: &[],
        suggestions: &[],
        done_answer: None,
    },
    InboxItemSeed {
        id: "weekly",
        kind: InboxKind::Approval,
        question: "Send the weekly update to Northwind?",
        context: "Drafted from this week's merged work and the two open questions. It goes out from your address.",
        task: "Weekly update",
        short_time: "42m",
        long_time: "42 minutes ago",
        unread: true,
        options: &[],
        facts: &[
            ("To", "Dana Reyes, Northwind"),
            ("Subject", "Week 45: ingest is live, dashboard in review"),
            (
                "Body",
                "Ingest runs on staging and took Tuesday's spike without losing an event…",
            ),
        ],
        suggestions: &[],
        done_answer: None,
    },
    InboxItemSeed {
        id: "tone",
        kind: InboxKind::Question,
        question: "What tone should the launch post have?",
        context: "The post announces the client portal on Thursday. The draft is ready apart from its voice.",
        task: "Launch post",
        short_time: "1h",
        long_time: "1 hour ago",
        unread: false,
        options: &[],
        facts: &[],
        suggestions: &[
            "Calm and factual",
            "Warm, a little playful",
            "Short, for developers",
        ],
        done_answer: None,
    },
    InboxItemSeed {
        id: "api-v1",
        kind: InboxKind::Decision,
        question: "Keep the old API until March or drop it now?",
        context: "Two clients still call v1, about 4% of traffic. Keeping it means every fix lands twice.",
        task: "API migration",
        short_time: "3h",
        long_time: "3 hours ago",
        unread: false,
        options: &[
            InboxOption {
                id: "keep",
                title: "Keep it until March",
                summary: "Clients move at their own pace",
                recommended: true,
                pros: &["No rushed migrations for the two clients"],
                cons: &["Every fix lands in two versions"],
            },
            InboxOption {
                id: "drop",
                title: "Drop it now",
                summary: "One codebase from next week",
                recommended: false,
                pros: &["Half the surface to maintain"],
                cons: &["Two clients have to move this week"],
            },
        ],
        facts: &[],
        suggestions: &[],
        done_answer: None,
    },
];

const DONE_ITEMS: &[InboxItemSeed] = &[
    InboxItemSeed {
        id: "summaries",
        kind: InboxKind::Decision,
        question: "Which model should summarise support tickets?",
        context: "",
        task: "Support triage",
        short_time: "Yesterday",
        long_time: "Yesterday",
        unread: false,
        options: &[],
        facts: &[],
        suggestions: &[],
        done_answer: Some((
            "The small model",
            "Runs on 2 of 5 support queues · 94% match",
        )),
    },
    InboxItemSeed {
        id: "auth-merge",
        kind: InboxKind::Approval,
        question: "Merge the auth refactor before the demo?",
        context: "",
        task: "Auth refactor",
        short_time: "Yesterday",
        long_time: "Yesterday",
        unread: false,
        options: &[],
        facts: &[],
        suggestions: &[],
        done_answer: Some((
            "Approved",
            "Merged into main · Deployed to staging before the demo",
        )),
    },
];

fn hex(rgb: u32) -> Hsla {
    Rgba {
        r: ((rgb >> 16) & 0xff) as f32 / 255.,
        g: ((rgb >> 8) & 0xff) as f32 / 255.,
        b: (rgb & 0xff) as f32 / 255.,
        a: 1.,
    }
    .into()
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Hsla {
    Rgba {
        r: r as f32 / 255.,
        g: g as f32 / 255.,
        b: b as f32 / 255.,
        a,
    }
    .into()
}

struct InboxState {
    tab: &'static str,
    selected_id: &'static str,
    picked_opt: &'static str,
    toast: Option<SharedString>,
}

impl Default for InboxState {
    fn default() -> Self {
        Self {
            tab: "open",
            selected_id: "queue",
            picked_opt: "kafka",
            toast: None,
        }
    }
}

/// Orchestrator decision inbox screen (`inbox`).
#[derive(IntoElement)]
pub struct InboxScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl InboxScreen {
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

    pub fn workspace(mut self, name: impl Into<SharedString>) -> Self {
        self.workspace = name.into();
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

impl RenderOnce for InboxScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| InboxState::default());
        let snap = state.read(cx);
        let tab = snap.tab;
        let selected_id = snap.selected_id;
        let picked_opt = snap.picked_opt;
        let toast = snap.toast.clone();

        let is_empty = self.empty && !self.loading;

        let mut inbox_item = ShellNavItem::new("Inbox", "icons/inbox.svg");
        if !self.loading && !is_empty {
            inbox_item = inbox_item.count(OPEN_ITEMS.len());
        }
        let nav = vec![
            inbox_item,
            ShellNavItem::new("Thread", "icons/message-square.svg"),
            ShellNavItem::new("Tasks", "icons/square-check.svg").count(3),
            ShellNavItem::new("Activity", "icons/activity.svg"),
            ShellNavItem::new("Memory", "icons/database.svg"),
        ];
        let groups = vec![ShellGroup::new(
            "Projects",
            vec![
                ShellNavItem::new("Northwind", "icons/folder.svg"),
                ShellNavItem::new("Evalkit", "icons/folder.svg"),
                ShellNavItem::new("Platform", "icons/folder.svg"),
            ],
        )];

        let list_items: &[InboxItemSeed] = if is_empty {
            &[]
        } else if tab == "open" {
            OPEN_ITEMS
        } else {
            DONE_ITEMS
        };

        let active_item = list_items
            .iter()
            .find(|it| it.id == selected_id)
            .or_else(|| list_items.first());

        // Left 320px list pane.
        let st_open = state.clone();
        let st_done = state.clone();
        let mut left_pane = div()
            .w(px(250.))
            .flex_none()
            .h_full()
            .border_r_1()
            .border_color(look.line)
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(48.))
                    .flex_none()
                    .pl(px(20.))
                    .pr(px(12.))
                    .border_b_1()
                    .border_color(look.line)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(8.))
                            .text_size(px(13.))
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child("Inbox"),
                            )
                            .when(!self.loading && !is_empty, |el| {
                                el.child(
                                    div()
                                        .text_color(look.faint)
                                        .child(OPEN_ITEMS.len().to_string()),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(2.))
                            .child(
                                div()
                                    .id(SharedString::from(format!("{id_str}-tab-open")))
                                    .h(px(28.))
                                    .px(px(8.))
                                    .rounded(px(6.))
                                    .cursor(CursorStyle::PointingHand)
                                    .when(tab == "open", |el| el.bg(look.chip).text_color(look.ink))
                                    .when(tab != "open", |el| el.text_color(look.muted))
                                    .flex()
                                    .items_center()
                                    .text_size(px(13.))
                                    .on_click(move |_, _, cx| {
                                        st_open.update(cx, |st, cx| {
                                            st.tab = "open";
                                            st.selected_id = "queue";
                                            st.picked_opt = "kafka";
                                            cx.notify();
                                        });
                                    })
                                    .child("Open"),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("{id_str}-tab-done")))
                                    .h(px(28.))
                                    .px(px(8.))
                                    .rounded(px(6.))
                                    .cursor(CursorStyle::PointingHand)
                                    .when(tab == "done", |el| el.bg(look.chip).text_color(look.ink))
                                    .when(tab != "done", |el| el.text_color(look.muted))
                                    .flex()
                                    .items_center()
                                    .text_size(px(13.))
                                    .on_click(move |_, _, cx| {
                                        st_done.update(cx, |st, cx| {
                                            st.tab = "done";
                                            st.selected_id = "summaries";
                                            cx.notify();
                                        });
                                    })
                                    .child("Done"),
                            ),
                    ),
            );

        let mut rows_col = div()
            .flex_1()
            .px(px(8.))
            .py(px(6.))
            .flex()
            .flex_col()
            .gap(px(2.));
        if self.loading {
            for w in [190., 164., 208., 152., 180.] {
                rows_col = rows_col.child(
                    div()
                        .h(px(56.))
                        .px(px(12.))
                        .py(px(10.))
                        .flex()
                        .items_start()
                        .gap(px(12.))
                        .child(
                            Skeleton::new()
                                .width(px(16.))
                                .height(px(16.))
                                .radius(px(4.)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .child(Skeleton::new().width(px(w)).height(px(10.)))
                                .child(Skeleton::new().width(px(96.)).height(px(8.))),
                        ),
                );
            }
        } else if list_items.is_empty() {
            rows_col = rows_col.child(
                div()
                    .px(px(12.))
                    .py(px(10.))
                    .text_size(px(13.))
                    .text_color(look.muted)
                    .child(if tab == "open" {
                        "Nothing waiting on you"
                    } else {
                        "Nothing done yet"
                    }),
            );
        } else {
            for (i, item) in list_items.iter().enumerate() {
                let selected = active_item.is_some_and(|a| a.id == item.id);
                let st_pick = state.clone();
                let item_id = item.id;
                let default_opt = item
                    .options
                    .iter()
                    .find(|o| o.recommended)
                    .or_else(|| item.options.first())
                    .map(|o| o.id)
                    .unwrap_or("");
                let glyph_color = if item.done_answer.is_some() {
                    look.success
                } else {
                    item.kind.color(look.is_dark)
                };
                let glyph_icon = if item.done_answer.is_some() {
                    "icons/circle-check.svg"
                } else {
                    item.kind.icon()
                };

                rows_col =
                    rows_col.child(
                        div()
                            .id((SharedString::from(format!("{id_str}-row")), i))
                            .h(px(56.))
                            .px(px(12.))
                            .py(px(10.))
                            .rounded(px(8.))
                            .cursor(CursorStyle::PointingHand)
                            .when(selected, |el| el.bg(look.chip))
                            .when(!selected, |el| el.hover(|s| s.bg(look.hover)))
                            .on_click(move |_, _, cx| {
                                st_pick.update(cx, |st, cx| {
                                    st.selected_id = item_id;
                                    st.picked_opt = default_opt;
                                    cx.notify();
                                });
                            })
                            .flex()
                            .items_start()
                            .gap(px(10.))
                            .child(div().pt(px(2.)).flex_none().child(
                                svg().path(glyph_icon).size(px(15.)).text_color(glyph_color),
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .line_height(px(20.))
                                            .text_color(look.ink)
                                            .truncate()
                                            .child(item.question),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .text_size(px(12.))
                                            .line_height(px(16.))
                                            .text_color(look.muted)
                                            .child(div().truncate().child(item.task))
                                            .child(div().text_color(look.faint).child("·"))
                                            .child(div().flex_none().child(item.short_time)),
                                    ),
                            )
                            .when(item.unread, |el| {
                                el.child(
                                    div()
                                        .mt(px(7.))
                                        .size(px(6.))
                                        .flex_none()
                                        .rounded(px(99.))
                                        .bg(look.accent),
                                )
                            }),
                    );
            }
        }
        left_pane = left_pane.child(rows_col);

        // Right detail reading pane.
        let detail_pane = if is_empty {
            div()
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .px(px(24.))
                .child(
                    EmptyState::new("Nothing in your inbox yet")
                        .icon(ButtonIcon::path("icons/inbox.svg"))
                        .text("When the orchestrator needs a decision, an approval or an answer from you, it lands here.")
                        .action(
                            Button::new(SharedString::from(format!("{id_str}-go-thread"))).label("Go to Thread")
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Sm)
                            .icon(ButtonIcon::path("icons/message-square.svg")),
                        ),
                )
        } else if self.loading {
            div()
                .flex_1()
                .h_full()
                .px(px(40.))
                .py(px(56.))
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(Skeleton::new().width(px(160.)).height(px(10.)))
                .child(Skeleton::new().width(px(360.)).height(px(22.)))
                .child(Skeleton::new().height(px(160.)).radius(px(10.)))
        } else if let Some(item) = active_item {
            let rec_bg = if look.is_dark {
                rgba(0, 119, 255, 0.22)
            } else {
                rgba(0, 143, 245, 0.10)
            };
            let rec_fg = if look.is_dark {
                hex(0x4fb0fe)
            } else {
                hex(0x006dcb)
            };

            let mut col = div()
                .w_full()
                .max_w(px(560.))
                .mx_auto()
                .px(px(32.))
                .py(px(48.))
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(12.))
                        .text_color(look.muted)
                        .child(
                            svg()
                                .path(if item.done_answer.is_some() {
                                    "icons/circle-check.svg"
                                } else {
                                    item.kind.icon()
                                })
                                .size(px(14.))
                                .text_color(if item.done_answer.is_some() {
                                    look.success
                                } else {
                                    item.kind.color(look.is_dark)
                                }),
                        )
                        .child(item.task)
                        .child(div().text_color(look.faint).child("·"))
                        .child(if item.done_answer.is_some() {
                            "Done"
                        } else {
                            item.long_time
                        }),
                )
                .child(
                    div()
                        .mt(px(10.))
                        .text_size(px(22.))
                        .line_height(px(30.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .child(item.question),
                );

            if !item.context.is_empty() {
                col = col.child(
                    div()
                        .mt(px(12.))
                        .text_size(px(14.))
                        .line_height(px(22.))
                        .text_color(look.text)
                        .child(item.context),
                );
            }

            if let Some((ans, outcome)) = item.done_answer {
                col = col.child(
                    div()
                        .mt(px(24.))
                        .px(px(16.))
                        .py(px(12.))
                        .rounded(px(10.))
                        .bg(look.card)
                        .shadow(look.card_shadow.clone())
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    svg()
                                        .path("icons/circle-check.svg")
                                        .size(px(15.))
                                        .text_color(look.success),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child(ans),
                                ),
                        )
                        .child(
                            div()
                                .pl(px(23.))
                                .text_size(px(12.5))
                                .text_color(look.muted)
                                .child(outcome),
                        ),
                );
            } else {
                match item.kind {
                    InboxKind::Decision => {
                        let mut opts_card = div()
                            .mt(px(26.))
                            .p(px(4.))
                            .rounded(px(10.))
                            .bg(look.card)
                            .shadow(look.card_shadow.clone())
                            .flex()
                            .flex_col()
                            .gap(px(2.));
                        for (idx, opt) in item.options.iter().enumerate() {
                            let active = picked_opt == opt.id;
                            let st_opt = state.clone();
                            let oid = opt.id;
                            opts_card = opts_card.child(
                                div()
                                    .id((SharedString::from(format!("{id_str}-opt")), idx))
                                    .px(px(12.))
                                    .py(px(10.))
                                    .rounded(px(6.))
                                    .cursor(CursorStyle::PointingHand)
                                    .when(active, |el| el.bg(look.chip))
                                    .when(!active, |el| el.hover(|s| s.bg(look.hover)))
                                    .on_click(move |_, _, cx| {
                                        st_opt.update(cx, |st, cx| {
                                            st.picked_opt = oid;
                                            cx.notify();
                                        });
                                    })
                                    .flex()
                                    .items_start()
                                    .gap(px(12.))
                                    .child(
                                        div()
                                            .size(px(20.))
                                            .flex_none()
                                            .rounded(px(5.))
                                            .when(active, |el| {
                                                el.bg(look.button).text_color(look.on_ink)
                                            })
                                            .when(!active, |el| {
                                                el.border_1()
                                                    .border_color(look.line_strong)
                                                    .text_color(look.muted)
                                            })
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(11.))
                                            .child((idx + 1).to_string()),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.))
                                                    .child(
                                                        div()
                                                            .text_size(px(13.))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(look.ink)
                                                            .child(opt.title),
                                                    )
                                                    .when(opt.recommended, |el| {
                                                        el.child(
                                                            div()
                                                                .px(px(6.))
                                                                .py(px(1.))
                                                                .rounded(px(4.))
                                                                .bg(rec_bg)
                                                                .text_size(px(11.))
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(rec_fg)
                                                                .child("Recommended"),
                                                        )
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(13.))
                                                    .line_height(px(20.))
                                                    .text_color(look.muted)
                                                    .child(opt.summary),
                                            )
                                            .when(
                                                active
                                                    && (!opt.pros.is_empty()
                                                        || !opt.cons.is_empty()),
                                                |el| {
                                                    el.child(
                                                        div()
                                                            .mt(px(8.))
                                                            .flex()
                                                            .flex_col()
                                                            .gap(px(2.))
                                                            .children(opt.pros.iter().map(|p| {
                                                                div()
                                                                    .flex()
                                                                    .gap(px(8.))
                                                                    .text_size(px(12.))
                                                                    .text_color(look.muted)
                                                                    .child(
                                                                        div()
                                                                            .flex_none()
                                                                            .text_color(look.faint)
                                                                            .child("+"),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .flex_1()
                                                                            .min_w_0()
                                                                            .child(*p),
                                                                    )
                                                            }))
                                                            .children(opt.cons.iter().map(|c| {
                                                                div()
                                                                    .flex()
                                                                    .gap(px(8.))
                                                                    .text_size(px(12.))
                                                                    .text_color(look.muted)
                                                                    .child(
                                                                        div()
                                                                            .flex_none()
                                                                            .text_color(look.faint)
                                                                            .child("–"),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .flex_1()
                                                                            .min_w_0()
                                                                            .child(*c),
                                                                    )
                                                            })),
                                                    )
                                                },
                                            ),
                                    ),
                            );
                        }
                        col = col.child(opts_card);
                    }
                    InboxKind::Pick => {
                        let mut grid = div().mt(px(26.)).flex().gap(px(8.));
                        for (idx, opt) in item.options.iter().enumerate() {
                            let active = picked_opt == opt.id;
                            let st_opt = state.clone();
                            let oid = opt.id;
                            grid = grid.child(
                                div()
                                    .id((SharedString::from(format!("{id_str}-pick")), idx))
                                    .flex_1()
                                    .p(px(6.))
                                    .rounded(px(10.))
                                    .cursor(CursorStyle::PointingHand)
                                    .when(active, |el| el.bg(look.chip))
                                    .on_click(move |_, _, cx| {
                                        st_opt.update(cx, |st, cx| {
                                            st.picked_opt = oid;
                                            cx.notify();
                                        });
                                    })
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .h(px(76.))
                                            .rounded(px(6.))
                                            .bg(look.card)
                                            .shadow(look.card_shadow.clone())
                                            .p(px(10.))
                                            .flex()
                                            .flex_col()
                                            .justify_center()
                                            .gap(px(5.))
                                            .child(
                                                div()
                                                    .w(px(48.))
                                                    .h(px(6.))
                                                    .rounded(px(3.))
                                                    .bg(look.line_strong),
                                            )
                                            .child(
                                                div()
                                                    .w(px(72.))
                                                    .h(px(4.))
                                                    .rounded(px(2.))
                                                    .bg(look.line),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(
                                                div()
                                                    .size(px(18.))
                                                    .rounded(px(5.))
                                                    .when(active, |el| {
                                                        el.bg(look.button).text_color(look.on_ink)
                                                    })
                                                    .when(!active, |el| {
                                                        el.border_1()
                                                            .border_color(look.line_strong)
                                                            .text_color(look.muted)
                                                    })
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .text_size(px(11.))
                                                    .child((idx + 1).to_string()),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(13.))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(look.ink)
                                                    .child(opt.title),
                                            ),
                                    ),
                            );
                        }
                        col = col.child(grid);
                    }
                    InboxKind::Approval => {
                        let mut facts_card = div()
                            .mt(px(26.))
                            .px(px(16.))
                            .py(px(4.))
                            .rounded(px(10.))
                            .bg(look.card)
                            .shadow(look.card_shadow.clone())
                            .flex()
                            .flex_col();
                        for (i, (k, v)) in item.facts.iter().enumerate() {
                            facts_card = facts_card.child(
                                div()
                                    .min_h(px(40.))
                                    .py(px(8.))
                                    .when(i > 0, |el| el.border_t_1().border_color(look.line))
                                    .flex()
                                    .items_center()
                                    .gap(px(12.))
                                    .text_size(px(13.))
                                    .child(
                                        div()
                                            .w(px(68.))
                                            .flex_none()
                                            .text_color(look.muted)
                                            .child(*k),
                                    )
                                    .child(div().flex_1().text_color(look.ink).child(*v)),
                            );
                        }
                        col = col.child(facts_card);
                    }
                    InboxKind::Question => {
                        col = col.child(
                            div()
                                .mt(px(26.))
                                .flex()
                                .flex_col()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .h(px(84.))
                                        .p(px(12.))
                                        .rounded(px(8.))
                                        .bg(look.card)
                                        .shadow(look.card_shadow.clone())
                                        .text_size(px(13.))
                                        .text_color(look.placeholder)
                                        .child("Write your answer…"),
                                )
                                .child(div().flex().flex_wrap().gap(px(6.)).children(
                                    item.suggestions.iter().map(|s| {
                                        div()
                                            .h(px(28.))
                                            .px(px(10.))
                                            .rounded(px(6.))
                                            .bg(look.chip)
                                            .flex()
                                            .items_center()
                                            .text_size(px(13.))
                                            .text_color(look.text)
                                            .child(*s)
                                    }),
                                )),
                        );
                    }
                }

                // Footer reply bar + actions.
                let st_send = state.clone();
                let send_label = if item.kind == InboxKind::Approval {
                    "Approve"
                } else {
                    "Send"
                };
                col = col.child(
                    div()
                        .mt(px(16.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .when(item.kind != InboxKind::Question, |el| {
                            el.child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .h(px(32.))
                                    .px(px(12.))
                                    .rounded(px(8.))
                                    .bg(look.card)
                                    .shadow(look.card_shadow.clone())
                                    .flex()
                                    .items_center()
                                    .text_size(px(13.))
                                    .text_color(look.placeholder)
                                    .child("Or tell it something else…"),
                            )
                        })
                        .child(
                            div()
                                .flex_none()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    Button::new(SharedString::from(format!("{id_str}-later")))
                                        .label("Later")
                                        .variant(ButtonVariant::Ghost)
                                        .size(ButtonSize::Sm),
                                )
                                .when(item.kind == InboxKind::Approval, |el| {
                                    el.child(
                                        Button::new(SharedString::from(format!(
                                            "{id_str}-decline"
                                        )))
                                        .label("Decline")
                                        .variant(ButtonVariant::Secondary)
                                        .size(ButtonSize::Sm),
                                    )
                                })
                                .child(
                                    Button::new(SharedString::from(format!("{id_str}-send")))
                                        .label(send_label)
                                        .size(ButtonSize::Sm)
                                        .on_click(move |_, _, cx| {
                                            st_send.update(cx, |st, cx| {
                                                st.toast =
                                                    Some("Sent – it'll take it from here".into());
                                                cx.notify();
                                            });
                                        }),
                                ),
                        ),
                );
            }

            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_hidden()
                .child(col)
        } else {
            div().flex_1().h_full()
        };

        // Right Task panel content.
        let task_panel = if is_empty {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p(px(16.))
                .child(
                    EmptyState::new("No task open")
                        .icon(ButtonIcon::path("icons/square-check.svg"))
                        .text("The task behind the item you pick shows up here."),
                )
        } else {
            let steps = [
                ("Draft the event schema", "done"),
                ("Load test at 20k a minute", "done"),
                ("Pick a queue", "you"),
                ("Deploy to staging", "later"),
            ];
            let wait_bg = if look.is_dark {
                rgba(251, 106, 0, 0.16)
            } else {
                rgba(255, 156, 0, 0.16)
            };
            let wait_fg = look.warning;

            div()
                .p(px(14.))
                .flex()
                .flex_col()
                .gap(px(18.))
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .text_color(look.text)
                        .child("Take in Northwind's order events and keep a day of them to replay after a bad deploy."),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .children([
                            ("Status", "Waiting on you  2/4"),
                            ("Project", "Northwind"),
                            ("Started", "Mon, Nov 3"),
                        ].into_iter().map(|(k, v)| {
                            div()
                                .h(px(26.))
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(div().w(px(64.)).text_size(px(12.)).text_color(look.muted).child(k))
                                .child(div().text_size(px(13.)).text_color(look.ink).child(v))
                        })),
                )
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
                                .child("Steps"),
                        )
                        .child(
                            div()
                                .p(px(8.))
                                .rounded(px(10.))
                                .bg(look.subtle)
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .children(steps.into_iter().map(|(lbl, st)| {
                                    div()
                                        .h(px(26.))
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .size(px(15.))
                                                .rounded(px(99.))
                                                .when(st == "done", |el| el.bg(hex(0x0190fe)))
                                                .when(st == "you", |el| {
                                                    el.bg(wait_bg).border_1().border_color(wait_fg)
                                                })
                                                .when(st == "later", |el| {
                                                    el.border_1().border_color(look.line_strong)
                                                })
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .when(st == "done", |el| {
                                                    el.child(
                                                        svg()
                                                            .path("icons/check.svg")
                                                            .size(px(10.))
                                                            .text_color(hex(0xffffff)),
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .text_size(px(12.5))
                                                .text_color(if st == "you" { look.ink } else { look.muted })
                                                .truncate()
                                                .child(lbl),
                                        )
                                        .when(st == "you", |el| {
                                            el.child(
                                                div()
                                                    .px(px(6.))
                                                    .py(px(1.))
                                                    .rounded(px(4.))
                                                    .bg(wait_bg)
                                                    .text_size(px(10.5))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(wait_fg)
                                                    .child("Needs you"),
                                            )
                                        })
                                })),
                        ),
                )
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
                                .child("Artifacts 4"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(6.))
                                .children(
                                    ["ingest-design.md", "load-test-results.csv", "event-schema.json", "staging"]
                                        .into_iter()
                                        .map(|f| {
                                            div()
                                                .h(px(26.))
                                                .px(px(8.))
                                                .rounded(px(7.))
                                                .bg(look.card)
                                                .shadow(look.card_shadow.clone())
                                                .flex()
                                                .items_center()
                                                .gap(px(5.))
                                                .text_size(px(12.))
                                                .text_color(look.ink)
                                                .child(
                                                    svg()
                                                        .path("icons/file-text.svg")
                                                        .size(px(12.))
                                                        .text_color(look.muted),
                                                )
                                                .child(f)
                                        }),
                                ),
                        ),
                )
        };

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .user(ShellUser::new("Alex Morgan"))
            .active("Inbox")
            .nav(nav)
            .groups(groups)
            .side_cards(false)
            .no_header()
            .panel_width(300.)
            .default_panel_open(true)
            .panel(active_item.map(|it| it.task).unwrap_or("Task"), task_panel)
            .child(div().size_full().flex().child(left_pane).child(detail_pane));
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
            InboxScreen::new("inbox-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_inbox_light_dark_and_empty(cx: &mut TestAppContext) {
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
