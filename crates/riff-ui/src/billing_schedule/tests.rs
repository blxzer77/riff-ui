use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};

use super::*;

#[test]
fn totals_dates_and_money_formatting_match_spec() {
    assert_eq!(format_money_bs(4999.0, "$"), "$4,999.00");
    assert_eq!(format_money_bs(0.002, "$"), "<$0.01");
    assert_eq!(
        compute_end_label("2026-01-01", BillingDuration::Milestone),
        "Milestone"
    );
    assert_eq!(
        compute_end_label("2026-01-01", BillingDuration::ThreeMonths),
        "31 Mar 2026"
    );

    let lines = vec![
        ScheduleLine::product(
            "p1",
            "Set-up",
            BillingRepeat::Once,
            5000.0,
            BillingTiming::Advance,
        ),
        ScheduleLine::product(
            "p2",
            "Licence",
            BillingRepeat::Monthly,
            1000.0,
            BillingTiming::Arrears,
        ),
        ScheduleLine::discount("d1", "Discount", 10.0),
        ScheduleLine::minimum("m1", "Minimum commitment", 10_000.0),
    ];
    // 3 months: setup 5000 + 3*1000 = 8000; -10% = 7200 < 10000 minimum -> minimum applies
    // First invoice: advance only = 5000 * 0.9 = 4500
    let (first, phase, min_on) = compute_totals(&lines, BillingDuration::ThreeMonths);
    assert!((first - 4500.0).abs() < 1e-6);
    assert!((phase - 10_000.0).abs() < 1e-6);
    assert!(min_on);
}

#[gpui_kit::test]
fn adding_discount_minimum_and_switching_duration_updates_schedule(
    cx: &mut gpui_kit::TestAppContext,
) {
    cx.update(crate::init);
    let last: Rc<RefCell<Option<BillingScheduleSnapshot>>> = Rc::new(RefCell::new(None));
    let last_cb = last.clone();

    struct Host {
        last: Rc<RefCell<Option<BillingScheduleSnapshot>>>,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let l = self.last.clone();
            div().w(px(560.)).child(
                BillingSchedule::new("bs-test")
                    .on_change(move |snap, _, _| *l.borrow_mut() = Some(snap.clone())),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host { last: last_cb });
    vcx.refresh().expect("draw");

    // Add discount
    let disc_b = vcx.update(|w, _| w.find_by_label("Add discount").bounds());
    vcx.simulate_click(disc_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after discount");
    assert_eq!(last.borrow().as_ref().unwrap().lines.len(), 2);

    // Switch duration to 3 months
    let dur_b = vcx.update(|w, _| w.find_by_label("Duration Milestone").bounds());
    vcx.simulate_click(dur_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("menu open");

    let opt_b = vcx.update(|w, _| w.find_by_label("3 months").bounds());
    vcx.simulate_click(opt_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after 3m");
    assert_eq!(
        last.borrow().as_ref().unwrap().duration,
        BillingDuration::ThreeMonths
    );
}
