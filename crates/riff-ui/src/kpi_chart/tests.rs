use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div, px, rgb, test::TestQueryExt as _,
};

use super::{KpiChart, KpiSeries, format_kpi_compact, nice_ceil};

#[test]
fn nice_ceil_and_compact_format_match_spec() {
    assert_eq!(nice_ceil(5900.0), 6000.0);
    assert_eq!(nice_ceil(0.0), 2.0);
    assert_eq!(format_kpi_compact(1200.0), "1.2k");
    assert_eq!(format_kpi_compact(15000.0), "15k");
    assert_eq!(format_kpi_compact(2_400_000.0), "2.4M");
    assert_eq!(format_kpi_compact(42.0), "42");
}

struct Host;

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(480.)).p(px(16.)).child(
            KpiChart::new("kpi-test", "Revenue", "$96.4k")
                .delta(7900.0)
                .labels(["Mar 3", "Mar 4", "Mar 5", "Mar 6"])
                .series([
                    KpiSeries::new(
                        "Organic",
                        rgb(0x4fb0fe).into(),
                        [4200., 4700., 3900., 5900.],
                    ),
                    KpiSeries::new("Paid", rgb(0xee3e9e).into(), [3600., 3300., 4400., 4200.]),
                ])
                .footer("Top channels"),
        )
    }
}

#[gpui_kit::test]
fn pointer_click_scrubs_active_index(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("draw");

    let plot_b = vcx.update(|w, _| w.find_by_label("Revenue chart").bounds());
    vcx.simulate_click(plot_b.center(), Modifiers::none());
    vcx.refresh().expect("after scrub");
}
