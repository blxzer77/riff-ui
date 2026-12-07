//! Task Board: story cells + interactive demo.

use gpui_kit::*;
use riff_ui::task_board::{
    TaskBoard, TaskItem, default_labels, default_people, default_statuses, default_tasks,
};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["variant"];

fn triage_tasks() -> Vec<TaskItem> {
    vec![
        TaskItem::new(
            "t1",
            "AC-108",
            "Fix webhook retry backoff on 429 responses",
            "todo",
        )
        .priority(4)
        .labels(["bug", "billing"])
        .assignee("theo")
        .due_in(-2)
        .subtasks(3, 4)
        .pull_request(519)
        .created("Oct 1"),
        TaskItem::new(
            "t2",
            "AC-112",
            "Audit iOS push token rotation before release",
            "todo",
        )
        .priority(3)
        .estimate("S")
        .labels(["mobile"])
        .assignee("mara")
        .due_in(0)
        .created("Oct 3"),
    ]
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    match props.str("variant").unwrap_or("default") {
        "triage" => {
            let all = default_statuses();
            let statuses = vec![all[0].clone(), all[3].clone()];
            Ok(div()
                .w(px(620.))
                .child(
                    TaskBoard::new(cid)
                        .tasks(triage_tasks())
                        .statuses(statuses)
                        .labels(default_labels())
                        .people(default_people())
                        .path(["Acme", "Mobile", "Triage"]),
                )
                .into_any_element())
        }
        "default" => Ok(div()
            .w(px(1020.))
            .child(
                TaskBoard::new(cid)
                    .tasks(default_tasks())
                    .statuses(default_statuses())
                    .labels(default_labels())
                    .people(default_people()),
            )
            .into_any_element()),
        other => Err(format!("unknown variant {other:?}")),
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(1020.)).child(TaskBoard::new("tb-demo"))
    }
}
