use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::experiment_card::{
    ExperimentCard, ExperimentMetric, ExperimentStatus, ExperimentTone, ExperimentTrigger,
    ExperimentVariant,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

fn sample_metrics() -> Vec<ExperimentMetric> {
    vec![
        ExperimentMetric::new("conversion", "Conversion").format(|n| format!("{n:.1}%")),
        ExperimentMetric::new("revenue", "Revenue").format(|n| format!("${n:.2}")),
        ExperimentMetric::new("bounce", "Bounce")
            .format(|n| format!("{n:.1}%"))
            .lower_is_better(true),
    ]
}

fn sample_variants() -> Vec<ExperimentVariant> {
    vec![
        ExperimentVariant::new("a", "A", "Start free trial")
            .control(true)
            .visitors(4790)
            .value("conversion", 4.2)
            .value("revenue", 18.4)
            .value("bounce", 41.3),
        ExperimentVariant::new("b", "B", "Try it free")
            .visitors(4812)
            .value("conversion", 4.7)
            .value("revenue", 19.1)
            .value("bounce", 38.2)
            .confidence("conversion", 96.0)
            .confidence("revenue", 81.0)
            .confidence("bounce", 93.0),
        ExperimentVariant::new("c", "C", "Get started – $0")
            .visitors(4755)
            .value("conversion", 4.0)
            .value("revenue", 21.6)
            .value("bounce", 43.9)
            .confidence("conversion", 62.0)
            .confidence("revenue", 97.0)
            .confidence("bounce", 71.0),
    ]
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    for key in props.keys() {
        if !matches!(key, "open" | "winner") {
            return Err(format!("unknown experiment-card prop: {key}"));
        }
    }
    let mut card = ExperimentCard::new(
        id.to_owned(),
        "Signup button copy",
        sample_metrics(),
        sample_variants(),
    )
    .status(ExperimentStatus::new("Running", ExperimentTone::Green))
    .note("Day 9 of 14")
    .action(|v| format!("Ship {}", v.key).into(), |_, _, _| {})
    .trigger(ExperimentTrigger::Click)
    .open(props.bool("open"));

    if let Some(w) = props.str("winner") {
        card = card.winner(Some(w.to_owned()));
    } else {
        card = card.winner(None::<&str>);
    }

    Ok(div().w(px(340.)).child(card).into_any_element())
}

struct DemoView {
    status: String,
}

impl Render for DemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let this = cx.entity().clone();
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                ExperimentCard::new(
                    "xc-demo",
                    "Signup button copy",
                    sample_metrics(),
                    sample_variants(),
                )
                .status(ExperimentStatus::new("Running", ExperimentTone::Green))
                .note("Day 9 of 14")
                .trigger(ExperimentTrigger::Click)
                .default_open(true)
                .action(
                    |v| format!("Ship {}", v.key).into(),
                    move |v, _, cx| {
                        let name = v.name.clone();
                        this.update(cx, |s, cx| {
                            s.status = format!("Shipped {name}");
                            cx.notify();
                        });
                    },
                ),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.status.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| DemoView {
        status: "Switch metrics, hover variants, or click a variant to pick a winner".into(),
    })
    .into()
}
