use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, TestAppContext, Window, div,
    point, px,
};

use super::{
    UsageCategory, UsageDay, UsageLimit, UsageMeter, UsagePeriod, UsageState, classify_state,
    format_category_value, format_num, format_reset_date,
};
use crate::civil::CivilDate;
use crate::init;

#[test]
fn formatting_and_state_classification() {
    assert_eq!(format_num(7420., 0), "7,420");
    assert_eq!(format_num(3.2, 1), "3.2");
    assert_eq!(format_num(0., 0), "0");
    assert_eq!(format_category_value(0.4), "<1");
    assert_eq!(format_category_value(0.), "0");
    assert_eq!(format_category_value(1234.), "1,234");

    assert_eq!(classify_state(0.74, 0.8), UsageState::Ok);
    assert_eq!(classify_state(0.8, 0.8), UsageState::Warn);
    assert_eq!(classify_state(1.0, 0.8), UsageState::Limit);
    assert_eq!(classify_state(1.15, 0.8), UsageState::Limit);

    let d = CivilDate::new(2027, 6, 1).unwrap();
    let base_ms = CivilDate::new(2027, 5, 25).unwrap().days_since_epoch() * 86_400_000 + 43_200_000;
    assert_eq!(format_reset_date(d, base_ms), "Resets in 7\u{a0}days");
    let far_ms = CivilDate::new(2026, 12, 1).unwrap().days_since_epoch() * 86_400_000 + 43_200_000;
    assert_eq!(format_reset_date(d, far_ms), "Resets Jun 1, 2027");
}

struct Harness {
    periods: Rc<RefCell<Vec<String>>>,
    upgrades: Rc<RefCell<Vec<UsageState>>>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let periods = self.periods.clone();
        let upgrades = self.upgrades.clone();
        div().child(
            UsageMeter::new(
                "um-test",
                10_000.,
                vec![
                    UsageCategory::new("Chat", 3980.),
                    UsageCategory::new("Search", 1640.),
                    UsageCategory::new("Image", 1120.),
                    UsageCategory::new("API", 680.),
                ],
            )
            .w(px(460.))
            .title("Acme AI")
            .plan("Pro plan")
            .reset_at(CivilDate::new(2027, 6, 1).unwrap())
            .periods(vec![
                UsagePeriod::new("month", "This month"),
                UsagePeriod::new("7d", "7 days"),
            ])
            .on_period_change(move |id, _, _| periods.borrow_mut().push(id.to_string()))
            .daily(vec![
                UsageDay::new("Oct 1", Some(320.)),
                UsageDay::new("Oct 2", Some(480.)),
                UsageDay::new("Oct 3", None),
            ])
            .limits(vec![
                UsageLimit::new("Seats", 8., Some(10.)),
                UsageLimit::new("Storage", 3.2, Some(5.)).unit("GB"),
                UsageLimit::new("Projects", 12., None),
            ])
            .on_upgrade(move |st, _, _| upgrades.borrow_mut().push(st)),
        )
    }
}

#[gpui_kit::test]
fn period_switch_and_upgrade_button_fire_callbacks(cx: &mut TestAppContext) {
    cx.update(init);
    let periods = Rc::new(RefCell::new(Vec::new()));
    let upgrades = Rc::new(RefCell::new(Vec::new()));
    let (_, cx) = cx.add_window_view({
        let periods = periods.clone();
        let upgrades = upgrades.clone();
        move |_, _| Harness { periods, upgrades }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));

    // "7 days" option is at the right end of the header switch (x ≈ 415, y ≈ 33)
    cx.simulate_click(point(px(415.), px(33.)), Modifiers::default());
    assert_eq!(periods.borrow().as_slice(), &["7d"]);

    // Upgrade button sits in the footer at bottom-right (full height ≈ 468, button center y ≈ 445, x ≈ 415)
    cx.simulate_click(point(px(415.), px(445.)), Modifiers::default());
    assert_eq!(upgrades.borrow().as_slice(), &[UsageState::Ok]);
}
