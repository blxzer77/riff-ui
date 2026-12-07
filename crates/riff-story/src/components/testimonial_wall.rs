//! Testimonial Wall: story cells + interactive demo.

use std::time::Duration;

use gpui_kit::*;
use riff_ui::testimonial_wall::{Testimonial, TestimonialWall, TestimonialWallPin};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["variant"];

fn sample_items() -> Vec<Testimonial> {
    vec![
        Testimonial::new(
            "We cut onboarding time in half once every team shared the same live workspace instead of juggling docs.",
            "Mara Lindqvist",
        )
        .role("VP Engineering")
        .company("Northwind")
        .rating(5)
        .verified(true),
        Testimonial::new(
            "The typography and spacing held up across every breakpoint without a single CSS override on our side.",
            "Jonas Weber",
        )
        .role("Design Lead")
        .company("Lumen Labs")
        .rating(5)
        .verified(true),
        Testimonial::new(
            "Our finance reviews now take ten minutes instead of an hour. Everyone sees the exact same numbers.",
            "Lena Hart",
        )
        .role("Head of Finance")
        .company("Halcyon")
        .rating(5),
        Testimonial::new(
            "Keyboard navigation works out of the box everywhere — our power users noticed on day one.",
            "Theo Brandt",
        )
        .role("Staff Engineer")
        .company("Kestrel")
        .rating(4)
        .verified(true),
        Testimonial::new(
            "Switched our billing workflows over in one afternoon. Clean defaults, zero bloat.",
            "Sofia Marin",
        )
        .role("Product Manager")
        .company("Solstice")
        .rating(5),
        Testimonial::new(
            "Dark mode actually looks intentional rather than an inverted afterthought.",
            "Devon Park",
        )
        .role("Founder")
        .company("Cinder")
        .rating(5)
        .verified(true),
    ]
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    let tw_pin = TestimonialWallPin {
        freeze: Some(pin.freeze.unwrap_or(Duration::ZERO)),
        ..Default::default()
    };
    match props.str("variant").unwrap_or("three-col") {
        "two-col" => Ok(div()
            .w(px(680.))
            .child(
                TestimonialWall::new(cid, sample_items())
                    .columns(2)
                    .speed(0.0)
                    .height(px(380.))
                    .pin(tw_pin),
            )
            .into_any_element()),
        "three-col" => Ok(div()
            .w(px(920.))
            .child(
                TestimonialWall::new(cid, sample_items())
                    .columns(3)
                    .speed(0.0)
                    .height(px(420.))
                    .pin(tw_pin),
            )
            .into_any_element()),
        other => Err(format!("unknown variant {other:?}")),
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(920.)).child(
            TestimonialWall::new("tw-demo", sample_items())
                .columns(3)
                .speed(24.0)
                .height(px(540.)),
        )
    }
}
