//! riff-uiux `AI Chat / Start` (`assistant-home`): centered greeting,
//! `ChatComposer` with folder & app connections, quick-prompt chips, and
//! interactive transition into a chat thread on send or chip click.

use std::time::Duration;

use gpui_kit::{
    App, CursorStyle, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, svg,
};
use riff_ui::chat_composer::{ChatComposer, default_apps, default_folders, default_models};
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellChat, ShellLayout, ShellUser, WorkAreaOptions};

struct ChipSpec {
    label: &'static str,
    icon: &'static str,
}

const CHIP_ROW_1: &[ChipSpec] = &[
    ChipSpec {
        label: "Write",
        icon: "icons/pencil.svg",
    },
    ChipSpec {
        label: "Create document",
        icon: "icons/file-text.svg",
    },
    ChipSpec {
        label: "Create presentation",
        icon: "icons/presentation.svg",
    },
    ChipSpec {
        label: "Create table",
        icon: "icons/table.svg",
    },
];

const CHIP_ROW_2: &[ChipSpec] = &[
    ChipSpec {
        label: "Generate image",
        icon: "icons/image.svg",
    },
    ChipSpec {
        label: "Deep research",
        icon: "icons/compass.svg",
    },
    ChipSpec {
        label: "Visualize data",
        icon: "icons/chart-bar.svg",
    },
];

pub(crate) fn assistant_default_chats() -> Vec<ShellChat> {
    vec![
        ShellChat::new("c-q3-messaging", "Q3 launch messaging")
            .folder("Q3 Campaign")
            .pinned(true),
        ShellChat::new("c-ad-hooks", "Ad hooks for the linen overshirt")
            .folder("Q3 Campaign")
            .unread(true),
        ShellChat::new("c-budget", "Q3 budget split by channel").folder("Q3 Campaign"),
        ShellChat::new("c-logo", "Logo usage on partner sites").folder("Brand assets"),
        ShellChat::new("c-interview", "Interview questions for designers").folder("Hiring"),
        ShellChat::new("c-pricing", "Competitor pricing comparison").folder("Research"),
        ShellChat::new("c-reviews", "Summary of last week's reviews").folder("Research"),
        ShellChat::new("c-onboarding", "Onboarding email draft"),
        ShellChat::new("c-calendar", "August content calendar"),
    ]
}

#[derive(Clone)]
struct ChatTurn {
    user: SharedString,
    paragraphs: Vec<&'static str>,
}

#[derive(Default)]
struct HomeState {
    turns: Vec<ChatTurn>,
}

fn canned_reply(prompt: &str) -> Vec<&'static str> {
    let lower = prompt.to_lowercase();
    if lower.contains("document") || lower.contains("doc") || lower.contains("write") {
        vec![
            "Here's an outline to start from – it follows your Tone-of-Voice guide:",
            "1. Summary – what this is about and why it matters now, in three sentences.",
            "2. Context – the numbers behind it, taken from Q3 Campaign.",
            "3. Proposal – what we do next, who owns it and by when.",
            "Shall I write the full draft into a new document in Q3 Campaign?",
        ]
    } else if lower.contains("research") || lower.contains("study") || lower.contains("market") {
        vec![
            "Two things stand out in your Research folder:",
            "Customers who buy twice do so within 30 days – after that, repeat orders drop by more than half.",
            "Price is rarely the reason to leave; slow delivery is named three times as often.",
            "Want a short report with sources, ready to share with the team?",
        ]
    } else if lower.contains("table") || lower.contains("data") || lower.contains("visual") {
        vec![
            "I matched your Q2 spend against results per channel:",
            "Organic brought the most revenue at no media cost, paid ads the most new customers, and email the best return per dollar.",
            "Shall I add this as a table to Q3 Campaign, with a chart for the weekly trend?",
        ]
    } else {
        vec![
            "1. Start with the problem customers name most often in reviews and support chats – it gives every idea a real reason to exist.",
            "2. Turn your strongest proof into the story: 412 orders of the Linen Overshirt last month make a good headline.",
            "3. Test two angles side by side for a week before you commit budget – desire-driven and problem–solution usually split clearly.",
            "Want me to turn one of these into a brief or a first draft?",
        ]
    }
}

/// AI Assistant start page (`assistant-home`).
#[derive(IntoElement)]
pub struct AssistantHomeScreen {
    id: ElementId,
    workspace: SharedString,
    greeting: SharedString,
    loading: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl AssistantHomeScreen {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            workspace: "Acme".into(),
            greeting: "Good afternoon! What's next on your list?".into(),
            loading: false,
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

    pub fn greeting(mut self, text: impl Into<SharedString>) -> Self {
        self.greeting = text.into();
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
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

impl RenderOnce for AssistantHomeScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| HomeState::default());
        let turns = state.read(cx).turns.clone();
        let in_chat = !turns.is_empty();

        let state_send = state.clone();
        let loading = self.loading;
        let composer = ChatComposer::new(SharedString::from(format!("{id_str}-composer")))
            .placeholder(if in_chat {
                "Reply…"
            } else {
                "Help me brainstorm ideas for…"
            })
            .models(default_models())
            .folders(default_folders())
            .apps(default_apps())
            .connected_apps(["gmail"])
            .width(px(672.))
            .on_send(move |text, _model, _, cx| {
                if loading || text.trim().is_empty() {
                    return;
                }
                let prompt = text.trim().to_owned();
                state_send.update(cx, |st, cx| {
                    st.turns.push(ChatTurn {
                        paragraphs: canned_reply(&prompt),
                        user: prompt.into(),
                    });
                    cx.notify();
                });
            });

        let body = if in_chat {
            let mut thread_col = div().w(px(672.)).mx_auto().flex().flex_col().gap(px(22.));
            for turn in turns {
                thread_col = thread_col
                    .child(
                        div().w_full().flex().justify_end().child(
                            div()
                                .max_w(px(536.))
                                .px(px(14.))
                                .py(px(9.))
                                .rounded(px(16.))
                                .bg(look.chip)
                                .text_size(px(14.))
                                .line_height(px(21.))
                                .text_color(look.ink)
                                .child(turn.user),
                        ),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .text_size(px(14.))
                            .line_height(px(22.4))
                            .text_color(look.ink)
                            .children(turn.paragraphs.into_iter().map(|p| div().child(p))),
                    );
            }
            div()
                .size_full()
                .flex()
                .flex_col()
                .justify_between()
                .px(px(24.))
                .pt(px(56.))
                .pb(px(24.))
                .child(div().flex_1().w_full().child(thread_col))
                .child(div().w_full().flex().justify_center().child(composer))
        } else {
            let chips = if self.loading {
                let rows: [&[f32]; 2] = [&[104., 92., 114., 70.], &[88., 80., 82.]];
                div()
                    .mt(px(18.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(7.))
                    .children(rows.into_iter().map(|widths| {
                        div()
                            .flex()
                            .flex_wrap()
                            .justify_center()
                            .gap(px(8.))
                            .children(widths.iter().copied().map(|w| {
                                div()
                                    .h(px(32.))
                                    .px(px(12.))
                                    .rounded(px(16.))
                                    .flex()
                                    .items_center()
                                    .gap(px(7.))
                                    .child(
                                        Skeleton::new()
                                            .width(px(15.))
                                            .height(px(15.))
                                            .radius(px(4.)),
                                    )
                                    .child(Skeleton::new().width(px(w)).height(px(8.)))
                            }))
                    }))
            } else {
                let render_row = |row_idx: usize, specs: &'static [ChipSpec]| {
                    let st_row = state.clone();
                    let id_row = id_str.clone();
                    div()
                        .flex()
                        .flex_wrap()
                        .justify_center()
                        .gap(px(8.))
                        .children(specs.iter().enumerate().map(move |(i, spec)| {
                            let st_click = st_row.clone();
                            let label = spec.label;
                            div()
                                .id((SharedString::from(format!("{id_row}-chip-{row_idx}")), i))
                                .h(px(32.))
                                .pl(px(11.))
                                .pr(px(12.))
                                .rounded(px(16.))
                                .flex()
                                .items_center()
                                .gap(px(7.))
                                .cursor(CursorStyle::PointingHand)
                                .text_size(px(12.))
                                .text_color(look.text)
                                .hover(|s| s.bg(look.hover).text_color(look.ink))
                                .on_click(move |_, _, cx| {
                                    st_click.update(cx, |st, cx| {
                                        st.turns.push(ChatTurn {
                                            user: label.into(),
                                            paragraphs: canned_reply(label),
                                        });
                                        cx.notify();
                                    });
                                })
                                .child(svg().path(spec.icon).size(px(15.)).text_color(look.text))
                                .child(label)
                        }))
                };
                div()
                    .mt(px(18.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(7.))
                    .child(render_row(0, CHIP_ROW_1))
                    .child(render_row(1, CHIP_ROW_2))
            };

            div()
                .w_full()
                .min_h_full()
                .px(px(24.))
                .py(px(64.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_size(px(28.))
                        .line_height(px(34.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .child(self.greeting),
                )
                .child(div().mt(px(30.)).child(composer))
                .child(chips)
        };

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .user(ShellUser::new("Alex Morgan"))
            .active("New chat")
            .chats(assistant_default_chats())
            .work_area(WorkAreaOptions::demo())
            .default_panel_open(false)
            .no_header()
            .child(body);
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
        loading: bool,
    }

    impl Render for Host {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            AssistantHomeScreen::new("assistant-home-test")
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_assistant_home_light_and_dark(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| set_mode(mode, cx));
            for loading in [false, true] {
                let (_view, vcx) = cx.add_window_view(|_, _| Host { loading });
                vcx.run_until_parked();
            }
        }
    }
}
