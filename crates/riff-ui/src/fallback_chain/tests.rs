use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div, px,
};

use super::*;

#[test]
fn format_time_matches_spec() {
    assert_eq!(format_time(0.0), "0ms");
    assert_eq!(format_time(324.0), "320ms");
    assert_eq!(format_time(986.0), "990ms");
    assert_eq!(format_time(1840.0), "1.8s");
    assert_eq!(format_time(65_000.0), "1m 05s");
    assert_eq!(format_time(3_660_000.0), "1h 01m");
}

#[test]
fn format_cost_matches_spec() {
    assert_eq!(format_cost(0.0), "$0");
    assert_eq!(format_cost(0.00004), "<$0.0001");
    assert_eq!(format_cost(0.0042), "$0.0042");
    assert_eq!(format_cost(0.125), "$0.125");
    assert_eq!(format_cost(2.5), "$2.50");
}

#[gpui_kit::test]
fn retry_button_fires_and_hover_opens_popover(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let retried = Rc::new(Cell::new(0usize));

    struct Host {
        retried: Rc<Cell<usize>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let retried = self.retried.clone();
            div().w(px(748.)).p(px(12.)).child(
                FallbackChain::new(
                    "fbk-test",
                    [
                        FallbackAttempt::new("a1", "Claude Sonnet 4.5", FallbackStatus::Failed)
                            .provider("Anthropic")
                            .duration(3200)
                            .reason("Rate limit (429)"),
                        FallbackAttempt::new("a2", "GPT-5", FallbackStatus::Failed)
                            .provider("OpenAI")
                            .duration(10_000)
                            .reason("Gateway timeout"),
                    ],
                )
                .title("Support reply")
                .route("/v1/chat")
                .w(px(748.))
                .pin(FallbackChainPin {
                    freeze: Some(Duration::from_millis(200)),
                    ..Default::default()
                })
                .on_retry(move |_, _| {
                    retried.set(retried.get() + 1);
                }),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host {
        retried: retried.clone(),
    });
    vcx.refresh().expect("initial draw");

    // 1. Click Retry button when all models failed
    let retry_b = vcx.update(|w, _| w.find_by_label("Retry").bounds());
    vcx.simulate_click(retry_b.center(), Modifiers::none());
    vcx.refresh().expect("after retry click");
    assert_eq!(retried.get(), 1);

    // 2. Hover the first model row to verify popover opens
    let model_b = vcx.update(|w, _| w.find_by_label("Claude Sonnet 4.5").bounds());
    vcx.simulate_mouse_move(model_b.center(), None, Modifiers::none());
    vcx.refresh().expect("after hover");
    assert!(!vcx.update(|w, _| w.find_all_by_label("Claude Sonnet 4.5 details").is_empty()));
}
