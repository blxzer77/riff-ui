//! riff-uiux `Settings / Privacy`: data & cookies toggles, product emails,
//! active sessions list, shared chats list, and export / delete-all-chats
//! danger zone.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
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
    SettingsCard, SettingsDangerButton, SettingsPage, SettingsRow, SettingsSectionHead,
    settings_shell, settings_switch_skeleton,
};

struct PrivacyState {
    improve_model: bool,
    product_emails: bool,
    exported: bool,
    confirm_delete: bool,
    toast: Option<SharedString>,
}

impl Default for PrivacyState {
    fn default() -> Self {
        Self {
            improve_model: false,
            product_emails: true,
            exported: false,
            confirm_delete: false,
            toast: None,
        }
    }
}

/// Privacy settings screen (`settings-privacy`).
#[derive(IntoElement)]
pub struct SettingsPrivacyScreen {
    id: ElementId,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl SettingsPrivacyScreen {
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

impl RenderOnce for SettingsPrivacyScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| PrivacyState::default());
        let snap = state.read(cx);
        let improve_model = snap.improve_model;
        let product_emails = snap.product_emails;
        let exported = snap.exported;
        let confirm_delete = snap.confirm_delete;
        let toast = snap.toast.clone();

        let st_imp = state.clone();
        let data_card = if self.loading {
            SettingsCard::new().row(
                SettingsRow::new("Improve the model for everyone")
                    .note("Allow your chats to be used to train future models")
                    .control(settings_switch_skeleton(self.freeze)),
            )
        } else {
            SettingsCard::new()
                .row(
                    SettingsRow::new("Improve the model for everyone")
                        .note("Off by default for workspaces – your chats stay private")
                        .control(
                            Switch::new(SharedString::from(format!("{id_str}-imp")))
                                .checked(improve_model)
                                .on_change(move |v, _, cx| {
                                    st_imp.update(cx, |s, cx| {
                                        s.improve_model = v;
                                        cx.notify();
                                    });
                                }),
                        ),
                )
                .row(
                    SettingsRow::new("Cookies on this browser")
                        .note("Choose which cookies this device may keep")
                        .control(
                            div()
                                .px(px(8.))
                                .py(px(3.))
                                .rounded(px(6.))
                                .bg(look.frame)
                                .text_size(px(12.))
                                .text_color(look.muted)
                                .child("Essential only"),
                        ),
                )
        };

        let st_mail = state.clone();
        let emails_card = SettingsCard::new().row(
            SettingsRow::new("Product updates")
                .note("Occasional notes about new features and releases")
                .control(
                    Switch::new(SharedString::from(format!("{id_str}-mail")))
                        .checked(product_emails)
                        .on_change(move |v, _, cx| {
                            st_mail.update(cx, |s, cx| {
                                s.product_emails = v;
                                cx.notify();
                            });
                        }),
                ),
        );

        let sessions = [
            ("MacBook Pro · Chrome", "Vienna, AT · Active now", true),
            ("iPhone 16 · iOS App", "Vienna, AT · 2 hours ago", false),
            ("Workstation · Firefox", "Berlin, DE · 4 days ago", false),
        ];
        let mut sessions_card = SettingsCard::new();
        for (idx, (dev, meta, current)) in sessions.iter().enumerate() {
            sessions_card = sessions_card.row(
                div()
                    .min_h(px(56.))
                    .py(px(10.))
                    .pl(px(16.))
                    .pr(px(12.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(
                                div()
                                    .size(px(32.))
                                    .rounded(px(8.))
                                    .bg(look.frame)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        svg()
                                            .path(if idx == 1 {
                                                "icons/smartphone.svg"
                                            } else {
                                                "icons/laptop.svg"
                                            })
                                            .size(px(15.))
                                            .text_color(look.muted),
                                    ),
                            )
                            .child(
                                div()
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
                                                    .child(*dev),
                                            )
                                            .when(*current, |el| {
                                                el.child(
                                                    div()
                                                        .px(px(6.))
                                                        .py(px(1.))
                                                        .rounded(px(5.))
                                                        .bg(look.success_soft)
                                                        .text_size(px(11.))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(look.success)
                                                        .child("This device"),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(look.muted)
                                            .child(*meta),
                                    ),
                            ),
                    )
                    .when(!*current, |el| {
                        el.child(
                            Button::new((SharedString::from(format!("{id_str}-so")), idx))
                                .variant(ButtonVariant::Secondary)
                                .size(ButtonSize::Sm)
                                .label("Sign out"),
                        )
                    }),
            );
        }

        let shared_section =
            if self.empty {
                div()
                    .mt(px(12.))
                    .child(EmptyState::new("No shared chats").text(
                        "Chats you share by link show up here so you can revoke access anytime.",
                    ))
                    .into_any_element()
            } else {
                SettingsCard::new()
                    .row(
                        SettingsRow::new("Q3 launch checklist")
                            .note("Shared 3 days ago · 14 views")
                            .control(
                                Button::new(SharedString::from(format!("{id_str}-sh1")))
                                    .variant(ButtonVariant::Secondary)
                                    .size(ButtonSize::Sm)
                                    .label("Stop sharing"),
                            ),
                    )
                    .row(
                        SettingsRow::new("Competitor pricing matrix")
                            .note("Shared last week · 6 views")
                            .control(
                                Button::new(SharedString::from(format!("{id_str}-sh2")))
                                    .variant(ButtonVariant::Secondary)
                                    .size(ButtonSize::Sm)
                                    .label("Stop sharing"),
                            ),
                    )
                    .into_any_element()
            };

        let st_exp = state.clone();
        let st_del = state.clone();
        let st_cancel = state.clone();
        let st_confirm = state.clone();
        let danger_card = SettingsCard::new()
            .row(
                SettingsRow::new("Export my data")
                    .note(if exported {
                        "We're putting it together – the link arrives by email within an hour"
                    } else {
                        "Every chat and file you own, as a ZIP of Markdown and JSON"
                    })
                    .control(
                        Button::new(SharedString::from(format!("{id_str}-exp")))
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Sm)
                            .label(if exported { "Requested" } else { "Export" })
                            .disabled(exported || self.loading)
                            .on_click(move |_, _, cx| {
                                st_exp.update(cx, |s, cx| {
                                    s.exported = true;
                                    s.toast = Some("Export started – check your email".into());
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .row(
                SettingsRow::new("Delete all chats")
                    .note("Removes every chat you started, shared ones included. Files and agents stay.")
                    .control(if confirm_delete {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                Button::new(SharedString::from(format!("{id_str}-dc")))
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
                                    SharedString::from(format!("{id_str}-dfg")),
                                    "Delete for good",
                                )
                                .solid(true)
                                .on_click(move |_, _, cx| {
                                    st_confirm.update(cx, |s, cx| {
                                        s.confirm_delete = false;
                                        s.toast = Some("All chats deleted".into());
                                        cx.notify();
                                    });
                                }),
                            )
                    } else {
                        div().child(
                            SettingsDangerButton::new(
                                SharedString::from(format!("{id_str}-del")),
                                "Delete all chats",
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

        let page = SettingsPage::new("Privacy")
            .subtitle("Decide what you share and where you're signed in.")
            .child(SettingsSectionHead::new("Data and cookies"))
            .child(data_card)
            .child(SettingsSectionHead::new("Emails"))
            .child(emails_card)
            .child(SettingsSectionHead::new("Active sessions").description(
                "Devices signed in to your account. Sign out any you don't recognise.",
            ))
            .child(sessions_card)
            .child(SettingsSectionHead::new("Shared chats").description(
                "Every chat you've shared by link. Stopping a share breaks the link at once.",
            ))
            .child(shared_section)
            .child(SettingsSectionHead::new("Danger zone"))
            .child(danger_card);

        let mut shell = settings_shell(
            SharedString::from(format!("{id_str}-shell")),
            "Privacy",
            "Acme",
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

    use super::SettingsPrivacyScreen;

    struct Host(bool);
    impl Render for Host {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            SettingsPrivacyScreen::new("spv-test")
                .empty(self.0)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_settings_privacy_light_and_dark(cx: &mut TestAppContext) {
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
