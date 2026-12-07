//! Metrics Dashboard — interactive sales overview composing four selectable
//! [`StatCard`] KPI tabs, one [`TrendChart`] switching between area and bars
//! with a previous-period compare toggle, and top products / channels revenue lists.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, FontWeight, Hsla, InteractiveElement,
    IntoElement, MouseButton, ParentElement, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, canvas, div, font, point, px,
    relative,
};

use crate::civil::CivilDate;
use crate::paint::{hex, tabular_figures, tracked_font_text_el};
use crate::stat_card::StatCard;
use crate::theme::RiffTheme;
use crate::trend_chart::{TrendChart, TrendChartVariant, TrendSeries};

use style::{Look, MEDIUM_BP, NARROW_BP};

/// Supported time ranges in [`MetricsDashboard`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MetricsRange {
    Week,
    #[default]
    Month,
    Quarter,
}

impl MetricsRange {
    pub fn key(self) -> &'static str {
        match self {
            Self::Week => "7d",
            Self::Month => "30d",
            Self::Quarter => "90d",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Week => "Week",
            Self::Month => "Month",
            Self::Quarter => "Quarter",
        }
    }

    pub fn days(self) -> usize {
        match self {
            Self::Week => 7,
            Self::Month => 30,
            Self::Quarter => 90,
        }
    }
}

/// Selectable KPI metric in [`MetricsDashboard`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MetricsMetric {
    #[default]
    Revenue,
    Orders,
    Aov,
    Refunds,
}

impl MetricsMetric {
    pub fn key(self) -> &'static str {
        match self {
            Self::Revenue => "revenue",
            Self::Orders => "orders",
            Self::Aov => "aov",
            Self::Refunds => "refunds",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Revenue => "Revenue",
            Self::Orders => "Orders",
            Self::Aov => "Avg. order",
            Self::Refunds => "Refund rate",
        }
    }

    pub fn zoom(self) -> bool {
        matches!(self, Self::Aov | Self::Refunds)
    }

    pub fn lower_is_better(self) -> bool {
        matches!(self, Self::Refunds)
    }
}

/// One daily record in [`MetricsDashboard`].
#[derive(Clone, Copy, Debug)]
pub struct MetricsDay {
    pub date: CivilDate,
    pub revenue: f64,
    pub orders: f64,
    pub refunded: f64,
}

impl MetricsDay {
    pub fn new(date: CivilDate, revenue: f64, orders: f64, refunded: f64) -> Self {
        Self {
            date,
            revenue,
            orders,
            refunded,
        }
    }
}

/// One product or channel share row (`share` in `0.0..=1.0`).
#[derive(Clone, Debug)]
pub struct MetricsShareRow {
    pub name: SharedString,
    pub share: f64,
}

impl MetricsShareRow {
    pub fn new(name: impl Into<SharedString>, share: f64) -> Self {
        Self {
            name: name.into(),
            share,
        }
    }
}

type ExportCb = Arc<dyn Fn(MetricsRange, MetricsMetric, &mut Window, &mut App) + 'static>;

fn finite_or_zero(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

fn aggregate(slice: &[MetricsDay], metric: MetricsMetric) -> f64 {
    let rev: f64 = slice.iter().map(|d| finite_or_zero(d.revenue)).sum();
    let ord: f64 = slice.iter().map(|d| finite_or_zero(d.orders)).sum();
    let refd: f64 = slice.iter().map(|d| finite_or_zero(d.refunded)).sum();
    match metric {
        MetricsMetric::Revenue => rev,
        MetricsMetric::Orders => ord,
        MetricsMetric::Aov => {
            if ord > 0.0 {
                rev / ord
            } else {
                0.0
            }
        }
        MetricsMetric::Refunds => {
            if ord > 0.0 {
                (refd / ord) * 100.0
            } else {
                0.0
            }
        }
    }
}

fn currency_symbol(code: &str) -> &str {
    match code {
        "USD" => "$",
        "EUR" => "€",
        "GBP" => "£",
        "JPY" | "CNY" => "¥",
        _ => "$",
    }
}

fn commas_i64(n: i64) -> String {
    let neg = n < 0;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    let len = digits.len();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn trim_dec(v: f64, max_dec: usize) -> String {
    let factor = 10f64.powi(max_dec as i32);
    let r = (v * factor).round() / factor;
    let s = format!("{r:.max_dec$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        s
    }
}

pub(crate) fn format_md_value(metric: MetricsMetric, v: f64, currency: &str) -> String {
    if !v.is_finite() {
        return "—".to_owned();
    }
    let sym = currency_symbol(currency);
    match metric {
        MetricsMetric::Refunds => format!("{v:.1}%"),
        MetricsMetric::Aov => {
            let neg = v < 0.0;
            let cents = (v.abs() * 100.0).round() as u64;
            let whole = (cents / 100) as i64;
            let rem = cents % 100;
            format!(
                "{}{sym}{}.{rem:02}",
                if neg { "-" } else { "" },
                commas_i64(whole)
            )
        }
        MetricsMetric::Revenue => {
            let r = v.round() as i64;
            if r < 0 {
                format!("-{sym}{}", commas_i64(r.abs()))
            } else {
                format!("{sym}{}", commas_i64(r))
            }
        }
        MetricsMetric::Orders => commas_i64(v.round() as i64),
    }
}

pub(crate) fn format_md_card_value(metric: MetricsMetric, v: f64, currency: &str) -> String {
    if !v.is_finite() {
        return "—".to_owned();
    }
    if metric != MetricsMetric::Refunds && v.abs() >= 1e6 {
        let sym = if metric == MetricsMetric::Orders {
            ""
        } else {
            currency_symbol(currency)
        };
        let abs = v.abs();
        let neg = if v < 0.0 { "-" } else { "" };
        if abs >= 1e9 {
            format!("{neg}{sym}{}B", trim_dec(abs / 1e9, 2))
        } else {
            format!("{neg}{sym}{}M", trim_dec(abs / 1e6, 2))
        }
    } else {
        format_md_value(metric, v, currency)
    }
}

pub(crate) fn format_md_axis(metric: MetricsMetric, v: f64, currency: &str) -> String {
    if !v.is_finite() {
        return "0".to_owned();
    }
    let rounded = if v.abs() < 10.0 {
        (v * 10.0).round() / 10.0
    } else {
        v.round()
    };
    let compact = |x: f64| -> String {
        let abs = x.abs();
        let neg = if x < 0.0 { "-" } else { "" };
        if abs >= 1e9 {
            format!("{neg}{}B", trim_dec(abs / 1e9, 1))
        } else if abs >= 1e6 {
            format!("{neg}{}M", trim_dec(abs / 1e6, 1))
        } else if abs >= 1e3 {
            format!("{neg}{}K", trim_dec(abs / 1e3, 1))
        } else {
            trim_dec(x, 1)
        }
    };
    let sym = currency_symbol(currency);
    match metric {
        MetricsMetric::Refunds => format!("{}%", compact(rounded)),
        MetricsMetric::Revenue | MetricsMetric::Aov => {
            if rounded < 0.0 {
                format!("-{sym}{}", compact(rounded.abs()))
            } else {
                format!("{sym}{}", compact(rounded))
            }
        }
        MetricsMetric::Orders => compact(rounded),
    }
}

fn format_weekday_short_no_year(d: CivilDate) -> String {
    const WD: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    format!("{}, {}", WD[d.weekday() as usize], d.format_short_no_year())
}

fn default_sample_days() -> Vec<MetricsDay> {
    let mut seed: u64 = 7;
    let mut next_rand = || -> f64 {
        seed = (seed * 16807) % 2_147_483_647;
        (seed - 1) as f64 / 2_147_483_646.0
    };
    let end = CivilDate::new(2026, 3, 9).expect("valid date");
    const DOW_MULT: [f64; 7] = [1.22, 0.82, 0.86, 0.90, 0.96, 1.10, 1.30];
    (0..180)
        .map(|i| {
            let d = end.add_days(i - 179);
            let base = 92.0 + i as f64 * 0.32;
            let mult = DOW_MULT[d.weekday() as usize];
            let orders = (base * mult * (0.88 + next_rand() * 0.24)).round();
            let aov = 61.0 + i as f64 * 0.03 + (next_rand() - 0.5) * 8.0;
            let revenue = (orders * aov).round();
            let refunded =
                (orders * (0.026 - i as f64 * 3e-5 + (next_rand() - 0.5) * 0.012)).round();
            MetricsDay::new(d, revenue, orders, refunded)
        })
        .collect()
}

fn default_products() -> Vec<MetricsShareRow> {
    vec![
        MetricsShareRow::new("Linen overshirt", 0.22),
        MetricsShareRow::new("Everyday tote", 0.16),
        MetricsShareRow::new("Merino crew", 0.13),
        MetricsShareRow::new("Canvas sneaker", 0.09),
        MetricsShareRow::new("Wool beanie", 0.06),
    ]
}

fn default_channels() -> Vec<MetricsShareRow> {
    vec![
        MetricsShareRow::new("Online store", 0.46),
        MetricsShareRow::new("Instagram", 0.21),
        MetricsShareRow::new("Marketplace", 0.14),
        MetricsShareRow::new("Wholesale", 0.11),
        MetricsShareRow::new("Pop-up", 0.05),
    ]
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChartKind {
    Line,
    Bars,
}

struct DashboardState {
    range: MetricsRange,
    metric: MetricsMetric,
    compare: bool,
    kind: ChartKind,
    exported: bool,
    root_width: Cell<Pixels>,
}

/// Interactive sales metrics dashboard composing [`StatCard`] and [`TrendChart`].
#[derive(IntoElement)]
pub struct MetricsDashboard {
    id: ElementId,
    title: SharedString,
    site: SharedString,
    default_range: MetricsRange,
    default_metric: MetricsMetric,
    data: Option<Vec<MetricsDay>>,
    products: Option<Vec<MetricsShareRow>>,
    channels: Option<Vec<MetricsShareRow>>,
    currency: SharedString,
    on_export: Option<ExportCb>,
}

impl MetricsDashboard {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            title: "Sales".into(),
            site: "Northwind Store".into(),
            default_range: MetricsRange::Month,
            default_metric: MetricsMetric::Revenue,
            data: None,
            products: None,
            channels: None,
            currency: "USD".into(),
            on_export: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn site(mut self, site: impl Into<SharedString>) -> Self {
        self.site = site.into();
        self
    }

    pub fn default_range(mut self, range: MetricsRange) -> Self {
        self.default_range = range;
        self
    }

    pub fn default_metric(mut self, metric: MetricsMetric) -> Self {
        self.default_metric = metric;
        self
    }

    pub fn data(mut self, days: impl IntoIterator<Item = MetricsDay>) -> Self {
        self.data = Some(days.into_iter().collect());
        self
    }

    pub fn products(mut self, rows: impl IntoIterator<Item = MetricsShareRow>) -> Self {
        self.products = Some(rows.into_iter().collect());
        self
    }

    pub fn channels(mut self, rows: impl IntoIterator<Item = MetricsShareRow>) -> Self {
        self.channels = Some(rows.into_iter().collect());
        self
    }

    pub fn currency(mut self, currency: impl Into<SharedString>) -> Self {
        self.currency = currency.into();
        self
    }

    pub fn on_export(
        mut self,
        cb: impl Fn(MetricsRange, MetricsMetric, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_export = Some(Arc::new(cb));
        self
    }
}

fn export_icon(color: Hsla, exported: bool) -> AnyElement {
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (y / 24.0),
                        )
                    };
                    if exported {
                        let mut pb = PathBuilder::stroke(px(1.5));
                        pb.move_to(pt(5.0, 12.5));
                        pb.line_to(pt(9.5, 17.0));
                        pb.line_to(pt(19.0, 7.5));
                        if let Ok(p) = pb.build() {
                            window.paint_path(p, color);
                        }
                    } else {
                        let mut pb = PathBuilder::stroke(px(1.5));
                        pb.move_to(pt(12.0, 4.0));
                        pb.line_to(pt(12.0, 15.0));
                        if let Ok(p) = pb.build() {
                            window.paint_path(p, color);
                        }
                        let mut pb2 = PathBuilder::stroke(px(1.5));
                        pb2.move_to(pt(7.5, 10.5));
                        pb2.line_to(pt(12.0, 15.0));
                        pb2.line_to(pt(16.5, 10.5));
                        if let Ok(p) = pb2.build() {
                            window.paint_path(p, color);
                        }
                        let mut pb3 = PathBuilder::stroke(px(1.5));
                        pb3.move_to(pt(5.0, 19.5));
                        pb3.line_to(pt(19.0, 19.5));
                        if let Ok(p) = pb3.build() {
                            window.paint_path(p, color);
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn line_chart_icon(color: Hsla, fill_bg: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (y / 24.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.3));
                    pb.move_to(pt(3.5, 16.5));
                    pb.line_to(pt(9.0, 11.0));
                    pb.line_to(pt(13.0, 14.5));
                    pb.line_to(pt(20.5, 6.5));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                    for (cx, cy) in [(9.0f32, 11.0f32), (13.0, 14.5)] {
                        let center = pt(cx, cy);
                        let r_outer = b.size.width * (2.2 / 24.0);
                        let r_inner = b.size.width * (1.2 / 24.0);
                        for (r, col) in [(r_outer, color), (r_inner, fill_bg)] {
                            let steps = 16;
                            let mut cb = PathBuilder::fill();
                            for i in 0..=steps {
                                let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
                                let p = point(center.x + r * a.cos(), center.y + r * a.sin());
                                if i == 0 {
                                    cb.move_to(p);
                                } else {
                                    cb.line_to(p);
                                }
                            }
                            if let Ok(p) = cb.build() {
                                window.paint_path(p, col);
                            }
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn bar_chart_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (y / 24.0),
                        )
                    };
                    for (x, y0) in [(5.5, 13.5), (10.0, 8.0), (14.5, 10.5), (19.0, 5.0)] {
                        let mut pb = PathBuilder::stroke(px(1.5));
                        pb.move_to(pt(x, 19.5));
                        pb.line_to(pt(x, y0));
                        if let Ok(p) = pb.build() {
                            window.paint_path(p, color);
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

impl RenderOnce for MetricsDashboard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);

        let init_range = self.default_range;
        let init_metric = self.default_metric;
        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                DashboardState {
                    range: init_range,
                    metric: init_metric,
                    compare: false,
                    kind: ChartKind::Line,
                    exported: false,
                    root_width: Cell::new(px(0.)),
                }
            });
        let (range, metric, compare, kind, exported, root_w) = {
            let s = state.read(cx);
            (
                s.range,
                s.metric,
                s.compare,
                s.kind,
                s.exported,
                s.root_width.get(),
            )
        };

        let medium = root_w > px(0.) && root_w <= MEDIUM_BP;
        let narrow = root_w > px(0.) && root_w <= NARROW_BP;

        let days_all = self.data.unwrap_or_else(default_sample_days);
        let products = self.products.unwrap_or_else(default_products);
        let channels = self.channels.unwrap_or_else(default_channels);
        let currency = self.currency;

        let span = range.days();
        let len = days_all.len();
        let cur_start = len.saturating_sub(span);
        let prev_start = len.saturating_sub(span * 2);
        let cur_slice = &days_all[cur_start..];
        let prev_slice = &days_all[prev_start..cur_start];
        let has_prev = !prev_slice.is_empty() && prev_slice.len() == cur_slice.len();

        let total_revenue = aggregate(cur_slice, MetricsMetric::Revenue);

        // Bucket series (weekly for Quarter > 31 days, daily otherwise)
        let step = if span > 31 { 7 } else { 1 };
        let mut chart_labels = Vec::new();
        let mut chart_tips = Vec::new();
        let mut chart_cur = Vec::new();
        let mut chart_prev = Vec::new();
        let mut i = 0;
        while i < cur_slice.len() {
            let c_chunk = &cur_slice[i..(i + step).min(cur_slice.len())];
            let p_chunk = if i < prev_slice.len() {
                &prev_slice[i..(i + step).min(prev_slice.len())]
            } else {
                &[]
            };
            let d = c_chunk[0].date;
            let short = d.format_short_no_year();
            chart_labels.push(SharedString::from(short.clone()));
            chart_tips.push(SharedString::from(if step > 1 {
                format!("Week of {short}")
            } else {
                format_weekday_short_no_year(d)
            }));
            chart_cur.push(Some(aggregate(c_chunk, metric)));
            chart_prev.push(if p_chunk.is_empty() {
                None
            } else {
                Some(aggregate(p_chunk, metric))
            });
            i += step;
        }

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Top bar
        let mut title_font = font(theme.font_family.clone());
        title_font.weight = FontWeight::SEMIBOLD;
        let title_el = tracked_font_text_el(
            self.title.clone(),
            title_font,
            px(15.),
            px(18.),
            px(15. * -0.01),
            look.ink,
            window,
        );
        let site_txt = if self.site.is_empty() {
            format!("Last {span} days")
        } else {
            format!("{} · Last {span} days", self.site)
        };

        let mut range_sw = div()
            .p(px(3.))
            .rounded(look.ctrl_radius)
            .bg(look.track)
            .flex()
            .when(narrow, |d| d.flex_1());

        for r in [
            MetricsRange::Week,
            MetricsRange::Month,
            MetricsRange::Quarter,
        ] {
            let on = range == r;
            let st_r = state.clone();
            range_sw = range_sw.child(
                div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("rng-{}", r.key()),
                    )))
                    .role(Role::Button)
                    .aria_label(r.label())
                    .test_support()
                    .when(narrow, |d| d.flex_1())
                    .when(!narrow, |d| d.w(px(64.)))
                    .h(px(28.))
                    .rounded(look.thumb_radius)
                    .when(on, |d| d.bg(look.thumb).shadow(look.thumb_shadow.clone()))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if on { look.ink } else { look.muted })
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        st_r.update(cx, |s, cx| {
                            s.range = r;
                            cx.notify();
                        });
                    })
                    .child(r.label()),
            );
        }

        let st_exp = state.clone();
        let on_exp = self.on_export.clone();
        let chip_hov = look.chip_hover;
        let export_btn = div()
            .id(ElementId::from((self.id.clone(), "export")))
            .role(Role::Button)
            .aria_label(if exported { "Exported" } else { "Export" })
            .test_support()
            .h(px(34.))
            .pl(px(10.))
            .pr(px(12.))
            .rounded(look.ctrl_radius)
            .bg(look.chip)
            .shadow(look.export_shadow.clone())
            .hover(move |s| s.bg(chip_hov))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(look.ink)
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                st_exp.update(cx, |s, cx| {
                    s.exported = true;
                    cx.notify();
                });
                if let Some(cb) = &on_exp {
                    cb(range, metric, window, cx);
                }
            })
            .child(export_icon(look.ink, exported))
            .child(if exported { "Exported" } else { "Export" });

        let bar = div()
            .when(narrow, |d| {
                d.pt(px(12.)).pr(px(4.)).pb(px(12.)).pl(px(10.)).flex_wrap()
            })
            .when(!narrow, |d| {
                d.pt(px(12.)).pr(px(8.)).pb(px(12.)).pl(px(14.))
            })
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .min_w_0()
                    .child(title_el)
                    .child(
                        div()
                            .text_size(px(12.5))
                            .line_height(px(16.))
                            .text_color(look.muted)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(site_txt),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .when(narrow, |d| d.w_full())
                    .when(!narrow, |d| d.flex_none())
                    .child(range_sw)
                    .child(export_btn),
            );

        // 4 KPI cards
        let all_metrics = [
            MetricsMetric::Revenue,
            MetricsMetric::Orders,
            MetricsMetric::Aov,
            MetricsMetric::Refunds,
        ];
        let mut kpi_cards: Vec<AnyElement> = Vec::with_capacity(4);
        for m in all_metrics {
            let cur_v = aggregate(cur_slice, m);
            let prev_v = has_prev.then(|| aggregate(prev_slice, m));
            let is_rate = m == MetricsMetric::Refunds;
            let chg = match prev_v {
                None => None,
                Some(p) if !is_rate && p == 0.0 => None,
                Some(p) if is_rate => Some(cur_v - p),
                Some(p) => Some(((cur_v - p) / p) * 100.0),
            };
            let is_sel = metric == m;
            let cur_code = currency.clone();
            let st_k = state.clone();

            let mut card = StatCard::new(
                ElementId::from((self.id.clone(), format!("kpi-{}", m.key()))),
                m.label(),
                cur_v,
            )
            .format(move |n| format_md_card_value(m, n, cur_code.as_ref()))
            .lower_is_better(m.lower_is_better())
            .selected(is_sel)
            .on_click(move |_, cx| {
                st_k.update(cx, |s, cx| {
                    s.metric = m;
                    cx.notify();
                });
            });
            if let Some(c) = chg {
                card = card.change(c);
            }
            if is_rate {
                card = card.change_format(|d| format!("{d:.1} pts"));
            }
            kpi_cards.push(card.into_any_element());
        }

        let kpis_grid: AnyElement = if medium {
            let mut it = kpi_cards.into_iter();
            let c0 = it.next().unwrap();
            let c1 = it.next().unwrap();
            let c2 = it.next().unwrap();
            let c3 = it.next().unwrap();
            div()
                .mb(px(6.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_stretch()
                        .gap(px(6.))
                        .child(div().flex_1().min_w_0().child(c0))
                        .child(div().flex_1().min_w_0().child(c1)),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_stretch()
                        .gap(px(6.))
                        .child(div().flex_1().min_w_0().child(c2))
                        .child(div().flex_1().min_w_0().child(c3)),
                )
                .into_any_element()
        } else {
            let mut row = div().mb(px(6.)).w_full().flex().items_stretch().gap(px(6.));
            for c in kpi_cards {
                row = row.child(div().flex_1().min_w_0().child(c));
            }
            row.into_any_element()
        };

        // Chart header tools (line/bar switch + compare toggle)
        let st_line = state.clone();
        let st_bars = state.clone();
        let kind_sw = div()
            .p(px(2.))
            .rounded(look.kind_radius)
            .bg(look.track)
            .flex()
            .child(
                div()
                    .id(ElementId::from((self.id.clone(), "kind-line")))
                    .role(Role::Button)
                    .aria_label("Line chart")
                    .test_support()
                    .w(px(30.))
                    .h(px(24.))
                    .rounded(look.thumb_radius)
                    .when(kind == ChartKind::Line, |d| {
                        d.bg(look.thumb).shadow(look.thumb_shadow.clone())
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        st_line.update(cx, |s, cx| {
                            s.kind = ChartKind::Line;
                            cx.notify();
                        });
                    })
                    .child(line_chart_icon(
                        if kind == ChartKind::Line {
                            look.ink
                        } else {
                            look.muted
                        },
                        look.thumb,
                    )),
            )
            .child(
                div()
                    .id(ElementId::from((self.id.clone(), "kind-bars")))
                    .role(Role::Button)
                    .aria_label("Bar chart")
                    .test_support()
                    .w(px(30.))
                    .h(px(24.))
                    .rounded(look.thumb_radius)
                    .when(kind == ChartKind::Bars, |d| {
                        d.bg(look.thumb).shadow(look.thumb_shadow.clone())
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        st_bars.update(cx, |s, cx| {
                            s.kind = ChartKind::Bars;
                            cx.notify();
                        });
                    })
                    .child(bar_chart_icon(if kind == ChartKind::Bars {
                        look.ink
                    } else {
                        look.muted
                    })),
            );

        let st_cmp = state.clone();
        let compare_toggle = div()
            .id(ElementId::from((self.id.clone(), "compare")))
            .role(Role::CheckBox)
            .aria_label("Compare to previous period")
            .test_support()
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(12.5))
            .text_color(look.muted)
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                st_cmp.update(cx, |s, cx| {
                    s.compare = !s.compare;
                    cx.notify();
                });
            })
            .child(
                div()
                    .relative()
                    .w(px(28.))
                    .h(px(16.))
                    .rounded_full()
                    .bg(if compare {
                        look.accent
                    } else {
                        look.switch_off
                    })
                    .child(
                        div()
                            .absolute()
                            .top(px(2.))
                            .left(if compare { px(14.) } else { px(2.) })
                            .w(px(12.))
                            .h(px(12.))
                            .rounded_full()
                            .bg(hex(0xffffff))
                            .shadow(look.knob_shadow),
                    ),
            )
            .child(if medium {
                "Compare"
            } else {
                "Compare to previous period"
            });

        let chart_head = div()
            .mb(px(14.))
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_x(px(12.))
            .gap_y(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.text)
                    .child(div().w(px(14.)).h(px(2.5)).rounded(px(2.)).bg(look.accent))
                    .child(metric.label()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .child(kind_sw)
                    .child(compare_toggle),
            );

        let mut chart_series = Vec::new();
        if compare {
            chart_series
                .push(TrendSeries::from_options("Previous period", chart_prev).previous(true));
        }
        chart_series.push(TrendSeries::from_options(metric.label(), chart_cur).color(look.accent));

        let cur_fmt = currency.clone();
        let cur_ax = currency.clone();
        let trend = TrendChart::new(ElementId::from((self.id.clone(), "trend")))
            .variant(match kind {
                ChartKind::Line => TrendChartVariant::Area,
                ChartKind::Bars => TrendChartVariant::Bar,
            })
            .height(if narrow { px(168.) } else { px(200.) })
            .labels(chart_labels)
            .tooltip_labels(chart_tips)
            .series(chart_series)
            .format(move |v| format_md_value(metric, v, cur_fmt.as_ref()))
            .axis_format(move |v| format_md_axis(metric, v, cur_ax.as_ref()))
            .zero(!metric.zoom())
            .label(SharedString::from(format!(
                "{} over the last {span} days",
                metric.label()
            )))
            .empty_text("No data for this period");

        let chart_sec = div()
            .when(narrow, |d| d.pt(px(14.)).px(px(12.)).pb(px(10.)))
            .when(!narrow, |d| d.py(px(16.)).px(px(18.)))
            .border_b_1()
            .border_color(look.line)
            .child(chart_head)
            .child(trend);

        // Share lists (Top products + Channels)
        let build_list =
            |heading: &'static str, rows: &[MetricsShareRow], empty: &'static str| -> AnyElement {
                let max_share = rows
                    .iter()
                    .map(|r| finite_or_zero(r.share))
                    .fold(0.0f64, f64::max);

                let mut list = div()
                    .flex_1()
                    .min_w_0()
                    .pt(px(14.))
                    .px(px(12.))
                    .pb(px(12.))
                    .child(
                        div()
                            .px(px(8.))
                            .pb(px(8.))
                            .flex()
                            .justify_between()
                            .text_size(px(12.5))
                            .line_height(px(15.))
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child(heading),
                            )
                            .child(div().text_color(look.muted).child("Revenue")),
                    );

                if rows.is_empty() {
                    list = list.child(
                        div()
                            .pt(px(6.))
                            .px(px(8.))
                            .pb(px(8.))
                            .text_size(px(13.))
                            .text_color(look.muted)
                            .child(empty),
                    );
                } else {
                    let mut ul = div().flex().flex_col().gap(px(2.));
                    for row in rows {
                        let sh = finite_or_zero(row.share);
                        let w_frac = if max_share > 0.0 {
                            (sh / max_share).clamp(0.0, 1.0) as f32
                        } else {
                            0.0
                        };
                        let rev_str = format_md_value(
                            MetricsMetric::Revenue,
                            total_revenue * sh,
                            currency.as_ref(),
                        );
                        ul = ul.child(
                            div()
                                .relative()
                                .min_h(px(32.))
                                .py(px(6.))
                                .px(px(8.))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(12.))
                                .text_size(px(13.))
                                .line_height(px(20.))
                                .child(
                                    div()
                                        .absolute()
                                        .top_0()
                                        .bottom_0()
                                        .left_0()
                                        .w(relative(w_frac))
                                        .rounded(px(8.))
                                        .bg(look.bar),
                                )
                                .child(
                                    div()
                                        .relative()
                                        .min_w_0()
                                        .text_color(look.text)
                                        .child(row.name.clone()),
                                )
                                .child(
                                    div()
                                        .relative()
                                        .flex_none()
                                        .font(tnum_font.clone())
                                        .text_color(look.ink)
                                        .child(rev_str),
                                ),
                        );
                    }
                    list = list.child(ul);
                }
                list.into_any_element()
            };

        let left_list = build_list("Top products", &products, "No products yet");
        let right_list = build_list("Channels", &channels, "No channels yet");

        let lists_sec = if medium {
            div()
                .w_full()
                .flex()
                .flex_col()
                .child(left_list)
                .child(div().border_t_1().border_color(look.line).child(right_list))
        } else {
            div()
                .w_full()
                .flex()
                .items_stretch()
                .child(div().flex_1().min_w_0().child(left_list))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .border_l_1()
                        .border_color(look.line)
                        .child(right_list),
                )
        };

        let main_card = div()
            .w_full()
            .bg(look.card)
            .border_1()
            .border_color(look.card_line)
            .rounded(look.card_radius)
            .shadow(look.card_shadow)
            .overflow_hidden()
            .child(chart_sec)
            .child(lists_sec);

        let st_root = state.clone();
        let width_probe = canvas(
            move |b, window, cx| {
                let prev = st_root.read(cx).root_width.get();
                if (prev - b.size.width).abs() > px(0.5) {
                    st_root.update(cx, |s, _| {
                        s.root_width.set(b.size.width);
                    });
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        div()
            .id(self.id)
            .relative()
            .w_full()
            .px(px(6.))
            .pb(px(6.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .child(width_probe)
            .child(bar)
            .child(kpis_grid)
            .child(main_card)
    }
}
