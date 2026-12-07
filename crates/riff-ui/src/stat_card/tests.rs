use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement, Render, Styled, TestAppContext, Window, div, px,
};

use super::{StatCard, StatCardLayout, format_stat_change, format_stat_value};

#[test]
fn formatters_match_spec() {
    assert_eq!(format_stat_value(1284.0), "1,284");
    assert_eq!(format_stat_value(257_700_000.0), "257.7M");
    assert_eq!(format_stat_value(2_500_000_000.0), "2.5B");
    assert_eq!(format_stat_value(1.24), "1.24");
    assert_eq!(format_stat_change(16.5), "16.5%");
    assert_eq!(format_stat_change(0.45), "0.45%");
    assert_eq!(format_stat_change(124.4), "124%");
}

struct Host {
    clicks: Rc<Cell<usize>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let clicks = self.clicks.clone();
        div().w(px(280.)).p(px(12.)).child(
            StatCard::new("stat-test", "Spend", 2741.0)
                .layout(StatCardLayout::Stacked)
                .change(16.5)
                .change_label("vs last week")
                .on_click(move |_, _| clicks.set(clicks.get() + 1)),
        )
    }
}

#[gpui_kit::test]
fn clicking_card_invokes_callback(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let clicks = Rc::new(Cell::new(0));
    let c_view = clicks.clone();
    let (_, vcx) = cx.add_window_view(move |_, _| Host { clicks: c_view });
    vcx.refresh().expect("draw");

    let card_b = vcx.update(|w, _| w.find_by_label("Spend: 2,741").bounds());
    vcx.simulate_click(card_b.center(), Modifiers::none());
    vcx.refresh().expect("after click");

    assert_eq!(clicks.get(), 1);
}
