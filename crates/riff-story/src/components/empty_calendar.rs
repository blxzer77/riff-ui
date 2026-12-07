//! EmptyCalendar: story cells matching `stories/empty-calendar.json` plus a
//! live interactive demo with hover fan-out.

use gpui_kit::*;
use riff_ui::empty_calendar::{EmptyCalendar, EmptyCalendarPin};

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &["width", "label"];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let width = props.f32("width").unwrap_or(360.0);
    let mut ec = EmptyCalendar::new(SharedString::from(format!("story-ec-{id}")));
    if let Some(label) = props.str("label") {
        ec = ec.label(label.to_owned());
    }

    let hovered = pin.state == Some(PinnedState::Hover);
    if pin.freeze.is_some() || hovered {
        ec = ec.pin(EmptyCalendarPin {
            freeze: pin.freeze,
            hover_left: hovered,
            hover_right: hovered,
            hover_front: hovered,
        });
    }

    Ok(div().w(px(width)).child(ec).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .items_end()
            .gap(px(24.))
            .child(div().w(px(440.)).child(EmptyCalendar::new("ec-demo-main")))
            .child(
                div()
                    .w(px(260.))
                    .child(EmptyCalendar::new("ec-demo-compact")),
            )
    }
}
