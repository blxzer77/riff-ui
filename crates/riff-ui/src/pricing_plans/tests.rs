use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};

use super::*;

#[test]
fn formats_currency_symbols_iso_codes_and_custom_prices() {
    assert_eq!(format_price(Some(24.0), "$"), ("$24".into(), true));
    assert_eq!(format_price(Some(1299.0), "$"), ("$1,299".into(), true));
    assert_eq!(format_price(Some(79.0), "EUR"), ("€79".into(), true));
    assert_eq!(format_price(Some(49.5), "GBP"), ("£49.50".into(), true));
    assert_eq!(format_price(Some(100.0), "SEK"), ("SEK 100".into(), true));
    assert_eq!(format_price(None, "$"), ("Custom".into(), false));
    assert_eq!(format_price(Some(f64::NAN), "$"), ("Custom".into(), false));
}

#[test]
fn computes_responsive_plan_columns_and_max_widths() {
    assert_eq!(plan_columns(1, false), 1);
    assert_eq!(plan_columns(2, false), 2);
    assert_eq!(plan_columns(3, false), 3);
    assert_eq!(plan_columns(4, false), 2);
    assert_eq!(plan_columns(3, true), 1);
    assert!((grid_max_width(3, false).as_f32() - 1152.0).abs() < 0.01);
    assert_eq!(grid_max_width(1, true), px(420.));
}

#[gpui_kit::test]
fn billing_switch_details_toggle_and_cta_work(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    let picked: Rc<RefCell<Vec<(String, BillingCycle)>>> = Rc::new(RefCell::new(Vec::new()));

    struct Host {
        picked: Rc<RefCell<Vec<(String, BillingCycle)>>>,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let p = self.picked.clone();
            div()
                .w(px(1040.))
                .child(
                    PricingPlans::new("pp-test").on_select(move |plan, cycle, _, _| {
                        p.borrow_mut().push((plan.id.to_string(), cycle));
                    }),
                )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host {
        picked: picked.clone(),
    });
    vcx.refresh().expect("initial draw");

    // 1. Switch billing from Yearly to Monthly
    let monthly_b = vcx.update(|w, _| w.find_by_label("Monthly").bounds());
    vcx.simulate_click(monthly_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after switch monthly");

    // 2. Click Growth plan CTA -> fires with Monthly billing
    let cta_b = vcx.update(|w, _| w.find_by_label("Growth — Start free trial").bounds());
    vcx.simulate_click(cta_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after cta");
    assert_eq!(
        *picked.borrow(),
        vec![("growth".to_owned(), BillingCycle::Monthly)]
    );

    // 3. Toggle Hide details on Starter -> updates all cards together
    let hide_b = vcx.update(|w, _| w.find_by_label("Hide details for Starter").bounds());
    vcx.simulate_click(hide_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after collapse");
    assert!(!vcx.update(|w, _| w.find_all_by_label("Show details for Scale").is_empty()));

    // 4. Re-open via Scale card -> restores details on all cards
    let show_b = vcx.update(|w, _| w.find_by_label("Show details for Scale").bounds());
    vcx.simulate_click(show_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after expand");
    assert!(!vcx.update(|w, _| w.find_all_by_label("Hide details for Starter").is_empty()));
}
