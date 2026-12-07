use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::setup_guide::{SetupGroup, SetupGuide, SetupTask};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

fn in_progress_groups() -> Vec<SetupGroup> {
    vec![
        SetupGroup::new(
            "workspace",
            "Set up your workspace",
            [
                SetupTask::new("name", "Choose a workspace name").done(true),
                SetupTask::new("invite", "Invite your teammates to collaborate"),
                SetupTask::new("calendar", "Connect your calendar"),
            ],
        ),
        SetupGroup::new(
            "billing",
            "Set up billing",
            [
                SetupTask::new("card", "Add a payment method"),
                SetupTask::new("plan", "Choose a plan"),
            ],
        ),
        SetupGroup::new(
            "verify",
            "Verify your account",
            [SetupTask::new("email", "Confirm your email address").done(true)],
        ),
    ]
}

fn all_done_groups() -> Vec<SetupGroup> {
    vec![
        SetupGroup::new(
            "workspace",
            "Set up your workspace",
            [
                SetupTask::new("name", "Choose a workspace name").done(true),
                SetupTask::new("invite", "Invite your teammates").done(true),
            ],
        ),
        SetupGroup::new(
            "verify",
            "Verify your account",
            [SetupTask::new("email", "Confirm your email address").done(true)],
        ),
    ]
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    for key in props.keys() {
        if !matches!(key, "variant" | "title" | "edit" | "close") {
            return Err(format!("unknown setup-guide prop: {key}"));
        }
    }
    let groups = match props.str("variant").unwrap_or("in-progress") {
        "in-progress" => in_progress_groups(),
        "all-done" => all_done_groups(),
        other => return Err(format!("unknown setup-guide variant: {other}")),
    };
    let mut guide = SetupGuide::new(id.to_owned(), groups).reduce_motion(true);
    if let Some(title) = props.str("title") {
        guide = guide.title(title.to_owned());
    }
    if props.bool("edit") {
        guide = guide.on_edit(|_, _| {});
    }
    if props.bool("close") {
        guide = guide.on_close(|_, _| {});
    }
    Ok(div().w(px(320.)).child(guide).into_any_element())
}

struct SetupDemoView {
    status: String,
}

impl Render for SetupDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let this_c = cx.entity().clone();
        let this_e = cx.entity().clone();
        let this_x = cx.entity().clone();
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                SetupGuide::new("sgd-demo", in_progress_groups())
                    .on_edit(move |_, cx| {
                        this_e.update(cx, |v, cx| {
                            v.status = "Clicked Edit".into();
                            cx.notify();
                        });
                    })
                    .on_close(move |_, cx| {
                        this_x.update(cx, |v, cx| {
                            v.status = "Clicked Close".into();
                            cx.notify();
                        });
                    })
                    .on_change(move |done, _, cx| {
                        let list: Vec<&str> = done.iter().map(|s| s.as_ref()).collect();
                        this_c.update(cx, |v, cx| {
                            v.status = format!("Done ({}): {}", list.len(), list.join(", "));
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
    cx.new(|_| SetupDemoView {
        status: "Tick tasks in order to unlock the next step and advance groups".into(),
    })
    .into()
}
