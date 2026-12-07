use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement, Render, Styled, TestAppContext, Window, div, px,
};

use super::{
    ModelUsage, UsageAmounts, UsageCompany, UsageMetric, UsageModel, format_metric_value,
    format_share_pct, nice_ceil_mu,
};

#[test]
fn formatters_and_ceiling_match_spec() {
    assert_eq!(
        format_metric_value(4_060_000.0, UsageMetric::Tokens, false),
        "4.06M"
    );
    assert_eq!(
        format_metric_value(54.2, UsageMetric::Cost, false),
        "$54.20"
    );
    assert_eq!(
        format_metric_value(1250.0, UsageMetric::Cost, false),
        "$1,250"
    );
    assert_eq!(
        format_metric_value(2810.0, UsageMetric::Requests, false),
        "2,810"
    );
    assert_eq!(format_share_pct(1.0, 400.0), "<1%");
    assert_eq!(format_share_pct(25.0, 100.0), "25%");
    assert_eq!(nice_ceil_mu(4_060_000.0), 5_000_000.0);
}

struct Host;

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(520.)).p(px(12.)).child(
            ModelUsage::new("mu-test")
                .companies([UsageCompany::new(
                    "anthropic",
                    "Anthropic",
                    [UsageModel::new(
                        "sonnet",
                        "Claude Sonnet",
                        UsageAmounts::new(2_000_000., 6.0, 800.),
                    )
                    .task("code", UsageAmounts::new(1_200_000., 3.6, 480.))
                    .task("search", UsageAmounts::new(800_000., 2.4, 320.))],
                )])
                .previous(UsageAmounts::new(1_500_000., 5.0, 600.)),
        )
    }
}

#[gpui_kit::test]
fn renders_and_switches_metric_tabs(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("draw");

    let cost_b = vcx.update(|w, _| w.find_by_label("Cost").bounds());
    vcx.simulate_click(cost_b.center(), Modifiers::none());
    vcx.refresh().expect("after switching to Cost");

    let bar_b = vcx.update(|w, _| w.find_by_label("Anthropic: $6.00").bounds());
    assert!(bar_b.size.height > px(0.));
}
