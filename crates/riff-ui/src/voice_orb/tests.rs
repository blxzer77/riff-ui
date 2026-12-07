use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ParentElement as _,
    Render, Role, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};

use super::style::{
    OrbFrameParams, blink_dot_opacity, fibonacci_sphere, glow_alpha, project_dots,
    rasterize_orb_bgra, state_weights, synthetic_level,
};
use super::{
    DEFAULT_DOTS, DEFAULT_SIZE, MIN_DOTS, VoiceOrb, VoiceOrbLabel, VoiceOrbLabels, VoiceOrbPin,
    VoiceOrbState,
};

#[test]
fn fibonacci_sphere_points_are_unit_normalized_and_clamped() {
    let pts = fibonacci_sphere(DEFAULT_DOTS);
    assert_eq!(pts.len(), DEFAULT_DOTS);
    assert!((pts[0][1] - 1.0).abs() < 1e-6);
    assert!((pts[DEFAULT_DOTS - 1][1] + 1.0).abs() < 1e-6);

    for pair in pts.windows(2) {
        assert!(pair[0][1] >= pair[1][1], "y decreases pole-to-pole");
    }
    for &[x, y, z] in &pts {
        let len = (x * x + y * y + z * z).sqrt();
        assert!((len - 1.0).abs() < 1e-5, "expected unit vector, got {len}");
    }

    let clamped = fibonacci_sphere(12);
    assert_eq!(clamped.len(), MIN_DOTS);
    for &[x, y, z] in &clamped {
        let len = (x * x + y * y + z * z).sqrt();
        assert!((len - 1.0).abs() < 1e-5);
    }
}

#[test]
fn projection_stays_within_canvas_bounds_and_repels_pointer() {
    let pts = fibonacci_sphere(DEFAULT_DOTS);
    for state in [
        VoiceOrbState::Idle,
        VoiceOrbState::Listening,
        VoiceOrbState::Thinking,
        VoiceOrbState::Speaking,
    ] {
        let projected = project_dots(&OrbFrameParams {
            points: &pts,
            size: DEFAULT_SIZE,
            weights: state_weights(state),
            c: 0.75,
            rot: 0.4,
            s_level: 0.72,
            pointer: None,
            pointer_strength: 0.0,
        });
        assert!(!projected.is_empty(), "{state:?} should project dots");

        for pair in projected.windows(2) {
            assert!(
                pair[0].rz <= pair[1].rz,
                "{state:?} dots must be sorted back-to-front"
            );
        }
        for d in &projected {
            assert!(
                d.sx >= 0.0 && d.sx <= DEFAULT_SIZE && d.sy >= 0.0 && d.sy <= DEFAULT_SIZE,
                "{state:?} dot out of bounds: ({}, {})",
                d.sx,
                d.sy
            );
            assert!(d.radius > 0.0);
            assert!(d.opacity > 0.0 && d.opacity <= 1.0);
        }
    }

    // Listening / speaking have accent mixing; idle does not
    let idle = project_dots(&OrbFrameParams {
        points: &pts,
        size: DEFAULT_SIZE,
        weights: state_weights(VoiceOrbState::Idle),
        c: 0.5,
        rot: 0.0,
        s_level: 0.65,
        pointer: None,
        pointer_strength: 0.0,
    });
    assert!(idle.iter().all(|d| d.accent_mix == 0.0));

    let listening = project_dots(&OrbFrameParams {
        points: &pts,
        size: DEFAULT_SIZE,
        weights: state_weights(VoiceOrbState::Listening),
        c: 0.5,
        rot: 0.0,
        s_level: 0.65,
        pointer: None,
        pointer_strength: 0.0,
    });
    assert!(listening.iter().any(|d| d.accent_mix > 0.2));

    // Pointer repulsion pushes nearby dots outward from the pointer
    let ptr = (DEFAULT_SIZE * 0.5, DEFAULT_SIZE * 0.5);
    let repelled = project_dots(&OrbFrameParams {
        points: &pts,
        size: DEFAULT_SIZE,
        weights: state_weights(VoiceOrbState::Idle),
        c: 0.5,
        rot: 0.0,
        s_level: 0.65,
        pointer: Some(ptr),
        pointer_strength: 1.0,
    });
    let mean_dist = |dots: &[super::style::ProjectedDot]| -> f32 {
        dots.iter()
            .map(|d| (d.sx - ptr.0).hypot(d.sy - ptr.1))
            .sum::<f32>()
            / dots.len() as f32
    };
    assert!(mean_dist(&repelled) > mean_dist(&idle));
}

#[test]
fn label_defaults_overrides_and_state_helpers() {
    assert_eq!(VoiceOrbState::from_id("idle"), Some(VoiceOrbState::Idle));
    assert_eq!(
        VoiceOrbState::from_id("listening"),
        Some(VoiceOrbState::Listening)
    );
    assert_eq!(
        VoiceOrbState::from_id("thinking"),
        Some(VoiceOrbState::Thinking)
    );
    assert_eq!(
        VoiceOrbState::from_id("speaking"),
        Some(VoiceOrbState::Speaking)
    );
    assert_eq!(VoiceOrbState::from_id("unknown"), None);

    assert_eq!(VoiceOrbState::Idle.as_str(), "idle");
    assert_eq!(
        VoiceOrbLabel::Default
            .resolve(VoiceOrbState::Idle)
            .as_deref(),
        Some("Tap to speak")
    );
    assert_eq!(
        VoiceOrbLabel::Default
            .resolve(VoiceOrbState::Listening)
            .as_deref(),
        Some("Listening")
    );
    assert_eq!(
        VoiceOrbLabel::Default
            .resolve(VoiceOrbState::Thinking)
            .as_deref(),
        Some("Thinking")
    );
    assert_eq!(
        VoiceOrbLabel::Default
            .resolve(VoiceOrbState::Speaking)
            .as_deref(),
        Some("Speaking")
    );

    assert_eq!(VoiceOrbLabel::from(false), VoiceOrbLabel::Hidden);
    assert_eq!(VoiceOrbLabel::Hidden.resolve(VoiceOrbState::Idle), None);
    assert_eq!(
        VoiceOrbLabel::Hidden.accessible_text(VoiceOrbState::Speaking),
        "Speaking"
    );

    let custom = VoiceOrbLabel::from(
        VoiceOrbLabels::new()
            .listening("Capturing audio")
            .speaking("Responding"),
    );
    assert_eq!(
        custom.resolve(VoiceOrbState::Listening).as_deref(),
        Some("Capturing audio")
    );
    assert_eq!(
        custom.resolve(VoiceOrbState::Speaking).as_deref(),
        Some("Responding")
    );
    assert_eq!(
        custom.resolve(VoiceOrbState::Idle).as_deref(),
        Some("Tap to speak")
    );
    assert_eq!(
        custom.resolve(VoiceOrbState::Thinking).as_deref(),
        Some("Thinking")
    );

    // Synthetic level and blink dots stay within bounds
    for t in [0.0, 0.25, 0.6, 1.5, 3.2] {
        let l1 = synthetic_level(VoiceOrbState::Listening, t);
        let l2 = synthetic_level(VoiceOrbState::Speaking, t);
        assert!((0.0..=1.0).contains(&l1));
        assert!((0.0..=1.0).contains(&l2));
    }
    assert!((blink_dot_opacity(0, 0.0, false) - 0.25).abs() < 1e-4);
    assert!((blink_dot_opacity(2, 0.0, false) - 0.25).abs() < 1e-4);
    assert!((blink_dot_opacity(0, 0.48, false) - 1.0).abs() < 1e-4);
    assert!((blink_dot_opacity(1, 0.5, true) - 0.45).abs() < 1e-4);
}

#[test]
fn rasterizer_produces_2x_bgra_with_glow_and_dots() {
    let pts = fibonacci_sphere(DEFAULT_DOTS);
    let ink = [23.0 / 255.0, 23.0 / 255.0, 23.0 / 255.0];
    let accent = [47.0 / 255.0, 107.0 / 255.0, 1.0];

    assert_eq!(glow_alpha(state_weights(VoiceOrbState::Idle), 0.6), 0.0);
    assert!(glow_alpha(state_weights(VoiceOrbState::Listening), 0.65) > 0.1);
    assert!((glow_alpha(state_weights(VoiceOrbState::Thinking), 0.6) - 0.05).abs() < 1e-5);

    let (w, h, bytes) = rasterize_orb_bgra(
        &OrbFrameParams {
            points: &pts,
            size: DEFAULT_SIZE,
            weights: state_weights(VoiceOrbState::Listening),
            c: 0.0,
            rot: 0.0,
            s_level: 0.65,
            pointer: None,
            pointer_strength: 0.0,
        },
        ink,
        accent,
        2.0,
    );
    assert_eq!((w, h), (440, 440));
    assert_eq!(bytes.len(), 440 * 440 * 4);
    // Corner pixel stays transparent
    assert_eq!(bytes[3], 0);
    // Center region contains rendered glow + dots
    let center_idx = (220 * 440 + 220) * 4;
    assert!(bytes[center_idx + 3] > 0);
}

fn press_key(vcx: &mut VisualTestContext, key: &str) {
    let ks = vcx.update(|_, cx| Keystroke::parse_with_os(key, cx.platform_info().os).unwrap());
    vcx.simulate_event(KeyDownEvent {
        keystroke: ks.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    vcx.simulate_event(KeyUpEvent { keystroke: ks });
    vcx.refresh().expect("after key");
}

#[gpui_kit::test]
fn click_and_keyboard_cycle_state_and_fire_on_press(cx: &mut TestAppContext) {
    cx.update(crate::init);

    struct Host {
        state: VoiceOrbState,
        presses: Rc<Cell<usize>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let entity = cx.entity();
            let presses = self.presses.clone();
            div()
                .p(px(16.))
                .flex()
                .gap(px(24.))
                .child(
                    VoiceOrb::new("vo-interactive")
                        .state(self.state)
                        .level(0.65)
                        .pin(VoiceOrbPin {
                            freeze: Some(Duration::ZERO),
                            ..Default::default()
                        })
                        .on_press(move |_, cx| {
                            presses.set(presses.get() + 1);
                            entity.update(cx, |this, cx| {
                                this.state = this.state.next();
                                cx.notify();
                            });
                        }),
                )
                .child(
                    VoiceOrb::new("vo-static")
                        .state(VoiceOrbState::Thinking)
                        .pin(VoiceOrbPin {
                            freeze: Some(Duration::ZERO),
                            ..Default::default()
                        }),
                )
        }
    }

    let presses = Rc::new(Cell::new(0usize));
    let presses_host = presses.clone();
    let (view, vcx) = cx.add_window_view(|_, _| Host {
        state: VoiceOrbState::Idle,
        presses: presses_host,
    });
    vcx.refresh().expect("initial draw");

    // Static orb without on_press exposes Role::Image; pressable exposes Role::Button
    let (btn_bounds, btn_label, img_count) = vcx.update(|w, _| {
        let buttons = w.find_all_by_role(Role::Button);
        assert_eq!(buttons.len(), 1);
        let imgs = w.find_all_by_role(Role::Image);
        (
            buttons[0].bounds(),
            buttons[0].label().map(str::to_owned),
            imgs.len(),
        )
    });
    assert_eq!(btn_label.as_deref(), Some("Tap to speak"));
    assert_eq!(img_count, 1);

    // Click cycles Idle -> Listening and focuses the orb button
    vcx.simulate_click(btn_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after click");
    assert_eq!(presses.get(), 1);
    assert_eq!(
        view.read_with(vcx, |h, _| h.state),
        VoiceOrbState::Listening
    );
    let label_after_click = vcx.update(|w, _| {
        w.find_all_by_role(Role::Button)[0]
            .label()
            .map(str::to_owned)
    });
    assert_eq!(label_after_click.as_deref(), Some("Listening"));

    // Keyboard Enter cycles Listening -> Thinking
    press_key(vcx, "enter");
    assert_eq!(presses.get(), 2);
    assert_eq!(view.read_with(vcx, |h, _| h.state), VoiceOrbState::Thinking);

    // Keyboard Space cycles Thinking -> Speaking
    press_key(vcx, "space");
    assert_eq!(presses.get(), 3);
    assert_eq!(view.read_with(vcx, |h, _| h.state), VoiceOrbState::Speaking);

    // Keyboard Enter cycles Speaking -> Idle
    press_key(vcx, "enter");
    assert_eq!(presses.get(), 4);
    assert_eq!(view.read_with(vcx, |h, _| h.state), VoiceOrbState::Idle);
}
