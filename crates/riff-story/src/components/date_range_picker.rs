//! DateRangePicker: story cells matching `stories/date-range-picker.json` plus a live demo.

use gpui_kit::*;
use riff_ui::civil::CivilDate;
use riff_ui::date_range_picker::{CompareMode, DateRange, DateRangePicker, DateRangePinState};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "stageWidth",
    "stageHeight",
    "defaultValue",
    "compare",
    "defaultCompare",
    "weekStartsOn",
    "min",
    "max",
    "today",
    "defaultOpen",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let default_compare = match props.str("defaultCompare") {
        None | Some("previous") => CompareMode::Previous,
        Some("year") => CompareMode::Year,
        Some("off") => CompareMode::Off,
        Some(other) => return Err(format!("unknown defaultCompare {other:?}")),
    };

    let open = props.bool("defaultOpen");
    let mut drp = DateRangePicker::new(SharedString::from(format!("story-drp-{id}")))
        .compare(props.bool_or("compare", true))
        .default_compare(default_compare);

    if let Some(raw_range) = props.object("defaultValue")
        && let (Some(s), Some(e)) = (
            raw_range.str("start").and_then(CivilDate::parse_iso),
            raw_range.str("end").and_then(CivilDate::parse_iso),
        )
    {
        drp = drp.default_value(DateRange::normalized(s, e));
    }
    if let Some(ws) = props.i64("weekStartsOn") {
        drp = drp.week_starts_on(ws.rem_euclid(7) as u8);
    }
    if let Some(min) = props.str("min").and_then(CivilDate::parse_iso) {
        drp = drp.min(min);
    }
    if let Some(max) = props.str("max").and_then(CivilDate::parse_iso) {
        drp = drp.max(max);
    }
    if let Some(today) = props.str("today").and_then(CivilDate::parse_iso) {
        drp = drp.today(today);
    }
    if open {
        drp = drp.default_open(true).inline(true);
    }
    if pin.state.is_some() || open {
        drp = drp.force_state(DateRangePinState {
            hovered: pin.state == Some(PinnedState::Hover),
            open,
        });
    }
    if let Some(at) = pin.freeze {
        drp = drp.freeze_motion_at(at);
    }

    if let (Some(sw), Some(sh)) = (props.f32("stageWidth"), props.f32("stageHeight")) {
        return Ok(div().w(px(sw)).h(px(sh)).child(drp).into_any_element());
    }
    Ok(drp.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

#[derive(Default)]
struct Demo {
    summary: Option<String>,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let entity = cx.entity().clone();
        let text = self
            .summary
            .clone()
            .unwrap_or_else(|| "Adjust range or preset and click Apply".to_owned());

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                DateRangePicker::new("demo-drp")
                    .today(CivilDate::new(2026, 11, 25).unwrap())
                    .on_change(move |range, cmp, _, _, cx| {
                        let line = match cmp {
                            Some(c) => format!("{} (vs. {})", range.format(), c.format()),
                            None => range.format(),
                        };
                        entity.update(cx, |s, cx| {
                            s.summary = Some(line);
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(theme.muted)
                    .child(text),
            )
    }
}
