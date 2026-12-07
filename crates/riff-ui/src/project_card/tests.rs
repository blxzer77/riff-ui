use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div, px, test::TestQueryExt as _,
};

use super::{ProjectCard, ProjectMember, ProjectTask, ProjectTrigger, member_hue, member_initials};

#[test]
fn initials_and_hue_match_spec() {
    assert_eq!(member_initials("Ada Lovelace"), "AL");
    assert_eq!(member_initials("Mara"), "M");
    assert_eq!(member_hue("Mara"), 122);
}

struct Host {
    status_log: Rc<RefCell<Vec<String>>>,
    task_ticks: Rc<RefCell<usize>>,
    action_clicks: Rc<RefCell<usize>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let s_log = self.status_log.clone();
        let t_cnt = self.task_ticks.clone();
        let a_cnt = self.action_clicks.clone();
        div().w(px(360.)).p(px(16.)).child(
            ProjectCard::new(
                "pc-test",
                "Onboarding flow",
                [
                    ProjectTask::new("welcome", "Welcome screen")
                        .done(true)
                        .assignee("Mara"),
                    ProjectTask::new("invite", "Invite teammates").assignee("Jonas"),
                ],
            )
            .status("progress")
            .due("Oct 24")
            .members([ProjectMember::new("Mara"), ProjectMember::new("Jonas")])
            .trigger(ProjectTrigger::Click)
            .default_open(true)
            .action("Open", move |_, _| *a_cnt.borrow_mut() += 1)
            .on_status_change(move |id, _, _| s_log.borrow_mut().push(id.to_string()))
            .on_tasks_change(move |tasks, _, _| {
                *t_cnt.borrow_mut() = tasks.iter().filter(|t| t.done).count();
            }),
        )
    }
}

#[gpui_kit::test]
fn tick_task_pick_status_and_click_action(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let status_log = Rc::new(RefCell::new(Vec::new()));
    let task_ticks = Rc::new(RefCell::new(0usize));
    let action_clicks = Rc::new(RefCell::new(0usize));
    let s = status_log.clone();
    let t = task_ticks.clone();
    let a = action_clicks.clone();

    let (_, vcx) = cx.add_window_view(move |_, _| Host {
        status_log: s,
        task_ticks: t,
        action_clicks: a,
    });
    vcx.refresh().expect("initial draw");

    // Tick the unchecked task
    let task_b = vcx.update(|w, _| w.find_by_label("Invite teammates").bounds());
    vcx.simulate_click(task_b.center(), Modifiers::none());
    vcx.refresh().expect("after task click");
    assert_eq!(*task_ticks.borrow(), 2);

    // Open status picker and pick Done
    let st_b = vcx.update(|w, _| w.find_by_label("In progress").bounds());
    vcx.simulate_click(st_b.center(), Modifiers::none());
    vcx.refresh().expect("status picker open");
    let done_b = vcx.update(|w, _| w.find_by_label("Done").bounds());
    vcx.simulate_click(done_b.center(), Modifiers::none());
    vcx.refresh().expect("status picked");
    assert_eq!(status_log.borrow().as_slice(), &["done".to_owned()]);

    // Action button fires handler
    let act_b = vcx.update(|w, _| w.find_by_label("Open").bounds());
    vcx.simulate_click(act_b.center(), Modifiers::none());
    assert_eq!(*action_clicks.borrow(), 1);
}
