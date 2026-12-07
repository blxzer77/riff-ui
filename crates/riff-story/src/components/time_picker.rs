//! TimePicker: story cells matching `stories/time-picker.json` plus a live demo.

use gpui_kit::*;
use riff_ui::theme::RiffTheme;
use riff_ui::time_picker::{HourCycle, TimePicker, TimePickerPinState, TimePickerSize};

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "width",
    "stageWidth",
    "stageHeight",
    "size",
    "label",
    "placeholder",
    "defaultValue",
    "min",
    "max",
    "step",
    "hourCycle",
    "locale",
    "optional",
    "hint",
    "error",
    "disabled",
    "open",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let size = match props.str("size") {
        None | Some("md") => TimePickerSize::Md,
        Some("sm") => TimePickerSize::Sm,
        Some("lg") => TimePickerSize::Lg,
        Some(other) => return Err(format!("unknown size {other:?}")),
    };
    let cycle = match props.i64("hourCycle") {
        None | Some(12) => HourCycle::H12,
        Some(24) => HourCycle::H24,
        Some(other) => return Err(format!("unknown hourCycle {other}")),
    };

    let open = props.bool("open");
    let mut tp = TimePicker::new(SharedString::from(format!("story-tpk-{id}")))
        .size(size)
        .hour_cycle(cycle);
    if let Some(w) = props.f32("width") {
        tp = tp.w(px(w));
    }
    if let Some(l) = props.str("label") {
        tp = tp.label(l.to_owned());
    }
    if let Some(ph) = props.str("placeholder") {
        tp = tp.placeholder(ph.to_owned());
    }
    if let Some(dv) = props.str("defaultValue") {
        tp = tp.default_value(dv.to_owned());
    }
    if let Some(min) = props.str("min") {
        tp = tp.min(min.to_owned());
    }
    if let Some(max) = props.str("max") {
        tp = tp.max(max.to_owned());
    }
    if let Some(step) = props.i64("step") {
        tp = tp.step(step.max(1) as u16);
    }
    if props.bool("optional") {
        tp = tp.optional(true);
    }
    if let Some(hint) = props.str("hint") {
        tp = tp.hint(hint.to_owned());
    }
    if let Some(err) = props.str("error") {
        tp = tp.error(err.to_owned());
    }
    if props.bool("disabled") {
        tp = tp.disabled(true);
    }
    if open {
        tp = tp.default_open(true).inline(true);
    }
    if pin.state.is_some() || open {
        tp = tp.force_state(TimePickerPinState {
            hovered: pin.state == Some(PinnedState::Hover),
            focused: pin.state == Some(PinnedState::Focus),
            open,
        });
    }
    if let Some(at) = pin.freeze {
        tp = tp.freeze_motion_at(at);
    }

    if let (Some(sw), Some(sh)) = (props.f32("stageWidth"), props.f32("stageHeight")) {
        return Ok(div().w(px(sw)).h(px(sh)).child(tp).into_any_element());
    }
    Ok(tp.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

#[derive(Default)]
struct Demo {
    picked: Option<String>,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let entity = cx.entity().clone();
        let shown = self.picked.as_deref().unwrap_or("09:30");

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .max_w(px(240.))
            .child(
                TimePicker::new("demo-tpk")
                    .label("Run at")
                    .default_value("09:30")
                    .step(15)
                    .hint("Type e.g. 930, 9:30 pm or 21.30")
                    .on_change(move |val, _, cx| {
                        entity.update(cx, |s, cx| {
                            s.picked = val.map(str::to_owned);
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(theme.muted)
                    .child(format!("24h value: {shown}")),
            )
    }
}
