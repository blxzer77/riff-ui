use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::decision_card::{
    Decision, DecisionCard, DecisionFact, DecisionKind, DecisionOption, WireBlock, WireTone,
};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

fn queue_decision() -> Decision {
    Decision::new("queue", "Which queue should the ingest service use?")
        .task("Ingest pipeline")
        .options(vec![
            DecisionOption::new("kafka", "Kafka")
                .summary("A durable log – a day of events to replay after a bad deploy")
                .recommended(true),
            DecisionOption::new("sqs", "SQS").summary("Managed, nothing to run – but no replay"),
            DecisionOption::new("pg", "Postgres queue")
                .summary("The database you already have – won't keep up with the bursts"),
            DecisionOption::new("nats", "NATS JetStream")
                .summary("Light, with replay – a smaller community"),
        ])
}

fn pick_decision() -> Decision {
    Decision::new("empty-state", "Which empty state for the dashboard?")
        .kind(DecisionKind::Pick)
        .task("Client dashboard")
        .options(vec![
            DecisionOption::new("illustration", "Illustration").blocks(vec![
                WireBlock::new(48., 16., 24., 20.)
                    .radius(5.)
                    .tone(WireTone::Mid),
                WireBlock::new(34., 44., 52., 4.).tone(WireTone::Mid),
                WireBlock::new(42., 52., 36., 3.).tone(WireTone::Soft),
                WireBlock::new(50., 61., 20., 7.)
                    .radius(3.)
                    .tone(WireTone::Ink),
            ]),
            DecisionOption::new("checklist", "Setup checklist")
                .recommended(true)
                .blocks(vec![
                    WireBlock::new(12., 12., 44., 5.).tone(WireTone::Mid),
                    WireBlock::new(12., 22., 96., 3.)
                        .radius(1.5)
                        .tone(WireTone::Soft),
                    WireBlock::new(12., 22., 32., 3.)
                        .radius(1.5)
                        .tone(WireTone::Ink),
                    WireBlock::new(12., 34., 8., 8.)
                        .radius(4.)
                        .tone(WireTone::Ink),
                    WireBlock::new(26., 36., 54., 4.).tone(WireTone::Mid),
                    WireBlock::new(12., 48., 8., 8.)
                        .radius(4.)
                        .tone(WireTone::Soft),
                    WireBlock::new(26., 50., 46., 4.).tone(WireTone::Soft),
                    WireBlock::new(12., 62., 8., 8.)
                        .radius(4.)
                        .tone(WireTone::Soft),
                    WireBlock::new(26., 64., 38., 4.).tone(WireTone::Soft),
                ]),
            DecisionOption::new("sample", "Sample data").blocks(vec![
                WireBlock::new(14., 46., 10., 22.),
                WireBlock::new(30., 36., 10., 32.),
                WireBlock::new(46., 50., 10., 18.),
                WireBlock::new(62., 28., 10., 40.),
                WireBlock::new(78., 40., 10., 28.),
                WireBlock::new(94., 22., 10., 46.),
                WireBlock::new(34., 12., 52., 12.)
                    .radius(6.)
                    .tone(WireTone::Ink),
            ]),
        ])
}

fn approval_decision() -> Decision {
    Decision::new("weekly", "Send the weekly update to Northwind?")
        .kind(DecisionKind::Approval)
        .task("Weekly update")
        .facts(vec![
            DecisionFact::new("To", "Dana Reyes, Northwind"),
            DecisionFact::new("Subject", "Week 45: ingest is live, dashboard in review"),
            DecisionFact::new(
                "Body",
                "Ingest runs on staging and took Tuesday's spike without losing an event…",
            ),
        ])
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    props.only(&["preset", "width", "defaultFolded"])?;
    let width = props.f32("width").unwrap_or(560.);
    let folded = props.bool("defaultFolded");
    let decisions = match props.str("preset").unwrap_or("decision") {
        "decision" => vec![queue_decision(), pick_decision(), approval_decision()],
        "pick" => vec![pick_decision()],
        "approval" => vec![approval_decision()],
        other => return Err(format!("unknown preset {other:?}")),
    };
    Ok(DecisionCard::new(
        gpui_kit::SharedString::from(format!("decision-card-{id}")),
        decisions,
    )
    .default_folded(folded)
    .width(px(width))
    .into_any_element())
}

struct Demo;

impl Render for Demo {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().p_8().child(
            DecisionCard::new(
                "decision-card-demo",
                vec![queue_decision(), pick_decision(), approval_decision()],
            )
            .width(px(580.)),
        )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Demo).into()
}
