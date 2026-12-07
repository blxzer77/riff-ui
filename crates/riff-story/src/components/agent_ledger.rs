//! Agent Ledger: story cells + interactive demo.

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::agent_ledger::{AgentLedger, LedgerEntry, LedgerIcon};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const ROOT_PROPS: &[&str] = &[
    "entries",
    "agent",
    "now",
    "undone",
    "defaultUndone",
    "pointAt",
    "title",
    "width",
];
const ENTRY_PROPS: &[&str] = &[
    "id",
    "action",
    "target",
    "system",
    "icon",
    "at",
    "change",
    "detail",
    "reversible",
    "dependsOn",
];

fn parse_entry(raw: &Props) -> Result<LedgerEntry, String> {
    if let Some(unknown) = raw.keys().find(|k| !ENTRY_PROPS.contains(k)) {
        return Err(format!("unknown ledger entry prop: {unknown}"));
    }
    let id = raw.str("id").ok_or("ledger entry missing id")?;
    let action = raw.str("action").ok_or("ledger entry missing action")?;
    let system = raw.str("system").ok_or("ledger entry missing system")?;
    let at = raw.i64("at").ok_or("ledger entry missing at")?;
    let mut entry = LedgerEntry::new(id.to_owned(), action.to_owned(), system.to_owned(), at);
    if let Some(target) = raw.str("target") {
        entry = entry.target(target.to_owned());
    }
    if let Some(icon) = raw.str("icon") {
        let parsed = match icon {
            "github" => LedgerIcon::GitHub,
            "vercel" => LedgerIcon::Vercel,
            "stripe" => LedgerIcon::Stripe,
            "notion" => LedgerIcon::Notion,
            "hubspot" => LedgerIcon::HubSpot,
            "slack" => LedgerIcon::Slack,
            other => return Err(format!("unknown ledger icon: {other}")),
        };
        entry = entry.icon(parsed);
    }
    if let Some(pair) = raw.strings("change") {
        if pair.len() != 2 {
            return Err("ledger entry change must have 2 strings".to_owned());
        }
        entry = entry.change(pair[0].to_owned(), pair[1].to_owned());
    }
    if let Some(detail) = raw.str("detail") {
        entry = entry.detail(detail.to_owned());
    }
    entry = entry.reversible(raw.bool_or("reversible", true));
    if let Some(deps) = raw.strings("dependsOn") {
        entry = entry.depends_on(deps.into_iter().map(str::to_owned));
    }
    Ok(entry)
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !ROOT_PROPS.contains(k)) {
        return Err(format!("unknown agent-ledger prop: {unknown}"));
    }
    let raw_entries = props
        .objects("entries")
        .ok_or("agent-ledger missing entries array")?;
    let mut entries = Vec::with_capacity(raw_entries.len());
    for item in &raw_entries {
        entries.push(parse_entry(item)?);
    }
    let width = props.f32("width").unwrap_or(640.0);
    let mut el = AgentLedger::new(format!("story-{id}"), entries).width(px(width));
    if let Some(agent) = props.str("agent") {
        el = el.agent(agent.to_owned());
    }
    if let Some(now) = props.i64("now") {
        el = el.now(now);
    }
    if let Some(undone) = props.strings("undone") {
        el = el.undone(undone.into_iter().map(str::to_owned));
    }
    if let Some(default_undone) = props.strings("defaultUndone") {
        el = el.default_undone(default_undone.into_iter().map(str::to_owned));
    }
    if let Some(point_at) = props.str("pointAt") {
        el = el.point_at(Some(point_at.to_owned()));
    }
    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    Ok(div().w(px(width)).child(el).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(demo);

struct LedgerDemo {
    log: String,
}

fn demo_entries(now: i64) -> Vec<LedgerEntry> {
    vec![
        LedgerEntry::new("deploy", "Deployed", "Vercel", now - 60_000)
            .target("pricing-page")
            .icon(LedgerIcon::Vercel)
            .detail("Production build #418")
            .depends_on(["pr"]),
        LedgerEntry::new("notify", "Posted summary", "Slack", now - 180_000)
            .target("#revops")
            .icon(LedgerIcon::Slack)
            .detail("Sent to 24 channel members")
            .reversible(false)
            .depends_on(["price"]),
        LedgerEntry::new("pr", "Opened PR", "GitHub", now - 420_000)
            .target("#842 Update tier limits")
            .icon(LedgerIcon::GitHub)
            .detail("3 files changed, +48 −12")
            .depends_on(["price"]),
        LedgerEntry::new("deals", "Updated 14 deals", "HubSpot", now - 720_000)
            .target("Enterprise Q4")
            .icon(LedgerIcon::HubSpot)
            .change("$29/mo", "$39/mo")
            .depends_on(["price"]),
        LedgerEntry::new("price", "Updated price", "Stripe", now - 1_080_000)
            .target("Pro plan")
            .icon(LedgerIcon::Stripe)
            .change("$29/mo", "$39/mo"),
    ]
}

impl Render for LedgerDemo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let now = 1_760_000_000_000i64;
        let this_undo = cx.entity().clone();
        let this_redo = cx.entity().clone();

        div()
            .w(px(640.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                AgentLedger::new("ldg-demo", demo_entries(now))
                    .agent("Billing agent")
                    .now(now)
                    .width(px(640.))
                    .on_undo(move |ids, _, cx| {
                        let list = ids
                            .iter()
                            .map(|s| s.as_ref())
                            .collect::<Vec<_>>()
                            .join(", ");
                        this_undo.update(cx, |d, cx| {
                            d.log = format!("Undone: {list}");
                            cx.notify();
                        });
                    })
                    .on_redo(move |ids, _, cx| {
                        let list = ids
                            .iter()
                            .map(|s| s.as_ref())
                            .collect::<Vec<_>>()
                            .join(", ");
                        this_redo.update(cx, |d, cx| {
                            d.log = format!("Redone: {list}");
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(theme.muted)
                    .child(self.log.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| LedgerDemo {
        log: "Hover any row and hover Undo to preview dependent cascades, or click Undo / Redo"
            .to_owned(),
    })
    .into()
}
