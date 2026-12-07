use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, Role, Styled as _, Window, div, px,
};

use super::style::{
    Look, OUTER_W, PlaneHomography, RenderComposerParams, render_composer_image, row_spec,
};
use super::*;
use crate::theme::{RiffTheme, ThemeMode};

#[test]
fn homography_roundtrip_and_mirror_symmetry() {
    for (mirror, flat) in [(false, false), (true, false), (false, true), (true, true)] {
        let hom = PlaneHomography::build(mirror, flat);
        for (u, v) in [
            (0.0_f32, 0.0_f32),
            (160.0, 80.0),
            (-160.0, 80.0),
            (10.0, -100.0),
            (-320.0, 140.0),
        ] {
            let (sx, sy) = hom.project(u, v).expect("projects");
            let (u2, v2) = hom.unproject(sx, sy).expect("unprojects");
            assert!(
                (u - u2).abs() < 1e-3 && (v - v2).abs() < 1e-3,
                "roundtrip mismatch mirror={mirror} flat={flat}: ({u},{v}) -> ({u2},{v2})"
            );
        }
    }

    let normal = PlaneHomography::build(false, false);
    let mirrored = PlaneHomography::build(true, false);
    let (nx, ny) = normal.project(210.0, 95.0).unwrap();
    let (mx, my) = mirrored.project(-210.0, 95.0).unwrap();
    assert!((nx + mx - OUTER_W).abs() < 1e-3);
    assert!((ny - my).abs() < 1e-3);
}

#[test]
fn defaults_row_specs_and_timing_match_spec() {
    let c = InspectComposer::new("defaults");
    assert!(c.mirror, "InspectComposer defaults to mirror = true");
    assert!(!c.flat);
    assert!(c.playing);
    assert_eq!(c.message.as_ref(), DEFAULT_MESSAGE);
    assert_eq!(c.above.as_deref(), Some(DEFAULT_ABOVE));
    assert_eq!(c.mode.as_ref(), DEFAULT_MODE);

    // Clearing `above` with `.above(None)` works cleanly
    let cleared = c.above(None);
    assert!(cleared.above.is_none());

    // Row specs: Footer sits on above card when present, on main card when absent
    assert_eq!(row_spec(InspectComposerRow::Message, true).rw, 292.0);
    assert_eq!(row_spec(InspectComposerRow::Toolbar, true).rw, 300.0);
    let foot_with_above = row_spec(InspectComposerRow::Footer, true);
    assert_eq!(foot_with_above.rw, 308.0);
    assert!(foot_with_above.on_above_card);
    let foot_no_above = row_spec(InspectComposerRow::Footer, false);
    assert_eq!(foot_no_above.rw, 308.0);
    assert!(!foot_no_above.on_above_card);

    for row in InspectComposerRow::ALL {
        assert_eq!(InspectComposerRow::from_id(row.label()), Some(row));
    }
    assert_eq!(InspectComposerRow::from_id("unknown"), None);

    assert_eq!(row_at_elapsed(0, 600, 1600), InspectComposerRow::Message);
    assert_eq!(row_at_elapsed(600, 600, 1600), InspectComposerRow::Message);
    assert_eq!(row_at_elapsed(2200, 600, 1600), InspectComposerRow::Toolbar);
    assert_eq!(row_at_elapsed(3800, 600, 1600), InspectComposerRow::Footer);
    assert_eq!(row_at_elapsed(5400, 600, 1600), InspectComposerRow::Message);
}

#[test]
fn render_composer_image_all_variants_light_and_dark() {
    let light = Look::resolve(&RiffTheme::new(ThemeMode::Light));
    let dark = Look::resolve(&RiffTheme::new(ThemeMode::Dark));

    for look in [&light, &dark] {
        for (mirror, flat, above) in [
            (true, false, Some(DEFAULT_ABOVE)),
            (false, false, Some(DEFAULT_ABOVE)),
            (true, true, Some(DEFAULT_ABOVE)),
            (true, false, None),
        ] {
            for row in InspectComposerRow::ALL {
                let img = render_composer_image(&RenderComposerParams {
                    message: DEFAULT_MESSAGE,
                    above,
                    mode: DEFAULT_MODE,
                    row,
                    mirror,
                    flat,
                    look,
                    sf: 1.0,
                });
                assert!(img.is_some());
            }
        }
    }
}

#[gpui_kit::test]
fn inspect_composer_holds_pins_and_cycles_rows(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);

    struct PinnedHost;
    impl Render for PinnedHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .p(px(16.))
                .child(
                    InspectComposer::new("icp-pinned")
                        .playing(false)
                        .pin(InspectComposerPin {
                            row: Some(InspectComposerRow::Footer),
                            freeze: Some(Duration::ZERO),
                        }),
                )
        }
    }

    let (_, vcx_pin) = cx.add_window_view(|_, _| PinnedHost);
    vcx_pin.refresh().expect("draw pinned");
    assert_eq!(
        vcx_pin.update(|w, _| w.find_all_by_role(Role::Image).len()),
        1
    );
    assert_eq!(LAST_ROW.get(), InspectComposerRow::Footer.index());

    struct LiveHost;
    impl Render for LiveHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().p(px(16.)).child(
                InspectComposer::new("icp-live")
                    .playing(true)
                    .delay(200)
                    .hold(500),
            )
        }
    }

    let (_, vcx_live) = cx.add_window_view(|_, _| LiveHost);
    vcx_live.refresh().expect("draw live");
    assert_eq!(LAST_ROW.get(), 0);

    vcx_live
        .executor()
        .advance_clock(Duration::from_millis(750));
    vcx_live.run_until_parked();
    vcx_live.refresh().expect("toolbar");
    assert_eq!(LAST_ROW.get(), 1);

    vcx_live
        .executor()
        .advance_clock(Duration::from_millis(500));
    vcx_live.run_until_parked();
    vcx_live.refresh().expect("footer");
    assert_eq!(LAST_ROW.get(), 2);

    vcx_live
        .executor()
        .advance_clock(Duration::from_millis(500));
    vcx_live.run_until_parked();
    vcx_live.refresh().expect("wrap message");
    assert_eq!(LAST_ROW.get(), 0);
}
