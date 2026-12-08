//! `agents` — Agent / Agents team roster screen.
//!
//! Matches upstream `AgentAgents`: filter tabs (`All agents`, `Working`,
//! `Idle`, `Paused`), grid/list view switcher, calm cards with 3x3 pixel
//! identicon marks, status pills, app access tiles, model chips, runs/spend
//! totals, and a right-side inspector with daily runs chart, instructions,
//! skills, permissions, and Pause/Resume controls.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, CursorStyle, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, svg,
};
use riff_ui::button::{Button, ButtonIcon, ButtonSize, ButtonVariant};
use riff_ui::empty_state::EmptyState;
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::agent_shared::{
    app_tile, fieldwork_full_nav, hex, kv_row, model_chip, pixel_mark, rgba,
};
use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellLayout};

#[derive(Clone, Copy, PartialEq, Eq)]
enum AgentStatus {
    Working,
    Idle,
    Paused,
}

impl AgentStatus {
    fn label(self) -> &'static str {
        match self {
            Self::Working => "Working",
            Self::Idle => "Idle",
            Self::Paused => "Paused",
        }
    }
}

struct AgentSeed {
    id: &'static str,
    name: &'static str,
    role: &'static str,
    color: u32,
    model: &'static str,
    status: AgentStatus,
    doing: &'static str,
    runs: u32,
    cost: &'static str,
    cost_exact: &'static str,
    owner: &'static str,
    owner_initials: &'static str,
    instructions: &'static str,
    skills: &'static [&'static str],
    apps: &'static [&'static str],
    daily: &'static [u32],
}

const AGENTS: &[AgentSeed] = &[
    AgentSeed {
        id: "builder",
        name: "Builder",
        role: "Writes and ships code",
        color: 0x0190fe,
        model: "Opus 5.5",
        status: AgentStatus::Working,
        doing: "Running the migration on staging",
        runs: 38,
        cost: "€46",
        cost_exact: "€46.20",
        owner: "Alex Morgan",
        owner_initials: "AM",
        instructions: "You work in the Fieldwork monorepo. Keep pull requests small, write tests first and never deploy to production without a person approving it. When a migration touches user data, do a dry run on staging first and post the result.",
        skills: &["Code review", "Release notes", "Spreadsheet analysis"],
        apps: &["GitHub", "Linear", "Slack"],
        daily: &[2, 4, 2, 3, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0],
    },
    AgentSeed {
        id: "reviewer",
        name: "Reviewer",
        role: "Reviews pull requests",
        color: 0xa651f0,
        model: "Sonnet 5.5",
        status: AgentStatus::Working,
        doing: "Writing comments on PR #482",
        runs: 64,
        cost: "€22",
        cost_exact: "€21.80",
        owner: "Alex Morgan",
        owner_initials: "AM",
        instructions: "Review every pull request within an hour. Bugs and security first, naming and style last. Approve only when the tests pass.",
        skills: &["Code review"],
        apps: &["GitHub", "Slack"],
        daily: &[4, 6, 5, 8, 4, 7, 5, 3, 4, 5, 6, 3, 2, 2],
    },
    AgentSeed {
        id: "writer",
        name: "Writer",
        role: "Drafts posts, emails and notes",
        color: 0xee3e9e,
        model: "Sonnet 5.5",
        status: AgentStatus::Working,
        doing: "Drafting the release highlights",
        runs: 27,
        cost: "€12",
        cost_exact: "€12.40",
        owner: "Priya Shah",
        owner_initials: "PS",
        instructions: "Write in Fieldwork's voice – short sentences, warm, active voice and no jargon. Ask before sending anything to clients.",
        skills: &["Brand voice", "Weekly report"],
        apps: &["Drive", "Slack", "Gmail"],
        daily: &[1, 3, 2, 2, 4, 2, 3, 1, 2, 2, 1, 2, 1, 1],
    },
    AgentSeed {
        id: "ops",
        name: "Ops",
        role: "Keeps data and tools tidy",
        color: 0x10b981,
        model: "GPT-6 mini",
        status: AgentStatus::Idle,
        doing: "Last ran 14m ago",
        runs: 112,
        cost: "€9",
        cost_exact: "€8.90",
        owner: "Tom Becker",
        owner_initials: "TB",
        instructions: "Deduplicate CRM records weekly and reconcile failed billing webhooks. Never delete records permanently.",
        skills: &["Spreadsheet analysis"],
        apps: &["HubSpot", "Stripe", "GitHub"],
        daily: &[8, 9, 7, 10, 8, 6, 9, 8, 7, 9, 8, 7, 8, 8],
    },
    AgentSeed {
        id: "researcher",
        name: "Researcher",
        role: "Reads widely, writes cited briefs",
        color: 0xf59e0b,
        model: "Gemini 3.8 Pro",
        status: AgentStatus::Idle,
        doing: "Last ran 2h ago",
        runs: 19,
        cost: "€18",
        cost_exact: "€17.60",
        owner: "Priya Shah",
        owner_initials: "PS",
        instructions: "Cite primary sources on every claim and save full briefs into the Research folder in Drive.",
        skills: &["Deep research"],
        apps: &["Web", "Drive"],
        daily: &[1, 2, 0, 3, 1, 2, 1, 0, 2, 1, 2, 1, 2, 1],
    },
    AgentSeed {
        id: "support",
        name: "Triage",
        role: "Sorts incoming customer mail",
        color: 0x6b7280,
        model: "Sonnet 5.5",
        status: AgentStatus::Paused,
        doing: "Paused · yesterday",
        runs: 41,
        cost: "€6",
        cost_exact: "€6.10",
        owner: "Alex Morgan",
        owner_initials: "AM",
        instructions: "Label support threads and draft replies for common questions. Escalate billing issues over €50.",
        skills: &["Brand voice"],
        apps: &["Gmail", "Slack"],
        daily: &[5, 6, 4, 5, 6, 4, 3, 4, 4, 0, 0, 0, 0, 0],
    },
];

struct AgentsState {
    filter: &'static str,
    selected_id: &'static str,
    list_view: bool,
    paused_ids: Vec<&'static str>,
}

impl Default for AgentsState {
    fn default() -> Self {
        Self {
            filter: "all",
            selected_id: "builder",
            list_view: false,
            paused_ids: vec!["support"],
        }
    }
}

/// Full-page Agent / Agents roster screen.
#[derive(IntoElement)]
pub struct AgentAgentsScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl AgentAgentsScreen {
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

fn status_badge(status: AgentStatus, look: &ShellLook) -> impl IntoElement {
    let (bg, fg): (Hsla, Hsla) = match status {
        AgentStatus::Working => (
            if look.is_dark {
                rgba(1, 144, 254, 0.18)
            } else {
                rgba(1, 144, 254, 0.11)
            },
            if look.is_dark {
                hex(0x60b4ff)
            } else {
                hex(0x006fd6)
            },
        ),
        AgentStatus::Idle => (look.subtle, look.muted),
        AgentStatus::Paused => (
            if look.is_dark {
                rgba(245, 158, 11, 0.16)
            } else {
                rgba(245, 158, 11, 0.12)
            },
            look.warning,
        ),
    };
    div()
        .h(px(22.))
        .px(px(8.))
        .rounded(px(6.))
        .bg(bg)
        .flex()
        .items_center()
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(status.label())
}

impl RenderOnce for AgentAgentsScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| AgentsState::default());
        let snap = state.read(cx);
        let filter = snap.filter;
        let selected_id = snap.selected_id;
        let list_view = snap.list_view;
        let paused_ids = snap.paused_ids.clone();

        let is_empty = self.empty && !self.loading;
        let (nav, groups) = fieldwork_full_nav(if is_empty { None } else { Some(2) });

        let eff_status = |a: &AgentSeed| -> AgentStatus {
            if paused_ids.contains(&a.id) {
                AgentStatus::Paused
            } else if a.status == AgentStatus::Paused {
                AgentStatus::Idle
            } else {
                a.status
            }
        };

        let working_count = AGENTS
            .iter()
            .filter(|a| eff_status(a) == AgentStatus::Working)
            .count();
        let idle_count = AGENTS
            .iter()
            .filter(|a| eff_status(a) == AgentStatus::Idle)
            .count();
        let paused_count = AGENTS
            .iter()
            .filter(|a| eff_status(a) == AgentStatus::Paused)
            .count();

        let visible: Vec<&AgentSeed> = if is_empty {
            Vec::new()
        } else {
            AGENTS
                .iter()
                .filter(|a| match filter {
                    "working" => eff_status(a) == AgentStatus::Working,
                    "idle" => eff_status(a) == AgentStatus::Idle,
                    "paused" => eff_status(a) == AgentStatus::Paused,
                    _ => true,
                })
                .collect()
        };

        let selected = if is_empty {
            None
        } else {
            AGENTS
                .iter()
                .find(|a| a.id == selected_id)
                .or_else(|| visible.first().copied())
        };

        // Top filter bar + view toggles + New agent button.
        let tabs = [
            ("all", "All agents", AGENTS.len()),
            ("working", "Working", working_count),
            ("idle", "Idle", idle_count),
            ("paused", "Paused", paused_count),
        ];
        let mut tab_row = div().flex().items_center().gap(px(4.));
        for (tid, lbl, cnt) in tabs {
            let active = filter == tid;
            let st = state.clone();
            tab_row = tab_row.child(
                div()
                    .id(SharedString::from(format!("{id_str}-tab-{tid}")))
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
                    .gap(px(6.))
                    .text_size(px(12.5))
                    .child(
                        div()
                            .font_weight(if active {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if active { look.ink } else { look.muted })
                            .child(lbl),
                    )
                    .when(!is_empty && !self.loading, |el| {
                        el.child(
                            div()
                                .text_size(px(11.5))
                                .text_color(look.faint)
                                .child(cnt.to_string()),
                        )
                    }),
            );
        }

        let st_grid = state.clone();
        let st_list = state.clone();
        let toolbar = div()
            .px(px(18.))
            .pt(px(12.))
            .pb(px(10.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(6.))
                    .child(
                        div()
                            .id(SharedString::from(format!("{id_str}-grid")))
                            .size(px(28.))
                            .rounded(px(7.))
                            .cursor(CursorStyle::PointingHand)
                            .when(!list_view, |el| el.bg(look.chip))
                            .on_click(move |_, _, cx| {
                                st_grid.update(cx, |s, cx| {
                                    s.list_view = false;
                                    cx.notify();
                                });
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                svg()
                                    .path("icons/layout-grid.svg")
                                    .size(px(14.))
                                    .text_color(if !list_view { look.ink } else { look.muted }),
                            ),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("{id_str}-list")))
                            .size(px(28.))
                            .rounded(px(7.))
                            .cursor(CursorStyle::PointingHand)
                            .when(list_view, |el| el.bg(look.chip))
                            .on_click(move |_, _, cx| {
                                st_list.update(cx, |s, cx| {
                                    s.list_view = true;
                                    cx.notify();
                                });
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                svg()
                                    .path("icons/list.svg")
                                    .size(px(14.))
                                    .text_color(if list_view { look.ink } else { look.muted }),
                            ),
                    )
                    .child(
                        Button::new(SharedString::from(format!("{id_str}-new")))
                            .icon(ButtonIcon::path("icons/plus.svg"))
                            .size(ButtonSize::Sm),
                    ),
            )
            .child(tab_row);

        // Main cards / list body.
        let body = if self.loading {
            let mut list = div().px(px(18.)).pb(px(18.)).flex().flex_col().gap(px(10.));
            for _ in 0..4 {
                list = list.child(
                    div()
                        .p(px(14.))
                        .rounded(px(12.))
                        .bg(look.card)
                        .border_1()
                        .border_color(look.line)
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(
                                    Skeleton::new()
                                        .width(px(34.))
                                        .height(px(34.))
                                        .radius(px(8.)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .flex()
                                        .flex_col()
                                        .gap(px(6.))
                                        .child(Skeleton::new().width(px(110.)).height(px(12.)))
                                        .child(Skeleton::new().width(px(180.)).height(px(10.))),
                                )
                                .child(
                                    Skeleton::new()
                                        .width(px(58.))
                                        .height(px(22.))
                                        .radius(px(6.)),
                                ),
                        )
                        .child(
                            Skeleton::new()
                                .width(px(160.))
                                .height(px(18.))
                                .radius(px(5.)),
                        ),
                );
            }
            list
        } else if is_empty {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p(px(32.))
                .child(
                    EmptyState::new("No agents yet")
                        .icon(ButtonIcon::path("icons/users.svg"))
                        .text("Add your first agent to handle code, writing, or operations on its own.")
                        .action(
                            Button::new(SharedString::from(format!("{id_str}-empty-new")))
                                .label("New agent")
                                .size(ButtonSize::Sm),
                        ),
                )
        } else {
            let mut list = div().px(px(18.)).pb(px(18.)).flex().flex_col().gap(px(10.));
            for (idx, ag) in visible.iter().enumerate() {
                let status = eff_status(ag);
                let is_sel = selected.is_some_and(|s| s.id == ag.id);
                let st_pick = state.clone();
                let aid = ag.id;
                let mut tiles = div().flex().items_center().gap(px(4.));
                for app in ag.apps.iter().take(3) {
                    tiles = tiles.child(app_tile(app, 18., &look));
                }
                let app_label = if ag.apps.len() == 1 {
                    "Access to 1 app".to_owned()
                } else {
                    format!("Access to {} apps", ag.apps.len())
                };
                list = list.child(
                    div()
                        .id((SharedString::from(format!("{id_str}-ag")), idx))
                        .p(px(14.))
                        .rounded(px(12.))
                        .bg(look.card)
                        .border_1()
                        .border_color(if is_sel { look.line_strong } else { look.line })
                        .cursor(CursorStyle::PointingHand)
                        .hover(|s| s.border_color(look.line_strong))
                        .on_click(move |_, _, cx| {
                            st_pick.update(cx, |s, cx| {
                                s.selected_id = aid;
                                cx.notify();
                            });
                        })
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .child(
                            div()
                                .flex()
                                .items_start()
                                .justify_between()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(10.))
                                        .child(pixel_mark(ag.id, hex(ag.color), 34., &look))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(2.))
                                                .child(
                                                    div()
                                                        .text_size(px(13.5))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(look.ink)
                                                        .child(ag.name),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(12.))
                                                        .text_color(look.muted)
                                                        .child(ag.role),
                                                ),
                                        ),
                                )
                                .child(status_badge(status, &look)),
                        )
                        .when(!list_view, |el| {
                            el.child(
                                div().flex().items_center().gap(px(8.)).child(tiles).child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(look.muted)
                                        .child(app_label),
                                ),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(model_chip(ag.model, &look))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(10.))
                                        .text_size(px(11.5))
                                        .text_color(look.muted)
                                        .child(format!("{} runs", ag.runs))
                                        .child(div().text_color(look.faint).child("|"))
                                        .child(ag.cost),
                                ),
                        ),
                );
            }
            list
        };

        let main_content = div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(toolbar)
            .child(div().flex_1().overflow_hidden().child(body));

        // Right detail panel.
        let panel_title: SharedString = selected.map(|a| a.name).unwrap_or("Agent").into();
        let panel_body =
            if self.loading {
                div()
                    .p(px(16.))
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(Skeleton::new().width(px(180.)).height(px(18.)))
                    .child(Skeleton::new().height(px(72.)).radius(px(8.)))
                    .child(Skeleton::new().height(px(90.)).radius(px(8.)))
            } else if let Some(ag) = selected {
                let status = eff_status(ag);
                let is_paused = status == AgentStatus::Paused;
                let st_pause = state.clone();
                let aid = ag.id;
                let bar_color = hex(ag.color);
                let bar_tint = Hsla {
                    a: 0.25,
                    ..bar_color
                };
                let max_d = ag.daily.iter().copied().max().unwrap_or(1).max(1) as f32;

                let mut bars = div().h(px(56.)).flex().items_end().gap(px(6.)).pt(px(8.));
                for &d in ag.daily {
                    let h = if d == 0 {
                        3.
                    } else {
                        ((d as f32 / max_d) * 44.).max(6.)
                    };
                    bars = bars.child(div().w(px(10.)).h(px(h)).rounded(px(3.)).bg(if d == 0 {
                        look.subtle
                    } else {
                        bar_tint
                    }));
                }

                let status_dot = match status {
                    AgentStatus::Working => look.success,
                    AgentStatus::Idle => look.faint,
                    AgentStatus::Paused => look.warning,
                };

                let mut skills_wrap = div().flex().flex_wrap().gap(px(6.));
                for sk in ag.skills {
                    skills_wrap = skills_wrap.child(
                        div()
                            .h(px(26.))
                            .px(px(9.))
                            .rounded(px(7.))
                            .border_1()
                            .border_color(look.line)
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .child(
                                svg()
                                    .path("icons/sparkles.svg")
                                    .size(px(11.))
                                    .text_color(look.muted),
                            )
                            .child(div().text_size(px(12.)).text_color(look.ink).child(*sk)),
                    );
                }

                let mut app_chips = div().flex().flex_wrap().gap(px(6.));
                for app in ag.apps {
                    app_chips = app_chips.child(
                        div()
                            .h(px(26.))
                            .px(px(8.))
                            .rounded(px(7.))
                            .border_1()
                            .border_color(look.line)
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(app_tile(app, 16., &look))
                            .child(div().text_size(px(12.)).text_color(look.ink).child(*app)),
                    );
                }

                div()
                    .p(px(16.))
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    // Header
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .min_w_0()
                                    .child(pixel_mark(ag.id, hex(ag.color), 36., &look))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_size(px(14.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(look.ink)
                                                    .child(ag.name),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(look.muted)
                                                    .child(ag.role),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(
                                        Button::new(SharedString::from(format!("{id_str}-msg")))
                                            .label("Message")
                                            .icon(ButtonIcon::path("icons/message-square.svg"))
                                            .size(ButtonSize::Sm),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("{id_str}-pause")))
                                            .icon(ButtonIcon::path(if is_paused {
                                                "icons/play.svg"
                                            } else {
                                                "icons/pause.svg"
                                            }))
                                            .variant(ButtonVariant::Secondary)
                                            .size(ButtonSize::Sm)
                                            .on_click(move |_, _, cx| {
                                                st_pause.update(cx, |s, cx| {
                                                    if let Some(pos) =
                                                        s.paused_ids.iter().position(|p| *p == aid)
                                                    {
                                                        s.paused_ids.remove(pos);
                                                    } else {
                                                        s.paused_ids.push(aid);
                                                    }
                                                    cx.notify();
                                                });
                                            }),
                                    ),
                            ),
                    )
                    // KV rows
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(kv_row(
                                "Status",
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(7.))
                                    .child(div().size(px(7.)).rounded_full().bg(status_dot))
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .text_color(look.ink)
                                            .child(if is_paused { "Paused" } else { ag.doing }),
                                    )
                                    .into_any_element(),
                                &look,
                            ))
                            .child(kv_row("Model", model_chip(ag.model, &look), &look))
                            .child(kv_row(
                                "Reports to",
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(7.))
                                    .child(
                                        div()
                                            .size(px(20.))
                                            .rounded_full()
                                            .bg(look.chip)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(9.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(look.ink)
                                            .child(ag.owner_initials),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .text_color(look.ink)
                                            .child(ag.owner),
                                    )
                                    .into_any_element(),
                                &look,
                            )),
                    )
                    // Runs chart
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
                                            .text_size(px(12.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.muted)
                                            .child("Runs"),
                                    )
                                    .child(div().text_size(px(11.5)).text_color(look.faint).child(
                                        format!("{} this week · {}", ag.runs, ag.cost_exact),
                                    )),
                            )
                            .child(bars)
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .text_size(px(10.5))
                                    .text_color(look.faint)
                                    .child("2 weeks ago")
                                    .child("Today"),
                            ),
                    )
                    // Instructions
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
                                    .child("Instructions"),
                            )
                            .child(
                                div()
                                    .p(px(12.))
                                    .rounded(px(10.))
                                    .bg(look.subtle)
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .line_height(px(18.))
                                            .text_color(look.text)
                                            .child(ag.instructions),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.muted)
                                            .child("Show all"),
                                    ),
                            ),
                    )
                    // Skills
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
                                            .text_size(px(12.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.muted)
                                            .child("Skills"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(look.muted)
                                            .child("Skills ›"),
                                    ),
                            )
                            .child(skills_wrap),
                    )
                    // Can use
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
                                            .text_size(px(12.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.muted)
                                            .child("Can use"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(look.muted)
                                            .child("Permissions ›"),
                                    ),
                            )
                            .child(app_chips),
                    )
            } else {
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(px(20.))
                    .child(
                        EmptyState::new("No agent selected")
                            .icon(ButtonIcon::path("icons/users.svg"))
                            .text("Pick an agent to inspect its runs, instructions, and apps."),
                    )
            };

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .active("Agents")
            .nav(nav)
            .groups(groups)
            .side_cards(false)
            .no_header()
            .panel_width(340.)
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
            AgentAgentsScreen::new("agents-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_agents_states(cx: &mut TestAppContext) {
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
