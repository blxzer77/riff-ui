//! Logo Marquee: story cells + interactive demo.

use std::time::Duration;

use gpui_kit::*;
use riff_ui::logo_marquee::{LogoMarquee, LogoMarqueePin, MarqueeLabels, MarqueeLogo};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["variant"];

fn draw_triangle(size: Pixels, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(size)
        .h(size)
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (y / 24.0),
                        )
                    };
                    let mut pb = PathBuilder::fill();
                    pb.move_to(pt(12.0, 3.0));
                    pb.line_to(pt(22.0, 20.0));
                    pb.line_to(pt(2.0, 20.0));
                    pb.close();
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn draw_circle_mark(size: Pixels, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(size)
        .h(size)
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (y / 24.0),
                        )
                    };
                    let mut pb = PathBuilder::fill();
                    for i in 0..=24 {
                        let a = (i as f32 / 24.0) * std::f32::consts::TAU;
                        let p = pt(12.0 + a.cos() * 9.5, 12.0 + a.sin() * 9.5);
                        if i == 0 {
                            pb.move_to(p);
                        } else {
                            pb.line_to(p);
                        }
                    }
                    pb.close();
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn draw_bars(size: Pixels, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(size)
        .h(size)
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let s = b.size.width / 24.0;
                    for (y, w) in [(4.0f32, 18.0f32), (10.0, 14.0), (16.0, 10.0)] {
                        window.paint_quad(
                            fill(
                                Bounds::new(
                                    point(b.origin.x + s * 3.0, b.origin.y + s * y),
                                    gpui_kit::size(s * w, s * 4.5),
                                ),
                                color,
                            )
                            .corner_radii(s * 2.0),
                        );
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn draw_figma(size: Pixels, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(size)
        .h(size)
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (y / 24.0),
                        )
                    };
                    for (cx, cy) in [
                        (9.0f32, 6.5f32),
                        (15.0, 6.5),
                        (9.0, 12.0),
                        (15.0, 12.0),
                        (9.0, 17.5),
                    ] {
                        let mut pb = PathBuilder::fill();
                        for i in 0..=16 {
                            let a = (i as f32 / 16.0) * std::f32::consts::TAU;
                            let p = pt(cx + a.cos() * 3.2, cy + a.sin() * 3.2);
                            if i == 0 {
                                pb.move_to(p);
                            } else {
                                pb.line_to(p);
                            }
                        }
                        pb.close();
                        if let Ok(p) = pb.build() {
                            window.paint_path(p, color);
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn draw_square(size: Pixels, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(size)
        .h(size)
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let s = b.size.width / 24.0;
                    window.paint_quad(
                        fill(
                            Bounds::new(
                                point(b.origin.x + s * 3.0, b.origin.y + s * 3.0),
                                gpui_kit::size(s * 18.0, s * 18.0),
                            ),
                            color,
                        )
                        .corner_radii(s * 4.0),
                    );
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn draw_diamond(size: Pixels, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(size)
        .h(size)
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (y / 24.0),
                        )
                    };
                    let mut pb = PathBuilder::fill();
                    pb.move_to(pt(12.0, 2.0));
                    pb.line_to(pt(22.0, 12.0));
                    pb.line_to(pt(12.0, 22.0));
                    pb.line_to(pt(2.0, 12.0));
                    pb.close();
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn sample_logos() -> Vec<MarqueeLogo> {
    vec![
        MarqueeLogo::new("Vercel").mark(draw_triangle).scale(0.86),
        MarqueeLogo::new("Linear")
            .mark(draw_circle_mark)
            .color(rgb(0x5e6ad2).into()),
        MarqueeLogo::new("Stripe")
            .mark(draw_bars)
            .color(rgb(0x635bff).into()),
        MarqueeLogo::new("Figma")
            .mark(draw_figma)
            .color(rgb(0xf24e1e).into()),
        MarqueeLogo::new("Notion").mark(draw_square).scale(0.92),
        MarqueeLogo::new("Raycast")
            .mark(draw_diamond)
            .color(rgb(0xff6363).into()),
    ]
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    let lm_pin = LogoMarqueePin {
        freeze: Some(pin.freeze.unwrap_or(Duration::ZERO)),
        ..Default::default()
    };
    match props.str("variant").unwrap_or("beside-gray") {
        "two-rows-color" => Ok(div()
            .w(px(780.))
            .child(
                LogoMarquee::new(cid, sample_logos())
                    .rows(2)
                    .speed(0.0)
                    .labels(MarqueeLabels::Below)
                    .grayscale(false)
                    .pin(lm_pin),
            )
            .into_any_element()),
        "marks-only" => Ok(div()
            .w(px(780.))
            .child(
                LogoMarquee::new(cid, sample_logos())
                    .rows(1)
                    .speed(0.0)
                    .labels(MarqueeLabels::None)
                    .grayscale(true)
                    .pin(lm_pin),
            )
            .into_any_element()),
        "beside-gray" => Ok(div()
            .w(px(780.))
            .child(
                LogoMarquee::new(cid, sample_logos())
                    .rows(1)
                    .speed(0.0)
                    .labels(MarqueeLabels::Beside)
                    .grayscale(true)
                    .pin(lm_pin),
            )
            .into_any_element()),
        other => Err(format!("unknown variant {other:?}")),
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(860.))
            .flex()
            .flex_col()
            .gap(px(28.))
            .child(
                LogoMarquee::new("lm-demo-1", sample_logos())
                    .rows(1)
                    .speed(38.0)
                    .labels(MarqueeLabels::Beside),
            )
            .child(
                LogoMarquee::new("lm-demo-2", sample_logos())
                    .rows(2)
                    .speed(32.0)
                    .labels(MarqueeLabels::Below)
                    .grayscale(false),
            )
    }
}
