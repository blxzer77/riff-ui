//! Logo Cluster: story cells + live rotating interactive demo.

use std::time::Duration;

use gpui_kit::*;
use riff_ui::logo_cluster::{LogoCluster, LogoClusterPin};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["width", "label"];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    let width = props.f32("width").unwrap_or(320.0);
    let mut lc = LogoCluster::new(cid).width(px(width));
    if let Some(label) = props.str("label") {
        lc = lc.label(label.to_owned());
    }
    lc = lc.pin(LogoClusterPin {
        freeze: Some(pin.freeze.unwrap_or(Duration::ZERO)),
        ..Default::default()
    });
    Ok(div().w(px(width)).child(lc).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(360.))
            .child(LogoCluster::new("lc-demo").width(px(360.)))
    }
}
