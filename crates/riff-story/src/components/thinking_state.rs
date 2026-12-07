use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::thinking_state::{ThinkingSource, ThinkingState, ThinkingStatePin, ThinkingStep};

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "steps",
    "done_label",
    "step_ms",
    "width",
    "pin_revealed",
    "pin_done",
    "pin_elapsed_secs",
    "pin_open",
    "pin_expanded_more",
];

fn parse_source(p: &Props) -> Result<ThinkingSource, String> {
    let label = p.str("label").ok_or("source.label must be a string")?;
    let mut src = ThinkingSource::new(label.to_owned());
    if let Some(icon) = p.str("icon") {
        src = src.icon_svg(format!("icons/{icon}.svg"));
    }
    if let Some(href) = p.str("href") {
        src = src.href(href.to_owned());
    }
    if let Some(tip) = p.str("tooltip") {
        src = src.tooltip(tip.to_owned());
    }
    Ok(src)
}

fn parse_step(p: &Props) -> Result<ThinkingStep, String> {
    let kind = p.str("kind").unwrap_or("step");
    let label = p.str("label").ok_or("step.label must be a string")?;

    match kind {
        "search" => {
            let sources = p
                .objects("sources")
                .map(|arr| arr.iter().map(parse_source).collect::<Result<Vec<_>, _>>())
                .transpose()?
                .unwrap_or_default();
            let mut step = ThinkingStep::search(label.to_owned(), sources);
            if let Some(active) = p.str("active_label") {
                step = step.active_label(active.to_owned());
            }
            if let Some(more) = p.objects("more_sources") {
                let parsed = more
                    .iter()
                    .map(parse_source)
                    .collect::<Result<Vec<_>, _>>()?;
                step = step.more_sources(parsed);
            }
            Ok(step)
        }
        "step" => Ok(ThinkingStep::step(label.to_owned())),
        other => Err(format!("unknown step kind {other:?}")),
    }
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let steps = props
        .objects("steps")
        .map(|arr| arr.iter().map(parse_step).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let mut ts_pin = ThinkingStatePin {
        freeze: pin.freeze,
        head_hovered: matches!(pin.state, Some(PinnedState::Hover | PinnedState::Active)),
        head_focused: matches!(pin.state, Some(PinnedState::Focus)),
        ..Default::default()
    };

    if let Some(rev) = props.i64("pin_revealed") {
        ts_pin.revealed = Some(rev.max(0) as usize);
    }
    if props.keys().any(|k| k == "pin_done") {
        ts_pin.done = Some(props.bool("pin_done"));
    }
    if let Some(secs) = props.i64("pin_elapsed_secs") {
        ts_pin.elapsed_secs = Some(secs.max(0) as u64);
    }
    if props.keys().any(|k| k == "pin_open") {
        ts_pin.open = Some(props.bool("pin_open"));
    }
    if let Some(indices) = props.i64s("pin_expanded_more") {
        ts_pin.expanded_more = indices.into_iter().map(|i| i.max(0) as usize).collect();
    }

    let mut el = ThinkingState::new(format!("story-ts-{id}"), steps).pin(ts_pin);
    if let Some(d) = props.str("done_label") {
        el = el.done_label(d.to_owned());
    }
    if let Some(ms) = props.i64("step_ms") {
        el = el.step_ms(ms.max(0) as u64);
    }
    if let Some(w) = props.f32("width") {
        el = el.w(px(w));
    }

    Ok(el.into_any_element())
}

struct Demo;

impl Render for Demo {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().p(px(24.)).child(
            ThinkingState::new(
                "thinking-state-demo",
                vec![
                    ThinkingStep::search(
                        "Searched",
                        vec![
                            ThinkingSource::new("Slack – #team-offsite")
                                .icon_monogram(0x36c5f0, 0xffffff, "S")
                                .href("https://slack.com"),
                            ThinkingSource::new("Notion – Offsite plan")
                                .icon_monogram(0x171717, 0xffffff, "N")
                                .href("https://notion.so"),
                            ThinkingSource::new("Wikipedia – Lisbon")
                                .icon_monogram(0xf0f0f0, 0x171717, "W")
                                .href("https://en.wikipedia.org/wiki/Lisbon"),
                        ],
                    )
                    .more_sources(vec![
                        ThinkingSource::new("Google Flights – LIS")
                            .icon_monogram(0x4285f4, 0xffffff, "G")
                            .href("https://google.com/travel/flights"),
                        ThinkingSource::new("Booking.com – Lisbon")
                            .icon_monogram(0x003a9a, 0xffffff, "B")
                            .href("https://booking.com"),
                    ]),
                    ThinkingStep::step("Reading 5 sources about the trip"),
                    ThinkingStep::step("Comparing flights and hotels"),
                    ThinkingStep::step("Drafting the offsite agenda"),
                ],
            )
            .loop_steps(true),
        )
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx: &mut App| AnyView::from(cx.new(|_| Demo)));
