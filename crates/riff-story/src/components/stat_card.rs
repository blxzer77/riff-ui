//! Stat Card: story cells + interactive demo composing real TrendChart sparklines.

use gpui_kit::*;
use riff_ui::stat_card::{StatCard, StatCardLayout};
use riff_ui::trend_chart::{TrendChart, TrendChartVariant, TrendSeries};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["variant"];

const LABELS: [&str; 7] = [
    "Mar 3", "Mar 4", "Mar 5", "Mar 6", "Mar 7", "Mar 8", "Mar 9",
];
const SPEND_VALS: [f64; 7] = [412., 455., 398., 470., 520., 488., 540.];
const LATENCY_VALS: [f64; 7] = [1.42, 1.38, 1.34, 1.31, 1.28, 1.25, 1.24];
const TOKEN_VALS: [f64; 7] = [31., 35., 33., 38., 41., 39., 44.];

fn spark(id: &str, values: [f64; 7]) -> TrendChart {
    TrendChart::new(SharedString::from(id.to_owned()))
        .variant(TrendChartVariant::Sparkline)
        .height(px(40.))
        .labels(LABELS)
        .series([TrendSeries::new("Value", values)])
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    let variant = props.str("variant").unwrap_or("spend");
    match variant {
        "spend" => Ok(div()
            .w(px(260.))
            .child(
                StatCard::new(cid, "Spend", 2741.0)
                    .icon_path("icons/activity.svg")
                    .format(|n| format!("${:.1}k", n / 1000.0))
                    .change(16.5)
                    .change_label("vs last week")
                    .chart(spark(&format!("sp-{id}"), SPEND_VALS)),
            )
            .into_any_element()),
        "latency" => Ok(div()
            .w(px(260.))
            .child(
                StatCard::new(cid, "Avg. latency", 1.24)
                    .format(|n| format!("{n:.2}s"))
                    .change(-6.1)
                    .change_label("vs last week")
                    .lower_is_better(true)
                    .chart(spark(&format!("sp-{id}"), LATENCY_VALS)),
            )
            .into_any_element()),
        "dimmed" => Ok(div()
            .w(px(260.))
            .child(
                StatCard::new(cid, "Error rate", 0.42)
                    .format(|n| format!("{n:.2}%"))
                    .change(12.3)
                    .change_label("vs last week")
                    .lower_is_better(true)
                    .selected(false),
            )
            .into_any_element()),
        "inline" => Ok(div()
            .w(px(320.))
            .child(
                StatCard::new(cid, "Tokens", 257_700_000.0)
                    .layout(StatCardLayout::Inline)
                    .change(8.2)
                    .change_label("vs last week")
                    .chart(spark(&format!("sp-{id}"), TOKEN_VALS)),
            )
            .into_any_element()),
        "loading" => Ok(div()
            .w(px(260.))
            .child(
                StatCard::new(cid, "Spend", 0.0)
                    .change(0.0)
                    .change_label("vs last week")
                    .loading(true),
            )
            .into_any_element()),
        "footer" => Ok(div()
            .w(px(260.))
            .child(
                StatCard::new(cid, "Active seats", "1,284")
                    .change(0.0)
                    .change_label("vs last month")
                    .footer_text("92% of plan limit"),
            )
            .into_any_element()),
        other => Err(format!("unknown variant {other:?}")),
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| {
    cx.new(|_| Demo {
        selected: 0,
        day: None,
    })
    .into()
});

struct Demo {
    selected: usize,
    day: Option<usize>,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mk = |idx: usize, label: &str, val: f64, chg: f64, lower: bool, vals: [f64; 7]| {
            let v1 = cx.entity();
            let v2 = cx.entity();
            let sel = self.selected == idx;
            StatCard::new(SharedString::from(format!("stat-demo-{idx}")), label, val)
                .change(chg)
                .change_label("vs last week")
                .lower_is_better(lower)
                .selected(sel)
                .chart(
                    TrendChart::new(SharedString::from(format!("stat-demo-sp-{idx}")))
                        .variant(TrendChartVariant::Sparkline)
                        .height(px(40.))
                        .labels(LABELS)
                        .series([TrendSeries::new(label, vals)])
                        .index(self.day)
                        .on_index_change(move |d, _, cx| {
                            v1.update(cx, |this, cx| {
                                this.day = d;
                                cx.notify();
                            });
                        }),
                )
                .on_click(move |_, cx| {
                    v2.update(cx, |this, cx| {
                        this.selected = idx;
                        cx.notify();
                    });
                })
        };

        div()
            .flex()
            .flex_wrap()
            .gap(px(16.))
            .max_w(px(580.))
            .child(
                div()
                    .w(px(260.))
                    .child(mk(0, "Spend", 2741.0, 16.5, false, SPEND_VALS)),
            )
            .child(
                div()
                    .w(px(260.))
                    .child(mk(1, "Avg. latency", 1.24, -6.1, true, LATENCY_VALS)),
            )
    }
}
