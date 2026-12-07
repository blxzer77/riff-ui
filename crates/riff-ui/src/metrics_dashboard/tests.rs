use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement, Render, Styled, TestAppContext, Window, div, px,
};

use super::{
    MetricsDashboard, MetricsMetric, MetricsRange, format_md_axis, format_md_card_value,
    format_md_value,
};

#[test]
fn formatters_match_spec() {
    assert_eq!(
        format_md_value(MetricsMetric::Revenue, 48_850.0, "USD"),
        "$48,850"
    );
    assert_eq!(format_md_value(MetricsMetric::Aov, 61.4, "USD"), "$61.40");
    assert_eq!(format_md_value(MetricsMetric::Refunds, 2.34, "USD"), "2.3%");
    assert_eq!(
        format_md_card_value(MetricsMetric::Revenue, 1_450_000.0, "USD"),
        "$1.45M"
    );
    assert_eq!(format_md_axis(MetricsMetric::Revenue, 8000.0, "USD"), "$8K");
    assert_eq!(format_md_axis(MetricsMetric::Refunds, 2.5, "USD"), "2.5%");
}

struct Host {
    exports: Rc<RefCell<Vec<(MetricsRange, MetricsMetric)>>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let log = self.exports.clone();
        div().w(px(880.)).p(px(12.)).child(
            MetricsDashboard::new("md-test")
                .default_range(MetricsRange::Week)
                .on_export(move |r, m, _, _| log.borrow_mut().push((r, m))),
        )
    }
}

#[gpui_kit::test]
fn range_metric_compare_and_export_interactions_work(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let log = Rc::new(RefCell::new(Vec::new()));
    let l = log.clone();
    let (_, vcx) = cx.add_window_view(move |_, _| Host { exports: l });
    vcx.refresh().expect("draw");

    // Switch range to Month
    let month_b = vcx.update(|w, _| w.find_by_label("Month").bounds());
    vcx.simulate_click(month_b.center(), Modifiers::none());
    vcx.refresh().expect("range switched");

    // Toggle bar chart + compare switch
    let bar_b = vcx.update(|w, _| w.find_by_label("Bar chart").bounds());
    vcx.simulate_click(bar_b.center(), Modifiers::none());
    vcx.refresh().expect("bars toggled");

    let cmp_b = vcx.update(|w, _| w.find_by_label("Compare to previous period").bounds());
    vcx.simulate_click(cmp_b.center(), Modifiers::none());
    vcx.refresh().expect("compare toggled");

    // Click Export and verify callback receives updated range
    let exp_b = vcx.update(|w, _| w.find_by_label("Export").bounds());
    vcx.simulate_click(exp_b.center(), Modifiers::none());
    vcx.refresh().expect("exported");

    assert_eq!(
        log.borrow().as_slice(),
        &[(MetricsRange::Month, MetricsMetric::Revenue)]
    );
    let done_b = vcx.update(|w, _| w.find_by_label("Exported").bounds());
    assert!(done_b.size.width > px(0.));
}
