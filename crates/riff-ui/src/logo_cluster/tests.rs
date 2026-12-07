use std::f32::consts::FRAC_PI_2;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, Window, div, px,
};

use super::style::{DEFAULT_LABEL, SLOTS, orbit_angle_rad, orbit_position};
use super::*;
use crate::theme::{ThemeMode, set_mode};

#[test]
fn every_brand_icon_and_center_mark_rasterizes() {
    let center = rasterize_brand_alpha(None, (90, 68));
    let center_ink: usize = center.iter().filter(|&&a| a > 128).count();
    assert!(center_ink > 1000, "center riff mark should fill cleanly");

    for slot in SLOTS {
        let buf = rasterize_brand_alpha(Some(slot.brand), (64, 64));
        let ink: usize = buf.iter().filter(|&&a| a > 128).count();
        assert!(
            ink > 200,
            "{} icon rasterized too few pixels ({ink})",
            slot.name
        );
    }
}

#[test]
fn orbit_positions_rotate_clockwise_and_freeze_at_zero() {
    assert_eq!(orbit_angle_rad(0.0, false, true), 0.0);
    assert_eq!(orbit_angle_rad(12.0, true, false), 0.0);
    assert!((orbit_angle_rad(12.0, false, true) - FRAC_PI_2).abs() < 1e-4);

    // 12 o'clock (0, -100) rotated CW by 90 deg -> 3 o'clock (+100, 0)
    let (rx, ry) = orbit_position(0.0, -100.0, FRAC_PI_2);
    assert!((rx - 100.0).abs() < 1e-3);
    assert!(ry.abs() < 1e-3);
}

#[gpui_kit::test]
fn renders_square_cluster_with_all_seven_bubbles(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(320.))
                .child(
                    LogoCluster::new("lc-test")
                        .width(px(320.))
                        .pin(LogoClusterPin {
                            freeze: Some(Duration::ZERO),
                            ..Default::default()
                        }),
                )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("draw");

    let root_b = vcx.update(|w, _| w.find_by_label(DEFAULT_LABEL).bounds());
    assert!((root_b.size.width.as_f32() - 320.0).abs() < 1.0);
    assert!((root_b.size.height.as_f32() - 320.0).abs() < 1.0);

    for slot in SLOTS {
        let b = vcx.update(|w, _| w.find_by_label(slot.name).bounds());
        assert!(
            (b.size.width.as_f32() - slot.diameter).abs() < 1.0,
            "{} expected diameter {}, got {}",
            slot.name,
            slot.diameter,
            b.size.width.as_f32()
        );
    }
}

#[gpui_kit::test]
fn hovering_bubble_scales_diameter_by_1_12(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    cx.update(|cx| set_mode(ThemeMode::Dark, cx));

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(320.))
                .child(
                    LogoCluster::new("lc-hover")
                        .width(px(320.))
                        .pin(LogoClusterPin {
                            freeze: Some(Duration::ZERO),
                            ..Default::default()
                        }),
                )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("draw");

    let stripe_before = vcx.update(|w, _| w.find_by_label("Stripe").bounds());
    assert!((stripe_before.size.width.as_f32() - 72.0).abs() < 1.0);

    vcx.simulate_mouse_move(stripe_before.center(), None, Modifiers::default());
    vcx.refresh().expect("hover");

    let stripe_after = vcx.update(|w, _| w.find_by_label("Stripe").bounds());
    assert!(
        (stripe_after.size.width.as_f32() - 72.0 * 1.12).abs() < 1.0,
        "hovered Stripe diameter expected ~80.64, got {}",
        stripe_after.size.width.as_f32()
    );
}
