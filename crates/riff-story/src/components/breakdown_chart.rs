//! Breakdown Chart: story cells + interactive demo.

use gpui_kit::*;
use riff_ui::breakdown_chart::{
    BreakdownChart, BreakdownDimension, BreakdownMeasure, BreakdownRecord,
};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["variant"];

fn rgb(hex: u32) -> Hsla {
    gpui_kit::rgb(hex).into()
}

fn sample_dimensions() -> Vec<BreakdownDimension> {
    vec![
        BreakdownDimension::new(
            "status",
            "Status",
            ["Backlog", "Todo", "In progress", "Review", "Done"],
        ),
        BreakdownDimension::new("priority", "Priority", ["Urgent", "High", "Medium", "Low"])
            .color("Urgent", rgb(0xee3e9e))
            .color("High", rgb(0xa651f0))
            .color("Medium", rgb(0x4fb0fe))
            .color("Low", rgb(0xa9d9ff)),
        BreakdownDimension::new("team", "Team", ["Design", "Web", "Mobile", "Platform"])
            .color("Design", rgb(0xee3e9e))
            .color("Web", rgb(0x4fb0fe))
            .color("Mobile", rgb(0xa651f0))
            .color("Platform", rgb(0xa9d9ff)),
    ]
}

fn sample_measures() -> Vec<BreakdownMeasure> {
    vec![
        BreakdownMeasure::count("count", "Task count", "tasks"),
        BreakdownMeasure::sum("points", "Story points", "points", "points"),
    ]
}

fn sample_records() -> Vec<BreakdownRecord> {
    let raw: [(&str, &str, &str, f64); 21] = [
        ("Backlog", "Low", "Platform", 2.),
        ("Backlog", "Medium", "Web", 3.),
        ("Backlog", "High", "Design", 5.),
        ("Todo", "Urgent", "Web", 5.),
        ("Todo", "High", "Mobile", 3.),
        ("Todo", "High", "Platform", 3.),
        ("Todo", "Medium", "Web", 2.),
        ("Todo", "Low", "Design", 1.),
        ("In progress", "Urgent", "Platform", 8.),
        ("In progress", "High", "Web", 5.),
        ("In progress", "Medium", "Mobile", 3.),
        ("In progress", "Medium", "Design", 2.),
        ("Review", "High", "Web", 5.),
        ("Review", "Medium", "Mobile", 3.),
        ("Review", "Low", "Platform", 2.),
        ("Done", "Urgent", "Web", 5.),
        ("Done", "High", "Platform", 8.),
        ("Done", "High", "Design", 3.),
        ("Done", "Medium", "Web", 3.),
        ("Done", "Medium", "Mobile", 2.),
        ("Done", "Low", "Platform", 1.),
    ];
    raw.into_iter()
        .map(|(st, pr, tm, pts)| {
            BreakdownRecord::new()
                .dim("status", st)
                .dim("priority", pr)
                .dim("team", tm)
                .num("points", pts)
        })
        .collect()
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    match props.str("variant").unwrap_or("stacked") {
        "stacked" => Ok(div()
            .w(px(520.))
            .child(
                BreakdownChart::new(cid)
                    .title("Sprint 24")
                    .records(sample_records())
                    .dimensions(sample_dimensions())
                    .measures(sample_measures())
                    .default_measure("count")
                    .default_slice("status")
                    .default_segment("priority"),
            )
            .into_any_element()),
        "unsegmented" => Ok(div()
            .w(px(520.))
            .child(
                BreakdownChart::new(cid)
                    .title("Points by team")
                    .records(sample_records())
                    .dimensions(sample_dimensions())
                    .measures(sample_measures())
                    .default_measure("points")
                    .default_slice("team")
                    .default_segment("none"),
            )
            .into_any_element()),
        other => Err(format!("unknown variant {other:?}")),
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(560.)).child(
            BreakdownChart::new("bc-demo")
                .title("Sprint 24")
                .records(sample_records())
                .dimensions(sample_dimensions())
                .measures(sample_measures())
                .default_measure("count")
                .default_slice("status")
                .default_segment("priority"),
        )
    }
}
