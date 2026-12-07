use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div, px,
};

use crate::theme::{ThemeMode, set_mode};

use super::style::{
    ASPECT_H_OVER_W, BOARD_H, BOARD_W, DEFAULT_LABEL, DEFAULT_PLACEHOLDER, DEFAULT_PROMPTS, KEYS,
    find_key_index, keys_for_char, sample_drift, wave_rise,
};
use super::{
    ActiveWaveSample, GlowKeyboard, GlowKeyboardPin, LAST_PROBE, orb_image,
    rasterize_composer_glow, rasterize_floor,
};

#[test]
fn iso_de_keyboard_has_79_unique_non_overlapping_keys_inside_board() {
    assert_eq!(KEYS.len(), 79);

    let mut ids = HashSet::new();
    for (i, a) in KEYS.iter().enumerate() {
        assert!(ids.insert(a.id), "duplicate key id {}", a.id);
        assert!(a.x >= 24.0 && a.y >= 24.0, "key {} out of top/left", a.id);
        assert!(
            a.x + a.w <= BOARD_W - 23.9 && a.y + a.h <= BOARD_H - 23.9,
            "key {} out of right/bottom",
            a.id
        );
        for b in &KEYS[i + 1..] {
            let sep_x = a.x + a.w <= b.x + 0.01 || b.x + b.w <= a.x + 0.01;
            let sep_y = a.y + a.h <= b.y + 0.01 || b.y + b.h <= a.y + 0.01;
            assert!(sep_x || sep_y, "keys {} and {} overlap", a.id, b.id);
        }
    }

    let enter = KEYS[find_key_index("Enter").expect("Enter key")];
    assert_eq!(enter.h, 202.0);
    assert_eq!(enter.w, 96.0);
}

#[test]
fn wave_rise_curve_drift_and_rasterizers_work() {
    assert!((wave_rise(0.0).unwrap() - 0.0).abs() < 1e-5);
    assert!((wave_rise(160.0).unwrap() - 1.0).abs() < 1e-4);
    assert!((wave_rise(760.0).unwrap() - 0.5).abs() < 1e-4);
    assert!(wave_rise(1360.0).is_none());

    let (tx0, ty0, sx0, sy0) = sample_drift(0.0, false);
    assert_eq!((tx0, ty0, sx0, sy0), (0.0, 0.0, 1.0, 1.0));

    let sample_wave = [ActiveWaveSample {
        cx_stage: 1100.0,
        rise: 0.85,
    }];
    assert!(rasterize_floor(false, 0.0, &[]).is_some());
    assert!(rasterize_floor(true, 1800.0, &sample_wave).is_some());
    assert!(rasterize_composer_glow(false, 0.0, 0.0).is_some());
    assert!(rasterize_composer_glow(true, 2000.0, 0.7).is_some());
    let _ = orb_image();
}

#[test]
fn key_mapping_covers_every_character_of_default_prompts() {
    for prompt in DEFAULT_PROMPTS {
        for ch in prompt.chars() {
            let mapped = keys_for_char(ch);
            assert!(!mapped.is_empty(), "unmapped char {ch:?} in {prompt:?}");
        }
    }
    // '?' on ISO-DE QWERTZ maps to ShiftLeft + ß
    let qm = keys_for_char('?');
    assert_eq!(qm.len(), 2);
    assert_eq!(KEYS[qm[0]].id, "ShiftLeft");
    assert_eq!(KEYS[qm[1]].id, "ß");
}

#[gpui_kit::test]
fn renders_frozen_11_to_6_stage_and_pinned_typing_state(cx: &mut TestAppContext) {
    cx.update(crate::init);

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(720.)).child(
                GlowKeyboard::new("gk-pin")
                    .w(px(720.))
                    .pin(GlowKeyboardPin {
                        freeze: Some(Duration::ZERO),
                        value: Some("Find a quiet hike".into()),
                        active_keys: vec!["ShiftLeft".into(), "z".into()],
                    }),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("draw");
    let bounds = vcx.update(|w, _| w.find_by_label(DEFAULT_LABEL).bounds());
    assert!((bounds.size.width.as_f32() - 720.0).abs() < 1.5);
    assert!((bounds.size.height.as_f32() - 720.0 * ASPECT_H_OVER_W).abs() < 2.0);

    LAST_PROBE.with(|p| {
        let probe = p.borrow();
        assert_eq!(probe.value, "Find a quiet hike");
        assert_eq!(probe.active_keys, 2);
        assert_eq!(probe.wave_count, 2);
    });
}

#[gpui_kit::test]
fn clicking_keycaps_typing_and_enter_submit_work(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.update(|cx| set_mode(ThemeMode::Dark, cx));

    let submitted: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let submitted_cb = submitted.clone();

    struct Host {
        submitted: Rc<RefCell<Vec<String>>>,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let log = self.submitted.clone();
            div().w(px(720.)).child(
                GlowKeyboard::new("gk-interactive")
                    .w(px(720.))
                    .reduced_motion(true)
                    .on_submit(move |text, _, _| log.borrow_mut().push(text.to_owned())),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host {
        submitted: submitted_cb,
    });
    vcx.update(|w, _| w.activate_window());
    vcx.refresh().expect("draw");

    // Click 'h', 'i', then 'Enter' on the glass keyboard
    for label in ["Key h", "Key i"] {
        let b = vcx.update(|w, _| w.find_by_label(label).bounds());
        vcx.simulate_click(b.center(), Modifiers::none());
        vcx.refresh().expect("after click");
    }
    LAST_PROBE.with(|p| {
        assert_eq!(p.borrow().value, "hi");
        assert!(p.borrow().wave_count >= 2);
    });

    let enter_b = vcx.update(|w, _| w.find_by_label("Key Enter").bounds());
    vcx.simulate_click(enter_b.center(), Modifiers::none());
    vcx.refresh().expect("after enter");
    assert_eq!(submitted.borrow().as_slice(), &["hi"]);
    LAST_PROBE.with(|p| assert_eq!(p.borrow().value, ""));

    // Focus composer and type on physical keyboard + submit with Enter
    let comp_b = vcx.update(|w, _| w.find_by_label(DEFAULT_PLACEHOLDER).bounds());
    vcx.simulate_click(comp_b.center(), Modifiers::none());
    vcx.refresh().expect("focus composer");
    vcx.simulate_keystrokes("g o enter");
    vcx.refresh().expect("after keystrokes");
    assert_eq!(submitted.borrow().as_slice(), &["hi", "go"]);
}
