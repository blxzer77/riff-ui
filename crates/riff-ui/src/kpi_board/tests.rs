use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement, Render, Styled, TestAppContext, Window, div, px,
};

use super::{
    KpiAction, KpiBoard, KpiBoardData, KpiFocus, KpiOption, KpiOverview, KpiStatItem, KpiStatKind,
    format_kb_count, format_kb_money, singularize_unit,
};

#[test]
fn formatters_and_singularize_match_spec() {
    assert_eq!(format_kb_count(47_310.0), "47,310");
    assert_eq!(format_kb_money(5240.5), "$5,240.50");
    assert_eq!(format_kb_money(12_400.0), "$12,400");
    assert_eq!(singularize_unit("licenses"), "license");
    assert_eq!(singularize_unit("status"), "status");
}

struct Host {
    picked_range: Rc<RefCell<Vec<String>>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let log = self.picked_range.clone();
        let make_data = |scale: f64| KpiBoardData {
            stats: vec![KpiStatItem::new(
                "rev",
                "Total revenue",
                KpiStatKind::Money,
                ["D1", "D2", "D3"],
                [100. * scale, 120. * scale, 140. * scale],
                300. * scale,
            )],
            overview: KpiOverview::new(
                "Sales overview",
                ["D1", "D2", "D3"],
                [80. * scale, 90. * scale, 110. * scale],
                [70. * scale, 75. * scale, 85. * scale],
            ),
            focus: KpiFocus::new(
                "Pro license",
                "Licenses sold",
                ["D1", "D2", "D3"],
                [10. * scale, 12. * scale, 15. * scale],
                30. * scale,
            )
            .unit("licenses"),
        };

        div().w(px(920.)).p(px(12.)).child(
            KpiBoard::new("kb-test")
                .title("Dashboard")
                .ranges([
                    KpiOption::new("7d", "Last 7 days"),
                    KpiOption::new("30d", "Last 30 days"),
                ])
                .default_range("30d")
                .range_data("7d", make_data(1.0))
                .range_data("30d", make_data(3.0))
                .on_range_change(move |id, _, _| log.borrow_mut().push(id.to_owned()))
                .action(KpiAction::new("See full analytics", |_, _| {})),
        )
    }
}

#[gpui_kit::test]
fn range_picker_opens_and_switches_range(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let log = Rc::new(RefCell::new(Vec::new()));
    let l = log.clone();
    let (_, vcx) = cx.add_window_view(move |_, _| Host { picked_range: l });
    vcx.refresh().expect("draw");

    let pick_b = vcx.update(|w, _| w.find_by_label("Date range: Last 30 days").bounds());
    vcx.simulate_click(pick_b.center(), Modifiers::none());
    vcx.refresh().expect("menu open");

    let opt_b = vcx.update(|w, _| w.find_by_label("Last 7 days").bounds());
    vcx.simulate_click(opt_b.center(), Modifiers::none());
    vcx.refresh().expect("after pick");

    assert_eq!(log.borrow().as_slice(), &["7d".to_owned()]);
}
