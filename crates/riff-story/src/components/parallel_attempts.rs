//! Parallel Attempts: story cells + interactive demo.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, AppContext as _, Context, CursorStyle, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, div, px,
};
use riff_ui::parallel_attempts::{
    Attempt, AttemptIcon, AttemptStatus, ParallelAttempts, ParallelAttemptsPin,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const ROOT_PROPS: &[&str] = &["attempts", "task", "title", "picked", "width"];
const ATTEMPT_PROPS: &[&str] = &[
    "id", "name", "approach", "model", "icon", "status", "progress", "step", "score", "note",
    "took", "cost",
];

fn parse_attempt(raw: &Props) -> Result<Attempt, String> {
    if let Some(unknown) = raw.keys().find(|k| !ATTEMPT_PROPS.contains(k)) {
        return Err(format!("unknown attempt prop: {unknown}"));
    }
    let id = raw.str("id").ok_or("attempt missing id")?;
    let name = raw.str("name").ok_or("attempt missing name")?;
    let status = match raw.str("status").unwrap_or("running") {
        "running" => AttemptStatus::Running,
        "done" => AttemptStatus::Done,
        "failed" => AttemptStatus::Failed,
        other => return Err(format!("unknown attempt status: {other}")),
    };
    let mut attempt = Attempt::new(id.to_owned(), name.to_owned(), status);
    if let Some(approach) = raw.str("approach") {
        attempt = attempt.approach(approach.to_owned());
    }
    if let Some(model) = raw.str("model") {
        attempt = attempt.model(model.to_owned());
    }
    if let Some(icon) = raw.str("icon") {
        let parsed = match icon {
            "claude" => AttemptIcon::Claude,
            "openai" => AttemptIcon::OpenAI,
            "gemini" => AttemptIcon::Gemini,
            other => return Err(format!("unknown attempt icon: {other}")),
        };
        attempt = attempt.icon(parsed);
    }
    if let Some(progress) = raw.f32("progress") {
        attempt = attempt.progress(f64::from(progress));
    }
    if let Some(step) = raw.str("step") {
        attempt = attempt.step(step.to_owned());
    }
    if let Some(score) = raw.f32("score") {
        attempt = attempt.score(f64::from(score));
    }
    if let Some(note) = raw.str("note") {
        attempt = attempt.note(note.to_owned());
    }
    if let Some(took) = raw.f32("took") {
        attempt = attempt.took(f64::from(took));
    }
    if let Some(cost) = raw.f32("cost") {
        attempt = attempt.cost(f64::from(cost));
    }
    Ok(attempt)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !ROOT_PROPS.contains(k)) {
        return Err(format!("unknown parallel-attempts prop: {unknown}"));
    }
    let raw_attempts = props
        .objects("attempts")
        .ok_or("parallel-attempts missing attempts array")?;
    let mut attempts = Vec::with_capacity(raw_attempts.len());
    for item in &raw_attempts {
        attempts.push(parse_attempt(item)?);
    }
    let width = props.f32("width").unwrap_or(680.0);
    let mut el = ParallelAttempts::new(format!("story-{id}"), attempts)
        .width(px(width))
        .pin(ParallelAttemptsPin {
            freeze: Some(pin.freeze.unwrap_or(Duration::ZERO)),
            hovered_id: None,
        });
    if let Some(task) = props.str("task") {
        el = el.task(task.to_owned());
    }
    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(picked) = props.str("picked") {
        el = el.picked(Some(picked.to_owned()));
    }
    Ok(div().w(px(width)).child(el).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| {
    cx.new(|_| ParallelAttemptsDemo {
        racing: false,
        last_picked: None,
    })
    .into()
});

struct ParallelAttemptsDemo {
    racing: bool,
    last_picked: Option<SharedString>,
}

fn demo_attempts(racing: bool) -> Vec<Attempt> {
    if racing {
        vec![
            Attempt::new("opus", "Claude", AttemptStatus::Running)
                .model("Opus 4.6")
                .approach("Stream parser")
                .icon(AttemptIcon::Claude)
                .progress(0.72)
                .step("Running fuzz suite (11/16)")
                .took(9_400.0)
                .cost(0.11),
            Attempt::new("gpt", "GPT-6", AttemptStatus::Done)
                .model("Sol")
                .approach("AST rewrite")
                .icon(AttemptIcon::OpenAI)
                .score(91.0)
                .note("All 16 tests pass")
                .took(8_900.0)
                .cost(0.12),
            Attempt::new("gemini", "Gemini", AttemptStatus::Running)
                .model("2.5 Pro")
                .approach("Regex pipeline")
                .icon(AttemptIcon::Gemini)
                .progress(0.45)
                .step("Compiling state table…")
                .took(6_200.0)
                .cost(0.03),
        ]
    } else {
        vec![
            Attempt::new("opus", "Claude", AttemptStatus::Done)
                .model("Opus 4.6")
                .approach("Stream parser")
                .icon(AttemptIcon::Claude)
                .score(78.0)
                .note("Passes 14/16 edge cases")
                .took(14_200.0)
                .cost(0.18),
            Attempt::new("gpt", "GPT-6", AttemptStatus::Done)
                .model("Sol")
                .approach("AST rewrite")
                .icon(AttemptIcon::OpenAI)
                .score(94.0)
                .note("All 16 tests pass, zero allocations")
                .took(11_800.0)
                .cost(0.14),
            Attempt::new("gemini", "Gemini", AttemptStatus::Failed)
                .model("2.5 Pro")
                .approach("Regex pipeline")
                .icon(AttemptIcon::Gemini)
                .progress(0.62)
                .note("Timed out on nested escapes")
                .took(18_400.0)
                .cost(0.04),
        ]
    }
}

impl Render for ParallelAttemptsDemo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_toggle = cx.entity().clone();
        let this_pick = cx.entity().clone();
        let racing = self.racing;

        let mode_btn = div()
            .id("pa-demo-mode")
            .role(Role::Button)
            .aria_label(if racing {
                "Show finished race"
            } else {
                "Show live race"
            })
            .h(px(28.))
            .px(px(12.))
            .rounded_full()
            .bg(theme.subtle)
            .border_1()
            .border_color(theme.border)
            .flex()
            .items_center()
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.ink)
            .cursor(CursorStyle::PointingHand)
            .on_click(move |_, _, cx| {
                this_toggle.update(cx, |d, cx| {
                    d.racing = !d.racing;
                    cx.notify();
                });
            })
            .child(if racing {
                "Switch to finished"
            } else {
                "Switch to racing"
            })
            .test_support();

        div()
            .w(px(680.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(mode_btn)
                    .when_some(self.last_picked.clone(), |d, id| {
                        d.child(
                            div()
                                .text_size(px(12.5))
                                .text_color(theme.muted)
                                .child(format!("Picked: {id}")),
                        )
                    }),
            )
            .child(
                ParallelAttempts::new("pa-demo", demo_attempts(racing))
                    .task("Rewrite CSV parser for RFC 4180")
                    .width(px(680.))
                    .on_pick(move |attempt, _, cx| {
                        let name = attempt.name.clone();
                        this_pick.update(cx, |d, cx| {
                            d.last_picked = Some(name);
                            cx.notify();
                        });
                    }),
            )
    }
}
