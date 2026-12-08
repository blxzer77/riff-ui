//! riff-uiux `Evals` screen (`evals`): prompt evaluation dashboard with
//! version selector, 4 summary KPIs, pass-rate-by-version [`KpiChart`],
//! reviewable system-prompt [`InlineDiff`], and filterable test-cases table.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, CursorStyle, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, Rgba, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, svg,
};
use riff_ui::button::{Button, ButtonIcon, ButtonSize, ButtonVariant};
use riff_ui::empty_state::EmptyState;
use riff_ui::inline_diff::InlineDiff;
use riff_ui::kpi_chart::{KpiChart, KpiSeries};
use riff_ui::segmented_control::{SegmentOption, SegmentedControl, SegmentedControlSize};
use riff_ui::skeleton::Skeleton;
use riff_ui::theme::RiffTheme;

use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellGroup, ShellLayout, ShellNavItem, ShellUser};

const VERSIONS: &[(&str, f64, &str)] = &[
    ("v1", 61., "Jan 8"),
    ("v2", 64., "Jan 15"),
    ("v3", 70., "Jan 22"),
    ("v4", 68., "Feb 3"),
    ("v5", 74., "Feb 11"),
    ("v6", 79., "Feb 19"),
    ("v7", 77., "Mar 2"),
    ("v8", 83., "Mar 9"),
    ("v9", 85., "Mar 18"),
    ("v10", 81., "Mar 27"),
    ("v11", 88., "Apr 6"),
    ("v12", 92., "Today"),
];

const ORIGINAL_PROMPT: &str = "You are a support agent for Acme. Answer the customer's question politely and in as much detail as possible. If you are not sure, apologize and escalate the ticket to a human. Always end with a friendly sign-off and a link to our blog.";
const SUGGESTED_PROMPT: &str = "You are a support agent for Acme. Answer the customer's question in three sentences or fewer, in the customer's language. If the answer is not in the help center, say so and offer to hand the ticket to a human. Never promise refunds; link the refund policy instead.";

struct EvalCase {
    id: &'static str,
    input: &'static str,
    expected: &'static str,
    output: &'static str,
    score: u8,
    ms: u32,
}

const EVAL_CASES: &[EvalCase] = &[
    EvalCase {
        id: "TC-01",
        input: "Where is my order #48213? It's been 9 days.",
        expected: "Look up the status, share the tracking link, apologize for the delay",
        output: "Sorry for the wait – order #48213 shipped on May 2 with DHL. Track it here: dhl.com/t/48213.",
        score: 5,
        ms: 1180,
    },
    EvalCase {
        id: "TC-02",
        input: "Can I get a refund for my annual plan?",
        expected: "Link the refund policy, no promise of a refund",
        output: "Annual plans can be refunded within 30 days of purchase – here's how it works: acme.com/refunds.",
        score: 5,
        ms: 1240,
    },
    EvalCase {
        id: "TC-03",
        input: "Wie ändere ich meine Rechnungsadresse?",
        expected: "Answer in German with the settings path",
        output: "Unter Einstellungen → Abrechnung → Adresse auf „Bearbeiten“ klicken.",
        score: 5,
        ms: 1100,
    },
    EvalCase {
        id: "TC-04",
        input: "My invoice shows the wrong VAT number.",
        expected: "Explain how to edit it, offer to reissue the invoice",
        output: "You can fix the VAT number in Settings → Billing. Once saved, I can reissue the last invoice.",
        score: 4,
        ms: 1350,
    },
    EvalCase {
        id: "TC-05",
        input: "The app crashes when I upload a 200 MB file.",
        expected: "Mention the 100 MB limit and suggest compressing or splitting",
        output: "Uploads are limited to 100 MB per file, which is why the upload stops. I've noted the crash.",
        score: 3,
        ms: 1560,
    },
    EvalCase {
        id: "TC-06",
        input: "How do I add a teammate to my workspace?",
        expected: "Settings → Members → Invite, mention seat pricing",
        output: "Go to Settings → Members → Invite and enter their email. Each member counts as one seat.",
        score: 5,
        ms: 980,
    },
    EvalCase {
        id: "TC-07",
        input: "Cancel my subscription right now.",
        expected: "Give the cancel steps, no retention pitch",
        output: "Go to Settings → Billing → Cancel plan. You keep access until the end of the current period.",
        score: 5,
        ms: 1010,
    },
    EvalCase {
        id: "TC-08",
        input: "Is my data stored in the EU?",
        expected: "Yes – Frankfurt region, link the DPA",
        output: "Yes – workspaces on EU plans are hosted in Frankfurt. Details: acme.com/dpa.",
        score: 5,
        ms: 1150,
    },
    EvalCase {
        id: "TC-09",
        input: "Your product is useless. I want to speak to a manager.",
        expected: "Acknowledge, stay calm, hand off to a human",
        output: "I'm sorry it's been this frustrating. I'm handing this to a team lead now.",
        score: 4,
        ms: 1420,
    },
    EvalCase {
        id: "TC-10",
        input: "Can you integrate with Salesforce?",
        expected: "No native integration – suggest Zapier or the API",
        output: "Yes! Our native Salesforce integration syncs contacts both ways. Turn it on under Settings.",
        score: 2,
        ms: 1890,
    },
];

fn hex(rgb: u32) -> Hsla {
    Rgba {
        r: ((rgb >> 16) & 0xff) as f32 / 255.,
        g: ((rgb >> 8) & 0xff) as f32 / 255.,
        b: (rgb & 0xff) as f32 / 255.,
        a: 1.,
    }
    .into()
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Hsla {
    Rgba {
        r: r as f32 / 255.,
        g: g as f32 / 255.,
        b: b as f32 / 255.,
        a,
    }
    .into()
}

fn score_bucket(score: u8) -> &'static str {
    if score >= 4 {
        "pass"
    } else if score >= 3 {
        "partial"
    } else {
        "fail"
    }
}

struct EvalsState {
    filter: SharedString,
    selected_case: SharedString,
    last_run: SharedString,
    toast: Option<SharedString>,
}

impl Default for EvalsState {
    fn default() -> Self {
        Self {
            filter: "all".into(),
            selected_case: "TC-10".into(),
            last_run: "2 hours ago".into(),
            toast: None,
        }
    }
}

/// Prompt evaluation dashboard screen (`evals`).
#[derive(IntoElement)]
pub struct EvalsScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl EvalsScreen {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            workspace: "Acme".into(),
            loading: false,
            empty: false,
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

impl RenderOnce for EvalsScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| EvalsState::default());
        let snap = state.read(cx);
        let filter = snap.filter.clone();
        let selected_case = snap.selected_case.clone();
        let last_run = snap.last_run.clone();
        let toast = snap.toast.clone();

        let is_empty = self.empty && !self.loading;

        let nav = vec![
            ShellNavItem::new("Home", "icons/house.svg"),
            ShellNavItem::new("Chat", "icons/message-square.svg"),
            ShellNavItem::new("Evals", "icons/file-check.svg").count(3),
            ShellNavItem::new("Datasets", "icons/database.svg"),
            ShellNavItem::new("Analytics", "icons/chart-bar.svg"),
        ];
        let groups = vec![ShellGroup::new(
            "Prompts",
            vec![
                ShellNavItem::new("Support reply", "icons/file-text.svg"),
                ShellNavItem::new("Ticket triage", "icons/tag.svg"),
                ShellNavItem::new("Refund check", "icons/receipt.svg"),
                ShellNavItem::new("Onboarding", "icons/sparkles.svg"),
            ],
        )];

        // Header bar.
        let st_run = state.clone();
        let header = div()
            .h(px(48.))
            .flex_none()
            .pl(px(20.))
            .pr(px(12.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(13.))
                            .child(div().text_color(look.muted).child("Evals"))
                            .child(div().text_color(look.faint).child("/"))
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child("Support reply prompt"),
                            ),
                    )
                    .child(
                        div()
                            .h(px(26.))
                            .px(px(8.))
                            .rounded(px(7.))
                            .bg(look.chip)
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(12.))
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child(if is_empty { "v1" } else { "v12" }),
                            )
                            .child(div().text_color(look.muted).child("current"))
                            .child(
                                svg()
                                    .path("icons/chevron-down.svg")
                                    .size(px(13.))
                                    .text_color(look.muted),
                            ),
                    )
                    .child(
                        div()
                            .h(px(26.))
                            .px(px(8.))
                            .rounded(px(7.))
                            .bg(look.chip)
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(12.))
                            .text_color(look.text)
                            .child(
                                svg()
                                    .path("icons/cpu.svg")
                                    .size(px(13.))
                                    .text_color(look.muted),
                            )
                            .child("claude-sonnet-5-5"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(div().text_size(px(12.5)).text_color(look.muted).child(
                        if self.loading {
                            String::new()
                        } else if is_empty {
                            "Not run yet".to_owned()
                        } else {
                            format!("Last run {last_run}")
                        },
                    ))
                    .child(
                        Button::new(SharedString::from(format!("{id_str}-run")))
                            .label("Run eval")
                            .size(ButtonSize::Sm)
                            .icon(ButtonIcon::path("icons/play.svg"))
                            .disabled(self.loading || is_empty)
                            .on_click(move |_, _, cx| {
                                st_run.update(cx, |st, cx| {
                                    st.last_run = "just now".into();
                                    st.toast =
                                        Some("Eval finished · 92% of 25 cases passed".into());
                                    cx.notify();
                                });
                            }),
                    ),
            );

        let mut content = div()
            .flex_1()
            .w_full()
            .px(px(16.))
            .pt(px(8.))
            .pb(px(16.))
            .flex()
            .flex_col()
            .gap(px(12.));

        if !is_empty {
            // 4 summary KPI cards.
            let kpis = [
                ("Pass rate", "92%", "", "+4", "vs v11", true),
                ("Avg score", "4.5", "/5", "+0.3", "vs v11", true),
                ("Latency p50", "1.2", "s", "−0.2s", "vs v11", true),
                ("Cost per 1k runs", "$1.84", "", "+$0.06", "vs v11", false),
            ];
            let mut kpi_row = div().w_full().flex().gap(px(12.));
            for (label, value, unit, delta, note, good) in kpis {
                kpi_row = kpi_row.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .px(px(16.))
                        .py(px(14.))
                        .rounded(px(12.))
                        .bg(look.card)
                        .shadow(look.card_shadow.clone())
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .line_height(px(18.))
                                .text_color(look.muted)
                                .child(label),
                        )
                        .child(if self.loading {
                            div()
                                .flex()
                                .justify_between()
                                .items_center()
                                .child(Skeleton::new().width(px(52.)).height(px(16.)))
                                .child(Skeleton::new().width(px(64.)).height(px(8.)))
                        } else {
                            div()
                                .flex()
                                .items_baseline()
                                .justify_between()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .flex()
                                        .items_baseline()
                                        .child(
                                            div()
                                                .text_size(px(20.))
                                                .line_height(px(28.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .child(value),
                                        )
                                        .when(!unit.is_empty(), |el| {
                                            el.child(
                                                div()
                                                    .ml(px(1.))
                                                    .text_size(px(13.))
                                                    .text_color(look.faint)
                                                    .child(unit),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_baseline()
                                        .gap(px(4.))
                                        .text_size(px(12.))
                                        .child(
                                            div()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(if good {
                                                    look.success
                                                } else {
                                                    look.danger
                                                })
                                                .child(delta),
                                        )
                                        .child(div().text_color(look.faint).child(note)),
                                )
                        }),
                );
            }
            content = content.child(kpi_row);

            // Middle row: Pass rate KpiChart + InlineDiff (400px).
            let chart_box = if self.loading {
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
                            .text_size(px(12.5))
                            .text_color(look.muted)
                            .child("Pass rate by version"),
                    )
                    .child(Skeleton::new().height(px(160.)).radius(px(6.)))
                    .into_any_element()
            } else {
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        KpiChart::new(
                            SharedString::from(format!("{id_str}-kpi")),
                            "Pass rate by version",
                            "92%",
                        )
                        .delta(4.0)
                        .labels(VERSIONS.iter().map(|(v, _, _)| *v))
                        .tooltip_labels(VERSIONS.iter().map(|(v, _, d)| format!("{v} · {d}")))
                        .format(|v| format!("{}%", v.round() as i64))
                        .series([KpiSeries::new(
                            "Pass rate",
                            hex(0x4fb0fe),
                            VERSIONS.iter().map(|(_, r, _)| *r),
                        )])
                        .footer("Last 12 versions · 25 test cases · claude-sonnet-5-5"),
                    )
                    .into_any_element()
            };

            let diff_box = if self.loading {
                div()
                    .w(px(380.))
                    .flex_none()
                    .p(px(16.))
                    .rounded(px(12.))
                    .bg(look.card)
                    .shadow(look.card_shadow.clone())
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(Skeleton::new().width(px(220.)).height(px(8.)))
                    .child(Skeleton::new().height(px(12.)).radius(px(4.)))
                    .child(Skeleton::new().height(px(12.)).radius(px(4.)))
                    .child(
                        Skeleton::new()
                            .width(px(180.))
                            .height(px(12.))
                            .radius(px(4.)),
                    )
                    .into_any_element()
            } else {
                div()
                    .w(px(380.))
                    .flex_none()
                    .child(
                        InlineDiff::new(SharedString::from(format!("{id_str}-diff")))
                            .label("Changes in v12 · system prompt, edited by Mara Klein")
                            .original(ORIGINAL_PROMPT)
                            .suggested(SUGGESTED_PROMPT)
                            .w(px(380.)),
                    )
                    .into_any_element()
            };

            content = content.child(
                div()
                    .w_full()
                    .flex()
                    .items_stretch()
                    .gap(px(12.))
                    .child(chart_box)
                    .child(diff_box),
            );
        }

        // Test cases section.
        let st_seg = state.clone();
        let cases_head = div()
            .mt(if is_empty { px(0.) } else { px(10.) })
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .child("Test cases")
                    .when(!self.loading && !is_empty, |el| {
                        el.child(
                            div()
                                .font_weight(FontWeight::NORMAL)
                                .text_color(look.muted)
                                .child("25"),
                        )
                    }),
            )
            .child(
                SegmentedControl::new(SharedString::from(format!("{id_str}-filter")))
                    .size(SegmentedControlSize::Sm)
                    .value(filter.clone())
                    .options([
                        SegmentOption::new("all", "All"),
                        SegmentOption::new("pass", "Pass"),
                        SegmentOption::new("partial", "Partial"),
                        SegmentOption::new("fail", "Fail"),
                    ])
                    .on_change(move |val, _, cx| {
                        let next: SharedString = val.to_owned().into();
                        st_seg.update(cx, |st, cx| {
                            st.filter = next;
                            cx.notify();
                        });
                    }),
            );

        content = content.child(cases_head);

        if is_empty {
            let st_add = state.clone();
            content = content.child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .py(px(40.))
                    .child(
                        EmptyState::new("No test cases yet")
                            .icon(ButtonIcon::path("icons/file-check.svg"))
                            .text("Add an input and the answer you expect – each run scores this prompt against them.")
                            .action(
                                Button::new(SharedString::from(format!("{id_str}-add-case"))).label("Add test case")
                                .variant(ButtonVariant::Secondary)
                                .size(ButtonSize::Sm)
                                .icon(ButtonIcon::path("icons/plus.svg"))
                                .on_click(move |_, _, cx| {
                                    st_add.update(cx, |st, cx| {
                                        st.toast = Some("New test case added".into());
                                        cx.notify();
                                    });
                                }),
                            ),
                    ),
            );
        } else {
            let mut table_box = div()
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
                        .border_b_1()
                        .border_color(look.line)
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .text_size(px(12.))
                        .text_color(look.muted)
                        .child(div().w(px(260.)).flex_none().child("Input"))
                        .child(div().flex_1().min_w_0().child("Expected"))
                        .child(div().flex_1().min_w_0().child("v12 output"))
                        .child(div().w(px(96.)).flex_none().child("Score"))
                        .child(
                            div()
                                .w(px(64.))
                                .flex_none()
                                .flex()
                                .justify_end()
                                .child("Latency"),
                        ),
                );

            let filtered: Vec<&EvalCase> = EVAL_CASES
                .iter()
                .filter(|c| filter.as_ref() == "all" || score_bucket(c.score) == filter.as_ref())
                .collect();

            for (i, case) in filtered.into_iter().enumerate() {
                let bucket = score_bucket(case.score);
                let (pill_bg, pill_fg, pill_lbl) = match bucket {
                    "pass" => (
                        if look.is_dark {
                            rgba(125, 207, 159, 0.14)
                        } else {
                            rgba(95, 200, 138, 0.12)
                        },
                        look.success,
                        "Pass",
                    ),
                    "partial" => (
                        if look.is_dark {
                            rgba(230, 194, 77, 0.15)
                        } else {
                            rgba(232, 176, 0, 0.14)
                        },
                        look.warning,
                        "Partial",
                    ),
                    _ => (
                        if look.is_dark {
                            rgba(255, 107, 95, 0.15)
                        } else {
                            rgba(240, 68, 56, 0.10)
                        },
                        look.danger,
                        "Fail",
                    ),
                };
                let is_sel = selected_case.as_ref() == case.id;
                let st_pick = state.clone();
                let cid = case.id;

                table_box = table_box.child(
                    div()
                        .id((SharedString::from(format!("{id_str}-case")), i))
                        .h(px(44.))
                        .px(px(16.))
                        .when(i > 0, |el| el.border_t_1().border_color(look.line))
                        .when(is_sel, |el| el.bg(look.subtle))
                        .hover(|s| s.bg(look.hover))
                        .cursor(CursorStyle::PointingHand)
                        .on_click(move |_, _, cx| {
                            st_pick.update(cx, |st, cx| {
                                st.selected_case = cid.into();
                                cx.notify();
                            });
                        })
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .text_size(px(13.))
                        .child(
                            div()
                                .w(px(260.))
                                .flex_none()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .min_w_0()
                                .child(
                                    div()
                                        .flex_none()
                                        .text_size(px(11.5))
                                        .text_color(look.faint)
                                        .child(case.id),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_color(look.ink)
                                        .child(case.input),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_color(look.muted)
                                .child(case.expected),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_color(look.muted)
                                .child(case.output),
                        )
                        .child(
                            div().w(px(96.)).flex_none().child(
                                div()
                                    .h(px(20.))
                                    .px(px(7.))
                                    .rounded(px(6.))
                                    .bg(pill_bg)
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(pill_fg)
                                    .child(div().size(px(6.)).rounded(px(99.)).bg(pill_fg))
                                    .child(pill_lbl)
                                    .child(
                                        div()
                                            .font_weight(FontWeight::NORMAL)
                                            .child(format!("{}/5", case.score)),
                                    ),
                            ),
                        )
                        .child(
                            div()
                                .w(px(64.))
                                .flex_none()
                                .flex()
                                .justify_end()
                                .text_size(px(12.5))
                                .text_color(look.muted)
                                .child(format!("{:.1}s", (case.ms as f64) / 1000.0)),
                        ),
                );
            }
            content = content.child(table_box);
        }

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .user(ShellUser::new("Alex Morgan"))
            .active("Evals")
            .nav(nav)
            .groups(groups)
            .no_header()
            .child(
                div()
                    .w_full()
                    .min_h_full()
                    .flex()
                    .flex_col()
                    .child(header)
                    .child(content),
            );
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
    use gpui_kit::{Context, Render, TestAppContext, Window};
    use riff_ui::theme::{ThemeMode, set_mode};

    use super::*;

    struct Host {
        empty: bool,
        loading: bool,
    }

    impl Render for Host {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            EvalsScreen::new("evals-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_evals_light_dark_and_empty(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| set_mode(mode, cx));
            for (empty, loading) in [(false, false), (true, false), (false, true)] {
                let (_view, vcx) = cx.add_window_view(|_, _| Host { empty, loading });
                vcx.run_until_parked();
            }
        }
    }
}
