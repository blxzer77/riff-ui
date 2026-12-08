//! riff-uiux `Settings / Notifications`: email digest schedule, per-event
//! delivery channel matrix (`Email`, `Push`, `In-app`), and quiet hours.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, CursorStyle, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, svg,
};
use riff_ui::switch::Switch;
use riff_ui::theme::RiffTheme;

use crate::app_shell::style::ShellLook;
use crate::app_shell::{ShellLayout, ShellUser};
use crate::settings_layout::{
    SettingsCard, SettingsPage, SettingsRow, SettingsSectionHead, settings_field_skeleton,
    settings_shell, settings_switch_skeleton,
};

struct NotifType {
    title: &'static str,
    note: &'static str,
}

const NOTIF_TYPES: [NotifType; 5] = [
    NotifType {
        title: "Mentions and replies",
        note: "When someone @mentions you or replies to a thread",
    },
    NotifType {
        title: "Agent needs you",
        note: "When a running agent pauses for approval or input",
    },
    NotifType {
        title: "Scheduled run finished",
        note: "Summary when a recurring agent completes a run",
    },
    NotifType {
        title: "Shared with you",
        note: "When a teammate shares a chat, folder or workflow",
    },
    NotifType {
        title: "Billing and usage limits",
        note: "Invoices, seat changes and plan usage thresholds",
    },
];

struct NotifState {
    digest_on: bool,
    quiet_on: bool,
    channels: [[bool; 3]; 5], // [row][Email, Push, In-app]
}

impl Default for NotifState {
    fn default() -> Self {
        Self {
            digest_on: true,
            quiet_on: true,
            channels: [
                [true, true, true],
                [true, true, true],
                [false, true, true],
                [true, false, true],
                [true, false, false],
            ],
        }
    }
}

/// Notifications settings screen (`settings-notifications`).
#[derive(IntoElement)]
pub struct SettingsNotificationsScreen {
    id: ElementId,
    loading: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl SettingsNotificationsScreen {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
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

impl RenderOnce for SettingsNotificationsScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| NotifState::default());
        let snap = state.read(cx);
        let digest_on = snap.digest_on;
        let quiet_on = snap.quiet_on;
        let channels = snap.channels;

        let pill = |text: &'static str, w: f32| {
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
                .child(div().text_size(px(13.)).text_color(look.ink).child(text))
                .child(
                    svg()
                        .path("icons/chevron-down.svg")
                        .size(px(13.))
                        .text_color(look.faint),
                )
        };

        let st_dig = state.clone();
        let digest_card = if self.loading {
            SettingsCard::new()
                .row(
                    SettingsRow::new("Daily digest")
                        .note("Every weekday morning")
                        .control(settings_switch_skeleton(self.freeze)),
                )
                .row(
                    SettingsRow::new("Send at")
                        .note("In your time zone, Europe/Vienna")
                        .control(settings_field_skeleton(self.freeze)),
                )
        } else {
            SettingsCard::new()
                .row(
                    SettingsRow::new("Daily digest")
                        .note("Every weekday morning")
                        .control(
                            Switch::new(SharedString::from(format!("{id_str}-dig")))
                                .checked(digest_on)
                                .on_change(move |v, _, cx| {
                                    st_dig.update(cx, |s, cx| {
                                        s.digest_on = v;
                                        cx.notify();
                                    });
                                }),
                        ),
                )
                .row(
                    SettingsRow::new("Send at")
                        .note("In your time zone, Europe/Vienna")
                        .control(pill("08:30", 120.)),
                )
        };

        // Matrix header + 5 event rows
        let matrix_head = div()
            .h(px(38.))
            .pl(px(16.))
            .pr(px(16.))
            .bg(look.frame)
            .flex()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.muted)
                    .child("Event"),
            )
            .children(["Email", "Push", "In-app"].into_iter().map(|col| {
                div()
                    .w(px(64.))
                    .flex_none()
                    .flex()
                    .justify_center()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.muted)
                    .child(col)
            }));

        let mut matrix_card = SettingsCard::new().row(matrix_head);
        for (ri, nt) in NOTIF_TYPES.iter().enumerate() {
            let st_row = state.clone();
            let row_el =
                div()
                    .min_h(px(56.))
                    .py(px(10.))
                    .pl(px(16.))
                    .pr(px(16.))
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .pr(px(12.))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.strong)
                                    .child(nt.title),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(look.muted)
                                    .child(nt.note),
                            ),
                    )
                    .children((0..3).map(|ci| {
                        let checked = channels[ri][ci];
                        let st_c = st_row.clone();
                        div().w(px(64.)).flex_none().flex().justify_center().child(
                            if self.loading {
                                div()
                                    .size(px(16.))
                                    .rounded(px(4.))
                                    .bg(look.chip)
                                    .into_any_element()
                            } else {
                                div()
                                    .id((SharedString::from(format!("{id_str}-ch-{ri}")), ci))
                                    .size(px(18.))
                                    .rounded(px(5.))
                                    .when(checked, |s| s.bg(look.ink))
                                    .when(!checked, |s| {
                                        s.bg(look.card).border_1().border_color(look.line_strong)
                                    })
                                    .cursor(CursorStyle::PointingHand)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_click(move |_, _, cx| {
                                        st_c.update(cx, |s, cx| {
                                            s.channels[ri][ci] = !s.channels[ri][ci];
                                            cx.notify();
                                        });
                                    })
                                    .when(checked, |el| {
                                        el.child(
                                            svg()
                                                .path("icons/check.svg")
                                                .size(px(11.))
                                                .text_color(look.on_ink),
                                        )
                                    })
                                    .into_any_element()
                            },
                        )
                    }));
            matrix_card = matrix_card.row(row_el);
        }

        let st_quiet = state.clone();
        let quiet_card = if self.loading {
            SettingsCard::new().row(
                SettingsRow::new("Pause push and email notifications")
                    .note("Every day, in your time zone")
                    .control(settings_switch_skeleton(self.freeze)),
            )
        } else {
            SettingsCard::new()
                .row(
                    SettingsRow::new("Pause push and email notifications")
                        .note("In-app badges stay quiet until morning")
                        .control(
                            Switch::new(SharedString::from(format!("{id_str}-quiet")))
                                .checked(quiet_on)
                                .on_change(move |v, _, cx| {
                                    st_quiet.update(cx, |s, cx| {
                                        s.quiet_on = v;
                                        cx.notify();
                                    });
                                }),
                        ),
                )
                .row(
                    SettingsRow::new("From – to")
                        .note("Every day, in your time zone")
                        .control(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(pill("22:00", 96.))
                                .child(div().text_color(look.faint).child("–"))
                                .child(pill("08:00", 96.)),
                        ),
                )
        };

        let page = SettingsPage::new("Notifications")
            .subtitle("Decide what reaches you and when.")
            .child(
                SettingsSectionHead::new("Digest")
                    .description("One email instead of many – what happened while you were away."),
            )
            .child(digest_card)
            .child(
                SettingsSectionHead::new("Notification types")
                    .description("Choose where each one is delivered."),
            )
            .child(matrix_card)
            .child(SettingsSectionHead::new("Quiet hours"))
            .child(quiet_card);

        let mut shell = settings_shell(
            SharedString::from(format!("{id_str}-shell")),
            "Notifications",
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

    use super::SettingsNotificationsScreen;

    struct Host(bool);
    impl Render for Host {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            SettingsNotificationsScreen::new("sn-test")
                .loading(self.0)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_settings_notifications_light_and_dark(cx: &mut TestAppContext) {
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
