//! `agent-activity` — Agent / Activity step log screen.
//!
//! Matches upstream `AgentActivity`: filter pills (`All`, `On its own`,
//! `You approved`, `Undone`), day-grouped activity rows with app tiles and
//! undo / final badges, and a right-side Step inspector detailing what
//! happened, why the agent could act, and live Undo.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, CursorStyle, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, svg,
};
use riff_ui::button::{Button, ButtonIcon, ButtonSize};
use riff_ui::empty_state::EmptyState;
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::agent_shared::{app_tile, fieldwork_compact_nav, hex, kv_row, rgba};
use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellLayout};

#[derive(Clone, Copy, PartialEq, Eq)]
enum AuthBy {
    Auto,
    Approved,
}

struct ActivitySeed {
    id: &'static str,
    day: &'static str,
    app: &'static str,
    app_name: &'static str,
    account: &'static str,
    text: &'static str,
    task: &'static str,
    by: AuthBy,
    when_label: &'static str,
    cost: &'static str,
    rule: &'static str,
    approved_note: Option<&'static str>,
    details: &'static [(&'static str, &'static str)],
    preview: Option<&'static str>,
    undo_how: Option<&'static str>,
    undo_window: Option<&'static str>,
    final_reason: Option<&'static str>,
    default_undone: bool,
}

const ITEMS: &[ActivitySeed] = &[
    ActivitySeed {
        id: "a1",
        day: "Today",
        app: "gmail",
        app_name: "Gmail",
        account: "alex@fieldwork.co",
        text: "Sent the weekly update to Priya Shah",
        task: "Weekly update",
        by: AuthBy::Approved,
        when_label: "Today 11:20 · 12 minutes ago",
        cost: "€0.04",
        rule: "Send email to clients",
        approved_note: Some("You approved it 14 minutes ago"),
        details: &[
            ("To", "priya.shah@northwind.com"),
            ("Subject", "Northwind – week 46"),
        ],
        preview: Some(
            "Hi Priya – three things shipped this week, and one needs your answer: the v1 end date. Details below.",
        ),
        undo_how: Some("Recalls the email – it's still unread"),
        undo_window: Some("Possible for 18 more minutes"),
        final_reason: None,
        default_undone: false,
    },
    ActivitySeed {
        id: "a2",
        day: "Today",
        app: "stripe",
        app_name: "Stripe",
        account: "Fieldwork GmbH",
        text: "Refunded 38 € to Hannah Kim",
        task: "Billing webhooks",
        by: AuthBy::Auto,
        when_label: "Today 10:54 · 38 minutes ago",
        cost: "€0.02",
        rule: "Issue refunds · up to 50 €",
        approved_note: None,
        details: &[
            ("Customer", "Hannah Kim"),
            ("Amount", "38,00 €"),
            ("Reason", "Charged twice on Nov 18"),
        ],
        preview: None,
        undo_how: None,
        undo_window: None,
        final_reason: Some("Refunds can't be taken back – the money is on its way"),
        default_undone: false,
    },
    ActivitySeed {
        id: "a3",
        day: "Today",
        app: "slack",
        app_name: "Slack",
        account: "#platform",
        text: "Posted the staging link in #platform",
        task: "Billing webhooks",
        by: AuthBy::Auto,
        when_label: "Today 10:28 · 1 hour ago",
        cost: "€0.01",
        rule: "Post in project channels",
        approved_note: None,
        details: &[("Channel", "#platform")],
        preview: Some(
            "Staging is up with the retry fix – 48 of 48 tests pass. https://staging.fieldwork.co/billing",
        ),
        undo_how: Some("Deletes the message from #platform"),
        undo_window: Some("Possible for 23 more hours"),
        final_reason: None,
        default_undone: false,
    },
    ActivitySeed {
        id: "a4",
        day: "Today",
        app: "github",
        app_name: "GitHub",
        account: "fieldwork-labs/platform",
        text: "Opened pull request #482 – Retry failed billing webhooks",
        task: "Billing webhooks",
        by: AuthBy::Auto,
        when_label: "Today 09:57 · 1 hour ago",
        cost: "€0.18",
        rule: "Open pull requests",
        approved_note: None,
        details: &[
            ("Repository", "fieldwork-labs/platform"),
            ("Changes", "6 files · +214 −38"),
        ],
        preview: None,
        undo_how: Some("Closes pull request #482"),
        undo_window: Some("Possible for 7 days"),
        final_reason: None,
        default_undone: false,
    },
    ActivitySeed {
        id: "a5",
        day: "Today",
        app: "calendar",
        app_name: "Google Calendar",
        account: "alex@fieldwork.co",
        text: "Booked a review call with Tom Becker for Thursday 10:30",
        task: "Onboarding emails",
        by: AuthBy::Approved,
        when_label: "Today 09:15 · 2 hours ago",
        cost: "€0.02",
        rule: "Book calendar invites",
        approved_note: Some("You approved it 2 hours ago"),
        details: &[("Attendee", "Tom Becker"), ("Time", "Thu 10:30 – 11:00")],
        preview: None,
        undo_how: Some("Cancels the calendar invite"),
        undo_window: Some("Possible until Thursday 10:30"),
        final_reason: None,
        default_undone: false,
    },
    ActivitySeed {
        id: "a6",
        day: "Today",
        app: "drive",
        app_name: "Google Drive",
        account: "Clients / Northwind",
        text: "Created \"Northwind – ingest design\" in Clients",
        task: "Ingest pipeline",
        by: AuthBy::Auto,
        when_label: "Today 08:40 · 3 hours ago",
        cost: "€0.06",
        rule: "Create docs in project folders",
        approved_note: None,
        details: &[("Folder", "Clients / Northwind")],
        preview: None,
        undo_how: Some("Moves the document to Trash"),
        undo_window: Some("Possible for 30 days"),
        final_reason: None,
        default_undone: false,
    },
    ActivitySeed {
        id: "a7",
        day: "Yesterday",
        app: "github",
        app_name: "GitHub",
        account: "fieldwork-labs/platform",
        text: "Merged #479 – Move our apps to API v2",
        task: "API migration",
        by: AuthBy::Approved,
        when_label: "Yesterday 17:12",
        cost: "€0.12",
        rule: "Merge pull requests",
        approved_note: Some("You approved it yesterday"),
        details: &[("Repository", "fieldwork-labs/platform")],
        preview: None,
        undo_how: None,
        undo_window: None,
        final_reason: Some("Merged commits can't be undone from here"),
        default_undone: false,
    },
    ActivitySeed {
        id: "a8",
        day: "Yesterday",
        app: "gmail",
        app_name: "Gmail",
        account: "alex@fieldwork.co",
        text: "Sent an invoice reminder to Lumen Studio",
        task: "Billing webhooks",
        by: AuthBy::Approved,
        when_label: "Yesterday 15:04",
        cost: "€0.03",
        rule: "Send email to clients",
        approved_note: Some("You approved it yesterday"),
        details: &[("To", "accounts@lumenstudio.co")],
        preview: None,
        undo_how: Some("Recalled before it was opened"),
        undo_window: None,
        final_reason: None,
        default_undone: true,
    },
    ActivitySeed {
        id: "a9",
        day: "Yesterday",
        app: "slack",
        app_name: "Slack",
        account: "Direct message",
        text: "Asked Tom Becker for the staging keys",
        task: "Billing webhooks",
        by: AuthBy::Approved,
        when_label: "Yesterday 11:20",
        cost: "€0.01",
        rule: "Message teammates directly",
        approved_note: Some("You approved it yesterday"),
        details: &[("Recipient", "Tom Becker")],
        preview: None,
        undo_how: None,
        undo_window: None,
        final_reason: Some("Tom already replied to this message"),
        default_undone: false,
    },
];

struct ActivityState {
    filter: &'static str,
    selected_id: &'static str,
    undone_ids: Vec<&'static str>,
}

impl Default for ActivityState {
    fn default() -> Self {
        Self {
            filter: "all",
            selected_id: "a1",
            undone_ids: vec!["a8"],
        }
    }
}

/// Full-page Agent / Activity screen.
#[derive(IntoElement)]
pub struct AgentActivityScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl AgentActivityScreen {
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

impl RenderOnce for AgentActivityScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| ActivityState::default());
        let snap = state.read(cx);
        let filter = snap.filter;
        let selected_id = snap.selected_id;
        let undone_ids = snap.undone_ids.clone();

        let is_empty = self.empty && !self.loading;
        let (nav, groups) = fieldwork_compact_nav(if is_empty { None } else { Some(5) });

        let visible: Vec<&ActivitySeed> = if is_empty {
            Vec::new()
        } else {
            ITEMS
                .iter()
                .filter(|it| {
                    let is_undone = undone_ids.contains(&it.id) || it.default_undone;
                    match filter {
                        "auto" => it.by == AuthBy::Auto,
                        "approved" => it.by == AuthBy::Approved,
                        "undone" => is_undone,
                        _ => true,
                    }
                })
                .collect()
        };

        let selected = if is_empty {
            None
        } else {
            ITEMS
                .iter()
                .find(|it| it.id == selected_id)
                .or_else(|| visible.first().copied())
        };

        // Top filter bar.
        let tabs = [
            ("all", "All"),
            ("auto", "On its own"),
            ("approved", "You approved"),
            ("undone", "Undone"),
        ];
        let mut filter_bar = div()
            .h(px(48.))
            .flex_none()
            .px(px(16.))
            .border_b_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .justify_between();
        let mut pills = div().flex().items_center().gap(px(4.));
        for (tid, lbl) in tabs {
            let active = filter == tid;
            let st = state.clone();
            pills = pills.child(
                div()
                    .id(SharedString::from(format!("{id_str}-f-{tid}")))
                    .h(px(28.))
                    .px(px(10.))
                    .rounded(px(7.))
                    .cursor(CursorStyle::PointingHand)
                    .when(active, |el| el.bg(look.chip))
                    .when(!active, |el| el.hover(|s| s.bg(look.hover)))
                    .on_click(move |_, _, cx| {
                        st.update(cx, |s, cx| {
                            s.filter = tid;
                            cx.notify();
                        });
                    })
                    .flex()
                    .items_center()
                    .text_size(px(12.5))
                    .font_weight(if active {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if active { look.ink } else { look.muted })
                    .child(lbl),
            );
        }
        filter_bar = filter_bar.child(pills).child(
            div()
                .size(px(28.))
                .rounded(px(7.))
                .bg(look.subtle)
                .flex()
                .items_center()
                .justify_center()
                .child(
                    svg()
                        .path("icons/search.svg")
                        .size(px(13.))
                        .text_color(look.muted),
                ),
        );

        let body = if self.loading {
            let mut col = div().p(px(16.)).flex().flex_col().gap(px(12.));
            col = col.child(Skeleton::new().width(px(72.)).height(px(12.)));
            for _ in 0..6 {
                col = col.child(
                    div()
                        .h(px(52.))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(
                            Skeleton::new()
                                .width(px(30.))
                                .height(px(30.))
                                .radius(px(7.)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .child(Skeleton::new().width(px(240.)).height(px(12.)))
                                .child(Skeleton::new().width(px(140.)).height(px(10.))),
                        ),
                );
            }
            col
        } else if is_empty {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p(px(32.))
                .child(
                    EmptyState::new("Nothing yet")
                        .icon(ButtonIcon::path("icons/file-text.svg"))
                        .text("Every step your agent takes in your apps shows up here, with who let it and whether it can be undone.")
                        .action(
                            Button::new(SharedString::from(format!("{id_str}-perms")))
                                .label("Set permissions")
                                .size(ButtonSize::Sm),
                        ),
                )
        } else {
            let mut list = div().p(px(10.)).flex().flex_col().gap(px(14.));
            for day in ["Today", "Yesterday"] {
                let group_items: Vec<&&ActivitySeed> =
                    visible.iter().filter(|it| it.day == day).collect();
                if group_items.is_empty() {
                    continue;
                }
                let mut sec = div().flex().flex_col().gap(px(2.)).child(
                    div()
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(7.))
                        .bg(look.subtle)
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(day),
                        )
                        .child(
                            div()
                                .px(px(6.))
                                .py(px(1.))
                                .rounded(px(5.))
                                .bg(look.card)
                                .text_size(px(11.))
                                .text_color(look.muted)
                                .child(group_items.len().to_string()),
                        ),
                );

                for (idx, it) in group_items.into_iter().enumerate() {
                    let is_sel = selected.is_some_and(|s| s.id == it.id);
                    let is_undone = undone_ids.contains(&it.id) || it.default_undone;
                    let st_pick = state.clone();
                    let st_undo = state.clone();
                    let iid = it.id;
                    let dot_color = match it.by {
                        AuthBy::Approved => hex(0xd97706),
                        AuthBy::Auto => hex(0x0190fe),
                    };
                    let by_label = match it.by {
                        AuthBy::Approved => "You approved",
                        AuthBy::Auto => "On its own",
                    };

                    let trailing = if is_undone {
                        div()
                            .h(px(22.))
                            .px(px(8.))
                            .rounded(px(6.))
                            .bg(look.subtle)
                            .flex()
                            .items_center()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.muted)
                            .child("Undone")
                            .into_any_element()
                    } else if it.undo_how.is_some() {
                        div()
                            .id((SharedString::from(format!("{id_str}-undo-{day}")), idx))
                            .size(px(28.))
                            .rounded(px(7.))
                            .border_1()
                            .border_color(look.line)
                            .bg(look.card)
                            .cursor(CursorStyle::PointingHand)
                            .hover(|s| s.bg(look.hover))
                            .on_click(move |_, _, cx| {
                                st_undo.update(cx, |s, cx| {
                                    if !s.undone_ids.contains(&iid) {
                                        s.undone_ids.push(iid);
                                    }
                                    cx.notify();
                                });
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                svg()
                                    .path("icons/undo-2.svg")
                                    .size(px(13.))
                                    .text_color(look.muted),
                            )
                            .into_any_element()
                    } else {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .text_size(px(11.5))
                            .text_color(look.faint)
                            .child(
                                svg()
                                    .path("icons/info.svg")
                                    .size(px(12.))
                                    .text_color(look.faint),
                            )
                            .child("Final")
                            .into_any_element()
                    };

                    sec = sec.child(
                        div()
                            .id((SharedString::from(format!("{id_str}-row-{day}")), idx))
                            .px(px(10.))
                            .py(px(10.))
                            .rounded(px(9.))
                            .cursor(CursorStyle::PointingHand)
                            .when(is_sel, |el| el.bg(look.chip))
                            .when(!is_sel, |el| el.hover(|s| s.bg(look.hover)))
                            .on_click(move |_, _, cx| {
                                st_pick.update(cx, |s, cx| {
                                    s.selected_id = iid;
                                    cx.notify();
                                });
                            })
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(app_tile(it.app, 30., &look))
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
                                            .text_color(if is_undone {
                                                look.faint
                                            } else {
                                                look.ink
                                            })
                                            .when(is_undone, |el| el.line_through())
                                            .child(it.text),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .text_size(px(11.5))
                                            .text_color(look.muted)
                                            .child(div().size(px(6.)).rounded_full().bg(dot_color))
                                            .child(by_label)
                                            .child(div().text_color(look.faint).child("·"))
                                            .child(it.task),
                                    ),
                            )
                            .child(div().flex_none().child(trailing)),
                    );
                }
                list = list.child(sec);
            }
            list
        };

        let main_content = div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(filter_bar)
            .child(div().flex_1().overflow_hidden().child(body));

        let panel_title: SharedString = selected.map(|it| it.text).unwrap_or("Activity").into();
        let panel_body = if self.loading {
            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(Skeleton::new().width(px(220.)).height(px(16.)))
                .child(Skeleton::new().height(px(80.)).radius(px(8.)))
                .child(Skeleton::new().height(px(68.)).radius(px(8.)))
        } else if let Some(it) = selected {
            let is_undone = undone_ids.contains(&it.id) || it.default_undone;
            let st_undo = state.clone();
            let iid = it.id;
            let dot_color = match it.by {
                AuthBy::Approved => hex(0xd97706),
                AuthBy::Auto => hex(0x0190fe),
            };
            let mut details_card = div()
                .p(px(12.))
                .rounded(px(10.))
                .bg(look.card)
                .border_1()
                .border_color(look.line)
                .flex()
                .flex_col()
                .gap(px(8.));
            for (k, v) in it.details {
                details_card = details_card.child(kv_row(
                    k,
                    div()
                        .text_size(px(12.5))
                        .text_color(look.ink)
                        .child(*v)
                        .into_any_element(),
                    &look,
                ));
            }
            if let Some(prev) = it.preview {
                details_card = details_card.child(
                    div()
                        .mt(px(4.))
                        .pl(px(10.))
                        .border_l_2()
                        .border_color(look.line_strong)
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .child(prev),
                );
            }

            let taking_back = if is_undone {
                div()
                    .p(px(12.))
                    .rounded(px(10.))
                    .bg(look.subtle)
                    .text_size(px(12.))
                    .text_color(look.muted)
                    .child("Undone — this action was reversed.")
                    .into_any_element()
            } else if let Some(how) = it.undo_how {
                div()
                    .p(px(12.))
                    .rounded(px(10.))
                    .bg(look.card)
                    .border_1()
                    .border_color(look.line)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child(how),
                            )
                            .when_some(it.undo_window, |el, win| {
                                el.child(
                                    div().text_size(px(11.5)).text_color(look.muted).child(win),
                                )
                            }),
                    )
                    .child(
                        Button::new(SharedString::from(format!("{id_str}-panel-undo")))
                            .label("Undo")
                            .icon(ButtonIcon::path("icons/undo-2.svg"))
                            .size(ButtonSize::Sm)
                            .on_click(move |_, _, cx| {
                                st_undo.update(cx, |s, cx| {
                                    if !s.undone_ids.contains(&iid) {
                                        s.undone_ids.push(iid);
                                    }
                                    cx.notify();
                                });
                            }),
                    )
                    .into_any_element()
            } else {
                div()
                    .p(px(12.))
                    .rounded(px(10.))
                    .bg(look.subtle)
                    .text_size(px(12.))
                    .text_color(look.muted)
                    .child(it.final_reason.unwrap_or("This action can't be undone."))
                    .into_any_element()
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
                        .gap(px(12.))
                        .child(app_tile(it.app, 36., &look))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(3.))
                                .child(
                                    div()
                                        .text_size(px(14.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(look.ink)
                                        .child(it.text),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(look.muted)
                                        .child(format!("{} · {}", it.app_name, it.account)),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(kv_row(
                            "When",
                            div()
                                .text_size(px(12.5))
                                .text_color(look.ink)
                                .child(it.when_label)
                                .into_any_element(),
                            &look,
                        ))
                        .child(kv_row(
                            "Task",
                            div()
                                .text_size(px(12.5))
                                .text_color(look.ink)
                                .child(format!("{} ›", it.task))
                                .into_any_element(),
                            &look,
                        ))
                        .child(kv_row(
                            "Cost",
                            div()
                                .text_size(px(12.5))
                                .text_color(look.ink)
                                .child(it.cost)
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
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.muted)
                                .child("What happened"),
                        )
                        .child(details_card),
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
                                .child("Why it could"),
                        )
                        .child(
                            div()
                                .p(px(12.))
                                .rounded(px(10.))
                                .bg(look.card)
                                .border_1()
                                .border_color(look.line)
                                .flex()
                                .flex_col()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(div().size(px(6.)).rounded_full().bg(dot_color))
                                        .child(
                                            div()
                                                .text_size(px(12.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .child(if it.by == AuthBy::Approved {
                                                    "You approved"
                                                } else {
                                                    "Allowed on its own"
                                                }),
                                        ),
                                )
                                .when_some(it.approved_note, |el, note| {
                                    el.child(
                                        div().text_size(px(12.)).text_color(look.muted).child(note),
                                    )
                                })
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
                                                .flex()
                                                .items_center()
                                                .gap(px(6.))
                                                .child(
                                                    svg()
                                                        .path("icons/shield.svg")
                                                        .size(px(13.))
                                                        .text_color(look.muted),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(12.))
                                                        .text_color(look.ink)
                                                        .child(it.rule),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .text_color(look.muted)
                                                .child("Permissions ›"),
                                        ),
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
                                .child("Taking it back"),
                        )
                        .child(taking_back),
                )
        } else {
            let _ = rgba(0, 0, 0, 0.0);
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p(px(20.))
                .child(
                    EmptyState::new("No step selected")
                        .icon(ButtonIcon::path("icons/file-text.svg"))
                        .text("Pick any step on the left to see what happened and why it ran."),
                )
        };

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .active("Activity")
            .nav(nav)
            .groups(groups)
            .side_cards(false)
            .no_header()
            .panel_width(355.)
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
            AgentActivityScreen::new("agent_activity-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_agent_activity_states(cx: &mut TestAppContext) {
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
