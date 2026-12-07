//! TextField: story cells matching `stories/text-field.json` plus a live form demo.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use riff_ui::text_field::{TextField, TextFieldPinState, TextFieldSize};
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
    "prefixIcon",
    "suffix",
    "suffixIcon",
    "placeholder",
    "defaultValue",
    "readOnly",
    "disabled",
    "clearable",
    "copyable",
    "type",
    "counter",
    "maxLength",
    "revealed",
    "copied",
    "monospace",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let size = match props.str("size") {
        None | Some("md") => TextFieldSize::Md,
        Some("sm") => TextFieldSize::Sm,
        Some("lg") => TextFieldSize::Lg,
        Some(other) => return Err(format!("unknown size {other:?}")),
    };

    let mut tf = TextField::new(SharedString::from(format!("story-tf-{id}"))).size(size);
    if let Some(w) = props.f32("width") {
        tf = tf.w(px(w));
    }
    if let Some(label) = props.str("label") {
        tf = tf.label(label.to_owned());
    }
    if props.bool("optional") {
        tf = tf.optional(true);
    }
    if let Some(hint) = props.str("hint") {
        tf = tf.hint(hint.to_owned());
    }
    if let Some(error) = props.str("error") {
        tf = tf.error(error.to_owned());
    }
    if props.bool("invalid") {
        tf = tf.invalid(true);
    }
    if let Some(prefix) = props.str("prefix") {
        tf = tf.prefix(prefix.to_owned());
    }
    if let Some(icon) = props.str("prefixIcon") {
        tf = tf.prefix(riff_ui::text_field::TextFieldAffix::icon(format!(
            "icons/{icon}.svg"
        )));
    }
    if let Some(suffix) = props.str("suffix") {
        tf = tf.suffix(suffix.to_owned());
    }
    if let Some(icon) = props.str("suffixIcon") {
        tf = tf.suffix(riff_ui::text_field::TextFieldAffix::icon(format!(
            "icons/{icon}.svg"
        )));
    }
    if let Some(ph) = props.str("placeholder") {
        tf = tf.placeholder(ph.to_owned());
    }
    if let Some(dv) = props.str("defaultValue") {
        tf = tf.default_value(dv.to_owned());
    }
    if props.bool("readOnly") {
        tf = tf.read_only(true);
    }
    if props.bool("disabled") {
        tf = tf.disabled(true);
    }
    if props.bool("clearable") {
        tf = tf.clearable(true);
    }
    if props.bool("copyable") {
        tf = tf.copyable(true);
    }
    if let Some(ty) = props.str("type") {
        match ty {
            "text" => {}
            "password" => tf = tf.password(true),
            other => return Err(format!("unknown type {other:?}")),
        }
    }
    if props.bool("counter") {
        tf = tf.counter(true);
    }
    if let Some(max) = props.i64("maxLength") {
        tf = tf.max_length(max.max(0) as usize);
    }
    if props.bool("monospace") {
        tf = tf.monospace(true);
    }

    let revealed = props.bool("revealed").then_some(true);
    let copied = props.bool("copied").then_some(true);
    if pin.state.is_some() || revealed.is_some() || copied.is_some() {
        tf = tf.force_state(TextFieldPinState {
            hovered: matches!(pin.state, Some(PinnedState::Hover | PinnedState::Active)),
            focused: pin.state == Some(PinnedState::Focus),
            action_focused: false,
            revealed,
            copied,
        });
    }
    if let Some(at) = pin.freeze {
        tf = tf.freeze_motion_at(at);
    }

    Ok(tf.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    slug: Rc<RefCell<String>>,
    submitted: Option<String>,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            slug: Rc::new(RefCell::new("design-ops".to_owned())),
            submitted: None,
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let slug_val = self.slug.borrow().clone();
        let slug_valid = slug_val
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        let slug_rc = self.slug.clone();
        let weak_submit = cx.entity().downgrade();

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w(px(360.))
            .child(
                TextField::new("demo-tf-name")
                    .label("Workspace name")
                    .placeholder("Acme Design")
                    .max_length(32)
                    .counter(true)
                    .clearable(true)
                    .auto_focus(true)
                    .on_submit(move |val, _, cx| {
                        _ = weak_submit.update(cx, |this, cx| {
                            this.submitted = Some(val.to_owned());
                            cx.notify();
                        });
                    }),
            )
            .child({
                let mut tf = TextField::new("demo-tf-slug")
                    .label("Workspace URL")
                    .prefix("acme.app/")
                    .value(slug_val.clone())
                    .hint("Lowercase letters, numbers and dashes.")
                    .on_change(move |val, _, _| {
                        *slug_rc.borrow_mut() = val.to_owned();
                    });
                if !slug_valid {
                    tf = tf.error("Only lowercase letters, numbers and dashes.");
                }
                tf
            })
            .child(
                TextField::new("demo-tf-search")
                    .prefix_icon(IconName::Search)
                    .placeholder("Filter tokens...")
                    .clearable(true),
            )
            .child(
                TextField::new("demo-tf-password")
                    .label("Password")
                    .optional(true)
                    .password(true)
                    .default_value("correct-horse"),
            )
            .child(
                TextField::new("demo-tf-key")
                    .label("API key")
                    .monospace(true)
                    .read_only(true)
                    .copyable(true)
                    .default_value("rk_live_98a7b6c5d4e3f2a1"),
            )
            .when_some(self.submitted.clone(), |d, sub| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(theme.muted)
                        .child(format!("Submitted: {sub}")),
                )
            })
    }
}
