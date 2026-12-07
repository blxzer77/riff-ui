//! Rate Limit Planner: story cells + interactive demo.

use gpui_kit::*;
use riff_ui::rate_limit_planner::{
    PlannedRun, PlannerCheckpoint, PlannerDay, RateLimitPlanner, RunDays, planned_load,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "width",
    "title",
    "limit",
    "buffer",
    "startHour",
    "today",
    "checkpoint",
    "now",
    "withActual",
    "runs",
];
const RUN_PROPS: &[&str] = &["id", "name", "start", "peak", "rise", "halfLife", "days"];
const CP_PROPS: &[&str] = &["at", "label"];

fn parse_runs(props: &Props) -> Result<Vec<PlannedRun>, String> {
    let Some(items) = props.objects("runs") else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if let Some(unknown) = item.keys().find(|k| !RUN_PROPS.contains(k)) {
            return Err(format!("unknown run prop {unknown:?}"));
        }
        let id = item.str("id").ok_or_else(|| "run missing id".to_owned())?;
        let name = item
            .str("name")
            .ok_or_else(|| "run missing name".to_owned())?;
        let start = item
            .f32("start")
            .ok_or_else(|| "run missing start".to_owned())?;
        let peak = item
            .f32("peak")
            .ok_or_else(|| "run missing peak".to_owned())?;
        let mut run = PlannedRun::new(
            id.to_owned(),
            name.to_owned(),
            f64::from(start),
            f64::from(peak),
        );
        if let Some(rise) = item.f32("rise") {
            run = run.rise(f64::from(rise));
        }
        if let Some(hl) = item.f32("halfLife") {
            run = run.half_life(f64::from(hl));
        }
        if let Some(days) = item.str("days") {
            let parsed =
                RunDays::from_str_id(days).ok_or_else(|| format!("unknown run days {days:?}"))?;
            run = run.days(parsed);
        }
        out.push(run);
    }
    Ok(out)
}

fn make_actual(runs: &[PlannedRun], start_hour: u8, today: PlannerDay, now: f64) -> Vec<f64> {
    let origin = f64::from(start_hour % 24) * 60.0;
    let now_rel = ((now - origin).rem_euclid(1440.0).round() as usize).min(1439);
    let plan = planned_load(runs, start_hour, today);
    let mut out = vec![0.0f64; 1440];
    for m in 0..=now_rel {
        out[m] = plan[m] * (1.10 + 0.06 * (m as f64 / 28.0).sin());
    }
    out
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let width = props.f32("width").unwrap_or(680.0);
    let start_hour = props.i64("startHour").unwrap_or(6).clamp(0, 23) as u8;
    let today = match props.str("today") {
        Some(s) => {
            PlannerDay::from_str_id(s).ok_or_else(|| format!("unknown today value {s:?}"))?
        }
        None => PlannerDay::Weekdays,
    };
    let runs = parse_runs(props)?;

    let mut el = RateLimitPlanner::new(SharedString::from(format!("story-{id}")))
        .width(px(width))
        .start_hour(start_hour)
        .today(today)
        .default_runs(runs.clone());

    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(limit) = props.f32("limit") {
        el = el.limit(f64::from(limit));
    }
    if let Some(buffer) = props.f32("buffer") {
        el = el.buffer(f64::from(buffer));
    }
    if let Some(cp) = props.object("checkpoint") {
        if let Some(unknown) = cp.keys().find(|k| !CP_PROPS.contains(k)) {
            return Err(format!("unknown checkpoint prop {unknown:?}"));
        }
        let at = cp
            .f32("at")
            .ok_or_else(|| "checkpoint missing at".to_owned())?;
        let label = cp
            .str("label")
            .ok_or_else(|| "checkpoint missing label".to_owned())?;
        el = el.checkpoint(PlannerCheckpoint::new(f64::from(at), label.to_owned()));
    }
    if let Some(now) = props.f32("now") {
        el = el.now(f64::from(now));
        if props.bool("withActual") {
            el = el.actual(make_actual(&runs, start_hour, today, f64::from(now)));
        }
    }

    Ok(el.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| {
    cx.new(|_| Demo {
        runs: vec![
            PlannedRun::new("triage", "Inbox triage", 540.0, 76_000.0)
                .rise(20.0)
                .half_life(45.0),
            PlannedRun::new("enrich", "Lead enrichment", 560.0, 72_000.0)
                .rise(20.0)
                .half_life(45.0),
            PlannedRun::new("recap", "EOD recap", 1020.0, 58_000.0)
                .rise(15.0)
                .half_life(35.0),
        ],
        status: "Drag run bars, click Spread out, Move to, edit (⋯), or + Add run".to_owned(),
    })
    .into()
});

struct Demo {
    runs: Vec<PlannedRun>,
    status: String,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let weak = cx.entity().downgrade();

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .w(px(700.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.status.clone()),
            )
            .child(
                RateLimitPlanner::new("rlp-demo")
                    .width(px(700.))
                    .limit(120_000.0)
                    .checkpoint(PlannerCheckpoint::new(600.0, "Standup"))
                    .runs(self.runs.clone())
                    .on_runs_change(move |next, _, cx| {
                        let next_vec = next.to_vec();
                        let count = next_vec.len();
                        let _ = weak.update(cx, |this, cx| {
                            this.runs = next_vec;
                            this.status = format!("Updated schedule ({count} runs)");
                            cx.notify();
                        });
                    }),
            )
    }
}
