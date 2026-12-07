use std::f32::consts::FRAC_PI_2;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
};

use super::style::{
    CENTER_X, CENTER_Y, OUTER_RING_R, comet_angles, node_position, sample_comet_gradient,
};
use super::{DEFAULT_LABEL, EnrichmentOrbit, EnrichmentOrbitPin};

#[test]
fn orbiting_nodes_sit_on_outer_ring_with_120_deg_stagger() {
    let p0 = node_position(0, 0.0);
    assert!((p0.0 - CENTER_X).abs() < 1e-3);
    assert!((p0.1 - (CENTER_Y - OUTER_RING_R)).abs() < 1e-3);

    for idx in 0..3 {
        let (x, y) = node_position(idx, 3.5);
        let r = (x - CENTER_X).hypot(y - CENTER_Y);
        assert!((r - OUTER_RING_R).abs() < 1e-3, "node {idx} radius={r}");
    }

    // Node 1 & 2 are ~120 deg apart at t=0
    let p1 = node_position(1, 0.0);
    let p2 = node_position(2, 0.0);
    assert!(p1.0 > CENTER_X && p1.1 > CENTER_Y);
    assert!(p2.0 < CENTER_X && p2.1 > CENTER_Y);
}

#[test]
fn comets_counter_rotate_and_fade_at_endpoints() {
    let (outer, inner) = comet_angles(1.75);
    assert!((outer - FRAC_PI_2).abs() < 1e-3);
    assert!((inner + FRAC_PI_2).abs() < 1e-3);

    assert_eq!(sample_comet_gradient(0.0)[3], 0.0);
    assert!((sample_comet_gradient(0.5)[3] - 0.9).abs() < 1e-4);
    assert_eq!(sample_comet_gradient(1.0)[3], 0.0);
}

#[gpui_kit::test]
fn renders_frozen_orbit_with_3_to_2_aspect_and_label(cx: &mut TestAppContext) {
    cx.update(crate::init);

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(360.))
                .child(EnrichmentOrbit::new("eo-test").pin(EnrichmentOrbitPin {
                    freeze: Some(Duration::ZERO),
                }))
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("draw");
    let bounds = vcx.update(|w, _| w.find_by_label(DEFAULT_LABEL).bounds());
    assert!(bounds.size.width > px(300.));
    assert!((bounds.size.height.as_f32() - 240.0).abs() < 2.0);
}
