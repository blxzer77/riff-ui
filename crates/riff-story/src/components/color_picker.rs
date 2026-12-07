//! ColorPicker & ColorPickerPanel: story cells matching `stories/color-picker.json` plus a live demo.

use gpui_kit::*;
use riff_ui::color_picker::{
    ColorPicker, ColorPickerPanel, ColorPickerPinState, ColorPickerSize, ColorPreset,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "variant",
    "width",
    "stageWidth",
    "stageHeight",
    "size",
    "defaultValue",
    "alpha",
    "showValue",
    "label",
    "presets",
    "defaultOpen",
    "disabled",
];

fn parse_presets(props: &Props) -> Vec<ColorPreset> {
    if let Some(objs) = props.objects("presets") {
        return objs
            .into_iter()
            .filter_map(|o| {
                let val = o.str("value")?;
                let lbl = o.str("label").unwrap_or(val);
                Some(ColorPreset::new(val.to_owned(), lbl.to_owned()))
            })
            .collect();
    }
    if let Some(strs) = props.strings("presets") {
        return strs
            .into_iter()
            .map(|s| ColorPreset::hex(s.to_owned()))
            .collect();
    }
    Vec::new()
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let presets = parse_presets(props);
    if props.str("variant") == Some("panel") {
        let mut panel = ColorPickerPanel::new(SharedString::from(format!("story-clp-panel-{id}")))
            .alpha(props.bool("alpha"))
            .presets(presets);
        if let Some(w) = props.f32("width") {
            panel = panel.w(px(w));
        }
        if let Some(dv) = props.str("defaultValue") {
            panel = panel.default_value(dv.to_owned());
        }
        return Ok(panel.into_any_element());
    }

    let size = match props.str("size") {
        None | Some("md") => ColorPickerSize::Md,
        Some("sm") => ColorPickerSize::Sm,
        Some(other) => return Err(format!("unknown size {other:?}")),
    };

    let open = props.bool("defaultOpen");
    let mut cp = ColorPicker::new(SharedString::from(format!("story-clp-{id}")))
        .size(size)
        .alpha(props.bool("alpha"))
        .show_value(props.bool_or("showValue", true))
        .presets(presets);

    if let Some(dv) = props.str("defaultValue") {
        cp = cp.default_value(dv.to_owned());
    }
    if let Some(lbl) = props.str("label") {
        cp = cp.label(lbl.to_owned());
    }
    if props.bool("disabled") {
        cp = cp.disabled(true);
    }
    if open {
        cp = cp.default_open(true).inline(true);
    }
    if pin.state.is_some() || open {
        cp = cp.force_state(ColorPickerPinState {
            hovered: pin.state == Some(PinnedState::Hover),
            focused: pin.state == Some(PinnedState::Focus),
            open,
        });
    }
    if let Some(at) = pin.freeze {
        cp = cp.freeze_motion_at(at);
    }

    if let (Some(sw), Some(sh)) = (props.f32("stageWidth"), props.f32("stageHeight")) {
        return Ok(div()
            .w(px(sw))
            .h(px(sh))
            .flex()
            .flex_col()
            .items_start()
            .child(cp)
            .into_any_element());
    }
    Ok(cp.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    color: SharedString,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            color: SharedString::from("#0190fecc"),
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let entity = cx.entity().clone();
        let presets = [
            ColorPreset::new("#0190fe", "Blue"),
            ColorPreset::new("#13b3a0", "Teal"),
            ColorPreset::new("#e8b000", "Amber"),
            ColorPreset::new("#a651f0", "Purple"),
            ColorPreset::new("#f04438", "Red"),
        ];

        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                ColorPicker::new("demo-clp")
                    .label("Agent color")
                    .value(self.color.clone())
                    .alpha(true)
                    .presets(presets)
                    .on_value_change(move |hex, _, cx| {
                        let next = SharedString::from(hex.to_owned());
                        entity.update(cx, |s, cx| {
                            s.color = next;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(theme.muted)
                    .child(format!("Hex: {}", self.color)),
            )
    }
}
