//! TagInput: story cells matching `stories/tag-input.json` plus a live demo.

use gpui_kit::*;
use riff_ui::tag_input::{TagInput, TagInputPinState};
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
    "avatar",
    "max",
    "splitOnSpace",
    "disabled",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let mut ti = TagInput::new(SharedString::from(format!("story-tag-{id}")));
    if let Some(w) = props.f32("width") {
        ti = ti.w(px(w));
    }
    if let Some(label) = props.str("label") {
        ti = ti.label(label.to_owned());
    }
    if props.bool("optional") {
        ti = ti.optional(true);
    }
    if let Some(hint) = props.str("hint") {
        ti = ti.hint(hint.to_owned());
    }
    if let Some(error) = props.str("error") {
        ti = ti.error(error.to_owned());
    }
    if props.bool("invalid") {
        ti = ti.invalid(true);
    }
    if let Some(ph) = props.str("placeholder") {
        ti = ti.placeholder(ph.to_owned());
    }
    if let Some(vals) = props.strings("defaultValue") {
        ti = ti.default_value(vals.into_iter().map(str::to_owned));
    }
    if props.bool("avatar") {
        ti = ti.avatar(true);
    }
    if let Some(m) = props.i64("max") {
        ti = ti.max(m.max(0) as usize);
    }
    if props.bool("splitOnSpace") {
        ti = ti.split_on_space(true);
    }
    if props.bool("disabled") {
        ti = ti.disabled(true);
    }
    if let Some(state) = pin.state {
        ti = ti.force_state(TagInputPinState {
            hovered: matches!(state, PinnedState::Hover | PinnedState::Active),
            focused: state == PinnedState::Focus,
            armed_last: false,
        });
    }
    if let Some(at) = pin.freeze {
        ti = ti.freeze_motion_at(at);
    }

    Ok(ti.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    emails: Vec<String>,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            emails: vec!["maya@acme.co".to_owned(), "alex@acme.co".to_owned()],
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
            .w(px(360.))
            .child(
                TagInput::new("demo-tag-emails")
                    .label("Invite teammates")
                    .avatar(true)
                    .split_on_space(true)
                    .max(8)
                    .placeholder("name@company.com")
                    .hint("Press Enter, comma, or space to add.")
                    .value(self.emails.clone())
                    .normalize(|s| s.trim().to_lowercase())
                    .validate(|s| {
                        if s.contains('@') && s.contains('.') {
                            Ok(())
                        } else {
                            Err(format!("“{s}” doesn't look like an email address."))
                        }
                    })
                    .on_change(move |tags, _, cx| {
                        let next = tags.to_vec();
                        _ = weak.update(cx, |this, cx| {
                            this.emails = next;
                            cx.notify();
                        });
                    }),
            )
            .child(div().text_xs().text_color(theme.muted).child(format!(
                "{} invited: {}",
                self.emails.len(),
                self.emails.join(", ")
            )))
    }
}
