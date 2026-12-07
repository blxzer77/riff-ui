use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, MouseButton, ParentElement as _, Render, Role, Styled as _,
    TestAppContext, Window, div, point, px,
};

use super::style::{
    ROW, RowTransform, STAGE_CY, STAGE_H, cylinder_radius, edge_fade_mask, rasterize_icon_alpha,
    wrap_rel,
};
use super::*;
use crate::theme::{ThemeMode, set_mode};

#[test]
fn cylinder_geometry_homography_and_fade_mask_match_spec() {
    let r = cylinder_radius();
    assert!((r - 124.768).abs() < 0.05, "unexpected cylinder radius {r}");
    assert_eq!(STAGE_H, 308.0);
    assert_eq!(STAGE_CY, 154.0);

    // Wrapped signed row distances
    assert_eq!(wrap_rel(0, 0.0, 8), 0.0);
    assert_eq!(wrap_rel(1, 0.0, 8), 1.0);
    assert_eq!(wrap_rel(7, 0.0, 8), -1.0);
    assert_eq!(wrap_rel(5, 0.0, 8), -3.0);

    // Adjacent rows meet seamlessly on the 3D cylinder
    let r0 = RowTransform::compute(0, 0.0, 8);
    let r1 = RowTransform::compute(1, 0.0, 8);
    assert!(r0.is_active && !r1.is_active);
    assert!((r0.opacity - 1.0).abs() < 1e-6);
    assert!((r1.opacity - 20.0_f32.to_radians().cos().powf(1.6)).abs() < 1e-5);

    let ox = 170.0;
    let bot0 = r0
        .project_point(0.0, ROW * 0.5, ox)
        .expect("bottom of row 0");
    let top1 = r1.project_point(0.0, -ROW * 0.5, ox).expect("top of row 1");
    assert!(
        (bot0.1 - top1.1).abs() < 1e-3,
        "adjacent rows should touch seamlessly: {bot0:?} vs {top1:?}"
    );

    // Exact forward -> inverse homography roundtrip across visible rows
    for offset in [0.0_f32, 0.35, 2.0] {
        for idx in 0..8 {
            let xf = RowTransform::compute(idx, offset, 8);
            if xf.opacity <= 0.0 {
                continue;
            }
            for (u, v) in [(0.0, 0.0), (-60.0, -18.0), (60.0, 18.0), (24.0, -9.0)] {
                let (sx, sy) = xf.project_point(u, v, ox).expect("forward project");
                let (u2, v2) = xf.unproject_point(sx, sy, ox).expect("inverse unproject");
                assert!(
                    (u - u2).abs() < 1e-3 && (v - v2).abs() < 5e-3,
                    "roundtrip mismatch idx={idx} off={offset}: ({u},{v}) -> ({u2},{v2})"
                );
            }
        }
    }

    // Vertical 22%..78% edge fade mask
    assert_eq!(edge_fade_mask(0.0), 0.0);
    assert!((edge_fade_mask(0.11) - 0.5).abs() < 1e-4);
    assert_eq!(edge_fade_mask(0.22), 1.0);
    assert_eq!(edge_fade_mask(0.50), 1.0);
    assert_eq!(edge_fade_mask(0.78), 1.0);
    assert!((edge_fade_mask(0.89) - 0.5).abs() < 1e-4);
    assert_eq!(edge_fade_mask(1.0), 0.0);
}

#[test]
fn model_resolution_detent_and_springs_match_spec() {
    // Empty falls back to the 8 defaults
    let defs = resolve_models(&[]);
    assert_eq!(defs.len(), 8);
    assert_eq!(defs[0].name.as_ref(), "Claude");
    assert_eq!(defs[7].name.as_ref(), "Llama");

    // Subset < 7 repeats whole cycles until >= 7
    let five: Vec<WheelModel> = defs.iter().take(5).cloned().collect();
    let expanded = resolve_models(&five);
    assert_eq!(expanded.len(), 10);
    assert_eq!(expanded[0].name.as_ref(), "Claude");
    assert_eq!(expanded[5].name.as_ref(), "Claude");
    assert_eq!(expanded[9].name.as_ref(), "DeepSeek");

    // Detent has fixed points at integers and pulls gently toward them
    assert!(apply_detent(0.0).abs() < 1e-6);
    assert!((apply_detent(1.0) - 1.0).abs() < 1e-6);
    assert!(apply_detent(0.25) < 0.25);
    assert!(apply_detent(0.75) > 0.75);

    // Both auto-turn and drag-snap springs converge cleanly to target
    for spring in [AUTO_SPRING, SNAP_SPRING] {
        let mut off = 0.0f32;
        let mut vel = 0.0f32;
        let mut running = true;
        for _ in 0..300 {
            running = step_spring(&mut off, &mut vel, -1.0, spring, 1.0 / 60.0);
            if !running {
                break;
            }
        }
        assert!(!running, "spring {spring:?} should settle within 5s");
        assert!((off - (-1.0)).abs() < 1e-4);
    }
}

#[test]
fn all_eight_default_model_icons_rasterize_cleanly() {
    for model in default_models() {
        let alpha = rasterize_icon_alpha(&model.icon, 36);
        let lit: usize = alpha.iter().filter(|&&a| a > 128).count();
        assert!(
            lit > 80,
            "{} icon rasterized too few pixels ({lit})",
            model.name
        );
    }
}

#[gpui_kit::test]
fn renders_308px_drum_dynamic_pill_width_and_interactive_stepping(cx: &mut TestAppContext) {
    cx.update(crate::init);

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .p(px(16.))
                .child(ModelWheel::new("mw-test").w(px(340.)).pin(ModelWheelPin {
                    freeze: Some(Duration::ZERO),
                    offset: None,
                }))
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.update(|w, _| w.activate_window());
    vcx.refresh().expect("initial draw");

    let root_b = vcx.update(|w, _| w.find_by_label(DEFAULT_LABEL).bounds());
    assert!((root_b.size.width.as_f32() - 340.0).abs() < 1.0);
    assert!((root_b.size.height.as_f32() - 308.0).abs() < 1.0);
    assert_eq!(vcx.update(|w, _| w.find_all_by_role(Role::Region).len()), 1);

    // Starts centered on Claude
    let active_0 = LAST_ACTIVE_MODEL.with(|s| s.borrow().clone());
    assert_eq!(active_0, "Claude");
    let claude_pill_w = LAST_PILL_WIDTH.get();

    // Focus via click and step down 3 times: Claude -> ChatGPT -> Gemini -> Perplexity
    vcx.simulate_click(root_b.center(), Modifiers::none());
    vcx.refresh().expect("focus click");
    for expected in ["ChatGPT", "Gemini", "Perplexity"] {
        vcx.simulate_keystrokes("down");
        vcx.refresh().expect("after down");
        let cur = LAST_ACTIVE_MODEL.with(|s| s.borrow().clone());
        assert_eq!(cur, expected);
    }

    // Dynamic gray pill widens to follow "Perplexity"
    let perplexity_pill_w = LAST_PILL_WIDTH.get();
    assert!(
        perplexity_pill_w > claude_pill_w + 12.0,
        "Perplexity pill ({perplexity_pill_w}) should be wider than Claude pill ({claude_pill_w})"
    );

    // Dragging upward spins the drum forward past Perplexity
    let before_drag = LAST_OFFSET.get();
    let start = root_b.center();
    let end = point(start.x, start.y - px(60.));
    vcx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::none());
    vcx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
    vcx.refresh().expect("after drag");
    assert!(
        LAST_OFFSET.get() > before_drag,
        "dragging upward should increase offset: {before_drag} -> {}",
        LAST_OFFSET.get()
    );
}

#[gpui_kit::test]
fn filtered_subset_duplicates_to_keep_drum_full_in_dark_mode(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.update(|cx| set_mode(ThemeMode::Dark, cx));

    struct SubsetHost;
    impl Render for SubsetHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let five: Vec<WheelModel> = default_models().into_iter().take(5).collect();
            div()
                .p(px(12.))
                .child(
                    ModelWheel::new("mw-subset")
                        .models(five)
                        .w(px(340.))
                        .pin(ModelWheelPin {
                            freeze: Some(Duration::ZERO),
                            offset: Some(0.35),
                        }),
                )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| SubsetHost);
    vcx.refresh().expect("dark subset draw");
    assert_eq!(LAST_ROW_COUNT.get(), 10);
    assert!((LAST_OFFSET.get() - 0.35).abs() < 1e-4);
    assert_eq!(LAST_ACTIVE_MODEL.with(|s| s.borrow().clone()), "Claude");
}
