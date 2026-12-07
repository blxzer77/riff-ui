//! Agent Recap: story cells + interactive demo.

use std::time::Duration;

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, CursorStyle, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Role,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, div, px,
};
use riff_ui::agent_recap::{
    AgentRecap, AgentRecapPin, RecapActionKind, RecapEvent, RecapEventKind, RecapLogo,
    parse_wall_clock_ms,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const ROOT_PROPS: &[&str] = &[
    "width",
    "title",
    "since",
    "until",
    "limit",
    "board",
    "replay",
    "events",
    "hovered_id",
    "resolved",
    "undone",
];

const EVENT_PROPS: &[&str] = &[
    "id",
    "at",
    "kind",
    "title",
    "detail",
    "logo",
    "count",
    "action",
    "done_label",
];

fn parse_timestamp(props: &Props, key: &str) -> Result<i64, String> {
    if let Some(ms) = props.i64(key) {
        return Ok(ms);
    }
    if let Some(s) = props.str(key) {
        return parse_wall_clock_ms(s)
            .ok_or_else(|| format!("invalid agent-recap timestamp for {key}: {s:?}"));
    }
    Err(format!("agent-recap missing {key}"))
}

fn parse_event(raw: &Props) -> Result<RecapEvent, String> {
    if let Some(unknown) = raw.keys().find(|k| !EVENT_PROPS.contains(k)) {
        return Err(format!("unknown agent-recap event prop: {unknown}"));
    }
    let id = raw.str("id").ok_or("agent-recap event missing id")?;
    let at = parse_timestamp(raw, "at")?;
    let kind = match raw.str("kind").ok_or("agent-recap event missing kind")? {
        "needs" => RecapEventKind::Needs,
        "failed" => RecapEventKind::Failed,
        "done" => RecapEventKind::Done,
        other => return Err(format!("unknown agent-recap event kind: {other}")),
    };
    let title = raw.str("title").ok_or("agent-recap event missing title")?;
    let mut ev = RecapEvent::new(id.to_owned(), at, kind, title.to_owned());

    if let Some(detail) = raw.str("detail") {
        ev = ev.detail(detail.to_owned());
    }
    if let Some(logo) = raw.str("logo") {
        let parsed = match logo {
            "initial" => RecapLogo::Initial,
            "github" => RecapLogo::GitHub,
            "slack" => RecapLogo::Slack,
            "linear" => RecapLogo::Linear,
            "drive" => RecapLogo::Drive,
            other => return Err(format!("unknown agent-recap logo: {other}")),
        };
        ev = ev.logo(parsed);
    }
    if let Some(count) = raw.i64("count") {
        ev = ev.count(count.max(0) as u64);
    }
    if let Some(action) = raw.str("action") {
        ev = ev.action(action.to_owned());
    }
    if let Some(done_label) = raw.str("done_label") {
        ev = ev.done_label(done_label.to_owned());
    }
    Ok(ev)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !ROOT_PROPS.contains(k)) {
        return Err(format!("unknown agent-recap prop: {unknown}"));
    }
    let since = parse_timestamp(props, "since")?;
    let until = parse_timestamp(props, "until")?;
    let raw_events = props
        .objects("events")
        .ok_or("agent-recap missing events array")?;
    let events = raw_events
        .iter()
        .map(parse_event)
        .collect::<Result<Vec<_>, _>>()?;

    let width = props.f32("width").unwrap_or(900.0);
    let resolved = props
        .strings("resolved")
        .unwrap_or_default()
        .into_iter()
        .map(|s| s.to_owned().into())
        .collect();
    let undone = props
        .strings("undone")
        .unwrap_or_default()
        .into_iter()
        .map(|s| s.to_owned().into())
        .collect();

    let mut el = AgentRecap::new(format!("story-ar-{id}"), since, until, events)
        .width(px(width))
        .board(props.bool_or("board", true))
        .replay(props.i64("replay").unwrap_or(0).max(0) as u64)
        .pin(AgentRecapPin {
            hovered_id: props.str("hovered_id").map(|s| s.to_owned().into()),
            resolved,
            undone,
            freeze: Some(pin.freeze.unwrap_or(Duration::ZERO)),
        });

    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(limit) = props.i64("limit") {
        el = el.limit(limit.max(1) as usize);
    }

    Ok(div().w(px(width)).child(el).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(demo);

struct AgentRecapDemo {
    revision: usize,
    last: String,
}

fn demo_events() -> Vec<RecapEvent> {
    let ts = |s: &str| parse_wall_clock_ms(s).expect("valid demo timestamp");
    vec![
        RecapEvent::new(
            "d1",
            ts("2026-10-29T20:12"),
            RecapEventKind::Done,
            "Triaged support inbox",
        )
        .detail("Routed 2 urgent tickets to on-call")
        .logo(RecapLogo::Slack)
        .count(14),
        RecapEvent::new(
            "d2",
            ts("2026-10-29T22:05"),
            RecapEventKind::Done,
            "Synced Q4 roadmap specs",
        )
        .detail("Updated 6 design links in Drive")
        .logo(RecapLogo::Drive)
        .count(6),
        RecapEvent::new(
            "f1",
            ts("2026-10-30T00:42"),
            RecapEventKind::Failed,
            "Stripe webhook replay",
        )
        .detail("HTTP 429 after 3 retries on EU host")
        .logo(RecapLogo::GitHub),
        RecapEvent::new(
            "n1",
            ts("2026-10-30T02:14"),
            RecapEventKind::Needs,
            "Approve vendor payout",
        )
        .detail("$4,200 to Linear GmbH · due today")
        .logo(RecapLogo::Linear)
        .action("Approve")
        .done_label("Approved"),
        RecapEvent::new(
            "n2",
            ts("2026-10-30T04:38"),
            RecapEventKind::Needs,
            "Ship SDK 2.14 release",
        )
        .detail("All 42 checks passed on main")
        .logo(RecapLogo::GitHub)
        .action("Publish")
        .done_label("Published"),
        RecapEvent::new(
            "d3",
            ts("2026-10-30T06:50"),
            RecapEventKind::Done,
            "Compiled weekly KPI digest",
        )
        .detail("Posted summary to #leadership")
        .count(8),
    ]
}

impl Render for AgentRecapDemo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let weak_act = cx.entity().downgrade();
        let weak_undo = cx.entity().downgrade();
        let weak_redo = cx.entity().downgrade();
        let weak_reset = cx.entity().downgrade();
        let since = parse_wall_clock_ms("2026-10-29T18:40").expect("valid since");
        let until = parse_wall_clock_ms("2026-10-30T08:10").expect("valid until");
        let key = format!("ar-demo-{}", self.revision);

        let replay_btn = div()
            .id("ar-demo-replay")
            .role(Role::Button)
            .aria_label("Replay recap animation")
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
                let _ = weak_reset.update(cx, |v, cx| {
                    v.revision += 1;
                    v.last = "Replayed overnight timeline and reset card states".into();
                    cx.notify();
                });
            })
            .child("Replay")
            .test_support();

        div()
            .p(px(24.))
            .w(px(948.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                AgentRecap::new(key, since, until, demo_events())
                    .width(px(900.))
                    .replay(1200)
                    .on_action(move |ev, kind, _, cx| {
                        let title = ev.title.clone();
                        let verb = match kind {
                            RecapActionKind::Primary => "Acted on",
                            RecapActionKind::Review => "Reviewing",
                        };
                        let _ = weak_act.update(cx, |v, cx| {
                            v.last = format!("{verb} \"{title}\"");
                            cx.notify();
                        });
                    })
                    .on_undo(move |ev, _, cx| {
                        let title = ev.title.clone();
                        let _ = weak_undo.update(cx, |v, cx| {
                            v.last = format!("Undid \"{title}\"");
                            cx.notify();
                        });
                    })
                    .on_redo(move |ev, _, cx| {
                        let title = ev.title.clone();
                        let _ = weak_redo.update(cx, |v, cx| {
                            v.last = format!("Redid \"{title}\"");
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(replay_btn)
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.muted)
                            .child(self.last.clone()),
                    ),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| AgentRecapDemo {
        revision: 0,
        last: "Hover dots or cards to cross-highlight, or click Approve / Review / Retry / Undo / Redo."
            .into(),
    })
    .into()
}
