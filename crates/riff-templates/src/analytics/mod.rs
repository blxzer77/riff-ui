//! riff-uiux `Analytics` screen (`analytics`): revenue dashboard with 4 inline
//! KPI stat cards, a channel trend chart, revenue breakdown with sparklines,
//! top-products share bars, and two weekly comparison trend charts.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Bounds, CursorStyle, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, PathBuilder, Pixels, RenderOnce, Rgba, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, point, px, relative, svg,
};
use riff_ui::button::{Button, ButtonIcon, ButtonSize, ButtonVariant};
use riff_ui::empty_state::EmptyState;
use riff_ui::skeleton::Skeleton;
use riff_ui::stat_card::{StatCard, StatCardLayout};
use riff_ui::theme::RiffTheme;
use riff_ui::trend_chart::{TrendChart, TrendChartAxis, TrendChartVariant, TrendSeries};

use crate::app_shell::style::ShellLook;
use crate::app_shell::{AppShell, ShellGroup, ShellLayout, ShellNavItem, ShellUser};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Period {
    #[default]
    Days7,
    Days30,
    Days90,
}

impl Period {
    fn label(self) -> &'static str {
        match self {
            Self::Days7 => "Last 7 days",
            Self::Days30 => "Last 30 days",
            Self::Days90 => "Last 90 days",
        }
    }

    fn next(self) -> Self {
        match self {
            Self::Days7 => Self::Days30,
            Self::Days30 => Self::Days90,
            Self::Days90 => Self::Days7,
        }
    }

    fn factor(self) -> f64 {
        match self {
            Self::Days7 => 1.0,
            Self::Days30 => 4.3,
            Self::Days90 => 12.9,
        }
    }

    fn labels(self) -> &'static [&'static str] {
        match self {
            Self::Days7 => &[
                "Mar 3", "Mar 4", "Mar 5", "Mar 6", "Mar 7", "Mar 8", "Mar 9",
            ],
            Self::Days30 => &[
                "Feb 9", "Feb 14", "Feb 19", "Feb 24", "Mar 1", "Mar 5", "Mar 9",
            ],
            Self::Days90 => &[
                "Dec 10", "Dec 25", "Jan 9", "Jan 24", "Feb 8", "Feb 23", "Mar 9",
            ],
        }
    }

    fn footer_compare(self) -> &'static str {
        match self {
            Self::Days7 => "This week vs. last week",
            Self::Days30 | Self::Days90 => "This period vs. the one before",
        }
    }
}

#[derive(Clone, Copy)]
enum SparkTone {
    Up,
    Down,
    Flat,
}

struct BreakdownRow {
    label: &'static str,
    amount: i64,
    negative: bool,
    spark: &'static [f32],
    tone: SparkTone,
}

const BREAKDOWN_ROWS: &[BreakdownRow] = &[
    BreakdownRow {
        label: "Gross sales",
        amount: 104_210,
        negative: false,
        spark: &[3., 5., 4., 6., 5., 7., 8.],
        tone: SparkTone::Up,
    },
    BreakdownRow {
        label: "Discounts",
        amount: 4_180,
        negative: true,
        spark: &[4., 3., 5., 4., 3., 4., 3.],
        tone: SparkTone::Down,
    },
    BreakdownRow {
        label: "Refunds",
        amount: 1_734,
        negative: true,
        spark: &[5., 4., 4., 3., 3., 2., 2.],
        tone: SparkTone::Down,
    },
    BreakdownRow {
        label: "Shipping",
        amount: 2_940,
        negative: false,
        spark: &[2., 3., 3., 4., 3., 4., 5.],
        tone: SparkTone::Up,
    },
    BreakdownRow {
        label: "Taxes",
        amount: 8_316,
        negative: false,
        spark: &[4., 4., 4., 4., 4., 4., 4.],
        tone: SparkTone::Flat,
    },
    BreakdownRow {
        label: "Net revenue",
        amount: 96_412,
        negative: false,
        spark: &[3., 4., 4., 5., 6., 6., 8.],
        tone: SparkTone::Up,
    },
];

struct ProductRow {
    label: &'static str,
    amount: i64,
    share: f32,
}

const TOP_PRODUCTS: &[ProductRow] = &[
    ProductRow {
        label: "Annual plan",
        amount: 38_400,
        share: 1.0,
    },
    ProductRow {
        label: "Team seats",
        amount: 24_150,
        share: 0.63,
    },
    ProductRow {
        label: "Monthly plan",
        amount: 18_920,
        share: 0.49,
    },
    ProductRow {
        label: "Add-ons",
        amount: 9_640,
        share: 0.25,
    },
];

#[derive(Default)]
struct AnalyticsState {
    period: Period,
    toast: Option<SharedString>,
}

fn hex(rgb: u32) -> Hsla {
    Rgba {
        r: ((rgb >> 16) & 0xff) as f32 / 255.,
        g: ((rgb >> 8) & 0xff) as f32 / 255.,
        b: (rgb & 0xff) as f32 / 255.,
        a: 1.,
    }
    .into()
}

fn format_commas(n: i64) -> String {
    let s = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    let len = s.len();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 { format!("-{out}") } else { out }
}

fn format_usd_full(v: f64) -> String {
    format!("${}", format_commas(v.round() as i64))
}

fn format_usd_compact(v: f64) -> String {
    if !v.is_finite() {
        return "$0".to_owned();
    }
    let abs = v.abs();
    let sign = if v < 0.0 { "-" } else { "" };
    if abs >= 1e6 {
        let s = format!("{:.1}", abs / 1e6);
        format!("{sign}${}M", s.strip_suffix(".0").unwrap_or(&s))
    } else if abs >= 1e3 {
        let s = format!("{:.1}", abs / 1e3);
        format!("{sign}${}k", s.strip_suffix(".0").unwrap_or(&s))
    } else {
        format!("{sign}${}", abs.round() as i64)
    }
}

fn format_count_compact(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_owned();
    }
    let abs = v.abs();
    if abs >= 1e3 {
        let s = format!("{:.1}", v / 1e3);
        format!("{}k", s.strip_suffix(".0").unwrap_or(&s))
    } else {
        format!("{}", v.round() as i64)
    }
}

fn scale_values(base: &[f64], period: Period, series_idx: usize) -> Vec<f64> {
    let f = period.factor();
    base.iter()
        .enumerate()
        .map(|(i, &v)| {
            let jitter = if period == Period::Days7 {
                1.0
            } else {
                1.0 + 0.09 * ((i as f64) * 1.7 + (series_idx as f64)).sin()
            };
            (v * f * jitter).round()
        })
        .collect()
}

fn render_sparkline(values: &'static [f32], color: Hsla, flat: bool) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, _, window, _| {
            if values.len() < 2 {
                return;
            }
            let min = values.iter().copied().fold(f32::INFINITY, f32::min);
            let max = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let span = (max - min).max(1.0);
            let w: f32 = bounds.size.width.into();
            let h: f32 = bounds.size.height.into();
            let ox: f32 = bounds.origin.x.into();
            let oy: f32 = bounds.origin.y.into();

            let mut pb = PathBuilder::stroke(px(1.5));
            for (i, &v) in values.iter().enumerate() {
                let x = ox + (i as f32 / (values.len() - 1) as f32) * w;
                let y = if flat {
                    oy + h * 0.5
                } else {
                    oy + h - 1.0 - ((v - min) / span) * (h - 2.0)
                };
                let pt = point(px(x), px(y));
                if i == 0 {
                    pb.move_to(pt);
                } else {
                    pb.line_to(pt);
                }
            }
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .w(px(40.))
    .h(px(14.))
}

/// Revenue analytics dashboard screen (`analytics`).
#[derive(IntoElement)]
pub struct AnalyticsScreen {
    id: ElementId,
    workspace: SharedString,
    loading: bool,
    empty: bool,
    layout: ShellLayout,
    width: Option<Pixels>,
    height: Option<Pixels>,
    freeze: Option<Duration>,
}

impl AnalyticsScreen {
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

impl RenderOnce for AnalyticsScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = ShellLook::from_theme(RiffTheme::global(cx));
        let id_str = self.id.to_string();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| AnalyticsState::default());
        let snap = state.read(cx);
        let period = snap.period;
        let toast = snap.toast.clone();

        let is_empty = self.empty && !self.loading;
        let factor = period.factor();
        let labels = period.labels();

        let nav = vec![
            ShellNavItem::new("Home", "icons/house.svg"),
            ShellNavItem::new("Revenue", "icons/chart-bar.svg"),
            ShellNavItem::new("Invoices", "icons/receipt.svg").count(12),
            ShellNavItem::new("Payouts", "icons/wallet.svg"),
            ShellNavItem::new("Customers", "icons/users.svg"),
        ];
        let groups = vec![ShellGroup::new(
            "Channels",
            vec![
                ShellNavItem::new("Online store", "icons/globe.svg"),
                ShellNavItem::new("Marketplace", "icons/store.svg"),
                ShellNavItem::new("Wholesale", "icons/wallet.svg"),
                ShellNavItem::new("Subscriptions", "icons/repeat.svg"),
            ],
        )];

        // Sticky page header inside the panel.
        let state_period = state.clone();
        let state_export = state.clone();
        let state_save = state.clone();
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
                    .text_size(px(13.))
                    .child(div().text_color(look.muted).child("Analytics"))
                    .child(div().text_color(look.faint).child("/"))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child("Revenue"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .id(SharedString::from(format!("{id_str}-period")))
                            .h(px(28.))
                            .px(px(10.))
                            .rounded(px(9.))
                            .bg(look.card)
                            .shadow(look.card_shadow.clone())
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .cursor(CursorStyle::PointingHand)
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .on_click(move |_, _, cx| {
                                state_period.update(cx, |st, cx| {
                                    st.period = st.period.next();
                                    cx.notify();
                                });
                            })
                            .child(
                                svg()
                                    .path("icons/calendar.svg")
                                    .size(px(14.))
                                    .text_color(look.muted),
                            )
                            .child(period.label())
                            .child(
                                svg()
                                    .path("icons/chevron-down.svg")
                                    .size(px(12.))
                                    .text_color(look.faint),
                            ),
                    )
                    .child(
                        Button::new(SharedString::from(format!("{id_str}-export")))
                            .label("Export")
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Sm)
                            .icon(ButtonIcon::path("icons/download.svg"))
                            .on_click(move |_, _, cx| {
                                state_export.update(cx, |st, cx| {
                                    st.toast = Some("Export started".into());
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new(SharedString::from(format!("{id_str}-save")))
                            .label("Save as report")
                            .size(ButtonSize::Sm)
                            .on_click(move |_, _, cx| {
                                state_save.update(cx, |st, cx| {
                                    st.toast = Some("Saved to Reports".into());
                                    cx.notify();
                                });
                            }),
                    ),
            );

        // Body content.
        let mut content = div()
            .flex_1()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(12.))
            .px(px(16.))
            .pb(px(16.));

        if is_empty {
            let state_conn = state.clone();
            content = content.justify_center().items_center().child(
                EmptyState::new("No revenue yet")
                    .icon(ButtonIcon::path("icons/chart-bar.svg"))
                    .text("Key figures, channels and top products show up here once your first orders come in.")
                    .action(
                        Button::new(SharedString::from(format!("{id_str}-connect"))).label("Connect store")
                        .variant(ButtonVariant::Secondary)
                        .size(ButtonSize::Sm)
                        .icon(ButtonIcon::path("icons/store.svg"))
                        .on_click(move |_, _, cx| {
                            state_conn.update(cx, |st, cx| {
                                st.toast = Some("Store connected".into());
                                cx.notify();
                            });
                        }),
                    ),
            );
        } else {
            // Top 4 inline stat cards.
            let gross_val = format_usd_full(96_412.0 * factor);
            let cust_val = format_commas((2847.0 * factor.sqrt()).round() as i64);
            let conv_val = format!("{:.2}%", 3.24 + (factor - 1.0) * 0.012);
            let ref_val = format!("{:.1}%", 1.8 + (factor - 1.0) * 0.008);

            let top_stats: [(&str, String, f64, bool, &[f64]); 4] = [
                (
                    "Gross revenue",
                    gross_val,
                    12.5,
                    false,
                    &[5., 7., 6., 8., 7., 9., 10.],
                ),
                (
                    "Active customers",
                    cust_val,
                    8.2,
                    false,
                    &[6., 6., 7., 7., 8., 8., 9.],
                ),
                (
                    "Conversion",
                    conv_val,
                    0.4,
                    false,
                    &[7., 5., 6., 8., 6., 7., 8.],
                ),
                (
                    "Refund rate",
                    ref_val,
                    -0.3,
                    true,
                    &[9., 8., 8., 6., 7., 5., 4.],
                ),
            ];

            let mut stats_row = div().w_full().flex().gap(px(12.));
            for (idx, (lbl, val, delta, lower_good, bars)) in top_stats.into_iter().enumerate() {
                let mut card =
                    StatCard::new(SharedString::from(format!("{id_str}-stat-{idx}")), lbl, val)
                        .layout(StatCardLayout::Inline)
                        .change(delta)
                        .lower_is_better(lower_good)
                        .loading(self.loading)
                        .skel_chart_height(px(22.));
                if !self.loading {
                    let chart =
                        TrendChart::new(SharedString::from(format!("{id_str}-stat-bar-{idx}")))
                            .variant(TrendChartVariant::Bar)
                            .axis(TrendChartAxis::None)
                            .tooltip(false)
                            .height(px(22.))
                            .labels(labels.iter().copied())
                            .series(
                                [TrendSeries::new(lbl, bars.iter().copied()).color(look.faint)],
                            );
                    card = card.chart(chart);
                }
                stats_row = stats_row.child(div().flex_1().min_w_0().child(card));
            }
            content = content.child(stats_row);

            // Middle row: Revenue by channel + Revenue breakdown (340px).
            let rev_chart_card = if self.loading {
                StatCard::new(
                    SharedString::from(format!("{id_str}-rev-channel")),
                    "Revenue by channel",
                    0.0,
                )
                .change(0.0)
                .loading(true)
                .skel_chart_height(px(184.))
            } else {
                let series = vec![
                    TrendSeries::new(
                        "Organic",
                        scale_values(
                            &[4200., 4700., 3900., 4600., 5400., 5100., 5900.],
                            period,
                            0,
                        ),
                    )
                    .color(hex(0x4fb0fe)),
                    TrendSeries::new(
                        "Paid ads",
                        scale_values(
                            &[3600., 3300., 4400., 4800., 4000., 4500., 4200.],
                            period,
                            1,
                        ),
                    )
                    .color(hex(0xee3e9e)),
                    TrendSeries::new(
                        "Referral",
                        scale_values(
                            &[1800., 2300., 2000., 1500., 2400., 2200., 2700.],
                            period,
                            2,
                        ),
                    )
                    .color(hex(0xa651f0)),
                    TrendSeries::new(
                        "Email",
                        scale_values(
                            &[1200., 1100., 1700., 2100., 1600., 1300., 1500.],
                            period,
                            3,
                        ),
                    )
                    .color(hex(0x13b3a0)),
                ];
                let chart = TrendChart::new(SharedString::from(format!("{id_str}-rev-trend")))
                    .variant(TrendChartVariant::Line)
                    .height(px(184.))
                    .labels(labels.iter().copied())
                    .format(format_usd_compact)
                    .series(series);
                StatCard::new(
                    SharedString::from(format!("{id_str}-rev-channel")),
                    "Revenue by channel",
                    96_400.0 * factor,
                )
                .format(format_usd_compact)
                .change((7_900.0 * factor).round())
                .change_format(format_usd_compact)
                .footer_text("Top 4 channels")
                .chart(chart)
            };

            let mut breakdown_card = div()
                .w(px(340.))
                .flex_none()
                .px(px(16.))
                .py(px(14.))
                .rounded(px(12.))
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .child("Revenue breakdown"),
                );

            let mut bd_list = div().mt(px(12.)).mx(px(-6.)).flex().flex_col();
            if self.loading {
                for (i, w) in [88., 72., 64., 76., 56., 92.].into_iter().enumerate() {
                    let vw = [64., 52., 52., 48., 48., 64.][i];
                    bd_list = bd_list.child(
                        div()
                            .h(px(38.))
                            .px(px(8.))
                            .rounded(px(8.))
                            .when(i % 2 == 1, |el| el.bg(look.hover))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.))
                            .child(Skeleton::new().width(px(w)).height(px(10.)))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.))
                                    .child(Skeleton::new().width(px(vw)).height(px(10.)))
                                    .child(
                                        Skeleton::new()
                                            .width(px(40.))
                                            .height(px(14.))
                                            .radius(px(4.)),
                                    ),
                            ),
                    );
                }
            } else {
                for (i, row) in BREAKDOWN_ROWS.iter().enumerate() {
                    let scaled = (row.amount as f64 * factor).round() as i64;
                    let val_str = if row.negative {
                        format!("−${}", format_commas(scaled))
                    } else {
                        format!("${}", format_commas(scaled))
                    };
                    let spark_color = match row.tone {
                        SparkTone::Up => look.success,
                        SparkTone::Down => look.danger,
                        SparkTone::Flat => look.faint,
                    };
                    bd_list = bd_list.child(
                        div()
                            .h(px(38.))
                            .px(px(8.))
                            .rounded(px(8.))
                            .when(i % 2 == 1, |el| el.bg(look.hover))
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .text_size(px(13.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(look.muted)
                                    .child(row.label),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child(val_str),
                            )
                            .child(render_sparkline(
                                row.spark,
                                spark_color,
                                matches!(row.tone, SparkTone::Flat),
                            )),
                    );
                }
            }
            breakdown_card = breakdown_card.child(bd_list);

            content = content.child(
                div()
                    .w_full()
                    .flex()
                    .items_stretch()
                    .gap(px(12.))
                    .child(div().flex_1().min_w_0().child(rev_chart_card))
                    .child(breakdown_card),
            );

            // Bottom 3-column row: Top products + Sessions over time + Average order value.
            let mut products_card = div()
                .flex_1()
                .min_w_0()
                .px(px(16.))
                .py(px(14.))
                .rounded(px(12.))
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .child("Top products"),
                );

            if self.loading {
                for (i, pct) in [1.0f32, 0.72, 0.54, 0.36].into_iter().enumerate() {
                    let lw = [92., 76., 100., 60.][i];
                    products_card = products_card.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(7.))
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .child(Skeleton::new().width(px(lw)).height(px(10.)))
                                    .child(Skeleton::new().width(px(56.)).height(px(10.))),
                            )
                            .child(
                                div()
                                    .w(relative(pct))
                                    .child(Skeleton::new().height(px(6.)).radius(px(3.))),
                            ),
                    );
                }
            } else {
                for prod in TOP_PRODUCTS {
                    let val_str = format_usd_full(prod.amount as f64 * factor);
                    products_card = products_card.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(7.))
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .gap(px(12.))
                                    .text_size(px(13.))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_color(look.muted)
                                            .child(prod.label),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.ink)
                                            .child(val_str),
                                    ),
                            )
                            .child(
                                div()
                                    .w(relative(prod.share))
                                    .h(px(6.))
                                    .rounded(px(3.))
                                    .bg(hex(0x4fb0fe)),
                            ),
                    );
                }
            }

            let sessions_card = if self.loading {
                StatCard::new(
                    SharedString::from(format!("{id_str}-sessions")),
                    "Sessions over time",
                    0.0,
                )
                .change(0.0)
                .footer_text(period.footer_compare())
                .loading(true)
                .skel_chart_height(px(132.))
            } else {
                let s_chart = TrendChart::new(SharedString::from(format!("{id_str}-sess-chart")))
                    .variant(TrendChartVariant::Line)
                    .height(px(132.))
                    .labels(labels.iter().copied())
                    .format(format_count_compact)
                    .series([
                        TrendSeries::new(
                            "This week",
                            scale_values(
                                &[1820., 2140., 1960., 2480., 2710., 2390., 2950.],
                                period,
                                0,
                            ),
                        )
                        .color(hex(0x4fb0fe)),
                        TrendSeries::new(
                            "Last week",
                            scale_values(
                                &[1650., 1720., 1880., 1790., 2010., 1940., 2100.],
                                period,
                                1,
                            ),
                        )
                        .color(hex(0xa6d7fe)),
                    ]);
                StatCard::new(
                    SharedString::from(format!("{id_str}-sessions")),
                    "Sessions over time",
                    16_400.0 * factor,
                )
                .format(format_count_compact)
                .change((2_340.0 * factor).round())
                .change_format(format_count_compact)
                .footer_text(period.footer_compare())
                .chart(s_chart)
            };

            let aov_card = if self.loading {
                StatCard::new(
                    SharedString::from(format!("{id_str}-aov")),
                    "Average order value",
                    0.0,
                )
                .change(0.0)
                .footer_text(period.footer_compare())
                .loading(true)
                .skel_chart_height(px(132.))
            } else {
                let fmt_aov = |v: f64| format!("${}", v.round() as i64);
                let a_chart = TrendChart::new(SharedString::from(format!("{id_str}-aov-chart")))
                    .variant(TrendChartVariant::Line)
                    .height(px(132.))
                    .labels(labels.iter().copied())
                    .format(fmt_aov)
                    .series([
                        TrendSeries::new("This week", [118., 124., 121., 132., 129., 137., 141.])
                            .color(hex(0x4fb0fe)),
                        TrendSeries::new("Last week", [112., 115., 119., 117., 121., 120., 124.])
                            .color(hex(0xa6d7fe)),
                    ]);
                StatCard::new(
                    SharedString::from(format!("{id_str}-aov")),
                    "Average order value",
                    141.0,
                )
                .format(fmt_aov)
                .change(17.0)
                .change_format(fmt_aov)
                .footer_text(period.footer_compare())
                .chart(a_chart)
            };

            content = content.child(
                div()
                    .w_full()
                    .flex()
                    .items_stretch()
                    .gap(px(12.))
                    .child(products_card)
                    .child(div().flex_1().min_w_0().child(sessions_card))
                    .child(div().flex_1().min_w_0().child(aov_card)),
            );
        }

        let mut shell = AppShell::new(SharedString::from(format!("{id_str}-shell")))
            .layout(self.layout)
            .workspace(self.workspace)
            .user(ShellUser::new("Alex Morgan"))
            .active("Revenue")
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
            AnalyticsScreen::new("analytics-test")
                .empty(self.empty)
                .loading(self.loading)
                .width(px(1180.))
                .height(px(740.))
        }
    }

    #[gpui_kit::test]
    fn renders_analytics_light_dark_and_empty(cx: &mut TestAppContext) {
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
