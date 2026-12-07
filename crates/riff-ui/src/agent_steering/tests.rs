use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString, Styled as _,
    TestAppContext, VisualTestContext, Window, div, px,
};

use super::{
    AgentSteering, AgentSteeringPin, AgentSteeringStatus, SteerNote, SteerPicked, SteerStep,
    format_clock, format_step_duration,
};

#[test]
fn format_clock_matches_upstream_units() {
    assert_eq!(format_clock(0), "0s");
    assert_eq!(format_clock(48_000), "48s");
    assert_eq!(format_clock(126_000), "2m 06s");
    assert_eq!(format_clock(3_900_000), "1h 05m");
    assert_eq!(format_clock(97_200_000), "1d 3h");
}

#[test]
fn format_step_duration_switches_at_one_minute() {
    assert_eq!(format_step_duration(800), "0.8s");
    assert_eq!(format_step_duration(18_400), "18.4s");
    assert_eq!(format_step_duration(60_000), "1m 00s");
    assert_eq!(format_step_duration(89_400), "1m 29s");
}

type InterruptedLog = Rc<RefCell<Vec<(String, Option<String>)>>>;

struct Host {
    status: AgentSteeringStatus,
    draft: Option<SharedString>,
    paused: Rc<RefCell<usize>>,
    resumed: Rc<RefCell<usize>>,
    queued: Rc<RefCell<Vec<String>>>,
    interrupted: InterruptedLog,
    removed: Rc<RefCell<Vec<String>>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let paused = self.paused.clone();
        let resumed = self.resumed.clone();
        let queued = self.queued.clone();
        let interrupted = self.interrupted.clone();
        let removed = self.removed.clone();

        let steps = vec![
            SteerStep::new("s1", "Inspect failing invoices")
                .done()
                .duration_ms(14_200),
            SteerStep::new("s2", "Backfill tax metadata")
                .active()
                .elapsed_ms(18_400)
                .note(SteerNote::new("n0", "Skip archived test accounts").picked(SteerPicked::Now)),
            SteerStep::new("s3", "Re-run verification suite").pending(),
        ];

        let queue = vec![SteerNote::new("q1", "Keep webhook retries disabled")];

        let mut el = AgentSteering::new("as-test", "Invoice backfill", steps)
            .agent("Billing agent")
            .status(self.status)
            .queue(queue)
            .w(px(440.))
            .pin(AgentSteeringPin {
                elapsed_ms: Some(126_000),
                draft: self.draft.clone(),
                freeze: Some(Duration::ZERO),
                ..Default::default()
            })
            .on_pause(move |_, _| *paused.borrow_mut() += 1)
            .on_resume(move |_, _| *resumed.borrow_mut() += 1)
            .on_queue(move |text, _, _| queued.borrow_mut().push(text.to_owned()))
            .on_interrupt(move |text, id, _, _| {
                interrupted
                    .borrow_mut()
                    .push((text.to_owned(), id.map(ToOwned::to_owned)));
            })
            .on_remove(move |id, _, _| removed.borrow_mut().push(id.to_owned()));

        if let Some(d) = &self.draft {
            el = el.draft(d.clone());
        }

        div().p(px(16.)).child(el)
    }
}

#[gpui_kit::test]
fn pause_interrupt_remove_and_queue_callbacks_fire(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let paused = Rc::new(RefCell::new(0usize));
    let resumed = Rc::new(RefCell::new(0usize));
    let queued = Rc::new(RefCell::new(Vec::new()));
    let interrupted = Rc::new(RefCell::new(Vec::new()));
    let removed = Rc::new(RefCell::new(Vec::new()));

    let (_view, vcx) = cx.add_window_view(|_, _| Host {
        status: AgentSteeringStatus::Running,
        draft: Some("Check EU VAT edge cases".into()),
        paused: paused.clone(),
        resumed: resumed.clone(),
        queued: queued.clone(),
        interrupted: interrupted.clone(),
        removed: removed.clone(),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // Pause button
    let pause_b = vcx.update(|w, _| w.find_by_label("Pause agent").bounds());
    vcx.simulate_click(pause_b.center(), Modifiers::none());
    vcx.refresh().expect("after pause");
    assert_eq!(*paused.borrow(), 1);

    // Queue "Now" interrupt button
    let now_b = vcx.update(|w, _| w.find_by_label("Now").bounds());
    vcx.simulate_click(now_b.center(), Modifiers::none());
    vcx.refresh().expect("after now");
    assert_eq!(
        interrupted.borrow().as_slice(),
        &[(
            "Keep webhook retries disabled".to_owned(),
            Some("q1".to_owned())
        )]
    );

    // Queue remove button
    let rm_b = vcx.update(|w, _| w.find_by_label("Remove queued note").bounds());
    vcx.simulate_click(rm_b.center(), Modifiers::none());
    vcx.refresh().expect("after remove");
    assert_eq!(removed.borrow().as_slice(), &["q1".to_owned()]);

    // Composer send button
    let send_b = vcx.update(|w, _| w.find_by_label("Queue note").bounds());
    vcx.simulate_click(send_b.center(), Modifiers::none());
    vcx.refresh().expect("after send");
    assert_eq!(
        queued.borrow().as_slice(),
        &["Check EU VAT edge cases".to_owned()]
    );
}

#[gpui_kit::test]
fn paused_shows_resume_and_done_disables_send(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let resumed = Rc::new(RefCell::new(0usize));
    let queued = Rc::new(RefCell::new(Vec::new()));

    let (view, vcx) = cx.add_window_view(|_, _| Host {
        status: AgentSteeringStatus::Paused,
        draft: Some("Hold deployment".into()),
        paused: Rc::new(RefCell::new(0)),
        resumed: resumed.clone(),
        queued: queued.clone(),
        interrupted: Rc::new(RefCell::new(Vec::new())),
        removed: Rc::new(RefCell::new(Vec::new())),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("paused draw");

    let resume_b = vcx.update(|w, _| w.find_by_label("Resume agent").bounds());
    vcx.simulate_click(resume_b.center(), Modifiers::none());
    vcx.refresh().expect("after resume");
    assert_eq!(*resumed.borrow(), 1);

    // Switch to Done: clicking send does nothing
    vcx.update(|_, cx| {
        view.update(cx, |h, cx| {
            h.status = AgentSteeringStatus::Done;
            cx.notify();
        });
    });
    vcx.refresh().expect("done draw");

    let send_b = vcx.update(|w, _| w.find_by_label("Queue note").bounds());
    vcx.simulate_click(send_b.center(), Modifiers::none());
    vcx.refresh().expect("after done send");
    assert!(queued.borrow().is_empty());
}
