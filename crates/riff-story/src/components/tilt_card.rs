//! Tilt Card: story cells matching `stories/tilt-card.json` plus a live
//! pointer-tracking demo with real-time `rx`/`ry`/`gx`/`gy` telemetry and
//! toggles for `glare`, `maxTilt`, `scale`, `radius`, and card surface.

use gpui_kit::*;
use riff_ui::button::Button;
use riff_ui::theme::RiffTheme;
use riff_ui::tilt_card::{TiltCard, TiltCardPin, TiltReadout};

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "preset",
    "width",
    "height",
    "maxTilt",
    "glare",
    "scale",
    "perspective",
    "radius",
    "active",
    "pointer",
];

fn white(alpha: f32) -> Hsla {
    hsla(0., 0., 1., alpha)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CardPreset {
    Membership,
    Showcase,
}

impl CardPreset {
    fn parse(s: &str) -> Result<Self, String> {
        match s {
            "membership" => Ok(Self::Membership),
            "showcase" => Ok(Self::Showcase),
            other => Err(format!("unknown preset {other:?}")),
        }
    }

    fn default_size(self) -> (f32, f32) {
        match self {
            Self::Membership => (320.0, 200.0),
            Self::Showcase => (300.0, 184.0),
        }
    }
}

#[derive(IntoElement)]
struct PresetCard {
    preset: CardPreset,
    width: f32,
    height: f32,
    radius: f32,
}

impl RenderOnce for PresetCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        match self.preset {
            CardPreset::Membership => {
                render_membership(theme, self.width, self.height, self.radius)
            }
            CardPreset::Showcase => render_showcase(theme, self.width, self.height, self.radius),
        }
    }
}

fn contactless_icon() -> AnyElement {
    let color = white(0.55);
    div()
        .flex_none()
        .w(px(18.))
        .h(px(18.))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                    let start = (-38.0_f32).to_radians();
                    let end = 38.0_f32.to_radians();
                    for r in [4.2_f32, 7.6, 11.0] {
                        let mut pb = PathBuilder::stroke(px(1.5));
                        for step in 0..=16 {
                            let angle = start + (end - start) * (step as f32 / 16.0);
                            let pt = point(
                                bounds.origin.x + px(3.5 + r * angle.cos()),
                                bounds.origin.y + px(9.0 + r * angle.sin()),
                            );
                            if step == 0 {
                                pb.move_to(pt);
                            } else {
                                pb.line_to(pt);
                            }
                        }
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, color);
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn render_membership(theme: &RiffTheme, width: f32, height: f32, radius: f32) -> AnyElement {
    let card_bg = linear_gradient(
        135.,
        linear_color_stop(rgb(0x16171d), 0.),
        linear_color_stop(rgb(0x2a2d3a), 1.),
    );
    let chip_bg = linear_gradient(
        135.,
        linear_color_stop(rgb(0xe7c97a), 0.),
        linear_color_stop(rgb(0xb58d3d), 1.),
    );

    div()
        .w(px(width))
        .h(px(height))
        .py(px(20.))
        .px(px(22.))
        .rounded(px(radius))
        .bg(card_bg)
        .border_1()
        .border_color(white(0.12))
        .flex()
        .flex_col()
        .justify_between()
        .font_family(theme.font_family.clone())
        .text_color(white(1.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(20.))
                        .text_color(white(1.0))
                        .child("riff-uiux Pro"),
                )
                .child(contactless_icon()),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(
                    div()
                        .flex_none()
                        .w(px(34.))
                        .h(px(24.))
                        .rounded(px(5.))
                        .bg(chip_bg)
                        .border_1()
                        .border_color(white(0.25)),
                )
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(20.))
                        .text_color(white(0.88))
                        .whitespace_nowrap()
                        .child("•••• •••• •••• 4821"),
                ),
        )
        .child(
            div()
                .flex()
                .items_end()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::NORMAL)
                                .line_height(px(14.))
                                .text_color(white(0.50))
                                .child("Member"),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .line_height(px(18.))
                                .text_color(white(1.0))
                                .child("Alex Morgan"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_end()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::NORMAL)
                                .line_height(px(14.))
                                .text_color(white(0.50))
                                .child("Since"),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .line_height(px(18.))
                                .text_color(white(1.0))
                                .child("10/26"),
                        ),
                ),
        )
        .into_any_element()
}

fn render_showcase(theme: &RiffTheme, width: f32, height: f32, radius: f32) -> AnyElement {
    div()
        .w(px(width))
        .h(px(height))
        .p(px(20.))
        .rounded(px(radius))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border_strong)
        .flex()
        .flex_col()
        .justify_between()
        .font_family(theme.font_family.clone())
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(20.))
                        .text_color(theme.ink)
                        .child("Team Plan"),
                )
                .child(
                    div()
                        .py(px(2.))
                        .px(px(8.))
                        .rounded_full()
                        .bg(theme.info_soft)
                        .text_color(theme.info)
                        .text_size(px(11.))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(16.))
                        .child("Popular"),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .flex()
                        .items_end()
                        .gap(px(4.))
                        .child(
                            div()
                                .text_size(px(24.))
                                .font_weight(FontWeight::MEDIUM)
                                .line_height(px(28.))
                                .text_color(theme.ink)
                                .child("$29"),
                        )
                        .child(
                            div()
                                .pb(px(2.))
                                .text_size(px(13.))
                                .font_weight(FontWeight::NORMAL)
                                .line_height(px(20.))
                                .text_color(theme.muted)
                                .child("/ month"),
                        ),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::NORMAL)
                        .line_height(px(18.))
                        .text_color(theme.muted)
                        .child("Unlimited workspaces and priority sync."),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::NORMAL)
                        .line_height(px(16.))
                        .text_color(theme.muted)
                        .child("10 seats included"),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(16.))
                        .text_color(theme.info)
                        .child("Upgrade →"),
                ),
        )
        .into_any_element()
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let preset = match props.str("preset") {
        Some(s) => CardPreset::parse(s)?,
        None => CardPreset::Membership,
    };
    let (def_w, def_h) = preset.default_size();
    let width = props.f32("width").unwrap_or(def_w);
    let height = props.f32("height").unwrap_or(def_h);
    let max_tilt = props.f32("maxTilt").unwrap_or(10.0);
    let glare = props.bool_or("glare", true);
    let scale = props.f32("scale").unwrap_or(1.02);
    let perspective = props.f32("perspective").unwrap_or(900.0);
    let radius = props.f32("radius").unwrap_or(20.0);

    let pointer = if let Some(ptr) = props.object("pointer") {
        if let Some(unknown) = ptr.keys().find(|k| !matches!(*k, "x" | "y")) {
            return Err(format!("unknown pointer key {unknown:?}"));
        }
        let x = ptr
            .f32("x")
            .ok_or_else(|| "pointer.x must be a number".to_owned())?;
        let y = ptr
            .f32("y")
            .ok_or_else(|| "pointer.y must be a number".to_owned())?;
        Some((x, y))
    } else {
        None
    };

    let active_prop =
        props.bool("active") || matches!(pin.state, Some(PinnedState::Hover | PinnedState::Active));
    let focused_pin = (pin.state == Some(PinnedState::Focus)).then_some(true);

    let mut card = TiltCard::new(SharedString::from(format!("story-tc-{id}")))
        .w(px(width))
        .h(px(height))
        .max_tilt(max_tilt)
        .glare(glare)
        .scale(scale)
        .perspective(perspective)
        .radius(px(radius))
        .child(PresetCard {
            preset,
            width,
            height,
            radius,
        });

    if active_prop || pointer.is_some() || focused_pin.is_some() || pin.freeze.is_some() {
        card = card.pin(TiltCardPin {
            active: active_prop.then_some(true),
            pointer,
            focused: focused_pin,
            freeze: pin.freeze,
        });
    }

    Ok(card.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::new()).into());

const MAX_TILTS: [f32; 3] = [6.0, 10.0, 16.0];
const SCALES: [f32; 3] = [1.0, 1.02, 1.05];
const RADII: [f32; 3] = [12.0, 20.0, 28.0];

struct Demo {
    preset: CardPreset,
    glare: bool,
    max_tilt_idx: usize,
    scale_idx: usize,
    radius_idx: usize,
    readout: TiltReadout,
}

impl Demo {
    fn new() -> Self {
        Self {
            preset: CardPreset::Membership,
            glare: true,
            max_tilt_idx: 1,
            scale_idx: 1,
            radius_idx: 1,
            readout: TiltReadout::resting(),
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let max_tilt = MAX_TILTS[self.max_tilt_idx];
        let scale = SCALES[self.scale_idx];
        let radius = RADII[self.radius_idx];
        let (width, height) = self.preset.default_size();
        let r = self.readout;

        let weak_glare = cx.entity().downgrade();
        let weak_tilt = cx.entity().downgrade();
        let weak_scale = cx.entity().downgrade();
        let weak_radius = cx.entity().downgrade();
        let weak_preset = cx.entity().downgrade();
        let weak_readout = cx.entity().downgrade();

        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(16.))
            .font_family(theme.font_family.clone())
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(
                        Button::new("tc-demo-glare")
                            .secondary()
                            .small()
                            .label(if self.glare {
                                "Glare: On"
                            } else {
                                "Glare: Off"
                            })
                            .on_click(move |_, _, cx| {
                                let _ = weak_glare.update(cx, |this, cx| {
                                    this.glare = !this.glare;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("tc-demo-max-tilt")
                            .secondary()
                            .small()
                            .label(format!("Max tilt: {:.0}°", max_tilt))
                            .on_click(move |_, _, cx| {
                                let _ = weak_tilt.update(cx, |this, cx| {
                                    this.max_tilt_idx = (this.max_tilt_idx + 1) % MAX_TILTS.len();
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("tc-demo-scale")
                            .secondary()
                            .small()
                            .label(format!("Scale: {:.2}×", scale))
                            .on_click(move |_, _, cx| {
                                let _ = weak_scale.update(cx, |this, cx| {
                                    this.scale_idx = (this.scale_idx + 1) % SCALES.len();
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("tc-demo-radius")
                            .secondary()
                            .small()
                            .label(format!("Radius: {:.0}px", radius))
                            .on_click(move |_, _, cx| {
                                let _ = weak_radius.update(cx, |this, cx| {
                                    this.radius_idx = (this.radius_idx + 1) % RADII.len();
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("tc-demo-preset")
                            .secondary()
                            .small()
                            .label(match self.preset {
                                CardPreset::Membership => "Card: Membership",
                                CardPreset::Showcase => "Card: Showcase",
                            })
                            .on_click(move |_, _, cx| {
                                let _ = weak_preset.update(cx, |this, cx| {
                                    this.preset = match this.preset {
                                        CardPreset::Membership => CardPreset::Showcase,
                                        CardPreset::Showcase => CardPreset::Membership,
                                    };
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(
                div().p(px(24.)).child(
                    TiltCard::new("tc-demo-card")
                        .w(px(width))
                        .h(px(height))
                        .max_tilt(max_tilt)
                        .glare(self.glare)
                        .scale(scale)
                        .radius(px(radius))
                        .on_tilt_change(move |next, _, cx| {
                            let _ = weak_readout.update(cx, |this, cx| {
                                this.readout = next;
                                cx.notify();
                            });
                        })
                        .child(PresetCard {
                            preset: self.preset,
                            width,
                            height,
                            radius,
                        }),
                ),
            )
            .child(
                div()
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(theme.radius)
                    .bg(theme.subtle)
                    .font_family(theme.font_mono.clone())
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(theme.muted)
                    .child(format!(
                        "state: {}  ·  rx: {:+.1}°  ·  ry: {:+.1}°  ·  gx: {:.0}%  ·  gy: {:.0}%",
                        if r.active { "active" } else { "rest" },
                        r.rx,
                        r.ry,
                        r.gx,
                        r.gy,
                    )),
            )
    }
}
