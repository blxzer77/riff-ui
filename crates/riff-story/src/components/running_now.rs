use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, prelude::FluentBuilder as _, px,
};
use riff_ui::running_now::{
    RunningNow, RunningNowAlign, RunningNowPin, RunningTask, RunningTaskState,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

pub const DEMO: Option<DemoFn> = Some(demo);

const PROPS: &[&str] = &["variant", "open", "align", "stageWidth", "stageHeight"];

fn active_tasks() -> Vec<RunningTask> {
    vec![
        RunningTask::new(
            "billing",
            "Migrate billing tests",
            "Running integration suite",
            4,
            6,
            RunningTaskState::Running,
        ),
        RunningTask::new(
            "sdk",
            "Publish SDK 2.4",
            "Confirm changelog bump",
            2,
            4,
            RunningTaskState::NeedsYou,
        ),
        RunningTask::new(
            "search",
            "Reindex docs search",
            "Chunking markdown",
            1,
            5,
            RunningTaskState::Paused,
        ),
        RunningTask::new(
            "audit",
            "Audit dependency lockfile",
            "Verified checksums",
            3,
            3,
            RunningTaskState::Done,
        ),
    ]
}

fn paused_tasks() -> Vec<RunningTask> {
    vec![
        RunningTask::new(
            "search",
            "Reindex docs search",
            "Chunking markdown",
            1,
            5,
            RunningTaskState::Paused,
        ),
        RunningTask::new(
            "export",
            "Export quarterly report",
            "Formatting CSV rows",
            2,
            8,
            RunningTaskState::Paused,
        ),
    ]
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown running-now prop: {unknown}"));
    }

    let variant = props.str("variant").unwrap_or("active");
    let tasks = match variant {
        "active" => active_tasks(),
        "paused" => paused_tasks(),
        "empty" => Vec::new(),
        other => return Err(format!("unknown running-now variant: {other}")),
    };

    let open = props.bool("open");
    let align = match props.str("align").unwrap_or("end") {
        "start" => RunningNowAlign::Start,
        "end" => RunningNowAlign::End,
        other => return Err(format!("unknown running-now align: {other}")),
    };

    let mut rn = RunningNow::new(id.to_owned(), tasks)
        .open(open)
        .align(align)
        .on_pause(|_, _, _| {})
        .on_resume(|_, _, _| {})
        .on_open(|_, _, _| {})
        .pin(RunningNowPin {
            trigger_hovered: matches!(pin.state, Some(PinnedState::Hover | PinnedState::Active)),
            inline_popover: open,
        });

    if variant != "empty" {
        rn = rn.on_open_all(|_, _| {});
    }

    if !open {
        return Ok(rn.into_any_element());
    }

    let stage_w = props.f32("stageWidth").unwrap_or(360.0);
    let stage_h = props.f32("stageHeight").unwrap_or(344.0);
    let align_start = align == RunningNowAlign::Start;

    Ok(div()
        .w(px(stage_w))
        .h(px(stage_h))
        .flex()
        .items_start()
        .when(align_start, |d| d.justify_start())
        .when(!align_start, |d| d.justify_end())
        .child(rn)
        .into_any_element())
}

struct DemoView {
    tasks: Vec<RunningTask>,
    last: String,
}

impl Render for DemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_p = cx.entity().clone();
        let this_r = cx.entity().clone();
        let this_o = cx.entity().clone();
        let this_a = cx.entity().clone();

        div()
            .p(px(16.))
            .flex()
            .flex_col()
            .items_end()
            .gap(px(12.))
            .child(
                RunningNow::new("rn-demo", self.tasks.clone())
                    .default_open(true)
                    .align(RunningNowAlign::End)
                    .on_pause(move |id, _, cx| {
                        let id = id.to_owned();
                        this_p.update(cx, |v, cx| {
                            if let Some(t) = v.tasks.iter_mut().find(|t| t.id.as_ref() == id) {
                                t.state = RunningTaskState::Paused;
                            }
                            v.last = format!("Paused {id}");
                            cx.notify();
                        });
                    })
                    .on_resume(move |id, _, cx| {
                        let id = id.to_owned();
                        this_r.update(cx, |v, cx| {
                            if let Some(t) = v.tasks.iter_mut().find(|t| t.id.as_ref() == id) {
                                t.state = RunningTaskState::Running;
                            }
                            v.last = format!("Resumed {id}");
                            cx.notify();
                        });
                    })
                    .on_open(move |id, _, cx| {
                        let id = id.to_owned();
                        this_o.update(cx, |v, cx| {
                            v.last = format!("Opened {id}");
                            cx.notify();
                        });
                    })
                    .on_open_all(move |_, cx| {
                        this_a.update(cx, |v, cx| {
                            v.last = "Opened all tasks".into();
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.last.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| DemoView {
        tasks: active_tasks(),
        last: "Toggle the pill, pause/resume tasks, or open a task".into(),
    })
    .into()
}
