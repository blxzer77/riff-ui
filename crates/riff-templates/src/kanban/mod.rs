//! riff-uiux `Kanban Board` (`kanban`): issue tracking board grouped by
//! priority columns (`Low`, `Medium`, `High`, `Completed`) with board/list
//! switcher, scope filters, status indicators, and comment/attachment counts.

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
enum PriorityTone {
    Low,
    Medium,
    High,
    Done,
}

#[derive(Clone, Copy)]
enum IssueStatus {
    Review,
    Progress,
    Attention,
    Fixed,
}

impl IssueStatus {
    fn label(self) -> &'static str {
        match self {
            Self::Review => "Ready for review",
            Self::Progress => "In progress",
            Self::Attention => "Needs attention",
            Self::Fixed => "Fixed",
        }
    }

    fn color(self) -> Hsla {
        match self {
            Self::Review => hex(0x4fb0fe),
            Self::Progress => hex(0xa651f0),
            Self::Attention => hex(0xe8b000),
            Self::Fixed => hex(0x1e8a4f),
        }
    }
}

struct ColumnSeed {
    id: &'static str,
    label: &'static str,
    tone: PriorityTone,
}

const COLUMNS: &[ColumnSeed] = &[
    ColumnSeed {
        id: "low",
        label: "LOW PRIORITY",
        tone: PriorityTone::Low,
    },
    ColumnSeed {
        id: "medium",
        label: "MEDIUM PRIORITY",
        tone: PriorityTone::Medium,
    },
    ColumnSeed {
        id: "high",
        label: "HIGH PRIORITY",
        tone: PriorityTone::High,
    },
    ColumnSeed {
        id: "done",
        label: "COMPLETED",
        tone: PriorityTone::Done,
    },
];

struct CardSeed {
    num: &'static str,
    column: &'static str,
    title: &'static str,
    description: &'static str,
    status: IssueStatus,
    comments: u32,
    attachments: Option<u32>,
}

const CARDS: &[CardSeed] = &[
    CardSeed {
        num: "#101",
        column: "low",
        title: "Reset password flow issue",
        description: "Users who signed up with Google but later added a password can't reset it.",
        status: IssueStatus::Review,
        comments: 32,
        attachments: Some(1),
    },
    CardSeed {
        num: "#102",
        column: "low",
        title: "Avatar upload ignores crop",
        description: "The cropped area is shown in the editor, but the full image is saved.",
        status: IssueStatus::Progress,
        comments: 8,
        attachments: Some(2),
    },
    CardSeed {
        num: "#103",
        column: "low",
        title: "Export settings to CSV",
        description: "Admins want to download the workspace settings as a CSV for their audits.",
        status: IssueStatus::Progress,
        comments: 6,
        attachments: Some(1),
    },
    CardSeed {
        num: "#104",
        column: "medium",
        title: "Session tokens expire too early",
        description: "Sessions end after 20 minutes instead of the expected 24 hours.",
        status: IssueStatus::Attention,
        comments: 32,
        attachments: Some(1),
    },
    CardSeed {
        num: "#105",
        column: "medium",
        title: "Broken password reset link",
        description: "Reset emails go out, but the magic link opens a 404 page.",
        status: IssueStatus::Review,
        comments: 32,
        attachments: Some(1),
    },
    CardSeed {
        num: "#106",
        column: "medium",
        title: "Slow dashboard load",
        description: "The analytics dashboard takes 6–8 seconds to render.",
        status: IssueStatus::Review,
        comments: 14,
        attachments: Some(1),
    },
    CardSeed {
        num: "#107",
        column: "high",
        title: "Checkout fails on Safari",
        description: "Customers on Safari 17 can't complete a purchase in the checkout flow.",
        status: IssueStatus::Attention,
        comments: 32,
        attachments: Some(1),
    },
    CardSeed {
        num: "#108",
        column: "high",
        title: "Video calls drop after 10 minutes",
        description: "Calls with more than four people end without a warning after ten minutes.",
        status: IssueStatus::Attention,
        comments: 18,
        attachments: Some(2),
    },
    CardSeed {
        num: "#109",
        column: "high",
        title: "Webhook retries pile up",
        description: "Failed deliveries retry every second instead of backing off.",
        status: IssueStatus::Review,
        comments: 9,
        attachments: Some(1),
    },
    CardSeed {
        num: "#110",
        column: "done",
        title: "WebSocket disconnects",
        description: "Live updates stopped after the connection idled for a minute.",
        status: IssueStatus::Fixed,
        comments: 32,
        attachments: None,
    },
    CardSeed {
        num: "#111",
        column: "done",
        title: "Mobile app crash on login",
        description: "Order creation failed now and then, leaving people with lost carts.",
        status: IssueStatus::Fixed,
        comments: 32,
        attachments: None,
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

fn render_priority_mark(tone: PriorityTone, look: &ShellLook) -> impl IntoElement {
    if tone == PriorityTone::Done {
        return div()
            .size(px(15.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .child(
                svg()
                    .path("icons/check.svg")
                    .size(px(13.))
                    .text_color(look.success),
            )
            .into_any_element();
    }
    let (lit, color) = match tone {
        PriorityTone::Low => (1, hex(0x4fb0fe)),
        PriorityTone::Medium => (2, hex(0xe8b000)),
        PriorityTone::High => (3, hex(0xf04438)),
        PriorityTone::Done => (3, look.success),
    };
    div()
        .size(px(15.))
        .flex_none()
        .flex()
        .items_end()
        .justify_center()
        .gap(px(1.5))
        .pb(px(2.))
        .children([4.0f32, 7.0, 10.0].into_iter().enumerate().map(|(i, h)| {
            div().w(px(3.)).h(px(h)).rounded(px(1.)).bg(if i < lit {
                color
            } else {
                look.line_strong
            })
        }))
        .into_any_element()
}

struct KanbanState {
    view: &'static str,
    scope: &'static str,
    starred: bool,
    toast: Option<SharedString>,
}

impl Default for KanbanState {
    fn default() -> Self {
        Self {
            view: "board",
            scope: "all",
            starred: false,
            toast: None,
        }
    }
}

/// Kanban issue board screen (`kanban`).
#[derive(IntoElement)]
pub struct KanbanScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl KanbanScreen {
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

impl RenderOnce for KanbanScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| KanbanState::default());
        let snap = state.read(cx);
        let view = snap.view;
        let scope = snap.scope;
        let starred = snap.starred;
        let toast = snap.toast.clone();

        let is_empty = self.empty && !self.loading;

        let nav = vec![
            ShellNavItem::new("Inbox", "icons/inbox.svg").count(3),
            ShellNavItem::new("Activity", "icons/activity.svg").count(2),
            ShellNavItem::new("My issues", "icons/users.svg"),
            ShellNavItem::new("Board", "icons/kanban.svg"),
            ShellNavItem::new("Projects", "icons/layers.svg"),
        ];
        let groups = vec![ShellGroup::new(
            "Problems",
            vec![
                ShellNavItem::new("Password reset emails failing", "icons/circle-dot.svg"),
                ShellNavItem::new("Payments failing for some users", "icons/circle-dot.svg"),
                ShellNavItem::new("Dashboard loads slowly", "icons/circle-dot.svg"),
            ],
        )];

        // Top bar.
        let st_star = state.clone();
        let st_board = state.clone();
        let st_list = state.clone();
        let top_bar = div()
            .h(px(48.))
            .flex_none()
            .pl(px(20.))
            .pr(px(12.))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(13.))
                    .child(div().text_color(look.muted).child("Inbox"))
                    .child(div().text_color(look.faint).child("/"))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child("Overview"),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("{id_str}-star")))
                            .size(px(26.))
                            .rounded(px(7.))
                            .cursor(CursorStyle::PointingHand)
                            .hover(|s| s.bg(look.hover))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(move |_, _, cx| {
                                st_star.update(cx, |st, cx| {
                                    st.starred = !st.starred;
                                    cx.notify();
                                });
                            })
                            .child(
                                svg()
                                    .path("icons/star.svg")
                                    .size(px(14.))
                                    .text_color(if starred { hex(0xe8b000) } else { look.muted }),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .h(px(30.))
                            .px(px(10.))
                            .rounded(px(8.))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(13.))
                            .text_color(look.muted)
                            .child(
                                svg()
                                    .path("icons/sliders-horizontal.svg")
                                    .size(px(14.))
                                    .text_color(look.muted),
                            )
                            .child("Filter"),
                    )
                    .child(
                        div()
                            .h(px(30.))
                            .px(px(10.))
                            .rounded(px(8.))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(13.))
                            .text_color(look.muted)
                            .child(
                                svg()
                                    .path("icons/arrow-up-down.svg")
                                    .size(px(14.))
                                    .text_color(look.muted),
                            )
                            .child("Sort by")
                            .child(
                                svg()
                                    .path("icons/chevron-down.svg")
                                    .size(px(13.))
                                    .text_color(look.faint),
                            ),
                    )
                    .child(
                        div()
                            .ml(px(4.))
                            .p(px(3.))
                            .rounded(px(10.))
                            .bg(look.chip)
                            .flex()
                            .gap(px(2.))
                            .child(
                                div()
                                    .id(SharedString::from(format!("{id_str}-seg-board")))
                                    .h(px(26.))
                                    .px(px(12.))
                                    .rounded(px(7.))
                                    .cursor(CursorStyle::PointingHand)
                                    .when(view == "board", |el| {
                                        el.bg(look.card)
                                            .shadow(look.card_shadow.clone())
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.ink)
                                    })
                                    .when(view != "board", |el| el.text_color(look.muted))
                                    .flex()
                                    .items_center()
                                    .text_size(px(13.))
                                    .on_click(move |_, _, cx| {
                                        st_board.update(cx, |st, cx| {
                                            st.view = "board";
                                            cx.notify();
                                        });
                                    })
                                    .child("Board"),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("{id_str}-seg-list")))
                                    .h(px(26.))
                                    .px(px(12.))
                                    .rounded(px(7.))
                                    .cursor(CursorStyle::PointingHand)
                                    .when(view == "list", |el| {
                                        el.bg(look.card)
                                            .shadow(look.card_shadow.clone())
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.ink)
                                    })
                                    .when(view != "list", |el| el.text_color(look.muted))
                                    .flex()
                                    .items_center()
                                    .text_size(px(13.))
                                    .on_click(move |_, _, cx| {
                                        st_list.update(cx, |st, cx| {
                                            st.view = "list";
                                            cx.notify();
                                        });
                                    })
                                    .child("List"),
                            ),
                    ),
            );

        // Scope toolbar.
        let st_new = state.clone();
        let scopes = [
            ("all", "All tasks", if is_empty { 0 } else { 11 }),
            ("open", "Open", if is_empty { 0 } else { 9 }),
            ("done", "Completed", if is_empty { 0 } else { 2 }),
        ];
        let sub_bar = div()
            .flex_none()
            .pl(px(14.))
            .pr(px(12.))
            .pb(px(10.))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .gap(px(4.))
                    .children(
                        scopes
                            .into_iter()
                            .enumerate()
                            .map(|(i, (key, lbl, count))| {
                                let active = scope == key;
                                let st_s = state.clone();
                                div()
                                    .id((SharedString::from(format!("{id_str}-scope")), i))
                                    .h(px(28.))
                                    .px(px(10.))
                                    .rounded(px(8.))
                                    .cursor(CursorStyle::PointingHand)
                                    .when(active, |el| {
                                        el.bg(look.chip)
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.ink)
                                    })
                                    .when(!active, |el| {
                                        el.border_1()
                                            .border_color(look.line_strong)
                                            .text_color(look.muted)
                                    })
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .text_size(px(13.))
                                    .on_click(move |_, _, cx| {
                                        st_s.update(cx, |st, cx| {
                                            st.scope = key;
                                            cx.notify();
                                        });
                                    })
                                    .child(lbl)
                                    .when(!self.loading, |el| {
                                        el.child(
                                            div()
                                                .text_size(px(12.))
                                                .font_weight(FontWeight::NORMAL)
                                                .text_color(look.faint)
                                                .child(count.to_string()),
                                        )
                                    })
                            }),
                    ),
            )
            .child(
                Button::new(SharedString::from(format!("{id_str}-new-task")))
                    .label("New task")
                    .size(ButtonSize::Sm)
                    .icon(ButtonIcon::path("icons/plus.svg"))
                    .on_click(move |_, _, cx| {
                        st_new.update(cx, |st, cx| {
                            st.toast = Some("New task composer ready".into());
                            cx.notify();
                        });
                    }),
            );

        let visible_cols: Vec<&ColumnSeed> = COLUMNS
            .iter()
            .filter(|c| match scope {
                "open" => c.tone != PriorityTone::Done,
                "done" => c.tone == PriorityTone::Done,
                _ => true,
            })
            .collect();

        let body = if is_empty {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p(px(24.))
                .child(
                    EmptyState::new("No tasks yet")
                        .icon(ButtonIcon::path("icons/kanban.svg"))
                        .text("Issues and tasks show up here in their columns – add the first one to get started.")
                        .action(
                            Button::new(SharedString::from(format!("{id_str}-empty-new"))).label("New task")
                                .variant(ButtonVariant::Secondary)
                                .size(ButtonSize::Sm)
                                .icon(ButtonIcon::path("icons/plus.svg")),
                        ),
                )
        } else if view == "list" {
            let mut list = div()
                .flex_1()
                .px(px(12.))
                .pb(px(16.))
                .flex()
                .flex_col()
                .gap(px(14.));
            for col in visible_cols {
                let col_cards: Vec<&CardSeed> =
                    CARDS.iter().filter(|c| c.column == col.id).collect();
                let mut grp = div().flex().flex_col().gap(px(2.)).child(
                    div()
                        .h(px(34.))
                        .px(px(12.))
                        .rounded(px(10.))
                        .bg(look.frame)
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(render_priority_mark(col.tone, &look))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(col.label),
                        )
                        .child(
                            div()
                                .px(px(5.))
                                .rounded(px(6.))
                                .bg(look.chip)
                                .text_size(px(11.5))
                                .text_color(look.muted)
                                .child(col_cards.len().to_string()),
                        ),
                );
                for card in col_cards {
                    grp = grp.child(
                        div()
                            .h(px(40.))
                            .px(px(12.))
                            .rounded(px(10.))
                            .hover(|s| s.bg(look.hover))
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .text_size(px(13.))
                            .child(
                                div()
                                    .w(px(38.))
                                    .text_size(px(12.))
                                    .text_color(look.faint)
                                    .child(card.num),
                            )
                            .child(
                                div()
                                    .w(px(220.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .truncate()
                                    .child(card.title),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_color(look.muted)
                                    .truncate()
                                    .child(card.description),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .text_size(px(12.))
                                    .text_color(look.text)
                                    .child(
                                        div().size(px(8.)).rounded(px(99.)).bg(card.status.color()),
                                    )
                                    .child(card.status.label()),
                            ),
                    );
                }
                list = list.child(grp);
            }
            list
        } else {
            let mut board = div()
                .flex_1()
                .min_h_0()
                .px(px(12.))
                .pb(px(12.))
                .flex()
                .gap(px(10.));

            for col in visible_cols {
                let col_cards: Vec<&CardSeed> =
                    CARDS.iter().filter(|c| c.column == col.id).collect();
                let mut col_el = div()
                    .flex_1()
                    .min_w(px(180.))
                    .p(px(4.))
                    .rounded(px(14.))
                    .bg(look.frame)
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(px(36.))
                            .px(px(6.))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(render_priority_mark(col.tone, &look))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.muted)
                                    .truncate()
                                    .child(col.label),
                            )
                            .child(
                                div()
                                    .min_w(px(20.))
                                    .px(px(5.))
                                    .rounded(px(6.))
                                    .bg(look.chip)
                                    .flex()
                                    .justify_center()
                                    .text_size(px(11.5))
                                    .line_height(px(18.))
                                    .text_color(look.muted)
                                    .child(col_cards.len().to_string()),
                            ),
                    );

                let mut cards_col = div().flex_1().flex().flex_col().gap(px(6.)).pt(px(2.));
                if self.loading {
                    for _ in 0..3 {
                        cards_col = cards_col.child(
                            div()
                                .p(px(12.))
                                .rounded(px(10.))
                                .bg(look.card)
                                .shadow(look.card_shadow.clone())
                                .flex()
                                .flex_col()
                                .gap(px(8.))
                                .child(Skeleton::new().width(px(120.)).height(px(10.)))
                                .child(Skeleton::new().height(px(8.)))
                                .child(Skeleton::new().width(px(80.)).height(px(8.))),
                        );
                    }
                } else {
                    for card in col_cards {
                        cards_col = cards_col.child(
                            div()
                                .px(px(12.))
                                .pt(px(11.))
                                .pb(px(10.))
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
                                        .gap(px(7.))
                                        .child(render_priority_mark(col.tone, &look))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_size(px(13.))
                                                .line_height(px(19.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .truncate()
                                                .child(card.title),
                                        ),
                                )
                                .child(
                                    div()
                                        .pl(px(22.))
                                        .text_size(px(12.))
                                        .line_height(px(17.))
                                        .text_color(look.muted)
                                        .child(card.description),
                                )
                                .child(
                                    div()
                                        .mt(px(2.))
                                        .pl(px(22.))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(6.))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(6.))
                                                .min_w_0()
                                                .child(
                                                    div()
                                                        .size(px(8.))
                                                        .flex_none()
                                                        .rounded(px(99.))
                                                        .bg(card.status.color()),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(11.5))
                                                        .text_color(look.text)
                                                        .truncate()
                                                        .child(card.status.label()),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex_none()
                                                .flex()
                                                .items_center()
                                                .gap(px(8.))
                                                .text_size(px(11.5))
                                                .text_color(look.faint)
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(3.))
                                                        .child(
                                                            svg()
                                                                .path("icons/message-square.svg")
                                                                .size(px(11.))
                                                                .text_color(look.faint),
                                                        )
                                                        .child(card.comments.to_string()),
                                                )
                                                .when_some(card.attachments, |el, att| {
                                                    el.child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(3.))
                                                            .child(
                                                                svg()
                                                                    .path("icons/paperclip.svg")
                                                                    .size(px(11.))
                                                                    .text_color(look.faint),
                                                            )
                                                            .child(att.to_string()),
                                                    )
                                                }),
                                        ),
                                ),
                        );
                    }
                }
                col_el = col_el.child(cards_col);
                board = board.child(col_el);
            }
            board
        };

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .user(ShellUser::new("Alex Morgan"))
            .active("Board")
            .nav(nav)
            .groups(groups)
            .no_header()
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(top_bar)
                    .child(sub_bar)
                    .child(body),
            );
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
            KanbanScreen::new("kanban-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_kanban_light_dark_and_empty(cx: &mut TestAppContext) {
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
