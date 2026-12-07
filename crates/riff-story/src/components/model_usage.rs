//! Model Usage: story cells + interactive demo.

use gpui_kit::*;
use riff_ui::model_usage::{ModelUsage, UsageAmounts, UsageCompany, UsageMetric, UsageModel};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["variant"];

fn amt(price_per_m: f64, tokens: f64) -> UsageAmounts {
    UsageAmounts::new(
        tokens,
        (tokens / 1e6) * price_per_m,
        (tokens / 2600.0).round(),
    )
}

fn make_model(
    id: &str,
    name: &str,
    price_per_m: f64,
    tokens: f64,
    split: &[(&str, f64)],
) -> UsageModel {
    let mut m = UsageModel::new(id.to_owned(), name.to_owned(), amt(price_per_m, tokens));
    for &(k, frac) in split {
        m = m.task(k, amt(price_per_m, (tokens * frac).round()));
    }
    m
}

fn sample_companies() -> Vec<UsageCompany> {
    vec![
        UsageCompany::new(
            "anthropic",
            "Anthropic",
            [
                make_model(
                    "sonnet",
                    "Claude Sonnet 4.5",
                    3.0,
                    2_180_000.,
                    &[
                        ("code", 0.5),
                        ("test", 0.2),
                        ("search", 0.2),
                        ("analyze", 0.1),
                    ],
                ),
                make_model(
                    "opus",
                    "Claude Opus 4.5",
                    15.0,
                    1_240_000.,
                    &[
                        ("analyze", 0.3),
                        ("code", 0.4),
                        ("test", 0.15),
                        ("search", 0.15),
                    ],
                ),
                make_model(
                    "haiku",
                    "Claude Haiku 4.5",
                    0.8,
                    640_000.,
                    &[("search", 0.6), ("analyze", 0.4)],
                ),
            ],
        ),
        UsageCompany::new(
            "openai",
            "OpenAI",
            [
                make_model(
                    "gpt",
                    "GPT-5",
                    10.0,
                    1_520_000.,
                    &[("code", 0.35), ("analyze", 0.35), ("search", 0.3)],
                ),
                make_model(
                    "mini",
                    "GPT-5 mini",
                    0.6,
                    930_000.,
                    &[("search", 0.7), ("test", 0.3)],
                ),
            ],
        ),
        UsageCompany::new(
            "google",
            "Google",
            [
                make_model(
                    "flash",
                    "Gemini 3 Flash",
                    0.4,
                    1_160_000.,
                    &[("search", 0.8), ("test", 0.2)],
                ),
                make_model(
                    "gpro",
                    "Gemini 3 Pro",
                    7.0,
                    820_000.,
                    &[("analyze", 0.6), ("search", 0.4)],
                ),
            ],
        ),
        UsageCompany::new(
            "xai",
            "xAI",
            [
                make_model(
                    "grok",
                    "Grok 4",
                    6.0,
                    540_000.,
                    &[("analyze", 0.5), ("search", 0.5)],
                ),
                make_model(
                    "fast",
                    "Grok 4 Fast",
                    0.5,
                    420_000.,
                    &[("search", 0.6), ("test", 0.4)],
                ),
            ],
        ),
    ]
}

fn sample_previous() -> UsageAmounts {
    UsageAmounts::new(7_050_000., 58.0, 2810.)
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    match props.str("variant").unwrap_or("tokens") {
        "empty" => Ok(div()
            .w(px(520.))
            .child(ModelUsage::new(cid).title("This week").companies([
                UsageCompany::new("anthropic", "Anthropic", []),
                UsageCompany::new("openai", "OpenAI", []),
            ]))
            .into_any_element()),
        "cost" => Ok(div()
            .w(px(520.))
            .child(
                ModelUsage::new(cid)
                    .title("This week")
                    .companies(sample_companies())
                    .previous(sample_previous())
                    .default_metric(UsageMetric::Cost),
            )
            .into_any_element()),
        "tokens" => Ok(div()
            .w(px(520.))
            .child(
                ModelUsage::new(cid)
                    .title("This week")
                    .companies(sample_companies())
                    .previous(sample_previous()),
            )
            .into_any_element()),
        other => Err(format!("unknown variant {other:?}")),
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(580.)).child(
            ModelUsage::new("mu-demo")
                .title("This week")
                .companies(sample_companies())
                .previous(sample_previous()),
        )
    }
}
