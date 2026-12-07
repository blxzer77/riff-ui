use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString, Styled as _,
    TestAppContext, Window, div, px,
};

use super::{
    Attempt, AttemptIcon, AttemptStatus, ParallelAttempts, ParallelAttemptsPin, brand_icon_image,
    format_cost, format_duration, name_initial, resolve_best_id,
};

#[test]
fn cost_and_duration_formatters_match_spec() {
    assert_eq!(format_cost(0.0), "$0");
    assert_eq!(format_cost(-0.0), "$0");
    assert_eq!(format_cost(-0.5), "-$0.50");
    assert_eq!(format_cost(0.0004), "<$0.001");
    assert_eq!(format_cost(0.004), "$0.004");
    assert_eq!(format_cost(0.18), "$0.18");
    assert_eq!(format_cost(12.5), "$12.50");
    assert_eq!(format_cost(1234.4), "$1,234");

    assert_eq!(format_duration(420.0), "420ms");
    assert_eq!(format_duration(4250.0), "4.2s");
    assert_eq!(format_duration(14_200.0), "14s");
    assert_eq!(format_duration(125_000.0), "2m 05s");
    assert_eq!(format_duration(3_900_000.0), "1h 05m");
    assert_eq!(format_duration(90_000_000.0), "1d 1h");
}

#[test]
fn best_selection_and_brand_icons_work() {
    let attempts = vec![
        Attempt::new("a", "Claude", AttemptStatus::Done).score(88.0),
        Attempt::new("b", "GPT-6", AttemptStatus::Done).score(88.0),
        Attempt::new("c", "Gemini", AttemptStatus::Failed).score(99.0),
    ];
    // First done attempt wins tie; failed high score is ignored
    assert_eq!(resolve_best_id(&attempts), Some(SharedString::from("a")));

    assert_eq!(name_initial("  claude"), "C");
    assert_eq!(name_initial("---"), "");

    assert_eq!(
        brand_icon_image(&AttemptIcon::Claude, false).frame_count(),
        1
    );
    assert_eq!(
        brand_icon_image(&AttemptIcon::OpenAI, false).frame_count(),
        1
    );
    assert_eq!(
        brand_icon_image(&AttemptIcon::OpenAI, true).frame_count(),
        1
    );
    assert_eq!(
        brand_icon_image(&AttemptIcon::Gemini, false).frame_count(),
        1
    );
}

#[gpui_kit::test]
fn hovering_done_attempt_reveals_use_button_and_switches_pick(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let picks: Rc<RefCell<Vec<SharedString>>> = Rc::new(RefCell::new(Vec::new()));
    let picks_cb = picks.clone();

    struct Host {
        picks: Rc<RefCell<Vec<SharedString>>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let log = self.picks.clone();
            let attempts = vec![
                Attempt::new("opus", "Claude", AttemptStatus::Done)
                    .model("Opus 4.6")
                    .approach("Stream parser")
                    .icon(AttemptIcon::Claude)
                    .score(78.0)
                    .note("Passes 14/16 edge cases")
                    .took(14_200.0)
                    .cost(0.18),
                Attempt::new("gpt", "GPT-6", AttemptStatus::Done)
                    .model("Sol")
                    .approach("AST rewrite")
                    .icon(AttemptIcon::OpenAI)
                    .score(94.0)
                    .note("All 16 tests pass")
                    .took(11_800.0)
                    .cost(0.14),
                Attempt::new("gemini", "Gemini", AttemptStatus::Failed)
                    .model("2.5 Pro")
                    .icon(AttemptIcon::Gemini)
                    .progress(0.62)
                    .note("Timed out")
                    .took(18_400.0)
                    .cost(0.04),
            ];
            div().w(px(700.)).p(px(12.)).child(
                ParallelAttempts::new("pa-test", attempts)
                    .task("Rewrite CSV parser")
                    .width(px(680.))
                    .pin(ParallelAttemptsPin {
                        freeze: Some(Duration::ZERO),
                        hovered_id: Some("opus".into()),
                    })
                    .on_pick(move |a, _, _| log.borrow_mut().push(a.id.clone())),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(move |_, _| Host { picks: picks_cb });
    vcx.refresh().expect("initial draw");

    // GPT-6 starts picked (highest score 94)
    let _in_use = vcx.update(|w, _| w.find_by_label("In use: GPT-6").bounds());

    // Hovering Claude exposes "Use Claude" button -> clicking picks it
    let use_claude = vcx.update(|w, _| w.find_by_label("Use Claude").bounds());
    vcx.simulate_click(use_claude.center(), Modifiers::none());
    vcx.refresh().expect("after pick");

    assert_eq!(picks.borrow().as_slice(), &[SharedString::from("opus")]);
    let _now_in_use = vcx.update(|w, _| w.find_by_label("In use: Claude").bounds());
}
