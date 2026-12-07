//! Layer Stack: story cells + interactive demo.

use gpui_kit::*;
use riff_ui::layer_stack::{LayerStack, LayerStackPin};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["defaultIndex", "interval", "width"];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    let default_index = match props.i64("defaultIndex") {
        Some(n) if (0..5).contains(&n) => n as usize,
        Some(n) => return Err(format!("defaultIndex {n} out of range 0..5")),
        None => 0,
    };
    let interval = match props.i64("interval") {
        Some(n) if n >= 0 => n as u64,
        Some(n) => return Err(format!("negative interval {n}")),
        None => 999_999,
    };
    let width = props.f32("width").unwrap_or(600.0);

    let mut stack = LayerStack::new(cid)
        .default_index(default_index)
        .interval_ms(interval)
        .width(px(width));
    if let Some(freeze) = pin.freeze {
        stack = stack.pin(LayerStackPin {
            freeze: Some(freeze),
            ..Default::default()
        });
    }
    Ok(div().w(px(width)).child(stack).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(640.))
            .child(LayerStack::new("ls-demo").width(px(640.)))
    }
}
