//! Switch: story cells matching `stories/switch.json` plus a live demo.

use gpui_kit::*;
use riff_ui::switch::{Switch, SwitchPinState, SwitchPlacement, SwitchSize};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "width",
    "label",
    "description",
    "placement",
    "size",
    "defaultChecked",
    "disabled",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let size = match props.str("size") {
        None | Some("md") => SwitchSize::Md,
        Some("sm") => SwitchSize::Sm,
        Some(other) => return Err(format!("unknown size {other:?}")),
    };
    let placement = match props.str("placement") {
        None | Some("start") => SwitchPlacement::Start,
        Some("end") => SwitchPlacement::End,
        Some(other) => return Err(format!("unknown placement {other:?}")),
    };

    let mut sw = Switch::new(SharedString::from(format!("story-sw-{id}")))
        .size(size)
        .placement(placement);
    if let Some(w) = props.f32("width") {
        sw = sw.w(px(w));
    }
    if let Some(label) = props.str("label") {
        sw = sw.label(label.to_owned());
    }
    if let Some(desc) = props.str("description") {
        sw = sw.description(desc.to_owned());
    }
    if props.bool("defaultChecked") {
        sw = sw.default_checked(true);
    }
    if props.bool("disabled") {
        sw = sw.disabled(true);
    }
    if let Some(state) = pin.state {
        sw = sw.force_state(SwitchPinState {
            hovered: matches!(state, PinnedState::Hover | PinnedState::Active),
            active: state == PinnedState::Active,
            focused: state == PinnedState::Focus,
        });
    }
    if let Some(at) = pin.freeze {
        sw = sw.freeze_motion_at(at);
    }

    Ok(sw.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    stream: bool,
    digest: bool,
    compact: bool,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            stream: true,
            digest: false,
            compact: true,
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let weak = cx.entity().downgrade();

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w(px(320.))
            .child(
                Switch::new("demo-sw-stream")
                    .label("Stream output")
                    .description("Display tokens incrementally.")
                    .checked(self.stream)
                    .on_change({
                        let weak = weak.clone();
                        move |v, _, cx| {
                            _ = weak.update(cx, |this, cx| {
                                this.stream = v;
                                cx.notify();
                            });
                        }
                    }),
            )
            .child(
                Switch::new("demo-sw-digest")
                    .placement(SwitchPlacement::End)
                    .label("Weekly digest")
                    .description("Send workspace reports on Mondays.")
                    .checked(self.digest)
                    .on_change({
                        let weak = weak.clone();
                        move |v, _, cx| {
                            _ = weak.update(cx, |this, cx| {
                                this.digest = v;
                                cx.notify();
                            });
                        }
                    }),
            )
            .child(
                Switch::new("demo-sw-compact")
                    .placement(SwitchPlacement::End)
                    .size(SwitchSize::Sm)
                    .label("Compact spacing")
                    .checked(self.compact)
                    .on_change(move |v, _, cx| {
                        _ = weak.update(cx, |this, cx| {
                            this.compact = v;
                            cx.notify();
                        });
                    }),
            )
            .child(div().text_xs().text_color(theme.muted).child(format!(
                "stream={} · digest={} · compact={}",
                self.stream, self.digest, self.compact
            )))
    }
}
