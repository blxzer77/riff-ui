use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::glass_folder::GlassFolder;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

pub const DEMO: Option<DemoFn> = Some(demo);

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    props.only(&["width", "label"])?;
    let mut folder = GlassFolder::new(gpui_kit::SharedString::from(format!("glass-folder-{id}")));
    if let Some(width) = props.f32("width") {
        folder = folder.width(px(width));
    }
    if let Some(label) = props.str("label") {
        folder = folder.label(label.to_owned());
    }
    if pin.state == Some(PinnedState::Hover) {
        folder = folder.pinned_hover(true);
    }
    if let Some(at) = pin.freeze {
        folder = folder.freeze_motion_at(at);
    }
    Ok(folder.into_any_element())
}

struct Demo;

impl Render for Demo {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .p_8()
            .flex()
            .items_center()
            .gap_8()
            .child(GlassFolder::new("gf-demo-1").width(px(360.)))
            .child(GlassFolder::new("gf-demo-2").width(px(240.)))
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Demo).into()
}
