use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString, Styled as _,
    TestAppContext, Window, div, px, test::TestQueryExt as _,
};

use super::{SetupGroup, SetupGuide, SetupTask};

fn sample_groups() -> Vec<SetupGroup> {
    vec![
        SetupGroup::new(
            "workspace",
            "Set up your workspace",
            [
                SetupTask::new("name", "Choose a workspace name"),
                SetupTask::new("invite", "Invite your teammates to collaborate"),
            ],
        ),
        SetupGroup::new(
            "verify",
            "Verify your account",
            [SetupTask::new("email", "Confirm your email address").done(true)],
        ),
    ]
}

struct Host {
    done_log: Rc<RefCell<Vec<Vec<SharedString>>>>,
    edit_clicks: Rc<RefCell<usize>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let log = self.done_log.clone();
        let edits = self.edit_clicks.clone();
        div().w(px(400.)).p(px(16.)).child(
            SetupGuide::new("sgd-test", sample_groups())
                .reduce_motion(true)
                .on_edit(move |_, _| {
                    *edits.borrow_mut() += 1;
                })
                .on_change(move |done, _, _| {
                    log.borrow_mut().push(done.to_vec());
                }),
        )
    }
}

#[gpui_kit::test]
fn sequential_unlock_and_locked_task_ignored(cx: &mut TestAppContext) {
    let done_log: Rc<RefCell<Vec<Vec<SharedString>>>> = Rc::new(RefCell::new(Vec::new()));
    let edit_clicks = Rc::new(RefCell::new(0usize));
    let log_c = done_log.clone();
    let edits_c = edit_clicks.clone();

    cx.update(crate::init);
    let (_, vcx) = cx.add_window_view(move |_, _| Host {
        done_log: log_c,
        edit_clicks: edits_c,
    });

    vcx.refresh().expect("initial draw");

    // Clicking locked second task does nothing
    let locked_bounds = vcx.update(|w, _| {
        w.find_by_label("Invite your teammates to collaborate")
            .bounds()
    });
    vcx.simulate_click(locked_bounds.center(), Modifiers::none());
    assert!(done_log.borrow().is_empty());

    // Clicking current first task ticks it and unlocks the second
    let first_bounds = vcx.update(|w, _| w.find_by_label("Choose a workspace name").bounds());
    vcx.simulate_click(first_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after first tick");
    assert_eq!(done_log.borrow().len(), 1);
    assert!(done_log.borrow()[0].iter().any(|s| s == "name"));

    // Now the second task is unlocked and clickable
    let second_bounds = vcx.update(|w, _| {
        w.find_by_label("Invite your teammates to collaborate")
            .bounds()
    });
    vcx.simulate_click(second_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after second tick");
    assert_eq!(done_log.borrow().len(), 2);
    assert!(done_log.borrow()[1].iter().any(|s| s == "invite"));

    // Edit button fires handler
    let edit_bounds = vcx.update(|w, _| w.find_by_label("Edit").bounds());
    vcx.simulate_click(edit_bounds.center(), Modifiers::none());
    assert_eq!(*edit_clicks.borrow(), 1);
}
