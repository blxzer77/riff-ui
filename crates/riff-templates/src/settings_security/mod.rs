//! riff-uiux `Settings / Security`: verified email domains, sign-in & 2FA
//! policy, session length, SSO identity provider, IP allowlist, and
//! sign-out-everyone danger zone.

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
    SettingsCard, SettingsDangerButton, SettingsPage, SettingsRow, SettingsSectionHead,
    settings_shell, settings_switch_skeleton,
};

struct SecurityState {
    require_2fa: bool,
    sso_only: bool,
    toast: Option<SharedString>,
}

impl Default for SecurityState {
    fn default() -> Self {
        Self {
            require_2fa: true,
            sso_only: false,
            toast: None,
        }
    }
}

/// Workspace Security settings screen (`settings-security`).
#[derive(IntoElement)]
pub struct SettingsSecurityScreen {
    id: ElementId,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl SettingsSecurityScreen {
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

impl RenderOnce for SettingsSecurityScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| SecurityState::default());
        let snap = state.read(cx);
        let require_2fa = snap.require_2fa;
        let sso_only = snap.sso_only;
        let toast = snap.toast.clone();

        let domains_section = if self.empty {
            div()
                .mt(px(12.))
                .child(EmptyState::new("No domains verified").text(
                    "Verify a company domain so teammates can join automatically and use SSO.",
                ))
                .into_any_element()
        } else {
            SettingsCard::new()
                .row(
                    SettingsRow::new("acme.com")
                        .note("Verified · auto-join enabled")
                        .control(
                            div()
                                .px(px(7.))
                                .py(px(2.))
                                .rounded(px(6.))
                                .bg(look.success_soft)
                                .text_size(px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.success)
                                .child("Verified"),
                        ),
                )
                .row(
                    SettingsRow::new("acme.dev")
                        .note("TXT record pending DNS propagation")
                        .control(
                            div()
                                .px(px(7.))
                                .py(px(2.))
                                .rounded(px(6.))
                                .bg(look.frame)
                                .text_size(px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.muted)
                                .child("Pending"),
                        ),
                )
                .into_any_element()
        };

        let st_2fa = state.clone();
        let st_sso = state.clone();
        let signin_card = if self.loading {
            SettingsCard::new()
                .row(
                    SettingsRow::new("Require two-factor authentication")
                        .note("Every member sets up an authenticator app")
                        .control(settings_switch_skeleton(self.freeze)),
                )
                .row(
                    SettingsRow::new("Require SSO")
                        .note("Disable password and magic-link sign-in")
                        .control(settings_switch_skeleton(self.freeze)),
                )
        } else {
            SettingsCard::new()
                .row(
                    SettingsRow::new("Require two-factor authentication")
                        .note("Every member sets up an authenticator app or passkey")
                        .control(
                            Switch::new(SharedString::from(format!("{id_str}-2fa")))
                                .checked(require_2fa)
                                .on_change(move |v, _, cx| {
                                    st_2fa.update(cx, |s, cx| {
                                        s.require_2fa = v;
                                        cx.notify();
                                    });
                                }),
                        ),
                )
                .row(
                    SettingsRow::new("Require SSO")
                        .note("Disable password and magic-link sign-in for verified domains")
                        .control(
                            Switch::new(SharedString::from(format!("{id_str}-sso")))
                                .checked(sso_only)
                                .on_change(move |v, _, cx| {
                                    st_sso.update(cx, |s, cx| {
                                        s.sso_only = v;
                                        cx.notify();
                                    });
                                }),
                        ),
                )
                .row(
                    SettingsRow::new("Session length")
                        .note("How long people stay signed in without activity")
                        .control(
                            div()
                                .w(px(180.))
                                .h(px(32.))
                                .px(px(10.))
                                .rounded(px(8.))
                                .bg(look.card)
                                .border_1()
                                .border_color(look.line_strong)
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(look.ink)
                                        .child("30 days"),
                                )
                                .child(
                                    svg()
                                        .path("icons/chevron-down.svg")
                                        .size(px(13.))
                                        .text_color(look.faint),
                                ),
                        ),
                )
        };

        let idp_card = SettingsCard::new()
            .row(
                SettingsRow::new("Identity provider")
                    .note("SAML 2.0 or OpenID Connect")
                    .control(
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
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(look.ink)
                                    .child(if self.empty { "Not configured" } else { "Okta" }),
                            )
                            .child(
                                svg()
                                    .path("icons/chevron-down.svg")
                                    .size(px(13.))
                                    .text_color(look.faint),
                            ),
                    ),
            )
            .row(
                SettingsRow::new("Metadata URL")
                    .note("From your identity provider")
                    .control(
                        div()
                            .w(px(260.))
                            .h(px(32.))
                            .px(px(10.))
                            .rounded(px(8.))
                            .bg(look.card)
                            .border_1()
                            .border_color(look.line_strong)
                            .flex()
                            .items_center()
                            .text_size(px(12.5))
                            .text_color(if self.empty { look.faint } else { look.ink })
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(if self.empty {
                                "https://idp.company.com/metadata.xml"
                            } else {
                                "https://acme.okta.com/app/exk92a/sso/saml/metadata"
                            }),
                    ),
            );

        let ip_section = if self.empty {
            div()
                .mt(px(12.))
                .child(EmptyState::new("Open to any IP").text(
                    "Add CIDR ranges if only office or VPN traffic should reach this workspace.",
                ))
                .into_any_element()
        } else {
            SettingsCard::new()
                .row(
                    SettingsRow::new("195.201.44.0/24")
                        .note("Vienna office VPN · added by Alex Morgan")
                        .control(
                            Button::new(SharedString::from(format!("{id_str}-ip1")))
                                .variant(ButtonVariant::Secondary)
                                .size(ButtonSize::Sm)
                                .label("Remove"),
                        ),
                )
                .into_any_element()
        };

        let st_so = state.clone();
        let danger_card = SettingsCard::new().row(
            SettingsRow::new("Sign out everyone")
                .note("Ends every active session across the workspace right away.")
                .control(
                    SettingsDangerButton::new(
                        SharedString::from(format!("{id_str}-so-all")),
                        "Sign out everyone",
                    )
                    .icon("icons/log-out.svg")
                    .disabled(self.loading)
                    .on_click(move |_, _, cx| {
                        st_so.update(cx, |s, cx| {
                            s.toast = Some("Signed out all sessions".into());
                            cx.notify();
                        });
                    }),
                ),
        );

        let page = SettingsPage::new("Security")
            .subtitle("Decide who can sign in to your workspace and how.")
            .child(SettingsSectionHead::new("Email domains"))
            .child(domains_section)
            .child(SettingsSectionHead::new("Sign-in"))
            .child(signin_card)
            .child(SettingsSectionHead::new("Identity provider"))
            .child(idp_card)
            .child(SettingsSectionHead::new("IP allowlist"))
            .child(ip_section)
            .child(SettingsSectionHead::new("Danger zone"))
            .child(danger_card);

        let mut shell = settings_shell(
            SharedString::from(format!("{id_str}-shell")),
            "Security",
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

    use super::SettingsSecurityScreen;

    struct Host(bool);
    impl Render for Host {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            SettingsSecurityScreen::new("ss-test")
                .empty(self.0)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_settings_security_light_and_dark(cx: &mut TestAppContext) {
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
