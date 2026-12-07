use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, MouseButton, ParentElement, Render, Styled, TestAppContext,
    Window, div, px,
};

use super::{
    TrendChart, TrendChartVariant, TrendSeries, format_trend_compact, nice_ceil, nice_zoom_range,
};

#[test]
fn format_and_scales_match_spec() {
    assert_eq!(format_trend_compact(412.0), "412");
    assert_eq!(format_trend_compact(1250.0), "1.3k");
    assert_eq!(format_trend_compact(24_000.0), "24k");
    assert_eq!(format_trend_compact(1_500_000.0), "1.5M");
    assert_eq!(format_trend_compact(0.042), "0.042");
    assert_eq!(nice_ceil(540.0), 600.0);
    assert_eq!(nice_ceil(0.0), 1.0);
    let (lo, hi) = nice_zoom_range(1.24, 1.42);
    assert!(lo <= 1.24 && hi >= 1.42);
}

struct Host {
    picked: Rc<Cell<Option<usize>>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let picked = self.picked.clone();
        div().w(px(420.)).p(px(12.)).child(
            TrendChart::new("tr-test")
                .variant(TrendChartVariant::Area)
                .labels(["Mon", "Tue", "Wed", "Thu", "Fri"])
                .series([
                    TrendSeries::new("Current", [100., 140., 120., 180., 160.]),
                    TrendSeries::new("Previous", [90., 110., 105., 130., 125.]).previous(true),
                ])
                .on_index_change(move |idx, _, _| picked.set(idx)),
        )
    }
}

#[gpui_kit::test]
fn click_scrubs_index_and_fires_callback(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let picked = Rc::new(Cell::new(None));
    let p_view = picked.clone();
    let (_, vcx) = cx.add_window_view(move |_, _| Host { picked: p_view });
    vcx.refresh().expect("draw");

    let plot_b = vcx.update(|w, _| {
        w.find_by_label("Chart – use the arrow keys to read the values")
            .bounds()
    });
    vcx.simulate_mouse_down(plot_b.center(), MouseButton::Left, Modifiers::none());
    vcx.refresh().expect("after click");

    assert_eq!(picked.get(), Some(2));
}
