//! Trend Chart: story cells + interactive demo with variant/range switches and linked sparklines.

use gpui_kit::*;
use riff_ui::segmented_control::{SegmentOption, SegmentedControl};
use riff_ui::trend_chart::{TrendChart, TrendChartVariant, TrendSeries};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["variant", "default_index"];

const LABELS: [&str; 7] = [
    "Mar 3", "Mar 4", "Mar 5", "Mar 6", "Mar 7", "Mar 8", "Mar 9",
];
const TOOLTIP_LABELS: [&str; 7] = [
    "Mon, Mar 3",
    "Tue, Mar 4",
    "Wed, Mar 5",
    "Thu, Mar 6",
    "Fri, Mar 7",
    "Sat, Mar 8",
    "Sun, Mar 9",
];
const CUR: [f64; 7] = [412., 455., 398., 470., 520., 488., 540.];
const PREV: [f64; 7] = [356., 380., 371., 390., 410., 395., 425.];

fn fmt_usd(n: f64) -> String {
    if n.abs() >= 1_000.0 {
        let s = format!("{:.1}", n / 1_000.0);
        format!("${}k", s.strip_suffix(".0").unwrap_or(&s))
    } else {
        format!("${}", n.round() as i64)
    }
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let variant = props.str("variant").unwrap_or("line");
    let default_index = props.i64("default_index").map(|n| n.max(0) as usize);

    match variant {
        "sparkline" => {
            let mut chart = TrendChart::new(SharedString::from(format!("story-{id}")))
                .variant(TrendChartVariant::Sparkline)
                .label("Spend per day")
                .labels(LABELS)
                .series([TrendSeries::new("Spend", CUR)])
                .format(fmt_usd);
            if let Some(idx) = default_index {
                chart = chart.default_index(idx);
            }
            Ok(div().w(px(220.)).child(chart).into_any_element())
        }
        "empty" => {
            let chart = TrendChart::new(SharedString::from(format!("story-{id}")))
                .variant(TrendChartVariant::Line)
                .label("Spend per day")
                .labels(LABELS)
                .series([TrendSeries::new("Spend", Vec::<f64>::new())])
                .format(fmt_usd);
            Ok(div().w(px(260.)).child(chart).into_any_element())
        }
        "line" | "area" | "bar" => {
            let v = match variant {
                "area" => TrendChartVariant::Area,
                "bar" => TrendChartVariant::Bar,
                _ => TrendChartVariant::Line,
            };
            let mut chart = TrendChart::new(SharedString::from(format!("story-{id}")))
                .variant(v)
                .label("Spend per day")
                .labels(LABELS)
                .tooltip_labels(TOOLTIP_LABELS)
                .series([
                    TrendSeries::new("This week", CUR),
                    TrendSeries::new("Last week", PREV).previous(true),
                ])
                .format(fmt_usd);
            if let Some(idx) = default_index {
                chart = chart.default_index(idx);
            }
            Ok(div().w(px(420.)).child(chart).into_any_element())
        }
        other => Err(format!("unknown variant {other:?}")),
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| {
    cx.new(|_| Demo {
        variant: "area".into(),
        day: None,
    })
    .into()
});

struct Demo {
    variant: SharedString,
    day: Option<usize>,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let v = match self.variant.as_ref() {
            "line" => TrendChartVariant::Line,
            "bar" => TrendChartVariant::Bar,
            _ => TrendChartVariant::Area,
        };
        let view1 = cx.entity();
        let view2 = cx.entity();
        let view3 = cx.entity();

        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .max_w(px(560.))
            .child(
                SegmentedControl::new("tr-demo-seg")
                    .value(self.variant.clone())
                    .options([
                        SegmentOption::new("line", "Line"),
                        SegmentOption::new("area", "Area"),
                        SegmentOption::new("bar", "Bar"),
                    ])
                    .on_change(move |next: &str, _, cx| {
                        let next: SharedString = next.to_owned().into();
                        view1.update(cx, |this, cx| {
                            this.variant = next;
                            cx.notify();
                        });
                    }),
            )
            .child(
                TrendChart::new("tr-demo-main")
                    .variant(v)
                    .label("AI spend per day")
                    .labels(LABELS)
                    .tooltip_labels(TOOLTIP_LABELS)
                    .series([
                        TrendSeries::new("This week", CUR),
                        TrendSeries::new("Last week", PREV).previous(true),
                    ])
                    .format(fmt_usd)
                    .index(self.day)
                    .on_index_change(move |idx, _, cx| {
                        view2.update(cx, |this, cx| {
                            this.day = idx;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div().w(px(220.)).child(
                    TrendChart::new("tr-demo-spark")
                        .variant(TrendChartVariant::Sparkline)
                        .label("Linked sparkline")
                        .labels(LABELS)
                        .series([TrendSeries::new("Spend", CUR)])
                        .format(fmt_usd)
                        .index(self.day)
                        .on_index_change(move |idx, _, cx| {
                            view3.update(cx, |this, cx| {
                                this.day = idx;
                                cx.notify();
                            });
                        }),
                ),
            )
    }
}
