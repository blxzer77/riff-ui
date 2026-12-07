use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::scheduled_runs::{
    ScheduleAgent, ScheduleDay, ScheduleLogo, ScheduleMode, ScheduledRuns, ScheduledTask, TaskStat,
    TaskStatIcon,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

const PROPS: &[&str] = &[
    "width",
    "title",
    "note",
    "days",
    "sessions",
    "now",
    "limit",
    "min_piece",
    "agents",
    "default_mode",
    "tasks",
];

const TASK_PROPS: &[&str] = &[
    "id", "title", "usage", "agent", "detail", "logo", "stats", "at",
];

const STAT_PROPS: &[&str] = &["icon", "value", "label"];
const DAY_PROPS: &[&str] = &["name", "date"];
const AGENT_PROPS: &[&str] = &["name", "logo"];
const SLOT_PROPS: &[&str] = &["day", "session"];

fn parse_logo(raw: &str) -> Result<ScheduleLogo, String> {
    match raw {
        "claude" => Ok(ScheduleLogo::Claude),
        "openai" => Ok(ScheduleLogo::OpenAi),
        "gemini" => Ok(ScheduleLogo::Gemini),
        "grok" => Ok(ScheduleLogo::Grok),
        "slack" => Ok(ScheduleLogo::Slack),
        "github" => Ok(ScheduleLogo::GitHub),
        "notion" => Ok(ScheduleLogo::Notion),
        "stripe" => Ok(ScheduleLogo::Stripe),
        other => Err(format!("unknown scheduled-runs logo {other:?}")),
    }
}

fn parse_stat_icon(raw: &str) -> Result<TaskStatIcon, String> {
    match raw {
        "files" => Ok(TaskStatIcon::Files),
        "pr" => Ok(TaskStatIcon::Pr),
        "tests" => Ok(TaskStatIcon::Tests),
        "messages" => Ok(TaskStatIcon::Messages),
        "issues" => Ok(TaskStatIcon::Issues),
        "links" => Ok(TaskStatIcon::Links),
        other => Err(format!("unknown stat icon {other:?}")),
    }
}

fn parse_stat(p: &Props) -> Result<TaskStat, String> {
    if let Some(unknown) = p.keys().find(|k| !STAT_PROPS.contains(k)) {
        return Err(format!("unknown stat prop {unknown:?}"));
    }
    let icon = parse_stat_icon(p.str("icon").ok_or("stat.icon must be a string")?)?;
    let value = p.str("value").ok_or("stat.value must be a string")?;
    let mut st = TaskStat::new(icon, value.to_owned());
    if let Some(label) = p.str("label") {
        st = st.label(label.to_owned());
    }
    Ok(st)
}

fn parse_slot(p: &Props) -> Result<(usize, usize), String> {
    if let Some(unknown) = p.keys().find(|k| !SLOT_PROPS.contains(k)) {
        return Err(format!("unknown slot prop {unknown:?}"));
    }
    let day = p.i64("day").ok_or("slot.day must be an integer")?.max(0) as usize;
    let session = p
        .i64("session")
        .ok_or("slot.session must be an integer")?
        .max(0) as usize;
    Ok((day, session))
}

fn parse_day(p: &Props) -> Result<ScheduleDay, String> {
    if let Some(unknown) = p.keys().find(|k| !DAY_PROPS.contains(k)) {
        return Err(format!("unknown day prop {unknown:?}"));
    }
    let name = p.str("name").ok_or("day.name must be a string")?;
    let mut d = ScheduleDay::new(name.to_owned());
    if let Some(date) = p.str("date") {
        d = d.date(date.to_owned());
    }
    Ok(d)
}

fn parse_agent(p: &Props) -> Result<ScheduleAgent, String> {
    if let Some(unknown) = p.keys().find(|k| !AGENT_PROPS.contains(k)) {
        return Err(format!("unknown agent prop {unknown:?}"));
    }
    let name = p.str("name").ok_or("agent.name must be a string")?;
    let mut a = ScheduleAgent::new(name.to_owned());
    if let Some(logo) = p.str("logo") {
        a = a.logo(parse_logo(logo)?);
    }
    Ok(a)
}

fn parse_task(p: &Props) -> Result<ScheduledTask, String> {
    if let Some(unknown) = p.keys().find(|k| !TASK_PROPS.contains(k)) {
        return Err(format!("unknown task prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("task.id must be a string")?;
    let title = p.str("title").ok_or("task.title must be a string")?;
    let usage = f64::from(p.f32("usage").ok_or("task.usage must be a number")?);

    let mut task = ScheduledTask::new(id.to_owned(), title.to_owned(), usage);
    if let Some(agent) = p.str("agent") {
        task = task.agent(agent.to_owned());
    }
    if let Some(detail) = p.str("detail") {
        task = task.detail(detail.to_owned());
    }
    if let Some(logo) = p.str("logo") {
        task = task.logo(parse_logo(logo)?);
    }
    if let Some(stats) = p.objects("stats") {
        let parsed = stats
            .iter()
            .map(parse_stat)
            .collect::<Result<Vec<_>, _>>()?;
        task = task.stats(parsed);
    }
    if let Some(at) = p.object("at") {
        let (day, session) = parse_slot(&at)?;
        task = task.at(day, session);
    }
    Ok(task)
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown scheduled-runs prop {unknown:?}"));
    }

    let tasks = props
        .objects("tasks")
        .map(|arr| arr.iter().map(parse_task).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let width = props.f32("width").unwrap_or(760.0);
    let mut el = ScheduledRuns::new(format!("story-sch-{id}"), tasks)
        .auto_run(false)
        .w(px(width));

    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(note) = props.str("note") {
        el = el.note(note.to_owned());
    }
    if let Some(days) = props.objects("days") {
        let parsed = days.iter().map(parse_day).collect::<Result<Vec<_>, _>>()?;
        el = el.days(parsed);
    } else if let Some(days) = props.strings("days") {
        let parsed: Vec<ScheduleDay> = days.into_iter().map(ScheduleDay::from).collect();
        el = el.days(parsed);
    }
    if let Some(sessions) = props.strings("sessions") {
        el = el.sessions(sessions.into_iter().map(str::to_owned));
    }
    if let Some(now) = props.object("now") {
        let (day, session) = parse_slot(&now)?;
        el = el.now(day, session);
    }
    if let Some(limit) = props.f32("limit") {
        el = el.limit(f64::from(limit));
    }
    if let Some(min_piece) = props.f32("min_piece") {
        el = el.min_piece(f64::from(min_piece));
    }
    if let Some(agents) = props.objects("agents") {
        let parsed = agents
            .iter()
            .map(parse_agent)
            .collect::<Result<Vec<_>, _>>()?;
        el = el.agents(parsed);
    }
    if let Some(mode) = props.str("default_mode") {
        let parsed = match mode {
            "auto" => ScheduleMode::Auto,
            "manual" => ScheduleMode::Manual,
            other => return Err(format!("unknown default_mode {other:?}")),
        };
        el = el.default_mode(parsed);
    }

    Ok(div().w(px(width)).child(el).into_any_element())
}

struct ScheduledRunsDemoView {
    status: String,
}

impl Render for ScheduledRunsDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let ent_sched = cx.entity().downgrade();
        let ent_place = cx.entity().downgrade();
        let ent_move = cx.entity().downgrade();

        let tasks = vec![
            ScheduledTask::new("t1", "Audit auth tokens", 45.0)
                .agent("Claude")
                .detail("OAuth refresh")
                .logo(ScheduleLogo::Claude)
                .stat(TaskStat::new(TaskStatIcon::Files, "8"))
                .stat(TaskStat::new(TaskStatIcon::Tests, "24"))
                .at(0, 1),
            ScheduledTask::new("t2", "Sync billing webhooks", 65.0)
                .agent("Codex")
                .detail("Stripe v2")
                .logo(ScheduleLogo::OpenAi)
                .stat(TaskStat::new(TaskStatIcon::Pr, "2"))
                .stat(TaskStat::new(TaskStatIcon::Issues, "5"))
                .at(1, 1),
            ScheduledTask::new("t3", "Migrate search index", 140.0)
                .agent("Gemini")
                .detail("Vector shard")
                .logo(ScheduleLogo::Gemini)
                .stat(TaskStat::new(TaskStatIcon::Files, "19"))
                .stat(TaskStat::new(TaskStatIcon::Links, "3"))
                .at(1, 2),
            ScheduledTask::new("t4", "Triage support inbox", 35.0)
                .agent("Claude")
                .detail("Tier-1 queue")
                .logo(ScheduleLogo::Claude)
                .stat(TaskStat::new(TaskStatIcon::Messages, "14"))
                .stat(TaskStat::new(TaskStatIcon::Issues, "4")),
            ScheduledTask::new("t5", "Refactor retry backoff", 55.0)
                .agent("Codex")
                .detail("API client")
                .logo(ScheduleLogo::OpenAi)
                .stat(TaskStat::new(TaskStatIcon::Files, "6"))
                .stat(TaskStat::new(TaskStatIcon::Tests, "18")),
            ScheduledTask::new("t6", "Draft v2.4 changelog", 30.0)
                .agent("Gemini")
                .detail("Release notes")
                .logo(ScheduleLogo::Gemini)
                .stat(TaskStat::new(TaskStatIcon::Pr, "11")),
        ];

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                ScheduledRuns::new("scheduled-runs-demo", tasks)
                    .title("This week")
                    .note("3 agents · 100% cap")
                    .days([
                        ScheduleDay::new("Mon").date("12"),
                        ScheduleDay::new("Tue").date("13"),
                        ScheduleDay::new("Wed").date("14"),
                    ])
                    .sessions(["07:00", "12:00", "17:00"])
                    .now(1, 1)
                    .agents([
                        ScheduleAgent::new("Claude").logo(ScheduleLogo::Claude),
                        ScheduleAgent::new("Codex").logo(ScheduleLogo::OpenAi),
                        ScheduleAgent::new("Gemini").logo(ScheduleLogo::Gemini),
                    ])
                    .default_mode(ScheduleMode::Manual)
                    .w(px(780.))
                    .on_scheduled(move |plan, _, cx| {
                        let placed = plan.pieces.len();
                        let left = plan.unplaced.len();
                        let _ = ent_sched.update(cx, |this, cx| {
                            this.status = format!(
                                "Auto-scheduled {placed} pieces ({left} remaining in backlog)"
                            );
                            cx.notify();
                        });
                    })
                    .on_place(move |task, slot, _, cx| {
                        let title = task.title.clone();
                        let _ = ent_place.update(cx, |this, cx| {
                            this.status = format!(
                                "Placed \"{title}\" into day {} session {}",
                                slot.day + 1,
                                slot.session + 1
                            );
                            cx.notify();
                        });
                    })
                    .on_move(move |task, from, to, _, cx| {
                        let title = task.title.clone();
                        let _ = ent_move.update(cx, |this, cx| {
                            this.status = format!(
                                "Moved \"{title}\" from ({},{}) to ({},{})",
                                from.day + 1,
                                from.session + 1,
                                to.day + 1,
                                to.session + 1
                            );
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
    cx.new(|_| ScheduledRunsDemoView {
        status: "Toggle Auto/Manual, click agent pills to filter, click any card for details, or drag/click a session to move."
            .into(),
    })
    .into()
}
