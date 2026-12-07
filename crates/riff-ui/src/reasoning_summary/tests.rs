use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div, px,
};

use super::*;

#[test]
fn format_reason_time_matches_spec() {
    assert_eq!(format_reason_time(400), "0.4s");
    assert_eq!(format_reason_time(4200), "4.2s");
    assert_eq!(format_reason_time(9900), "9.9s");
    assert_eq!(format_reason_time(14_400), "14s");
    assert_eq!(format_reason_time(65_000), "1m 05s");
    assert_eq!(format_reason_time(3_660_000), "1h 01m");
}

#[test]
fn pixel_mark_is_deterministic_and_symmetric() {
    let a = pixel_mark("checkout-fix");
    let b = pixel_mark("checkout-fix");
    assert_eq!(a, b);
    for row in 0..3 {
        assert_eq!(a[row * 3], a[row * 3 + 2]);
    }
    assert!(a.iter().filter(|&&on| on).count() >= 3);
}

#[gpui_kit::test]
fn toggles_model_drawer_sources_drawer_and_steps_drawer(cx: &mut TestAppContext) {
    cx.update(crate::init);

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(420.)).p(px(12.)).child(
                ReasoningSummary::new(
                    "rs-test",
                    [
                        ReasonStep::new("st1", "search", "Search billing docs")
                            .model("sonnet")
                            .ms(2200),
                        ReasonStep::new("st2", "code", "Draft retry patch")
                            .model("sonnet")
                            .ms(5400),
                        ReasonStep::new("st3", "test", "Verify unit tests")
                            .model("mini")
                            .ms(3100),
                    ],
                )
                .models([
                    ReasonModel::new("sonnet", "Claude Sonnet 4.5", "Synthesis")
                        .provider("Anthropic")
                        .effort(ReasonEffort::High)
                        .tokens(ReasonTokens::new(4200, 1800))
                        .cost(0.09)
                        .note("Used extended thinking"),
                    ReasonModel::new("mini", "GPT-5 mini", "Verification")
                        .provider("OpenAI")
                        .effort(ReasonEffort::Low),
                ])
                .sources([
                    ReasonSource::new("s1", "Stripe docs").detail("retries"),
                    ReasonSource::new("s2", "Runbook").detail("checkout"),
                ])
                .source_count(5)
                .agent(ReasonAgent::new("checkout-fix"))
                .pin(ReasoningSummaryPin {
                    freeze: Some(Duration::from_millis(300)),
                    ..Default::default()
                }),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("initial draw");

    // 1. Click model row to open its detail drawer
    assert!(vcx.update(|w, _| w.find_all_by_label("Claude Sonnet 4.5 details").is_empty()));
    let mod_b = vcx.update(|w, _| w.find_by_label("Claude Sonnet 4.5").bounds());
    vcx.simulate_click(mod_b.center(), Modifiers::none());
    vcx.refresh().expect("after model click");
    assert!(!vcx.update(|w, _| w.find_all_by_label("Claude Sonnet 4.5 details").is_empty()));

    // 2. Click "Searched 5 sources" to open sources drawer
    let src_b = vcx.update(|w, _| w.find_by_label("Searched 5 sources").bounds());
    vcx.simulate_click(src_b.center(), Modifiers::none());
    vcx.refresh().expect("after sources click");
    assert!(!vcx.update(|w, _| w.find_all_by_label("Sources list").is_empty()));

    // 3. Click "Toggle steps" to open steps drawer
    let steps_b = vcx.update(|w, _| w.find_by_label("Toggle steps").bounds());
    vcx.simulate_click(steps_b.center(), Modifiers::none());
    vcx.refresh().expect("after steps click");
    assert!(!vcx.update(|w, _| w.find_all_by_label("Reasoning steps").is_empty()));
}
