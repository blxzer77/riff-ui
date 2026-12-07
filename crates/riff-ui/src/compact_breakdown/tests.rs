use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div, px, test::TestQueryExt as _,
};

use super::{
    BreakdownItem, BreakdownPeriod, CompactBreakdown, format_delta_pct, format_share,
    format_whole_number,
};

#[test]
fn formatters_match_spec() {
    assert_eq!(format_whole_number(16900.0), "16,900");
    assert_eq!(format_share(0.4), "<1%");
    assert_eq!(format_share(99.6), ">99%");
    assert_eq!(format_share(35.4), "35%");
    assert_eq!(format_delta_pct(12.4), "12.4%");
    assert_eq!(format_delta_pct(-3.0), "3%");
}

struct Host {
    picked: Rc<RefCell<Vec<String>>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let log = self.picked.clone();
        div().w(px(380.)).p(px(16.)).child(
            CompactBreakdown::new(
                "cb-test",
                [
                    BreakdownItem::new("Direct", 4820.0),
                    BreakdownItem::new("Organic", 3910.0),
                    BreakdownItem::new("Social", 1680.0),
                ],
            )
            .title("Revenue by channel")
            .periods([
                BreakdownPeriod::new("7d", "7d"),
                BreakdownPeriod::new("30d", "30d"),
            ])
            .delta(12.4)
            .on_period_change(move |id, _, _| log.borrow_mut().push(id.to_string())),
        )
    }
}

#[gpui_kit::test]
fn period_switch_fires_callback(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let picked = Rc::new(RefCell::new(Vec::new()));
    let p = picked.clone();

    let (_, vcx) = cx.add_window_view(move |_, _| Host { picked: p });
    vcx.refresh().expect("draw");

    let b30 = vcx.update(|w, _| w.find_by_label("30d").bounds());
    vcx.simulate_click(b30.center(), Modifiers::none());
    vcx.refresh().expect("after switch");
    assert_eq!(picked.borrow().as_slice(), &["30d".to_owned()]);
}
