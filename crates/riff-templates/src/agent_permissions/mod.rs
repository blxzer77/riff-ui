//! `agent-permissions` — Agent / Permissions autonomy & per-app rule screen.
//!
//! Matches upstream `AgentPermissions`: top autonomy preset selector (`Careful`,
//! `Balanced`, `Hands-off`) with live proportional summary bar, connected `Apps`
//! list, and right-side app rule inspector (`Reads`, `Needs care` with spend
//! threshold, and `Lately` outcomes).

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

use crate::agent_shared::{app_tile, fieldwork_compact_nav, hex, rgba};
use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellLayout};

struct AppPermSeed {
    id: &'static str,
    name: &'static str,
    account: &'static str,
    allow_w: f32,
    ask_w: f32,
    never_w: f32,
    reads: &'static [&'static str],
    care: &'static [(&'static str, &'static str, Option<&'static str>)],
    lately: &'static [(&'static str, &'static str, &'static str)],
}

const APPS: &[AppPermSeed] = &[
    AppPermSeed {
        id: "gmail",
        name: "Gmail",
        account: "alex@fieldwork.co",
        allow_w: 18.,
        ask_w: 10.,
        never_w: 6.,
        reads: &["Read email", "Draft replies"],
        care: &[
            ("Send email to clients", "Ask first", None),
            ("Delete email", "Never", None),
        ],
        lately: &[
            (
                "Weekly update to Priya Shah",
                "Send email · 42m ago",
                "Approved",
            ),
            (
                "Invoice reminder to Hannah Kim",
                "Send email · 5h ago",
                "Approved",
            ),
            (
                "Launch date to 312 people",
                "Send email · 2d ago",
                "Declined",
            ),
        ],
    },
    AppPermSeed {
        id: "slack",
        name: "Slack",
        account: "Fieldwork workspace",
        allow_w: 16.,
        ask_w: 8.,
        never_w: 4.,
        reads: &["Read project channels", "Post in project channels"],
        care: &[
            ("Message teammates directly", "Ask first", None),
            ("Post in #announcements", "Never", None),
        ],
        lately: &[
            (
                "Staging link in #platform",
                "Post in channel · 1h ago",
                "Done",
            ),
            (
                "Asked Tom Becker for keys",
                "Direct message · yesterday",
                "Approved",
            ),
        ],
    },
    AppPermSeed {
        id: "github",
        name: "GitHub",
        account: "fieldwork-labs",
        allow_w: 18.,
        ask_w: 10.,
        never_w: 6.,
        reads: &["Read repositories & PRs", "Open pull requests"],
        care: &[
            ("Merge pull requests", "Ask first", None),
            ("Push directly to main", "Never", None),
        ],
        lately: &[
            (
                "Opened PR #482 – Retry webhooks",
                "Open PR · 1h ago",
                "Done",
            ),
            (
                "Merged PR #479 – API v2",
                "Merge PR · yesterday",
                "Approved",
            ),
        ],
    },
    AppPermSeed {
        id: "drive",
        name: "Google Drive",
        account: "Shared drive · Clients",
        allow_w: 16.,
        ask_w: 8.,
        never_w: 6.,
        reads: &[
            "Read files in Google Drive",
            "Create docs in project folders",
        ],
        care: &[
            ("Share externally", "Ask first", None),
            ("Delete files permanently", "Never", None),
        ],
        lately: &[(
            "Created \"Northwind – ingest design\"",
            "Create doc · 3h ago",
            "Done",
        )],
    },
    AppPermSeed {
        id: "stripe",
        name: "Stripe",
        account: "Fieldwork GmbH",
        allow_w: 22.,
        ask_w: 0.,
        never_w: 10.,
        reads: &["Read payments"],
        care: &[
            ("Issue refunds", "On its own", Some("50 €")),
            ("Change prices", "Never", None),
        ],
        lately: &[
            (
                "Refund 38 € to Hannah Kim – charged twice",
                "Issue refunds · 2 hours ago",
                "Done",
            ),
            (
                "Refund 240 € to Lumen Studio",
                "Issue refunds · yesterday",
                "Approved",
            ),
            (
                "Refund 12 € to Jo Park",
                "Issue refunds · 3 days ago",
                "Done",
            ),
        ],
    },
    AppPermSeed {
        id: "calendar",
        name: "Google Calendar",
        account: "alex@fieldwork.co",
        allow_w: 18.,
        ask_w: 10.,
        never_w: 0.,
        reads: &["Read availability"],
        care: &[("Book calendar invites", "Ask first", None)],
        lately: &[(
            "Review call with Tom Becker",
            "Book invite · 2h ago",
            "Approved",
        )],
    },
    AppPermSeed {
        id: "web",
        name: "Web",
        account: "Browser",
        allow_w: 24.,
        ask_w: 6.,
        never_w: 4.,
        reads: &["Search & read public pages"],
        care: &[("Submit web forms", "Ask first", None)],
        lately: &[(
            "Fetched 9 competitor pricing pages",
            "Read pages · 4h ago",
            "Done",
        )],
    },
];

struct PermsState {
    preset: &'static str,
    selected_app: &'static str,
}

impl Default for PermsState {
    fn default() -> Self {
        Self {
            preset: "balanced",
            selected_app: "stripe",
        }
    }
}

/// Full-page Agent / Permissions screen.
#[derive(IntoElement)]
pub struct AgentPermissionsScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl AgentPermissionsScreen {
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

impl RenderOnce for AgentPermissionsScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| PermsState::default());
        let snap = state.read(cx);
        let preset = snap.preset;
        let selected_app = snap.selected_app;

        let is_empty = self.empty && !self.loading;
        let (nav, groups) = fieldwork_compact_nav(if is_empty { None } else { Some(5) });

        let (allow_n, ask_n, never_n) = match preset {
            "cautious" => (8usize, 12usize, 6usize),
            "handsoff" => (18, 2, 6),
            _ => (14, 6, 6),
        };
        let total = (allow_n + ask_n + never_n) as f32;

        let selected = if is_empty {
            None
        } else {
            APPS.iter()
                .find(|a| a.id == selected_app)
                .or_else(|| APPS.first())
        };

        let header = div()
            .h(px(48.))
            .flex_none()
            .px(px(20.))
            .border_b_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.ink)
                    .child("Permissions"),
            );

        let body = if self.loading {
            div()
                .p(px(20.))
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(Skeleton::new().height(px(160.)).radius(px(12.)))
                .child(Skeleton::new().height(px(48.)).radius(px(8.)))
                .child(Skeleton::new().height(px(48.)).radius(px(8.)))
                .child(Skeleton::new().height(px(48.)).radius(px(8.)))
        } else if is_empty {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p(px(32.))
                .child(
                    EmptyState::new("No apps connected")
                        .icon(ButtonIcon::path("icons/shield.svg"))
                        .text("Connect your workspace apps first, then decide what your agent may do on its own.")
                        .action(
                            Button::new(SharedString::from(format!("{id_str}-conn")))
                                .label("Connect apps")
                                .size(ButtonSize::Sm),
                        ),
                )
        } else {
            let presets = [
                (
                    "cautious",
                    "Careful",
                    "Reads on its own, asks before it changes anything",
                    "icons/shield.svg",
                ),
                (
                    "balanced",
                    "Balanced",
                    "Works on its own, asks before anything that needs care",
                    "icons/sliders-horizontal.svg",
                ),
                (
                    "handsoff",
                    "Hands-off",
                    "Does everything on its own – except the red lines",
                    "icons/sparkles.svg",
                ),
            ];
            let mut preset_box = div()
                .p(px(4.))
                .rounded(px(12.))
                .bg(look.subtle)
                .flex()
                .flex_col()
                .gap(px(2.));
            for (pid, title, desc, icon) in presets {
                let active = preset == pid;
                let st_p = state.clone();
                preset_box = preset_box.child(
                    div()
                        .id(SharedString::from(format!("{id_str}-pre-{pid}")))
                        .px(px(14.))
                        .py(px(11.))
                        .rounded(px(9.))
                        .cursor(CursorStyle::PointingHand)
                        .when(active, |el| {
                            el.bg(look.card)
                                .border_1()
                                .border_color(look.line)
                                .shadow(look.card_shadow.clone())
                        })
                        .on_click(move |_, _, cx| {
                            st_p.update(cx, |s, cx| {
                                s.preset = pid;
                                cx.notify();
                            });
                        })
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(svg().path(icon).size(px(14.)).text_color(if active {
                                    hex(0x0190fe)
                                } else {
                                    look.faint
                                }))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if active { look.ink } else { look.muted })
                                        .child(title),
                                ),
                        )
                        .child(
                            div()
                                .pl(px(22.))
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child(desc),
                        ),
                );
            }

            let bar_w = 420.;
            let mut apps_card = div()
                .rounded(px(12.))
                .border_1()
                .border_color(look.line)
                .bg(look.card)
                .overflow_hidden()
                .flex()
                .flex_col();
            for (idx, app) in APPS.iter().enumerate() {
                let active = selected.is_some_and(|s| s.id == app.id);
                let st_a = state.clone();
                let aid = app.id;
                apps_card = apps_card.child(
                    div()
                        .id((SharedString::from(format!("{id_str}-app")), idx))
                        .px(px(14.))
                        .py(px(11.))
                        .when(idx > 0, |el| el.border_t_1().border_color(look.line))
                        .cursor(CursorStyle::PointingHand)
                        .when(active, |el| el.bg(look.subtle))
                        .when(!active, |el| el.hover(|s| s.bg(look.hover)))
                        .on_click(move |_, _, cx| {
                            st_a.update(cx, |s, cx| {
                                s.selected_app = aid;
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
                                .gap(px(12.))
                                .child(app_tile(app.id, 30., &look))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .child(app.name),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .text_color(look.muted)
                                                .child(app.account),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(3.))
                                        .when(app.allow_w > 0., |el| {
                                            el.child(
                                                div()
                                                    .w(px(app.allow_w))
                                                    .h(px(4.))
                                                    .rounded_full()
                                                    .bg(hex(0x0190fe)),
                                            )
                                        })
                                        .when(app.ask_w > 0., |el| {
                                            el.child(
                                                div()
                                                    .w(px(app.ask_w))
                                                    .h(px(4.))
                                                    .rounded_full()
                                                    .bg(hex(0xf59e0b)),
                                            )
                                        })
                                        .when(app.never_w > 0., |el| {
                                            el.child(
                                                div()
                                                    .w(px(app.never_w))
                                                    .h(px(4.))
                                                    .rounded_full()
                                                    .bg(look.line_strong),
                                            )
                                        }),
                                )
                                .child(
                                    svg()
                                        .path("icons/chevron-right.svg")
                                        .size(px(13.))
                                        .text_color(look.faint),
                                ),
                        ),
                );
            }

            div()
                .p(px(20.))
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(look.muted)
                        .child("What your agent – and every agent it starts – may do without asking you first"),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(div().text_size(px(12.)).font_weight(FontWeight::MEDIUM).text_color(look.muted).child("How much it does on its own"))
                        .child(
                            div()
                                .p(px(12.))
                                .rounded(px(12.))
                                .border_1()
                                .border_color(look.line)
                                .bg(look.card)
                                .flex()
                                .flex_col()
                                .gap(px(12.))
                                .child(preset_box)
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .text_size(px(12.5))
                                                .text_color(look.muted)
                                                .child(format!(
                                                    "Does {allow_n} things on its own · asks before {ask_n} · never does {never_n}"
                                                )),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .gap(px(4.))
                                                .child(div().w(px(bar_w * (allow_n as f32 / total))).h(px(4.)).rounded_full().bg(hex(0x0190fe)))
                                                .child(div().w(px(bar_w * (ask_n as f32 / total))).h(px(4.)).rounded_full().bg(hex(0xf59e0b)))
                                                .child(div().flex_1().h(px(4.)).rounded_full().bg(look.line_strong)),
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
                                .gap(px(6.))
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.muted)
                                .child("Apps")
                                .child(div().text_color(look.faint).child(APPS.len().to_string())),
                        )
                        .child(apps_card),
                )
        };

        let main_content = div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(header)
            .child(div().flex_1().overflow_hidden().child(body));

        let panel_title: SharedString = selected.map(|a| a.name).unwrap_or("Permissions").into();
        let panel_body = if self.loading {
            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(Skeleton::new().width(px(160.)).height(px(20.)))
                .child(Skeleton::new().height(px(64.)).radius(px(10.)))
                .child(Skeleton::new().height(px(110.)).radius(px(10.)))
        } else if let Some(app) = selected {
            let mut reads_box = div()
                .rounded(px(10.))
                .border_1()
                .border_color(look.line)
                .bg(look.card)
                .flex()
                .flex_col();
            for (i, r) in app.reads.iter().enumerate() {
                reads_box = reads_box.child(
                    div()
                        .px(px(12.))
                        .py(px(11.))
                        .when(i > 0, |el| el.border_t_1().border_color(look.line))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    svg()
                                        .path("icons/eye.svg")
                                        .size(px(14.))
                                        .text_color(look.muted),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child(*r),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child(div().size(px(6.)).rounded_full().bg(hex(0x0190fe)))
                                .child("On its own"),
                        ),
                );
            }

            let mut care_box = div()
                .rounded(px(10.))
                .border_1()
                .border_color(look.line)
                .bg(look.card)
                .flex()
                .flex_col();
            for (i, (act, lvl, limit)) in app.care.iter().enumerate() {
                let dot_col = match *lvl {
                    "On its own" => hex(0x0190fe),
                    "Ask first" => hex(0xf59e0b),
                    _ => look.faint,
                };
                care_box = care_box.child(
                    div()
                        .px(px(12.))
                        .py(px(11.))
                        .when(i > 0, |el| el.border_t_1().border_color(look.line))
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
                                        .gap(px(8.))
                                        .child(
                                            svg()
                                                .path("icons/shield.svg")
                                                .size(px(14.))
                                                .text_color(look.muted),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .child(*act),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(5.))
                                        .text_size(px(12.))
                                        .text_color(look.muted)
                                        .child(div().size(px(6.)).rounded_full().bg(dot_col))
                                        .child(*lvl),
                                ),
                        )
                        .when_some(*limit, |el, lim| {
                            el.child(
                                div()
                                    .pl(px(22.))
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .text_size(px(11.5))
                                    .text_color(look.muted)
                                    .child("On its own up to")
                                    .child(
                                        div()
                                            .px(px(8.))
                                            .py(px(2.))
                                            .rounded(px(6.))
                                            .border_1()
                                            .border_color(look.line)
                                            .bg(look.subtle)
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.ink)
                                            .child(lim),
                                    )
                                    .child("asks above"),
                            )
                        }),
                );
            }

            let mut lately_box = div()
                .rounded(px(10.))
                .border_1()
                .border_color(look.line)
                .bg(look.card)
                .flex()
                .flex_col();
            for (i, (what, meta, outcome)) in app.lately.iter().enumerate() {
                let is_approved = *outcome == "Approved";
                let (bg, fg) = if is_approved {
                    (
                        if look.is_dark {
                            rgba(1, 144, 254, 0.2)
                        } else {
                            rgba(1, 144, 254, 0.12)
                        },
                        if look.is_dark {
                            hex(0x60b4ff)
                        } else {
                            hex(0x006fd6)
                        },
                    )
                } else {
                    (look.subtle, look.muted)
                };
                lately_box = lately_box.child(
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
                                        .child(*what),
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
                                .child(*outcome),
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
                        .items_center()
                        .gap(px(12.))
                        .child(app_tile(app.id, 36., &look))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(px(14.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(look.ink)
                                        .child(app.name),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(look.muted)
                                        .child(app.account),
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
                                .child("Reads")
                                .child(
                                    div()
                                        .text_color(look.faint)
                                        .child(app.reads.len().to_string()),
                                ),
                        )
                        .child(reads_box),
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
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.muted)
                                        .child("Needs care")
                                        .child(
                                            div()
                                                .text_color(look.faint)
                                                .child(app.care.len().to_string()),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(5.))
                                        .text_size(px(11.5))
                                        .text_color(look.muted)
                                        .child(div().size(px(6.)).rounded_full().bg(hex(0xf59e0b)))
                                        .child("Mixed"),
                                ),
                        )
                        .child(care_box),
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
                                .child("Lately"),
                        )
                        .child(lately_box),
                )
        } else {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p(px(20.))
                .child(
                    EmptyState::new("No app selected")
                        .icon(ButtonIcon::path("icons/shield.svg"))
                        .text("Pick any connected app to configure its actions and limits."),
                )
        };

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .active("Permissions")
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
            AgentPermissionsScreen::new("ap-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_agent_permissions_states(cx: &mut TestAppContext) {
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
