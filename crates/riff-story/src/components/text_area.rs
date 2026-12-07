//! TextArea: story cells matching `stories/text-area.json` plus a live demo.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use riff_ui::text_area::{TextArea, TextAreaPinState};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "width",
    "label",
    "optional",
    "hint",
    "error",
    "invalid",
    "placeholder",
    "defaultValue",
    "readOnly",
    "disabled",
    "counter",
    "maxLength",
    "minRows",
    "maxRows",
    "expandable",
    "expandedRows",
    "expanded",
    "monospace",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let mut ta = TextArea::new(SharedString::from(format!("story-ta-{id}")));
    if let Some(w) = props.f32("width") {
        ta = ta.w(px(w));
    }
    if let Some(label) = props.str("label") {
        ta = ta.label(label.to_owned());
    }
    if props.bool("optional") {
        ta = ta.optional(true);
    }
    if let Some(hint) = props.str("hint") {
        ta = ta.hint(hint.to_owned());
    }
    if let Some(error) = props.str("error") {
        ta = ta.error(error.to_owned());
    }
    if props.bool("invalid") {
        ta = ta.invalid(true);
    }
    if let Some(ph) = props.str("placeholder") {
        ta = ta.placeholder(ph.to_owned());
    }
    if let Some(dv) = props.str("defaultValue") {
        ta = ta.default_value(dv.to_owned());
    }
    if props.bool("readOnly") {
        ta = ta.read_only(true);
    }
    if props.bool("disabled") {
        ta = ta.disabled(true);
    }
    if props.bool("counter") {
        ta = ta.counter(true);
    }
    if let Some(max) = props.i64("maxLength") {
        ta = ta.max_length(max.max(0) as usize);
    }
    if let Some(min_rows) = props.i64("minRows") {
        ta = ta.min_rows(min_rows.max(1) as usize);
    }
    if let Some(max_rows) = props.i64("maxRows") {
        ta = ta.max_rows(max_rows.max(1) as usize);
    }
    if props.bool("expandable") {
        ta = ta.expandable(true);
    }
    if let Some(expanded_rows) = props.i64("expandedRows") {
        ta = ta.expanded_rows(expanded_rows.max(1) as usize);
    }
    if props.bool("expanded") {
        ta = ta.expanded(true);
    }
    if props.bool("monospace") {
        ta = ta.monospace(true);
    }

    if pin.state.is_some() {
        ta = ta.force_state(TextAreaPinState {
            hovered: matches!(pin.state, Some(PinnedState::Hover | PinnedState::Active)),
            focused: pin.state == Some(PinnedState::Focus),
            expand_hovered: false,
        });
    }
    if let Some(at) = pin.freeze {
        ta = ta.freeze_motion_at(at);
    }

    Ok(ta.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    context: Rc<RefCell<String>>,
    submitted: Option<String>,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            context: Rc::new(RefCell::new(String::from(
                "Always explain file paths and verification commands clearly.",
            ))),
            submitted: None,
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let text = self.context.borrow().clone();
        let text_rc = self.context.clone();
        let weak = cx.entity().downgrade();

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w(px(380.))
            .child(
                TextArea::new("demo-ta-context")
                    .label("Company context")
                    .hint("Cmd/Ctrl+Enter to submit; Enter adds a new line.")
                    .value(text)
                    .max_length(2000)
                    .counter(true)
                    .min_rows(3)
                    .max_rows(6)
                    .expandable(true)
                    .expanded_rows(10)
                    .auto_focus(true)
                    .on_change(move |val, _, _| {
                        *text_rc.borrow_mut() = val.to_owned();
                    })
                    .on_submit_shortcut(move |val, _, cx| {
                        _ = weak.update(cx, |this, cx| {
                            this.submitted = Some(val.to_owned());
                            cx.notify();
                        });
                    }),
            )
            .child(
                TextArea::new("demo-ta-prompt")
                    .label("JSON schema")
                    .optional(true)
                    .monospace(true)
                    .min_rows(3)
                    .default_value("{\n  \"type\": \"object\",\n  \"required\": [\"name\"]\n}"),
            )
            .when_some(self.submitted.clone(), |d, sub| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(theme.muted)
                        .child(format!("Submitted ({} chars): {sub}", sub.chars().count())),
                )
            })
    }
}
