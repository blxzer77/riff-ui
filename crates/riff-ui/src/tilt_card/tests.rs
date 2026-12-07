use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div, point, px, rgb,
};

use crate::theme::{RiffTheme, ThemeMode};

use super::style::{
    GlareSpec, Look, compute_tilt, eval_spring_return, eval_track_ease, lerp_shadows,
    rasterize_glare_bgra,
};
use super::{LAST_PROBE, TiltCard, TiltCardPin, TiltReadout};

#[test]
fn compute_tilt_matches_upstream_formula_and_clamps() {
    assert_eq!(compute_tilt(0.5, 0.5, 10.0), (0.0, 0.0, 50.0, 50.0));
    assert_eq!(compute_tilt(0.0, 0.0, 10.0), (10.0, -10.0, 0.0, 0.0));
    assert_eq!(compute_tilt(1.0, 1.0, 10.0), (-10.0, 10.0, 100.0, 100.0));

    let (rx, ry, gx, gy) = compute_tilt(0.25, 0.25, 10.0);
    assert!((rx - 5.0).abs() < 1e-5);
    assert!((ry - (-5.0)).abs() < 1e-5);
    assert!((gx - 25.0).abs() < 1e-5);
    assert!((gy - 25.0).abs() < 1e-5);

    // Out-of-bounds coordinates clamp cleanly to 0..=1.
    assert_eq!(compute_tilt(-0.4, 1.6, 12.0), (-12.0, -12.0, 0.0, 100.0));
    assert_eq!(compute_tilt(0.25, 0.75, 0.0), (0.0, 0.0, 25.0, 75.0));
}

#[test]
fn light_and_dark_tokens_easing_and_glare_raster_match_spec() {
    let light = Look::of(&RiffTheme::new(ThemeMode::Light));
    let dark = Look::of(&RiffTheme::new(ThemeMode::Dark));

    assert!((light.glare_alpha - 0.32).abs() < 1e-5);
    assert!((dark.glare_alpha - 0.24).abs() < 1e-5);

    // css_shadow halves CSS blur into GPUI Gaussian stdDev.
    assert_eq!(light.shadow_rest[1].blur_radius, px(12.));
    assert_eq!(light.shadow_rest[1].spread_radius, px(-12.));
    assert_eq!(light.shadow_active[1].blur_radius, px(24.));
    assert_eq!(light.shadow_active[1].spread_radius, px(-16.));
    assert_eq!(dark.shadow_active[1].blur_radius, px(28.));
    assert_eq!(dark.shadow_active[1].spread_radius, px(-16.));

    let mid = lerp_shadows(&light.shadow_rest, &light.shadow_active, 0.5);
    assert_eq!(mid[1].offset.y, px(16.));
    assert_eq!(mid[1].blur_radius, px(18.));
    assert_eq!(mid[1].spread_radius, px(-14.));

    // Easing curves start at 0, finish at 1, and spring slightly overshoots mid-curve.
    assert_eq!(eval_track_ease(0.0), 0.0);
    assert_eq!(eval_track_ease(1.0), 1.0);
    assert_eq!(eval_spring_return(0.0), 0.0);
    assert_eq!(eval_spring_return(1.0), 1.0);
    assert!(eval_spring_return(0.70) > 1.0);

    // Radial glare centered at (25%, 25%): strong near center, zero at opposite corner.
    let (rw, rh, bgra) = rasterize_glare_bgra(&GlareSpec {
        w_css: 320.0,
        h_css: 200.0,
        gx_pct: 25.0,
        gy_pct: 25.0,
        glare_alpha: 0.32,
        rim: None,
    });
    let cx = (rw / 4) as usize;
    let cy = (rh / 4) as usize;
    let center_idx = (cy * rw as usize + cx) * 4;
    assert_eq!(bgra[center_idx], 255);
    assert_eq!(bgra[center_idx + 1], 255);
    assert_eq!(bgra[center_idx + 2], 255);
    assert!(
        bgra[center_idx + 3] >= 75,
        "expected strong glare near center, got alpha {}",
        bgra[center_idx + 3]
    );

    let corner_idx = ((rh as usize - 1) * rw as usize + (rw as usize - 1)) * 4;
    assert_eq!(bgra[corner_idx + 3], 0);
}

#[gpui_kit::test]
fn pointer_tracking_updates_tilt_glare_and_resets_on_leave(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let last_cb = Rc::new(Cell::new(TiltReadout::resting()));
    let cb_ref = last_cb.clone();

    struct Host {
        last_cb: Rc<Cell<TiltReadout>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let log = self.last_cb.clone();
            div().p(px(24.)).child(
                TiltCard::new("tc-live")
                    .w(px(320.))
                    .h(px(200.))
                    .accessibility_label("Membership card")
                    .on_tilt_change(move |r, _, _| log.set(r))
                    .pin(TiltCardPin {
                        freeze: Some(Duration::ZERO),
                        ..Default::default()
                    })
                    .child(div().size_full().bg(rgb(0x18191f)).child("riff-uiux Pro")),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host { last_cb: cb_ref });
    vcx.refresh().expect("initial draw");

    let initial = LAST_PROBE.get();
    assert!(!initial.active);
    assert_eq!(initial.rx, 0.0);
    assert_eq!(initial.ry, 0.0);
    assert_eq!(initial.lift_px, 0.0);
    assert_eq!(initial.shadow_t, 0.0);
    assert_eq!(initial.glare_t, 0.0);

    let bounds = vcx.update(|w, _| w.find_by_label("Membership card").bounds());
    assert!((bounds.size.width.as_f32() - 320.0).abs() < 1.0);
    assert!((bounds.size.height.as_f32() - 200.0).abs() < 1.0);

    // Move pointer to (25%, 25%) inside the card.
    let pt = point(bounds.left() + px(80.), bounds.top() + px(50.));
    vcx.simulate_mouse_move(pt, None, Modifiers::none());
    vcx.refresh().expect("active draw");

    let active = LAST_PROBE.get();
    assert!(active.active);
    assert!((active.rx - 5.0).abs() < 0.2, "rx={}", active.rx);
    assert!((active.ry - (-5.0)).abs() < 0.2, "ry={}", active.ry);
    assert!((active.gx - 25.0).abs() < 1.0, "gx={}", active.gx);
    assert!((active.gy - 25.0).abs() < 1.0, "gy={}", active.gy);
    assert_eq!(active.lift_px, -2.0);
    assert_eq!(active.shadow_t, 1.0);
    assert_eq!(active.glare_t, 1.0);

    let readout = last_cb.get();
    assert!(readout.active);
    assert!((readout.rx - 5.0).abs() < 0.2);

    // Move pointer outside the card -> resets back to resting.
    let outside = point(bounds.right() + px(40.), bounds.bottom() + px(40.));
    vcx.simulate_mouse_move(outside, None, Modifiers::none());
    vcx.refresh().expect("leave draw");

    let rest = LAST_PROBE.get();
    assert!(!rest.active);
    assert_eq!(rest.rx, 0.0);
    assert_eq!(rest.ry, 0.0);
    assert_eq!(rest.lift_px, 0.0);
    assert_eq!(rest.shadow_t, 0.0);
    assert_eq!(rest.glare_t, 0.0);
    assert!(!last_cb.get().active);
}

#[gpui_kit::test]
fn glare_disabled_focus_lift_and_reduce_motion_follow_spec(cx: &mut TestAppContext) {
    cx.update(crate::init);

    struct Host {
        glare: bool,
        reduce_motion: bool,
        pin: TiltCardPin,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().p(px(20.)).child(
                TiltCard::new("tc-states")
                    .w(px(300.))
                    .h(px(184.))
                    .glare(self.glare)
                    .reduce_motion(self.reduce_motion)
                    .pin(self.pin)
                    .child(div().size_full().bg(rgb(0x18191f))),
            )
        }
    }

    // 1. Active with glare disabled: active shadow + -2px lift, zero glare.
    let (view, vcx) = cx.add_window_view(|_, _| Host {
        glare: false,
        reduce_motion: false,
        pin: TiltCardPin {
            active: Some(true),
            pointer: Some((0.25, 0.25)),
            focused: None,
            freeze: Some(Duration::ZERO),
        },
    });
    vcx.refresh().expect("no-glare draw");
    let p = LAST_PROBE.get();
    assert!(p.active);
    assert_eq!(p.lift_px, -2.0);
    assert_eq!(p.shadow_t, 1.0);
    assert_eq!(p.glare_t, 0.0);

    // 2. Focus-within state: -4px lift + active shadow, zero glare.
    view.update(vcx, |h, cx| {
        h.glare = true;
        h.pin = TiltCardPin {
            active: Some(false),
            pointer: None,
            focused: Some(true),
            freeze: Some(Duration::ZERO),
        };
        cx.notify();
    });
    vcx.refresh().expect("focus draw");
    let p = LAST_PROBE.get();
    assert!(p.focused);
    assert!(!p.active);
    assert_eq!(p.lift_px, -4.0);
    assert_eq!(p.shadow_t, 1.0);
    assert_eq!(p.glare_t, 0.0);

    // 3. Reduced motion: no tilt, lift, or glare, but active shadow still applies.
    view.update(vcx, |h, cx| {
        h.reduce_motion = true;
        h.pin = TiltCardPin {
            active: Some(true),
            pointer: Some((0.25, 0.25)),
            focused: None,
            freeze: Some(Duration::ZERO),
        };
        cx.notify();
    });
    vcx.refresh().expect("reduced-motion draw");
    let p = LAST_PROBE.get();
    assert!(p.active);
    assert_eq!(p.rx, 0.0);
    assert_eq!(p.ry, 0.0);
    assert_eq!(p.lift_px, 0.0);
    assert_eq!(p.glare_t, 0.0);
    assert_eq!(p.shadow_t, 1.0);
}
