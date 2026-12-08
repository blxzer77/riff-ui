//! riff-uiux `Settings / Profile`: personal profile card (avatar, first/last
//! name, role, email), time preferences (timezone, week start), personal
//! context textarea, and password section.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ElementId, FontWeight, IntoElement, ParentElement as _, Pixels, RenderOnce, SharedString,
    Styled as _, Window, div, px, svg,
};
use riff_ui::button::{Button, ButtonSize, ButtonVariant};
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::app_shell::style::ShellLook;
use crate::app_shell::{ShellLayout, ShellUser};
use crate::settings_layout::{
    SettingsCard, SettingsPage, SettingsRow, SettingsSectionHead, settings_field_skeleton,
    settings_shell,
};

#[derive(Default)]
struct ProfileState {
    toast: Option<SharedString>,
}

/// Personal Profile settings screen (`settings-profile`).
#[derive(IntoElement)]
pub struct SettingsProfileScreen {
    id: ElementId,
    first_name: SharedString,
    last_name: SharedString,
    role: SharedString,
    email: SharedString,
    timezone: SharedString,
    week_start: SharedString,
    loading: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl SettingsProfileScreen {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            first_name: "Alex".into(),
            last_name: "Morgan".into(),
            role: "Product".into(),
            email: "alex@acme.com".into(),
            timezone: "Europe/Vienna".into(),
            week_start: "Monday".into(),
            loading: false,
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

impl RenderOnce for SettingsProfileScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| ProfileState::default());
        let toast = state.read(cx).toast.clone();

        let initials = format!(
            "{}{}",
            self.first_name.chars().next().unwrap_or('A'),
            self.last_name.chars().next().unwrap_or('M')
        )
        .to_uppercase();

        let input_box = |w: f32, text: SharedString, chevron: bool, quiet: bool| {
            div()
                .w(px(w))
                .h(px(32.))
                .px(px(10.))
                .rounded(px(8.))
                .bg(if quiet { look.frame } else { look.card })
                .border_1()
                .border_color(if quiet { look.line } else { look.line_strong })
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.))
                        .text_color(if quiet { look.muted } else { look.ink })
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(text),
                )
                .when(chevron, |el| {
                    el.child(
                        svg()
                            .path("icons/chevron-down.svg")
                            .size(px(13.))
                            .text_color(look.faint),
                    )
                })
        };

        let notice = div()
            .mt(px(24.))
            .px(px(12.))
            .py(px(10.))
            .rounded(px(10.))
            .bg(look.frame)
            .border_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                svg()
                    .path("icons/info.svg")
                    .size(px(15.))
                    .text_color(look.muted),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(look.text)
                    .child("Changes to your profile apply to all of your workspaces."),
            );

        let profile_card = if self.loading {
            let mut av = Skeleton::new()
                .width(px(40.))
                .height(px(40.))
                .radius(px(999.));
            if let Some(at) = self.freeze {
                av = av.freeze_motion_at(at);
            }
            SettingsCard::new()
                .margin_top(px(16.))
                .row(
                    SettingsRow::new("Profile picture")
                        .note("PNG, JPEG or GIF, under 10 MB")
                        .control(
                            div().flex().items_center().gap(px(8.)).child(av).child(
                                Button::new(SharedString::from(format!("{id_str}-up-sk")))
                                    .variant(ButtonVariant::Secondary)
                                    .size(ButtonSize::Sm)
                                    .label("Upload")
                                    .disabled(true),
                            ),
                        ),
                )
                .row(SettingsRow::new("First name").control(settings_field_skeleton(self.freeze)))
                .row(SettingsRow::new("Last name").control(settings_field_skeleton(self.freeze)))
                .row(
                    SettingsRow::new("Role")
                        .note("Helps tailor suggestions to your work")
                        .control(settings_field_skeleton(self.freeze)),
                )
                .row(SettingsRow::new("Email").control(settings_field_skeleton(self.freeze)))
        } else {
            let st_email = state.clone();
            let email_msg = format!("We sent a link to change it to {}", self.email);
            SettingsCard::new()
                .margin_top(px(16.))
                .row(
                    SettingsRow::new("Profile picture")
                        .note("PNG, JPEG or GIF, under 10 MB")
                        .control(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .size(px(40.))
                                        .rounded(px(999.))
                                        .bg(look.accent_soft)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.accent)
                                        .child(initials),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("{id_str}-up")))
                                        .variant(ButtonVariant::Secondary)
                                        .size(ButtonSize::Sm)
                                        .label("Upload"),
                                ),
                        ),
                )
                .row(SettingsRow::new("First name").control(input_box(
                    240.,
                    self.first_name.clone(),
                    false,
                    false,
                )))
                .row(SettingsRow::new("Last name").control(input_box(
                    240.,
                    self.last_name.clone(),
                    false,
                    false,
                )))
                .row(
                    SettingsRow::new("Role")
                        .note("Helps tailor suggestions to your work")
                        .control(input_box(240., self.role.clone(), true, false)),
                )
                .row(
                    SettingsRow::new("Email").control(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(input_box(200., self.email.clone(), false, true))
                            .child(
                                Button::new(SharedString::from(format!("{id_str}-chg-email")))
                                    .variant(ButtonVariant::Secondary)
                                    .size(ButtonSize::Sm)
                                    .label("Change")
                                    .on_click(move |_, _, cx| {
                                        let m = SharedString::from(email_msg.clone());
                                        st_email.update(cx, |s, cx| {
                                            s.toast = Some(m.clone());
                                            cx.notify();
                                        });
                                    }),
                            ),
                    ),
                )
        };

        let time_card = if self.loading {
            SettingsCard::new()
                .row(SettingsRow::new("Timezone").control(settings_field_skeleton(self.freeze)))
                .row(
                    SettingsRow::new("Start week on").control(settings_field_skeleton(self.freeze)),
                )
        } else {
            SettingsCard::new()
                .row(SettingsRow::new("Timezone").control(input_box(
                    240.,
                    self.timezone.clone(),
                    true,
                    false,
                )))
                .row(SettingsRow::new("Start week on").control(input_box(
                    240.,
                    self.week_start.clone(),
                    true,
                    false,
                )))
        };

        let ctx_box = div()
            .mt(px(12.))
            .w_full()
            .min_h(px(96.))
            .p(px(12.))
            .rounded(px(10.))
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .flex()
            .flex_col()
            .justify_between()
            .child(
                div()
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(look.faint)
                    .child("E.g. I lead product at a small team, prefer short answers and write in British English."),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .justify_end()
                    .text_size(px(11.5))
                    .text_color(look.faint)
                    .child("0 / 1,500"),
            );

        let st_pw = state.clone();
        let pw_msg = format!("Check {} to change your password", self.email);
        let password_card = SettingsCard::new().margin_top(px(24.)).row(
            SettingsRow::new("Password")
                .note("Last changed 3 months ago")
                .control(
                    Button::new(SharedString::from(format!("{id_str}-pw")))
                        .variant(ButtonVariant::Secondary)
                        .size(ButtonSize::Sm)
                        .label("Change password")
                        .disabled(self.loading)
                        .on_click(move |_, _, cx| {
                            let m = SharedString::from(pw_msg.clone());
                            st_pw.update(cx, |s, cx| {
                                s.toast = Some(m.clone());
                                cx.notify();
                            });
                        }),
                ),
        );

        let page = SettingsPage::new("Profile")
            .subtitle("Manage your personal details.")
            .child(notice)
            .child(profile_card)
            .child(
                SettingsSectionHead::new("Time preferences")
                    .description("Used for reminders, schedules and reports."),
            )
            .child(time_card)
            .child(SettingsSectionHead::new("Personal context").description(
                "Describe what you do and how you work, so the assistant can adapt to you.",
            ))
            .child(ctx_box)
            .child(password_card);

        let full_name = format!("{} {}", self.first_name, self.last_name);
        let mut shell = settings_shell(
            SharedString::from(format!("{id_str}-shell")),
            "Profile",
            "Acme",
            ShellUser::new(full_name),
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

    use super::SettingsProfileScreen;

    struct Host(bool);
    impl Render for Host {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            SettingsProfileScreen::new("sp-test")
                .loading(self.0)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_settings_profile_light_and_dark(cx: &mut TestAppContext) {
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
