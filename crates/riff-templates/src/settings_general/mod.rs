//! riff-uiux `Settings / General`: workspace icon, name & URL rows, company
//! context textarea with token counter, and delete-workspace danger zone.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ElementId, FontWeight, IntoElement, ParentElement as _, Pixels, RenderOnce, SharedString,
    Styled as _, Window, div, px,
};
use riff_ui::button::{Button, ButtonSize, ButtonVariant};
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::app_shell::style::ShellLook;
use crate::app_shell::{ShellLayout, ShellUser};
use crate::settings_layout::{
    SettingsCard, SettingsDangerButton, SettingsIconTile, SettingsPage, SettingsRow,
    SettingsSectionHead, settings_field_skeleton, settings_shell,
};

#[derive(Default)]
struct GeneralState {
    confirm_delete: bool,
    toast: Option<SharedString>,
}

/// Workspace General settings screen (`settings-general`).
#[derive(IntoElement)]
pub struct SettingsGeneralScreen {
    id: ElementId,
    workspace_name: SharedString,
    workspace_slug: SharedString,
    context: SharedString,
    loading: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl SettingsGeneralScreen {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            workspace_name: "Acme".into(),
            workspace_slug: "acme".into(),
            context: "".into(),
            loading: false,
            layout: ShellLayout::Inset,
            width: None,
            height: None,
            freeze: None,
        }
    }

    pub fn workspace_name(mut self, name: impl Into<SharedString>) -> Self {
        self.workspace_name = name.into();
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

impl RenderOnce for SettingsGeneralScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| GeneralState::default());
        let snap = state.read(cx);
        let confirm = snap.confirm_delete;
        let toast = snap.toast.clone();

        let initial = self
            .workspace_name
            .trim()
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "?".to_owned());

        let field_box = |text: SharedString, prefix: Option<&'static str>| {
            div()
                .w(px(260.))
                .h(px(32.))
                .rounded(px(8.))
                .bg(look.card)
                .border_1()
                .border_color(look.line_strong)
                .overflow_hidden()
                .flex()
                .items_center()
                .when_some(prefix, |el, pre| {
                    el.child(
                        div()
                            .h_full()
                            .px(px(9.))
                            .bg(look.frame)
                            .border_r_1()
                            .border_color(look.line)
                            .flex()
                            .items_center()
                            .text_size(px(12.5))
                            .text_color(look.muted)
                            .child(pre),
                    )
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .px(px(10.))
                        .text_size(px(13.))
                        .text_color(look.ink)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(text),
                )
        };

        let top_card = if self.loading {
            let mut icon_sk = Skeleton::new()
                .width(px(36.))
                .height(px(36.))
                .radius(px(10.));
            if let Some(at) = self.freeze {
                icon_sk = icon_sk.freeze_motion_at(at);
            }
            SettingsCard::first()
                .row(
                    SettingsRow::new("Workspace icon")
                        .note("Square, PNG or JPEG, up to 512 KB")
                        .control(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(icon_sk)
                                .child(
                                    Button::new(SharedString::from(format!("{id_str}-up-sk")))
                                        .variant(ButtonVariant::Secondary)
                                        .size(ButtonSize::Sm)
                                        .label("Upload")
                                        .disabled(true),
                                ),
                        ),
                )
                .row(
                    SettingsRow::new("Workspace name")
                        .note("Shown in the sidebar and in invites")
                        .control(settings_field_skeleton(self.freeze)),
                )
                .row(
                    SettingsRow::new("Workspace URL")
                        .note("Changing it breaks links people have saved")
                        .control(settings_field_skeleton(self.freeze)),
                )
        } else {
            let st_up = state.clone();
            SettingsCard::first()
                .row(
                    SettingsRow::new("Workspace icon")
                        .note("Square, PNG or JPEG, up to 512 KB")
                        .control(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(SettingsIconTile::new(initial))
                                .child(
                                    Button::new(SharedString::from(format!("{id_str}-up")))
                                        .variant(ButtonVariant::Secondary)
                                        .size(ButtonSize::Sm)
                                        .label("Upload")
                                        .on_click(move |_, _, cx| {
                                            st_up.update(cx, |s, cx| {
                                                s.toast = Some("Icon updated".into());
                                                cx.notify();
                                            });
                                        }),
                                ),
                        ),
                )
                .row(
                    SettingsRow::new("Workspace name")
                        .note("Shown in the sidebar and in invites")
                        .control(field_box(self.workspace_name.clone(), None)),
                )
                .row(
                    SettingsRow::new("Workspace URL")
                        .note("Changing it breaks links people have saved")
                        .control(field_box(
                            self.workspace_slug.clone(),
                            Some("app.workspace.ai/"),
                        )),
                )
        };

        let context_box = if self.loading {
            let mut l1 = Skeleton::new()
                .width(px(420.))
                .height(px(10.))
                .radius(px(5.));
            let mut l2 = Skeleton::new()
                .width(px(280.))
                .height(px(10.))
                .radius(px(5.));
            if let Some(at) = self.freeze {
                l1 = l1.freeze_motion_at(at);
                l2 = l2.freeze_motion_at(at);
            }
            div()
                .mt(px(12.))
                .w_full()
                .min_h(px(104.))
                .p(px(12.))
                .rounded(px(10.))
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(l1)
                .child(l2)
        } else {
            let text = if self.context.is_empty() {
                "E.g. We build design tools for small teams, sell B2B in Europe and write in plain English."
            } else {
                self.context.as_ref()
            };
            let count = self.context.len();
            div()
                .mt(px(12.))
                .w_full()
                .min_h(px(104.))
                .p(px(12.))
                .rounded(px(10.))
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .flex()
                .flex_col()
                .justify_between()
                .gap(px(16.))
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .text_color(if self.context.is_empty() {
                            look.faint
                        } else {
                            look.ink
                        })
                        .child(text.to_owned()),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .justify_end()
                        .text_size(px(11.5))
                        .text_color(look.faint)
                        .child(format!("{count} / 2,000")),
                )
        };

        let st_del = state.clone();
        let st_cancel = state.clone();
        let st_confirm = state.clone();
        let danger_card = SettingsCard::new().row(
            SettingsRow::new("Delete workspace")
                .note("Permanently removes every chat, file, agent and member from this workspace.")
                .control(if confirm {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            Button::new(SharedString::from(format!("{id_str}-del-cancel")))
                                .variant(ButtonVariant::Secondary)
                                .size(ButtonSize::Sm)
                                .label("Cancel")
                                .on_click(move |_, _, cx| {
                                    st_cancel.update(cx, |s, cx| {
                                        s.confirm_delete = false;
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            SettingsDangerButton::new(
                                SharedString::from(format!("{id_str}-del-confirm")),
                                "Delete for good",
                            )
                            .solid(true)
                            .on_click(move |_, _, cx| {
                                st_confirm.update(cx, |s, cx| {
                                    s.confirm_delete = false;
                                    s.toast = Some("Workspace deleted".into());
                                    cx.notify();
                                });
                            }),
                        )
                } else {
                    div().child(
                        SettingsDangerButton::new(
                            SharedString::from(format!("{id_str}-del")),
                            "Delete workspace",
                        )
                        .icon("icons/trash.svg")
                        .disabled(self.loading)
                        .on_click(move |_, _, cx| {
                            st_del.update(cx, |s, cx| {
                                s.confirm_delete = true;
                                cx.notify();
                            });
                        }),
                    )
                }),
        );

        let page = SettingsPage::new("General")
            .subtitle("Set up the basics of your workspace.")
            .child(top_card)
            .child(
                SettingsSectionHead::new("Company context")
                    .description("Tell the assistant what your company does, who your customers are and how you work."),
            )
            .child(context_box)
            .child(
                div()
                    .mt(px(36.))
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.strong)
                    .child("Danger zone"),
            )
            .child(danger_card);

        let mut shell = settings_shell(
            SharedString::from(format!("{id_str}-shell")),
            "General",
            self.workspace_name,
            ShellUser::new("Alex Morgan"),
            self.layout,
        )
        .child(page);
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

    use super::SettingsGeneralScreen;

    struct Host(bool);
    impl Render for Host {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            SettingsGeneralScreen::new("sg-test")
                .loading(self.0)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_settings_general_light_and_dark(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| set_mode(mode, cx));
            for loading in [false, true] {
                let (_, vcx) = cx.add_window_view(|_, _| Host(loading));
                vcx.refresh().unwrap();
            }
        }
    }
}
