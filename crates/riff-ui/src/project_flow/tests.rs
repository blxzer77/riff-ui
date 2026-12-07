use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, Role, Styled as _, TestAppContext, Window,
    div, px,
};

use super::style::{
    build_dot_matrix_bgra, build_edge_fade_bgra, path_client_to_task, path_drag_guide,
    path_pm_to_ux, path_task_to_notes, path_task_to_pm, path_task_to_subtasks, polyline_length,
    sample_timeline, slice_polyline,
};
use super::{ARTBOARD_H, ARTBOARD_W, DEFAULT_LABEL, ProjectFlow, ProjectFlowPin, ProjectFlowTheme};
use crate::paint::hex;

#[test]
fn timeline_phases_match_upstream_schedule() {
    // t = 0: initial frame, only client starting, everything else hidden
    let s0 = sample_timeline(0.0);
    assert_eq!(s0.client_alpha, 0.0);
    assert_eq!(s0.task_alpha, 0.0);
    assert_eq!(s0.conn_client_task, 0.0);
    assert_eq!(s0.addon_alpha, 0.0);
    assert_eq!(s0.hand_alpha, 0.0);

    // t = 0.75: client settled, Client -> Task drawing
    let s075 = sample_timeline(0.75);
    assert!((s075.client_alpha - 1.0).abs() < 1e-5);
    assert!(s075.conn_client_task > 0.1 && s075.conn_client_task < 1.0);
    assert_eq!(s075.task_alpha, 0.0);

    // t = 4.0: mid-drag shows tilted subtask stack, dashed curve, and gripping hand
    let s4 = sample_timeline(4.0);
    assert!((s4.pm_alpha - 1.0).abs() < 1e-5);
    assert!((s4.ux_alpha - 1.0).abs() < 1e-5);
    assert!(s4.addon_alpha > 0.9);
    assert!((s4.addon_angle_rad - 6.86_f32.to_radians()).abs() < 1e-4);
    assert!(s4.drag_curve_end > 0.6 && s4.drag_curve_start == 0.0);
    assert!(s4.hand_alpha > 0.9 && s4.hand_gripping);
    assert_eq!(s4.conn_task_subtasks, 0.0);

    // t = 5.25: straightened, hand exited, dashed guide undrawing, left connector drawing
    let s525 = sample_timeline(5.25);
    assert_eq!(s525.addon_angle_rad, 0.0);
    assert_eq!(s525.hand_alpha, 0.0);
    assert!(s525.drag_curve_start > 0.5);
    assert!(s525.conn_task_subtasks > 0.1 && s525.conn_task_subtasks < 1.0);

    // t = 6.0: settled final state
    let s6 = sample_timeline(6.0);
    assert!((s6.client_alpha - 1.0).abs() < 1e-5);
    assert!((s6.task_alpha - 1.0).abs() < 1e-5);
    assert!((s6.notes_alpha - 1.0).abs() < 1e-5);
    assert!((s6.roles_alpha - 1.0).abs() < 1e-5);
    assert!((s6.pm_alpha - 1.0).abs() < 1e-5);
    assert!((s6.ux_alpha - 1.0).abs() < 1e-5);
    assert!((s6.addon_alpha - 1.0).abs() < 1e-5);
    assert_eq!(s6.addon_dx, 0.0);
    assert_eq!(s6.addon_dy, 0.0);
    assert_eq!(s6.addon_angle_rad, 0.0);
    assert_eq!(s6.conn_client_task, 1.0);
    assert_eq!(s6.conn_task_notes, 1.0);
    assert_eq!(s6.conn_task_pm, 1.0);
    assert_eq!(s6.conn_pm_ux, 1.0);
    assert_eq!(s6.conn_task_subtasks, 1.0);
    assert_eq!(s6.hand_alpha, 0.0);
    assert_eq!(s6.drag_arrow_alpha, 0.0);
    assert!(s6.drag_curve_start >= s6.drag_curve_end);
}

#[test]
fn connectors_theme_parsing_and_raster_helpers() {
    assert_eq!(
        ProjectFlowTheme::from_id("light"),
        Some(ProjectFlowTheme::Light)
    );
    assert_eq!(
        ProjectFlowTheme::from_id("dark"),
        Some(ProjectFlowTheme::Dark)
    );
    assert_eq!(ProjectFlowTheme::from_id("sepia"), None);

    for path in [
        path_client_to_task(),
        path_task_to_notes(),
        path_task_to_pm(),
        path_pm_to_ux(),
        path_task_to_subtasks(),
        path_drag_guide(),
    ] {
        let len = polyline_length(&path);
        assert!(
            len > 40.0,
            "connector should have positive length, got {len}"
        );
        let half = slice_polyline(&path, 0.0, 0.5);
        assert!(half.len() >= 2);
        assert!((polyline_length(&half) - len * 0.5).abs() < 1.0);
    }

    // Dot matrix has masked corners and visible dots near center
    let dots = build_dot_matrix_bgra(232, 165, hex(0xf2f2f2));
    assert_eq!(dots.len(), 232 * 165 * 4);
    assert_eq!(dots[3], 0, "corner dot must be radially masked out");
    let has_center_dot = (70..95).any(|y| (100..130).any(|x| dots[(y * 232 + x) * 4 + 3] > 0));
    assert!(has_center_dot, "center region should contain visible dots");

    // Edge fade is transparent at center and opaque at corners
    let fade = build_edge_fade_bgra(232, 165, hex(0xffffff));
    assert_eq!(fade[(82 * 232 + 116) * 4 + 3], 0);
    assert_eq!(fade[3], 255);
}

#[gpui_kit::test]
fn renders_settled_and_mid_drag_preserving_artboard_aspect(cx: &mut TestAppContext) {
    cx.update(crate::init);

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(
                    ProjectFlow::new("pf-settled")
                        .w(px(720.))
                        .pin(ProjectFlowPin {
                            freeze: Some(Duration::from_millis(6000)),
                        }),
                )
                .child(
                    ProjectFlow::new("pf-mid-drag")
                        .w(px(440.))
                        .theme(ProjectFlowTheme::Dark)
                        .label("Mid-drag workflow scene")
                        .pin(ProjectFlowPin {
                            freeze: Some(Duration::from_millis(4000)),
                        }),
                )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("draw");

    let (settled_b, drag_b, img_count) = vcx.update(|w, _| {
        let imgs = w.find_all_by_role(Role::Image);
        let s_b = w.find_by_label(DEFAULT_LABEL).bounds();
        let d_b = w.find_by_label("Mid-drag workflow scene").bounds();
        (s_b, d_b, imgs.len())
    });

    assert_eq!(img_count, 2);
    let expected_settled_h = 720.0 * (ARTBOARD_H / ARTBOARD_W);
    assert!((settled_b.size.width.as_f32() - 720.0).abs() < 1.0);
    assert!((settled_b.size.height.as_f32() - expected_settled_h).abs() < 1.5);

    let expected_drag_h = 440.0 * (ARTBOARD_H / ARTBOARD_W);
    assert!((drag_b.size.width.as_f32() - 440.0).abs() < 1.0);
    assert!((drag_b.size.height.as_f32() - expected_drag_h).abs() < 1.5);
}
