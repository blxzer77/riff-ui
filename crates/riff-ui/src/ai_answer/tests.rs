use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px,
};

use super::{
    AiAnswer, AiAnswerPhase, AiAnswerPin, AnswerFeedback, AnswerSource, Block, SourceBrand,
    TokenKind, format_copy_text, format_elapsed, parse_answer,
};

fn sample_sources() -> Vec<AnswerSource> {
    vec![
        AnswerSource::new("Notion", "Offsite plan – shortlist and budget")
            .href("https://www.notion.so")
            .brand(SourceBrand::Notion)
            .snippet("Shortlist: Alfama, Baixa, LX Factory. Budget €4,500."),
        AnswerSource::new("Slack", "#team-offsite – who can make which dates")
            .href("https://slack.com")
            .brand(SourceBrand::Slack)
            .snippet("14–16 May works for everyone."),
        AnswerSource::new("Wikipedia", "Alfama – the oldest district of Lisbon")
            .href("https://en.wikipedia.org/wiki/Alfama")
            .brand(SourceBrand::Wikipedia),
        AnswerSource::new("Airbnb", "Two linked houses in Alfama, sleeps 14")
            .href("https://www.airbnb.com")
            .brand(SourceBrand::Airbnb),
    ]
}

#[test]
fn parses_paragraphs_lists_bold_and_merged_citations() {
    let md =
        "**Alfama** is best [1][3].\n\n- **Dates:** May 14–16 [2].\n- **Stay:** two houses [1, 4].";
    let parsed = parse_answer(md, 4);
    assert_eq!(parsed.blocks.len(), 2);

    match &parsed.blocks[0] {
        Block::Paragraph(tokens) => {
            assert!(matches!(
                &tokens[0].kind,
                TokenKind::Word { text, bold: true } if text == "Alfama "
            ));
            let cites: Vec<&Vec<usize>> = tokens
                .iter()
                .filter_map(|t| match &t.kind {
                    TokenKind::Cite { ids } => Some(ids),
                    _ => None,
                })
                .collect();
            assert_eq!(cites, vec![&vec![0, 2]]);
        }
        _ => panic!("expected paragraph"),
    }

    match &parsed.blocks[1] {
        Block::List(items) => assert_eq!(items.len(), 2),
        _ => panic!("expected list"),
    }
}

#[test]
fn copy_text_strips_bold_and_appends_sources() {
    let sources = sample_sources();
    let out = format_copy_text("**Alfama** fits [1, 2].", &sources[..2]);
    assert!(out.starts_with("Alfama fits [1,2].\n\nSources:\n"));
    assert!(out.contains("[1] Offsite plan – shortlist and budget – https://www.notion.so"));
    assert!(out.contains("[2] #team-offsite – who can make which dates – https://slack.com"));
}

#[test]
fn formats_elapsed_durations() {
    assert_eq!(format_elapsed(0.1), "0.1s");
    assert_eq!(format_elapsed(2.0), "2s");
    assert_eq!(format_elapsed(75.0), "1m 15s");
    assert_eq!(format_elapsed(3660.0), "1h 01m");
}

type FeedbackLog = Rc<RefCell<Vec<(AnswerFeedback, Option<String>)>>>;

struct Host {
    streaming: bool,
    pin: Option<AiAnswerPin>,
    copied: Rc<RefCell<Vec<String>>>,
    feedbacks: FeedbackLog,
    followed: Rc<RefCell<Vec<String>>>,
    stopped: Rc<RefCell<usize>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let copied = self.copied.clone();
        let feedbacks = self.feedbacks.clone();
        let followed = self.followed.clone();
        let stopped = self.stopped.clone();

        let mut ans = AiAnswer::new(
            "ans-test",
            "Where should we hold the offsite?",
            sample_sources(),
            "**Alfama** fits best [1][3].\n\n- **Dates:** 14–16 May [2].",
        )
        .animate(false)
        .streaming(self.streaming)
        .framed(true)
        .width(px(560.))
        .follow_ups(["Compare houses and hotel", "Draft agenda"])
        .on_copy(move |text, _, _| copied.borrow_mut().push(text.to_owned()))
        .on_feedback(move |v, r, _, _| {
            feedbacks.borrow_mut().push((v, r.map(ToOwned::to_owned)));
        })
        .on_follow_up(move |q, _, _| followed.borrow_mut().push(q.to_owned()))
        .on_stop(move |_, _| *stopped.borrow_mut() += 1);

        if let Some(pin) = self.pin.clone() {
            ans = ans.pin(pin);
        }

        div().p(px(16.)).child(ans)
    }
}

#[gpui_kit::test]
fn interactive_copy_feedback_and_followup(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let copied = Rc::new(RefCell::new(Vec::new()));
    let feedbacks = Rc::new(RefCell::new(Vec::new()));
    let followed = Rc::new(RefCell::new(Vec::new()));
    let stopped = Rc::new(RefCell::new(0usize));

    let (_view, cx) = cx.add_window_view(|_, _| Host {
        streaming: false,
        pin: None,
        copied: copied.clone(),
        feedbacks: feedbacks.clone(),
        followed: followed.clone(),
        stopped: stopped.clone(),
    });
    let vcx: &mut VisualTestContext = cx;
    vcx.refresh().expect("draw");
    vcx.run_until_parked();

    // 1. Click Copy -> fires on_copy with plain text + numbered sources
    let copy_bounds = vcx.update(|window, _| window.find_by_label("Copy answer").bounds());
    vcx.simulate_click(copy_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after copy");
    vcx.run_until_parked();
    assert_eq!(copied.borrow().len(), 1);
    assert!(copied.borrow()[0].contains("Sources:\n[1] Offsite plan"));

    // 2. Click Thumbs Up -> fires on_feedback(Up, None)
    let up_bounds = vcx.update(|window, _| window.find_by_label("Good answer").bounds());
    vcx.simulate_click(up_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after up");
    vcx.run_until_parked();
    assert_eq!(feedbacks.borrow().as_slice(), &[(AnswerFeedback::Up, None)]);

    // 3. Click Thumbs Down -> unfolds reason pills -> click "Wrong source"
    let down_bounds = vcx.update(|window, _| window.find_by_label("Bad answer").bounds());
    vcx.simulate_click(down_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after down");
    vcx.run_until_parked();
    let reason_bounds = vcx.update(|window, _| window.find_by_label("Wrong source").bounds());
    vcx.simulate_click(reason_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after reason");
    vcx.run_until_parked();
    assert_eq!(
        feedbacks.borrow().as_slice(),
        &[
            (AnswerFeedback::Up, None),
            (AnswerFeedback::Down, Some("Wrong source".to_owned())),
        ]
    );

    // 4. Click Related follow-up -> fires on_follow_up
    let follow_bounds =
        vcx.update(|window, _| window.find_by_label("Compare houses and hotel").bounds());
    vcx.simulate_click(follow_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after follow-up");
    vcx.run_until_parked();
    assert_eq!(
        followed.borrow().as_slice(),
        &["Compare houses and hotel".to_owned()]
    );
}

#[gpui_kit::test]
fn streaming_stop_fires_callback(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let stopped = Rc::new(RefCell::new(0usize));
    let (_view, cx) = cx.add_window_view(|_, _| Host {
        streaming: true,
        pin: Some(AiAnswerPin {
            phase: Some(AiAnswerPhase::Writing),
            shown_tokens: Some(3),
            freeze: Some(std::time::Duration::from_millis(0)),
            ..Default::default()
        }),
        copied: Rc::new(RefCell::new(Vec::new())),
        feedbacks: Rc::new(RefCell::new(Vec::new())),
        followed: Rc::new(RefCell::new(Vec::new())),
        stopped: stopped.clone(),
    });
    let vcx: &mut VisualTestContext = cx;
    vcx.refresh().expect("draw");
    vcx.run_until_parked();

    let stop_bounds = vcx.update(|window, _| window.find_by_label("Stop").bounds());
    vcx.simulate_click(stop_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after stop");
    vcx.run_until_parked();
    assert_eq!(*stopped.borrow(), 1);
}
