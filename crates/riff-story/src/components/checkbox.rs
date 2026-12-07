//! Checkbox: story cells matching `stories/checkbox.json` plus a live demo.

use gpui_kit::*;
use riff_ui::checkbox::{Checkbox, CheckboxPinState, CheckboxVariant};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "width",
    "label",
    "description",
    "defaultChecked",
    "indeterminate",
    "disabled",
    "invalid",
    "error",
    "variant",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let variant = match props.str("variant") {
        None | Some("plain") => CheckboxVariant::Plain,
        Some("card") => CheckboxVariant::Card,
        Some(other) => return Err(format!("unknown variant {other:?}")),
    };

    let mut cb = Checkbox::new(SharedString::from(format!("story-cb-{id}"))).variant(variant);
    if let Some(w) = props.f32("width") {
        cb = cb.w(px(w));
    }
    if let Some(label) = props.str("label") {
        cb = cb.label(label.to_owned());
    }
    if let Some(desc) = props.str("description") {
        cb = cb.description(desc.to_owned());
    }
    if props.bool("defaultChecked") {
        cb = cb.default_checked(true);
    }
    if props.bool("indeterminate") {
        cb = cb.indeterminate(true);
    }
    if props.bool("disabled") {
        cb = cb.disabled(true);
    }
    if props.bool("invalid") {
        cb = cb.invalid(true);
    }
    if let Some(error) = props.str("error") {
        cb = cb.error(error.to_owned());
    }
    if let Some(state) = pin.state {
        cb = cb.force_state(CheckboxPinState {
            hovered: matches!(state, PinnedState::Hover | PinnedState::Active),
            active: state == PinnedState::Active,
            focused: state == PinnedState::Focus,
        });
    }
    if let Some(at) = pin.freeze {
        cb = cb.freeze_motion_at(at);
    }

    Ok(cb.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    items: [bool; 3],
    terms: bool,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            items: [true, false, false],
            terms: true,
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let all_on = self.items.iter().all(|&v| v);
        let any_on = self.items.iter().any(|&v| v);
        let weak = cx.entity().downgrade();

        div()
            .flex()
            .flex_col()
            .gap_3()
            .w(px(320.))
            .child(
                Checkbox::new("demo-cb-all")
                    .label("Select all checks")
                    .checked(all_on)
                    .indeterminate(any_on && !all_on)
                    .on_change({
                        let weak = weak.clone();
                        move |_, _, cx| {
                            _ = weak.update(cx, |this, cx| {
                                let target = !this.items.iter().all(|&v| v);
                                this.items = [target; 3];
                                cx.notify();
                            });
                        }
                    }),
            )
            .child(
                div().pl(px(26.)).flex().flex_col().gap_2().children(
                    ["cargo test", "cargo clippy", "cargo fmt"]
                        .into_iter()
                        .enumerate()
                        .map(|(idx, name)| {
                            let weak = weak.clone();
                            Checkbox::new(("demo-cb-item", idx))
                                .label(name)
                                .checked(self.items[idx])
                                .on_change(move |v, _, cx| {
                                    _ = weak.update(cx, |this, cx| {
                                        this.items[idx] = v;
                                        cx.notify();
                                    });
                                })
                        }),
                ),
            )
            .child({
                let mut cb = Checkbox::new("demo-cb-card")
                    .card()
                    .label("Accept deployment policy")
                    .description("Required before pushing release tags.")
                    .checked(self.terms)
                    .on_change(move |v, _, cx| {
                        _ = weak.update(cx, |this, cx| {
                            this.terms = v;
                            cx.notify();
                        });
                    });
                if !self.terms {
                    cb = cb.error("Confirm the deployment policy to continue.");
                }
                cb
            })
            .child(div().text_xs().text_color(theme.muted).child(format!(
                "{} of 3 checks selected",
                self.items.iter().filter(|&&v| v).count()
            )))
    }
}
