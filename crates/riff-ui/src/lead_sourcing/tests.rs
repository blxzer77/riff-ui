use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};

use super::style::{DEFAULT_LABEL, Look, RAST_W, sample_line_color, shine_gradient_bounds};
use super::*;
use crate::theme::{ThemeMode, set_mode};

#[test]
fn shine_sweep_positions_match_smil_spec() {
    let gray = Look::for_mode(false).line_gray;

    // t = 0: x1 = -195, x2 = 195 -> 50% center at x = 0, visible line (25..295) is pure gray
    let (x1_0, x2_0) = shine_gradient_bounds(0.0, false);
    assert!((x1_0 - (-195.0)).abs() < 1e-3);
    assert!((x2_0 - 195.0).abs() < 1e-3);
    let mid_at_0 = sample_line_color(160.0, x1_0, x2_0, gray);
    assert!((mid_at_0[0] - gray[0]).abs() < 1e-4);

    // t = 0.54s (540ms): x1 = -35, x2 = 355 -> 50% center at x = 160 (#C8A8E5)
    let (x1_mid, x2_mid) = shine_gradient_bounds(0.54, false);
    assert!((x1_mid - (-35.0)).abs() < 1e-2);
    assert!((x2_mid - 355.0).abs() < 1e-2);
    let mid_at_540 = sample_line_color(160.0, x1_mid, x2_mid, gray);
    assert!((mid_at_540[0] - 200.0 / 255.0).abs() < 1e-3);
    assert!((mid_at_540[1] - 168.0 / 255.0).abs() < 1e-3);
    assert!((mid_at_540[2] - 229.0 / 255.0).abs() < 1e-3);

    // Reduced motion holds resting pure gray
    assert_eq!(shine_gradient_bounds(0.54, true), (-195.0, 195.0));
}

#[test]
fn rasterized_frames_have_visible_tiles_and_animated_shine() {
    for dark in [false, true] {
        let base = build_base(dark);
        let rest = compose_frame_bgra(&base, 0.0, false);
        let mid = compose_frame_bgra(&base, 0.54, false);

        // Center of left, middle, and right tiles must be opaque
        for (vx, vy) in [(70usize, 120usize), (160, 120), (250, 120)] {
            let idx = ((vy * 2) * RAST_W as usize + (vx * 2)) * 4;
            assert_eq!(rest[idx + 3], 255, "tile at ({vx}, {vy}) dark={dark}");
        }

        // Connecting line at x = 112 (between left and middle tiles) changes at t = 0.40s
        let sweep = compose_frame_bgra(&base, 0.40, false);
        let line_idx = ((120 * 2) * RAST_W as usize + (112 * 2)) * 4;
        assert!(rest[line_idx + 3] > 200);
        assert_ne!(
            &rest[line_idx..line_idx + 3],
            &sweep[line_idx..line_idx + 3],
            "line should shift color during shine sweep (dark={dark})"
        );
        assert_eq!(rest.len(), mid.len());
    }
}

#[gpui_kit::test]
fn renders_with_default_and_custom_aria_label_at_3_by_2_aspect(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    LeadSourcing::new("ls-default")
                        .width(px(360.))
                        .pin(LeadSourcingPin {
                            freeze: Some(Duration::ZERO),
                            ..Default::default()
                        }),
                )
                .child(
                    LeadSourcing::new("ls-custom")
                        .width(px(300.))
                        .label("Lead enrichment flow")
                        .pin(LeadSourcingPin {
                            freeze: Some(Duration::from_millis(540)),
                            ..Default::default()
                        }),
                )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("draw");

    let default_b = vcx.update(|w, _| w.find_by_label(DEFAULT_LABEL).bounds());
    assert!((default_b.size.width.as_f32() - 360.0).abs() < 1.0);
    assert!((default_b.size.height.as_f32() - 240.0).abs() < 1.0);

    let custom_b = vcx.update(|w, _| w.find_by_label("Lead enrichment flow").bounds());
    assert!((custom_b.size.width.as_f32() - 300.0).abs() < 1.0);
    assert!((custom_b.size.height.as_f32() - 200.0).abs() < 1.0);
}

#[gpui_kit::test]
fn renders_cleanly_in_dark_mode(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    cx.update(|cx| set_mode(ThemeMode::Dark, cx));

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(360.))
                .child(
                    LeadSourcing::new("ls-dark")
                        .width(px(360.))
                        .pin(LeadSourcingPin {
                            freeze: Some(Duration::from_millis(540)),
                            ..Default::default()
                        }),
                )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("draw dark");

    let b = vcx.update(|w, _| w.find_by_label(DEFAULT_LABEL).bounds());
    assert!((b.size.width.as_f32() - 360.0).abs() < 1.0);
    assert!((b.size.height.as_f32() - 240.0).abs() < 1.0);
}
