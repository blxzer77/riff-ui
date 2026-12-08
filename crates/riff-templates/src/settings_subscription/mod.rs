//! riff-uiux `Settings / Billing` (`settings-subscription`): current plan
//! overview with usage meters, monthly/yearly plan cards + Workflows add-on,
//! billing address & payment card boxes, and invoice history table.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ElementId, FontWeight, IntoElement, ParentElement as _, Pixels, RenderOnce, SharedString,
    Styled as _, Window, div, px, relative, svg,
};
use riff_ui::button::{Button, ButtonSize, ButtonVariant};
use riff_ui::empty_state::EmptyState;
use riff_ui::segmented_control::{SegmentOption, SegmentedControl};
use riff_ui::theme::RiffTheme;

use crate::app_shell::style::ShellLook;
use crate::app_shell::{ShellLayout, ShellUser};
use crate::settings_layout::{SettingsPage, SettingsSectionHead, settings_shell};

struct BillingState {
    period: SharedString,
}

impl Default for BillingState {
    fn default() -> Self {
        Self {
            period: "yearly".into(),
        }
    }
}

/// Workspace Billing / Subscription settings screen (`settings-subscription`).
#[derive(IntoElement)]
pub struct SettingsSubscriptionScreen {
    id: ElementId,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl SettingsSubscriptionScreen {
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

impl RenderOnce for SettingsSubscriptionScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| BillingState::default());
        let period = state.read(cx).period.clone();
        let yearly = period.as_ref() == "yearly";

        let meters = [
            ("Seats", "8 / 10", 0.80_f32),
            ("Monthly credits", "62%", 0.62_f32),
            ("Workflow runs", "1,240 / 5,000", 0.25_f32),
            ("Storage", "18 / 50 GB", 0.36_f32),
        ];

        let overview_card = div()
            .mt(px(20.))
            .w_full()
            .rounded(px(12.))
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(
                div()
                    .p(px(18.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_size(px(16.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.strong)
                                            .child("Business"),
                                    )
                                    .child(
                                        div()
                                            .px(px(7.))
                                            .py(px(1.))
                                            .rounded(px(5.))
                                            .bg(look.accent_soft)
                                            .text_size(px(11.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.accent)
                                            .child("Current plan"),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(look.muted)
                                    .child("Renews May 1, 2026 · €290 / month"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                Button::new(SharedString::from(format!("{id_str}-seats")))
                                    .variant(ButtonVariant::Secondary)
                                    .size(ButtonSize::Sm)
                                    .label("Add seats"),
                            )
                            .child(
                                Button::new(SharedString::from(format!("{id_str}-manage")))
                                    .size(ButtonSize::Sm)
                                    .label("Upgrade"),
                            ),
                    ),
            )
            .child(
                div()
                    .border_t_1()
                    .border_color(look.line)
                    .p(px(16.))
                    .flex()
                    .gap(px(16.))
                    .children(meters.into_iter().map(|(lbl, val, pct)| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div().text_size(px(12.)).text_color(look.muted).child(lbl),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.ink)
                                            .child(val),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .h(px(4.))
                                    .rounded(px(999.))
                                    .bg(look.chip)
                                    .overflow_hidden()
                                    .child(div().h_full().w(relative(pct)).bg(look.ink)),
                            )
                    })),
            );

        let st_per = state.clone();
        let plans_head = div()
            .mt(px(36.))
            .w_full()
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
                            .child("Plans & add-ons"),
                    )
                    .child(
                        div()
                            .mt(px(2.))
                            .text_size(px(13.))
                            .text_color(look.muted)
                            .child("Change your plan any time – we prorate the difference."),
                    ),
            )
            .child(
                SegmentedControl::new(SharedString::from(format!("{id_str}-period")))
                    .options([
                        SegmentOption::new("monthly", "Monthly"),
                        SegmentOption::new("yearly", "Yearly –20%"),
                    ])
                    .value(period)
                    .on_change(move |v: &str, _, cx| {
                        let v = SharedString::from(v.to_owned());
                        st_per.update(cx, |s, cx| {
                            s.period = v.clone();
                            cx.notify();
                        });
                    }),
            );

        let tiers = [
            (
                "Starter",
                if yearly { "€15" } else { "€19" },
                "Chat, folders & connected apps",
                false,
            ),
            (
                "Business",
                if yearly { "€29" } else { "€36" },
                "Agents, SSO, EU hosting & priority limits",
                true,
            ),
            (
                "Enterprise",
                "Custom",
                "Dedicated VPC, audit logs & SLA",
                false,
            ),
        ];

        let plan_cards = div().mt(px(14.)).w_full().flex().gap(px(12.)).children(
            tiers
                .into_iter()
                .enumerate()
                .map(|(idx, (name, price, desc, current))| {
                    div()
                        .flex_1()
                        .min_w_0()
                        .p(px(16.))
                        .rounded(px(12.))
                        .bg(look.card)
                        .shadow(look.card_shadow.clone())
                        .when(current, |s| s.border_1().border_color(look.ink))
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(14.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.strong)
                                        .child(name),
                                )
                                .when(current, |el| {
                                    el.child(
                                        div()
                                            .px(px(6.))
                                            .py(px(1.))
                                            .rounded(px(5.))
                                            .bg(look.frame)
                                            .text_size(px(11.))
                                            .text_color(look.muted)
                                            .child("Current"),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(22.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.strong)
                                .child(price),
                        )
                        .child(div().text_size(px(12.)).text_color(look.muted).child(desc))
                        .child(
                            div().mt(px(8.)).child(
                                Button::new((SharedString::from(format!("{id_str}-plan")), idx))
                                    .variant(if current {
                                        ButtonVariant::Secondary
                                    } else {
                                        ButtonVariant::Primary
                                    })
                                    .size(ButtonSize::Sm)
                                    .label(if current {
                                        "Current plan"
                                    } else if name == "Enterprise" {
                                        "Contact sales"
                                    } else {
                                        "Switch"
                                    })
                                    .disabled(current),
                            ),
                        )
                }),
        );

        let details_grid = div()
            .mt(px(14.))
            .w_full()
            .flex()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .p(px(16.))
                    .rounded(px(12.))
                    .bg(look.card)
                    .shadow(look.card_shadow.clone())
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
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
                                            .child("Address"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(look.muted)
                                            .child("Shown on every invoice"),
                                    ),
                            )
                            .child(
                                Button::new(SharedString::from(format!("{id_str}-edit-addr")))
                                    .variant(ButtonVariant::Secondary)
                                    .size(ButtonSize::Sm)
                                    .label("Edit"),
                            ),
                    )
                    .children(
                        [
                            ("Email", "billing@acme.com"),
                            ("Company", "Acme GmbH"),
                            ("Address", "Mariahilfer Str. 42, 1070 Vienna"),
                            ("VAT number", "ATU74829103"),
                        ]
                        .into_iter()
                        .map(|(k, v)| {
                            div()
                                .flex()
                                .gap(px(12.))
                                .text_size(px(12.5))
                                .child(div().w(px(88.)).text_color(look.muted).child(k))
                                .child(div().flex_1().text_color(look.ink).child(v))
                        }),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .p(px(16.))
                    .rounded(px(12.))
                    .bg(look.card)
                    .shadow(look.card_shadow.clone())
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(
                        div()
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
                                            .child("Payment"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(look.muted)
                                            .child("Charged on every renewal"),
                                    ),
                            )
                            .child(
                                Button::new(SharedString::from(format!("{id_str}-add-card")))
                                    .variant(ButtonVariant::Secondary)
                                    .size(ButtonSize::Sm)
                                    .label("Update"),
                            ),
                    )
                    .child(
                        div()
                            .p(px(10.))
                            .rounded(px(10.))
                            .bg(look.frame)
                            .border_1()
                            .border_color(look.line)
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(
                                div()
                                    .w(px(40.))
                                    .h(px(26.))
                                    .rounded(px(5.))
                                    .bg(gpui_kit::Rgba {
                                        r: 0x1a as f32 / 255.,
                                        g: 0x1f as f32 / 255.,
                                        b: 0x71 as f32 / 255.,
                                        a: 1.,
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(10.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(gpui_kit::white())
                                    .child("VISA"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.strong)
                                            .child("Visa •••• 4242"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(look.muted)
                                            .child("Expires 08/2028"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(12.))
                            .text_color(look.faint)
                            .child(
                                svg()
                                    .path("icons/lock.svg")
                                    .size(px(12.))
                                    .text_color(look.faint),
                            )
                            .child(
                                "Cards are stored by our payment provider – never on our servers.",
                            ),
                    ),
            );

        let history_section = if self.empty {
            div()
                .mt(px(12.))
                .child(EmptyState::new("No invoices yet").text(
                    "Paid and upcoming invoices will appear here after your first billing cycle.",
                ))
                .into_any_element()
        } else {
            let invoices = [
                ("Upcoming", "€290.00", "May 1, 2026", "Upcoming", false),
                ("INV-2026-041", "€290.00", "Apr 1, 2026", "Paid", true),
                ("INV-2026-031", "€290.00", "Mar 1, 2026", "Paid", true),
                ("INV-2026-021", "€240.00", "Feb 1, 2026", "Paid", true),
            ];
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
                        .h(px(38.))
                        .px(px(16.))
                        .bg(look.frame)
                        .flex()
                        .items_center()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.muted)
                        .child(div().flex_1().child("Reference"))
                        .child(div().w(px(110.)).child("Total incl. tax"))
                        .child(div().w(px(120.)).child("Date"))
                        .child(div().w(px(96.)).flex().justify_end().child("Status")),
                )
                .children(invoices.into_iter().map(|(inv, total, date, st, paid)| {
                    div()
                        .h(px(46.))
                        .px(px(16.))
                        .border_t_1()
                        .border_color(look.line)
                        .flex()
                        .items_center()
                        .text_size(px(13.))
                        .text_color(if paid { look.ink } else { look.muted })
                        .child(div().flex_1().child(inv))
                        .child(div().w(px(110.)).child(total))
                        .child(div().w(px(120.)).child(date))
                        .child(
                            div().w(px(96.)).flex().justify_end().child(
                                div()
                                    .px(px(7.))
                                    .py(px(2.))
                                    .rounded(px(6.))
                                    .bg(if paid { look.success_soft } else { look.frame })
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if paid { look.success } else { look.muted })
                                    .child(st),
                            ),
                        )
                }))
                .into_any_element()
        };

        let page = SettingsPage::new("Billing")
            .subtitle("Manage your plan, seats, billing details and past invoices.")
            .child(overview_card)
            .child(plans_head)
            .child(plan_cards)
            .child(
                SettingsSectionHead::new("Billing details")
                    .description("Where the invoices go and how they're paid."),
            )
            .child(details_grid)
            .child(
                SettingsSectionHead::new("History").description("Your past invoices and payments."),
            )
            .child(history_section);

        let mut shell = settings_shell(
            SharedString::from(format!("{id_str}-shell")),
            "Billing",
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

    use super::SettingsSubscriptionScreen;

    struct Host(bool);
    impl Render for Host {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            SettingsSubscriptionScreen::new("sb-test")
                .empty(self.0)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_settings_subscription_light_and_dark(cx: &mut TestAppContext) {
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
