use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString, Styled as _,
    TestAppContext, Window, div, px, test::TestQueryExt as _,
};

use super::*;

#[test]
fn geometry_round_names_and_narrow_threshold_match_spec() {
    assert_eq!(bracket_height(1), 84.0);
    assert_eq!(bracket_height(2), 184.0);
    assert_eq!(bracket_height(3), 384.0);
    assert_eq!(bracket_height(4), 784.0);

    assert_eq!(slot_y(0, 0), 20.0);
    assert_eq!(slot_y(0, 1), 64.0);
    assert_eq!(slot_y(0, 2), 120.0);
    assert_eq!(slot_y(0, 3), 164.0);
    assert_eq!(slot_y(1, 0), 42.0);
    assert_eq!(slot_y(1, 1), 142.0);
    assert_eq!(slot_y(2, 0), 92.0);

    assert_eq!(round_name(0, 4), "Round 1");
    assert_eq!(round_name(1, 4), "Quarterfinal");
    assert_eq!(round_name(2, 4), "Semifinal");
    assert_eq!(round_name(3, 4), "Final");
    assert_eq!(round_name(0, 2), "Semifinal");
    assert_eq!(round_name(1, 2), "Final");

    assert_eq!(column_layout(580.0, 2), (276.0, false));
    assert_eq!(column_layout(360.0, 2), (166.0, true));
}

#[test]
fn propagation_byes_and_active_match_precedence_work() {
    let contenders = vec![
        BracketContender::new("a", "Alpha"),
        BracketContender::new("b", "Beta"),
        BracketContender::new("c", "Gamma"),
    ];
    let matches = vec![
        BracketMatch::new(0, 0).winner("a").scores(9.1, 8.2),
        BracketMatch::new(1, 0).judging(true),
    ];

    let (rounds, grid) = resolve_bracket(&contenders, &matches);
    assert_eq!(rounds, 2);
    // Match (0, 1) has Gamma vs bye -> Gamma advances automatically
    assert!(grid[0][1].is_bye());
    assert_eq!(grid[0][1].winner_id.as_deref(), Some("c"));
    // Final receives Alpha and Gamma and is live judging
    assert_eq!(grid[1][0].a.as_ref().map(|c| c.id.as_ref()), Some("a"));
    assert_eq!(grid[1][0].b.as_ref().map(|c| c.id.as_ref()), Some("c"));
    assert!(grid[1][0].judging);

    // Active match prefers explicit selection > judging > champion final > last decided
    assert_eq!(active_match_coords(&grid, None), (1, 0));
    assert_eq!(active_match_coords(&grid, Some((0, 0))), (0, 0));
}

struct Host {
    picked: Rc<RefCell<Option<SharedString>>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let picked = self.picked.clone();
        let contenders = vec![
            BracketContender::new("claude", "Claude Opus")
                .icon(ContenderIcon::Claude)
                .meta("$0.014 · 1.6s")
                .output("Returns a minimal retry wrapper with exponential backoff."),
            BracketContender::new("gpt", "GPT-5")
                .icon(ContenderIcon::OpenAi)
                .meta("$0.011 · 1.2s")
                .output("Uses a linear delay loop with fixed 3 retries."),
            BracketContender::new("grok", "Grok 3")
                .icon(ContenderIcon::Grok)
                .meta("$0.009 · 1.1s")
                .output("Adds circuit breaker around fetch calls."),
            BracketContender::new("gemini", "Gemini Pro")
                .icon(ContenderIcon::Gemini)
                .meta("$0.007 · 0.9s")
                .output("Uses AbortSignal.timeout with two retries."),
        ];
        let matches = vec![
            BracketMatch::new(0, 0)
                .winner("claude")
                .scores(9.4, 8.6)
                .reason("Claude Opus handles jitter and preserves AbortError semantics."),
            BracketMatch::new(0, 1)
                .winner("grok")
                .scores(8.9, 8.1)
                .reason("Grok 3 guards against cascading failures cleanly."),
            BracketMatch::new(1, 0)
                .winner("claude")
                .scores(9.5, 8.8)
                .reason("Clearer edge-case handling and zero extra dependencies."),
        ];

        div().w(px(600.)).p(px(10.)).child(
            JudgeBracket::new("jb-test", contenders, matches)
                .task("Retry helper with jitter")
                .judge("Sonnet 4.5")
                .w(px(580.))
                .on_pick(move |champ, _, _| {
                    *picked.borrow_mut() = Some(champ.id.clone());
                }),
        )
    }
}

#[gpui_kit::test]
fn selecting_match_toggles_panel_and_use_champion_fires_on_pick(cx: &mut TestAppContext) {
    let picked = Rc::new(RefCell::new(None));
    let p = picked.clone();

    cx.update(crate::init);
    let (_, vcx) = cx.add_window_view(move |_, _| Host { picked: p });
    vcx.refresh().expect("initial draw");

    // Clicking Semifinal 1 selects it, hiding Final's "Use Claude Opus" button
    let semi1 = vcx.update(|w, _| w.find_by_label("Semifinal 1").bounds());
    vcx.simulate_click(semi1.center(), Modifiers::none());
    vcx.refresh().expect("after selecting semifinal 1");

    // Clicking Semifinal 1 again deselects back to Final
    let semi1_again = vcx.update(|w, _| w.find_by_label("Semifinal 1").bounds());
    vcx.simulate_click(semi1_again.center(), Modifiers::none());
    vcx.refresh().expect("after deselecting semifinal 1");

    // Click "Use Claude Opus" in the Final comparison panel
    let use_btn = vcx.update(|w, _| w.find_by_label("Use Claude Opus").bounds());
    vcx.simulate_click(use_btn.center(), Modifiers::none());
    vcx.refresh().expect("after pick");
    assert_eq!(picked.borrow().as_deref(), Some("claude"));
}
