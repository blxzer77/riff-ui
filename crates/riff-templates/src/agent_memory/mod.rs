//! `agent-memory` — Agent / Memory screen.
//!
//! Matches upstream `AgentMemory`: `Saved` and `To review` tabs, scope groups
//! (`About you`, `Northwind`, `Platform`), memory rows with source provenance
//! icons and last-used timestamps, and a right-side inspector with `Where it
//! came from`, `Where it was used`, and `Keep` / `Forget` controls.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, CursorStyle, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, svg,
};
use riff_ui::button::{Button, ButtonIcon, ButtonSize, ButtonVariant};
use riff_ui::empty_state::EmptyState;
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::agent_shared::{hex, kv_row, rgba};
use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellGroup, ShellLayout, ShellNavItem};

struct MemorySeed {
    id: &'static str,
    group: &'static str,
    text: &'static str,
    source_icon: &'static str,
    source_label: &'static str,
    source_when: &'static str,
    source_question: Option<&'static str>,
    source_quote: &'static str,
    source_origin: &'static str,
    applies_to: &'static str,
    uses: u32,
    used_ago: &'static str,
    used_short: &'static str,
    used_in: &'static [(&'static str, &'static str)],
    review: bool,
}

const MEMORIES: &[MemorySeed] = &[
    MemorySeed {
        id: "lead",
        group: "About you",
        text: "Lead with the decision, then the reasons – three lines or fewer",
        source_icon: "icons/message-square.svg",
        source_label: "From a thread",
        source_when: "9 days ago",
        source_question: None,
        source_quote: "Put the recommendation first, then two bullets on why.",
        source_origin: "You, in Thread · 9 days ago",
        applies_to: "Everywhere",
        uses: 14,
        used_ago: "last 26 minutes ago",
        used_short: "26m",
        used_in: &[("Weekly update", "Opened with the v1 cutoff date · 26m ago")],
        review: false,
    },
    MemorySeed {
        id: "vienna",
        group: "About you",
        text: "Works from Vienna – times in CET, nothing booked before 9:00",
        source_icon: "icons/users.svg",
        source_label: "You told it",
        source_when: "22 days ago",
        source_question: None,
        source_quote: "I'm in Vienna (CET) – please keep mornings before 9:00 clear.",
        source_origin: "You · 22 days ago",
        applies_to: "Everywhere",
        uses: 11,
        used_ago: "last 5 hours ago",
        used_short: "5h",
        used_in: &[(
            "Onboarding emails",
            "Booked Tom Becker at 10:30 CET · 5h ago",
        )],
        review: false,
    },
    MemorySeed {
        id: "friday",
        group: "About you",
        text: "Nothing goes out to clients on a Friday afternoon",
        source_icon: "icons/inbox.svg",
        source_label: "From a decision",
        source_when: "16 days ago",
        source_question: Some("Send the weekly update to Northwind now?"),
        source_quote: "Not on a Friday afternoon – Monday at 9:00.",
        source_origin: "You, in the Inbox · 16 days ago",
        applies_to: "Everywhere",
        uses: 6,
        used_ago: "last 2 days ago",
        used_short: "2d",
        used_in: &[
            ("Weekly update", "Held it until Monday 9:00 · 2 days ago"),
            (
                "Client dashboard",
                "Moved the launch email to Monday · 9 days ago",
            ),
        ],
        review: false,
    },
    MemorySeed {
        id: "euro",
        group: "About you",
        text: "Prices in euros with the sign after the number: 1 240 €",
        source_icon: "icons/file-text.svg",
        source_label: "From a file",
        source_when: "30 days ago",
        source_question: None,
        source_quote: "Amounts: euros, a thin space for thousands, the sign after the number.",
        source_origin: "writing-style.md · 30 days ago",
        applies_to: "Everywhere",
        uses: 9,
        used_ago: "last 1 day ago",
        used_short: "1d",
        used_in: &[(
            "Pricing page",
            "Formatted plans as 19 €, 49 € and 1 240 € · 1d ago",
        )],
        review: false,
    },
    MemorySeed {
        id: "british",
        group: "About you",
        text: "Writes in British English – colour, organise, analyse",
        source_icon: "icons/users.svg",
        source_label: "You told it",
        source_when: "40 days ago",
        source_question: None,
        source_quote: "British spelling please, everywhere.",
        source_origin: "You · 40 days ago",
        applies_to: "Everywhere",
        uses: 21,
        used_ago: "last 1 hour ago",
        used_short: "1h",
        used_in: &[(
            "Onboarding emails",
            "Spelled 'personalise' in email #2 · 1h ago",
        )],
        review: false,
    },
    MemorySeed {
        id: "priya",
        group: "Northwind",
        text: "Priya Shah signs off on anything that reaches Northwind's customers",
        source_icon: "icons/message-square.svg",
        source_label: "From a thread",
        source_when: "12 days ago",
        source_question: None,
        source_quote: "Anything their customers will see goes past Priya first.",
        source_origin: "You, in Thread · 12 days ago",
        applies_to: "Northwind",
        uses: 8,
        used_ago: "last 42 minutes ago",
        used_short: "42m",
        used_in: &[(
            "Onboarding emails",
            "Added Priya as reviewer on all 3 emails · 42m ago",
        )],
        review: false,
    },
    MemorySeed {
        id: "events",
        group: "Northwind",
        text: "Order events are JSON with a version field",
        source_icon: "icons/inbox.svg",
        source_label: "From a decision",
        source_when: "4 days ago",
        source_question: Some("Which format for the events?"),
        source_quote: "JSON with a version field.",
        source_origin: "You, in the Inbox · 4 days ago",
        applies_to: "Northwind",
        uses: 3,
        used_ago: "last 4 hours ago",
        used_short: "4h",
        used_in: &[("Ingest pipeline", "Generated event-schema.json · 4h ago")],
        review: false,
    },
    MemorySeed {
        id: "dash830",
        group: "Northwind",
        text: "Their team opens the dashboard at 8:30 – the numbers are ready by 8:00",
        source_icon: "icons/message-square.svg",
        source_label: "From a thread",
        source_when: "19 days ago",
        source_question: None,
        source_quote: "Schedule the Northwind refresh before 8:00.",
        source_origin: "You, in Thread · 19 days ago",
        applies_to: "Northwind",
        uses: 12,
        used_ago: "last 3 days ago",
        used_short: "3d",
        used_in: &[(
            "Northwind numbers",
            "Scheduled weekday refresh at 7:45 · 3d ago",
        )],
        review: false,
    },
    MemorySeed {
        id: "staging",
        group: "Platform",
        text: "Staging gets a deploy only once every test passes – no skipping, not even for a hotfix",
        source_icon: "icons/users.svg",
        source_label: "You told it",
        source_when: "28 days ago",
        source_question: None,
        source_quote: "Never skip the test suite before deploying to staging.",
        source_origin: "You · 28 days ago",
        applies_to: "Platform",
        uses: 17,
        used_ago: "last 6 minutes ago",
        used_short: "6m",
        used_in: &[(
            "Billing webhooks",
            "Waited for 48/48 tests before posting link · 6m ago",
        )],
        review: false,
    },
    MemorySeed {
        id: "rev1",
        group: "About you",
        text: "Prefers short Slack summaries over links to long Google Docs",
        source_icon: "icons/sparkles.svg",
        source_label: "Picked up automatically",
        source_when: "2 hours ago",
        source_question: None,
        source_quote: "Can you paste the three bullets in #platform instead of just the doc link?",
        source_origin: "Observed in Thread · 2 hours ago",
        applies_to: "Everywhere",
        uses: 0,
        used_ago: "Not used yet",
        used_short: "new",
        used_in: &[],
        review: true,
    },
    MemorySeed {
        id: "rev2",
        group: "Platform",
        text: "Migrations touching user tables always dry-run on staging first",
        source_icon: "icons/sparkles.svg",
        source_label: "Picked up automatically",
        source_when: "Yesterday",
        source_question: None,
        source_quote: "Do a dry run on staging before asking to run it on production.",
        source_origin: "Observed in PR #480 · yesterday",
        applies_to: "Platform",
        uses: 0,
        used_ago: "Not used yet",
        used_short: "new",
        used_in: &[],
        review: true,
    },
];

struct MemoryState {
    tab: &'static str,
    selected_id: &'static str,
    forgotten: Vec<&'static str>,
    kept: Vec<&'static str>,
}

impl Default for MemoryState {
    fn default() -> Self {
        Self {
            tab: "saved",
            selected_id: "friday",
            forgotten: Vec::new(),
            kept: Vec::new(),
        }
    }
}

/// Full-page Agent / Memory screen.
#[derive(IntoElement)]
pub struct AgentMemoryScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl AgentMemoryScreen {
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

impl RenderOnce for AgentMemoryScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| MemoryState::default());
        let snap = state.read(cx);
        let tab = snap.tab;
        let selected_id = snap.selected_id;
        let forgotten = snap.forgotten.clone();
        let kept = snap.kept.clone();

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

        let is_review = |m: &MemorySeed| m.review && !kept.contains(&m.id);
        let live_items: Vec<&MemorySeed> = if is_empty {
            Vec::new()
        } else {
            MEMORIES
                .iter()
                .filter(|m| !forgotten.contains(&m.id))
                .collect()
        };
        let review_count = live_items.iter().filter(|m| is_review(m)).count();
        let visible: Vec<&MemorySeed> = live_items
            .iter()
            .copied()
            .filter(|m| {
                if tab == "review" {
                    is_review(m)
                } else {
                    !is_review(m)
                }
            })
            .collect();

        let selected = if is_empty {
            None
        } else {
            visible
                .iter()
                .copied()
                .find(|m| m.id == selected_id)
                .or_else(|| visible.first().copied())
        };

        let review_badge_bg = if look.is_dark {
            rgba(245, 158, 11, 0.2)
        } else {
            rgba(245, 158, 11, 0.16)
        };

        // Top bar: Memory | Saved | To review 2 | Search memory | +
        let st_saved = state.clone();
        let st_rev = state.clone();
        let top_bar = div()
            .h(px(48.))
            .flex_none()
            .px(px(16.))
            .border_b_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(13.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.ink)
                    .child("Memory"),
            )
            .child(
                div()
                    .id(SharedString::from(format!("{id_str}-t-saved")))
                    .h(px(28.))
                    .px(px(10.))
                    .rounded(px(7.))
                    .cursor(CursorStyle::PointingHand)
                    .when(tab == "saved", |el| el.bg(look.chip))
                    .on_click(move |_, _, cx| {
                        st_saved.update(cx, |s, cx| {
                            s.tab = "saved";
                            cx.notify();
                        });
                    })
                    .flex()
                    .items_center()
                    .text_size(px(12.5))
                    .font_weight(if tab == "saved" {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if tab == "saved" { look.ink } else { look.muted })
                    .child("Saved"),
            )
            .child(
                div()
                    .id(SharedString::from(format!("{id_str}-t-rev")))
                    .h(px(28.))
                    .px(px(10.))
                    .rounded(px(7.))
                    .cursor(CursorStyle::PointingHand)
                    .when(tab == "review", |el| el.bg(look.chip))
                    .on_click(move |_, _, cx| {
                        st_rev.update(cx, |s, cx| {
                            s.tab = "review";
                            cx.notify();
                        });
                    })
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.5))
                    .font_weight(if tab == "review" {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if tab == "review" {
                        look.ink
                    } else {
                        look.muted
                    })
                    .child("To review")
                    .when(review_count > 0 && !self.loading, |el| {
                        el.child(
                            div()
                                .px(px(5.))
                                .py(px(1.))
                                .rounded(px(5.))
                                .bg(review_badge_bg)
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.warning)
                                .child(review_count.to_string()),
                        )
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .h(px(30.))
                    .px(px(10.))
                    .rounded(px(8.))
                    .bg(look.subtle)
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .child(
                        svg()
                            .path("icons/search.svg")
                            .size(px(13.))
                            .text_color(look.faint),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(look.placeholder)
                            .child("Search memory"),
                    ),
            )
            .child(
                Button::new(SharedString::from(format!("{id_str}-add")))
                    .icon(ButtonIcon::path("icons/plus.svg"))
                    .variant(ButtonVariant::Secondary)
                    .size(ButtonSize::Sm),
            );

        let group_meta = [
            ("About you", "icons/users.svg", hex(0x8b5cf6)),
            ("Northwind", "icons/folder.svg", hex(0x0190fe)),
            ("Platform", "icons/folder.svg", hex(0x10b981)),
        ];

        let body = if self.loading {
            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(Skeleton::new().width(px(120.)).height(px(14.)))
                .child(Skeleton::new().height(px(40.)).radius(px(8.)))
                .child(Skeleton::new().height(px(40.)).radius(px(8.)))
                .child(Skeleton::new().height(px(40.)).radius(px(8.)))
        } else if is_empty || visible.is_empty() {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p(px(32.))
                .child(
                    EmptyState::new(if tab == "review" {
                        "Nothing to review"
                    } else {
                        "No memories yet"
                    })
                    .icon(ButtonIcon::path("icons/brain.svg"))
                    .text("Tell your agent something to remember, or approve things it picks up along the way.")
                    .action(
                        Button::new(SharedString::from(format!("{id_str}-remember")))
                            .label("Remember")
                            .size(ButtonSize::Sm),
                    ),
                )
        } else {
            let mut list = div().p(px(10.)).flex().flex_col().gap(px(14.));
            for (gname, gicon, gtint) in group_meta {
                let rows: Vec<&MemorySeed> = visible
                    .iter()
                    .copied()
                    .filter(|m| m.group == gname)
                    .collect();
                if rows.is_empty() {
                    continue;
                }
                let mut sec = div().flex().flex_col().gap(px(2.)).child(
                    div()
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(8.))
                        .bg(look.subtle)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.))
                                .child(svg().path(gicon).size(px(13.)).text_color(gtint))
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child(gname),
                                )
                                .child(
                                    div()
                                        .px(px(6.))
                                        .py(px(1.))
                                        .rounded(px(5.))
                                        .bg(look.card)
                                        .text_size(px(11.))
                                        .text_color(look.muted)
                                        .child(rows.len().to_string()),
                                ),
                        )
                        .child(
                            svg()
                                .path("icons/chevron-down.svg")
                                .size(px(12.))
                                .text_color(look.faint),
                        ),
                );

                for (idx, m) in rows.into_iter().enumerate() {
                    let is_sel = selected.is_some_and(|s| s.id == m.id);
                    let st_pick = state.clone();
                    let mid = m.id;
                    sec = sec.child(
                        div()
                            .id((SharedString::from(format!("{id_str}-mem-{gname}")), idx))
                            .px(px(10.))
                            .py(px(10.))
                            .rounded(px(8.))
                            .cursor(CursorStyle::PointingHand)
                            .when(is_sel, |el| el.bg(look.chip))
                            .when(!is_sel, |el| el.hover(|s| s.bg(look.hover)))
                            .on_click(move |_, _, cx| {
                                st_pick.update(cx, |s, cx| {
                                    s.selected_id = mid;
                                    cx.notify();
                                });
                            })
                            .flex()
                            .items_start()
                            .gap(px(10.))
                            .child(
                                div().pt(px(2.)).child(
                                    svg()
                                        .path(m.source_icon)
                                        .size(px(13.))
                                        .text_color(look.muted),
                                ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(12.5))
                                    .line_height(px(18.))
                                    .text_color(look.ink)
                                    .child(m.text),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(11.5))
                                    .text_color(look.faint)
                                    .child(m.used_short),
                            ),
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
            .child(top_bar)
            .child(div().flex_1().overflow_hidden().child(body));

        let panel_title: SharedString = selected.map(|m| m.text).unwrap_or("Memory").into();
        let panel_body = if self.loading {
            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(Skeleton::new().width(px(220.)).height(px(18.)))
                .child(Skeleton::new().height(px(84.)).radius(px(8.)))
                .child(Skeleton::new().height(px(74.)).radius(px(8.)))
        } else if let Some(m) = selected {
            let mid = m.id;
            let st_forget = state.clone();
            let st_keep = state.clone();
            let pending = is_review(m);

            let mut used_card = div()
                .p(px(12.))
                .rounded(px(10.))
                .bg(look.card)
                .border_1()
                .border_color(look.line)
                .flex()
                .flex_col()
                .gap(px(10.));
            if m.used_in.is_empty() {
                used_card = used_card.child(
                    div()
                        .text_size(px(12.))
                        .text_color(look.muted)
                        .child("Not applied in a task yet."),
                );
            } else {
                for (task, how) in m.used_in {
                    used_card = used_card.child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(8.))
                            .child(
                                div().pt(px(2.)).child(
                                    svg()
                                        .path("icons/list-todo.svg")
                                        .size(px(13.))
                                        .text_color(look.muted),
                                ),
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
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.ink)
                                            .child(*task),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(look.muted)
                                            .child(*how),
                                    ),
                            ),
                    );
                }
            }

            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(
                    div()
                        .text_size(px(14.5))
                        .line_height(px(20.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.ink)
                        .child(m.text),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(5.))
                        .child(kv_row(
                            "Applies to",
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(12.5))
                                .text_color(look.ink)
                                .child(
                                    svg()
                                        .path("icons/globe.svg")
                                        .size(px(12.))
                                        .text_color(look.muted),
                                )
                                .child(m.applies_to)
                                .child(
                                    svg()
                                        .path("icons/chevron-down.svg")
                                        .size(px(11.))
                                        .text_color(look.faint),
                                )
                                .into_any_element(),
                            &look,
                        ))
                        .child(kv_row(
                            "Learned",
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(12.5))
                                .child(
                                    svg()
                                        .path(m.source_icon)
                                        .size(px(12.))
                                        .text_color(look.muted),
                                )
                                .child(div().text_color(look.ink).child(m.source_label))
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(look.faint)
                                        .child(format!("· {}", m.source_when)),
                                )
                                .into_any_element(),
                            &look,
                        ))
                        .child(kv_row(
                            "Used",
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(12.5))
                                .child(
                                    div()
                                        .text_color(look.ink)
                                        .child(format!("{} times", m.uses)),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(look.faint)
                                        .child(format!("· {}", m.used_ago)),
                                )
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
                                .child("Where it came from"),
                        )
                        .child(
                            div()
                                .p(px(12.))
                                .rounded(px(10.))
                                .bg(look.subtle)
                                .flex()
                                .flex_col()
                                .gap(px(8.))
                                .when_some(m.source_question, |el, q| {
                                    el.child(
                                        div().text_size(px(12.)).text_color(look.muted).child(q),
                                    )
                                })
                                .child(
                                    div()
                                        .pl(px(10.))
                                        .border_l_2()
                                        .border_color(look.line_strong)
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child(m.source_quote),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .text_size(px(11.5))
                                        .text_color(look.muted)
                                        .child(m.source_origin)
                                        .child("Open ›"),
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
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.muted)
                                .child("Where it was used")
                                .child(
                                    div()
                                        .text_color(look.faint)
                                        .child(m.used_in.len().to_string()),
                                ),
                        )
                        .child(used_card),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .when(pending, |el| {
                            el.child(
                                Button::new(SharedString::from(format!("{id_str}-keep")))
                                    .label("Keep")
                                    .size(ButtonSize::Sm)
                                    .on_click(move |_, _, cx| {
                                        st_keep.update(cx, |s, cx| {
                                            s.kept.push(mid);
                                            cx.notify();
                                        });
                                    }),
                            )
                        })
                        .child(
                            Button::new(SharedString::from(format!("{id_str}-forget")))
                                .label("Forget")
                                .icon(ButtonIcon::path("icons/trash.svg"))
                                .variant(ButtonVariant::Ghost)
                                .size(ButtonSize::Sm)
                                .on_click(move |_, _, cx| {
                                    st_forget.update(cx, |s, cx| {
                                        s.forgotten.push(mid);
                                        cx.notify();
                                    });
                                }),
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
                    EmptyState::new("No memory open")
                        .icon(ButtonIcon::path("icons/brain.svg"))
                        .text(
                            "Pick any memory to inspect where it came from and where it was used.",
                        ),
                )
        };

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .active("Memory")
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
            AgentMemoryScreen::new("agent_memory-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_agent_memory_states(cx: &mut TestAppContext) {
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
