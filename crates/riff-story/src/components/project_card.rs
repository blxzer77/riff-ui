use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::project_card::{ProjectCard, ProjectMember, ProjectTask, ProjectTrigger};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

fn onboarding_tasks() -> Vec<ProjectTask> {
    vec![
        ProjectTask::new("welcome", "Welcome screen")
            .done(true)
            .assignee("Mara"),
        ProjectTask::new("workspace", "Workspace setup")
            .done(true)
            .assignee("Jonas"),
        ProjectTask::new("invite", "Invite teammates")
            .done(true)
            .assignee("Mara"),
        ProjectTask::new("checklist", "First-run checklist").assignee("Priya"),
        ProjectTask::new("emails", "Lifecycle emails").assignee("Jonas"),
    ]
}

fn onboarding_members() -> Vec<ProjectMember> {
    vec![
        ProjectMember::new("Mara"),
        ProjectMember::new("Jonas"),
        ProjectMember::new("Priya"),
    ]
}

fn done_tasks() -> Vec<ProjectTask> {
    vec![
        ProjectTask::new("spec", "Finalize API spec")
            .done(true)
            .assignee("Ada Lovelace"),
        ProjectTask::new("sdk", "Publish TypeScript SDK")
            .done(true)
            .assignee("Grace Hopper"),
        ProjectTask::new("docs", "Migration guide")
            .done(true)
            .assignee("Alan Turing"),
        ProjectTask::new("qa", "Release sign-off")
            .done(true)
            .assignee("Margaret Hamilton"),
    ]
}

fn done_members() -> Vec<ProjectMember> {
    vec![
        ProjectMember::new("Ada Lovelace"),
        ProjectMember::new("Grace Hopper"),
        ProjectMember::new("Alan Turing"),
        ProjectMember::new("Margaret Hamilton"),
        ProjectMember::new("Ken Thompson"),
        ProjectMember::new("Barbara Liskov"),
    ]
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    for key in props.keys() {
        if !matches!(key, "variant" | "open") {
            return Err(format!("unknown project-card prop: {key}"));
        }
    }
    let open = props.bool("open");
    let card = match props.str("variant").unwrap_or("onboarding") {
        "onboarding" => ProjectCard::new(id.to_owned(), "Onboarding flow", onboarding_tasks())
            .status("progress")
            .due("Oct 24")
            .members(onboarding_members())
            .action("Open", |_, _| {})
            .trigger(ProjectTrigger::Click)
            .open(open),
        "done-overflow" => ProjectCard::new(id.to_owned(), "SDK v2 launch", done_tasks())
            .status("done")
            .due("Nov 02")
            .members(done_members())
            .action("Open", |_, _| {})
            .trigger(ProjectTrigger::Click)
            .open(open),
        other => return Err(format!("unknown project-card variant: {other}")),
    };
    Ok(div().w(px(320.)).child(card).into_any_element())
}

struct ProjectDemoView {
    status: String,
}

impl Render for ProjectDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let this_a = cx.entity().clone();
        let this_s = cx.entity().clone();
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                ProjectCard::new("pc-demo", "Onboarding flow", onboarding_tasks())
                    .status("progress")
                    .due("Oct 24")
                    .members(onboarding_members())
                    .trigger(ProjectTrigger::Click)
                    .default_open(true)
                    .action("Open", move |_, cx| {
                        this_a.update(cx, |v, cx| {
                            v.status = "Clicked Open".into();
                            cx.notify();
                        });
                    })
                    .on_status_change(move |id, _, cx| {
                        let id = id.clone();
                        this_s.update(cx, |v, cx| {
                            v.status = format!("Status changed to {id}");
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.status.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| ProjectDemoView {
        status: "Click subtasks to toggle ring segments, hover/click avatars to filter, or click status chip".into(),
    })
    .into()
}
