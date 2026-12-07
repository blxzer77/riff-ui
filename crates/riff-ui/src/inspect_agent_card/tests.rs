use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, Role, Styled as _, Window, div, px,
};

use super::style::{Look, OUTER_W, PlaneHomography, RenderInspectParams, render_inspect_image};
use super::*;
use crate::theme::{RiffTheme, ThemeMode};

#[test]
fn perspective_homography_roundtrip_normal_mirror_and_flat() {
    for (mirror, flat) in [(false, false), (true, false), (false, true), (true, true)] {
        let hom = PlaneHomography::build(mirror, flat);
        for (u, v) in [
            (0.0_f32, 0.0_f32),
            (160.0, 80.0),
            (-160.0, 80.0),
            (0.0, -110.0),
            (240.0, 150.0),
            (-240.0, -90.0),
        ] {
            let (sx, sy) = hom.project(u, v).expect("projects");
            let (u2, v2) = hom.unproject(sx, sy).expect("unprojects");
            assert!(
                (u - u2).abs() < 1e-3 && (v - v2).abs() < 1e-3,
                "roundtrip mismatch mirror={mirror} flat={flat}: ({u},{v}) -> ({u2},{v2})"
            );
        }
    }

    // Mirror is exact horizontal reflection around OUTER_W / 2
    let normal = PlaneHomography::build(false, false);
    let mirrored = PlaneHomography::build(true, false);
    let (nx, ny) = normal.project(200.0, 90.0).unwrap();
    let (mx, my) = mirrored.project(-200.0, 90.0).unwrap();
    assert!((nx + mx - OUTER_W).abs() < 1e-3);
    assert!((ny - my).abs() < 1e-3);
}

#[test]
fn row_cycle_timing_and_brand_ids() {
    for brand in InspectBrand::ALL {
        assert_eq!(InspectBrand::from_id(brand.id()), Some(brand));
    }
    assert_eq!(InspectBrand::from_id("unknown"), None);
    assert_eq!(
        InspectAgentStatus::from_id("running"),
        Some(InspectAgentStatus::Running)
    );
    assert_eq!(
        InspectAgentStatus::from_id("done"),
        Some(InspectAgentStatus::Done)
    );

    assert_eq!(row_at_elapsed(0, 600, 1600), InspectRow::Header);
    assert_eq!(row_at_elapsed(599, 600, 1600), InspectRow::Header);
    assert_eq!(row_at_elapsed(600, 600, 1600), InspectRow::Header);
    assert_eq!(row_at_elapsed(2200, 600, 1600), InspectRow::Task);
    assert_eq!(row_at_elapsed(3800, 600, 1600), InspectRow::Meta);
    assert_eq!(row_at_elapsed(5400, 600, 1600), InspectRow::Header);
}

#[test]
fn render_card_image_all_variants_light_and_dark() {
    let agent = default_agent();
    let above = default_above();
    let light = Look::resolve(&RiffTheme::new(ThemeMode::Light));
    let dark = Look::resolve(&RiffTheme::new(ThemeMode::Dark));

    for look in [&light, &dark] {
        for (mirror, flat, with_above) in [
            (false, false, true),
            (true, false, true),
            (false, true, true),
            (false, false, false),
        ] {
            for row in InspectRow::ALL {
                let img = render_inspect_image(&RenderInspectParams {
                    agent: &agent,
                    above: with_above.then_some(&above),
                    row,
                    spin_deg: 0.0,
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
fn inspect_agent_card_holds_when_paused_and_cycles_when_playing(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);

    struct StaticHost;
    impl Render for StaticHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .p(px(16.))
                .child(InspectAgentCard::new("iac-paused").playing(false).pin(
                    InspectAgentCardPin {
                        freeze: Some(Duration::ZERO),
                        row_index: None,
                    },
                ))
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| StaticHost);
    vcx.refresh().expect("draw paused");
    assert_eq!(vcx.update(|w, _| w.find_all_by_role(Role::Image).len()), 1);
    assert_eq!(LAST_ROW.get(), InspectRow::Header.index());

    // Live playing host cycles 0 -> 1 -> 2 -> 0 after delay + hold intervals
    struct LiveHost;
    impl Render for LiveHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().p(px(16.)).child(
                InspectAgentCard::new("iac-live")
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
    vcx_live.refresh().expect("row 1");
    assert_eq!(LAST_ROW.get(), 1);

    vcx_live
        .executor()
        .advance_clock(Duration::from_millis(500));
    vcx_live.run_until_parked();
    vcx_live.refresh().expect("row 2");
    assert_eq!(LAST_ROW.get(), 2);

    vcx_live
        .executor()
        .advance_clock(Duration::from_millis(500));
    vcx_live.run_until_parked();
    vcx_live.refresh().expect("wrap 0");
    assert_eq!(LAST_ROW.get(), 0);
}
