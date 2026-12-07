//! Rating: story cells matching `stories/rating.json` plus a live demo.

use gpui_kit::*;
use riff_ui::rating::{Rating, RatingPinState, RatingSize, ThumbChoice};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "variant",
    "size",
    "max",
    "value",
    "defaultValue",
    "readOnly",
    "disabled",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let size = match props.str("size") {
        None | Some("md") => RatingSize::Md,
        Some("sm") => RatingSize::Sm,
        Some("lg") => RatingSize::Lg,
        Some(other) => return Err(format!("unknown size {other:?}")),
    };
    let thumbs = match props.str("variant") {
        None | Some("stars") => false,
        Some("thumbs") => true,
        Some(other) => return Err(format!("unknown variant {other:?}")),
    };

    let mut r = Rating::new(SharedString::from(format!("story-rtg-{id}"))).size(size);
    if thumbs {
        r = r.thumbs();
        if let Some(v) = props.str("value") {
            let choice = match v {
                "up" => Some(ThumbChoice::Up),
                "down" => Some(ThumbChoice::Down),
                other => return Err(format!("unknown thumb value {other:?}")),
            };
            r = r.thumb_value(choice);
        }
        if let Some(v) = props.str("defaultValue") {
            let choice = match v {
                "up" => ThumbChoice::Up,
                "down" => ThumbChoice::Down,
                other => return Err(format!("unknown thumb defaultValue {other:?}")),
            };
            r = r.default_thumb_value(choice);
        }
    } else {
        if let Some(m) = props.i64("max") {
            r = r.max(m.max(1) as usize);
        }
        if let Some(v) = props.f32("value") {
            r = r.value(Some(v));
        } else if let Some(v) = props.i64("value") {
            r = r.value(Some(v as f32));
        }
        if let Some(v) = props.f32("defaultValue") {
            r = r.default_value(v);
        } else if let Some(v) = props.i64("defaultValue") {
            r = r.default_value(v as f32);
        }
    }

    if props.bool("readOnly") {
        r = r.read_only(true);
    }
    if props.bool("disabled") {
        r = r.disabled(true);
    }
    if let Some(state) = pin.state {
        r = r.force_state(RatingPinState {
            hovered_index: matches!(state, PinnedState::Hover).then_some(2),
            active_index: (state == PinnedState::Active).then_some(2),
            focused_index: (state == PinnedState::Focus).then_some(0),
        });
    }
    if let Some(at) = pin.freeze {
        r = r.freeze_motion_at(at);
    }

    Ok(r.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    stars: Option<f32>,
    thumb: Option<ThumbChoice>,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            stars: Some(4.0),
            thumb: None,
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
            .child(
                Rating::new("demo-rtg-stars")
                    .value(self.stars)
                    .on_value_change({
                        let weak = weak.clone();
                        move |v, _, cx| {
                            _ = weak.update(cx, |this, cx| {
                                this.stars = v;
                                cx.notify();
                            });
                        }
                    }),
            )
            .child(
                Rating::new("demo-rtg-ro")
                    .read_only(true)
                    .size(RatingSize::Sm)
                    .value(Some(4.5)),
            )
            .child(
                Rating::new("demo-rtg-thumbs")
                    .thumbs()
                    .thumb_value(self.thumb)
                    .on_thumb_change(move |v, _, cx| {
                        _ = weak.update(cx, |this, cx| {
                            this.thumb = v;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted)
                    .child(format!("stars={:?} · thumb={:?}", self.stars, self.thumb)),
            )
    }
}
