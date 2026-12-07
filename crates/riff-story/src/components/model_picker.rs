use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::model_picker::{
    ModelEffort, ModelIcon, ModelPicker, ModelPickerAlign, ModelPickerPin, ModelPickerSide,
    PickerModel,
};

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "value",
    "thinking",
    "effort",
    "web_search",
    "open",
    "align",
    "side",
    "inline_popover",
];

fn sample_models() -> Vec<PickerModel> {
    vec![
        PickerModel::new("opus", "Opus 5.5")
            .description("Hardest problems")
            .meters(2, 5, 5)
            .latency_ms(2100.0)
            .price_per_m(25.0),
        PickerModel::new("sonnet", "Sonnet 5.5")
            .description("Everyday work")
            .meters(4, 4, 3)
            .latency_ms(900.0)
            .price_per_m(15.0),
        PickerModel::new("haiku", "Haiku 5.5")
            .description("Quick and light")
            .meters(5, 3, 1)
            .latency_ms(400.0)
            .price_per_m(4.0),
        PickerModel::new("auto", "Auto")
            .description("Picks per message")
            .icon(ModelIcon::Sparkle),
    ]
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let mut el = ModelPicker::new(format!("story-mp-{id}"), sample_models());

    if let Some(v) = props.str("value") {
        el = el.value(v.to_owned());
    }
    if props.keys().any(|k| k == "thinking") {
        el = el.thinking(props.bool("thinking"));
    }
    if let Some(eff) = props.str("effort") {
        el = el.effort(match eff {
            "low" => ModelEffort::Low,
            "medium" => ModelEffort::Medium,
            "high" => ModelEffort::High,
            other => return Err(format!("unknown effort {other:?}")),
        });
    }
    if props.keys().any(|k| k == "web_search") {
        el = el.web_search(props.bool("web_search"));
    }
    if props.keys().any(|k| k == "open") {
        el = el.open(props.bool("open"));
    }
    if let Some(align) = props.str("align") {
        el = el.align(match align {
            "start" => ModelPickerAlign::Start,
            "end" => ModelPickerAlign::End,
            other => return Err(format!("unknown align {other:?}")),
        });
    }
    if let Some(side) = props.str("side") {
        el = el.side(match side {
            "bottom" => ModelPickerSide::Bottom,
            "top" => ModelPickerSide::Top,
            other => return Err(format!("unknown side {other:?}")),
        });
    }

    el = el.pin(ModelPickerPin {
        inline_popover: props.bool("inline_popover"),
        trigger_hovered: matches!(pin.state, Some(PinnedState::Hover | PinnedState::Active)),
        ..Default::default()
    });

    Ok(el.into_any_element())
}

struct Demo;

impl Render for Demo {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().p(px(24.)).child(
            ModelPicker::new("model-picker-demo", sample_models())
                .default_value("sonnet")
                .default_open(true),
        )
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx: &mut App| AnyView::from(cx.new(|_| Demo)));
