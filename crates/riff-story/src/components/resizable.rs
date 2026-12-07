//! Resizable: story cells matching `stories/resizable.json` plus a live demo.

use gpui_kit::*;
use riff_ui::resizable::{
    ResizableDirection, ResizableHandle, ResizablePanel, ResizablePanelGroup, ResizablePin,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "width",
    "height",
    "direction",
    "withHandle",
    "panels",
    "nested",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let width = props.f32("width").unwrap_or(400.);
    let height = props.f32("height").unwrap_or(160.);
    let direction = match props.str("direction").unwrap_or("horizontal") {
        "horizontal" => ResizableDirection::Horizontal,
        "vertical" => ResizableDirection::Vertical,
        other => return Err(format!("unknown direction {other:?}")),
    };
    let with_handle = props.bool("withHandle");
    let nested = props.bool("nested");

    let mut panels = Vec::new();
    if let Some(raw_panels) = props.objects("panels") {
        for raw in raw_panels {
            let label = raw.str("label").unwrap_or("").to_owned();
            let sz = raw.f32("defaultSize").unwrap_or(50.);
            panels.push((label, sz));
        }
    }

    let mut rpin = ResizablePin::default();
    match pin.state {
        Some(PinnedState::Hover | PinnedState::Active) => rpin.hover_handle = Some(0),
        Some(PinnedState::Focus) => rpin.focus_handle = Some(0),
        None => {}
    }

    Ok(ResizableStoryCell {
        id: SharedString::from(format!("story-rsz-{id}")),
        width: px(width),
        height: px(height),
        direction,
        with_handle,
        nested,
        panels,
        pin: rpin,
    }
    .into_any_element())
}

fn pane_body(label: &str, sub: &str, theme: &RiffTheme) -> AnyElement {
    div()
        .size_full()
        .py(px(12.))
        .px(px(14.))
        .flex()
        .flex_col()
        .gap(px(2.))
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(theme.ink)
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .child(label.to_owned()),
        )
        .child(
            div()
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(theme.muted)
                .child(sub.to_owned()),
        )
        .into_any_element()
}

#[derive(IntoElement)]
struct ResizableStoryCell {
    id: SharedString,
    width: Pixels,
    height: Pixels,
    direction: ResizableDirection,
    with_handle: bool,
    nested: bool,
    panels: Vec<(String, f32)>,
    pin: ResizablePin,
}

impl RenderOnce for ResizableStoryCell {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let inner_w = self.width - px(2.);
        let inner_h = self.height - px(2.);

        let group = if self.nested {
            let right_w = px((inner_w.as_f32() - 1.) * 0.68);
            let inner_v =
                ResizablePanelGroup::new(SharedString::from(format!("{}-inner", self.id)))
                    .vertical()
                    .w(right_w)
                    .h(inner_h)
                    .panel(
                        ResizablePanel::new("output", pane_body("Output", "60%", theme))
                            .default_size(60.),
                    )
                    .handle(ResizableHandle::new())
                    .panel(
                        ResizablePanel::new("trace", pane_body("Trace", "40%", theme))
                            .default_size(40.),
                    );

            ResizablePanelGroup::new(self.id)
                .horizontal()
                .w(inner_w)
                .h(inner_h)
                .panel(
                    ResizablePanel::new("runs", pane_body("Runs", "32%", theme)).default_size(32.),
                )
                .handle(ResizableHandle::new().with_handle(true))
                .panel(ResizablePanel::new("right", inner_v).default_size(68.))
        } else {
            let mut g = ResizablePanelGroup::new(self.id)
                .direction(self.direction)
                .w(inner_w)
                .h(inner_h)
                .pin(self.pin);
            for (i, (label, sz)) in self.panels.into_iter().enumerate() {
                if i > 0 {
                    g = g.handle(ResizableHandle::new().with_handle(self.with_handle));
                }
                let sub = format!("{}%", sz.round() as i32);
                g = g.panel(
                    ResizablePanel::new(
                        SharedString::from(format!("p-{i}")),
                        pane_body(&label, &sub, theme),
                    )
                    .default_size(sz),
                );
            }
            g
        };

        div()
            .w(self.width)
            .h(self.height)
            .border_1()
            .border_color(theme.border)
            .rounded(theme.radius_lg)
            .bg(theme.surface)
            .overflow_hidden()
            .font_family(theme.font_family.clone())
            .child(group)
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    sizes: Vec<f32>,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            sizes: vec![30., 70.],
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let weak = cx.entity().downgrade();
        let left_pct = self.sizes.first().copied().unwrap_or(30.).round() as i32;
        let right_pct = self.sizes.get(1).copied().unwrap_or(70.).round() as i32;

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .w(px(560.))
                    .h(px(220.))
                    .border_1()
                    .border_color(theme.border)
                    .rounded(theme.radius_lg)
                    .bg(theme.surface)
                    .overflow_hidden()
                    .child(
                        ResizablePanelGroup::new("demo-resizable")
                            .horizontal()
                            .w(px(558.))
                            .h(px(218.))
                            .on_layout(move |sizes, _, cx| {
                                let next = sizes.to_vec();
                                let _ = weak.update(cx, |this, cx| {
                                    this.sizes = next;
                                    cx.notify();
                                });
                            })
                            .panel(
                                ResizablePanel::new(
                                    "sidebar",
                                    pane_body("Sidebar (collapsible)", &format!("{left_pct}%"), theme),
                                )
                                .default_size(30.)
                                .min_size(18.)
                                .max_size(50.)
                                .collapsible(true),
                            )
                            .handle(
                                ResizableHandle::new()
                                    .with_handle(true)
                                    .accessibility_label("Resize sidebar"),
                            )
                            .panel(
                                ResizablePanel::new(
                                    "workspace",
                                    pane_body("Workspace", &format!("{right_pct}%"), theme),
                                )
                                .default_size(70.)
                                .min_size(40.),
                            ),
                    ),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme.muted)
                    .child(format!(
                        "Drag the grip, double-click to reset, or focus and use arrows/Enter · {left_pct}% / {right_pct}%"
                    )),
            )
    }
}
