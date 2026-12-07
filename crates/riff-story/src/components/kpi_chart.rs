use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px, rgb,
};
use riff_ui::kpi_chart::{KpiChart, KpiSeries};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

const LABELS: [&str; 7] = [
    "Mar 3", "Mar 4", "Mar 5", "Mar 6", "Mar 7", "Mar 8", "Mar 9",
];
const TIP_LABELS: [&str; 7] = [
    "Mon, Mar 3",
    "Tue, Mar 4",
    "Wed, Mar 5",
    "Thu, Mar 6",
    "Fri, Mar 7",
    "Sat, Mar 8",
    "Sun, Mar 9",
];

fn fmt_usd(n: f64) -> String {
    if n >= 1000.0 {
        let s = format!("{:.1}", n / 1000.0);
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        format!("${trimmed}k")
    } else {
        format!("${}", n.round() as i64)
    }
}

fn sample_series() -> Vec<KpiSeries> {
    vec![
        KpiSeries::new(
            "Organic",
            rgb(0x4fb0fe).into(),
            [4200., 4700., 3900., 4600., 5400., 5100., 5900.],
        ),
        KpiSeries::new(
            "Paid ads",
            rgb(0xee3e9e).into(),
            [3600., 3300., 4400., 4800., 4000., 4500., 4200.],
        ),
        KpiSeries::new(
            "Referral",
            rgb(0xa651f0).into(),
            [1800., 2300., 2000., 1500., 2400., 2200., 2700.],
        ),
    ]
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    for key in props.keys() {
        if !matches!(key, "variant" | "default_index") {
            return Err(format!("unknown kpi-chart prop: {key}"));
        }
    }
    let chart = match props.str("variant").unwrap_or("default") {
        "empty" => KpiChart::new(id.to_owned(), "Revenue", "$0")
            .labels(LABELS)
            .footer("Waiting for first event"),
        "default" | "tooltip" => {
            let mut c = KpiChart::new(id.to_owned(), "Revenue", "$96.4k")
                .delta(7900.0)
                .format(fmt_usd)
                .labels(LABELS)
                .tooltip_labels(TIP_LABELS)
                .series(sample_series())
                .footer("Top 3 channels");
            if let Some(di) = props.i64("default_index") {
                c = c.default_index(di.max(0) as usize);
            }
            c
        }
        other => return Err(format!("unknown kpi-chart variant: {other}")),
    };
    Ok(div().w(px(420.)).child(chart).into_any_element())
}

struct DemoView;

impl Render for DemoView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child(
            KpiChart::new("kpi-demo", "Revenue", "$96.4k")
                .delta(7900.0)
                .format(fmt_usd)
                .labels(LABELS)
                .tooltip_labels(TIP_LABELS)
                .series(sample_series())
                .footer("Hover or drag across the plot to inspect each day"),
        )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| DemoView).into()
}
