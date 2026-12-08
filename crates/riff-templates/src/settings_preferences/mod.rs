//! riff-uiux `Settings / Preferences`: default chat & image models, language,
//! appearance switcher, chat tools, custom instructions, and memory panel.

use std::time::Duration;

use gpui_kit::{
    App, ElementId, IntoElement, ParentElement as _, Pixels, RenderOnce, SharedString, Styled as _,
    Window, div, px, svg,
};
use riff_ui::empty_state::EmptyState;
use riff_ui::segmented_control::{SegmentOption, SegmentedControl};
use riff_ui::switch::Switch;
use riff_ui::theme::RiffTheme;

use crate::app_shell::style::ShellLook;
use crate::app_shell::{ShellLayout, ShellUser};
use crate::settings_layout::{
    SettingsCard, SettingsPage, SettingsRow, SettingsSectionHead, settings_field_skeleton,
    settings_shell, settings_switch_skeleton,
};

struct PrefState {
    appearance: SharedString,
    auto_apps: bool,
    web_search: bool,
    code_interpreter: bool,
    use_instructions: bool,
    remember_chats: bool,
}

impl Default for PrefState {
    fn default() -> Self {
        Self {
            appearance: "system".into(),
            auto_apps: true,
            web_search: true,
            code_interpreter: true,
            use_instructions: true,
            remember_chats: true,
        }
    }
}

/// Personal Preferences settings screen (`settings-preferences`).
#[derive(IntoElement)]
pub struct SettingsPreferencesScreen {
    id: ElementId,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl SettingsPreferencesScreen {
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

impl RenderOnce for SettingsPreferencesScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| PrefState::default());
        let snap = state.read(cx);
        let appearance = snap.appearance.clone();
        let auto_apps = snap.auto_apps;
        let web_search = snap.web_search;
        let code_interpreter = snap.code_interpreter;
        let use_instructions = snap.use_instructions;
        let remember_chats = snap.remember_chats;

        let select_pill = |label: &'static str, w: f32| {
            div()
                .w(px(w))
                .h(px(32.))
                .px(px(10.))
                .rounded(px(8.))
                .bg(look.card)
                .border_1()
                .border_color(look.line_strong)
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_size(px(13.)).text_color(look.ink).child(label))
                .child(
                    svg()
                        .path("icons/chevron-down.svg")
                        .size(px(13.))
                        .text_color(look.faint),
                )
        };

        let st_app = state.clone();
        let st_auto = state.clone();
        let general_card = if self.loading {
            SettingsCard::first()
                .row(
                    SettingsRow::new("Default model")
                        .note("Picked whenever you start a new chat")
                        .control(settings_field_skeleton(self.freeze)),
                )
                .row(
                    SettingsRow::new("Image model")
                        .note("Used when you ask for a picture")
                        .control(settings_field_skeleton(self.freeze)),
                )
                .row(
                    SettingsRow::new("Language")
                        .note("For menus and the assistant's answers")
                        .control(settings_field_skeleton(self.freeze)),
                )
                .row(
                    SettingsRow::new("Appearance")
                        .note("System follows your device")
                        .control(settings_field_skeleton(self.freeze)),
                )
        } else {
            SettingsCard::first()
                .row(
                    SettingsRow::new("Default model")
                        .note("Picked whenever you start a new chat")
                        .control(select_pill("Auto", 220.)),
                )
                .row(
                    SettingsRow::new("Image model")
                        .note("Used when you ask for a picture")
                        .control(select_pill("GPT Image 1", 220.)),
                )
                .row(
                    SettingsRow::new("Language")
                        .note("For menus and the assistant's answers")
                        .control(select_pill("English", 220.)),
                )
                .row(
                    SettingsRow::new("Appearance")
                        .note("System follows your device")
                        .control(
                            SegmentedControl::new(SharedString::from(format!("{id_str}-theme")))
                                .options([
                                    SegmentOption::new("light", "Light"),
                                    SegmentOption::new("dark", "Dark"),
                                    SegmentOption::new("system", "System"),
                                ])
                                .value(appearance)
                                .on_change(move |v: &str, _, cx| {
                                    let v = SharedString::from(v.to_owned());
                                    st_app.update(cx, |s, cx| {
                                        s.appearance = v.clone();
                                        cx.notify();
                                    });
                                }),
                        ),
                )
                .row(
                    SettingsRow::new("Use apps automatically")
                        .note("The chat can use connected apps without you tagging them first")
                        .control(
                            Switch::new(SharedString::from(format!("{id_str}-auto-apps")))
                                .checked(auto_apps)
                                .on_change(move |v, _, cx| {
                                    st_auto.update(cx, |s, cx| {
                                        s.auto_apps = v;
                                        cx.notify();
                                    });
                                }),
                        ),
                )
        };

        let st_web = state.clone();
        let st_code = state.clone();
        let tools_card = if self.loading {
            SettingsCard::new()
                .row(
                    SettingsRow::new("Web search")
                        .note("Look up current facts and cite sources")
                        .control(settings_switch_skeleton(self.freeze)),
                )
                .row(
                    SettingsRow::new("Code interpreter")
                        .note("Run Python to analyse tables and charts")
                        .control(settings_switch_skeleton(self.freeze)),
                )
        } else {
            SettingsCard::new()
                .row(
                    SettingsRow::new("Web search")
                        .note("Look up current facts and cite sources")
                        .control(
                            Switch::new(SharedString::from(format!("{id_str}-web")))
                                .checked(web_search)
                                .on_change(move |v, _, cx| {
                                    st_web.update(cx, |s, cx| {
                                        s.web_search = v;
                                        cx.notify();
                                    });
                                }),
                        ),
                )
                .row(
                    SettingsRow::new("Code interpreter")
                        .note("Run Python to analyse tables and charts")
                        .control(
                            Switch::new(SharedString::from(format!("{id_str}-code")))
                                .checked(code_interpreter)
                                .on_change(move |v, _, cx| {
                                    st_code.update(cx, |s, cx| {
                                        s.code_interpreter = v;
                                        cx.notify();
                                    });
                                }),
                        ),
                )
        };

        let st_inst = state.clone();
        let instructions_card = SettingsCard::new()
            .row(
                SettingsRow::new("Use my instructions")
                    .note("Turn them off for a while without losing them")
                    .control(
                        Switch::new(SharedString::from(format!("{id_str}-inst")))
                            .checked(use_instructions)
                            .on_change(move |v, _, cx| {
                                st_inst.update(cx, |s, cx| {
                                    s.use_instructions = v;
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .row(
                div()
                    .p(px(14.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(look.muted)
                            .child("Keep answers concise and lead with the takeaway. Use European date format and EUR unless asked otherwise."),
                    ),
            );

        let st_mem = state.clone();
        let memory_section = if self.empty {
            div()
                .mt(px(12.))
                .child(
                    EmptyState::new("Nothing remembered yet")
                        .text("Facts the assistant picks up from your chats will show up here."),
                )
                .into_any_element()
        } else {
            SettingsCard::new()
                .row(
                    SettingsRow::new("Remember across chats")
                        .note("What the assistant has kept from your chats. Only you can see it.")
                        .control(
                            Switch::new(SharedString::from(format!("{id_str}-mem")))
                                .checked(remember_chats)
                                .on_change(move |v, _, cx| {
                                    st_mem.update(cx, |s, cx| {
                                        s.remember_chats = v;
                                        cx.notify();
                                    });
                                }),
                        ),
                )
                .row(
                    SettingsRow::new("Prefers short bullet points for product specs")
                        .note("Saved from Q3 launch chat · 2 days ago"),
                )
                .row(
                    SettingsRow::new("Team uses Linear for issue tracking and Notion for PRDs")
                        .note("Saved from Onboarding · last week"),
                )
                .into_any_element()
        };

        let page =
            SettingsPage::new("Preferences")
                .subtitle("Choose your default models, language and personal chat tools.")
                .child(general_card)
                .child(
                    SettingsSectionHead::new("Chat tools")
                        .description("Extra tools for your own chats. Agents bring their own."),
                )
                .child(tools_card)
                .child(SettingsSectionHead::new("Custom instructions").description(
                    "Added to every message you send, so you don't have to repeat yourself.",
                ))
                .child(instructions_card)
                .child(SettingsSectionHead::new("Memory").description(
                    "What the assistant has kept from your chats. Only you can see it.",
                ))
                .child(memory_section);

        let mut shell = settings_shell(
            SharedString::from(format!("{id_str}-shell")),
            "Preferences",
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

    use super::SettingsPreferencesScreen;

    struct Host(bool);
    impl Render for Host {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            SettingsPreferencesScreen::new("spf-test")
                .empty(self.0)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_settings_preferences_light_and_dark(cx: &mut TestAppContext) {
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
