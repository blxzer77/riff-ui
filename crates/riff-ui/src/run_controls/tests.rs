use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ParentElement as _,
    Render, SharedString, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};

use super::{
    AnswerPart, QueuedPrompt, RunAgent, RunControls, RunControlsPin, RunMode, RunPermission,
    RunStatus, RunSteer, format_took, pixel_mark, split_answer_with_steers,
};

#[test]
fn pixel_mark_is_symmetric_and_deterministic() {
    for id in ["agent", "repo-agent", "billing-agent", "ops-agent", ""] {
        let m = pixel_mark(id);
        assert_eq!(m, pixel_mark(id));
        let on = m.iter().filter(|&&b| b).count();
        assert!(on >= 5, "mark for {id:?} had {on} active pixels");
        for row in 0..3 {
            assert_eq!(m[row * 3], m[row * 3 + 2], "row {row} not symmetric");
        }
    }
}

#[test]
fn format_took_and_steer_splitting_match_spec() {
    assert_eq!(format_took(0), "0:00");
    assert_eq!(format_took(14), "0:14");
    assert_eq!(format_took(75), "1:15");
    assert_eq!(format_took(3665), "1:01:05");

    let steers = vec![RunSteer::new(6, "shorter"), RunSteer::new(999, "end")];
    let parts = split_answer_with_steers("Hello world!", &steers);
    assert_eq!(
        parts,
        vec![
            AnswerPart::Text("Hello "),
            AnswerPart::Steer("shorter"),
            AnswerPart::Text("world!"),
            AnswerPart::Steer("end"),
        ]
    );
}

fn press_key(vcx: &mut VisualTestContext, key: &str) {
    let ks = vcx.update(|_, cx| Keystroke::parse_with_os(key, cx.platform_info().os).unwrap());
    vcx.simulate_event(KeyDownEvent {
        keystroke: ks.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    vcx.simulate_event(KeyUpEvent { keystroke: ks });
    vcx.refresh().expect("redraw after key");
}

struct Host {
    status: RunStatus,
    draft: Option<SharedString>,
    sent: Rc<RefCell<Vec<String>>>,
    steered: Rc<RefCell<Vec<String>>>,
    queued: Rc<RefCell<Vec<String>>>,
    unqueued: Rc<RefCell<Vec<String>>>,
    stopped: Rc<RefCell<usize>>,
    resumed: Rc<RefCell<usize>>,
    retried: Rc<RefCell<usize>>,
    dismissed: Rc<RefCell<usize>>,
    modes: Rc<RefCell<Vec<RunMode>>>,
    perms: Rc<RefCell<Vec<RunPermission>>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let sent = self.sent.clone();
        let steered = self.steered.clone();
        let queued = self.queued.clone();
        let unqueued = self.unqueued.clone();
        let stopped = self.stopped.clone();
        let resumed = self.resumed.clone();
        let retried = self.retried.clone();
        let dismissed = self.dismissed.clone();
        let modes = self.modes.clone();
        let perms = self.perms.clone();

        div().p(px(16.)).child(
            RunControls::new("rc-test")
                .agent(RunAgent::new("repo-agent", "Repo agent"))
                .prompt("Refactor webhook verifier")
                .answer("Scanning webhook middleware and updating signature verification")
                .status(self.status)
                .queue([QueuedPrompt::new("q1", "Run replay fixture")])
                .context(0.45)
                .w(px(520.))
                .pin(RunControlsPin {
                    draft: self.draft.clone(),
                    perm_open: None,
                    freeze: Some(Duration::ZERO),
                })
                .on_send(move |t, _, _| sent.borrow_mut().push(t.to_owned()))
                .on_steer(move |t, _, _| steered.borrow_mut().push(t.to_owned()))
                .on_queue(move |t, _, _| queued.borrow_mut().push(t.to_owned()))
                .on_unqueue(move |id, _, _| unqueued.borrow_mut().push(id.to_owned()))
                .on_stop(move |_, _| *stopped.borrow_mut() += 1)
                .on_resume(move |_, _| *resumed.borrow_mut() += 1)
                .on_retry(move |_, _| *retried.borrow_mut() += 1)
                .on_dismiss(move |_, _| *dismissed.borrow_mut() += 1)
                .on_mode_change(move |m, _, _| modes.borrow_mut().push(m))
                .on_permission_change(move |p, _, _| perms.borrow_mut().push(p)),
        )
    }
}

fn new_host(status: RunStatus, draft: Option<&str>) -> Host {
    Host {
        status,
        draft: draft.map(Into::into),
        sent: Rc::new(RefCell::new(Vec::new())),
        steered: Rc::new(RefCell::new(Vec::new())),
        queued: Rc::new(RefCell::new(Vec::new())),
        unqueued: Rc::new(RefCell::new(Vec::new())),
        stopped: Rc::new(RefCell::new(0)),
        resumed: Rc::new(RefCell::new(0)),
        retried: Rc::new(RefCell::new(0)),
        dismissed: Rc::new(RefCell::new(0)),
        modes: Rc::new(RefCell::new(Vec::new())),
        perms: Rc::new(RefCell::new(Vec::new())),
    }
}

#[gpui_kit::test]
fn mode_switch_permission_menu_and_keyboard_nav_work(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let host = new_host(RunStatus::Running, None);
    let modes = host.modes.clone();
    let perms = host.perms.clone();
    let stopped = host.stopped.clone();

    let (_view, vcx) = cx.add_window_view(move |_, _| host);
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // Open permission menu, pick Full access
    let perm_b = vcx.update(|w, _| w.find_by_label("Permission level").bounds());
    vcx.simulate_click(perm_b.center(), Modifiers::none());
    vcx.refresh().expect("menu open");

    let full_b = vcx.update(|w, _| w.find_by_label("Full access").bounds());
    vcx.simulate_click(full_b.center(), Modifiers::none());
    vcx.refresh().expect("after pick full");
    assert_eq!(perms.borrow().as_slice(), &[RunPermission::Full]);

    // Reopen menu -> Escape closes menu without stopping the run
    let perm_b2 = vcx.update(|w, _| w.find_by_label("Permission level").bounds());
    vcx.simulate_click(perm_b2.center(), Modifiers::none());
    vcx.refresh().expect("menu reopen");
    press_key(vcx, "escape");
    assert_eq!(*stopped.borrow(), 0);

    // Reopen menu -> Home selects Ask first via keyboard
    let perm_b3 = vcx.update(|w, _| w.find_by_label("Permission level").bounds());
    vcx.simulate_click(perm_b3.center(), Modifiers::none());
    vcx.refresh().expect("menu reopen 2");
    press_key(vcx, "home");
    press_key(vcx, "enter");
    assert_eq!(
        perms.borrow().as_slice(),
        &[RunPermission::Full, RunPermission::Ask]
    );

    // Switch Chat -> Act via clicks and Left/Right arrow keys
    let chat_b = vcx.update(|w, _| w.find_by_label("Chat").bounds());
    vcx.simulate_click(chat_b.center(), Modifiers::none());
    vcx.refresh().expect("after chat");
    press_key(vcx, "right");
    assert_eq!(modes.borrow().as_slice(), &[RunMode::Chat, RunMode::Act]);
}

#[gpui_kit::test]
fn running_stop_steer_queue_unqueue_and_stopped_actions_work(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let host = new_host(RunStatus::Running, None);
    let stopped = host.stopped.clone();
    let unqueued = host.unqueued.clone();
    let steered = host.steered.clone();
    let queued = host.queued.clone();
    let resumed = host.resumed.clone();
    let retried = host.retried.clone();
    let dismissed = host.dismissed.clone();
    let sent = host.sent.clone();

    let (view, vcx) = cx.add_window_view(move |_, _| host);
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // Stop button + unqueue button
    let stop_b = vcx.update(|w, _| w.find_by_label("Stop").bounds());
    vcx.simulate_click(stop_b.center(), Modifiers::none());
    vcx.refresh().expect("after stop");
    assert_eq!(*stopped.borrow(), 1);

    let unq_b = vcx.update(|w, _| w.find_by_label("Remove queued q1").bounds());
    vcx.simulate_click(unq_b.center(), Modifiers::none());
    vcx.refresh().expect("after unqueue");
    assert_eq!(unqueued.borrow().as_slice(), &["q1".to_owned()]);

    // With draft while running -> Steer and Queue buttons appear
    vcx.update(|_, cx| {
        view.update(cx, |h, cx| {
            h.draft = Some("Keep legacy header".into());
            cx.notify();
        });
    });
    vcx.refresh().expect("draft steer");
    let steer_b = vcx.update(|w, _| w.find_by_label("Steer").bounds());
    vcx.simulate_click(steer_b.center(), Modifiers::none());
    vcx.refresh().expect("after steer");
    assert_eq!(
        steered.borrow().as_slice(),
        &["Keep legacy header".to_owned()]
    );

    vcx.update(|_, cx| {
        view.update(cx, |h, cx| {
            h.draft = Some("Run contract tests".into());
            cx.notify();
        });
    });
    vcx.refresh().expect("draft queue");
    let queue_b = vcx.update(|w, _| w.find_by_label("Queue").bounds());
    vcx.simulate_click(queue_b.center(), Modifiers::none());
    vcx.refresh().expect("after queue");
    assert_eq!(
        queued.borrow().as_slice(),
        &["Run contract tests".to_owned()]
    );

    // Stopped -> Resume, Retry, Dismiss + Idle Send
    vcx.update(|_, cx| {
        view.update(cx, |h, cx| {
            h.status = RunStatus::Stopped;
            h.draft = Some("Follow up prompt".into());
            cx.notify();
        });
    });
    vcx.refresh().expect("stopped draw");

    for label in ["Resume", "Retry", "Dismiss", "Send"] {
        let b = vcx.update(|w, _| w.find_by_label(label).bounds());
        vcx.simulate_click(b.center(), Modifiers::none());
        vcx.refresh().expect("after action");
    }
    assert_eq!(*resumed.borrow(), 1);
    assert_eq!(*retried.borrow(), 1);
    assert_eq!(*dismissed.borrow(), 1);
    assert_eq!(sent.borrow().as_slice(), &["Follow up prompt".to_owned()]);
}
