//! riff-uiux `Settings / Members & teams`: seat & admin KPI summary,
//! Members / Teams segmented tabs, search + role filter + Invite action,
//! member directory table with plan badges & usage bars, and teams list.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ElementId, FontWeight, IntoElement, ParentElement as _, Pixels, RenderOnce, SharedString,
    Styled as _, Window, div, px, relative, svg,
};
use riff_ui::button::{Button, ButtonSize};
use riff_ui::empty_state::EmptyState;
use riff_ui::segmented_control::{SegmentOption, SegmentedControl};
use riff_ui::theme::RiffTheme;

use crate::app_shell::style::ShellLook;
use crate::app_shell::{ShellLayout, ShellUser};
use crate::settings_layout::{SettingsPage, settings_shell};

struct MemberRow {
    name: &'static str,
    email: &'static str,
    initials: &'static str,
    role: &'static str,
    plan: &'static str,
    usage: Option<u8>,
    invited: bool,
}

const MEMBERS: [MemberRow; 6] = [
    MemberRow {
        name: "Alex Morgan",
        email: "alex@acme.com",
        initials: "AM",
        role: "Admin",
        plan: "Business",
        usage: Some(74),
        invited: false,
    },
    MemberRow {
        name: "Jonas Weber",
        email: "jonas@acme.com",
        initials: "JW",
        role: "Admin",
        plan: "Business",
        usage: Some(61),
        invited: false,
    },
    MemberRow {
        name: "Mara Klein",
        email: "mara@acme.com",
        initials: "MK",
        role: "Member",
        plan: "Pro",
        usage: Some(48),
        invited: false,
    },
    MemberRow {
        name: "Lea Braun",
        email: "lea@acme.com",
        initials: "LB",
        role: "Member",
        plan: "Pro",
        usage: Some(32),
        invited: false,
    },
    MemberRow {
        name: "Tom Fischer",
        email: "tom@acme.com",
        initials: "TF",
        role: "Viewer",
        plan: "Free",
        usage: Some(12),
        invited: false,
    },
    MemberRow {
        name: "sam@acme.com",
        email: "sam@acme.com",
        initials: "S",
        role: "Member",
        plan: "Pro",
        usage: None,
        invited: true,
    },
];

struct TeamRow {
    name: &'static str,
    desc: &'static str,
    count: usize,
}

const TEAMS: [TeamRow; 3] = [
    TeamRow {
        name: "Product",
        desc: "Roadmap, specs and customer discovery",
        count: 3,
    },
    TeamRow {
        name: "Marketing",
        desc: "Campaigns, launch copy and brand assets",
        count: 2,
    },
    TeamRow {
        name: "Engineering",
        desc: "Reviews, incident triage and release notes",
        count: 4,
    },
];

struct MembersState {
    tab: SharedString,
}

impl Default for MembersState {
    fn default() -> Self {
        Self {
            tab: "Members".into(),
        }
    }
}

/// Workspace Members & teams settings screen (`settings-members`).
#[derive(IntoElement)]
pub struct SettingsMembersScreen {
    id: ElementId,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl SettingsMembersScreen {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            loading: false,
            empty: false,
            layout: ShellLayout::Inset,
            width: None,
            height: None,
            freeze: None,
        }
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

impl RenderOnce for SettingsMembersScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| MembersState::default());
        let tab = state.read(cx).tab.clone();

        let total_members = if self.empty { 0 } else { MEMBERS.len() };
        let active_seats = if self.empty { 0 } else { 5 };
        let admins = if self.empty { 0 } else { 2 };

        let stat_tile = |label: &'static str, value: String, note: &'static str| {
            div()
                .flex_1()
                .min_w_0()
                .p(px(14.))
                .rounded(px(12.))
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(div().text_size(px(12.)).text_color(look.muted).child(label))
                .child(
                    div()
                        .text_size(px(20.))
                        .line_height(px(26.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.strong)
                        .child(value),
                )
                .child(div().text_size(px(12.)).text_color(look.faint).child(note))
        };

        let stats = div()
            .mt(px(24.))
            .w_full()
            .flex()
            .gap(px(12.))
            .child(stat_tile(
                "Members",
                total_members.to_string(),
                if self.empty {
                    "No invites pending"
                } else {
                    "5 active · 1 invited"
                },
            ))
            .child(stat_tile(
                "Paid seats",
                format!("{active_seats} / 10"),
                "Business & Pro seats",
            ))
            .child(stat_tile(
                "Admins",
                admins.to_string(),
                "Can invite, remove and bill",
            ));

        let st_tab = state.clone();
        let toolbar = div()
            .mt(px(20.))
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                SegmentedControl::new(SharedString::from(format!("{id_str}-tabs")))
                    .options([
                        SegmentOption::new("Members", "Members"),
                        SegmentOption::new("Teams", "Teams"),
                    ])
                    .value(tab.clone())
                    .on_change(move |v: &str, _, cx| {
                        let v = SharedString::from(v.to_owned());
                        st_tab.update(cx, |s, cx| {
                            s.tab = v.clone();
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .w(px(220.))
                            .h(px(32.))
                            .px(px(10.))
                            .rounded(px(8.))
                            .bg(look.card)
                            .border_1()
                            .border_color(look.line_strong)
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                svg()
                                    .path("icons/search.svg")
                                    .size(px(14.))
                                    .text_color(look.faint),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(look.faint)
                                    .child("Search name or email"),
                            ),
                    )
                    .child(
                        Button::new(SharedString::from(format!("{id_str}-invite")))
                            .size(ButtonSize::Sm)
                            .label("Invite"),
                    ),
            );

        let table_el = if self.empty {
            div()
                .mt(px(16.))
                .child(
                    EmptyState::new(if tab.as_ref() == "Teams" {
                        "No teams yet"
                    } else {
                        "No members yet"
                    })
                    .text("People you invite show up here with their role, plan and usage."),
                )
                .into_any_element()
        } else if tab.as_ref() == "Teams" {
            div()
                .mt(px(14.))
                .w_full()
                .rounded(px(12.))
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .overflow_hidden()
                .flex()
                .flex_col()
                .children(TEAMS.iter().enumerate().map(|(idx, team)| {
                    div()
                        .min_h(px(58.))
                        .px(px(16.))
                        .py(px(10.))
                        .when(idx > 0, |s| s.border_t_1().border_color(look.line))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.strong)
                                        .child(team.name),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(look.muted)
                                        .child(team.desc),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(look.muted)
                                .child(format!("{} members", team.count)),
                        )
                }))
                .into_any_element()
        } else {
            div()
                .mt(px(14.))
                .w_full()
                .rounded(px(12.))
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(
                    div()
                        .h(px(36.))
                        .px(px(14.))
                        .bg(look.frame)
                        .flex()
                        .items_center()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.muted)
                        .child(div().flex_1().child("Member"))
                        .child(div().w(px(92.)).child("Role"))
                        .child(div().w(px(84.)).child("Plan"))
                        .child(div().w(px(100.)).child("Usage")),
                )
                .children(MEMBERS.iter().map(|m| {
                    div()
                        .min_h(px(52.))
                        .px(px(14.))
                        .py(px(8.))
                        .border_t_1()
                        .border_color(look.line)
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .size(px(28.))
                                        .flex_none()
                                        .rounded(px(999.))
                                        .bg(look.accent_soft)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.accent)
                                        .child(m.initials),
                                )
                                .child(
                                    div()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(6.))
                                                .child(
                                                    div()
                                                        .text_size(px(13.))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(look.strong)
                                                        .child(m.name),
                                                )
                                                .when(m.invited, |el| {
                                                    el.child(
                                                        div()
                                                            .px(px(6.))
                                                            .py(px(1.))
                                                            .rounded(px(5.))
                                                            .bg(look.frame)
                                                            .text_size(px(11.))
                                                            .text_color(look.muted)
                                                            .child("Invited"),
                                                    )
                                                }),
                                        )
                                        .when(!m.invited, |el| {
                                            el.child(
                                                div()
                                                    .text_size(px(12.))
                                                    .text_color(look.muted)
                                                    .child(m.email),
                                            )
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .w(px(92.))
                                .text_size(px(12.5))
                                .text_color(look.text)
                                .child(m.role),
                        )
                        .child(
                            div().w(px(84.)).child(
                                div()
                                    .px(px(7.))
                                    .py(px(2.))
                                    .rounded(px(6.))
                                    .bg(look.frame)
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child(m.plan),
                            ),
                        )
                        .child(div().w(px(100.)).flex().items_center().gap(px(8.)).child(
                            if let Some(pct) = m.usage {
                                div()
                                    .flex_1()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .h(px(4.))
                                            .rounded(px(999.))
                                            .bg(look.chip)
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .h_full()
                                                    .w(relative(f32::from(pct) / 100.))
                                                    .bg(look.ink),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .w(px(28.))
                                            .text_size(px(11.5))
                                            .text_color(look.muted)
                                            .child(format!("{pct}%")),
                                    )
                                    .into_any_element()
                            } else {
                                div()
                                    .text_size(px(12.))
                                    .text_color(look.faint)
                                    .child("—")
                                    .into_any_element()
                            },
                        ))
                }))
                .into_any_element()
        };

        let page = SettingsPage::new("Members & teams")
            .subtitle("Manage who has access to this workspace, their roles and plans.")
            .child(stats)
            .child(toolbar)
            .child(table_el);

        let mut shell = settings_shell(
            SharedString::from(format!("{id_str}-shell")),
            "Members",
            "Acme",
            ShellUser::new("Alex Morgan"),
            self.layout,
        )
        .child(page);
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
    use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, px};
    use riff_ui::theme::{ThemeMode, set_mode};

    use super::SettingsMembersScreen;

    struct Host(bool);
    impl Render for Host {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            SettingsMembersScreen::new("smb-test")
                .empty(self.0)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_settings_members_light_and_dark(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| set_mode(mode, cx));
            for empty in [false, true] {
                let (_, vcx) = cx.add_window_view(|_, _| Host(empty));
                vcx.refresh().unwrap();
            }
        }
    }
}
