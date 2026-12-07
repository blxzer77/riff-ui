//! Select: story cells matching `stories/select.json` plus a live demo.

use gpui_kit::assets::IconName;
use gpui_kit::*;
use riff_ui::select::{Select, SelectIcon, SelectOption, SelectPinState, SelectSize};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "width",
    "stageWidth",
    "stageHeight",
    "size",
    "label",
    "optional",
    "hint",
    "error",
    "invalid",
    "placeholder",
    "defaultValue",
    "defaultOpen",
    "disabled",
    "options",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let size = match props.str("size") {
        None | Some("md") => SelectSize::Md,
        Some("sm") => SelectSize::Sm,
        Some("lg") => SelectSize::Lg,
        Some(other) => return Err(format!("unknown size {other:?}")),
    };

    let raw_opts = props
        .objects("options")
        .ok_or_else(|| "missing options array".to_owned())?;
    let mut options = Vec::with_capacity(raw_opts.len());
    for obj in raw_opts {
        let value = obj
            .str("value")
            .ok_or_else(|| "option missing value".to_owned())?;
        let label = obj
            .str("label")
            .ok_or_else(|| "option missing label".to_owned())?;
        let mut opt = SelectOption::new(value.to_owned(), label.to_owned());
        if let Some(desc) = obj.str("description") {
            opt = opt.description(desc.to_owned());
        }
        if let Some(icon) = obj.str("icon") {
            opt = opt.icon(SelectIcon::path(format!("icons/{icon}.svg")));
        }
        if obj.bool("disabled") {
            opt = opt.disabled(true);
        }
        options.push(opt);
    }

    let open = props.bool("defaultOpen");
    let mut sel = Select::new(SharedString::from(format!("story-sel-{id}")))
        .options(options)
        .size(size);
    if let Some(w) = props.f32("width").or_else(|| props.f32("stageWidth")) {
        sel = sel.w(px(w));
    }
    if let Some(label) = props.str("label") {
        sel = sel.label(label.to_owned());
    }
    if props.bool("optional") {
        sel = sel.optional(true);
    }
    if let Some(hint) = props.str("hint") {
        sel = sel.hint(hint.to_owned());
    }
    if let Some(error) = props.str("error") {
        sel = sel.error(error.to_owned());
    }
    if props.bool("invalid") {
        sel = sel.invalid(true);
    }
    if let Some(ph) = props.str("placeholder") {
        sel = sel.placeholder(ph.to_owned());
    }
    if let Some(dv) = props.str("defaultValue") {
        sel = sel.default_value(dv.to_owned());
    }
    if props.bool("disabled") {
        sel = sel.disabled(true);
    }
    if open {
        sel = sel.open(true).inline(true);
    }
    if let Some(state) = pin.state {
        sel = sel.force_state(SelectPinState {
            hovered: matches!(state, PinnedState::Hover | PinnedState::Active),
            focused: state == PinnedState::Focus,
            open,
        });
    }
    if let Some(at) = pin.freeze {
        sel = sel.freeze_motion_at(at);
    }

    if let (Some(sw), Some(sh)) = (props.f32("stageWidth"), props.f32("stageHeight")) {
        Ok(div().w(px(sw)).h(px(sh)).child(sel).into_any_element())
    } else {
        Ok(sel.into_any_element())
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    model: Option<String>,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            model: Some("auto".to_owned()),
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
            .w(px(300.))
            .child(
                Select::new("demo-sel-model")
                    .label("Default model")
                    .hint("Click or press Up/Down/A–Z to jump.")
                    .options([
                        SelectOption::new("auto", "Auto")
                            .description("Picks the model for each message")
                            .icon(IconName::Sparkles),
                        SelectOption::new("opus", "Claude Opus")
                            .description("Best for hard, long questions")
                            .icon(IconName::Star),
                        SelectOption::new("global", "Global Edge")
                            .description("Low-latency global router")
                            .icon(IconName::Globe),
                        SelectOption::new("custom", "Custom endpoint")
                            .description("Add an endpoint first")
                            .disabled(true),
                    ])
                    .value(self.model.clone())
                    .on_change(move |v, _, _, cx| {
                        let next = Some(v.to_owned());
                        _ = weak.update(cx, |this, cx| {
                            this.model = next;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted)
                    .child(format!("model={:?}", self.model)),
            )
    }
}
