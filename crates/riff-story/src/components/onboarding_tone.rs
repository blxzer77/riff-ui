use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px,
};
use riff_templates::onboarding_frame::{PreviewLength, PreviewTone};
use riff_templates::onboarding_tone::OnboardingTone;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    props.only(&[
        "width",
        "height",
        "defaultTone",
        "defaultLength",
        "defaultHandover",
        "layout",
    ])?;
    let width = props.f32("width").unwrap_or(1180.);
    let height = props.f32("height").unwrap_or(740.);
    let tone = match props.str("defaultTone").unwrap_or("neutral") {
        "friendly" => PreviewTone::Friendly,
        "neutral" => PreviewTone::Neutral,
        "formal" => PreviewTone::Formal,
        other => return Err(format!("unknown defaultTone {other:?}")),
    };
    let length = match props.str("defaultLength").unwrap_or("balanced") {
        "short" => PreviewLength::Short,
        "balanced" => PreviewLength::Balanced,
        "detailed" => PreviewLength::Detailed,
        other => return Err(format!("unknown defaultLength {other:?}")),
    };
    let handover = props.bool_or("defaultHandover", true);
    if let Some(l) = props.str("layout")
        && l != "inset"
        && l != "flat"
    {
        return Err(format!("unknown layout {l:?}"));
    }
    Ok(
        OnboardingTone::new(SharedString::from(format!("onboarding-tone-{id}")))
            .default_tone(tone)
            .default_length(length)
            .default_handover(handover)
            .width(px(width))
            .height(px(height))
            .into_any_element(),
    )
}

struct Demo;

impl Render for Demo {
    fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(
            OnboardingTone::new("onboarding-tone-demo")
                .width(px(1180.))
                .height(px(740.)),
        )
    }
}

fn demo(_w: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Demo).into()
}
