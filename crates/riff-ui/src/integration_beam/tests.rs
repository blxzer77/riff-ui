use std::collections::BTreeSet;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Role, Styled as _, TestAppContext,
    Window, div, point, px,
};

use super::style::{beam_logo_image, product_mark_image};
use super::*;

#[test]
fn cubic_bezier_curves_match_wide_and_stacked_specs() {
    // Wide side-by-side S-curve: control points share horizontal midpoint mx
    let wide = beam_curve((30.0, 36.0), (300.0, 122.0), false);
    assert_eq!(wide.p0, (30.0, 36.0));
    assert_eq!(wide.c1, (165.0, 36.0));
    assert_eq!(wide.c2, (165.0, 122.0));
    assert_eq!(wide.p3, (300.0, 122.0));

    let wide_pts = sample_cubic(wide, 40);
    let mid_wide = wide_pts[20];
    assert!((mid_wide.0 - 165.0).abs() < 1e-3);
    assert!((mid_wide.1 - 79.0).abs() < 1e-3);

    // Stacked vertical S-curve: control points share vertical midpoint my
    let stacked = beam_curve((109.6, 28.0), (180.0, 172.0), true);
    assert_eq!(stacked.p0, (109.6, 28.0));
    assert_eq!(stacked.c1, (109.6, 100.0));
    assert_eq!(stacked.c2, (180.0, 100.0));
    assert_eq!(stacked.p3, (180.0, 172.0));

    let stacked_pts = sample_cubic(stacked, 40);
    let mid_stacked = stacked_pts[20];
    assert!((mid_stacked.0 - 144.8).abs() < 1e-3);
    assert!((mid_stacked.1 - 100.0).abs() < 1e-3);

    // Easing boundary and midpoint checks
    assert!(ease_in_out(0.0).abs() < 1e-6);
    assert!((ease_in_out(0.5) - 0.5).abs() < 1e-6);
    assert!((ease_in_out(1.0) - 1.0).abs() < 1e-6);
}

#[test]
fn layout_switches_between_wide_and_stacked_at_460px() {
    let wide = compute_layout(600.0, 3, 3);
    assert!(!wide.stacked);
    assert_eq!(wide.hub_size, 80.0);
    assert!((wide.hub_cx - 300.0).abs() < 1e-3);
    assert!((wide.height - 244.0).abs() < 1e-3);
    assert_eq!(wide.tiles.len(), 6);
    assert_eq!(wide.tiles[0].size, 60.0);
    assert!((wide.tiles[0].cx - 30.0).abs() < 1e-3);
    assert!((wide.tiles[3].cx - 570.0).abs() < 1e-3);

    let stacked = compute_layout(360.0, 3, 3);
    assert!(stacked.stacked);
    assert_eq!(stacked.hub_size, 76.0);
    assert!((stacked.hub_cx - 180.0).abs() < 1e-3);
    assert_eq!(stacked.tiles[0].size, 56.0);
    // 56 + 78 + 76 + 78 + 56 + 4 = 348
    assert!((stacked.height - 348.0).abs() < 1e-3);

    // Very narrow width with 5 tools shrinks tiles proportionally between 36 and 56
    let tight = compute_layout(240.0, 5, 2);
    assert!(tight.stacked);
    assert!(tight.tiles[0].size >= 36.0 && tight.tiles[0].size < 56.0);
}

#[test]
fn status_text_empty_fallback_and_pulse_schedule_match_spec() {
    assert_eq!(status_label(6, false), "6 connected");
    assert_eq!(status_label(5, false), "5 connected");
    assert_eq!(status_label(3, true), "Syncing…");
    assert_eq!(status_label(0, false), "All paused");
    assert_eq!(status_label(0, true), "All paused");

    // Empty both sides falls back to the 3x3 defaults
    let (l, r) = resolve_tools(Some(vec![]), Some(vec![]));
    assert_eq!(l.len(), 3);
    assert_eq!(r.len(), 3);
    assert_eq!(
        default_aria_label("Acme", &l, &r),
        "Acme connected to Slack, Notion, Gmail, HubSpot, Linear, Google Drive"
    );

    // Non-empty one side is preserved
    let (l_only, r_empty) = resolve_tools(
        Some(vec![BeamTool::new("Stripe", BeamLogo::Stripe)]),
        Some(vec![]),
    );
    assert_eq!(l_only.len(), 1);
    assert!(r_empty.is_empty());

    // Initial resting window (< 400ms) has no pulses; active window emits pulses
    let none_paused = BTreeSet::new();
    let (p0, sync0) = active_pulses(0.0, 3, 3, &none_paused);
    assert!(p0.is_empty() && !sync0);
    let (p_mid, sync_mid) = active_pulses(900.0, 3, 3, &none_paused);
    assert!(!p_mid.is_empty() && sync_mid);

    let all_paused: BTreeSet<usize> = (0..6).collect();
    let (p_off, sync_off) = active_pulses(900.0, 3, 3, &all_paused);
    assert!(p_off.is_empty() && !sync_off);
}

#[test]
fn all_builtin_logos_and_product_mark_rasterize() {
    assert_eq!(product_mark_image().frame_count(), 1);
    for logo in [
        BeamLogo::Slack,
        BeamLogo::Notion,
        BeamLogo::Gmail,
        BeamLogo::HubSpot,
        BeamLogo::Linear,
        BeamLogo::GoogleDrive,
        BeamLogo::Stripe,
        BeamLogo::GitHub,
        BeamLogo::Figma,
        BeamLogo::Vercel,
        BeamLogo::ProductMark,
    ] {
        for dark in [false, true] {
            for gray in [false, true] {
                let im = beam_logo_image(&logo, dark, gray).expect("logo image");
                assert_eq!(im.frame_count(), 1);
            }
        }
    }
}

#[gpui_kit::test]
fn clicking_toggles_pause_status_and_hover_highlights_beam_and_tooltip(cx: &mut TestAppContext) {
    cx.update(crate::init);

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .p(px(24.))
                .child(
                    IntegrationBeam::new("ibm-test")
                        .width(px(600.))
                        .pin(IntegrationBeamPin {
                            freeze: Some(Duration::ZERO),
                            ..Default::default()
                        }),
                )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("initial draw");

    let status_text = |vcx: &mut gpui_kit::VisualTestContext| -> String {
        vcx.update(|w, _| {
            w.find_all_by_role(Role::Status)
                .into_iter()
                .find_map(|el| el.label().map(str::to_owned))
                .expect("status chip")
        })
    };

    let tooltip_text = |vcx: &mut gpui_kit::VisualTestContext| -> Option<String> {
        vcx.update(|w, _| {
            w.find_all_by_role(Role::Tooltip)
                .into_iter()
                .find_map(|el| el.label().map(str::to_owned))
        })
    };

    // Root label & initial 6 connected state
    let _root = vcx.update(|w, _| {
        w.find_by_label("Acme connected to Slack, Notion, Gmail, HubSpot, Linear, Google Drive")
            .bounds()
    });
    assert_eq!(status_text(vcx), "6 connected");
    assert_eq!(tooltip_text(vcx), None);
    assert_eq!(LAST_HIGHLIGHTED_BEAM.get(), None);

    // Record all 6 tool tile centers up-front
    let names = [
        "Slack",
        "Notion",
        "Gmail",
        "HubSpot",
        "Linear",
        "Google Drive",
    ];
    let centers: Vec<_> = names
        .iter()
        .map(|&name| vcx.update(|w, _| w.find_by_label(name).bounds().center()))
        .collect();

    // 1. Clicking Slack pauses it -> "5 connected"
    vcx.simulate_click(centers[0], Modifiers::none());
    vcx.refresh().expect("after pausing Slack");
    assert_eq!(status_text(vcx), "5 connected");

    // 2. Clicking Slack again reconnects it -> "6 connected"
    vcx.simulate_click(centers[0], Modifiers::none());
    vcx.refresh().expect("after reconnecting Slack");
    assert_eq!(status_text(vcx), "6 connected");

    // 3. Pausing all 6 tools shows "All paused"
    for &center in &centers {
        vcx.simulate_click(center, Modifiers::none());
        vcx.refresh().expect("after pausing tool");
    }
    assert_eq!(status_text(vcx), "All paused");

    // 4. Hovering paused Linear highlights beam #4 and shows "Linear · Paused" tooltip
    vcx.simulate_mouse_move(centers[4], None, Modifiers::none());
    vcx.refresh().expect("after hovering Linear");
    assert_eq!(LAST_HIGHLIGHTED_BEAM.get(), Some(4));
    assert_eq!(tooltip_text(vcx).as_deref(), Some("Linear · Paused"));

    // 5. Clicking hovered Linear reconnects it -> "1 connected" and tooltip "Linear"
    vcx.simulate_click(centers[4], Modifiers::none());
    vcx.refresh().expect("after reconnecting Linear");
    assert_eq!(status_text(vcx), "1 connected");
    assert_eq!(tooltip_text(vcx).as_deref(), Some("Linear"));

    // 6. Moving pointer outside clears highlight and hides tooltip
    vcx.simulate_mouse_move(point(px(2.), px(2.)), None, Modifiers::none());
    vcx.refresh().expect("after leaving hover");
    assert_eq!(LAST_HIGHLIGHTED_BEAM.get(), None);
    assert_eq!(tooltip_text(vcx), None);
}
