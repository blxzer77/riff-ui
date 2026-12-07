use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, FontWeight, IntoElement,
    ParentElement as _, Render, Styled as _, Window, div, px,
};
use riff_ui::grid_background::{GridBackground, GridDirection};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    for key in props.keys() {
        if !matches!(
            key,
            "width" | "height" | "size" | "fade" | "speed" | "reveal" | "color" | "label"
        ) {
            return Err(format!("unknown grid-background prop: {key}"));
        }
    }

    let width = props.f32("width").unwrap_or(320.0);
    let height = props.f32("height").unwrap_or(180.0);
    let size = props.f32("size").unwrap_or(48.0);
    let fade = props.f32("fade").unwrap_or(70.0);
    let speed = props.f32("speed").unwrap_or(0.0);
    let reveal = props.bool_or("reveal", false);
    let label = props.str("label").unwrap_or("").to_owned();

    let mut gb = GridBackground::new(id.to_owned())
        .width(px(width))
        .height(px(height))
        .cell_size(size)
        .fade(fade)
        .speed(speed)
        .reveal(reveal);

    if let Some("blue") = props.str("color") {
        gb = gb.color(
            gpui_kit::Rgba {
                r: 1.0 / 255.0,
                g: 144.0 / 255.0,
                b: 254.0 / 255.0,
                a: 0.16,
            }
            .into(),
        );
    } else if let Some(other) = props.str("color") {
        return Err(format!("unknown color preset: {other}"));
    }

    if let Some(at) = pin.freeze {
        gb = gb.freeze(at);
    }

    Ok(gb.child(GridLabel { text: label }).into_any_element())
}

#[derive(IntoElement)]
struct GridLabel {
    text: String,
}

impl gpui_kit::RenderOnce for GridLabel {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .font_family(theme.font_family.clone())
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.muted)
            .child(self.text)
    }
}

struct GridDemoView;

impl Render for GridDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        GridBackground::new("grid-demo")
            .width(px(560.))
            .height(px(260.))
            .cell_size(40.)
            .speed(3.0)
            .direction(GridDirection::Diagonal)
            .reveal(true)
            .child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.ink)
                    .child("Drifting radial-faded grid background"),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| GridDemoView).into()
}
