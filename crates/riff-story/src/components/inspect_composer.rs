//! Inspect Composer: story cells matching `stories/inspect-composer.json` plus
//! an interactive demo with playing/mirror/flat/above/row controls.

use gpui_kit::*;
use riff_ui::inspect_composer::{
    DEFAULT_ABOVE, InspectComposer, InspectComposerPin, InspectComposerRow,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "message", "above", "mode", "playing", "hold", "delay", "mirror", "flat", "row",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let mut comp = InspectComposer::new(SharedString::from(format!("story-icp-{id}")))
        .playing(props.bool_or("playing", true))
        .mirror(props.bool_or("mirror", true))
        .flat(props.bool_or("flat", false));

    if let Some(msg) = props.str("message") {
        comp = comp.message(msg.to_owned());
    }
    if props.keys().any(|k| k == "above") {
        match props.str("above") {
            Some(text) => comp = comp.above(Some(text.to_owned().into())),
            None => comp = comp.above(None),
        }
    }
    if let Some(mode) = props.str("mode") {
        comp = comp.mode(mode.to_owned());
    }
    if let Some(hold) = props.i64("hold") {
        if hold <= 0 {
            return Err(format!("invalid hold {hold}"));
        }
        comp = comp.hold(hold as u64);
    }
    if let Some(delay) = props.i64("delay") {
        if delay < 0 {
            return Err(format!("invalid delay {delay}"));
        }
        comp = comp.delay(delay as u64);
    }

    let row_override = match props.str("row") {
        Some(name) => {
            Some(InspectComposerRow::from_id(name).ok_or_else(|| format!("unknown row {name:?}"))?)
        }
        None => None,
    };

    if pin.freeze.is_some() || row_override.is_some() {
        comp = comp.pin(InspectComposerPin {
            row: row_override,
            freeze: pin.freeze,
        });
    }

    Ok(comp.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::new()).into());

struct Demo {
    playing: bool,
    mirror: bool,
    flat: bool,
    show_above: bool,
    manual_row: Option<InspectComposerRow>,
}

impl Demo {
    fn new() -> Self {
        Self {
            playing: true,
            mirror: true,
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

        let mut comp = InspectComposer::new("icp-demo")
            .playing(self.playing)
            .mirror(self.mirror)
            .flat(self.flat)
            .above(self.show_above.then(|| SharedString::from(DEFAULT_ABOVE)));

        if let Some(row) = self.manual_row {
            comp = comp.pin(InspectComposerPin {
                row: Some(row),
                freeze: None,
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
                        "icp-demo-play",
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
                        "icp-demo-mirror",
                        "Mirror",
                        self.mirror,
                        Box::new(|d, _| d.mirror = !d.mirror),
                    ))
                    .child(chip(
                        "icp-demo-flat",
                        "Flat",
                        self.flat,
                        Box::new(|d, _| d.flat = !d.flat),
                    ))
                    .child(chip(
                        "icp-demo-above",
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
                        "icp-demo-row-0",
                        "Message",
                        self.manual_row == Some(InspectComposerRow::Message),
                        Box::new(|d, _| {
                            d.playing = false;
                            d.manual_row = Some(InspectComposerRow::Message);
                        }),
                    ))
                    .child(chip(
                        "icp-demo-row-1",
                        "Toolbar",
                        self.manual_row == Some(InspectComposerRow::Toolbar),
                        Box::new(|d, _| {
                            d.playing = false;
                            d.manual_row = Some(InspectComposerRow::Toolbar);
                        }),
                    ))
                    .child(chip(
                        "icp-demo-row-2",
                        "Footer",
                        self.manual_row == Some(InspectComposerRow::Footer),
                        Box::new(|d, _| {
                            d.playing = false;
                            d.manual_row = Some(InspectComposerRow::Footer);
                        }),
                    )),
            )
            .child(comp)
    }
}
