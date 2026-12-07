//! Gradient Floor: story cells and live animated palette demo.

use gpui_kit::*;
use riff_ui::button::{Button, ButtonSize};
use riff_ui::gradient_floor::GradientFloor;
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "width", "height", "colors", "speed", "label", "headline", "subtitle",
];

fn parse_hex(s: &str) -> Result<Hsla, String> {
    let hex = s
        .strip_prefix('#')
        .ok_or_else(|| format!("expected #rrggbb color, got {s:?}"))?;
    if hex.len() != 6 {
        return Err(format!("expected 6-digit hex color, got {s:?}"));
    }
    let val = u32::from_str_radix(hex, 16).map_err(|_| format!("invalid hex color {s:?}"))?;
    Ok(rgb(val).into())
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let width = props.f32("width").unwrap_or(480.0);
    let height = props.f32("height").unwrap_or(240.0);
    let speed = props.f32("speed").unwrap_or(0.0);

    let mut floor = GradientFloor::new(SharedString::from(format!("story-{id}")))
        .width(px(width))
        .height(px(height))
        .speed(speed);

    if let Some(raw_colors) = props.strings("colors") {
        if raw_colors.len() != 3 {
            return Err(format!(
                "gradient-floor expects exactly 3 colors, got {}",
                raw_colors.len()
            ));
        }
        let c0 = parse_hex(raw_colors[0])?;
        let c1 = parse_hex(raw_colors[1])?;
        let c2 = parse_hex(raw_colors[2])?;
        floor = floor.colors([c0, c1, c2]);
    }

    if let Some(at) = pin.freeze {
        floor = floor.freeze(at);
    }

    if let Some(headline) = props.str("headline") {
        floor = floor.child(FloorContent {
            headline: headline.to_owned(),
            subtitle: props.str("subtitle").map(str::to_owned),
        });
    } else if let Some(label) = props.str("label") {
        floor = floor.child(FloorLabel {
            text: label.to_owned(),
        });
    }

    Ok(floor.into_any_element())
}

#[derive(IntoElement)]
struct FloorLabel {
    text: String,
}

impl RenderOnce for FloorLabel {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        div()
            .size_full()
            .px(px(16.))
            .py(px(14.))
            .font_family(theme.font_family.clone())
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .line_height(px(18.))
            .text_color(theme.muted)
            .child(self.text)
    }
}

#[derive(IntoElement)]
struct FloorContent {
    headline: String,
    subtitle: Option<String>,
}

impl RenderOnce for FloorContent {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let mut col = div()
            .size_full()
            .px(px(24.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .font_family(theme.font_family.clone())
            .child(
                div()
                    .text_size(px(20.))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(26.))
                    .text_color(theme.ink)
                    .child(self.headline),
            );
        if let Some(sub) = self.subtitle {
            col = col.child(
                div()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .text_color(theme.muted)
                    .child(sub),
            );
        }
        col
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

#[derive(Default)]
struct Demo {
    palette_idx: usize,
    paused: bool,
}

const PALETTES: [(&str, [u32; 3]); 3] = [
    ("Sunset", [0xFF7700, 0xFF0055, 0x0073FF]),
    ("Ocean", [0x22D3EE, 0x3B82F6, 0x6366F1]),
    ("Emerald", [0xA3E635, 0x10B981, 0x0D9488]),
];

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (name, cols) = PALETTES[self.palette_idx];
        let mut floor = GradientFloor::new("gf-demo")
            .width(px(560.))
            .height(px(280.))
            .colors([
                rgb(cols[0]).into(),
                rgb(cols[1]).into(),
                rgb(cols[2]).into(),
            ])
            .speed(if self.paused { 0.0 } else { 3.0 })
            .child(FloorContent {
                headline: format!("Gradient Floor · {name}"),
                subtitle: Some(
                    "Dual-layer Gaussian-blurred horizon with plus-lighter bloom.".to_owned(),
                ),
            });
        if self.paused {
            floor = floor.freeze(std::time::Duration::ZERO);
        }

        div().flex().flex_col().gap_3().child(floor).child(
            div()
                .flex()
                .gap_2()
                .child(
                    Button::new("gf-palette")
                        .secondary()
                        .size(ButtonSize::Sm)
                        .label(format!("Palette: {name}"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.palette_idx = (this.palette_idx + 1) % PALETTES.len();
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("gf-pause")
                        .secondary()
                        .size(ButtonSize::Sm)
                        .label(if self.paused { "Resume" } else { "Pause" })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.paused = !this.paused;
                            cx.notify();
                        })),
                ),
        )
    }
}
