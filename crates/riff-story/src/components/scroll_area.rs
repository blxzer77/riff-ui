//! ScrollArea: story cells matching `stories/scroll-area.json` plus a live demo.

use gpui_kit::*;
use riff_ui::scroll_area::{ScrollArea, ScrollAreaPin, ScrollOrientation, ScrollbarVisibility};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "width",
    "height",
    "orientation",
    "type",
    "fade",
    "items",
    "chips",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let orientation = match props.str("orientation").unwrap_or("vertical") {
        "vertical" => ScrollOrientation::Vertical,
        "horizontal" => ScrollOrientation::Horizontal,
        "both" => ScrollOrientation::Both,
        other => return Err(format!("unknown orientation {other:?}")),
    };
    let visibility = match props.str("type").unwrap_or("hover") {
        "hover" => ScrollbarVisibility::Hover,
        "scroll" => ScrollbarVisibility::Scroll,
        "always" => ScrollbarVisibility::Always,
        other => return Err(format!("unknown type {other:?}")),
    };
    let width = props.f32("width").unwrap_or(260.);
    let height = props.f32("height");
    let fade = props.bool("fade");
    let items: Option<Vec<String>> = props
        .strings("items")
        .map(|v| v.into_iter().map(str::to_owned).collect());
    let chips: Option<Vec<String>> = props
        .strings("chips")
        .map(|v| v.into_iter().map(str::to_owned).collect());

    let mut sa_pin = ScrollAreaPin::default();
    if matches!(pin.state, Some(PinnedState::Hover | PinnedState::Active)) {
        sa_pin.hovered = true;
        sa_pin.bar_hovered = true;
    }

    Ok(ScrollStoryCell {
        id: SharedString::from(format!("story-sa-{id}")),
        width: px(width),
        height: height.map(px),
        orientation,
        visibility,
        fade,
        items,
        chips,
        pin: sa_pin,
    }
    .into_any_element())
}

#[derive(IntoElement)]
struct ScrollStoryCell {
    id: SharedString,
    width: Pixels,
    height: Option<Pixels>,
    orientation: ScrollOrientation,
    visibility: ScrollbarVisibility,
    fade: bool,
    items: Option<Vec<String>>,
    chips: Option<Vec<String>>,
    pin: ScrollAreaPin,
}

impl RenderOnce for ScrollStoryCell {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let mut sa = ScrollArea::new(self.id)
            .orientation(self.orientation)
            .visibility(self.visibility)
            .fade(self.fade)
            .pin(self.pin);
        if let Some(h) = self.height {
            sa = sa.h(h);
        }

        if let Some(chips) = self.chips {
            let row = div()
                .flex()
                .flex_row()
                .gap(px(6.))
                .pt(px(12.))
                .px(px(12.))
                .pb(px(16.))
                .children(chips.into_iter().map(|c| {
                    div()
                        .flex_none()
                        .py(px(4.))
                        .px(px(10.))
                        .rounded(px(6.))
                        .bg(theme.subtle)
                        .text_color(theme.ink)
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .whitespace_nowrap()
                        .child(c)
                }));
            sa = sa.child(row);
        } else if let Some(items) = self.items {
            let col = div()
                .flex()
                .flex_col()
                .py(px(6.))
                .children(items.into_iter().map(|item| {
                    div()
                        .py(px(6.))
                        .px(px(14.))
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .text_color(theme.ink)
                        .whitespace_nowrap()
                        .child(item)
                }));
            sa = sa.child(col);
        }

        div()
            .w(self.width)
            .border_1()
            .border_color(theme.border)
            .rounded(theme.radius_lg)
            .bg(theme.surface)
            .overflow_hidden()
            .font_family(theme.font_family.clone())
            .child(sa)
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let items: Vec<AnyElement> = (1..=24)
            .map(|i| {
                div()
                    .py(px(6.))
                    .px(px(14.))
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(theme.ink)
                    .child(format!("Run #{i:02} · Completed in {}ms", 120 + i * 17))
                    .into_any_element()
            })
            .collect();

        div()
            .w(px(340.))
            .border_1()
            .border_color(theme.border)
            .rounded(theme.radius_lg)
            .bg(theme.surface)
            .overflow_hidden()
            .child(
                ScrollArea::new("demo-scroll-area")
                    .h(px(220.))
                    .fade(true)
                    .accessibility_label("Recent runs")
                    .child(div().flex().flex_col().py(px(6.)).children(items)),
            )
    }
}
