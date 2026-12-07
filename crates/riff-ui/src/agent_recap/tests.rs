use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div, px, test::TestQueryExt as _,
};

use super::{
    AgentRecap, AgentRecapPin, RecapActionKind, RecapEvent, RecapEventKind, RecapLogo,
    build_chart_model, event_weight, format_recap_duration, format_recap_time, hourly_ticks,
    parse_wall_clock_ms,
};

#[test]
fn time_duration_and_hourly_ticks_match_spec() {
    let since = parse_wall_clock_ms("2026-10-29T18:40").expect("valid since");
    let until = parse_wall_clock_ms("2026-10-30T08:10").expect("valid until");
    let mid = parse_wall_clock_ms("2026-10-30T02:14").expect("valid mid");

    assert_eq!(format_recap_time(since, 0), "6:40 PM");
    assert_eq!(format_recap_time(mid, 0), "2:14 AM");
    assert_eq!(format_recap_time(until, 0), "8:10 AM");
    assert_eq!(
        format_recap_time(parse_wall_clock_ms("2026-10-30T00:00").unwrap(), 0),
        "12:00 AM"
    );
    assert_eq!(
        format_recap_time(parse_wall_clock_ms("2026-10-30T12:00").unwrap(), 0),
        "12:00 PM"
    );

    assert_eq!(format_recap_duration(since, until), "13h 30m");
    assert_eq!(format_recap_duration(0, 45 * 60_000), "45m");
    assert_eq!(format_recap_duration(0, 10 * 3_600_000), "10h");
    assert_eq!(format_recap_duration(0, 26 * 3_600_000), "1d 2h");

    // Whole hours strictly between 18:40 and 08:10: 19:00..=08:00 -> 14 lines
    let ticks = hourly_ticks(since, until, 0);
    assert_eq!(ticks.len(), 14);
    assert!(ticks.iter().all(|&t| t > 0.0 && t < 1.0));
    assert!(ticks.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn gaussian_chart_curve_and_weights_match_spec() {
    let since = parse_wall_clock_ms("2026-10-29T18:40").unwrap();
    let until = parse_wall_clock_ms("2026-10-30T08:10").unwrap();
    let e1 = RecapEvent::new(
        "e1",
        parse_wall_clock_ms("2026-10-30T01:25").unwrap(),
        RecapEventKind::Needs,
        "Approve deploy",
    );
    let e2 = RecapEvent::new(
        "e2",
        parse_wall_clock_ms("2026-10-30T04:00").unwrap(),
        RecapEventKind::Done,
        "Triaged issues",
    )
    .count(9);

    assert!((event_weight(RecapEventKind::Needs, None) - 1.05).abs() < 1e-6);
    assert!((event_weight(RecapEventKind::Failed, None) - 1.05).abs() < 1e-6);
    // Done with count=9: 0.7 + log10(10) * 0.45 = 1.15
    assert!((event_weight(RecapEventKind::Done, Some(9)) - 1.15).abs() < 1e-6);

    let model = build_chart_model(&[e2, e1], since, until, 0, &HashSet::new());
    assert_eq!(model.curve.len(), 121);
    assert_eq!(model.dots.len(), 2);
    // Sorted by t ascending
    assert_eq!(model.dots[0].id.as_ref(), "e1");
    assert_eq!(model.dots[1].id.as_ref(), "e2");
    assert!(model.dots[0].t < model.dots[1].t);
    // Highest peak maps to y_norm = (98 - 84) / 100 = 0.14
    let min_y = model
        .curve
        .iter()
        .map(|(_, y)| *y)
        .fold(f32::INFINITY, f32::min);
    assert!((min_y - 0.14).abs() < 0.01);
}

struct InteractiveHost {
    actions: Rc<RefCell<Vec<(String, RecapActionKind)>>>,
    undos: Rc<RefCell<Vec<String>>>,
    redos: Rc<RefCell<Vec<String>>>,
    width: f32,
    board: bool,
    empty_needs: bool,
}

impl Render for InteractiveHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let since = parse_wall_clock_ms("2026-10-29T18:40").unwrap();
        let until = parse_wall_clock_ms("2026-10-30T08:10").unwrap();
        let mut events = vec![
            RecapEvent::new(
                "d1",
                parse_wall_clock_ms("2026-10-29T23:15").unwrap(),
                RecapEventKind::Done,
                "Published release notes",
            )
            .detail("Posted v2.14 summary to #releases")
            .logo(RecapLogo::Slack)
            .count(14),
        ];
        if !self.empty_needs {
            events.push(
                RecapEvent::new(
                    "n1",
                    parse_wall_clock_ms("2026-10-30T02:14").unwrap(),
                    RecapEventKind::Needs,
                    "Approve vendor payout",
                )
                .detail("$4,200 to Linear GmbH")
                .logo(RecapLogo::Linear)
                .done_label("Approved"),
            );
            events.push(
                RecapEvent::new(
                    "f1",
                    parse_wall_clock_ms("2026-10-30T05:05").unwrap(),
                    RecapEventKind::Failed,
                    "Stripe webhook sync",
                )
                .detail("Timed out after 3 retries")
                .logo(RecapLogo::GitHub),
            );
        }

        let acts = self.actions.clone();
        let undos = self.undos.clone();
        let redos = self.redos.clone();

        div().w(px(self.width)).p(px(8.)).child(
            AgentRecap::new("ar-test", since, until, events)
                .width(px(self.width))
                .board(self.board)
                .replay(0)
                .on_action(move |ev, kind, _, _| {
                    acts.borrow_mut().push((ev.id.to_string(), kind));
                })
                .on_undo(move |ev, _, _| {
                    undos.borrow_mut().push(ev.id.to_string());
                })
                .on_redo(move |ev, _, _| {
                    redos.borrow_mut().push(ev.id.to_string());
                }),
        )
    }
}

#[gpui_kit::test]
fn review_approve_retry_undo_and_redo_flow(cx: &mut TestAppContext) {
    let actions = Rc::new(RefCell::new(Vec::new()));
    let undos = Rc::new(RefCell::new(Vec::new()));
    let redos = Rc::new(RefCell::new(Vec::new()));

    let a_c = actions.clone();
    let u_c = undos.clone();
    let r_c = redos.clone();

    cx.update(crate::init);
    let (_, vcx) = cx.add_window_view(move |_, _| InteractiveHost {
        actions: a_c,
        undos: u_c,
        redos: r_c,
        width: 900.0,
        board: true,
        empty_needs: false,
    });
    vcx.refresh().expect("initial draw");

    // 1. Click Review on Needs card
    let review_b = vcx.update(|w, _| w.find_by_label("Review Approve vendor payout").bounds());
    vcx.simulate_click(review_b.center(), Modifiers::none());
    vcx.refresh().expect("after review");
    assert_eq!(
        actions.borrow().as_slice(),
        &[("n1".to_owned(), RecapActionKind::Review)]
    );

    // 2. Click Approve -> resolves Needs card and replaces buttons with Undo
    let approve_b = vcx.update(|w, _| w.find_by_label("Approve Approve vendor payout").bounds());
    vcx.simulate_click(approve_b.center(), Modifiers::none());
    vcx.refresh().expect("after approve");
    assert_eq!(
        actions.borrow().as_slice(),
        &[
            ("n1".to_owned(), RecapActionKind::Review),
            ("n1".to_owned(), RecapActionKind::Primary),
        ]
    );

    // 3. Click Undo on resolved Needs card -> restores Approve
    let undo_n1 = vcx.update(|w, _| w.find_by_label("Undo Approve vendor payout").bounds());
    vcx.simulate_click(undo_n1.center(), Modifiers::none());
    vcx.refresh().expect("after undo n1");
    assert!(
        vcx.update(|w, _| !w
            .find_all_by_label("Approve Approve vendor payout")
            .is_empty()),
        "Approve button should return after Undo"
    );

    // 4. Click Retry on Failed card -> resolves to Fixed + Undo
    let retry_b = vcx.update(|w, _| w.find_by_label("Retry Stripe webhook sync").bounds());
    vcx.simulate_click(retry_b.center(), Modifiers::none());
    vcx.refresh().expect("after retry");
    assert!(
        vcx.update(|w, _| !w.find_all_by_label("Undo Stripe webhook sync").is_empty()),
        "Undo button should appear after Retry"
    );

    // 5. Undo then Redo on Done card
    let undo_d1 = vcx.update(|w, _| w.find_by_label("Undo Published release notes").bounds());
    vcx.simulate_click(undo_d1.center(), Modifiers::none());
    vcx.refresh().expect("after undo d1");

    let redo_d1 = vcx.update(|w, _| w.find_by_label("Redo Published release notes").bounds());
    vcx.simulate_click(redo_d1.center(), Modifiers::none());
    vcx.refresh().expect("after redo d1");

    assert_eq!(
        undos.borrow().as_slice(),
        &["n1".to_owned(), "d1".to_owned()]
    );
    assert_eq!(redos.borrow().as_slice(), &["d1".to_owned()]);
}

#[gpui_kit::test]
fn chart_only_empty_lanes_narrow_and_pin_render_cleanly(cx: &mut TestAppContext) {
    cx.update(crate::init);

    // Chart-only mode
    let (_, vcx_chart) = cx.add_window_view(|_, _| InteractiveHost {
        actions: Rc::new(RefCell::new(Vec::new())),
        undos: Rc::new(RefCell::new(Vec::new())),
        redos: Rc::new(RefCell::new(Vec::new())),
        width: 720.0,
        board: false,
        empty_needs: false,
    });
    vcx_chart.refresh().expect("chart-only draws");

    // Empty Needs/Failed lanes + narrow stacked mode
    let (_, vcx_narrow) = cx.add_window_view(|_, _| InteractiveHost {
        actions: Rc::new(RefCell::new(Vec::new())),
        undos: Rc::new(RefCell::new(Vec::new())),
        redos: Rc::new(RefCell::new(Vec::new())),
        width: 480.0,
        board: true,
        empty_needs: true,
    });
    vcx_narrow.refresh().expect("narrow empty-lanes draws");

    // Pinned hover + resolved + undone + frozen replay
    struct PinHost;
    impl Render for PinHost {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let since = parse_wall_clock_ms("2026-10-29T18:40").unwrap();
            let until = parse_wall_clock_ms("2026-10-30T08:10").unwrap();
            let events = vec![
                RecapEvent::new(
                    "p1",
                    parse_wall_clock_ms("2026-10-30T01:00").unwrap(),
                    RecapEventKind::Needs,
                    "Merge staging PR",
                )
                .logo(RecapLogo::Drive),
                RecapEvent::new(
                    "p2",
                    parse_wall_clock_ms("2026-10-30T04:30").unwrap(),
                    RecapEventKind::Done,
                    "Archived stale flags",
                ),
            ];
            div().w(px(860.)).child(
                AgentRecap::new("ar-pin", since, until, events)
                    .width(px(860.))
                    .replay(1800)
                    .pin(AgentRecapPin {
                        hovered_id: Some("p1".into()),
                        resolved: vec!["p1".into()],
                        undone: vec!["p2".into()],
                        freeze: Some(Duration::from_millis(1200)),
                    }),
            )
        }
    }
    let (_, vcx_pin) = cx.add_window_view(|_, _| PinHost);
    vcx_pin.refresh().expect("pinned state draws");
}
