//! Inspect Agent Card: story cells matching `stories/inspect-agent-card.json`
//! plus an interactive demo with playing/mirror/flat/above/row controls.

use gpui_kit::*;
use riff_ui::inspect_agent_card::{
    InspectAgent, InspectAgentCard, InspectAgentCardPin, InspectAgentStatus, InspectBrand,
    InspectRow, default_above,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "agent", "above", "playing", "hold", "delay", "mirror", "flat",
];
const AGENT_PROPS: &[&str] = &[
    "name", "model", "avatar", "tools", "task", "status", "cost", "time",
];

fn parse_agent(obj: &Props) -> Result<InspectAgent, String> {
    if let Some(unknown) = obj.keys().find(|k| !AGENT_PROPS.contains(k)) {
        return Err(format!("unknown agent prop {unknown:?}"));
    }
    let name = obj
        .str("name")
        .ok_or_else(|| "agent missing string \"name\"".to_owned())?;
    let model = obj
        .str("model")
        .ok_or_else(|| "agent missing string \"model\"".to_owned())?;
    let avatar_id = obj
        .str("avatar")
        .ok_or_else(|| "agent missing string \"avatar\"".to_owned())?;
    let avatar =
        InspectBrand::from_id(avatar_id).ok_or_else(|| format!("unknown brand {avatar_id:?}"))?;
    let tool_ids = obj.strings("tools").unwrap_or_default();
    let mut tools = Vec::with_capacity(tool_ids.len());
    for tid in tool_ids {
        let brand =
            InspectBrand::from_id(tid).ok_or_else(|| format!("unknown tool brand {tid:?}"))?;
        tools.push(brand);
    }
    let task = obj
        .str("task")
        .ok_or_else(|| "agent missing string \"task\"".to_owned())?;
    let status_id = obj.str("status").unwrap_or("running");
    let status = InspectAgentStatus::from_id(status_id)
        .ok_or_else(|| format!("unknown status {status_id:?}"))?;
    let cost = obj.str("cost").unwrap_or("$0.00");
    let time = obj.str("time").unwrap_or("0s");

    Ok(InspectAgent::new(
        name.to_owned(),
        model.to_owned(),
        avatar,
        tools,
        task.to_owned(),
        status,
        cost.to_owned(),
        time.to_owned(),
    ))
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let mut card = InspectAgentCard::new(SharedString::from(format!("story-iac-{id}")))
        .playing(props.bool_or("playing", true))
        .mirror(props.bool_or("mirror", false))
        .flat(props.bool_or("flat", false));

    if let Some(hold) = props.i64("hold") {
        if hold <= 0 {
            return Err(format!("invalid hold {hold}"));
        }
        card = card.hold(hold as u64);
    }
    if let Some(delay) = props.i64("delay") {
        if delay < 0 {
            return Err(format!("invalid delay {delay}"));
        }
        card = card.delay(delay as u64);
    }
    if let Some(agent_obj) = props.object("agent") {
        card = card.agent(parse_agent(&agent_obj)?);
    }
    if props.keys().any(|k| k == "above") {
        match props.object("above") {
            Some(above_obj) => card = card.above(Some(parse_agent(&above_obj)?)),
            None => card = card.above(None),
        }
    }
    if let Some(freeze) = pin.freeze {
        card = card.pin(InspectAgentCardPin {
            freeze: Some(freeze),
            row_index: None,
        });
    }

    Ok(card.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::new()).into());

struct Demo {
    playing: bool,
    mirror: bool,
    flat: bool,
    show_above: bool,
    manual_row: Option<InspectRow>,
}

impl Demo {
    fn new() -> Self {
        Self {
            playing: true,
            mirror: false,
            flat: false,
            show_above: true,
            manual_row: None,
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let ink = theme.ink;
        let muted = theme.muted;
        let border = theme.border;
        let subtle = theme.subtle;
        let primary = theme.primary;
        let on_primary = theme.on_primary;

        type DemoPress = Box<dyn Fn(&mut Demo, &mut Context<Demo>)>;
        let chip = |id: &'static str, label: &'static str, active: bool, on_press: DemoPress| {
            let entity = cx.entity().clone();
            div()
                .id(SharedString::from(id))
                .role(Role::Button)
                .aria_label(label)
                .px(px(10.))
                .h(px(28.))
                .rounded(px(7.))
                .border_1()
                .border_color(if active { primary } else { border })
                .bg(if active { primary } else { subtle })
                .flex()
                .items_center()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if active { on_primary } else { ink })
                .cursor(CursorStyle::PointingHand)
                .on_click(move |_, _, cx| {
                    entity.update(cx, |this, cx| {
                        on_press(this, cx);
                        cx.notify();
                    });
                })
                .child(label)
        };

        let mut card = InspectAgentCard::new("iac-demo")
            .playing(self.playing)
            .mirror(self.mirror)
            .flat(self.flat)
            .above(self.show_above.then(default_above));

        if let Some(row) = self.manual_row {
            card = card.pin(InspectAgentCardPin {
                freeze: None,
                row_index: Some(row.index()),
            });
        }

        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(chip(
                        "iac-demo-play",
                        if self.playing { "Playing" } else { "Paused" },
                        self.playing,
                        Box::new(|d, _| {
                            d.playing = !d.playing;
                            if d.playing {
                                d.manual_row = None;
                            }
                        }),
                    ))
                    .child(chip(
                        "iac-demo-mirror",
                        "Mirror",
                        self.mirror,
                        Box::new(|d, _| d.mirror = !d.mirror),
                    ))
                    .child(chip(
                        "iac-demo-flat",
                        "Flat",
                        self.flat,
                        Box::new(|d, _| d.flat = !d.flat),
                    ))
                    .child(chip(
                        "iac-demo-above",
                        "Show above",
                        self.show_above,
                        Box::new(|d, _| d.show_above = !d.show_above),
                    ))
                    .child(
                        div()
                            .pl(px(8.))
                            .text_size(px(12.))
                            .text_color(muted)
                            .child("Row:"),
                    )
                    .child(chip(
                        "iac-demo-row-0",
                        "Header",
                        self.manual_row == Some(InspectRow::Header),
                        Box::new(|d, _| {
                            d.playing = false;
                            d.manual_row = Some(InspectRow::Header);
                        }),
                    ))
                    .child(chip(
                        "iac-demo-row-1",
                        "Task",
                        self.manual_row == Some(InspectRow::Task),
                        Box::new(|d, _| {
                            d.playing = false;
                            d.manual_row = Some(InspectRow::Task);
                        }),
                    ))
                    .child(chip(
                        "iac-demo-row-2",
                        "Meta",
                        self.manual_row == Some(InspectRow::Meta),
                        Box::new(|d, _| {
                            d.playing = false;
                            d.manual_row = Some(InspectRow::Meta);
                        }),
                    )),
            )
            .child(card)
    }
}
