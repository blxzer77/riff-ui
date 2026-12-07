use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
};

use super::style::{breathe_state, shimmer_factor};
use super::{CalendarCardSlot, DEFAULT_LABEL, EmptyCalendar, EmptyCalendarPin, hit_test_card};

#[test]
fn shimmer_and_breathe_curves_match_spec() {
    assert!((shimmer_factor(0.0) - 0.0).abs() < 1e-4);
    assert!((shimmer_factor(1200.0) - 1.0).abs() < 1e-4);
    assert!((shimmer_factor(2400.0) - 0.0).abs() < 1e-4);

    let (op0, sc0) = breathe_state(0.0);
    assert!((op0 - 0.85).abs() < 1e-4);
    assert!((sc0 - 1.0).abs() < 1e-4);

    let (op_mid, sc_mid) = breathe_state(2500.0);
    assert!((op_mid - 1.0).abs() < 1e-4);
    assert!((sc_mid - 1.06).abs() < 1e-4);
}

#[test]
fn hit_tests_front_and_back_cards_in_viewbox_space() {
    // Center of viewBox (160, 120) always hits the front card
    assert_eq!(
        hit_test_card(160.0, 120.0, [0.0; 3]),
        Some(CalendarCardSlot::Front)
    );
    // Far left peeking edge hits the left back card
    assert_eq!(
        hit_test_card(48.0, 120.0, [0.0; 3]),
        Some(CalendarCardSlot::Left)
    );
    // Far right peeking edge hits the right back card
    assert_eq!(
        hit_test_card(272.0, 120.0, [0.0; 3]),
        Some(CalendarCardSlot::Right)
    );
    // Outside all cards returns None
    assert_eq!(hit_test_card(5.0, 5.0, [0.0; 3]), None);
}

#[gpui_kit::test]
fn renders_resting_and_hovered_states_with_accessible_label(cx: &mut TestAppContext) {
    cx.update(crate::init);

    struct Host {
        hovered: bool,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(360.))
                .child(EmptyCalendar::new("ec-test").pin(EmptyCalendarPin {
                    freeze: Some(Duration::from_millis(800)),
                    hover_left: self.hovered,
                    hover_right: self.hovered,
                    hover_front: self.hovered,
                }))
        }
    }

    let (view, vcx) = cx.add_window_view(|_, _| Host { hovered: false });
    vcx.refresh().expect("resting draw");
    let bounds = vcx.update(|w, _| w.find_by_label(DEFAULT_LABEL).bounds());
    assert!(bounds.size.width > px(300.));
    assert!((bounds.size.height.as_f32() - 240.0).abs() < 2.0);

    view.update(vcx, |h, cx| {
        h.hovered = true;
        cx.notify();
    });
    vcx.refresh().expect("hovered draw");
}
