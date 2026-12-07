use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Bounds, Context, Element as _, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Render, Role, StatefulInteractiveElement as _, Styled as _,
    TestAppContext, TestSupportExt as _, Window, accesskit, canvas, div, px,
};

use super::style::{MotionTiming, piece_motion, total_duration_ms};
use super::*;
use crate::theme::{ThemeMode, set_mode};

#[test]
fn tokenization_and_motion_curve_match_spec() {
    let (word_lines, word_count) =
        split_lines_and_words("Interfaces that arrive gently.", TextRevealBy::Word);
    assert_eq!(word_lines.len(), 1);
    assert_eq!(word_count, 4);
    assert_eq!(
        word_lines[0]
            .iter()
            .map(|w| (w.word.as_ref(), w.trailing_space))
            .collect::<Vec<_>>(),
        vec![
            ("Interfaces", true),
            ("that", true),
            ("arrive", true),
            ("gently.", false),
        ]
    );

    let (char_lines, char_count) = split_lines_and_words("Hi café", TextRevealBy::Char);
    assert_eq!(char_lines.len(), 1);
    assert_eq!(char_count, 6);
    assert_eq!(char_lines[0][0].pieces.len(), 2);
    assert_eq!(char_lines[0][1].pieces.len(), 4);

    let timing = MotionTiming {
        delay_ms: 100.0,
        stagger_ms: 40.0,
        duration_ms: 700.0,
    };
    assert_eq!(total_duration_ms(4, timing), 920.0);

    // Before start: fully hidden, full rise and max blur (8px light / 6px dark)
    let before_light = piece_motion(0, 0.0, timing, 20.0, false, false);
    assert_eq!(before_light.opacity, 0.0);
    assert!((before_light.rise_px - 7.0).abs() < 1e-4);
    assert!((before_light.blur_px - 8.0).abs() < 1e-4);

    let before_dark = piece_motion(0, 0.0, timing, 20.0, true, false);
    assert!((before_dark.blur_px - 6.0).abs() < 1e-4);

    // Mid-reveal: partial opacity, rise, and blur
    let mid = piece_motion(1, 350.0, timing, 20.0, false, false);
    assert!(mid.opacity > 0.2 && mid.opacity < 0.95);
    assert!(mid.rise_px > 0.2 && mid.rise_px < 6.5);
    assert!(mid.blur_px > 0.2 && mid.blur_px < 7.5);

    // Settled & reduced motion
    let done = piece_motion(1, 900.0, timing, 20.0, false, false);
    assert_eq!(done.opacity, 1.0);
    assert_eq!(done.rise_px, 0.0);
    assert_eq!(done.blur_px, 0.0);

    let reduced = piece_motion(3, 0.0, timing, 20.0, false, true);
    assert_eq!(reduced.opacity, 1.0);
    assert_eq!(reduced.blur_px, 0.0);
}

#[gpui_kit::test]
fn text_reveal_inherits_typography_renders_blur_and_sets_roles(cx: &mut TestAppContext) {
    struct Probe {
        bounds_sm: Rc<Cell<Option<Bounds<Pixels>>>>,
        bounds_lg: Rc<Cell<Option<Bounds<Pixels>>>>,
    }

    impl Render for Probe {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let b_sm = self.bounds_sm.clone();
            let b_lg = self.bounds_lg.clone();
            div()
                .flex()
                .flex_col()
                .items_start()
                .child(
                    div()
                        .id("trv-sm-host")
                        .role(Role::Region)
                        .aria_label("Small reveal")
                        .test_support()
                        .text_size(px(14.))
                        .child(
                            div()
                                .child(
                                    TextReveal::new("Ship with care.")
                                        .freeze_motion_at(Duration::from_millis(2000)),
                                )
                                .on_children_prepainted(move |children, _, _| {
                                    b_sm.set(children.first().copied());
                                }),
                        ),
                )
                .child(
                    div()
                        .id("trv-lg-host")
                        .role(Role::Region)
                        .aria_label("Large reveal")
                        .test_support()
                        .text_size(px(32.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(
                            div()
                                .child(
                                    TextReveal::new("Ship with care.")
                                        .by(TextRevealBy::Char)
                                        .as_element(TextRevealAs::H1)
                                        .stagger_ms(30.0)
                                        .duration_ms(700.0)
                                        .freeze_motion_at(Duration::from_millis(260)),
                                )
                                .on_children_prepainted(move |children, _, _| {
                                    b_lg.set(children.first().copied());
                                }),
                        ),
                )
        }
    }

    cx.update(crate::init);
    let bounds_sm = Rc::new(Cell::new(None));
    let bounds_lg = Rc::new(Cell::new(None));
    let (_, vcx) = cx.add_window_view({
        let bounds_sm = bounds_sm.clone();
        let bounds_lg = bounds_lg.clone();
        move |_, _| Probe {
            bounds_sm,
            bounds_lg,
        }
    });
    vcx.refresh().expect("draw light");

    let sm_host = vcx.update(|w, _| w.find_by_label("Small reveal").bounds());
    let lg_host = vcx.update(|w, _| w.find_by_label("Large reveal").bounds());
    assert!(lg_host.size.width > sm_host.size.width);

    let sm = bounds_sm.get().expect("sm painted");
    let lg = bounds_lg.get().expect("lg painted");
    assert!(lg.size.width > sm.size.width);
    assert!(lg.size.height > sm.size.height);

    // Verify dark mode + semantic roles (H1/H2/H3 -> Heading, P -> Paragraph, Span -> Label)
    vcx.update(|_, cx| set_mode(ThemeMode::Dark, cx));
    struct A11yProbe(Rc<Cell<bool>>);
    impl Render for A11yProbe {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let verified = self.0.clone();
            canvas(
                move |_, window, cx| {
                    let h2 = TextReveal::new("Headline")
                        .as_element(TextRevealAs::H2)
                        .render(window, cx)
                        .into_element();
                    assert_eq!(h2.a11y_role(), Some(accesskit::Role::Heading));
                    let mut node = accesskit::Node::new(accesskit::Role::Heading);
                    h2.write_a11y_info(&mut node);
                    assert_eq!(node.label(), Some("Headline"));

                    let p = TextReveal::new("Paragraph")
                        .as_element(TextRevealAs::P)
                        .render(window, cx)
                        .into_element();
                    assert_eq!(p.a11y_role(), Some(accesskit::Role::Paragraph));

                    let span = TextReveal::new("Inline")
                        .as_element(TextRevealAs::Span)
                        .render(window, cx)
                        .into_element();
                    assert_eq!(span.a11y_role(), Some(accesskit::Role::Label));

                    verified.set(true);
                },
                |_, _, _, _| {},
            )
        }
    }

    let verified = Rc::new(Cell::new(false));
    let (_, a11y_vcx) = cx.add_window_view({
        let verified = verified.clone();
        move |_, _| A11yProbe(verified)
    });
    a11y_vcx.refresh().expect("draw a11y");
    assert!(verified.get());
}
