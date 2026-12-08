use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px,
};
use riff_templates::onboarding_brand::OnboardingBrand;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    props.only(&["width", "height", "domain", "defaultNames", "layout"])?;
    let width = props.f32("width").unwrap_or(1180.);
    let height = props.f32("height").unwrap_or(740.);
    let domain = props.str("domain").unwrap_or("northwind.com").to_owned();
    let names: Vec<String> = props
        .strings("defaultNames")
        .map(|v| v.into_iter().map(str::to_owned).collect())
        .unwrap_or_else(|| vec!["Northwind".to_owned(), "Northwind Co.".to_owned()]);
    if let Some(l) = props.str("layout")
        && l != "inset"
        && l != "flat"
    {
        return Err(format!("unknown layout {l:?}"));
    }
    Ok(
        OnboardingBrand::new(SharedString::from(format!("onboarding-brand-{id}")))
            .domain(domain)
            .default_names(names)
            .width(px(width))
            .height(px(height))
            .into_any_element(),
    )
}

struct Demo;

impl Render for Demo {
    fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(
            OnboardingBrand::new("onboarding-brand-demo")
                .width(px(1180.))
                .height(px(740.)),
        )
    }
}

fn demo(_w: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Demo).into()
}
