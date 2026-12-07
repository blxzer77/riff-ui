use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};

use super::*;

#[test]
fn invoice_totals_and_formatting_match_spec() {
    let lines = default_invoice_lines();
    let (sub, tax, total) = compute_invoice_totals(&lines);
    assert!((sub - 9466.40).abs() < 1e-6);
    assert!((tax - 1893.28).abs() < 1e-6);
    assert!((total - 11359.68).abs() < 1e-6);

    assert_eq!(format_money(9466.40, "$"), "$9,466.40");
    assert_eq!(format_money(-11359.68, "$"), "-$11,359.68");
    assert_eq!(format_applied_total(-11359.68, "$"), "-$11,359.68 USD");
    assert_eq!(format_applied_total(-11359.68, "£"), "-£11,359.68");
    assert_eq!(format_applied_total(-250.0, "EUR"), "-€250.00 EUR");
    assert_eq!(format_rate(1250.0, "$"), "$1,250.00");
    assert_eq!(format_rate(0.42, "$"), "$0.42");
    assert_eq!(format_rate(0.0025, "$"), "$0.0025");
    assert_eq!(format_qty(18420.0), "18,420");
    assert_eq!(format_tax(0.2), "20%");
    assert_eq!(format_money(f64::NAN, "$"), "—");
    assert_eq!(format_qty(f64::INFINITY), "—");
    assert_eq!(format_tax(f64::NAN), "—");

    assert_eq!(clamp_credit_amount(900.0, 480.0), 480.0);
    assert_eq!(clamp_credit_amount(-50.0, 480.0), 0.0);
    assert_eq!(clamp_credit_amount(-300.0, -200.0), -200.0);
    assert_eq!(clamp_credit_amount(50.0, -200.0), 0.0);

    let logo = style::rasterize_conic_logo(2.0);
    assert_eq!(logo.frame_count(), 1);
}

#[gpui_kit::test]
fn switching_views_toggling_lines_and_issuing_credit_note(cx: &mut gpui_kit::TestAppContext) {
    type IssuedLog = Rc<RefCell<Option<(Vec<IssuedCreditLine>, f64)>>>;

    cx.update(crate::init);
    let issued_log: IssuedLog = Rc::new(RefCell::new(None));
    let log_cb = issued_log.clone();

    struct Host {
        log: IssuedLog,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let log = self.log.clone();
            div()
                .w(px(760.))
                .child(
                    InvoiceCreditNote::new("iv-test").on_issue(move |lines, total, _, _| {
                        *log.borrow_mut() = Some((lines.to_vec(), total));
                    }),
                )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host { log: log_cb });
    vcx.refresh().expect("initial draw");

    // Click "Credit invoice" to open the Credit note view
    let credit_btn = vcx.update(|w, _| w.find_by_label("Credit invoice").bounds());
    vcx.simulate_click(credit_btn.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("credit view");

    // Uncheck "Extra seats" ($480 + $96 tax = $576 removed)
    let seats_chk = vcx.update(|w, _| w.find_by_label("Credit Extra seats").bounds());
    vcx.simulate_click(seats_chk.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after uncheck");

    // Issue the credit note
    let issue_btn = vcx.update(|w, _| w.find_by_label("Issue credit note").bounds());
    vcx.simulate_click(issue_btn.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after issue");

    {
        let guard = issued_log.borrow();
        let (lines, total) = guard.as_ref().expect("on_issue fired");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].id.as_ref(), "plan");
        assert_eq!(lines[1].id.as_ref(), "api");
        assert!((total - 10783.68).abs() < 1e-4, "got {total}");
    }

    // "Edit credit note" button replaces primary issue button
    assert!(!vcx.update(|w, _| w.find_all_by_label("Edit credit note").is_empty()));

    // Clicking related invoice ref navigates back to Invoice view
    let rel_ref = vcx.update(|w, _| w.find_by_label("Related invoice INV-2041").bounds());
    vcx.simulate_click(rel_ref.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("back to invoice");
    assert!(!vcx.update(|w, _| w.find_all_by_label("Credit invoice").is_empty()));
}
