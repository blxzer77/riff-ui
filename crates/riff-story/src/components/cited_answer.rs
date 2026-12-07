use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::cited_answer::{CitedAction, CitedAnswer, CitedAnswerPin, CitedSegment, CitedSource};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "width",
    "pages_read",
    "default_open",
    "action_label",
    "pin_hovered_source",
    "pin_copied",
];

fn sample_sources() -> Vec<CitedSource> {
    vec![
        CitedSource::new(
            "caching",
            "Tokenwise",
            "Prompt caching, explained: what gets stored and for how long",
        )
        .url("https://tokenwise.dev/blog/prompt-caching")
        .date("Sep 18, 2026")
        .quote("A cached prefix is read instead of recomputed. On prompts over 10,000 tokens this cut time to first token by up to 80% in our tests, and cached input is billed at a fraction of the normal rate.")
        .highlight(["read instead of recomputed", "cut time to first token by up to 80%"]),
        CitedSource::new("prompts", "Latency Notes", "Designing cache-friendly prompts")
            .url("https://latencynotes.io/cache-friendly-prompts")
            .date("Aug 2, 2026")
            .quote("Keep the stable part – system prompt, tool definitions, long documents – at the very start, and put anything that changes per request after it. A single changed character early on invalidates everything behind it.")
            .highlight([
                "at the very start",
                "anything that changes per request after it",
                "invalidates everything behind it",
            ]),
        CitedSource::new(
            "semantic",
            "Inference Weekly",
            "Semantic caching for LLM apps in production",
        )
        .url("https://inferenceweekly.com/semantic-caching")
        .date("Jul 24, 2026")
        .quote("For FAQ-style traffic, the semantic cache answered 31% of requests without calling the model at all, at a median of 40 ms. We only serve a stored answer above a similarity of 0.92.")
        .highlight(["31% of requests", "median of 40 ms"]),
    ]
}

fn sample_segments() -> Vec<CitedSegment> {
    vec![
        CitedSegment::new("The biggest win is prompt caching: the provider reuses the processed start of your prompt, so a long system prompt isn't recomputed on every call.")
            .cite(["caching"]),
        CitedSegment::new(" On prompts over 10K tokens that can cut time to first token by up to 80%.")
            .cite(["caching"]),
        CitedSegment::new(" It only works while that start stays identical, so put the system prompt, tools and long documents first and anything that changes per request last.")
            .cite(["prompts", "caching"]),
        CitedSegment::new("For repeated questions, add a semantic cache in front of the model: close matches get a stored answer in about 40 ms,")
            .cite(["semantic"])
            .paragraph(true),
        CitedSegment::new(" which covered nearly a third of FAQ-style traffic in one production setup.")
            .cite(["semantic"]),
        CitedSegment::new(" Stream the rest, so people see the first words while the answer is still being written."),
    ]
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let mut el = CitedAnswer::new(
        format!("story-ca-{id}"),
        sample_segments(),
        sample_sources(),
    )
    .on_open_source(|_, _, _| {});

    let mut ca_pin = CitedAnswerPin::default();

    if let Some(w) = props.f32("width") {
        el = el.w(px(w));
    }
    if let Some(p) = props.i64("pages_read") {
        el = el.pages_read(p.max(0) as u64);
    }
    if let Some(open) = props.str("default_open") {
        el = el.default_open(open.to_owned());
        if props.bool("pin_copied") {
            ca_pin.copied_source = Some(open.to_owned().into());
        }
    }
    if let Some(act) = props.str("action_label") {
        el = el.action(CitedAction::new(act.to_owned(), |_, _| {}));
    }
    if let Some(hov) = props.str("pin_hovered_source") {
        ca_pin.hovered_source = Some(hov.to_owned().into());
    }

    Ok(el.pin(ca_pin).into_any_element())
}

struct Demo;

impl Render for Demo {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().p(px(24.)).child(
            CitedAnswer::new("cited-answer-demo", sample_segments(), sample_sources())
                .pages_read(12)
                .on_open_source(|_, _, _| {})
                .action(CitedAction::new("Follow up", |_, _| {})),
        )
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx: &mut App| AnyView::from(cx.new(|_| Demo)));
