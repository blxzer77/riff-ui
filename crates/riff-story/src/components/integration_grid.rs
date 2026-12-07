//! Integration Grid: story cells + interactive demo.

use gpui_kit::*;
use riff_ui::integration_grid::{IntegrationGrid, IntegrationGridColumns, IntegrationGridPin};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["columns", "width"];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    let cols = match props.i64("columns") {
        Some(n) => IntegrationGridColumns::from_count(n as usize)
            .ok_or_else(|| format!("unsupported columns {n}"))?,
        None => IntegrationGridColumns::Nine,
    };
    let default_w = match cols {
        IntegrationGridColumns::Five => 440.0,
        IntegrationGridColumns::Seven => 600.0,
        IntegrationGridColumns::Nine => 760.0,
    };
    let width = props.f32("width").unwrap_or(default_w);
    let mut grid = IntegrationGrid::new(cid).columns(cols).width(px(width));
    if let Some(freeze) = pin.freeze {
        grid = grid.pin(IntegrationGridPin {
            freeze: Some(freeze),
            ..Default::default()
        });
    }
    Ok(div().w(px(width)).child(grid).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(28.))
            .child(
                div()
                    .w(px(760.))
                    .child(IntegrationGrid::new("ig-demo-9").columns(IntegrationGridColumns::Nine)),
            )
            .child(
                div().w(px(600.)).child(
                    IntegrationGrid::new("ig-demo-7").columns(IntegrationGridColumns::Seven),
                ),
            )
            .child(
                div()
                    .w(px(440.))
                    .child(IntegrationGrid::new("ig-demo-5").columns(IntegrationGridColumns::Five)),
            )
    }
}
