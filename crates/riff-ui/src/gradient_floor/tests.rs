use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, Role,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, div, px,
};

use super::style::{
    FloorRenderSpec, default_colors, morph_angle, rasterize_floor_bgra, sample_drift,
};
use super::*;
use crate::paint::hex;

#[test]
fn floor_rasterizer_blends_crest_light_dark_and_motion() {
    let spec_light = FloorRenderSpec {
        w_css: 480.0,
        h_css: 240.0,
        dark: false,
        colors: default_colors(),
        morph_rad: 0.0,
        drift_ms: 0.0,
    };
    let (rw, rh, light_buf) = rasterize_floor_bgra(&spec_light);
    assert!(rw >= 120 && rh >= 40);
    assert_eq!(light_buf.len(), (rw * rh * 4) as usize);

    // Top-center pixel stays close to light #fafafa background
    let top_idx = ((rw / 2) * 4) as usize;
    assert!(light_buf[top_idx] >= 245 && light_buf[top_idx + 2] >= 245);
    assert_eq!(light_buf[top_idx + 3], 255);

    // Bottom-center pixel receives warm/blue crest glow + plus-lighter white bloom
    let bot_idx = (((rh - 2) * rw + rw / 2) * 4) as usize;
    assert_ne!(
        &light_buf[top_idx..top_idx + 3],
        &light_buf[bot_idx..bot_idx + 3]
    );

    // Dark mode background differs cleanly from light mode
    let (_, _, dark_buf) = rasterize_floor_bgra(&FloorRenderSpec {
        dark: true,
        ..spec_light
    });
    assert!(dark_buf[top_idx] <= 24 && dark_buf[top_idx + 2] <= 24);
    assert_ne!(
        &dark_buf[top_idx..top_idx + 3],
        &dark_buf[bot_idx..bot_idx + 3]
    );

    // Custom colors change the glow region
    let (_, _, ocean_buf) = rasterize_floor_bgra(&FloorRenderSpec {
        w_css: 480.0,
        h_css: 240.0,
        dark: false,
        colors: [hex(0x22D3EE), hex(0x3B82F6), hex(0x6366F1)],
        morph_rad: 0.0,
        drift_ms: 0.0,
    });
    let mid_bot_idx = (((rh * 3 / 4) * rw + rw / 2) * 4) as usize;
    assert_ne!(
        &light_buf[mid_bot_idx..mid_bot_idx + 3],
        &ocean_buf[mid_bot_idx..mid_bot_idx + 3]
    );

    // Drift 33% keyframe hits exact upstream offsets
    let u = 1.0;
    let (tx, ty, sx, sy) = sample_drift(2500.0 * 0.33, u, false);
    assert!((tx - (-120.0)).abs() < 1e-2);
    assert!((ty - (-20.0)).abs() < 1e-2);
    assert!((sx - 1.05).abs() < 1e-3);
    assert!((sy - 1.08).abs() < 1e-3);

    // speed=0 keeps morph angle at 0; positive speed advances angle
    assert_eq!(morph_angle(750.0, 0.0), 0.0);
    assert!(morph_angle(750.0, 3.0) > 1.5);
}

#[gpui_kit::test]
fn gradient_floor_renders_foreground_children_above_canvas(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            GradientFloor::new("gf-test")
                .width(px(480.))
                .height(px(240.))
                .speed(0.0)
                .freeze(Duration::ZERO)
                .child(
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .id("gf-cta")
                                .role(Role::Button)
                                .aria_label("Floor CTA")
                                .test_support()
                                .px(px(12.))
                                .py(px(6.))
                                .child("Get started"),
                        ),
                )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("draw");

    let cta_bounds = vcx.update(|w, _| w.find_by_label("Floor CTA").bounds());
    assert!(cta_bounds.size.width > px(20.));
    assert!(cta_bounds.size.height > px(10.));
}
