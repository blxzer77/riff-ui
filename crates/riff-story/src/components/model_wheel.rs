//! Model Wheel: story cells matching `stories/model-wheel.json` plus a live
//! interactive draggable/flickable demo with speed & model-set controls.

use std::time::Duration;

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, CursorStyle, ElementId, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use riff_ui::model_wheel::{ModelWheel, ModelWheelPin, WheelModel, default_models};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["width", "models", "hold", "label", "offset"];

fn resolve_named_models(names: &[&str]) -> Result<Vec<WheelModel>, String> {
    let catalog = default_models();
    let mut out = Vec::with_capacity(names.len());
    for &name in names {
        let found = catalog
            .iter()
            .find(|m| m.name.as_ref() == name)
            .ok_or_else(|| format!("unknown model-wheel model {name:?}"))?;
        out.push(found.clone());
    }
    Ok(out)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let width = props.f32("width").unwrap_or(340.0);
    let mut wheel = ModelWheel::new(SharedString::from(format!("story-mw-{id}")))
        .w(px(width))
        .pin(ModelWheelPin {
            freeze: Some(pin.freeze.unwrap_or(Duration::ZERO)),
            offset: props.f32("offset"),
        });

    if let Some(names) = props.strings("models") {
        wheel = wheel.models(resolve_named_models(&names)?);
    }
    if let Some(hold) = props.i64("hold") {
        if hold < 0 {
            return Err(format!("hold must be non-negative, got {hold}"));
        }
        wheel = wheel.hold(hold as u64);
    }
    if let Some(label) = props.str("label") {
        wheel = wheel.label(label.to_owned());
    }

    Ok(div().w(px(width)).child(wheel).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(demo);

struct ModelWheelDemoView {
    hold_ms: u64,
    compact_subset: bool,
}

impl Render for ModelWheelDemoView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let models: Vec<WheelModel> = if self.compact_subset {
            default_models().into_iter().take(5).collect()
        } else {
            default_models()
        };

        let speeds: [(u64, &str); 3] = [
            (900, "Fast · 900ms"),
            (1500, "Default · 1500ms"),
            (2400, "Slow · 2400ms"),
        ];

        let mut speed_row = div().flex().flex_wrap().items_center().gap(px(8.));
        for (ms, label) in speeds {
            let active = self.hold_ms == ms;
            let ent = cx.entity().downgrade();
            let btn = div()
                .id(ElementId::from(SharedString::from(format!(
                    "mw-speed-{ms}"
                ))))
                .role(Role::Button)
                .aria_label(label)
                .px(px(10.))
                .py(px(5.))
                .rounded(px(8.))
                .bg(if active { theme.ink } else { theme.subtle })
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if active { theme.surface } else { theme.ink })
                .cursor(CursorStyle::PointingHand)
                .on_click(move |_, _, cx| {
                    let _ = ent.update(cx, |this, cx| {
                        this.hold_ms = ms;
                        cx.notify();
                    });
                })
                .child(label);
            speed_row = speed_row.child(btn);
        }

        let ent_subset = cx.entity().downgrade();
        let subset_label = if self.compact_subset {
            "Subset: 5 models (auto-repeated)"
        } else {
            "Subset: All 8 models"
        };
        let subset_btn = div()
            .id("mw-subset-toggle")
            .role(Role::Button)
            .aria_label(subset_label)
            .px(px(10.))
            .py(px(5.))
            .rounded(px(8.))
            .bg(theme.subtle)
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.ink)
            .cursor(CursorStyle::PointingHand)
            .on_click(move |_, _, cx| {
                let _ = ent_subset.update(cx, |this, cx| {
                    this.compact_subset = !this.compact_subset;
                    cx.notify();
                });
            })
            .child(subset_label);

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(speed_row.child(subset_btn))
            .child(
                div().w(px(360.)).child(
                    ModelWheel::new("mw-demo-live")
                        .models(models)
                        .hold(self.hold_ms)
                        .w(px(360.)),
                ),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child("Drag, flick, scroll, or focus and use ↑ / ↓ arrows to spin the wheel. Hover pauses auto-turn."),
            )
    }
}

fn demo(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| ModelWheelDemoView {
        hold_ms: 1500,
        compact_subset: false,
    })
    .into()
}
