use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px,
};
use riff_templates::workflow_builder::WorkflowBuilderScreen;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    props.only(&["width", "height", "loading", "empty"])?;
    let width = props.f32("width").unwrap_or(1180.);
    let height = props.f32("height").unwrap_or(740.);
    let mut screen =
        WorkflowBuilderScreen::new(SharedString::from(format!("workflow-builder-{id}")))
            .loading(props.bool("loading"))
            .empty(props.bool("empty"))
            .width(px(width))
            .height(px(height));
    if let Some(at) = pin.freeze {
        screen = screen.freeze_motion_at(at);
    }
    Ok(screen.into_any_element())
}

struct Demo;
impl Render for Demo {
    fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(
            WorkflowBuilderScreen::new("workflow-builder-demo")
                .width(px(1180.))
                .height(px(740.)),
        )
    }
}

fn demo(_w: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Demo).into()
}
