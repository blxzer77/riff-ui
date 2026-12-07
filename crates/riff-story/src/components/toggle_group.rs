//! ToggleGroup: story cells matching `stories/toggle-group.json` plus a live demo.

use gpui_kit::assets::IconName;
use gpui_kit::*;
use riff_ui::theme::RiffTheme;
use riff_ui::toggle_group::{
    ToggleGroup, ToggleGroupIcon, ToggleGroupItem, ToggleGroupPinState, ToggleGroupSize,
    ToggleGroupVariant,
};

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "width",
    "items",
    "type",
    "defaultValue",
    "size",
    "variant",
    "disabled",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let size = match props.str("size") {
        None | Some("md") => ToggleGroupSize::Md,
        Some("sm") => ToggleGroupSize::Sm,
        Some("lg") => ToggleGroupSize::Lg,
        Some(other) => return Err(format!("unknown size {other:?}")),
    };
    let variant = match props.str("variant") {
        None | Some("tray") => ToggleGroupVariant::Tray,
        Some("buttons") => ToggleGroupVariant::Buttons,
        Some(other) => return Err(format!("unknown variant {other:?}")),
    };
    let single = match props.str("type") {
        None | Some("multiple") => false,
        Some("single") => true,
        Some(other) => return Err(format!("unknown type {other:?}")),
    };

    let raw_items = props
        .objects("items")
        .ok_or_else(|| "missing items array".to_owned())?;

    let mut items = Vec::with_capacity(raw_items.len());
    for obj in raw_items {
        let value = obj
            .str("value")
            .ok_or_else(|| "item missing value".to_owned())?;
        let label = obj.str("label").unwrap_or("");
        let mut item = ToggleGroupItem::new(value.to_owned(), label.to_owned());
        if let Some(icon) = obj.str("icon") {
            item = item.icon(ToggleGroupIcon::path(format!("icons/{icon}.svg")));
        }
        if let Some(a11y) = obj.str("ariaLabel") {
            item = item.accessibility_label(a11y.to_owned());
        }
        if obj.bool("disabled") {
            item = item.disabled(true);
        }
        items.push(item);
    }

    let mut tg = ToggleGroup::new(SharedString::from(format!("story-tg-{id}")))
        .items(items)
        .size(size)
        .variant(variant);
    if single {
        tg = tg.single();
        if let Some(dv) = props.str("defaultValue") {
            tg = tg.default_value(dv.to_owned());
        }
    } else if let Some(vals) = props.strings("defaultValue") {
        tg = tg.default_values(vals.into_iter().map(str::to_owned));
    }

    if let Some(w) = props.f32("width") {
        tg = tg.w(px(w));
    }
    if props.bool("disabled") {
        tg = tg.disabled(true);
    }
    if let Some(state) = pin.state {
        tg = tg.force_state(ToggleGroupPinState {
            hovered_index: matches!(state, PinnedState::Hover).then_some(0),
            active_index: (state == PinnedState::Active).then_some(0),
            focused_index: (state == PinnedState::Focus).then_some(0),
        });
    }
    if let Some(at) = pin.freeze {
        tg = tg.freeze_motion_at(at);
    }

    Ok(tg.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    formats: Vec<SharedString>,
    layout: Option<SharedString>,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            formats: vec![SharedString::from("bold")],
            layout: Some(SharedString::from("grid")),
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
                ToggleGroup::new("demo-tg-formats")
                    .items([
                        ToggleGroupItem::icon_only("bold", IconName::Bold)
                            .accessibility_label("Bold"),
                        ToggleGroupItem::icon_only("italic", IconName::Italic)
                            .accessibility_label("Italic"),
                        ToggleGroupItem::icon_only("underline", IconName::Underline)
                            .accessibility_label("Underline"),
                        ToggleGroupItem::icon_only("code", IconName::Code)
                            .accessibility_label("Code"),
                    ])
                    .values(self.formats.iter().cloned())
                    .on_change({
                        let weak = weak.clone();
                        move |vals, _, cx| {
                            let next: Vec<SharedString> = vals.to_vec();
                            _ = weak.update(cx, |this, cx| {
                                this.formats = next;
                                cx.notify();
                            });
                        }
                    }),
            )
            .child(
                ToggleGroup::new("demo-tg-layout")
                    .buttons()
                    .single()
                    .items([
                        ToggleGroupItem::new("grid", "Grid").icon(IconName::LayoutGrid),
                        ToggleGroupItem::new("list", "List").icon(IconName::List),
                        ToggleGroupItem::new("code", "Code").icon(IconName::Code),
                    ])
                    .value(self.layout.clone())
                    .on_single_change(move |val, _, cx| {
                        let next = val.map(|s| SharedString::from(s.to_owned()));
                        _ = weak.update(cx, |this, cx| {
                            this.layout = next;
                            cx.notify();
                        });
                    }),
            )
            .child(div().text_xs().text_color(theme.muted).child(format!(
                        "formats=[{}] · layout={}",
                        self.formats
                            .iter()
                            .map(|s| s.as_ref())
                            .collect::<Vec<_>>()
                            .join(", "),
                        self.layout.as_deref().unwrap_or("none")
                    )))
    }
}
