//! NumberInput: story cells matching `stories/number-input.json` plus a live demo.

use gpui_kit::*;
use riff_ui::number_input::{
    NumberFormatOptions, NumberInput, NumberInputPinState, NumberInputSize,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "width",
    "size",
    "label",
    "optional",
    "hint",
    "error",
    "invalid",
    "prefix",
    "unit",
    "placeholder",
    "defaultValue",
    "min",
    "max",
    "step",
    "largeStep",
    "decimals",
    "percent",
    "readOnly",
    "disabled",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let size = match props.str("size") {
        None | Some("md") => NumberInputSize::Md,
        Some("sm") => NumberInputSize::Sm,
        Some("lg") => NumberInputSize::Lg,
        Some(other) => return Err(format!("unknown size {other:?}")),
    };

    let mut ni = NumberInput::new(SharedString::from(format!("story-nmi-{id}"))).size(size);
    if let Some(w) = props.f32("width") {
        ni = ni.w(px(w));
    }
    if let Some(label) = props.str("label") {
        ni = ni.label(label.to_owned());
    }
    if props.bool("optional") {
        ni = ni.optional(true);
    }
    if let Some(hint) = props.str("hint") {
        ni = ni.hint(hint.to_owned());
    }
    if let Some(error) = props.str("error") {
        ni = ni.error(error.to_owned());
    }
    if props.bool("invalid") {
        ni = ni.invalid(true);
    }
    if let Some(prefix) = props.str("prefix") {
        ni = ni.prefix(prefix.to_owned());
    }
    if let Some(unit) = props.str("unit") {
        ni = ni.unit(unit.to_owned());
    }
    if let Some(ph) = props.str("placeholder") {
        ni = ni.placeholder(ph.to_owned());
    }
    if let Some(dv) = props.f32("defaultValue") {
        ni = ni.default_value(f64::from(dv));
    } else if let Some(dv) = props.i64("defaultValue") {
        ni = ni.default_value(dv as f64);
    }
    if let Some(m) = props.f32("min") {
        ni = ni.min(f64::from(m));
    } else if let Some(m) = props.i64("min") {
        ni = ni.min(m as f64);
    }
    if let Some(m) = props.f32("max") {
        ni = ni.max(f64::from(m));
    } else if let Some(m) = props.i64("max") {
        ni = ni.max(m as f64);
    }
    if let Some(s) = props.f32("step") {
        ni = ni.step(f64::from(s));
    } else if let Some(s) = props.i64("step") {
        ni = ni.step(s as f64);
    }
    if let Some(ls) = props.f32("largeStep") {
        ni = ni.large_step(f64::from(ls));
    }
    if props.bool("percent") {
        ni = ni.format(NumberFormatOptions::percent());
    } else if let Some(d) = props.i64("decimals") {
        let d = d.max(0) as usize;
        ni = ni.format(NumberFormatOptions::decimals(d, d));
    }
    if props.bool("readOnly") {
        ni = ni.read_only(true);
    }
    if props.bool("disabled") {
        ni = ni.disabled(true);
    }
    if let Some(state) = pin.state {
        ni = ni.force_state(NumberInputPinState {
            hovered: matches!(state, PinnedState::Hover | PinnedState::Active),
            focused: state == PinnedState::Focus,
            minus_hovered: false,
            plus_hovered: false,
        });
    }
    if let Some(at) = pin.freeze {
        ni = ni.freeze_motion_at(at);
    }

    Ok(ni.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    tokens: Option<f64>,
    budget: Option<f64>,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            tokens: Some(32000.),
            budget: Some(25.),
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
                NumberInput::new("demo-nmi-tokens")
                    .label("Max tokens per run")
                    .unit("tokens")
                    .value(self.tokens)
                    .min(1000.)
                    .max(200000.)
                    .step(1000.)
                    .hint("Hold + / - or use Up / Down / PageUp / PageDown.")
                    .on_value_change({
                        let weak = weak.clone();
                        move |v, _, cx| {
                            _ = weak.update(cx, |this, cx| {
                                this.tokens = v;
                                cx.notify();
                            });
                        }
                    }),
            )
            .child(
                NumberInput::new("demo-nmi-budget")
                    .label("Budget per run")
                    .prefix("$")
                    .value(self.budget)
                    .min(0.)
                    .max(100.)
                    .step(5.)
                    .format(NumberFormatOptions::decimals(2, 2))
                    .on_value_change(move |v, _, cx| {
                        _ = weak.update(cx, |this, cx| {
                            this.budget = v;
                            cx.notify();
                        });
                    }),
            )
            .child(div().text_xs().text_color(theme.muted).child(format!(
                "tokens={:?} · budget={:?}",
                self.tokens, self.budget
            )))
    }
}
