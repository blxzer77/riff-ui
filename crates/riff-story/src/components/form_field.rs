//! FormField: story cells matching `stories/form-field.json` plus a live demo.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::*;
use riff_ui::form_field::FormField;
use riff_ui::text_field::TextField;
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "width",
    "label",
    "required",
    "optional",
    "hint",
    "error",
    "invalid",
    "counter",
    "disabled",
    "placeholder",
    "defaultValue",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let mut ff = FormField::new(SharedString::from(format!("story-ff-{id}")));
    if let Some(w) = props.f32("width") {
        ff = ff.w(px(w));
    }
    if let Some(label) = props.str("label") {
        ff = ff.label(label.to_owned());
    }
    if props.bool("required") {
        ff = ff.required(true);
    }
    if props.bool("optional") {
        ff = ff.optional(true);
    }
    if let Some(hint) = props.str("hint") {
        ff = ff.hint(hint.to_owned());
    }
    if let Some(error) = props.str("error") {
        ff = ff.error(error.to_owned());
    }
    if props.bool("invalid") {
        ff = ff.invalid(true);
    }
    if let Some(counter) = props.str("counter") {
        ff = ff.counter(counter.to_owned());
    }
    if props.bool("disabled") {
        ff = ff.disabled(true);
    }
    if let Some(at) = pin.freeze {
        ff = ff.freeze_motion_at(at);
    }

    let value = props.str("defaultValue").map(str::to_owned);
    let placeholder = props.str("placeholder").map(str::to_owned);

    ff = ff.child(PlainControl { value, placeholder });
    Ok(ff.into_any_element())
}

#[derive(IntoElement)]
struct PlainControl {
    value: Option<String>,
    placeholder: Option<String>,
}

impl RenderOnce for PlainControl {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let (text, color) = match self.value {
            Some(v) if !v.is_empty() => (SharedString::from(v), theme.ink),
            _ => (
                SharedString::from(self.placeholder.unwrap_or_default()),
                theme.placeholder,
            ),
        };

        div()
            .w_full()
            .h(px(36.))
            .px(px(12.))
            .rounded(px(8.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.surface)
            .flex()
            .items_center()
            .text_size(px(13.5))
            .line_height(px(20.))
            .text_color(color)
            .child(text)
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    budget: Rc<RefCell<String>>,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            budget: Rc::new(RefCell::new("40".to_owned())),
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let budget_val = self.budget.borrow().clone();
        let over = budget_val.parse::<f64>().is_ok_and(|n| n > 100.0);
        let budget_rc = self.budget.clone();

        let mut budget_field = FormField::new("demo-ff-budget")
            .label("Budget per run")
            .required(true)
            .hint("In US dollars – stops once it is spent.")
            .counter(format!("{}/6", budget_val.len()));
        if over {
            budget_field = budget_field.error("Your plan allows up to $100 per run.");
        }

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w(px(340.))
            .child(
                budget_field.child(
                    TextField::new("demo-ff-budget-input")
                        .prefix("$")
                        .value(budget_val)
                        .invalid(over)
                        .on_change(move |v, _, _| {
                            *budget_rc.borrow_mut() = v.to_owned();
                        }),
                ),
            )
            .child(
                FormField::new("demo-ff-locked")
                    .label("Region")
                    .optional(true)
                    .hint("Disabled state dims the full FormField.")
                    .disabled(true)
                    .child(PlainControl {
                        value: Some("eu-central-1".to_owned()),
                        placeholder: None,
                    }),
            )
    }
}
