use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px,
};
use riff_templates::onboarding::OnboardingScreen;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    props.only(&["width", "height", "defaultStep"])?;
    let width = props.f32("width").unwrap_or(1180.);
    let height = props.f32("height").unwrap_or(740.);
    let step = props.i64("defaultStep").unwrap_or(2).max(1) as usize;
    Ok(
        OnboardingScreen::new(SharedString::from(format!("onboarding-{id}")))
            .default_step(step)
            .width(px(width))
            .height(px(height))
            .into_any_element(),
    )
}

struct Demo;

impl Render for Demo {
    fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(
            OnboardingScreen::new("onboarding-demo")
                .default_step(2)
                .width(px(1180.))
                .height(px(740.)),
        )
    }
}

fn demo(_w: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Demo).into()
}
