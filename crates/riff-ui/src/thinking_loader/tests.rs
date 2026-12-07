use std::time::Duration;

use gpui_kit::{Context, IntoElement, ParentElement as _, Render, TestAppContext, Window, div};

use super::{
    ThinkingLoader, ThinkingLoaderPin, ThinkingLoaderSize, ThinkingLoaderVariant, format_took,
    ray_opacity,
};
use crate::init;

#[test]
fn formats_elapsed_duration_like_reference() {
    assert_eq!(format_took(4), "4s");
    assert_eq!(format_took(75), "1m 15s");
    assert_eq!(format_took(7500), "2h 05m");
    assert_eq!(format_took(273_600), "3d 4h");
}

#[test]
fn ray_opacity_cycles_and_respects_reduce_motion() {
    assert!((ray_opacity(0, 0., false) - 1.0).abs() < 1e-4);
    assert!((ray_opacity(0, 400., false) - 0.59).abs() < 1e-3);
    assert!((ray_opacity(3, 100., true) - 0.6).abs() < 1e-4);
}

struct Harness;

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .child(
                ThinkingLoader::new("tl-working")
                    .phase(1)
                    .pin(ThinkingLoaderPin {
                        freeze: Some(Duration::from_millis(400)),
                        ..Default::default()
                    }),
            )
            .child(
                ThinkingLoader::new("tl-done")
                    .size(ThinkingLoaderSize::Sm)
                    .variant(ThinkingLoaderVariant::Plain)
                    .done(true)
                    .done_label("Thought for 6s"),
            )
    }
}

#[gpui_kit::test]
fn renders_working_and_done_states(cx: &mut TestAppContext) {
    cx.update(init);
    let (_, cx) = cx.add_window_view(|_, _| Harness);
    cx.update(|window, cx| window.draw(cx).clear(cx));
}
