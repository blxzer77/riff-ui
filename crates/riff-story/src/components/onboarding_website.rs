use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px,
};
use riff_templates::onboarding_website::OnboardingWebsite;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    props.only(&["width", "height", "defaultDomains", "layout"])?;
    let width = props.f32("width").unwrap_or(1180.);
    let height = props.f32("height").unwrap_or(740.);
    let domains: Vec<String> = props
        .strings("defaultDomains")
        .map(|v| v.into_iter().map(str::to_owned).collect())
        .unwrap_or_else(|| vec!["northwind.com".to_owned()]);
    if let Some(l) = props.str("layout")
        && l != "inset"
        && l != "flat"
    {
        return Err(format!("unknown layout {l:?}"));
    }
    Ok(
        OnboardingWebsite::new(SharedString::from(format!("onboarding-website-{id}")))
            .default_domains(domains)
            .width(px(width))
            .height(px(height))
            .into_any_element(),
    )
}

struct Demo;

impl Render for Demo {
    fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(
            OnboardingWebsite::new("onboarding-website-demo")
                .width(px(1180.))
                .height(px(740.)),
        )
    }
}

fn demo(_w: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Demo).into()
}
