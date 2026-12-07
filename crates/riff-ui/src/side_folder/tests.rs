use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div, point, px,
};

use super::style::{
    CachedSprites, FRONT_H, FRONT_W, RenderParams, doc_poses, eval_ease, front_project,
    front_unproject, render_side_folder_bgra,
};
use super::{DEFAULT_LABEL, LAST_PROBE, SideFolder, SideFolderPin};

#[test]
fn perspective_homography_roundtrips_and_opens_right_edge_toward_viewer() {
    let sample_pts = [
        (0.0, 0.0),
        (FRONT_W, 0.0),
        (0.0, FRONT_H),
        (FRONT_W, FRONT_H),
        (FRONT_W * 0.5, FRONT_H * 0.5),
    ];

    // Resting (t = 0): exact identity.
    for (fx, fy) in sample_pts {
        let (sx, sy) = front_project(fx, fy, 0.0);
        assert!((sx - fx).abs() < 1e-4 && (sy - fy).abs() < 1e-4);
        let (ux, uy) = front_unproject(sx, sy, 0.0).expect("resting unproject");
        assert!((ux - fx).abs() < 1e-4 && (uy - fy).abs() < 1e-4);
    }

    // Hovered (t = 1): roundtrip accuracy + right edge opens toward viewer (grows taller).
    for (fx, fy) in sample_pts {
        let (sx, sy) = front_project(fx, fy, 1.0);
        let (ux, uy) = front_unproject(sx, sy, 1.0).expect("hovered unproject");
        assert!(
            (ux - fx).abs() < 1e-3 && (uy - fy).abs() < 1e-3,
            "roundtrip ({fx},{fy}) -> ({sx},{sy}) -> ({ux},{uy})"
        );
    }

    let (_, left_top) = front_project(0.0, 0.0, 1.0);
    let (_, left_bot) = front_project(0.0, FRONT_H, 1.0);
    let (_, right_top) = front_project(FRONT_W, 0.0, 1.0);
    let (_, right_bot) = front_project(FRONT_W, FRONT_H, 1.0);
    let left_h = left_bot - left_top;
    let right_h = right_bot - right_top;
    assert!(
        right_h > left_h && right_h > FRONT_H * 1.05,
        "expected right edge to flare taller toward viewer: left_h={left_h}, right_h={right_h}"
    );
}

#[test]
fn doc_transforms_and_easing_match_upstream_spec() {
    let rest = doc_poses(0.0);
    assert_eq!((rest[0].tx, rest[0].ty, rest[0].rot_deg), (83.0, 43.0, 3.0));
    assert_eq!((rest[1].tx, rest[1].ty, rest[1].rot_deg), (78.0, 68.0, 4.0));
    assert_eq!(
        (rest[2].tx, rest[2].ty, rest[2].rot_deg),
        (73.0, 56.0, -2.0)
    );

    let hover = doc_poses(1.0);
    assert_eq!(
        (hover[0].tx, hover[0].ty, hover[0].rot_deg),
        (100.0, 35.0, 6.0)
    );
    assert_eq!(
        (hover[1].tx, hover[1].ty, hover[1].rot_deg),
        (93.0, 75.0, 7.0)
    );
    assert_eq!(
        (hover[2].tx, hover[2].ty, hover[2].rot_deg),
        (95.0, 54.0, 0.0)
    );

    assert_eq!(eval_ease(0.0), 0.0);
    assert_eq!(eval_ease(1.0), 1.0);
    let q1 = eval_ease(0.25);
    let q2 = eval_ease(0.50);
    assert!(q1 > 0.5 && q2 > q1 && q2 < 1.0, "q1={q1}, q2={q2}");
}

#[test]
fn rasterizer_renders_back_docs_shadows_and_frosted_front_pocket() {
    let rw = 240;
    let rh = 160;
    let sprites = CachedSprites::build(rw);
    let rest = render_side_folder_bgra(
        &sprites,
        &RenderParams {
            rw,
            rh,
            t_icon: 0.0,
            t_doc: 0.0,
        },
    );
    let hovered = render_side_folder_bgra(
        &sprites,
        &RenderParams {
            rw,
            rh,
            t_icon: 1.0,
            t_doc: 1.0,
        },
    );

    // Outer corner stays fully transparent.
    assert_eq!(rest[3], 0);

    // Center of folder is opaque blue-tinted frosted glass (B > R).
    let mid_idx = ((rh as usize / 2) * rw as usize + (rw as usize / 2)) * 4;
    assert_eq!(rest[mid_idx + 3], 255);
    assert!(
        rest[mid_idx] > rest[mid_idx + 2],
        "expected blue channel > red channel in folder center: bgra={:?}",
        &rest[mid_idx..mid_idx + 4]
    );

    // Drop shadow just beneath the icon bottom edge is softly translucent.
    let sh_y = ((rh as f32) * 0.85).round() as usize;
    let sh_idx = (sh_y * rw as usize + (rw as usize / 2)) * 4;
    assert!(
        rest[sh_idx + 3] > 0 && rest[sh_idx + 3] < 160,
        "expected soft drop shadow alpha below folder, got {}",
        rest[sh_idx + 3]
    );

    // Hovering visibly changes pixels across the folder silhouette.
    let diff_pixels = rest
        .as_chunks::<4>()
        .0
        .iter()
        .zip(hovered.as_chunks::<4>().0.iter())
        .filter(|(a, b)| a.iter().zip(b.iter()).any(|(&x, &y)| x.abs_diff(y) > 4))
        .count();
    assert!(
        diff_pixels > 500,
        "expected visible hover change across folder, got {diff_pixels} changed pixels"
    );
}

#[gpui_kit::test]
fn hover_interaction_pin_and_reduced_motion_follow_spec(cx: &mut TestAppContext) {
    cx.update(crate::init);

    struct Host {
        reduce_motion: bool,
        pin: Option<SideFolderPin>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut folder = SideFolder::new("sf-test")
                .w(px(300.))
                .reduce_motion(self.reduce_motion);
            if let Some(pin) = self.pin {
                folder = folder.pin(pin);
            }
            div().p(px(16.)).child(folder)
        }
    }

    let (view, vcx) = cx.add_window_view(|_, _| Host {
        reduce_motion: false,
        pin: Some(SideFolderPin {
            hovered: None,
            freeze: Some(Duration::ZERO),
        }),
    });
    vcx.refresh().expect("initial draw");

    // Verify 3:2 aspect ratio and accessible Role::Image label.
    let bounds = vcx.update(|w, _| w.find_by_label(DEFAULT_LABEL).bounds());
    assert!((bounds.size.width.as_f32() - 300.0).abs() < 1.0);
    assert!((bounds.size.height.as_f32() - 200.0).abs() < 1.0);

    let init = LAST_PROBE.get();
    assert!(!init.hovered);
    assert_eq!(init.t_icon, 0.0);
    assert_eq!(init.t_doc, 0.0);
    assert!(!init.animating);

    // Move pointer inside -> activates hover immediately under freeze.
    vcx.simulate_mouse_move(bounds.center(), None, Modifiers::none());
    vcx.refresh().expect("hover draw");
    let over = LAST_PROBE.get();
    assert!(over.hovered);
    assert_eq!(over.t_icon, 1.0);
    assert_eq!(over.t_doc, 1.0);

    // Move pointer outside -> returns to rest.
    let outside = point(bounds.right() + px(40.), bounds.bottom() + px(40.));
    vcx.simulate_mouse_move(outside, None, Modifiers::none());
    vcx.refresh().expect("leave draw");
    let left = LAST_PROBE.get();
    assert!(!left.hovered);
    assert_eq!(left.t_icon, 0.0);
    assert_eq!(left.t_doc, 0.0);

    // Pinned hovered state stays open regardless of pointer position.
    view.update(vcx, |h, cx| {
        h.pin = Some(SideFolderPin {
            hovered: Some(true),
            freeze: Some(Duration::ZERO),
        });
        cx.notify();
    });
    vcx.refresh().expect("pinned hover draw");
    let pinned = LAST_PROBE.get();
    assert!(pinned.hovered);
    assert_eq!(pinned.t_icon, 1.0);
    assert_eq!(pinned.t_doc, 1.0);
    assert!(!pinned.animating);

    // Reduced motion transitions instantaneously without starting an animation loop.
    view.update(vcx, |h, cx| {
        h.reduce_motion = true;
        h.pin = None;
        cx.notify();
    });
    vcx.refresh().expect("reduced rest draw");
    vcx.simulate_mouse_move(bounds.center(), None, Modifiers::none());
    vcx.refresh().expect("reduced hover draw");
    let reduced = LAST_PROBE.get();
    assert!(reduced.hovered);
    assert_eq!(reduced.t_icon, 1.0);
    assert_eq!(reduced.t_doc, 1.0);
    assert!(!reduced.animating);
}
