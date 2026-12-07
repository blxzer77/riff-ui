//! DatePicker: story cells matching `stories/date-picker.json` plus a live demo.

use gpui_kit::*;
use riff_ui::civil::CivilDate;
use riff_ui::date_picker::{DatePicker, DatePickerPinState, DatePickerSize};
use riff_ui::theme::RiffTheme;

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
    "today",
    "locale",
    "weekStartsOn",
    "optional",
    "hint",
    "error",
    "disabled",
    "defaultOpen",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let size = match props.str("size") {
        None | Some("md") => DatePickerSize::Md,
        Some("sm") => DatePickerSize::Sm,
        Some("lg") => DatePickerSize::Lg,
        Some(other) => return Err(format!("unknown size {other:?}")),
    };

    let open = props.bool("defaultOpen");
    let mut dp = DatePicker::new(SharedString::from(format!("story-dpk-{id}"))).size(size);
    if let Some(w) = props.f32("width") {
        dp = dp.w(px(w));
    }
    if let Some(l) = props.str("label") {
        dp = dp.label(l.to_owned());
    }
    if let Some(ph) = props.str("placeholder") {
        dp = dp.placeholder(ph.to_owned());
    }
    if let Some(dv) = props.str("defaultValue").and_then(CivilDate::parse_iso) {
        dp = dp.default_value(dv);
    }
    if let Some(min) = props.str("min").and_then(CivilDate::parse_iso) {
        dp = dp.min(min);
    }
    if let Some(max) = props.str("max").and_then(CivilDate::parse_iso) {
        dp = dp.max(max);
    }
    if let Some(today) = props.str("today").and_then(CivilDate::parse_iso) {
        dp = dp.today(today);
    }
    if let Some(ws) = props.i64("weekStartsOn") {
        dp = dp.week_starts_on(ws.rem_euclid(7) as u8);
    }
    if props.bool("optional") {
        dp = dp.optional(true);
    }
    if let Some(hint) = props.str("hint") {
        dp = dp.hint(hint.to_owned());
    }
    if let Some(err) = props.str("error") {
        dp = dp.error(err.to_owned());
    }
    if props.bool("disabled") {
        dp = dp.disabled(true);
    }
    if open {
        dp = dp.default_open(true).inline(true);
    }
    if pin.state.is_some() || open {
        dp = dp.force_state(DatePickerPinState {
            hovered: pin.state == Some(PinnedState::Hover),
            focused: pin.state == Some(PinnedState::Focus),
            open,
        });
    }
    if let Some(at) = pin.freeze {
        dp = dp.freeze_motion_at(at);
    }

    if let (Some(sw), Some(sh)) = (props.f32("stageWidth"), props.f32("stageHeight")) {
        return Ok(div().w(px(sw)).h(px(sh)).child(dp).into_any_element());
    }
    Ok(dp.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

#[derive(Default)]
struct Demo {
    day: Option<CivilDate>,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let picked_text = self
            .day
            .map(|d| d.format_long())
            .unwrap_or_else(|| "None selected".to_owned());
        let entity = cx.entity().clone();

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .max_w(px(280.))
            .child(
                DatePicker::new("demo-dpk")
                    .label("First run")
                    .today(CivilDate::new(2026, 11, 25).unwrap())
                    .min(CivilDate::new(2026, 11, 1).unwrap())
                    .is_date_disabled(|d| d.weekday() == 0 || d.weekday() == 6)
                    .hint("Weekdays only.")
                    .on_change(move |day, _, cx| {
                        entity.update(cx, |s, cx| {
                            s.day = Some(day);
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(theme.muted)
                    .child(format!("Picked: {picked_text}")),
            )
    }
}
