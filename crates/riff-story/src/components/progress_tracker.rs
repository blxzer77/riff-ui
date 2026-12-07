//! ProgressTracker: story cells matching `stories/progress-tracker.json` plus a live demo.

use gpui_kit::*;
use riff_ui::button::ButtonIcon;
use riff_ui::progress_tracker::{ProgressStep, ProgressTracker, ProgressTrackerPin};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &["width", "title", "steps"];

fn icon_path(name: &str) -> Result<ButtonIcon, String> {
    let valid = matches!(name, "mail" | "calendar" | "book-open" | "bell" | "check");
    if !valid {
        return Err(format!("unknown icon {name:?}"));
    }
    Ok(ButtonIcon::path(format!("icons/{name}.svg")))
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let raw_steps = props
        .objects("steps")
        .ok_or_else(|| "missing steps prop".to_owned())?;
    let mut steps = Vec::with_capacity(raw_steps.len());
    for raw in raw_steps {
        let sid = raw.str("id").ok_or_else(|| "step missing id".to_owned())?;
        let label = raw.str("label").unwrap_or("");
        let mut st = ProgressStep::new(sid.to_owned(), label.to_owned()).done(raw.bool("done"));
        if let Some(ic) = raw.str("icon") {
            st = st.icon(icon_path(ic)?);
        }
        steps.push(st);
    }

    let mut pt = ProgressTracker::new(SharedString::from(format!("story-pt-{id}")), steps);
    if let Some(title) = props.str("title") {
        pt = pt.title(title.to_owned());
    }
    if let Some(w) = props.f32("width") {
        pt = pt.w(px(w));
    }
    if matches!(pin.state, Some(PinnedState::Hover | PinnedState::Active)) {
        pt = pt.pin(ProgressTrackerPin {
            hover_all: true,
            ..Default::default()
        });
    }

    Ok(pt.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

#[derive(Default)]
struct Demo {
    done_count: usize,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let weak = cx.entity().downgrade();
        let done_count = self.done_count;

        let steps = vec![
            ProgressStep::new("tools", "Connect your imported tools")
                .done(true)
                .icon(ButtonIcon::path("icons/mail.svg")),
            ProgressStep::new("notify", "Turn on notifications")
                .icon(ButtonIcon::path("icons/bell.svg")),
            ProgressStep::new("project", "Create a project")
                .icon(ButtonIcon::path("icons/book-open.svg")),
            ProgressStep::new("deploy", "Run your first workflow"),
        ];

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                ProgressTracker::new("demo-progress-tracker", steps)
                    .title("Getting started")
                    .on_change(move |updated, _, cx| {
                        let done = updated.iter().filter(|s| s.done).count();
                        let _ = weak.update(cx, |this, cx| {
                            this.done_count = done;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme.muted)
                    .child(format!("Last change callback: {done_count} step(s) done")),
            )
    }
}
