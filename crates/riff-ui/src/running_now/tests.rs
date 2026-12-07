use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString, Styled as _,
    TestAppContext, Window, div, px, test::TestQueryExt as _,
};

use super::*;

#[test]
fn pie_metrics_match_progress_thresholds_and_states() {
    let early = RunningTask::new("a", "A", "Step 1", 1, 4, RunningTaskState::Running);
    assert_eq!(task_pie_metrics(&early), (0.25, PieTone::Orange));

    let mid = RunningTask::new("b", "B", "Step 2", 2, 4, RunningTaskState::NeedsYou);
    assert_eq!(task_pie_metrics(&mid), (0.5, PieTone::Amber));

    let late = RunningTask::new("c", "C", "Step 3", 3, 4, RunningTaskState::Running);
    assert_eq!(task_pie_metrics(&late), (0.75, PieTone::Teal));

    let paused = RunningTask::new("d", "D", "Waiting", 3, 4, RunningTaskState::Paused);
    assert_eq!(task_pie_metrics(&paused), (0.75, PieTone::Muted));

    let done = RunningTask::new("e", "E", "Finished", 2, 4, RunningTaskState::Done);
    assert_eq!(task_pie_metrics(&done), (1.0, PieTone::Blue));
}

#[test]
fn task_counts_classify_all_states() {
    let tasks = vec![
        RunningTask::new("1", "One", "a", 1, 4, RunningTaskState::Running),
        RunningTask::new("2", "Two", "b", 2, 4, RunningTaskState::Running),
        RunningTask::new("3", "Three", "c", 1, 3, RunningTaskState::NeedsYou),
        RunningTask::new("4", "Four", "d", 1, 2, RunningTaskState::Paused),
        RunningTask::new("5", "Five", "e", 4, 4, RunningTaskState::Done),
    ];
    assert_eq!(
        count_tasks(&tasks),
        TriggerCounts {
            running: 2,
            needs_you: 1,
            paused: 1,
        }
    );
}

struct Host {
    paused: Rc<RefCell<Vec<SharedString>>>,
    resumed: Rc<RefCell<Vec<SharedString>>>,
    opened: Rc<RefCell<Vec<SharedString>>>,
    open_all: Rc<RefCell<usize>>,
    open_changes: Rc<RefCell<Vec<bool>>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let paused = self.paused.clone();
        let resumed = self.resumed.clone();
        let opened = self.opened.clone();
        let open_all = self.open_all.clone();
        let open_changes = self.open_changes.clone();

        let tasks = vec![
            RunningTask::new(
                "t-run",
                "Migrate billing tests",
                "Running integration suite",
                4,
                6,
                RunningTaskState::Running,
            ),
            RunningTask::new(
                "t-need",
                "Publish SDK 2.4",
                "Confirm changelog bump",
                2,
                4,
                RunningTaskState::NeedsYou,
            ),
            RunningTask::new(
                "t-pause",
                "Reindex docs search",
                "Chunking markdown",
                1,
                5,
                RunningTaskState::Paused,
            ),
            RunningTask::new(
                "t-done",
                "Audit lockfile",
                "Verified checksums",
                3,
                3,
                RunningTaskState::Done,
            ),
        ];

        div().w(px(380.)).p(px(10.)).child(
            RunningNow::new("rn-test", tasks)
                .pin(RunningNowPin {
                    inline_popover: true,
                    ..Default::default()
                })
                .on_pause(move |id, _, _| {
                    paused.borrow_mut().push(id.to_owned().into());
                })
                .on_resume(move |id, _, _| {
                    resumed.borrow_mut().push(id.to_owned().into());
                })
                .on_open(move |id, _, _| {
                    opened.borrow_mut().push(id.to_owned().into());
                })
                .on_open_all(move |_, _| {
                    *open_all.borrow_mut() += 1;
                })
                .on_open_change(move |is_open, _, _| {
                    open_changes.borrow_mut().push(is_open);
                }),
        )
    }
}

#[gpui_kit::test]
fn trigger_toggles_popover_and_row_buttons_fire_handlers(cx: &mut TestAppContext) {
    let paused = Rc::new(RefCell::new(Vec::new()));
    let resumed = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let open_all = Rc::new(RefCell::new(0usize));
    let open_changes = Rc::new(RefCell::new(Vec::new()));

    let p = paused.clone();
    let r = resumed.clone();
    let o = opened.clone();
    let oa = open_all.clone();
    let oc = open_changes.clone();

    cx.update(crate::init);
    let (_, vcx) = cx.add_window_view(move |_, _| Host {
        paused: p,
        resumed: r,
        opened: o,
        open_all: oa,
        open_changes: oc,
    });
    vcx.refresh().expect("initial draw");

    // Open popover via trigger pill
    let trigger = vcx.update(|w, _| w.find_by_label("Background tasks").bounds());
    vcx.simulate_click(trigger.center(), Modifiers::none());
    vcx.refresh().expect("after open");
    assert_eq!(*open_changes.borrow(), vec![true]);

    // Click "Open" on needs-you task
    let open_btn = vcx.update(|w, _| w.find_by_label("Open").bounds());
    vcx.simulate_click(open_btn.center(), Modifiers::none());
    vcx.refresh().expect("after open task");
    assert_eq!(*opened.borrow(), vec![SharedString::from("t-need")]);

    // Click Pause on running task
    let pause_btn = vcx.update(|w, _| w.find_by_label("Pause Migrate billing tests").bounds());
    vcx.simulate_click(pause_btn.center(), Modifiers::none());
    vcx.refresh().expect("after pause");
    assert_eq!(*paused.borrow(), vec![SharedString::from("t-run")]);

    // Click Resume on paused task
    let resume_btn = vcx.update(|w, _| w.find_by_label("Resume Reindex docs search").bounds());
    vcx.simulate_click(resume_btn.center(), Modifiers::none());
    vcx.refresh().expect("after resume");
    assert_eq!(*resumed.borrow(), vec![SharedString::from("t-pause")]);

    // Click "Open Tasks" footer
    let all_btn = vcx.update(|w, _| w.find_by_label("Open Tasks").bounds());
    vcx.simulate_click(all_btn.center(), Modifiers::none());
    vcx.refresh().expect("after open all");
    assert_eq!(*open_all.borrow(), 1);

    // Click trigger again to close
    let trigger_close = vcx.update(|w, _| w.find_by_label("Background tasks").bounds());
    vcx.simulate_click(trigger_close.center(), Modifiers::none());
    vcx.refresh().expect("after close");
    assert_eq!(*open_changes.borrow(), vec![true, false]);
}
