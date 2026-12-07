//! Glow Cloud: story cells + interactive demo.

use gpui_kit::*;
use riff_ui::glow_cloud::{GlowCloud, GlowCloudColor, GlowCloudPin};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["color", "background", "followPointer"];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    let color = match props.str("color") {
        Some(s) => GlowCloudColor::from_id(s).ok_or_else(|| format!("unknown color {s:?}"))?,
        None => GlowCloudColor::Orange,
    };
    let background = props.bool_or("background", true);
    let follow_pointer = props.bool_or("followPointer", true);
    let mut cloud = GlowCloud::new(cid)
        .color(color)
        .background(background)
        .follow_pointer(follow_pointer)
        .size(px(240.));
    if let Some(freeze) = pin.freeze {
        cloud = cloud.pin(GlowCloudPin {
            freeze: Some(freeze),
        });
    }
    Ok(div()
        .w(px(240.))
        .h(px(240.))
        .child(cloud)
        .into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .gap(px(24.))
            .child(
                div()
                    .rounded(px(16.))
                    .overflow_hidden()
                    .child(GlowCloud::new("gc-demo-orange").size(px(280.))),
            )
            .child(
                div().rounded(px(16.)).overflow_hidden().child(
                    GlowCloud::new("gc-demo-blue")
                        .color(GlowCloudColor::Blue)
                        .size(px(280.)),
                ),
            )
            .child(
                GlowCloud::new("gc-demo-orange-bare")
                    .background(false)
                    .size(px(280.)),
            )
            .child(
                GlowCloud::new("gc-demo-blue-bare")
                    .color(GlowCloudColor::Blue)
                    .background(false)
                    .size(px(280.)),
            )
    }
}
