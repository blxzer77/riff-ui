//! `agent-skills` — Agent / Skills catalog & inspector screen.
//!
//! Matches upstream `AgentSkills`: category filter pills (`All`, `Writing`,
//! `Research`, `Engineering`, `Data`, `Documents`), installed skill cards with
//! tinted icon tiles, source badges, and toggle switches, discoverable skills
//! below, and a right-side inspector with 14-day run bars, trigger phrases,
//! numbered steps, and required permissions.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, CursorStyle, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, svg,
};
use riff_ui::button::{Button, ButtonIcon, ButtonSize, ButtonVariant};
use riff_ui::switch::Switch;
use riff_ui::theme::RiffTheme;

use crate::agent_shared::{hex, rgba};
use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellGroup, ShellLayout, ShellNavItem};

struct SkillSeed {
    id: &'static str,
    name: &'static str,
    description: &'static str,
    category: &'static str,
    icon: &'static str,
    color: u32,
    source_tag: &'static str,
    version: Option<&'static str>,
    default_enabled: bool,
    uses: u32,
    daily: &'static [u32],
    triggers: &'static [&'static str],
    steps: &'static [&'static str],
    needs: &'static [&'static str],
}

const SKILLS: &[SkillSeed] = &[
    SkillSeed {
        id: "voice",
        name: "Brand voice",
        description: "Writes in Fieldwork's tone – short, warm, no jargon",
        category: "Writing",
        icon: "icons/square-pen.svg",
        color: 0xec4899,
        source_tag: "Yours",
        version: Some("v1.4"),
        default_enabled: true,
        uses: 46,
        daily: &[5, 2, 3, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        triggers: &[
            "\"Write this in our voice\"",
            "\"Draft an email to a client\"",
            "\"Make this sound like us\"",
        ],
        steps: &[
            "Reads the brand guide in Drive",
            "Rewrites in short sentences, active voice",
            "Swaps jargon for plain words",
            "Checks British spelling",
        ],
        needs: &["Read files in Google Drive"],
    },
    SkillSeed {
        id: "weekly",
        name: "Weekly report",
        description: "Turns a week of work into a one-page update",
        category: "Writing",
        icon: "icons/file-text.svg",
        color: 0xf97316,
        source_tag: "Built-in",
        version: None,
        default_enabled: true,
        uses: 4,
        daily: &[0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 1],
        triggers: &[
            "\"What happened this week?\"",
            "\"Draft the weekly update\"",
        ],
        steps: &[
            "Collects merged work and closed tasks",
            "Groups it by project",
            "Puts what needs an answer first",
        ],
        needs: &["Read GitHub", "Read Slack channels"],
    },
    SkillSeed {
        id: "notes",
        name: "Meeting notes",
        description: "Notes and next steps from a call recording",
        category: "Writing",
        icon: "icons/message-square.svg",
        color: 0x14b8a6,
        source_tag: "Built-in",
        version: None,
        default_enabled: false,
        uses: 0,
        daily: &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        triggers: &["\"Summarise the call\"", "\"What did we agree?\""],
        steps: &[
            "Transcribes the recording",
            "Pulls out decisions and owners",
            "Posts the notes in the project channel",
        ],
        needs: &["Read Calendar", "Post in project channels"],
    },
    SkillSeed {
        id: "research",
        name: "Deep research",
        description: "Reads widely, checks sources, writes a cited brief",
        category: "Research",
        icon: "icons/globe.svg",
        color: 0x0190fe,
        source_tag: "Built-in",
        version: None,
        default_enabled: true,
        uses: 18,
        daily: &[2, 1, 3, 2, 1, 0, 1, 2, 1, 2, 1, 1, 0, 1],
        triggers: &["\"Research this market\"", "\"Compare our competitors\""],
        steps: &[
            "Searches primary sources and filings",
            "Cross-checks numbers across pages",
            "Saves a cited brief in Drive",
        ],
        needs: &["Search the web", "Create docs in Drive"],
    },
    SkillSeed {
        id: "watch",
        name: "Competitor watch",
        description: "Spots price, product and campaign changes on rivals' sites",
        category: "Research",
        icon: "icons/search.svg",
        color: 0xa855f7,
        source_tag: "@lena",
        version: Some("v2.1"),
        default_enabled: true,
        uses: 12,
        daily: &[1, 0, 1, 0, 1, 0, 1, 0, 1, 1, 2, 1, 2, 1],
        triggers: &["\"Check rival prices\"", "\"What changed this week?\""],
        steps: &[
            "Visits the tracked product pages",
            "Diffs prices against last week's snapshot",
            "Highlights drops over 5%",
        ],
        needs: &["Search the web"],
    },
    SkillSeed {
        id: "review",
        name: "Code review",
        description: "Checks pull requests for bugs, security and test coverage",
        category: "Engineering",
        icon: "icons/git-branch.svg",
        color: 0x10b981,
        source_tag: "Built-in",
        version: None,
        default_enabled: true,
        uses: 64,
        daily: &[5, 6, 4, 7, 5, 3, 4, 5, 6, 4, 5, 3, 4, 3],
        triggers: &["\"Review PR #...\"", "\"Check this diff\""],
        steps: &[
            "Reads changed files and test output",
            "Flags correctness and security issues first",
            "Posts inline review comments on GitHub",
        ],
        needs: &["Read GitHub", "Comment on pull requests"],
    },
];

struct SkillsState {
    category: &'static str,
    selected_id: &'static str,
    disabled_ids: Vec<&'static str>,
}

impl Default for SkillsState {
    fn default() -> Self {
        Self {
            category: "All",
            selected_id: "voice",
            disabled_ids: vec!["notes"],
        }
    }
}

/// Full-page Agent / Skills screen.
#[derive(IntoElement)]
pub struct AgentSkillsScreen {
    id: ElementId,
    workspace: SharedString,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl AgentSkillsScreen {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            workspace: "Fieldwork".into(),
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

impl RenderOnce for AgentSkillsScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| SkillsState::default());
        let snap = state.read(cx);
        let category = snap.category;
        let selected_id = snap.selected_id;
        let disabled_ids = snap.disabled_ids.clone();

        let nav = vec![
            ShellNavItem::new("Thread", "icons/message-square.svg"),
            ShellNavItem::new("Inbox", "icons/inbox.svg").count(5),
            ShellNavItem::new("Tasks", "icons/list-todo.svg"),
            ShellNavItem::new("Memory", "icons/brain.svg"),
            ShellNavItem::new("Skills", "icons/sparkles.svg"),
        ];
        let groups = vec![ShellGroup::new(
            "Workspace",
            vec![
                ShellNavItem::new("Schedules", "icons/calendar.svg"),
                ShellNavItem::new("Activity", "icons/file-text.svg"),
                ShellNavItem::new("Usage", "icons/chart-bar.svg"),
                ShellNavItem::new("Permissions", "icons/shield.svg"),
                ShellNavItem::new("Settings", "icons/settings.svg"),
            ],
        )];

        let is_enabled = |id: &str| !disabled_ids.contains(&id);

        let visible: Vec<&SkillSeed> = SKILLS
            .iter()
            .filter(|s| category == "All" || s.category == category)
            .collect();
        let selected = SKILLS
            .iter()
            .find(|s| s.id == selected_id)
            .or_else(|| visible.first().copied())
            .unwrap_or(&SKILLS[0]);

        let header = div()
            .h(px(48.))
            .flex_none()
            .px(px(20.))
            .border_b_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.ink)
                    .child("Skills"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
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
                    )
                    .child(
                        Button::new(SharedString::from(format!("{id_str}-new")))
                            .icon(ButtonIcon::path("icons/plus.svg"))
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Sm),
                    ),
            );

        let cats = [
            "All",
            "Writing",
            "Research",
            "Engineering",
            "Data",
            "Documents",
        ];
        let mut cat_row = div().flex().items_center().gap(px(4.));
        for cat in cats {
            let active = category == cat;
            let st_c = state.clone();
            cat_row = cat_row.child(
                div()
                    .id(SharedString::from(format!("{id_str}-cat-{cat}")))
                    .h(px(28.))
                    .px(px(10.))
                    .rounded(px(7.))
                    .cursor(CursorStyle::PointingHand)
                    .when(active, |el| el.bg(look.chip))
                    .when(!active, |el| el.hover(|s| s.bg(look.hover)))
                    .on_click(move |_, _, cx| {
                        st_c.update(cx, |s, cx| {
                            s.category = cat;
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
                    .child(cat),
            );
        }

        let mut cards = div().flex().flex_col().gap(px(10.));
        for (idx, sk) in visible.iter().enumerate() {
            let enabled =
                is_enabled(sk.id) && (sk.default_enabled || !disabled_ids.contains(&sk.id));
            let is_sel = selected.id == sk.id;
            let st_pick = state.clone();
            let st_sw = state.clone();
            let sid = sk.id;
            let tint = hex(sk.color);
            let tint_bg = Hsla {
                a: if look.is_dark { 0.2 } else { 0.12 },
                ..tint
            };
            cards = cards.child(
                div()
                    .id((SharedString::from(format!("{id_str}-sk")), idx))
                    .p(px(14.))
                    .rounded(px(12.))
                    .bg(look.card)
                    .border_1()
                    .border_color(if is_sel { look.line_strong } else { look.line })
                    .cursor(CursorStyle::PointingHand)
                    .hover(|s| s.border_color(look.line_strong))
                    .on_click(move |_, _, cx| {
                        st_pick.update(cx, |s, cx| {
                            s.selected_id = sid;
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
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(
                                        div()
                                            .size(px(24.))
                                            .rounded(px(6.))
                                            .bg(if enabled { tint_bg } else { look.subtle })
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(svg().path(sk.icon).size(px(13.)).text_color(
                                                if enabled { tint } else { look.faint },
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(if enabled { look.ink } else { look.muted })
                                            .child(sk.name),
                                    ),
                            )
                            .child(
                                Switch::new(SharedString::from(format!("{id_str}-sw-{idx}")))
                                    .checked(enabled)
                                    .on_change(move |on, _, cx| {
                                        st_sw.update(cx, |s, cx| {
                                            if on {
                                                s.disabled_ids.retain(|d| *d != sid);
                                            } else if !s.disabled_ids.contains(&sid) {
                                                s.disabled_ids.push(sid);
                                            }
                                            cx.notify();
                                        });
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(if enabled { look.muted } else { look.faint })
                            .child(sk.description),
                    )
                    .child(
                        div().flex().child(
                            div()
                                .px(px(7.))
                                .py(px(2.))
                                .rounded(px(5.))
                                .bg(look.subtle)
                                .text_size(px(11.))
                                .text_color(look.muted)
                                .child(sk.source_tag),
                        ),
                    ),
            );
        }

        let body = div()
            .p(px(18.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(cat_row)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .child("Installed")
                    .child(div().text_size(px(11.5)).text_color(look.faint).child("9")),
            )
            .child(cards);

        let main_content = div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(header)
            .child(div().flex_1().overflow_hidden().child(body));

        // Right inspector panel.
        let sel_enabled = is_enabled(selected.id);
        let sel_id = selected.id;
        let st_tog = state.clone();
        let tint = hex(selected.color);
        let tint_bg = Hsla {
            a: if look.is_dark { 0.22 } else { 0.14 },
            ..tint
        };
        let bar_col = Hsla { a: 0.32, ..tint };
        let max_d = selected.daily.iter().copied().max().unwrap_or(1).max(1) as f32;
        let mut bars = div().h(px(54.)).flex().items_end().gap(px(6.)).pt(px(6.));
        for &d in selected.daily {
            let h = if d == 0 {
                2.
            } else {
                ((d as f32 / max_d) * 44.).max(6.)
            };
            bars = bars.child(div().w(px(10.)).h(px(h)).rounded(px(3.)).bg(if d == 0 {
                look.subtle
            } else {
                bar_col
            }));
        }

        let meta_line = if let Some(v) = selected.version {
            format!("{} · {v}", selected.source_tag)
        } else {
            selected.source_tag.to_owned()
        };

        let panel_body = div()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .size(px(38.))
                            .rounded(px(9.))
                            .bg(tint_bg)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(svg().path(selected.icon).size(px(18.)).text_color(tint)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(look.ink)
                                    .child(selected.name),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(look.muted)
                                    .child(meta_line),
                            ),
                    ),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(look.muted)
                    .child(selected.description),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Button::new(SharedString::from(format!("{id_str}-toggle")))
                            .label(if sel_enabled { "Turn off" } else { "Turn on" })
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Sm)
                            .on_click(move |_, _, cx| {
                                st_tog.update(cx, |s, cx| {
                                    if s.disabled_ids.contains(&sel_id) {
                                        s.disabled_ids.retain(|d| *d != sel_id);
                                    } else {
                                        s.disabled_ids.push(sel_id);
                                    }
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new(SharedString::from(format!("{id_str}-rm")))
                            .label("Remove")
                            .icon(ButtonIcon::path("icons/trash.svg"))
                            .variant(ButtonVariant::Ghost)
                            .size(ButtonSize::Sm),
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
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.muted)
                                    .child("Runs"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(look.faint)
                                    .child(format!("{}× this week", selected.uses)),
                            ),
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
                            .child("Steps in when you say"),
                    )
                    .child(
                        div()
                            .p(px(12.))
                            .rounded(px(10.))
                            .bg(look.subtle)
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .children(selected.triggers.iter().map(|t| {
                                div().text_size(px(12.)).text_color(look.muted).child(*t)
                            })),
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
                            .child("What it does"),
                    )
                    .child(
                        div()
                            .p(px(12.))
                            .rounded(px(10.))
                            .bg(look.subtle)
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .children(selected.steps.iter().enumerate().map(|(i, st)| {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .size(px(18.))
                                            .rounded_full()
                                            .bg(look.card)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(10.))
                                            .text_color(look.muted)
                                            .child((i + 1).to_string()),
                                    )
                                    .child(
                                        div().text_size(px(12.)).text_color(look.text).child(*st),
                                    )
                            })),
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
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.muted)
                                    .child("What it needs"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(look.muted)
                                    .child("Permissions ›"),
                            ),
                    )
                    .children(
                        selected
                            .needs
                            .iter()
                            .map(|n| div().text_size(px(12.)).text_color(look.ink).child(*n)),
                    ),
            );

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .active("Skills")
            .nav(nav)
            .groups(groups)
            .side_cards(false)
            .no_header()
            .panel_width(345.)
            .panel(selected.name, panel_body)
            .child(main_content);
        if let Some(w) = self.width {
            shell = shell.width(w);
        }
        if let Some(h) = self.height {
            shell = shell.height(h);
        }
        let _ = rgba(0, 0, 0, 0.0);
        shell
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Context, Render, TestAppContext, Window};
    use riff_ui::theme::{ThemeMode, set_mode};

    use super::*;

    struct Host;

    impl Render for Host {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            AgentSkillsScreen::new("ask-test")
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_agent_skills_light_and_dark(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| set_mode(mode, cx));
            let (_view, vcx) = cx.add_window_view(|_, _| Host);
            vcx.run_until_parked();
        }
    }
}
