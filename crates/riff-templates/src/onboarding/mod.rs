//! riff-uiux `Onboarding`: first-run flow of an AI workspace inside
//! [`AppShell`] — 4-step wizard (Workspace setup, Connect tools, Invite team,
//! Create first agent) + sticky setup checklist aside + completion view.

use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, CursorStyle, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, relative, svg,
};
use riff_ui::button::{Button, ButtonSize, ButtonVariant};
use riff_ui::segmented_control::{SegmentOption, SegmentedControl};
use riff_ui::switch::Switch;
use riff_ui::theme::RiffTheme;

use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellLayout, ShellNavItem};

type NavCallback = Rc<dyn Fn(&str, &mut Window, &mut App)>;

struct StepMeta {
    title: &'static str,
    heading: &'static str,
    text: &'static str,
    time: &'static str,
}

const STEPS: [StepMeta; 4] = [
    StepMeta {
        title: "Set up workspace",
        heading: "Name your workspace",
        text: "You can change the name and URL later in workspace settings.",
        time: "Under a minute",
    },
    StepMeta {
        title: "Connect your tools",
        heading: "Connect your tools",
        text: "Your agents can read from and act in the apps you connect. Change this anytime.",
        time: "About 1 min",
    },
    StepMeta {
        title: "Invite your team",
        heading: "Invite your team",
        text: "Work together on chats, folders and agents. They'll get an email invite.",
        time: "Under a minute",
    },
    StepMeta {
        title: "Your first agent",
        heading: "Create your first agent",
        text: "Start from a template – you can change its instructions and tools later.",
        time: "About 1 min",
    },
];

struct ToolRow {
    id: &'static str,
    name: &'static str,
    desc: &'static str,
    mark: &'static str,
    accent: u32,
}

const TOOLS: [ToolRow; 6] = [
    ToolRow {
        id: "slack",
        name: "Slack",
        desc: "Ask your agents from any channel and get their reports there.",
        mark: "S",
        accent: 0xe01e5a,
    },
    ToolRow {
        id: "notion",
        name: "Notion",
        desc: "Search pages while you chat and save answers as docs.",
        mark: "N",
        accent: 0x171717,
    },
    ToolRow {
        id: "google-drive",
        name: "Google Drive",
        desc: "Pick files from Drive and let agents read them for context.",
        mark: "D",
        accent: 0x1fa463,
    },
    ToolRow {
        id: "hubspot",
        name: "HubSpot",
        desc: "Look up contacts and deals, and log what agents find.",
        mark: "H",
        accent: 0xff7a59,
    },
    ToolRow {
        id: "linear",
        name: "Linear",
        desc: "Turn requests from chat into issues and follow them to release.",
        mark: "L",
        accent: 0x5e6ad2,
    },
    ToolRow {
        id: "google-calendar",
        name: "Google Calendar",
        desc: "Schedule agent runs and prepare briefs before meetings.",
        mark: "C",
        accent: 0x4285f4,
    },
];

struct AgentTemplate {
    id: &'static str,
    name: &'static str,
    text: &'static str,
    meta: &'static str,
    icon: &'static str,
}

const TEMPLATES: [AgentTemplate; 3] = [
    AgentTemplate {
        id: "weekly-report",
        name: "Weekly report",
        text: "Pulls numbers and updates from your tools into a short Monday summary.",
        meta: "Every Monday",
        icon: "icons/file-text.svg",
    },
    AgentTemplate {
        id: "lead-research",
        name: "Lead research",
        text: "Researches new sign-ups and adds company notes to your CRM.",
        meta: "On new leads",
        icon: "icons/search.svg",
    },
    AgentTemplate {
        id: "support-triage",
        name: "Support triage",
        text: "Sorts incoming requests, drafts replies and flags anything urgent.",
        meta: "On new tickets",
        icon: "icons/inbox.svg",
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StepStatus {
    Done,
    Skipped,
}

struct WizardState {
    initialized: bool,
    step: usize, // 0..=4 (4 = done)
    statuses: [Option<StepStatus>; 4],
    workspace: SharedString,
    slug: SharedString,
    team_size: SharedString,
    tools: HashSet<&'static str>,
    invites: Vec<SharedString>,
    role: SharedString,
    template: &'static str,
    toast: Option<SharedString>,
}

impl Default for WizardState {
    fn default() -> Self {
        let mut tools = HashSet::new();
        tools.insert("slack");
        Self {
            initialized: false,
            step: 1,
            statuses: [Some(StepStatus::Done), None, None, None],
            workspace: "Acme".into(),
            slug: "acme".into(),
            team_size: "2-10".into(),
            tools,
            invites: vec!["jamie@acme.com".into()],
            role: "Member".into(),
            template: "weekly-report",
            toast: None,
        }
    }
}

fn hex_color(rgb: u32) -> gpui_kit::Hsla {
    gpui_kit::Rgba {
        r: ((rgb >> 16) & 0xff) as f32 / 255.,
        g: ((rgb >> 8) & 0xff) as f32 / 255.,
        b: (rgb & 0xff) as f32 / 255.,
        a: 1.,
    }
    .into()
}

/// First-run workspace onboarding screen (`onboarding`).
#[derive(IntoElement)]
pub struct OnboardingScreen {
    id: ElementId,
    workspace: SharedString,
    user_name: SharedString,
    default_step: usize,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    on_navigate: Option<NavCallback>,
}

impl OnboardingScreen {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            workspace: "Acme".into(),
            user_name: "Alex Morgan".into(),
            default_step: 2,
            layout: ShellLayout::Inset,
            width: None,
            height: None,
            on_navigate: None,
        }
    }

    pub fn workspace(mut self, workspace: impl Into<SharedString>) -> Self {
        self.workspace = workspace.into();
        self
    }

    pub fn user_name(mut self, name: impl Into<SharedString>) -> Self {
        self.user_name = name.into();
        self
    }

    /// 1-based initial step (`1..=5`, where `5` is the completion view).
    pub fn default_step(mut self, step: usize) -> Self {
        self.default_step = step.clamp(1, 5);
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

    pub fn on_navigate(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_navigate = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for OnboardingScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let look = ShellLook::from_theme(theme);
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| WizardState::default());

        let init_step = self.default_step.saturating_sub(1);
        let init_ws = self.workspace.clone();
        state.update(cx, |st, _| {
            if !st.initialized {
                st.initialized = true;
                st.step = init_step;
                st.workspace = init_ws.clone();
                st.slug = init_ws
                    .to_lowercase()
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                    .collect::<String>()
                    .trim_matches('-')
                    .to_owned()
                    .into();
                st.statuses = [None, None, None, None];
                for s in st.statuses.iter_mut().take(init_step.min(4)) {
                    *s = Some(StepStatus::Done);
                }
            }
        });

        let snap = state.read(cx);
        let step = snap.step;
        let statuses = snap.statuses;
        let ws = snap.workspace.clone();
        let slug = snap.slug.clone();
        let team_size = snap.team_size.clone();
        let tools = snap.tools.clone();
        let invites = snap.invites.clone();
        let role = snap.role.clone();
        let template = snap.template;
        let toast = snap.toast.clone();

        let first_name = self
            .user_name
            .split_whitespace()
            .next()
            .unwrap_or("Alex")
            .to_owned();
        let done_count = statuses
            .iter()
            .filter(|s| matches!(s, Some(StepStatus::Done)))
            .count();
        let is_finished = step >= 4;
        let tpl = TEMPLATES
            .iter()
            .find(|t| t.id == template)
            .unwrap_or(&TEMPLATES[0]);

        let step_summary = |idx: usize| -> String {
            match idx {
                0 => {
                    let size_lbl = if team_size.as_ref() == "1" {
                        "Just you".to_owned()
                    } else {
                        format!("{team_size} people")
                    };
                    format!("{ws} · {size_lbl}")
                }
                1 => match tools.len() {
                    0 => "No tools yet".to_owned(),
                    1 => "1 tool connected".to_owned(),
                    n => format!("{n} tools connected"),
                },
                2 => match invites.len() {
                    0 => "Just you for now".to_owned(),
                    1 => "1 invite sent".to_owned(),
                    n => format!("{n} invites sent"),
                },
                _ => tpl.name.to_owned(),
            }
        };

        // Top breadcrumb header
        let top_bar = div()
            .h(px(48.))
            .flex_none()
            .px(px(20.))
            .bg(look.panel)
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(13.))
            .child(div().text_color(look.muted).child("Home"))
            .child(div().text_color(look.faint).child("/"))
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .child("Getting started"),
            );

        // Left aside: greeting + progress + checklist + help card
        let st_check = state.clone();
        let checklist_rows = STEPS.iter().enumerate().map(|(idx, meta)| {
            let st_item = st_check.clone();
            let item_state = match statuses[idx] {
                Some(StepStatus::Done) => "done",
                Some(StepStatus::Skipped) => "skipped",
                None if idx == step => "current",
                None => "todo",
            };
            let sub_text = match item_state {
                "done" => step_summary(idx),
                "skipped" => "Skipped – pick it up anytime".to_owned(),
                "current" => "In progress".to_owned(),
                _ => meta.time.to_owned(),
            };
            div()
                .id((SharedString::from(format!("{id_str}-chk")), idx))
                .w_full()
                .p(px(8.))
                .rounded(px(9.))
                .when(idx == step, |s| s.bg(look.hover))
                .hover(|s| s.bg(look.hover))
                .cursor(CursorStyle::PointingHand)
                .flex()
                .items_start()
                .gap(px(10.))
                .on_click(move |_, _, cx| {
                    st_item.update(cx, |s, cx| {
                        s.step = idx;
                        cx.notify();
                    });
                })
                .child(
                    div()
                        .mt(px(1.))
                        .size(px(16.))
                        .flex_none()
                        .rounded(px(999.))
                        .when(item_state == "done", |s| {
                            s.bg(look.chip).child(
                                svg()
                                    .path("icons/check.svg")
                                    .size(px(11.))
                                    .text_color(look.ink),
                            )
                        })
                        .when(item_state == "current", |s| {
                            s.border_1().border_color(look.ink)
                        })
                        .when(item_state == "todo" || item_state == "skipped", |s| {
                            s.border_1().border_color(look.line_strong)
                        })
                        .when(item_state == "skipped", |s| {
                            s.child(div().w(px(6.)).h(px(1.5)).rounded(px(1.)).bg(look.faint))
                        })
                        .flex()
                        .items_center()
                        .justify_center(),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .font_weight(if item_state == "todo" {
                                    FontWeight::NORMAL
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .text_color(match item_state {
                                    "done" => look.muted,
                                    "todo" => look.text,
                                    _ => look.ink,
                                })
                                .child(meta.title),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .text_color(if item_state == "todo" {
                                    look.faint
                                } else {
                                    look.muted
                                })
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(sub_text),
                        ),
                )
        });

        let st_help = state.clone();
        let aside = div()
            .w(px(248.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.muted)
                            .child(if is_finished {
                                "All set"
                            } else {
                                "Getting started"
                            }),
                    )
                    .child(
                        div()
                            .mt(px(6.))
                            .text_size(px(20.))
                            .line_height(px(26.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(format!("Welcome to {ws}, {first_name}")),
                    )
                    .child(
                        div()
                            .mt(px(4.))
                            .text_size(px(13.))
                            .line_height(px(19.))
                            .text_color(look.muted)
                            .child(if is_finished {
                                "Your workspace is ready."
                            } else {
                                "A few quick steps – about two minutes."
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .px(px(8.))
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(
                                div()
                                    .w_full()
                                    .h(px(3.))
                                    .rounded(px(999.))
                                    .bg(look.chip)
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative(done_count as f32 / STEPS.len() as f32))
                                            .rounded(px(999.))
                                            .bg(look.ink),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(look.muted)
                                    .child(format!("{done_count} of {} done", STEPS.len())),
                            ),
                    )
                    .child(div().flex().flex_col().gap(px(1.)).children(checklist_rows)),
            )
            .child(
                div()
                    .id(SharedString::from(format!("{id_str}-help")))
                    .p(px(8.))
                    .rounded(px(12.))
                    .hover(|s| s.bg(look.hover))
                    .cursor(CursorStyle::PointingHand)
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .on_click(move |_, _, cx| {
                        st_help.update(cx, |s, cx| {
                            s.toast = Some("We'll email you a link to book the call".into());
                            cx.notify();
                        });
                    })
                    .child(
                        div()
                            .size(px(28.))
                            .flex_none()
                            .rounded(px(8.))
                            .bg(look.chip)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                svg()
                                    .path("icons/calendar.svg")
                                    .size(px(15.))
                                    .text_color(look.text),
                            ),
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
                                    .child("Need a hand?"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(look.muted)
                                    .child("Book a free 15-minute setup call"),
                            ),
                    ),
            );

        // Main card body per step
        let card: AnyElement = if is_finished {
            let st_restart = state.clone();
            let on_nav = self.on_navigate.clone();
            let next_links = [
                (
                    format!("Say hello to your {} agent", tpl.name),
                    "Open a chat and give it its first task.".to_owned(),
                    "icons/message-square.svg",
                    "Chat",
                ),
                (
                    if tools.is_empty() {
                        "Connect your first tool".to_owned()
                    } else {
                        "Connect more tools".to_owned()
                    },
                    if tools.is_empty() {
                        "Agents get far more useful with your data.".to_owned()
                    } else {
                        format!(
                            "{} connected – add the rest when you need them.",
                            tools.len()
                        )
                    },
                    "icons/plug.svg",
                    "Integrations",
                ),
                (
                    "See how your workspace is doing".to_owned(),
                    "Usage, agent runs and time saved.".to_owned(),
                    "icons/chart-bar.svg",
                    "Analytics",
                ),
            ];
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .size(px(36.))
                        .mb(px(16.))
                        .rounded(px(999.))
                        .bg(look.success)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            svg()
                                .path("icons/check.svg")
                                .size(px(18.))
                                .text_color(look.on_ink),
                        ),
                )
                .child(
                    div()
                        .text_size(px(22.))
                        .line_height(px(30.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.strong)
                        .child(format!("{ws} is ready")),
                )
                .child(
                    div()
                        .mt(px(4.))
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .text_color(look.muted)
                        .child(format!(
                            "Your {} agent is set up and waiting for its first task.",
                            tpl.name
                        )),
                )
                .child(
                    div()
                        .mt(px(20.))
                        .py(px(4.))
                        .rounded(px(12.))
                        .bg(look.card)
                        .shadow(look.card_shadow.clone())
                        .flex()
                        .flex_col()
                        .children(next_links.into_iter().enumerate().map(
                            |(idx, (lbl, desc, icon, target))| {
                                let nav = on_nav.clone();
                                div()
                                    .id((SharedString::from(format!("{id_str}-next")), idx))
                                    .min_h(px(56.))
                                    .px(px(14.))
                                    .py(px(8.))
                                    .when(idx > 0, |s| s.border_t_1().border_color(look.line_soft))
                                    .hover(|s| s.bg(look.hover))
                                    .cursor(CursorStyle::PointingHand)
                                    .flex()
                                    .items_center()
                                    .gap(px(12.))
                                    .when_some(nav, |el, cb| {
                                        el.on_click(move |_, w, cx| cb(target, w, cx))
                                    })
                                    .child(
                                        div()
                                            .size(px(28.))
                                            .flex_none()
                                            .rounded(px(8.))
                                            .bg(look.chip)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                svg().path(icon).size(px(16.)).text_color(look.ink),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_size(px(13.))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(look.ink)
                                                    .child(lbl),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.5))
                                                    .text_color(look.muted)
                                                    .child(desc),
                                            ),
                                    )
                                    .child(
                                        svg()
                                            .path("icons/arrow-right.svg")
                                            .size(px(14.))
                                            .text_color(look.faint),
                                    )
                            },
                        )),
                )
                .child(
                    div()
                        .mt(px(24.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .id(SharedString::from(format!("{id_str}-restart")))
                                .text_size(px(13.))
                                .text_color(look.muted)
                                .hover(|s| s.text_color(look.ink))
                                .cursor(CursorStyle::PointingHand)
                                .on_click(move |_, _, cx| {
                                    st_restart.update(cx, |s, cx| {
                                        s.step = 0;
                                        s.statuses = [None, None, None, None];
                                        cx.notify();
                                    });
                                })
                                .child("Start over"),
                        )
                        .child(
                            Button::new(SharedString::from(format!("{id_str}-open-chat")))
                                .size(ButtonSize::Sm)
                                .label("Open chat"),
                        ),
                )
                .into_any_element()
        } else {
            let meta = &STEPS[step];
            let step_body: AnyElement = match step {
                0 => {
                    let st_size = state.clone();
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(20.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(7.))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child("Workspace name"),
                                )
                                .child(
                                    div()
                                        .h(px(38.))
                                        .px(px(12.))
                                        .rounded(px(9.))
                                        .bg(look.card)
                                        .shadow(look.card_shadow.clone())
                                        .flex()
                                        .items_center()
                                        .text_size(px(13.5))
                                        .text_color(look.ink)
                                        .child(ws.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(7.))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child("Workspace URL"),
                                )
                                .child(
                                    div()
                                        .h(px(38.))
                                        .rounded(px(9.))
                                        .bg(look.card)
                                        .shadow(look.card_shadow.clone())
                                        .overflow_hidden()
                                        .flex()
                                        .items_center()
                                        .child(
                                            div()
                                                .h_full()
                                                .px(px(11.))
                                                .bg(look.frame)
                                                .border_r_1()
                                                .border_color(look.line)
                                                .flex()
                                                .items_center()
                                                .text_size(px(13.))
                                                .text_color(look.muted)
                                                .child("app.workspace.ai/"),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .px(px(11.))
                                                .text_size(px(13.))
                                                .text_color(look.ink)
                                                .child(slug.clone()),
                                        ),
                                )
                                .child(div().text_size(px(12.5)).text_color(look.muted).child(
                                    format!("Your team signs in at app.workspace.ai/{slug}"),
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(7.))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child("How many people will use it?"),
                                )
                                .child(
                                    SegmentedControl::new(SharedString::from(format!(
                                        "{id_str}-size"
                                    )))
                                    .options([
                                        SegmentOption::new("1", "Just me"),
                                        SegmentOption::new("2-10", "2–10"),
                                        SegmentOption::new("11-50", "11–50"),
                                        SegmentOption::new("51-200", "51–200"),
                                        SegmentOption::new("200+", "200+"),
                                    ])
                                    .value(team_size.clone())
                                    .full_width(true)
                                    .on_change(
                                        move |v: &str, _, cx| {
                                            let v = SharedString::from(v.to_owned());
                                            st_size.update(cx, |s, cx| {
                                                s.team_size = v.clone();
                                                cx.notify();
                                            });
                                        },
                                    ),
                                ),
                        )
                        .into_any_element()
                }
                1 => {
                    let st_tools = state.clone();
                    div()
                        .py(px(4.))
                        .rounded(px(12.))
                        .bg(look.card)
                        .shadow(look.card_shadow.clone())
                        .flex()
                        .flex_col()
                        .children(TOOLS.iter().enumerate().map(|(idx, t)| {
                            let on = tools.contains(t.id);
                            let tid = t.id;
                            let st_t = st_tools.clone();
                            div()
                                .min_h(px(56.))
                                .px(px(14.))
                                .when(idx > 0, |s| s.border_t_1().border_color(look.line_soft))
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .size(px(28.))
                                        .flex_none()
                                        .rounded(px(8.))
                                        .bg(hex_color(0xffffff))
                                        .border_1()
                                        .border_color(look.line)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(hex_color(t.accent))
                                        .child(t.mark),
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
                                                .flex()
                                                .items_center()
                                                .gap(px(8.))
                                                .child(
                                                    div()
                                                        .text_size(px(13.))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(look.ink)
                                                        .child(t.name),
                                                )
                                                .when(on, |el| {
                                                    el.child(
                                                        div()
                                                            .px(px(7.))
                                                            .py(px(1.))
                                                            .rounded(px(6.))
                                                            .bg(look.success_soft)
                                                            .text_size(px(11.5))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(look.success)
                                                            .child("Connected"),
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.5))
                                                .text_color(look.muted)
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .child(t.desc),
                                        ),
                                )
                                .child(
                                    Switch::new(SharedString::from(format!(
                                        "{id_str}-tool-{}",
                                        t.id
                                    )))
                                    .checked(on)
                                    .on_change(
                                        move |checked, _, cx| {
                                            st_t.update(cx, |s, cx| {
                                                if checked {
                                                    s.tools.insert(tid);
                                                } else {
                                                    s.tools.remove(tid);
                                                }
                                                cx.notify();
                                            });
                                        },
                                    ),
                                )
                        }))
                        .into_any_element()
                }
                2 => {
                    let st_copy = state.clone();
                    let link = format!("app.workspace.ai/{slug}/join");
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(20.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(7.))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child("Email addresses"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_h(px(38.))
                                                .px(px(8.))
                                                .py(px(5.))
                                                .rounded(px(10.))
                                                .bg(look.card)
                                                .shadow(look.card_shadow.clone())
                                                .flex()
                                                .flex_wrap()
                                                .items_center()
                                                .gap(px(6.))
                                                .children(invites.iter().map(|email| {
                                                    div()
                                                        .h(px(24.))
                                                        .px(px(8.))
                                                        .rounded(px(6.))
                                                        .bg(look.chip)
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(5.))
                                                        .text_size(px(12.5))
                                                        .text_color(look.ink)
                                                        .child(email.clone())
                                                }))
                                                .child(
                                                    div()
                                                        .text_size(px(13.))
                                                        .text_color(look.faint)
                                                        .child("name@company.com"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .h(px(36.))
                                                .w(px(104.))
                                                .px(px(10.))
                                                .rounded(px(10.))
                                                .bg(look.card)
                                                .shadow(look.card_shadow.clone())
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .text_size(px(13.))
                                                .text_color(look.ink)
                                                .child(role.clone())
                                                .child(
                                                    svg()
                                                        .path("icons/chevron-down.svg")
                                                        .size(px(13.))
                                                        .text_color(look.faint),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(look.muted)
                                        .child("Separate several addresses with a comma or space."),
                                ),
                        )
                        .child(
                            div()
                                .p(px(12.))
                                .pl(px(14.))
                                .rounded(px(12.))
                                .bg(look.card)
                                .shadow(look.card_shadow.clone())
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .size(px(28.))
                                        .flex_none()
                                        .rounded(px(8.))
                                        .bg(look.chip)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            svg()
                                                .path("icons/link.svg")
                                                .size(px(15.))
                                                .text_color(look.text),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .child("Or share an invite link"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.5))
                                                .text_color(look.muted)
                                                .child(link),
                                        ),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("{id_str}-copy-link")))
                                        .variant(ButtonVariant::Secondary)
                                        .size(ButtonSize::Sm)
                                        .label("Copy link")
                                        .on_click(move |_, _, cx| {
                                            st_copy.update(cx, |s, cx| {
                                                s.toast = Some("Invite link copied".into());
                                                cx.notify();
                                            });
                                        }),
                                ),
                        )
                        .into_any_element()
                }
                _ => {
                    let st_tpl = state.clone();
                    div()
                        .flex()
                        .gap(px(12.))
                        .children(TEMPLATES.iter().enumerate().map(|(idx, t)| {
                            let selected = t.id == template;
                            let tid = t.id;
                            let st_t = st_tpl.clone();
                            div()
                                .id((SharedString::from(format!("{id_str}-tpl")), idx))
                                .flex_1()
                                .min_w_0()
                                .p(px(14.))
                                .rounded(px(12.))
                                .bg(if selected { look.card } else { look.frame })
                                .when(selected, |s| s.shadow(look.card_shadow.clone()))
                                .hover(|s| s.bg(if selected { look.card } else { look.hover }))
                                .cursor(CursorStyle::PointingHand)
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .on_click(move |_, _, cx| {
                                    st_t.update(cx, |s, cx| {
                                        s.template = tid;
                                        cx.notify();
                                    });
                                })
                                .child(
                                    div()
                                        .w_full()
                                        .mb(px(10.))
                                        .flex()
                                        .items_start()
                                        .justify_between()
                                        .child(
                                            div()
                                                .size(px(28.))
                                                .rounded(px(8.))
                                                .bg(if selected { look.chip } else { look.card })
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .child(
                                                    svg()
                                                        .path(t.icon)
                                                        .size(px(16.))
                                                        .text_color(look.ink),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .size(px(16.))
                                                .rounded(px(999.))
                                                .when(selected, |s| {
                                                    s.bg(look.ink).child(
                                                        svg()
                                                            .path("icons/check.svg")
                                                            .size(px(11.))
                                                            .text_color(look.on_ink),
                                                    )
                                                })
                                                .when(!selected, |s| {
                                                    s.border_1().border_color(look.line_strong)
                                                })
                                                .flex()
                                                .items_center()
                                                .justify_center(),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .line_height(px(18.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.ink)
                                        .child(t.name),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .line_height(px(18.))
                                        .text_color(look.muted)
                                        .child(t.text),
                                )
                                .child(
                                    div()
                                        .mt(px(10.))
                                        .text_size(px(12.))
                                        .text_color(look.faint)
                                        .child(t.meta),
                                )
                        }))
                        .into_any_element()
                }
            };

            let st_skip = state.clone();
            let st_back = state.clone();
            let st_next = state.clone();
            let primary_label = if step == 3 {
                "Create agent"
            } else if step == 2 && !invites.is_empty() {
                "Send invites"
            } else {
                "Continue"
            };

            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .mb(px(20.))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.muted)
                                .child(format!("Step {} of {}", step + 1, STEPS.len())),
                        )
                        .child(
                            div()
                                .mt(px(6.))
                                .text_size(px(22.))
                                .line_height(px(30.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.strong)
                                .child(meta.heading),
                        )
                        .child(
                            div()
                                .mt(px(4.))
                                .text_size(px(13.))
                                .line_height(px(20.))
                                .text_color(look.muted)
                                .child(meta.text),
                        ),
                )
                .child(step_body)
                .child(
                    div()
                        .mt(px(24.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .id(SharedString::from(format!("{id_str}-skip")))
                                .text_size(px(13.))
                                .text_color(look.muted)
                                .hover(|s| s.text_color(look.ink))
                                .cursor(CursorStyle::PointingHand)
                                .on_click(move |_, _, cx| {
                                    st_skip.update(cx, |s, cx| {
                                        if s.step < 4
                                            && s.statuses[s.step] != Some(StepStatus::Done)
                                        {
                                            s.statuses[s.step] = Some(StepStatus::Skipped);
                                        }
                                        s.step = (s.step + 1).min(4);
                                        cx.notify();
                                    });
                                })
                                .child("Skip for now"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .when(step > 0, |el| {
                                    el.child(
                                        Button::new(SharedString::from(format!("{id_str}-back")))
                                            .variant(ButtonVariant::Secondary)
                                            .size(ButtonSize::Sm)
                                            .label("Back")
                                            .on_click(move |_, _, cx| {
                                                st_back.update(cx, |s, cx| {
                                                    s.step = s.step.saturating_sub(1);
                                                    cx.notify();
                                                });
                                            }),
                                    )
                                })
                                .child(
                                    Button::new(SharedString::from(format!("{id_str}-continue")))
                                        .size(ButtonSize::Sm)
                                        .label(primary_label)
                                        .on_click(move |_, _, cx| {
                                            st_next.update(cx, |s, cx| {
                                                if s.step < 4 {
                                                    s.statuses[s.step] = Some(StepStatus::Done);
                                                    s.step += 1;
                                                }
                                                cx.notify();
                                            });
                                        }),
                                ),
                        ),
                )
                .into_any_element()
        };

        let body = div().size_full().flex().flex_col().child(top_bar).child(
            div()
                .w_full()
                .pt(px(16.))
                .px(px(40.))
                .pb(px(64.))
                .flex()
                .justify_center()
                .items_start()
                .gap(px(64.))
                .child(aside)
                .child(div().flex_1().max_w(px(600.)).min_w_0().child(card)),
        );

        let nav = vec![
            ShellNavItem::new("Home", "icons/house.svg"),
            ShellNavItem::new("Chat", "icons/message-square.svg"),
            ShellNavItem::new("Agents", "icons/sparkles.svg"),
            ShellNavItem::new("Files", "icons/folder.svg"),
            ShellNavItem::new("Integrations", "icons/plug.svg"),
            ShellNavItem::new("Analytics", "icons/chart-bar.svg"),
        ];

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(ws)
            .active("Home")
            .nav(nav)
            .side_cards(false)
            .child(body);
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
    use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, px};
    use riff_ui::theme::{ThemeMode, set_mode};

    use super::OnboardingScreen;

    struct Host(usize);

    impl Render for Host {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            OnboardingScreen::new("onb-test")
                .default_step(self.0)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_onboarding_steps_light_and_dark(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| set_mode(mode, cx));
            for step in [1, 2, 4, 5] {
                let (_, vcx) = cx.add_window_view(|_, _| Host(step));
                vcx.refresh().unwrap();
            }
        }
    }
}
