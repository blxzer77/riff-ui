//! riff-uiux `Settings / Models`: workspace default chat & image models,
//! region-grouped provider catalog with per-model role gating & enable
//! switches, custom endpoints, and BYOK API keys.

use std::collections::HashSet;
use std::time::Duration;

use gpui_kit::{
    App, ElementId, FontWeight, IntoElement, ParentElement as _, Pixels, RenderOnce, SharedString,
    Styled as _, Window, div, px, svg,
};
use riff_ui::button::{Button, ButtonSize, ButtonVariant};
use riff_ui::empty_state::EmptyState;
use riff_ui::switch::Switch;
use riff_ui::theme::RiffTheme;

use crate::app_shell::style::ShellLook;
use crate::app_shell::{ShellLayout, ShellUser};
use crate::settings_layout::{
    SettingsCard, SettingsPage, SettingsRow, SettingsSectionHead, settings_shell,
};

struct ModelItem {
    id: &'static str,
    name: &'static str,
    provider: &'static str,
    region: &'static str,
    access: &'static str,
    note: &'static str,
}

const MODELS: [ModelItem; 5] = [
    ModelItem {
        id: "claude-sonnet-4",
        name: "Claude Sonnet 4",
        provider: "Anthropic",
        region: "EU · Frankfurt",
        access: "Everyone",
        note: "Balanced coding, writing and analysis",
    },
    ModelItem {
        id: "claude-opus-4",
        name: "Claude Opus 4",
        provider: "Anthropic",
        region: "EU · Frankfurt",
        access: "Admins & Pro",
        note: "Deepest reasoning for complex tasks",
    },
    ModelItem {
        id: "gpt-4o",
        name: "GPT-4o",
        provider: "OpenAI",
        region: "EU · Ireland",
        access: "Everyone",
        note: "Fast multimodal assistant model",
    },
    ModelItem {
        id: "gemini-2-5-pro",
        name: "Gemini 2.5 Pro",
        provider: "Google",
        region: "EU · Belgium",
        access: "Everyone",
        note: "Long-context documents and research",
    },
    ModelItem {
        id: "mistral-large",
        name: "Mistral Large",
        provider: "Mistral",
        region: "EU · Paris",
        access: "Everyone",
        note: "European sovereign general model",
    },
];

struct ModelsState {
    enabled: HashSet<&'static str>,
}

impl Default for ModelsState {
    fn default() -> Self {
        let mut enabled = HashSet::new();
        for m in &MODELS {
            enabled.insert(m.id);
        }
        Self { enabled }
    }
}

/// Workspace Models settings screen (`settings-models`).
#[derive(IntoElement)]
pub struct SettingsModelsScreen {
    id: ElementId,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl SettingsModelsScreen {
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

impl RenderOnce for SettingsModelsScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| ModelsState::default());
        let enabled = state.read(cx).enabled.clone();

        let picker = |label: &'static str| {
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
                .justify_between()
                .child(div().text_size(px(13.)).text_color(look.ink).child(label))
                .child(
                    svg()
                        .path("icons/chevron-down.svg")
                        .size(px(13.))
                        .text_color(look.faint),
                )
        };

        let defaults_card = SettingsCard::new()
            .row(
                SettingsRow::new("Chat model")
                    .note("Used when members start a new chat")
                    .control(picker("Auto")),
            )
            .row(
                SettingsRow::new("Image model")
                    .note("Used when someone asks for a picture")
                    .control(picker("GPT Image 1")),
            );

        let catalog_section = if self.empty {
            div()
                .mt(px(12.))
                .child(
                    EmptyState::new("No models yet")
                        .text("Models from your providers show up here, each with who may use it."),
                )
                .into_any_element()
        } else {
            let mut card = SettingsCard::new();
            for m in &MODELS {
                let on = enabled.contains(m.id);
                let mid = m.id;
                let st_m = state.clone();
                card = card.row(
                    div()
                        .min_h(px(60.))
                        .py(px(10.))
                        .pl(px(16.))
                        .pr(px(12.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.strong)
                                                .child(m.name),
                                        )
                                        .child(
                                            div()
                                                .px(px(6.))
                                                .py(px(1.))
                                                .rounded(px(5.))
                                                .bg(look.frame)
                                                .text_size(px(11.))
                                                .text_color(look.muted)
                                                .child(m.provider),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .text_color(look.faint)
                                                .child(m.region),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(look.muted)
                                        .child(m.note),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .px(px(8.))
                                        .py(px(3.))
                                        .rounded(px(6.))
                                        .bg(look.frame)
                                        .text_size(px(11.5))
                                        .text_color(look.text)
                                        .child(m.access),
                                )
                                .child(
                                    Switch::new(SharedString::from(format!(
                                        "{id_str}-mod-{}",
                                        m.id
                                    )))
                                    .checked(on)
                                    .on_change(
                                        move |v, _, cx| {
                                            st_m.update(cx, |s, cx| {
                                                if v {
                                                    s.enabled.insert(mid);
                                                } else {
                                                    s.enabled.remove(mid);
                                                }
                                                cx.notify();
                                            });
                                        },
                                    ),
                                ),
                        ),
                );
            }
            card.into_any_element()
        };

        let keys_section = if self.empty {
            div()
                .mt(px(12.))
                .child(
                    EmptyState::new("No API keys")
                        .text("Usage runs on your plan until you add a provider's key."),
                )
                .into_any_element()
        } else {
            SettingsCard::new()
                .row(
                    SettingsRow::new("Anthropic")
                        .note("sk-ant-••••••••4a9f · Added Mar 12")
                        .control(
                            Button::new(SharedString::from(format!("{id_str}-k1")))
                                .variant(ButtonVariant::Secondary)
                                .size(ButtonSize::Sm)
                                .label("Remove"),
                        ),
                )
                .into_any_element()
        };

        let page = SettingsPage::new("Models")
            .subtitle("Control which models your workspace can use and where they run.")
            .child(SettingsSectionHead::new("Defaults"))
            .child(defaults_card)
            .child(
                div()
                    .mt(px(32.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.strong)
                                    .child("Available models"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(look.muted)
                                    .child("Hosted in the EU with zero data retention."),
                            ),
                    )
                    .child(
                        Button::new(SharedString::from(format!("{id_str}-custom")))
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Sm)
                            .label("Add custom model"),
                    ),
            )
            .child(catalog_section)
            .child(
                SettingsSectionHead::new("API keys").description(
                    "Bring your own key and that provider bills you directly – its usage no longer counts toward your plan.",
                ),
            )
            .child(keys_section);

        let mut shell = settings_shell(
            SharedString::from(format!("{id_str}-shell")),
            "Models",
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

    use super::SettingsModelsScreen;

    struct Host(bool);
    impl Render for Host {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            SettingsModelsScreen::new("sm-test")
                .empty(self.0)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_settings_models_light_and_dark(cx: &mut TestAppContext) {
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
