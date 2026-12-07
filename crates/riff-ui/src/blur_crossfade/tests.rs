use std::rc::Rc;

use gpui_kit::base::Easing;
use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
};

use super::style::{blur_samples, eval_frame};
use super::{BlurCrossfade, BlurCrossfadeAs, BlurCrossfadeMorph, BlurCrossfadePin};

#[test]
fn crossfade_timing_curves_match_spec() {
    let ease = Easing::cubic_bezier(0.22, 1.0, 0.36, 1.0).expect("valid cubic bezier");

    let start = eval_frame(0.0, 10.0, &ease);
    assert!(start.busy);
    assert!((start.out_opacity - 1.0).abs() < 1e-4);
    assert!((start.out_scale - 1.0).abs() < 1e-4);
    assert!((start.out_blur - 0.0).abs() < 1e-4);
    assert!((start.in_opacity - 0.0).abs() < 1e-4);
    assert!((start.in_scale - 0.98).abs() < 1e-4);
    assert!((start.in_blur - 10.0).abs() < 1e-4);

    // Mid-transition: outgoing still visible, incoming easing in with partial blur
    let mid = eval_frame(0.4, 10.0, &ease);
    assert!(mid.busy);
    assert!(mid.out_opacity > 0.5 && mid.out_opacity < 1.0);
    assert!(mid.out_scale > 1.0 && mid.out_scale < 1.02);
    assert!(mid.in_opacity > 0.5 && mid.in_opacity < 1.0);
    assert!(mid.in_blur > 0.0 && mid.in_blur < 5.0);

    // At 0.8 * duration: outgoing finished completely while incoming is still settling
    let out_done = eval_frame(0.8, 10.0, &ease);
    assert!(out_done.busy);
    assert!(out_done.out_opacity <= 1e-4);
    assert!((out_done.out_scale - 1.02).abs() < 1e-4);
    assert!((out_done.out_blur - 10.0).abs() < 1e-4);
    assert!(out_done.in_opacity > 0.9 && out_done.in_opacity <= 1.0);

    // Completed
    let end = eval_frame(1.0, 10.0, &ease);
    assert!(!end.busy);
    assert_eq!(end.in_opacity, 1.0);
    assert_eq!(end.in_scale, 1.0);
    assert_eq!(end.in_blur, 0.0);
}

#[test]
fn blur_samples_are_normalized_and_collapse_at_zero() {
    let sharp = blur_samples(0.0);
    assert_eq!(sharp.len(), 1);
    assert_eq!(sharp[0].weight, 1.0);

    for sigma in [1.0_f32, 4.0, 10.0] {
        let taps = blur_samples(sigma);
        assert_eq!(taps.len(), 13);
        let sum: f32 = taps.iter().map(|t| t.weight).sum();
        assert!((sum - 1.0).abs() < 1e-4, "sum={sum}");
    }
}

#[gpui_kit::test]
fn renders_resting_swaps_keys_and_handles_pinned_mid_transition(cx: &mut TestAppContext) {
    cx.update(crate::init);

    struct Host {
        key: &'static str,
        duration_ms: u64,
        pin_progress: Option<f32>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let label = match self.key {
                "a" => "Publish",
                "b" => "Publishing…",
                _ => "Published",
            };
            let mut bcf = BlurCrossfade::new("bcf-test", self.key)
                .duration_ms(self.duration_ms)
                .morph(BlurCrossfadeMorph::Both)
                .as_element(BlurCrossfadeAs::Span)
                .accessibility_label(format!("Status: {label}"))
                .content(move |_, _| div().child(label).into_any_element());

            if let Some(progress) = self.pin_progress {
                bcf = bcf.pin(BlurCrossfadePin {
                    progress: Some(progress),
                    outgoing: Some(Rc::new(|_, _| div().child("Publish").into_any_element())),
                    from_size: Some((80.0, 28.0)),
                });
            }

            div().w(px(300.)).child(bcf)
        }
    }

    let (view, vcx) = cx.add_window_view(|_, _| Host {
        key: "a",
        duration_ms: 420,
        pin_progress: None,
    });
    vcx.refresh().expect("initial resting draw");
    assert!(!vcx.update(|w, _| w.find_all_by_label("Status: Publish").is_empty()));

    // Trigger animated swap a -> b
    view.update(vcx, |h, cx| {
        h.key = "b";
        cx.notify();
    });
    vcx.refresh().expect("mid-swap draw");
    assert!(!vcx.update(|w, _| w.find_all_by_label("Status: Publishing…").is_empty()));

    // Rapid swap b -> c with duration 0 snaps cleanly
    view.update(vcx, |h, cx| {
        h.key = "c";
        h.duration_ms = 0;
        cx.notify();
    });
    vcx.refresh().expect("instant swap draw");
    assert!(!vcx.update(|w, _| w.find_all_by_label("Status: Published").is_empty()));

    // Pinned mid-transition renders both outgoing and incoming blurred layers
    view.update(vcx, |h, cx| {
        h.duration_ms = 420;
        h.pin_progress = Some(0.35);
        cx.notify();
    });
    vcx.refresh().expect("pinned transition draw");
}
