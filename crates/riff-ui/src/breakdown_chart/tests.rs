use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement, Render, Styled, TestAppContext, Window, div, px,
};

use super::{
    BreakdownChart, BreakdownDimension, BreakdownMeasure, BreakdownRecord, format_bc_tick,
    format_bc_value, nice_ceil_5,
};

#[test]
fn scale_and_formatters_match_spec() {
    assert_eq!(nice_ceil_5(0.0), 5.0);
    assert_eq!(nice_ceil_5(6.0), 10.0);
    assert_eq!(nice_ceil_5(21.0), 25.0);
    assert_eq!(format_bc_value(0.02), "<0.1");
    assert_eq!(format_bc_value(1234.5), "1,234.5");
    assert_eq!(format_bc_tick(1500.0), "1.5K");
}

struct Host;

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(520.)).p(px(12.)).child(
            BreakdownChart::new("bc-test")
                .title("Sprint")
                .dimensions([
                    BreakdownDimension::new("status", "Status", ["Todo", "Done"]),
                    BreakdownDimension::new("priority", "Priority", ["High", "Low"]),
                ])
                .measures([BreakdownMeasure::count("count", "Tasks", "tasks")])
                .records([
                    BreakdownRecord::new()
                        .dim("status", "Todo")
                        .dim("priority", "High"),
                    BreakdownRecord::new()
                        .dim("status", "Todo")
                        .dim("priority", "Low"),
                    BreakdownRecord::new()
                        .dim("status", "Done")
                        .dim("priority", "High"),
                ]),
        )
    }
}

#[gpui_kit::test]
fn legend_chip_toggles_hidden_and_shows_reset(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("draw");

    let chip_b = vcx.update(|w, _| w.find_by_label("High").bounds());
    vcx.simulate_click(chip_b.center(), Modifiers::none());
    vcx.refresh().expect("after hiding High");

    let reset_b = vcx.update(|w, _| w.find_by_label("Show all").bounds());
    vcx.simulate_click(reset_b.center(), Modifiers::none());
    vcx.refresh().expect("after Show all");

    let todo_b = vcx.update(|w, _| w.find_by_label("Todo: 2 tasks").bounds());
    assert!(todo_b.size.height > px(0.));
}
