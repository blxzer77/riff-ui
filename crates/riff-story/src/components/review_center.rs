use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::review_center::{
    ReviewBodyFormat, ReviewCenter, ReviewField, ReviewFile, ReviewFilter, ReviewFlag, ReviewItem,
    ReviewOrder, ReviewRisk, ReviewSource, ReviewStep,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

const ROOT_PROPS: &[&str] = &[
    "title",
    "order",
    "sla_ms",
    "low_confidence",
    "now",
    "filter",
    "selected",
    "reviewed",
    "width",
    "items",
];

const ITEM_PROPS: &[&str] = &[
    "id",
    "title",
    "type",
    "agent",
    "model",
    "risk",
    "confidence",
    "createdAt",
    "reasoning",
    "fields",
    "body",
    "bodyLabel",
    "bodyFormat",
    "files",
    "steps",
    "flags",
    "sources",
];

const FIELD_PROPS: &[&str] = &["label", "value"];
const FILE_PROPS: &[&str] = &["path", "added", "removed", "diff", "start"];
const STEP_PROPS: &[&str] = &["title", "tool", "icon", "detail"];
const FLAG_PROPS: &[&str] = &["text", "note", "source"];
const SOURCE_PROPS: &[&str] = &["label", "href"];

fn parse_field(p: &Props) -> Result<ReviewField, String> {
    if let Some(unknown) = p.keys().find(|k| !FIELD_PROPS.contains(k)) {
        return Err(format!("unknown review field prop {unknown:?}"));
    }
    let label = p.str("label").ok_or("field.label must be a string")?;
    let value = p.str("value").ok_or("field.value must be a string")?;
    Ok(ReviewField::new(label.to_owned(), value.to_owned()))
}

fn parse_file(p: &Props) -> Result<ReviewFile, String> {
    if let Some(unknown) = p.keys().find(|k| !FILE_PROPS.contains(k)) {
        return Err(format!("unknown review file prop {unknown:?}"));
    }
    let path = p.str("path").ok_or("file.path must be a string")?;
    let mut file = ReviewFile::new(path.to_owned());
    if let Some(added) = p.i64("added") {
        file = file.added(added.max(0) as u32);
    }
    if let Some(removed) = p.i64("removed") {
        file = file.removed(removed.max(0) as u32);
    }
    if let Some(diff) = p.str("diff") {
        file = file.diff(diff.to_owned());
    }
    if let Some(start) = p.i64("start") {
        file = file.start(start.max(1) as u32);
    }
    Ok(file)
}

fn parse_step(p: &Props) -> Result<ReviewStep, String> {
    if let Some(unknown) = p.keys().find(|k| !STEP_PROPS.contains(k)) {
        return Err(format!("unknown review step prop {unknown:?}"));
    }
    let title = p.str("title").ok_or("step.title must be a string")?;
    let mut step = ReviewStep::new(title.to_owned());
    if let Some(tool) = p.str("tool") {
        step = step.tool(tool.to_owned());
    }
    if let Some(icon) = p.str("icon") {
        step = step.icon(icon.to_owned());
    }
    if let Some(detail) = p.str("detail") {
        step = step.detail(detail.to_owned());
    }
    Ok(step)
}

fn parse_flag(p: &Props) -> Result<ReviewFlag, String> {
    if let Some(unknown) = p.keys().find(|k| !FLAG_PROPS.contains(k)) {
        return Err(format!("unknown review flag prop {unknown:?}"));
    }
    let text = p.str("text").ok_or("flag.text must be a string")?;
    let note = p.str("note").ok_or("flag.note must be a string")?;
    let mut flag = ReviewFlag::new(text.to_owned(), note.to_owned());
    if let Some(source) = p.str("source") {
        flag = flag.source(source.to_owned());
    }
    Ok(flag)
}

fn parse_source(p: &Props) -> Result<ReviewSource, String> {
    if let Some(unknown) = p.keys().find(|k| !SOURCE_PROPS.contains(k)) {
        return Err(format!("unknown review source prop {unknown:?}"));
    }
    let label = p.str("label").ok_or("source.label must be a string")?;
    let mut source = ReviewSource::new(label.to_owned());
    if let Some(href) = p.str("href") {
        source = source.href(href.to_owned());
    }
    Ok(source)
}

fn parse_item(p: &Props) -> Result<ReviewItem, String> {
    if let Some(unknown) = p.keys().find(|k| !ITEM_PROPS.contains(k)) {
        return Err(format!("unknown review item prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("item.id must be a string")?;
    let title = p.str("title").ok_or("item.title must be a string")?;
    let item_type = p.str("type").ok_or("item.type must be a string")?;
    let agent = p.str("agent").ok_or("item.agent must be a string")?;
    let created_at = p.i64("createdAt").ok_or("item.createdAt must be an int")?;

    let mut item = ReviewItem::new(
        id.to_owned(),
        title.to_owned(),
        item_type.to_owned(),
        agent.to_owned(),
        created_at,
    );

    if let Some(model) = p.str("model") {
        item = item.model(model.to_owned());
    }
    if let Some(risk) = p.str("risk") {
        let parsed = match risk {
            "high" => ReviewRisk::High,
            "medium" => ReviewRisk::Medium,
            "low" => ReviewRisk::Low,
            other => return Err(format!("unknown item.risk {other:?}")),
        };
        item = item.risk(parsed);
    }
    if let Some(conf) = p.f32("confidence") {
        item = item.confidence(conf);
    }
    if let Some(reasoning) = p.str("reasoning") {
        item = item.reasoning(reasoning.to_owned());
    }
    if let Some(fields) = p.objects("fields") {
        let parsed = fields
            .iter()
            .map(parse_field)
            .collect::<Result<Vec<_>, _>>()?;
        item = item.fields(parsed);
    }
    if let Some(body) = p.str("body") {
        item = item.body(body.to_owned());
    }
    if let Some(body_label) = p.str("bodyLabel") {
        item = item.body_label(body_label.to_owned());
    }
    if let Some(fmt) = p.str("bodyFormat") {
        let parsed = match fmt {
            "text" => ReviewBodyFormat::Text,
            "code" => ReviewBodyFormat::Code,
            other => return Err(format!("unknown item.bodyFormat {other:?}")),
        };
        item = item.body_format(parsed);
    }
    if let Some(files) = p.objects("files") {
        let parsed = files
            .iter()
            .map(parse_file)
            .collect::<Result<Vec<_>, _>>()?;
        item = item.files(parsed);
    }
    if let Some(steps) = p.objects("steps") {
        let parsed = steps
            .iter()
            .map(parse_step)
            .collect::<Result<Vec<_>, _>>()?;
        item = item.steps(parsed);
    }
    if let Some(flags) = p.objects("flags") {
        let parsed = flags
            .iter()
            .map(parse_flag)
            .collect::<Result<Vec<_>, _>>()?;
        item = item.flags(parsed);
    }
    if let Some(sources) = p.objects("sources") {
        let parsed = sources
            .iter()
            .map(parse_source)
            .collect::<Result<Vec<_>, _>>()?;
        item = item.sources(parsed);
    }
    Ok(item)
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !ROOT_PROPS.contains(k)) {
        return Err(format!("unknown review-center prop {unknown:?}"));
    }

    let items = props
        .objects("items")
        .map(|arr| arr.iter().map(parse_item).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let width = props.f32("width").unwrap_or(920.0);
    let mut el = ReviewCenter::new(format!("story-rc-{id}"), items).w(px(width));

    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(order) = props.str("order") {
        let parsed = match order {
            "risk" => ReviewOrder::Risk,
            "oldest" => ReviewOrder::Oldest,
            "given" => ReviewOrder::Given,
            other => return Err(format!("unknown order {other:?}")),
        };
        el = el.order(parsed);
    }
    if let Some(sla) = props.i64("sla_ms") {
        el = el.sla_ms(sla);
    }
    if let Some(low) = props.f32("low_confidence") {
        el = el.low_confidence(low);
    }
    if let Some(now) = props.i64("now") {
        el = el.now(now);
    }
    if let Some(filter) = props.str("filter") {
        let parsed = match filter {
            "all" => ReviewFilter::All,
            "high" | "high_risk" => ReviewFilter::HighRisk,
            "unsure" => ReviewFilter::Unsure,
            other => return Err(format!("unknown filter {other:?}")),
        };
        el = el.default_filter(parsed);
    }
    if let Some(selected) = props.str("selected") {
        el = el.default_selected(selected.to_owned());
    }
    if let Some(reviewed) = props.i64("reviewed") {
        el = el.reviewed_count(reviewed.max(0) as usize);
    }

    Ok(div().w(px(width)).child(el).into_any_element())
}

struct ReviewDemoView {
    log: String,
}

fn demo_items(now: i64) -> Vec<ReviewItem> {
    vec![
        ReviewItem::new(
            "rc-refund",
            "Issue $480.00 duplicate-charge refund",
            "Refund",
            "Billing agent",
            now - 16 * 60 * 1000,
        )
        .model("Claude Sonnet")
        .risk(ReviewRisk::High)
        .confidence(0.58)
        .reasoning("Amount exceeds the $250 self-serve refund limit.")
        .fields([
            ReviewField::new("Customer", "Northwind Labs"),
            ReviewField::new("Amount", "$480.00"),
            ReviewField::new("Destination", "Visa •••• 4242"),
        ])
        .body_label("Customer reply")
        .body("Hi Jonas — we spotted the duplicate invoice on October 4 and queued a full $480.00 refund back to your card.")
        .flags([ReviewFlag::new(
            "$480.00",
            "Above $250 auto-refund policy; confirm duplicate invoice ch_9a82.",
        )
        .source("Refund policy §3.2")])
        .sources([
            ReviewSource::new("Stripe charge ch_9a82"),
            ReviewSource::new("Ticket #4182"),
        ]),
        ReviewItem::new(
            "rc-code",
            "Raise EU webhook timeout and add retry jitter",
            "Code change",
            "Infra agent",
            now - 12 * 60 * 1000,
        )
        .model("GPT-5")
        .risk(ReviewRisk::High)
        .confidence(0.84)
        .reasoning("Three EU billing webhooks timed out at 5s during settlement.")
        .files([ReviewFile::new("src/webhooks/dispatch.ts")
            .added(2)
            .removed(1)
            .start(41)
            .diff(" export async function deliverWebhook(target: Endpoint, body: string) {\n-  const timeoutMs = 5000;\n+  const timeoutMs = 15000; // allow slow EU gateway\n+  const jitterMs = Math.floor(Math.random() * 400);\n   return postSigned(target.url, body, { timeoutMs });\n }")])
        .flags([ReviewFlag::new(
            "timeoutMs = 15000",
            "Matches 20s worker slot budget; higher values risk queue stalls.",
        )
        .source("Runbook: webhooks")])
        .sources([ReviewSource::new("PR #847")]),
        ReviewItem::new(
            "rc-plan",
            "Rotate staging webhook signing secret",
            "Plan",
            "Security agent",
            now - 5 * 60 * 1000,
        )
        .model("Claude Opus")
        .risk(ReviewRisk::Medium)
        .confidence(0.64)
        .steps([
            ReviewStep::new("Generate new HMAC-SHA256 secret")
                .tool("vault.create")
                .detail("Stores rotated secret under staging/webhooks/signing_key."),
            ReviewStep::new("Enable dual-signature verification for 24h")
                .tool("stripe.webhooks")
                .detail("Accepts both Q2 and Q3 keys while edge caches flush."),
            ReviewStep::new("Revoke legacy Q2 key")
                .tool("vault.revoke")
                .detail("Removes expired key once zero legacy deliveries appear for 6h."),
        ])
        .flags([ReviewFlag::new(
            "dual-signature verification for 24h",
            "Confirm staging worker v2.14 supports dual active keys.",
        )
        .source("Deploy checklist")]),
    ]
}

impl Render for ReviewDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let now = 1_760_000_000_000i64;
        let ent_app = cx.entity().downgrade();
        let ent_rej = cx.entity().downgrade();
        let ent_skip = cx.entity().downgrade();
        let ent_undo = cx.entity().downgrade();

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                ReviewCenter::new("review-center-demo", demo_items(now))
                    .title("Review queue")
                    .now(now)
                    .reviewed_count(2)
                    .w(px(920.))
                    .on_approve(move |item, edits, _, cx| {
                        let msg = if edits.is_some() {
                            format!("Approved with edits: {}", item.title)
                        } else {
                            format!("Approved: {}", item.title)
                        };
                        let _ = ent_app.update(cx, |this, cx| {
                            this.log = msg;
                            cx.notify();
                        });
                    })
                    .on_reject(move |item, reason, _, cx| {
                        let msg = format!("Rejected {} ({reason})", item.title);
                        let _ = ent_rej.update(cx, |this, cx| {
                            this.log = msg;
                            cx.notify();
                        });
                    })
                    .on_skip(move |item, _, cx| {
                        let msg = format!("Skipped: {}", item.title);
                        let _ = ent_skip.update(cx, |this, cx| {
                            this.log = msg;
                            cx.notify();
                        });
                    })
                    .on_undo(move |dec, _, cx| {
                        let msg = format!("Undid decision on {}", dec.item_id);
                        let _ = ent_undo.update(cx, |this, cx| {
                            this.log = msg;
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
    cx.new(|_| ReviewDemoView {
        log: "Use A/E/R/S/J/K/F/Z or click actions to review items, hover flagged amber spans for Agent's notes.".to_owned(),
    })
    .into()
}
