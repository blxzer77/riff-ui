use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};

use super::style::{
    BRANCH_CENTER, BRANCH_END_FRAC, BRANCH_LEFT, BRANCH_RIGHT, DEFAULT_LABEL, LEFT_TILE, MID_TILE,
    RAST_W, WRAP_END_FRAC, WRAP_START_FRAC, pulse_center_u,
};
use super::*;
use crate::theme::{ThemeMode, set_mode};

#[test]
fn branch_and_perimeter_arc_lengths_are_accurate() {
    let center_len = exact_path_arc_length(BRANCH_CENTER);
    assert!((center_len - 68.0).abs() < 1e-2);

    let left_len = exact_path_arc_length(BRANCH_LEFT);
    let right_len = exact_path_arc_length(BRANCH_RIGHT);
    assert!((left_len - right_len).abs() < 1e-2);
    assert!(left_len > 120.0 && left_len < 145.0);

    let (mid_l, mid_r) = half_perimeter_svgs(MID_TILE);
    let mid_len_l = exact_path_arc_length(&mid_l);
    let mid_len_r = exact_path_arc_length(&mid_r);
    // 18 + 36 + 18 straight + pi*14 arcs = 72 + 43.982 = 115.982
    assert!((mid_len_l - 115.98).abs() < 0.2);
    assert!((mid_len_l - mid_len_r).abs() < 1e-2);

    let (side_l, _) = half_perimeter_svgs(LEFT_TILE);
    // 16 + 32 + 16 straight + pi*12 arcs = 64 + 37.699 = 101.699
    assert!((exact_path_arc_length(&side_l) - 101.70).abs() < 0.2);
}

#[test]
fn pulse_stagger_and_wrap_timing_match_spec() {
    // At t = 0: only branch 0 has started (at entry -18); branches 1 and 2 are delayed
    assert_eq!(pulse_center_u(0.0, 0, 0.0, BRANCH_END_FRAC), Some(-18.0));
    assert_eq!(pulse_center_u(0.0, 1, 0.0, BRANCH_END_FRAC), None);
    assert_eq!(pulse_center_u(0.0, 2, 0.0, BRANCH_END_FRAC), None);

    // At t = 1.5s: branch 0 wraps middle tile, branch 1 is mid-flow, branch 2 entered
    assert!(pulse_center_u(1.5, 0, WRAP_START_FRAC, WRAP_END_FRAC).is_some());
    let b1 = pulse_center_u(1.5, 1, 0.0, BRANCH_END_FRAC).expect("branch 1 flowing");
    assert!(b1 > 20.0 && b1 < 90.0);
    assert!(pulse_center_u(1.5, 2, 0.0, BRANCH_END_FRAC).is_some());
}

#[test]
fn rasterized_frames_render_tiles_and_pulses() {
    for dark in [false, true] {
        let base = build_base(dark);
        let rest = compose_frame_bgra(&base, 0.0, false);
        let mid = compose_frame_bgra(&base, 0.9, false);

        // Centers of Gmail, Slack, and Notion tiles are opaque
        for (vx, vy) in [(72usize, 158usize), (160, 152), (248, 158)] {
            let idx = ((vy * 2) * RAST_W as usize + (vx * 2)) * 4;
            assert_eq!(rest[idx + 3], 255, "tile at ({vx}, {vy}) dark={dark}");
        }

        // Center branch midpoint (160, 86) lights up with pastel pulse at t = 0.9s
        let br_idx = ((86 * 2) * RAST_W as usize + (160 * 2)) * 4;
        assert_ne!(
            &rest[br_idx..br_idx + 4],
            &mid[br_idx..br_idx + 4],
            "center branch should light up at 900ms (dark={dark})"
        );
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
                .child(OutreachBranches::new("ob-default").width(px(360.)).pin(
                    OutreachBranchesPin {
                        freeze: Some(Duration::ZERO),
                        ..Default::default()
                    },
                ))
                .child(
                    OutreachBranches::new("ob-custom")
                        .width(px(300.))
                        .label("Multi-channel outreach")
                        .pin(OutreachBranchesPin {
                            freeze: Some(Duration::from_millis(1500)),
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

    let custom_b = vcx.update(|w, _| w.find_by_label("Multi-channel outreach").bounds());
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
                    OutreachBranches::new("ob-dark")
                        .width(px(360.))
                        .pin(OutreachBranchesPin {
                            freeze: Some(Duration::from_millis(1500)),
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
