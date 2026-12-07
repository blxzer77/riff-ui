//! Metrics Dashboard: story cells + interactive demo.

use gpui_kit::*;
use riff_ui::civil::CivilDate;
use riff_ui::metrics_dashboard::{MetricsDashboard, MetricsDay, MetricsMetric, MetricsRange};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["variant"];

fn sample_14_days() -> Vec<MetricsDay> {
    let raw: [(i32, u8, u8, f64, f64, f64); 14] = [
        (2026, 2, 24, 5420., 88., 3.),
        (2026, 2, 25, 5810., 94., 2.),
        (2026, 2, 26, 5290., 86., 3.),
        (2026, 2, 27, 6140., 99., 2.),
        (2026, 2, 28, 6920., 112., 3.),
        (2026, 3, 1, 7180., 116., 4.),
        (2026, 3, 2, 5940., 96., 2.),
        (2026, 3, 3, 6240., 101., 2.),
        (2026, 3, 4, 6580., 106., 2.),
        (2026, 3, 5, 6120., 99., 3.),
        (2026, 3, 6, 7040., 114., 2.),
        (2026, 3, 7, 7860., 126., 3.),
        (2026, 3, 8, 8120., 130., 2.),
        (2026, 3, 9, 6890., 111., 2.),
    ];
    raw.into_iter()
        .map(|(y, m, d, rev, ord, refd)| {
            MetricsDay::new(CivilDate::new(y, m, d).expect("valid date"), rev, ord, refd)
        })
        .collect()
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    match props.str("variant").unwrap_or("default") {
        "narrow" => Ok(div()
            .w(px(560.))
            .child(
                MetricsDashboard::new(cid)
                    .title("Sales")
                    .site("Northwind Store")
                    .default_range(MetricsRange::Week)
                    .default_metric(MetricsMetric::Refunds)
                    .data(sample_14_days()),
            )
            .into_any_element()),
        "default" => Ok(div()
            .w(px(880.))
            .child(
                MetricsDashboard::new(cid)
                    .title("Sales")
                    .site("Northwind Store")
                    .default_range(MetricsRange::Week)
                    .default_metric(MetricsMetric::Revenue)
                    .data(sample_14_days()),
            )
            .into_any_element()),
        other => Err(format!("unknown variant {other:?}")),
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(880.)).child(MetricsDashboard::new("md-demo"))
    }
}
